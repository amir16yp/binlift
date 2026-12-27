//! PC Engine and TurboGrafx-16 support for the lifter.
//!
//! The CPU sees its memory through eight windows of 8K, each of which can show
//! any bank of the card, RAM or the hardware. In an image, a bank is where the
//! code in it expects to be; see [`home`].

pub mod disc;

use lift_6502::opcode::{Mode, Op};
use lift_6502::HUC6280;
use lift_core::*;
use std::ops::Range;

/// Describes the card to the runtime. Not visible to the CPU.
pub const HEADER: u64 = 0x2000_0000;
pub const BANK: usize = 0x2000;
/// First image bank that is not part of the card. The hardware's number of the
/// bank is added to it.
pub const OTHER_BANKS: u32 = 0x1000;
/// Code that programs load to RAM is in the image, too. The hardware's number
/// of the bank follows, and then five bits that count its versions. A version
/// counts as mapped while all lifted code in it is unchanged.
pub const CODE_BANKS: u32 = 0x4000;
/// Image addresses (32 bits, little-endian) of bytes that the program changes
/// although they are part of such code. They are never lifted.
pub const PATCHED: u64 = 0x3000_0000;

/// The hardware's number of the bank of RAM that an image bank is a version of.
pub fn ram_bank(bank: u32) -> Option<u32> {
    (CODE_BANKS..CODE_BANKS + (0x100 << 5)).contains(&bank).then(|| (bank - CODE_BANKS) >> 5)
}

/// Street Fighter II', the only card with more than 1M, has its own switch.
const LARGE: usize = 0x28_0000;

const MAGIC: &[u8] = b"PCE\0";

/// What the runtime has to know besides the ROM.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Card {
    pub banks: usize,
    /// Writes to $1FF0-$1FF3 of the card select what its upper half shows.
    pub switched: bool,
    /// For the SuperGrafx, as far as one can tell.
    pub supergrafx: bool,
}

/// Whether the program uses hardware that only the SuperGrafx has: its second
/// video chip and what combines the pictures. In any other program, some of
/// these bytes may appear by accident, but not all of them.
fn uses_second_chip(rom: &[u8]) -> bool {
    let uses = |a: u8| {
        // Stores, and block transfers with a source and length around it.
        let store = |w: &[u8]| matches!(w[0], 0x8d | 0x9c | 0x8e | 0x8c) && w[1] == a && w[2] == 0;
        let block = |w: &[u8]| matches!(w[0], 0xe3 | 0xd3) && w[3] == a && w[4] == 0;
        rom.windows(5).any(|w| store(w) || block(w))
    };
    uses(8) && uses(0xe) && [0x10, 0x12, 0x13].into_iter().all(uses)
}

impl Card {
    /// The card and its contents in order.
    pub fn parse(file: &[u8]) -> Result<(Card, Vec<u8>), String> {
        // Copiers added a header of 512 bytes.
        let start = if file.len() % BANK == 512 { 512 } else { 0 };
        let mut rom = file[start..].to_vec();
        if rom.len() < BANK || !rom.len().is_multiple_of(BANK) {
            return Err(format!("a HuCard cannot have {} bytes", rom.len()));
        }
        if rom.len() > 0x10_0000 && rom.len() != LARGE {
            return Err("HuCards of more than 1M are not supported, except for the one with 2.5M".into());
        }
        // The data lines of the American console are in reverse. As the program
        // starts in the last window, the vector tells which kind of dump it is.
        if rom[BANK - 1] < 0xe0 && rom[BANK - 1].reverse_bits() >= 0xe0 {
            rom.iter_mut().for_each(|b| *b = b.reverse_bits());
        }
        let (banks, switched) = (rom.len() / BANK, rom.len() == LARGE);
        Ok((Card { banks, switched, supergrafx: uses_second_chip(&rom) }, rom))
    }

    pub fn from_header(h: &[u8]) -> Option<Card> {
        let h = h.strip_prefix(MAGIC)?;
        Some(Card {
            banks: u16::from_le_bytes([*h.first()?, *h.get(1)?]) as usize,
            switched: *h.get(2)? != 0,
            supergrafx: h.get(3).is_some_and(|b| *b != 0),
        })
    }

    fn header(&self) -> Vec<u8> {
        [MAGIC, &(self.banks as u16).to_le_bytes(), &[self.switched as u8, self.supergrafx as u8]].concat()
    }

