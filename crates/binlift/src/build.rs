//! Makes an output directory buildable on its own, and builds it.
//!
//! The directory gets a copy of the runtime library and a build script that
//! needs nothing but clang. `binlift build` runs that same script.

use crate::progress;
use anyhow::{bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const BUILD_PS1: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/build.ps1"));
const BUILD_CMD: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/build.cmd"));
const BUILD_SH: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/build.sh"));

/// What shows the picture of a recompiled program, and is built into it. See
/// the features of `lift-runtime`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum Backend {
    /// A winit window drawn with wgpu, which also draws the 3D consoles on the
    /// graphics card
    #[default]
    Wgpu,
    /// A minifb window; the processor draws everything
    Minifb,
    /// An SDL 2 window; the processor draws everything. SDL has to be
    /// installed, also to run the program
    Sdl,
}

impl Backend {
    /// The name of its feature in the runtimes.
    pub fn name(self) -> &'static str {
        match self {
            Backend::Wgpu => "wgpu",
            Backend::Minifb => "minifb",
            Backend::Sdl => "sdl",
        }
    }

    /// What the Rust standard library, gilrs and the backend need from Windows.
    /// Rust uses the DLL C runtime, so clang must not add the static one.
    fn windows_libs(self) -> String {
        let own = match self {
            Backend::Wgpu => " -lshell32 -lole32 -luxtheme -ldwmapi -limm32",
            Backend::Minifb => "",
            Backend::Sdl => " -lSDL2",
        };
        format!("{WINDOWS_LIBS}{own}")
    }

    fn macos_libs(self) -> String {
        let own = match self {
            Backend::Wgpu => {
                "-framework Cocoa -framework Metal -framework QuartzCore -framework CoreGraphics -framework CoreVideo -framework Carbon -framework IOKit -framework CoreFoundation"
            }
            Backend::Minifb => {
                "-framework Cocoa -framework Metal -framework MetalKit -framework Carbon -framework IOKit -framework CoreFoundation"
            }
            // The script asks SDL where it is.
            Backend::Sdl => "$(sdl2-config --libs) -framework Cocoa -framework IOKit -framework CoreFoundation",
        };
        // The program runs on its first thread, on which guest calls nest.
        format!("-Wl,-stack_size,0x10000000 {own}")
    }

    fn linux_libs(self) -> &'static str {
        match self {
            Backend::Wgpu => "-lpthread -ldl -lm -ludev",
            Backend::Minifb => "-lpthread -ldl -lm -lX11 -lXcursor -lxkbcommon -lwayland-client -lwayland-cursor -ludev",
            Backend::Sdl => "$(sdl2-config --libs) -lpthread -ldl -lm -ludev",
        }
    }
}

const WINDOWS_LIBS: &str =
    "\"-Wl,-nodefaultlib:libcmt\" -lmsvcrt -lkernel32 -lntdll -lsynchronization -luserenv -lws2_32 -ldbghelp -luser32 -lgdi32 -lwinmm";

/// Where the runtime library of each system goes in the output directory, and
/// the target it is built for.
const SYSTEMS: [(&str, &str); 5] = [
    ("", "x86_64-pc-windows-msvc"),
    ("macos-aarch64", "aarch64-apple-darwin"),
    ("macos-x86_64", "x86_64-apple-darwin"),
    ("linux-aarch64", "aarch64-unknown-linux-gnu"),
    ("linux-x86_64", "x86_64-unknown-linux-gnu"),
];

/// The directory of [`SYSTEMS`] for the system this runs on.
fn this_system() -> String {
    if cfg!(windows) {
        String::new()
    } else {
        format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
    }
}

/// The file of the static library `name` in one of the [`SYSTEMS`].
fn library(name: &str, system: &str) -> String {
    if system.is_empty() {
        format!("{name}.lib")
    } else {
        format!("lib{name}.a")
    }
}

pub(crate) fn find_runtime(file: &str) -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    // Test binaries sit several levels below the profile directory, and how
    // many depends on the Cargo version.
    exe.ancestors()
        .skip(1)
        .map(|d| d.join(file))
        .find(|p| p.exists())
        .with_context(|| format!("{file} not found; run `cargo build --workspace` or pass --runtime"))
}

