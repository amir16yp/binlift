//! Game Boy and Game Boy Color support for the lifter.
//!
//! An image holds the program ROM in banks of 16 KB, the first at `$0000` and
//! the others at `$4000`, where the CPU usually sees them.

use lift_core::*;
use std::ops::Range;

pub const BANK: usize = 0x4000;

/// The start of the logo every cartridge must carry.
pub const LOGO: [u8; 8] = [0xce, 0xed, 0x66, 0x66, 0xcc, 0x0d, 0x00, 0x0b];

/// The bank controller on the cartridge.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mapper {
    None,
    Mbc1,
    Mbc2,
    Mbc3,
    Mbc5,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Header {
    pub mapper: Mapper,
    /// Made for the Game Boy Color, or able to use it.
    pub colour: bool,
    pub ram_len: usize,
    pub battery: bool,
    /// An MBC3 with a real-time clock.
    pub clock: bool,
    /// An MBC5 whose RAM bank register also drives a motor.
    pub rumble: bool,
}

impl Header {
    /// `None` if this is not a cartridge; `Err` names what is not supported.
    pub fn parse(b: &[u8]) -> Option<Result<Header, String>> {
        if b.len() < 2 * BANK || b[0x104..0x10c] != LOGO {
            return None;
        }
        let kind = b[0x147];
        let mapper = match kind {
            0x00 | 0x08 | 0x09 => Mapper::None,
            0x01..=0x03 => Mapper::Mbc1,
            0x05 | 0x06 => Mapper::Mbc2,
            0x0f..=0x13 => Mapper::Mbc3,
            0x19..=0x1e => Mapper::Mbc5,
            _ => return Some(Err(format!("Game Boy cartridge type {kind:#04x} is not supported yet"))),
        };
        let ram_len = match (mapper, b[0x149]) {
            // 512 nibbles inside the controller.
            (Mapper::Mbc2, _) => 512,
            (_, 1) => 0x800,
            (_, 2) => 0x2000,
            (_, 3) => 0x8000,
            (_, 4) => 0x2_0000,
            (_, 5) => 0x1_0000,
            _ => 0,
        };
        Some(Ok(Header {
            mapper,
            colour: b[0x143] & 0x80 != 0,
            ram_len,
            battery: matches!(kind, 0x03 | 0x06 | 0x09 | 0x0f | 0x10 | 0x13 | 0x1b | 0x1e),
            clock: matches!(kind, 0x0f | 0x10),
            rumble: matches!(kind, 0x1c..=0x1e),
        }))
    }

    /// The parts of the address space that hold ROM, for a ROM of `banks`.
    pub fn windows(&self, banks: usize) -> Vec<Window> {
        let w = |range, fixed, usual| Window { range, fixed, usual };
        // A large MBC1 cartridge can switch the lower half, too.
        let low = if self.mapper == Mapper::Mbc1 && banks > 32 {
            w(0..0x4000, None, Some(0))
        } else {
            w(0..0x4000, Some(0), None)
        };
        let high = w(0x4000..0x8000, (self.mapper == Mapper::None).then_some(1), None);
        vec![low, high]
    }
}

/// Echo RAM is the same memory as the work RAM below it.
pub fn canonical(a: u64) -> u64 {
    if (0xe000..0xfe00).contains(&a) {
        a - 0x2000
    } else {
        a
    }
}

/// Where in the ROM an image address is.
pub fn offset(addr: u64) -> Option<usize> {
    let (bank, cpu) = ((addr >> 16) as usize, (addr & 0xffff) as usize);
    (addr < 0x200_0000 && cpu < 2 * BANK).then_some(bank * BANK + (cpu & (BANK - 1)))
}

/// The title in the header, as far as it is text.
fn title(b: &[u8]) -> String {
    // Colour cartridges use the last bytes for other things.
    let end = if b[0x143] & 0x80 != 0 { 0x13f } else { 0x144 };
    let text = b[0x134..end].iter().take_while(|c| (0x20..0x7f).contains(*c));
    text.map(|&c| c as char).collect::<String>().trim().to_string()
}

pub struct GameBoyRom;

impl BinaryFormat for GameBoyRom {
    fn detect(&self, b: &[u8]) -> Option<Detection> {
        let header = Header::parse(b)?;
        let checksum = b[0x134..0x14d].iter().fold(0u8, |s, &x| s.wrapping_sub(x).wrapping_sub(1));
        let good = checksum == b[0x14d];
        let mut evidence = vec!["cartridge header with logo".into()];
        if good {
            evidence.push("header checksum".into());
        }
        if let Ok(h) = header {
            evidence.push(format!("{:?} mapper", h.mapper));
        }
        let format = if b[0x143] & 0x80 != 0 { "Game Boy Color ROM" } else { "Game Boy ROM" };
        Some(Detection { format, isa: Isa::Sm83, confidence: if good { 96 } else { 70 }, evidence })
    }

