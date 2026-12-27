//! The Atari 2600: TIA, RIOT and cartridge.

use crate::harmony::Cartridge;
use crate::riot::Riot;
use crate::tia::{Tia, LINE};
use crate::tia_sound::TiaSound;
use lift_atari::a2600::{canonical, canonical_2k, Cart, Scheme, WHOLE};
use lift_atari::harmony::{Harmony, Kind};
use lift_atari::HEADER;
use lift_runtime::sound::Sample;
use lift_runtime::{Button, Controller, Frame, Inputs};
use mos6502_machine::{collect, Bus, Console, Data, MOS6502};

const WIDTH: usize = 320;
const HEIGHT: usize = 220;
/// Added to the number of a page of RAM, to tell it from a bank of ROM.
const RAM_BANK: usize = 0x100;
/// Cycles per line.
const CYCLES: u64 = LINE / 3;

pub static CONSOLE: Console = Console {
    controller: Controller {
        id: "atari2600",
        name: "Atari 2600",
        players: {
            use Button::*;
            // Start is the console's reset switch.
            &[&[Up, Down, Left, Right, A, Start, Select], &[Up, Down, Left, Right, A]]
        },
    },
    width: WIDTH,
    height: HEIGHT,
    fps: 59.92,
    insert: |data, _| Ok(Box::new(Atari2600::new(data)?)),
    extras: &[],
    cpu: &MOS6502,
};

struct Atari2600 {
    tia: Tia,
    sound: TiaSound,
    riot: Riot,
    cart: Cart,
    rom: Vec<u8>,
    ram: Vec<u8>,
    /// Banks in the windows; one for schemes that switch everything.
    banks: [usize; 4],
    picture: Vec<u32>,
    /// Triggers of both joysticks.
    fire: [bool; 2],
    /// The trigger inputs remember a press if told to.
    latched: [bool; 2],
    latch_mode: bool,
    stall: u32,
    arm: Option<Box<Cartridge>>,
}

impl Atari2600 {
    fn new(data: &Data) -> Result<Atari2600, String> {
        let cart = crate::header(data).and_then(Cart::from_header).ok_or("no cartridge description")?;
        // 2K are stored at the end of the 4K window.
        let flat = cart.scheme == Scheme::Flat && !data.iter().any(|d| d.0 & 0xffff < 0xf800 && d.0 < HEADER);
        let size = if flat { 0x800 } else { cart.bank_size() };
        // 2K of ROM, high in the cartridge space.
        let flat = flat || cart.scheme == Scheme::Cv;
        let rom = collect(data, |a| (a < HEADER).then_some((a >> 16) as usize * size + (a as usize & (size - 1))));
        // The image holds the banks of 2K at F800 as if they ended a 4K.
        if rom.len() % size != 0 || rom.is_empty() || flat && rom.len() != size {
            return Err("the ROM is incomplete".into());
        }
        let last = rom.len() / size - 1;
        let arm = match cart.scheme {
            Scheme::Arm => {
                let whole = data.iter().find(|d| d.0 == WHOLE).ok_or("the ROM is incomplete")?.1;
                let layout = Harmony::identify(whole).ok_or("no driver for the ARM")?;
                Some(Box::new(Cartridge::new(layout, whole.to_vec())))
            }
            _ => None,
        };
        let banks = match cart.scheme {
            Scheme::E0 => [4, 5, 6, 7],
            // The second is the fixed bank, the third the page of E7's RAM.
            Scheme::Tiger | Scheme::ThreeE | Scheme::E7 => [0, last, 0, 0],
            Scheme::Flat | Scheme::Cv => [0; 4],
            Scheme::Arm => [arm.as_ref().map_or(0, |a| a.layout.first_bank()), 0, 0, 0],
            _ => [cart.first_bank(&rom), 0, 0, 0],
        };
        Ok(Atari2600 {
            tia: Tia::new(),
            sound: TiaSound::new(),
            riot: Riot::new(),
            cart,
            rom,
            ram: vec![0; 0x8000],
            banks,
            picture: vec![],
            fire: [false; 2],
            latched: [false; 2],
            latch_mode: false,
            stall: 0,
            arm,
        })
    }