    /// The bank of the ROM that is seen as bank `n` (below $80) of the machine.
    /// Cards that consist of two chips repeat them separately.
    pub fn rom_bank(&self, n: u8, selected: u8) -> usize {
        let n = n as usize;
        match (self.banks, n) {
            _ if self.switched && n >= 0x40 => 0x40 * (selected as usize + 1) + (n & 0x3f),
            (0x30, 0x40..) => 0x20 + (n & 0xf),
            (0x30, _) => n & 0x1f,
            (0x40, 0x40..) => 0x20 + (n & 0x1f),
            (0x60, 0x40..) => 0x40 + (n & 0x1f),
            _ => n % self.banks,
        }
    }
}

/// How often the program maps bank `n` to each window: `lda #n`, `tam #mask`.
fn mapped(rom: &[u8], n: usize) -> [u32; 8] {
    let mut votes = [0; 8];
    for w in rom.windows(4).filter(|w| w[0] == 0xa9 && w[1] as usize == n && w[2] == 0x53 && w[3].is_power_of_two()) {
        votes[w[3].trailing_zeros() as usize] += 8;
    }
    votes
}

/// The window a bank was linked for, judging by where the program maps it to
/// (`votes`) and by its jumps. Many go to other banks; those to what looks like
/// the beginning of a routine in this one, as it follows the end of another,
/// are the reliable ones.
fn home(bank: &[u8], mut votes: [u32; 8]) -> u64 {
    for (op, to) in lift_6502::absolute_operands(bank) {
        if !matches!(op, Op::Jmp | Op::Jsr) {
            continue;
        }
        let at = to as usize % BANK;
        let ends = |back: usize, op: &[u8]| at >= back && op.contains(&bank[at - back]);
        let begins = at == 0 || ends(1, &[0x60, 0x40]) || ends(2, &[0x80]) || ends(3, &[0x4c, 0x6c, 0x7c]);
        votes[to as usize / BANK] += if begins { 8 } else { 1 };
    }
    // The hardware, RAM and the first bank take up the others.
    let best = (2..7).rev().max_by_key(|&w| votes[w]).unwrap();
    (best * BANK) as u64
}

fn windows() -> Vec<Window> {
    let window = |n: u64| {
        let range: Range<u64> = n * BANK as u64..(n + 1) * BANK as u64;
        Window { range, fixed: None, usual: (n == 7).then_some(0) }
    };
    (0..8).map(window).collect()
}

fn word(b: &[u8], at: usize) -> u64 {
    u16::from_le_bytes([b[at], b[at + 1]]) as u64
}

pub struct HuCard;

impl BinaryFormat for HuCard {
    fn detect(&self, file: &[u8]) -> Option<Detection> {
        let (_, rom) = Card::parse(file).ok()?;
        let reset = word(&rom, 0x1ffe);
        if !(0xe000..0xfff0).contains(&reset) {
            return None;
        }
        // Programs begin by choosing the clock and setting up the windows.
        let start = &rom[reset as usize - 0xe000..BANK - 16];
        let mut at = 0;
        let (mut fast, mut maps) = (false, 0);
        for _ in 0..24 {
            let Some(&opcode) = start.get(at) else { break };
            let (op, mode) = HUC6280.table[opcode as usize];
            fast |= op == Op::Csh;
            maps += (op == Op::Tam) as u8;
            if mode == Mode::Rel || matches!(op, Op::Jmp | Op::Rts | Op::Brk) {
                break;
            }
            at += 1 + mode.operand_bytes() as usize;
        }
        let mut evidence = vec!["reset vector in the last window".into()];
        let mut confidence = 0;
        if fast {
            confidence += 45;
            evidence.push("starts by choosing the fast clock".into());
        }
        if maps > 0 {
            confidence += 45;
            evidence.push("starts by mapping memory".into());
        }
        (confidence > 0).then_some(Detection { format: "PC Engine HuCard", isa: Isa::Huc6280, confidence, evidence })
    }

    fn load(&self, file: &[u8]) -> Result<Image, String> {
        let (card, rom) = Card::parse(file)?;
        let segment =
            |name: String, addr, bytes: Vec<u8>, executable| Segment { name, addr, bytes, executable, read_only: true };
        let mut segments = Vec::new();
        for (n, bank) in rom.chunks(BANK).enumerate() {
            let at = if n == 0 { 0xe000 } else { home(bank, mapped(&rom, n)) };
            segments.push(segment(format!("bank{n}"), (n as u64) << 16 | at, bank.to_vec(), true));
        }
        segments.push(segment("header".into(), HEADER, card.header(), false));
        let mut functions = Vec::new();
        for (at, name) in [(0x1ffe, "reset"), (0x1ffc, "nmi"), (0x1ffa, "timer"), (0x1ff8, "irq1"), (0x1ff6, "irq2")] {
            let to = word(&rom, at);
            if (0xe000..0xfff6).contains(&to) {
                functions.push(Symbol { at: CodeAddr::new(to, 0), name: name.into() });
            }
        }
        let entry = functions.iter().find(|f| f.name == "reset").map(|f| f.at);
        // The windows can show the card's bank 0 anywhere.
        let switch = Switch { mask: 0x1fff, first: 0x1ff0, last: 0x1ff3, on_read: false };
        Ok(Image {
            format: "PC Engine HuCard",
            isa: Isa::Huc6280,
            platform: PlatformId::PcEngine,
            title: String::new(),
            segments,
            volatile: vec![],
            banking: Some(Banking { windows: windows(), canonical: |a| a, switch: card.switched.then_some(switch) }),
            entry: entry.ok_or("the reset vector does not point into the first bank")?,
            functions,
        })
    }
}

