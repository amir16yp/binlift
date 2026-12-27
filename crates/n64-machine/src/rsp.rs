//! The signal processor (RSP): a 32-bit MIPS with a vector unit of eight 16-bit
//! lanes, running the microcode that a program puts in its instruction memory.
//! It is interpreted. Registers 0 is the most significant end of memory, as is
//! lane 0 of a vector.

pub mod native;
pub mod recompile;

use std::sync::OnceLock;

/// Data memory in the first half, instruction memory in the second.
pub type SpMemory = [u8; 0x2000];

type Vector = [u16; 8];

/// What an instruction needs from outside the processor.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    /// Read coprocessor 0 register `reg` into register `rt`.
    Read { rt: u32, reg: u32 },
    Write { reg: u32, value: u32 },
    Break,
}

#[derive(Clone, PartialEq)]
#[repr(C)]
pub struct Rsp {
    pub r: [u32; 32],
    pub v: [Vector; 32],
    /// 48 bits a lane, kept sign extended.
    acc: [i64; 8],
    /// Carry (low byte) and "not equal" (high byte) of additions.
    vco: u16,
    /// The results of comparisons.
    vcc: u16,
    vce: u8,
    div_in: u16,
    div_out: u16,
    /// Whether `div_in` holds the upper half of the next divisor.
    div_high: bool,
    pc: u32,
    next: u32,
}

impl Default for Rsp {
    fn default() -> Self {
        Rsp {
            r: [0; 32],
            v: [[0; 8]; 32],
            acc: [0; 8],
            vco: 0,
            vcc: 0,
            vce: 0,
            div_in: 0,
            div_out: 0,
            div_high: false,
            pc: 0,
            next: 4,
        }
    }
}

/// Reciprocals and inverse square roots of the leading bits of a number.
fn tables() -> &'static ([u16; 512], [u16; 512]) {
    static TABLES: OnceLock<([u16; 512], [u16; 512])> = OnceLock::new();
    TABLES.get_or_init(|| {
        let reciprocal = std::array::from_fn(|n| match n {
            0 => 0xffff,
            _ => (((1u64 << 34) / (n as u64 + 512) + 1) >> 8) as u16,
        });
        let root = std::array::from_fn(|n| {
            let a = (n as u64 + 512) >> (n % 2);
            let mut b = 1u64 << 17;
            while a * (b + 1) * (b + 1) < 1 << 44 {
                b += 1;
            }
            (b >> 1) as u16
        });
        (reciprocal, root)
    })
}

fn divide(input: i32, root: bool) -> u32 {
    let mask = input >> 31;
    let mut data = input ^ mask;
    if input > -32768 {
        data -= mask;
    }
    if data == 0 {
        return 0x7fff_ffff;
    }
    if input == -32768 {
        return 0xffff_0000;
    }
    let shift = (data as u32).leading_zeros();
    let index = (((data as u32) << shift) & 0x7fc0_0000) >> 22;
    let (reciprocals, roots) = tables();
    let (value, down) = if root {
        (roots[(index & 0x1fe | shift & 1) as usize], (31 - shift) >> 1)
    } else {
        (reciprocals[index as usize], 31 - shift)
    };
    ((0x1_0000 | value as u32) << 14) >> down ^ mask as u32
}

/// The lane of the second operand that lane `n` takes with element `e`.
fn pick(e: u32, n: usize) -> usize {
    let e = e as usize;
    match e {
        0 | 1 => n,
        2 | 3 => n & !1 | e & 1,
        4..=7 => n & !3 | e & 3,
        _ => e & 7,
    }
}

fn byte_of(v: &Vector, n: u32) -> u8 {
    let n = (n & 15) as usize;
    (v[n / 2] >> (8 * (1 - n % 2))) as u8
}

fn set_byte(v: &mut Vector, n: u32, b: u8) {
    let n = (n & 15) as usize;
    let shift = 8 * (1 - n % 2);
    v[n / 2] = v[n / 2] & !(0xff << shift) | (b as u16) << shift;
}

fn wrap48(v: i64) -> i64 {
    v << 16 >> 16
}

