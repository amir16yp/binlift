//! Instruction semantics.
//!
//! An instruction spends all of its clock cycles first, and then does its work.

use crate::state::*;
use crate::{text, HALT, PORTS, REFRESH, SYNC};
use lift_core::*;

fn c1(v: bool) -> Val {
    Val::i1(v)
}
fn c8(v: u8) -> Val {
    Val::Const(v as u64, Ty::I8)
}
fn c16(v: u16) -> Val {
    Val::Const(v as u64, Ty::I16)
}

/// Registers by their number in an opcode; 6 stands for `(HL)`.
const REGISTER: [RegId; 8] = [B, C, D, E, H, L, A, A];

/// Cycles of the instructions without prefix, when conditions are not met.
#[rustfmt::skip]
const CYCLES: [u8; 256] = [
    4,10, 7, 6, 4, 4, 7, 4,  4,11, 7, 6, 4, 4, 7, 4,
    8,10, 7, 6, 4, 4, 7, 4, 12,11, 7, 6, 4, 4, 7, 4,
    7,10,16, 6, 4, 4, 7, 4,  7,11,16, 6, 4, 4, 7, 4,
    7,10,13, 6,11,11,10, 4,  7,11,13, 6, 4, 4, 7, 4,
    4, 4, 4, 4, 4, 4, 7, 4,  4, 4, 4, 4, 4, 4, 7, 4,
    4, 4, 4, 4, 4, 4, 7, 4,  4, 4, 4, 4, 4, 4, 7, 4,
    4, 4, 4, 4, 4, 4, 7, 4,  4, 4, 4, 4, 4, 4, 7, 4,
    7, 7, 7, 7, 7, 7, 4, 7,  4, 4, 4, 4, 4, 4, 7, 4,
    4, 4, 4, 4, 4, 4, 7, 4,  4, 4, 4, 4, 4, 4, 7, 4,
    4, 4, 4, 4, 4, 4, 7, 4,  4, 4, 4, 4, 4, 4, 7, 4,
    4, 4, 4, 4, 4, 4, 7, 4,  4, 4, 4, 4, 4, 4, 7, 4,
    4, 4, 4, 4, 4, 4, 7, 4,  4, 4, 4, 4, 4, 4, 7, 4,
    5,10,10,10,10,11, 7,11,  5,10,10, 4,10,17, 7,11,
    5,10,10,11,10,11, 7,11,  5, 4,10,11,10, 4, 7,11,
    5,10,10,19,10,11, 7,11,  5, 4,10, 4,10, 4, 7,11,
    5,10,10, 4,10,11, 7,11,  5, 6,10, 4,10, 4, 7,11,
];

struct Lifter<'a> {
    b: Builder,
    code: &'a dyn CodeSource,
    /// The first byte after prefixes and `EI`, which operands are relative to.
    at: u64,
    /// The next byte to read.
    read: u64,
    from: CodeAddr,
    /// The registers that stand in for H and L after `DD` or `FD`.
    index: Option<(RegId, RegId)>,
    /// The address `(HL)` or `(IX+d)` stands for, once worked out.
    pointer: Option<Val>,
    /// Where memory was written, if that may switch banks.
    stored: Vec<Val>,
}

