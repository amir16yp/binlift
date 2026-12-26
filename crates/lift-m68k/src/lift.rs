//! The meaning of each instruction in the IR.

use crate::decode::{decode, movem_registers, Ea, Index, Insn, Op, Shift, Size};
use crate::state::*;
use crate::{cycles, BCD, CLOCKS_PER_CYCLE, STOP, TRAP};
use lift_core::semantics::Flags;
use lift_core::*;

fn ty(s: Size) -> Ty {
    match s {
        Size::Byte => Ty::I8,
        Size::Word => Ty::I16,
        Size::Long => Ty::I32,
    }
}

fn k(v: u32, t: Ty) -> Val {
    Val::Const(v as u64 & t.mask(), t)
}
fn k32(v: u32) -> Val {
    Val::i32(v)
}
fn k64(v: u64) -> Val {
    Val::Const(v, Ty::I64)
}

/// An operand that has been located: its address is computed and its
/// increments have happened.
#[derive(Clone, Copy)]
enum Place {
    Reg(RegId),
    Mem(Val),
    Value(u32),
}

struct Lifter {
    b: Builder,
}

impl Lifter {
    fn reg(&mut self, r: RegId) -> Val {
        self.b.reg(r, REGISTERS[r.0 as usize].ty)
    }
    fn flag(&mut self, r: RegId) -> Val {
        self.b.reg(r, Ty::I1)
    }
    fn add32(&mut self, a: Val, n: u32) -> Val {
        self.b.add(a, k32(n))
    }

    /// The value of an index register with its displacement left out.
    fn index(&mut self, x: Index) -> Val {
        let v = self.reg(r(x.reg));
        if x.long {
            v
        } else {
            let low = self.b.trunc(v, Ty::I16);
            self.b.sext(low, Ty::I32)
        }
    }

    /// The address of a memory operand that is not incremented or decremented.
    fn address(&mut self, e: Ea) -> Val {
        match e {
            Ea::Ind(n) => self.reg(a(n)),
            Ea::Disp(n, d) => {
                let base = self.reg(a(n));
                self.add32(base, d as i32 as u32)
            }
            Ea::Indexed(n, x) => {
                let base = self.reg(a(n));
                let index = self.index(x);
                let sum = self.b.add(base, index);
                self.add32(sum, x.disp as i32 as u32)
            }
            Ea::AbsW(v) | Ea::AbsL(v) | Ea::PcDisp(v) => k32(v),
            Ea::PcIndexed(base, x) => {
                let index = self.index(x);
                self.b.add(index, k32(base))
            }
            _ => unreachable!("{e:?} has no address"),
        }
    }

    fn place(&mut self, e: Ea, size: Size) -> Place {
        // The stack stays even.
        let step = |n: u8| if size == Size::Byte && n == 7 { 2 } else { size.bytes() };
        match e {
            Ea::D(n) => Place::Reg(d(n)),
            Ea::A(n) => Place::Reg(a(n)),
            Ea::Imm(v) => Place::Value(v),
            Ea::PostInc(n) => {
                let at = self.reg(a(n));
                let next = self.add32(at, step(n));
                self.b.set(a(n), next);
                Place::Mem(at)
            }
            Ea::PreDec(n) => {
                let old = self.reg(a(n));
                let at = self.b.sub(old, k32(step(n)));
                self.b.set(a(n), at);
                Place::Mem(at)
            }
            _ => Place::Mem(self.address(e)),
        }
    }

    fn read(&mut self, p: Place, size: Size) -> Val {
        match p {
            Place::Reg(r) => {
                let v = self.reg(r);
                self.b.trunc(v, ty(size))
            }
            Place::Mem(at) => self.b.load(at, ty(size)),
            Place::Value(v) => k(v, ty(size)),
        }
    }

    /// A data register keeps the bits above the size written.
    fn write(&mut self, p: Place, v: Val) {
        match p {
            Place::Reg(r) if v.ty() == Ty::I32 => self.b.set(r, v),
            Place::Reg(r) => {
                let old = self.reg(r);
                let keep = self.b.and(old, k32(!(v.ty().mask() as u32)));
                let new = self.b.zext(v, Ty::I32);
                let merged = self.b.or(keep, new);
                self.b.set(r, merged);
            }
            Place::Mem(at) => self.b.store(at, v),
            Place::Value(_) => unreachable!("an immediate cannot be written"),
        }
    }

