//! Super Nintendo support for the lifter.
//!
//! Image addresses are CPU addresses: nothing is ever switched. The same ROM
//! shows up in several places, though, and code knows which one it runs in
//! (`PHK`, long calls). An image therefore holds each bank where programs
//! normally use it, the bank with the vectors in bank 0 too, and further
//! mirrors are added where a program turns out to run.

use lift_65816::state::MODE_RESET;
use lift_core::*;
use std::ops::Range;

/// Where the image says how the cartridge is wired. The runtime reads it.
pub const HEADER: u64 = 0x1000_0000;

/// How ROM and save memory appear in the address space.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mapping {
    /// 32K banks in the upper halves.
    LoRom,
    /// 64K banks.
    HiRom,
    /// HiROM with more than 4 MB.
    ExHiRom,
}

impl Mapping {
    /// Where the internal header of such a cartridge is in the file.
    fn header_at(self) -> usize {
        match self {
            Mapping::LoRom => 0x7fc0,
            Mapping::HiRom => 0xffc0,
            Mapping::ExHiRom => 0x40_ffc0,
        }
    }

    /// The place in a ROM of `size` bytes that a CPU address shows, if it
    /// shows ROM.
    pub fn rom_offset(self, addr: u32, size: usize) -> Option<usize> {
        let (bank, low) = (addr >> 16 & 0xff, (addr & 0xffff) as usize);
        if bank & 0xfe == 0x7e || size == 0 {
            return None;
        }
        // Banks 40-7D and C0-FF have no RAM or registers in their lower half.
        let whole = bank & 0x40 != 0;
        if !whole && low < 0x8000 {
            return None;
        }
        let at = match self {
            Mapping::LoRom => {
                if low < 0x8000 && bank & 0x7f >= 0x70 {
                    return None;
                }
                (bank as usize & 0x7f) << 15 | low & 0x7fff
            }
            Mapping::HiRom => (bank as usize & 0x3f) << 16 | low,
            Mapping::ExHiRom => {
                let beyond = if bank < 0x80 { 0x40_0000 } else { 0 };
                beyond | (bank as usize & 0x3f) << 16 | low
            }
        };
        Some(mirror(at, size))
    }
}

/// A ROM whose size is no power of two repeats its smaller part.
fn mirror(mut at: usize, mut size: usize) -> usize {
    let mut base = 0;
    let mut bit = 1 << 23;
    while at >= size {
        while at & bit == 0 {
            bit >>= 1;
        }
        at -= bit;
        if size > bit {
            size -= bit;
            base += bit;
        }
    }
    base + at
}

/// What the cartridge says about itself.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Header {
    pub mapping: Mapping,
    pub title: String,
    /// The program expects the faster ROM of the upper banks.
    pub fast: bool,
    /// Cartridge type: what else is on the board.
    pub chip: u8,
    /// Bytes of save or work memory on the cartridge.
    pub ram: usize,
    pub pal: bool,
}

impl Header {
    /// Find the header and say how sure that is, from 0 to 100.
    pub fn parse(rom: &[u8]) -> Option<(Header, u8)> {
        let found = [Mapping::LoRom, Mapping::HiRom, Mapping::ExHiRom].into_iter().filter_map(|mapping| {
            let h = rom.get(mapping.header_at()..mapping.header_at() + 0x40)?;
            let word = |n: usize| u16::from_le_bytes([h[n], h[n + 1]]);
            let reset = word(0x3c);
            let map = h[0x15];
            let expected = match mapping {
                Mapping::LoRom => 0,
                Mapping::HiRom => 1,
                Mapping::ExHiRom => 5,
            };
            let mapped = map & 0xe0 == 0x20 && (map & 0x0f == expected || mapping == Mapping::LoRom && map & 0x0f == 2);
            let checked = word(0x1c) ^ word(0x1e) == 0xffff;
            let named = h[..21].iter().all(|&c| c == 0 || (0x20..0x7f).contains(&c) || c >= 0xa0);
            if reset < 0x8000 || !(checked || mapped && named) || h[0x17] > 0x0f || h[0x18] > 0x08 {
                return None;
            }
            let score = checked as u8 * 4 + mapped as u8 * 2 + named as u8;
            let title = h[..21].iter().filter(|c| (0x20..0x7f).contains(*c)).map(|&c| c as char).collect::<String>();
            let header = Header {
                mapping,
                title: title.trim().into(),
                fast: map & 0x10 != 0,
                chip: h[0x16],
                ram: if h[0x18] == 0 { 0 } else { 0x400 << h[0x18] },
                pal: (0x02..=0x0c).contains(&h[0x19]) || h[0x19] == 0x11,
            };
            let confidence = if checked && mapped { 90 } else if checked { 70 } else { 40 };
            Some((score, header, confidence))
        });
        let best = found.max_by_key(|f| f.0)?;
        Some((best.1, best.2))
    }
}

