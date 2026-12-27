//! Sega Master System support for the lifter.
//!
//! An image holds the program ROM in banks of 16 KB, the first at `$0000`, the
//! second at `$4000` and the others at `$8000`, where the CPU usually sees them.

use lift_core::*;
use std::ops::Range;

pub const BANK: usize = 0x4000;

/// What the header of an export cartridge starts with.
pub const SIGNATURE: &[u8; 8] = b"TMR SEGA";

/// The chip on the cartridge that switches banks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mapper {
    /// Up to 48 KB, which is all the CPU can see at once.
    None,
    /// Registers at `$FFFC` to `$FFFF`.
    Sega,
    /// Registers at `$0000`, `$4000` and `$8000`.
    Codemasters,
    /// Korean: one register at `$A000` for the third slot.
    Korean,
    /// Korean, after the MSX: four registers at `$0000` for banks of 8 KB.
    Msx,
    /// The same chip, starting up with the last bank at `$0000`.
    Nemesis,
    /// The Australian 4 PAK All Action: registers at `$3FFE`, `$7FFF`, `$BFFF`.
    FourPak,
}

impl Mapper {
    /// Which chip a ROM needs, going by its size and checksum.
    pub fn of(rom: &[u8]) -> Mapper {
        let word = |at: usize| rom.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
        // Codemasters cartridges have their checksum and what it lacks to zero.
        let (sum, rest) = (word(0x7fe6), word(0x7fe8));
        // How often the program stores to an address: `ld (nn), a`.
        let stores = |a: u16| rom.windows(3).filter(|w| w[0] == 0x32 && u16::from_le_bytes([w[1], w[2]]) == a).count();
        let large = rom.len() > 3 * BANK;
        if rom.len() > 2 * BANK && sum != 0 && sum.wrapping_add(rest) == 0 {
            Mapper::Codemasters
        } else if large && stores(0x3ffe) > 0 && stores(0x7fff) > 0 && stores(0xbfff) > 0 {
            Mapper::FourPak
        } else if large && stores(0xffff) == 0 && stores(2) > 0 && stores(3) > 0 {
            // Nemesis starts with `di` in its last bank instead of its first.
            let last = rom[(rom.len() - 1) / 0x2000 * 0x2000];
            if rom[0] != 0xf3 && last == 0xf3 {
                Mapper::Nemesis
            } else {
                Mapper::Msx
            }
        } else if large && stores(0xffff) == 0 && stores(0xa000) > 0 {
            Mapper::Korean
        } else if large {
            Mapper::Sega
        } else {
            Mapper::None
        }
    }

    /// The size of the banks the chip switches.
    pub fn bank_size(self) -> usize {
        match self {
            Mapper::Msx | Mapper::Nemesis => BANK / 2,
            _ => BANK,
        }
    }

    /// The parts of the address space that hold ROM, for `banks` of them.
    pub fn windows(self, banks: usize) -> Vec<Window> {
        let w = |range, fixed, usual| Window { range, fixed, usual };
        let slot = |range, bank: u64| match self {
            Mapper::None => w(range, Some(bank), None),
            _ => w(range, None, (bank < 2).then_some(bank)),
        };
        if self.bank_size() < BANK {
            // Six slots of 8K; the first two never move.
            let fixed = |n: u64| if self == Mapper::Nemesis && n == 0 { banks as u64 - 1 } else { n };
            return (0..6u64)
                .map(|n| {
                    let range = n * 0x2000..(n + 1) * 0x2000;
                    w(range, (n < 2).then(|| fixed(n)), (n >= 2).then_some(n))
                })
                .collect();
        }
        if self == Mapper::Korean {
            return vec![w(0..0x4000, Some(0), None), w(0x4000..0x8000, Some(1), None), w(0x8000..0xc000, None, Some(2))];
        }
        let mut all = vec![];
        if self == Mapper::Sega {
            // The first kilobyte, with the interrupt handlers, never moves.
            all.push(w(0..0x400, Some(0), None));
            all.push(slot(0x400..0x4000, 0));
        } else {
            all.push(slot(0..0x4000, 0));
        }
        all.push(slot(0x4000..0x8000, 1));
        all.push(slot(0x8000..0xc000, 2));
        all
    }