    fn operand(&mut self, e: Ea, size: Size) -> Val {
        let p = self.place(e, size);
        self.read(p, size)
    }

    fn set_nz(&mut self, v: Val) {
        let n = self.b.is_negative(v);
        let z = self.b.is_zero(v);
        self.b.set(N, n);
        self.b.set(Z, z);
    }

    /// The flags of moves and logic.
    fn logic_flags(&mut self, v: Val) {
        self.set_nz(v);
        self.b.set(V, Val::i1(false));
        self.b.set(C, Val::i1(false));
    }

    fn arithmetic_flags(&mut self, f: Flags, subtract: bool, extend: bool) {
        let carry = if subtract { self.b.not(f.carry) } else { f.carry };
        self.b.set(N, f.negative);
        self.b.set(Z, f.zero);
        self.b.set(V, f.overflow);
        self.b.set(C, carry);
        if extend {
            self.b.set(X, carry);
        }
    }

    fn condition(&mut self, cc: u8) -> Val {
        let v = match cc >> 1 {
            0 => Val::i1(true),
            // hi: neither carry nor zero.
            1 => {
                let (c, z) = (self.flag(C), self.flag(Z));
                let any = self.b.or(c, z);
                self.b.not(any)
            }
            2 => {
                let c = self.flag(C);
                self.b.not(c)
            }
            3 => {
                let z = self.flag(Z);
                self.b.not(z)
            }
            4 => {
                let v = self.flag(V);
                self.b.not(v)
            }
            5 => {
                let n = self.flag(N);
                self.b.not(n)
            }
            // ge
            6 => {
                let (n, v) = (self.flag(N), self.flag(V));
                let differ = self.b.xor(n, v);
                self.b.not(differ)
            }
            // gt
            _ => {
                let (n, v, z) = (self.flag(N), self.flag(V), self.flag(Z));
                let differ = self.b.xor(n, v);
                let no = self.b.or(differ, z);
                self.b.not(no)
            }
        };
        if cc & 1 != 0 {
            self.b.not(v)
        } else {
            v
        }
    }

    fn push32(&mut self, v: Val) {
        let sp = self.reg(SP);
        let sp = self.b.sub(sp, k32(4));
        self.b.set(SP, sp);
        self.b.store(sp, v);
    }

    fn pop(&mut self, t: Ty) -> Val {
        let sp = self.reg(SP);
        let v = self.b.load(sp, t);
        let next = self.add32(sp, t.bytes());
        self.b.set(SP, next);
        v
    }

    /// The condition codes as the low byte of the status register.
    fn ccr(&mut self) -> Val {
        let mut all = k(0, Ty::I16);
        for (n, r) in [C, V, Z, N, X].into_iter().enumerate() {
            let f = self.flag(r);
            let f = self.b.zext(f, Ty::I16);
            let f = self.b.bin(BinOp::Shl, f, k(n as u32, Ty::I16));
            all = self.b.or(all, f);
        }
        all
    }

    fn sr(&mut self) -> Val {
        let ccr = self.ccr();
        let s = self.reg(S);
        let s = self.b.zext(s, Ty::I16);
        let s = self.b.bin(BinOp::Shl, s, k(13, Ty::I16));
        let mask = self.reg(MASK);
        let mask = self.b.zext(mask, Ty::I16);
        let mask = self.b.bin(BinOp::Shl, mask, k(8, Ty::I16));
        let v = self.b.or(ccr, s);
        self.b.or(v, mask)
    }

    fn set_ccr(&mut self, v: Val) {
        for (n, r) in [C, V, Z, N, X].into_iter().enumerate() {
            let bit = self.b.bit(v, n as u32);
            self.b.set(r, bit);
        }
    }

