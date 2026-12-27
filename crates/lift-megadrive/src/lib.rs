//! Sega Mega Drive (Genesis) support for the lifter.
//!
//! Image addresses are CPU addresses: the ROM starts at 0. Cartridges with
//! more than 4 MB switch banks of 512 KB, as Super Street Fighter II does.
//! Code is found in what is mapped at first; the rest is kept at [`BEYOND`].
//! Banks that a trial run switches in are lifted as pieces of their own.

mod eeprom;

pub use eeprom::{Eeprom, Wiring};

use lift_core::*;
use std::borrow::Cow;
use std::ops::Range;

/// The largest ROM that fits the address space without bank switching.
pub const MAX_ROM: usize = 0x40_0000;
/// Where the image keeps the part of a larger ROM that only shows after
/// switching.
pub const BEYOND: u64 = 0x100_0000;
/// The size of a switched bank. The first one never moves.
pub const PAGE: usize = 0x8_0000;
/// Where the image says which lifted pieces are for switched banks: for each,
/// in the order of their numbers, the place and the bank in it, as two 32-bit
/// little-endian words.
pub const PLACES: u64 = 0x2000_0000;

/// Undo the format of the Super Magic Drive: 512 bytes of header, then blocks
/// of 16 KB with the odd bytes before the even ones.
pub fn rom_from(file: &[u8]) -> Cow<'_, [u8]> {
    let interleaved = file.len() % 0x4000 == 512 && file.get(8..10) == Some(&[0xaa, 0xbb]);
    if !interleaved {
        return file.into();
    }
    let mut rom = Vec::with_capacity(file.len() - 512);
    for block in file[512..].as_chunks::<0x4000>().0 {
        let (odd, even) = block.split_at(0x2000);
        rom.extend(even.iter().zip(odd).flat_map(|(&e, &o)| [e, o]));
    }
    rom.into()
}

/// Where a cartridge keeps its save memory.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SaveMemory {
    pub start: u32,
    /// The last address.
    pub end: u32,
}

/// What the cartridge says about itself.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Header {
    pub title: String,
    pub save: Option<SaveMemory>,
    /// The save chip of the cartridges that have no save memory.
    pub eeprom: Option<Eeprom>,
    /// Made for machines of Japan, America and Europe.
    pub japan: bool,
    pub america: bool,
    pub europe: bool,
}

impl Header {
    pub fn parse(rom: &[u8]) -> Option<Header> {
        let name = rom.get(0x100..0x110)?;
        if !name.starts_with(b"SEGA") && !name.starts_with(b" SEGA") {
            return None;
        }
        let header = rom.get(..0x200)?;
        let long = |at: usize| u32::from_be_bytes(header[at..at + 4].try_into().unwrap());
        // The overseas name, or else the domestic one, without the padding.
        let title = [0x150, 0x120].into_iter().find_map(|at| {
            let text: String = header[at..at + 48].iter().map(|&c| c as char).filter(char::is_ascii).collect();
            let words: Vec<&str> = text.split(|c: char| c.is_whitespace() || c.is_control()).collect();
            let title = words.into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
            (!title.is_empty()).then_some(title)
        });
        let save = (header[0x1b0..0x1b2] == *b"RA")
            .then(|| SaveMemory { start: long(0x1b4) & 0xff_ffff, end: long(0x1b8) & 0xff_ffff })
            .filter(|s| s.start >= 0x20_0000 && s.end >= s.start && s.end - s.start < 0x1_0000);

        // Letters for the regions, or else a hex digit with a bit for each.
        let codes = &header[0x1f0..0x1f3];
        let letter = |c| codes.contains(&c);
        let (mut japan, mut america, mut europe) = (letter(b'J'), letter(b'U'), letter(b'E'));
        if !(japan || america || europe) {
            let digit = (codes[0] as char).to_digit(16).unwrap_or(0);
            (japan, america, europe) = (digit & 1 != 0, digit & 4 != 0, digit & 8 != 0);
        }
        let eeprom = Eeprom::find(header);
        let save = save.filter(|_| eeprom.is_none());
        Some(Header { title: title.unwrap_or_default(), save, eeprom, japan, america, europe })
    }
}

pub struct MegaDriveRom;

impl BinaryFormat for MegaDriveRom {
    fn detect(&self, b: &[u8]) -> Option<Detection> {
        let rom = rom_from(b);
        Header::parse(&rom)?;
        let mut evidence = vec!["\"SEGA\" at $100".to_string()];
        if matches!(rom, Cow::Owned(_)) {
            evidence.push("interleaved (SMD)".into());
        }
        Some(Detection { format: "Mega Drive ROM", isa: Isa::M68000, confidence: 95, evidence })
    }

