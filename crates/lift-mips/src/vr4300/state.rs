//! CPU state of the VR4300, with its floating point unit.

use lift_core::{RegDesc, RegId, StateLayout, Ty};
use std::mem::offset_of;

pub const SP: u32 = 29;
pub const RA: u32 = 31;
pub const HI: RegId = RegId(32);
pub const LO: RegId = RegId(33);
pub const PC: RegId = RegId(34);

/// Bits of the status register.
pub const SR_IE: u32 = 1;
pub const SR_EXL: u32 = 2;
pub const SR_ERL: u32 = 4;
/// Whether there are 32 floating point registers of 64 bits, or 16.
pub const SR_FR: u32 = 1 << 26;
/// The condition bit of the floating point unit.
pub const FCR31_CONDITION: u32 = 23;

/// Generated code addresses these fields by offset; see [`REGISTERS`]. The
/// floating point registers are only reached through helpers, because how
/// they are numbered depends on the status register.
#[repr(C)]
#[derive(Clone, Debug, Default)]
pub struct State {
    /// `r[0]` is never written.
    pub r: [u64; 32],
    pub hi: u64,
    pub lo: u64,
    pub pc: u32,
    pub budget: i32,
    pub depth: u32,
    pub sr: u32,
    pub fcr31: u32,
    pub fpr: [u64; 32],
}

impl State {
    pub fn reg(&self, r: RegId) -> u64 {
        match r {
            HI => self.hi,
            LO => self.lo,
            PC => self.pc as u64,
            RegId(n) => self.r[n as usize],
        }
    }

    pub fn set_reg(&mut self, r: RegId, v: u64) {
        match r {
            HI => self.hi = v,
            LO => self.lo = v,
            PC => self.pc = v as u32,
            RegId(0) => {}
            RegId(n) => self.r[n as usize] = v,
        }
    }

    pub fn get32(&self, n: u32) -> u32 {
        let n = n as usize;
        if self.sr & SR_FR != 0 {
            self.fpr[n] as u32
        } else {
            (self.fpr[n & !1] >> (32 * (n & 1))) as u32
        }
    }

    pub fn set32(&mut self, n: u32, v: u32) {
        let n = n as usize;
        let (n, shift) = if self.sr & SR_FR != 0 { (n, 0) } else { (n & !1, 32 * (n & 1)) };
        self.fpr[n] = self.fpr[n] & !(0xffff_ffff << shift) | (v as u64) << shift;
    }

    pub fn get64(&self, n: u32) -> u64 {
        self.fpr[(if self.sr & SR_FR != 0 { n } else { n & !1 }) as usize]
    }

    pub fn set64(&mut self, n: u32, v: u64) {
        self.fpr[(if self.sr & SR_FR != 0 { n } else { n & !1 }) as usize] = v;
    }

    pub fn condition(&self) -> u32 {
        self.fcr31 >> FCR31_CONDITION & 1
    }

