//! Lifts a program, builds it and compares what it prints with what the JVM does.

use std::path::Path;
use std::process::Command;

#[test]
fn prints_as_the_jvm_does() {
    let found = |tool| Command::new(tool).arg("--version").output().is_ok_and(|o| o.status.success());
    if !cfg!(target_os = "macos") || !["javac", "java", "clang"].into_iter().all(found) {
        eprintln!("skipped: needs macOS, a JDK and clang");
        return;
    }
    // The language; then threads, the library, files and sockets.
    for program in ["Main", "Libraries", "Extras"] {
        compare(program, None);
    }
    // Methods written in C: loaded from a library, then linked in.
    compare("Natives", Some(false));
    compare("Natives", Some(true));
}

fn compare(name: &str, natives: Option<bool>) {
    let linked = natives == Some(true);
    let dir = std::env::temp_dir().join(format!("lift-jvm-{name}-{linked}-{}", std::process::id()));
    let classes = dir.join("classes");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/programs/{name}.java"));
    assert!(Command::new("javac").arg("-d").arg(&classes).arg(source).status().unwrap().success());
    let mut sources = vec![];
    if natives.is_some() {
        let c = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/programs/{name}.c"));
        let home = Command::new("/usr/libexec/java_home").output().unwrap().stdout;
        let include = Path::new(String::from_utf8(home).unwrap().trim()).join("include");
        let mut clang = Command::new("clang");
        clang.arg("-shared").arg("-o").arg(dir.join("libnatives.dylib")).arg("-I").arg(&include);
        assert!(clang.arg("-I").arg(include.join("darwin")).arg(&c).status().unwrap().success());
        if linked {
            sources.push(c);
        }
    }
    let mut java = Command::new("java");
    java.arg(format!("-Djava.library.path={}", dir.display()));
    let java = java.arg("-cp").arg(&classes).arg(name).current_dir(&dir).output().unwrap();

    let lifted = dir.join("lifted");
    lift_jvm::build::write(&classes.join(format!("{name}.class")), &lifted, None, &[], &sources).unwrap();
    let program = dir.join("program");
    lift_jvm::build::build(&lifted, &program, &["-O1".into()], false).unwrap();
    if linked {
        std::fs::remove_file(dir.join("libnatives.dylib")).unwrap();
    }
    let native = Command::new(&program).current_dir(&dir).output().unwrap();

    assert_eq!(String::from_utf8_lossy(&native.stdout), String::from_utf8_lossy(&java.stdout));
    assert!(native.status.success());
    std::fs::remove_dir_all(dir).unwrap();
}