impl Lifter<'_> {
    fn spend(&mut self, cycles: u32) {
        self.b.spend(Val::i32(cycles));
    }
    fn byte(&mut self) -> Option<u8> {
        let v = self.code.fetch8(self.read)?;
        self.read += 1;
        Some(v)
    }
    fn word_operand(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes([self.byte()?, self.byte()?]))
    }

    fn get(&mut self, r: RegId) -> Val {
        self.b.reg(r, Ty::I8)
    }
    fn set(&mut self, r: RegId, v: Val) {
        self.b.set(r, v)
    }
    fn flag(&mut self, r: RegId) -> Val {
        self.b.reg(r, Ty::I1)
    }
    fn load(&mut self, a: Val) -> Val {
        self.b.load(a, Ty::I8)
    }
    /// A store that may be to a register of the cartridge.
    fn write(&mut self, a: Val, v: Val) {
        self.b.store(a, v);
        self.stored.push(a);
    }

    fn word(&mut self, lo: Val, hi: Val) -> Val {
        let (lo, hi) = (self.b.zext(lo, Ty::I16), self.b.zext(hi, Ty::I16));
        let hi = self.b.bin(BinOp::Shl, hi, c16(8));
        self.b.or(hi, lo)
    }
    fn high(&mut self, v: Val) -> Val {
        let hi = self.b.bin(BinOp::LShr, v, c16(8));
        self.b.trunc(hi, Ty::I8)
    }
    fn split(&mut self, v: Val) -> (Val, Val) {
        let hi = self.high(v);
        (self.b.trunc(v, Ty::I8), hi)
    }
    fn get_word(&mut self, hi: RegId, lo: RegId) -> Val {
        let (hi, lo) = (self.get(hi), self.get(lo));
        self.word(lo, hi)
    }
    fn set_word(&mut self, hi: RegId, lo: RegId, v: Val) {
        let (low, high) = self.split(v);
        self.set(hi, high);
        self.set(lo, low);
    }
    fn hl_registers(&self) -> (RegId, RegId) {
        self.index.unwrap_or((H, L))
    }
    fn hl(&mut self) -> Val {
        let (h, l) = self.hl_registers();
        self.get_word(h, l)
    }
    fn set_hl(&mut self, v: Val) {
        let (h, l) = self.hl_registers();
        self.set_word(h, l, v)
    }
    /// BC, DE, HL or SP by number.
    fn pair(&mut self, p: u8) -> Val {
        match p {
            0 => self.get_word(B, C),
            1 => self.get_word(D, E),
            2 => self.hl(),
            _ => self.b.reg(SP, Ty::I16),
        }
    }
    fn set_pair(&mut self, p: u8, v: Val) {
        match p {
            0 => self.set_word(B, C, v),
            1 => self.set_word(D, E, v),
            2 => self.set_hl(v),
            _ => self.b.set(SP, v),
        }
    }
    fn offset(&mut self, v: Val, by: u16) -> Val {
        self.b.add(v, c16(by))
    }

    /// The address of `(HL)`, or of `(IX+d)`, reading the displacement.
    fn pointer(&mut self) -> Option<Val> {
        if let Some(p) = self.pointer {
            return Some(p);
        }
        let d = match self.index {
            Some(_) => self.byte()? as i8 as u16,
            None => 0,
        };
        let hl = self.hl();
        let p = self.offset(hl, d);
        self.pointer = Some(p);
        Some(p)
    }

    /// A register by its number. Beside `(IX+d)`, H and L are themselves.
    fn register(&self, n: u8, beside_memory: bool) -> RegId {
        match (n, self.index) {
            (4, Some((h, _))) if !beside_memory => h,
            (5, Some((_, l))) if !beside_memory => l,
            _ => REGISTER[n as usize],
        }
    }
    fn operand(&mut self, n: u8, beside_memory: bool) -> Option<Val> {
        Some(if n == 6 {
            let p = self.pointer()?;
            self.load(p)
        } else {
            self.get(self.register(n, beside_memory))
        })
    }
    fn set_operand(&mut self, n: u8, v: Val, beside_memory: bool) -> Option<()> {
        if n == 6 {
            let p = self.pointer()?;
            self.write(p, v);
        } else {
            self.set(self.register(n, beside_memory), v);
        }
        Some(())
    }

    fn push(&mut self, v: Val) {
        let (lo, hi) = self.split(v);
        let sp = self.b.reg(SP, Ty::I16);
        let above = self.b.sub(sp, c16(1));
        let below = self.b.sub(sp, c16(2));
        self.b.set(SP, below);
        self.b.store(above, hi);
        self.b.store(below, lo);
    }
    fn pop(&mut self) -> Val {
        let sp = self.b.reg(SP, Ty::I16);
        let next = self.offset(sp, 1);
        let (lo, hi) = (self.load(sp), self.load(next));
        let sp = self.offset(sp, 2);
        self.b.set(SP, sp);
        self.word(lo, hi)
    }

    /// The flag register as a byte.
    fn flags(&mut self) -> Val {
        let xy = self.get(XY);
        let mut f = self.b.and(xy, c8(0x28));
        for (r, bit) in [(SF, 7), (ZF, 6), (HF, 4), (PF, 2), (NF, 1), (CF, 0)] {
            let v = self.flag(r);
            let v = self.b.zext(v, Ty::I8);
            let v = self.b.bin(BinOp::Shl, v, c8(bit));
            f = self.b.or(f, v);
        }
        f
    }
    fn set_all_flags(&mut self, f: Val) {
        for (r, bit) in [(SF, 7), (ZF, 6), (HF, 4), (PF, 2), (NF, 1), (CF, 0)] {
            let v = self.b.bit(f, bit);
            self.b.set(r, v);
        }
        self.set(XY, f);
    }
    /// Sign, zero and the two undocumented flags of a result.
    fn result_flags(&mut self, r: Val) {
        let s = self.b.bit(r, 7);
        let z = self.is_zero(r);
        self.b.set(SF, s);
        self.b.set(ZF, z);
        self.set(XY, r);
    }
    fn is_zero(&mut self, v: Val) -> Val {
        self.b.cmp(CmpOp::Eq, v, Val::Const(0, v.ty()))
    }
    /// Whether an even number of bits is set.
    fn parity(&mut self, v: Val) -> Val {
        let mut x = v;
        for n in [4, 2, 1] {
            let s = self.b.bin(BinOp::LShr, x, c8(n));
            x = self.b.xor(x, s);
        }
        let odd = self.b.bit(x, 0);
        self.b.not(odd)
    }
    /// H, P/V, N and C.
    fn other_flags(&mut self, h: Val, p: Val, n: Val, c: Val) {
        for (r, v) in [(HF, h), (PF, p), (NF, n), (CF, c)] {
            self.b.set(r, v);
        }
    }

    /// `a + m + carry` or `a - m - carry`, with all flags.
    fn add(&mut self, a: Val, m: Val, carry: Val, subtract: bool) -> Val {
        let b = &mut self.b;
        let (wa, wm, wc) = (b.zext(a, Ty::I16), b.zext(m, Ty::I16), b.zext(carry, Ty::I16));
        let wide = if subtract {
            let d = b.sub(wa, wm);
            b.sub(d, wc)
        } else {
            let s = b.add(wa, wm);
            b.add(s, wc)
        };
        let r = b.trunc(wide, Ty::I8);
        // Bit 4 of this is the carry into bit 4, or the borrow.
        let x = b.xor(a, m);
        let carries = b.xor(x, r);
        let half = b.bit(carries, 4);
        // The result has the wrong sign.
        let from_a = b.xor(a, r);
        let other = if subtract { x } else { b.xor(m, r) };
        let both = b.and(from_a, other);
        let overflow = b.bit(both, 7);
        let full = b.bit(wide, 8);
        self.result_flags(r);
        self.other_flags(half, overflow, c1(subtract), full);
        r
    }

    /// The operations between A and another value.
    fn alu(&mut self, op: u8, m: Val) {
        let a = self.get(A);
        match op {
            0..=3 | 7 => {
                let carry = if op == 1 || op == 3 { self.flag(CF) } else { c1(false) };
                let r = self.add(a, m, carry, op >= 2);
                if op == 7 {
                    // A comparison shows the other value's bits.
                    self.set(XY, m);
                } else {
                    self.set(A, r);
                }
            }
            _ => {
                let bin = match op {
                    4 => BinOp::And,
                    5 => BinOp::Xor,
                    _ => BinOp::Or,
                };
                let r = self.b.bin(bin, a, m);
                let p = self.parity(r);
                self.result_flags(r);
                self.other_flags(c1(op == 4), p, c1(false), c1(false));
                self.set(A, r);
            }
        }
    }

    fn step(&mut self, v: Val, down: bool) -> Val {
        let r = self.b.add(v, c8(if down { 0xff } else { 1 }));
        let low = self.b.and(r, c8(0x0f));
        let half = self.b.cmp(CmpOp::Eq, low, c8(if down { 0x0f } else { 0 }));
        let over = self.b.cmp(CmpOp::Eq, r, c8(if down { 0x7f } else { 0x80 }));
        self.result_flags(r);
        self.b.set(HF, half);
        self.b.set(PF, over);
        self.b.set(NF, c1(down));
        r
    }

    /// Rotates and shifts, returning the result and the bit that fell out.
    fn shift(&mut self, op: u8, v: Val) -> (Val, Val) {
        let carry = if op == 2 || op == 3 { self.flag(CF) } else { c1(false) };
        let b = &mut self.b;
        let left = op & 1 == 0;
        let out = b.bit(v, if left { 7 } else { 0 });
        let moved = b.bin(if left { BinOp::Shl } else { BinOp::LShr }, v, c8(1));
        let fill = match op {
            0 => b.bin(BinOp::LShr, v, c8(7)),
            1 => b.bin(BinOp::Shl, v, c8(7)),
            2 => b.zext(carry, Ty::I8),
            3 => {
                let c = b.zext(carry, Ty::I8);
                b.bin(BinOp::Shl, c, c8(7))
            }
            5 => b.and(v, c8(0x80)),
            6 => c8(1),
            _ => c8(0),
        };
        (b.or(moved, fill), out)
    }

    fn decimal_adjust(&mut self) {
        let a = self.get(A);
        let (n, h, c) = (self.flag(NF), self.flag(HF), self.flag(CF));
        let b = &mut self.b;
        let low = b.and(a, c8(0x0f));
        let past = b.cmp(CmpOp::Ult, c8(9), low);
        let six = b.or(h, past);
        let big = b.cmp(CmpOp::Ult, c8(0x99), a);
        let sixty = b.or(c, big);
        let x = b.select(six, c8(6), c8(0));
        let y = b.select(sixty, c8(0x60), c8(0));
        let fix = b.or(x, y);
        let (sum, difference) = (b.add(a, fix), b.sub(a, fix));
        let r = b.select(n, difference, sum);
        let small = b.cmp(CmpOp::Ult, low, c8(6));
        let borrowed = b.and(h, small);
        let half = b.select(n, borrowed, past);
        let p = self.parity(r);
        self.set(A, r);
        self.result_flags(r);
        self.b.set(HF, half);
        self.b.set(PF, p);
        self.b.set(CF, sixty);
    }

    /// `ADD HL,rr`, which keeps S, Z and P/V.
    fn add_words(&mut self, p: u8) {
        let (hl, rr) = (self.hl(), self.pair(p));
        let r = self.b.add(hl, rr);
        let x = self.b.xor(hl, rr);
        let x = self.b.xor(x, r);
        let h = self.b.bit(x, 12);
        let c = self.b.cmp(CmpOp::Ult, r, hl);
        let high = self.high(r);
        self.b.set(HF, h);
        self.b.set(NF, c1(false));
        self.b.set(CF, c);
        self.set(XY, high);
        self.set_hl(r);
    }

    /// `ADC HL,rr` and `SBC HL,rr`.
    fn add_words_with_carry(&mut self, p: u8, subtract: bool) {
        let (hl, rr) = (self.pair(2), self.pair(p));
        let carry = self.flag(CF);
        let b = &mut self.b;
        let (wa, wm, wc) = (b.zext(hl, Ty::I32), b.zext(rr, Ty::I32), b.zext(carry, Ty::I32));
        let wide = if subtract {
            let d = b.sub(wa, wm);
            b.sub(d, wc)
        } else {
            let s = b.add(wa, wm);
            b.add(s, wc)
        };
        let r = b.trunc(wide, Ty::I16);
        let x = b.xor(hl, rr);
        let carries = b.xor(x, r);
        let half = b.bit(carries, 12);
        let from_a = b.xor(hl, r);
        let other = if subtract { x } else { b.xor(rr, r) };
        let both = b.and(from_a, other);
        let overflow = b.bit(both, 15);
        let full = b.bit(wide, 16);
        let sign = b.bit(r, 15);
        let zero = self.is_zero(r);
        let high = self.high(r);
        self.b.set(SF, sign);
        self.b.set(ZF, zero);
        self.set(XY, high);
        self.other_flags(half, overflow, c1(subtract), full);
        self.set_pair(2, r);
    }

    fn exchange(&mut self, pairs: &[(RegId, RegId)]) {
        for &(x, y) in pairs {
            let (a, b) = (self.get(x), self.get(y));
            self.set(x, b);
            self.set(y, a);
        }
    }

    /// `NZ`, `Z`, `NC`, `C`, `PO`, `PE`, `P` or `M`.
    fn condition(&mut self, n: u8) -> Val {
        let f = self.flag([ZF, CF, PF, SF][(n >> 1) as usize]);
        if n & 1 != 0 {
            f
        } else {
            self.b.not(f)
        }
    }

    fn indirect(&mut self, to: Val) -> Flow {
        let target = self.b.zext(to, Ty::I32);
        Flow::Indirect { target, mode: c8(0), known: vec![] }
    }
    /// A jump to a CPU address: direct if it is certain what is there.
    fn jump(&mut self, to: u16) -> Flow {
        match self.code.resolve(self.from, to as u64) {
            Some(a) => Flow::Jump(CodeAddr::new(a, 0)),
            None => self.indirect(c16(to)),
        }
    }
    fn call(&mut self, to: u16, ret: CodeAddr) -> Flow {
        self.push(c16(ret.addr as u16));
        match self.jump(to) {
            Flow::Jump(target) => Flow::Call { target, ret },
            Flow::Indirect { target, mode, .. } => Flow::IndirectCall { target, mode, ret },
            _ => unreachable!(),
        }
    }
    fn relative(&mut self) -> Option<u16> {
        let d = self.byte()? as i8;
        Some((self.read as u16).wrapping_add(d as u16))
    }

    /// The instructions after `CB`. With an index, the displacement comes
    /// before the opcode, and results other than of `BIT` also go to a register.
    fn bit_operation(&mut self) -> Option<()> {
        let memory = match self.index {
            Some(_) => Some(self.pointer()?),
            None => None,
        };
        let op = self.byte()?;
        let (kind, y, z) = (op >> 6, op >> 3 & 7, op & 7);
        let cycles = match (memory.is_some(), z == 6, kind == 1) {
            (true, _, true) => 16,
            (true, _, false) => 19,
            (false, true, true) => 12,
            (false, true, false) => 15,
            _ => 8,
        };
        self.spend(cycles);
        let v = match memory {
            Some(p) => self.load(p),
            None => self.operand(z, false)?,
        };
        let r = match kind {
            0 => {
                let (r, out) = self.shift(y, v);
                let p = self.parity(r);
                self.result_flags(r);
                self.other_flags(c1(false), p, c1(false), out);
                r
            }
            1 => {
                let bit = self.b.bit(v, y as u32);
                let zero = self.b.not(bit);
                let sign = if y == 7 { bit } else { c1(false) };
                self.b.set(SF, sign);
                self.b.set(ZF, zero);
                self.b.set(PF, zero);
                self.b.set(HF, c1(true));
                self.b.set(NF, c1(false));
                self.set(XY, v);
                return Some(());
            }
            2 => self.b.and(v, c8(!(1 << y))),
            _ => self.b.or(v, c8(1 << y)),
        };
        match memory {
            Some(p) => {
                self.write(p, r);
                if z != 6 {
                    self.set(REGISTER[z as usize], r);
                }
            }
            None => self.set_operand(z, r, false)?,
        }
        Some(())
    }

    fn port(&mut self) -> Val {
        let c = self.get(C);
        let c = self.b.zext(c, Ty::I32);
        self.b.or(c, Val::i32(PORTS))
    }

    /// Loads, comparisons and port transfers that move through memory. Returns
    /// whether to repeat, for those that do.
    fn block(&mut self, y: u8, z: u8) -> Option<Val> {
        let down = if y & 1 != 0 { 0xffff } else { 1 };
        let hl = self.pair(2);
        let next = self.offset(hl, down);
        let repeat = y >= 6;
        let again = match z {
            0 => {
                let v = self.load(hl);
                let de = self.pair(1);
                self.write(de, v);
                let de = self.offset(de, down);
                self.set_pair(1, de);
                let left = self.count_down();
                let a = self.get(A);
                let n = self.b.add(v, a);
                self.b.set(HF, c1(false));
                self.b.set(NF, c1(false));
                self.b.set(PF, left);
                self.spread_xy(n);
                left
            }
            1 => {
                let v = self.load(hl);
                let a = self.get(A);
                let r = self.b.sub(a, v);
                let x = self.b.xor(a, v);
                let x = self.b.xor(x, r);
                let half = self.b.bit(x, 4);
                let left = self.count_down();
                let s = self.b.bit(r, 7);
                let zero = self.is_zero(r);
                self.b.set(SF, s);
                self.b.set(ZF, zero);
                self.b.set(HF, half);
                self.b.set(PF, left);
                self.b.set(NF, c1(true));
                let h = self.b.zext(half, Ty::I8);
                let n = self.b.sub(r, h);
                self.spread_xy(n);
                let differs = self.b.not(zero);
                self.b.and(left, differs)
            }
            _ => {
                let b = self.get(B);
                let left = self.b.sub(b, c8(1));
                self.set(B, left);
                let port = self.port();
                let (v, other) = if z == 2 {
                    let v = self.load(port);
                    self.b.store(hl, v);
                    let c = self.get(C);
                    let other = self.b.add(c, c8(down as u8));
                    (v, other)
                } else {
                    let v = self.load(hl);
                    self.b.store(port, v);
                    let other = self.b.trunc(next, Ty::I8);
                    (v, other)
                };
                let (wv, wo) = (self.b.zext(v, Ty::I16), self.b.zext(other, Ty::I16));
                let k = self.b.add(wv, wo);
                let carry = self.b.bit(k, 8);
                let k = self.b.trunc(k, Ty::I8);
                let k = self.b.and(k, c8(7));
                let k = self.b.xor(k, left);
                let p = self.parity(k);
                let negative = self.b.bit(v, 7);
                self.result_flags(left);
                self.other_flags(carry, p, negative, carry);
                let zero = self.is_zero(left);
                self.b.not(zero)
            }
        };
        self.set_pair(2, next);
        Some(if repeat { again } else { c1(false) })
    }

    /// BC minus one, and whether anything is left.
    fn count_down(&mut self) -> Val {
        let bc = self.pair(0);
        let bc = self.b.sub(bc, c16(1));
        self.set_pair(0, bc);
        let zero = self.is_zero(bc);
        self.b.not(zero)
    }

    /// The undocumented flags of block instructions come from bits 3 and 1.
    fn spread_xy(&mut self, n: Val) {
        let three = self.b.and(n, c8(0x08));
        let one = self.b.and(n, c8(0x02));
        let five = self.b.bin(BinOp::Shl, one, c8(4));
        let xy = self.b.or(three, five);
        self.set(XY, xy);
    }
}

