//! The address spaces of both CPUs, controllers and save memory.

use crate::eeprom::Eeprom;
use crate::svp::{Rom, Svp};
use crate::vdp::{Dma, Vdp, LINE};
use crate::ym2612::Ym2612;
use crate::z80::SoundCpu;
use lift_megadrive::{SaveMemory, MAX_ROM, PAGE};
use lift_runtime::chip::Native;
use lift_runtime::sound::Sample;
use lift_runtime::{Button, Input, Inputs};
// The tone generator is the Master System's, here built into the video chip.
use sms_runtime::Psg;
use std::collections::VecDeque;

/// What the Z80 can reach: its RAM, the sound chips and a window into the
/// cartridge.
pub struct Sound {
    pub ram: Box<[u8; 0x2000]>,
    pub ym: Ym2612,
    pub psg: Psg,
    /// Which 32 KB of the 68000's space show at `$8000`.
    bank: u32,
    /// The video chip requests an interrupt.
    pub interrupt: bool,
}

impl Sound {
    pub fn read(&mut self, a: u16, rom: &[u8], now: u64) -> u8 {
        match a {
            0x0000..=0x3fff => self.ram[a as usize & 0x1fff],
            0x4000..=0x5fff => self.ym.status(now),
            // Only the cartridge can be read through the window.
            0x8000.. => rom.get((self.bank << 15 | (a & 0x7fff) as u32) as usize).copied().unwrap_or(0xff),
            _ => 0xff,
        }
    }

    pub fn write(&mut self, a: u16, v: u8, now: u64) {
        match a {
            0x0000..=0x3fff => self.ram[a as usize & 0x1fff] = v,
            0x4000..=0x5fff => self.ym.write(a as u8 & 3, v, now),
            // The bank number is shifted in, nine bits of it.
            0x6000..=0x60ff => self.bank = (self.bank >> 1 | (v as u32 & 1) << 8) & 0x1ff,
            0x7f11 | 0x7f13 | 0x7f15 | 0x7f17 => self.psg.write(v, now / 15),
            _ => {}
        }
    }
}

/// A controller port.
#[derive(Clone, Copy, Default)]
struct Port {
    data: u8,
    direction: u8,
    input: Input,
    /// Falling edges of TH, which six-button pads count.
    edges: u8,
    changed: u64,
}

/// How long a six-button pad waits before it starts over.
const PAD_TIMEOUT: u64 = 80_000;

impl Port {
    fn th(&self) -> bool {
        // An input line floats high.
        self.direction & 0x40 == 0 || self.data & 0x40 != 0
    }

    fn write(&mut self, data: bool, v: u8, now: u64) {
        let before = self.th();
        if data {
            self.data = v;
        } else {
            self.direction = v;
        }
        if before != self.th() {
            if now.wrapping_sub(self.changed) > PAD_TIMEOUT {
                self.edges = 0;
            }
            self.changed = now;
            if before {
                self.edges = (self.edges + 1) % 8;
            }
        }
    }

    fn read(&self, six: bool, now: u64) -> u8 {
        use Button::*;
        let held = |b: Button, bit: u8| (self.input.held(b) as u8) << bit;
        let directions = held(Up, 0) | held(Down, 1) | held(Left, 2) | held(Right, 3);
        // The names of the console's buttons: A is where Y is on the gamepad.
        let (a, b, c) = (Y, B, A);
        let edges = if six && now.wrapping_sub(self.changed) <= PAD_TIMEOUT { self.edges } else { 1 };
        let pressed = if self.th() {
            let low = if edges == 3 {
                // Z, Y, X and Mode.
                held(R, 0) | held(X, 1) | held(L, 2) | held(Select, 3)
            } else {
                directions
            };
            low | held(b, 4) | held(c, 5)
        } else {
            let low = match edges {
                3 => 0x0f,
                4 => 0,
                _ => directions & 3 | 0x0c,
            };
            low | held(a, 4) | held(Start, 5)
        };
        // Buttons pull their lines low; the lines the console drives read back.
        let lines = !pressed & 0x3f | (self.th() as u8) << 6;
        lines & !self.direction | self.data & self.direction
    }
}

