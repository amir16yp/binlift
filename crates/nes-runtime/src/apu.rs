//! The sound unit of the 2A03: two pulse channels, a triangle, noise and
//! samples, with their interrupts. Times are in CPU cycles.

use lift_runtime::sound::{Sample, Synth};

const CLOCK: f64 = 1_789_772.7;

const LENGTHS: [u8; 32] = [
    10, 254, 20, 2, 40, 4, 80, 6, 160, 8, 60, 10, 14, 12, 26, 14, 12, 16, 24, 18, 48, 20, 96, 22, 192, 24, 72, 26, 16,
    28, 32, 30,
];
/// Cycles per bit of a sample.
const RATES: [u64; 16] = [428, 380, 340, 320, 286, 254, 226, 214, 190, 160, 142, 128, 106, 84, 72, 54];
const NOISE: [u64; 16] = [4, 8, 16, 32, 64, 96, 128, 160, 202, 254, 380, 508, 762, 1016, 2034, 4068];
/// Waveforms of the pulse channels, first step in the lowest bit.
const DUTY: [u8; 4] = [0b0000_0010, 0b0000_0110, 0b0001_1110, 0b1111_1001];

/// Steps of the frame sequencer: envelopes at each, lengths and sweeps at the
/// second and the last. After that it starts over.
const SHORT: [u64; 5] = [7457, 14913, 22371, 29829, 29830];
const LONG: [u64; 5] = [7457, 14913, 22371, 37281, 37282];

#[derive(Default)]
struct Envelope {
    control: u8,
    start: bool,
    divider: u8,
    decay: u8,
}

impl Envelope {
    fn clock(&mut self) {
        if std::mem::take(&mut self.start) {
            self.decay = 15;
            self.divider = self.control & 15;
        } else if self.divider > 0 {
            self.divider -= 1;
        } else {
            self.divider = self.control & 15;
            if self.decay > 0 {
                self.decay -= 1;
            } else if self.control & 0x20 != 0 {
                self.decay = 15;
            }
        }
    }
    fn volume(&self) -> u8 {
        if self.control & 0x10 != 0 {
            self.control & 15
        } else {
            self.decay
        }
    }
}

#[derive(Default)]
struct Pulse {
    timer: u16,
    phase: u8,
    envelope: Envelope,
    sweep: u8,
    sweep_divider: u8,
    sweep_reload: bool,
}

impl Pulse {
    /// The first channel subtracts one more than the second.
    fn target(&self, first: bool) -> u16 {
        let change = self.timer >> (self.sweep & 7);
        if self.sweep & 8 == 0 {
            self.timer + change
        } else {
            self.timer.saturating_sub(change + first as u16)
        }
    }
    fn muted(&self, first: bool) -> bool {
        self.timer < 8 || self.target(first) > 0x7ff
    }
    fn clock_sweep(&mut self, first: bool) {
        if self.sweep_divider == 0 && self.sweep & 0x80 != 0 && self.sweep & 7 != 0 && !self.muted(first) {
            self.timer = self.target(first);
        }
        if self.sweep_divider == 0 || self.sweep_reload {
            self.sweep_divider = self.sweep >> 4 & 7;
            self.sweep_reload = false;
        } else {
            self.sweep_divider -= 1;
        }
    }
    fn output(&self, first: bool) -> u8 {
        let high = DUTY[(self.envelope.control >> 6) as usize] >> self.phase & 1 != 0;
        if high && !self.muted(first) {
            self.envelope.volume()
        } else {
            0
        }
    }
}

/// The sample channel.
#[derive(Default)]
struct Dmc {
    control: u8,
    address: u8,
    length: u8,
    level: u8,
    /// The sample being played: next address, and bytes to fetch.
    at: u16,
    left: u16,
    fetched: Option<u8>,
    shift: u8,
    bits: u8,
    silent: bool,
    irq: bool,
}

impl Dmc {
    fn rate(&self) -> u64 {
        RATES[(self.control & 15) as usize]
    }
    fn restart(&mut self) {
        self.at = 0xc000 | (self.address as u16) << 6;
        self.left = (self.length as u16) << 4 | 1;
    }
    fn fetch(&mut self, memory: &dyn Fn(u16) -> u8) {
        if self.fetched.is_some() || self.left == 0 {
            return;
        }
        self.fetched = Some(memory(self.at));
        self.at = self.at.wrapping_add(1) | 0x8000;
        self.left -= 1;
        if self.left == 0 {
            if self.control & 0x40 != 0 {
                self.restart();
            } else {
                self.irq |= self.control & 0x80 != 0;
            }
        }
    }
    fn clock(&mut self, memory: &dyn Fn(u16) -> u8) {
        if !self.silent {
            match self.shift & 1 {
                1 if self.level <= 125 => self.level += 2,
                0 if self.level >= 2 => self.level -= 2,
                _ => {}
            }
        }
        self.shift >>= 1;
        self.bits = self.bits.saturating_sub(1);
        if self.bits == 0 {
            self.bits = 8;
            let next = self.fetched.take();
            self.silent = next.is_none();
            self.shift = next.unwrap_or(0);
            self.fetch(memory);
        }
    }
}