/// Copy a runtime library into the output directory.
fn add_runtime(dir: &Path, from: &Path, system: &str, file: &str) -> Result<()> {
    let to = dir.join("runtime").join(system);
    fs::create_dir_all(&to)?;
    fs::copy(from, to.join(file)).with_context(|| format!("cannot copy {}", from.display()))?;
    Ok(())
}

/// Build the runtime `name` with another backend than the one it comes with,
/// in a directory of its own, so that the usual build stays as it is. Cargo
/// does nothing if it is already up to date.
fn build_backend(name: &str, backend: Backend) -> Result<PathBuf> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = source.join("target/backends").join(backend.name());
    let package = name.replace('_', "-");
    if !source.join("Cargo.toml").exists() {
        bail!("the source of binlift is needed to build {package} with {}; or pass --runtime", backend.name());
    }
    progress::step(format_args!("building {package} with {}", backend.name()));
    let status = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args(["build", "--release", "-p", &package, "--no-default-features", "--features", backend.name()])
        .arg("--manifest-path")
        .arg(source.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(&target)
        .status()
        .context("cannot run cargo")?;
    if !status.success() {
        bail!("cannot build {package} with {}", backend.name());
    }
    Ok(target)
}

/// Add the runtime library `name` of this system, or `custom` in its place, and
/// those of the other systems as far as they have been built. The scripts say
/// how to get one that is missing.
fn add_runtimes(dir: &Path, name: &str, custom: Option<&Path>, backend: Backend) -> Result<()> {
    let this = this_system();
    let file = if cfg!(all(windows, not(target_env = "msvc"))) { format!("lib{name}.a") } else { library(name, &this) };
    // Where the libraries built with another backend are.
    let other = match (backend, custom) {
        (Backend::Wgpu, _) | (_, Some(_)) => None,
        _ => Some(build_backend(name, backend)?),
    };
    let from = match (custom, &other) {
        (Some(p), _) => p.to_path_buf(),
        (None, Some(target)) => target.join("release").join(&file),
        (None, None) => find_runtime(&file)?,
    };
    // Scripts of an earlier run may have left those of another backend.
    let runtimes = dir.join("runtime");
    for (system, _) in SYSTEMS {
        let _ = fs::remove_file(runtimes.join(system).join(library(name, system)));
    }
    add_runtime(dir, &from, &this, &library(name, &this))?;
    for (system, target) in SYSTEMS.iter().filter(|s| s.0 != this) {
        let file = library(name, system);
        let built = ["release", "debug"].iter().find_map(|profile| {
            let path = format!("{target}/{profile}/{file}");
            match &other {
                Some(directory) => Some(directory.join(path)).filter(|p| p.exists()),
                None => find_runtime(&path).ok(),
            }
        });
        if let Some(from) = built {
            add_runtime(dir, &from, system, &file)?;
        }
    }
    Ok(())
}

/// What differs between the build scripts of the kinds of program.
struct Script<'a> {
    program: &'a str,
    /// What is built unless `-o` says otherwise.
    output: &'a str,
    /// File name of the runtime library.
    runtime: &'a str,
    /// Flags every build needs.
    fixed: &'a [&'a str],
    /// Sources besides the lifted code, for PowerShell.
    data: &'a str,
    link: &'a str,
    backend: Backend,
}

impl Script<'_> {
    fn fill(&self, template: &str, fixed: &str) -> String {
        template
            .replace("@FIXED@", fixed)
            .replace("@DATA@", self.data)
            .replace("@LINK@", self.link)
            .replace("@OUTPUT@", self.output)
            .replace("@NAME@", self.program)
            .replace("@RUNTIME@", self.runtime)
            .replace("@LIBS@", &self.backend.windows_libs())
    }

    /// `name.ps1` and `name.cmd`.
    fn write_windows(&self, dir: &Path, name: &str) -> Result<()> {
        let fixed: String = self.fixed.iter().map(|f| format!(", \"{f}\"")).collect();
        fs::write(dir.join(format!("{name}.ps1")), self.fill(BUILD_PS1, &fixed))?;
        fs::write(dir.join(format!("{name}.cmd")), BUILD_CMD.replace("build.ps1", &format!("{name}.ps1")))?;
        Ok(())
    }

    /// `name.sh`, for the other systems. `package` is what builds the runtime,
    /// `macos` and `linux` are the libraries to link with.
    fn write_unix(&self, dir: &Path, name: &str, package: &str, macos: &str, linux: &str) -> Result<()> {
        let fixed = self.fixed.iter().map(|f| format!("\"{f}\"")).collect::<Vec<_>>().join("\n");
        let script = self
            .fill(BUILD_SH, &fixed)
            .replace("@PACKAGE@", package)
            .replace("@MACOS_LIBS@", macos)
            .replace("@LINUX_LIBS@", linux);
        write_shell(&dir.join(format!("{name}.sh")), &script)
    }
}