    /// Carry out an arithmetic, conversion or compare instruction of
    /// coprocessor 1, given as its word.
    pub fn fpu(&mut self, word: u32) {
        let (format, ft, fs, fd) = (word >> 21 & 31, word >> 16 & 31, word >> 11 & 31, word >> 6 & 31);
        let funct = word & 63;
        // Every source fits a double, apart from large 64-bit integers.
        let read = |s: &State, n: u32| match format {
            16 => f32::from_bits(s.get32(n)) as f64,
            17 => f64::from_bits(s.get64(n)),
            20 => s.get32(n) as i32 as f64,
            _ => s.get64(n) as i64 as f64,
        };
        let x = read(self, fs);
        if funct >= 48 {
            let y = read(self, ft);
            let unordered = x.is_nan() || y.is_nan();
            let holds = funct & 1 != 0 && unordered || funct & 2 != 0 && x == y || funct & 4 != 0 && x < y;
            self.fcr31 = self.fcr31 & !(1 << FCR31_CONDITION) | (holds as u32) << FCR31_CONDITION;
            return;
        }
        match funct {
            0..=7 if format == 16 => {
                let (a, b) = (f32::from_bits(self.get32(fs)), f32::from_bits(self.get32(ft)));
                let v = match funct {
                    0 => a + b,
                    1 => a - b,
                    2 => a * b,
                    3 => a / b,
                    4 => a.sqrt(),
                    5 => a.abs(),
                    6 => a,
                    _ => -a,
                };
                self.set32(fd, v.to_bits());
            }
            0..=7 => {
                let b = read(self, ft);
                let v = match funct {
                    0 => x + b,
                    1 => x - b,
                    2 => x * b,
                    3 => x / b,
                    4 => x.sqrt(),
                    5 => x.abs(),
                    6 => x,
                    _ => -x,
                };
                self.set64(fd, v.to_bits());
            }
            32 => {
                // Converting a long directly avoids rounding twice.
                let v = if format == 21 { self.get64(fs) as i64 as f32 } else { x as f32 };
                self.set32(fd, v.to_bits());
            }
            33 => self.set64(fd, x.to_bits()),
            _ => {
                let mode = match funct {
                    8..=15 => funct & 3,
                    _ => self.fcr31 & 3,
                };
                let v = match mode {
                    0 => x.round_ties_even(),
                    1 => x.trunc(),
                    2 => x.ceil(),
                    _ => x.floor(),
                };
                // What does not fit becomes the largest integer.
                if matches!(funct, 8..=11 | 37) {
                    let v = if v.is_nan() || v >= 9.2e18 { i64::MAX } else { v as i64 };
                    self.set64(fd, v as u64);
                } else {
                    let v = if v.is_nan() || v >= 2147483648.0 { i32::MAX } else { v as i32 };
                    self.set32(fd, v as u32);
                }
            }
        }
    }
}

const fn reg(name: &'static str, offset: usize) -> RegDesc {
    RegDesc { name, ty: Ty::I64, offset: offset as u32 }
}

macro_rules! registers {
    ($($n:literal $name:literal),*) => {
        [$(reg($name, offset_of!(State, r) + 8 * $n),)*
         reg("hi", offset_of!(State, hi)), reg("lo", offset_of!(State, lo)),
         RegDesc { name: "pc", ty: Ty::I32, offset: offset_of!(State, pc) as u32 }]
    };
}

/// Index 0 to 31 are the general registers, by number.
pub static REGISTERS: [RegDesc; 35] = registers!(
    0 "zero", 1 "at", 2 "v0", 3 "v1", 4 "a0", 5 "a1", 6 "a2", 7 "a3",
    8 "t0", 9 "t1", 10 "t2", 11 "t3", 12 "t4", 13 "t5", 14 "t6", 15 "t7",
    16 "s0", 17 "s1", 18 "s2", 19 "s3", 20 "s4", 21 "s5", 22 "s6", 23 "s7",
    24 "t8", 25 "t9", 26 "k0", 27 "k1", 28 "gp", 29 "sp", 30 "fp", 31 "ra"
);

pub const LAYOUT: StateLayout = StateLayout {
    pc: PC,
    mode: None,
    mode_shift: 0,
    budget_offset: offset_of!(State, budget) as u32,
    depth_offset: offset_of!(State, depth) as u32,
    tick_every_block: false,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// With 16 registers, an odd one is the upper half of the even one.
    #[test]
    fn register_modes() {
        let mut s = State::default();
        s.set32(2, 0x8000_0000);
        s.set32(3, 0x3ff0_0000);
        assert_eq!(s.get64(2), 0x3ff0_0000_8000_0000);
        s.sr = SR_FR;
        s.set32(3, 5);
        assert_eq!((s.get32(2), s.get32(3), s.get64(3)), (0x8000_0000, 5, 5));
    }

    #[test]
    fn rounding_and_overflow() {
        let mut s = State { sr: SR_FR, ..State::default() };
        s.set32(1, 2.5f32.to_bits());
        // round.w.s, ceil.w.s and trunc.l.s from $f1 to $f2.
        for (funct, expected) in [(12, 2), (14, 3), (9, 2)] {
            s.fpu(0x4600_0000 | 1 << 11 | 2 << 6 | funct);
            assert_eq!(s.get32(2), expected, "{funct}");
        }
        s.set32(1, 1e20f32.to_bits());
        s.fpu(0x4600_0000 | 1 << 11 | 2 << 6 | 13);
        assert_eq!(s.get32(2), i32::MAX as u32);
    }
}