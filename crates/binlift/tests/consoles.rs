//! Assembles a program for each 6502 console, lifts it, compiles the result and
//! runs it.
//!
//! Expected pixels are worked out by hand from the hardware's documentation.
//! Beyond that, the recompiled program must show exactly what the interpreter
//! does. Needs `clang`; run `cargo build --workspace` first so that the runtime
//! library exists.

use binlift::build::build;
use binlift::{interpret, lift, output, select_transforms};
use lift_6502::asm::{assemble, assemble_for};
use lift_6502::{HUC6280, WDC65SC02};
use lift_analysis::Options;
use lift_runtime::Config;
use std::path::{Path, PathBuf};
use std::process::Command;

macro_rules! guest_for {
    ($cpu:expr, $name:literal) => {
        assemble_for($cpu, include_str!(concat!("guest/6502/", $name))).unwrap().1
    };
}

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
    /// How many instructions may be interpreted.
    interpreted: u64,
    /// More arguments for the runtime.
    options: Vec<String>,
    /// Whether each program keeps what it saves.
    saves: bool,
}

impl Guest {
    fn new(name: &str, format: &str, rom: Vec<u8>) -> Guest {
        Guest::with(name, format, rom, &Options::default())
    }

    fn with(name: &str, format: &str, rom: Vec<u8>, options: &Options) -> Guest {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("rom.bin"), &rom).unwrap();
        let mut programs = vec![];
        for undo in ["", "all"] {
            let l = lift(&rom, options, &select_transforms(undo).unwrap()).unwrap();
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
        Guest { rom, dir, programs, interpreted: 0, options: vec![], saves: false }
    }

    /// The sound of a run, which must be the same however the program is run.
    fn listen(&self) -> [usize; 2] {
        let mut args = ["--headless", "--frames", "90"].map(String::from).to_vec();
        args.extend(self.options.iter().cloned());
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
        args.extend(self.options.iter().cloned());
        let save = |program: &Path| self.saves.then(|| program.with_extension("sav"));
        let mut config = Config::parse(args.clone()).unwrap();
        config.screenshot = Some(shot.clone());
        config.save = save(&shot);
        interpret(&self.rom, config).unwrap();
        let expected = Picture::read(&shot);
        for program in &self.programs {
            let shot = program.with_extension("ppm");
            let mut command = Command::new(program);
            command.args(&args).args(["--verbose", "--screenshot"]).arg(&shot);
            if let Some(path) = save(program) {
                command.arg("--save").arg(path);
            }
            let out = command.output().unwrap();
            let log = String::from_utf8_lossy(&out.stderr).into_owned();
            assert!(out.status.success() && !log.contains("stopped"), "{log}");
            let line = log.lines().find_map(|l| l.strip_prefix(&format!("{frames} frames, "))).expect(&log);
            let count: u64 = line.split_once(' ').unwrap().0.parse().unwrap();
            assert!(count <= self.interpreted, "all code was found: {log}");
            let p = Picture::read(&shot);
            if let Some(n) = (0..p.bytes.len()).find(|&n| p.bytes[n] != expected.bytes[n]) {
                panic!("{program:?} differs at {},{}", n / 3 % p.width, n / 3 / p.width);
            }
        }
        expected
    }
}

