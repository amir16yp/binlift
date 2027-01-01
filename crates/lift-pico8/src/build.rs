//! Writes the output folder, and builds it with clang.

use crate::Cart;
use anyhow::{ensure, Context, Result};
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

macro_rules! runtime {
    ($($file:literal)*) => { [$(($file, include_str!(concat!("../runtime/", $file)))),*] };
}
const RUNTIME: &[(&str, &str)] =
    &runtime!("p8.h" "vm.c" "lib.c" "sound.c" "core.c" "host_sdl.c" "host_web.c" "libc.h" "libc_web.c");
const PAGE: &[(&str, &str)] = &runtime!("web.js" "page.js" "index.html");

const BUILD_SH: &str = r#"#!/bin/sh
# Builds the cart into a program: ./build.sh [program] [clang flags, default -O2]
# Needs clang and SDL 2 (brew install sdl2, or apt install libsdl2-dev).
set -e
here=$(cd "$(dirname "$0")" && pwd)
out=${1:-$here/program}
[ $# -eq 0 ] || shift
flags=${*:--O2}
command -v sdl2-config >/dev/null || { echo "SDL 2 is not installed: brew install sdl2" >&2; exit 1; }
cd "$here"
clang $flags -flto -Wno-override-module -Wno-deprecated-declarations -Wno-unused-command-line-argument -I runtime cart*.ll carts.c \
  runtime/vm.c runtime/lib.c runtime/sound.c runtime/core.c runtime/host_sdl.c \
  $(sdl2-config --cflags --libs) -lm -o "$(cd "$OLDPWD" && mkdir -p "$(dirname "$out")" && cd "$(dirname "$out")" && pwd)/$(basename "$out")"
echo "built $out"
"#;

const BUILD_WEB_SH: &str = r#"#!/bin/sh
# Builds the cart for a browser into a folder: ./build-web.sh [folder] [clang flags, default -O2]
# Needs a clang that compiles for wasm32 (Apple's does not) and a wasm linker.
set -e
here=$(cd "$(dirname "$0")" && pwd)
out=${1:-$here/web}
[ $# -eq 0 ] || shift
flags=${*:--O2}
clang=${WASM_CLANG:-}
for c in /opt/homebrew/opt/llvm/bin/clang /usr/local/opt/llvm/bin/clang clang; do
  [ -z "$clang" ] && command -v "$c" >/dev/null 2>&1 && clang=$c
done
linker=${WASM_LD:-$(command -v wasm-ld || find "$(rustc --print sysroot 2>/dev/null)" -name rust-lld 2>/dev/null | head -1)}
[ -n "$linker" ] || { echo "no wasm linker: install lld, or rustup" >&2; exit 1; }
flavor=
case $linker in *rust-lld) flavor="-flavor wasm" ;; esac
mkdir -p "$out" "$here/obj"
rm -f "$here"/obj/*.o
for f in "$here"/cart*.ll "$here"/carts.c "$here"/runtime/vm.c "$here"/runtime/lib.c "$here"/runtime/sound.c \
  "$here"/runtime/core.c "$here"/runtime/host_web.c "$here"/runtime/libc_web.c; do
  "$clang" --target=wasm32 $flags -ffreestanding -fno-builtin -mbulk-memory -Wno-override-module \
    -Wno-unused-command-line-argument -I "$here/runtime" -c "$f" -o "$here/obj/$(basename "$f").o"
done
"$linker" $flavor "$here"/obj/*.o -o "$out/cart.wasm" --no-entry -z stack-size=4194304 \
  --export=p8_start --export=p8_co_entry --export=p8_type_key --export=__stack_pointer --export-memory
cp "$here"/page/* "$out/"
echo "built $out; serve it, for example with: python3 -m http.server -d $out"
"#;

/// The names that a cart is loaded by: its file's, without `.p8` or `.p8.png`.
fn name_of(file: &Path) -> String {
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    name.strip_suffix(".p8.png").or_else(|| name.strip_suffix(".p8")).unwrap_or(&name).to_string()
}

/// The carts beside `file` whose names the code has in quotes.
fn mentioned(file: &Path, code: &[u8]) -> Vec<PathBuf> {
    let folder = file.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let Ok(entries) = fs::read_dir(folder) else { return vec![] };
    let code = String::from_utf8_lossy(code);
    let quoted: Vec<&str> = code.split(['"', '\'']).collect();
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let full = p.file_name().unwrap_or_default().to_string_lossy();
            let cart = full.ends_with(".p8") || full.ends_with(".p8.png");
            cart && quoted.iter().any(|q| *q == full || *q == name_of(p))
        })
        .collect();
    found.sort();
    found
}

pub struct Written {
    /// Bytes of Lua in all the carts.
    pub code: usize,
    /// The names of the carts, the one that starts first.
    pub carts: Vec<String>,
}

/// Lift `file`, and the carts it loads or that `include` names, into the folder
/// `dir`, which can then be built on its own.
pub fn write(file: &Path, dir: &Path, include: &[PathBuf]) -> Result<Written> {
    fs::create_dir_all(dir.join("runtime"))?;
    fs::create_dir_all(dir.join("page"))?;
    for old in fs::read_dir(dir)?.flatten().map(|e| e.path()) {
        if old.extension().is_some_and(|e| e == "ll") {
            fs::remove_file(old)?;
        }
    }
    let mut files = vec![file.to_path_buf()];
    files.extend_from_slice(include);
    let mut written = Written { code: 0, carts: vec![] };
    let mut declarations = String::from("#include \"p8.h\"\n\n");
    let mut table = String::new();
    let mut i = 0;
    while i < files.len() {
        let file = files[i].clone();
        let name = name_of(&file);
        if written.carts.contains(&name) {
            files.remove(i);
            continue;
        }
        let bytes = fs::read(&file).with_context(|| format!("cannot read {}", file.display()))?;
        let cart = Cart::load_beside(&bytes, file.parent()).with_context(|| file.display().to_string())?;
        // The program as it was, to read beside the lifted code.
        fs::write(dir.join(format!("cart{i}.lua")), &cart.code)?;
        let module = crate::lift(&cart, i).with_context(|| file.display().to_string())?;
        fs::write(dir.join(format!("cart{i}.ll")), module)?;
        writeln!(declarations, "extern const uint8_t p8_rom_{i}[];\nV p8_load_{i}(void);")?;
        let escaped: String = name.bytes().map(|b| format!("\\{b:03o}")).collect();
        writeln!(table, "  {{\"{escaped}\", p8_rom_{i}, p8_load_{i}}},")?;
        written.code += cart.code.len();
        written.carts.push(name);
        files.extend(mentioned(&file, &cart.code));
        i += 1;
    }
    let count = written.carts.len();
    let source =
        format!("{declarations}\nconst Cart p8_carts[] = {{\n{table}}};\nconst int p8_cart_count = {count};\n");
    fs::write(dir.join("carts.c"), source)?;
    for (name, text) in RUNTIME {
        fs::write(dir.join("runtime").join(name), text)?;
    }
    let title = written.carts[0].replace('&', "&amp;").replace('<', "&lt;");
    for (name, text) in PAGE {
        fs::write(dir.join("page").join(name), text.replace("TITLE", &title))?;
    }
    for (name, text) in [("build.sh", BUILD_SH), ("build-web.sh", BUILD_WEB_SH)] {
        let path = dir.join(name);
        fs::write(&path, text)?;
        #[cfg(unix)]
        fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    }
    Ok(written)
}

/// Run a build script of a folder that [`write`] made.
pub fn build(dir: &Path, output: &Path, flags: &[String], web: bool) -> Result<()> {
    let script = dir.join(if web { "build-web.sh" } else { "build.sh" });
    let status = Command::new("sh").arg(&script).arg(std::path::absolute(output)?).args(flags).status()?;
    ensure!(status.success(), "{} failed", script.display());
    Ok(())
}
