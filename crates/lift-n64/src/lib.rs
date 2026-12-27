//! Nintendo 64 support for the lifter.
//!
//! An image has the whole cartridge at [`ROM`], and the megabyte that the boot
//! code copies from it to RAM, which is what gets lifted. Code that a program
//! loads later (overlays) is interpreted by the runtime.

pub mod data;
mod inflate;
pub mod overlays;

use lift_core::*;
use std::borrow::Cow;
use std::ops::Range;

/// Where the cartridge appears, uncached.
pub const ROM: u64 = 0xb000_0000;
/// Where the program starts in the cartridge, after the header and boot code.
pub const PROGRAM: usize = 0x1000;
/// How much the boot code copies.
pub const BOOT_SIZE: usize = 1 << 20;

pub struct N64Rom;
pub struct Nintendo64;

/// The cartridge in its own byte order. Dumps also come with the bytes of each
/// half word or word swapped.
pub fn normalize(b: &[u8]) -> Option<Cow<'_, [u8]>> {
    let swap = |size: usize| {
        let mut v = b.to_vec();
        v.chunks_exact_mut(size).for_each(|c| c.reverse());
        Cow::Owned(v)
    };
    match b.get(..4)? {
        [0x80, 0x37, 0x12, 0x40] => Some(Cow::Borrowed(b)),
        [0x37, 0x80, 0x40, 0x12] => Some(swap(2)),
        [0x40, 0x12, 0x37, 0x80] => Some(swap(4)),
        _ => None,
    }
}

fn crc32(b: &[u8]) -> u32 {
    !b.iter().fold(!0u32, |c, &x| (0..8).fold(c ^ x as u32, |c, _| c >> 1 ^ 0xedb8_8320 & (c & 1).wrapping_neg()))
}

/// The lock-out chip a cartridge was made for, which its boot code tells.
/// Unknown boot code counts as the common 6102.
pub fn cic(rom: &[u8]) -> u32 {
    match rom.get(0x40..PROGRAM).map(crc32) {
        Some(0x6170_a4a1) => 6101,
        Some(0x0b05_0ee0) => 6103,
        Some(0x98bc_2c86) => 6105,
        Some(0xacc8_580a) => 6106,
        _ => 6102,
    }
}

/// The address the program is copied to and starts at.
pub fn entry(rom: &[u8]) -> u32 {
    let stated = rom.get(8..12).map_or(0, |w| u32::from_be_bytes(w.try_into().expect("four bytes")));
    // Two of the boot codes move the program.
    stated.wrapping_sub(match cic(rom) {
        6103 => 0x10_0000,
        6106 => 0x20_0000,
        _ => 0,
    })
}

impl BinaryFormat for N64Rom {
    fn detect(&self, b: &[u8]) -> Option<Detection> {
        normalize(b.get(..4)?)?;
        Some(Detection {
            format: "Nintendo 64 ROM",
            isa: Isa::Vr4300,
            confidence: 100,
            evidence: vec!["cartridge header".into()],
        })
    }

    fn load(&self, b: &[u8]) -> Result<Image, String> {
        let rom = normalize(b).ok_or("not a Nintendo 64 ROM")?;
        if rom.len() <= PROGRAM {
            return Err("the ROM ends before its program".into());
        }
        let entry = entry(&rom);
        let mut program = rom[PROGRAM..rom.len().min(PROGRAM + BOOT_SIZE)].to_vec();
        program.resize(program.len().next_multiple_of(4), 0);
        if entry & 0xc000_0000 != 0x8000_0000 || (entry & 0x1fff_ffff) as usize + program.len() > 8 << 20 {
            return Err(format!("the program does not fit into RAM at {entry:#010x}"));
        }
        let title = String::from_utf8_lossy(&rom[0x20..0x34]).trim_matches([' ', '\0']).to_string();
        Ok(Image {
            format: "Nintendo 64 ROM",
            isa: Isa::Vr4300,
            platform: PlatformId::N64,
            title,
            segments: vec![
                Segment { name: "program".into(), addr: entry as u64, bytes: program, executable: true, read_only: false },
                Segment { name: "rom".into(), addr: ROM, bytes: rom.into_owned(), executable: false, read_only: true },
            ],
            volatile: vec![],
            banking: None,
            entry: CodeAddr::new(entry as u64, 0),
            functions: vec![],
        })
    }
}

impl Platform for Nintendo64 {
    fn cycles(&self, _: CodeAddr, size: u32) -> u32 {
        size / 4
    }

    fn extract_assets(&self, image: &Image, data: &[Range<u64>]) -> Vec<Asset> {
        // Strings of the program only; the rest of a cartridge is in formats of
        // each game's own.
        let mut out = vec![];
        for r in data.iter().filter(|r| r.start < ROM) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_orders() {
        let z64 = [0x80, 0x37, 0x12, 0x40, 1, 2, 3, 4];
        assert_eq!(*normalize(&[0x37, 0x80, 0x40, 0x12, 2, 1, 4, 3]).unwrap(), z64);
        assert_eq!(*normalize(&[0x40, 0x12, 0x37, 0x80, 4, 3, 2, 1]).unwrap(), z64);
        assert!(normalize(b"PS-X EXE").is_none());
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }
}