    fn load(&self, b: &[u8]) -> Result<Image, String> {
        let mut rom = rom_from(b).into_owned();
        let header = Header::parse(&rom).ok_or("no Mega Drive cartridge header")?;
        // The registers name 64 banks.
        if rom.len() > 64 * PAGE {
            return Err("no Mega Drive cartridge has more than 32 MB".into());
        }
        rom.resize(rom.len().next_multiple_of(2), 0xff);
        let beyond = rom.split_off(rom.len().min(MAX_ROM));
        let long = |at: usize| u32::from_be_bytes(rom[at..at + 4].try_into().unwrap());
        let code = |at: usize| {
            let a = long(at) & 0xff_ffff;
            (a >= 0x200 && a & 1 == 0 && (a as usize) < rom.len()).then(|| CodeAddr::new(a as u64, 0))
        };
        let entry = code(4).ok_or("the reset vector does not point into the cartridge")?;

        let mut functions = vec![Symbol { at: entry, name: "reset".into() }];
        let interrupts = [(26, "external"), (28, "hblank"), (30, "vblank")];
        let traps = (32..48).map(|n| (n, "trap"));
        let errors = (2..12).map(|n| (n, "exception"));
        for (vector, name) in interrupts.into_iter().chain(traps).chain(errors) {
            if let Some(at) = code(4 * vector) {
                if !functions.iter().any(|f| f.at == at) {
                    functions.push(Symbol { at, name: format!("{name}_{vector}") });
                }
            }
        }

        // Save memory that covers ROM makes what is read there vary.
        let size = rom.len() as u64;
        // So does a serial chip that lies over it.
        let chip = header.eeprom.map(|e| match e.wiring {
            Wiring::Codemasters => 0x38_0000..0x38_0002,
            _ => 0x20_0000..0x20_0002,
        });
        let mut volatile: Vec<Range<u64>> = header
            .save
            .map(|s| s.start as u64..s.end as u64 + 1)
            .or(chip)
            .map(|r| r.start..r.end.min(size))
            .filter(|r| !r.is_empty())
            .into_iter()
            .collect();
        let mut segments =
            vec![Segment { name: "rom".into(), addr: 0, bytes: rom, executable: true, read_only: true }];
        if !beyond.is_empty() {
            // Other banks can appear anywhere but in the first.
            volatile.retain(|r| r.start < PAGE as u64);
            volatile.push(PAGE as u64..size);
            let bytes = beyond;
            segments.push(Segment { name: "banks".into(), addr: BEYOND, bytes, executable: false, read_only: true });
        }
        Ok(Image {
            format: "Mega Drive ROM",
            isa: Isa::M68000,
            platform: PlatformId::MegaDrive,
            title: header.title,
            segments,
            volatile,
            banking: None,
            entry,
            functions,
        })
    }
}

pub struct MegaDrive;

impl Platform for MegaDrive {
    /// The 68000 lifter counts master clocks itself.
    fn exact_interrupts(&self) -> bool {
        true
    }

    fn cycles(&self, _: CodeAddr, _: u32) -> u32 {
        0
    }
    fn may_switch(&self, image: &Image, from: u64, to: u64) -> bool {
        // Only large cartridges switch, and never the first bank.
        image.segment(BEYOND).is_some() && (PAGE as u64..MAX_ROM as u64).contains(&to) && from / PAGE as u64 != to / PAGE as u64
    }
    fn extract_assets(&self, _: &Image, _: &[Range<u64>]) -> Vec<Asset> {
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cartridge() -> Vec<u8> {
        let mut rom = vec![0; 0x8000];
        rom[0x100..0x10f].copy_from_slice(b"SEGA MEGA DRIVE");
        rom[0x150..0x180].fill(b' ');
        rom[0x150..0x159].copy_from_slice(b"TWO  WORD");
        rom[0x1f0] = b'E';
        rom[4..8].copy_from_slice(&0x200u32.to_be_bytes());
        rom
    }

    #[test]
    fn detects_and_loads() {
        let rom = cartridge();
        let image = MegaDriveRom.load(&rom).unwrap();
        assert_eq!((image.entry.addr, image.title.as_str()), (0x200, "TWO WORD"));
        assert!(image.big_endian());
        let header = Header::parse(&rom).unwrap();
        assert_eq!((header.japan, header.america, header.europe, header.save), (false, false, true, None));
        assert!(MegaDriveRom.detect(&[0; 0x8000]).is_none());

        // A serial chip, by the product code or by the header.
        let mut known = cartridge();
        known[0x180..0x18e].copy_from_slice(b"GM T-50176 -00");
        let chip = Header::parse(&known).unwrap().eeprom.unwrap();
        assert_eq!((chip.size, chip.wiring), (128, Wiring::ElectronicArts));
        let mut marked = cartridge();
        marked[0x1b0..0x1b4].copy_from_slice(&[b'R', b'A', 0xe8, 0x40]);
        marked[0x1b4..0x1bc].copy_from_slice(&[0, 0x20, 0, 1, 0, 0x20, 0, 1]);
        let header = Header::parse(&marked).unwrap();
        assert_eq!((header.save, header.eeprom.map(|e| e.wiring)), (None, Some(Wiring::Sega)));
    }

    #[test]
    fn large_cartridges() {
        let mut rom = cartridge();
        rom.resize(0x50_0000, 7);
        let image = MegaDriveRom.load(&rom).unwrap();
        let sizes: Vec<_> = image.segments.iter().map(|s| (s.addr, s.bytes.len())).collect();
        assert_eq!(sizes, [(0, MAX_ROM), (BEYOND, 0x10_0000)]);
        assert_eq!(image.volatile.as_slice(), std::slice::from_ref(&(PAGE as u64..MAX_ROM as u64)));
        let may = |from: usize, to: usize| MegaDrive.may_switch(&image, from as u64, to as u64);
        assert!(may(0x200, PAGE) && may(PAGE, 2 * PAGE));
        assert!(!may(PAGE, PAGE + 2) && !may(PAGE, 0x200) && !may(0x200, 0xff_0000));
    }

    #[test]
    fn interleaved_dumps() {
        let rom = cartridge();
        let mut smd = vec![0; 512];
        smd[8..10].copy_from_slice(&[0xaa, 0xbb]);
        for block in rom.chunks(0x4000) {
            smd.extend(block.iter().skip(1).step_by(2));
            smd.extend(block.iter().step_by(2));
        }
        assert_eq!(*rom_from(&smd), rom[..]);
        assert!(MegaDriveRom.detect(&smd).unwrap().evidence.len() == 2);
    }
}
