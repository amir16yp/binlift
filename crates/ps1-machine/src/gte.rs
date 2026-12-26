//! The geometry transformation engine, coprocessor 2: fixed point vector and
//! matrix arithmetic for perspective and lighting.

/// Data registers are 0..32, control registers follow.
#[derive(Default)]
pub struct Gte {
    d: [u32; 32],
    c: [u32; 32],
    flag: u32,
}

fn lo(v: u32) -> i64 {
    v as u16 as i16 as i64
}
fn hi(v: u32) -> i64 {
    lo(v >> 16)
}

/// The matrices: rotation, light directions, light colours.
const ROTATION: usize = 0;
const LIGHT: usize = 8;
const COLOUR: usize = 16;
/// The vectors added: translation, background and far colour.
const TRANSLATION: usize = 5;
const BACKGROUND: usize = 13;
const FAR: usize = 21;

/// Error bits that are summed up in bit 31 of the flag register.
const ERRORS: u32 = 0x7f87_e000;

impl Gte {
    pub fn data(&self, n: u32) -> u32 {
        match n {
            1 | 3 | 5 | 8..=11 => lo(self.d[n as usize]) as u32,
            7 | 16..=19 => self.d[n as usize] & 0xffff,
            15 => self.d[14],
            28 | 29 => {
                let five = |r: usize| (lo(self.d[r]) >> 7).clamp(0, 31) as u32;
                five(9) | five(10) << 5 | five(11) << 10
            }
            _ => self.d[n as usize & 31],
        }
    }

    pub fn set_data(&mut self, n: u32, v: u32) {
        match n {
            15 => {
                self.d[12] = self.d[13];
                self.d[13] = self.d[14];
                self.d[14] = v;
            }
            28 => {
                for k in 0..3 {
                    self.d[9 + k] = (v >> (5 * k) & 31) << 7;
                }
            }
            29 | 31 => {}
            30 => {
                self.d[30] = v;
                self.d[31] = if (v as i32) < 0 { v.leading_ones() } else { v.leading_zeros() };
            }
            _ => self.d[n as usize & 31] = v,
        }
    }

    pub fn control(&self, n: u32) -> u32 {
        match n {
            // H is unsigned, but reads back sign extended.
            4 | 12 | 20 | 26 | 27 | 29 | 30 => lo(self.c[n as usize]) as u32,
            31 => self.flag,
            _ => self.c[n as usize & 31],
        }
    }

    pub fn set_control(&mut self, n: u32, v: u32) {
        if n == 31 {
            let v = v & 0x7fff_f000;
            self.flag = v | ((v & ERRORS != 0) as u32) << 31;
        } else {
            self.c[n as usize & 31] = v;
        }
    }

    fn matrix(&self, base: usize, row: usize, column: usize) -> i64 {
        let n = row * 3 + column;
        let w = self.c[base + n / 2];
        if n % 2 == 0 {
            lo(w)
        } else {
            hi(w)
        }
    }

    fn vector(&self, n: usize) -> [i64; 3] {
        match n {
            3 => self.ir(),
            _ => [lo(self.d[2 * n]), hi(self.d[2 * n]), lo(self.d[2 * n + 1])],
        }
    }

    fn ir(&self) -> [i64; 3] {
        [lo(self.d[9]), lo(self.d[10]), lo(self.d[11])]
    }

    fn translation(&self, base: usize) -> [i64; 3] {
        std::array::from_fn(|i| (self.c[base + i] as i32 as i64) << 12)
    }

    fn limit(&mut self, v: i64, low: i64, high: i64, bit: u32) -> i64 {
        if v < low || v > high {
            self.flag |= 1 << bit;
        }
        v.clamp(low, high)
    }

    fn set_mac0(&mut self, v: i64) -> i64 {
        if v > i32::MAX as i64 {
            self.flag |= 1 << 16;
        } else if v < i32::MIN as i64 {
            self.flag |= 1 << 15;
        }
        self.d[24] = v as u32;
        v
    }

    /// Store MAC1 to MAC3 and, saturated, IR1 to IR3.
    fn set_mac(&mut self, v: [i64; 3], shift: u32, lm: bool) {
        for (i, &v) in v.iter().enumerate() {
            if v >= 1 << 43 {
                self.flag |= 1 << (30 - i);
            } else if v < -(1 << 43) {
                self.flag |= 1 << (27 - i);
            }
            let mac = (v >> shift) as i32;
            self.d[25 + i] = mac as u32;
            let low = if lm { 0 } else { -0x8000 };
            self.d[9 + i] = self.limit(mac as i64, low, 0x7fff, 24 - i as u32) as u32;
        }
    }

    fn mac(&self) -> [i64; 3] {
        std::array::from_fn(|i| self.d[25 + i] as i32 as i64)
    }

    /// `add + matrix * vector`
    fn transform(&self, base: usize, v: [i64; 3], add: [i64; 3]) -> [i64; 3] {
        std::array::from_fn(|i| add[i] + (0..3).map(|j| self.matrix(base, i, j) * v[j]).sum::<i64>())
    }

