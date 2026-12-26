//! The Atari 2600: TIA, RIOT and cartridge.

use crate::riot::Riot;
use crate::tia::{Tia, LINE};
use crate::tia_sound::TiaSound;
use lift_atari::a2600::{canonical, canonical_2k, Cart, Scheme};
use lift_atari::HEADER;
use lift_runtime::sound::Sample;
use lift_runtime::{Button, Controller, Frame, Inputs};
use mos6502_machine::{collect, Bus, Console, Data, MOS6502};

const WIDTH: usize = 320;
const HEIGHT: usize = 220;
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
    ram: [u8; 256],
    /// Banks in the windows; one for schemes that switch everything.
    banks: [usize; 4],
    picture: Vec<u32>,
    /// Triggers of both joysticks.
    fire: [bool; 2],
    /// The trigger inputs remember a press if told to.
    latched: [bool; 2],
    latch_mode: bool,
    stall: u32,
}

impl Atari2600 {
    fn new(data: &Data) -> Result<Atari2600, String> {
        let cart = crate::header(data).and_then(Cart::from_header).ok_or("no cartridge description")?;
        // 2K are stored at the end of the 4K window.
        let flat = cart.scheme == Scheme::Flat && !data.iter().any(|d| d.0 & 0xffff < 0xf800 && d.0 < HEADER);
        let size = if flat { 0x800 } else { cart.bank_size() };
        let rom = collect(data, |a| (a < HEADER).then_some((a >> 16) as usize * size + (a as usize & (size - 1))));
        if rom.len() % size != 0 || rom.is_empty() {
            return Err("the ROM is incomplete".into());
        }
        let last = rom.len() / size - 1;
        let banks = match cart.scheme {
            Scheme::E0 => [4, 5, 6, 7],
            Scheme::Tiger => [0, last, 0, 0],
            Scheme::Flat => [0; 4],
            _ => [cart.first_bank(&rom), 0, 0, 0],
        };
        Ok(Atari2600 {
            tia: Tia::new(),
            sound: TiaSound::new(),
            riot: Riot::new(),
            cart,
            rom,
            ram: [0; 256],
            banks,
            picture: vec![],
            fire: [false; 2],
            latched: [false; 2],
            latch_mode: false,
            stall: 0,
        })
    }

    /// Bank number and size at an address in the cartridge.
    fn bank(&self, a: u16) -> (usize, usize) {
        match self.cart.scheme {
            Scheme::E0 => (self.banks[(a >> 10 & 3) as usize], 0x400),
            Scheme::Tiger => (self.banks[(a >> 11 & 1) as usize], 0x800),
            Scheme::Flat => (0, self.rom.len()),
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
        match self.cart.scheme {
            Scheme::E0 if n < 24 => self.banks[n / 8] = n % 8,
            Scheme::Tiger => self.banks[0] = v as usize % (self.rom.len() / 0x800),
            _ => self.banks[0] = n,
        }
    }

    /// Cartridge RAM at an address: its index, and whether that is the port
    /// for writing.
    fn cart_ram(&self, a: u16) -> Option<(usize, bool)> {
        let (size, a) = (self.cart.ram(), a as usize & 0xfff);
        (a < size).then(|| (a & (size / 2 - 1), a < size / 2))
    }
}

impl Bus for Atari2600 {
    fn read(&mut self, a: u16, now: u64) -> u8 {
        if a & 0x1000 != 0 {
            self.switch(a, 0, false);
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

    fn resolve(&self, a: u16) -> u32 {
        let cpu = if self.rom.len() == 0x800 { canonical_2k(a as u64) } else { canonical(a as u64) } as u32;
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
