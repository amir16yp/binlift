//! The sound generator, which is part of the CPU chip: six channels that play
//! a waveform of 32 samples, two of which can make noise.

use lift_runtime::sound::{Sample, Synth};

/// CPU clocks per second.
pub const CLOCK: f64 = 7_159_090.0;
/// The generator runs at half the speed.
const DIVIDER: u64 = 2;
/// Waveforms repeating faster than this (in CPU clocks per sample) cannot be
/// heard, and are replaced by their average.
const INAUDIBLE: u64 = 12;

#[derive(Clone, Copy)]
struct Channel {
    frequency: u16,
    control: u8,
    balance: u8,
    wave: [u8; 32],
    at: usize,
    direct: u8,
    noise: u8,
    lfsr: u32,
    noise_out: bool,
    next: u64,
    next_noise: u64,
}

impl Channel {
    fn on(&self) -> bool {
        self.control & 0x80 != 0
    }
    fn is_direct(&self) -> bool {
        self.control & 0x40 != 0
    }
    fn noise_period(&self) -> u64 {
        // The registers hold the frequency inverted; 0 is the lowest.
        (!self.noise & 31).max(1) as u64 * 64 * DIVIDER
    }
}

pub struct Sound {
    channels: [Channel; 6],
    select: usize,
    balance: u8,
    lfo_frequency: u8,
    lfo_control: u8,
    synth: Synth,
}

/// One step of attenuation is 1.5 dB.
fn gain(steps: u32) -> f32 {
    if steps >= 31 {
        0.0
    } else {
        10f32.powf(-0.075 * steps as f32)
    }
}

impl Sound {
    pub fn new() -> Sound {
        let channel = Channel {
            frequency: 0,
            control: 0,
            balance: 0,
            wave: [0; 32],
            at: 0,
            direct: 0,
            noise: 0,
            lfsr: 1,
            noise_out: false,
            next: 0,
            next_noise: 0,
        };
        Sound {
            channels: [channel; 6],
            select: 0,
            balance: 0,
            lfo_frequency: 0,
            lfo_control: 0,
            synth: Synth::new(CLOCK),
        }
    }

    /// The second channel modulates the first.
    fn lfo(&self) -> bool {
        self.lfo_control & 3 != 0
    }

    /// CPU clocks per sample of the waveform.
    fn period(&self, n: usize) -> u64 {
        let c = &self.channels[n];
        let mut f = c.frequency as i32;
        if n == 0 && self.lfo() {
            let m = &self.channels[1];
            f += (m.wave[m.at] as i32 - 16) << ((self.lfo_control as i32 & 3) * 2 - 2);
        }
        let mut period = if f & 0xfff == 0 { 0x1000 } else { f as u64 & 0xfff };
        if n == 1 && self.lfo() {
            period *= self.lfo_frequency.max(1) as u64;
        }
        period * DIVIDER
    }

    fn sample(&self, n: usize) -> f32 {
        let c = &self.channels[n];
        let v = if c.is_direct() {
            c.direct as f32
        } else if n >= 4 && c.noise & 0x80 != 0 {
            c.noise_out as u8 as f32 * 31.0
        } else if self.period(n) < INAUDIBLE {
            c.wave.iter().map(|&v| v as f32).sum::<f32>() / 32.0
        } else {
            c.wave[c.at] as f32
        };
        (v - 15.5) / 15.5
    }

    fn update(&mut self, at: u64) {
        let mut level = [0.0; 2];
        for n in 0..6 {
            let c = &self.channels[n];
            if !c.on() || n == 1 && self.lfo() {
                continue;
            }
            let v = self.sample(n);
            for (side, level) in level.iter_mut().enumerate() {
                let part = |b: u8| 15 - (if side == 0 { b >> 4 } else { b & 15 }) as u32;
                let steps = 31 - (c.control as u32 & 31) + 2 * part(c.balance) + 2 * part(self.balance);
                *level += v * gain(steps) / 6.0;
            }
        }
        self.synth.set(at, level);
    }

