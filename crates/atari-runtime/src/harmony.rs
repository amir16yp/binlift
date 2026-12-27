//! What the 6507 sees of a Harmony cartridge: DPC+ with its data fetchers,
//! and CDF with its data streams. As on the usual emulators, the ARM's work
//! takes the 6507 no time.

use crate::thumb::{self, Rom, Thumb};
use lift_atari::harmony::{Harmony, Kind};
use lift_runtime::chip::Native;

/// The music's clock, and the 6507's.
const OSC: u64 = 20_000;
const CPU: u64 = 1_193_182;
/// The ARM's clock.
const ARM: u64 = 70_000_000;
/// The longest it may work for one call.
const LIMIT: u64 = 2_000_000;

/// A data fetcher of DPC+.
#[derive(Clone, Copy, Default)]
struct Fetcher {
    top: u8,
    bottom: u8,
    counter: u16,
    /// Twenty bits, the lower eight a fraction.
    fraction: u32,
    increment: u8,
}

pub struct Cartridge {
    pub layout: Harmony,
    rom: Rom,
    chip: Thumb,
    native: Native,
    fetchers: [Fetcher; 8],
    parameters: Vec<u8>,
    random: u32,
    waves: [u8; 3],
    /// The setting of CDF's fast fetch and digital sound.
    mode: u8,
    pub fast_dpc: bool,
    /// Reads of a `JMP`'s target that still come from a stream.
    jumping: u8,
    jump_stream: u8,
    /// The music has been advanced to this cycle, and the part of a tick left.
    at: u64,
    rest: u64,
    timed: u64,
}

impl Cartridge {
    pub fn new(layout: Harmony, mut bytes: Vec<u8>) -> Cartridge {
        // Dumps without the DPC+ driver.
        if layout.dpc() && bytes.len() < 0x8000 {
            bytes.splice(0..0, std::iter::repeat_n(0, 0x8000 - bytes.len()));
        }
        let mut chip = Thumb::new(layout.ram);
        let driver = if layout.dpc() { 0xc00 } else { 0x800 };
        chip.ram[..driver].copy_from_slice(&bytes[..driver]);
        if layout.dpc() {
            // The pictures and the table of frequencies.
            chip.ram[0xc00..0x2000].copy_from_slice(&bytes[0x6c00..0x8000]);
        }
        let calls = if layout.kind == Kind::Cdf0 { 0x6e0 } else { 0x750 };
        Cartridge {
            layout,
            rom: Rom { bytes, calls },
            chip,
            native: Native::new::<Thumb>(),
            fetchers: Default::default(),
            parameters: vec![],
            random: 0x2b43_5044,
            waves: [0; 3],
            mode: 0xff,
            fast_dpc: false,
            jumping: 0,
            jump_stream: 0,
            at: 0,
            rest: 0,
            timed: 0,
        }
    }

    /// Instructions the ARM ran recompiled, and interpreted.
    pub fn counts(&self) -> [u64; 2] {
        self.native.ran
    }

    fn display(&self) -> usize {
        if self.layout.dpc() {
            0xc00
        } else {
            0x800
        }
    }

    fn shown(&self, at: usize) -> u8 {
        self.chip.ram.get(self.display() + at).copied().unwrap_or(0)
    }

    fn show(&mut self, at: usize, v: u8) {
        let display = self.display();
        if let Some(b) = self.chip.ram.get_mut(display + at) {
            *b = v;
        }
    }