pub fn lift(code: &dyn CodeSource, at: CodeAddr) -> Option<Lifted> {
    // Interrupts are enabled after the instruction that follows `EI`, so the two
    // are lifted as one: nothing can interrupt in between.
    let enable = code.fetch8(at.addr)? == 0xfb && code.fetch8(at.addr + 1).is_some_and(|next| next != 0xfb);
    let start = if enable { at.offset(1) } else { at };
    let mut l = Lifter {
        b: Builder::new(),
        code,
        at: start.addr,
        read: start.addr,
        from: start,
        index: None,
        pointer: None,
        stored: vec![],
    };
    if enable {
        l.spend(4);
        l.set(IFF1, c8(1));
        l.set(IFF2, c8(1));
    }

    let mut op = l.byte()?;
    if op == 0xdd || op == 0xfd {
        let second = code.fetch8(l.read)?;
        l.spend(4);
        // Of several prefixes only the last counts, and `ED` ignores them.
        if matches!(second, 0xdd | 0xfd | 0xed) {
            return Some(finish(l, at, Flow::Next, None));
        }
        l.index = Some(if op == 0xdd { (IXH, IXL) } else { (IYH, IYL) });
        op = l.byte()?;
        if op != 0xcb && !text::indexable(op) {
            l.index = None;
        }
    }

    match op {
        0xcb => {
            l.bit_operation()?;
            Some(finish(l, at, Flow::Next, None))
        }
        0xed => extended(l, at),
        _ => main(l, at, op),
    }
}

