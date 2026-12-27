//! CPU state of the Emotion Engine's R5900, with the floating point unit, the
//! parallel instructions and the macro mode of VU0. The arithmetic of the last
//! three is here, so that interpreted and compiled code share it.

use lift_core::{RegDesc, RegId, StateLayout, Ty};
use std::mem::offset_of;

pub const SP: u32 = 29;
pub const RA: u32 = 31;
pub const HI: RegId = RegId(32);
pub const LO: RegId = RegId(33);
pub const PC: RegId = RegId(34);
pub const HI1: RegId = RegId(35);
pub const LO1: RegId = RegId(36);
/// The shift amount of `qfsrv`, in bits.
pub const SA: RegId = RegId(37);
const F0: u16 = 38;
const UPPER1: u16 = F0 + 32;
const COUNT: usize = UPPER1 as usize + 31;

/// A floating point register.
pub const fn f(n: u32) -> RegId {
    RegId(F0 + n as u16)
}
/// The upper half of general register `n`, which is not 0.
pub const fn upper(n: u32) -> RegId {
    RegId(UPPER1 + n as u16 - 1)
}

/// The condition bit of the floating point unit.
const CONDITION: u32 = 1 << 23;
/// The largest number of the floating point units, which have no infinity and
/// no NaN.
const MAX: u32 = 0x7f7f_ffff;

/// Generated code addresses these fields by offset; see [`REGISTERS`].
#[repr(C)]
#[derive(Clone)]
pub struct State {
    /// `r[0]` is never written.
    pub r: [u64; 32],
    pub hi: u64,
    pub lo: u64,
    pub pc: u32,
    pub budget: i32,
    pub depth: u32,
    pub fcr31: u32,
    pub hi1: u64,
    pub lo1: u64,
    pub sa: u64,
    pub f: [u32; 32],
    /// Upper halves of the general registers.
    pub up: [u64; 32],
    /// The accumulator of the floating point unit.
    pub acc: u32,
    pub vf: [[u32; 4]; 32],
    pub vi: [u16; 16],
    pub vacc: [u32; 4],
    pub q: u32,
    pub i: u32,
    pub clip: u32,
    /// The flags of the last arithmetic of the vector unit: zero and sign of
    /// each lane.
    pub mac: u32,
    /// The data memory of a vector unit: 4 KB of VU0, or 16 KB of VU1, and the
    /// last quadword that addresses of it reach.
    pub vumem: [u32; 4096],
    pub vumask: u32,
}

impl Default for State {
    fn default() -> Self {
        let mut vf = [[0; 4]; 32];
        vf[0][3] = 1.0f32.to_bits();
        State {
            r: [0; 32],
            hi: 0,
            lo: 0,
            pc: 0,
            budget: 0,
            depth: 0,
            fcr31: 0,
            hi1: 0,
            lo1: 0,
            sa: 0,
            f: [0; 32],
            up: [0; 32],
            acc: 0,
            vf,
            vi: [0; 16],
            vacc: [0; 4],
            q: 0,
            i: 0,
            clip: 0,
            vumem: [0; 4096], mac: 0, vumask: 255,
        }
    }
}

/// A number as the floating point units read it.
fn num(bits: u32) -> f32 {
    match bits & 0x7f80_0000 {
        0 => f32::from_bits(bits & 0x8000_0000),
        0x7f80_0000 => f32::from_bits(bits & 0x8000_0000 | MAX),
        _ => f32::from_bits(bits),
    }
}

/// And as they write it: what would not be a number saturates.
fn bits(v: f32) -> u32 {
    num(v.to_bits()).to_bits()
}

fn to_int(v: f32) -> u32 {
    v as i32 as u32
}

type Quad = [u32; 4];

fn quad(lo: u64, hi: u64) -> Quad {
    [lo as u32, (lo >> 32) as u32, hi as u32, (hi >> 32) as u32]
}
fn halves(q: Quad) -> (u64, u64) {
    (q[0] as u64 | (q[1] as u64) << 32, q[2] as u64 | (q[3] as u64) << 32)
}

