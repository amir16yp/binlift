//! Everything on the other side of the CPU's pins: the memory map, the
//! registers, DMA, and the beam that the rest is timed by.

use crate::apu::Apu;
use crate::ppu::{Ppu, HEIGHT, OVERSCAN, WIDTH};
use lift_runtime::Inputs;
use lift_snes::Mapping;

/// Master clocks in a line, and when its horizontal blank begins.
const LINE: u64 = 1364;
const HBLANK: u64 = 1096;

#[derive(Clone, Copy, Default)]
struct Channel {
    /// Registers `$43x0` to `$43xA`.
    control: u8,
    target: u8,
    source: u16,
    bank: u8,
    /// Bytes left, or the address of HDMA data in indirect mode.
    count: u16,
    indirect_bank: u8,
    table: u16,
    lines: u8,
    transfer: bool,
    done: bool,
}

/// The registers on the B bus that each unit of a transfer goes to.
fn pattern(control: u8) -> &'static [u8] {
    match control & 7 {
        0 => &[0],
        1 => &[0, 1],
        2 | 6 => &[0, 0],
        3 | 7 => &[0, 0, 1, 1],
        4 => &[0, 1, 2, 3],
        _ => &[0, 1, 0, 1],
    }
}

pub struct Bus {
    rom: Vec<u8>,
    mapping: Mapping,
    wram: Box<[u8; 0x2_0000]>,
    pub sram: Vec<u8>,
    pub sram_written: bool,
    pub ppu: Ppu,
    pub apu: Apu,
    pal: bool,

    channels: [Channel; 8],
    hdma: u8,
    wram_address: u32,
    /// The last value on the data bus, which unmapped reads see.
    open: u8,

    nmitimen: u8,
    htime: u16,
    vtime: u16,
    multiplicand: u8,
    dividend: u16,
    quotient: u16,
    product: u16,
    pads: [u16; 2],
    /// What the last automatic read of the controllers found.
    auto: [u16; 2],
    auto_until: u64,
    shift: [u32; 2],
    strobe: bool,
    wrio: u8,

    line: usize,
    line_start: u64,
    in_hblank: bool,
    irq_at: u64,
    vblank: bool,
    nmi_flag: bool,
    pub nmi: bool,
    pub irq: bool,
    /// Clocks the CPU has been stopped for.
    stall: u64,

    picture: Box<[u32; WIDTH * OVERSCAN]>,
    pub frame_ready: bool,
}

impl Bus {
    pub fn new(rom: Vec<u8>, mapping: Mapping, ram: usize, pal: bool) -> Bus {
        let master = if pal { 21_281_370 } else { 21_477_272 };
        Bus {
            rom,
            mapping,
            wram: Box::new([0x55; 0x2_0000]),
            sram: vec![0xff; ram],
            sram_written: false,
            ppu: Ppu::new(pal),
            apu: Apu::new(master),
            pal,
            channels: [Channel { control: 0xff, target: 0xff, source: 0xffff, bank: 0xff, ..Channel::default() }; 8],
            hdma: 0,
            wram_address: 0,
            open: 0,
            nmitimen: 0,
            htime: 0x1ff,
            vtime: 0x1ff,
            multiplicand: 0xff,
            dividend: 0xffff,
            quotient: 0,
            product: 0,
            pads: [0; 2],
            auto: [0; 2],
            auto_until: 0,
            shift: [0; 2],
            strobe: false,
            wrio: 0xff,
            line: 0,
            line_start: 0,
            in_hblank: false,
            irq_at: u64::MAX,
            vblank: false,
            nmi_flag: false,
            nmi: false,
            irq: false,
            stall: 0,
            picture: Box::new([0; WIDTH * OVERSCAN]),
            frame_ready: false,
        }
    }

    pub fn frames_per_second(pal: bool) -> f64 {
        if pal {
            50.007
        } else {
            60.099
        }
    }

    /// The picture, without the extra lines of overscan.
    pub fn picture(&self) -> &[u32] {
        let skip = if self.ppu.height() == OVERSCAN { (OVERSCAN - HEIGHT) / 2 } else { 0 };
        &self.picture[skip * WIDTH..][..WIDTH * HEIGHT]
    }

    pub fn set_input(&mut self, inputs: &Inputs) {
        use lift_runtime::Button::*;
        const ORDER: [lift_runtime::Button; 12] = [B, Y, Select, Start, Up, Down, Left, Right, A, X, L, R];
        for (pad, input) in self.pads.iter_mut().zip(inputs) {
            *pad = ORDER.iter().enumerate().fold(0, |v, (n, &b)| v | (input.held(b) as u16) << (15 - n));
        }
    }