/// Copiers put 512 bytes of their own in front.
pub fn strip_copier_header(file: &[u8]) -> &[u8] {
    if file.len() % 1024 == 512 {
        &file[512..]
    } else {
        file
    }
}

/// The segment that shows ROM in a whole bank, or its upper half.
fn bank_segment(mapping: Mapping, rom: &[u8], bank: u32) -> Option<Segment> {
    let start = if mapping != Mapping::LoRom && bank & 0x40 != 0 { 0 } else { 0x8000 };
    let addr = bank << 16 | start;
    let len = 0x1_0000 - start;
    let bytes: Option<Vec<u8>> = (0..len).map(|n| mapping.rom_offset(addr + n, rom.len()).map(|o| rom[o])).collect();
    Some(Segment {
        name: format!("bank{bank:02x}"),
        addr: addr as u64,
        bytes: bytes?,
        executable: true,
        read_only: true,
    })
}

/// Add the bank that code at `addr` runs in, if it is a mirror of ROM that the
/// image does not have yet. True if `addr` is then in the image.
pub fn add_mirror(image: &mut Image, addr: u64) -> bool {
    if image.is_executable(addr) {
        return true;
    }
    let mapping = image.bytes(HEADER, 1).and_then(|b| match b[0] {
        0 => Some(Mapping::LoRom),
        1 => Some(Mapping::HiRom),
        2 => Some(Mapping::ExHiRom),
        _ => None,
    });
    let Some(mapping) = mapping else { return false };
    let size = image.bytes(HEADER + 1, 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let rom = rom_of(mapping, size, image.segments.iter().map(|s| (s.addr, &s.bytes[..])));
    let Some(segment) = bank_segment(mapping, &rom, (addr >> 16) as u32 & 0xff) else { return false };
    let there = segment.range().contains(&addr);
    if there {
        image.segments.insert(image.segments.len() - 1, segment);
    }
    there
}

/// Put the pieces of an image back into a ROM.
pub fn rom_of<'a>(mapping: Mapping, size: usize, pieces: impl Iterator<Item = (u64, &'a [u8])>) -> Vec<u8> {
    let mut rom = vec![0; size];
    for (addr, bytes) in pieces.filter(|p| p.0 < HEADER) {
        for (n, &b) in bytes.iter().enumerate() {
            if let Some(o) = mapping.rom_offset(addr as u32 + n as u32, size) {
                rom[o] = b;
            }
        }
    }
    rom
}

pub struct SnesRom;

impl BinaryFormat for SnesRom {
    fn detect(&self, b: &[u8]) -> Option<Detection> {
        let rom = strip_copier_header(b);
        if rom.len() < 0x8000 || rom.len() % 0x400 != 0 || rom.len() > 0x80_0000 {
            return None;
        }
        let (h, confidence) = Header::parse(rom)?;
        let evidence = vec![format!("{:?} header", h.mapping), format!("cartridge type {:#04x}", h.chip)];
        Some(Detection { format: "SNES ROM", isa: Isa::W65c816, confidence, evidence })
    }

