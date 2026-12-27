//! Builds a PlayStation 2 program with rustc's MIPS backend, lifts it from an
//! ELF file and from a disc image, and runs it interpreted and recompiled, on
//! the graphics card and without.
//!
//! Needs the `rust-src` component and `clang`; run `cargo build --workspace`
//! first so that the runtime library exists.

use binlift::build::build;
use binlift::{interpret, lift, output, select_transforms};
use lift_analysis::Options;
use lift_runtime::Config;
use std::path::Path;
use std::process::Command;

const LINKER_SCRIPT: &str = "ENTRY(__start)
SECTIONS {
  . = 0x100000;
  .text : { *(.text.start) *(.text .text.*) }
  .rodata : { *(.rodata .rodata.*) }
  .data : { *(.data .data.*) *(.sdata .sdata.*) *(.got) }
  .bss : { *(.sbss .sbss.*) *(.bss .bss.*) *(COMMON) }
  /DISCARD/ : { *(.MIPS.abiflags) *(.reginfo) *(.pdr) *(.eh_frame) }
}
";

/// A MIPS III with the 32-bit ABI and single precision only.
const TARGET: &str = r#"{
  "arch": "mips",
  "cpu": "mips3",
  "data-layout": "e-m:m-p:32:32-i8:8:32-i16:16:32-i64:64-n32-S64",
  "features": "+single-float",
  "linker": "rust-lld",
  "linker-flavor": "gnu-lld",
  "llvm-abiname": "o32",
  "llvm-target": "mipsel-unknown-none",
  "max-atomic-width": 0,
  "panic-strategy": "abort",
  "relocation-model": "static",
  "target-pointer-width": 32
}
"#;

/// The program as an ELF file, or `None` without the tools to build it.
fn compile(dir: &Path) -> Option<Vec<u8>> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guest/mips/ps2.rs");
    let project = dir.join("guest");
    std::fs::create_dir_all(&project).unwrap();
    let script = project.join("link.ld");
    std::fs::write(&script, LINKER_SCRIPT).unwrap();
    let target = project.join("mips-ps2.json");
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
    Some(std::fs::read(project.join("target/mips-ps2/release/demo")).unwrap())
}

/// A disc image with the program and `SYSTEM.CNF`.
fn disc(elf: &[u8]) -> Vec<u8> {
    let cnf = b"BOOT2 = cdrom0:\\DEMO.ELF;1\r\nVER = 1.00\r\n";
    let files: [(&str, u32, &[u8]); 2] = [("SYSTEM.CNF;1", 19, cnf), ("DEMO.ELF;1", 20, elf)];
    let mut image = vec![0; (20 + elf.len().div_ceil(2048)) * 2048];
    let record = |name: &[u8], sector: u32, size: u32| {
        let mut r = vec![0; (33 + name.len()).next_multiple_of(2)];
        r[0] = r.len() as u8;
        r[2..6].copy_from_slice(&sector.to_le_bytes());
        r[10..14].copy_from_slice(&size.to_le_bytes());
        r[32] = name.len() as u8;
        r[33..33 + name.len()].copy_from_slice(name);
        r
    };
    let volume = &mut image[16 * 2048..];
    volume[..6].copy_from_slice(b"\x01CD001");
    volume[8..19].copy_from_slice(b"PLAYSTATION");
    volume[156..190].copy_from_slice(&record(&[0], 18, 2048));
    let mut at = 18 * 2048;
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
        Picture(bytes[bytes.len() - 640 * 448 * 3..].to_vec())
    }
    fn at(&self, x: usize, y: usize) -> u32 {
        let p = &self.0[(y * 640 + x) * 3..];
        (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32
    }
    fn row(&self, row: usize) -> u32 {
        (0..32).fold(0, |v, bit| v << 1 | (self.at(10 + bit * 8, 10 + row * 8) == 0xffffff) as u32)
    }
}

fn parallel() -> u32 {
    // paddh wraps in each half word.
    let add = |a: u64, b: u64| {
        (0..4).fold(0u64, |v, n| v | (((a >> (16 * n)) as u16).wrapping_add((b >> (16 * n)) as u16) as u64) << (16 * n))
    };
    let x = add(0x0004_0003_0002_0001, 0x7fff_0030_0020_0010);
    let y = add(0x0008_0007_0006_0005, 0x0080_0070_0060_0050);
    (x ^ x >> 32 ^ y.rotate_left(5) ^ y >> 32) as u32
}

