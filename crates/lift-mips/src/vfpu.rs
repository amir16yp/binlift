//! The vector unit of the Allegrex.
//!
//! Its 128 registers form eight 4x4 matrices, and an instruction names a single
//! value, a row or a column of two to four, or a square part of a matrix.
//! "Prefix" instructions change how the next one reads its operands (swizzles,
//! signs, constants) and writes its result (clamping, a write mask).
//!
//! Results follow IEEE single precision as the host has it; the console's
//! rounding of the transcendental functions is not reproduced.

use std::f32::consts::FRAC_PI_2;

/// Size of the mask field of a prefix for reading that changes nothing.
const IDENTITY: u32 = 0xe4;

#[repr(C)]
#[derive(Clone, Debug)]
pub struct Vfpu {
    pub v: [u32; 128],
    /// The prefixes for the next instruction; those for reading are kept xored
    /// with the identity, so that all zero is the state at rest.
    s: u32,
    t: u32,
    d: u32,
}

impl Default for Vfpu {
    fn default() -> Vfpu {
        Vfpu { v: [0; 128], s: 0, t: 0, d: 0 }
    }
}

/// Where the lanes of the vector named `name`, of `n` values, are.
pub fn vector(name: u32, n: usize) -> [usize; 4] {
    let (matrix, column) = (name as usize >> 2 & 7, name as usize & 3);
    let turned = n > 1 && name >> 5 & 1 != 0;
    let row = match n {
        1 => name >> 5 & 3,
        3 => name >> 6 & 1,
        _ => name >> 5 & 2,
    } as usize;
    std::array::from_fn(|i| {
        let along = (row + i) & 3;
        matrix * 4 + if turned { along + column * 32 } else { column + along * 32 }
    })
}

/// Where element `i` of column `j` of a square matrix of side `n` is.
fn element(name: u32, n: usize, j: usize, i: usize) -> usize {
    let (matrix, column) = (name as usize >> 2 & 7, name as usize & 3);
    let turned = n > 1 && name >> 5 & 1 != 0;
    let row = match n {
        1 => name >> 5 & 3,
        3 => name >> 6 & 1,
        _ => name >> 5 & 2,
    } as usize;
    let (along, across) = ((row + i) & 3, (column + j) & 3);
    matrix * 4 + if turned { along + across * 32 } else { across + along * 32 }
}

/// The number of lanes an instruction works on.
fn size(word: u32) -> usize {
    1 + (word >> 7 & 1) as usize + 2 * (word >> 15 & 1) as usize
}

/// Whether the word is an instruction [`Vfpu::execute`] carries out.
pub fn known(word: u32) -> bool {
    let (sub, field, low) = (word >> 23 & 7, word >> 21 & 31, word >> 16 & 31);
    match word >> 26 {
        0x18 => matches!(sub, 0 | 1 | 7),
        0x19 => matches!(sub, 0 | 1 | 2 | 4 | 5 | 6),
        0x1b => matches!(sub, 0 | 2 | 3 | 6 | 7),
        0x34 => match field {
            0 => matches!(low, 0..=7 | 16..=24 | 26 | 28),
            1 => matches!(low, 24..=31),
            2 => matches!(low, 4 | 6 | 7),
            3 => true,
            16..=20 => true,
            21 => word >> 20 & 1 == 0 && word >> 16 & 7 != 7,
            _ => false,
        },
        0x37 => true,
        0x3c => match field {
            0..=23 | 29 => true,
            28 => matches!(low & 15, 0 | 3 | 6 | 7),
            _ => false,
        },
        _ => false,
    }
}

fn float(v: u32) -> f32 {
    f32::from_bits(v)
}

fn half(v: u16) -> f32 {
    let sign = (v as u32 >> 15) << 31;
    let (exponent, fraction) = (v >> 10 & 31, v as u32 & 0x3ff);
    match exponent {
        0 => f32::from_bits(sign | (fraction as f32 * 2f32.powi(-24)).to_bits()),
        31 => f32::from_bits(sign | 0x7f80_0000 | fraction),
        e => f32::from_bits(sign | (e as u32 + 112) << 23 | fraction << 13),
    }
}

