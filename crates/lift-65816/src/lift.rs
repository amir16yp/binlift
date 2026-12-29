//! Instruction semantics.
//!
//! The register widths are part of an instruction's address (its decoder mode),
//! so every lifted instruction knows them. Only `PLP`, `RTI` and `XCE` make the
//! mode depend on values, and end with a computed jump.

use crate::opcode::{Mode, Op, TABLE};
use crate::state::*;
use crate::{DECIMAL, STP, WAI};
use lift_core::*;

fn c8(v: u8) -> Val {
    Val::Const(v as u64, Ty::I8)
}
fn c16(v: u16) -> Val {
    Val::Const(v as u64, Ty::I16)
}
fn c32(v: u32) -> Val {
    Val::Const(v as u64, Ty::I32)
}

/// Where the bytes of a memory operand are. They need not be next to each
/// other: the direct page and the stack wrap within bank 0.
#[derive(Clone, Copy)]
struct Ea {
    lo: Val,
    hi: Val,
}

struct Lifter<'a> {
    b: Builder,
    code: &'a dyn CodeSource,
    at: CodeAddr,
    mode: u8,
}

impl Lifter<'_> {
    fn m8(&self) -> bool {
        self.mode & MODE_M != 0
    }
    fn x8(&self) -> bool {
        self.mode & MODE_X != 0
    }
    fn e(&self) -> bool {
        self.mode & MODE_E != 0
    }
    fn ty_m(&self) -> Ty {
        if self.m8() {
            Ty::I8
        } else {
            Ty::I16
        }
    }
    fn ty_x(&self) -> Ty {
        if self.x8() {
            Ty::I8
        } else {
            Ty::I16
        }
    }

    fn times(&mut self, n: u32, clocks: RegId) -> Val {
        if n == 0 {
            return c32(0);
        }
        let clocks = self.b.reg(clocks, Ty::I32);
        if n == 1 {
            return clocks;
        }
        self.b.bin(BinOp::Mul, clocks, c32(n))
    }
    /// Fetching `bytes` of code, and `idle` cycles without an access.
    fn spend(&mut self, bytes: u32, idle: u32) {
        // Programs run from the upper banks to use the faster ROM.
        let rom = self.at.addr >= 0xc0_0000 || self.at.addr & 0x80_8000 == 0x80_8000;
        let fetch = self.times(bytes, if rom { FAST } else { SLOW });
        let idle = self.times(idle, IDLE);
        let all = self.b.add(fetch, idle);
        self.b.spend(all);
    }
    /// One more cycle if `c`.
    fn spend_if(&mut self, c: Val) {
        let one = self.times(1, IDLE);
        let v = self.b.select(c, one, c32(0));
        self.b.spend(v);
    }
    /// One more cycle to read at `base` plus an index, unless the index is short
    /// and stays within the page.
    fn spend_crossing(&mut self, base: Val, index: RegId) {
        if !self.x8() {
            return self.spend(0, 1);
        }
        let (low, i) = (self.low(base), self.r16(index));
        let low = self.b.zext(low, Ty::I16);
        let sum = self.b.add(low, i);
        let crosses = self.b.cmp(CmpOp::Ult, c16(0xff), sum);
        self.spend_if(crosses);
    }

    fn r16(&mut self, r: RegId) -> Val {
        self.b.reg(r, Ty::I16)
    }
    fn flag(&mut self, r: RegId) -> Val {
        self.b.reg(r, Ty::I1)
    }
    fn set_flag(&mut self, r: RegId, v: bool) {
        self.b.set(r, Val::i1(v));
    }
    fn set_nz(&mut self, v: Val) {
        let (n, z) = (self.b.is_negative(v), self.b.is_zero(v));
        self.b.set(N, n);
        self.b.set(Z, z);
    }

    fn low(&mut self, v: Val) -> Val {
        self.b.trunc(v, Ty::I8)
    }
    fn high(&mut self, v: Val) -> Val {
        let h = self.b.bin(BinOp::LShr, v, c16(8));
        self.b.trunc(h, Ty::I8)
    }
    fn word(&mut self, lo: Val, hi: Val) -> Val {
        let (lo, hi) = (self.b.zext(lo, Ty::I16), self.b.zext(hi, Ty::I16));
        let hi = self.b.bin(BinOp::Shl, hi, c16(8));
        self.b.or(hi, lo)
    }
    /// A 24-bit address from a bank byte and an address within it.
    fn long(&mut self, bank: Val, addr: Val) -> Val {
        let bank = self.b.zext(bank, Ty::I32);
        let bank = self.b.bin(BinOp::Shl, bank, c32(16));
        let addr = self.b.zext(addr, Ty::I32);
        self.b.or(bank, addr)
    }

    /// The accumulator at its current width.
    fn acc(&mut self) -> Val {
        let a = self.r16(A);
        let ty = self.ty_m();
        self.b.trunc(a, ty)
    }
    fn set_acc(&mut self, v: Val) {
        if v.ty() == Ty::I8 {
            let a = self.r16(A);
            let keep = self.b.and(a, c16(0xff00));
            let v = self.b.zext(v, Ty::I16);
            let v = self.b.or(keep, v);
            self.b.set(A, v);
        } else {
            self.b.set(A, v);
        }
    }
    fn index(&mut self, r: RegId) -> Val {
        let v = self.r16(r);
        let ty = self.ty_x();
        self.b.trunc(v, ty)
    }
    fn set_index(&mut self, r: RegId, v: Val) {
        let v = self.b.zext(v, Ty::I16);
        self.b.set(r, v);
    }

    // Addresses.

    /// An address in bank 0 and the one after it.
    fn bank0(&mut self, a: Val) -> Ea {
        let next = self.b.add(a, c16(1));
        Ea { lo: self.b.zext(a, Ty::I32), hi: self.b.zext(next, Ty::I32) }
    }
    /// A 24-bit address plus an index.
    fn linear(&mut self, base: Val, index: Option<RegId>) -> Ea {
        let mut lo = base;
        if let Some(r) = index {
            let i = self.r16(r);
            let i = self.b.zext(i, Ty::I32);
            let sum = self.b.add(lo, i);
            lo = self.b.and(sum, c32(0xff_ffff));
        }
        let next = self.b.add(lo, c32(1));
        let hi = self.b.and(next, c32(0xff_ffff));
        Ea { lo, hi }
    }
    /// An address in the data bank.
    fn data(&mut self, a: Val, index: Option<RegId>) -> Ea {
        let db = self.b.reg(DB, Ty::I8);
        let base = self.long(db, a);
        self.linear(base, index)
    }
    /// The direct page address at `offset`, plus an index.
    fn direct(&mut self, offset: u8, index: Option<RegId>) -> Val {
        let d = self.r16(DP);
        let low = self.low(d);
        let unaligned = self.b.cmp(CmpOp::Ne, low, c8(0));
        self.spend_if(unaligned);
        let mut off = c16(offset as u16);
        if let Some(r) = index {
            let i = self.r16(r);
            off = self.b.add(off, i);
            if self.e() {
                off = self.b.and(off, c16(0xff));
            }
        }
        self.b.add(d, off)
    }
    fn load16(&mut self, ea: Ea) -> Val {
        let lo = self.b.load(ea.lo, Ty::I8);
        let hi = self.b.load(ea.hi, Ty::I8);
        self.word(lo, hi)
    }
    fn load24(&mut self, a: Val) -> Val {
        let ea = self.bank0(a);
        let lo = self.load16(ea);
        let third = self.b.add(a, c16(2));
        let third = self.b.zext(third, Ty::I32);
        let bank = self.b.load(third, Ty::I8);
        self.long(bank, lo)
    }
    fn load(&mut self, ea: Ea, ty: Ty) -> Val {
        if ty == Ty::I8 {
            self.b.load(ea.lo, Ty::I8)
        } else {
            self.load16(ea)
        }
    }
    fn store(&mut self, ea: Ea, v: Val) {
        if v.ty() == Ty::I8 {
            self.b.store(ea.lo, v);
        } else {
            let (lo, hi) = (self.low(v), self.high(v));
            self.b.store(ea.lo, lo);
            self.b.store(ea.hi, hi);
        }
    }

    /// The memory operand with the value `raw` after the opcode. `reads` is set
    /// if the instruction can skip the cycle for crossing a page.
    fn operand(&mut self, mode: Mode, raw: u32, reads: bool) -> Ea {
        let byte = raw as u8;
        let abs = c16(raw as u16);
        match mode {
            Mode::Dp => {
                let a = self.direct(byte, None);
                self.bank0(a)
            }
            Mode::Dpx | Mode::Dpy => {
                let a = self.direct(byte, Some(if mode == Mode::Dpx { X } else { Y }));
                self.bank0(a)
            }
            Mode::Ind | Mode::Izy | Mode::Izx => {
                let a = self.direct(byte, (mode == Mode::Izx).then_some(X));
                let ea = self.bank0(a);
                let p = self.load16(ea);
                if reads && mode == Mode::Izy {
                    self.spend_crossing(p, Y);
                }
                self.data(p, (mode == Mode::Izy).then_some(Y))
            }
            Mode::Indl | Mode::Indly => {
                let a = self.direct(byte, None);
                let p = self.load24(a);
                self.linear(p, (mode == Mode::Indly).then_some(Y))
            }
            Mode::Abs => self.data(abs, None),
            Mode::Abx | Mode::Aby => {
                let index = if mode == Mode::Abx { X } else { Y };
                if reads {
                    self.spend_crossing(abs, index);
                }
                self.data(abs, Some(index))
            }
            Mode::Long => self.linear(c32(raw), None),
            Mode::Longx => self.linear(c32(raw), Some(X)),
            Mode::Sr | Mode::Sry => {
                let s = self.r16(S);
                let a = self.b.add(s, c16(byte as u16));
                let ea = self.bank0(a);
                if mode == Mode::Sr {
                    return ea;
                }
                let p = self.load16(ea);
                self.data(p, Some(Y))
            }
            _ => unreachable!("{mode:?} has no address"),
        }
    }

    // The stack.

    fn step_stack(&mut self, by: u16) -> Val {
        let s = self.r16(S);
        let mut s = self.b.add(s, c16(by));
        if self.e() {
            let low = self.b.and(s, c16(0xff));
            s = self.b.or(low, c16(0x100));
        }
        self.b.set(S, s);
        s
    }
    fn push8(&mut self, v: Val) {
        let s = self.r16(S);
        let a = self.b.zext(s, Ty::I32);
        self.b.store(a, v);
        self.step_stack(0xffff);
    }
    fn push(&mut self, v: Val) {
        if v.ty() == Ty::I16 {
            let (lo, hi) = (self.low(v), self.high(v));
            self.push8(hi);
            self.push8(lo);
        } else {
            self.push8(v);
        }
    }
    fn pull8(&mut self) -> Val {
        let s = self.step_stack(1);
        let a = self.b.zext(s, Ty::I32);
        self.b.load(a, Ty::I8)
    }
    fn pull(&mut self, ty: Ty) -> Val {
        let lo = self.pull8();
        if ty == Ty::I8 {
            return lo;
        }
        let hi = self.pull8();
        self.word(lo, hi)
    }

    // The status byte.

    fn pack_p(&mut self, brk: bool) -> Val {
        let widths = if self.e() {
            0x20 | (brk as u8) << 4
        } else {
            (self.m8() as u8) << 5 | (self.x8() as u8) << 4
        };
        let mut p = c8(widths);
        for (r, bit) in [(N, 7), (V, 6), (D, 3), (Z, 1), (C, 0)] {
            let f = self.flag(r);
            let f = self.b.zext(f, Ty::I8);
            let f = self.b.bin(BinOp::Shl, f, c8(bit));
            p = self.b.or(p, f);
        }
        let i = self.b.reg(I, Ty::I8);
        let i = self.b.bin(BinOp::Shl, i, c8(2));
        self.b.or(p, i)
    }

    /// Restore the status byte. Returns the new mode.
    fn unpack_p(&mut self, p: Val) -> Val {
        for (r, bit) in [(N, 7), (V, 6), (D, 3), (Z, 1), (C, 0)] {
            let f = self.b.bit(p, bit);
            self.b.set(r, f);
        }
        let i = self.b.bit(p, 2);
        let i = self.b.zext(i, Ty::I8);
        self.b.set(I, i);
        if self.e() {
            return c8(MODE_RESET);
        }
        let widths = self.b.bin(BinOp::LShr, p, c8(4));
        let mode = self.b.and(widths, c8(MODE_M | MODE_X));
        self.b.set(MODE, mode);
        let short = self.b.bit(p, 4);
        self.shorten_indexes(short);
        mode
    }

    /// The index registers lose their high bytes when they become 8 bits wide.
    fn shorten_indexes(&mut self, short: Val) {
        for r in [X, Y] {
            let v = self.r16(r);
            let low = self.b.and(v, c16(0xff));
            let v = self.b.select(short, low, v);
            self.b.set(r, v);
        }
    }

    // Operations.

    fn add(&mut self, m: Val, subtract: bool) {
        let ty = m.ty();
        let (a, c) = (self.acc(), self.flag(C));
        let n = if subtract { self.b.not(m) } else { m };
        let (binary, f) = self.b.add_with_carry(a, n, c);

        let (wa, wm, wc) = (self.b.zext(a, Ty::I32), self.b.zext(m, Ty::I32), self.b.zext(c, Ty::I32));
        let how = (subtract as u32) << 1 | ((ty == Ty::I16) as u32) << 2;
        let how = self.b.or(wc, c32(how));
        let packed = self.b.pure(DECIMAL, vec![wa, wm, how], Ty::I32);
        let decimal = self.b.trunc(packed, ty);
        let carry = self.b.bit(packed, 16);
        let overflow = self.b.bit(packed, 17);

        let d = self.flag(D);
        let r = self.b.select(d, decimal, binary);
        let carry = self.b.select(d, carry, f.carry);
        let overflow = self.b.select(d, overflow, f.overflow);
        self.b.set(C, carry);
        self.b.set(V, overflow);
        self.set_nz(r);
        self.set_acc(r);
    }

    fn compare(&mut self, r: Val, m: Val) {
        let (_, f) = self.b.sub_with_flags(r, m);
        self.b.set(N, f.negative);
        self.b.set(Z, f.zero);
        self.b.set(C, f.carry);
    }

    fn logic(&mut self, op: BinOp, m: Val) {
        let a = self.acc();
        let r = self.b.bin(op, a, m);
        self.set_acc(r);
        self.set_nz(r);
    }

    fn shift(&mut self, left: bool, rotate: bool, v: Val) -> Val {
        let ty = v.ty();
        let top = ty.bits() - 1;
        let old = if rotate { self.flag(C) } else { Val::i1(false) };
        let one = Val::Const(1, ty);
        let (out, moved) = if left {
            (self.b.bit(v, top), self.b.bin(BinOp::Shl, v, one))
        } else {
            (self.b.bit(v, 0), self.b.bin(BinOp::LShr, v, one))
        };
        let old = self.b.zext(old, ty);
        let old = self.b.bin(BinOp::Shl, old, Val::Const(if left { 0 } else { top as u64 }, ty));
        let r = self.b.or(moved, old);
        self.b.set(C, out);
        self.set_nz(r);
        r
    }

    fn modify(&mut self, op: Op, v: Val) -> Val {
        use Op::*;
        match op {
            Asl => self.shift(true, false, v),
            Lsr => self.shift(false, false, v),
            Rol => self.shift(true, true, v),
            Ror => self.shift(false, true, v),
            Inc | Dec => {
                let by = if op == Inc { 1 } else { v.ty().mask() };
                let r = self.b.add(v, Val::Const(by, v.ty()));
                self.set_nz(r);
                r
            }
            Tsb | Trb => {
                let a = self.acc();
                let both = self.b.and(a, v);
                let z = self.b.is_zero(both);
                self.b.set(Z, z);
                if op == Tsb {
                    self.b.or(v, a)
                } else {
                    let keep = self.b.not(a);
                    self.b.and(v, keep)
                }
            }
            _ => unreachable!("{op:?} does not modify memory"),
        }
    }

    fn read(&mut self, op: Op, m: Val, immediate: bool) {
        use Op::*;
        match op {
            Lda => {
                self.set_acc(m);
                self.set_nz(m);
            }
            Ldx | Ldy => {
                self.set_index(if op == Ldx { X } else { Y }, m);
                self.set_nz(m);
            }
            Ora => self.logic(BinOp::Or, m),
            And => self.logic(BinOp::And, m),
            Eor => self.logic(BinOp::Xor, m),
            Adc => self.add(m, false),
            Sbc => self.add(m, true),
            Cmp => {
                let a = self.acc();
                self.compare(a, m);
            }
            Cpx | Cpy => {
                let r = self.index(if op == Cpx { X } else { Y });
                self.compare(r, m);
            }
            Bit => {
                let a = self.acc();
                let both = self.b.and(a, m);
                let z = self.b.is_zero(both);
                self.b.set(Z, z);
                if !immediate {
                    let top = m.ty().bits() - 1;
                    let (n, v) = (self.b.bit(m, top), self.b.bit(m, top - 1));
                    self.b.set(N, n);
                    self.b.set(V, v);
                }
            }
            _ => unreachable!("{op:?} does not read"),
        }
    }

    /// Copy the low `ty` bits of `from` to the register `to`.
    fn transfer(&mut self, from: RegId, to: RegId, ty: Ty) {
        let v = self.r16(from);
        let v = self.b.trunc(v, ty);
        self.set_nz(v);
        if to == A {
            self.set_acc(v);
        } else {
            self.set_index(to, v);
        }
    }

    fn set_stack(&mut self, v: Val) {
        let v = if self.e() {
            let low = self.b.and(v, c16(0xff));
            self.b.or(low, c16(0x100))
        } else {
            v
        };
        self.b.set(S, v);
    }

    /// Jump within the program bank of the instruction, in its mode.
    fn here(&self, addr: u16) -> CodeAddr {
        CodeAddr::new(self.at.addr & 0xff_0000 | addr as u64, self.mode)
    }
    /// A computed target that keeps the mode.
    fn goto(&self, target: Val) -> Flow {
        Flow::Indirect { target, mode: c8(self.mode), known: vec![] }
    }
    fn goto_here(&mut self, addr: Val) -> Flow {
        let bank = c8((self.at.addr >> 16) as u8);
        let target = self.long(bank, addr);
        self.goto(target)
    }

    /// Continue at `next`, in a mode that only the machine knows. `modes` are
    /// those that it is likely to be.
    fn goto_mode(&self, next: CodeAddr, mode: Val, modes: &[u8]) -> Flow {
        if let Some(m) = mode.as_const() {
            let m = m as u8;
            return if m == self.mode { Flow::Next } else { Flow::Jump(CodeAddr::new(next.addr, m)) };
        }
        let known = modes.iter().map(|&m| CodeAddr::new(next.addr, m)).collect();
        Flow::Indirect { target: c32(next.addr as u32), mode, known }
    }
}