    /// Bank number and size at an address in the cartridge.
    fn bank(&self, a: u16) -> (usize, usize) {
        match self.cart.scheme {
            Scheme::E0 => (self.banks[(a >> 10 & 3) as usize], 0x400),
            Scheme::Tiger | Scheme::ThreeE | Scheme::E7 => (self.banks[(a >> 11 & 1) as usize], 0x800),
            Scheme::Flat | Scheme::Cv => (0, self.rom.len()),
            _ => (self.banks[0], 0x1000),
        }
    }

    fn rom(&self, a: u16) -> u8 {
        let (bank, size) = self.bank(a);
        self.rom[bank * size + (a as usize & (size - 1))]
    }

    fn switch(&mut self, a: u16, v: u8, write: bool) {
        let Some(s) = self.cart.switch().filter(|s| s.hit(a, write)) else { return };
        let n = ((a & s.mask) - s.first) as usize;
        let banks = self.rom.len() / self.cart.bank_size();
        match self.cart.scheme {
            Scheme::E0 if n < 24 => self.banks[n / 8] = n % 8,
            Scheme::Tiger => self.banks[0] = v as usize % (self.rom.len() / 0x800),
            Scheme::Arm => {
                if let Some(arm) = &self.arm {
                    // CDF's hot spots begin two lower, one bank before.
                    let bank = match arm.layout.kind {
                        Kind::DpcPlus => Some(n),
                        Kind::CdfJPlus => Some(n % 7),
                        _ => Some((n + 6) % 7),
                    };
                    self.banks[0] = bank.unwrap_or(0);
                }
            }
            Scheme::F0 => self.banks[0] = (self.banks[0] + 1) % banks,
            Scheme::Ua | Scheme::Econo => self.banks[0] = (n != 0) as usize,
            // Banks from 256 on stand for RAM.
            Scheme::ThreeE if n == 0 => self.banks[0] = RAM_BANK + (v as usize & 31),
            Scheme::ThreeE => self.banks[0] = v as usize % banks,
            Scheme::E7 if n < 8 => self.banks[0] = n,
            Scheme::E7 => self.banks[2] = n - 8,
            _ => self.banks[0] = n,
        }
    }

    /// Cartridge RAM at an address: its index, and whether that is the port
    /// for writing.
    fn cart_ram(&self, a: u16) -> Option<(usize, bool)> {
        let a = a as usize & 0xfff;
        match self.cart.scheme {
            // These read low and write high.
            Scheme::Cv => (a < 0x800).then_some((a & 0x3ff, a >= 0x400)),
            Scheme::ThreeE => {
                let page = self.banks[0].checked_sub(RAM_BANK)?;
                (a < 0x800).then_some((page * 0x400 + (a & 0x3ff), a >= 0x400))
            }
            // 1K in place of the last bank, and pages of 256 bytes at $1800.
            Scheme::E7 => match a {
                0..=0x7ff if self.banks[0] == 7 => Some((a & 0x3ff, a < 0x400)),
                0x800..=0x9ff => Some((0x400 + self.banks[2] * 0x100 + (a & 0xff), a < 0x900)),
                _ => None,
            },
            // The others write low and read high.
            _ => {
                let size = self.cart.ram();
                (a < size).then(|| (a & (size / 2 - 1), a < size / 2))
            }
        }
    }
}
impl Bus for Atari2600 {
    fn read(&mut self, a: u16, now: u64) -> u8 {
        // Some cartridges watch addresses outside of their own.
        self.switch(a, 0, false);
        if a & 0x1000 != 0 {
            if let Some(mut arm) = self.arm.take() {
                let start = self.banks[0] * 0x1000;
                let v = arm.read(a, &self.rom[start..start + 0x1000], now);
                self.arm = Some(arm);
                return v.unwrap_or_else(|| self.rom(a));
            }
            return match self.cart_ram(a) {
                Some((n, _)) => self.ram[n],
                None => self.rom(a),
            };
        }
        if a & 0x80 == 0 {
            self.tia.sync(now * 3);
            let v = match a & 15 {
                r @ (12 | 13) => {
                    let pressed = if self.latch_mode { self.latched } else { self.fire };
                    (!pressed[r as usize - 12] as u8) << 7
                }
                r => self.tia.read(r),
            };
            // The other lines keep what was on the bus last.
            return v | a as u8 & 0x3f;
        }
        if a & 0x200 == 0 {
            self.riot.ram[a as usize & 0x7f]
        } else {
            self.riot.read(a, now)
        }
    }

