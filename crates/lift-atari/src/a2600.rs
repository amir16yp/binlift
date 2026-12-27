//! Atari 2600 cartridges.

use crate::harmony::Harmony;
use crate::{count, header, rom, untimed_platform, window, word};
use lift_6502::home_window;
use lift_core::*;
use std::ops::Range;

/// How a cartridge larger than 4K switches banks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Scheme {
    /// 2K or 4K without banks.
    Flat = 0,
    /// Atari: 8K, 16K or 32K; accessing one of the addresses up to $1FF9,
    /// $1FF9 or $1FFB selects a 4K bank.
    F8 = 1,
    F6 = 2,
    F4 = 3,
    /// CBS: 12K and 256 bytes of RAM.
    Fa = 4,
    /// Parker Brothers: 8K as three switched 1K windows and a fixed one.
    E0 = 5,
    /// Tigervision: 2K banks selected by writing to $3F, the last one fixed.
    Tiger = 6,
    /// A Harmony with an ARM; [`Harmony`] tells which kind.
    Arm = 7,
    /// 64K, 128K and 256K in 4K banks, one hot spot each.
    Ef = 8,
    Df = 9,
    Bf = 10,
    /// Dynacom Megaboy: 64K; its hot spot steps to the next bank.
    F0 = 11,
    /// UA Limited: 8K, switched at $0220 and $0240, outside the cartridge.
    Ua = 12,
    /// EconoBanking: 8K, switched at $0800 and $0840.
    Econo = 13,
    /// CommaVid: 2K of ROM and 1K of RAM.
    Cv = 14,
    /// M-Network: 16K in 2K banks, the last one fixed, and 2K of RAM.
    E7 = 15,
    /// Tigervision with up to 32K of RAM, selected by writing to $3E.
    ThreeE = 16,
}

/// Where the image keeps the whole ROM of a cartridge with an ARM.
pub const WHOLE: u64 = crate::HEADER + 0x10_0000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cart {
    pub scheme: Scheme,
    /// 128 bytes of RAM ("Superchip") at the start of the cartridge space.
    pub superchip: bool,
}

fn contains(rom: &[u8], patterns: &[[u8; 3]]) -> bool {
    count(rom, |w| patterns.iter().any(|p| p == w)) > 0
}

impl Cart {
    pub fn identify(rom: &[u8]) -> Result<Cart, String> {
        // Signatures of accesses to the hot spots, as used by Stella.
        let e0 = [
            [0x8d, 0xe0, 0x1f],
            [0x8d, 0xe0, 0x5f],
            [0x8d, 0xe9, 0xff],
            [0x0c, 0xe0, 0x1f],
            [0xad, 0xe0, 0x1f],
            [0xad, 0xe9, 0xff],
            [0xad, 0xed, 0xff],
            [0xad, 0xf3, 0xbf],
        ];
        let e7 = [[0xad, 0xe2, 0xff], [0xad, 0xe5, 0xff], [0xad, 0xe5, 0x1f], [0xad, 0xe7, 0x1f], [0x8d, 0xe7, 0xff]];
        if Harmony::identify(rom).is_some() {
            return Ok(Cart { scheme: Scheme::Arm, superchip: false });
        }
        let tiger = count(rom, |w| w[..2] == [0x85, 0x3f]) >= 2;
        let three_e = tiger && contains(rom, &[[0x85, 0x3e, 0xa9]]);
        let cv = [[0x9d, 0xff, 0xf3], [0x99, 0x00, 0xf4]];
        let ua = [[0x8d, 0x40, 0x02], [0xad, 0x40, 0x02], [0xbd, 0x1f, 0x02], [0x2c, 0xc0, 0x02], [0x8d, 0xc0, 0x02]];
        let econo = [[0xad, 0x00, 0x08], [0xad, 0x40, 0x08], [0x2c, 0x00, 0x08]];
        // Large homebrew cartridges name their scheme before the vectors.
        let tag = rom.len().checked_sub(8).and_then(|at| rom.get(at..at + 4));
        let tagged = |s: &[u8; 4], sc: &[u8; 4]| tag == Some(s.as_slice()) || tag == Some(sc.as_slice());
        let scheme = match rom.len() {
            0x800 | 0x1000 if contains(rom, &cv) => Scheme::Cv,
            0x800 | 0x1000 => Scheme::Flat,
            0x2000..=0x8_0000 if three_e => Scheme::ThreeE,
            0x2000 if contains(rom, &e0) => Scheme::E0,
            0x2000 | 0x4000 | 0x8000 | 0x1_0000 if tiger => Scheme::Tiger,
            0x2000 if contains(rom, &ua) => Scheme::Ua,
            0x2000 if count(rom, |w| econo.iter().any(|p| p == w)) >= 2 => Scheme::Econo,
            0x4000 if contains(rom, &e7) => Scheme::E7,
            0x2000 => Scheme::F8,
            0x3000 => Scheme::Fa,
            0x4000 => Scheme::F6,
            0x8000 => Scheme::F4,
            0x1_0000 if tagged(b"EFEF", b"EFSC") => Scheme::Ef,
            0x1_0000 if contains(rom, &[[0x0c, 0xe0, 0xff], [0xad, 0xe0, 0xff], [0xad, 0xe0, 0x1f]]) => Scheme::Ef,
            0x1_0000 => Scheme::F0,
            0x2_0000 if tagged(b"DFDF", b"DFSC") => Scheme::Df,
            0x4_0000 if tagged(b"BFBF", b"BFSC") => Scheme::Bf,
            0x2800..=0x2900 => return Err("the DPC chip is not supported".into()),
            n => return Err(format!("no 2600 bank scheme with {n} bytes is supported")),
        };
        // Where RAM hides the ROM, dumps have the same filler twice.
        let hidden = |b: &[u8]| b[..0x80] == b[0x80..0x100];
        let large = matches!(scheme, Scheme::Ef | Scheme::Df | Scheme::Bf);
        let superchip = (large || matches!(scheme, Scheme::F8 | Scheme::F6 | Scheme::F4)) && rom.chunks(0x1000).all(hidden);
        Ok(Cart { scheme, superchip })
    }

