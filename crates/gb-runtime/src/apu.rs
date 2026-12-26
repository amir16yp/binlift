//! The four sound channels: two pulses, a programmable wave and noise. Times
//! are in ticks of the 4 MHz clock.

use crate::cart::CLOCK;
use lift_runtime::sound::{Sample, Synth};

/// Ticks between steps of the frame sequencer, at 512 Hz.
const STEP: u64 = CLOCK / 512;
const DUTY: [u8; 4] = [0b0000_0001, 0b1000_0001, 0b1000_0111, 0b0111_1110];
/// Bits that always read as set, from `$FF10` on.
const UNREADABLE: [u8; 0x17] = [
    0x80, 0x3f, 0x00, 0xff, 0xbf, 0xff, 0x3f, 0x00, 0xff, 0xbf, 0x7f, 0xff, 0x9f, 0xff, 0xbf, 0xff, 0xff, 0x00, 0x00,
    0xbf, 0x00, 0x00, 0x70,
];

const WAVE: usize = 2;
const NOISE: usize = 3;

#[derive(Default, Clone, Copy)]
struct Channel {
    on: bool,
    /// Steps of the sequencer left, at 256 Hz.
    length: u16,
    volume: u8,
    envelope_timer: u8,
    /// Position in the waveform.
    phase: u8,
    /// When the timer runs out next.
    next: u64,
}

pub struct Apu {
    /// The registers from `$FF10` as written.
    registers: [u8; 0x17],
    wave: [u8; 16],
    power: bool,
    channels: [Channel; 4],
    step: u8,
    next_step: u64,
    sweep_timer: u8,
    sweep_frequency: u16,
    sweep_on: bool,
    shift: u16,
    synth: Synth,
}

impl Apu {
    pub fn new() -> Apu {
        let mut a = Apu {
            registers: [0; 0x17],
            wave: [0; 16],
            power: true,
            channels: [Channel::default(); 4],
            step: 0,
            next_step: STEP,
            sweep_timer: 0,
            sweep_frequency: 0,
            sweep_on: false,
            shift: 0x7fff,
            synth: Synth::new(CLOCK as f64),
        };
        // As the firmware leaves them.
        (a.registers[0x14], a.registers[0x15]) = (0x77, 0xf3);
        a
    }

    fn register(&self, channel: usize, n: usize) -> u8 {
        self.registers[channel * 5 + n]
    }

    fn frequency(&self, channel: usize) -> u16 {
        self.register(channel, 3) as u16 | (self.register(channel, 4) as u16 & 7) << 8
    }

    fn period(&self, channel: usize) -> u64 {
        match channel {
            WAVE => (2048 - self.frequency(WAVE) as u64) * 2,
            NOISE => {
                let r = self.register(NOISE, 3);
                let divisor = if r & 7 == 0 { 8 } else { 16 * (r & 7) as u64 };
                divisor << (r >> 4)
            }
            _ => (2048 - self.frequency(channel) as u64) * 4,
        }
    }

    /// Whether the channel can make any sound at all.
    fn powered(&self, channel: usize) -> bool {
        match channel {
            WAVE => self.register(WAVE, 0) & 0x80 != 0,
            _ => self.register(channel, 2) & 0xf8 != 0,
        }
    }

    fn output(&self, channel: usize) -> f32 {
        let c = &self.channels[channel];
        if !c.on {
            return 0.0;
        }
        let level = match channel {
            WAVE => {
                let byte = self.wave[c.phase as usize / 2];
                let sample = if c.phase & 1 == 0 { byte >> 4 } else { byte & 15 };
                match self.register(WAVE, 2) >> 5 & 3 {
                    0 => 0,
                    n => sample >> (n - 1),
                }
            }
            NOISE => c.volume * (!self.shift & 1) as u8,
            _ => c.volume * (DUTY[(self.register(channel, 1) >> 6) as usize] >> c.phase & 1),
        };
        level as f32 / 15.0
    }

