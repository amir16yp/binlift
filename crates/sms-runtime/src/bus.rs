//! Everything on the other side of the CPU's pins: memory and ports.

use crate::cart::Cart;
use crate::psg::Psg;
use crate::vdp::{Vdp, LINE};
use crate::CLOCK;
use lift_runtime::{Button, Inputs};
use lift_z80::{PORTS, REFRESH};

pub struct Bus {
    pub cart: Cart,
    pub vdp: Vdp,
    pub psg: Psg,
    wram: [u8; 0x2000],
    /// Directions of the two lines of the controller ports that can be
    /// outputs, and their levels.
    lines: u8,
    /// Buttons of both controllers and the console, as ports `$DC` and `$DD`
    /// report them: a bit is clear while held.
    pads: u16,
    /// The pause button was pressed and the CPU has not seen it.
    pub pause: bool,
    paused: bool,
    japanese: bool,
    /// What was added to the refresh register.
    refresh: u8,
}

impl Bus {
    pub fn new(cart: Cart, japanese: bool) -> Bus {
        let mut wram = [0; 0x2000];
        // The firmware notes how it left the memory control port.
        wram[0] = 0xab;
        Bus {
            cart,
            vdp: Vdp::new(),
            psg: Psg::new(CLOCK),
            wram,
            lines: 0xff,
            pads: 0xffff,
            pause: false,
            paused: false,
            japanese,
            refresh: 0,
        }
    }

    /// Where the code at `a` is in the image.
    pub fn resolve(&self, a: u16) -> u32 {
        if a < 0xc000 {
            self.cart.resolve(a)
        } else {
            lift_sms::canonical(a as u64) as u32
        }
    }

    /// Read memory without side effects.
    pub fn peek(&self, a: u16) -> u8 {
        if a < 0xc000 {
            self.cart.read(a)
        } else {
            self.wram[a as usize & 0x1fff]
        }
    }

    pub fn set_input(&mut self, inputs: Inputs) {
        use Button::*;
        let mut held = 0u16;
        // Button 1 is the left one, where B is on a gamepad.
        let buttons = [Up, Down, Left, Right, B, A];
        for (player, first) in [(0, 0), (1, 6)] {
            for (n, b) in buttons.into_iter().enumerate() {
                held |= (inputs[player].held(b) as u16) << (first + n);
            }
        }
        // The reset button.
        held |= (inputs[0].held(Select) as u16) << 12;
        self.pads = !held;
        let paused = inputs[0].held(Start);
        self.pause |= paused && !self.paused;
        self.paused = paused;
    }

    /// Port `$DD`, where the two lines a program can drive also show.
    fn second_port(&self) -> u8 {
        let mut v = (self.pads >> 8) as u8;
        for (direction, level, bit) in [(1, 5, 6), (3, 7, 7)] {
            if self.lines >> direction & 1 == 0 {
                // A Japanese console reads back the opposite.
                let high = (self.lines >> level & 1 != 0) != self.japanese;
                v = v & !(1 << bit) | (high as u8) << bit;
            }
        }
        v
    }

    fn input(&mut self, port: u8, now: u64) -> u8 {
        match (port >> 6, port & 1) {
            (1, 0) => self.vdp.v_counter(),
            // Across a line, in steps of two pixels.
            (1, _) => (now % LINE * 3 / 4) as u8,
            (2, 0) => self.vdp.read_data(),
            (2, _) => self.vdp.read_status(),
            (3, 0) => self.pads as u8,
            (3, _) => self.second_port(),
            _ => 0xff,
        }
    }

    fn output(&mut self, port: u8, v: u8, now: u64) {
        match (port >> 6, port & 1) {
            (0, 1) => self.lines = v,
            (1, _) => self.psg.write(v, now),
            (2, 0) => self.vdp.write_data(v),
            (2, _) => self.vdp.write_control(v),
            _ => {}
        }
    }

    /// Cycles the refresh register has counted, about one per instruction.
    fn counted(now: u64) -> u8 {
        (now / 4) as u8
    }

    pub fn read(&mut self, a: u32, now: u64) -> u8 {
        self.vdp.sync(now);
        match a {
            REFRESH => {
                let v = Self::counted(now).wrapping_add(self.refresh);
                v & 0x7f | self.refresh & 0x80
            }
            PORTS.. => self.input(a as u8, now),
            _ => self.peek(a as u16),
        }
    }

    pub fn write(&mut self, a: u32, v: u8, now: u64) {
        self.vdp.sync(now);
        match a {
            REFRESH => self.refresh = v & 0x80 | v.wrapping_sub(Self::counted(now)) & 0x7f,
            PORTS.. => self.output(a as u8, v, now),
            _ => {
                let a = a as u16;
                if a >= 0xc000 {
                    self.wram[a as usize & 0x1fff] = v;
                }
                self.cart.write(a, v);
            }
        }
    }
}