/// The cycles in which an instruction neither fetches its own bytes nor reaches
/// memory, apart from those that depend on values.
fn idle(op: Op, mode: Mode) -> u32 {
    use Op::*;
    match (op, mode) {
        (Brk | Cop | Pea | Pei | Wdm, _) => return 0,
        (Jsr | Jsl | Jmp | Jml, _) => return matches!(op, Jsr | Jsl) as u32 | (mode == Mode::AbsIndx) as u32,
        (Rts, _) => return 3,
        (Rtl | Rti, _) => return 2,
        (Bra | Brl | Per | Rep | Sep, _) => return 1,
        (Pha | Phx | Phy | Php | Phb | Phk | Phd, _) => return 1,
        (Pla | Plx | Ply | Plp | Plb | Pld, _) => return 2,
        (Xba | Wai | Stp | Mvn | Mvp, _) => return 2,
        _ => {}
    }
    let writes = matches!(op, Sta | Stz | Stx | Sty);
    let modifies = matches!(op, Asl | Lsr | Rol | Ror | Inc | Dec | Tsb | Trb) && mode != Mode::Acc;
    let address = match mode {
        Mode::Imp | Mode::Acc | Mode::Dpx | Mode::Dpy | Mode::Sr | Mode::Izx => 1,
        Mode::Sry => 2,
        Mode::Abx | Mode::Aby | Mode::Izy => (writes || modifies) as u32,
        _ => 0,
    };
    address + modifies as u32
}