/// Write a shell script, whatever line ends this source was checked out with.
pub(crate) fn write_shell(path: &Path, script: &str) -> Result<()> {
    fs::write(path, script.replace("\r\n", "\n"))?;
    #[cfg(unix)]
    fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    Ok(())
}

const LINK: &str = r#"& $clang "@$rsp" -Wno-unused-command-line-argument "@$list" -o $output @LIBS@"#;
const LINK_SH: &str = r#""$clang" "@$obj/flags.rsp" -Wno-unused-command-line-argument "$@" "$runtime" -o "$output" $libs"#;

/// The DLLs of a Windows program, each in `libs/`, go into a folder named after
/// it. They find the runtime in the program that loads them.
const LIBRARIES_SH: &str = r#"mkdir -p "$output.libs"
for lib in "$root"/libs/*/; do
    lib=${lib%/}
    name=${lib##*/}
    into=$obj/libs/$name
    mkdir -p "$into"
    echo "compiling $name"
    "$clang" "@$obj/flags.rsp" -std=c23 -Wno-unused-command-line-argument -c "$lib/data.c" -o "$into/data.o"
    export into
    printf '%s\0' "$lib/main.ll" "$lib"/code/*.ll | xargs -0 -n 1 -P "$jobs" sh -c '
        o=${1##*/}
        o=$into/${o%.*}.o
        [ "$o" -nt "$1" ] && exit 0
        "$clang" "@$obj/flags.rsp" -Wno-override-module -Wno-unused-command-line-argument -c "$1" -o "$o.tmp" && mv "$o.tmp" "$o" && echo "  compiled ${1##*/}" || exit 255
    ' sh
    set -- "$into/main.o" "$into/data.o"
    for m in "$lib"/code/*.ll; do
        m=${m##*/}
        set -- "$@" "$into/${m%.*}.o"
    done
    "$clang" "@$obj/flags.rsp" -dynamiclib -Wl,-undefined,dynamic_lookup -Wno-unused-command-line-argument "$@" "$runtime" -o "$output.libs/$name.dylib"
done"#;