/// Close an instruction that continues with the next one unless `flow` says
/// otherwise, or with a bank switch.
fn finish(mut l: Lifter, at: CodeAddr, mut flow: Flow, cond: Option<(Val, Vec<Stmt>)>) -> Lifted {
    let size = (l.read - at.addr) as u32;
    if let Some((cond, pre)) = cond {
        return Lifted { at, size, pre, cond: Some(cond), body: l.b.take(), flow, tmps: l.b.tmps };
    }
    // A write to the cartridge may switch banks.
    let (mut pre, mut cond) = (vec![], None);
    if flow == Flow::Next && !l.stored.is_empty() {
        if let Some(s) = l.code.switch() {
            let next = at.offset(size as u64);
            let sync = Flow::Syscall { name: SYNC, args: vec![], next };
            let stored = std::mem::take(&mut l.stored);
            if stored.iter().any(|a| a.as_const().is_some_and(|a| s.hit(a as u16, true))) {
                flow = sync;
            } else {
                let mut any = c1(false);
                for a in stored.into_iter().filter(|a| a.as_const().is_none()) {
                    let a = l.b.and(a, c16(s.mask));
                    let a = l.b.sub(a, c16(s.first));
                    let hit = l.b.cmp(CmpOp::Ule, a, c16(s.last - s.first));
                    any = l.b.or(any, hit);
                }
                if any != c1(false) {
                    cond = Some(any);
                    pre = l.b.take();
                    flow = sync;
                }
            }
        }
    }
    Lifted { at, size, pre, cond, body: l.b.take(), flow, tmps: l.b.tmps }
}