    fn word(&self, at: usize) -> u32 {
        self.chip.ram.get(at..at + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
    }

    fn music(&mut self, now: u64) {
        self.rest += now.saturating_sub(self.at) * OSC;
        self.at = now;
        let ticks = (self.rest / CPU) as u32;
        self.rest %= CPU;
        let v = &mut self.chip.voices;
        for (counter, frequency) in v.counter.iter_mut().zip(v.frequency) {
            *counter = counter.wrapping_add(frequency.wrapping_mul(ticks));
        }
    }

    fn call(&mut self, now: u64) {
        if self.chip.timer_control & 1 != 0 {
            let passed = now.saturating_sub(self.timed) * ARM / CPU;
            self.chip.timer = self.chip.timer.wrapping_add(passed as u32);
        }
        self.timed = now;
        self.chip.call(self.layout.entry, self.layout.stack, self.layout.base);
        self.native.run(&mut self.chip, &self.rom, LIMIT);
        if lift_runtime::chip::Chip::running(&self.chip) {
            eprintln!("the cartridge's ARM did not return; giving up on this call");
            self.chip.stop();
        }
    }

    // The data streams of CDF.

    fn bases(&self) -> (usize, usize, usize) {
        match self.layout.kind {
            Kind::Cdf0 => (0x6e0, 0x768, 0x7f0),
            Kind::Cdf1 => (0xa0, 0x128, 0x1b0),
            _ => (0x98, 0x124, 0x1b0),
        }
    }

    /// How far a stream's pointer is shifted from the display, and its
    /// increment to the pointer.
    fn shifts(&self) -> (u32, u32) {
        if self.layout.kind == Kind::CdfJPlus {
            (16, 8)
        } else {
            (20, 12)
        }
    }

    fn set_word(&mut self, at: usize, v: u32) {
        if let Some(b) = self.chip.ram.get_mut(at..at + 4) {
            b.copy_from_slice(&v.to_le_bytes());
        }
    }

    /// Take the byte a stream points at, and move it on by `step` or else by
    /// its increment.
    fn stream(&mut self, n: u8, step: Option<u32>) -> u8 {
        let (pointers, increments, _) = self.bases();
        let (index, scale) = self.shifts();
        let at = pointers + n as usize * 4;
        let pointer = self.word(at);
        let step = step.unwrap_or_else(|| (self.word(increments + n as usize * 4) & 0xffff) << scale);
        self.set_word(at, pointer.wrapping_add(step));
        self.shown((pointer >> index) as usize)
    }

    /// The sum of the three voices, or the next four bits of a sample.
    fn level(&mut self, now: u64) -> u8 {
        self.music(now);
        let waveforms = self.bases().2;
        let v = self.chip.voices;
        if self.mode >> 4 == 0 {
            let plus = self.layout.kind == Kind::CdfJPlus;
            let at = self.word(waveforms).wrapping_add(v.counter[0] >> if plus { 13 } else { 21 });
            let byte = if at >= 0x4000_0000 {
                self.chip.ram.get((at - 0x4000_0000) as usize).copied().unwrap_or(0)
            } else {
                self.rom.bytes.get(at as usize).copied().unwrap_or(0)
            };
            let low = v.counter[0] & 1 << if plus { 12 } else { 20 } != 0;
            return if low { byte & 15 } else { byte >> 4 };
        }
        (0..3).fold(0, |sum: u8, n| {
            let start = self.word(waveforms + n * 4).wrapping_sub(0x4000_0800) as usize;
            let start = if self.layout.kind == Kind::CdfJPlus { start } else { start & 0xfff };
            sum.wrapping_add(self.shown(start.wrapping_add((v.counter[n] >> v.size[n].min(31)) as usize)))
        })
    }

    // The registers of DPC+.

    fn flag(&self, f: &Fetcher) -> u8 {
        let top = f.top.wrapping_sub(f.counter as u8);
        if top > f.top.wrapping_sub(f.bottom) {
            0xff
        } else {
            0
        }
    }

    fn register(&mut self, n: u8, now: u64) -> u8 {
        let x = (n & 7) as usize;
        match n >> 3 {
            0 => {
                match x {
                    0 => {
                        let mixed = if self.random & 0x400 != 0 { 0x10ad_ab1e } else { 0 };
                        self.random = (self.random ^ mixed).rotate_right(11);
                    }
                    1 => {
                        let back = self.random.rotate_left(11);
                        self.random = back ^ if back & 0x400 != 0 { 0x10ad_ab1e } else { 0 };
                    }
                    _ => {}
                }
                match x {
                    0 | 1 => self.random as u8,
                    2..=4 => (self.random >> (8 * (x - 1))) as u8,
                    5 => {
                        self.music(now);
                        let v = self.chip.voices;
                        (0..3).fold(0, |sum: u8, n| {
                            let at = (self.waves[n] as usize) << 5 | (v.counter[n] >> 27) as usize;
                            sum.wrapping_add(self.shown(at))
                        })
                    }
                    _ => 0,
                }
            }
            kind @ (1 | 2) => {
                let f = self.fetchers[x];
                let v = self.shown(f.counter as usize);
                let v = if kind == 2 { v & self.flag(&f) } else { v };
                self.fetchers[x].counter = (f.counter + 1) & 0xfff;
                v
            }
            3 => {
                let f = &mut self.fetchers[x];
                let at = f.fraction >> 8;
                f.fraction = (f.fraction + f.increment as u32) & 0xf_ffff;
                self.shown(at as usize)
            }
            4 if x < 4 => self.flag(&self.fetchers[x]),
            _ => 0,
        }
    }

    fn dpc_write(&mut self, a: u16, v: u8, now: u64) {
        let x = (a & 7) as usize;
        match a & 0xfff8 {
            0x28 => self.fetchers[x].fraction = self.fetchers[x].fraction & 0xf_00ff | (v as u32) << 8,
            0x30 => self.fetchers[x].fraction = (v as u32 & 15) << 16 | self.fetchers[x].fraction & 0xffff,
            0x38 => {
                self.fetchers[x].increment = v;
                self.fetchers[x].fraction &= 0xf_ff00;
            }
            0x40 => self.fetchers[x].top = v,
            0x48 => self.fetchers[x].bottom = v,
            0x50 => self.fetchers[x].counter = self.fetchers[x].counter & 0xf00 | v as u16,
            0x58 => match a {
                0x58 => self.fast_dpc = v == 0,
                0x59 if self.parameters.len() < 8 => self.parameters.push(v),
                0x5a => self.function(v, now),
                0x5d..=0x5f => self.waves[a as usize - 0x5d] = v & 0x7f,
                _ => {}
            },
            0x60 => {
                let f = &mut self.fetchers[x];
                f.counter = f.counter.wrapping_sub(1) & 0xfff;
                let at = f.counter as usize;
                self.show(at, v);
            }
            0x68 => self.fetchers[x].counter = (v as u16 & 15) << 8 | self.fetchers[x].counter & 0xff,
            0x70 => match a {
                0x70 => self.random = 0x2b43_5044,
                0x71..=0x74 => {
                    let shift = 8 * (a - 0x71);
                    self.random = self.random & !(0xff << shift) | (v as u32) << shift;
                }
                0x75..=0x77 => {
                    self.music(now);
                    self.chip.voices.frequency[a as usize - 0x75] = self.word(0x1c00 + v as usize * 4);
                }
                _ => {}
            },
            0x78 => {
                let at = self.fetchers[x].counter as usize;
                self.show(at, v);
                self.fetchers[x].counter = (self.fetchers[x].counter + 1) & 0xfff;
            }
            _ => {}
        }
    }

    /// DPC+'s `CALLFUNCTION`.
    fn function(&mut self, code: u8, now: u64) {
        if code >= 254 {
            return self.call(now);
        }
        if code == 1 || code == 2 {
            let mut p = [0; 8];
            p[..self.parameters.len()].copy_from_slice(&self.parameters);
            let to = self.fetchers[(p[2] & 7) as usize].counter as usize;
            let from = 0xc00 + u16::from_le_bytes([p[0], p[1]]) as usize;
            for n in 0..p[3] as usize {
                if to + n >= 0x1000 {
                    break;
                }
                let v = if code == 1 { self.rom.bytes.get(from + n).copied().unwrap_or(0) } else { p[0] };
                self.show(to + n, v);
            }
        }
        if code <= 2 {
            self.parameters.clear();
        }
    }

    /// A write to the cartridge's space.
    pub fn write(&mut self, a: u16, v: u8, now: u64) {
        let a = a & 0xfff;
        if self.layout.dpc() {
            return self.dpc_write(a, v, now);
        }
        let (pointers, ..) = self.bases();
        let (index, _) = self.shifts();
        match a {
            0xff0 => {
                let at = pointers + 0x20 * 4;
                let pointer = self.word(at);
                self.show((pointer >> index) as usize, v);
                self.set_word(at, pointer.wrapping_add(1 << index));
            }
            0xff1 => {
                let at = pointers + 0x20 * 4;
                let kept = if index == 16 { 0xff00_0000 } else { 0xf000_0000 };
                let pointer = (self.word(at) << 8) & kept | (v as u32) << index;
                self.set_word(at, pointer);
            }
            0xff2 => self.mode = v,
            0xff3 if v >= 254 => {
                self.music(now);
                self.call(now);
            }
            _ => {}
        }
    }

    /// The byte at an address of the bank, if the hardware answers rather than
    /// the ROM. `bank` is the 4K that are switched in.
    pub fn read(&mut self, a: u16, bank: &[u8], now: u64) -> Option<u8> {
        let a = a as usize & 0xfff;
        let byte = bank[a];
        let before = a.checked_sub(1).map(|p| bank[p]);
        if self.layout.dpc() {
            if a < 0x28 {
                return Some(self.register(a as u8, now));
            }
            let fast = self.fast_dpc && before.is_some_and(|op| self.layout.redirects(op, byte));
            return fast.then(|| self.register(byte, now));
        }
        if self.mode & 15 != 0 {
            return None;
        }
        if self.jumping != 0 {
            self.jumping -= 1;
            let step = 1 << self.shifts().0;
            return Some(self.stream(self.jump_stream, Some(step)));
        }
        let jumps = before == Some(0x4c) && bank.get(a + 1) == Some(&0) && self.layout.fast_jump(byte as u16);
        if jumps {
            self.jump_stream = byte + 0x21;
            self.jumping = 1;
            let step = 1 << self.shifts().0;
            return Some(self.stream(self.jump_stream, Some(step)));
        }
        if !before.is_some_and(|op| self.layout.redirects(op, byte)) {
            return None;
        }
        let offset = self.layout.offset.map_or(0, |at| self.chip.ram[at]);
        let n = byte.checked_sub(offset)?;
        match n.cmp(&self.layout.amplitude()) {
            std::cmp::Ordering::Less => Some(self.stream(n, None)),
            std::cmp::Ordering::Equal => Some(self.level(now)),
            std::cmp::Ordering::Greater => None,
        }
    }
}

/// The ARM's code, recompiled.
pub fn recompile(rom: &[u8], entry: u32, calls: u32) -> Option<String> {
    let rom = Rom { bytes: rom.to_vec(), calls };
    let seen = thumb::leaders(&rom.bytes, entry);
    lift_runtime::chip::recompile::<Thumb>("blrt_thumb_steps", 256, &seen, |at| thumb::decode(&rom, at))
}