pub struct SaveRam {
    at: SaveMemory,
    pub bytes: Vec<u8>,
    /// Hidden behind the cartridge until a program switches it in.
    visible: bool,
    pub written: bool,
}

impl SaveRam {
    pub fn new(at: SaveMemory, rom: usize) -> SaveRam {
        let size = (at.end - at.start) as usize + 2;
        SaveRam { at, bytes: vec![0xff; size], visible: rom <= at.start as usize, written: false }
    }

    fn index(&self, a: u32) -> Option<usize> {
        let first = self.at.start & !1;
        (self.visible && a >= first && a <= self.at.end | 1).then(|| (a - first) as usize)
    }
}

/// The SVP, its recompiled code and its time.
pub struct Processor {
    pub chip: Svp,
    env: Rom,
    pub native: Native,
    /// The master clock up to which it has run.
    at: u64,
}

/// How many instructions the SVP runs in a line.
const SVP_LINE: u64 = 850;

pub struct Bus {
    pub rom: Vec<u8>,
    /// All of a ROM that is too large to be seen at once; `rom` is what
    /// shows of it, and `banks` which 512 KB are in each place.
    whole: Vec<u8>,
    banks: [usize; 8],
    pub svp: Option<Box<Processor>>,
    ram: Box<[u8; 0x1_0000]>,
    pub vdp: Vdp,
    pub sound: Sound,
    z80: SoundCpu,
    /// The 68000 has taken the Z80's bus.
    taken: bool,
    /// The Z80 is held in reset.
    held: bool,
    pub save: Option<SaveRam>,
    pub eeprom: Option<Eeprom>,
    ports: [Port; 3],
    pub six_buttons: bool,
    /// What the version register says about the machine.
    version: u8,
    pub pal: bool,
    /// Clocks the CPU is stopped for.
    stall: u64,
    mixed: [VecDeque<Sample>; 2],
}

fn boxed<const N: usize>() -> Box<[u8; N]> {
    vec![0; N].into_boxed_slice().try_into().expect("size")
}

impl Bus {
    pub fn new(mut rom: Vec<u8>, clock: u64, pal: bool, overseas: bool) -> Bus {
        let whole = if rom.len() > MAX_ROM { rom.clone() } else { vec![] };
        rom.truncate(MAX_ROM);
        Bus {
            rom,
            whole,
            banks: std::array::from_fn(|n| n),
            svp: None,
            ram: boxed(),
            vdp: Vdp::new(pal),
            sound: Sound {
                ram: boxed(),
                ym: Ym2612::new(clock),
                psg: Psg::new(clock / 15),
                bank: 0,
                interrupt: false,
            },
            z80: SoundCpu::new(),
            taken: false,
            held: true,
            save: None,
            eeprom: None,
            ports: [Port::default(); 3],
            six_buttons: false,
            version: (overseas as u8) << 7 | (pal as u8) << 6 | 0x20,
            pal,
            stall: 0,
            mixed: Default::default(),
        }
    }

    /// Put a bank of a large ROM into one of the places after the first.
    fn map(&mut self, place: usize, bank: usize) {
        if self.whole.is_empty() || self.banks[place] == bank {
            return;
        }
        self.banks[place] = bank;
        let to = &mut self.rom[place * PAGE..][..PAGE];
        let from = self.whole.get(bank * PAGE..).unwrap_or(&[]);
        let n = from.len().min(PAGE);
        to[..n].copy_from_slice(&from[..n]);
        to[n..].fill(0xff);
    }

    /// Whether what is at an address is no longer what was there at first,
    /// so that code lifted from there does not apply.
    pub fn remapped(&self, a: u32) -> bool {
        !self.whole.is_empty() && self.banks.get(a as usize / PAGE).is_some_and(|&b| b != a as usize / PAGE)
    }