const TRIANGLE: usize = 2;
const NOISE_CHANNEL: usize = 3;
const DMC: usize = 4;

pub struct Apu {
    enabled: u8,
    length: [u8; 4],
    halt: [bool; 4],
    /// Start of the current sequence and the next step in it.
    start: u64,
    step: usize,
    long: bool,
    inhibit: bool,
    frame_irq: bool,
    pulses: [Pulse; 2],
    triangle_timer: u16,
    triangle_phase: u8,
    linear: u8,
    linear_control: u8,
    linear_reload: bool,
    noise: Envelope,
    noise_control: u8,
    noise_shift: u16,
    dmc: Dmc,
    /// When the timer of each channel runs out next.
    next: [u64; 5],
    synth: Synth,
}

impl Apu {
    pub fn new() -> Apu {
        Apu {
            enabled: 0,
            length: [0; 4],
            halt: [false; 4],
            start: 0,
            step: 0,
            long: false,
            inhibit: false,
            frame_irq: false,
            pulses: Default::default(),
            triangle_timer: 0,
            triangle_phase: 0,
            linear: 0,
            linear_control: 0,
            linear_reload: false,
            noise: Envelope::default(),
            noise_control: 0,
            noise_shift: 1,
            dmc: Dmc { bits: 8, silent: true, ..Dmc::default() },
            next: [2, 2, 1, 4, 428],
            synth: Synth::new(CLOCK),
        }
    }

