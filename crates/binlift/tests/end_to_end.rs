//! Builds a real GBA program with the Arm GNU toolchain, lifts it, compiles
//! the result and runs it.
//!
//! The reference for the computational part is the same C code compiled
//! directly for the host, so agreement does not rest on the lifter checking
//! itself. Needs `arm-none-eabi-gcc` and `clang`; run `cargo build` first so
//! that the runtime library exists.

use binlift::build::build;
use binlift::{lift, output, select_transforms};
use lift_analysis::Options;
use std::path::{Path, PathBuf};
use std::process::Command;

fn run(c: &mut Command) -> String {
    let out = c.output().unwrap_or_else(|e| panic!("cannot run {c:?}: {e}"));
    let text = |b: &[u8]| String::from_utf8_lossy(b).replace("\r\n", "\n");
    assert!(out.status.success(), "{c:?} failed:\n{}{}", text(&out.stdout), text(&out.stderr));
    text(&out.stdout)
}

fn guest(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guest").join(file)
}

fn available(tool: &str) -> bool {
    Command::new(tool).arg("--version").output().is_ok()
}

struct Rom {
    dir: PathBuf,
    bytes: Vec<u8>,
    elf: Vec<u8>,
}

fn build_rom(name: &str, flags: &[&str]) -> Rom {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let (elf, bin) = (dir.join("test.elf"), dir.join("test.gba"));
    run(Command::new("arm-none-eabi-gcc")
        .args(["-mcpu=arm7tdmi", "-mthumb-interwork", "-ffreestanding", "-fno-strict-aliasing", "-nostdlib"])
        .args(flags)
        .arg("-T")
        .arg(guest("gba.ld"))
        .args(["start.s", "gba.c", "workload.c"].map(guest))
        .args(["-lgcc", "-o"])
        .arg(&elf));
    run(Command::new("arm-none-eabi-objcopy").args(["-O", "binary"]).args([&elf, &bin]));
    let mut bytes = std::fs::read(&bin).unwrap();
    bytes[0xa0..0xa8].copy_from_slice(b"LIFTTEST");
    bytes[0xb2] = 0x96;
    bytes[0xbd] = lift_gba::header_checksum(&bytes);
    std::fs::write(&bin, &bytes).unwrap();
    Rom { elf: std::fs::read(&elf).unwrap(), dir, bytes }
}

/// Console output and last frame of a run without input.
fn play(program: &Path, dir: &Path) -> (String, Vec<u8>) {
    let (shot, wav) = (dir.join("frame.ppm"), dir.join("sound.wav"));
    let args = ["--headless", "--frames", "200", "--screenshot"];
    let log = run(Command::new(program).args(args).arg(&shot).arg("--wav").arg(&wav));
    check_sound(&wav);
    (log, std::fs::read(shot).unwrap())
}

/// The program plays 439.8 Hz on the left and 4096 Hz on the right.
fn check_sound(wav: &Path) {
    let bytes = std::fs::read(wav).unwrap();
    let last = &bytes[bytes.len() - 4 * 48_000..];
    let pitch = [0, 2].map(|at| {
        let side: Vec<i16> = last.chunks_exact(4).map(|c| i16::from_le_bytes([c[at], c[at + 1]])).collect();
        side.windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count()
    });
    assert!(pitch[0].abs_diff(440) <= 1 && pitch[1].abs_diff(4096) <= 2, "{pitch:?}");
}

fn interpret(rom: &Rom) -> (Vec<String>, u64) {
    let wav = rom.dir.join("interpreted.wav");
    let config =
        lift_runtime::Config { headless: true, frames: Some(200), wav: Some(wav.clone()), ..Default::default() };
    let mut g = gba_runtime::Gba::interpret(&rom.bytes, config).unwrap();
    g.run();
    let result = (g.log.clone(), g.interpreted);
    // The recording is complete once the machine is gone.
    drop(g);
    check_sound(&wav);
    result
}

