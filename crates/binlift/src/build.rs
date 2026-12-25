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

/// What the Rust standard library and minifb need from the system.
fn system_libraries() -> &'static str {
    if cfg!(all(windows, target_env = "msvc")) {
        // Rust uses the DLL C runtime, so clang must not add the static one.
        "\"-Wl,-nodefaultlib:libcmt\" -lmsvcrt -lkernel32 -lntdll -lsynchronization -luserenv -lws2_32 -ldbghelp -luser32 -lgdi32 -lwinmm"
    } else if cfg!(target_os = "macos") {
        "-framework Cocoa -framework Metal -framework MetalKit -framework Carbon"
    } else {
        "-lpthread -ldl -lm -lX11 -lXcursor -lxkbcommon -lwayland-client -lwayland-cursor"
    }
}

fn find_runtime(file: &str) -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    // Test binaries sit several levels below the profile directory, and how
    // many depends on the Cargo version.
    exe.ancestors()
        .skip(1)
        .map(|d| d.join(file))
        .find(|p| p.exists())
        .with_context(|| format!("{file} not found; run `cargo build --workspace` or pass --runtime"))
}

/// Add the runtime library `name` and the build scripts. `program` names the
/// executable to build; `custom` replaces the bundled runtime.
pub fn install(dir: &Path, name: &str, program: &str, custom: Option<&Path>) -> Result<()> {
    let file = if cfg!(target_env = "msvc") { format!("{name}.lib") } else { format!("lib{name}.a") };
    let from = match custom {
        Some(p) => p.to_path_buf(),
        None => find_runtime(&file)?,
    };
    fs::create_dir_all(dir.join("runtime"))?;
    fs::copy(&from, dir.join("runtime").join(&file)).with_context(|| format!("cannot copy {}", from.display()))?;

    let fill = |template: &str| {
        template.replace("@NAME@", program).replace("@RUNTIME@", &file).replace("@LIBS@", system_libraries())
    };
    // The runtime is specific to this system, and so is the script.
    if cfg!(windows) {
        fs::write(dir.join("build.ps1"), fill(BUILD_PS1))?;
        fs::write(dir.join("build.cmd"), BUILD_CMD)?;
    } else {
        let path = dir.join("build.sh");
        fs::write(&path, fill(BUILD_SH))?;
        #[cfg(unix)]
        fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    }
    Ok(())
}

/// Run the build script of an output directory.
pub fn build(dir: &Path, output: &Path, opt_level: &str) -> Result<()> {
    let output = std::path::absolute(output)?;
    let dir = std::path::absolute(dir)?;
    let mut c = if cfg!(windows) {
        let mut c = Command::new("powershell");
        c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(dir.join("build.ps1"));
        c.arg("-Output").arg(output).args(["-Opt", opt_level]);
        c
    } else {
        let mut c = Command::new(dir.join("build.sh"));
        c.arg(output).arg(opt_level);
        c
    };
    let out = c.output().context("cannot run the build script")?;
    if !out.status.success() {
        bail!("build failed:\n{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }
    Ok(())
}