    fn load(&self, b: &[u8]) -> Result<Image, String> {
        let h = Header::parse(b).ok_or("no Game Boy cartridge header")??;
        let banks = b.len().div_ceil(BANK);
        if !b.len().is_multiple_of(BANK) || banks > 512 {
            return Err(format!("a Game Boy ROM cannot have {} bytes", b.len()));
        }
        if h.mapper == Mapper::None && banks != 2 {
            return Err(format!("a cartridge without bank controller cannot have {} bytes", b.len()));
        }
        let segments = b
            .chunks(BANK)
            .enumerate()
            .map(|(n, bank)| Segment {
                name: format!("rom{n}"),
                addr: (n as u64) << 16 | if n == 0 { 0 } else { BANK as u64 },
                bytes: bank.to_vec(),
                executable: true,
                read_only: true,
            })
            .collect();
        let entry = CodeAddr::new(0x100, 0);
        let mut functions = vec![Symbol { at: entry, name: "start".into() }];
        // Interrupt handlers, where the cartridge has any.
        for (at, name) in [(0x40, "vblank"), (0x48, "stat"), (0x50, "timer"), (0x58, "serial"), (0x60, "joypad")] {
            if b[at] != 0xff && b[at] != 0 {
                functions.push(Symbol { at: CodeAddr::new(at as u64, 0), name: name.into() });
            }
        }
        Ok(Image {
            format: if h.colour { "Game Boy Color ROM" } else { "Game Boy ROM" },
            isa: Isa::Sm83,
            platform: PlatformId::GameBoy,
            title: title(b),
            segments,
            volatile: vec![],
            banking: Some(Banking {
                windows: h.windows(banks),
                canonical,
                switch: (h.mapper != Mapper::None).then_some(Switch {
                    mask: 0xffff,
                    first: 0,
                    last: 0x7fff,
                    on_read: false,
                }),
            }),
            entry,
            functions,
        })
    }
}

pub struct GameBoy;

impl Platform for GameBoy {
    /// The SM83 backend counts cycles itself.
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

    fn rom(kind: u8, banks: usize, colour: u8) -> Vec<u8> {
        let mut b = vec![0; banks * BANK];
        b[0x104..0x10c].copy_from_slice(&LOGO);
        b[0x134..0x138].copy_from_slice(b"TEST");
        (b[0x143], b[0x147]) = (colour, kind);
        b[0x14d] = b[0x134..0x14d].iter().fold(0u8, |s, &x| s.wrapping_sub(x).wrapping_sub(1));
        b
    }

    #[test]
    fn banks_and_addresses() {
        let i = GameBoyRom.load(&rom(1, 4, 0x80)).unwrap();
        assert_eq!((i.format, i.title.as_str()), ("Game Boy Color ROM", "TEST"));
        assert_eq!(i.segments.iter().map(|s| s.addr).collect::<Vec<_>>(), [0, 0x1_4000, 0x2_4000, 0x3_4000]);
        assert_eq!(i.resolve(i.entry, 0x4000), None, "can be switched");
        assert_eq!(i.resolve(CodeAddr::new(0x2_4000, 0), 0x7fff), Some(0x2_7fff));
        assert_eq!(i.resolve(CodeAddr::new(0x2_4000, 0), 0x0100), Some(0x100));
        assert_eq!(i.resolve(i.entry, 0xe123), Some(0xc123));
        assert_eq!(offset(0x3_4005), Some(3 * BANK + 5));
        assert_eq!(offset(0x147), Some(0x147));

        let flat = GameBoyRom.load(&rom(0, 2, 0)).unwrap();
        assert_eq!(flat.format, "Game Boy ROM");
        assert_eq!(flat.resolve(flat.entry, 0x4000), Some(0x1_4000));
    }

    #[test]
    fn rejects_what_it_cannot_run() {
        assert!(GameBoyRom.load(&rom(0x22, 2, 0)).unwrap_err().contains("0x22"));
        assert!(GameBoyRom.load(&rom(0, 4, 0)).is_err());
        assert!(GameBoyRom.detect(&[0; 0x8000]).is_none());
        assert_eq!(GameBoyRom.detect(&rom(0, 2, 0)).unwrap().confidence, 96);
    }
}
