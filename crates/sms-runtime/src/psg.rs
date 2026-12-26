//! The sound generator, an SN76489 as Sega built it: three square waves and
//! noise. Times are in CPU cycles.

use lift_runtime::sound::{Sample, Synth};

/// The chip counts at a sixteenth of the clock.
const TICK: u64 = 16;
const NOISE: usize = 3;

pub struct Psg {
    /// Periods of the tones, and the noise control.
    periods: [u16; 4],
    /// Attenuation in steps of 2 dB; 15 is silence.
    volumes: [u8; 4],
    /// The register that data bytes go to: channel, then whether it is a volume.
    latch: u8,
    high: [bool; 4],
    /// When each channel changes next.
    next: [u64; 4],
    shift: u16,
    synth: Synth,
}

impl Psg {
    pub fn new(clock: u64) -> Psg {
        Psg {
            periods: [0; 4],
            volumes: [15; 4],
            latch: 0,
            high: [true; 4],
            next: [TICK; 4],
            shift: 0x8000,
            synth: Synth::new(clock as f64),
        }
    }

    fn period(&self, n: usize) -> u64 {
        let ticks = match n {
            NOISE => match self.periods[NOISE] & 3 {
                3 => self.periods[2].max(1),
                rate => 0x10 << rate,
            },
            _ => self.periods[n].max(1),
        };
        ticks as u64 * TICK
    }

    fn output(&self, n: usize) -> f32 {
        let on = match n {
            NOISE => self.shift & 1 != 0,
            // Too fast to be heard, so programs use it to play samples.
            _ => self.high[n] || self.periods[n] < 2,
        };
        match self.volumes[n] {
            15 => 0.0,
            v if on => 10f32.powf(-(v as f32) / 10.0) / 4.0,
            _ => 0.0,
        }
    }

    fn update(&mut self, at: u64) {
        let level: f32 = (0..4).map(|n| self.output(n)).sum();
        self.synth.set(at, [level; 2]);
    }

    fn run(&mut self, now: u64) {
        loop {
            let n = (0..4).min_by_key(|&n| self.next[n]).unwrap_or(0);
            let at = self.next[n];
            if at > now {
                return;
            }
            self.next[n] = at + self.period(n);
            self.high[n] = !self.high[n];
            // The noise register moves every other time.
            if n == NOISE && self.high[n] {
                let white = self.periods[NOISE] & 4 != 0;
                let back = if white { (self.shift ^ self.shift >> 3) & 1 } else { self.shift & 1 };
                self.shift = self.shift >> 1 | back << 15;
            }
            self.update(at);
        }
    }

    pub fn write(&mut self, v: u8, now: u64) {
        self.run(now);
        if v & 0x80 != 0 {
            self.latch = v >> 4 & 7;
        }
        let (n, volume) = ((self.latch >> 1) as usize, self.latch & 1 != 0);
        if volume {
            self.volumes[n] = v & 15;
        } else if n == NOISE {
            self.periods[NOISE] = v as u16 & 7;
            self.shift = 0x8000;
        } else if v & 0x80 != 0 {
            self.periods[n] = self.periods[n] & !15 | v as u16 & 15;
        } else {
            self.periods[n] = self.periods[n] & 15 | (v as u16 & 63) << 4;
        }
        self.update(now);
    }

    pub fn take_sound(&mut self, now: u64, out: &mut Vec<Sample>) {
        self.run(now);
        self.synth.take(now, out);
    }
}
