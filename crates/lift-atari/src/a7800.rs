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
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cart {
    /// "SuperGame": 16K banks at $8000, the last one fixed at $C000.
    pub banked: bool,
    pub low: Low,
    pub pokey: bool,
}

const MAGIC: &[u8] = b"ATARI7800";

impl Cart {
    /// The cartridge type and the ROM without a header.
    pub fn parse(b: &[u8]) -> Result<(Cart, &[u8]), String> {
        let (kind, rom) = match b.get(1..10) {
            Some(MAGIC) if b.len() > 128 => (u16::from_be_bytes([b[53], b[54]]), &b[128..]),
            _ => (if b.len() > 0xc000 { 2 } else { 0 }, b),
        };
        if kind & 0xff00 != 0 || kind & 0x20 != 0 {
            return Err(format!("7800 cartridge type {kind:#x} is not supported yet"));
        }
        let banked = kind & 2 != 0;
        let low = match kind {
            _ if !banked => Low::Nothing,
            k if k & 4 != 0 => Low::Ram,
            k if k & 0x10 != 0 => Low::Rom,
            _ => Low::Nothing,
        };
        let ok = if banked { rom.len() >= 0x8000 && rom.len() % 0x4000 == 0 } else { rom.len() <= 0xc000 };
        if !ok || rom.len() < 0x1000 || rom.len() % 0x1000 != 0 || rom.len() > 0x8_0000 {
            return Err(format!("unexpected 7800 ROM size of {} bytes", rom.len()));
        }
        Ok((Cart { banked, low, pokey: kind & 1 != 0 }, rom))
    }

    pub fn from_header(h: &[u8]) -> Option<Cart> {
        let low = *[Low::Nothing, Low::Ram, Low::Rom].get(*h.get(5)? as usize)?;
        Some(Cart { banked: *h.get(4)? != 0, low, pokey: *h.get(6)? != 0 })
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
        let base = if cart.banked { 0xc000 } else { 0x1_0000 - n as u64 };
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
        let last = (bytes.len() / 0x4000).saturating_sub(1) as u64;
        let mut segments = Vec::new();
        let mut windows = Vec::new();
        if cart.banked {
            windows.push(window(0x8000..0xc000, None));
            windows.push(window(0xc000..0x1_0000, Some(last)));
            if cart.low == Low::Rom {
                windows.push(window(0x4000..0x8000, Some(last - 1)));
            }
            for (n, bank) in bytes.chunks(0x4000).enumerate() {
                let n = n as u64;
                let home = windows.iter().find(|w| w.fixed == Some(n)).map_or(0x8000, |w| w.range.start);
                segments.push(rom(format!("bank{n}"), n << 16 | home, bank));
            }
        } else {
            let base = 0x1_0000 - bytes.len() as u64;
            windows.push(window(base..0x1_0000, Some(0)));
            segments.push(rom("rom".into(), base, bytes));
        }
        let banking = Banking {
            windows,
            canonical,
            switch: cart.banked.then_some(Switch { mask: 0xffff, first: 0x8000, last: 0xbfff, on_read: false }),
        };
        let n = bytes.len();
        let mut functions = Vec::new();
        let mut entry = None;
        for (at, name) in [(6, "nmi"), (4, "reset"), (2, "irq")] {
            let top = if cart.banked { last << 16 | 0xc000 } else { 0xc000 };
            if let Some(a) = banking.resolve(top, word(bytes, n - at)).filter(|a| a & 0xffff >= 0x4000) {
                let at = CodeAddr::new(a, 0);
                functions.push(Symbol { at, name: name.into() });
                if name == "reset" {
                    entry = Some(at);
                }
            }
        }
        segments.push(header([b"7800" as &[u8], &[cart.banked as u8, cart.low as u8, cart.pokey as u8]].concat()));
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
