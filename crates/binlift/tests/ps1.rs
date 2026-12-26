//! Builds a PlayStation program with rustc's MIPS backend, lifts it from a
//! PS-X EXE and from a disc image, and runs it interpreted and recompiled.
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
  . = 0x80010000;
  .text : { *(.text.start) *(.text .text.*) }
  .rodata : { *(.rodata .rodata.*) }
  .data : { *(.data .data.*) *(.sdata .sdata.*) *(.got) }
  .bss : { *(.sbss .sbss.*) *(.bss .bss.*) *(COMMON) }
  /DISCARD/ : { *(.MIPS.abiflags) *(.reginfo) *(.pdr) *(.eh_frame) }
}
";

/// The program as an ELF file, or `None` without the tools to build it.
fn compile(dir: &Path) -> Option<Vec<u8>> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guest/mips/demo.rs");
    let project = dir.join("guest");
    std::fs::create_dir_all(&project).unwrap();
    let script = project.join("link.ld");
    std::fs::write(&script, LINKER_SCRIPT).unwrap();
    let manifest = format!(
        "[package]\nname = \"demo\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[[bin]]\nname = \"demo\"\npath = {source:?}\n\n\
         [profile.release]\npanic = \"abort\"\nopt-level = 2\n\n[workspace]\n"
    );
    std::fs::write(project.join("Cargo.toml"), manifest).unwrap();
    let out = Command::new(env!("CARGO"))
        .args(["rustc", "--release", "--target", "mipsel-sony-psx", "-Zbuild-std=core", "--manifest-path"])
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
    let built = project.join("target/mipsel-sony-psx/release");
    let elf = ["demo.exe", "demo"].into_iter().map(|n| built.join(n)).find(|p| p.exists()).unwrap();
    Some(std::fs::read(elf).unwrap())
}

