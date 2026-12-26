//! The Atari 7800: MARIA, and the parts of TIA and RIOT it uses.
//!
//! The console's own firmware only checks the cartridge's signature, so it is
//! left out and programs start in the state it leaves behind.

use crate::palette::rgb;
use crate::pokey::Pokey;
use crate::riot::Riot;
use crate::tia_sound::TiaSound;
use lift_atari::a7800::{canonical, Cart, Low};
use lift_atari::HEADER;
use lift_runtime::sound::Sample;
use lift_runtime::{Button, Controller, Frame, Inputs};
use mos6502_machine::{collect, Bus, Console, Data, MOS6502};

const WIDTH: usize = 320;
const HEIGHT: usize = 243;
const LINES: u32 = 263;
const FIRST_LINE: u32 = LINES - HEIGHT as u32;
/// A line takes 113.5 cycles, so count in halves.
const HALF_CYCLES: u64 = 227;
/// Pixels are drawn four per cycle, starting this many into the line.
const LEFT: u64 = 134;

pub static CONSOLE: Console = Console {
    controller: Controller {
        id: "atari7800",
        name: "Atari 7800",
        players: {
            use Button::*;
            // Start is the console's reset button, and X its pause button.
            &[&[Up, Down, Left, Right, A, B, X, Start, Select], &[Up, Down, Left, Right, A, B]]
        },
    },
    width: WIDTH,
    height: HEIGHT,
    fps: 59.96,
    insert: |data, _| Ok(Box::new(Atari7800::new(data)?)),
    extras: &[],
    cpu: &MOS6502,
};

struct Atari7800 {
    riot: Riot,
    cart: Cart,
    /// Banks in order, or without banks the whole address space.
    rom: Vec<u8>,
    bank: usize,
    cart_ram: Vec<u8>,
    /// $1800-$27FF.
    ram: [u8; 0x1000],
    regs: [u8; 32],
    line: u32,
    /// Start of the line, in half cycles.
    start: u64,
    /// Pixels of the line already drawn.
    drawn: usize,
    /// Palette entries of the line being shown, and of the next one.
    shown: [u8; WIDTH],
    next: [u8; WIDTH],
    pixels: Vec<u32>,
    frame_done: bool,
    /// Display list list: next entry, and the current zone.
    list: u16,
    zone: [u8; 3],
    offset: u8,
    active: bool,
    nmi: bool,
    stall: u32,
    /// Left and right button of both joysticks.
    buttons: [[bool; 2]; 2],
    sound: TiaSound,
    /// In the cartridge, at $4000.
    pokey: Option<Pokey>,
    mix: Vec<Sample>,
}

const CTRL: usize = 0x1c;

impl Atari7800 {
    fn new(data: &Data) -> Result<Atari7800, String> {
        let cart = crate::header(data).and_then(Cart::from_header).ok_or("no cartridge description")?;
        let place = |a: u64| {
            let a = a as usize;
            if cart.banked {
                (a >> 16) * 0x4000 + (a & 0x3fff)
            } else {
                a
            }
        };
        let rom = collect(data, |a| (a < HEADER).then(|| place(a)));
        if rom.len() < 0x8000 || !cart.banked && rom.len() != 0x1_0000 {
            return Err("the ROM is incomplete".into());
        }
        Ok(Atari7800 {
            riot: Riot::new(),
            cart,
            rom,
            bank: 0,
            cart_ram: vec![0; 0x4000],
            ram: [0; 0x1000],
            regs: [0; 32],
            line: 0,
            start: 0,
            drawn: 0,
            shown: [0; WIDTH],
            next: [0; WIDTH],
            pixels: vec![0; WIDTH * HEIGHT],
            frame_done: false,
            list: 0,
            zone: [0; 3],
            offset: 0,
            active: false,
            nmi: false,
            stall: 0,
            buttons: [[false; 2]; 2],
            sound: TiaSound::new(),
            pokey: cart.pokey.then(Pokey::new),
            mix: vec![],
        })
    }