/// The page that shows a program in a browser.
const WEB_PAGE: [(&str, &str); 4] = [
    ("index.html", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/web/index.html"))),
    ("page.js", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/web/page.js"))),
    ("worker.js", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/web/worker.js"))),
    ("sw.js", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/web/sw.js"))),
];

/// The runtimes that run in a browser: those of the 2D consoles.
const WEB_RUNTIMES: [&str; 6] =
    ["gba_runtime", "sm83_runtime", "z80_runtime", "mos6502_runtime", "snes_runtime", "megadrive_runtime"];

/// The wasm linker's part. Guest calls nest on the stack, so it is generous;
/// signatures that do not match would only fail once the program runs.
const WEB_LINK_FLAGS: [&str; 5] =
    ["-nostdlib", "-Wl,--no-entry", "-Wl,--export=main", "-Wl,-z,stack-size=8388608", "-Wl,--fatal-warnings"];

/// Add what builds the program for the web: `build-web` scripts next to the
/// native ones, the runtime for `wasm32` and the page.
pub fn install_web(dir: &Path, name: &str, program: &str) -> Result<()> {
    const TARGET: &str = "wasm32-unknown-unknown";
    if !WEB_RUNTIMES.contains(&name) {
        bail!("only the 2D consoles can be built for the web");
    }
    let file = format!("lib{name}.a");
    let from = ["release", "debug"]
        .iter()
        .find_map(|profile| find_runtime(&format!("{TARGET}/{profile}/{file}")).ok())
        .with_context(|| {
            let package = name.replace('_', "-");
            format!("the {TARGET} {file} is not built; run `cargo build --release -p {package} --target {TARGET}`")
        })?;
    let runtime = format!("web-{file}");
    fs::create_dir_all(dir.join("runtime"))?;
    fs::copy(&from, dir.join("runtime").join(&runtime)).with_context(|| format!("cannot copy {}", from.display()))?;
    fs::create_dir_all(dir.join("page"))?;
    for (file, text) in WEB_PAGE {
        fs::write(dir.join("page").join(file), text.replace("@NAME@", program))?;
    }

    let flags = WEB_LINK_FLAGS.iter().map(|f| format!("\"{f}\"")).collect::<Vec<_>>().join(" ");
    let target = format!("--target={TARGET}");
    let fixed = [target.as_str(), "-mtail-call"];
    let link = format!(
        r#"$output = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($output)
New-Item -ItemType Directory -Force $output | Out-Null
& $clang "@$rsp" -Wno-unused-command-line-argument "@$list" -o "$output\game.wasm" {flags}
if ($LASTEXITCODE -eq 0) {{
    {GZIP}
    Copy-Item -Path "$root\page\*" -Destination $output -Force
}}"#,
        GZIP = POWERSHELL_GZIP
    );
    let data = r#", "$root\data.c""#;
    let backend = Backend::default();
    let script = Script { program, output: "web", runtime: &runtime, fixed: &fixed, data, link: &link, backend };
    script.write_windows(dir, "build-web")?;
    let link = format!(
        r#"mkdir -p "$output"
"$clang" "@$obj/flags.rsp" -Wno-unused-command-line-argument "$@" "$runtime" -o "$output/game.wasm" {flags}
gzip -9 -n -f "$output/game.wasm"
cp "$root"/page/* "$output"/"#
    );
    // The same library on every system, so there is nothing to choose.
    let template = BUILD_SH.replace("\r\n", "\n");
    let from = template.find("\ncase $(uname").context("the script chooses a runtime")?;
    let to = template.find("\n# Each set").context("the script chooses a runtime")?;
    let template = format!("{}runtime=$root/runtime/@RUNTIME@\n{}", &template[..from], &template[to..])
        .replace("The runtime library of this\n# system is taken from runtime/, or from $RUNTIME.", "It makes a\n# folder for a web server.");
    let fixed = fixed.map(|f| format!("\"{f}\"")).join("\n");
    let script = Script { link: &link, ..script };
    write_shell(&dir.join("build-web.sh"), &script.fill(&template, &fixed))
}

/// Replaces `game.wasm` by `game.wasm.gz`, in `build-web.ps1`.
const POWERSHELL_GZIP: &str = r#"$wasm = "$output\game.wasm"
    $from = [IO.File]::OpenRead($wasm)
    $to = [IO.File]::Create("$wasm.gz")
    $gzip = New-Object IO.Compression.GZipStream($to, [IO.Compression.CompressionLevel]::Optimal)
    $from.CopyTo($gzip)
    $gzip.Dispose(); $to.Dispose(); $from.Dispose()
    Remove-Item -LiteralPath $wasm"#;

/// The page that runs a Windows program in a browser.
const WINWEB_PAGE: [(&str, &str); 8] = [
    ("index.html", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/winweb/index.html"))),
    ("page.js", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/winweb/page.js"))),
    ("worker.js", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/winweb/worker.js"))),
    ("audio.js", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/winweb/audio.js"))),
    ("gpu.js", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/winweb/gpu.js"))),
    ("shader9.js", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/winweb/shader9.js"))),
    ("d3d9.js", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/winweb/d3d9.js"))),
    ("sw.js", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/winweb/sw.js"))),
];
const WINWEB_SH: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/winweb/build-web.sh"));

/// The runtime, the page and the script that build a Windows program for the
/// browser.
pub fn install_web_port(dir: &Path, program: &str, custom: Option<&Path>) -> Result<()> {
    const TARGET: &str = "wasm32-unknown-unknown";
    const FILE: &str = "libwin_web.a";
    let from = match custom {
        Some(p) => p.to_path_buf(),
        None => ["release", "debug"]
            .iter()
            .find_map(|profile| find_runtime(&format!("{TARGET}/{profile}/{FILE}")).ok())
            .with_context(|| {
                format!("the {TARGET} {FILE} is not built; run `cargo build --release -p win-web --target {TARGET}`")
            })?,
    };
    add_runtime(dir, &from, "", &format!("web-{FILE}"))?;
    fs::create_dir_all(dir.join("page"))?;
    for (file, text) in WINWEB_PAGE {
        fs::write(dir.join("page").join(file), text.replace("@NAME@", program))?;
    }
    write_shell(&dir.join("build-web.sh"), WINWEB_SH)?;
    let target = format!("--target={TARGET}");
    Script {
        program,
        output: "web",
        runtime: &format!("web-{FILE}"),
        fixed: &[&target, "-mtail-call", "-matomics", "-mbulk-memory"],
        data: r#", "$root\data.c""#,
        link: WINWEB_LINK,
        backend: Backend::default(),
    }
    .write_windows(dir, "build-web")
}

/// The end of `build-web.ps1`, the same as that of `build-web.sh`.
const WINWEB_LINK: &str = r#"$output = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($output)
New-Item -ItemType Directory -Force $output | Out-Null
$linker = if ($env:WASM_LD) { $env:WASM_LD } else { "wasm-ld" }
# The program's memory is below 512 MB; the runtime's data, stack and heap
# begin there (GUEST_END in win-web).
& $linker "@$list" -o "$output\game.wasm" --no-entry --export=main --export=bl_thread_main `
    --export=__stack_pointer --import-memory --shared-memory --no-check-features --initial-memory=603979776 `
    --max-memory=1073741824 --no-stack-first --global-base=536870912 -z stack-size=8388608 --fatal-warnings
if ($LASTEXITCODE -eq 0) {
    $wasm = "$output\game.wasm"
    $from = [IO.File]::OpenRead($wasm)
    $to = [IO.File]::Create("$wasm.gz")
    $gzip = New-Object IO.Compression.GZipStream($to, [IO.Compression.CompressionLevel]::Optimal)
    $from.CopyTo($gzip)
    $gzip.Dispose(); $to.Dispose(); $from.Dispose()
    Remove-Item -LiteralPath $wasm
    Copy-Item -Path "$root\page\*" -Destination $output -Force
    if (Test-Path -LiteralPath "$output\files") { Remove-Item -LiteralPath "$output\files" -Recurse -Force }
    Copy-Item -LiteralPath "$root\files" -Destination "$output\files" -Recurse
    Copy-Item -LiteralPath "$root\files.json", "$root\left.json" -Destination $output -Force
    if (Test-Path -LiteralPath "$root\favicon.ico") { Copy-Item -LiteralPath "$root\favicon.ico" -Destination $output -Force }
}"#;

/// Add the runtime library `name` and the build scripts for every system.
/// `program` names the executable to build; `custom` replaces the bundled runtime.
pub fn install(dir: &Path, name: &str, program: &str, custom: Option<&Path>, backend: Backend) -> Result<()> {
    add_runtimes(dir, name, custom, backend)?;
    let (output, runtime) = (format!("{program}.exe"), library(name, ""));
    let data = r#", "$root\data.c""#;
    let windows = Script { program, output: &output, runtime: &runtime, fixed: &[], data, link: LINK, backend };
    windows.write_windows(dir, "build")?;
    let runtime = format!("lib{name}.a");
    let unix = Script { output: program, runtime: &runtime, link: LINK_SH, ..windows };
    let mut package = name.replace('_', "-");
    if backend != Backend::default() {
        package = format!("{package} --no-default-features --features {}", backend.name());
    }
    unix.write_unix(dir, "build", &package, &backend.macos_libs(), backend.linux_libs())
}

/// The library with the x86 instructions that are not lifted to plain IR, and
/// the script that builds a Windows program for macOS.
pub fn install_port(dir: &Path, program: &str, links: &str, libraries: bool, custom: Option<&Path>) -> Result<()> {
    const NAME: &str = "lift_x86";
    // It has no window of its own.
    let backend = Backend::default();
    add_runtimes(dir, NAME, custom, backend)?;
    let runtime = format!("lib{NAME}.a");
    let script = Script { program, output: program, runtime: &runtime, fixed: &[], data: "", link: LINK_SH, backend };
    // Libraries take what they need of the runtime from the program.
    let links = if libraries { format!("{links} -Wl,-export_dynamic") } else { links.to_string() };
    script.write_unix(dir, "build", "lift-x86", &links, "")?;
    let path = dir.join("build.sh");
    let text = fs::read_to_string(&path)?;
    let from = text.find("    *) system=linux").context("the script chooses a system")?;
    let to = from + text[from..].find('\n').unwrap_or(0);
    let other = "    *) echo \"the Windows calls of this program were turned into those of macOS\" >&2; exit 1 ;;";
    let text = format!("{}{other}{}", &text[..from], &text[to..])
        .replace("# For macOS and Linux; build.cmd is for Windows. The runtime", "# For macOS. The runtime");
    let built = "echo \"built $output\"";
    let text = if libraries { text.replace(built, &format!("{LIBRARIES_SH}\n{built}")) } else { text };
    write_shell(&path, &text)
}

/// The build scripts of a lifted Windows program, for 32 or 64 bits: they
/// compile the DLL and put it next to a copy of the patched executable.
pub fn install_windows(dir: &Path, wide: bool, program: &str, dll: &str, custom: Option<&Path>) -> Result<()> {
    const RUNTIME: &str = "pe_runtime.lib";
    let target = if wide { "x86_64-pc-windows-msvc" } else { "i686-pc-windows-msvc" };
    let from = match custom {
        Some(p) => p.to_path_buf(),
        None if wide => find_runtime(RUNTIME)?,
        None => ["release", "debug"]
            .iter()
            .find_map(|profile| find_runtime(&format!("{target}/{profile}/{RUNTIME}")).ok())
            .with_context(|| {
                format!(
                    "the 32-bit {RUNTIME} is not built; run `cargo build --release -p pe-runtime --target {target}`"
                )
            })?,
    };
    add_runtime(dir, &from, "", RUNTIME)?;
    // Lifted code runs on a stack the thread block does not describe, so it
    // must not be probed.
    let target = format!("--target={target}");
    let fixed = [target.as_str(), "-mno-stack-arg-probe"];
    // The entry point of a DLL is `stdcall`, which 32-bit names show.
    let main = if wide { "DllMain" } else { "_DllMain@12" };
    let link = format!(
        r#"$output = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($output)
$dll = Join-Path (Split-Path -Parent $output) "{dll}"
& $clang "@$rsp" -Wno-unused-command-line-argument "@$list" -shared -o $dll "-Wl,/implib:$obj\lifted.lib" "-Wl,/export:bl_anchor" "-Wl,/include:{main}" @LIBS@
if ($LASTEXITCODE -eq 0) {{ Copy-Item -LiteralPath "$root\image\@NAME@.exe" -Destination $output -Force }}"#
    );
    let output = format!("{program}.exe");
    let backend = Backend::Minifb;
    Script { program, output: &output, runtime: RUNTIME, fixed: &fixed, data: "", link: &link, backend }
        .write_windows(dir, "build")
}

/// What clang is given for a level of `binlift build -O`: `none` to have the
/// program soon, `max` for the fastest one on this machine, or clang's own
/// `0` to `3`, `s` and `z`.
pub fn clang_flags(level: &str, web: bool) -> Vec<String> {
    let flags: &[&str] = match level {
        "none" => &["-O0"],
        // WebAssembly has no particular processor to build for.
        "max" if web => &["-O3", "-flto=full"],
        "max" if cfg!(target_arch = "aarch64") => &["-O3", "-mcpu=native", "-flto=full"],
        "max" => &["-O3", "-march=native", "-flto=full"],
        level => return vec![format!("-O{level}")],
    };
    flags.iter().map(|f| f.to_string()).collect()
}

/// Run the build script of an output directory.
pub fn build(dir: &Path, output: &Path, opt_level: &str) -> Result<()> {
    run_script(dir, "build", output, &clang_flags(opt_level, false))
}

/// Run its script for browsers, whose output is a folder.
pub fn build_web(dir: &Path, output: &Path, opt_level: &str) -> Result<()> {
    run_script(dir, "build-web", output, &clang_flags(opt_level, true))
}

fn run_script(dir: &Path, script: &str, output: &Path, flags: &[String]) -> Result<()> {
    let output = std::path::absolute(output)?;
    let dir = std::path::absolute(dir)?;
    let mut c = if cfg!(windows) {
        let mut c = Command::new("powershell");
        c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(dir.join(format!("{script}.ps1")));
        c
    } else {
        Command::new(dir.join(format!("{script}.sh")))
    };
    c.arg("-o").arg(output);
    // A disc is assembled, not compiled.
    if !dir.join("disc.json").exists() {
        c.args(flags);
    }
    // The script reports its own progress and errors.
    progress::step_beside("building");
    let status = c.status().context("cannot run the build script")?;
    if !status.success() {
        bail!("build failed");
    }
    progress::step("done");
    Ok(())
}
