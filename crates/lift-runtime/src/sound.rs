//! From the output level of a sound chip to samples, and those to a file.
//!
//! Sound chips change their output at the rate of their own clock, far above
//! what a sound card plays, and nearly always in steps. Picking the level at
//! the time of each sample would add false tones. So a chip reports every step
//! with its exact time, and [`Synth`] replaces it by a step without the
//! frequencies that samples cannot represent.

use std::collections::VecDeque;
use std::f64::consts::PI;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::OnceLock;

/// Samples per second of everything that is played.
pub const RATE: u32 = 48_000;

/// Left and right.
pub type Sample = [i16; 2];

/// Samples that a step is spread over.
const TAPS: usize = 16;
/// Positions of a step between two samples.
const PHASES: usize = 256;
/// Room for the overshoot of filtered steps.
const VOLUME: f64 = 0.7 * 32767.0;

type Kernel = [[f32; TAPS]; PHASES];

/// Differences between the samples of a filtered step: a windowed sinc impulse,
/// integrated from one sample to the next. Each adds up to one, so that a step
/// ends up exactly at its new level.
fn kernel() -> &'static Kernel {
    static KERNEL: OnceLock<Box<Kernel>> = OnceLock::new();
    KERNEL.get_or_init(|| {
        let mut all = Box::new([[0.0; TAPS]; PHASES]);
        for (phase, taps) in all.iter_mut().enumerate() {
            let centre = (TAPS / 2) as f64 - 1.0 + phase as f64 / PHASES as f64;
            let impulse = |x: f64| {
                let half = (TAPS / 2) as f64 - 1.0;
                if x.abs() >= half {
                    return 0.0;
                }
                let window = 0.5 + 0.5 * (PI * x / half).cos();
                let x = PI * x * 0.9;
                window * if x.abs() < 1e-9 { 1.0 } else { x.sin() / x }
            };
            let value = |n: usize| {
                let x = n as f64 - centre;
                (0..16).map(|k| impulse(x + (k as f64 - 7.5) / 16.0)).sum::<f64>()
            };
            let sum: f64 = (0..TAPS).map(value).sum();
            for (n, t) in taps.iter_mut().enumerate() {
                *t = (value(n) / sum) as f32;
            }
        }
        all
    })
}

/// Turns the steps of one chip into samples.
pub struct Synth {
    /// Samples per clock.
    ratio: f64,
    /// Samples finished so far.
    done: u64,
    level: [f32; 2],
    /// Differences between samples from `done` on.
    steps: VecDeque<[f32; 2]>,
    sum: [f64; 2],
    /// Slowly follows the output. Taking it away removes constant levels, as
    /// the capacitors at the output of every console do.
    offset: [f64; 2],
}

impl Synth {
    /// `clock` is the number of time units per second.
    pub fn new(clock: f64) -> Synth {
        let ratio = RATE as f64 / clock;
        Synth { ratio, done: 0, level: [0.0; 2], steps: VecDeque::new(), sum: [0.0; 2], offset: [0.0; 2] }
    }

    /// The output changes to `level` at time `at`, which must not be before
    /// the last call to [`Synth::take`]. The full range is 1.
    pub fn set(&mut self, at: u64, level: [f32; 2]) {
        if level == self.level {
            return;
        }
        let step = [level[0] - self.level[0], level[1] - self.level[1]];
        self.level = level;
        let at = (at as f64 * self.ratio - self.done as f64).max(0.0);
        let first = at as usize;
        if self.steps.len() < first + TAPS {
            self.steps.resize(first + TAPS, [0.0; 2]);
        }
        let taps = &kernel()[((at - first as f64) * PHASES as f64) as usize];
        for (s, t) in self.steps.range_mut(first..first + TAPS).zip(taps) {
            s[0] += step[0] * t;
            s[1] += step[1] * t;
        }
    }

    /// Append all samples up to time `now`.
    pub fn take(&mut self, now: u64, out: &mut Vec<Sample>) {
        let end = (now as f64 * self.ratio) as u64;
        while self.done < end {
            self.done += 1;
            let step = self.steps.pop_front().unwrap_or_default();
            out.push(std::array::from_fn(|n| {
                self.sum[n] += step[n] as f64;
                let v = self.sum[n] - self.offset[n];
                self.offset[n] += v * 0.002;
                (v * VOLUME).clamp(-32768.0, 32767.0) as i16
            }));
        }
    }
}