    /// Write the status register, changing stacks with the mode.
    fn set_sr(&mut self, v: Val) {
        let old = self.reg(S);
        let s = self.b.bit(v, 13);
        let s = self.b.zext(s, Ty::I8);
        let change = self.b.cmp(CmpOp::Ne, old, s);
        let (sp, other) = (self.reg(SP), self.reg(OTHER_SP));
        let new_sp = self.b.select(change, other, sp);
        let new_other = self.b.select(change, sp, other);
        self.b.set(SP, new_sp);
        self.b.set(OTHER_SP, new_other);
        self.b.set(S, s);
        let mask = self.b.bin(BinOp::LShr, v, k(8, Ty::I16));
        let mask = self.b.and(mask, k(7, Ty::I16));
        let mask = self.b.trunc(mask, Ty::I8);
        self.b.set(MASK, mask);
        self.set_ccr(v);
    }

    /// `abcd`, `sbcd` and `nbcd`.
    fn bcd(&mut self, a: Val, b: Val, subtract: bool) -> Val {
        let x = self.flag(X);
        let x = self.b.zext(x, Ty::I32);
        let how = self.b.or(x, k32(subtract as u32 * 2));
        let (a, b) = (self.b.zext(a, Ty::I32), self.b.zext(b, Ty::I32));
        let r = self.b.pure(BCD, vec![a, b, how], Ty::I32);
        let carry = self.b.bit(r, 8);
        let result = self.b.trunc(r, Ty::I8);
        let zero = self.b.is_zero(result);
        let z = self.flag(Z);
        let z = self.b.and(z, zero);
        self.b.set(Z, z);
        let n = self.b.is_negative(result);
        self.b.set(N, n);
        self.b.set(C, carry);
        self.b.set(X, carry);
        result
    }

    /// Shift or rotate `v` by `count` (I64, below 64), and set the flags.
    fn shift(&mut self, kind: Shift, left: bool, v: Val, count: Val) -> Val {
        let t = v.ty();
        let bits = t.bits() as u64;
        let none = self.b.cmp(CmpOp::Eq, count, k64(0));
        let zero = Val::i1(false);
        let mut overflow = zero;
        let (result, carry, extend) = match (kind, left) {
            (Shift::As | Shift::Ls, true) => {
                let wide = self.b.zext(v, Ty::I64);
                let shifted = self.b.bin(BinOp::Shl, wide, count);
                let result = self.b.trunc(shifted, t);
                let out = self.b.bit(shifted, bits as u32);
                if kind == Shift::As {
                    // Whether the sign ever changed on the way.
                    let before = self.b.sext(v, Ty::I64);
                    let after = self.b.sext(result, Ty::I64);
                    let back = self.b.bin(BinOp::AShr, after, count);
                    overflow = self.b.cmp(CmpOp::Ne, back, before);
                }
                let carry = self.b.select(none, zero, out);
                (result, carry, Some(out))
            }
            (Shift::As | Shift::Ls, false) => {
                let (extend, op) = match kind {
                    Shift::As => (CastOp::SExt, BinOp::AShr),
                    _ => (CastOp::ZExt, BinOp::LShr),
                };
                let wide = self.b.cast(extend, v, Ty::I64);
                let shifted = self.b.bin(op, wide, count);
                let result = self.b.trunc(shifted, t);
                let less = self.b.sub(count, k64(1));
                let less = self.b.and(less, k64(63));
                let last = self.b.bin(op, wide, less);
                let out = self.b.trunc(last, Ty::I1);
                let carry = self.b.select(none, zero, out);
                (result, carry, Some(out))
            }
            (Shift::Ro, _) => {
                let by = self.b.and(count, k64(bits - 1));
                let other = self.b.sub(k64(bits), by);
                let wide = self.b.zext(v, Ty::I64);
                let (first, second) = if left { (BinOp::Shl, BinOp::LShr) } else { (BinOp::LShr, BinOp::Shl) };
                let x = self.b.bin(first, wide, by);
                let y = self.b.bin(second, wide, other);
                let both = self.b.or(x, y);
                let result = self.b.trunc(both, t);
                let out = if left { self.b.trunc(result, Ty::I1) } else { self.b.is_negative(result) };
                let carry = self.b.select(none, zero, out);
                (result, carry, None)
            }
            (Shift::Rox, _) => {
                // A ring of one more bit than the operand, with X on top.
                let ring = bits + 1;
                let by = self.b.bin(BinOp::URem, count, k64(ring));
                let other = self.b.sub(k64(ring), by);
                let x = self.flag(X);
                let x = self.b.zext(x, Ty::I64);
                let x = self.b.bin(BinOp::Shl, x, k64(bits));
                let wide = self.b.zext(v, Ty::I64);
                let whole = self.b.or(wide, x);
                let (first, second) = if left { (BinOp::Shl, BinOp::LShr) } else { (BinOp::LShr, BinOp::Shl) };
                let y = self.b.bin(first, whole, by);
                let z = self.b.bin(second, whole, other);
                let both = self.b.or(y, z);
                let result = self.b.trunc(both, t);
                let top = self.b.bit(both, bits as u32);
                self.b.set(X, top);
                (result, top, None)
            }
        };
        if let Some(out) = extend {
            let old = self.flag(X);
            let new = self.b.select(none, old, out);
            self.b.set(X, new);
        }
        self.set_nz(result);
        self.b.set(V, overflow);
        self.b.set(C, carry);
        result
    }

