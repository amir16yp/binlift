//! The sound unit: the four channels of the Game Boy, and two that play samples
//! which DMA delivers at the pace of a timer. Times are in CPU cycles.
//!
//! Known approximations: writing to a playing channel has none of the
//! hardware's glitches, and output has full resolution whatever SOUNDBIAS says.

use lift_runtime::sound::{Sample, Synth};
use std::collections::VecDeque;

const CLOCK: f64 = 16_777_216.0;
/// Cycles between the 512 steps per second of lengths, sweep and envelopes.
const STEP: u64 = 32768;

/// Waveforms of the square channels, first step in the lowest bit.
const DUTY: [u8; 4] = [0b1000_0000, 0b1000_0001, 0b1110_0001, 0b0111_1110];

/// Registers, as offsets into the I/O area.
const BASE: u32 = 0x60;
const WAVE_RAM: u32 = 0x90;
pub const FIFO: u32 = 0xa0;
pub const REGISTERS: std::ops::Range<u32> = BASE..0xa8;

/// First register of each channel.
const CHANNELS: [u32; 4] = [0x60, 0x66, 0x70, 0x78];

/// Readable bits of the registers from $60 to $8F.
#[rustfmt::skip]
const READABLE: [u8; 0x30] = [
    0x7f, 0, 0xc0, 0xff, 0, 0x40, 0, 0,  0xc0, 0xff, 0, 0, 0, 0x40, 0, 0,
    0xe0, 0, 0, 0xe0, 0, 0x40, 0, 0,     0, 0xff, 0, 0, 0xff, 0x40, 0, 0,
    0x77, 0xff, 0x0f, 0x77, 0x80, 0, 0, 0,  0xff, 0xff, 0, 0, 0, 0, 0, 0,
];

#[derive(Clone, Copy, Default)]
struct Channel {
    on: bool,
    frequency: u16,
    /// Steps until the channel stops, if it is told to.
    length: u16,
    timed: bool,
    volume: u8,
    /// Steps until the volume changes.
    envelope: u8,
    /// Position in the waveform.
    phase: u8,
    /// When it advances next.
    next: u64,
}

pub struct Sound {
    /// Register contents from $60 on, as written.
    regs: [u8; 0x30],
    channels: [Channel; 4],
    sweep_frequency: u16,
    sweep_timer: u8,
    noise: u16,
    wave: [[u8; 16]; 2],
    fifo: [VecDeque<i8>; 2],
    /// The samples being played.
    direct: [i8; 2],
    pub now: u64,
    next_step: u64,
    step: u8,
    synth: Synth,
}

impl Sound {
    pub fn new() -> Sound {
        let mut regs = [0; 0x30];
        regs[0x29] = 2; // SOUNDBIAS
        Sound {
            regs,
            channels: Default::default(),
            sweep_frequency: 0,
            sweep_timer: 0,
            noise: 0,
            wave: [[0; 16]; 2],
            fifo: Default::default(),
            direct: [0; 2],
            now: 0,
            next_step: STEP,
            step: 0,
            synth: Synth::new(CLOCK),
        }
    }

    fn reg(&self, r: u32) -> u8 {
        self.regs[(r - BASE) as usize]
    }
    fn enabled(&self) -> bool {
        self.reg(0x84) & 0x80 != 0
    }

    /// A channel whose converter is off makes no sound at all.
    fn powered(&self, n: usize) -> bool {
        match n {
            0 => self.reg(0x63) & 0xf8 != 0,
            1 => self.reg(0x69) & 0xf8 != 0,
            2 => self.reg(0x70) & 0x80 != 0,
            _ => self.reg(0x79) & 0xf8 != 0,
        }
    }
    fn envelope(&self, n: usize) -> u8 {
        self.reg([0x63, 0x69, 0x70, 0x79][n])
    }

    fn period(&self, n: usize) -> u64 {
        let f = 2048 - self.channels[n].frequency as u64;
        match n {
            0 | 1 => f * 16,
            2 => f * 8,
            _ => {
                let c = self.reg(0x7c);
                let divisor = if c & 7 == 0 { 8 } else { 16 * (c as u64 & 7) };
                (divisor * 4) << (c >> 4)
            }
        }
    }

    fn advance_channel(&mut self, n: usize) {
        self.channels[n].next += self.period(n);
        let c = &mut self.channels[n];
        match n {
            0 | 1 => c.phase = (c.phase + 1) & 7,
            2 => c.phase = (c.phase + 1) & 63,
            _ => {
                let bit = (self.noise ^ self.noise >> 1) & 1;
                self.noise = self.noise >> 1 | bit << 14;
                if self.regs[0x1c] & 8 != 0 {
                    self.noise = self.noise & !0x40 | bit << 6;
                }
            }
        }
    }

