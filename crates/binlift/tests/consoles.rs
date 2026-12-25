//! Assembles a program for each 6502 console, lifts it, compiles the result and
//! runs it.
//!
//! Expected pixels are worked out by hand from the hardware's documentation.
//! Beyond that, the recompiled program must show exactly what the interpreter
//! does. Needs `clang`; run `cargo build --workspace` first so that the runtime
//! library exists.

use binlift::build::build;
use binlift::{interpret, lift, output, select_transforms};
use lift_6502::asm::assemble;
use lift_analysis::Options;
use lift_runtime::Config;
use std::path::{Path, PathBuf};
use std::process::Command;

macro_rules! guest {
    ($name:literal) => {
        assemble(include_str!(concat!("guest/6502/", $name))).unwrap().1
    };
}

struct Picture {
    width: usize,
    bytes: Vec<u8>,
}

impl Picture {
    fn read(path: &Path) -> Picture {
        let bytes = std::fs::read(path).unwrap();
        let header = String::from_utf8_lossy(&bytes[..15]).into_owned();
        let mut numbers = header.split_ascii_whitespace().skip(1).map(|n| n.parse::<usize>().unwrap());
        let (width, height) = (numbers.next().unwrap(), numbers.next().unwrap());
        Picture { width, bytes: bytes[bytes.len() - width * height * 3..].to_vec() }
    }
    fn at(&self, x: usize, y: usize) -> u32 {
        let p = &self.bytes[(y * self.width + x) * 3..];
        (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32
    }
    /// Start and length of each run of a colour in a row.
    fn runs(&self, y: usize, colour: u32) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = vec![];
        for x in (0..self.width).filter(|&x| self.at(x, y) == colour) {
            match out.last_mut() {
                Some((start, len)) if *start + *len == x => *len += 1,
                _ => out.push((x, 1)),
            }
        }
        out
    }
}

/// The last second of a recording: how often each side swings up.
fn pitch(wav: &[u8]) -> [usize; 2] {
    let samples: Vec<[i16; 2]> = wav[44..]
        .chunks_exact(4)
        .map(|c| [i16::from_le_bytes([c[0], c[1]]), i16::from_le_bytes([c[2], c[3]])])
        .collect();
    let last = &samples[samples.len().checked_sub(48_000).expect("a second of sound")..];
    [0, 1].map(|side| {
        let mut low = false;
        let mut count = 0;
        for s in last {
            if s[side] < -500 {
                low = true;
            } else if s[side] > 500 && low {
                low = false;
                count += 1;
            }
        }
        count
    })
}

struct Guest {
    rom: Vec<u8>,
    dir: PathBuf,
    /// Recompiled without and with all transforms.
    programs: Vec<PathBuf>,
}

impl Guest {
    fn new(name: &str, format: &str, rom: Vec<u8>) -> Guest {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("rom.bin"), &rom).unwrap();
        let mut programs = vec![];
        for undo in ["", "all"] {
            let l = lift(&rom, &Options::default(), &select_transforms(undo).unwrap()).unwrap();
            assert_eq!(l.image.format, format);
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
        Guest { rom, dir, programs }
    }

    /// The sound of a run, which must be the same however the program is run.
    fn listen(&self) -> [usize; 2] {
        let args = ["--headless", "--frames", "90"].map(String::from);
        let wav = self.dir.join("interpreted.wav");
        let config = Config { wav: Some(wav.clone()), ..Config::parse(args.clone()).unwrap() };
        interpret(&self.rom, config).unwrap();
        let expected = std::fs::read(&wav).unwrap();
        for program in &self.programs {
            let wav = program.with_extension("wav");
            assert!(Command::new(program).args(&args).arg("--wav").arg(&wav).status().unwrap().success());
            let got = std::fs::read(&wav).unwrap();
            // Lifted code notices the end of the last frame between blocks,
            // so the recording may stop a little later.
            assert!(got.len().abs_diff(expected.len()) < 4 * 100, "{} and {}", got.len(), expected.len());
            let n = got.len().min(expected.len());
            assert!(got[44..n] == expected[44..n], "{program:?} sounds different");
        }
        pitch(&expected)
    }