    fn multiply(&mut self, i: &Insn, signed: bool) {
        let Ea::D(n) = i.dst else { unreachable!() };
        let src = self.operand(i.src, Size::Word);
        let dst = self.operand(i.dst, Size::Word);
        let how = if signed { CastOp::SExt } else { CastOp::ZExt };
        let (x, y) = (self.b.cast(how, src, Ty::I32), self.b.cast(how, dst, Ty::I32));
        let r = self.b.bin(BinOp::Mul, x, y);
        self.b.set(d(n), r);
        self.logic_flags(r);
    }

    /// Divide, and say whether the divisor is zero. The register changes only
    /// if the quotient fits in a word.
    fn divide(&mut self, i: &Insn, signed: bool) -> Val {
        let Ea::D(n) = i.dst else { unreachable!() };
        let src = self.operand(i.src, Size::Word);
        let old = self.reg(d(n));
        let zero = self.b.is_zero(src);
        let how = if signed { CastOp::SExt } else { CastOp::ZExt };
        // In 64 bits no quotient overflows.
        let divisor = self.b.cast(how, src, Ty::I64);
        let divisor = self.b.select(zero, k64(1), divisor);
        let dividend = self.b.cast(how, old, Ty::I64);
        let (div, rem) = if signed { (BinOp::SDiv, BinOp::SRem) } else { (BinOp::UDiv, BinOp::URem) };
        let q = self.b.bin(div, dividend, divisor);
        let m = self.b.bin(rem, dividend, divisor);
        let low = self.b.trunc(q, Ty::I16);
        let back = self.b.cast(how, low, Ty::I64);
        let over = self.b.cmp(CmpOp::Ne, back, q);
        let low32 = self.b.zext(low, Ty::I32);
        let m = self.b.trunc(m, Ty::I32);
        let high = self.b.bin(BinOp::Shl, m, k32(16));
        let result = self.b.or(high, low32);
        let keep = self.b.or(zero, over);
        let new = self.b.select(keep, old, result);
        self.b.set(d(n), new);
        let n_flag = self.b.is_negative(low);
        let z_flag = self.b.is_zero(low);
        let n_flag = self.b.select(over, Val::i1(true), n_flag);
        let z_flag = self.b.select(over, Val::i1(false), z_flag);
        self.b.set(N, n_flag);
        self.b.set(Z, z_flag);
        self.b.set(V, over);
        self.b.set(C, Val::i1(false));
        zero
    }

    fn move_multiple(&mut self, i: &Insn) {
        let Ea::Imm(list) = i.src else { unreachable!() };
        let t = ty(i.size);
        let step = i.size.bytes();
        if i.op == Op::MovemStore {
            if let Ea::PreDec(n) = i.dst {
                // From the highest register down.
                let regs = movem_registers(list as u16, true);
                let values: Vec<Val> = regs.iter().map(|&x| self.operand_reg(x, i.size)).collect();
                let mut at = self.reg(a(n));
                for &v in values.iter().rev() {
                    at = self.b.sub(at, k32(step));
                    self.b.store(at, v);
                }
                self.b.set(a(n), at);
                return;
            }
            let base = self.address(i.dst);
            for (k, x) in movem_registers(list as u16, false).into_iter().enumerate() {
                let v = self.operand_reg(x, i.size);
                let at = self.add32(base, k as u32 * step);
                self.b.store(at, v);
            }
            return;
        }
        let base = match i.dst {
            Ea::PostInc(n) => self.reg(a(n)),
            e => self.address(e),
        };
        let regs = movem_registers(list as u16, false);
        for (k, &x) in regs.iter().enumerate() {
            let at = self.add32(base, k as u32 * step);
            let v = self.b.load(at, t);
            let v = self.b.sext(v, Ty::I32);
            self.b.set(r(x), v);
        }
        if let Ea::PostInc(n) = i.dst {
            let end = self.add32(base, regs.len() as u32 * step);
            self.b.set(a(n), end);
        }
    }