/// The lanes of a register, `N` bits wide, as signed numbers.
fn lanes<const N: u32>(q: Quad) -> Vec<i64> {
    let v = u128::from(halves(q).0) | u128::from(halves(q).1) << 64;
    (0..128 / N).map(|n| ((v >> (n * N)) as i64) << (64 - N) >> (64 - N)).collect()
}
fn pack<const N: u32>(l: impl IntoIterator<Item = i64>) -> Quad {
    let v = l.into_iter().enumerate().fold(0u128, |v, (n, x)| v | (x as u128 & ((1u128 << N) - 1)) << (n as u32 * N));
    quad(v as u64, (v >> 64) as u64)
}

fn zip<const N: u32>(a: Quad, b: Quad, f: impl Fn(i64, i64) -> i64) -> Quad {
    pack::<N>(lanes::<N>(a).into_iter().zip(lanes::<N>(b)).map(|(a, b)| f(a, b)))
}
/// Alternate the lanes of the lower or upper halves, `b` first.
fn extend<const N: u32>(a: Quad, b: Quad, high: bool) -> Quad {
    let (a, b) = (lanes::<N>(a), lanes::<N>(b));
    let half = a.len() / 2;
    let from = if high { half } else { 0 };
    pack::<N>((from..from + half).flat_map(|n| [b[n], a[n]]))
}
/// The even lanes of both, those of `b` in the lower half.
fn narrow<const N: u32>(a: Quad, b: Quad) -> Quad {
    pack::<N>(lanes::<N>(b).into_iter().step_by(2).chain(lanes::<N>(a).into_iter().step_by(2)))
}

/// Saturate to `N` bits.
fn signed<const N: u32>(v: i64) -> i64 {
    v.clamp(-(1 << (N - 1)), (1 << (N - 1)) - 1)
}
fn unsigned<const N: u32>(v: i64) -> i64 {
    v & ((1 << N) - 1)
}

macro_rules! by_width {
    ($w:expr, $a:expr, $b:expr, $f:ident) => {
        match $w {
            32 => zip::<32>($a, $b, $f::<32>),
            16 => zip::<16>($a, $b, $f::<16>),
            _ => zip::<8>($a, $b, $f::<8>),
        }
    };
}

fn add<const N: u32>(a: i64, b: i64) -> i64 {
    a.wrapping_add(b)
}
fn sub<const N: u32>(a: i64, b: i64) -> i64 {
    a.wrapping_sub(b)
}
fn adds<const N: u32>(a: i64, b: i64) -> i64 {
    signed::<N>(a + b)
}
fn subs<const N: u32>(a: i64, b: i64) -> i64 {
    signed::<N>(a - b)
}
fn addu<const N: u32>(a: i64, b: i64) -> i64 {
    (unsigned::<N>(a) + unsigned::<N>(b)).min((1 << N) - 1)
}
fn subu<const N: u32>(a: i64, b: i64) -> i64 {
    (unsigned::<N>(a) - unsigned::<N>(b)).max(0)
}
fn greater<const N: u32>(a: i64, b: i64) -> i64 {
    -((a > b) as i64)
}
fn equal<const N: u32>(a: i64, b: i64) -> i64 {
    -((a == b) as i64)
}
fn max<const N: u32>(a: i64, b: i64) -> i64 {
    a.max(b)
}
fn min<const N: u32>(a: i64, b: i64) -> i64 {
    a.min(b)
}

impl State {
    pub fn reg(&self, r: RegId) -> u64 {
        match r.0 {
            32 => self.hi,
            33 => self.lo,
            34 => self.pc as u64,
            35 => self.hi1,
            36 => self.lo1,
            37 => self.sa,
            n if n >= UPPER1 => self.up[(n - UPPER1 + 1) as usize],
            n if n >= F0 => self.f[(n - F0) as usize] as u64,
            n => self.r[n as usize],
        }
    }

    pub fn set_reg(&mut self, r: RegId, v: u64) {
        match r.0 {
            0 => {}
            32 => self.hi = v,
            33 => self.lo = v,
            34 => self.pc = v as u32,
            35 => self.hi1 = v,
            36 => self.lo1 = v,
            37 => self.sa = v,
            n if n >= UPPER1 => self.up[(n - UPPER1 + 1) as usize] = v,
            n if n >= F0 => self.f[(n - F0) as usize] = v as u32,
            n => self.r[n as usize] = v,
        }
    }

