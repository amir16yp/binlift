//! Makes an output directory buildable on its own, and builds it.
//!
//! The directory gets a copy of the runtime library and a build script that
//! needs nothing but clang. `binlift build` runs that same script.

use anyhow::{bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const BUILD_PS1: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/build.ps1"));
const BUILD_CMD: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/build.cmd"));
const BUILD_SH: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/build.sh"));

/// What the Rust standard library, minifb and gilrs need from the system.
pub(crate) fn system_libraries() -> &'static str {
    if cfg!(all(windows, target_env = "msvc")) {
        // Rust uses the DLL C runtime, so clang must not add the static one.
        "\"-Wl,-nodefaultlib:libcmt\" -lmsvcrt -lkernel32 -lntdll -lsynchronization -luserenv -lws2_32 -ldbghelp -luser32 -lgdi32 -lwinmm"
    } else if cfg!(target_os = "macos") {
        "-framework Cocoa -framework Metal -framework MetalKit -framework Carbon -framework IOKit -framework CoreFoundation"
    } else {
        "-lpthread -ldl -lm -lX11 -lXcursor -lxkbcommon -lwayland-client -lwayland-cursor -ludev"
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

/// Copy a runtime library into the output directory and return its file name.
fn add_runtime(dir: &Path, from: &Path, file: &str) -> Result<()> {
    fs::create_dir_all(dir.join("runtime"))?;
    fs::copy(from, dir.join("runtime").join(file)).with_context(|| format!("cannot copy {}", from.display()))?;
    Ok(())
}

/// What differs between the build scripts of the kinds of program.
struct Script<'a> {
    program: &'a str,
    runtime: &'a str,
    /// Flags every build needs, each as `, "flag"`.
    fixed: &'a str,
    /// Sources besides the lifted code.
    data: &'a str,
    link: &'a str,
}

impl Script<'_> {
    fn fill(&self, template: &str) -> String {
        template
            .replace("@FIXED@", self.fixed)
            .replace("@DATA@", self.data)
            .replace("@LINK@", self.link)
            .replace("@NAME@", self.program)
            .replace("@RUNTIME@", self.runtime)
            .replace("@LIBS@", system_libraries())
    }

    fn write_windows(&self, dir: &Path) -> Result<()> {
        fs::write(dir.join("build.ps1"), self.fill(BUILD_PS1))?;
        fs::write(dir.join("build.cmd"), BUILD_CMD)?;
        Ok(())
    }
}

const LINK: &str = r#"& $clang "@$rsp" -Wno-unused-command-line-argument "@$list" -o $output @LIBS@"#;

/// Add the runtime library `name` and the build scripts. `program` names the
/// executable to build; `custom` replaces the bundled runtime.
pub fn install(dir: &Path, name: &str, program: &str, custom: Option<&Path>) -> Result<()> {
    let file = if cfg!(target_env = "msvc") { format!("{name}.lib") } else { format!("lib{name}.a") };
    let from = match custom {
        Some(p) => p.to_path_buf(),
        None => find_runtime(&file)?,
    };
    add_runtime(dir, &from, &file)?;

    let script = Script { program, runtime: &file, fixed: "", data: r#", "$root\data.c""#, link: LINK };
    // The runtime is specific to this system, and so is the script.
    if cfg!(windows) {
        script.write_windows(dir)?;
    } else {
        let path = dir.join("build.sh");
        fs::write(&path, script.fill(BUILD_SH))?;
        #[cfg(unix)]
        fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    }
    Ok(())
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
    add_runtime(dir, &from, RUNTIME)?;
    // Lifted code runs on a stack the thread block does not describe, so it
    // must not be probed.
    let fixed = format!(r#", "--target={target}", "-mno-stack-arg-probe""#);
    // The entry point of a DLL is `stdcall`, which 32-bit names show.
    let main = if wide { "DllMain" } else { "_DllMain@12" };
    let link = format!(
        r#"$output = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($output)
$dll = Join-Path (Split-Path -Parent $output) "{dll}"
& $clang "@$rsp" -Wno-unused-command-line-argument "@$list" -shared -o $dll "-Wl,/implib:$obj\lifted.lib" "-Wl,/export:bl_anchor" "-Wl,/include:{main}" @LIBS@
if ($LASTEXITCODE -eq 0) {{ Copy-Item -LiteralPath "$root\image\@NAME@.exe" -Destination $output -Force }}"#
    );
    Script { program, runtime: RUNTIME, fixed: &fixed, data: "", link: &link }.write_windows(dir)
}
/// Run the build script of an output directory.
pub fn build(dir: &Path, output: &Path, opt_level: &str) -> Result<()> {
    let output = std::path::absolute(output)?;
    let dir = std::path::absolute(dir)?;
    let mut c = if cfg!(windows) {
        let mut c = Command::new("powershell");
        c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(dir.join("build.ps1"));
        c
    } else {
        Command::new(dir.join("build.sh"))
    };
    c.arg("-o").arg(output);
    // A disc is assembled, not compiled.
    if !dir.join("disc.json").exists() {
        c.arg(format!("-O{opt_level}"));
    }
    let out = c.output().context("cannot run the build script")?;
    if !out.status.success() {
        bail!("build failed:\n{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }
    Ok(())
}