    fn load(&self, b: &[u8]) -> Result<Image, String> {
        let rom = strip_copier_header(b);
        let (h, _) = Header::parse(rom).ok_or("no SNES cartridge header")?;
        if h.chip & 0x0f >= 3 {
            let chip = match h.chip >> 4 {
                0 => "DSP",
                1 => "Super FX",
                2 => "OBC1",
                3 => "SA-1",
                4 => "S-DD1",
                5 => "S-RTC",
                _ => "a custom chip",
            };
            return Err(format!("cartridges with {chip} are not supported yet"));
        }

        let mut segments = Vec::new();
        let banks: Vec<u32> = match h.mapping {
            Mapping::LoRom => {
                let base = if h.fast { 0x80 } else { 0 };
                let count = (rom.len() / 0x8000).max(1) as u32;
                (0..count).map(|n| if base + n & 0xfe == 0x7e { base + n | 0x80 } else { base + n }).collect()
            }
            Mapping::HiRom => (0..(rom.len() >> 16).max(1) as u32).map(|n| 0xc0 + n).collect(),
            Mapping::ExHiRom => {
                let count = (rom.len() >> 16) as u32;
                (0..count).map(|n| if n < 0x40 { 0xc0 + n } else { n }).collect()
            }
        };
        // The vectors lead into bank 0.
        for bank in std::iter::once(0).filter(|b| !banks.contains(b)).chain(banks.iter().copied()) {
            segments.extend(bank_segment(h.mapping, rom, bank));
        }
        let mut header = vec![h.mapping as u8];
        header.extend((rom.len() as u32).to_le_bytes());
        header.extend([h.pal as u8, h.fast as u8, h.chip]);
        header.extend((h.ram as u32).to_le_bytes());
        segments.push(Segment { name: "header".into(), addr: HEADER, bytes: header, executable: false, read_only: true });

        let mut image = Image {
            format: "SNES ROM",
            isa: Isa::W65c816,
            platform: PlatformId::Snes,
            title: h.title.clone(),
            segments,
            volatile: vec![],
            banking: None,
            entry: CodeAddr::new(0, MODE_RESET),
            functions: vec![],
        };
        let vectors = h.mapping.header_at() + 0x20;
        let vector = |at: usize| u16::from_le_bytes([rom[vectors + at], rom[vectors + at + 1]]) as u64;
        image.entry.addr = vector(0x1c);
        if !image.is_executable(image.entry.addr) {
            return Err("the reset vector does not point into the cartridge".into());
        }
        image.functions.push(Symbol { at: image.entry, name: "reset".into() });
        for (at, name) in [(0x0a, "nmi"), (0x0e, "irq")] {
            let v = vector(at);
            if image.is_executable(v) {
                image.functions.push(Symbol { at: CodeAddr::new(v, 0), name: name.into() });
            }
        }
        Ok(image)
    }
}

pub struct Snes;

impl Platform for Snes {
    /// The 65816 backend counts master clocks itself.
    fn cycles(&self, _: CodeAddr, _: u32) -> u32 {
        0
    }
    fn extract_assets(&self, _: &Image, _: &[Range<u64>]) -> Vec<Asset> {
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rom(mapping: Mapping, map: u8, size: usize) -> Vec<u8> {
        let mut rom = vec![0; size];
        let at = mapping.header_at();
        rom[at..at + 4].copy_from_slice(b"TEST");
        rom[at + 0x15] = map;
        rom[at + 0x1c..at + 0x20].copy_from_slice(&[0xff, 0xff, 0, 0]);
        rom[at + 0x3c..at + 0x3e].copy_from_slice(&[0, 0x80]);
        rom
    }

    #[test]
    fn mappings() {
        let at = |m: Mapping, a| m.rom_offset(a, 0x18_0000);
        assert_eq!(at(Mapping::LoRom, 0x00_8000), Some(0));
        assert_eq!(at(Mapping::LoRom, 0x81_8001), Some(0x8001));
        assert_eq!(at(Mapping::LoRom, 0x00_2100), None);
        assert_eq!(at(Mapping::LoRom, 0x7e_8000), None);
        assert_eq!(at(Mapping::HiRom, 0xc1_0000), Some(0x1_0000));
        assert_eq!(at(Mapping::HiRom, 0x01_8000), Some(0x1_8000));
        // 1.5 MB: the last half megabyte is there twice.
        assert_eq!(at(Mapping::HiRom, 0xd8_0000), Some(0x10_0000));
    }

    #[test]
    fn detects_and_loads() {
        for (mapping, map, size) in [(Mapping::LoRom, 0x20, 0x8000), (Mapping::HiRom, 0x31, 0x1_0000)] {
            let mut bytes = rom(mapping, map, size);
            let image = SnesRom.load(&bytes).unwrap();
            assert_eq!((image.entry.addr, image.title.as_str()), (0x8000, "TEST"));
            assert_eq!(Header::parse(&bytes).unwrap().0.mapping, mapping);
            // With a copier header it is the same.
            bytes.splice(0..0, [0; 512]);
            assert_eq!(SnesRom.detect(&bytes).unwrap().confidence, 90);
        }
        assert!(SnesRom.detect(&[0; 0x8000]).is_none());
        let mut chip = rom(Mapping::LoRom, 0x20, 0x8000);
        chip[0x7fd6] = 0x13;
        assert!(SnesRom.load(&chip).unwrap_err().contains("Super FX"));
    }

    #[test]
    fn mirrors_are_added_when_used() {
        let mut image = SnesRom.load(&rom(Mapping::LoRom, 0x30, 0x8000)).unwrap();
        assert!(image.is_executable(0x80_8000) && !image.is_executable(0x01_8000));
        assert!(add_mirror(&mut image, 0x01_8000) && image.is_executable(0x01_8000));
        assert!(!add_mirror(&mut image, 0x7e_8000));
    }
}
