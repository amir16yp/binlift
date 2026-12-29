//! The SPC700, the CPU of the sound unit. It only ever runs programs that the
//! game sends it, so it is simply interpreted.

pub trait Memory {
    fn read(&mut self, a: u16) -> u8;
    fn write(&mut self, a: u16, v: u8);
}

#[derive(Default, Clone, Debug)]
pub struct Spc {
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub sp: u8,
    pub pc: u16,
    n: bool,
    v: bool,
    /// Direct page at `$0100`.
    pub p: bool,
    b: bool,
    h: bool,
    i: bool,
    z: bool,
    c: bool,
    pub stopped: bool,
}

#[rustfmt::skip]
const CYCLES: [u8; 256] = [
    2,8,4,5,3,4,3,6,2,6,5,4,5,4,6,8, 2,8,4,5,4,5,5,6,5,5,6,5,2,2,4,6,
    2,8,4,5,3,4,3,6,2,6,5,4,5,4,5,4, 2,8,4,5,4,5,5,6,5,5,6,5,2,2,3,8,
    2,8,4,5,3,4,3,6,2,6,4,4,5,4,6,6, 2,8,4,5,4,5,5,6,5,5,4,5,2,2,4,3,
    2,8,4,5,3,4,3,6,2,6,4,4,5,4,5,5, 2,8,4,5,4,5,5,6,5,5,5,5,2,2,3,6,
    2,8,4,5,3,4,3,6,2,6,5,4,5,2,4,5, 2,8,4,5,4,5,5,6,5,5,5,5,2,2,12,5,
    3,8,4,5,3,4,3,6,2,6,4,4,5,2,4,4, 2,8,4,5,4,5,5,6,5,5,5,5,2,2,3,4,
    3,8,4,5,4,5,4,7,2,5,6,4,5,2,4,9, 2,8,4,5,5,6,6,7,4,5,5,5,2,2,6,3,
    2,8,4,5,3,4,3,6,2,4,5,3,4,3,4,3, 2,8,4,5,4,5,5,6,3,4,5,4,2,2,4,3,
];

impl Spc {
    fn psw(&self) -> u8 {
        [self.c, self.z, self.i, self.h, self.b, self.p, self.v, self.n]
            .iter()
            .enumerate()
            .fold(0, |v, (n, &f)| v | (f as u8) << n)
    }
    fn set_psw(&mut self, v: u8) {
        let bit = |n: u8| v >> n & 1 != 0;
        (self.c, self.z, self.i, self.h) = (bit(0), bit(1), bit(2), bit(3));
        (self.b, self.p, self.v, self.n) = (bit(4), bit(5), bit(6), bit(7));
    }

    fn fetch(&mut self, m: &mut impl Memory) -> u8 {
        let v = m.read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        v
    }
    fn fetch16(&mut self, m: &mut impl Memory) -> u16 {
        let lo = self.fetch(m);
        u16::from_le_bytes([lo, self.fetch(m)])
    }
    fn page(&self, a: u8) -> u16 {
        (self.p as u16) << 8 | a as u16
    }
    /// A pointer in the direct page.
    fn pointer(&mut self, m: &mut impl Memory, a: u8) -> u16 {
        let lo = m.read(self.page(a));
        u16::from_le_bytes([lo, m.read(self.page(a.wrapping_add(1)))])
    }
    fn push(&mut self, m: &mut impl Memory, v: u8) {
        m.write(0x100 | self.sp as u16, v);
        self.sp = self.sp.wrapping_sub(1);
    }
    fn pop(&mut self, m: &mut impl Memory) -> u8 {
        self.sp = self.sp.wrapping_add(1);
        m.read(0x100 | self.sp as u16)
    }
    fn call(&mut self, m: &mut impl Memory, to: u16) {
        let pc = self.pc;
        self.push(m, (pc >> 8) as u8);
        self.push(m, pc as u8);
        self.pc = to;
    }