    pub fn sync(&mut self, now: u64) {
        loop {
            // The next step of any channel that plays.
            let mut best: Option<(u64, usize, bool)> = None;
            for (n, c) in self.channels.iter().enumerate() {
                if !c.on() || c.is_direct() {
                    continue;
                }
                let noise = n >= 4 && c.noise & 0x80 != 0;
                let at = if noise { c.next_noise } else { c.next };
                if (noise || self.period(n) >= INAUDIBLE) && best.is_none_or(|b| at < b.0) {
                    best = Some((at, n, noise));
                }
            }
            let Some((at, n, noise)) = best.filter(|b| b.0 <= now) else { return };
            let period = self.period(n);
            let c = &mut self.channels[n];
            if noise {
                let v = c.lfsr;
                c.noise_out = v & 1 != 0;
                c.lfsr = v >> 1 | ((v ^ v >> 1 ^ v >> 11 ^ v >> 12 ^ v >> 17) & 1) << 17;
                c.next_noise += c.noise_period();
            } else {
                c.at = (c.at + 1) % 32;
                c.next += period;
            }
            self.update(at);
        }
    }

    pub fn write(&mut self, register: u16, v: u8, now: u64) {
        self.sync(now);
        let period = self.period(self.select.min(5));
        let selected = self.channels.get_mut(self.select);
        match (register & 15, selected) {
            (0, _) => self.select = v as usize & 7,
            (1, _) => self.balance = v,
            (8, _) => self.lfo_frequency = v,
            (9, _) => {
                self.lfo_control = v;
                if v & 0x80 != 0 {
                    self.channels[1].at = 0;
                    self.channels[1].next = now;
                }
            }
            (2, Some(c)) => c.frequency = c.frequency & 0xf00 | v as u16,
            (3, Some(c)) => c.frequency = c.frequency & 0xff | (v as u16 & 15) << 8,
            (4, Some(c)) => {
                if c.is_direct() && v & 0x40 == 0 {
                    c.at = 0;
                }
                if !c.on() && v & 0x80 != 0 {
                    c.next = now + period;
                    c.next_noise = now + c.noise_period();
                }
                c.control = v;
                // It did not advance while samples were written directly.
                c.next = c.next.max(now);
                c.next_noise = c.next_noise.max(now);
            }
            (5, Some(c)) => c.balance = v,
            (6, Some(c)) => {
                if c.is_direct() {
                    c.direct = v & 31;
                } else if !c.on() {
                    c.wave[c.at] = v & 31;
                    c.at = (c.at + 1) % 32;
                }
            }
            (7, Some(c)) => {
                c.noise = v;
                c.next_noise = c.next_noise.max(now);
            }
            _ => {}
        }
        // Channels that could not be heard have fallen behind.
        for c in &mut self.channels {
            c.next = c.next.max(now);
        }
        self.update(now);
    }

    pub fn take(&mut self, now: u64, out: &mut Vec<Sample>) {
        self.sync(now);
        self.synth.take(now, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plays_a_waveform_at_the_right_speed() {
        let mut s = Sound::new();
        for (r, v) in [(0, 2), (1, 0xff), (2, 100), (3, 0), (5, 0xf0)] {
            s.write(r, v, 0);
        }
        for n in 0..32 {
            s.write(6, if n < 16 { 0 } else { 31 }, 0);
        }
        s.write(4, 0x9f, 0);
        let mut starts = vec![];
        for now in 0..30_000 {
            let before = s.channels[2].at;
            s.sync(now);
            if before == 31 && s.channels[2].at == 0 {
                starts.push(now);
            }
        }
        assert_eq!(starts[..3], [6400, 12800, 19200]);
        // Writing to a channel that plays has no effect.
        s.write(6, 9, 30_000);
        assert!(s.channels[2].wave.iter().all(|v| *v != 9));
        let mut out = vec![];
        s.take(300_000, &mut out);
        // The lowest setting of the balance is 45 dB down, not silent.
        assert!(out.iter().any(|s| s[0] > 1000) && out.iter().all(|s| s[1].abs() < 100), "left only");
    }

    #[test]
    fn attenuation() {
        assert_eq!(gain(0), 1.0);
        assert!((gain(4) - 0.501).abs() < 0.001, "6 dB");
        assert_eq!(gain(31), 0.0);
    }
}