    /// RAM behind an address, including the zero page and stack.
    fn ram_index(a: u16) -> Option<usize> {
        match canonical(a as u64) as usize {
            a @ 0x1800..=0x27ff => Some(a - 0x1800),
            a @ 0x2800..=0x3fff => Some((a & 0x7ff) + 0x800),
            _ => None,
        }
    }

    fn rom_bank(&self, a: u16) -> usize {
        let last = self.rom.len() / 0x4000 - 1;
        match a >> 14 {
            1 => last - 1,
            2 => self.bank,
            _ => last,
        }
    }

    /// Memory as the picture processor sees it.
    fn memory(&self, a: u16) -> u8 {
        if let Some(n) = Self::ram_index(a) {
            return self.ram[n];
        }
        match a {
            0..=0x3fff => 0,
            _ if !self.cart.banked => self.rom[a as usize],
            0x4000..=0x7fff if self.cart.low == Low::Ram => self.cart_ram[a as usize & 0x3fff],
            0x4000..=0x7fff if self.cart.low == Low::Nothing => 0,
            _ => self.rom[self.rom_bank(a) * 0x4000 + (a as usize & 0x3fff)],
        }
    }

    fn next_zone(&mut self) {
        self.zone = std::array::from_fn(|n| self.memory(self.list.wrapping_add(n as u16)));
        self.list = self.list.wrapping_add(3);
        self.offset = self.zone[0] & 15;
        self.nmi |= self.zone[0] & 0x80 != 0;
    }

    /// Graphics at an address the zone declares empty read as zero.
    fn graphics(&self, a: u16) -> u8 {
        let hole = |flag: u8, bits: u16| self.zone[0] & flag != 0 && a & bits == bits;
        if hole(0x40, 0x9000) || hole(0x20, 0x8800) {
            0
        } else {
            self.memory(a)
        }
    }

    fn put(&mut self, x: usize, palette: u8, colour: u8) {
        // In "kangaroo" mode, transparent pixels erase what is below.
        if colour == 0 && self.regs[CTRL] & 4 == 0 {
            return;
        }
        if let Some(p) = self.next.get_mut(x & 0x1ff) {
            *p = if colour == 0 { 0 } else { palette << 2 | colour };
        }
    }

    /// Draw a byte at a position in 320ths. Returns the width it takes.
    fn draw(&mut self, x: usize, b: u8, palette: u8, wide: bool) -> usize {
        let bit = |n: u8| b >> n & 1;
        match (self.regs[CTRL] & 3, wide) {
            (0 | 1, false) => {
                for n in 0..4 {
                    let c = b >> (6 - 2 * n) & 3;
                    self.put(x + 2 * n, palette, c);
                    self.put(x + 2 * n + 1, palette, c);
                }
                8
            }
            (0 | 1, true) => {
                for (n, c, p) in [(0, b >> 6, b >> 2), (1, b >> 4, b)] {
                    self.put(x + 2 * n, palette & 4 | p & 3, c & 3);
                    self.put(x + 2 * n + 1, palette & 4 | p & 3, c & 3);
                }
                4
            }
            (2, true) => {
                for n in 0..4 {
                    self.put(x + n as usize, palette & 4, bit(7 - n) << 1 | bit(3 - n));
                }
                4
            }
            (2, false) => {
                for n in 0..8 {
                    let low = if n % 2 == 0 { palette >> 1 & 1 } else { palette & 1 };
                    self.put(x + n as usize, palette & 4, bit(7 - n) << 1 | low);
                }
                8
            }
            (_, false) => {
                for n in 0..8 {
                    self.put(x + n as usize, palette, bit(7 - n) << 1);
                }
                8
            }
            (_, true) => {
                for n in 0..4 {
                    let p = if n < 2 { b >> 2 } else { b };
                    self.put(x + n as usize, palette & 4 | p & 3, bit(7 - n) << 1);
                }
                4
            }
        }
    }