    /// The bank in the place that an address in ROM is in.
    pub fn bank_at(&self, a: u32) -> usize {
        self.banks[a as usize / PAGE % self.banks.len()]
    }

    pub fn add_svp(&mut self) {
        let env = Rom(self.rom.clone());
        self.svp = Some(Box::new(Processor { chip: Svp::default(), env, native: Native::new::<Svp>(), at: 0 }));
    }

    fn run_svp(&mut self, now: u64) {
        let Some(p) = &mut self.svp else { return };
        let count = now.saturating_sub(p.at) * SVP_LINE / LINE;
        if count == 0 {
            return;
        }
        p.at += count * LINE / SVP_LINE;
        p.native.run(&mut p.chip, &p.env, count);
    }

    pub fn set_input(&mut self, inputs: &Inputs) {
        for (port, input) in self.ports.iter_mut().zip(inputs) {
            port.input = *input;
        }
    }

    /// Bring the video chip and the Z80 up to `now`.
    pub fn sync(&mut self, now: u64) {
        // A line at a time, so that the interrupt arrives on time.
        while self.vdp.next_event() <= now {
            let event = self.vdp.next_event();
            self.run_z80(event);
            self.run_svp(event);
            let blanked = self.vdp.sync(event);
            // The request lasts for a line.
            if blanked {
                self.sound.interrupt = true;
            } else if !self.vdp.drawn {
                self.sound.interrupt = false;
            }
        }
        self.run_z80(now);
        self.run_svp(now);
    }

    fn run_z80(&mut self, now: u64) {
        self.z80.run(now, &mut self.sound, &self.rom, self.held || self.taken);
    }

    pub fn take_stall(&mut self) -> u64 {
        std::mem::take(&mut self.stall)
    }

    /// The sound since the last call.
    pub fn take_sound(&mut self, now: u64, out: &mut Vec<Sample>) {
        let mut chunk = vec![];
        self.sound.ym.take_sound(now, &mut chunk);
        self.mixed[0].extend(chunk.drain(..));
        self.sound.psg.take_sound(now / 15, &mut chunk);
        self.mixed[1].extend(chunk);
        let n = self.mixed[0].len().min(self.mixed[1].len());
        let [fm, psg] = &mut self.mixed;
        out.extend(fm.drain(..n).zip(psg.drain(..n)).map(|(f, p)| std::array::from_fn(|c| f[c].saturating_add(p[c] / 2))));
    }

    /// Memory without side effects, for fetching code and for transfers.
    pub fn peek16(&self, a: u32) -> Option<u16> {
        let a = a & 0xff_fffe;
        if a >= 0xe0_0000 {
            let at = a as usize & 0xffff;
            return Some(u16::from_be_bytes([self.ram[at], self.ram[at + 1]]));
        }
        if let Some(p) = &self.svp {
            match a {
                0x30_0000..=0x37_ffff => return Some(p.chip.dram[(a >> 1) as usize & 0xffff]),
                0x39_0000..=0x3a_ffff => return Some(p.chip.arranged(a)),
                _ => {}
            }
        }
        if let Some(line) = self.eeprom.as_ref().and_then(|e| e.read(a, self.rom.len())) {
            return Some(line);
        }
        if let Some(s) = &self.save {
            if let Some(n) = s.index(a) {
                return Some(u16::from_be_bytes([s.bytes[n], s.bytes[n + 1]]));
            }
        }
        let at = a as usize;
        match self.rom.get(at..at + 2) {
            Some(b) => Some(u16::from_be_bytes([b[0], b[1]])),
            None => (a < 0x40_0000).then_some(0xffff),
        }
    }

