//! PlayStation 2 support for the lifter: the program of a game, as an ELF file
//! or on a disc image. Modules for the second processor (IOP) and microprograms
//! of the vector units are not lifted; see [`irx`] for linking the former.

pub mod irx;

use lift_core::*;
use lift_ps1::disc::Disc;
use std::io::Cursor;
use std::ops::Range;

const RAM: u64 = 32 << 20;

/// An ELF file for the Emotion Engine.
pub struct Ps2Elf;
/// A CD or DVD image of a game.
pub struct Ps2Disc;
pub struct PlayStation2;

/// Whether an ELF header is that of a program for the console: MIPS, little
/// endian, and either marked for the R5900 or loaded where games are.
fn is_ee(b: &[u8]) -> bool {
    let word = |at: usize| b.get(at..at + 4).map(|w| u32::from_le_bytes(w.try_into().expect("four bytes")));
    if !b.starts_with(b"\x7fELF") || b.get(4..6) != Some(&[1, 1]) || b.get(18..20) != Some(&[8, 0]) {
        return false;
    }
    let (Some(entry), Some(flags)) = (word(24), word(36)) else { return false };
    match flags & 0x00ff_0000 {
        0x0092_0000 => true,
        // The PSP loads its programs in the same range.
        0x00a2_0000 => false,
        _ => (0x0010_0000..RAM as u32).contains(&entry),
    }
}

/// The program that `SYSTEM.CNF` names as that of a PlayStation 2 disc.
fn boot_path(d: &mut Disc<Cursor<&[u8]>>) -> Option<String> {
    let cnf = d.read("SYSTEM.CNF")?;
    String::from_utf8_lossy(&cnf).lines().find_map(|l| {
        let (key, value) = l.split_once('=')?;
        (key.trim() == "BOOT2").then(|| value.trim().to_string())
    })
}

fn load_elf(b: &[u8], format: &'static str, title: String) -> Result<Image, String> {
    let mut image = lift_formats::Elf.load(b)?;
    image.format = format;
    image.title = title;
    image.isa = Isa::R5900;
    image.platform = PlatformId::Ps2;
    image.segments.retain(|s| s.addr < RAM && s.addr + s.bytes.len() as u64 <= RAM);
    if !image.is_executable(image.entry.addr) {
        return Err(format!("the entry point {:#010x} is not in the program's memory", image.entry.addr));
    }
    // Programs write to their own segments.
    for s in &mut image.segments {
        s.read_only = false;
    }
    Ok(image)
}

impl BinaryFormat for Ps2Elf {
    fn detect(&self, b: &[u8]) -> Option<Detection> {
        is_ee(b).then(|| Detection {
            format: "PlayStation 2 ELF",
            isa: Isa::R5900,
            confidence: 100,
            evidence: vec!["little-endian MIPS ELF for the Emotion Engine".into()],
        })
    }
    fn load(&self, b: &[u8]) -> Result<Image, String> {
        load_elf(b, "PlayStation 2 ELF", String::new())
    }
}

impl BinaryFormat for Ps2Disc {
    fn detect(&self, b: &[u8]) -> Option<Detection> {
        let mut d = Disc::open(Cursor::new(b)).ok()?;
        d.system()?.starts_with("PLAYSTATION").then_some(())?;
        boot_path(&mut d)?;
        Some(Detection {
            format: "PlayStation 2 disc",
            isa: Isa::R5900,
            confidence: 100,
            evidence: vec!["SYSTEM.CNF with BOOT2".into()],
        })
    }
    fn load(&self, b: &[u8]) -> Result<Image, String> {
        let mut d = Disc::open(Cursor::new(b)).map_err(|e| e.to_string())?;
        let path = boot_path(&mut d).ok_or("the disc names no program")?;
        let elf = d.find(&path).and_then(|(lba, size)| d.contents(lba, size));
        let elf = elf.ok_or_else(|| format!("the disc has no program {path}"))?;
        let file = path.rsplit([':', '\\', '/']).next().unwrap_or("");
        load_elf(&elf, "PlayStation 2 disc", file.split(';').next().unwrap_or("").into())
    }
}

impl Platform for PlayStation2 {
    fn cycles(&self, _: CodeAddr, size: u32) -> u32 {
        size / 4
    }

    fn extract_assets(&self, image: &Image, data: &[Range<u64>]) -> Vec<Asset> {
        // Strings only; everything else is on the disc.
        let mut out = vec![];
        for r in data {
            let Some(bytes) = image.bytes(r.start, (r.end - r.start) as usize) else { continue };
            let mut at = 0;
            for piece in bytes.split(|&c| !(c == b'\n' || (0x20..0x7f).contains(&c))) {
                let end = at + piece.len();
                if piece.len() >= 6 && bytes.get(end) == Some(&0) {
                    out.push(Asset {
                        kind: "string",
                        range: r.start + at as u64..r.start + end as u64 + 1,
                        decoded: None,
                        referenced: false,
                        note: String::from_utf8_lossy(piece).into_owned(),
                    });
                }
                at = end + 1;
            }
        }
        out
    }
}