    fn push_colour(&mut self) {
        let mut colour = self.d[6] & 0xff00_0000;
        for (i, v) in self.mac().into_iter().enumerate() {
            colour |= (self.limit(v >> 4, 0, 255, 21 - i as u32) as u32) << (8 * i);
        }
        self.d[20] = self.d[21];
        self.d[21] = self.d[22];
        self.d[22] = colour;
    }

    fn rgb(colour: u32) -> [i64; 3] {
        std::array::from_fn(|i| (colour >> (8 * i) & 0xff) as i64)
    }

    /// Blend towards the far colour by IR0.
    fn depth_cue(&mut self, from: [i64; 3], shift: u32, lm: bool) {
        let far = self.translation(FAR);
        self.set_mac(std::array::from_fn(|i| far[i] - from[i]), shift, false);
        let (ir, ir0) = (self.ir(), lo(self.d[8]));
        self.set_mac(std::array::from_fn(|i| ir[i] * ir0 + from[i]), shift, lm);
    }

    /// The light falling on the surface with normal `v`.
    fn light(&mut self, v: usize, shift: u32, lm: bool) {
        let m = self.transform(LIGHT, self.vector(v), [0; 3]);
        self.set_mac(m, shift, lm);
        self.background(shift, lm);
    }

    fn background(&mut self, shift: u32, lm: bool) {
        let m = self.transform(COLOUR, self.ir(), self.translation(BACKGROUND));
        self.set_mac(m, shift, lm);
    }

    /// The colour of the primitive lit by IR.
    fn lit(&self) -> [i64; 3] {
        let (c, ir) = (Self::rgb(self.d[6]), self.ir());
        std::array::from_fn(|i| (c[i] * ir[i]) << 4)
    }

    fn project(&mut self, v: usize, shift: u32, lm: bool, last: bool) {
        let m = self.transform(ROTATION, self.vector(v), self.translation(TRANSLATION));
        self.set_mac(m, shift, lm);
        // IR3 reports saturation of the value shifted by 12, whatever `sf` is.
        if shift == 0 {
            self.flag &= !(1 << 22);
            if !(-0x8000..=0x7fff).contains(&(m[2] >> 12)) {
                self.flag |= 1 << 22;
            }
        }
        let z = self.limit(m[2] >> 12, 0, 0xffff, 18) as u32;
        for i in 16..19 {
            self.d[i] = self.d[i + 1];
        }
        self.d[19] = z;
        let n = self.divide(self.c[26] & 0xffff, z) as i64;
        let ir = self.ir();
        let x = self.set_mac0(n * ir[0] + self.c[24] as i32 as i64) >> 16;
        let y = self.set_mac0(n * ir[1] + self.c[25] as i32 as i64) >> 16;
        let x = self.limit(x, -0x400, 0x3ff, 14) as u16 as u32;
        let y = self.limit(y, -0x400, 0x3ff, 13) as u16 as u32;
        self.set_data(15, x | y << 16);
        if last {
            let p = self.set_mac0(n * lo(self.c[27]) + self.c[28] as i32 as i64);
            self.d[8] = self.limit(p >> 12, 0, 0x1000, 12) as u32;
        }
    }

    /// `h / z` as a 1.16 number, computed as the hardware does.
    fn divide(&mut self, h: u32, z: u32) -> u32 {
        if h >= z * 2 {
            self.flag |= 1 << 17;
            return 0x1ffff;
        }
        let zeros = (z as u16).leading_zeros();
        let n = (h as u64) << zeros;
        let d = z << zeros;
        let index = (d - 0x7fc0) >> 7;
        let u = (0x40000 / (index + 0x100)).div_ceil(2).saturating_sub(0x101) as u64 + 0x101;
        let d = (0x0200_0080 - d as u64 * u) >> 8;
        let d = (0x80 + d * u) >> 8;
        ((n * d + 0x8000) >> 16).min(0x1ffff) as u32
    }

    fn average(&mut self, scale: i64, sum: i64) {
        let m = self.set_mac0(scale * sum);
        self.d[7] = self.limit(m >> 12, 0, 0xffff, 18) as u32;
    }