    fn nz(&mut self, v: u8) -> u8 {
        self.n = v & 0x80 != 0;
        self.z = v == 0;
        v
    }
    fn adc(&mut self, a: u8, b: u8) -> u8 {
        let r = a as u16 + b as u16 + self.c as u16;
        self.c = r > 0xff;
        self.v = !(a ^ b) & (a ^ r as u8) & 0x80 != 0;
        self.h = (a ^ b ^ r as u8) & 0x10 != 0;
        self.nz(r as u8)
    }
    fn cmp(&mut self, a: u8, b: u8) {
        self.c = a >= b;
        self.nz(a.wrapping_sub(b));
    }
    /// OR, AND, EOR, CMP, ADC or SBC, by the row of the opcode.
    fn alu(&mut self, row: u8, a: u8, b: u8) -> u8 {
        match row {
            0 => self.nz(a | b),
            1 => self.nz(a & b),
            2 => self.nz(a ^ b),
            3 => {
                self.cmp(a, b);
                a
            }
            4 => self.adc(a, b),
            _ => self.adc(a, !b),
        }
    }
    /// ASL, ROL, LSR, ROR, DEC or INC, by the row of the opcode.
    fn shift(&mut self, row: u8, v: u8) -> u8 {
        let carry = self.c as u8;
        let r = match row {
            0 | 1 => {
                self.c = v & 0x80 != 0;
                v << 1 | if row == 1 { carry } else { 0 }
            }
            2 | 3 => {
                self.c = v & 1 != 0;
                v >> 1 | if row == 3 { carry << 7 } else { 0 }
            }
            4 => v.wrapping_sub(1),
            _ => v.wrapping_add(1),
        };
        self.nz(r)
    }

    fn branch(&mut self, m: &mut impl Memory, take: bool) -> u32 {
        let off = self.fetch(m) as i8;
        if take {
            self.pc = self.pc.wrapping_add(off as u16);
            2
        } else {
            0
        }
    }

    /// The address of an operand of the eight ALU and load forms, by the low
    /// five bits of the opcode.
    fn address(&mut self, m: &mut impl Memory, form: u8) -> u16 {
        match form {
            0x04 => {
                let d = self.fetch(m);
                self.page(d)
            }
            0x05 => self.fetch16(m),
            0x06 => self.page(self.x),
            0x07 => {
                let d = self.fetch(m).wrapping_add(self.x);
                self.pointer(m, d)
            }
            0x14 => {
                let d = self.fetch(m).wrapping_add(self.x);
                self.page(d)
            }
            0x15 => self.fetch16(m).wrapping_add(self.x as u16),
            0x16 => self.fetch16(m).wrapping_add(self.y as u16),
            _ => {
                let d = self.fetch(m);
                self.pointer(m, d).wrapping_add(self.y as u16)
            }
        }
    }

    /// An absolute address with a bit number in its top three bits.
    fn bit(&mut self, m: &mut impl Memory) -> (u16, u8) {
        let w = self.fetch16(m);
        (w & 0x1fff, (w >> 13) as u8)
    }

    fn word(&mut self, m: &mut impl Memory, d: u8) -> u16 {
        self.pointer(m, d)
    }
    fn store_word(&mut self, m: &mut impl Memory, d: u8, v: u16) {
        m.write(self.page(d), v as u8);
        m.write(self.page(d.wrapping_add(1)), (v >> 8) as u8);
    }
    fn nz16(&mut self, v: u16) -> u16 {
        self.n = v & 0x8000 != 0;
        self.z = v == 0;
        v
    }