pub fn lift(code: &dyn CodeSource, at: CodeAddr) -> Option<Lifted> {
    let opcode = code.fetch8(at.addr)?;
    let (op, mode) = TABLE[opcode as usize];
    let m = at.mode;
    let len = mode.operand_bytes(m & MODE_M != 0, m & MODE_X != 0);
    let mut raw = 0u32;
    for n in 0..len {
        raw |= (code.fetch8(at.addr + 1 + n as u64)? as u32) << (8 * n);
    }
    let size = 1 + len;
    let mut l = Lifter { b: Builder::new(), code, at, mode: m };
    let next = l.here((at.addr as u16).wrapping_add(size as u16));
    let after = next.addr as u16;
    let abs = raw as u16;

    l.spend(size, idle(op, mode));

    let condition = match op {
        Op::Bpl => Some((N, false)),
        Op::Bmi => Some((N, true)),
        Op::Bvc => Some((V, false)),
        Op::Bvs => Some((V, true)),
        Op::Bcc => Some((C, false)),
        Op::Bcs => Some((C, true)),
        Op::Bne => Some((Z, false)),
        Op::Beq => Some((Z, true)),
        _ => None,
    };
    if let Some((flag, want)) = condition {
        let f = l.flag(flag);
        let cond = if want { f } else { l.b.not(f) };
        let pre = l.b.take();
        let to = l.here(after.wrapping_add(raw as u8 as i8 as u16));
        // In emulation mode, leaving the page takes a cycle more.
        l.spend(0, 1 + (l.e() && (to.addr as u16 ^ after) & 0xff00 != 0) as u32);
        let flow = Flow::Jump(to);
        return Some(Lifted { at, size, pre, cond: Some(cond), body: l.b.take(), flow, tmps: l.b.tmps });
    }

    let mut flow = Flow::Next;
    use Op::*;
    match (op, mode) {
        (Bra, _) => flow = Flow::Jump(l.here(after.wrapping_add(raw as u8 as i8 as u16))),
        (Brl, _) => flow = Flow::Jump(l.here(after.wrapping_add(abs))),
        (Jmp, Mode::Abs) => flow = Flow::Jump(l.here(abs)),
        (Jml, Mode::Long) => flow = Flow::Jump(CodeAddr::new(raw as u64, m)),
        (Jmp, Mode::AbsInd) => {
            let ea = l.bank0(c16(abs));
            let to = l.load16(ea);
            flow = l.goto_here(to);
        }
        (Jml, Mode::AbsIndl) => {
            let to = l.load24(c16(abs));
            flow = l.goto(to);
        }
        (Jmp, Mode::AbsIndx) | (Jsr, Mode::AbsIndx) => {
            if op == Jsr {
                l.push(c16(after.wrapping_sub(1)));
            }
            // The table is in the program bank.
            let x = l.r16(X);
            let a = l.b.add(c16(abs), x);
            let bank = c8((at.addr >> 16) as u8);
            let lo = l.long(bank, a);
            let second = l.b.add(a, c16(1));
            let hi = l.long(bank, second);
            let to = l.load16(Ea { lo, hi });
            flow = l.goto_here(to);
            if op == Jsr {
                let Flow::Indirect { target, mode, .. } = flow else { unreachable!() };
                flow = Flow::IndirectCall { target, mode, ret: next };
            }
        }
        (Jsr, _) => {
            l.push(c16(after.wrapping_sub(1)));
            flow = Flow::Call { target: l.here(abs), ret: next };
        }
        (Jsl, _) => {
            l.push(c8((at.addr >> 16) as u8));
            l.push(c16(after.wrapping_sub(1)));
            flow = Flow::Call { target: CodeAddr::new(raw as u64, m), ret: next };
        }
        (Rts, _) => {
            let to = l.pull(Ty::I16);
            let to = l.b.add(to, c16(1));
            flow = l.goto_here(to);
        }
        (Rtl, _) => {
            let to = l.pull(Ty::I16);
            let to = l.b.add(to, c16(1));
            let bank = l.pull8();
            let to = l.long(bank, to);
            flow = l.goto(to);
        }
        (Rti, _) => {
            let p = l.pull8();
            let mode = l.unpack_p(p);
            let to = l.pull(Ty::I16);
            let bank = if l.e() { c8(0) } else { l.pull8() };
            let target = l.long(bank, to);
            flow = Flow::Indirect { target, mode, known: vec![] };
        }
        (Brk | Cop, _) => {
            if !l.e() {
                l.push(c8((at.addr >> 16) as u8));
            }
            l.push(c16(after));
            let p = l.pack_p(op == Brk);
            l.push(p);
            l.b.set(I, c8(1));
            l.set_flag(D, false);
            let vector: u16 = match (op == Brk, l.e()) {
                (true, false) => 0xffe6,
                (false, false) => 0xffe4,
                (true, true) => 0xfffe,
                (false, true) => 0xfff4,
            };
            let ea = l.bank0(c16(vector));
            let to = l.load16(ea);
            let target = l.b.zext(to, Ty::I32);
            flow = l.goto(target);
        }
        (Wai | Stp, _) => {
            let name = if op == Wai { WAI } else { STP };
            flow = Flow::Syscall { name, args: vec![], next };
        }
        (Mvn | Mvp, _) => {
            let (to, from) = (raw as u8, (raw >> 8) as u8);
            let (x, y, a) = (l.r16(X), l.r16(Y), l.r16(A));
            let source = l.long(c8(from), x);
            let v = l.b.load(source, Ty::I8);
            let dest = l.long(c8(to), y);
            l.b.store(dest, v);
            let by = c16(if op == Mvn { 1 } else { 0xffff });
            for (r, old) in [(X, x), (Y, y)] {
                let mut v = l.b.add(old, by);
                if l.x8() {
                    v = l.b.and(v, c16(0xff));
                }
                l.b.set(r, v);
            }
            l.b.set(DB, c8(to));
            let left = l.b.sub(a, c16(1));
            l.b.set(A, left);
            let more = l.b.cmp(CmpOp::Ne, left, c16(0xffff));
            // One byte at a time, so that interrupts can come in between.
            // The move itself always happens; only the jump back is conditional.
            let pre = l.b.take();
            return Some(Lifted { at, size, pre, cond: Some(more), body: vec![], flow: Flow::Jump(at), tmps: l.b.tmps });
        }
        (Rep | Sep, _) => {
            let set = op == Sep;
            for (r, bit) in [(N, 0x80), (V, 0x40), (D, 0x08), (Z, 0x02), (C, 0x01)] {
                if raw & bit != 0 {
                    l.set_flag(r, set);
                }
            }
            if raw & 0x04 != 0 {
                l.b.set(I, c8(set as u8));
            }
            let widths = if l.e() { 0 } else { (raw >> 4 & 3) as u8 };
            let new = if set { m | widths } else { m & !widths };
            if new != m {
                l.b.set(MODE, c8(new));
                if new & !m & MODE_X != 0 {
                    l.shorten_indexes(Val::i1(true));
                }
                flow = Flow::Jump(CodeAddr::new(next.addr, new));
            }
        }
        (Xce, _) => {
            let c = l.flag(C);
            l.set_flag(C, l.e());
            let native = if l.e() { MODE_M | MODE_X } else { m };
            let new = l.b.select(c, c8(MODE_RESET), c8(native));
            l.b.set(MODE, new);
            l.shorten_indexes(c);
            let s = l.r16(S);
            let low = l.b.and(s, c16(0xff));
            let page1 = l.b.or(low, c16(0x100));
            let s = l.b.select(c, page1, s);
            l.b.set(S, s);
            flow = l.goto_mode(next, new, &[MODE_RESET, native]);
        }
        (Plp, _) => {
            let p = l.pull8();
            let new = l.unpack_p(p);
            // Before a return, any widths can be restored cheaply.
            let returns = matches!(l.code.fetch8(next.addr), Some(0x60 | 0x6b | 0xab));
            let all = [0, 1, 2, 3];
            let same = [m];
            flow = l.goto_mode(next, new, if returns { &all } else { &same });
        }
        (Per, _) => l.push(c16(after.wrapping_add(abs))),
        (Pea, _) => l.push(c16(abs)),
        (Pei, _) => {
            let a = l.direct(raw as u8, None);
            let ea = l.bank0(a);
            let v = l.load16(ea);
            l.push(v);
        }
        (Pha, _) => {
            let v = l.acc();
            l.push(v);
        }
        (Phx | Phy, _) => {
            let v = l.index(if op == Phx { X } else { Y });
            l.push(v);
        }
        (Php, _) => {
            let p = l.pack_p(true);
            l.push(p);
        }
        (Phb, _) => {
            let v = l.b.reg(DB, Ty::I8);
            l.push(v);
        }
        (Phk, _) => l.push(c8((at.addr >> 16) as u8)),
        (Phd, _) => {
            let v = l.r16(DP);
            l.push(v);
        }
        (Pla, _) => {
            let v = l.pull(l.ty_m());
            l.set_acc(v);
            l.set_nz(v);
        }
        (Plx | Ply, _) => {
            let v = l.pull(l.ty_x());
            l.set_index(if op == Plx { X } else { Y }, v);
            l.set_nz(v);
        }
        (Plb, _) => {
            let v = l.pull8();
            l.b.set(DB, v);
            l.set_nz(v);
        }
        (Pld, _) => {
            let v = l.pull(Ty::I16);
            l.b.set(DP, v);
            l.set_nz(v);
        }
        (Clc, _) => l.set_flag(C, false),
        (Sec, _) => l.set_flag(C, true),
        (Cld, _) => l.set_flag(D, false),
        (Sed, _) => l.set_flag(D, true),
        (Clv, _) => l.set_flag(V, false),
        (Cli, _) => l.b.set(I, c8(0)),
        (Sei, _) => l.b.set(I, c8(1)),
        (Nop | Wdm, _) => {}
        (Tax, _) => l.transfer(A, X, l.ty_x()),
        (Tay, _) => l.transfer(A, Y, l.ty_x()),
        (Txa, _) => l.transfer(X, A, l.ty_m()),
        (Tya, _) => l.transfer(Y, A, l.ty_m()),
        (Txy, _) => l.transfer(X, Y, l.ty_x()),
        (Tyx, _) => l.transfer(Y, X, l.ty_x()),
        (Tsx, _) => l.transfer(S, X, l.ty_x()),
        (Txs, _) => {
            let v = l.r16(X);
            l.set_stack(v);
        }
        (Tcs, _) => {
            let v = l.r16(A);
            l.set_stack(v);
        }
        (Tsc | Tdc, _) => {
            let v = l.r16(if op == Tsc { S } else { DP });
            l.b.set(A, v);
            l.set_nz(v);
        }
        (Tcd, _) => {
            let v = l.r16(A);
            l.b.set(DP, v);
            l.set_nz(v);
        }
        (Xba, _) => {
            let a = l.r16(A);
            let (lo, hi) = (l.low(a), l.high(a));
            let swapped = l.word(hi, lo);
            l.b.set(A, swapped);
            l.set_nz(hi);
        }
        (Inx | Iny | Dex | Dey, _) => {
            let r = if matches!(op, Inx | Dex) { X } else { Y };
            let v = l.index(r);
            let by = if matches!(op, Inx | Iny) { 1 } else { v.ty().mask() };
            let v = l.b.add(v, Val::Const(by, v.ty()));
            l.set_index(r, v);
            l.set_nz(v);
        }
        (_, Mode::Acc) => {
            let a = l.acc();
            let r = l.modify(op, a);
            l.set_acc(r);
        }
        (_, Mode::ImmM | Mode::ImmX) => {
            let ty = if mode == Mode::ImmM { l.ty_m() } else { l.ty_x() };
            l.read(op, Val::Const(raw as u64, ty), true);
        }
        _ => {
            let writes = matches!(op, Sta | Stx | Sty | Stz | Asl | Lsr | Rol | Ror | Inc | Dec | Tsb | Trb);
            let ea = l.operand(mode, raw, !writes);
            let ty = if matches!(op, Ldx | Ldy | Cpx | Cpy | Stx | Sty) { l.ty_x() } else { l.ty_m() };
            match op {
                Sta | Stx | Sty | Stz => {
                    let v = match op {
                        Sta => l.acc(),
                        Stx => l.index(X),
                        Sty => l.index(Y),
                        _ => Val::Const(0, ty),
                    };
                    l.store(ea, v);
                }
                Asl | Lsr | Rol | Ror | Inc | Dec | Tsb | Trb => {
                    let v = l.load(ea, ty);
                    let r = l.modify(op, v);
                    l.store(ea, r);
                }
                _ => {
                    let v = l.load(ea, ty);
                    l.read(op, v, false);
                }
            }
        }
    }
    Some(Lifted { at, size, pre: vec![], cond: None, body: l.b.take(), flow, tmps: l.b.tmps })
}
