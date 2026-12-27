//! Everything on the other side of the CPU's pins: the memory map, timer,
//! joypad, serial port, DMA and the registers of the Game Boy Color.
//!
//! Times are in ticks of the 4 MHz clock since power-on. A machine cycle of the
//! CPU is four of them, or two at double speed.

use crate::apu::Apu;
use crate::cart::Cart;
use crate::ppu::Ppu;
use lift_runtime::{Button, Input};

const TIMER: u8 = 4;
const SERIAL: u8 = 8;
const JOYPAD: u8 = 16;

/// Bits of the divider that `TIMA` counts overflows of, as periods.
const PERIODS: [u64; 4] = [1024, 16, 64, 256];

pub struct Bus {
    pub cart: Cart,
    pub ppu: Ppu,
    pub apu: Apu,
    wram: [u8; 0x8000],
    hram: [u8; 0x7f],
    pub colour: bool,
    /// Interrupts requested and enabled.
    requested: u8,
    pub enabled: u8,
    /// The counter `DIV` shows the top of, as of `timed`.
    divider: u64,
    timed: u64,
    tima: u8,
    tma: u8,
    tac: u8,
    joyp: u8,
    /// Buttons held: directions in the low four bits, then A, B, Select, Start.
    buttons: u8,
    sb: u8,
    sc: u8,
    /// When the byte being sent has gone.
    sent: u64,
    dma: u8,
    pub double: bool,
    /// A speed switch is wanted.
    key1: u8,
    vram_bank: u8,
    wram_bank: u8,
    /// Source and destination of the colour console's DMA, blocks left, and
    /// whether one is copied after each line.
    hdma_from: u16,
    hdma_to: u16,
    hdma_left: u8,
    hdma_lines: bool,
    /// Ticks the CPU has been stopped for.
    pub stall: u32,
}

impl Bus {
    /// `colour` says whether the console and the program use colour.
    pub fn new(cart: Cart, colour: bool) -> Bus {
        Bus {
            cart,
            ppu: Ppu::new(colour),
            apu: Apu::new(),
            wram: [0; 0x8000],
            hram: [0; 0x7f],
            colour,
            requested: 1,
            enabled: 0,
            // Where the firmware leaves it.
            divider: 0xabcc,
            timed: 0,
            tima: 0,
            tma: 0,
            tac: 0,
            joyp: 0x30,
            buttons: 0,
            sb: 0,
            sc: 0,
            sent: u64::MAX,
            dma: 0xff,
            double: false,
            key1: 0,
            vram_bank: 0,
            wram_bank: 1,
            hdma_from: 0,
            hdma_to: 0,
            hdma_left: 0,
            hdma_lines: false,
            stall: 0,
        }
    }

    /// Ticks per machine cycle.
    pub fn scale(&self) -> u32 {
        if self.double {
            2
        } else {
            4
        }
    }

    /// Interrupts that are both requested and enabled.
    pub fn pending(&self) -> u8 {
        self.requested & self.enabled & 0x1f
    }

    pub fn acknowledge(&mut self, bit: u8) {
        self.requested &= !bit;
    }

    /// The timer runs on the clock of the CPU.
    fn sync_timer(&mut self, now: u64) {
        let ticks = now.saturating_sub(self.timed) << self.double as u32;
        self.timed = self.timed.max(now);
        let before = self.divider;
        self.divider += ticks;
        if self.tac & 4 != 0 {
            let period = PERIODS[(self.tac & 3) as usize];
            let mut counts = self.divider / period - before / period;
            while counts > 0 {
                let room = 0x100 - self.tima as u64;
                if counts < room {
                    self.tima += counts as u8;
                    break;
                }
                counts -= room;
                self.tima = self.tma;
                self.requested |= TIMER;
            }
        }
    }

    fn timer_event(&self) -> u64 {
        if self.tac & 4 == 0 {
            return u64::MAX;
        }
        let period = PERIODS[(self.tac & 3) as usize];
        let at = (self.divider / period + 0x100 - self.tima as u64) * period;
        self.timed + ((at - self.divider) >> self.double as u32)
    }

    /// Let the hardware catch up.
    pub fn sync(&mut self, now: u64) {
        self.sync_timer(now);
        self.ppu.sync(now);
        self.collect();
        for _ in 0..std::mem::take(&mut self.ppu.hblanks) {
            if self.hdma_lines {
                self.copy_block();
                self.hdma_lines = self.hdma_left > 0;
            }
        }
        if self.sent <= now {
            // Nobody is connected, so ones come in.
            (self.sb, self.sc, self.sent) = (0xff, self.sc & 0x7f, u64::MAX);
            self.requested |= SERIAL;
        }
        self.apu.sync(now);
    }

    fn collect(&mut self) {
        self.requested |= std::mem::take(&mut self.ppu.interrupts);
    }