fn clamp_signed(v: i64) -> u16 {
    v.clamp(-32768, 32767) as i16 as u16
}

/// The low part of the accumulator, unless the value above it overflowed.
fn clamp_low(acc: i64) -> u16 {
    match acc >> 16 {
        v if v < -32768 => 0,
        v if v > 32767 => 0xffff,
        _ => acc as u16,
    }
}

fn clamp_unsigned(acc: i64) -> u16 {
    match acc >> 16 {
        v if v < 0 => 0,
        v if v > 32767 => 0xffff,
        v => v as u16,
    }
}

impl Rsp {
    pub fn pc(&self) -> u32 {
        self.pc
    }

    pub fn jump(&mut self, pc: u32) {
        self.pc = pc & 0xffc;
        self.next = (self.pc + 4) & 0xffc;
    }

    pub fn set(&mut self, r: u32, v: u32) {
        if r != 0 {
            self.r[r as usize] = v;
        }
    }

    /// Run one instruction.
    pub fn step(&mut self, m: &mut SpMemory) -> Option<Action> {
        let at = 0x1000 + self.pc as usize;
        let word = u32::from_be_bytes(m[at..at + 4].try_into().expect("four bytes"));
        let after = self.pc + 4;
        self.pc = self.next;
        self.next = (self.next + 4) & 0xffc;
        self.execute(word, after, m)
    }

    fn branch(&mut self, taken: bool, target: u32) {
        if taken {
            self.next = target & 0xffc;
        }
    }

    /// `after` is the address of the delay slot.
    fn execute(&mut self, word: u32, after: u32, m: &mut SpMemory) -> Option<Action> {
        let (rs, rt, rd) = (word >> 21 & 31, word >> 16 & 31, word >> 11 & 31);
        let (s, t) = (self.r[rs as usize], self.r[rt as usize]);
        let simm = word as u16 as i16 as u32;
        let imm = word & 0xffff;
        let relative = after.wrapping_add(simm << 2);
        let link = (after + 4) & 0xffc;
        let address = s.wrapping_add(simm);
        match word >> 26 {
            0 => {
                let shift = word >> 6 & 31;
                let v = match word & 63 {
                    0 => t << shift,
                    2 => t >> shift,
                    3 => (t as i32 >> shift) as u32,
                    4 => t << (s & 31),
                    6 => t >> (s & 31),
                    7 => (t as i32 >> (s & 31)) as u32,
                    8 => {
                        self.branch(true, s);
                        return None;
                    }
                    9 => {
                        self.branch(true, s);
                        link
                    }
                    13 => return Some(Action::Break),
                    32 | 33 => s.wrapping_add(t),
                    34 | 35 => s.wrapping_sub(t),
                    36 => s & t,
                    37 => s | t,
                    38 => s ^ t,
                    39 => !(s | t),
                    42 => ((s as i32) < t as i32) as u32,
                    43 => (s < t) as u32,
                    _ => return None,
                };
                self.set(rd, v);
            }
            1 => {
                let taken = if rt & 1 == 0 { (s as i32) < 0 } else { s as i32 >= 0 };
                if rt & 16 != 0 {
                    self.set(31, link);
                }
                self.branch(taken, relative);
            }
            2 => self.branch(true, word << 2),
            3 => {
                self.set(31, link);
                self.branch(true, word << 2);
            }
            4 => self.branch(s == t, relative),
            5 => self.branch(s != t, relative),
            6 => self.branch(s as i32 <= 0, relative),
            7 => self.branch(s as i32 > 0, relative),
            8 | 9 => self.set(rt, address),
            10 => self.set(rt, ((s as i32) < simm as i32) as u32),
            11 => self.set(rt, (s < simm) as u32),
            12 => self.set(rt, s & imm),
            13 => self.set(rt, s | imm),
            14 => self.set(rt, s ^ imm),
            15 => self.set(rt, imm << 16),
            16 => match rs {
                0 => return Some(Action::Read { rt, reg: rd }),
                4 => return Some(Action::Write { reg: rd, value: t }),
                _ => {}
            },
            18 => self.coprocessor(word),
            32 | 33 | 35 | 36 | 37 | 39 => {
                let size = match word >> 26 {
                    32 | 36 => 1,
                    33 | 37 => 2,
                    _ => 4,
                };
                let v = (0..size).fold(0, |v, n| v << 8 | m[(address.wrapping_add(n) & 0xfff) as usize] as u32);
                let v = match word >> 26 {
                    32 => v as u8 as i8 as u32,
                    33 => v as u16 as i16 as u32,
                    _ => v,
                };
                self.set(rt, v);
            }
            40 | 41 | 43 => {
                let size = match word >> 26 {
                    40 => 1,
                    41 => 2,
                    _ => 4,
                };
                for n in 0..size {
                    m[(address.wrapping_add(n) & 0xfff) as usize] = (t >> (8 * (size - 1 - n))) as u8;
                }
            }
            50 => self.load(word, m),
            58 => self.store(word, m),
            _ => {}
        }
        None
    }