/// Pixels as the bits of a byte, one every `step`.
fn byte(p: &Picture, x: usize, y: usize, step: usize) -> u32 {
    (0..8).fold(0, |v, b| v << 1 | (p.at(x + b * step, y) == 0xffffff) as u32)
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

#[test]
fn pc_engine_banks_sprites_and_interrupts() {
    let banks =
        [guest_for!(&HUC6280, "pce_bank0.s"), guest_for!(&HUC6280, "pce_bank1.s"), guest_for!(&HUC6280, "pce_bank2.s")];
    let mut rom: Vec<u8> = vec![];
    for mut b in banks {
        b.resize(0x2000, 0xff);
        rom.extend(b);
    }
    let g = Guest::new("pc_engine", "PC Engine HuCard", rom);
    let p = g.play(20, &[]);
    // Dots and lines are two pixels each.
    let (white, red) = (0xffffff, 0xff0000);
    for (n, want) in [0x77, 0x33, 0xa5].into_iter().enumerate() {
        let got = (0..8).fold(0, |v, b| v << 1 | (p.at(128 + n * 128 + b * 16 + 8, 40) == white) as u32);
        assert_eq!(got, want, "result {n}");
    }
    assert_eq!((p.runs(100, red), p.runs(131, red)), (vec![(200, 32)], vec![(200, 32)]));
    assert_eq!((p.runs(99, red), p.runs(132, red)), (vec![], vec![]), "16 lines from 50 on");
    assert_eq!((p.runs(199, white), p.runs(200, white)), (vec![(80, 16)], vec![(72, 16)]), "scrolled from line 100");
    assert_eq!((p.at(0, 447), p.at(0, 448)), (0, 0x00ff00), "the border below 224 lines");
    assert_eq!(g.play(4, &[]).at(0, 448), 0, "less than 100 timer interrupts");
    assert_eq!(g.play(20, &["a@5"]).runs(100, red), [(280, 32)]);
    assert_eq!(g.play(20, &["2:a@5"]).runs(100, red), [(360, 32)], "player 2");
    assert!(matches!(g.listen(), [440 | 441, 440 | 441]), "{:?}", g.listen());
}
#[test]
fn lynx_sprites_and_arithmetic() {
    let code = guest_for!(&WDC65SC02, "lynx.s");
    let mut rom = vec![0x80, 0x08, 0x04, 0x00];
    rom.extend((code.len() as u16 + 10).to_be_bytes());
    rom.extend(b"BS93");
    rom.extend(code);
    let g = Guest::new("lynx", "Atari Lynx ROM", rom);
    let p = g.play(20, &[]);
    let (white, red, blue, green) = (0xffffff, 0xff0000, 0x0000ff, 0x00ff00);
    for (n, want) in [0xeb, 0x8e, 0xa5].into_iter().enumerate() {
        let got = (0..8).fold(0, |v, b| v << 1 | (p.at(n * 32 + b * 2, 10) == white) as u32);
        assert_eq!(got, want, "result {n}");
    }
    assert_eq!((p.runs(44, red), p.runs(59, red)), (vec![(40, 16)], vec![(40, 16)]));
    assert_eq!((p.runs(43, red), p.runs(60, red)), (vec![], vec![]), "16 lines from 44 on");
    assert_eq!(p.runs(50, blue), [(84, 8)]);
    assert_eq!(p.runs(90, green), [(0, 160)], "after 100 timer interrupts");
    assert_eq!(g.play(4, &[]).at(0, 90), 0, "less than 100");
    let hit = g.play(20, &["right@5"]);
    assert_eq!(hit.runs(50, red), [(80, 16)], "in front of the other sprite");
    assert_eq!((hit.at(0, 50), hit.runs(50, blue)), (0, vec![]));
    assert!(matches!(g.listen(), [440 | 441, 440 | 441]), "{:?}", g.listen());
}

/// The encrypted part of the loader of programs made with cc65, by Karri
/// Kaksonen. It loads the second part, which is ours.
#[rustfmt::skip]
const LYNX_LOADER: [u8; 52] = [
    0xff, 0x81, 0xca, 0x33, 0xbe, 0x80, 0xa2, 0xc4, 0x6d, 0x98, 0xfe, 0x8d, 0xbc, 0x66, 0xc0, 0x7a,
    0x09, 0x50, 0x23, 0x28, 0x18, 0xc8, 0x06, 0x70, 0x58, 0x4f, 0x1b, 0xe1, 0xc7, 0x90, 0x08, 0xcd,
    0x1a, 0x6e, 0x5a, 0x45, 0x32, 0xd7, 0x6d, 0xc6, 0x8a, 0xe5, 0xd8, 0x5c, 0xa0, 0xe8, 0x4f, 0x7a,
    0x5f, 0x73, 0x8d, 0x22,
];

#[test]
fn lynx_cartridge_with_overlays() {
    let mut rom = b"LYNX\x00\x04\x00\x00\x01\x00Overlays".to_vec();
    rom.resize(64, 0);
    let mut page = LYNX_LOADER.to_vec();
    page.extend(guest_for!(&WDC65SC02, "lynx_loader.s"));
    page.resize(1024, 0xff);
    rom.extend(page);
    for code in [
        guest_for!(&WDC65SC02, "lynx_main.s"),
        guest_for!(&WDC65SC02, "lynx_one.s"),
        guest_for!(&WDC65SC02, "lynx_two.s"),
    ] {
        assert_eq!(code.len(), 1024);
        rom.extend(code);
    }
    let mut g = Guest::new("lynx_cart", "Atari Lynx ROM", rom);
    // The loader and the program change operands, which lifted code reads. Only
    // two instructions of the firmware are left.
    g.interpreted = 2;
    let p = g.play(20, &[]);
    for (n, want) in [0x33, 0xa5].into_iter().enumerate() {
        let got = (0..8).fold(0, |v, b| v << 1 | (p.at(n * 32 + b * 2, 10) == 0xffffff) as u32);
        assert_eq!(got, want, "result {n}");
    }
}

#[test]
fn lynx_consoles_on_a_cable() {
    let code = guest_for!(&WDC65SC02, "lynx_link.s");
    let mut rom = vec![0x80, 0x08, 0x04, 0x00];
    rom.extend((code.len() as u16 + 10).to_be_bytes());
    rom.extend(b"BS93");
    rom.extend(code);
    let mut g = Guest::new("lynx_link", "Atari Lynx ROM", rom);
    g.options = ["--link", "2"].map(String::from).to_vec();
    let p = g.play(12, &["right@5", "2:a@5"]);
    assert_eq!((p.width, p.bytes.len()), (320, 320 * 102 * 3), "side by side");
    assert_eq!([0, 160].map(|x| byte(&p, x, 10, 2)), [1, 0x10], "each shows the other's");
    let p = g.play(12, &["right@5"]);
    assert_eq!([0, 160].map(|x| byte(&p, x, 10, 2)), [0, 0x10]);
}

#[test]
fn lynx_cartridge_with_eeprom() {
    let mut rom = b"LYNX\x00\x04\x00\x00\x01\x00".to_vec();
    rom.resize(64, 0);
    rom[60] = 1;
    let mut page = LYNX_LOADER.to_vec();
    page.extend(guest_for!(&WDC65SC02, "lynx_loader.s"));
    page.resize(1024, 0xff);
    rom.extend(page);
    rom.extend(guest_for!(&WDC65SC02, "lynx_save.s"));
    let mut g = Guest::new("lynx_save", "Atari Lynx ROM", rom);
    for name in ["interpreted", "program", "programall"] {
        let _ = std::fs::remove_file(g.dir.join(name).with_extension("sav"));
    }
    g.interpreted = 1024 + 2;
    assert_eq!(byte(&g.play(4, &[]), 0, 10, 2), 2, "as it was empty");
    g.saves = true;
    for run in 1..4 {
        assert_eq!(byte(&g.play(4, &[]), 0, 10, 2), 3 * run - 1, "run {run}");
    }
}

#[test]
fn pc_engine_disc_with_music_and_overlays() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("pce_disc");
    std::fs::create_dir_all(&dir).unwrap();
    // Three seconds of 441 Hz, and then the data.
    let mut disc: Vec<u8> = vec![];
    for n in 0..3 * 44_100 {
        let v: i16 = if n / 50 % 2 == 0 { 12_000 } else { -12_000 };
        disc.extend([v.to_le_bytes(), v.to_le_bytes()].concat());
    }
    let sector = |mut b: Vec<u8>| {
        b.resize(2048, 0);
        b
    };
    for s in [
        vec![],
        b"PC Engine CD-ROM SYSTEM".to_vec(),
        guest_for!(&HUC6280, "pce_disc1.s"),
        guest_for!(&HUC6280, "pce_disc2.s"),
    ] {
        disc.extend(sector(s));
    }
    std::fs::write(dir.join("disc.bin"), disc).unwrap();
    let cue = dir.join("disc.cue");
    let sheet = "FILE \"disc.bin\" BINARY\n  TRACK 01 AUDIO\n    INDEX 01 00:00:00\n  \
        TRACK 02 MODE1/2048\n    INDEX 01 00:03:00\n";
    std::fs::write(&cue, sheet).unwrap();

    let options = Options { disc: Some(cue.clone()), observe: 100, ..Options::default() };
    let mut g = Guest::with("pc_engine_cd", "PC Engine HuCard", guest_for!(&HUC6280, "pce_card.s"), &options);
    g.options = vec!["--disc".into(), cue.display().to_string()];
    let p = g.play(40, &[]);
    assert_eq!([128, 256].map(|x| byte(&p, x + 8, 40, 16)), [0x33, 0xa5]);
    assert!(matches!(g.listen(), [440..=442, 440..=442]), "{:?}", g.listen());
}

