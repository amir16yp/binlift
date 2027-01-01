//! Lifts the carts beside this file, builds them and runs them without a
//! window. Needs clang and SDL 2; the browser test also needs Node 24 or newer,
//! a clang for wasm32 and a wasm linker, and is run with `--ignored`.

use std::path::{Path, PathBuf};
use std::process::Command;

fn carts(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/carts").join(name)
}

fn lifted(cart: &str, into: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(into);
    lift_pico8::build::write(&carts(cart), &dir, &[]).unwrap();
    dir
}

fn passed(mut run: Command) -> String {
    let run = run.output().unwrap();
    let out = String::from_utf8_lossy(&run.stdout).into_owned();
    assert!(run.status.success(), "{out}{}", String::from_utf8_lossy(&run.stderr));
    assert!(!out.contains("FAIL") && out.contains("checked "), "{out}");
    out
}

fn native(cart: &str, into: &str) -> String {
    let dir = lifted(cart, into);
    let program = dir.join("program");
    lift_pico8::build::build(&dir, &program, &["-O2".into()], false).unwrap();
    // Saved data stays in the test's own folder, and starts empty.
    let saves = dir.join("saves");
    let _ = std::fs::remove_dir_all(&saves);
    std::fs::create_dir_all(&saves).unwrap();
    let mut run = Command::new(program);
    run.env("P8_FRAMES", "100").env("P8_SAVES", saves).env("P8_MOUSE", "20,30,1").env("P8_TYPE", "ok");
    passed(run)
}

fn web(cart: &str, into: &str) -> String {
    let dir = lifted(cart, into);
    let page = dir.join("web");
    lift_pico8::build::build(&dir, &page, &["-O2".into()], true).unwrap();
    let mut run = Command::new("node");
    run.arg(carts("../web.mjs")).arg(page);
    passed(run)
}

#[test]
fn language() {
    native("language.p8", "language");
}

#[test]
fn features() {
    assert!(native("features.p8", "features").contains("other ok"));
}

#[test]
#[ignore = "needs Node and a WebAssembly toolchain"]
fn browser() {
    web("language.p8", "web-language");
    assert!(web("features.p8", "web-features").contains("other ok"));
}