    /// Execute one instruction and return its cycles.
    pub fn step(&mut self, m: &mut impl Memory) -> u32 {
        if self.stopped {
            return 2;
        }
        let op = self.fetch(m);
        let mut cycles = CYCLES[op as usize] as u32;
        let (row, form) = (op >> 5, op & 0x1f);
        match (op, form) {
            (_, 0x01) | (_, 0x11) => {
                let to = 0xffde - 2 * (op >> 4) as u16;
                let target = u16::from_le_bytes([m.read(to), m.read(to + 1)]);
                self.call(m, target);
            }
            (_, 0x02) | (_, 0x12) => {
                let d = self.fetch(m);
                let a = self.page(d);
                let v = m.read(a);
                m.write(a, if op & 0x10 == 0 { v | 1 << row } else { v & !(1 << row) });
            }
            (_, 0x03) | (_, 0x13) => {
                let d = self.fetch(m);
                let set = m.read(self.page(d)) >> row & 1 != 0;
                cycles += self.branch(m, set != (op & 0x10 != 0));
            }
            // A with memory or an immediate.
            (0x00..=0xbf, 0x04..=0x07 | 0x14..=0x17) => {
                let a = self.address(m, form);
                let v = m.read(a);
                let r = self.alu(row, self.a, v);
                self.a = r;
            }
            (0x00..=0xbf, 0x08) => {
                let v = self.fetch(m);
                self.a = self.alu(row, self.a, v);
            }
            // Memory with memory or an immediate.
            (0x00..=0xbf, 0x09 | 0x18 | 0x19) => {
                let (v, to) = match form {
                    0x09 => {
                        let from = self.fetch(m);
                        let v = m.read(self.page(from));
                        let d = self.fetch(m);
                        (v, self.page(d))
                    }
                    0x18 => {
                        let v = self.fetch(m);
                        let d = self.fetch(m);
                        (v, self.page(d))
                    }
                    _ => (m.read(self.page(self.y)), self.page(self.x)),
                };
                let old = m.read(to);
                let r = self.alu(row, old, v);
                if row != 3 {
                    m.write(to, r);
                }
            }
            // Store and load A.
            (0xc4..=0xc7 | 0xd4..=0xd7, _) => {
                let a = self.address(m, form);
                m.write(a, self.a);
            }
            (0xe4..=0xe7 | 0xf4..=0xf7, _) => {
                let a = self.address(m, form);
                let v = m.read(a);
                self.a = self.nz(v);
            }
            (0xc8, _) => {
                let v = self.fetch(m);
                self.cmp(self.x, v);
            }
            (0xe8, _) => {
                let v = self.fetch(m);
                self.a = self.nz(v);
            }
            // Shifts, and increments and decrements.
            (0x0b..=0xbf, 0x0b | 0x0c | 0x1b | 0x1c) => {
                if form == 0x1c {
                    self.a = self.shift(row, self.a);
                } else {
                    let a = match form {
                        0x0c => self.fetch16(m),
                        0x0b => {
                            let d = self.fetch(m);
                            self.page(d)
                        }
                        _ => {
                            let d = self.fetch(m).wrapping_add(self.x);
                            self.page(d)
                        }
                    };
                    let v = m.read(a);
                    let r = self.shift(row, v);
                    m.write(a, r);
                }
            }
            // Loads and stores of X and Y.
            (0xc9, _) => {
                let a = self.fetch16(m);
                m.write(a, self.x);
            }
            (0xcc, _) => {
                let a = self.fetch16(m);
                m.write(a, self.y);
            }
            (0xd8 | 0xf8 | 0xcb | 0xeb, _) => {
                let d = self.fetch(m);
                let a = self.page(d);
                match op {
                    0xd8 => m.write(a, self.x),
                    0xcb => m.write(a, self.y),
                    0xf8 => {
                        let v = m.read(a);
                        self.x = self.nz(v);
                    }
                    _ => {
                        let v = m.read(a);
                        self.y = self.nz(v);
                    }
                }
            }
            (0xd9 | 0xf9, _) => {
                let d = self.fetch(m).wrapping_add(self.y);
                let a = self.page(d);
                if op == 0xd9 {
                    m.write(a, self.x);
                } else {
                    let v = m.read(a);
                    self.x = self.nz(v);
                }
            }
            (0xdb | 0xfb, _) => {
                let d = self.fetch(m).wrapping_add(self.x);
                let a = self.page(d);
                if op == 0xdb {
                    m.write(a, self.y);
                } else {
                    let v = m.read(a);
                    self.y = self.nz(v);
                }
            }
            (0xe9 | 0xec, _) => {
                let a = self.fetch16(m);
                let v = m.read(a);
                let v = self.nz(v);
                if op == 0xe9 {
                    self.x = v;
                } else {
                    self.y = v;
                }
            }
            (0xdc, _) => self.y = self.nz(self.y.wrapping_sub(1)),
            (0xfc, _) => self.y = self.nz(self.y.wrapping_add(1)),
            (0x1d, _) => self.x = self.nz(self.x.wrapping_sub(1)),
            (0x3d, _) => self.x = self.nz(self.x.wrapping_add(1)),
            (0x0d, _) => self.push(m, self.psw()),
            (0x2d, _) => self.push(m, self.a),
            (0x4d, _) => self.push(m, self.x),
            (0x6d, _) => self.push(m, self.y),
            (0x8e, _) => {
                let v = self.pop(m);
                self.set_psw(v);
            }
            (0xae, _) => self.a = self.pop(m),
            (0xce, _) => self.x = self.pop(m),
            (0xee, _) => self.y = self.pop(m),
            (0x5d, _) => self.x = self.nz(self.a),
            (0x7d, _) => self.a = self.nz(self.x),
            (0xdd, _) => self.a = self.nz(self.y),
            (0xfd, _) => self.y = self.nz(self.a),
            (0x9d, _) => self.x = self.nz(self.sp),
            (0xbd, _) => self.sp = self.x,
            (0x8d, _) => {
                let v = self.fetch(m);
                self.y = self.nz(v);
            }
            (0xcd, _) => {
                let v = self.fetch(m);
                self.x = self.nz(v);
            }
            (0xad, _) => {
                let v = self.fetch(m);
                self.cmp(self.y, v);
            }
            (0x1e | 0x5e, _) => {
                let a = self.fetch16(m);
                let v = m.read(a);
                self.cmp(if op == 0x1e { self.x } else { self.y }, v);
            }
            (0x3e | 0x7e, _) => {
                let d = self.fetch(m);
                let v = m.read(self.page(d));
                self.cmp(if op == 0x3e { self.x } else { self.y }, v);
            }
            (0x0e | 0x4e, _) => {
                let a = self.fetch16(m);
                let v = m.read(a);
                self.nz(self.a.wrapping_sub(v));
                m.write(a, if op == 0x0e { v | self.a } else { v & !self.a });
            }
            (0x2e | 0xde, _) => {
                let mut d = self.fetch(m);
                if op == 0xde {
                    d = d.wrapping_add(self.x);
                }
                let v = m.read(self.page(d));
                cycles += self.branch(m, v != self.a);
            }
            (0x6e, _) => {
                let d = self.fetch(m);
                let a = self.page(d);
                let v = m.read(a).wrapping_sub(1);
                m.write(a, v);
                cycles += self.branch(m, v != 0);
            }
            (0xfe, _) => {
                self.y = self.y.wrapping_sub(1);
                cycles += self.branch(m, self.y != 0);
            }
            (0x9e, _) => {
                // The quotient has nine bits; beyond that the hardware gives
                // something odd but definite.
                let (ya, x) = (u16::from_le_bytes([self.a, self.y]) as u32, self.x as u32);
                self.v = self.y >= self.x;
                self.h = self.y & 15 >= self.x & 15;
                let (q, r) = if (self.y as u32) < x << 1 {
                    (ya / x, ya % x)
                } else {
                    let rest = ya - (x << 9);
                    (255 - rest / (256 - x), x + rest % (256 - x))
                };
                self.a = self.nz(q as u8);
                self.y = r as u8;
            }
            (0xcf, _) => {
                let r = self.y as u16 * self.a as u16;
                (self.a, self.y) = (r as u8, (r >> 8) as u8);
                self.nz(self.y);
            }
            (0xdf, _) => {
                if self.c || self.a > 0x99 {
                    self.a = self.a.wrapping_add(0x60);
                    self.c = true;
                }
                if self.h || self.a & 15 > 9 {
                    self.a = self.a.wrapping_add(6);
                }
                self.nz(self.a);
            }
            (0xbe, _) => {
                if !self.c || self.a > 0x99 {
                    self.a = self.a.wrapping_sub(0x60);
                    self.c = false;
                }
                if !self.h || self.a & 15 > 9 {
                    self.a = self.a.wrapping_sub(6);
                }
                self.nz(self.a);
            }
            (0x9f, _) => self.a = self.nz(self.a.rotate_left(4)),
            (0x8f, _) => {
                let v = self.fetch(m);
                let d = self.fetch(m);
                m.write(self.page(d), v);
            }
            (0xfa, _) => {
                let from = self.fetch(m);
                let v = m.read(self.page(from));
                let d = self.fetch(m);
                m.write(self.page(d), v);
            }
            (0xaf, _) => {
                m.write(self.page(self.x), self.a);
                self.x = self.x.wrapping_add(1);
            }
            (0xbf, _) => {
                let v = m.read(self.page(self.x));
                self.a = self.nz(v);
                self.x = self.x.wrapping_add(1);
            }
            (0x1a | 0x3a, _) => {
                let d = self.fetch(m);
                let v = self.word(m, d);
                let v = self.nz16(if op == 0x1a { v.wrapping_sub(1) } else { v.wrapping_add(1) });
                self.store_word(m, d, v);
            }
            (0x5a | 0x7a | 0x9a, _) => {
                let d = self.fetch(m);
                let v = self.word(m, d);
                let ya = u16::from_le_bytes([self.a, self.y]);
                if op == 0x5a {
                    self.c = ya >= v;
                    self.nz16(ya.wrapping_sub(v));
                } else {
                    self.c = op == 0x9a;
                    let v = if op == 0x9a { !v } else { v };
                    let [al, ah] = ya.to_le_bytes();
                    let [bl, bh] = v.to_le_bytes();
                    let lo = self.adc(al, bl);
                    let hi = self.adc(ah, bh);
                    (self.a, self.y) = (lo, hi);
                    self.z = lo == 0 && hi == 0;
                }
            }
            (0xba, _) => {
                let d = self.fetch(m);
                let v = self.word(m, d);
                let v = self.nz16(v);
                [self.a, self.y] = v.to_le_bytes();
            }
            (0xda, _) => {
                let d = self.fetch(m);
                self.store_word(m, d, u16::from_le_bytes([self.a, self.y]));
            }
            (0x0a | 0x2a | 0x4a | 0x6a | 0x8a | 0xaa, _) => {
                let (a, bit) = self.bit(m);
                let v = m.read(a) >> bit & 1 != 0;
                match op {
                    0x0a => self.c |= v,
                    0x2a => self.c |= !v,
                    0x4a => self.c &= v,
                    0x6a => self.c &= !v,
                    0x8a => self.c ^= v,
                    _ => self.c = v,
                }
            }
            (0xca | 0xea, _) => {
                let (a, bit) = self.bit(m);
                let v = m.read(a);
                let new = if op == 0xea { v ^ 1 << bit } else { v & !(1 << bit) | (self.c as u8) << bit };
                m.write(a, new);
            }
            (0x10, _) => cycles += self.branch(m, !self.n),
            (0x30, _) => cycles += self.branch(m, self.n),
            (0x50, _) => cycles += self.branch(m, !self.v),
            (0x70, _) => cycles += self.branch(m, self.v),
            (0x90, _) => cycles += self.branch(m, !self.c),
            (0xb0, _) => cycles += self.branch(m, self.c),
            (0xd0, _) => cycles += self.branch(m, !self.z),
            (0xf0, _) => cycles += self.branch(m, self.z),
            (0x2f, _) => {
                self.branch(m, true);
            }
            (0x00, _) => {}
            (0x20, _) => self.p = false,
            (0x40, _) => self.p = true,
            (0x60, _) => self.c = false,
            (0x80, _) => self.c = true,
            (0xed, _) => self.c = !self.c,
            (0xe0, _) => (self.v, self.h) = (false, false),
            (0xa0, _) => self.i = true,
            (0xc0, _) => self.i = false,
            (0x1f, _) => {
                let a = self.fetch16(m).wrapping_add(self.x as u16);
                self.pc = u16::from_le_bytes([m.read(a), m.read(a.wrapping_add(1))]);
            }
            (0x5f, _) => self.pc = self.fetch16(m),
            (0x3f, _) => {
                let to = self.fetch16(m);
                self.call(m, to);
            }
            (0x4f, _) => {
                let to = 0xff00 | self.fetch(m) as u16;
                self.call(m, to);
            }
            (0x6f | 0x7f, _) => {
                if op == 0x7f {
                    let v = self.pop(m);
                    self.set_psw(v);
                }
                let lo = self.pop(m);
                self.pc = u16::from_le_bytes([lo, self.pop(m)]);
            }
            (0x0f, _) => {
                let (pc, psw) = (self.pc, self.psw());
                self.push(m, (pc >> 8) as u8);
                self.push(m, pc as u8);
                self.push(m, psw);
                (self.b, self.i) = (true, false);
                self.pc = u16::from_le_bytes([m.read(0xffde), m.read(0xffdf)]);
            }
            (0xef | 0xff, _) => self.stopped = true,
            _ => unreachable!("opcode {op:#04x}"),
        }
        cycles
    }
}