    pub fn condition(&self) -> u32 {
        (self.fcr31 & CONDITION != 0) as u32
    }

    pub fn cfc1(&self, reg: u32) -> u32 {
        match reg {
            0 => 0x2e00,
            31 => self.fcr31,
            _ => 0,
        }
    }
    pub fn ctc1(&mut self, reg: u32, v: u32) {
        if reg == 31 {
            self.fcr31 = v;
        }
    }

    /// An arithmetic, conversion or compare instruction of the floating point
    /// unit, given as its word.
    pub fn fpu(&mut self, word: u32) {
        let (format, ft, fs, fd) = (word >> 21 & 31, word >> 16 & 31, word >> 11 & 31, word >> 6 & 31);
        let (a, b) = (self.f[fs as usize], self.f[ft as usize]);
        let fd = fd as usize;
        if format == 20 {
            self.f[fd] = (a as i32 as f32).to_bits();
            return;
        }
        let (x, y, acc) = (num(a), num(b), num(self.acc));
        match word & 63 {
            0 => self.f[fd] = bits(x + y),
            1 => self.f[fd] = bits(x - y),
            2 => self.f[fd] = bits(x * y),
            3 => self.f[fd] = if y == 0.0 { (a ^ b) & 0x8000_0000 | MAX } else { bits(x / y) },
            4 => self.f[fd] = bits(y.abs().sqrt()),
            5 => self.f[fd] = a & 0x7fff_ffff,
            6 => self.f[fd] = a,
            7 => self.f[fd] = a ^ 0x8000_0000,
            22 => self.f[fd] = if y == 0.0 { MAX } else { bits(x / y.abs().sqrt()) },
            24 => self.acc = bits(x + y),
            25 => self.acc = bits(x - y),
            26 => self.acc = bits(x * y),
            28 => self.f[fd] = bits(acc + x * y),
            29 => self.f[fd] = bits(acc - x * y),
            30 => self.acc = bits(acc + x * y),
            31 => self.acc = bits(acc - x * y),
            36 => self.f[fd] = to_int(x),
            40 => self.f[fd] = bits(x.max(y)),
            41 => self.f[fd] = bits(x.min(y)),
            funct => {
                let holds = match funct {
                    50 => x == y,
                    52 => x < y,
                    54 => x <= y,
                    _ => false,
                };
                self.fcr31 = self.fcr31 & !CONDITION | if holds { CONDITION } else { 0 };
            }
        }
    }

    fn gpr(&self, n: u32) -> Quad {
        if n == 0 {
            [0; 4]
        } else {
            quad(self.r[n as usize], self.up[n as usize])
        }
    }
    fn set_gpr(&mut self, n: u32, v: Quad) {
        if n != 0 {
            (self.r[n as usize], self.up[n as usize]) = halves(v);
        }
    }

    /// The word at one of the four positions of `lo` and `hi` together.
    fn acc_word(&self, high: bool, n: usize) -> u32 {
        let pair = match (high, n < 2) {
            (false, true) => self.lo,
            (false, false) => self.lo1,
            (true, true) => self.hi,
            (true, false) => self.hi1,
        };
        (pair >> (32 * (n & 1))) as u32
    }