    #[inline(always)]
    fn coprocessor(&mut self, word: u32) {
        if word >> 25 & 1 != 0 {
            return self.vector(word);
        }
        let (rt, rd, e) = (word >> 16 & 31, (word >> 11 & 31) as usize, word >> 7 & 15);
        let t = self.r[rt as usize];
        match word >> 21 & 31 {
            0 => {
                let v = (byte_of(&self.v[rd], e) as u16) << 8 | byte_of(&self.v[rd], e + 1) as u16;
                self.set(rt, v as i16 as u32);
            }
            2 => {
                let v = match rd & 3 {
                    0 => self.vco,
                    1 => self.vcc,
                    _ => self.vce as u16,
                };
                self.set(rt, v as i16 as u32);
            }
            4 => {
                set_byte(&mut self.v[rd], e, (t >> 8) as u8);
                if e < 15 {
                    set_byte(&mut self.v[rd], e + 1, t as u8);
                }
            }
            6 => match rd & 3 {
                0 => self.vco = t as u16,
                1 => self.vcc = t as u16,
                _ => self.vce = t as u8,
            },
            _ => {}
        }
    }

    fn set_low(&mut self, n: usize, v: u16) {
        self.acc[n] = self.acc[n] & !0xffff | v as i64;
    }

    /// Arithmetic on all lanes.
    #[inline(always)]
    fn vector(&mut self, word: u32) {
        let (e, vt, vs, vd) = (word >> 21 & 15, (word >> 16 & 31) as usize, (word >> 11 & 31) as usize, (word >> 6 & 31) as usize);
        let funct = word & 63;
        let s = self.v[vs];
        let second = self.v[vt];
        let t: Vector = std::array::from_fn(|n| second[pick(e, n)]);
        let mut d = self.v[vd];
        match funct {
            // Multiplications, some adding to the accumulator.
            0..=1 | 4..=9 | 12..=15 => {
                for n in 0..8 {
                    let (a, b) = (s[n] as i16 as i64, t[n] as i16 as i64);
                    let (ua, ub) = (s[n] as i64, t[n] as i64);
                    let product = match funct {
                        0 | 1 => a * b * 2 + 0x8000,
                        8 | 9 => a * b * 2,
                        4 | 12 => (ua * ub) >> 16,
                        5 | 13 => a * ub,
                        6 | 14 => ua * b,
                        _ => (a * b) << 16,
                    };
                    let old = if funct >= 8 { self.acc[n] } else { 0 };
                    let acc = wrap48(old.wrapping_add(product));
                    self.acc[n] = acc;
                    d[n] = match funct {
                        1 | 9 => clamp_unsigned(acc),
                        4 | 6 | 12 | 14 => clamp_low(acc),
                        _ => clamp_signed(acc >> 16),
                    };
                }
            }
            16 | 17 => {
                for n in 0..8 {
                    let carry = (self.vco >> n & 1) as i32;
                    let (a, b) = (s[n] as i16 as i32, t[n] as i16 as i32);
                    let v = if funct == 16 { a + b + carry } else { a - b - carry };
                    self.set_low(n, v as u16);
                    d[n] = clamp_signed(v as i64);
                }
                self.vco = 0;
            }
            // `vabs`
            19 => {
                for n in 0..8 {
                    let (a, b) = (s[n] as i16, t[n] as i16);
                    let (low, v) = match a.signum() {
                        -1 => (b.wrapping_neg(), b.saturating_neg()),
                        0 => (0, 0),
                        _ => (b, b),
                    };
                    self.set_low(n, low as u16);
                    d[n] = v as u16;
                }
            }
            // `vaddc`, `vsubc`
            20 | 21 => {
                self.vco = 0;
                for n in 0..8 {
                    let v = if funct == 20 { s[n] as i32 + t[n] as i32 } else { s[n] as i32 - t[n] as i32 };
                    let carry = if funct == 20 { v > 0xffff } else { v < 0 };
                    self.vco |= (carry as u16) << n;
                    if funct == 21 {
                        self.vco |= ((v != 0) as u16) << (8 + n);
                    }
                    d[n] = v as u16;
                    self.set_low(n, d[n]);
                }
            }
            // `vsar`: a part of the accumulator.
            29 => {
                for n in 0..8 {
                    d[n] = match e {
                        8 => (self.acc[n] >> 32) as u16,
                        9 => (self.acc[n] >> 16) as u16,
                        10 => self.acc[n] as u16,
                        _ => 0,
                    };
                }
            }
            // `vlt`, `veq`, `vne`, `vge`, `vmrg`
            32..=35 | 39 => {
                let mut vcc = 0;
                for n in 0..8 {
                    let (a, b) = (s[n] as i16, t[n] as i16);
                    let (carry, unequal) = (self.vco >> n & 1 != 0, self.vco >> (8 + n) & 1 != 0);
                    let holds = match funct {
                        32 => a < b || a == b && carry && unequal,
                        33 => a == b && !unequal,
                        34 => a != b || unequal,
                        35 => a > b || a == b && !(carry && unequal),
                        _ => self.vcc >> n & 1 != 0,
                    };
                    vcc |= (holds as u16) << n;
                    d[n] = if holds { s[n] } else { t[n] };
                    self.set_low(n, d[n]);
                }
                if funct != 39 {
                    self.vcc = vcc;
                    self.vce = 0;
                }
                self.vco = 0;
            }
            36..=38 => d = self.clip(funct, &s, &t),
            40..=45 => {
                for n in 0..8 {
                    let v = match funct {
                        40 | 41 => s[n] & t[n],
                        42 | 43 => s[n] | t[n],
                        _ => s[n] ^ t[n],
                    };
                    d[n] = if funct & 1 != 0 { !v } else { v };
                    self.set_low(n, d[n]);
                }
            }
            // Reciprocals and moves write one lane; `vs` names it.
            48..=54 => {
                let de = vs & 7;
                let one = second[(e & 7) as usize];
                for n in 0..8 {
                    self.set_low(n, t[n]);
                }
                match funct {
                    51 => d[de] = t[de],
                    50 | 54 => {
                        self.div_high = true;
                        self.div_in = one;
                        d[de] = self.div_out;
                    }
                    _ => {
                        let low = matches!(funct, 49 | 53);
                        let input = if low && self.div_high {
                            (self.div_in as u32) << 16 | one as u32
                        } else {
                            one as i16 as u32
                        };
                        let result = divide(input as i32, funct >= 52);
                        self.div_high = false;
                        self.div_out = (result >> 16) as u16;
                        d[de] = result as u16;
                    }
                }
            }
            // `vnop` and `vnull`
            55 | 63 => return,
            _ => {
                for n in 0..8 {
                    self.set_low(n, s[n].wrapping_add(t[n]));
                    d[n] = 0;
                }
            }
        }
        self.v[vd] = d;
    }

