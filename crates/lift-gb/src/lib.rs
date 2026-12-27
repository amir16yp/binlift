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
    /// An MBC1 wired for several games of 256 KB each.
    Mbc1Multi,
    /// Hudson's chips, with an infrared port.
    HuC1,
    HuC3,
    /// The Game Boy Camera, without its sensor.
    Camera,
    /// Unlicensed boards that switch all 32 KB, by the address written to.
    WisdomTree,
    /// A collection with a menu, which confines the chip to one game.
    Mmm01,
    Mbc6,
    Mbc7,
    /// Bandai's chip in the Tamagotchi games.
    Tama5,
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
        // The menu of an MMM01 collection, at its end, is what runs first.
        let b = &b[menu(b)..];
        let kind = b[0x147];
        let mapper = match kind {
            // Wisdom Tree cartridges do not say that they have a controller.
            0x00 if b.len() > 2 * BANK && b.len().is_multiple_of(2 * BANK) => Mapper::WisdomTree,
            0x00 | 0x08 | 0x09 => Mapper::None,
            // Collections have a second logo where the second game starts.
            0x01..=0x03 if b.len() == 64 * BANK && b[0x10 * BANK + 0x104..].starts_with(&LOGO) => Mapper::Mbc1Multi,
            0x01..=0x03 => Mapper::Mbc1,
            0x0b..=0x0d => Mapper::Mmm01,
            0x20 => Mapper::Mbc6,
            0x22 => Mapper::Mbc7,
            0xfd => Mapper::Tama5,
            0x05 | 0x06 => Mapper::Mbc2,
            0x0f..=0x13 => Mapper::Mbc3,
            0x19..=0x1e => Mapper::Mbc5,
            0xfc => Mapper::Camera,
            0xfe => Mapper::HuC3,
            0xff => Mapper::HuC1,
            _ => return Some(Err(format!("Game Boy cartridge type {kind:#04x} is not supported yet"))),
        };
        let ram_len = match (mapper, b[0x149]) {
            // 512 nibbles inside the controller.
            (Mapper::Mbc2, _) => 512,
            (Mapper::Camera, _) => 0x2_0000,
            (Mapper::Mbc6, _) => 0x8000,
            (Mapper::Mbc7, _) => 256,
            (Mapper::Tama5, _) => 32,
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
            battery: matches!(kind, 0x03 | 0x06 | 0x09 | 0x0f | 0x10 | 0x13 | 0x1b | 0x1e | 0x0d | 0x20 | 0x22 | 0xfc | 0xfd | 0xfe | 0xff),
            clock: matches!(kind, 0x0f | 0x10),
            rumble: matches!(kind, 0x1c..=0x1e),
        }))
    }

    /// The parts of the address space that hold ROM, for a ROM of `banks`.
    pub fn windows(&self, banks: usize) -> Vec<Window> {
        let w = |range, fixed, usual| Window { range, fixed, usual };
        // A large MBC1 cartridge can switch the lower half, too.
        let moves = match self.mapper {
            Mapper::Mbc1 => banks > 32,
            Mapper::Mbc1Multi | Mapper::WisdomTree | Mapper::Mmm01 => true,
            _ => false,
        };
        let low = if moves {
            w(0..0x4000, None, Some(0))
        } else {
            w(0..0x4000, Some(0), None)
        };
        // The MBC6 switches each half of this by itself.
        if self.mapper == Mapper::Mbc6 {
            return vec![low, w(0x4000..0x6000, None, None), w(0x6000..0x8000, None, None)];
        }
        let high = w(0x4000..0x8000, (self.mapper == Mapper::None).then_some(1), None);
        vec![low, high]
    }
}

