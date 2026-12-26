//! Builds a Nintendo 64 program with rustc's MIPS backend, lifts it from a
//! cartridge image, and runs it interpreted and recompiled.
//!
//! Needs the `rust-src` component and `clang`; run `cargo build --workspace`
//! first so that the runtime library exists.

use binlift::build::build;
use binlift::{interpret, lift, output, select_transforms};
use lift_analysis::Options;
use lift_runtime::Config;
use std::path::{Path, PathBuf};
use std::process::Command;

const LINKER_SCRIPT: &str = "ENTRY(__start)
SECTIONS {
  . = 0x80000400;
  .text : { *(.text.start) *(.text .text.*) }
  .rodata : { *(.rodata .rodata.*) }
  .data : { *(.data .data.*) *(.sdata .sdata.*) *(.got) }
  .bss : { *(.sbss .sbss.*) *(.bss .bss.*) *(COMMON) }
  /DISCARD/ : { *(.MIPS.abiflags) *(.reginfo) *(.pdr) *(.eh_frame) }
}
";

/// A MIPS III with the 32-bit ABI, most significant byte first.
const TARGET: &str = r#"{
  "arch": "mips",
  "cpu": "mips3",
  "data-layout": "E-m:m-p:32:32-i8:8:32-i16:16:32-i64:64-n32-S64",
  "linker": "rust-lld",
  "linker-flavor": "gnu-lld",
  "llvm-abiname": "o32",
  "llvm-target": "mips-unknown-none",
  "max-atomic-width": 0,
  "panic-strategy": "abort",
  "relocation-model": "static",
  "target-endian": "big",
  "target-pointer-width": 32
}
"#;

/// The program as an ELF file, or `None` without the tools to build it.
fn compile(dir: &Path) -> Option<Vec<u8>> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guest/mips/n64.rs");
    let project = dir.join("guest");
    std::fs::create_dir_all(&project).unwrap();
    let script = project.join("link.ld");
    std::fs::write(&script, LINKER_SCRIPT).unwrap();
    let target = project.join("mips-n64.json");
    std::fs::write(&target, TARGET).unwrap();
    let manifest = format!(
        "[package]\nname = \"demo\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[[bin]]\nname = \"demo\"\npath = {source:?}\n\n\
         [profile.release]\npanic = \"abort\"\nopt-level = 2\n\n[workspace]\n"
    );
    std::fs::write(project.join("Cargo.toml"), manifest).unwrap();
    let out = Command::new(env!("CARGO"))
        .args(["rustc", "--release", "-Zjson-target-spec", "-Zbuild-std=core", "--target"])
        .arg(&target)
        .arg("--manifest-path")
        .arg(project.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(project.join("target"))
        .args(["--", "-Clink-arg=--oformat=elf"])
        .arg(format!("-Clink-arg=-T{}", script.display()))
        .env("RUSTC_BOOTSTRAP", "1")
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .output()
        .unwrap();
    if !out.status.success() {
        let log = String::from_utf8_lossy(&out.stderr);
        assert!(log.contains("rust-src") || log.contains("Cargo.lock"), "the guest does not build:\n{log}");
        eprintln!("skipped: needs the rust-src component");
        return None;
    }
    Some(std::fs::read(project.join("target/mips-n64/release/demo")).unwrap())
}

fn word(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(b[at..at + 4].try_into().unwrap())
}

/// A cartridge with the loaded parts of an ELF file, and data after the
/// megabyte that the boot code copies.
fn rom(elf: &[u8]) -> Vec<u8> {
    const BASE: u32 = 0x8000_0400;
    let half = |at: usize| u16::from_be_bytes(elf[at..at + 2].try_into().unwrap()) as usize;
    let (entry, headers, count) = (word(elf, 24), word(elf, 28) as usize, half(44));
    let mut out = vec![0; 0x10_1008];
    for h in (0..count).map(|n| headers + 32 * n) {
        let (kind, offset, address, size) = (word(elf, h), word(elf, h + 4), word(elf, h + 12), word(elf, h + 16));
        if kind == 1 && address >= BASE && size > 0 {
            let at = 0x1000 + (address - BASE) as usize;
            out[at..at + size as usize].copy_from_slice(&elf[offset as usize..][..size as usize]);
        }
    }
    out[..4].copy_from_slice(&0x8037_1240u32.to_be_bytes());
    out[8..12].copy_from_slice(&entry.to_be_bytes());
    out[0x20..0x24].copy_from_slice(b"DEMO");
    out[0x10_1000..0x10_1004].copy_from_slice(&0x1234_5678u32.to_be_bytes());
    out
}