    pub fn from_header(h: &[u8]) -> Option<Cart> {
        use Scheme::*;
        let all = [Flat, F8, F6, F4, Fa, E0, Tiger, Arm, Ef, Df, Bf, F0, Ua, Econo, Cv, E7, ThreeE];
        let scheme = *all.get(*h.get(4)? as usize)?;
        Some(Cart { scheme, superchip: *h.get(5)? != 0 })
    }

    pub fn bank_size(&self) -> usize {
        match self.scheme {
            Scheme::E0 => 0x400,
            Scheme::Tiger | Scheme::ThreeE | Scheme::E7 | Scheme::Cv => 0x800,
            _ => 0x1000,
        }
    }

    pub fn switch(&self) -> Option<Switch> {
        let read = |first, last| Some(Switch { mask: 0x1fff, first, last, on_read: true });
        match self.scheme {
            Scheme::Flat | Scheme::Cv => None,
            Scheme::F8 => read(0x1ff8, 0x1ff9),
            Scheme::F6 => read(0x1ff6, 0x1ff9),
            Scheme::F4 => read(0x1ff4, 0x1ffb),
            Scheme::Fa => read(0x1ff8, 0x1ffa),
            Scheme::E0 => read(0x1fe0, 0x1ff7),
            Scheme::Tiger => Some(Switch { mask: 0x1fff, first: 0, last: 0x3f, on_read: false }),
            Scheme::Arm => read(0x1ff4, 0x1ffb),
            Scheme::Ef => read(0x1fe0, 0x1fef),
            Scheme::Df => read(0x1fc0, 0x1fdf),
            Scheme::Bf => read(0x1f80, 0x1fbf),
            Scheme::F0 => read(0x1ff0, 0x1ff0),
            Scheme::Ua => Some(Switch { mask: 0x1260, first: 0x220, last: 0x240, on_read: true }),
            Scheme::Econo => Some(Switch { mask: 0x1840, first: 0x800, last: 0x840, on_read: true }),
            Scheme::E7 => read(0x1fe0, 0x1feb),
            Scheme::ThreeE => Some(Switch { mask: 0x1fff, first: 0x3e, last: 0x3f, on_read: false }),
        }
    }

    /// The bank selected at power-on. It is random on real hardware, so any
    /// that has a sensible reset vector will do.
    pub fn first_bank(&self, rom: &[u8]) -> usize {
        let banks = rom.len().div_ceil(0x1000);
        let ok = |b: &usize| {
            let v = word(rom, ((b + 1) * 0x1000).min(rom.len()) - 4);
            let op = rom[(b * 0x1000 + (v & 0xfff) as usize) % rom.len()];
            v & 0x1000 != 0 && op != 0 && op != 0xff
        };
        (0..banks).rev().find(ok).unwrap_or(banks - 1)
    }