/// Where the header of the program that starts is: at the last 32 KB for an
/// MMM01, else at the beginning.
pub fn menu(b: &[u8]) -> usize {
    let at = b.len().saturating_sub(2 * BANK);
    let there = at > 0 && b[at..].get(0x104..0x10c) == Some(LOGO.as_slice());
    if there && matches!(b[at + 0x147], 0x0b..=0x0d) {
        at
    } else {
        0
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
        let format = if b[menu(b) + 0x143] & 0x80 != 0 { "Game Boy Color ROM" } else { "Game Boy ROM" };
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
        // The bank that holds the program that starts.
        let start = menu(b) / BANK;
        let segments = b
            .chunks(BANK)
            .enumerate()
            .map(|(n, bank)| Segment {
                name: format!("rom{n}"),
                // In a collection, every game has a first bank of its own.
                addr: (n as u64) << 16
                    | if n == 0 || n == start || h.mapper == Mapper::Mmm01 && bank[0x104..0x10c] == LOGO {
                        0
                    } else {
                        BANK as u64
                    },
                bytes: bank.to_vec(),
                executable: true,
                read_only: true,
            })
            .collect();
        let first = (start as u64) << 16;
        let entry = CodeAddr::new(first | 0x100, 0);
        let mut functions = vec![Symbol { at: entry, name: "start".into() }];
        // Interrupt handlers, where the cartridge has any.
        for (at, name) in [(0x40, "vblank"), (0x48, "stat"), (0x50, "timer"), (0x58, "serial"), (0x60, "joypad")] {
            let op = b[start * BANK + at];
            if op != 0xff && op != 0 {
                functions.push(Symbol { at: CodeAddr::new(first | at as u64, 0), name: name.into() });
            }
        }
        Ok(Image {
            format: if h.colour { "Game Boy Color ROM" } else { "Game Boy ROM" },
            isa: Isa::Sm83,
            platform: PlatformId::GameBoy,
            title: title(&b[menu(b)..]),
            segments,
            volatile: vec![],
            banking: Some(Banking {
                windows: h.windows(banks),
                canonical,
                switch: (h.mapper != Mapper::None).then(|| {
                    // The TAMA5 takes its commands where RAM would be.
                    let (first, last) = if h.mapper == Mapper::Tama5 { (0xa000, 0xbfff) } else { (0, 0x7fff) };
                    Switch { mask: 0xffff, first, last, on_read: false }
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
    fn exact_interrupts(&self) -> bool {
        true
    }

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
    fn a_call_goes_to_the_bank_just_selected() {
        let mut b = rom(0x11, 8, 0);
        let mut put = |at: usize, code: &[u8]| b[at..at + code.len()].copy_from_slice(code);
        // RST $10 switches banks.
        put(0x10, &[0xea, 0x00, 0x20, 0xc9]);
        put(0x100, &[0xc3, 0x50, 0x01]);
        // LD A,3; RST $10; CALL $4000; CALL $4010; JR -2
        put(0x150, &[0x3e, 0x03, 0xd7, 0xcd, 0x00, 0x40, 0xcd, 0x10, 0x40, 0x18, 0xfe]);
        for bank in 1..8 {
            put(bank * BANK, &[0x3c, 0xc9]);
            put(bank * BANK + 0x10, &[0x3d, 0xc9]);
        }
        let image = GameBoyRom.load(&b).unwrap();
        let p = lift_analysis::discover(&lift_sm83::SM83, &GameBoy, &image, &Default::default());
        for cpu in [0x4000, 0x4010] {
            let banks: Vec<u64> = p.functions.keys().filter(|f| f.addr & 0xffff == cpu).map(|f| f.addr >> 16).collect();
            assert_eq!(banks, [3], "{cpu:#x}");
        }
    }

    #[test]
    fn rejects_what_it_cannot_run() {
        assert!(GameBoyRom.load(&rom(0x04, 2, 0)).unwrap_err().contains("0x04"));
        assert!(GameBoyRom.load(&rom(0, 3, 0)).is_err());
        assert!(GameBoyRom.detect(&[0; 0x8000]).is_none());
        assert_eq!(GameBoyRom.detect(&rom(0, 2, 0)).unwrap().confidence, 96);
    }
}
