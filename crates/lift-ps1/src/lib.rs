//! PlayStation support for the lifter.
//!
//! An image has the program where it is loaded in RAM, and at [`HEADER`] the
//! registers it starts with. Programs that games load from the disc while they
//! run (overlays) are not part of it; see [overlays].

pub mod disc;
pub mod overlays;

use lift_core::*;
use std::io::Cursor;
use std::ops::Range;

/// Where the image keeps the initial PC, GP and SP, a word each. Nothing is
/// mapped there on the console.
pub const HEADER: u64 = 0xffff_0000;
/// The stack of a program that does not set one.
const STACK: u32 = 0x801f_fff0;

/// A program as on a disc, with its header of 2048 bytes.
pub struct PsxExe;

/// A CD image of a game.
pub struct PsxDisc;

fn word(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map_or(0, |w| u32::from_le_bytes(w.try_into().expect("four bytes")))
}

fn header(entry: u32, gp: u32, sp: u32) -> Segment {
    let bytes = [entry, gp, sp].iter().flat_map(|w| w.to_le_bytes()).collect();
    Segment { name: "header".into(), addr: HEADER, bytes, executable: false, read_only: true }
}

fn load_exe(b: &[u8], format: &'static str, title: String) -> Result<Image, String> {
    if b.len() <= 0x800 || !b.starts_with(b"PS-X EXE") {
        return Err("not a PS-X EXE".into());
    }
    let (entry, gp, addr, size) = (word(b, 0x10), word(b, 0x14), word(b, 0x18), word(b, 0x1c) as usize);
    let base = word(b, 0x30);
    let sp = if base == 0 { STACK } else { base.wrapping_add(word(b, 0x34)) };
    let bytes = &b[0x800..];
    let bytes = bytes[..size.min(bytes.len())].to_vec();
    if addr & 0x1fff_ffff >= 0x20_0000 || bytes.len() > 0x20_0000 {
        return Err(format!("the program does not fit into RAM at {addr:#010x}"));
    }
    Ok(Image {
        format,
        isa: Isa::Mips,
        platform: PlatformId::PlayStation,
        title,
        segments: vec![
            Segment { name: "exe".into(), addr: addr as u64, bytes, executable: true, read_only: false },
            header(entry, gp, sp),
        ],
        volatile: vec![],
        banking: None,
        entry: CodeAddr::new(entry as u64, 0),
        functions: vec![],
    })
}

impl BinaryFormat for PsxExe {
    fn detect(&self, b: &[u8]) -> Option<Detection> {
        b.starts_with(b"PS-X EXE").then(|| Detection {
            format: "PS-X EXE",
            isa: Isa::Mips,
            confidence: 100,
            evidence: vec!["PS-X EXE header".into()],
        })
    }
    fn load(&self, b: &[u8]) -> Result<Image, String> {
        load_exe(b, "PS-X EXE", String::new())
    }
}

/// Whether the file is a PlayStation disc image.
pub fn is_disc(b: &[u8]) -> bool {
    disc::Disc::open(Cursor::new(b)).ok().and_then(|mut d| d.system()).is_some_and(|s| s.starts_with("PLAYSTATION"))
}

impl BinaryFormat for PsxDisc {
    fn detect(&self, b: &[u8]) -> Option<Detection> {
        is_disc(b).then(|| Detection {
            format: "PlayStation disc",
            isa: Isa::Mips,
            confidence: 100,
            evidence: vec!["ISO 9660 volume of the system PLAYSTATION".into()],
        })
    }
    fn load(&self, b: &[u8]) -> Result<Image, String> {
        let mut d = disc::Disc::open(Cursor::new(b)).map_err(|e| e.to_string())?;
        let path = d.boot_path();
        let exe = d.read(&path).ok_or_else(|| format!("the disc has no program {path}"))?;
        let file = path.rsplit([':', '\\', '/']).next().unwrap_or("");
        load_exe(&exe, "PlayStation disc", file.split(';').next().unwrap_or("").into())
    }
}

/// Recognise a MIPS program from another container (such as ELF) as one for the
/// PlayStation by where it is loaded.
pub fn adopt(image: &mut Image) -> bool {
    let in_ram = |a: u64| matches!(a >> 24, 0x80 | 0xa0) && a & 0x00ff_ffff < 0x20_0000;
    if image.isa != Isa::Mips || !in_ram(image.entry.addr) {
        return false;
    }
    image.platform = PlatformId::PlayStation;
    for s in &mut image.segments {
        s.read_only = false;
    }
    image.segments.push(header(image.entry.addr as u32, 0, STACK));
    true
}

pub struct PlayStation;

impl Platform for PlayStation {
    fn cycles(&self, _: CodeAddr, size: u32) -> u32 {
        // Cached code takes a cycle per instruction, memory accesses more.
        size / 2
    }

    fn extract_assets(&self, image: &Image, data: &[Range<u64>]) -> Vec<Asset> {
        // Strings only; textures and sounds are on the disc.
        let mut out = vec![];
        for r in data.iter().filter(|r| r.start < HEADER) {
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