    /// An instruction with opcode 28. False if it is not carried out.
    pub fn mmi(&mut self, word: u32) -> bool {
        let (rs, rt, rd, sa, funct) =
            (word >> 21 & 31, word >> 16 & 31, word >> 11 & 31, word >> 6 & 31, word & 63);
        let (a, b) = (self.gpr(rs), self.gpr(rt));
        let v = match (funct, sa) {
            // `madd` and `maddu`, on the first or second pair.
            (0 | 1 | 32 | 33, _) => {
                let (lo, hi) = if funct < 32 { (self.lo, self.hi) } else { (self.lo1, self.hi1) };
                let product = if funct & 1 == 0 {
                    (a[0] as i32 as i64).wrapping_mul(b[0] as i32 as i64) as u64
                } else {
                    a[0] as u64 * b[0] as u64
                };
                let sum = (hi << 32 | lo & 0xffff_ffff).wrapping_add(product);
                let (lo, hi) = (sum as i32 as i64 as u64, (sum >> 32) as i32 as i64 as u64);
                if funct < 32 {
                    (self.lo, self.hi) = (lo, hi);
                } else {
                    (self.lo1, self.hi1) = (lo, hi);
                }
                if rd != 0 {
                    self.r[rd as usize] = lo;
                }
                return true;
            }
            // Leading bits that equal the sign, less one, of both words.
            (4, _) => {
                let count = |w: u32| (if (w as i32) < 0 { w.leading_ones() } else { w.leading_zeros() }) - 1;
                if rd != 0 {
                    self.r[rd as usize] = count(a[0]) as u64 | (count(a[1]) as u64) << 32;
                }
                return true;
            }
            (8, 0 | 4 | 8) => by_width!(32 >> (sa / 4), a, b, add),
            (8, 1 | 5 | 9) => by_width!(32 >> (sa / 4), a, b, sub),
            (8, 2 | 6 | 10) => by_width!(32 >> (sa / 4), a, b, greater),
            (8, 3) => zip::<32>(a, b, max::<32>),
            (8, 7) => zip::<16>(a, b, max::<16>),
            (8, 16 | 20 | 24) => by_width!(32 >> ((sa - 16) / 4), a, b, adds),
            (8, 17 | 21 | 25) => by_width!(32 >> ((sa - 16) / 4), a, b, subs),
            (8, 18) => extend::<32>(a, b, false),
            (8, 19) => narrow::<32>(a, b),
            (8, 22) => extend::<16>(a, b, false),
            (8, 23) => narrow::<16>(a, b),
            (8, 26) => extend::<8>(a, b, false),
            (8, 27) => narrow::<8>(a, b),
            // Between 16-bit and 32-bit colours.
            (8, 30) => pack::<32>(b.map(|c| {
                ((c & 0x1f) << 3 | (c & 0x3e0) << 6 | (c & 0x7c00) << 9 | (c & 0x8000) << 16) as i64
            })),
            (8, 31) => pack::<32>(b.map(|c| {
                (c >> 3 & 0x1f | c >> 6 & 0x3e0 | c >> 9 & 0x7c00 | c >> 16 & 0x8000) as i64
            })),
            (40, 1) => pack::<32>(lanes::<32>(b).into_iter().map(|x| signed::<32>(x.abs()))),
            (40, 5) => pack::<16>(lanes::<16>(b).into_iter().map(|x| signed::<16>(x.abs()))),
            (40, 2 | 6 | 10) => by_width!(32 >> (sa / 4), a, b, equal),
            (40, 3) => zip::<32>(a, b, min::<32>),
            (40, 7) => zip::<16>(a, b, min::<16>),
            (40, 4) => {
                let (d, s) = (zip::<16>(a, b, sub::<16>), zip::<16>(a, b, add::<16>));
                [d[0], d[1], s[2], s[3]]
            }
            (40, 16 | 20 | 24) => by_width!(32 >> ((sa - 16) / 4), a, b, addu),
            (40, 17 | 21 | 25) => by_width!(32 >> ((sa - 16) / 4), a, b, subu),
            (40, 18) => extend::<32>(a, b, true),
            (40, 22) => extend::<16>(a, b, true),
            (40, 26) => extend::<8>(a, b, true),
            // Both as 256 bits, shifted right.
            (40, 27) => {
                let value = |q| u128::from(halves(q).0) | u128::from(halves(q).1) << 64;
                let n = self.sa as u32 & 127;
                let v = if n == 0 { value(b) } else { value(b) >> n | value(a) << (128 - n) };
                quad(v as u64, (v >> 64) as u64)
            }
            (9, 2) => pack::<64>([0, 2].map(|n| (b[n] << (a[n] & 31)) as i32 as i64)),
            (9, 3) => pack::<64>([0, 2].map(|n| (b[n] >> (a[n] & 31)) as i32 as i64)),
            (41, 3) => pack::<64>([0, 2].map(|n| (b[n] as i32 >> (a[n] & 31)) as i64)),
            (9, 8) => quad(self.hi, self.hi1),
            (9, 9) => quad(self.lo, self.lo1),
            (9, 10) => {
                let (a, b) = (lanes::<16>(a), lanes::<16>(b));
                pack::<16>((0..4).flat_map(|n| [b[n], a[n + 4]]))
            }
            (9, 14) => [b[0], b[1], a[0], a[1]],
            (9, 18) => std::array::from_fn(|n| a[n] & b[n]),
            (9, 19) => std::array::from_fn(|n| a[n] ^ b[n]),
            (9, 26) => {
                let l = lanes::<16>(b);
                pack::<16>([2, 1, 0, 3, 6, 5, 4, 7].map(|n| l[n]))
            }
            (9, 27) => {
                let l = lanes::<16>(b);
                pack::<16>([3, 2, 1, 0, 7, 6, 5, 4].map(|n| l[n]))
            }
            (9, 30) => [b[2], b[1], b[0], b[3]],
            (9, 31) => [b[1], b[2], b[0], b[3]],
            // Two words, or two unsigned ones, to 64-bit products.
            (9 | 41, 12) => {
                let product = |n: usize| {
                    if funct == 9 {
                        (a[n] as i32 as i64 * b[n] as i32 as i64) as u64
                    } else {
                        a[n] as u64 * b[n] as u64
                    }
                };
                let (x, y) = (product(0), product(2));
                let word = |v: u32| v as i32 as i64 as u64;
                (self.lo, self.hi) = (word(x as u32), word((x >> 32) as u32));
                (self.lo1, self.hi1) = (word(y as u32), word((y >> 32) as u32));
                quad(x, y)
            }
            (41, 8) => {
                (self.hi, self.hi1) = halves(a);
                return true;
            }
            (41, 9) => {
                (self.lo, self.lo1) = halves(a);
                return true;
            }
            (41, 10) => {
                let (a, b) = (lanes::<16>(a), lanes::<16>(b));
                pack::<16>((0..4).flat_map(|n| [b[2 * n], a[2 * n]]))
            }
            (41, 14) => [a[2], a[3], b[2], b[3]],
            (41, 18) => std::array::from_fn(|n| a[n] | b[n]),
            (41, 19) => std::array::from_fn(|n| !(a[n] | b[n])),
            (41, 26) => {
                let l = lanes::<16>(b);
                pack::<16>([0, 2, 1, 3, 4, 6, 5, 7].map(|n| l[n]))
            }
            (41, 27) => {
                let l = lanes::<16>(b);
                pack::<16>([0, 0, 0, 0, 4, 4, 4, 4].map(|n| l[n]))
            }
            (41, 30) => [b[0], b[2], b[1], b[3]],
            // `pmfhl.lw` and `.uw`.
            (48, 0 | 1) => {
                let n = sa as usize;
                [self.acc_word(false, n), self.acc_word(true, n), self.acc_word(false, n + 2), self.acc_word(true, n + 2)]
            }
            (49, 0) => {
                let low = |old: u64, new: u32| old & !0xffff_ffff | new as u64;
                (self.lo, self.hi) = (low(self.lo, a[0]), low(self.hi, a[1]));
                (self.lo1, self.hi1) = (low(self.lo1, a[2]), low(self.hi1, a[3]));
                return true;
            }
            (52, _) => pack::<16>(lanes::<16>(b).into_iter().map(|x| x << (sa & 15))),
            (54, _) => pack::<16>(lanes::<16>(b).into_iter().map(|x| unsigned::<16>(x) >> (sa & 15))),
            (55, _) => pack::<16>(lanes::<16>(b).into_iter().map(|x| x >> (sa & 15))),
            (60, _) => pack::<32>(lanes::<32>(b).into_iter().map(|x| x << sa)),
            (62, _) => pack::<32>(lanes::<32>(b).into_iter().map(|x| unsigned::<32>(x) >> sa)),
            (63, _) => pack::<32>(lanes::<32>(b).into_iter().map(|x| x >> sa)),
            // Parallel multiply-accumulate and division are rare.
            _ => return false,
        };
        self.set_gpr(rd, v);
        true
    }