    pub fn switch(self) -> Option<Switch> {
        let at = |first, last| Some(Switch { mask: 0xffff, first, last, on_read: false });
        match self {
            Mapper::None => None,
            Mapper::Sega => at(0xfffc, 0xffff),
            Mapper::Codemasters => at(0, 0xbfff),
            Mapper::Korean => at(0xa000, 0xa000),
            Mapper::Msx | Mapper::Nemesis => at(0, 3),
            Mapper::FourPak => at(0x3ffe, 0xbfff),
        }
    }
}

/// Where the header is, if there is one.
pub fn header(rom: &[u8]) -> Option<usize> {
    [0x7ff0, 0x3ff0, 0x1ff0].into_iter().find(|&at| rom.get(at..at + 8) == Some(SIGNATURE.as_slice()))
}

/// Drop the 512 bytes some copying devices put in front.
pub fn strip(bytes: &[u8]) -> &[u8] {
    if bytes.len() % BANK == 512 {
        &bytes[512..]
    } else {
        bytes
    }
}

/// Where a bank is normally seen.
pub fn base(bank: usize) -> u64 {
    (bank.min(2) * BANK) as u64
}

/// The work RAM of 8 KB is there twice.
pub fn canonical(a: u64) -> u64 {
    if a >= 0xe000 {
        a - 0x2000
    } else {
        a
    }
}

/// Where a bank of 8 KB is normally seen. Those that move go to the slot most
/// of their jumps lead to.
fn small_home(mapper: Mapper, n: usize, banks: usize, bank: &[u8]) -> u64 {
    if mapper == Mapper::Nemesis && n == banks - 1 {
        return 0;
    }
    if n < 6 {
        return n as u64 * 0x2000;
    }
    let mut votes = [0u32; 4];
    for w in bank.windows(3).filter(|w| matches!(w[0], 0xc3 | 0xcd)) {
        let slot = u16::from_le_bytes([w[1], w[2]]) as usize / 0x2000;
        if let Some(v) = slot.checked_sub(2).and_then(|s| votes.get_mut(s)) {
            *v += 1;
        }
    }
    let best = (0..4).rev().max_by_key(|&s| votes[s]).unwrap_or(0);
    (best as u64 + 2) * 0x2000
}

pub struct MasterSystemRom;

impl BinaryFormat for MasterSystemRom {
    fn detect(&self, bytes: &[u8]) -> Option<Detection> {
        let rom = strip(bytes);
        let found =
            |confidence, evidence| Some(Detection { format: "Master System ROM", isa: Isa::Z80, confidence, evidence });
        if let Some(at) = header(rom) {
            let region = rom.get(at + 15).map_or(0, |b| b >> 4);
            let mut evidence = vec!["Sega header".to_string(), format!("{:?} mapper", Mapper::of(rom))];
            if (5..=7).contains(&region) {
                evidence.push("made for the Game Gear".into());
            }
            return found(95, evidence);
        }
        // Japanese cartridges and many homebrew ones have no header. Nearly all
        // programs start by disabling interrupts and choosing mode 1.
        let sized = !rom.is_empty() && rom.len() <= 0x10_0000 && rom.len().is_multiple_of(0x2000);
        if sized && rom[0] == 0xf3 && rom[1..32].windows(2).any(|w| w == [0xed, 0x56]) {
            return found(40, vec!["starts with `di` and `im 1`".into()]);
        }
        None
    }