struct Picture(Vec<u8>);

impl Picture {
    fn read(path: &Path) -> Picture {
        let bytes = std::fs::read(path).unwrap();
        Picture(bytes[bytes.len() - 640 * 480 * 3..].to_vec())
    }
    /// A pixel of the guest's picture of 320 by 240, shown twice as large.
    fn at(&self, x: usize, y: usize) -> u32 {
        let p = &self.0[(y * 2 * 640 + x * 2) * 3..];
        (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32
    }
    fn row(&self, row: usize) -> u32 {
        (0..32).fold(0, |v, bit| v << 1 | (self.at(10 + bit * 8, 10 + row * 8) == 0xffffff) as u32)
    }
}

struct Guest {
    image: Vec<u8>,
    dir: PathBuf,
    programs: Vec<PathBuf>,
}

impl Guest {
    fn new(dir: &Path, image: Vec<u8>) -> Guest {
        let mut programs = vec![];
        for undo in ["", "all"] {
            let l = lift(&image, &Options::default(), &select_transforms(undo).unwrap()).unwrap();
            assert_eq!(l.image.format, "Nintendo 64 ROM");
            assert!(!l.program.jump_tables.is_empty(), "the switch is a jump table");
            if Command::new("clang").arg("--version").output().is_err() {
                eprintln!("only interpreted: needs clang");
                break;
            }
            let out = dir.join(format!("lifted{undo}"));
            output::write(&l, &out, None).unwrap();
            let exe = dir.join(format!("program{undo}")).with_extension(std::env::consts::EXE_EXTENSION);
            build(&out, &exe, "1").unwrap();
            programs.push(exe);
        }
        Guest { image, dir: dir.to_path_buf(), programs }
    }

    /// The last frame and the sound, which must be the same however the program
    /// is run.
    fn play(&self, hold: &[&str]) -> (Picture, Vec<u8>) {
        let shot = self.dir.join("interpreted.ppm");
        let wav = self.dir.join("interpreted.wav");
        let mut args = vec!["--headless".to_string(), "--frames".into(), "90".into()];
        for h in hold {
            args.extend(["--hold".to_string(), h.to_string()]);
        }
        let mut config = Config::parse(args.clone()).unwrap();
        (config.screenshot, config.wav) = (Some(shot.clone()), Some(wav.clone()));
        interpret(&self.image, config).unwrap();
        let (expected, sound) = (Picture::read(&shot), std::fs::read(&wav).unwrap());
        for program in &self.programs {
            let shot = program.with_extension("ppm");
            let wav = program.with_extension("wav");
            let _ = std::fs::remove_file(program.with_extension("sav"));
            let mut c = Command::new(program);
            c.args(&args).arg("--verbose").arg("--screenshot").arg(&shot).arg("--wav").arg(&wav);
            let out = c.output().unwrap();
            let log = String::from_utf8_lossy(&out.stderr).into_owned();
            assert!(out.status.success() && !log.contains("stopped") && !log.contains("RSP"), "{log}");
            // Only the jump at the exception vector, which the program writes
            // while it runs, is not lifted.
            let missed: Vec<_> = log.lines().filter_map(|l| l.split_once(" from 0x")).collect();
            assert!(missed.iter().all(|m| m.1 == "80000180"), "all code was found: {log}");
            let p = Picture::read(&shot);
            if let Some(n) = (0..p.0.len()).find(|&n| p.0[n] != expected.0[n]) {
                panic!("{program:?} differs at {},{}", n / 3 % 640 / 2, n / 3 / 640 / 2);
            }
            let got = std::fs::read(&wav).unwrap();
            let n = got.len().min(sound.len());
            assert!(
                got.len().abs_diff(sound.len()) < 4 * 1000 && got[44..n] == sound[44..n],
                "{program:?} sounds different"
            );
        }
        (expected, sound)
    }
}

/// How often the last second of a recording swings up.
fn pitch(wav: &[u8]) -> usize {
    let left: Vec<i16> = wav[44..].chunks_exact(4).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
    let mut low = false;
    let mut count = 0;
    for &s in &left[left.len() - 48_000..] {
        if s < -500 {
            low = true;
        } else if s > 500 && low {
            low = false;
            count += 1;
        }
    }
    count
}

fn unaligned() -> u32 {
    // The word at 1 is 02030405, written to 7.
    let bytes: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 2, 3, 4, 5, 12, 13, 14, 15, 16];
    let at = |n: usize| u32::from_be_bytes(bytes[n..n + 4].try_into().unwrap());
    at(6) ^ at(9).rotate_left(8)
}