    /// The last frame, which must be the same however the program is run.
    fn play(&self, frames: u64, hold: &[&str]) -> Picture {
        let shot = self.dir.join("interpreted.ppm");
        let mut args = vec!["--headless".to_string(), "--frames".into(), frames.to_string()];
        for h in hold {
            args.extend(["--hold".to_string(), h.to_string()]);
        }
        let mut config = Config::parse(args.clone()).unwrap();
        config.screenshot = Some(shot.clone());
        interpret(&self.rom, config).unwrap();
        let expected = Picture::read(&shot);
        for program in &self.programs {
            let shot = program.with_extension("ppm");
            let out =
                Command::new(program).args(&args).args(["--verbose", "--screenshot"]).arg(&shot).output().unwrap();
            let log = String::from_utf8_lossy(&out.stderr).into_owned();
            assert!(out.status.success() && !log.contains("stopped"), "{log}");
            assert!(log.contains(&format!("{frames} frames, 0 instructions interpreted")), "all code was found: {log}");
            let p = Picture::read(&shot);
            if let Some(n) = (0..p.bytes.len()).find(|&n| p.bytes[n] != expected.bytes[n]) {
                panic!("{program:?} differs at {},{}", n / 3 % p.width, n / 3 / p.width);
            }
        }
        expected
    }
}

fn nes(mapper: u8, banks: &[Vec<u8>]) -> Vec<u8> {
    let prg = banks.concat();
    let mut rom = b"NES\x1a".to_vec();
    rom.extend([(prg.len() >> 14) as u8, 0, mapper << 4, 0]);
    rom.resize(16, 0);
    rom.extend(prg);
    rom
}

#[test]
fn nes_banks_sprites_and_scrolling() {
    let mut banks = vec![guest!("nes_bank0.s"), guest!("nes_bank1.s"), vec![0xff; 0x4000], guest!("nes_main.s")];
    banks.iter_mut().for_each(|b| assert_eq!(b.len(), 0x4000));
    let g = Guest::new("nes_uxrom", "NES ROM", nes(2, &banks));
    let p = g.play(30, &[]);
    let white = 0xfffeff;
    let bits = |v: u32| (0..8).map(|n| v >> (7 - n) & 1 != 0).collect::<Vec<_>>();
    for (n, want) in [0x77, 0x33, 0xa5].into_iter().enumerate() {
        let got: Vec<bool> = (0..8).map(|b| p.at(n * 64 + b * 8 + 4, 20) == white).collect();
        assert_eq!(got, bits(want), "result {n}");
    }
    assert_eq!(p.runs(52, 0x4240ff), [(100, 8)], "the sprite, one line below its position");
    assert_eq!(p.runs(84, white), [(37, 8)], "column 5, scrolled by 3 after the hit");
    assert_eq!(p.runs(58, white).iter().map(|r| r.1).sum::<usize>(), 248, "the sprite is in front of the bar");
    assert_eq!(g.play(30, &["a@10"]).runs(52, 0x4240ff), [(140, 8)]);
    assert_eq!(g.play(30, &["2:a@10"]).runs(52, 0x4240ff), [(180, 8)], "player 2");
    assert!(matches!(g.listen(), [440 | 441, 440 | 441]), "{:?}", g.listen());
}

#[test]
fn nes_scanline_interrupt() {
    let g = Guest::new("nes_mmc3", "NES ROM", nes(4, &[guest!("mmc3.s")]));
    let p = g.play(20, &[]);
    assert_eq!(p.at(128, 98), 0x002a88);
    assert_eq!(p.at(128, 104), p.at(128, 200), "changed for good within a few lines");
    assert_ne!(p.at(128, 104), p.at(128, 98));
    // 17 bytes at the rate of 54 cycles per bit repeat 243.7 times a second.
    assert!(matches!(g.listen(), [243 | 244, 243 | 244]), "{:?}", g.listen());
}