#[test]
fn supergrafx_with_saves_and_six_buttons() {
    let mut g = Guest::new("supergrafx", "PC Engine HuCard", guest_for!(&HUC6280, "supergrafx.s"));
    for name in ["interpreted", "program", "programall"] {
        let _ = std::fs::remove_file(g.dir.join(name).with_extension("sav"));
    }
    g.options = ["--with", "supergrafx", "--with", "six-buttons"].map(String::from).to_vec();
    g.saves = true;
    let p = g.play(10, &["y@4", "a@4"]);
    assert_eq!([128, 256].map(|x| byte(&p, x + 8, 40, 16)), [1, 0b1101]);
    assert_eq!((p.at(136, 40), p.at(136, 56)), (0xff0000, 0), "the bar is behind");
    let p = g.play(10, &["l@4", "r@4"]);
    assert_eq!([128, 256].map(|x| byte(&p, x + 8, 40, 16)), [2, 0b0011]);
}

/// Assemble a cartridge and give its header a checksum.
fn game_boy(source: &str) -> Vec<u8> {
    let mut rom = lift_sm83::asm::assemble(source).unwrap().0;
    // Whole powers of two, as cartridges have.
    rom.resize(rom.len().next_power_of_two(), 0xff);
    rom[0x14d] = rom[0x134..0x14d].iter().fold(0u8, |s, &x| s.wrapping_sub(x).wrapping_sub(1));
    rom
}