    /// `vcl`, `vch` and `vcr`, which clip a value to a range.
    fn clip(&mut self, funct: u32, s: &Vector, t: &Vector) -> Vector {
        let mut d = [0; 8];
        let (vco, vce) = (self.vco, self.vce);
        let (mut new_vco, mut new_vce) = (0u16, 0u8);
        for n in 0..8 {
            let bit = |v: u16, at: usize| v >> at & 1 != 0;
            let (mut low, mut high) = (bit(self.vcc, n), bit(self.vcc, 8 + n));
            let (a, b) = (s[n] as i16 as i32, t[n] as i16 as i32);
            let signs_differ = (a ^ b) < 0;
            let v = match funct {
                36 => {
                    let (carry, unequal) = (bit(vco, n), bit(vco, 8 + n));
                    if carry {
                        if !unequal {
                            let sum = s[n] as u32 + t[n] as u32;
                            let (zero, over) = (sum & 0xffff == 0, sum > 0xffff);
                            low = if vce >> n & 1 != 0 { zero || !over } else { zero && !over };
                        }
                        if low { t[n].wrapping_neg() } else { s[n] }
                    } else {
                        if !unequal {
                            high = s[n] >= t[n];
                        }
                        if high { t[n] } else { s[n] }
                    }
                }
                37 => {
                    let (v, difference) = if signs_differ {
                        let sum = a + b;
                        (low, high) = (sum <= 0, b < 0);
                        new_vco |= 1 << n;
                        new_vce |= ((sum == -1) as u8) << n;
                        (if low { t[n].wrapping_neg() } else { s[n] }, sum)
                    } else {
                        let difference = a - b;
                        (low, high) = (b < 0, difference >= 0);
                        (if high { t[n] } else { s[n] }, difference)
                    };
                    new_vco |= ((difference != 0 && s[n] != !t[n]) as u16) << (8 + n);
                    v
                }
                _ => {
                    if signs_differ {
                        (high, low) = (b < 0, a + b < 0);
                        if low { !t[n] } else { s[n] }
                    } else {
                        (low, high) = (b < 0, a - b >= 0);
                        if high { t[n] } else { s[n] }
                    }
                }
            };
            self.vcc = self.vcc & !(0x101 << n) | (low as u16) << n | (high as u16) << (8 + n);
            self.set_low(n, v);
            d[n] = v;
        }
        (self.vco, self.vce) = (new_vco, new_vce);
        d
    }