    pub fn take_stall(&mut self) -> u64 {
        std::mem::take(&mut self.stall)
    }

    // Memory.

    fn sram_at(&self, bank: u32, low: u32) -> Option<usize> {
        if self.sram.is_empty() {
            return None;
        }
        let at = match self.mapping {
            Mapping::LoRom => {
                let used = low < 0x8000 && matches!(bank, 0x70..=0x7d | 0xf0..=0xff);
                used.then_some((bank as usize & 15) << 15 | low as usize)
            }
            _ => {
                let used = (0x6000..0x8000).contains(&low) && matches!(bank & 0x7f, 0x20..=0x3f);
                used.then_some((bank as usize & 31) << 13 | (low as usize & 0x1fff))
            }
        };
        at.map(|a| a % self.sram.len())
    }

    /// Where work memory is at an address, if it is there.
    fn wram_at(a: u32) -> Option<usize> {
        let (bank, low) = (a >> 16 & 0xff, a & 0xffff);
        if bank & 0xfe == 0x7e {
            Some((a & 0x1_ffff) as usize)
        } else {
            (bank & 0x40 == 0 && low < 0x2000).then_some(low as usize)
        }
    }

    /// Memory that can hold code, without side effects.
    pub fn peek(&self, a: u32) -> Option<u8> {
        if let Some(at) = Self::wram_at(a) {
            return Some(self.wram[at]);
        }
        if let Some(at) = self.sram_at(a >> 16 & 0xff, a & 0xffff) {
            return Some(self.sram[at]);
        }
        self.mapping.rom_offset(a, self.rom.len()).map(|o| self.rom[o])
    }

    pub fn read(&mut self, a: u32, now: u64) -> u8 {
        let (bank, low) = (a >> 16 & 0xff, a & 0xffff);
        let v = if bank & 0x40 == 0 && (0x2000..0x6000).contains(&low) {
            self.read_register(low, now)
        } else {
            self.peek(a).unwrap_or(self.open)
        };
        self.open = v;
        v
    }

    pub fn write(&mut self, a: u32, v: u8, now: u64) {
        let (bank, low) = (a >> 16 & 0xff, a & 0xffff);
        self.open = v;
        if let Some(at) = Self::wram_at(a) {
            self.wram[at] = v;
        } else if bank & 0x40 == 0 && (0x2000..0x6000).contains(&low) {
            self.write_register(low, v, now);
        } else if let Some(at) = self.sram_at(bank, low) {
            self.sram[at] = v;
            self.sram_written = true;
        }
    }

    fn read_register(&mut self, a: u32, now: u64) -> u8 {
        let open = self.open;
        match a {
            0x2137 => {
                if self.wrio & 0x80 != 0 {
                    self.latch(now);
                }
                open
            }
            0x2100..=0x213f => self.ppu.read(a as u8, open),
            0x2140..=0x217f => self.apu.read_port((a & 3) as usize, now),
            0x2180 => {
                let v = self.wram[self.wram_address as usize];
                self.wram_address = (self.wram_address + 1) & 0x1_ffff;
                v
            }
            0x4016 | 0x4017 => {
                let n = (a & 1) as usize;
                if self.strobe {
                    self.shift[n] = (self.pads[n] as u32) << 16 | 0xffff;
                }
                let bit = (self.shift[n] >> 31) as u8;
                if !self.strobe {
                    self.shift[n] = self.shift[n] << 1 | 1;
                }
                open & 0xfc | bit | if n == 1 { 0x1c } else { 0 }
            }
            0x4210 => {
                let flag = std::mem::take(&mut self.nmi_flag);
                (flag as u8) << 7 | open & 0x70 | 2
            }
            0x4211 => (std::mem::take(&mut self.irq) as u8) << 7 | open & 0x7f,
            0x4212 => {
                let h = now.saturating_sub(self.line_start);
                (self.vblank as u8) << 7
                    | ((!(4..HBLANK).contains(&h)) as u8) << 6
                    | open & 0x3e
                    | (now < self.auto_until) as u8
            }
            0x4213 => self.wrio,
            0x4214 => self.quotient as u8,
            0x4215 => (self.quotient >> 8) as u8,
            0x4216 => self.product as u8,
            0x4217 => (self.product >> 8) as u8,
            0x4218..=0x421f => {
                let n = (a - 0x4218) as usize;
                // Only two controllers are there.
                let pad = self.auto.get(n / 2).copied().unwrap_or(0);
                (pad >> (8 * (n & 1))) as u8
            }
            0x4300..=0x437f => {
                let c = &self.channels[(a >> 4 & 7) as usize];
                match a & 15 {
                    0 => c.control,
                    1 => c.target,
                    2 => c.source as u8,
                    3 => (c.source >> 8) as u8,
                    4 => c.bank,
                    5 => c.count as u8,
                    6 => (c.count >> 8) as u8,
                    7 => c.indirect_bank,
                    8 => c.table as u8,
                    9 => (c.table >> 8) as u8,
                    10 => c.lines,
                    _ => open,
                }
            }
            _ => open,
        }
    }