pub struct PcEngine;

impl Platform for PcEngine {
    /// The 6502 backend counts cycles itself.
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

    /// SEI, CSH, CLD, LDA #$FF, TAM #1 at $E010.
    fn rom(banks: usize) -> Vec<u8> {
        let mut b = vec![0xea; banks * BANK];
        b[0x10..0x17].copy_from_slice(&[0x78, 0xd4, 0xd8, 0xa9, 0xff, 0x53, 1]);
        b[0x1ff6..0x2000].copy_from_slice(&[0, 0xe1, 0, 0xe2, 0, 0xe3, 0, 0, 0x10, 0xe0]);
        b
    }

    #[test]
    fn dumps_of_all_kinds() {
        let plain = rom(2);
        let i = HuCard.load(&plain).unwrap();
        assert_eq!(i.entry.addr, 0xe010);
        assert_eq!(i.functions.len(), 4, "the NMI vector is not used");
        assert_eq!(HuCard.detect(&plain).unwrap().confidence, 90);
        let reversed: Vec<u8> = plain.iter().map(|b| b.reverse_bits()).collect();
        let with_header = [vec![0; 512], reversed].concat();
        assert_eq!(HuCard.detect(&with_header).unwrap().confidence, 90);
        assert_eq!(HuCard.load(&with_header).unwrap().segments[0].bytes, i.segments[0].bytes);
        assert!(HuCard.detect(&vec![0xff; 0x4000]).is_none());
        assert!(HuCard.load(&rom(1)[..0x1000]).is_err());
    }

    #[test]
    fn banks_go_where_they_jump() {
        let mut b = rom(3);
        // One call into another window, and two to routines of its own.
        b[BANK..][..10].copy_from_slice(&[0x20, 0x00, 0xe1, 0x20, 0x0a, 0x80, 0x4c, 0x0a, 0x80, 0x60]);
        let i = HuCard.load(&b).unwrap();
        assert_eq!(i.segments[1].addr, 0x1_8000);
        assert_eq!(i.segments[2].addr, 0x2_4000, "without evidence");
        b[0x20..0x24].copy_from_slice(&[0xa9, 2, 0x53, 0x20]);
        assert_eq!(HuCard.load(&b).unwrap().segments[2].addr, 0x2_a000, "mapped there");
        let from = CodeAddr::new(0x1_8000, 0);
        assert_eq!(i.resolve(from, 0x9fff), Some(0x1_9fff));
        assert_eq!(i.resolve(from, 0xe010), None, "could be switched");
        assert_eq!(i.candidates(from, 0xe010), [0xe010]);
    }

    #[test]
    fn supergrafx_programs() {
        let mut b = rom(2);
        b[BANK..][..19]
            .copy_from_slice(&[0x9c, 8, 0, 0x8d, 14, 0, 0x8d, 0x10, 0, 0xe3, 0, 0x40, 0x12, 0, 32, 0, 0x8e, 0x13, 0]);
        let (card, _) = Card::parse(&b).unwrap();
        assert!(card.supergrafx && Card::from_header(&card.header()) == Some(card));
        b[BANK] = 0xad;
        assert!(!Card::parse(&b).unwrap().0.supergrafx);
    }

    #[test]
    fn mirrors() {
        let card = |banks| Card { banks, switched: false, supergrafx: false };
        assert_eq!(card(0x10).rom_bank(0x23, 0), 3);
        assert_eq!([0x21, 0x41, 0x52].map(|n| card(0x30).rom_bank(n, 0)), [1, 0x21, 0x22]);
        assert_eq!([0x21, 0x41].map(|n| card(0x40).rom_bank(n, 0)), [0x21, 0x21]);
        let large = Card { banks: LARGE / BANK, switched: true, supergrafx: false };
        assert_eq!([(0x3f, 3), (0x40, 0), (0x41, 3)].map(|(n, s)| large.rom_bank(n, s)), [0x3f, 0x40, 0x101]);
        assert_eq!(Card::from_header(&large.header()), Some(large));
    }
}