    /// The frequency the sweep leads to. Beyond the range the channel stops.
    fn swept(&mut self) -> u16 {
        let c = self.reg(0x60);
        let change = self.sweep_frequency >> (c & 7);
        let f = if c & 8 != 0 { self.sweep_frequency - change } else { self.sweep_frequency + change };
        if f > 2047 {
            self.channels[0].on = false;
        }
        f
    }

    fn sequence(&mut self) {
        if self.step & 1 == 0 {
            for c in &mut self.channels {
                if c.timed && c.length > 0 {
                    c.length -= 1;
                    c.on &= c.length > 0;
                }
            }
        }
        if self.step & 3 == 2 && self.channels[0].on {
            self.sweep_timer = self.sweep_timer.saturating_sub(1);
            if self.sweep_timer == 0 {
                let (time, shift) = (self.reg(0x60) >> 4 & 7, self.reg(0x60) & 7);
                self.sweep_timer = if time == 0 { 8 } else { time };
                if time != 0 {
                    let f = self.swept();
                    if f <= 2047 && shift != 0 {
                        self.sweep_frequency = f;
                        self.channels[0].frequency = f;
                        self.swept();
                    }
                }
            }
        }
        if self.step == 7 {
            for n in [0, 1, 3] {
                let e = self.envelope(n);
                let c = &mut self.channels[n];
                if e & 7 == 0 {
                    continue;
                }
                c.envelope = c.envelope.saturating_sub(1);
                if c.envelope == 0 {
                    c.envelope = e & 7;
                    if e & 8 != 0 {
                        c.volume = (c.volume + 1).min(15);
                    } else {
                        c.volume = c.volume.saturating_sub(1);
                    }
                }
            }
        }
        self.step = (self.step + 1) & 7;
    }

    fn trigger(&mut self, n: usize) {
        let e = self.envelope(n);
        let on = self.powered(n);
        let next = self.now + self.period(n);
        let c = &mut self.channels[n];
        c.on = on;
        c.next = next;
        c.volume = e >> 4;
        c.envelope = e & 7;
        c.phase = 0;
        if c.length == 0 {
            c.length = if n == 2 { 256 } else { 64 };
        }
        match n {
            0 => {
                self.sweep_frequency = c.frequency;
                let time = self.reg(0x60) >> 4 & 7;
                self.sweep_timer = if time == 0 { 8 } else { time };
                if self.reg(0x60) & 7 != 0 {
                    self.swept();
                }
            }
            3 => self.noise = 0x7fff,
            _ => {}
        }
    }

    /// Between -15 and 15.
    fn output(&self, n: usize) -> f32 {
        let c = &self.channels[n];
        if !c.on {
            return 0.0;
        }
        if n == 2 {
            let (control, volume) = (self.reg(0x70), self.reg(0x73));
            // One bank of 32 steps, or both in turn.
            let both = control >> 5 & 1;
            let bank = (control >> 6 & 1) ^ (c.phase >> 5 & both);
            let b = self.wave[bank as usize][(c.phase >> 1 & 15) as usize];
            let v = if c.phase & 1 == 0 { b >> 4 } else { b & 15 };
            let scale = if volume & 0x80 != 0 { 0.75 } else { [0.0, 1.0, 0.5, 0.25][(volume >> 5 & 3) as usize] };
            return (2.0 * v as f32 - 15.0) * scale;
        }
        let high = match n {
            3 => self.noise & 1 == 0,
            _ => {
                let duty = self.reg([0x62, 0x68][n]) >> 6;
                DUTY[duty as usize] >> c.phase & 1 != 0
            }
        };
        if high {
            c.volume as f32
        } else {
            -(c.volume as f32)
        }
    }