fn check(p: &Picture) {
    assert_eq!(p.row(0), 1597, "recursion");
    let bytes = [1u8, 2, 3, 4, 5, 6, 7, 2, 3, 4, 5, 12, 13, 14, 15, 16];
    let word = |n: usize| u32::from_le_bytes(bytes[n..n + 4].try_into().unwrap());
    assert_eq!(p.row(1), word(4) ^ word(8).rotate_left(8), "unaligned access");
    assert_eq!(p.row(2), parallel(), "parallel instructions");
    let sums = [11.5f32, 22.0, 33.0, 44.0].map(f32::to_bits);
    assert_eq!(p.row(3), sums.iter().fold(0u32, |all, &w| all.rotate_left(7) ^ w), "vector unit");
    let sum = (1..=20).fold(0.0f32, |s, i| s + 16.0 / i as f32);
    assert!(p.row(4).abs_diff((sum * 1000.0) as u32) <= 1, "floating point: {}", p.row(4));
    let product = 123_456u64 * 789_012;
    let doubled = ((product << 32) + (product >> 32)).wrapping_mul(2);
    assert_eq!(p.row(5), (doubled as u32).wrapping_add((doubled >> 32) as u32), "second multiplier, 64 bits");
    assert_eq!(p.row(6), 3, "interrupts and semaphores");
    assert_eq!(p.row(7), 123456, "threads and alarms");
    assert_eq!(p.row(8), 5.0f32.to_bits(), "a microprogram of VU1");
    assert_eq!(p.at(568, 208), 0xff00ff, "a packet that VU1 sends");
    assert_eq!(p.row(9), 0x8082_8282, "a macroblock through the image unit");

    assert_eq!(p.at(402, 202), 0x00ff00, "the near square");
    assert_eq!(p.at(420, 220), 0x00ff00, "depth test");
    assert_eq!(p.at(440, 240), 0x0000ff, "the far square");
    assert_eq!(p.at(202, 202), 0xff0000, "texture");
    assert_eq!(p.at(210, 202), 0x00ff00);
    assert_eq!(p.at(202, 210), 0x00ff00);
    assert_eq!(p.at(508, 208), 0xffff00, "chain of DMA tags");
    assert_ne!(p.at(130, 340), 0, "triangles");
    assert_eq!(p.at(90, 340), 0);
}

fn close(a: &Picture, b: &Picture, what: &str) {
    // The graphics card may round a gradient the other way.
    if let Some(n) = (0..a.0.len()).find(|&n| a.0[n].abs_diff(b.0[n]) > 1) {
        panic!("{what} differs at {},{}", n / 3 % 640, n / 3 / 640);
    }
}

#[test]
fn program() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ps2");
    let Some(elf) = compile(&dir) else { return };
    let args = ["--headless", "--frames", "30"].map(String::from);
    let mut expected: Option<Picture> = None;
    for (name, image, format) in
        [("elf", elf.clone(), "PlayStation 2 ELF"), ("disc", disc(&elf), "PlayStation 2 disc")]
    {
        let shot = dir.join(format!("{name}.ppm"));
        for software in [true, false] {
            let mut config = Config::parse(args.clone()).unwrap();
            (config.screenshot, config.software) = (Some(shot.clone()), software);
            interpret(&image, config).unwrap();
            let p = Picture::read(&shot);
            check(&p);
            close(expected.get_or_insert(Picture(p.0.clone())), &p, "interpreted");
        }
        let l = lift(&image, &Options::default(), &select_transforms("all").unwrap()).unwrap();
        assert_eq!(l.image.format, format);
        if Command::new("clang").arg("--version").output().is_err() {
            eprintln!("only interpreted: needs clang");
            continue;
        }
        let out = dir.join(format!("lifted-{name}"));
        output::write(&l, &out, None).unwrap();
        let exe = dir.join(format!("program-{name}")).with_extension(std::env::consts::EXE_EXTENSION);
        build(&out, &exe, "1").unwrap();
        for software in [true, false] {
            let shot = exe.with_extension("ppm");
            let mut c = Command::new(&exe);
            c.args(&args).arg("--verbose").arg("--screenshot").arg(&shot);
            if software {
                c.arg("--software");
            }
            let out = c.output().unwrap();
            let log = String::from_utf8_lossy(&out.stderr);
            assert!(out.status.success() && !log.contains("stopped") && !log.contains("not supported"), "{log}");
            assert!(log.contains(" 0 instructions interpreted"), "all code was found: {log}");
            assert!(!log.contains("parsing error"), "the shader loads: {log}");
            let p = Picture::read(&shot);
            close(expected.as_ref().unwrap(), &p, "recompiled");
        }
    }
}