    fn update(&mut self, at: u64) {
        let (volume, pan) = (self.registers[0x14], self.registers[0x15]);
        let mut level = [0.0; 2];
        for n in 0..4 {
            let v = self.output(n) / 4.0;
            if pan >> (4 + n) & 1 != 0 {
                level[0] += v;
            }
            if pan >> n & 1 != 0 {
                level[1] += v;
            }
        }
        level[0] *= ((volume >> 4 & 7) + 1) as f32 / 8.0;
        level[1] *= ((volume & 7) + 1) as f32 / 8.0;
        self.synth.set(at, level);
    }

    fn clock(&mut self, channel: usize) {
        let period = self.period(channel);
        let c = &mut self.channels[channel];
        c.next += period;
        match channel {
            WAVE => c.phase = (c.phase + 1) & 31,
            NOISE => {
                let bit = (self.shift ^ self.shift >> 1) & 1;
                self.shift = self.shift >> 1 | bit << 14;
                if self.registers[0x12] & 8 != 0 {
                    self.shift = self.shift & !0x40 | bit << 6;
                }
            }
            _ => c.phase = (c.phase + 1) & 7,
        }
    }

    /// The frequency the sweep moves to, turning the channel off if it is out
    /// of range.
    fn swept(&mut self) -> u16 {
        let r = self.registers[0];
        let change = self.sweep_frequency >> (r & 7);
        let to = if r & 8 != 0 { self.sweep_frequency - change } else { self.sweep_frequency + change };
        if to > 2047 {
            self.channels[0].on = false;
        }
        to
    }

    fn sequence(&mut self) {
        if self.step % 2 == 0 {
            for n in 0..4 {
                let enabled = self.register(n, 4) & 0x40 != 0;
                let c = &mut self.channels[n];
                if enabled && c.length > 0 {
                    c.length -= 1;
                    c.on &= c.length > 0;
                }
            }
        }
        if self.step == 2 || self.step == 6 {
            self.sweep_timer = self.sweep_timer.saturating_sub(1);
            let r = self.registers[0];
            if self.sweep_timer == 0 {
                self.sweep_timer = if r & 0x70 == 0 { 8 } else { r >> 4 & 7 };
                if self.sweep_on && r & 0x70 != 0 {
                    let to = self.swept();
                    if to <= 2047 && r & 7 != 0 {
                        self.sweep_frequency = to;
                        self.registers[3] = to as u8;
                        self.registers[4] = self.registers[4] & !7 | (to >> 8) as u8;
                        self.swept();
                    }
                }
            }
        }
        if self.step == 7 {
            for n in [0, 1, NOISE] {
                let r = self.register(n, 2);
                let c = &mut self.channels[n];
                if r & 7 == 0 {
                    continue;
                }
                c.envelope_timer = c.envelope_timer.saturating_sub(1);
                if c.envelope_timer == 0 {
                    c.envelope_timer = r & 7;
                    if r & 8 != 0 {
                        c.volume = (c.volume + 1).min(15);
                    } else {
                        c.volume = c.volume.saturating_sub(1);
                    }
                }
            }
        }
        self.step = (self.step + 1) & 7;
    }

    pub fn sync(&mut self, now: u64) {
        loop {
            let at = self.channels.iter().filter(|c| c.on).map(|c| c.next).fold(self.next_step, u64::min);
            if at > now {
                return;
            }
            for n in 0..4 {
                if self.channels[n].on && self.channels[n].next <= at {
                    self.clock(n);
                }
            }
            if self.next_step <= at {
                self.next_step += STEP;
                if self.power {
                    self.sequence();
                }
            }
            self.update(at);
        }
    }