#[test]
fn atari2600_kernel() {
    let rom = [guest!("a2600_bank0.s"), guest!("a2600_bank1.s")].concat();
    let g = Guest::new("a2600", "Atari 2600 ROM", rom);
    let p = g.play(10, &[]);
    let colour = |x, y| p.at(x, y);
    let (upper, lower) = (colour(0, 60), colour(0, 160));
    assert_ne!(upper, lower);
    // The strobe ends 44 cycles into the line: 132 clocks, less 68 of blank,
    // plus 5. The picture has two pixels per clock.
    let player = colour(2 * 69, 60);
    assert_eq!(p.runs(60, player), [(138, 16)]);
    // PF1 is only set for the left copy: pixels 16 to 31.
    let field = p.runs(160, colour(40, 160));
    assert_eq!(field, [(32, 32)]);
    // Bank switching gave the decimal sum.
    assert!(lower >> 16 < lower & 0xff, "$86 is blue: {lower:06x}");
    let moved = g.play(10, &["right@3"]).at(138, 60);
    assert_ne!(moved, player);
    let fired = g.play(10, &["2:a@3"]).at(138, 60);
    assert!(fired != player && fired != moved, "player 2");
    assert!(matches!(g.listen(), [490 | 491, 490 | 491]), "{:?}", g.listen());
}

#[test]
fn atari5200_text_and_interrupts() {
    let g = Guest::new("a5200", "Atari 5200 ROM", guest!("a5200.s"));
    let p = g.play(20, &[]);
    let row = |y: usize| 24 + y;
    // "H": strokes in columns 1 and 5, a bar in line 3.
    let ink = p.at(17, row(0));
    assert_eq!(p.runs(row(0), ink)[0], (17, 1));
    assert_eq!(p.runs(row(0), ink)[1], (21, 1));
    assert_eq!(p.runs(row(3), ink)[0], (17, 5));
    let (border, paper) = (p.at(0, row(0)), p.at(60, row(0)));
    assert_eq!(border, 0);
    assert_ne!(paper, ink);
    // The interrupt on the second text line colours all that follows.
    let green = p.at(0, 100);
    assert_ne!(green, 0);
    assert_eq!((p.at(0, row(15)), p.at(0, row(16))), (0, green));
    // Player 0 at clock 100, that is pixel 120.
    let red = p.at(120, 100);
    assert_eq!(p.runs(100, red), [(120, 16)]);
    let moved = g.play(20, &["right@5", "start@8"]);
    assert_eq!(moved.runs(100, moved.at(226, 100)), [(226, 16)], "moved by the stick");
    assert_ne!(moved.at(226, 100), red, "the keypad interrupt changed its colour");
    // The keypad of player 2 is only read while it is selected.
    assert_eq!(g.play(20, &["2:start@8"]).at(120, 100), red);
    assert_ne!(g.play(20, &["2:a@5", "2:start@8"]).at(120, 100), red);
    assert!(matches!(g.listen(), [499 | 500, 499 | 500]), "{:?}", g.listen());
}

#[test]
fn atari7800_display_lists() {
    let g = Guest::new("a7800", "Atari 7800 ROM", guest!("a7800.s"));
    let p = g.play(10, &[]);
    // Four empty zones of 8 lines first. Within a zone, line 7 comes first.
    let top = 32;
    let red = p.at(80, top);
    assert_eq!(p.runs(top, red), [(80, 2), (94, 2)]);
    assert_eq!(p.runs(top + 7, red), [(80, 16)]);
    assert!(p.runs(top + 3, red).is_empty());
    let yellow = p.at(160, top + 15);
    assert_eq!(p.runs(top + 15, yellow), [(160, 8), (176, 8)], "characters with a gap");
    assert_ne!(yellow, red);
    // The zone is fetched during the line above it, and that is when it
    // interrupts.
    assert_eq!(p.at(0, top + 14), 0);
    assert_ne!(p.at(0, top + 15), 0, "the interrupt changed the background");
    assert_ne!(g.play(10, &["b@3"]).at(80, top), red);
    assert_ne!(g.play(10, &["2:b@3"]).at(80, top), red, "player 2");
    assert_eq!(g.play(10, &["2:a@3"]).at(80, top), red);
    assert!(matches!(g.listen(), [490 | 491, 490 | 491]), "{:?}", g.listen());
}