    /// Half of a vector register, as `qmfc2` sees it.
    pub fn vget(&self, half: u32) -> u64 {
        let v = self.vf[(half / 2) as usize & 31];
        let at = (half as usize & 1) * 2;
        v[at] as u64 | (v[at + 1] as u64) << 32
    }
    pub fn vset(&mut self, half: u32, v: u64) {
        let n = (half / 2) as usize & 31;
        if n != 0 {
            let at = (half as usize & 1) * 2;
            (self.vf[n][at], self.vf[n][at + 1]) = (v as u32, (v >> 32) as u32);
        }
    }

    pub fn cfc2(&self, reg: u32) -> u32 {
        match reg {
            0..=15 => self.vi[reg as usize] as u32,
            17 => self.mac,
            18 => self.clip,
            21 => self.i,
            22 => self.q,
            _ => 0,
        }
    }
    pub fn ctc2(&mut self, reg: u32, v: u32) {
        match reg {
            1..=15 => self.vi[reg as usize] = v as u16,
            18 => self.clip = v,
            21 => self.i = v,
            22 => self.q = v,
            _ => {}
        }
    }

    pub(crate) fn set_vi(&mut self, n: u32, v: u16) {
        if n & 15 != 0 {
            self.vi[(n & 15) as usize] = v;
        }
    }

