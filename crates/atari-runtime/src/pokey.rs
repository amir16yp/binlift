//! POKEY: four sound channels, timers, random numbers, and the keypad. It is in
//! the 5200, and in some cartridges for the 7800.
//!
//! Known approximations: the serial port is missing, and the low half of two
//! joined channels keeps its own period.

use lift_runtime::sound::{Sample, Synth};
use std::sync::OnceLock;

/// CPU cycles per second.
pub const CLOCK: f64 = 1_789_772.5;

/// The output of a shift register of `len` bits over a whole period. The new
/// bit is the exclusive or of the lowest bit and the one at `tap`.
fn polynomial(len: u32, tap: u32) -> Vec<bool> {
    let mut v = 1u32;
    let mut step = || {
        let out = v & 1 != 0;
        v = v >> 1 | ((v ^ v >> tap) & 1) << (len - 1);
        out
    };
    (0..(1 << len) - 1).map(|_| step()).collect()
}

struct Noise {
    p4: Vec<bool>,
    p5: Vec<bool>,
    p9: Vec<bool>,
    p17: Vec<bool>,
}

fn noise() -> &'static Noise {
    static NOISE: OnceLock<Noise> = OnceLock::new();
    NOISE.get_or_init(|| Noise {
        p4: polynomial(4, 1),
        p5: polynomial(5, 2),
        p9: polynomial(9, 4),
        p17: polynomial(17, 5),
    })
}

/// These registers run all the time, so the time tells their state.
fn bit(p: &[bool], now: u64) -> bool {
    p[(now % p.len() as u64) as usize]
}

/// Interrupt request bits of the channels; the third has none.
const REQUESTS: [u8; 4] = [1, 2, 0, 4];

pub struct Pokey {
    audf: [u8; 4],
    audc: [u8; 4],
    audctl: u8,
    irqen: u8,
    /// Requests that have not been acknowledged.
    pending: u8,
    skctl: u8,
    /// When each channel's counter runs out next.
    next: [u64; 4],
    out: [bool; 4],
    /// Outputs of channels 1 and 2 when channels 3 and 4 last ran out.
    filter: [bool; 2],
    pub pots: [u8; 8],
    kbcode: u8,
    key_down: bool,
    shift: bool,
    synth: Synth,
}

impl Pokey {
    pub fn new() -> Pokey {
        let mut p = Pokey {
            audf: [0; 4],
            audc: [0; 4],
            audctl: 0,
            irqen: 0,
            pending: 0,
            skctl: 0,
            next: [0; 4],
            out: [false; 4],
            filter: [false; 2],
            pots: [114; 8],
            kbcode: 0xff,
            key_down: false,
            shift: false,
            synth: Synth::new(CLOCK),
        };
        p.restart(0);
        p
    }

    fn restart(&mut self, now: u64) {
        self.next = std::array::from_fn(|n| now + self.period(n));
    }

    /// Cycles after which a channel's counter runs out.
    fn period(&self, channel: usize) -> u64 {
        let base = if self.audctl & 1 != 0 { 114 } else { 28 };
        // Channels 1 and 3 can count cycles, 2 and 4 can extend them.
        let (join, fast) = if channel < 2 { (0x10, 0x40) } else { (0x08, 0x20) };
        let (join, fast) = (self.audctl & join != 0, self.audctl & fast != 0);
        let f = self.audf[channel] as u64;
        if channel & 1 != 0 && join {
            let f = f << 8 | self.audf[channel - 1] as u64;
            return if fast { f + 7 } else { (f + 1) * base };
        }
        if channel & 1 == 0 && fast {
            f + 4
        } else {
            (f + 1) * base
        }
    }

    fn expire(&mut self, channel: usize, at: u64) {
        self.pending |= self.irqen & REQUESTS[channel];
        let (c, noise) = (self.audc[channel], noise());
        if c & 0x80 != 0 || bit(&noise.p5, at) {
            self.out[channel] = if c & 0x20 != 0 {
                !self.out[channel]
            } else if c & 0x40 != 0 {
                bit(&noise.p4, at)
            } else if self.audctl & 0x80 != 0 {
                bit(&noise.p9, at)
            } else {
                bit(&noise.p17, at)
            };
        }
        if channel >= 2 {
            self.filter[channel - 2] = self.out[channel - 2];
        }
    }

    fn update(&mut self, at: u64) {
        let level = |n: usize| {
            let filtered = n < 2 && self.audctl & 4 >> n != 0 && self.filter[n];
            let on = self.audc[n] & 0x10 != 0 || self.out[n] != filtered;
            on as u8 * (self.audc[n] & 15)
        };
        let v = (0..4).map(level).sum::<u8>();
        self.synth.set(at, [v as f32 / 60.0; 2]);
    }