    fn write(&mut self, a: u16, v: u8, now: u64) {
        self.switch(a, v, true);
        if a & 0x1000 != 0 {
            if let Some((n, true)) = self.cart_ram(a) {
                self.ram[n] = v;
            }
            if let Some(arm) = &mut self.arm {
                arm.write(a, v, now);
            }
        } else if a & 0x80 == 0 {
            match a & 0x3f {
                2 => self.stall += ((CYCLES - now % CYCLES) % CYCLES) as u32,
                r @ 0x15..=0x1a => self.sound.write(r, v, now * 3),
                r => {
                    if r == 1 {
                        self.latch_mode = v & 0x40 != 0;
                        if !self.latch_mode {
                            self.latched = [false; 2];
                        }
                    }
                    self.tia.write(r, v, now * 3);
                }
            }
        } else if a & 0x200 == 0 {
            self.riot.ram[a as usize & 0x7f] = v;
        } else {
            self.riot.write(a, v, now);
        }
    }

    fn peek(&self, a: u16) -> Option<u8> {
        if a & 0x1000 != 0 {
            Some(self.cart_ram(a).map_or_else(|| self.rom(a), |(n, _)| self.ram[n]))
        } else {
            (a & 0x280 == 0x80).then(|| self.riot.ram[a as usize & 0x7f])
        }
    }

    fn chip_counts(&self) -> Option<(&'static str, [u64; 2])> {
        self.arm.as_ref().map(|a| ("Harmony's ARM", a.counts()))
    }

    fn patched(&self, a: u16) -> bool {
        let Some(arm) = self.arm.as_ref().filter(|_| a & 0x1000 != 0) else { return false };
        let at = self.banks[0] * 0x1000 + (a as usize & 0xfff);
        let from = at.saturating_sub(2).max(self.banks[0] * 0x1000);
        let around = &self.rom[from..(at + 3).min(self.rom.len())];
        arm.layout.changing(around).any(|o| from + o == at)
    }

    fn resolve(&self, a: u16) -> u32 {
        let mirrored = self.rom.len() == 0x800 && self.cart.scheme == Scheme::Flat;
        let cpu = if mirrored { canonical_2k(a as u64) } else { canonical(a as u64) } as u32;
        if a & 0x1000 != 0 {
            (self.bank(a).0 as u32) << 16 | cpu
        } else {
            cpu
        }
    }

    fn sync(&mut self, now: u64) {
        self.tia.sync(now * 3);
    }

    fn next_event(&self) -> u64 {
        if self.tia.frame_done {
            0
        } else {
            (self.tia.clock + self.tia.until_timeout()).div_ceil(3)
        }
    }

    fn take_stall(&mut self) -> u32 {
        std::mem::take(&mut self.stall)
    }
    fn take_nmi(&mut self) -> bool {
        false
    }
    fn irq(&self) -> bool {
        false
    }

