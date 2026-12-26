//! Instruction semantics.
//!
//! Time is counted in machine cycles. Every access to memory happens at the end
//! of its cycle, so the cycles before it are spent first.

use crate::state::*;
use crate::{text, HALT, JAM, STOP, SYNC};
use lift_core::*;

fn c8(v: u8) -> Val {
    Val::Const(v as u64, Ty::I8)
}
fn c16(v: u16) -> Val {
    Val::Const(v as u64, Ty::I16)
}

/// Registers by their number in an opcode; 6 stands for `[HL]`.
const REGISTER: [RegId; 8] = [B, C, D, E, H, L, A, A];

struct Lifter<'a> {
    b: Builder,
    code: &'a dyn CodeSource,
    at: CodeAddr,
    /// Cycles since the last access.
    pending: u32,
    /// Where memory was written, if that may switch banks.
    stored: Option<Val>,
}

impl Lifter<'_> {
    fn idle(&mut self, cycles: u32) {
        self.pending += cycles;
    }
    fn settle(&mut self) {
        let n = std::mem::take(&mut self.pending);
        self.b.spend(Val::i32(n));
    }
    fn load(&mut self, a: Val) -> Val {
        self.pending += 1;
        self.settle();
        self.b.load(a, Ty::I8)
    }
    fn store(&mut self, a: Val, v: Val) {
        self.pending += 1;
        self.settle();
        self.b.store(a, v);
    }
    /// A store that may be to a register of the cartridge.
    fn write(&mut self, a: Val, v: Val) {
        self.store(a, v);
        self.stored = Some(a);
    }

    fn get(&mut self, r: RegId) -> Val {
        self.b.reg(r, Ty::I8)
    }
    fn flag(&mut self, r: RegId) -> Val {
        self.b.reg(r, Ty::I1)
    }
    fn set_flags(&mut self, z: Val, n: Val, h: Val, c: Val) {
        for (r, v) in [(ZF, z), (NF, n), (HF, h), (CF, c)] {
            self.b.set(r, v);
        }
    }

    fn word(&mut self, lo: Val, hi: Val) -> Val {
        let (lo, hi) = (self.b.zext(lo, Ty::I16), self.b.zext(hi, Ty::I16));
        let hi = self.b.bin(BinOp::Shl, hi, c16(8));
        self.b.or(hi, lo)
    }
    fn split(&mut self, v: Val) -> (Val, Val) {
        let hi = self.b.bin(BinOp::LShr, v, c16(8));
        (self.b.trunc(v, Ty::I8), self.b.trunc(hi, Ty::I8))
    }
    /// BC, DE, HL or SP by number.
    fn pair(&mut self, p: u8) -> Val {
        if p == 3 {
            return self.b.reg(SP, Ty::I16);
        }
        let (hi, lo) = (self.get(REGISTER[p as usize * 2]), self.get(REGISTER[p as usize * 2 + 1]));
        self.word(lo, hi)
    }
    fn set_pair(&mut self, p: u8, v: Val) {
        if p == 3 {
            return self.b.set(SP, v);
        }
        let (lo, hi) = self.split(v);
        self.b.set(REGISTER[p as usize * 2], hi);
        self.b.set(REGISTER[p as usize * 2 + 1], lo);
    }

    /// An operand by its number in an opcode.
    fn operand(&mut self, n: u8) -> Val {
        if n == 6 {
            let hl = self.pair(2);
            self.load(hl)
        } else {
            self.get(REGISTER[n as usize])
        }
    }
    fn set_operand(&mut self, n: u8, v: Val) {
        if n == 6 {
            let hl = self.pair(2);
            self.write(hl, v);
        } else {
            self.b.set(REGISTER[n as usize], v);
        }
    }

    fn push_byte(&mut self, v: Val) {
        let sp = self.b.reg(SP, Ty::I16);
        let sp = self.b.sub(sp, c16(1));
        self.b.set(SP, sp);
        self.store(sp, v);
    }
    fn push(&mut self, v: Val) {
        let (lo, hi) = self.split(v);
        self.idle(1);
        self.push_byte(hi);
        self.push_byte(lo);
    }
    fn pop_byte(&mut self) -> Val {
        let sp = self.b.reg(SP, Ty::I16);
        let v = self.load(sp);
        let sp = self.b.add(sp, c16(1));
        self.b.set(SP, sp);
        v
    }
    fn pop(&mut self) -> Val {
        let (lo, hi) = (self.pop_byte(), self.pop_byte());
        self.word(lo, hi)
    }

    /// An operand byte, which is read from the code if the program changes it.
    fn byte(&mut self, n: u64) -> Option<Val> {
        let a = self.at.addr + n;
        if self.code.patched(a) {
            self.idle(0);
            return Some(self.load(c16(a as u16)));
        }
        self.idle(1);
        Some(c8(self.code.fetch8(a)?))
    }
    fn immediate(&mut self) -> Option<Val> {
        let (lo, hi) = (self.byte(1)?, self.byte(2)?);
        Some(self.word(lo, hi))
    }
    /// The target of a relative jump.
    fn relative(&mut self, offset: Val) -> Val {
        let after = self.at.addr as u16 + 2;
        let offset = self.b.sext(offset, Ty::I16);
        self.b.add(c16(after), offset)
    }

    fn indirect(&mut self, to: Val) -> Flow {
        let target = self.b.zext(to, Ty::I32);
        Flow::Indirect { target, mode: c8(0), known: vec![] }
    }
    /// A jump to a CPU address: direct if it is certain what is there.
    fn jump(&mut self, to: Val) -> Flow {
        match to.as_const().and_then(|a| self.code.resolve(self.at, a)) {
            Some(a) => Flow::Jump(CodeAddr::new(a, 0)),
            None => self.indirect(to),
        }
    }
    fn call(&mut self, to: Val, ret: CodeAddr) -> Flow {
        match self.jump(to) {
            Flow::Jump(target) => Flow::Call { target, ret },
            Flow::Indirect { target, mode, .. } => Flow::IndirectCall { target, mode, ret },
            _ => unreachable!(),
        }
    }

    /// The operations between A and another value.
    fn alu(&mut self, op: u8, m: Val) {
        let a = self.get(A);
        let no = Val::i1(false);
        match op {
            0..=3 | 7 => {
                let carry = if op == 1 || op == 3 { self.flag(CF) } else { no };
                let subtract = op >= 2;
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
                let x = b.xor(x, r);
                let half = b.bit(x, 4);
                let full = b.bit(wide, 8);
                let z = b.is_zero(r);
                self.set_flags(z, Val::i1(subtract), half, full);
                if op != 7 {
                    self.b.set(A, r);
                }
            }
            _ => {
                let bin = match op {
                    4 => BinOp::And,
                    5 => BinOp::Xor,
                    _ => BinOp::Or,
                };
                let r = self.b.bin(bin, a, m);
                let z = self.b.is_zero(r);
                self.set_flags(z, no, Val::i1(op == 4), no);
                self.b.set(A, r);
            }
        }
    }

    /// Rotates and shifts, returning the result and the bit that fell out.
    fn shift(&mut self, op: u8, v: Val) -> (Val, Val) {
        let carry = if op == 2 || op == 3 { self.flag(CF) } else { Val::i1(false) };
        let b = &mut self.b;
        let left = matches!(op, 0 | 2 | 4);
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
            6 => {
                let lo = b.bin(BinOp::LShr, v, c8(4));
                let hi = b.bin(BinOp::Shl, v, c8(4));
                return (b.or(hi, lo), Val::i1(false));
            }
            _ => c8(0),
        };
        (b.or(moved, fill), out)
    }

    fn decimal_adjust(&mut self) {
        let a = self.get(A);
        let (n, h, c) = (self.flag(NF), self.flag(HF), self.flag(CF));
        let b = &mut self.b;
        let added = b.not(n);
        // After an addition, digits past nine are corrected too.
        let big = b.cmp(CmpOp::Ult, c8(0x99), a);
        let big = b.and(added, big);
        let high = b.or(c, big);
        let low = b.and(a, c8(0x0f));
        let low = b.cmp(CmpOp::Ult, c8(9), low);
        let low = b.and(added, low);
        let low = b.or(h, low);
        let six = b.select(low, c8(6), c8(0));
        let sixty = b.select(high, c8(0x60), c8(0));
        let fix = b.or(six, sixty);
        let (sum, difference) = (b.add(a, fix), b.sub(a, fix));
        let r = b.select(n, difference, sum);
        let z = b.is_zero(r);
        b.set(A, r);
        b.set(ZF, z);
        b.set(HF, Val::i1(false));
        b.set(CF, high);
    }

    /// `SP + offset`, with the flags of adding the low bytes.
    fn stack_offset(&mut self, offset: Val) -> Val {
        let sp = self.b.reg(SP, Ty::I16);
        let e = self.b.sext(offset, Ty::I16);
        let r = self.b.add(sp, e);
        let x = self.b.xor(sp, e);
        let x = self.b.xor(x, r);
        let (h, c) = (self.b.bit(x, 4), self.b.bit(x, 8));
        self.set_flags(Val::i1(false), Val::i1(false), h, c);
        r
    }

    fn prefixed(&mut self, op: u8) {
        let (kind, y, z) = (op >> 6, op >> 3 & 7, op & 7);
        let v = self.operand(z);
        match kind {
            0 => {
                let (r, out) = self.shift(y, v);
                let zero = self.b.is_zero(r);
                self.set_flags(zero, Val::i1(false), Val::i1(false), out);
                self.set_operand(z, r);
            }
            1 => {
                let bit = self.b.bit(v, y as u32);
                let zero = self.b.not(bit);
                self.b.set(ZF, zero);
                self.b.set(NF, Val::i1(false));
                self.b.set(HF, Val::i1(true));
            }
            2 => {
                let r = self.b.and(v, c8(!(1 << y)));
                self.set_operand(z, r);
            }
            _ => {
                let r = self.b.or(v, c8(1 << y));
                self.set_operand(z, r);
            }
        }
    }

    /// `NZ`, `Z`, `NC` or `C`.
    fn condition(&mut self, n: u8) -> Val {
        let f = self.flag(if n < 2 { ZF } else { CF });
        if n & 1 != 0 {
            f
        } else {
            self.b.not(f)
        }
    }
}