#[test]
fn game_boy_banks_interrupts_sprites_and_sound() {
    let rom = game_boy(include_str!("guest/sm83/gameboy.s"));
    let mut g = Guest::new("game_boy", "Game Boy ROM", rom);
    // The routine for sprite DMA runs from high RAM.
    g.interpreted = 100;
    g.saves = true;
    for program in &g.programs {
        let _ = std::fs::remove_file(program.with_extension("sav"));
    }
    let _ = std::fs::remove_file(g.dir.join("interpreted.sav"));
    let p = g.play(40, &["a", "start"]);
    assert_eq!((p.width, p.bytes.len()), (160, 160 * 144 * 3));
    let row = |n: usize| byte(&p, 4, n * 8 + 4, 8) ^ 0xff;
    let want = [0x5a, 0xa5, 0x47, 0xc3, 10, 12, 0xd6, 1];
    assert_eq!(std::array::from_fn::<_, 8, _>(row), want);
    assert_eq!(p.runs(100, 0x000000), [(120, 8)], "the sprite");
    assert_eq!(p.runs(130, 0x000000), [(80, 80)], "the window");
    assert_eq!(g.listen(), [880, 440]);
}

#[test]
fn game_boy_color_palettes_banks_and_speed() {
    let g = Guest::new("game_boy_color", "Game Boy Color ROM", game_boy(include_str!("guest/sm83/gbc.s")));
    let p = g.play(20, &[]);
    let row = |n: usize| byte(&p, 4, n * 8 + 4, 8) ^ 0xff;
    assert_eq!(std::array::from_fn::<_, 4, _>(row), [0x11, 0x21, 0xfe, 12]);
    let (red, green, blue) = (0xff0000, 0x00ff00, 0x0000ff);
    assert_eq!(p.runs(4, red), [(24, 8), (56, 8)]);
    assert_eq!(p.runs(12, green), [(16, 8), (56, 8)]);
    assert_eq!(p.runs(100, blue), [(120, 8)], "the sprite");
}

#[test]
fn master_system_banks_interrupts_sprites_and_sound() {
    let rom = lift_z80::asm::assemble(include_str!("guest/z80/sms.s")).unwrap().0;
    assert_eq!(rom.len(), 0x1_0000);
    let mut g = Guest::new("master_system", "Master System ROM", rom);
    // The routine copied to RAM.
    g.interpreted = 100;
    g.saves = true;
    for name in ["interpreted", "program", "programall"] {
        let _ = std::fs::remove_file(g.dir.join(name).with_extension("sav"));
    }
    let p = g.play(20, &["a", "b", "start"]);
    assert_eq!((p.width, p.bytes.len()), (256, 256 * 192 * 3));
    let row = |n: usize| byte(&p, 4, n * 8 + 4, 8);
    // 0x58 + 0x65 is 123 in decimal digits, which leaves 0x23; the last entry
    // of the table is added to that.
    let want = [0x5a, 0xa5, 0x47, 0xc3, 0x30, 1, 1, 0xc0];
    assert_eq!(std::array::from_fn::<_, 8, _>(row), want);
    let white = 0xffffff;
    assert_eq!(p.runs(99, white), [(160, 8)], "the stripe");
    assert_eq!(p.runs(101, white), [(168, 8)], "scrolled by the line interrupt");
    assert_eq!(p.runs(104, 0xff0000), [(120, 8)], "the sprite");
    assert!(matches!(g.listen(), [440..=441, 440..=441]), "{:?}", g.listen());
}
#[test]
fn nes_interrupts_between_the_same_instructions() {
    let mut prg = guest!("nes_timing.s");
    prg.resize(0x4000, 0xff);
    // The vectors are at the end of the bank.
    let g = Guest::new("nes_timing", "NES ROM", nes(0, &[prg]));
    for frames in 10..14 {
        g.play(frames, &[]);
    }
}