    pub fn read8(&mut self, a: u32, now: u64) -> u8 {
        let a = a & 0xff_ffff;
        match a {
            0xa0_0000..=0xa0_ffff => {
                self.run_z80(now);
                self.sound.read(a as u16 & 0x7fff, &self.rom, now)
            }
            0xa1_0000..=0xa1_001f => match a | 1 {
                0xa1_0001 => self.version,
                0xa1_0003 => self.ports[0].read(self.six_buttons, now),
                0xa1_0005 => self.ports[1].read(self.six_buttons, now),
                0xa1_0007 => self.ports[2].data,
                0xa1_0009 => self.ports[0].direction,
                0xa1_000b => self.ports[1].direction,
                0xa1_000d => self.ports[2].direction,
                _ => 0,
            },
            _ => {
                let word = self.read16(a & !1, now);
                if a & 1 == 0 {
                    (word >> 8) as u8
                } else {
                    word as u8
                }
            }
        }
    }

    pub fn read16(&mut self, a: u32, now: u64) -> u16 {
        let a = a & 0xff_fffe;
        match a {
            // The Z80's bus is eight bits wide.
            0xa0_0000..=0xa0_ffff => self.read8(a, now) as u16 * 0x101,
            0xa1_0000..=0xa1_001f => self.read8(a | 1, now) as u16 * 0x101,
            // Bit 8 is clear once the bus is the 68000's.
            0xa1_1100 => {
                self.run_z80(now);
                if self.taken && !self.held {
                    0
                } else {
                    0x0100
                }
            }
            0x30_0000..=0x3a_ffff if self.svp.is_some() => {
                self.run_svp(now);
                self.peek16(a).unwrap_or(0)
            }
            0xa1_5000..=0xa1_500f if self.svp.is_some() => {
                self.run_svp(now);
                self.svp.as_mut().map_or(0, |p| p.chip.console_read(a))
            }
            0xc0_0000..=0xdf_ffff => {
                self.sync(now);
                match a & 0x1f {
                    0x00..=0x03 => self.vdp.read_data(),
                    0x04..=0x07 => self.vdp.status(now, self.pal),
                    0x08..=0x0f => self.vdp.counter(now),
                    _ => 0xffff,
                }
            }
            _ => self.peek16(a).unwrap_or(0),
        }
    }

    pub fn write8(&mut self, a: u32, v: u8, now: u64) {
        let a = a & 0xff_ffff;
        match a {
            0xa0_0000..=0xa0_ffff => {
                self.run_z80(now);
                self.sound.write(a as u16 & 0x7fff, v, now);
            }
            0xa1_0000..=0xa1_001f => {
                let n = match a | 1 {
                    0xa1_0003 => (0, true),
                    0xa1_0005 => (1, true),
                    0xa1_0007 => (2, true),
                    0xa1_0009 => (0, false),
                    0xa1_000b => (1, false),
                    0xa1_000d => (2, false),
                    _ => return,
                };
                self.ports[n.0].write(n.1, v, now);
            }
            0xa1_1100 | 0xa1_1101 => {
                if a & 1 == 0 {
                    self.run_z80(now);
                    self.taken = v & 1 != 0;
                }
            }
            0xa1_1200 | 0xa1_1201 => {
                if a & 1 == 0 {
                    self.run_z80(now);
                    self.held = v & 1 == 0;
                    if self.held {
                        self.z80.reset();
                        self.sound.ym.reset();
                    }
                }
            }
            0xa1_30f1 => {
                if let Some(s) = &mut self.save {
                    s.visible = v & 1 != 0;
                }
            }
            // $A130F3 to $A130FF: one register for each place but the first.
            0xa1_30f2..=0xa1_30ff => {
                if a & 1 != 0 {
                    self.map((a as usize >> 1) & 7, v as usize & 0x3f);
                }
            }
            0xc0_0000..=0xdf_ffff => match a & 0x1f {
                0x11 | 0x13 | 0x15 | 0x17 => {
                    self.run_z80(now);
                    self.sound.psg.write(v, now / 15);
                }
                // A byte appears on both halves of the bus.
                _ => self.write16(a & !1, v as u16 * 0x101, now),
            },
            0xe0_0000.. => self.ram[a as usize & 0xffff] = v,
            0x30_0000..=0x37_ffff if self.svp.is_some() => {
                let shift = 8 * (1 - (a & 1));
                let old = self.peek16(a).unwrap_or(0);
                self.write16(a & !1, old & !(0xff << shift) | (v as u16) << shift, now);
            }
            _ => {
                if let Some(e) = &mut self.eeprom {
                    e.write8(a, v);
                }
                if let Some(s) = &mut self.save {
                    if let Some(n) = s.index(a) {
                        s.bytes[n] = v;
                        s.written = true;
                    }
                }
            }
        }
    }