/// A sound file that grows as the program runs.
pub(crate) struct Wav {
    file: BufWriter<std::fs::File>,
    samples: u32,
}

impl Wav {
    pub fn create(path: &Path) -> std::io::Result<Wav> {
        let mut w = Wav { file: BufWriter::new(std::fs::File::create(path)?), samples: 0 };
        w.header()?;
        Ok(w)
    }

    fn header(&mut self) -> std::io::Result<()> {
        let bytes = self.samples * 4;
        let f = &mut self.file;
        f.write_all(b"RIFF")?;
        f.write_all(&(bytes + 36).to_le_bytes())?;
        f.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x02\0")?;
        f.write_all(&RATE.to_le_bytes())?;
        f.write_all(&(RATE * 4).to_le_bytes())?;
        f.write_all(b"\x04\0\x10\0data")?;
        f.write_all(&bytes.to_le_bytes())
    }

    pub fn write(&mut self, samples: &[Sample]) -> std::io::Result<()> {
        self.samples += samples.len() as u32;
        samples.iter().flatten().try_for_each(|v| self.file.write_all(&v.to_le_bytes()))
    }

    /// Fill in the length.
    pub fn finish(mut self) -> std::io::Result<()> {
        self.file.seek(SeekFrom::Start(0))?;
        self.header()?;
        self.file.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Strength of a frequency in a signal, between 0 and about 1.
    fn tone(samples: &[Sample], frequency: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (n, s) in samples.iter().enumerate() {
            let a = 2.0 * PI * frequency * n as f64 / RATE as f64;
            let window = 1.0 - (2.0 * PI * n as f64 / samples.len() as f64).cos();
            re += s[0] as f64 * a.cos() * window;
            im += s[0] as f64 * a.sin() * window;
        }
        2.0 * (re * re + im * im).sqrt() / samples.len() as f64 / VOLUME
    }

    #[test]
    fn square_wave_without_false_tones() {
        let mut s = Synth::new(1_000_000.0);
        let mut out = vec![];
        // 5 kHz, taken in uneven pieces.
        for n in 0..5000u64 {
            s.set(n * 100, [(n & 1) as f32, 0.0]);
            if n % 77 == 0 {
                s.take(n * 100, &mut out);
            }
        }
        s.take(500_000, &mut out);
        assert_eq!(out.len(), 24_000);
        let out = &out[4800..];
        // The harmonics of a square wave are its odd multiples.
        assert!((tone(out, 5000.0) - 2.0 / PI).abs() < 0.02, "{}", tone(out, 5000.0));
        assert!((tone(out, 15000.0) - 2.0 / PI / 3.0).abs() < 0.03, "{}", tone(out, 15000.0));
        // The next ones, 25 and 35 kHz, would show up mirrored at 24 kHz.
        assert!(tone(out, 23000.0) < 0.06, "{}", tone(out, 23000.0));
        assert!(tone(out, 13000.0) < 0.001, "{}", tone(out, 13000.0));
        assert!(out.iter().all(|s| s[1] == 0));
    }

    #[test]
    fn constant_levels_fade() {
        let mut s = Synth::new(48_000.0);
        let mut out = vec![];
        s.set(100, [0.5, -0.5]);
        s.take(48_000, &mut out);
        assert_eq!(out[90], [0, 0]);
        assert!((out[120][0] as f64 / VOLUME - 0.5).abs() < 0.03 && out[120][1] < 0);
        assert!(out[47_999][0].abs() < 2);
    }

    #[test]
    fn wav_file() {
        let path = std::env::temp_dir().join(format!("lift-runtime-{}.wav", std::process::id()));
        let mut w = Wav::create(&path).unwrap();
        w.write(&[[1, -2], [3, 4]]).unwrap();
        w.finish().unwrap();
        let b = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(b.len(), 44 + 8);
        assert_eq!((&b[..4], &b[4..8], &b[36..44]), (&b"RIFF"[..], &[44, 0, 0, 0][..], &b"data\x08\0\0\0"[..]));
        assert_eq!(b[44..], [1, 0, 0xfe, 0xff, 3, 0, 4, 0]);
    }
}
