//! Atari 7800 cartridges, with or without an A78 header.

use crate::{count, header, rom, untimed_platform, window, word};
use lift_core::*;

/// What is mapped at $4000 when the cartridge switches banks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Low {
    Nothing = 0,
    Ram = 1,
    /// The second to last bank.
    Rom = 2,
    /// The first bank; the ones that are switched in follow it.
    First = 3,
    /// RAM that does not see address line 8.
    MirrorRam = 4,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Board {
    Flat = 0,
    /// "SuperGame": 16K banks at $8000, the last one fixed at $C000.
    SuperGame = 1,
    /// 128K: 16K that switch at $A000, between the halves of the last bank.
    Activision = 2,
    /// 64K: one of two banks at $4000, the other two fixed above.
    Absolute = 3,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cart {
    pub board: Board,
    pub low: Low,
    /// Where a POKEY answers, or 0.
    pub pokey: u16,
}

const MAGIC: &[u8] = b"ATARI7800";

impl Cart {
    /// The cartridge type and the ROM without a header.
    pub fn parse(b: &[u8]) -> Result<(Cart, &[u8]), String> {
        let (kind, rom) = match b.get(1..10) {
            Some(MAGIC) if b.len() > 128 => (u16::from_be_bytes([b[53], b[54]]), &b[128..]),
            _ => (if b.len() > 0xc000 { 2 } else { 0 }, b),
        };
        let unsupported = || format!("7800 cartridge type {kind:#x} is not supported yet");
        // Banked RAM, the YM2151, Souper, banksets and a POKEY at $800.
        if kind & 0xf820 != 0 {
            return Err(unsupported());
        }
        let board = match () {
            _ if kind & 0x100 != 0 => Board::Activision,
            _ if kind & 0x200 != 0 => Board::Absolute,
            _ if kind & 2 != 0 => Board::SuperGame,
            _ => Board::Flat,
        };
        let low = match kind {
            _ if board != Board::SuperGame => Low::Nothing,
            k if k & 4 != 0 => Low::Ram,
            k if k & 0x80 != 0 => Low::MirrorRam,
            k if k & 8 != 0 => Low::First,
            k if k & 0x10 != 0 => Low::Rom,
            _ => Low::Nothing,
        };
        let pokey = match kind {
            k if k & 0x40 != 0 => 0x450,
            k if k & 0x400 != 0 => 0x440,
            k if k & 1 != 0 => 0x4000,
            _ => 0,
        };
        let ok = match board {
            Board::Flat => rom.len() <= 0xc000,
            Board::SuperGame => rom.len() >= 0x8000 && rom.len() % 0x4000 == 0,
            Board::Activision => rom.len() == 0x2_0000,
            Board::Absolute => rom.len() == 0x1_0000,
        };
        if !ok || rom.len() < 0x1000 || rom.len() % 0x1000 != 0 || rom.len() > 0x8_0000 {
            return Err(format!("unexpected 7800 ROM size of {} bytes", rom.len()));
        }
        Ok((Cart { board, low, pokey }, rom))
    }

    pub fn from_header(h: &[u8]) -> Option<Cart> {
        let board = *[Board::Flat, Board::SuperGame, Board::Activision, Board::Absolute].get(*h.get(4)? as usize)?;
        let low = [Low::Nothing, Low::Ram, Low::Rom, Low::First, Low::MirrorRam];
        let low = *low.get(*h.get(5)? as usize)?;
        Some(Cart { board, low, pokey: u16::from_le_bytes([*h.get(6)?, *h.get(7)?]) })
    }

    /// The size of the banks in the image.
    pub fn bank_size(&self) -> usize {
        if self.board == Board::Activision {
            0x2000
        } else {
            0x4000
        }
    }

    /// The parts of the address space that hold ROM, for `len` bytes of it.
    fn windows(&self, len: usize) -> Vec<Window> {
        let last = (len / self.bank_size()) as u64 - 1;
        let at = |n: u64| n * 0x2000..(n + 1) * 0x2000;
        match self.board {
            Board::Flat => vec![window(0x1_0000 - len as u64..0x1_0000, Some(0))],
            Board::SuperGame => {
                let mut all = vec![window(0x8000..0xc000, None), window(0xc000..0x1_0000, Some(last))];
                match self.low {
                    Low::Rom => all.push(window(0x4000..0x8000, Some(last - 1))),
                    Low::First => all.push(window(0x4000..0x8000, Some(0))),
                    _ => {}
                }
                all
            }
            // Banks of 8K: 12 and 13 at $4000, the last two apart.
            Board::Activision => vec![
                window(at(2), Some(12)),
                window(at(3), Some(13)),
                window(at(4), Some(14)),
                window(at(5), None),
                window(at(6), None),
                window(at(7), Some(15)),
            ],
            Board::Absolute => vec![
                window(0x4000..0x8000, None),
                window(0x8000..0xc000, Some(2)),
                window(0xc000..0x1_0000, Some(3)),
            ],
        }
    }

    fn switch(&self) -> Option<Switch> {
        let (first, last) = match self.board {
            Board::Flat => return None,
            Board::SuperGame => (0x8000, 0xbfff),
            Board::Activision => (0xe000, 0xffff),
            Board::Absolute => (0x8000, 0x8000),
        };
        Some(Switch { mask: 0xffff, first, last, on_read: false })
    }
}
/// RAM is visible at several addresses, among them the zero page and stack.
pub fn canonical(a: u64) -> u64 {
    match a {
        0x40..=0xff | 0x140..=0x1ff => a | 0x2000,
        _ => a,
    }
}

pub struct Atari7800Rom;

impl BinaryFormat for Atari7800Rom {
    fn detect(&self, b: &[u8]) -> Option<Detection> {
        let found = |confidence, evidence| {
            Some(Detection { format: "Atari 7800 ROM", isa: Isa::Mos6502, confidence, evidence })
        };
        if b.get(1..10) == Some(MAGIC) {
            return found(98, vec!["A78 header".into()]);
        }
        let (cart, rom) = Cart::parse(b).ok()?;
        let n = rom.len();
        let base = match cart.board {
            Board::Flat => 0x1_0000 - n as u64,
            Board::Activision => 0xe000,
            _ => 0xc000,
        };
        let mut evidence = Vec::new();
        let mut score = 0;
        // Reset vector in ROM, and the start page checked by the console.
        if !(base..0xfff8).contains(&word(rom, n - 4)) {
            return None;
        }
        if rom[n - 8] == 0xff && matches!(rom[n - 7] & 15, 3 | 7) && (rom[n - 7] as u64 & 0xf0) << 8 >= base & 0xf000 {
            score += 45;
            evidence.push("signature area".into());
        }
        // CTRL, DPPH and DPPL exist nowhere else in the zero page.
        let maria = |r: u8| count(rom, |w| matches!(w[0], 0x84..=0x86) && w[1] == r) > 0;
        if maria(0x3c) && maria(0x2c) && maria(0x30) {
            score += 35;
            evidence.push("uses the MARIA registers".into());
        }
        if score == 0 {
            return None;
        }
        found(score, evidence)
    }

    fn load(&self, b: &[u8]) -> Result<Image, String> {
        let (cart, bytes) = Cart::parse(b)?;
        let windows = cart.windows(bytes.len());
        let mut segments = Vec::new();
        if cart.board == Board::Flat {
            segments.push(rom("rom".into(), 0x1_0000 - bytes.len() as u64, bytes));
        } else {
            for (n, bank) in bytes.chunks(cart.bank_size()).enumerate() {
                let n = n as u64;
                // Where a bank always is, or else the window that takes it.
                let home = windows.iter().find(|w| w.fixed == Some(n)).map_or_else(
                    || match cart.board {
                        Board::Activision => 0xa000 + (n & 1) * 0x2000,
                        Board::Absolute => 0x4000,
                        _ => 0x8000,
                    },
                    |w| w.range.start,
                );
                segments.push(rom(format!("bank{n}"), n << 16 | home, bank));
            }
        }
        let banking = Banking { windows, canonical, switch: cart.switch() };
        let last = (bytes.len() / cart.bank_size()).saturating_sub(1) as u64;        let n = bytes.len();
        let mut functions = Vec::new();
        let mut entry = None;
        for (at, name) in [(6, "nmi"), (4, "reset"), (2, "irq")] {
            let top = match cart.board {
                Board::Flat => 0xc000,
                Board::Activision => last << 16 | 0xe000,
                _ => last << 16 | 0xc000,
            };
            if let Some(a) = banking.resolve(top, word(bytes, n - at)).filter(|a| a & 0xffff >= 0x4000) {
                let at = CodeAddr::new(a, 0);
                functions.push(Symbol { at, name: name.into() });
                if name == "reset" {
                    entry = Some(at);
                }
            }
        }
        let [low, high] = cart.pokey.to_le_bytes();
        segments.push(header([b"7800" as &[u8], &[cart.board as u8, cart.low as u8, low, high]].concat()));
        let title = match b.get(17..49) {
            Some(t) if b.len() > n => t.iter().take_while(|&&c| c != 0).map(|&c| c as char).collect::<String>(),
            _ => String::new(),
        };
        Ok(Image {
            format: "Atari 7800 ROM",
            isa: Isa::Mos6502,
            platform: PlatformId::Atari7800,
            title: title.trim().into(),
            segments,
            volatile: vec![],
            banking: Some(banking),
            entry: entry.ok_or("the reset vector does not point into the cartridge")?,
            functions,
        })
    }
}

untimed_platform!(Atari7800, &[]);