/// Apply a prefix for reading.
fn swizzle(values: &mut [u32], prefix: u32) {
    let data = prefix ^ IDENTITY;
    if data == IDENTITY {
        return;
    }
    const CONSTANTS: [f32; 8] = [0.0, 1.0, 2.0, 0.5, 3.0, 1.0 / 3.0, 0.25, 1.0 / 6.0];
    let mut old = [0; 4];
    old[..values.len()].copy_from_slice(values);
    for (i, v) in values.iter_mut().enumerate() {
        let from = (data >> (2 * i) & 3) as usize;
        let absolute = data >> (8 + i) & 1;
        *v = if data >> (12 + i) & 1 != 0 {
            CONSTANTS[from + 4 * absolute as usize].to_bits()
        } else {
            old[from] & !(absolute << 31)
        };
        *v ^= (data >> (16 + i) & 1) << 31;
    }
}

impl Vfpu {
    fn read(&self, name: u32, n: usize) -> [u32; 4] {
        let at = vector(name, n);
        std::array::from_fn(|i| if i < n { self.v[at[i]] } else { 0 })
    }

    fn read_s(&self, word: u32, n: usize) -> [u32; 4] {
        let mut v = self.read(word >> 8 & 127, n);
        swizzle(&mut v[..n], self.s);
        v
    }

    fn read_t(&self, word: u32, n: usize) -> [u32; 4] {
        let mut v = self.read(word >> 16 & 127, n);
        swizzle(&mut v[..n], self.t);
        v
    }

    /// Store a result, as the prefix for writing says.
    fn write(&mut self, name: u32, values: &[u32]) {
        let at = vector(name, values.len());
        for (i, &v) in values.iter().enumerate() {
            if self.d >> (8 + i) & 1 != 0 {
                continue;
            }
            self.v[at[i]] = match self.d >> (2 * i) & 3 {
                1 => float(v).clamp(0.0, 1.0).to_bits(),
                3 => float(v).clamp(-1.0, 1.0).to_bits(),
                _ => v,
            };
        }
    }

    fn write_floats(&mut self, name: u32, values: &[f32]) {
        let bits: Vec<u32> = values.iter().map(|v| v.to_bits()).collect();
        self.write(name, &bits);
    }

    /// The matrix named, by column.
    fn matrix(&self, name: u32, n: usize) -> [[f32; 4]; 4] {
        let mut m = [[0.0; 4]; 4];
        for (j, column) in m.iter_mut().enumerate().take(n) {
            for (i, v) in column.iter_mut().enumerate().take(n) {
                *v = float(self.v[element(name, n, j, i)]);
            }
        }
        m
    }

    fn set_matrix(&mut self, name: u32, n: usize, m: &[[f32; 4]; 4]) {
        for (j, column) in m.iter().enumerate().take(n) {
            for (i, v) in column.iter().enumerate().take(n) {
                self.v[element(name, n, j, i)] = v.to_bits();
            }
        }
    }

    /// Read a register, or from 128 on a control register, as `mfv` does. `cc`
    /// is the condition register, which the CPU state keeps.
    pub fn get(&self, index: u32, cc: u32) -> u32 {
        match index {
            0..=127 => self.v[index as usize],
            128 => self.s ^ IDENTITY,
            129 => self.t ^ IDENTITY,
            130 => self.d,
            131 => cc,
            _ => 0,
        }
    }

    pub fn set(&mut self, index: u32, v: u32, cc: &mut u32) {
        match index {
            0..=127 => self.v[index as usize] = v,
            128 => self.s = v ^ IDENTITY,
            129 => self.t = v ^ IDENTITY,
            130 => self.d = v,
            131 => *cc = v,
            _ => {}
        }
    }