    /// Walk the display list of the current zone and draw the next line.
    /// Returns the cycles the CPU is halted for.
    fn display_list(&mut self) -> u32 {
        let mut at = u16::from_be_bytes([self.zone[1], self.zone[2]]);
        let mut clocks = 16;
        let mut wide = false;
        // The hardware runs out of time at the end of the line.
        while clocks < 430 {
            let h: [u8; 5] = std::array::from_fn(|n| self.memory(at.wrapping_add(n as u16)));
            if h[1] & 0x5f == 0 {
                break;
            }
            let mut indirect = false;
            let (high, info, x) = if h[1] & 0x1f == 0 {
                wide = h[1] & 0x80 != 0;
                indirect = h[1] & 0x20 != 0;
                at = at.wrapping_add(5);
                clocks += 10;
                (h[2], h[3], h[4])
            } else {
                at = at.wrapping_add(4);
                clocks += 8;
                (h[2], h[1], h[3])
            };
            let (palette, count) = (info >> 5, 32 - (info & 31) as u16);
            let mut x = x as usize * 2;
            let base = u16::from_be_bytes([high, h[0]]);
            let double = self.regs[CTRL] & 0x10 != 0;
            for n in 0..count {
                if indirect {
                    let c = self.memory(base.wrapping_add(n));
                    let page = self.regs[0x14].wrapping_add(self.offset);
                    let a = u16::from_be_bytes([page, c]);
                    clocks += 3;
                    for k in 0..=double as u16 {
                        let b = self.graphics(a.wrapping_add(k));
                        x += self.draw(x, b, palette, wide);
                        clocks += 3;
                    }
                } else {
                    let a = base.wrapping_add((self.offset as u16) << 8).wrapping_add(n);
                    let b = self.graphics(a);
                    x += self.draw(x, b, palette, wide);
                    clocks += 3;
                }
            }
        }
        clocks.min(430) / 4
    }

    fn start_line(&mut self) {
        self.shown = self.next;
        self.next = [0; WIDTH];
        self.drawn = 0;
        let enabled = self.regs[CTRL] & 0x60 == 0x40;
        if self.line == FIRST_LINE - 1 {
            self.active = enabled;
            if enabled {
                self.list = u16::from_be_bytes([self.regs[0x0c], self.regs[0x10]]);
                self.next_zone();
            }
        }
        if self.active && enabled && self.line >= FIRST_LINE - 1 && self.line < LINES - 1 {
            self.stall += self.display_list();
            if self.offset == 0 {
                self.next_zone();
            } else {
                self.offset -= 1;
            }
        }
    }

    fn draw_to(&mut self, x: usize) {
        if self.line >= FIRST_LINE {
            let row = (self.line - FIRST_LINE) as usize * WIDTH;
            for x in self.drawn..x {
                let c = self.shown[x] as usize;
                self.pixels[row + x] = rgb(self.regs[if c & 3 == 0 { 0 } else { c }]);
            }
        }
        self.drawn = self.drawn.max(x);
    }
}

impl Bus for Atari7800 {
    fn read(&mut self, a: u16, now: u64) -> u8 {
        if let Some(n) = Self::ram_index(a) {
            return self.ram[n];
        }
        match a {
            0..=0x3ff if a & 0xff < 0x20 => match a & 15 {
                // Two buttons, high when pressed, and both on the old input.
                r @ 8..=11 => {
                    let r = r as usize - 8;
                    (self.buttons[r / 2][1 - r % 2] as u8) << 7
                }
                r @ (12 | 13) => (!self.buttons[r as usize - 12].contains(&true) as u8) << 7,
                _ => 0,
            },
            0..=0x3ff if a & 0xff < 0x40 => {
                self.sync(now);
                if a & 31 == 8 && self.line < FIRST_LINE {
                    0x80
                } else {
                    0
                }
            }
            0x280..=0x2ff => self.riot.read(a, now),
            0x480..=0x4ff => self.riot.ram[a as usize & 0x7f],
            0x4000..=0x400f if self.cart.pokey => self.pokey.as_mut().map_or(0, |p| p.read(a & 15, now)),
            _ => self.memory(a),
        }
    }