    fn latch(&mut self, now: u64) {
        let dot = (now.saturating_sub(self.line_start) / 4) as u16;
        self.ppu.latch(dot, self.line as u16);
    }

    fn write_register(&mut self, a: u32, v: u8, now: u64) {
        let set_low = |w: &mut u16| *w = *w & 0xff00 | v as u16;
        match a {
            0x2100..=0x213f => self.ppu.write(a as u8, v),
            0x2140..=0x217f => self.apu.write_port((a & 3) as usize, v, now),
            0x2180 => {
                self.wram[self.wram_address as usize] = v;
                self.wram_address = (self.wram_address + 1) & 0x1_ffff;
            }
            0x2181..=0x2183 => {
                let shift = 8 * (a - 0x2181);
                self.wram_address = (self.wram_address & !(0xff << shift) | (v as u32) << shift) & 0x1_ffff;
            }
            0x4016 => {
                self.strobe = v & 1 != 0;
                if self.strobe {
                    self.shift = self.pads.map(|p| (p as u32) << 16 | 0xffff);
                }
            }
            0x4200 => {
                // Enabling the interrupt during the blank raises it at once.
                if v & 0x80 != 0 && self.nmitimen & 0x80 == 0 && self.nmi_flag {
                    self.nmi = true;
                }
                self.nmitimen = v;
                if v & 0x30 == 0 {
                    self.irq = false;
                }
                self.plan_irq(now);
            }
            0x4201 => {
                if self.wrio & 0x80 != 0 && v & 0x80 == 0 {
                    self.latch(now);
                }
                self.wrio = v;
            }
            0x4202 => self.multiplicand = v,
            0x4203 => {
                self.product = self.multiplicand as u16 * v as u16;
                self.quotient = v as u16;
            }
            0x4204 => set_low(&mut self.dividend),
            0x4205 => self.dividend = self.dividend & 0xff | (v as u16) << 8,
            0x4206 => {
                (self.quotient, self.product) = match v {
                    0 => (0xffff, self.dividend),
                    _ => (self.dividend / v as u16, self.dividend % v as u16),
                };
            }
            0x4207 => self.htime = self.htime & 0x100 | v as u16,
            0x4208 => self.htime = self.htime & 0xff | (v as u16 & 1) << 8,
            0x4209 => self.vtime = self.vtime & 0x100 | v as u16,
            0x420a => self.vtime = self.vtime & 0xff | (v as u16 & 1) << 8,
            0x420b => self.dma(v, now),
            0x420c => self.hdma = v,
            0x4300..=0x437f => {
                let c = &mut self.channels[(a >> 4 & 7) as usize];
                match a & 15 {
                    0 => c.control = v,
                    1 => c.target = v,
                    2 => set_low(&mut c.source),
                    3 => c.source = c.source & 0xff | (v as u16) << 8,
                    4 => c.bank = v,
                    5 => set_low(&mut c.count),
                    6 => c.count = c.count & 0xff | (v as u16) << 8,
                    7 => c.indirect_bank = v,
                    8 => set_low(&mut c.table),
                    9 => c.table = c.table & 0xff | (v as u16) << 8,
                    10 => c.lines = v,
                    _ => {}
                }
            }
            _ => {}
        }
    }

    // DMA.

    /// One byte between the buses.
    fn transfer(&mut self, control: u8, a: u32, b: u8, now: u64) {
        let b = 0x2100 | b as u32;
        // Work memory cannot be copied to itself through its port.
        let loops = b == 0x2180 && Self::wram_at(a).is_some();
        if control & 0x80 == 0 {
            let v = self.read(a, now);
            if !loops {
                self.write_register(b, v, now);
            }
        } else {
            let v = if loops { self.open } else { self.read_register(b, now) };
            self.write(a, v, now);
        }
    }