    fn update(&mut self, at: u64) {
        if !self.enabled() {
            return self.synth.set(at, [0.0; 2]);
        }
        let (master, sides, control, direct) = (self.reg(0x80), self.reg(0x81), self.reg(0x82), self.reg(0x83));
        // At full volume a sample channel alone uses the whole range, and each
        // of the other channels a quarter of it.
        let old = [0.25, 0.5, 1.0, 0.0][(control & 3) as usize] / (15.0 * 8.0 * 4.0);
        let out: [f32; 4] = std::array::from_fn(|n| self.output(n) * old);
        let new = |n: usize| self.direct[n] as f32 / if control >> (2 + n) & 1 != 0 { 128.0 } else { 256.0 };
        // Bits for the right side come first.
        let side = |right: bool| {
            let (enable, volume) = if right { (sides, master & 7) } else { (sides >> 4, master >> 4 & 7) };
            let mut v = 0.0;
            for n in 0..4 {
                if enable >> n & 1 != 0 {
                    v += out[n] * (volume + 1) as f32;
                }
            }
            for n in 0..2 {
                if direct >> (4 * n + !right as usize) & 1 != 0 {
                    v += new(n);
                }
            }
            v.clamp(-1.0, 1.0)
        };
        let level = [side(false), side(true)];
        self.synth.set(at, level);
    }

    /// Let `cycles` pass.
    pub fn advance(&mut self, cycles: u64) {
        let end = self.now + cycles;
        loop {
            let playing = self.channels.iter().filter(|c| c.on).map(|c| c.next);
            let at = playing.fold(self.next_step, u64::min);
            if at > end {
                break;
            }
            self.now = at;
            for n in 0..4 {
                if self.channels[n].on && self.channels[n].next == at {
                    self.advance_channel(n);
                }
            }
            if self.next_step == at {
                self.next_step += STEP;
                self.sequence();
            }
            self.update(at);
        }
        self.now = end;
    }

    /// Timer 0 or 1 overflowed: play the next sample. Returns which of the two
    /// channels need more, as bits.
    pub fn timer(&mut self, timer: usize) -> u8 {
        let control = self.reg(0x83);
        let mut hungry = 0;
        for n in 0..2 {
            if self.enabled() && (control >> (2 + 4 * n) & 1) as usize == timer {
                if let Some(v) = self.fifo[n].pop_front() {
                    self.direct[n] = v;
                }
                hungry |= ((self.fifo[n].len() <= 16) as u8) << n;
            }
        }
        self.update(self.now);
        hungry
    }

    pub fn read(&self, r: u32) -> u8 {
        match r {
            0x84 => self.reg(r) & 0x80 | (0..4).fold(0, |v, n| v | (self.channels[n].on as u8) << n),
            BASE..=0x8f => self.reg(r) & READABLE[(r - BASE) as usize],
            WAVE_RAM..=0x9f => self.wave[self.free_bank()][(r - WAVE_RAM) as usize],
            _ => 0,
        }
    }

    /// The program sees the bank that is not selected for playing.
    fn free_bank(&self) -> usize {
        (self.reg(0x70) >> 6 & 1 ^ 1) as usize
    }

    pub fn write(&mut self, r: u32, v: u8) {
        match r {
            WAVE_RAM..=0x9f => {
                let bank = self.free_bank();
                self.wave[bank][(r - WAVE_RAM) as usize] = v;
                return;
            }
            FIFO.. => {
                let f = &mut self.fifo[(r - FIFO) as usize / 4];
                if f.len() < 32 {
                    f.push_back(v as i8);
                }
                return;
            }
            // The four channels do not react while the unit is off.
            BASE..=0x81 if !self.enabled() => return,
            _ => {}
        }
        self.regs[(r - BASE) as usize] = v;
        match r {
            0x62 | 0x68 | 0x78 => {
                let n = CHANNELS.iter().rposition(|c| *c <= r).unwrap();
                self.channels[n].length = 64 - (v as u16 & 63);
            }
            0x72 => self.channels[2].length = 256 - v as u16,
            0x64 | 0x6c | 0x74 => {
                let c = &mut self.channels[(r as usize - 0x64) / 8];
                c.frequency = c.frequency & 0x700 | v as u16;
            }
            0x65 | 0x6d | 0x75 | 0x7d => {
                let n = (r as usize - 0x65) / 8;
                let c = &mut self.channels[n];
                if n < 3 {
                    c.frequency = c.frequency & 0xff | (v as u16 & 7) << 8;
                }
                c.timed = v & 0x40 != 0;
                if v & 0x80 != 0 {
                    self.trigger(n);
                }
            }
            0x83 => {
                for n in 0..2 {
                    if v >> (3 + 4 * n) & 1 != 0 {
                        self.fifo[n].clear();
                    }
                }
            }
            0x84 if v & 0x80 == 0 => {
                self.regs[..0x22].fill(0);
                self.channels = Default::default();
                self.direct = [0; 2];
                self.fifo.iter_mut().for_each(VecDeque::clear);
            }
            _ => {}
        }
        for n in 0..4 {
            self.channels[n].on &= self.powered(n);
        }
        self.update(self.now);
    }