    /// A macro instruction of VU0. False if it is not carried out, such as a
    /// call of a microprogram.
    pub fn vu(&mut self, word: u32) -> bool {
        let (ft, fs, fd) = (word >> 16 & 31, word >> 11 & 31, word >> 6 & 31);
        let (a, b) = (self.vf[fs as usize], self.vf[ft as usize]);
        // Bit 24 is x, bit 21 is w.
        let chosen = |n: usize| word >> (24 - n) & 1 != 0;
        let funct = word & 63;
        let second = funct >= 60;
        let code = if second { word >> 4 & 0x7c | word & 3 } else { funct };

        // What the second operand is, what is computed, and whether it goes to
        // the accumulator.
        #[derive(Clone, Copy)]
        enum With {
            Lane(usize),
            Vector,
            Q,
            I,
        }
        #[derive(Clone, Copy)]
        enum Do {
            Add,
            Sub,
            Mul,
            Madd,
            Msub,
            Max,
            Min,
        }
        let lane = With::Lane((code & 3) as usize);
        let arithmetic = match (second, code) {
            (_, 0..=3) => Some((Do::Add, lane)),
            (_, 4..=7) => Some((Do::Sub, lane)),
            (_, 8..=11) => Some((Do::Madd, lane)),
            (_, 12..=15) => Some((Do::Msub, lane)),
            (false, 16..=19) => Some((Do::Max, lane)),
            (false, 20..=23) => Some((Do::Min, lane)),
            (_, 24..=27) => Some((Do::Mul, lane)),
            (_, 28) => Some((Do::Mul, With::Q)),
            (false, 29) => Some((Do::Max, With::I)),
            (_, 30) => Some((Do::Mul, With::I)),
            (false, 31) => Some((Do::Min, With::I)),
            (_, 32) => Some((Do::Add, With::Q)),
            (_, 33) => Some((Do::Madd, With::Q)),
            (_, 34) => Some((Do::Add, With::I)),
            (_, 35) => Some((Do::Madd, With::I)),
            (_, 36) => Some((Do::Sub, With::Q)),
            (_, 37) => Some((Do::Msub, With::Q)),
            (_, 38) => Some((Do::Sub, With::I)),
            (_, 39) => Some((Do::Msub, With::I)),
            (_, 40) => Some((Do::Add, With::Vector)),
            (_, 41) => Some((Do::Madd, With::Vector)),
            (_, 42) => Some((Do::Mul, With::Vector)),
            (false, 43) => Some((Do::Max, With::Vector)),
            (_, 44) => Some((Do::Sub, With::Vector)),
            (_, 45) => Some((Do::Msub, With::Vector)),
            (false, 47) => Some((Do::Min, With::Vector)),
            _ => None,
        };
        if let Some((op, with)) = arithmetic {
            let out: [u32; 4] = std::array::from_fn(|n| {
                let y = num(match with {
                    With::Lane(l) => b[l],
                    With::Vector => b[n],
                    With::Q => self.q,
                    With::I => self.i,
                });
                let (x, acc) = (num(a[n]), num(self.vacc[n]));
                bits(match op {
                    Do::Add => x + y,
                    Do::Sub => x - y,
                    Do::Mul => x * y,
                    Do::Madd => acc + x * y,
                    Do::Msub => acc - x * y,
                    Do::Max => x.max(y),
                    Do::Min => x.min(y),
                })
            });
            if !matches!(op, Do::Max | Do::Min) {
                self.mac = flags(out, chosen);
            }
            let to = if second { &mut self.vacc } else { &mut self.vf[fd as usize] };
            if second || fd != 0 {
                for n in (0..4).filter(|&n| chosen(n)) {
                    to[n] = out[n];
                }
            }
            return true;
        }
        let set = |s: &mut State, v: [u32; 4]| {
            if ft != 0 {
                for n in (0..4).filter(|&n| chosen(n)) {
                    s.vf[ft as usize][n] = v[n];
                }
            }
        };
        // Lanes that the divisions read are named by two bits each.
        let (fsf, ftf) = ((word >> 21 & 3) as usize, (word >> 23 & 3) as usize);
        match (second, code) {
            // The cross product, in two halves.
            (false, 46) | (true, 46) => {
                let out: [u32; 3] = std::array::from_fn(|n| {
                    let p = num(a[(n + 1) % 3]) * num(b[(n + 2) % 3]);
                    bits(if second { p } else { num(self.vacc[n]) - p })
                });
                self.mac = flags([out[0], out[1], out[2], 0], |n| n < 3);
                if second {
                    self.vacc[..3].copy_from_slice(&out);
                } else if fd != 0 {
                    self.vf[fd as usize][..3].copy_from_slice(&out);
                }
            }
            (false, 48) => self.set_vi(fd, self.vi[(fs & 15) as usize].wrapping_add(self.vi[(ft & 15) as usize])),
            (false, 49) => self.set_vi(fd, self.vi[(fs & 15) as usize].wrapping_sub(self.vi[(ft & 15) as usize])),
            (false, 50) => {
                let imm = ((fd as i32) << 27 >> 27) as u16;
                self.set_vi(ft, self.vi[(fs & 15) as usize].wrapping_add(imm));
            }
            (false, 52) => self.set_vi(fd, self.vi[(fs & 15) as usize] & self.vi[(ft & 15) as usize]),
            (false, 53) => self.set_vi(fd, self.vi[(fs & 15) as usize] | self.vi[(ft & 15) as usize]),
            (true, 16..=19) => {
                let scale = [1.0, 16.0, 4096.0, 32768.0][(code & 3) as usize];
                set(self, a.map(|x| (x as i32 as f32 / scale).to_bits()));
            }
            (true, 20..=23) => {
                let scale = [1.0, 16.0, 4096.0, 32768.0][(code & 3) as usize];
                set(self, a.map(|x| to_int(num(x) * scale)));
            }
            (true, 29) => set(self, a.map(|x| x & 0x7fff_ffff)),
            // Which of x, y, z lie outside of -w to w.
            (true, 31) => {
                let w = num(b[3]).abs();
                let flags = (0..3).fold(0, |all, n| {
                    let x = num(a[n]);
                    all | ((x > w) as u32) << (2 * n) | ((x < -w) as u32) << (2 * n + 1)
                });
                self.clip = (self.clip << 6 | flags) & 0xff_ffff;
            }
            (true, 47 | 59) => {}
            (true, 48) => set(self, a),
            (true, 49) => set(self, [a[1], a[2], a[3], a[0]]),
            // Load and store VU memory, incrementing or decrementing.
            (true, 52 | 54) => {
                let r = (fs & 15) as usize;
                if code == 54 {
                    self.set_vi(fs, self.vi[r].wrapping_sub(1));
                }
                let at = (self.vi[r] as usize & self.vumask as usize) * 4;
                set(self, std::array::from_fn(|n| self.vumem[at + n]));
                if code == 52 {
                    self.set_vi(fs, self.vi[r].wrapping_add(1));
                }
            }
            (true, 53 | 55) => {
                let r = (ft & 15) as usize;
                if code == 55 {
                    self.set_vi(ft, self.vi[r].wrapping_sub(1));
                }
                let at = (self.vi[r] as usize & self.vumask as usize) * 4;
                for n in (0..4).filter(|&n| chosen(n)) {
                    self.vumem[at + n] = a[n];
                }
                if code == 53 {
                    self.set_vi(ft, self.vi[r].wrapping_add(1));
                }
            }
            (true, 56) => {
                let (x, y) = (num(a[fsf]), num(b[ftf]));
                self.q = if y == 0.0 { (a[fsf] ^ b[ftf]) & 0x8000_0000 | MAX } else { bits(x / y) };
            }
            (true, 57) => self.q = bits(num(b[ftf]).abs().sqrt()),
            (true, 58) => {
                let y = num(b[ftf]).abs().sqrt();
                self.q = if y == 0.0 { MAX } else { bits(num(a[fsf]) / y) };
            }
            (true, 60) => self.set_vi(ft, a[fsf] as u16),
            (true, 61) => set(self, [self.vi[(fs & 15) as usize] as i16 as u32; 4]),
            _ => return false,
        }
        true
    }
}

