//! Atari 5200 cartridges, raw or with a CART header, and the console's
//! firmware.
//!
//! Games rely on the 2K of firmware for interrupt handling and its character
//! set. The original is copyrighted, so [`firmware`] is a replacement written
//! for this project. It implements the documented vectors, shadow registers and
//! exit points, not the original's internals. It becomes part of the image, so
//! it is lifted along with the game and can be edited like other data.

use crate::{header, rom, stores_to_page, untimed_platform, window, word};
use lift_6502::asm::assemble;
use lift_core::*;

#[allow(dead_code)]
#[path = "../../lift-runtime/src/font.rs"]
mod font;

pub const FIRMWARE: u64 = 0xf800;

const FIRMWARE_SOURCE: &str = include_str!("firmware5200.s");

/// The firmware, with a character set in the console's screen code order.
pub fn firmware() -> Vec<u8> {
    let (_, mut code, _) = assemble(FIRMWARE_SOURCE).expect("the built-in firmware assembles");
    for screen_code in 0..128usize {
        // 64-95 are graphics characters, which this set leaves blank.
        let ascii = match screen_code {
            0..=63 => screen_code + 32,
            96..=126 => screen_code,
            _ => continue,
        };
        for (x, y) in font::pixels(&char::from(ascii as u8).to_string()) {
            code[screen_code * 8 + y] |= 0x40 >> x;
        }
    }
    code
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cart {
    /// 16K in two chips, half at $4000 and half at $8000, each appearing twice.
    /// Otherwise the ROM is contiguous and ends at $BFFF, and what is smaller
    /// than 32K repeats.
    pub two_chips: bool,
}

impl Cart {
    pub fn parse(b: &[u8]) -> Result<(Cart, &[u8]), String> {
        let (kind, rom) = match b.get(..4) {
            Some(b"CART") if b.len() > 16 => (u32::from_be_bytes([b[4], b[5], b[6], b[7]]), &b[16..]),
            _ => (0, b),
        };
        if !matches!(rom.len(), 0x1000 | 0x2000 | 0x4000 | 0x8000) || !matches!(kind, 0 | 4 | 6 | 16 | 19 | 20) {
            return Err(format!("unsupported 5200 cartridge: type {kind}, {} bytes", rom.len()));
        }
        let guess = || {
            let refs =
                |lo: u16, hi: u16| lift_6502::absolute_operands(rom).filter(|(_, a)| (lo..hi).contains(a)).count();
            let (low, high) = (refs(0x4000, 0x8000), refs(0x8000, 0xc000));
            // A contiguous ROM is linked for one of its copies, not for both.
            low.min(high) * 5 > low.max(high)
        };
        let two_chips = rom.len() == 0x4000 && (kind == 6 || kind == 0 && guess());
        Ok((Cart { two_chips }, rom))
    }

    pub fn from_header(h: &[u8]) -> Option<Cart> {
        Some(Cart { two_chips: *h.get(4)? != 0 })
    }

    /// Mirrored addresses to the one the image uses.
    pub fn canonical(&self, len: usize) -> fn(u64) -> u64 {
        fn cart(a: u64, f: fn(u64) -> u64) -> u64 {
            if (0x4000..0xc000).contains(&a) {
                f(a)
            } else {
                a
            }
        }
        match len {
            _ if self.two_chips => |a| cart(a, |a| if a < 0x8000 { a & 0x5fff } else { a | 0x2000 }),
            0x1000 => |a| cart(a, |a| a & 0xfff | 0xb000),
            0x2000 => |a| cart(a, |a| a & 0x1fff | 0xa000),
            0x4000 => |a| cart(a, |a| a & 0x3fff | 0x8000),
            _ => |a| a,
        }
    }
}

pub struct Atari5200Rom;

impl BinaryFormat for Atari5200Rom {
    fn detect(&self, b: &[u8]) -> Option<Detection> {
        let found = |confidence, evidence| {
            Some(Detection { format: "Atari 5200 ROM", isa: Isa::Mos6502, confidence, evidence })
        };
        let (_, rom) = Cart::parse(b).ok()?;
        if rom.len() != b.len() {
            return found(97, vec!["CART header".into()]);
        }
        let start = word(rom, rom.len() - 2);
        if !(0x4000..0xbffe).contains(&start) {
            return None;
        }
        let mut evidence = vec![format!("start vector {start:#06x}")];
        let mut confidence = 20;
        // GTIA and POKEY are at addresses all of their own.
        for (page, chip) in [(0xc0, "GTIA"), (0xd4, "ANTIC"), (0xe8, "POKEY")] {
            if stores_to_page(rom, page) > 0 {
                confidence += 20;
                evidence.push(format!("uses {chip}"));
            }
        }
        (confidence > 20).then(|| found(confidence, evidence)).flatten()
    }

    fn load(&self, b: &[u8]) -> Result<Image, String> {
        let (cart, bytes) = Cart::parse(b)?;
        let canonical = cart.canonical(bytes.len());
        let mut segments = if cart.two_chips {
            vec![rom("chip0".into(), 0x4000, &bytes[..0x2000]), rom("chip1".into(), 0xa000, &bytes[0x2000..])]
        } else {
            vec![rom("rom".into(), 0xc000 - bytes.len() as u64, bytes)]
        };
        let firmware = firmware();
        let at = |a: usize, name: &str| Symbol {
            at: CodeAddr::new(word(&firmware, a - FIRMWARE as usize), 0),
            name: name.into(),
        };
        let mut functions = vec![at(0xfffa, "bios_nmi"), at(0xfffc, "bios_reset"), at(0xfffe, "bios_irq")];
        let entry = functions[1].at;
        functions.extend((0..14).map(|n| at(VECTOR_TABLE + 2 * n, &format!("bios_vector_{n}"))));
        functions.sort_by_key(|f| f.at);
        functions.dedup_by_key(|f| f.at);
        let start = canonical(word(bytes, bytes.len() - 2));
        if !(0x4000..0xc000).contains(&start) {
            return Err("the start vector does not point into the cartridge".into());
        }
        functions.push(Symbol { at: CodeAddr::new(start, 0), name: "start".into() });
        segments.push(rom("firmware".into(), FIRMWARE, &firmware));
        segments.push(header([b"5200" as &[u8], &[cart.two_chips as u8]].concat()));
        Ok(Image {
            format: "Atari 5200 ROM",
            isa: Isa::Mos6502,
            platform: PlatformId::Atari5200,
            title: String::new(),
            segments,
            volatile: vec![],
            banking: Some(Banking {
                windows: vec![window(0x4000..0xc000, Some(0)), window(FIRMWARE..0x1_0000, Some(0))],
                canonical,
                switch: None,
            }),
            entry,
            functions,
        })
    }
}

/// Where the firmware keeps the initial contents of $0200-$021B.
const VECTOR_TABLE: usize = 0xffd0;

untimed_platform!(
    Atari5200,
    &[0x200, 0x202, 0x204, 0x206, 0x208, 0x20a, 0x20c, 0x20e, 0x210, 0x212, 0x214, 0x216, 0x218, 0x21a]
);