    fn operand_reg(&mut self, n: u8, size: Size) -> Val {
        self.read(Place::Reg(r(n)), size)
    }

    /// `movep`: the bytes of a data register, at every other address.
    fn move_peripheral(&mut self, i: &Insn) {
        let count = i.size.bytes();
        match (i.src, i.dst) {
            (Ea::D(n), memory) => {
                let base = self.address(memory);
                let v = self.reg(d(n));
                for k in 0..count {
                    let shifted = self.b.bin(BinOp::LShr, v, k32(8 * (count - 1 - k)));
                    let byte = self.b.trunc(shifted, Ty::I8);
                    let at = self.add32(base, 2 * k);
                    self.b.store(at, byte);
                }
            }
            (memory, Ea::D(n)) => {
                let base = self.address(memory);
                let mut all = k32(0);
                for k in 0..count {
                    let at = self.add32(base, 2 * k);
                    let byte = self.b.load(at, Ty::I8);
                    let byte = self.b.zext(byte, Ty::I32);
                    let shifted = self.b.bin(BinOp::Shl, byte, k32(8 * (count - 1 - k)));
                    all = self.b.or(all, shifted);
                }
                let v = if i.size == Size::Word { self.b.trunc(all, Ty::I16) } else { all };
                self.write(Place::Reg(d(n)), v);
            }
            _ => unreachable!(),
        }
    }
}