fn doublewords(a: u64, b: u64) -> u32 {
    let mut data = [0x11u8, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0, 0, 0, 0];
    let x = (a << 32).wrapping_add(b);
    let p = x as u128 * x as u128;
    let v = (p as u64).wrapping_add((p >> 64) as u64);
    let v = (v / 1_000_003 + v % 1_000_003).wrapping_add(u64::from_be_bytes(data[3..11].try_into().unwrap()));
    data[5..13].copy_from_slice(&v.to_be_bytes());
    let half = |n: usize| u64::from_be_bytes(data[n..n + 8].try_into().unwrap());
    let v = half(0) ^ half(8);
    (v >> 32) as u32 ^ (v as u32).rotate_left(5)
}

fn floating(n: u32) -> u32 {
    let (mut single, mut wide) = (0.0f32, 1.0f64);
    for i in 1..=n {
        single += 1.0 / i as f32;
        wide = wide * 1.5 - (i as f64) / 7.0;
    }
    let v = (single * 100000.0) as i32 as u32 ^ wide as i32 as u32;
    v ^ if wide < 0.0 { 0x8000_0000 } else { 0 }
}

/// What the microcode computes: `x + x` and `x * x[1]`, added, all saturating.
fn vectors() -> u32 {
    let x: [i16; 8] = [100, 200, -300, 400, 20000, -20000, 7, -8];
    let v = x.map(|a| a.saturating_add(a).saturating_add((a as i32 * x[1] as i32).clamp(-32768, 32767) as i16));
    (0..4).fold(0, |all, n| {
        let word = (v[2 * n] as u16 as u32) << 16 | v[2 * n + 1] as u16 as u32;
        all ^ word.rotate_left(3 * n as u32)
    })
}

fn check(picture: &Picture) {
    assert_eq!(picture.row(10), vectors(), "the signal processor");
    assert_eq!(picture.at(232, 202), 0x0000ff, "the triangle");
    assert_eq!(picture.at(230, 219), 0x0000ff);
    assert_ne!(picture.at(232, 219), 0x0000ff);
    assert_eq!(picture.row(0), 1597, "recursion");
    assert_eq!(picture.row(3), unaligned(), "unaligned access");
    let (a, b) = (-123_456_789i32, 1234);
    let wide = (a as i64 * b as i64) as u64;
    assert_eq!(picture.row(4), ((a / b) as u32) << 16 ^ (a % b) as u32 ^ (wide >> 32) as u32 ^ wide as u32);
    assert_eq!(picture.row(5), doublewords(0x0012_3456, 0x789a_bcde), "64-bit instructions");
    assert_eq!(picture.row(6), floating(20), "floating point");
    assert_eq!(picture.row(7), 0x1234_5678, "cartridge DMA");
    assert_eq!(picture.row(8), 0xcafe_f00d, "EEPROM");
    assert_eq!(picture.row(9), 0x600d_cafe, "TLB");
    assert_eq!(picture.at(200, 200), 0x00ff00, "the filled rectangle");
    assert_eq!(picture.at(209, 207), 0x00ff00);
    assert_ne!(picture.at(210, 207), 0x00ff00);
    assert_eq!(picture.at(303, 203), 0xffffff, "interrupts and exceptions");
}

#[test]
fn cartridge() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("n64");
    let Some(elf) = compile(&dir) else { return };
    let g = Guest::new(&dir, rom(&elf));
    let (p, sound) = g.play(&[]);
    check(&p);
    assert_eq!(p.at(22, 222), 0x0000ff, "the square");
    assert!((998..=1002).contains(&pitch(&sound)), "{}", pitch(&sound));
    let (moved, _) = g.play(&["right@60", "a@30"]);
    assert_eq!(moved.at(82, 222), 0x00ff00, "moved by 2 pixels a frame, with A held");
}