    /// Append the sound up to now.
    pub fn take(&mut self, out: &mut Vec<Sample>) {
        self.synth.take(self.now, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(writes: &[(u32, u8)]) -> Sound {
        let mut s = Sound::new();
        for &(r, v) in [(0x84, 0x80), (0x80, 0x77), (0x81, 0xff), (0x82, 2)].iter().chain(writes) {
            s.write(r, v);
        }
        s
    }

    /// Cycles from one rise of a channel to the next.
    fn period(s: &mut Sound, channel: usize) -> u64 {
        let mut rises = vec![];
        while rises.len() < 3 {
            let before = s.output(channel);
            s.advance(8);
            if before < 0.0 && s.output(channel) > 0.0 {
                rises.push(s.now);
            }
        }
        rises[2] - rises[1]
    }

    #[test]
    fn pitches() {
        // 131072 / (2048 - f) Hz, and half of that for the waveform.
        let mut s = with(&[(0x62, 0x80), (0x63, 0xf0), (0x64, 0xd6), (0x65, 0x86)]);
        assert_eq!(period(&mut s, 0), (2048 - 0x6d6) * 128);
        let mut s = with(&[(0x70, 0x40)]);
        (0..16).for_each(|n| s.write(0x90 + n, if n < 8 { 0xff } else { 0 }));
        for (r, v) in [(0x70, 0x80), (0x73, 0x20), (0x74, 0xd6), (0x75, 0x86)] {
            s.write(r, v);
        }
        assert_eq!(period(&mut s, 2), (2048 - 0x6d6) * 256);
        // The short noise pattern has 127 steps.
        let mut s = with(&[(0x79, 0xf0), (0x7c, 0x08), (0x7d, 0x80)]);
        s.advance(32 * 1000);
        let first = s.noise & 0x7f;
        s.advance(32 * 127);
        assert_eq!(s.noise & 0x7f, first);
        s.advance(32);
        assert_ne!(s.noise & 0x7f, first);
    }

    #[test]
    fn lengths_and_envelopes() {
        // Two length steps; the volume falls by one each 1/64 second.
        let mut s = with(&[(0x68, 62), (0x69, 0xf1), (0x6d, 0xc0)]);
        assert_eq!(s.read(0x84), 0x82);
        s.advance(2 * STEP);
        assert_eq!(s.read(0x84), 0x82);
        s.advance(STEP);
        assert_eq!(s.read(0x84), 0x80);
        let mut s = with(&[(0x69, 0xf1), (0x6d, 0x80)]);
        s.advance(8 * STEP);
        assert_eq!(s.channels[1].volume, 14);
        s.advance(8 * STEP);
        assert_eq!(s.channels[1].volume, 13);
        s.write(0x69, 0);
        assert_eq!(s.read(0x84), 0x80, "switched off");
    }

    #[test]
    fn sweep() {
        let mut s = with(&[(0x60, 0x11), (0x63, 0xf0), (0x64, 0), (0x65, 0x84)]);
        s.advance(3 * STEP);
        assert_eq!(s.channels[0].frequency, 0x600);
        s.advance(4 * STEP);
        assert_eq!(s.read(0x84), 0x80, "left the range");
    }

    #[test]
    fn samples() {
        let mut s = with(&[(0x82, 0x06), (0x83, 0x03)]);
        for n in 0..24 {
            s.write(FIFO + (n & 3), n as u8 + 64);
        }
        assert_eq!(s.timer(1), 0, "the other timer");
        assert_eq!(s.direct[0], 0);
        // The second channel is on the same timer and empty.
        assert_eq!(s.timer(0), 2);
        assert_eq!(s.direct[0], 64);
        (0..6).for_each(|_| _ = s.timer(0));
        assert_eq!((s.timer(0), s.direct[0]), (3, 71), "half empty");
        s.write(0x83, 0x0b);
        s.timer(0);
        assert_eq!(s.direct[0], 71, "cleared, so it stays");
        s.write(0x84, 0);
        assert_eq!((s.read(0x80), s.read(0x82)), (0, 0x06), "only the old channels are reset");
    }

    #[test]
    fn registers() {
        let mut s = with(&[(0x62, 0xbf), (0x65, 0x47)]);
        assert_eq!((s.read(0x62), s.read(0x65)), (0x80, 0x40));
        s.write(0x90, 1);
        s.write(0x70, 0x40);
        s.write(0x90, 2);
        assert_eq!((s.wave[1][0], s.wave[0][0], s.read(0x90)), (1, 2, 2));
        assert_eq!((s.read(0x88), s.read(0x89)), (0, 2));
    }
}