    /// The fields of `lwc2` and `swc2`: register, kind, element and address.
    fn transfer(&self, word: u32) -> (usize, u32, u32, u32) {
        let (base, vt, kind, e) = (word >> 21 & 31, (word >> 16 & 31) as usize, word >> 11 & 31, word >> 7 & 15);
        let offset = ((word as i32) << 25 >> 25) as u32;
        let scale = [1, 2, 4, 8, 16, 16, 8, 8, 16, 16, 16, 16].get(kind as usize).copied().unwrap_or(1);
        (vt, kind, e, self.r[base as usize].wrapping_add(offset.wrapping_mul(scale)))
    }

    #[inline(always)]
    fn load(&mut self, word: u32, m: &SpMemory) {
        let (vt, kind, e, address) = self.transfer(word);
        let read = |a: u32| m[(a & 0xfff) as usize];
        let v = &mut self.v[vt];
        match kind {
            0..=3 => {
                for n in 0..(1 << kind).min(16 - e) {
                    set_byte(v, e + n, read(address.wrapping_add(n)));
                }
            }
            // Up to the end of the aligned quad.
            4 => {
                let end = (16 + e - (address & 15)).min(16);
                for n in e..end {
                    set_byte(v, n, read(address.wrapping_add(n - e)));
                }
            }
            // And the rest of it, which starts the quad.
            5 => {
                let start = 16 - (address & 15) + e;
                for (i, n) in (start..16).enumerate() {
                    set_byte(v, n, read((address & !15).wrapping_add(i as u32)));
                }
            }
            // Bytes to lanes.
            6..=8 => {
                let index = (address & 7).wrapping_sub(e);
                let step = if kind == 8 { 2 } else { 1 };
                for n in 0..8 {
                    let at = (address & !7).wrapping_add(index.wrapping_add(n * step) & 15);
                    v[n as usize] = (read(at) as u16) << if kind == 6 { 8 } else { 7 };
                }
            }
            9 => {
                let index = (address & 7).wrapping_sub(e);
                let mut all = [0u16; 8];
                for n in 0..4 {
                    for (half, lane) in [(0, n), (8, n + 4)] {
                        let at = (address & !7).wrapping_add(index.wrapping_add(n * 4 + half) & 15);
                        all[lane as usize] = (read(at) as u16) << 7;
                    }
                }
                for n in e..(e + 8).min(16) {
                    set_byte(v, n, byte_of(&all, n));
                }
            }
            // A diagonal of eight registers.
            11 => {
                let begin = address & !7;
                let mut at = (e + (address & 8)) & 15;
                for n in 0..8 {
                    let register = (vt & !7) + ((e as usize / 2 + n) & 7);
                    for half in 0..2 {
                        set_byte(&mut self.v[register], n as u32 * 2 + half, read(begin.wrapping_add(at)));
                        at = (at + 1) & 15;
                    }
                }
            }
            _ => {}
        }
    }