/// The zero and sign flags of the chosen lanes, x in the highest bit of each.
fn flags(v: [u32; 4], chosen: impl Fn(usize) -> bool) -> u32 {
    (0..4).filter(|&n| chosen(n)).fold(0, |all, n| {
        all | ((v[n] & 0x7fff_ffff == 0) as u32) << (3 - n) | (v[n] >> 31) << (7 - n)
    })
}

const fn reg(name: &'static str, ty: Ty, offset: usize) -> RegDesc {
    RegDesc { name, ty, offset: offset as u32 }
}

const NAMES: [&str; 32] = [
    "zero", "at", "v0", "v1", "a0", "a1", "a2", "a3", "t0", "t1", "t2", "t3", "t4", "t5", "t6", "t7", "s0", "s1", "s2",
    "s3", "s4", "s5", "s6", "s7", "t8", "t9", "k0", "k1", "gp", "sp", "fp", "ra",
];
#[rustfmt::skip]
const FLOATS: [&str; 32] = [
    "f0", "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12", "f13", "f14", "f15",
    "f16", "f17", "f18", "f19", "f20", "f21", "f22", "f23", "f24", "f25", "f26", "f27", "f28", "f29", "f30", "f31",
];
#[rustfmt::skip]
const UPPERS: [&str; 31] = [
    "at.u", "v0.u", "v1.u", "a0.u", "a1.u", "a2.u", "a3.u", "t0.u", "t1.u", "t2.u", "t3.u", "t4.u", "t5.u", "t6.u", "t7.u",
    "s0.u", "s1.u", "s2.u", "s3.u", "s4.u", "s5.u", "s6.u", "s7.u", "t8.u", "t9.u", "k0.u", "k1.u", "gp.u", "sp.u", "fp.u", "ra.u",
];