    /// Carry out an instruction for which [`known`] holds.
    pub fn execute(&mut self, word: u32, cc: &mut u32) {
        let (sub, field, low) = (word >> 23 & 7, word >> 21 & 31, word >> 16 & 31);
        let (vd, vs, vt) = (word & 127, word >> 8 & 127, word >> 16 & 127);
        let n = size(word);
        match word >> 26 {
            // Prefixes, which stay for the instruction after them.
            0x37 if sub < 6 => {
                match sub >> 1 {
                    0 => self.s = word & 0xf_ffff ^ IDENTITY,
                    1 => self.t = word & 0xf_ffff ^ IDENTITY,
                    _ => self.d = word & 0xfff,
                }
                return;
            }
            // `viim` and `vfim`: a constant in the instruction.
            0x37 => {
                let value = if sub == 6 { word as u16 as i16 as f32 } else { half(word as u16) };
                self.write_floats(vt, &[value]);
            }
            0x18 => {
                let (s, t) = (self.read_s(word, n), self.read_t(word, n));
                let out: [f32; 4] = std::array::from_fn(|i| {
                    let (x, y) = (float(s[i]), float(t[i]));
                    match sub {
                        0 => x + y,
                        1 => x - y,
                        _ => x / y,
                    }
                });
                self.write_floats(vd, &out[..n]);
            }
            0x19 => self.products(word, sub, n),
            0x1b => {
                let (s, t) = (self.read_s(word, n), self.read_t(word, n));
                let (s, t) = (s.map(float), t.map(float));
                if sub == 0 {
                    compare(word & 15, &s[..n], &t[..n], cc);
                } else {
                    let out: [f32; 4] = std::array::from_fn(|i| match sub {
                        2 => s[i].min(t[i]),
                        3 => s[i].max(t[i]),
                        6 => (s[i] >= t[i]) as u32 as f32,
                        _ => (s[i] < t[i]) as u32 as f32,
                    });
                    self.write_floats(vd, &out[..n]);
                }
            }
            0x34 => self.unary(word, field, low, n, cc),
            0x3c => match field {
                // `vmmul`.
                0..=3 => {
                    let (s, t) = (self.matrix(vs, n), self.matrix(vt, n));
                    let out: [[f32; 4]; 4] =
                        std::array::from_fn(|a| std::array::from_fn(|b| (0..n).map(|k| s[b][k] * t[a][k]).sum()));
                    self.set_matrix(vd, n, &out);
                }
                // `vtfm` and `vhtfm`: a matrix times a vector, which may be one
                // short and is then completed with a one.
                4..=15 => {
                    let side = (field >> 2 & 3) as usize + 1;
                    let m = self.matrix(vs, side);
                    let mut t = self.read(vt, n).map(float);
                    if n < side {
                        t[side - 1] = 1.0;
                    }
                    let out: [f32; 4] = std::array::from_fn(|i| (0..side).map(|k| m[i][k] * t[k]).sum());
                    self.write_floats(vd, &out[..side]);
                }
                // `vmscl`.
                16..=19 => {
                    let by = float(self.read(vt, 1)[0]);
                    let m = self.matrix(vs, n).map(|c| c.map(|v| v * by));
                    self.set_matrix(vd, n, &m);
                }
                // `vcrsp.t` and `vqmul.q`.
                20..=23 => {
                    let s = self.read(vs, n).map(float);
                    let t = self.read(vt, n).map(float);
                    let out = if n == 4 {
                        [
                            s[0] * t[3] + s[1] * t[2] - s[2] * t[1] + s[3] * t[0],
                            -s[0] * t[2] + s[1] * t[3] + s[2] * t[0] + s[3] * t[1],
                            s[0] * t[1] - s[1] * t[0] + s[2] * t[3] + s[3] * t[2],
                            -s[0] * t[0] - s[1] * t[1] - s[2] * t[2] + s[3] * t[3],
                        ]
                    } else {
                        [s[1] * t[2] - s[2] * t[1], s[2] * t[0] - s[0] * t[2], s[0] * t[1] - s[1] * t[0], 0.0]
                    };
                    self.write_floats(vd, &out[..n]);
                }
                28 => {
                    let m = match low & 15 {
                        0 => self.matrix(vs, n),
                        3 => std::array::from_fn(|j| std::array::from_fn(|i| (i == j) as u32 as f32)),
                        6 => [[0.0; 4]; 4],
                        _ => [[1.0; 4]; 4],
                    };
                    self.set_matrix(vd, n, &m);
                }
                // `vrot`: a row of a rotation matrix, the angle in quarter
                // turns.
                _ => {
                    let angle = float(self.read_s(word, 1)[0]) * FRAC_PI_2;
                    let (sine, cosine) = angle.sin_cos();
                    let sine = if low & 16 != 0 { -sine } else { sine };
                    let (at, to) = ((low >> 2 & 3) as usize, (low & 3) as usize);
                    let mut out = [if at == to { sine } else { 0.0 }; 4];
                    out[at] = sine;
                    out[to] = cosine;
                    self.write_floats(vd, &out[..n]);
                }
            },
            _ => {}
        }
        (self.s, self.t, self.d) = (0, 0, 0);
    }

