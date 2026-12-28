//! Every replacement file compiles, and what the files declare is in them.

use lift_winapi::{macos::MACOS, Kind, Port, System};
use std::collections::BTreeSet;
use std::process::Command;

fn check(system: &'static System, cpu: &'static str, arch: &str) {
    let port = Port { system, families: system.families.iter().collect(), cpu, identity: "test".into(), libraries: vec![] };
    let dir = std::env::temp_dir().join(format!("binlift-support-{}-{arch}-{}", std::process::id(), system.wide));
    std::fs::create_dir_all(&dir).unwrap();
    let files = port.support();
    for (name, text) in &files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let mut defined = BTreeSet::new();
    let mut failed = Vec::new();
    let mut twice = Vec::new();
    let mut wanted = BTreeSet::new();
    for (name, _) in files.iter().filter(|(n, _)| !n.ends_with(".h") && n != "d3d9_core.h") {
        let object = dir.join(format!("{name}.o"));
        let mut clang = Command::new("clang");
        clang.args(["-arch", arch, "-O0", "-c", "-w", "-Werror=implicit-function-declaration"]);
        let out = clang.arg(dir.join(name)).arg("-o").arg(&object).output().unwrap();
        if !out.status.success() {
            let text = String::from_utf8_lossy(&out.stderr);
            failed.push(format!("{name}:\n{}", text.lines().take(30).collect::<Vec<_>>().join("\n")));
            continue;
        }
        let undefined = Command::new("nm").args(["-ju"]).arg(&object).output().unwrap();
        wanted.extend(String::from_utf8_lossy(&undefined.stdout).lines().map(|s| s.trim_start_matches('_').to_string()));
        let symbols = Command::new("nm").args(["-gjU", "--no-weak"]).arg(&object).output().unwrap();
        for s in String::from_utf8_lossy(&symbols.stdout).lines() {
            // Tentative and weak ones may be in several.
            if !defined.insert(s.trim_start_matches('_').to_string()) {
                twice.push(format!("{s} is defined twice, the second time in {name}"));
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    assert!(twice.is_empty(), "{}", twice.join("\n"));
    // What the files take from each other has to be in one of them, or in the
    // tables that are made for each program.
    let ours = |s: &str| ["x_", "w_", "crt_", "gp_", "bl_", "text.", "dialogs.", "stdio."].iter().any(|p| s.starts_with(p));
    // `bl_program` comes with the lifted code.
    let unresolved: Vec<_> = wanted.iter().filter(|s| ours(s) && !defined.contains(*s) && *s != "bl_program").collect();
    assert!(unresolved.is_empty(), "nothing defines {unresolved:?}");
    let mut missing = Vec::new();
    for a in system.families.iter().flat_map(|f| f.apis()) {
        if let Kind::Call { host, .. } = &a.kind {
            // Those with a dot are the families' own; others may be the C library's.
            if (host.contains('.') || host.starts_with("crt_") || host.starts_with("gp_") || host.starts_with("w_") || host.starts_with("x_")) && !defined.contains(host.as_str()) {
                missing.push(format!("{} needs {host}", a.name));
            }
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore)]
fn support_compiles() {
    for (cpu, arch) in [("aarch64", "arm64"), ("x86_64", "x86_64")] {
        check(&MACOS, cpu, arch);
        check(MACOS.narrow.unwrap(), cpu, arch);
    }
}
