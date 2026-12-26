//! The YM2612: six channels of four-operator FM, one of which can play
//! samples instead, and two timers. Times are master clocks.
//!
//! Sine and envelope are computed rather than taken from the chip's tables.
//! Not modelled: SSG-EG envelopes and the CSM mode. Vibrato depth is
//! approximate.

use lift_runtime::sound::{Sample, Synth};
use std::f64::consts::PI;

/// Master clocks per sample of the chip.
const PERIOD: u64 = 7 * 144;
/// Envelope attenuation that is silent.
const SILENT: u32 = 1023;

#[derive(Clone, Copy, PartialEq, Default)]
enum Stage {
    Attack,
    Decay,
    Sustain,
    #[default]
    Release,
}

#[derive(Clone, Copy)]
struct Operator {
    detune: u8,
    multiple: u8,
    total: u8,
    key_scale: u8,
    attack: u8,
    decay: u8,
    sustain: u8,
    level: u8,
    release: u8,
    tremolo: bool,
    phase: u32,
    envelope: u32,
    stage: Stage,
    on: bool,
}

impl Default for Operator {
    fn default() -> Self {
        Operator {
            detune: 0,
            multiple: 0,
            total: 127,
            key_scale: 0,
            attack: 0,
            decay: 0,
            sustain: 0,
            level: 0,
            release: 15,
            tremolo: false,
            phase: 0,
            envelope: SILENT,
            stage: Stage::Release,
            on: false,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Channel {
    operators: [Operator; 4],
    /// Block and frequency number.
    frequency: u16,
    algorithm: u8,
    feedback: u8,
    left: bool,
    right: bool,
    ams: u8,
    fms: u8,
    /// The last outputs of the first operator, which feed back.
    last: [i32; 2],
}

#[derive(Clone, Copy, Default)]
struct Timer {
    period: u32,
    count: u32,
    running: bool,
    flags: bool,
    overflowed: bool,
}

impl Timer {
    fn tick(&mut self) {
        if !self.running {
            return;
        }
        self.count += 1;
        if self.count >= self.period {
            self.count = 0;
            self.overflowed |= self.flags;
        }
    }

    fn control(&mut self, load: bool, flags: bool, reset: bool) {
        if load && !self.running {
            self.count = 0;
        }
        self.running = load;
        self.flags = flags;
        self.overflowed &= !reset;
    }
}

pub struct Ym2612 {
    channels: [Channel; 6],
    address: [u8; 2],
    /// Frequencies of the first three operators of channel 3 in its special mode.
    special: [u16; 3],
    special_mode: bool,
    /// The high bytes of frequencies wait for the low ones.
    high: [u8; 2],
    dac: u8,
    dac_on: bool,
    timers: [Timer; 2],
    timer_a: u16,
    lfo: Option<u8>,
    lfo_count: u32,
    lfo_step: u32,
    env_clock: u8,
    env_count: u32,
    /// The time of the next sample.
    next: u64,
    synth: Synth,
    sine: Vec<i32>,
    amplitude: Vec<f32>,
}

/// How far detune 1 to 3 moves the phase step, by key code.
#[rustfmt::skip]
const DETUNE: [[u8; 32]; 3] = [
    [0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 3, 3, 3, 4, 4, 4, 5, 5, 6, 6, 7, 8, 8, 8, 8],
    [1, 1, 1, 1, 2, 2, 2, 2, 2, 3, 3, 3, 4, 4, 4, 5, 5, 6, 6, 7, 8, 8, 9, 10, 11, 12, 13, 14, 16, 16, 16, 16],
    [2, 2, 2, 2, 2, 3, 3, 3, 4, 4, 4, 5, 5, 6, 6, 7, 8, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 20, 22, 22, 22, 22],
];

/// Samples per step of the slow oscillator's 128-step cycle.
const LFO_PERIODS: [u32; 8] = [108, 77, 71, 67, 62, 44, 8, 5];
/// Vibrato depths in cents.
const VIBRATO: [f32; 8] = [0.0, 3.4, 6.7, 10.0, 14.0, 20.0, 40.0, 80.0];

/// How much the envelope moves at a rate, on the given step of eight.
fn increment(rate: u32, step: u32) -> u32 {
    const SLOW: [[u8; 8]; 4] =
        [[0, 1, 0, 1, 0, 1, 0, 1], [0, 1, 0, 1, 1, 1, 0, 1], [0, 1, 1, 1, 0, 1, 1, 1], [0, 1, 1, 1, 1, 1, 1, 1]];
    const FAST: [[u8; 8]; 4] =
        [[1, 1, 1, 1, 1, 1, 1, 1], [1, 1, 1, 2, 1, 1, 1, 2], [1, 2, 1, 2, 1, 2, 1, 2], [1, 2, 2, 2, 1, 2, 2, 2]];
    let step = step as usize & 7;
    match rate {
        0 | 1 => 0,
        2..48 => SLOW[rate as usize & 3][step] as u32,
        48..60 => (FAST[rate as usize & 3][step] as u32) << ((rate - 48) / 4),
        _ => 8,
    }
}

fn key_code(frequency: u16) -> u32 {
    let block = (frequency >> 11 & 7) as u32;
    let bit = |n: u16| frequency >> n & 1 != 0;
    let (f11, f10, f9, f8) = (bit(10), bit(9), bit(8), bit(7));
    let low = f11 && (f10 || f9 || f8) || !f11 && f10 && f9 && f8;
    block << 2 | (f11 as u32) << 1 | low as u32
}

impl Operator {
    fn key(&mut self, on: bool, code: u32) {
        if on && !self.on {
            self.phase = 0;
            self.stage = Stage::Attack;
            // The fastest attacks are instant.
            if self.rate(self.attack * 2, code) >= 62 {
                self.envelope = 0;
                self.stage = Stage::Decay;
            }
        } else if !on && self.on {
            self.stage = Stage::Release;
        }
        self.on = on;
    }

    fn rate(&self, base: u8, code: u32) -> u32 {
        if base == 0 {
            0
        } else {
            (base as u32 + (code >> (3 - self.key_scale))).min(63)
        }
    }

    fn envelope(&mut self, code: u32, count: u32) {
        let sustain = if self.level == 15 { 31 * 32 } else { self.level as u32 * 32 };
        if self.stage == Stage::Decay && self.envelope >= sustain {
            self.stage = Stage::Sustain;
        }
        let base = match self.stage {
            Stage::Attack => self.attack * 2,
            Stage::Decay => self.decay * 2,
            Stage::Sustain => self.sustain * 2,
            Stage::Release => self.release * 4 + 2,
        };
        let rate = self.rate(base, code);
        let shift = 11u32.saturating_sub(rate >> 2);
        if count & ((1 << shift) - 1) != 0 {
            return;
        }
        let step = increment(rate, count >> shift);
        if self.stage == Stage::Attack {
            if step > 0 {
                let left = !(self.envelope as i32);
                self.envelope = (self.envelope as i32 + ((left * step as i32) >> 4)).max(0) as u32;
            }
            if self.envelope == 0 {
                self.stage = Stage::Decay;
            }
        } else {
            self.envelope = (self.envelope + step).min(SILENT);
        }
    }

    fn advance(&mut self, frequency: u16, vibrato: f32) {
        let block = (frequency >> 11 & 7) as u32;
        let number = ((frequency & 0x7ff) as f32 * (1.0 + vibrato)) as u32;
        let mut step = (number << block) >> 1;
        if self.detune & 3 != 0 {
            let d = DETUNE[(self.detune as usize & 3) - 1][key_code(frequency) as usize] as u32;
            step = if self.detune & 4 != 0 { step.wrapping_sub(d) } else { step + d };
        }
        step &= 0x1_ffff;
        step = match self.multiple {
            0 => step >> 1,
            m => step * m as u32,
        };
        self.phase = self.phase.wrapping_add(step) & 0xf_ffff;
    }
}

impl Ym2612 {
    pub fn new(clock: u64) -> Ym2612 {
        let channel = Channel { left: true, right: true, ..Channel::default() };
        Ym2612 {
            channels: [channel; 6],
            address: [0; 2],
            special: [0; 3],
            special_mode: false,
            high: [0; 2],
            dac: 0x80,
            dac_on: false,
            timers: [Timer::default(); 2],
            timer_a: 0,
            lfo: None,
            lfo_count: 0,
            lfo_step: 0,
            env_clock: 0,
            env_count: 0,
            next: PERIOD,
            synth: Synth::new(clock as f64),
            sine: (0..1024).map(|n| (((n as f64 + 0.5) * PI / 512.0).sin() * 8191.0) as i32).collect(),
            // Steps of 96/1024 dB.
            amplitude: (0..1024).map(|n| 10f64.powf(-(n as f64) * 0.09375 / 20.0) as f32).collect(),
        }
    }

    pub fn reset(&mut self) {
        for c in &mut self.channels {
            *c = Channel { left: true, right: true, ..Channel::default() };
        }
        self.timers = [Timer::default(); 2];
        self.dac_on = false;
        self.lfo = None;
    }

    /// The busy flag is never seen; the timer flags are.
    pub fn status(&mut self, now: u64) -> u8 {
        self.run(now);
        self.timers[0].overflowed as u8 | (self.timers[1].overflowed as u8) << 1
    }

    /// Ports 0 and 2 take a register number, 1 and 3 its value.
    pub fn write(&mut self, port: u8, v: u8, now: u64) {
        let part = (port >> 1 & 1) as usize;
        if port & 1 == 0 {
            self.address[part] = v;
            return;
        }
        self.run(now);
        let register = self.address[part];
        match register {
            0x00..=0x2f if part == 0 => self.global(register, v),
            0x30..=0x9f => {
                let channel = (register & 3) as usize;
                if channel == 3 {
                    return;
                }
                // The registers list the operators as 1, 3, 2, 4.
                let operator = [0, 2, 1, 3][(register >> 2 & 3) as usize];
                let o = &mut self.channels[channel + 3 * part].operators[operator];
                match register >> 4 {
                    3 => (o.detune, o.multiple) = (v >> 4 & 7, v & 15),
                    4 => o.total = v & 127,
                    5 => (o.key_scale, o.attack) = (v >> 6, v & 31),
                    6 => (o.tremolo, o.decay) = (v & 0x80 != 0, v & 31),
                    7 => o.sustain = v & 31,
                    8 => (o.level, o.release) = (v >> 4, v & 15),
                    _ => {}
                }
            }
            0xa0..=0xb7 => {
                let channel = (register & 3) as usize;
                if channel == 3 {
                    return;
                }
                let c = &mut self.channels[channel + 3 * part];
                match register & 0xfc {
                    0xa0 => c.frequency = (self.high[0] as u16 & 0x3f) << 8 | v as u16,
                    0xa4 => self.high[0] = v,
                    // In the order of the registers: operators 3, 1, 2.
                    0xa8 => self.special[[2, 0, 1][channel]] = (self.high[1] as u16 & 0x3f) << 8 | v as u16,
                    0xac => self.high[1] = v,
                    0xb0 => (c.feedback, c.algorithm) = (v >> 3 & 7, v & 7),
                    _ => (c.left, c.right, c.ams, c.fms) = (v & 0x80 != 0, v & 0x40 != 0, v >> 4 & 3, v & 7),
                }
            }
            _ => {}
        }
    }

    fn global(&mut self, register: u8, v: u8) {
        match register {
            0x22 => self.lfo = (v & 8 != 0).then_some(v & 7),
            0x24 => self.timer_a = self.timer_a & 3 | (v as u16) << 2,
            0x25 => self.timer_a = self.timer_a & !3 | v as u16 & 3,
            0x26 => self.timers[1].period = (256 - v as u32) * 16,
            0x27 => {
                self.special_mode = v & 0xc0 != 0;
                self.timers[0].period = 1024 - self.timer_a as u32;
                self.timers[0].control(v & 1 != 0, v & 4 != 0, v & 0x10 != 0);
                self.timers[1].control(v & 2 != 0, v & 8 != 0, v & 0x20 != 0);
            }
            0x28 => {
                let channel = (v & 3) as usize;
                if channel == 3 {
                    return;
                }
                let c = &mut self.channels[channel + if v & 4 != 0 { 3 } else { 0 }];
                let code = key_code(c.frequency);
                for (n, o) in c.operators.iter_mut().enumerate() {
                    o.key(v & 0x10 << n != 0, code);
                }
            }
            0x2a => self.dac = v,
            0x2b => self.dac_on = v & 0x80 != 0,
            _ => {}
        }
    }

    /// Produce the sample of one channel.
    fn channel(&mut self, n: usize, tremolo: u32, wave: f32) -> i32 {
        let c = &mut self.channels[n];
        let mut frequencies = [c.frequency; 4];
        if n == 2 && self.special_mode {
            frequencies[..3].copy_from_slice(&self.special);
        }
        let shake = match self.lfo {
            Some(_) if c.fms != 0 => wave * (2f32.powf(VIBRATO[c.fms as usize] / 1200.0) - 1.0),
            _ => 0.0,
        };
        let depth = [8, 3, 1, 0][c.ams as usize];
        let (sine, amplitude) = (&self.sine, &self.amplitude);
        let run = |o: &mut Operator, frequency: u16, modulation: i32| {
            let shaking = if o.tremolo { tremolo >> depth } else { 0 };
            let level = (o.envelope + (o.total as u32) * 8 + shaking).min(SILENT);
            let at = ((o.phase >> 10) as i32 + modulation) & 1023;
            o.advance(frequency, shake);
            if level >= SILENT {
                0
            } else {
                (sine[at as usize] as f32 * amplitude[level as usize]) as i32
            }
        };
        let [o1, o2, o3, o4] = &mut c.operators;
        let feedback = if c.feedback == 0 { 0 } else { (c.last[0] + c.last[1]) >> (10 - c.feedback) };
        let a = run(o1, frequencies[0], feedback);
        c.last = [a, c.last[0]];
        let [f2, f3, f4] = [frequencies[1], frequencies[2], frequencies[3]];
        let out = match c.algorithm {
            0 => {
                let b = run(o2, f2, a >> 1);
                let x = run(o3, f3, b >> 1);
                run(o4, f4, x >> 1)
            }
            1 => {
                let b = run(o2, f2, 0);
                let x = run(o3, f3, (a + b) >> 1);
                run(o4, f4, x >> 1)
            }
            2 => {
                let b = run(o2, f2, 0);
                let x = run(o3, f3, b >> 1);
                run(o4, f4, (a + x) >> 1)
            }
            3 => {
                let b = run(o2, f2, a >> 1);
                let x = run(o3, f3, 0);
                run(o4, f4, (b + x) >> 1)
            }
            4 => {
                let b = run(o2, f2, a >> 1);
                let x = run(o3, f3, 0);
                b + run(o4, f4, x >> 1)
            }
            5 => run(o2, f2, a >> 1) + run(o3, f3, a >> 1) + run(o4, f4, a >> 1),
            6 => run(o2, f2, a >> 1) + run(o3, f3, 0) + run(o4, f4, 0),
            _ => a + run(o2, f2, 0) + run(o3, f3, 0) + run(o4, f4, 0),
        };
        out.clamp(-8192, 8191)
    }

    fn sample(&mut self) {
        for t in &mut self.timers {
            t.tick();
        }
        if let Some(rate) = self.lfo {
            self.lfo_count += 1;
            if self.lfo_count >= LFO_PERIODS[rate as usize] {
                self.lfo_count = 0;
                self.lfo_step = (self.lfo_step + 1) & 127;
            }
        } else {
            self.lfo_step = 0;
        }
        self.env_clock += 1;
        if self.env_clock == 3 {
            self.env_clock = 0;
            self.env_count = self.env_count.wrapping_add(1);
            for c in &mut self.channels {
                let code = key_code(c.frequency);
                for o in &mut c.operators {
                    o.envelope(code, self.env_count);
                }
            }
        }
        // A triangle for tremolo, a sine for vibrato.
        let step = self.lfo_step;
        let tremolo = if self.lfo.is_none() { 0 } else { (if step < 64 { 63 - step } else { step - 64 }) * 2 };
        let wave = (step as f32 * std::f32::consts::PI / 64.0).sin();
        let mut sum = [0i32; 2];
        for n in 0..6 {
            let mut v = self.channel(n, tremolo, wave);
            if n == 5 && self.dac_on {
                v = (self.dac as i32 - 128) << 6;
            }
            let c = &self.channels[n];
            if c.left {
                sum[0] += v;
            }
            if c.right {
                sum[1] += v;
            }
        }
        self.synth.set(self.next, sum.map(|v| v as f32 / (8192.0 * 4.0)));
    }

    fn run(&mut self, now: u64) {
        while self.next <= now {
            self.sample();
            self.next += PERIOD;
        }
    }

    pub fn take_sound(&mut self, now: u64, out: &mut Vec<Sample>) {
        self.run(now);
        self.synth.take(now, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(y: &mut Ym2612, register: u8, v: u8) {
        y.write(0, register, 0);
        y.write(1, v, 0);
    }

    #[test]
    fn a_tone_and_the_timers() {
        let clock = 53_693_175;
        let mut y = Ym2612::new(clock);
        // Channel 1: only the fourth operator, at once and forever.
        for (register, v) in [(0xb0, 7), (0x3c, 1), (0x4c, 0), (0x5c, 31), (0x8c, 0x0f), (0xa4, 0x24), (0xa0, 0x3b)] {
            set(&mut y, register, v);
        }
        set(&mut y, 0x28, 0x80);
        let mut out = vec![];
        y.take_sound(clock / 2, &mut out);
        // Frequency 1083 in block 4 is 440 Hz.
        let ups = out[out.len() - 12_000..].windows(2).filter(|w| w[0][0] < 0 && w[1][0] >= 0).count();
        assert!((108..=112).contains(&ups), "{ups}");

        set(&mut y, 0x26, 0xff);
        set(&mut y, 0x27, 0x0a);
        assert_eq!(y.status(clock / 2 + 100), 0);
        assert_eq!(y.status(clock / 2 + 20 * PERIOD), 2);
    }
}