    fn take_frame(&mut self) -> Option<Frame<'_>> {
        if !std::mem::take(&mut self.tia.frame_done) {
            return None;
        }
        // Lines are counted from the start of the vertical sync. European
        // programs have 50 more of them and start later.
        let first = if self.tia.lines_in_frame > 290 { 54 } else { 28 };
        self.picture = self.tia.picture(first, HEIGHT);
        Some(Frame { width: WIDTH, height: HEIGHT, pixels: &self.picture })
    }

    fn take_sound(&mut self, now: u64, out: &mut Vec<Sample>) {
        self.sound.take(now * 3, out);
    }

    fn set_input(&mut self, inputs: &Inputs) {
        self.riot.set_input(inputs, None);
        for n in 0..2 {
            self.fire[n] = inputs[n].held(Button::A);
            self.latched[n] |= self.fire[n] && self.latch_mode;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lift_atari::a2600::Atari2600Rom;
    use lift_core::BinaryFormat;

    /// A cartridge whose every 2K starts with its number, with some code and
    /// possibly a tag to tell the scheme by.
    fn insert(len: usize, code: &[u8], tag: &[u8]) -> Atari2600 {
        let mut b: Vec<u8> = (0..len).map(|i| (i * 7 / 3) as u8 | 1).collect();
        for (n, bank) in b.chunks_mut(0x800).enumerate() {
            bank[0] = n as u8;
        }
        for bank in b.chunks_mut(0x1000.min(len)) {
            let end = bank.len();
            bank[end - 4..end - 2].copy_from_slice(&[0x00, 0xf1]);
        }
        b[0x200..0x200 + code.len()].copy_from_slice(code);
        b[len - 8..len - 8 + tag.len()].copy_from_slice(tag);
        let image = Atari2600Rom.load(&b).unwrap();
        let data: Vec<(u64, &[u8])> = image.segments.iter().map(|s| (s.addr, &s.bytes[..])).collect();
        Atari2600::new(&data).unwrap()
    }

    #[test]
    fn large_and_unusual_cartridges() {
        for (len, scheme, hot, bank) in
            [(0x1_0000, Scheme::Ef, 0x1fe5, 5), (0x2_0000, Scheme::Df, 0x1fd1, 17), (0x4_0000, Scheme::Bf, 0x1fb2, 50)]
        {
            let tag: &[u8] = match scheme {
                Scheme::Ef => b"EFEF",
                Scheme::Df => b"DFDF",
                _ => b"BFBF",
            };
            let mut c = insert(len, &[], tag);
            assert_eq!(c.cart.scheme, scheme);
            c.read(hot, 0);
            assert_eq!(c.read(0x1000, 0), bank * 2, "{scheme:?}");
        }

        let mut c = insert(0x1_0000, &[], &[]);
        assert_eq!(c.cart.scheme, Scheme::F0);
        let before = c.banks[0];
        c.read(0x1ff0, 0);
        assert_eq!(c.banks[0], (before + 1) % 16);

        let mut c = insert(0x2000, &[0x8d, 0x40, 0x02], &[]);
        assert_eq!(c.cart.scheme, Scheme::Ua);
        c.write(0x0240, 0, 0);
        assert_eq!(c.read(0x1000, 0), 2);
        c.read(0x0220, 0);
        assert_eq!(c.read(0x1000, 0), 0);
    }

    #[test]
    fn cartridges_with_ram() {
        let mut c = insert(0x4000, &[0xad, 0xe5, 0xff], &[]);
        assert_eq!(c.cart.scheme, Scheme::E7);
        c.read(0x1fe2, 0);
        assert_eq!(c.read(0x1000, 0), 2);
        c.read(0x1fe7, 0);
        c.write(0x1003, 42, 0);
        assert_eq!(c.read(0x1403, 0), 42);
        c.write(0x1805, 7, 0);
        assert_eq!(c.read(0x1905, 0), 7);

        let mut c = insert(0x8000, &[0x85, 0x3f, 0x85, 0x3f, 0x85, 0x3e, 0xa9, 0x00], &[]);
        assert_eq!(c.cart.scheme, Scheme::ThreeE);
        c.write(0x003e, 3, 0);
        c.write(0x1401, 9, 0);
        assert_eq!(c.read(0x1001, 0), 9);
        c.write(0x003f, 4, 0);
        assert_eq!(c.read(0x1000, 0), 4);

        let mut c = insert(0x800, &[0x9d, 0xff, 0xf3], &[]);
        assert_eq!(c.cart.scheme, Scheme::Cv);
        c.write(0x1405, 11, 0);
        assert_eq!((c.read(0x1005, 0), c.read(0x1800, 0)), (11, 0));
    }
}