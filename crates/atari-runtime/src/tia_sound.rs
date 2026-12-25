//! The two sound channels of the TIA, in the 2600 and the 7800.
//!
//! Each channel is a five-bit and a four-bit shift register behind a frequency
//! divider. Modelling the registers themselves gives all sixteen waveforms,
//! and what happens when a program switches between them.

use crate::tia::LINE;
use lift_runtime::sound::{Sample, Synth};

/// Colour clocks per second.
pub const CLOCK: f64 = 3_579_545.0;
/// Colour clocks of each line at which the channels advance.
const TICKS: [u64; 2] = [37, 149];

#[derive(Default)]
struct Channel {
    control: u8,
    frequency: u8,
    volume: u8,
    divider: u8,
    enabled: bool,
    noise: u8,
    noise_bit: bool,
    noise_feedback: bool,
    pulse: u8,
    pulse_hold: bool,
}

impl Channel {
    fn tick(&mut self) {
        let (p, n, c) = (self.pulse, self.noise, self.control);
        if self.enabled {
            self.noise_bit = n & 1 != 0;
            self.pulse_hold = match c & 3 {
                0 | 1 => false,
                2 => n & 0x1e != 2,
                _ => !self.noise_bit,
            };
            self.noise_feedback = if c & 3 == 0 {
                (p ^ n) & 1 != 0 || n == 0 && p == 0x0a || c & 0x0c == 0
            } else {
                (n >> 2 ^ n) & 1 != 0 || n == 0
            };
        }
        self.enabled = self.divider == self.frequency;
        self.divider = if self.enabled || self.divider == 31 { 0 } else { self.divider + 1 };
        if self.enabled {
            let feedback = match c >> 2 {
                0 => (p >> 1 ^ p) & 1 != 0 && p != 0x0a && c & 3 != 0,
                1 => p & 8 == 0,
                2 => !self.noise_bit,
                _ => p & 2 == 0 && p & 0x0e != 0,
            };
            self.noise = n >> 1 | (self.noise_feedback as u8) << 4;
            if !self.pulse_hold {
                self.pulse = !(p >> 1) & 7 | (feedback as u8) << 3;
            }
        }
    }

    fn output(&self) -> u8 {
        (self.pulse & 1) * self.volume
    }
}

pub struct TiaSound {
    channels: [Channel; 2],
    /// Ticks so far.
    ticks: u64,
    synth: Synth,
}

impl TiaSound {
    pub fn new() -> TiaSound {
        TiaSound { channels: Default::default(), ticks: 0, synth: Synth::new(CLOCK) }
    }

    fn update(&mut self, clock: u64) {
        // Both channels drive one resistor, so they compress each other.
        let v = (self.channels[0].output() + self.channels[1].output()) as f32;
        self.synth.set(clock, [0.6 * 2.0 * v / (v + 30.0); 2]);
    }

    /// Times are in colour clocks.
    pub fn sync(&mut self, clock: u64) {
        loop {
            let at = self.ticks / 2 * LINE + TICKS[(self.ticks % 2) as usize];
            if at > clock {
                return;
            }
            self.ticks += 1;
            self.channels.iter_mut().for_each(Channel::tick);
            self.update(at);
        }
    }

    /// Registers $15-$1A.
    pub fn write(&mut self, address: u16, v: u8, clock: u64) {
        self.sync(clock);
        let c = &mut self.channels[(address & 1 ^ 1) as usize];
        match address {
            0x15 | 0x16 => c.control = v & 15,
            0x17 | 0x18 => c.frequency = v & 31,
            0x19 | 0x1a => c.volume = v & 15,
            _ => return,
        }
        self.update(clock);
    }

    pub fn take(&mut self, clock: u64, out: &mut Vec<Sample>) {
        self.sync(clock);
        self.synth.take(clock, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shortest period of a waveform, in ticks.
    fn period(control: u8, frequency: u8) -> usize {
        let mut c = Channel { control, frequency, volume: 1, ..Channel::default() };
        (0..20_000).for_each(|_| c.tick());
        let wave: Vec<u8> = (0..20_000)
            .map(|_| {
                c.tick();
                c.output()
            })
            .collect();
        (1..5000).find(|&n| wave[n..].iter().zip(&wave).all(|(a, b)| a == b)).unwrap()
    }

    /// The divisors in the table of the "Stella Programmer's Guide", with the
    /// polynomial counters given by their lengths.
    #[test]
    fn waveforms() {
        let expected = [1, 15, 465, 465, 2, 2, 31, 31, 511, 31, 31, 1, 6, 6, 93, 93];
        let got: Vec<usize> = (0..16).map(|c| period(c, 0)).collect();
        assert_eq!(got, expected);
        assert_eq!(period(4, 9), 20, "divided by ten");
    }

    #[test]
    fn channels_are_apart() {
        let mut s = TiaSound::new();
        s.write(0x15, 4, 0);
        s.write(0x1a, 15, 0);
        s.write(0x18, 3, 0);
        assert_eq!((s.channels[0].control, s.channels[0].volume, s.channels[0].frequency), (4, 0, 0));
        assert_eq!((s.channels[1].control, s.channels[1].volume, s.channels[1].frequency), (0, 15, 3));
    }
}