    pub fn write16(&mut self, a: u32, v: u16, now: u64) {
        let a = a & 0xff_fffe;
        match a {
            0x30_0000..=0x37_ffff if self.svp.is_some() => {
                self.run_svp(now);
                if let Some(p) = &mut self.svp {
                    p.chip.dram[(a >> 1) as usize & 0xffff] = v;
                }
            }
            0xa1_5000..=0xa1_500f if self.svp.is_some() => {
                self.run_svp(now);
                if let Some(p) = &mut self.svp {
                    p.chip.console_write(a, v);
                }
            }
            // Only the upper byte reaches the Z80's side.
            0xa0_0000..=0xa0_ffff | 0xa1_1100 | 0xa1_1200 => self.write8(a, (v >> 8) as u8, now),
            0xa1_0000..=0xa1_001f | 0xa1_30f0..=0xa1_30fe => self.write8(a | 1, v as u8, now),
            0xc0_0000..=0xdf_ffff => {
                self.sync(now);
                match a & 0x1f {
                    0x00..=0x03 => self.vdp.write_data(v),
                    0x04..=0x07 => {
                        if let Some(Dma::Memory { from, words }) = self.vdp.control(v) {
                            self.transfer(from, words);
                        }
                    }
                    0x10..=0x17 => self.sound.psg.write(v as u8, now / 15),
                    _ => {}
                }
            }
            0xe0_0000.. => {
                let at = a as usize & 0xffff;
                self.ram[at..at + 2].copy_from_slice(&v.to_be_bytes());
            }
            // A word moves both lines at once.
            0x20_0000..=0x3f_ffff if self.eeprom.is_some() => {
                if let Some(e) = &mut self.eeprom {
                    e.write16(a, v);
                }
            }
            _ => {
                self.write8(a, (v >> 8) as u8, now);
                self.write8(a + 1, v as u8, now);
            }
        }
    }

    /// Copy from the CPU's memory to the video chip, which stops the CPU.
    fn transfer(&mut self, from: u32, words: u32) {
        let mut at = from;
        // The SVP cartridge answers a transfer one word late, which its
        // programs make up for.
        let late = if self.svp.is_some() && from < 0x40_0000 { 2 } else { 0 };
        for _ in 0..words {
            let v = self.peek16(at.wrapping_sub(late)).unwrap_or(0xffff);
            self.vdp.write_data(v);
            // The transfer stays within 128 KB.
            at = at & 0xfe_0000 | (at + 2) & 0x1_ffff;
        }
        self.vdp.finish(at >> 1);
        let per_line = if self.vdp.vblank() { 102 } else { 9 };
        self.stall += words as u64 * LINE / per_line;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_cartridges_switch_banks() {
        let rom = (0..10).flat_map(|n| vec![n as u8; PAGE]).collect();
        let mut bus = Bus::new(rom, 53_693_175, false, true);
        assert_eq!(bus.rom.len(), MAX_ROM);
        bus.write8(0xa1_30fd, 8, 0);
        bus.write16(0xa1_30fe, 9, 0);
        assert_eq!([0x30_0000, 0x38_0000, 0x08_0000].map(|a| bus.peek16(a)), [0x0808, 0x0909, 0x0101].map(Some));
        assert!(bus.remapped(0x30_0000) && !bus.remapped(0x08_0000));
        bus.write8(0xa1_30fd, 6, 0);
        assert!(!bus.remapped(0x30_0000));
    }
}