    fn steps(&self) -> &'static [u64; 5] {
        if self.long {
            &LONG
        } else {
            &SHORT
        }
    }

    fn quarter_frame(&mut self) {
        self.pulses.iter_mut().for_each(|p| p.envelope.clock());
        self.noise.clock();
        if self.linear_reload {
            self.linear = self.linear_control & 0x7f;
        } else {
            self.linear = self.linear.saturating_sub(1);
        }
        self.linear_reload &= self.linear_control & 0x80 != 0;
    }

    fn half_frame(&mut self) {
        for (l, halt) in self.length.iter_mut().zip(self.halt) {
            if !halt {
                *l = l.saturating_sub(1);
            }
        }
        for (n, p) in self.pulses.iter_mut().enumerate() {
            p.clock_sweep(n == 0);
        }
    }

    fn sequence(&mut self) {
        if self.step == 4 {
            self.start += self.steps()[4];
            self.step = 0;
            return;
        }
        self.quarter_frame();
        if self.step & 1 != 0 {
            self.half_frame();
        }
        self.frame_irq |= self.step == 3 && !self.long && !self.inhibit;
        self.step += 1;
    }

    /// The timer of a channel ran out. Returns its period.
    fn clock(&mut self, channel: usize, memory: &dyn Fn(u16) -> u8) -> u64 {
        match channel {
            0 | 1 => {
                let p = &mut self.pulses[channel];
                p.phase = (p.phase + 1) & 7;
                (p.timer as u64 + 1) * 2
            }
            TRIANGLE => {
                // Periods this short are used to silence the channel. They
                // cannot be heard, so hold the level instead.
                if self.length[TRIANGLE] > 0 && self.linear > 0 && self.triangle_timer >= 2 {
                    self.triangle_phase = (self.triangle_phase + 1) & 31;
                }
                self.triangle_timer as u64 + 1
            }
            NOISE_CHANNEL => {
                let tap = if self.noise_control & 0x80 != 0 { 6 } else { 1 };
                let s = self.noise_shift;
                self.noise_shift = s >> 1 | ((s ^ s >> tap) & 1) << 14;
                NOISE[(self.noise_control & 15) as usize]
            }
            _ => {
                self.dmc.clock(memory);
                self.dmc.rate()
            }
        }
    }

    fn update(&mut self, at: u64) {
        let pulse = |n: usize| if self.length[n] > 0 { self.pulses[n].output(n == 0) } else { 0 };
        let pulses = (pulse(0) + pulse(1)) as f32;
        let t = self.triangle_phase;
        let triangle = if t < 16 { 15 - t } else { t - 16 } as f32;
        let loud = self.length[NOISE_CHANNEL] > 0 && self.noise_shift & 1 == 0;
        let noise = if loud { self.noise.volume() } else { 0 } as f32;
        // The channels load each other; these are the NESdev wiki's formulas,
        // written so that silence needs no special case.
        let a = 95.88 * pulses / (8128.0 + 100.0 * pulses);
        let sum = triangle / 8227.0 + noise / 12241.0 + self.dmc.level as f32 / 22638.0;
        let b = 159.79 * sum / (1.0 + 100.0 * sum);
        self.synth.set(at, [a + b; 2]);
    }

    /// `memory` reads the cartridge.
    pub fn sync(&mut self, now: u64, memory: &dyn Fn(u16) -> u8) {
        loop {
            let frame = self.start + self.steps()[self.step];
            let at = self.next.into_iter().fold(frame, u64::min);
            if at > now {
                return;
            }
            for n in 0..5 {
                if self.next[n] == at {
                    self.next[n] += self.clock(n, memory);
                }
            }
            if frame == at {
                self.sequence();
            }
            self.update(at);
        }
    }

    pub fn next_event(&self) -> u64 {
        let frame = if self.long || self.inhibit || self.frame_irq || self.step == 4 {
            u64::MAX
        } else {
            self.start + SHORT[3]
        };
        // The interrupt comes with the last fetch, and those happen each time
        // eight bits have been played.
        let d = &self.dmc;
        let sample = if d.control & 0xc0 == 0x80 && d.left > 0 {
            self.next[DMC] + (d.bits as u64 - 1 + 8 * (d.left as u64 - 1)) * d.rate()
        } else {
            u64::MAX
        };
        frame.min(sample)
    }

    pub fn irq(&self) -> bool {
        self.frame_irq || self.dmc.irq
    }

    pub fn read_status(&mut self) -> u8 {
        let playing = (0..4).filter(|&n| self.length[n] > 0).fold(0, |v, n| v | 1 << n);
        let v = playing | ((self.dmc.left > 0) as u8) << 4 | (self.frame_irq as u8) << 6 | (self.dmc.irq as u8) << 7;
        self.frame_irq = false;
        v
    }

    /// Call [`Apu::sync`] first.
    pub fn write(&mut self, a: u16, v: u8, now: u64, memory: &dyn Fn(u16) -> u8) {
        let channel = (a as usize & 15) / 4;
        match a {
            0x4000 | 0x4004 => {
                self.pulses[channel].envelope.control = v;
                self.halt[channel] = v & 0x20 != 0;
            }
            0x4001 | 0x4005 => {
                self.pulses[channel].sweep = v;
                self.pulses[channel].sweep_reload = true;
            }
            0x4002 | 0x4006 => {
                let p = &mut self.pulses[channel];
                p.timer = p.timer & 0x700 | v as u16;
            }
            0x4003 | 0x4007 => {
                let p = &mut self.pulses[channel];
                p.timer = p.timer & 0xff | (v as u16 & 7) << 8;
                p.phase = 0;
                p.envelope.start = true;
            }
            0x4008 => {
                self.linear_control = v;
                self.halt[TRIANGLE] = v & 0x80 != 0;
            }
            0x400a => self.triangle_timer = self.triangle_timer & 0x700 | v as u16,
            0x400b => {
                self.triangle_timer = self.triangle_timer & 0xff | (v as u16 & 7) << 8;
                self.linear_reload = true;
            }
            0x400c => {
                self.noise.control = v;
                self.halt[NOISE_CHANNEL] = v & 0x20 != 0;
            }
            0x400e => self.noise_control = v,
            0x400f => self.noise.start = true,
            0x4010 => {
                self.dmc.control = v;
                self.dmc.irq &= v & 0x80 != 0;
            }
            0x4011 => self.dmc.level = v & 0x7f,
            0x4012 => self.dmc.address = v,
            0x4013 => self.dmc.length = v,
            0x4015 => {
                self.enabled = v;
                for n in 0..4 {
                    if v >> n & 1 == 0 {
                        self.length[n] = 0;
                    }
                }
                self.dmc.irq = false;
                if v & 0x10 == 0 {
                    self.dmc.left = 0;
                } else if self.dmc.left == 0 {
                    self.dmc.restart();
                    self.dmc.fetch(memory);
                }
            }
            0x4017 => {
                self.long = v & 0x80 != 0;
                self.inhibit = v & 0x40 != 0;
                self.frame_irq &= !self.inhibit;
                (self.start, self.step) = (now, 0);
                if self.long {
                    self.quarter_frame();
                    self.half_frame();
                }
            }
            _ => {}
        }
        if matches!(a, 0x4003 | 0x4007 | 0x400b | 0x400f) && self.enabled >> channel & 1 != 0 {
            self.length[channel] = LENGTHS[v as usize >> 3];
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

    const NOTHING: &dyn Fn(u16) -> u8 = &|_| 0;

    fn with(writes: &[(u16, u8)]) -> Apu {
        let mut a = Apu::new();
        a.write(0x4017, 0x40, 0, NOTHING);
        for &(r, v) in writes {
            a.write(r, v, 0, NOTHING);
        }
        a
    }

    /// Cycles from one rise of a value to the next, once it has settled.
    fn period(a: &mut Apu, value: impl Fn(&Apu) -> u8) -> u64 {
        let mut rises = vec![];
        for now in 1..40_000 {
            let before = value(a);
            a.sync(now, NOTHING);
            if before == 0 && value(a) != 0 {
                rises.push(now);
            }
        }
        rises[2] - rises[1]
    }

    #[test]
    fn pitches() {
        let mut a = with(&[(0x4015, 1), (0x4000, 0xbf), (0x4002, 0xfd), (0x4003, 0)]);
        assert_eq!(period(&mut a, |a| a.pulses[0].output(true)), 16 * 254, "440 Hz");
        let mut a = with(&[(0x4015, 4), (0x4008, 0xff), (0x400a, 0x7e), (0x400b, 0)]);
        assert_eq!(period(&mut a, |a| (a.triangle_phase >= 16) as u8), 32 * 127);
        // The short noise sequence repeats after 93 steps.
        let mut a = with(&[(0x4015, 8), (0x400e, 0x80)]);
        a.sync(4000, NOTHING);
        let first = a.noise_shift;
        a.sync(4000 + 93 * 4, NOTHING);
        assert_eq!(a.noise_shift, first);
    }

    #[test]
    fn envelopes_and_lengths() {
        let mut a = with(&[(0x4015, 1), (0x4000, 0x01), (0x4002, 0xff), (0x4003, 3 << 3)]);
        a.sync(SHORT[0], NOTHING);
        assert_eq!((a.pulses[0].envelope.volume(), a.length[0]), (15, 2));
        a.sync(SHORT[2], NOTHING);
        assert_eq!((a.pulses[0].envelope.volume(), a.length[0]), (14, 1));
        a.sync(SHORT[3], NOTHING);
        assert_eq!(a.read_status(), 0, "the note is over, and no interrupt");
    }

    #[test]
    fn sweep() {
        let mut a = with(&[(0x4015, 1), (0x4000, 0xbf), (0x4001, 0x81), (0x4002, 0), (0x4003, 1)]);
        a.sync(SHORT[1], NOTHING);
        assert_eq!(a.pulses[0].timer, 0x180);
        a.sync(3 * SHORT[4], NOTHING);
        assert!(a.pulses[0].muted(true), "left the range");
        assert_eq!(with(&[(0x4001, 0x89), (0x4002, 0x80)]).pulses[0].target(true), 0x3f);
        assert_eq!(with(&[(0x4005, 0x89), (0x4006, 0x80)]).pulses[1].target(false), 0x40);
    }

    #[test]
    fn samples() {
        let memory: &dyn Fn(u16) -> u8 = &|a| if a == 0xc040 { 0xff } else { 0 };
        let mut a = Apu::new();
        for (r, v) in [(0x4017, 0x40), (0x4010, 0x8f), (0x4011, 0x20), (0x4012, 1), (0x4013, 1), (0x4015, 0x10)] {
            a.write(r, v, 0, memory);
        }
        let end = a.next_event();
        a.sync(end - 1, memory);
        assert!(!a.irq());
        assert_eq!(a.read_status(), 0x10);
        a.sync(end, memory);
        assert!(a.irq());
        assert_eq!(a.read_status(), 0x80);
        // Up eight times with the first byte, then down to the bottom.
        assert_eq!(a.dmc.level, 0);
        // 17 bytes: the first is fetched at once, the others follow.
        assert_eq!(end, 428 + (7 + 15 * 8) * 54);
        assert_eq!(a.next_event(), u64::MAX);
    }

    #[test]
    fn frame_interrupt() {
        let mut a = Apu::new();
        a.write(0x4017, 0, 100, NOTHING);
        assert_eq!(a.next_event(), 100 + 29829);
        a.sync(a.next_event(), NOTHING);
        assert!(a.irq());
        assert_eq!(a.read_status(), 0x40);
        assert!(!a.irq());
        a.sync(100 + 29830, NOTHING);
        assert_eq!(a.next_event(), 100 + 29830 + 29829);
    }
}