    fn trigger(&mut self, channel: usize, now: u64) {
        let (period, powered) = (self.period(channel), self.powered(channel));
        let envelope = self.register(channel, 2);
        let c = &mut self.channels[channel];
        c.on = powered;
        c.next = now + period;
        if c.length == 0 {
            c.length = if channel == WAVE { 256 } else { 64 };
        }
        if channel != WAVE {
            c.volume = envelope >> 4;
            c.envelope_timer = envelope & 7;
        }
        match channel {
            0 => {
                let r = self.registers[0];
                self.sweep_frequency = self.frequency(0);
                self.sweep_timer = if r & 0x70 == 0 { 8 } else { r >> 4 & 7 };
                self.sweep_on = r & 0x77 != 0;
                if r & 7 != 0 {
                    self.swept();
                }
            }
            WAVE => c.phase = 0,
            NOISE => self.shift = 0x7fff,
            _ => {}
        }
    }

    pub fn read(&self, a: u16) -> u8 {
        match a {
            0xff30..=0xff3f => self.wave[a as usize & 15],
            0xff26 => {
                let on = (0..4).fold(0, |v, n| v | (self.channels[n].on as u8) << n);
                (self.power as u8) << 7 | 0x70 | on
            }
            0xff10..=0xff25 => self.registers[a as usize - 0xff10] | UNREADABLE[a as usize - 0xff10],
            _ => 0xff,
        }
    }

    /// Call [`Apu::sync`] first.
    pub fn write(&mut self, a: u16, v: u8, now: u64) {
        match a {
            0xff30..=0xff3f => self.wave[a as usize & 15] = v,
            0xff26 => {
                self.power = v & 0x80 != 0;
                if !self.power {
                    self.registers = [0; 0x17];
                    self.channels = [Channel::default(); 4];
                    self.step = 0;
                }
            }
            0xff10..=0xff25 if self.power => {
                let i = a as usize - 0xff10;
                self.registers[i] = v;
                let (channel, n) = (i / 5, i % 5);
                if channel < 4 {
                    if n == 1 {
                        let full = if channel == WAVE { 256 } else { 64 };
                        let loaded = if channel == WAVE { v as u16 } else { (v & 63) as u16 };
                        self.channels[channel].length = full - loaded;
                    }
                    if n == 4 && v & 0x80 != 0 {
                        self.trigger(channel, now);
                    }
                    self.channels[channel].on &= self.powered(channel);
                }
            }
            _ => {}
        }
        self.update(now);
    }

    pub fn take_sound(&mut self, now: u64, out: &mut Vec<Sample>) {
        self.synth.take(now, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(writes: &[(u16, u8)]) -> Apu {
        let mut a = Apu::new();
        for &(r, v) in writes {
            a.write(r, v, 0);
        }
        a
    }

    #[test]
    fn lengths_and_envelopes() {
        let mut a = with(&[(0xff11, 62), (0xff12, 0xf1), (0xff14, 0xc0)]);
        assert_eq!(a.read(0xff26) & 0x0f, 1);
        a.sync(3 * STEP);
        assert_eq!(a.read(0xff26) & 0x0f, 0, "two steps of 256 Hz");
        let mut a = with(&[(0xff17, 0xa1), (0xff19, 0x80)]);
        a.sync(8 * STEP);
        assert_eq!(a.channels[1].volume, 9);
    }

    #[test]
    fn sweep_leaves_the_range() {
        let mut a = with(&[(0xff10, 0x12), (0xff12, 0xf0), (0xff13, 0), (0xff14, 0x84)]);
        a.sync(3 * STEP);
        assert_eq!((a.channels[0].on, a.frequency(0)), (true, 0x500));
        a.sync(7 * STEP);
        assert_eq!((a.channels[0].on, a.frequency(0)), (true, 0x640));
        a.sync(11 * STEP);
        assert!(!a.channels[0].on);
    }

    #[test]
    fn power() {
        let mut a = with(&[(0xff12, 0xf0), (0xff14, 0x80), (0xff26, 0)]);
        assert_eq!((a.read(0xff26), a.read(0xff12)), (0x70, 0));
        a.write(0xff12, 0xf0, 0);
        assert_eq!(a.read(0xff12), 0, "no writes without power");
    }
}