fn check(name: &str, flags: &[&str], undo: &str) {
    if !available("arm-none-eabi-gcc") || !available("clang") {
        eprintln!("skipped: needs arm-none-eabi-gcc and clang");
        return;
    }
    let rom = build_rom(name, flags);

    let host = rom.dir.join("host").with_extension(std::env::consts::EXE_EXTENSION);
    run(Command::new("clang")
        .args(["-O1", "-w", "-fwrapv"])
        .args(["host.c", "workload.c"].map(guest))
        .arg("-o")
        .arg(&host));
    let mut expected = run(&mut Command::new(&host));
    let mut x = 7u32;
    for _ in 0..100 {
        x = x.wrapping_mul(5).wrapping_add(1);
    }
    let div = (-1000i32 / 7) as u32 ^ ((-1000i32 % 7) as u32) << 16;
    let lz = u32::from_le_bytes(*b"GBA!");
    expected += &format!("in_ram {x:08x}\nbios_div {div:08x}\nlz77 {lz:08x}\n");
    expected += "timer_irq 00000001\nvblank_irq 00000003\ndone 00000001\n";

    let (log, _) = interpret(&rom);
    assert_eq!(log.join("\n") + "\n", expected, "interpreter");

    let options = Options::default();
    let l = lift(&rom.bytes, &options, &select_transforms(undo).unwrap()).unwrap();
    assert!(l.assets.iter().any(|a| a.kind == "lz77" && a.decoded == Some(b"GBA!".repeat(16))), "{:?}", l.assets);
    let out = rom.dir.join("lifted");
    output::write(&l, &out, None).unwrap();
    let exe = rom.dir.join("program").with_extension(std::env::consts::EXE_EXTENSION);
    build(&out, &exe, "1").unwrap();

    let (log, frame) = play(&exe, &rom.dir);
    assert_eq!(log, expected, "lifted");
    // The gradient: black at the origin, x in red.
    let pixel = |x: usize, y: usize| &frame[frame.len() - 3 * (240 * 160 - y * 240 - x)..][..3];
    assert_eq!(pixel(0, 0), [0, 0, 0]);
    assert_eq!(pixel(80, 0), [82, 0, 82]);

    // Nearly everything must really run as lifted code. What remains is the
    // routine in RAM, a hundred iterations of a short loop.
    let mut verbose = Command::new(&exe);
    let e = verbose.args(["--headless", "--frames", "200", "--verbose", "--hold", "a@50"]).output().unwrap();
    let e_text = String::from_utf8_lossy(&e.stderr);
    let interpreted: u64 = e_text.split(", ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
    println!("{name}: {interpreted} instructions interpreted");
    assert!(interpreted < 2000, "{interpreted} instructions were interpreted");
    assert!(String::from_utf8_lossy(&e.stdout).contains("button 00000001"));

    // The ELF the ROM came from lifts too, with names.
    let l = lift(&rom.elf, &options, &[]).unwrap();
    assert!(l.program.functions.values().any(|f| f.name == "workload"));
}

#[test]
fn thumb_o2() {
    check("thumb_o2", &["-mthumb", "-O2"], "");
}
#[test]
fn thumb_o2_all_transforms() {
    check("thumb_o2_undo", &["-mthumb", "-O2"], "all");
}
#[test]
fn thumb_o0() {
    check("thumb_o0", &["-mthumb", "-O0"], "");
}
#[test]
fn thumb_os() {
    check("thumb_os", &["-mthumb", "-Os"], "literal-pools,constants");
}
#[test]
fn arm_o2() {
    check("arm_o2", &["-marm", "-O2"], "");
}
#[test]
fn arm_o3_all_transforms() {
    check("arm_o3_undo", &["-marm", "-O3"], "all");
}
#[test]
fn arm_o0() {
    check("arm_o0", &["-marm", "-O0"], "dead-flags");
}