    fn load(&self, bytes: &[u8]) -> Result<Image, String> {
        let rom = strip(bytes);
        if rom.is_empty() || rom.len() > 256 * BANK {
            return Err(format!("a Master System ROM cannot have {} bytes", rom.len()));
        }
        if header(rom).is_some_and(|at| rom.get(at + 15).is_some_and(|b| (5..=7).contains(&(b >> 4)))) {
            return Err("Game Gear cartridges are not supported yet".into());
        }
        let mapper = Mapper::of(rom);
        let size = mapper.bank_size();
        let banks = rom.len().div_ceil(size);
        let segments = rom
            .chunks(size)
            .enumerate()
            .map(|(n, bank)| {
                let mut bytes = bank.to_vec();
                bytes.resize(size, 0xff);
                let home = if size < BANK { small_home(mapper, n, banks, &bytes) } else { base(n) };
                Segment {
                    name: format!("rom{n}"),
                    addr: (n as u64) << 16 | home,
                    bytes,
                    executable: true,
                    read_only: true,
                }
            })
            .collect();
        // Reset, the video interrupt and the pause button.
        let entry = CodeAddr::new(0, 0);
        let mut functions = vec![Symbol { at: entry, name: "start".into() }];
        for (at, name) in [(0x38, "interrupt"), (0x66, "pause")] {
            if rom.get(at).is_some_and(|&op| op != 0xff && op != 0) {
                functions.push(Symbol { at: CodeAddr::new(at as u64, 0), name: name.into() });
            }
        }
        Ok(Image {
            format: "Master System ROM",
            isa: Isa::Z80,
            platform: PlatformId::MasterSystem,
            title: String::new(),
            segments,
            volatile: vec![],
            banking: Some(Banking { windows: mapper.windows(banks), canonical, switch: mapper.switch() }),
            entry,
            functions,
        })
    }
}

pub struct MasterSystem;

impl Platform for MasterSystem {
    /// The Z80 backend counts cycles itself.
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

    fn rom(banks: usize, region: u8) -> Vec<u8> {
        let mut b = vec![0; banks * BANK];
        b[0x7ff0..0x7ff8].copy_from_slice(SIGNATURE);
        b[0x7fff] = region << 4;
        b
    }

    #[test]
    fn banks_and_addresses() {
        let i = MasterSystemRom.load(&rom(8, 4)).unwrap();
        let at: Vec<u64> = i.segments.iter().take(4).map(|s| s.addr).collect();
        assert_eq!(at, [0, 0x1_4000, 0x2_8000, 0x3_8000]);
        assert_eq!(i.resolve(i.entry, 0x4000), None, "can be switched");
        assert_eq!(i.resolve(CodeAddr::new(0x2_8000, 0), 0xbfff), Some(0x2_bfff));
        assert_eq!(i.resolve(CodeAddr::new(0x2_8000, 0), 0x0038), Some(0x38));
        assert_eq!(i.resolve(i.entry, 0xe123), Some(0xc123));

        let flat = MasterSystemRom.load(&rom(2, 4)).unwrap();
        assert_eq!(flat.resolve(flat.entry, 0x4000), Some(0x1_4000));
    }

    #[test]
    fn detects_mappers_and_other_consoles() {
        assert_eq!(MasterSystemRom.detect(&rom(2, 4)).unwrap().confidence, 95);
        let mut copied = vec![0; 512];
        copied.extend(rom(2, 4));
        assert!(MasterSystemRom.load(&copied).is_ok());
        assert!(MasterSystemRom.load(&rom(2, 6)).unwrap_err().contains("Game Gear"));
        assert!(MasterSystemRom.detect(&[0; 0x8000]).is_none());

        let mut codemasters = rom(8, 4);
        codemasters[0x7fe6..0x7fea].copy_from_slice(&[0x34, 0x12, 0xcc, 0xed]);
        assert_eq!(Mapper::of(&codemasters), Mapper::Codemasters);
        assert_eq!(Mapper::of(&rom(8, 4)), Mapper::Sega);
        assert_eq!(Mapper::of(&rom(3, 4)), Mapper::None);

        let storing = |addresses: &[u16]| {
            let mut b = rom(8, 4);
            for (n, a) in addresses.iter().enumerate() {
                b[0x100 + n * 3..][..3].copy_from_slice(&[0x32, *a as u8, (a >> 8) as u8]);
            }
            b
        };
        assert_eq!(Mapper::of(&storing(&[0xa000])), Mapper::Korean);
        assert_eq!(Mapper::of(&storing(&[0xa000, 0xffff])), Mapper::Sega);
        assert_eq!(Mapper::of(&storing(&[2, 3])), Mapper::Msx);
        assert_eq!(Mapper::of(&storing(&[0x3ffe, 0x7fff, 0xbfff])), Mapper::FourPak);
        let msx = MasterSystemRom.load(&storing(&[2, 3])).unwrap();
        assert_eq!(msx.segments.len(), 16);
        assert_eq!(msx.resolve(msx.entry, 0x2000), Some(0x1_2000));
        assert_eq!(msx.resolve(msx.entry, 0x4000), None, "can be switched");
    }
}