    fn dma(&mut self, channels: u8, now: u64) {
        for n in 0..8 {
            if channels >> n & 1 == 0 {
                continue;
            }
            let c = self.channels[n];
            let count = if c.count == 0 { 0x1_0000 } else { c.count as u32 };
            let pattern = pattern(c.control);
            let mut source = c.source;
            for i in 0..count {
                let a = (c.bank as u32) << 16 | source as u32;
                let b = c.target.wrapping_add(pattern[i as usize % pattern.len()]);
                self.transfer(c.control, a, b, now);
                if c.control & 0x08 == 0 {
                    source = source.wrapping_add(if c.control & 0x10 != 0 { 0xffff } else { 1 });
                }
            }
            self.channels[n].source = source;
            self.channels[n].count = 0;
            self.stall += 8 * count as u64 + 16;
        }
    }

    fn table_byte(&mut self, n: usize) -> u8 {
        let c = self.channels[n];
        self.channels[n].table = c.table.wrapping_add(1);
        self.peek((c.bank as u32) << 16 | c.table as u32).unwrap_or(0)
    }

    /// The next entry of an HDMA table.
    fn next_entry(&mut self, n: usize) {
        let lines = self.table_byte(n);
        self.channels[n].lines = lines;
        if self.channels[n].control & 0x40 != 0 {
            let lo = self.table_byte(n);
            let hi = self.table_byte(n);
            self.channels[n].count = u16::from_le_bytes([lo, hi]);
        }
        self.channels[n].done = lines == 0;
        self.channels[n].transfer = lines != 0;
    }

    fn hdma_start(&mut self) {
        for n in 0..8 {
            if self.hdma >> n & 1 != 0 {
                self.channels[n].table = self.channels[n].source;
                self.next_entry(n);
            }
        }
    }

    fn hdma_line(&mut self, now: u64) {
        for n in 0..8 {
            if self.hdma >> n & 1 == 0 || self.channels[n].done {
                continue;
            }
            if self.channels[n].transfer {
                for &offset in pattern(self.channels[n].control) {
                    let c = self.channels[n];
                    let a = if c.control & 0x40 != 0 {
                        self.channels[n].count = c.count.wrapping_add(1);
                        (c.indirect_bank as u32) << 16 | c.count as u32
                    } else {
                        self.channels[n].table = c.table.wrapping_add(1);
                        (c.bank as u32) << 16 | c.table as u32
                    };
                    self.transfer(c.control, a, c.target.wrapping_add(offset), now);
                }
            }
            let c = &mut self.channels[n];
            c.lines = c.lines.wrapping_sub(1);
            c.transfer = c.lines & 0x80 != 0;
            if c.lines & 0x7f == 0 {
                self.next_entry(n);
            }
        }
    }

    // Time.

    /// When the line or pixel interrupt of this line is due.
    fn plan_irq(&mut self, now: u64) {
        let (h, v) = (self.nmitimen & 0x10 != 0, self.nmitimen & 0x20 != 0);
        let on_line = (h || v) && (!v || self.line == self.vtime as usize);
        let at = self.line_start + if h { self.htime as u64 * 4 + 14 } else { 10 };
        let fits = !h || self.htime < 340;
        self.irq_at = if on_line && fits && at > now { at } else { u64::MAX };
    }

    pub fn next_event(&self) -> u64 {
        let beam = self.line_start + if self.in_hblank { LINE } else { HBLANK };
        beam.min(self.irq_at)
    }

    pub fn sync(&mut self, now: u64) {
        while self.next_event() <= now {
            let at = self.next_event();
            if self.irq_at == at {
                self.irq = true;
                self.irq_at = u64::MAX;
            } else if !self.in_hblank {
                self.in_hblank = true;
                let height = self.ppu.height();
                if (1..=height).contains(&self.line) {
                    self.ppu.render(self.line, &mut self.picture[(self.line - 1) * WIDTH..][..WIDTH]);
                }
                if self.line <= height {
                    self.hdma_line(at);
                }
            } else {
                self.in_hblank = false;
                self.line_start += LINE;
                self.line = (self.line + 1) % if self.pal { 312 } else { 262 };
                self.new_line();
                self.plan_irq(self.line_start);
            }
        }
    }

    fn new_line(&mut self) {
        if self.line == 0 {
            self.vblank = false;
            self.nmi_flag = false;
            self.hdma_start();
        } else if self.line == self.ppu.height() + 1 {
            self.vblank = true;
            self.nmi_flag = true;
            self.nmi |= self.nmitimen & 0x80 != 0;
            self.ppu.vblank();
            self.frame_ready = true;
            if self.nmitimen & 1 != 0 {
                self.auto = self.pads;
                self.shift = self.pads.map(|_| 0xffff_ffff);
                self.auto_until = self.line_start + 4224;
            }
        }
    }
}