    fn products(&mut self, word: u32, sub: u32, n: usize) {
        let vd = word & 127;
        let s = self.read_s(word, n).map(float);
        // `vscl` scales by a single value.
        let t = if sub == 2 {
            let mut t = [self.read(word >> 16 & 127, 1)[0]; 4];
            swizzle(&mut t[..n], self.t);
            t.map(float)
        } else {
            self.read_t(word, n).map(float)
        };
        let dot = |s: [f32; 4]| (0..n).map(|i| s[i] * t[i]).sum::<f32>();
        match sub {
            0 | 2 => {
                let out: [f32; 4] = std::array::from_fn(|i| s[i] * t[i]);
                self.write_floats(vd, &out[..n]);
            }
            1 => self.write_floats(vd, &[dot(s)]),
            // `vhdp`: the last lane of the first operand counts as one.
            4 => {
                let mut s = s;
                s[n - 1] = 1.0;
                self.write_floats(vd, &[dot(s)]);
            }
            // `vcrs.t`, half of a cross product.
            5 => self.write_floats(vd, &[s[1] * t[2], s[2] * t[0], s[0] * t[1]]),
            _ => self.write_floats(vd, &[s[0] * t[1] - s[1] * t[0]]),
        }
    }

    fn unary(&mut self, word: u32, field: u32, low: u32, n: usize, cc: &mut u32) {
        use std::f32::consts::*;
        let (vd, vs) = (word & 127, word >> 8 & 127);
        match field {
            0 => {
                let mut s = self.read_s(word, n);
                if low == 1 {
                    s = s.map(|v| v & !(1 << 31));
                } else if low == 2 {
                    s = s.map(|v| v ^ 1 << 31);
                }
                let out: [u32; 4] = std::array::from_fn(|i| {
                    let x = float(s[i]);
                    match low {
                        0..=2 => return s[i],
                        // A row of the identity, chosen by the destination.
                        3 => (i as u32 == vd & if n > 2 { 3 } else { 1 }) as u32 as f32,
                        4 => x.clamp(0.0, 1.0),
                        5 => x.clamp(-1.0, 1.0),
                        6 => 0.0,
                        7 => 1.0,
                        16 => 1.0 / x,
                        17 => 1.0 / x.sqrt(),
                        18 => (x * FRAC_PI_2).sin(),
                        19 => (x * FRAC_PI_2).cos(),
                        20 => x.exp2(),
                        21 => x.log2(),
                        22 => x.abs().sqrt(),
                        23 => x.asin() / FRAC_PI_2,
                        24 => -1.0 / x,
                        26 => -(x * FRAC_PI_2).sin(),
                        _ => (-x).exp2(),
                    }
                    .to_bits()
                });
                self.write(vd, &out[..n]);
            }
            // Conversions between vectors of integers.
            1 => {
                let s = self.read_s(word, n);
                let mut out = [0u32; 4];
                let count = match low & 7 {
                    // `vuc2i` and `vc2i`: four bytes apart.
                    0 | 1 => {
                        for (i, o) in out.iter_mut().enumerate() {
                            let byte = s[0] >> (8 * i) & 0xff;
                            *o = if low & 7 == 0 { byte * 0x0101_0101 >> 1 } else { byte << 24 };
                        }
                        4
                    }
                    // `vus2i` and `vs2i`: halves apart.
                    2 | 3 => {
                        for i in 0..2 * n.min(2) {
                            let part = s[i / 2] >> (16 * (i % 2)) & 0xffff;
                            out[i] = if low & 7 == 2 { part << 15 } else { part << 16 };
                        }
                        2 * n.min(2)
                    }
                    // `vi2uc` and `vi2c`: the top bits of four, packed.
                    4 | 5 => {
                        for (i, &v) in s.iter().enumerate() {
                            let byte = if low & 7 == 4 { (v as i32).max(0) as u32 >> 23 } else { v >> 24 };
                            out[0] |= (byte & 0xff) << (8 * i);
                        }
                        1
                    }
                    // `vi2us` and `vi2s`.
                    _ => {
                        for i in 0..n.div_ceil(2) * 2 {
                            let v = s[i];
                            let part = if low & 7 == 6 { (v as i32).max(0) as u32 >> 15 } else { v >> 16 };
                            out[i / 2] |= (part & 0xffff) << (16 * (i % 2));
                        }
                        n.div_ceil(2)
                    }
                };
                self.write(vd, &out[..count]);
            }
            2 => {
                let s = self.read_s(word, n).map(float);
                match low {
                    // `vocp`: what is missing to one.
                    4 => {
                        let out = s.map(|x| 1.0 - x);
                        self.write_floats(vd, &out[..n]);
                    }
                    // `vfad` and `vavg`.
                    _ => {
                        let sum: f32 = s[..n].iter().sum();
                        self.write_floats(vd, &[if low == 6 { sum } else { sum / n as f32 }]);
                    }
                }
            }
            3 => {
                let ln10 = LN_10;
                #[rustfmt::skip]
                let constants = [
                    0.0, f32::MAX, SQRT_2, FRAC_1_SQRT_2, FRAC_2_SQRT_PI, FRAC_2_PI, FRAC_1_PI, FRAC_PI_4, FRAC_PI_2,
                    PI, E, LOG2_E, LOG10_E, LN_2, ln10, TAU, FRAC_PI_6, LOG10_2, LOG2_10, 0.866_025_4,
                ];
                let value = constants.get(low as usize).copied().unwrap_or(0.0);
                self.write_floats(vd, &[value; 4][..n]);
            }
            // `vf2in`, `vf2iz`, `vf2iu` and `vf2id`: to fixed point, rounding
            // to even, to zero, up and down.
            16..=19 => {
                let s = self.read_s(word, n);
                let out: [u32; 4] = std::array::from_fn(|i| {
                    let v = float(s[i]) as f64 * (1u64 << low) as f64;
                    if v.is_nan() {
                        return i32::MAX as u32;
                    }
                    let v = match field {
                        16 => v.round_ties_even(),
                        17 => v.trunc(),
                        18 => v.ceil(),
                        _ => v.floor(),
                    };
                    v as i32 as u32
                });
                self.write(vd, &out[..n]);
            }
            // `vi2f`.
            20 => {
                let s = self.read_s(word, n);
                let out: [f32; 4] = std::array::from_fn(|i| (s[i] as i32 as f64 / (1u64 << low) as f64) as f32);
                self.write_floats(vd, &out[..n]);
            }
            // `vcmovt` and `vcmovf`: by one condition bit, or lane by lane.
            _ => {
                let s = self.read(vs, n);
                let mut s = s;
                swizzle(&mut s[..n], self.s);
                let mut out = self.read(vd, n);
                swizzle(&mut out[..n], self.t);
                let wanted = word >> 19 & 1 == 0;
                let which = word >> 16 & 7;
                for i in 0..n {
                    let bit = if which == 6 { i as u32 } else { which };
                    if (*cc >> bit & 1 != 0) == wanted {
                        out[i] = s[i];
                    }
                }
                self.write(vd, &out[..n]);
            }
        }
    }
}