    pub fn sync(&mut self, now: u64) {
        loop {
            let at = self.next.into_iter().min().unwrap();
            if at > now {
                return;
            }
            for n in 0..4 {
                if self.next[n] == at {
                    self.next[n] += self.period(n);
                    self.expire(n, at);
                }
            }
            self.update(at);
        }
    }

    pub fn write(&mut self, r: u16, v: u8, now: u64) {
        self.sync(now);
        match r {
            0 | 2 | 4 | 6 => self.audf[r as usize / 2] = v,
            1 | 3 | 5 | 7 => self.audc[r as usize / 2] = v,
            8 => self.audctl = v,
            9 => self.restart(now),
            14 => {
                self.irqen = v;
                self.pending &= v;
            }
            15 => self.skctl = v,
            _ => {}
        }
        self.update(now);
    }

    pub fn read(&mut self, r: u16, now: u64) -> u8 {
        self.sync(now);
        match r {
            0..=7 => self.pots[r as usize],
            9 => self.kbcode,
            10 => {
                let p = if self.audctl & 0x80 != 0 { &noise().p9 } else { &noise().p17 };
                (0..8).fold(0, |v, n| v | (bit(p, now + n) as u8) << n)
            }
            14 => !self.pending,
            15 => 0xf3 | (!self.shift as u8) << 3 | (!self.key_down as u8) << 2,
            _ => 0,
        }
    }

    pub fn irq(&self) -> bool {
        self.pending & self.irqen != 0
    }

    /// When the next interrupt may happen.
    pub fn next_event(&self) -> u64 {
        let armed = |n: &usize| self.irqen & REQUESTS[*n] != 0;
        (0..4).filter(armed).map(|n| self.next[n]).min().unwrap_or(u64::MAX)
    }

    pub fn set_keys(&mut self, key: Option<u8>, shift: bool) {
        if shift && !self.shift {
            self.pending |= self.irqen & 0x80;
        }
        self.shift = shift;
        if let (Some(code), false, true) = (key, self.key_down, self.skctl & 2 != 0) {
            self.kbcode = code;
            self.pending |= self.irqen & 0x40;
        }
        self.key_down = key.is_some();
    }

    pub fn take_sound(&mut self, now: u64, out: &mut Vec<Sample>) {
        self.sync(now);
        self.synth.take(now, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_has_full_length() {
        // Each of these has one more one than zeros, and no shorter period.
        for (p, len) in [(&noise().p4, 15), (&noise().p5, 31), (&noise().p9, 511), (&noise().p17, 131_071)] {
            assert_eq!(p.len(), len);
            assert_eq!(p.iter().filter(|b| **b).count(), len / 2 + 1);
        }
    }

    /// Times at which the output of the first channel changes.
    fn edges(writes: &[(u16, u8)], channel: usize) -> Vec<u64> {
        let mut p = Pokey::new();
        for &(r, v) in writes {
            p.write(r, v, 0);
        }
        p.write(9, 0, 0);
        let mut out = vec![];
        for now in 1..20_000 {
            let before = p.out[channel];
            p.sync(now);
            if p.out[channel] != before {
                out.push(now);
            }
        }
        out
    }

    #[test]
    fn pure_tones() {
        assert_eq!(edges(&[(0, 9), (1, 0xa8)], 0)[..3], [280, 560, 840]);
        assert_eq!(edges(&[(0, 9), (1, 0xa8), (8, 1)], 0)[..2], [1140, 2280], "slow base clock");
        assert_eq!(edges(&[(0, 9), (1, 0xa8), (8, 0x40)], 0)[..3], [13, 26, 39], "counting cycles");
        assert_eq!(edges(&[(0, 0x10), (2, 1), (3, 0xa8), (8, 0x50)], 1)[..2], [279, 558], "16 bits");
        assert!(edges(&[(0, 0), (1, 0x88), (8, 0x40)], 0).len() > 1000, "noise");
    }

    #[test]
    fn interrupts() {
        let mut p = Pokey::new();
        p.write(4, 99, 0);
        p.write(6, 199, 0);
        p.write(9, 0, 1000);
        p.write(14, 4, 1000);
        assert_eq!(p.next_event(), 1000 + 200 * 28);
        p.sync(6599);
        assert!(!p.irq());
        p.sync(6600);
        assert!(p.irq());
        assert_eq!(p.read(14, 6600), 0xfb);
        p.write(14, 0, 6601);
        assert!(!p.irq());
    }
}