fn word(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

/// The loaded parts of an ELF file behind a PS-X EXE header.
fn exe(elf: &[u8]) -> Vec<u8> {
    const BASE: u32 = 0x8001_0000;
    let (entry, headers, count) = (word(elf, 24), word(elf, 28) as usize, word(elf, 44) as u16 as usize);
    let mut body = vec![];
    for h in (0..count).map(|n| headers + 32 * n) {
        let (kind, offset, address, size) = (word(elf, h), word(elf, h + 4), word(elf, h + 12), word(elf, h + 16));
        if kind == 1 && address >= BASE && size > 0 {
            let at = (address - BASE) as usize;
            body.resize(body.len().max(at + size as usize), 0);
            body[at..at + size as usize].copy_from_slice(&elf[offset as usize..][..size as usize]);
        }
    }
    body.resize(body.len().next_multiple_of(2048), 0);
    let mut out = b"PS-X EXE".to_vec();
    out.resize(2048, 0);
    for (at, v) in [(0x10, entry), (0x18, BASE), (0x1c, body.len() as u32), (0x30, 0x801f_fff0)] {
        out[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    out.extend(body);
    out
}

/// A plain disc image with the program, `SYSTEM.CNF` and a data file.
fn disc(exe: &[u8]) -> Vec<u8> {
    const DATA_AT: u32 = 24;
    let cnf = b"BOOT = cdrom:\\DEMO.EXE;1\r\nTCB = 4\r\n".to_vec();
    let data: Vec<u8> = [0x1234_5678u32, 0x9abc_def0].iter().flat_map(|w| w.to_le_bytes()).collect();
    let files: [(&str, u32, &[u8]); 3] =
        [("SYSTEM.CNF;1", 22, &cnf), ("DATA.BIN;1", DATA_AT, &data), ("DEMO.EXE;1", 25, exe)];
    let sectors = 25 + exe.len().div_ceil(2048);
    let mut image = vec![0; sectors * 2048];
    let record = |name: &[u8], at: u32, size: u32| {
        let mut r = vec![0; (33 + name.len()).next_multiple_of(2)];
        r[0] = r.len() as u8;
        r[2..6].copy_from_slice(&at.to_le_bytes());
        r[10..14].copy_from_slice(&size.to_le_bytes());
        r[32] = name.len() as u8;
        r[33..33 + name.len()].copy_from_slice(name);
        r
    };
    let volume = 16 * 2048;
    image[volume..volume + 6].copy_from_slice(b"\x01CD001");
    image[volume + 8..volume + 40].copy_from_slice(b"PLAYSTATION                     ");
    let root = record(&[0], 20, 2048);
    image[volume + 156..volume + 156 + root.len()].copy_from_slice(&root);
    let mut at = 20 * 2048;
    for (name, sector, bytes) in files {
        let r = record(name.as_bytes(), sector, bytes.len() as u32);
        image[at..at + r.len()].copy_from_slice(&r);
        at += r.len();
        let from = sector as usize * 2048;
        image[from..from + bytes.len()].copy_from_slice(bytes);
    }
    image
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
    disc: Option<PathBuf>,
}

impl Guest {
    fn new(name: &str, format: &str, image: Vec<u8>, transforms: &[&str]) -> Guest {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("image.bin");
        std::fs::write(&path, &image).unwrap();
        let mut programs = vec![];
        for undo in transforms {
            let l = lift(&image, &Options::default(), &select_transforms(undo).unwrap()).unwrap();
            assert_eq!(l.image.format, format);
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
        let disc = (format == "PlayStation disc").then_some(path);
        Guest { image, dir, programs, disc }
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
            let mut c = Command::new(program);
            c.args(&args).arg("--verbose").arg("--screenshot").arg(&shot).arg("--wav").arg(&wav);
            if let Some(disc) = &self.disc {
                c.arg("--disc").arg(disc);
            }
            let out = c.output().unwrap();
            let log = String::from_utf8_lossy(&out.stderr).into_owned();
            assert!(out.status.success() && !log.contains("stopped") && !log.contains("not implemented"), "{log}");
            assert!(String::from_utf8_lossy(&out.stdout).starts_with("fib 1597, "), "{out:?}");
            let line = log.lines().find_map(|l| l.strip_prefix("90 frames, ")).expect(&log);
            let interpreted: u64 = line.split_once(' ').unwrap().0.parse().unwrap();
            assert_eq!(interpreted, 0, "all code was found: {log}");
            let p = Picture::read(&shot);
            if let Some(n) = (0..p.0.len()).find(|&n| p.0[n] != expected.0[n]) {
                panic!("{program:?} differs at {},{}", n / 3 % 640 / 2, n / 3 / 640 / 2);
            }
            let got = std::fs::read(&wav).unwrap();
            let n = got.len().min(sound.len());
            assert!(
                got.len().abs_diff(sound.len()) < 4 * 100 && got[44..n] == sound[44..n],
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

fn check(picture: &Picture, disc: [u32; 2]) {
    assert_eq!(picture.row(0), 1597, "recursion");
    // (-200, 100) from 1000 away with H = 500, around (160, 120).
    assert_eq!(picture.row(5), 20 << 16 | 210, "the GTE");
    assert_eq!([picture.row(6), picture.row(7)], disc, "the disc");
    // Unaligned: the word at 1 is 05040302, written to 7.
    let bytes: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 2, 3, 4, 5, 12, 13, 14, 15, 16];
    let at = |n: usize| u32::from_le_bytes(bytes[n..n + 4].try_into().unwrap());
    assert_eq!(picture.row(3), at(6) ^ at(9).rotate_left(8), "unaligned access");
    let (a, b) = (-123_456_789i32, 1234);
    let wide = (a as i64 * b as i64) as u64;
    assert_eq!(picture.row(4), ((a / b) as u32) << 16 ^ (a % b) as u32 ^ (wide >> 32) as u32 ^ wide as u32);
    assert_eq!(picture.at(100, 100), 0xff0000, "the texture");
    assert_eq!(picture.at(104, 100), 0x00ff00);
    assert_eq!(picture.at(132, 105), 0xffff00, "the first rectangle of the list");
    assert_eq!(picture.at(152, 105), 0xff00ff);
    assert_eq!(picture.at(303, 203), 0xffffff, "both interrupt paths ran");
}

#[test]
fn program_and_disc() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ps1");
    let Some(elf) = compile(&dir) else { return };
    let exe = exe(&elf);

    let g = Guest::new("ps1_exe", "PS-X EXE", exe.clone(), &["", "all"]);
    let (p, sound) = g.play(&[]);
    check(&p, [0, 0]);
    assert_eq!(p.at(22, 202), 0x0000ff_u32.swap_bytes() >> 8);
    // 28 samples at 44.1 kHz repeat 1575 times a second.
    assert!((1574..=1576).contains(&pitch(&sound)), "{}", pitch(&sound));
    let (moved, _) = g.play(&["right@60", "2:b@30"]);
    assert_eq!(p.at(22, 202), moved.at(80, 202), "moved right by 2 pixels a frame");
    assert_ne!(moved.at(22, 214), p.at(22, 214), "player 2 pressed cross");

    let g = Guest::new("ps1_disc", "PlayStation disc", disc(&exe), &[""]);
    check(&g.play(&[]).0, [0x1234_5678, 0x9abc_def0]);
}