/// `vcmp`: a bit per lane, then whether any and whether all of them hold.
fn compare(how: u32, s: &[f32], t: &[f32], cc: &mut u32) {
    let (mut bits, mut any, mut all, mut affected) = (0, 0, 1, 0x30);
    for (i, (&x, &y)) in s.iter().zip(t).enumerate() {
        let holds = match how & 7 {
            _ if how < 8 => match how {
                0 => false,
                1 => x == y,
                2 => x < y,
                3 => x <= y,
                4 => true,
                5 => x != y,
                6 => x >= y,
                _ => x > y,
            },
            // Zero, not a number, infinite, either of these; then their
            // opposites.
            0 => x == 0.0,
            1 => x.is_nan(),
            2 => x.is_infinite(),
            3 => !x.is_finite(),
            4 => x != 0.0,
            5 => !x.is_nan(),
            6 => !x.is_infinite(),
            _ => x.is_finite(),
        } as u32;
        bits |= holds << i;
        any |= holds;
        all &= holds;
        affected |= 1 << i;
    }
    *cc = *cc & !affected | (bits | any << 4 | all << 5) & affected;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(unit: &mut Vfpu, word: u32) -> u32 {
        assert!(known(word), "{word:#010x}");
        let mut cc = 0;
        unit.execute(word, &mut cc);
        cc
    }

    /// The quad at column `c` of matrix 0, and the row `r` of it.
    fn column(unit: &Vfpu, name: u32) -> [f32; 4] {
        unit.read(name, 4).map(float)
    }

    #[test]
    fn registers() {
        // Column 1 of matrix 0 is every fourth register; row 1 is a run.
        assert_eq!(vector(1, 4), [1, 33, 65, 97]);
        assert_eq!(vector(0x21, 4), [32, 33, 34, 35]);
    }

    #[test]
    fn arithmetic() {
        let mut u = Vfpu::default();
        for (i, v) in [1.0f32, 2.0, 3.0, 4.0].into_iter().enumerate() {
            u.v[vector(0, 4)[i]] = v.to_bits();
        }
        // `vadd.q C010, C000, C000`.
        run(&mut u, 0x6000_8081);
        assert_eq!(column(&u, 1), [2.0, 4.0, 6.0, 8.0]);
        // `vpfxs [-x, |y|, 1, w]`, then `vmov.q C020, C000`.
        run(&mut u, 0xdc00_0000 | 1 << 16 | 1 << 9 | 1 << 14 | 1 << 2 | 1 << 4 | 3 << 6);
        run(&mut u, 0xd000_8080 | 2);
        assert_eq!(column(&u, 2), [-1.0, 2.0, 1.0, 4.0]);
        // The prefix is used up.
        run(&mut u, 0xd000_8080 | 3);
        assert_eq!(column(&u, 3), [1.0, 2.0, 3.0, 4.0]);
        // `vdot.q S000, C000, C000`: 30.
        let mut v = u.clone();
        run(&mut v, 0x6480_8080 | 1 << 2);
        assert_eq!(float(v.v[1 * 4]), 30.0);
        // `vmidt.q M100`, then `vtfm4.q` of it with C000.
        run(&mut u, 0xf383_8080 | 4);
        run(&mut u, 0xf180_8080 | 0 << 16 | 4 << 8 | 8);
        assert_eq!(column(&u, 8), [1.0, 2.0, 3.0, 4.0]);
        // `vcmp.q GT, C010, C000` holds in every lane.
        let cc = run(&mut u, 0x6c00_8087 | 0 << 16 | 1 << 8);
        assert_eq!(cc, 0x3f);
    }
}