fn main(mut l: Lifter, at: CodeAddr, op: u8) -> Option<Lifted> {
    let (x, y, z) = (op >> 6, op >> 3 & 7, op & 7);
    let (p, q) = (y >> 1, y & 1);
    let memory = l.index.is_some() && text::indirect(op);
    // `LD (IX+d),n` overlaps reading the value with the addition.
    let extra = match (memory, op) {
        (false, _) => 0,
        (true, 0x36) => 5,
        _ => 8,
    };
    l.spend(CYCLES[op as usize] as u32 + extra);

    // Conditional transfers: what happens only if taken goes into the body.
    let conditional = match (x, z) {
        (0, 0) if y >= 4 => Some(y - 4),
        (3, 0 | 2 | 4) => Some(y),
        _ => None,
    };
    if op == 0x10 || conditional.is_some() {
        let target = match (x, z) {
            (0, _) => Some(l.relative()?),
            (_, 0) => None,
            _ => Some(l.word_operand()?),
        };
        let next = at.offset(l.read - at.addr);
        let cond = match conditional {
            Some(cc) => l.condition(cc),
            None => {
                let b = l.get(B);
                let b = l.b.sub(b, c8(1));
                l.set(B, b);
                let zero = l.is_zero(b);
                l.b.not(zero)
            }
        };
        let pre = l.b.take();
        let flow = match (x, z) {
            (0, _) => {
                l.spend(5);
                l.jump(target?)
            }
            (_, 0) => {
                l.spend(6);
                let to = l.pop();
                l.indirect(to)
            }
            (_, 4) => {
                l.spend(7);
                l.call(target?, next)
            }
            _ => l.jump(target?),
        };
        return Some(finish(l, at, flow, Some((cond, pre))));
    }

    let mut flow = Flow::Next;
    match (x, z) {
        (0, 0) => match y {
            0 => {}
            1 => {
                let (a, f) = (l.get(A), l.flags());
                let (a2, f2) = (l.get(A2), l.get(F2));
                l.set(A, a2);
                l.set_all_flags(f2);
                l.set(A2, a);
                l.set(F2, f);
            }
            _ => {
                let to = l.relative()?;
                flow = l.jump(to);
            }
        },
        (0, 1) if q == 0 => {
            let v = l.word_operand()?;
            l.set_pair(p, c16(v));
        }
        (0, 1) => l.add_words(p),
        (0, 2) => match y {
            0..=3 => {
                let a = l.pair(p);
                if q == 0 {
                    let v = l.get(A);
                    l.write(a, v);
                } else {
                    let v = l.load(a);
                    l.set(A, v);
                }
            }
            4 => {
                let a = l.word_operand()?;
                let v = l.hl();
                let (lo, hi) = l.split(v);
                l.write(c16(a), lo);
                l.write(c16(a.wrapping_add(1)), hi);
            }
            5 => {
                let a = l.word_operand()?;
                let (lo, hi) = (l.load(c16(a)), l.load(c16(a.wrapping_add(1))));
                let v = l.word(lo, hi);
                l.set_hl(v);
            }
            6 => {
                let a = l.word_operand()?;
                let v = l.get(A);
                l.write(c16(a), v);
            }
            _ => {
                let a = l.word_operand()?;
                let v = l.load(c16(a));
                l.set(A, v);
            }
        },
        (0, 3) => {
            let v = l.pair(p);
            let v = l.offset(v, if q == 0 { 1 } else { 0xffff });
            l.set_pair(p, v);
        }
        (0, 4 | 5) => {
            let v = l.operand(y, false)?;
            let r = l.step(v, z == 5);
            l.set_operand(y, r, false)?;
        }
        (0, 6) => {
            // The displacement comes before the value.
            if y == 6 {
                l.pointer()?;
            }
            let v = l.byte()?;
            l.set_operand(y, c8(v), false)?;
        }
        (0, _) => match y {
            0..=3 => {
                let a = l.get(A);
                let (r, out) = l.shift(y, a);
                l.other_flags_keeping_parity(c1(false), c1(false), out);
                l.set(XY, r);
                l.set(A, r);
            }
            4 => l.decimal_adjust(),
            5 => {
                let a = l.get(A);
                let r = l.b.not(a);
                l.set(A, r);
                l.set(XY, r);
                l.b.set(HF, c1(true));
                l.b.set(NF, c1(true));
            }
            6 => {
                let a = l.get(A);
                l.set(XY, a);
                l.other_flags_keeping_parity(c1(false), c1(false), c1(true));
            }
            _ => {
                let a = l.get(A);
                l.set(XY, a);
                let old = l.flag(CF);
                let new = l.b.not(old);
                l.other_flags_keeping_parity(old, c1(false), new);
            }
        },
        (1, _) if op == 0x76 => {
            let next = at.offset(l.read - at.addr);
            flow = Flow::Syscall { name: HALT, args: vec![], next };
        }
        (1, _) => {
            let v = l.operand(z, y == 6)?;
            l.set_operand(y, v, z == 6)?;
        }
        (2, _) => {
            let v = l.operand(z, false)?;
            l.alu(y, v);
        }
        (_, 1) if q == 0 => {
            let v = l.pop();
            if p == 3 {
                let (f, a) = l.split(v);
                l.set(A, a);
                l.set_all_flags(f);
            } else {
                l.set_pair(p, v);
            }
        }
        (_, 1) => match p {
            0 => {
                let to = l.pop();
                flow = l.indirect(to);
            }
            1 => l.exchange(&[(B, B2), (C, C2), (D, D2), (E, E2), (H, H2), (L, L2)]),
            2 => {
                let to = l.hl();
                flow = l.indirect(to);
            }
            _ => {
                let v = l.hl();
                l.b.set(SP, v);
            }
        },
        (_, 3) => match y {
            0 => {
                let to = l.word_operand()?;
                flow = l.jump(to);
            }
            2 | 3 => {
                let n = l.byte()?;
                let port = Val::i32(PORTS | n as u32);
                if y == 2 {
                    let v = l.get(A);
                    l.b.store(port, v);
                } else {
                    let v = l.load(port);
                    l.set(A, v);
                }
            }
            4 => {
                let sp = l.b.reg(SP, Ty::I16);
                let above = l.offset(sp, 1);
                let (lo, hi) = (l.load(sp), l.load(above));
                let v = l.hl();
                let (vl, vh) = l.split(v);
                l.b.store(sp, vl);
                l.b.store(above, vh);
                let w = l.word(lo, hi);
                l.set_hl(w);
            }
            5 => l.exchange(&[(D, H), (E, L)]),
            6 => {
                l.set(IFF1, c8(0));
                l.set(IFF2, c8(0));
            }
            // Only reached when `EI` could not be joined with what follows.
            _ => {
                l.set(IFF1, c8(1));
                l.set(IFF2, c8(1));
            }
        },
        (_, 5) if q == 0 => {
            let v = if p == 3 {
                let f = l.flags();
                let a = l.get(A);
                l.word(f, a)
            } else {
                l.pair(p)
            };
            l.push(v);
        }
        (_, 5) => {
            let to = l.word_operand()?;
            let next = at.offset(l.read - at.addr);
            flow = l.call(to, next);
        }
        (_, 6) => {
            let v = l.byte()?;
            l.alu(y, c8(v));
        }
        _ => {
            let next = at.offset(l.read - at.addr);
            flow = l.call(y as u16 * 8, next);
        }
    }
    Some(finish(l, at, flow, None))
}