    pub fn command(&mut self, op: u32) {
        let shift = if op & 1 << 19 != 0 { 12 } else { 0 };
        let lm = op & 1 << 10 != 0;
        self.flag = 0;
        let z = |g: &Gte, n: usize| (g.d[n] & 0xffff) as i64;
        match op & 63 {
            0x01 => self.project(0, shift, lm, true),
            0x30 => {
                for v in 0..3 {
                    self.project(v, shift, lm, v == 2);
                }
            }
            0x06 => {
                let p: [(i64, i64); 3] = std::array::from_fn(|i| (lo(self.d[12 + i]), hi(self.d[12 + i])));
                let area = p[0].0 * (p[1].1 - p[2].1) + p[1].0 * (p[2].1 - p[0].1) + p[2].0 * (p[0].1 - p[1].1);
                self.set_mac0(area);
            }
            0x0c => {
                let d = [0, 1, 2].map(|i| self.matrix(ROTATION, i, i));
                let ir = self.ir();
                let m = [d[1] * ir[2] - d[2] * ir[1], d[2] * ir[0] - d[0] * ir[2], d[0] * ir[1] - d[1] * ir[0]];
                self.set_mac(m, shift, lm);
            }
            0x10 => {
                let c = Self::rgb(self.d[6]).map(|c| c << 16);
                self.depth_cue(c, shift, lm);
                self.push_colour();
            }
            0x2a => {
                for _ in 0..3 {
                    let c = Self::rgb(self.d[20]).map(|c| c << 16);
                    self.depth_cue(c, shift, lm);
                    self.push_colour();
                }
            }
            0x11 => {
                let from = self.ir().map(|v| v << 12);
                self.depth_cue(from, shift, lm);
                self.push_colour();
            }
            0x29 => {
                let from = self.lit();
                self.depth_cue(from, shift, lm);
                self.push_colour();
            }
            0x12 => {
                let base = [ROTATION, LIGHT, COLOUR, COLOUR][(op >> 17 & 3) as usize];
                let v = self.vector((op >> 15 & 3) as usize);
                let add = match op >> 13 & 3 {
                    0 => self.translation(TRANSLATION),
                    1 => self.translation(BACKGROUND),
                    2 => {
                        // A hardware bug loses the far colour and the first column.
                        let m = std::array::from_fn(|i| (1..3).map(|j| self.matrix(base, i, j) * v[j]).sum());
                        return self.finish(m, shift, lm);
                    }
                    _ => [0; 3],
                };
                let m = self.transform(base, v, add);
                self.set_mac(m, shift, lm);
            }
            0x1e | 0x20 => {
                for v in 0..if op & 63 == 0x20 { 3 } else { 1 } {
                    self.light(v, shift, lm);
                    self.push_colour();
                }
            }
            0x1b | 0x3f => {
                for v in 0..if op & 63 == 0x3f { 3 } else { 1 } {
                    self.light(v, shift, lm);
                    let m = self.lit();
                    self.set_mac(m, shift, lm);
                    self.push_colour();
                }
            }
            0x13 | 0x16 => {
                for v in 0..if op & 63 == 0x16 { 3 } else { 1 } {
                    self.light(v, shift, lm);
                    let from = self.lit();
                    self.depth_cue(from, shift, lm);
                    self.push_colour();
                }
            }
            0x1c => {
                self.background(shift, lm);
                let m = self.lit();
                self.set_mac(m, shift, lm);
                self.push_colour();
            }
            0x14 => {
                self.background(shift, lm);
                let from = self.lit();
                self.depth_cue(from, shift, lm);
                self.push_colour();
            }
            0x28 => {
                let ir = self.ir();
                self.set_mac(ir.map(|v| v * v), shift, lm);
            }
            0x2d => self.average(lo(self.c[29]), z(self, 17) + z(self, 18) + z(self, 19)),
            0x2e => self.average(lo(self.c[30]), z(self, 16) + z(self, 17) + z(self, 18) + z(self, 19)),
            0x3d | 0x3e => {
                let (ir, ir0) = (self.ir(), lo(self.d[8]));
                let base = if op & 63 == 0x3e { self.mac().map(|v| v << shift) } else { [0; 3] };
                self.set_mac(std::array::from_fn(|i| base[i] + ir[i] * ir0), shift, lm);
                self.push_colour();
            }
            _ => {}
        }
        if self.flag & ERRORS != 0 {
            self.flag |= 1 << 31;
        }
    }

    fn finish(&mut self, mac: [i64; 3], shift: u32, lm: bool) {
        self.set_mac(mac, shift, lm);
        if self.flag & ERRORS != 0 {
            self.flag |= 1 << 31;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perspective() {
        let mut g = Gte::default();
        // The identity, moved 1000 away; H = 500, centre (160, 120).
        for (n, v) in [(0, 0x1000), (2, 0x1000), (4, 0x1000), (7, 1000), (24, 160 << 16), (25, 120 << 16), (26, 500)] {
            g.set_control(n, v);
        }
        g.set_data(0, (-200i16 as u16 as u32) << 16 | 100);
        g.command(0x0008_0001);
        assert_eq!(g.data(14), 20 << 16 | 210);
        assert_eq!(g.data(19), 1000);
        assert_eq!(g.control(31), 0);
        // Twice the signed area.
        for (n, v) in [(12, 0), (13, 10), (14, 10 << 16)] {
            g.set_data(n, v);
        }
        g.command(0x06);
        assert_eq!(g.data(24), 100);
        g.set_data(30, 0xffff_0000);
        assert_eq!(g.data(31), 16);
    }
}