pub fn lift(code: &dyn CodeSource, at: CodeAddr) -> Option<Lifted> {
    let mut op = code.fetch8(at.addr)?;
    // Interrupts are enabled after the instruction that follows `EI`, so the two
    // are lifted as one: nothing can interrupt in between.
    let enable = op == 0xfb && code.fetch8(at.addr + 1).is_some_and(|next| next != 0xfb);
    let mut start = at;
    if enable {
        start = at.offset(1);
        op = code.fetch8(start.addr)?;
    }
    let mut l = Lifter { b: Builder::new(), code, at: start, pending: 1 + enable as u32, stored: None };
    let size = text::length(op) + enable as u32;
    let next = at.offset(size as u64);
    let after = next.addr as u16;
    if enable {
        l.b.set(IME, c8(1));
    }

    let (x, y, z) = (op >> 6, op >> 3 & 7, op & 7);
    let (p, q) = (y >> 1, y & 1);
    let trap = |name, args| Flow::Syscall { name, args, next };
    let mut flow = Flow::Next;

    // Conditional transfers: what happens only if taken goes into the body.
    let conditional = match (x, z) {
        (0, 0) if y >= 4 => Some(y - 4),
        (3, 0 | 2 | 4) if y < 4 => Some(y),
        _ => None,
    };
    if let Some(cc) = conditional {
        let target = match (x, z) {
            (0, _) => {
                let offset = l.byte(1)?;
                Some(l.relative(offset))
            }
            (3, 2 | 4) => Some(l.immediate()?),
            _ => {
                l.idle(1);
                None
            }
        };
        l.settle();
        let cond = l.condition(cc);
        let pre = l.b.take();
        flow = match (x, z) {
            (3, 0) => {
                let to = l.pop();
                l.idle(1);
                l.indirect(to)
            }
            (3, 4) => {
                l.push(c16(after));
                l.call(target?, next)
            }
            _ => {
                l.idle(1);
                l.jump(target?)
            }
        };
        l.settle();
        return Some(Lifted { at, size, pre, cond: Some(cond), body: l.b.take(), flow, tmps: l.b.tmps });
    }

    match (x, z) {
        (0, 0) => match y {
            0 => {}
            1 => {
                let a = l.immediate()?;
                let sp = l.b.reg(SP, Ty::I16);
                let (lo, hi) = l.split(sp);
                l.store(a, lo);
                let a = l.b.add(a, c16(1));
                l.store(a, hi);
            }
            2 => flow = trap(STOP, vec![]),
            _ => {
                let offset = l.byte(1)?;
                let to = l.relative(offset);
                l.idle(1);
                flow = l.jump(to);
            }
        },
        (0, 1) if q == 0 => {
            let v = l.immediate()?;
            l.set_pair(p, v);
        }
        (0, 1) => {
            let (hl, rr) = (l.pair(2), l.pair(p));
            let r = l.b.add(hl, rr);
            let x = l.b.xor(hl, rr);
            let x = l.b.xor(x, r);
            let h = l.b.bit(x, 12);
            let c = l.b.cmp(CmpOp::Ult, r, hl);
            l.b.set(NF, Val::i1(false));
            l.b.set(HF, h);
            l.b.set(CF, c);
            l.set_pair(2, r);
            l.idle(1);
        }
        (0, 2) => {
            let a = l.pair(p.min(2));
            if q == 0 {
                let v = l.get(A);
                l.write(a, v);
            } else {
                let v = l.load(a);
                l.b.set(A, v);
            }
            if p >= 2 {
                let moved = l.b.add(a, c16(if p == 2 { 1 } else { 0xffff }));
                l.set_pair(2, moved);
            }
        }
        (0, 3) => {
            let v = l.pair(p);
            let v = l.b.add(v, c16(if q == 0 { 1 } else { 0xffff }));
            l.set_pair(p, v);
            l.idle(1);
        }
        (0, 4 | 5) => {
            let v = l.operand(y);
            let r = l.b.add(v, c8(if z == 4 { 1 } else { 0xff }));
            let zero = l.b.is_zero(r);
            let low = l.b.and(r, c8(0x0f));
            let half = l.b.cmp(CmpOp::Eq, low, c8(if z == 4 { 0 } else { 0x0f }));
            l.b.set(ZF, zero);
            l.b.set(NF, Val::i1(z == 5));
            l.b.set(HF, half);
            l.set_operand(y, r);
        }
        (0, 6) => {
            let v = l.byte(1)?;
            l.set_operand(y, v);
        }
        (0, _) => match y {
            0..=3 => {
                let a = l.get(A);
                let (r, out) = l.shift(y, a);
                l.set_flags(Val::i1(false), Val::i1(false), Val::i1(false), out);
                l.b.set(A, r);
            }
            4 => l.decimal_adjust(),
            5 => {
                let a = l.get(A);
                let r = l.b.not(a);
                l.b.set(A, r);
                l.b.set(NF, Val::i1(true));
                l.b.set(HF, Val::i1(true));
            }
            _ => {
                let c = if y == 6 {
                    Val::i1(true)
                } else {
                    let c = l.flag(CF);
                    l.b.not(c)
                };
                l.b.set(NF, Val::i1(false));
                l.b.set(HF, Val::i1(false));
                l.b.set(CF, c);
            }
        },
        (1, _) if op == 0x76 => flow = trap(HALT, vec![]),
        (1, _) => {
            let v = l.operand(z);
            l.set_operand(y, v);
        }
        (2, _) => {
            let v = l.operand(z);
            l.alu(y, v);
        }
        (_, 0) => match y {
            4 | 6 => {
                let n = l.byte(1)?;
                let a = l.b.zext(n, Ty::I16);
                let a = l.b.or(a, c16(0xff00));
                if y == 4 {
                    let v = l.get(A);
                    l.store(a, v);
                } else {
                    let v = l.load(a);
                    l.b.set(A, v);
                }
            }
            5 => {
                let e = l.byte(1)?;
                let r = l.stack_offset(e);
                l.b.set(SP, r);
                l.idle(2);
            }
            _ => {
                let e = l.byte(1)?;
                let r = l.stack_offset(e);
                l.set_pair(2, r);
                l.idle(1);
            }
        },
        (_, 1) if q == 0 => {
            let v = l.pop();
            if p == 3 {
                let (f, a) = l.split(v);
                l.b.set(A, a);
                for (r, bit) in [(ZF, 7), (NF, 6), (HF, 5), (CF, 4)] {
                    let v = l.b.bit(f, bit);
                    l.b.set(r, v);
                }
            } else {
                l.set_pair(p, v);
            }
        }
        (_, 1) => match p {
            0 | 1 => {
                if p == 1 {
                    l.b.set(IME, c8(1));
                }
                let to = l.pop();
                l.idle(1);
                flow = l.indirect(to);
            }
            2 => {
                let to = l.pair(2);
                flow = l.indirect(to);
            }
            _ => {
                let v = l.pair(2);
                l.b.set(SP, v);
                l.idle(1);
            }
        },
        (_, 2) => {
            let a = if q == 0 {
                let c = l.get(C);
                let a = l.b.zext(c, Ty::I16);
                l.b.or(a, c16(0xff00))
            } else {
                l.immediate()?
            };
            if y == 4 || y == 5 {
                let v = l.get(A);
                l.write(a, v);
            } else {
                let v = l.load(a);
                l.b.set(A, v);
            }
        }
        (_, 3) => match y {
            0 => {
                let to = l.immediate()?;
                l.idle(1);
                flow = l.jump(to);
            }
            1 => {
                let second = code.fetch8(start.addr + 1)?;
                l.idle(1);
                l.prefixed(second);
            }
            6 => l.b.set(IME, c8(0)),
            // Only reached when `EI` could not be joined with what follows.
            7 => l.b.set(IME, c8(1)),
            _ => flow = trap(JAM, vec![Val::i32(op as u32)]),
        },
        (_, 4) => flow = trap(JAM, vec![Val::i32(op as u32)]),
        (_, 5) if q == 0 => {
            let v = if p == 3 {
                let mut f = c8(0);
                for (r, bit) in [(ZF, 7), (NF, 6), (HF, 5), (CF, 4)] {
                    let v = l.flag(r);
                    let v = l.b.zext(v, Ty::I8);
                    let v = l.b.bin(BinOp::Shl, v, c8(bit));
                    f = l.b.or(f, v);
                }
                let a = l.get(A);
                l.word(f, a)
            } else {
                l.pair(p)
            };
            l.push(v);
        }
        (_, 5) if p == 0 => {
            let to = l.immediate()?;
            l.push(c16(after));
            flow = l.call(to, next);
        }
        (_, 5) => flow = trap(JAM, vec![Val::i32(op as u32)]),
        (_, 6) => {
            let v = l.byte(1)?;
            l.alu(y, v);
        }
        _ => {
            l.push(c16(after));
            flow = l.call(c16(y as u16 * 8), next);
        }
    }
    l.settle();

    // A write to the cartridge may switch banks.
    let (mut pre, mut cond) = (vec![], None);
    if flow == Flow::Next {
        if let (Some(a), Some(s)) = (l.stored, code.switch()) {
            let sync = trap(SYNC, vec![]);
            match a.as_const() {
                Some(a) if s.hit(a as u16, true) => flow = sync,
                Some(_) => {}
                None => {
                    let a = l.b.and(a, c16(s.mask));
                    let a = l.b.sub(a, c16(s.first));
                    cond = Some(l.b.cmp(CmpOp::Ule, a, c16(s.last - s.first)));
                    pre = l.b.take();
                    flow = sync;
                }
            }
        }
    }
    Some(Lifted { at, size, pre, cond, body: l.b.take(), flow, tmps: l.b.tmps })
}