    /// Bytes at the start of the cartridge space that are RAM, not ROM.
    pub fn ram(&self) -> usize {
        match self.scheme {
            Scheme::Fa => 0x200,
            _ if self.superchip => 0x100,
            _ => 0,
        }
    }
}

/// The CPU has 13 address lines. The cartridge is shown at $F000, where most
/// programs are linked, and everything else at its lowest address.
pub fn canonical(a: u64) -> u64 {
    if a & 0x1000 != 0 {
        a & 0xfff | 0xf000
    } else if a & 0x280 == 0x80 {
        a & 0x7f | 0x80
    } else {
        a & 0x1fff
    }
}

/// 2K appear twice.
pub fn canonical_2k(a: u64) -> u64 {
    match canonical(a) {
        a if a >= 0xf000 => a | 0x800,
        a => a,
    }
}

pub struct Atari2600Rom;

const CART: Range<u64> = 0xf000..0x1_0000;

impl BinaryFormat for Atari2600Rom {
    fn detect(&self, b: &[u8]) -> Option<Detection> {
        if let Some(h) = Harmony::identify(b) {
            let evidence = vec![format!("{}K with the {:?} driver for an ARM", b.len() / 1024, h.kind)];
            return Some(Detection { format: "Atari 2600 ROM", isa: Isa::Mos6502, confidence: 80, evidence });
        }
        let cart = Cart::identify(b);
        // Sizes that only exist on this console are still worth reporting.
        if cart.is_err() && !matches!(b.len(), 0x4000 | 0x2800..=0x2900) {
            return None;
        }
        let v = word(b, b.len() - 4);
        if v & 0x1000 == 0 {
            return None;
        }
        let mut evidence = vec![format!("{}K with reset vector {v:#06x}", b.len() / 1024)];
        let mut confidence = 25;
        // STA/STX/STY to WSYNC, VSYNC and VBLANK in the zero page.
        let zp = |r: u8| count(b, |w| matches!(w[0], 0x84..=0x86) && w[1] == r);
        let (wsync, vsync) = (zp(2), zp(0));
        if wsync >= 2 && vsync >= 1 {
            confidence += 30;
            evidence.push("uses the TIA registers".into());
        }
        // The other consoles have hardware elsewhere.
        if count(b, |w| matches!(w[0], 0x8c..=0x8e) && matches!(w[2], 0x02 | 0x12)) > 0 {
            confidence += 10;
            evidence.push("uses the RIOT timer".into());
        }
        Some(Detection { format: "Atari 2600 ROM", isa: Isa::Mos6502, confidence, evidence })
            .filter(|d| d.confidence > 25)
    }

