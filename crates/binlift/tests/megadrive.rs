//! Assembles a Mega Drive program, lifts it, compiles the result and runs it.
//!
//! Expected pixels are worked out by hand from the hardware's documentation.
//! Beyond that, the recompiled program must show and play exactly what the
//! interpreter does. Needs `clang`; run `cargo build --workspace` first so that
//! the runtime library exists.

use binlift::build::build;
use binlift::{interpret, lift, output, select_transforms};
use lift_analysis::Options;
use lift_m68k::asm::assemble;
use lift_runtime::Config;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Picture(Vec<u8>);

impl Picture {
    fn read(path: &Path) -> Picture {
        let bytes = std::fs::read(path).unwrap();
        Picture(bytes[bytes.len() - 320 * 224 * 3..].to_vec())
    }
    fn at(&self, x: usize, y: usize) -> u32 {
        let p = &self.0[(y * 320 + x) * 3..];
        (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32
    }
    /// The row of squares of a result.
    fn result(&self, n: usize) -> u32 {
        (0..8).fold(0, |v, b| v << 1 | (self.at(b * 8 + 4, 20 + 8 * n) == 0xffffff) as u32)
    }
    /// Where the sprite begins in its row.
    fn sprite(&self) -> Option<usize> {
        (0..320).find(|&x| self.at(x, 100) == 0xff0000)
    }
}

struct Guest {
    rom: Vec<u8>,
    dir: PathBuf,
    programs: Vec<PathBuf>,
}

impl Guest {
    fn new(name: &str, rom: Vec<u8>) -> Guest {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let mut programs = vec![];
        for undo in ["", "all"] {
            let l = lift(&rom, &Options::default(), &select_transforms(undo).unwrap()).unwrap();
            assert_eq!(l.image.format, "Mega Drive ROM");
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

    /// The last picture and the sound, which must be the same however the
    /// program is run.
    fn play(&self, frames: u64, hold: &[&str], save: bool) -> (Picture, Vec<u8>) {
        let mut args = vec!["--headless".to_string(), "--frames".into(), frames.to_string()];
        for h in hold {
            args.extend(["--hold".to_string(), h.to_string()]);
        }
        let shot = self.dir.join("interpreted.ppm");
        let wav = self.dir.join("interpreted.wav");
        let mut config = Config::parse(args.clone()).unwrap();
        config.screenshot = Some(shot.clone());
        config.wav = Some(wav.clone());
        config.save = save.then(|| self.dir.join("interpreted.sav"));
        interpret(&self.rom, config).unwrap();
        let (expected, sound) = (Picture::read(&shot), std::fs::read(&wav).unwrap());
        for program in &self.programs {
            let (shot, wav) = (program.with_extension("ppm"), program.with_extension("wav"));
            let mut command = Command::new(program);
            command.args(&args).args(["--verbose", "--screenshot"]).arg(&shot).arg("--wav").arg(&wav);
            if save {
                command.arg("--save").arg(program.with_extension("sav"));
            }
            let out = command.output().unwrap();
            let log = String::from_utf8_lossy(&out.stderr).into_owned();
            assert!(out.status.success() && !log.contains("stopped"), "{log}");
            // Only the routine in RAM, two instructions, is left.
            let line = log.lines().find_map(|l| l.strip_prefix(&format!("{frames} frames, "))).expect(&log);
            let count: u64 = line.split_once(' ').unwrap().0.parse().unwrap();
            assert!(count <= 2, "all code was found: {log}");
            let p = Picture::read(&shot);
            if let Some(n) = (0..p.0.len()).find(|&n| p.0[n] != expected.0[n]) {
                panic!("{program:?} differs at {},{}", n / 3 % 320, n / 3 / 320);
            }
            let got = std::fs::read(&wav).unwrap();
            // Lifted code notices the end of the last frame between blocks, so
            // the recording may stop a little later.
            let n = got.len().min(sound.len());
            assert!(got.len().abs_diff(sound.len()) < 4 * 100 && got[44..n] == sound[44..n], "{program:?} sounds different");
        }
        (expected, sound)
    }
}

/// How often each side swings up in the last half second.
fn pitch(wav: &[u8]) -> [usize; 2] {
    let samples: Vec<[i16; 2]> = wav[44..]
        .as_chunks::<4>().0.iter()
        .map(|c| [i16::from_le_bytes([c[0], c[1]]), i16::from_le_bytes([c[2], c[3]])])
        .collect();
    let last = &samples[samples.len().checked_sub(24_000).expect("half a second of sound")..];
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

#[test]
fn megadrive_picture_sound_and_saves() {
    let (origin, rom) = assemble(include_str!("guest/68000/megadrive.s")).unwrap();
    assert_eq!((origin, rom.len()), (0, 0x8000));
    let g = Guest::new("megadrive", rom);
    for name in ["interpreted", "program", "programall"] {
        let _ = std::fs::remove_file(g.dir.join(name).with_extension("sav"));
    }

    let (p, sound) = g.play(60, &[], false);
    let results: Vec<u32> = (0..11).map(|n| p.result(n)).collect();
    // The save memory is erased to $ff, so counting gives 0.
    assert_eq!(results, [42, 6, 0x47, 0x35, 0x3c, 0x42, 0x5a, 0xa5, 0x22, 0xa0, 0]);
    let (blue, green) = (0x000090, 0x00ff00);
    assert_eq!((p.at(200, 120), p.at(200, 180)), (blue, green), "changed by the line interrupt");
    assert_eq!(p.sprite(), Some(100));
    assert!(matches!(pitch(&sound), [219..=221, 439..=441]), "{:?}", pitch(&sound));

    assert_eq!(g.play(30, &["right@5"], false).0.sprite(), Some(140));
    assert_eq!(g.play(30, &["2:a@5"], false).0.sprite(), Some(180), "player 2");
    assert!(g.play(60, &["y@5"], false).1 != sound, "the tone generator");

    for run in 0..3 {
        assert_eq!(g.play(20, &[], true).0.result(10), run, "run {run}");
    }
}

/// A cartridge of 5 MB with a routine at $300000 in three banks: the one that
/// is there at first, and two beyond the first 4 MB. White if each call ran the
/// bank that was mapped, else red.
#[test]
fn megadrive_switched_banks_are_recompiled() {
    let main = "
ctrl = $c00004
data = $c00000
bankreg = $a130fd           ; what shows at $300000
.org 0
    dc.l $fffe00, start
.org $100
    dc.b \"SEGA MEGA DRIVE \"
.org $1f0
    dc.b \"JUE             \"
.org $200
start:
    move.w #$8004,ctrl
    move.w #$8144,ctrl
    move.w #$8f02,ctrl
    moveq #0,d0
    jsr $300000
    move.b #8,bankreg
    jsr $300000
    move.b #9,bankreg
    jsr $300000
    move.b #6,bankreg
    jsr $300000
    move.w #$000e,d1
    cmp.w #$2482,d0
    bne show
    move.w #$0eee,d1
show:
    move.l #$c0000000,ctrl
    move.w d1,data
forever:
    bra forever
.org $1000
add:
    lsl.w #4,d0
    or.w d2,d0
    rts
";
    let (origin, mut rom) = assemble(main).unwrap();
    assert_eq!(origin, 0);
    rom.resize(0x50_0000, 0);
    for (bank, digit) in [(6, 2), (8, 4), (9, 8)] {
        // Each calls back into the bank that never moves.
        let source = format!(".org $300000\n    moveq #{digit},d2\n    jsr $1000\n    rts\n");
        let (origin, code) = assemble(&source).unwrap();
        assert_eq!(origin, 0x30_0000);
        rom[bank * 0x8_0000..][..code.len()].copy_from_slice(&code);
    }
    let g = Guest::new("megadrive_banks", rom);
    let (p, _) = g.play(10, &[], false);
    assert_eq!(p.at(100, 100), 0xffffff);
}
#[test]
fn megadrive_interrupts_between_the_same_instructions() {
    let (_, mut rom) = assemble(include_str!("guest/68000/timing.s")).unwrap();
    rom.resize(0x8000, 0);
    let g = Guest::new("megadrive_timing", rom);
    for frames in 10..14 {
        g.play(frames, &[], false);
    }
}