const fn registers() -> [RegDesc; COUNT] {
    let mut all = [reg("", Ty::I64, 0); COUNT];
    let mut n = 0;
    while n < 32 {
        all[n] = reg(NAMES[n], Ty::I64, offset_of!(State, r) + 8 * n);
        all[F0 as usize + n] = reg(FLOATS[n], Ty::I32, offset_of!(State, f) + 4 * n);
        if n > 0 {
            all[UPPER1 as usize + n - 1] = reg(UPPERS[n - 1], Ty::I64, offset_of!(State, up) + 8 * n);
        }
        n += 1;
    }
    all[32] = reg("hi", Ty::I64, offset_of!(State, hi));
    all[33] = reg("lo", Ty::I64, offset_of!(State, lo));
    all[34] = reg("pc", Ty::I32, offset_of!(State, pc));
    all[35] = reg("hi1", Ty::I64, offset_of!(State, hi1));
    all[36] = reg("lo1", Ty::I64, offset_of!(State, lo1));
    all[37] = reg("sa", Ty::I64, offset_of!(State, sa));
    all
}

pub static REGISTERS: [RegDesc; COUNT] = registers();

pub const LAYOUT: StateLayout = StateLayout {
    pc: PC,
    mode: None,
    mode_shift: 0,
    budget_offset: offset_of!(State, budget) as u32,
    depth_offset: offset_of!(State, depth) as u32,
    tick_every_block: false,
};