impl Lifter<'_> {
    /// H, N and C, for the instructions that leave S, Z and P/V alone.
    fn other_flags_keeping_parity(&mut self, h: Val, n: Val, c: Val) {
        for (r, v) in [(HF, h), (NF, n), (CF, c)] {
            self.b.set(r, v);
        }
    }
}

fn extended(mut l: Lifter, at: CodeAddr) -> Option<Lifted> {
    let op = l.byte()?;
    let (x, y, z) = (op >> 6, op >> 3 & 7, op & 7);
    let (p, q) = (y >> 1, y & 1);
    if text::extended(op).is_none() {
        l.spend(8);
        return Some(finish(l, at, Flow::Next, None));
    }
    let cycles = match (x, z) {
        (1, 0 | 1) => 12,
        (1, 2) => 15,
        (1, 3) => 20,
        (1, 5) => 14,
        (1, 7) => [9, 9, 9, 9, 18, 18, 8, 8][y as usize],
        (1, _) => 8,
        _ => 16,
    };
    l.spend(cycles);
    let mut flow = Flow::Next;
    match (x, z) {
        (1, 0) => {
            let port = l.port();
            let v = l.load(port);
            let par = l.parity(v);
            l.result_flags(v);
            l.b.set(HF, c1(false));
            l.b.set(PF, par);
            l.b.set(NF, c1(false));
            if y != 6 {
                l.set(REGISTER[y as usize], v);
            }
        }
        (1, 1) => {
            let v = if y == 6 { c8(0) } else { l.get(REGISTER[y as usize]) };
            let port = l.port();
            l.b.store(port, v);
        }
        (1, 2) => l.add_words_with_carry(p, q == 0),
        (1, 3) => {
            let a = l.word_operand()?;
            if q == 0 {
                let v = l.pair(p);
                let (lo, hi) = l.split(v);
                l.write(c16(a), lo);
                l.write(c16(a.wrapping_add(1)), hi);
            } else {
                let (lo, hi) = (l.load(c16(a)), l.load(c16(a.wrapping_add(1))));
                let v = l.word(lo, hi);
                l.set_pair(p, v);
            }
        }
        (1, 4) => {
            let a = l.get(A);
            let r = l.add(c8(0), a, c1(false), true);
            l.set(A, r);
        }
        (1, 5) => {
            let iff = l.get(IFF2);
            l.set(IFF1, iff);
            let to = l.pop();
            flow = l.indirect(to);
        }
        (1, 6) => l.set(IM, c8([0, 0, 1, 2][(y & 3) as usize])),
        (1, _) => match y {
            0 => {
                let v = l.get(A);
                l.set(I, v);
            }
            1 => {
                let v = l.get(A);
                l.b.store(Val::i32(REFRESH), v);
            }
            2 | 3 => {
                let v = if y == 2 { l.get(I) } else { l.load(Val::i32(REFRESH)) };
                let iff = l.get(IFF2);
                let on = l.b.bit(iff, 0);
                l.set(A, v);
                l.result_flags(v);
                l.b.set(HF, c1(false));
                l.b.set(PF, on);
                l.b.set(NF, c1(false));
            }
            _ => {
                // Digits move between A and `(HL)`.
                let hl = l.pair(2);
                let m = l.load(hl);
                let a = l.get(A);
                let kept = l.b.and(a, c8(0xf0));
                let digit = l.b.and(a, c8(0x0f));
                let (new_a, new_m) = if y == 4 {
                    let low = l.b.and(m, c8(0x0f));
                    let high = l.b.bin(BinOp::LShr, m, c8(4));
                    let up = l.b.bin(BinOp::Shl, digit, c8(4));
                    (l.b.or(kept, low), l.b.or(up, high))
                } else {
                    let high = l.b.bin(BinOp::LShr, m, c8(4));
                    let up = l.b.bin(BinOp::Shl, m, c8(4));
                    (l.b.or(kept, high), l.b.or(up, digit))
                };
                l.write(hl, new_m);
                l.set(A, new_a);
                let par = l.parity(new_a);
                l.result_flags(new_a);
                l.b.set(HF, c1(false));
                l.b.set(PF, par);
                l.b.set(NF, c1(false));
            }
        },
        _ => {
            let again = l.block(y, z)?;
            if y >= 6 {
                // Repeating means running the same instruction again, so that
                // interrupts can come in between.
                let pre = l.b.take();
                l.spend(5);
                let here = CodeAddr::new(l.at, 0);
                l.stored.clear();
                return Some(finish(l, at, Flow::Jump(here), Some((again, pre))));
            }
        }
    }
    Some(finish(l, at, flow, None))
}