pub(crate) fn lift(code: &dyn CodeSource, at: CodeAddr) -> Option<Lifted> {
    let i = decode(code, at.addr as u32)?;
    let mut l = Lifter { b: Builder::new() };
    let next = CodeAddr::new(at.addr + i.len as u64, 0);
    let code_at = |v: u32| CodeAddr::new(v as u64 & 0xff_ffff, 0);
    let now = Val::Const(0, Ty::I8);
    let mut flow = Flow::Next;
    let mut cond = None;
    let mut pre = None;
    // Traps: the number of the exception, and where to return to.
    let trap = |vector: Val, ret: CodeAddr| Flow::Syscall { name: TRAP, args: vec![vector], next: ret };

    l.b.spend(k32(cycles(&i) * CLOCKS_PER_CYCLE));
    match i.op {
        Op::Move => {
            let v = l.operand(i.src, i.size);
            let to = l.place(i.dst, i.size);
            l.logic_flags(v);
            l.write(to, v);
        }
        Op::MoveA => {
            let v = l.operand(i.src, i.size);
            let v = l.b.sext(v, Ty::I32);
            let to = l.place(i.dst, Size::Long);
            l.write(to, v);
        }
        Op::Add | Op::Sub | Op::Cmp => {
            let src = l.operand(i.src, i.size);
            let to = l.place(i.dst, i.size);
            let dst = l.read(to, i.size);
            let (r, f) = if i.op == Op::Add {
                l.b.add_with_carry(dst, src, Val::i1(false))
            } else {
                l.b.sub_with_flags(dst, src)
            };
            l.arithmetic_flags(f, i.op != Op::Add, i.op != Op::Cmp);
            if i.op != Op::Cmp {
                l.write(to, r);
            }
        }
        Op::AddA | Op::SubA | Op::CmpA => {
            let src = l.operand(i.src, i.size);
            let src = l.b.sext(src, Ty::I32);
            let to = l.place(i.dst, Size::Long);
            let dst = l.read(to, Size::Long);
            match i.op {
                Op::CmpA => {
                    let (_, f) = l.b.sub_with_flags(dst, src);
                    l.arithmetic_flags(f, true, false);
                }
                Op::AddA => {
                    let r = l.b.add(dst, src);
                    l.write(to, r);
                }
                _ => {
                    let r = l.b.sub(dst, src);
                    l.write(to, r);
                }
            }
        }
        Op::AddX | Op::SubX | Op::NegX => {
            let (src, to) = if i.op == Op::NegX {
                let to = l.place(i.dst, i.size);
                (l.read(to, i.size), to)
            } else {
                let src = l.operand(i.src, i.size);
                (src, l.place(i.dst, i.size))
            };
            let dst = if i.op == Op::NegX { k(0, ty(i.size)) } else { l.read(to, i.size) };
            let x = l.flag(X);
            let add = i.op == Op::AddX;
            // Subtracting is adding the complement, with the borrow inverted.
            let (src, carry_in) = if add { (src, x) } else { (l.b.not(src), l.b.not(x)) };
            let (r, mut f) = l.b.add_with_carry(dst, src, carry_in);
            let z = l.flag(Z);
            f.zero = l.b.and(z, f.zero);
            l.arithmetic_flags(f, !add, true);
            l.write(to, r);
        }
        Op::Neg => {
            let to = l.place(i.dst, i.size);
            let v = l.read(to, i.size);
            let (r, f) = l.b.sub_with_flags(k(0, ty(i.size)), v);
            l.arithmetic_flags(f, true, true);
            l.write(to, r);
        }
        Op::And | Op::Or | Op::Eor => {
            let src = l.operand(i.src, i.size);
            let to = l.place(i.dst, i.size);
            let dst = l.read(to, i.size);
            let r = match i.op {
                Op::And => l.b.and(dst, src),
                Op::Or => l.b.or(dst, src),
                _ => l.b.xor(dst, src),
            };
            l.logic_flags(r);
            l.write(to, r);
        }
        Op::Not => {
            let to = l.place(i.dst, i.size);
            let v = l.read(to, i.size);
            let r = l.b.not(v);
            l.logic_flags(r);
            l.write(to, r);
        }
        Op::Clr => {
            let to = l.place(i.dst, i.size);
            let zero = k(0, ty(i.size));
            l.logic_flags(zero);
            l.write(to, zero);
        }
        Op::Tst => {
            let v = l.operand(i.dst, i.size);
            l.logic_flags(v);
        }
        Op::Tas => {
            let to = l.place(i.dst, i.size);
            let v = l.read(to, i.size);
            l.logic_flags(v);
            // The Mega Drive loses the write of this read-modify-write cycle,
            // and games depend on that.
            if let Place::Reg(_) = to {
                let set = l.b.or(v, k(0x80, Ty::I8));
                l.write(to, set);
            }
        }
        Op::Btst | Op::Bchg | Op::Bclr | Op::Bset => {
            let number = l.operand(i.src, Size::Byte);
            let number = l.b.zext(number, ty(i.size));
            let mask = if i.size == Size::Long { 31 } else { 7 };
            let number = l.b.and(number, k(mask, ty(i.size)));
            let bit = l.b.bin(BinOp::Shl, k(1, ty(i.size)), number);
            let to = l.place(i.dst, i.size);
            let v = l.read(to, i.size);
            let tested = l.b.and(v, bit);
            let z = l.b.is_zero(tested);
            l.b.set(Z, z);
            if i.op != Op::Btst {
                let r = match i.op {
                    Op::Bchg => l.b.xor(v, bit),
                    Op::Bset => l.b.or(v, bit),
                    _ => {
                        let clear = l.b.not(bit);
                        l.b.and(v, clear)
                    }
                };
                l.write(to, r);
            }
        }
        Op::Abcd | Op::Sbcd => {
            let src = l.operand(i.src, Size::Byte);
            let to = l.place(i.dst, Size::Byte);
            let dst = l.read(to, Size::Byte);
            let r = l.bcd(dst, src, i.op == Op::Sbcd);
            l.write(to, r);
        }
        Op::Nbcd => {
            let to = l.place(i.dst, Size::Byte);
            let v = l.read(to, Size::Byte);
            let r = l.bcd(k(0, Ty::I8), v, true);
            l.write(to, r);
        }
        Op::Movep => l.move_peripheral(&i),
        Op::MoveFromSr => {
            let to = l.place(i.dst, Size::Word);
            let v = l.sr();
            l.write(to, v);
        }
        Op::MoveToCcr => {
            let v = l.operand(i.src, Size::Word);
            l.set_ccr(v);
        }
        Op::MoveToSr => {
            let v = l.operand(i.src, Size::Word);
            l.set_sr(v);
        }
        Op::OrCcr | Op::AndCcr | Op::EorCcr | Op::OrSr | Op::AndSr | Op::EorSr => {
            let v = l.operand(i.src, Size::Word);
            let sr = l.sr();
            let whole = matches!(i.op, Op::OrSr | Op::AndSr | Op::EorSr);
            let v = match i.op {
                Op::OrCcr | Op::OrSr => l.b.or(sr, v),
                Op::EorCcr | Op::EorSr => l.b.xor(sr, v),
                // The upper byte stays.
                Op::AndCcr => {
                    let keep = l.b.or(v, k(0xff00, Ty::I16));
                    l.b.and(sr, keep)
                }
                _ => l.b.and(sr, v),
            };
            if whole {
                l.set_sr(v);
            } else {
                l.set_ccr(v);
            }
        }
        Op::Swap => {
            let Ea::D(n) = i.dst else { unreachable!() };
            let v = l.reg(d(n));
            let low = l.b.bin(BinOp::Shl, v, k32(16));
            let high = l.b.bin(BinOp::LShr, v, k32(16));
            let r = l.b.or(low, high);
            l.b.set(d(n), r);
            l.logic_flags(r);
        }
        Op::Ext => {
            let half = if i.size == Size::Word { Size::Byte } else { Size::Word };
            let v = l.operand(i.dst, half);
            let r = l.b.sext(v, ty(i.size));
            let to = l.place(i.dst, i.size);
            l.logic_flags(r);
            l.write(to, r);
        }
        Op::Exg => {
            let (x, y) = (l.place(i.src, Size::Long), l.place(i.dst, Size::Long));
            let (a, b) = (l.read(x, Size::Long), l.read(y, Size::Long));
            l.write(x, b);
            l.write(y, a);
        }
        Op::Lea => {
            let v = l.address(i.src);
            let to = l.place(i.dst, Size::Long);
            l.write(to, v);
        }
        Op::Pea => {
            let v = l.address(i.src);
            l.push32(v);
        }
        Op::MovemStore | Op::MovemLoad => l.move_multiple(&i),
        Op::Mulu => l.multiply(&i, false),
        Op::Muls => l.multiply(&i, true),
        Op::Divu | Op::Divs => {
            let zero = l.divide(&i, i.op == Op::Divs);
            pre = Some(l.b.take());
            cond = Some(zero);
            flow = trap(k32(5), next);
        }
        Op::Chk => {
            let bound = l.operand(i.src, Size::Word);
            let v = l.operand(i.dst, Size::Word);
            let below = l.b.is_negative(v);
            let above = l.b.cmp(CmpOp::Slt, bound, v);
            let outside = l.b.or(below, above);
            l.b.set(N, below);
            pre = Some(l.b.take());
            cond = Some(outside);
            flow = trap(k32(6), next);
        }
        Op::Trapv => {
            let v = l.flag(V);
            pre = Some(l.b.take());
            cond = Some(v);
            flow = trap(k32(7), next);
        }
        Op::Trap => {
            let Ea::Imm(vector) = i.src else { unreachable!() };
            flow = trap(k32(vector), next);
        }
        Op::Illegal => {
            let Ea::Imm(vector) = i.src else { unreachable!() };
            // The handler sees the address of the instruction itself.
            flow = trap(k32(vector), at);
        }
        Op::Shift(kind, left) => {
            let count = match i.src {
                Ea::D(n) => {
                    let v = l.reg(d(n));
                    let v = l.b.and(v, k32(63));
                    l.b.zext(v, Ty::I64)
                }
                Ea::Imm(n) => k64(n as u64),
                _ => unreachable!(),
            };
            let to = l.place(i.dst, i.size);
            let v = l.read(to, i.size);
            let r = l.shift(kind, left, v, count);
            l.write(to, r);
        }
        Op::Scc(c) => {
            let to = l.place(i.dst, Size::Byte);
            let holds = l.condition(c);
            let v = l.b.select(holds, k(0xff, Ty::I8), k(0, Ty::I8));
            l.write(to, v);
        }
        Op::Dbcc(c) => {
            let (Ea::AbsL(target), Ea::D(n)) = (i.src, i.dst) else { unreachable!() };
            let holds = l.condition(c);
            let counting = l.b.not(holds);
            let count = l.operand(i.dst, Size::Word);
            let less = l.b.sub(count, k(1, Ty::I16));
            let new = l.b.select(counting, less, count);
            l.write(Place::Reg(d(n)), new);
            let more = l.b.cmp(CmpOp::Ne, new, k(0xffff, Ty::I16));
            let again = l.b.and(counting, more);
            pre = Some(l.b.take());
            cond = Some(again);
            flow = Flow::Jump(code_at(target));
        }
        Op::Bcc(c) => {
            let Ea::AbsL(target) = i.src else { unreachable!() };
            if c != 0 {
                let holds = l.condition(c);
                pre = Some(l.b.take());
                cond = Some(holds);
            }
            flow = Flow::Jump(code_at(target));
        }
        Op::Bsr => {
            let Ea::AbsL(target) = i.src else { unreachable!() };
            l.push32(k32(next.addr as u32));
            flow = Flow::Call { target: code_at(target), ret: next };
        }
        Op::Jmp | Op::Jsr => {
            // Where the address is known, the transfer is a plain one.
            let fixed = match i.src {
                Ea::AbsW(v) | Ea::AbsL(v) | Ea::PcDisp(v) => Some(code_at(v)),
                _ => None,
            };
            let target = match fixed {
                Some(_) => None,
                None => {
                    let v = l.address(i.src);
                    Some(l.b.and(v, k32(0xff_ffff)))
                }
            };
            if i.op == Op::Jsr {
                l.push32(k32(next.addr as u32));
            }
            flow = match (i.op, fixed, target) {
                (Op::Jsr, Some(t), _) => Flow::Call { target: t, ret: next },
                (_, Some(t), _) => Flow::Jump(t),
                (Op::Jsr, None, Some(t)) => Flow::IndirectCall { target: t, mode: now, ret: next },
                (_, _, t) => Flow::Indirect { target: t.expect("computed"), mode: now, known: vec![] },
            };
        }
        Op::Rts | Op::Rtr => {
            if i.op == Op::Rtr {
                let ccr = l.pop(Ty::I16);
                l.set_ccr(ccr);
            }
            let v = l.pop(Ty::I32);
            let v = l.b.and(v, k32(0xff_ffff));
            flow = Flow::Indirect { target: v, mode: now, known: vec![] };
        }
        Op::Rte => {
            let sr = l.pop(Ty::I16);
            let v = l.pop(Ty::I32);
            let v = l.b.and(v, k32(0xff_ffff));
            // The stack is that of the old mode until everything is off it.
            l.set_sr(sr);
            flow = Flow::Indirect { target: v, mode: now, known: vec![] };
        }
        Op::Link => {
            let (Ea::Imm(by), Ea::A(n)) = (i.src, i.dst) else { unreachable!() };
            let sp = l.reg(SP);
            let sp = l.b.sub(sp, k32(4));
            l.b.set(SP, sp);
            let old = l.reg(a(n));
            l.b.store(sp, old);
            l.b.set(a(n), sp);
            let room = l.add32(sp, by);
            l.b.set(SP, room);
        }
        Op::Unlk => {
            let Ea::A(n) = i.dst else { unreachable!() };
            let frame = l.reg(a(n));
            l.b.set(SP, frame);
            let v = l.pop(Ty::I32);
            l.b.set(a(n), v);
        }
        Op::MoveToUsp => {
            let v = l.operand(i.src, Size::Long);
            l.b.set(OTHER_SP, v);
        }
        Op::MoveFromUsp => {
            let v = l.reg(OTHER_SP);
            let to = l.place(i.dst, Size::Long);
            l.write(to, v);
        }
        Op::Stop => {
            let v = l.operand(i.src, Size::Word);
            l.set_sr(v);
            flow = Flow::Syscall { name: STOP, args: vec![], next };
        }
        Op::Reset | Op::Nop => {}
    }
    let (pre, body) = match pre {
        Some(pre) => (pre, l.b.take()),
        None => (vec![], l.b.take()),
    };
    Some(Lifted { at, size: i.len, pre, cond, body, flow, tmps: l.b.tmps })
}