    /// When [`Bus::sync`] must be called at the latest.
    pub fn next_event(&self) -> u64 {
        self.ppu.next_event().min(self.timer_event()).min(self.sent)
    }

    pub fn set_input(&mut self, input: Input) {
        use Button::*;
        let order = [Right, Left, Up, Down, A, B, Select, Start];
        let before = self.lines();
        self.buttons = order.iter().enumerate().fold(0, |v, (n, b)| v | (input.held(*b) as u8) << n);
        self.cart.tilt(self.buttons & 15);
        self.joypad_edge(before);
    }

    /// The input lines of the joypad port, low when pressed.
    fn lines(&self) -> u8 {
        let mut pressed = 0;
        if self.joyp & 0x10 == 0 {
            pressed |= self.buttons & 15;
        }
        if self.joyp & 0x20 == 0 {
            pressed |= self.buttons >> 4;
        }
        !pressed & 15
    }

    fn joypad_edge(&mut self, before: u8) {
        if before & !self.lines() != 0 {
            self.requested |= JOYPAD;
        }
    }

    fn copy_block(&mut self) {
        for _ in 0..16 {
            let v = self.memory(self.hdma_from);
            self.ppu.vram[self.vram_bank as usize * 0x2000 + (self.hdma_to as usize & 0x1fff)] = v;
            self.hdma_from = self.hdma_from.wrapping_add(1);
            self.hdma_to = self.hdma_to.wrapping_add(1);
        }
        self.hdma_left -= 1;
        self.stall += 32;
    }

    fn work_ram(&self, a: u16) -> usize {
        let bank = if a & 0x1000 == 0 { 0 } else { self.wram_bank.max(1) as usize };
        bank * 0x1000 + (a as usize & 0xfff)
    }

    /// Memory without side effects, which code can be run from.
    fn memory(&self, a: u16) -> u8 {
        match a {
            0..=0x7fff => self.cart.rom(a),
            0x8000..=0x9fff => self.ppu.vram[self.vram_bank as usize * 0x2000 + (a as usize & 0x1fff)],
            0xa000..=0xbfff => self.cart.read_ram(a),
            0xc000..=0xfdff => self.wram[self.work_ram(a)],
            0xfe00..=0xfe9f => self.ppu.oam[a as usize & 0xff],
            0xff80..=0xfffe => self.hram[a as usize - 0xff80],
            _ => 0xff,
        }
    }

    pub fn peek(&self, a: u16) -> Option<u8> {
        matches!(a, 0..=0xfdff | 0xff80..=0xfffe).then(|| self.memory(a))
    }

    /// The image address of what is mapped at a CPU address.
    pub fn resolve(&self, a: u16) -> u32 {
        match a {
            0..=0x7fff => (self.cart.bank(a) as u32) << 16 | a as u32,
            _ => lift_gb::canonical(a as u64) as u32,
        }
    }

    pub fn read(&mut self, a: u16, now: u64) -> u8 {
        match a {
            0xfea0..=0xfeff => 0,
            0xff00..=0xff7f => self.read_register(a, now),
            0xffff => self.enabled,
            _ => self.memory(a),
        }
    }

    fn read_register(&mut self, a: u16, now: u64) -> u8 {
        self.sync(now);
        let colour = self.colour;
        match a {
            0xff00 => 0xc0 | self.joyp | self.lines(),
            0xff01 => self.sb,
            0xff02 => self.sc | if colour { 0x7c } else { 0x7e },
            0xff04 => (self.divider >> 8) as u8,
            0xff05 => self.tima,
            0xff06 => self.tma,
            0xff07 => self.tac | 0xf8,
            0xff0f => self.requested | 0xe0,
            0xff10..=0xff3f => self.apu.read(a),
            0xff40 => self.ppu.lcdc,
            0xff41 => self.ppu.status(),
            0xff42 => self.ppu.scy,
            0xff43 => self.ppu.scx,
            0xff44 => self.ppu.ly,
            0xff45 => self.ppu.lyc,
            0xff46 => self.dma,
            0xff47 => self.ppu.bgp,
            0xff48 | 0xff49 => self.ppu.obp[a as usize - 0xff48],
            0xff4a => self.ppu.wy,
            0xff4b => self.ppu.wx,
            0xff4d if colour => (self.double as u8) << 7 | 0x7e | self.key1,
            0xff4f if colour => 0xfe | self.vram_bank,
            0xff55 if colour => {
                let left = self.hdma_left.wrapping_sub(1) & 0x7f;
                left | if self.hdma_lines { 0 } else { 0x80 }
            }
            0xff68 if colour => self.ppu.palette_index(0),
            0xff69 if colour => self.ppu.palette(0),
            0xff6a if colour => self.ppu.palette_index(1),
            0xff6b if colour => self.ppu.palette(1),
            0xff70 if colour => 0xf8 | self.wram_bank,
            _ => 0xff,
        }
    }

