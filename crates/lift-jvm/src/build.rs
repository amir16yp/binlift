//! Writes the output folder, and builds it with clang.

use crate::Lifted;
use anyhow::{bail, ensure, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

macro_rules! library {
    ($($module:literal / $file:literal)*) => {
        [$(($module, $file, include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/java/", $module, "/", $file, ".java")))),*]
    };
}
include!(concat!(env!("OUT_DIR"), "/library.rs"));

const RUNTIME: &[(&str, &str)] = &[
    ("host.h", include_str!("../runtime/host.h")),
    ("jrt.c", include_str!("../runtime/jrt.c")),
    ("jni.c", include_str!("../runtime/jni.c")),
    ("mac.m", include_str!("../runtime/mac.m")),
    ("web.c", include_str!("../runtime/web.c")),
];
const WEB_JS: &str = include_str!("../runtime/web.js");
const INDEX: &str = include_str!("../runtime/index.html");

const BUILD_SH: &str = r#"#!/bin/sh
# Builds the program for this Mac: ./build.sh [program] [clang flags, default -O2]
set -e
here=$(cd "$(dirname "$0")" && pwd)
out=${1:-$here/program}
[ $# -eq 0 ] || shift
flags=${*:--O2}
native=$(ls "$here"/native/*.c 2>/dev/null || true)
clang -fobjc-arc $flags -Wno-override-module JNI_FLAGS "$here/main.ll" "$here/runtime/jrt.c" "$here/runtime/mac.m" $native \
  -framework Cocoa -framework Metal -framework QuartzCore -framework CoreText -framework ImageIO -framework AVFoundation -o "$out"
echo "built $out"
"#;

const BUILD_WEB_SH: &str = r#"#!/bin/sh
# Builds the program for a browser into a folder: ./build-web.sh [folder] [clang flags, default -O2]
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
for f in main.ll runtime/jrt.c runtime/web.c $(cd "$here" && ls native/*.c 2>/dev/null); do
  "$clang" --target=wasm32 $flags -ffreestanding -fno-builtin -mbulk-memory -Wno-override-module JNI_FLAGS \
    -c "$here/$f" -o "$here/obj/$(basename "$f").o"
done
"$linker" $flavor "$here"/obj/*.o -o "$out/program.wasm" --no-entry -z stack-size=8388608 \
  --export=jrt_start --export=jrt_frame --export=jrt_event --export=jrt_alive \
  --export=jrt_ui_stack --export=jrt_thread_main --export=__stack_pointer --export-memory
cp "$here/web/web.js" "$here/web/index.html" "$out/" 2>/dev/null || true
echo "built $out; serve it, for example with: python3 -m http.server -d $out"
"#;

/// Compile the library that stands in for the JDK's into `into`, with `javac`.
fn compile_library(into: &Path) -> Result<()> {
    let sources = into.join("source");
    let classes = into.join("classes");
    for module in ["base", "datatransfer", "desktop"] {
        let mut files = vec![];
        for (_, name, text) in LIBRARY.iter().filter(|f| f.0 == module) {
            let path = sources.join(module).join(format!("{name}.java"));
            fs::create_dir_all(path.parent().context("no folder")?)?;
            fs::write(&path, text)?;
            files.push(path);
        }
        let patched = format!("java.{module}");
        let status = Command::new("javac")
            .arg("-nowarn")
            .arg("-d")
            .arg(&classes)
            .arg("--patch-module")
            .arg(format!("{patched}={}", sources.join(module).display()))
            .args(files)
            .status()
            .context("cannot run javac; a JDK 11 or newer is needed to lift Java")?;
        ensure!(status.success(), "javac could not compile the class library");
    }
    Ok(())
}

/// The headers that native code is written against, from the JDK that lifts.
fn jni_headers(into: &Path) -> Result<()> {
    let java = Command::new("java").args(["-XshowSettings:properties", "-version"]).output().context("cannot run java")?;
    let said = String::from_utf8_lossy(&java.stderr);
    let home = said.lines().find_map(|l| l.trim().strip_prefix("java.home = ")).context("java does not say where it is")?;
    let include = Path::new(home).join("include");
    // One header for every 64 and 32-bit machine here does: macOS's.
    let system = if cfg!(target_os = "macos") { "darwin" } else if cfg!(windows) { "win32" } else { "linux" };
    fs::create_dir_all(into.join("darwin"))?;
    fs::create_dir_all(into.join("wasm"))?;
    fs::copy(include.join("jni.h"), into.join("jni.h")).context("the JDK has no jni.h")?;
    fs::copy(include.join(system).join("jni_md.h"), into.join("darwin/jni_md.h"))?;
    fs::write(into.join("wasm/stdio.h"), "typedef struct FILE FILE;\n")?;
    Ok(())
}

/// Lift `file` into the folder `dir`, which can then be built on its own.
pub fn write(file: &Path, dir: &Path, main: Option<&str>, class_path: &[PathBuf], native: &[PathBuf]) -> Result<Lifted> {
    let library = dir.join("library");
    fs::create_dir_all(dir)?;
    compile_library(&library)?;
    let mut source = String::new();
    for path in native {
        source += &fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
        source.push('\n');
    }
    let lifted = crate::lift(file, &library.join("classes"), main, class_path, source)?;
    fs::write(dir.join("main.ll"), &lifted.module)?;
    fs::create_dir_all(dir.join("runtime"))?;
    for (name, text) in RUNTIME {
        fs::write(dir.join("runtime").join(name), text)?;
    }
    let folder = dir.join("native");
    if folder.exists() {
        fs::remove_dir_all(&folder)?;
    }
    if !native.is_empty() {
        fs::create_dir_all(&folder)?;
        for (i, path) in native.iter().enumerate() {
            fs::copy(path, folder.join(format!("{i}.c")))?;
        }
    }
    if lifted.natives {
        jni_headers(&dir.join("runtime/jni"))?;
    }
    fs::create_dir_all(dir.join("web"))?;
    fs::write(dir.join("web/web.js"), WEB_JS)?;
    let title = lifted.main.rsplit('/').next().unwrap_or_default();
    let page = INDEX.replace("TITLE", title).replace("GRAPHICAL", if lifted.graphical { "1" } else { "" });
    fs::write(dir.join("web/index.html"), page)?;
    for (name, text) in [("build.sh", BUILD_SH), ("build-web.sh", BUILD_WEB_SH)] {
        let path = dir.join(name);
        let jni = |dirs: &[&str]| {
            let mut flags = String::from("-DJRT_JNI");
            for d in dirs {
                flags += &format!(" -I\"$here/runtime/jni{d}\"");
            }
            if !native.is_empty() {
                flags += " -DJRT_LINKED";
                if lifted.onload {
                    flags += " -DJRT_ONLOAD";
                }
            }
            if lifted.natives { flags } else { String::new() }
        };
        let includes: &[&str] = if name == "build.sh" { &["", "/darwin"] } else { &["/wasm", "", "/darwin"] };
        fs::write(&path, text.replace("JNI_FLAGS", &jni(includes)))?;
        #[cfg(unix)]
        fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    }
    let mut report = String::from("Used by the program, and without a replacement. Reaching one throws.\n\n");
    for m in &lifted.missing {
        report += m;
        report.push('\n');
    }
    fs::write(dir.join("missing.txt"), report)?;
    Ok(lifted)
}

/// Run the build script of a folder that [`write`] made.
pub fn build(dir: &Path, output: &Path, flags: &[String], web: bool) -> Result<()> {
    let script = dir.join(if web { "build-web.sh" } else { "build.sh" });
    if !web && !cfg!(target_os = "macos") {
        bail!("Java programs are rebuilt for macOS or, with --web, for browsers");
    }
    let output = std::path::absolute(output)?;
    let status = Command::new("sh").arg(&script).arg(output).args(flags).status()?;
    ensure!(status.success(), "{} failed", script.display());
    Ok(())
}