    fn load(&self, b: &[u8]) -> Result<Image, String> {
        if let Some(h) = Harmony::identify(b) {
            return load_harmony(h, b);
        }
        let cart = Cart::identify(b)?;
        // A larger dump of a CommaVid repeats or pads its 2K.
        let b = if cart.scheme == Scheme::Cv { &b[b.len() - 0x800..] } else { b };
        let size = cart.bank_size().min(b.len()) as u64;
        let last = (b.len() as u64 / size) - 1;
        let windows = match cart.scheme {
            Scheme::Flat | Scheme::Cv => vec![window(CART.end - size..CART.end, Some(0))],
            Scheme::E0 | Scheme::Tiger | Scheme::ThreeE | Scheme::E7 => {
                let starts = (CART.start..CART.end).step_by(size as usize);
                starts.map(|a| window(a..a + size, (a + size == CART.end).then_some(last))).collect()
            }
            _ => vec![window(CART, None)],
        };
        let free: Vec<Range<u64>> = windows.iter().filter(|w| w.fixed.is_none()).map(|w| w.range.clone()).collect();
        let mut segments = Vec::new();
        let mut volatile = Vec::new();
        for (n, bank) in b.chunks(size as usize).enumerate() {
            let n = n as u64;
            let fixed = windows.iter().find(|w| w.fixed == Some(n));
            let home = fixed.map_or_else(|| free[home_window(bank, &free, canonical)].start, |w| w.range.start);
            let addr = n << 16 | home;
            segments.push(rom(format!("bank{n}"), addr, bank));
            volatile.push(addr..addr + cart.ram() as u64);
            // The page of RAM at the start of the fixed bank.
            if cart.scheme == Scheme::E7 && n == last {
                volatile.push(addr..addr + 0x200);
            }
            if let Some(s) = cart.switch().filter(|s| s.on_read && s.first >= 0x1000) {
                let hot = (s.first as u64 | 0xf000)..(s.last as u64 | 0xf000) + 1;
                volatile.push(n << 16 | hot.start..(n << 16) + hot.end);
            }
        }

        let canonical = if b.len() == 0x800 && cart.scheme == Scheme::Flat { canonical_2k } else { canonical };
        let first = cart.first_bank(b);
        let mut functions = Vec::new();
        let mut entry = None;
        // The cartridge with RAM below its ROM has one set of vectors.
        for n in 0..b.len().div_ceil(0x1000) {
            let cpu = canonical(word(b, ((n + 1) * 0x1000).min(b.len()) - 4));
            let bank = if size == 0x1000 { n as u64 } else { last };
            // With small windows the vectors point into the fixed one, or
            // wherever the hardware starts.
            let at = CodeAddr::new(bank << 16 | cpu, 0);
            let mapped = segments.iter().any(|s: &Segment| s.range().contains(&at.addr));
            if n == first || size != 0x1000 {
                entry = Some(at);
            }
            if mapped {
                functions.push(Symbol { at, name: if n == first { "reset".into() } else { format!("reset_{n}") } });
            }
        }
        segments.push(header([b"2600" as &[u8], &[cart.scheme as u8, cart.superchip as u8]].concat()));
        Ok(Image {
            format: "Atari 2600 ROM",
            isa: Isa::Mos6502,
            platform: PlatformId::Atari2600,
            title: String::new(),
            segments,
            volatile,
            banking: Some(Banking { windows, canonical, switch: cart.switch() }),
            entry: entry.ok_or("no reset vector")?,
            functions,
        })
    }
}

/// The 6507's side of a cartridge with an ARM.
fn load_harmony(h: Harmony, b: &[u8]) -> Result<Image, String> {
    let mut whole = b.to_vec();
    if h.dpc() && whole.len() < 0x8000 {
        whole.splice(0..0, std::iter::repeat_n(0, 0x8000 - b.len()));
    }
    let hot: u16 = if h.dpc() { 0x1ff6 } else { 0x1ff4 };
    let mut segments = Vec::new();
    let mut volatile = Vec::new();
    for n in 0..h.banks {
        let at = h.program + n * 0x1000;
        let bank = whole.get(at..at + 0x1000).ok_or("the ROM is too short")?;
        let addr = (n as u64) << 16 | CART.start;
        // Not read-only, so that the bytes marked below are read as it runs.
        let mut segment = rom(format!("bank{n}"), addr, bank);
        segment.read_only = false;
        segments.push(segment);
        volatile.extend(h.changing(bank).map(|o| addr + o as u64..addr + o as u64 + 1));
        if h.dpc() {
            volatile.push(addr..addr + 0x28);
        }
        volatile.push((n as u64) << 16 | (hot as u64 | 0xf000)..(n as u64) << 16 | 0xfffc);
    }
    volatile.sort_by_key(|r| r.start);
    let first = h.first_bank();
    let mut functions = Vec::new();
    for n in 0..h.banks {
        let cpu = canonical(word(&whole, h.program + n * 0x1000 + 0xffc));
        if cpu >= CART.start {
            let at = CodeAddr::new((n as u64) << 16 | cpu, 0);
            functions.push(Symbol { at, name: if n == first { "reset".into() } else { format!("reset_{n}") } });
        }
    }
    let entry = canonical(word(&whole, h.program + first * 0x1000 + 0xffc));
    if entry < CART.start {
        return Err("no reset vector".into());
    }
    segments.push(header([b"2600" as &[u8], &[Scheme::Arm as u8, 0]].concat()));
    segments.push(Segment { name: "cartridge".into(), addr: WHOLE, bytes: whole, executable: false, read_only: true });
    let switch = Some(Switch { mask: 0x1fff, first: hot, last: 0x1ffb, on_read: true });
    Ok(Image {
        format: "Atari 2600 ROM",
        isa: Isa::Mos6502,
        platform: PlatformId::Atari2600,
        title: String::new(),
        segments,
        volatile,
        banking: Some(Banking { windows: vec![window(CART, None)], canonical, switch }),
        entry: CodeAddr::new((first as u64) << 16 | entry, 0),
        functions,
    })
}

untimed_platform!(Atari2600, &[]);