    pub fn write(&mut self, a: u16, v: u8, now: u64) {
        match a {
            0..=0x7fff => {
                // The mapping changes; nothing else depends on it.
                self.cart.control(a, v, now);
            }
            0x8000..=0x9fff => {
                self.ppu.sync(now);
                self.collect();
                self.ppu.vram[self.vram_bank as usize * 0x2000 + (a as usize & 0x1fff)] = v;
            }
            0xa000..=0xbfff => self.cart.write_ram(a, v, now),
            0xc000..=0xfdff => self.wram[self.work_ram(a)] = v,
            0xfe00..=0xfe9f => {
                self.ppu.sync(now);
                self.collect();
                self.ppu.oam[a as usize & 0xff] = v;
            }
            0xff00..=0xff7f => self.write_register(a, v, now),
            0xff80..=0xfffe => self.hram[a as usize - 0xff80] = v,
            0xffff => self.enabled = v,
            _ => {}
        }
    }

    fn write_register(&mut self, a: u16, v: u8, now: u64) {
        self.sync(now);
        let colour = self.colour;
        match a {
            0xff00 => {
                let before = self.lines();
                self.joyp = v & 0x30;
                self.joypad_edge(before);
            }
            0xff01 => self.sb = v,
            0xff02 => {
                self.sc = v & 0x83;
                // Eight bits at 8 kHz of the CPU's clock, if it sends.
                self.sent = if v & 0x81 == 0x81 {
                    let bit = if colour && v & 2 != 0 { 16 } else { 512 };
                    now + ((8 * bit) >> self.double as u32)
                } else {
                    u64::MAX
                };
            }
            0xff04 => self.divider = 0,
            0xff05 => self.tima = v,
            0xff06 => self.tma = v,
            0xff07 => self.tac = v & 7,
            0xff0f => self.requested = v & 0x1f,
            0xff10..=0xff3f => self.apu.write(a, v, now),
            0xff40 => self.ppu.set_control(v, now),
            0xff41 => self.ppu.set_status(v),
            0xff42 => self.ppu.scy = v,
            0xff43 => self.ppu.scx = v,
            0xff45 => self.ppu.set_lyc(v),
            0xff46 => {
                self.dma = v;
                // Programs wait in high RAM until it is done, so it may as
                // well happen at once.
                let from = (v.min(0xdf) as u16) << 8;
                for n in 0..0xa0 {
                    self.ppu.oam[n as usize] = self.memory(from + n);
                }
            }
            0xff47 => self.ppu.bgp = v,
            0xff48 | 0xff49 => self.ppu.obp[a as usize - 0xff48] = v,
            0xff4a => self.ppu.wy = v,
            0xff4b => self.ppu.wx = v,
            0xff4d if colour => self.key1 = v & 1,
            0xff4f if colour => self.vram_bank = v & 1,
            0xff51 if colour => self.hdma_from = self.hdma_from & 0x00ff | (v as u16) << 8,
            0xff52 if colour => self.hdma_from = self.hdma_from & 0xff00 | (v & 0xf0) as u16,
            0xff53 if colour => self.hdma_to = self.hdma_to & 0x00ff | (v as u16) << 8,
            0xff54 if colour => self.hdma_to = self.hdma_to & 0xff00 | (v & 0xf0) as u16,
            0xff55 if colour => {
                if self.hdma_lines && v & 0x80 == 0 {
                    // Stops a transfer that is under way.
                    self.hdma_lines = false;
                } else {
                    self.hdma_left = (v & 0x7f) + 1;
                    self.hdma_lines = v & 0x80 != 0;
                    if !self.hdma_lines {
                        while self.hdma_left > 0 {
                            self.copy_block();
                        }
                    } else if self.ppu.resting() {
                        self.copy_block();
                        self.hdma_lines = self.hdma_left > 0;
                    }
                }
            }
            0xff68 if colour => self.ppu.set_palette_index(0, v),
            0xff69 if colour => self.ppu.set_palette(0, v),
            0xff6a if colour => self.ppu.set_palette_index(1, v),
            0xff6b if colour => self.ppu.set_palette(1, v),
            0xff6c if colour => self.ppu.by_position = v & 1 != 0,
            0xff70 if colour => self.wram_bank = v & 7,
            _ => {}
        }
        self.collect();
    }

    /// `STOP`: change the speed if that was asked for. `false` if not.
    pub fn switch_speed(&mut self, now: u64) -> bool {
        if self.key1 == 0 {
            return false;
        }
        self.sync(now);
        self.double = !self.double;
        self.key1 = 0;
        self.divider = 0;
        true
    }
}