    fn write(&mut self, a: u16, v: u8, now: u64) {
        if let Some(n) = Self::ram_index(a) {
            self.ram[n] = v;
            return;
        }
        match a {
            0..=0x3ff if (0x20..0x40).contains(&(a & 0xff)) => {
                self.sync(now);
                if a & 31 == 4 {
                    let end = (self.start + HALF_CYCLES).div_ceil(2);
                    self.stall += end.saturating_sub(now) as u32;
                } else {
                    self.regs[a as usize & 31] = v;
                }
            }
            // Two colour clocks per cycle.
            0..=0x3ff if a & 0xff < 0x20 => self.sound.write(a & 31, v, now * 2),
            0x280..=0x2ff => self.riot.write(a, v, now),
            0x480..=0x4ff => self.riot.ram[a as usize & 0x7f] = v,
            0x4000..=0x400f if self.cart.pokey => {
                if let Some(p) = &mut self.pokey {
                    p.write(a & 15, v, now);
                }
            }
            0x4000..=0x7fff if self.cart.low == Low::Ram => self.cart_ram[a as usize & 0x3fff] = v,
            0x8000..=0xbfff if self.cart.banked => self.bank = v as usize % (self.rom.len() / 0x4000),
            _ => {}
        }
    }

    fn peek(&self, a: u16) -> Option<u8> {
        match a {
            0x480..=0x4ff => Some(self.riot.ram[a as usize & 0x7f]),
            0x4000.. => Some(self.memory(a)),
            _ => Self::ram_index(a).map(|n| self.ram[n]),
        }
    }

    fn resolve(&self, a: u16) -> u32 {
        let cpu = canonical(a as u64) as u32;
        let rom = a >= 0x8000 || a >= 0x4000 && self.cart.low == Low::Rom;
        if self.cart.banked && rom {
            (self.rom_bank(a) as u32) << 16 | cpu
        } else {
            cpu
        }
    }

    fn sync(&mut self, now: u64) {
        while self.start + HALF_CYCLES <= now * 2 {
            self.draw_to(WIDTH);
            self.start += HALF_CYCLES;
            self.line += 1;
            if self.line == LINES {
                self.line = 0;
                self.frame_done = true;
            }
            self.start_line();
        }
        let clocks = (now * 2 - self.start) * 2;
        self.draw_to((clocks.saturating_sub(LEFT) as usize).min(WIDTH));
    }

    fn next_event(&self) -> u64 {
        if self.nmi || self.frame_done {
            0
        } else {
            (self.start + HALF_CYCLES).div_ceil(2)
        }
    }

    fn take_stall(&mut self) -> u32 {
        std::mem::take(&mut self.stall)
    }
    fn take_nmi(&mut self) -> bool {
        std::mem::take(&mut self.nmi)
    }
    fn irq(&self) -> bool {
        false
    }

    fn take_frame(&mut self) -> Option<Frame<'_>> {
        std::mem::take(&mut self.frame_done).then_some(Frame { width: WIDTH, height: HEIGHT, pixels: &self.pixels })
    }

    fn take_sound(&mut self, now: u64, out: &mut Vec<Sample>) {
        self.sound.take(now * 2, out);
        if let Some(p) = &mut self.pokey {
            self.mix.clear();
            p.take_sound(now, &mut self.mix);
            for (a, b) in out.iter_mut().zip(&self.mix) {
                *a = [a[0].saturating_add(b[0]), a[1].saturating_add(b[1])];
            }
        }
    }

    fn set_input(&mut self, inputs: &Inputs) {
        self.riot.set_input(inputs, Some(Button::X));
        self.buttons = std::array::from_fn(|n| [Button::A, Button::B].map(|b| inputs[n].held(b)));
    }
}