    #[inline(always)]
    fn store(&mut self, word: u32, m: &mut SpMemory) {
        let (vt, kind, e, address) = self.transfer(word);
        let mut write = |a: u32, v: u8| m[(a & 0xfff) as usize] = v;
        let v = self.v[vt];
        match kind {
            0..=4 => {
                let length = if kind == 4 { 16 - (address & 15) } else { 1 << kind };
                for n in 0..length {
                    write(address.wrapping_add(n), byte_of(&v, e + n));
                }
            }
            5 => {
                let length = address & 15;
                for n in 0..length {
                    write((address & !15).wrapping_add(n), byte_of(&v, e + n + 16 - length));
                }
            }
            6 | 7 => {
                for n in 0..8 {
                    let at = (e + n) & 15;
                    let byte = if (at < 8) == (kind == 6) {
                        byte_of(&v, (at & 7) * 2)
                    } else {
                        (v[(at & 7) as usize] >> 7) as u8
                    };
                    write(address.wrapping_add(n), byte);
                }
            }
            8 => {
                for n in 0..8 {
                    let b = e + n * 2;
                    let byte = byte_of(&v, b) << 1 | byte_of(&v, b + 1) >> 7;
                    write((address & !7).wrapping_add(((address & 7) + n * 2) & 15), byte);
                }
            }
            9 => {
                let lanes: Option<[usize; 4]> = match e {
                    0 | 15 => Some([0, 1, 2, 3]),
                    1 => Some([6, 7, 4, 5]),
                    4 => Some([1, 2, 3, 0]),
                    5 => Some([7, 4, 5, 6]),
                    8 => Some([4, 5, 6, 7]),
                    11 => Some([3, 0, 1, 2]),
                    12 => Some([5, 6, 7, 4]),
                    _ => None,
                };
                for n in 0..4 {
                    let byte = lanes.map_or(0, |l| (v[l[n]] >> 7) as u8);
                    write((address & !7).wrapping_add(((address & 7) + n as u32 * 4) & 15), byte);
                }
            }
            10 => {
                for n in 0..16 {
                    write((address & !7).wrapping_add(((address & 7) + n) & 15), byte_of(&v, e + n));
                }
            }
            11 => {
                let mut element = 16 - (e & !1);
                let mut at = (address & 7).wrapping_sub(e & !1);
                for n in 0..8 {
                    for _ in 0..2 {
                        write((address & !7).wrapping_add(at & 15), byte_of(&self.v[(vt & !7) + n], element));
                        element += 1;
                        at = at.wrapping_add(1);
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A vector instruction `funct vd, vs, vt[e]`.
    fn op(funct: u32, vd: u32, vs: u32, vt: u32, e: u32) -> u32 {
        0x4a00_0000 | e << 21 | vt << 16 | vs << 11 | vd << 6 | funct
    }

    fn run(r: &mut Rsp, words: &[u32]) {
        let mut m = [0; 0x2000];
        for &w in words {
            r.execute(w, 0, &mut m);
        }
    }

    #[test]
    fn arithmetic_and_clamping() {
        let mut r = Rsp::default();
        r.v[1] = [0x7fff, 0x8000, 1, 2, 3, 4, 0x4000, 0xffff];
        r.v[2] = [0x7fff, 0x8000, 10, 20, 30, 40, 0x4000, 2];
        run(&mut r, &[op(16, 3, 1, 2, 0)]);
        assert_eq!(r.v[3], [0x7fff, 0x8000, 11, 22, 33, 44, 0x7fff, 1], "vadd");
        run(&mut r, &[op(0, 3, 1, 2, 0)]);
        assert_eq!((r.v[3][0], r.v[3][1], r.v[3][6]), (0x7ffe, 0x7fff, 0x2000), "vmulf");
        // Every lane takes lane 2.
        run(&mut r, &[op(7, 3, 1, 2, 10), op(29, 4, 0, 0, 9)]);
        assert_eq!((r.v[3][3], r.v[4][3]), (20, 20), "vmudh keeps the product above bit 16");
        // Carries of the low halves reach the high ones.
        r.v[1] = [0xffff; 8];
        r.v[2] = [1; 8];
        run(&mut r, &[op(20, 3, 1, 2, 0), op(16, 4, 0, 0, 0)]);
        assert_eq!((r.v[3], r.v[4]), ([0; 8], [1; 8]));
    }

    #[test]
    fn comparison_and_selection() {
        let mut r = Rsp::default();
        r.v[1] = [5, 0xfffb, 7, 7, 0, 100, 0x8000, 1];
        r.v[2] = [6, 6, 6, 6, 0, 6, 6, 6];
        run(&mut r, &[op(32, 3, 1, 2, 0)]);
        assert_eq!(r.v[3], [5, 0xfffb, 6, 6, 0, 6, 0x8000, 1], "vlt");
        assert_eq!(r.vcc, 0b1100_0011);
    }

    #[test]
    fn clipping() {
        let mut r = Rsp::default();
        r.v[1] = [10, -10i16 as u16, 3, -3i16 as u16, 5, -5i16 as u16, 0, 100];
        r.v[2] = [5; 8];
        run(&mut r, &[op(37, 3, 1, 2, 0)]);
        assert_eq!(r.v[3], [5, -5i16 as u16, 3, -3i16 as u16, 5, -5i16 as u16, 0, 5], "vch");
    }

    #[test]
    fn reciprocals() {
        // About 2^31 / x, with the leading bits of x only.
        assert_eq!(divide(1, false), 0x7fff_c000);
        assert!((divide(1000, false) as i64 - (1 << 31) / 1000).abs() < 4000);
        assert_eq!(divide(-1000, false), !divide(1000, false));
        assert_eq!(divide(0, false), 0x7fff_ffff);
        let root = divide(0x10000, true);
        assert!((root as i64 - 0x7f_ffff).abs() < 0x400, "{root:#x}");
    }

    #[test]
    fn vector_memory() {
        let mut r = Rsp::default();
        let mut m = [0; 0x2000];
        for n in 0..64 {
            m[n] = n as u8;
        }
        r.r[1] = 3;
        // `lqv $v1[0], 0($1)` and `lrv $v1[0], 16($1)` together read bytes 3 to 18.
        r.execute(0xc821_2000, 0, &mut m);
        r.execute(0xc821_2801, 0, &mut m);
        assert_eq!(r.v[1], [0x0304, 0x0506, 0x0708, 0x090a, 0x0b0c, 0x0d0e, 0x0f10, 0x1112]);
        // `sqv` and `srv` write them back to where they came from.
        r.r[2] = 35;
        r.execute(0xe841_2000, 0, &mut m);
        r.execute(0xe841_2801, 0, &mut m);
        assert_eq!(&m[35..51], &(3..19).collect::<Vec<u8>>()[..]);
        // `ltv` and `stv` are each other's inverse.
        r.r[3] = 0;
        r.execute(0xc800_5800 | 3 << 21 | 8 << 16, 0, &mut m);
        r.r[4] = 0x100;
        r.execute(0xe800_5800 | 4 << 21 | 8 << 16, 0, &mut m);
        assert_eq!(m[0x100..0x110], m[..16]);
    }
}
