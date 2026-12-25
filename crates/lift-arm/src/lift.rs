//! Semantics: decoded instruction -> IR.

use crate::insn::*;
use lift_core::*;

pub const N: RegId = RegId(16);
pub const Z: RegId = RegId(17);
pub const C: RegId = RegId(18);
pub const V: RegId = RegId(19);
pub const T: RegId = RegId(20);

pub const SWI: &str = "arm_swi";
pub const UNDEFINED: &str = "arm_undefined";
/// `() -> i32`: CPSR = SPSR; returns the new T bit.
pub const RESTORE_CPSR: &str = "arm_restore_cpsr";
/// `(spsr) -> i32`
pub const MRS: &str = "arm_mrs";
/// `(spsr, bit mask, value)`
pub const MSR: &str = "arm_msr";
/// `(n) -> i32`: read a user-bank register from any mode.
pub const READ_USER: &str = "arm_read_user";
/// `(n, value)`
pub const WRITE_USER: &str = "arm_write_user";

/// Lifting context handed to instruction semantics.
pub struct Ctx {
    pub b: Builder,
    pub insn: Insn,
}

pub fn lift(insn: Insn) -> Lifted {
    let at = CodeAddr::new(insn.addr as u64, insn.thumb as u8);
    let mut c = Ctx { b: Builder::new(), insn };
    if insn.cond == Cond::Nv {
        return Lifted { at, size: insn.size as u32, pre: vec![], cond: None, body: vec![], flow: Flow::Next, tmps: 0 };
    }
    let cond = c.condition();
    let pre = c.b.take();
    let flow = c.op();
    Lifted { at, size: insn.size as u32, pre, cond, body: c.b.take(), flow, tmps: c.b.tmps }
}

impl Ctx {
    fn condition(&mut self) -> Option<Val> {
        let cond = self.insn.cond;
        if cond == Cond::Al {
            return None;
        }
        let b = &mut self.b;
        // Even encodings test a condition, the next odd one its inverse.
        let base = match cond {
            Cond::Eq | Cond::Ne => b.reg(Z, Ty::I1),
            Cond::Cs | Cond::Cc => b.reg(C, Ty::I1),
            Cond::Mi | Cond::Pl => b.reg(N, Ty::I1),
            Cond::Vs | Cond::Vc => b.reg(V, Ty::I1),
            Cond::Hi | Cond::Ls => {
                let (c, z) = (b.reg(C, Ty::I1), b.reg(Z, Ty::I1));
                let nz = b.not(z);
                b.and(c, nz)
            }
            _ => {
                let (n, v) = (b.reg(N, Ty::I1), b.reg(V, Ty::I1));
                let ge = b.cmp(CmpOp::Eq, n, v);
                if matches!(cond, Cond::Ge | Cond::Lt) {
                    ge
                } else {
                    let z = b.reg(Z, Ty::I1);
                    let nz = b.not(z);
                    b.and(ge, nz)
                }
            }
        };
        Some(if cond as u8 & 1 == 1 { b.not(base) } else { base })
    }

    fn mode(&self) -> Val {
        Val::i1(self.insn.thumb)
    }

    fn next(&self) -> CodeAddr {
        CodeAddr::new(self.insn.addr.wrapping_add(self.insn.size as u32) as u64, self.insn.thumb as u8)
    }

    /// Return address in the form stored in LR.
    fn return_value(&self) -> Val {
        Val::i32(self.next().addr as u32 | self.insn.thumb as u32)
    }

    fn pc(&self) -> u32 {
        self.insn.addr.wrapping_add(if self.insn.thumb { 4 } else { 8 })
    }

    /// Read a register as an operand (PC includes the prefetch offset).
    pub fn read(&mut self, n: u8) -> Val {
        self.r(n)
    }

    /// Write a register other than PC.
    pub fn write(&mut self, n: u8, v: Val) {
        self.w(n, v)
    }

    fn r(&mut self, n: u8) -> Val {
        self.r_ahead(n, 0)
    }

    /// Read a register; if it is PC add `ahead` to the usual prefetch offset.
    fn r_ahead(&mut self, n: u8, ahead: u32) -> Val {
        if n == PC {
            Val::i32(self.pc().wrapping_add(ahead))
        } else {
            self.b.reg(RegId(n as u16), Ty::I32)
        }
    }

    fn w(&mut self, n: u8, v: Val) {
        self.b.set(RegId(n as u16), v);
    }

    /// Jump that stays in the current state (ARMv4 has no interworking except BX).
    fn jump_same_state(&mut self, v: Val) -> Flow {
        let mask = if self.insn.thumb { !1 } else { !3 };
        let target = self.b.and(v, Val::i32(mask));
        self.indirect(target, self.mode())
    }

    /// Jump into the state selected by `t`.
    fn jump_to_state(&mut self, v: Val, t: Val) -> Flow {
        let mask = self.b.select(t, Val::i32(!1), Val::i32(!3));
        let target = self.b.and(v, mask);
        self.indirect(target, t)
    }

    fn indirect(&mut self, target: Val, mode: Val) -> Flow {
        match (target.as_const(), mode.as_const()) {
            (Some(a), Some(m)) => Flow::Jump(CodeAddr::new(a, m as u8)),
            _ => Flow::Indirect { target, mode, known: vec![] },
        }
    }

    fn set_nz(&mut self, v: Val) {
        let n = self.b.is_negative(v);
        let z = self.b.is_zero(v);
        self.b.set(N, n);
        self.b.set(Z, z);
    }

    /// Value and carry-out of the barrel shifter (`None`: C is unaffected).
    fn operand2(&mut self, op2: Operand2) -> (Val, Option<Val>) {
        match op2 {
            Operand2::Imm { value, carry } => (Val::i32(value), carry.map(Val::i1)),
            Operand2::ShiftImm { rm, shift, amount } => {
                let v = self.r(rm);
                self.shift_imm(v, shift, amount as u64)
            }
            Operand2::ShiftReg { rm, shift, rs } => {
                let v = self.r_ahead(rm, 4);
                let amount = self.r_ahead(rs, 4);
                let (v, carry) = self.shift_reg(v, shift, amount);
                (v, Some(carry))
            }
        }
    }

    fn shift_imm(&mut self, v: Val, shift: Shift, amount: u64) -> (Val, Option<Val>) {
        let b = &mut self.b;
        let k = |n: u64| Val::Const(n, Ty::I32);
        match (shift, amount) {
            (Shift::Lsl, 0) => (v, None),
            (Shift::Lsl, n) => {
                let carry = b.bit(v, 32 - n as u32);
                (b.bin(BinOp::Shl, v, k(n)), Some(carry))
            }
            (Shift::Lsr, 0) => (k(0), Some(b.bit(v, 31))),
            (Shift::Asr, 0) => {
                let carry = b.bit(v, 31);
                (b.bin(BinOp::AShr, v, k(31)), Some(carry))
            }
            (Shift::Ror, 0) => {
                // RRX: rotate right by one through carry.
                let carry = b.bit(v, 0);
                let old = b.reg(C, Ty::I1);
                let old = b.zext(old, Ty::I32);
                let top = b.bin(BinOp::Shl, old, k(31));
                let low = b.bin(BinOp::LShr, v, k(1));
                (b.or(low, top), Some(carry))
            }
            (_, n) => {
                let carry = b.bit(v, n as u32 - 1);
                let r = match shift {
                    Shift::Lsr => b.bin(BinOp::LShr, v, k(n)),
                    Shift::Asr => b.bin(BinOp::AShr, v, k(n)),
                    _ => b.rotate_right32(v, k(n)),
                };
                (r, Some(carry))
            }
        }
    }

    /// Shift by the low byte of a register. Working in 64 bits with the amount
    /// clamped to 33 gives the architected results for every amount above 31.
    fn shift_reg(&mut self, v: Val, shift: Shift, rs: Val) -> (Val, Val) {
        let k64 = |n| Val::Const(n, Ty::I64);
        let amount = self.b.and(rs, Val::i32(0xff));
        let is_zero = self.b.cmp(CmpOp::Eq, amount, Val::i32(0));
        let old = self.b.reg(C, Ty::I1);
        let (r, carry) = if shift == Shift::Ror {
            let n = self.b.and(amount, Val::i32(31));
            let r = self.b.rotate_right32(v, n);
            (r, self.b.bit(r, 31))
        } else {
            let b = &mut self.b;
            let small = b.cmp(CmpOp::Ult, amount, Val::i32(33));
            let n = b.select(small, amount, Val::i32(33));
            let n = b.zext(n, Ty::I64);
            let (wide, op) = match shift {
                Shift::Lsl => (b.zext(v, Ty::I64), BinOp::Shl),
                Shift::Lsr => (b.zext(v, Ty::I64), BinOp::LShr),
                _ => (b.sext(v, Ty::I64), BinOp::AShr),
            };
            let r = b.bin(op, wide, n);
            let carry = if shift == Shift::Lsl {
                b.bit(r, 32)
            } else {
                let doubled = b.bin(BinOp::Shl, wide, k64(1));
                let c = b.bin(op, doubled, n);
                b.bit(c, 0)
            };
            (b.trunc(r, Ty::I32), carry)
        };
        (r, self.b.select(is_zero, old, carry))
    }

    fn set_flags(&mut self, f: Flags) {
        for (r, v) in [(N, f.negative), (Z, f.zero), (C, f.carry), (V, f.overflow)] {
            self.b.set(r, v);
        }
    }

    fn op(&mut self) -> Flow {
        match self.insn.op {
            Op::Dp { op, s, rd, rn, op2 } => return self.data_processing(op, s, rd, rn, op2),
            Op::Mul { s, rd, rm, rs, acc } => {
                let (x, y) = (self.r(rm), self.r(rs));
                let mut v = self.b.bin(BinOp::Mul, x, y);
                if let Some(rn) = acc {
                    let n = self.r(rn);
                    v = self.b.add(v, n);
                }
                self.w(rd, v);
                if s {
                    self.set_nz(v);
                }
            }
            Op::MulLong { signed, acc, s, lo, hi, rm, rs } => {
                let cast = if signed { CastOp::SExt } else { CastOp::ZExt };
                let (x, y) = (self.r(rm), self.r(rs));
                let (x, y) = (self.b.cast(cast, x, Ty::I64), self.b.cast(cast, y, Ty::I64));
                let mut v = self.b.bin(BinOp::Mul, x, y);
                let k32 = Val::Const(32, Ty::I64);
                if acc {
                    let (l, h) = (self.r(lo), self.r(hi));
                    let (l, h) = (self.b.zext(l, Ty::I64), self.b.zext(h, Ty::I64));
                    let h = self.b.bin(BinOp::Shl, h, k32);
                    let a = self.b.or(l, h);
                    v = self.b.add(v, a);
                }
                let l = self.b.trunc(v, Ty::I32);
                let h = self.b.bin(BinOp::LShr, v, k32);
                let h = self.b.trunc(h, Ty::I32);
                self.w(lo, l);
                self.w(hi, h);
                if s {
                    self.set_nz(v);
                }
            }
            Op::Mrs { spsr, rd } => {
                let v = self.b.intrinsic_val(MRS, vec![Val::i32(spsr as u32)], Ty::I32);
                self.w(rd, v);
            }
            Op::Msr { spsr, mask, src } => {
                let (v, _) = self.operand2(src);
                let bits = (0..4).filter(|i| mask >> i & 1 != 0).fold(0u32, |m, i| m | 0xff << (8 * i));
                self.b.intrinsic(MSR, vec![Val::i32(spsr as u32), Val::i32(bits), v]);
            }
            Op::Swp { byte, rd, rm, rn } => {
                let (addr, v) = (self.r(rn), self.r(rm));
                let old = if byte {
                    let old = self.b.load(addr, Ty::I8);
                    let v = self.b.trunc(v, Ty::I8);
                    self.b.store(addr, v);
                    self.b.zext(old, Ty::I32)
                } else {
                    let old = self.load_word(addr);
                    self.b.store(addr, v);
                    old
                };
                self.w(rd, old);
            }
            Op::Mem { load, width, rd, rn, off, pre, up, wb, .. } => {
                return self.transfer(load, width, rd, rn, off, pre, up, wb)
            }
            Op::Multi { load, rn, list, pre, up, wb, s } => {
                return self.transfer_multiple(load, rn, list, pre, up, wb, s)
            }
            Op::Branch { target, link } => {
                let target = CodeAddr::new(target as u64, self.insn.thumb as u8);
                if !link {
                    return Flow::Jump(target);
                }
                let ret = self.return_value();
                self.w(LR, ret);
                return Flow::Call { target, ret: self.next() };
            }
            Op::Bx { rm } => {
                let v = self.r(rm);
                let t = self.b.trunc(v, Ty::I1);
                return self.jump_to_state(v, t);
            }
            Op::BlHigh { off } => {
                let v = Val::i32(self.pc().wrapping_add(off));
                self.w(LR, v);
            }
            Op::BlLow { off } => {
                let lr = self.r(LR);
                let t = self.b.add(lr, Val::i32(off));
                let target = self.b.and(t, Val::i32(!1));
                let ret = self.return_value();
                self.w(LR, ret);
                return Flow::IndirectCall { target, mode: Val::i1(true), ret: self.next() };
            }
            Op::Swi { imm } => return Flow::Syscall { name: SWI, args: vec![Val::i32(imm)], next: self.next() },
            Op::Custom { def, raw } => return (def.lift)(self, raw),
            Op::Undefined { raw } => {
                return Flow::Syscall { name: UNDEFINED, args: vec![Val::i32(raw)], next: self.next() }
            }
        }
        Flow::Next
    }

    fn data_processing(&mut self, op: DpOp, s: bool, rd: u8, rn: u8, op2: Operand2) -> Flow {
        // With a register-specified shift PC has advanced one more word.
        let ahead = if matches!(op2, Operand2::ShiftReg { .. }) { 4 } else { 0 };
        let a = if op.is_move() {
            Val::i32(0)
        } else if self.insn.thumb && rn == PC && matches!(op2, Operand2::Imm { .. }) {
            Val::i32(self.pc() & !3)
        } else {
            self.r_ahead(rn, ahead)
        };
        let (b, shifter_carry) = self.operand2(op2);

        // `S` with Rd = PC restores CPSR instead of setting flags.
        let restore = s && rd == PC && !op.is_test();
        let flags = s && !restore;

        let mut nzcv = None;
        let mut arithmetic = |(r, f)| {
            nzcv = Some(f);
            r
        };
        let r = match op {
            DpOp::Sub | DpOp::Cmp => arithmetic(self.b.sub_with_flags(a, b)),
            DpOp::Rsb => arithmetic(self.b.sub_with_flags(b, a)),
            DpOp::Add | DpOp::Cmn => arithmetic(self.b.add_with_carry(a, b, Val::i1(false))),
            DpOp::Adc | DpOp::Sbc | DpOp::Rsc => {
                let c = self.b.reg(C, Ty::I1);
                let (x, y) = match op {
                    DpOp::Adc => (a, b),
                    DpOp::Sbc => (a, self.b.not(b)),
                    _ => (b, self.b.not(a)),
                };
                arithmetic(self.b.add_with_carry(x, y, c))
            }
            _ => {
                let r = match op {
                    DpOp::And | DpOp::Tst => self.b.and(a, b),
                    DpOp::Eor | DpOp::Teq => self.b.xor(a, b),
                    DpOp::Orr => self.b.or(a, b),
                    DpOp::Mov => b,
                    DpOp::Mvn => self.b.not(b),
                    _ => {
                        let nb = self.b.not(b);
                        self.b.and(a, nb)
                    }
                };
                if flags {
                    self.set_nz(r);
                    if let Some(c) = shifter_carry {
                        self.b.set(C, c);
                    }
                }
                r
            }
        };
        if let (true, Some(f)) = (flags, nzcv) {
            self.set_flags(f);
        }
        if op.is_test() {
            return Flow::Next;
        }
        if rd != PC {
            self.w(rd, r);
            return Flow::Next;
        }
        if restore {
            return self.exception_return(r);
        }
        self.jump_same_state(r)
    }

    fn exception_return(&mut self, target: Val) -> Flow {
        let t = self.b.intrinsic_val(RESTORE_CPSR, vec![], Ty::I32);
        let t = self.b.trunc(t, Ty::I1);
        self.jump_to_state(target, t)
    }

    /// LDR semantics: a misaligned address rotates the aligned word.
    fn load_word(&mut self, addr: Val) -> Val {
        let v = self.b.load(addr, Ty::I32);
        let low = self.b.and(addr, Val::i32(3));
        let amount = self.b.bin(BinOp::Shl, low, Val::i32(3));
        self.b.rotate_right32(v, amount)
    }

    #[allow(clippy::too_many_arguments)]
    fn transfer(
        &mut self,
        load: bool,
        width: Width,
        rd: u8,
        rn: u8,
        off: Operand2,
        pre: bool,
        up: bool,
        wb: bool,
    ) -> Flow {
        let base = if self.insn.thumb && rn == PC { Val::i32(self.pc() & !3) } else { self.r(rn) };
        let (off, _) = self.operand2(off);
        let moved = if up { self.b.add(base, off) } else { self.b.sub(base, off) };
        let addr = if pre { moved } else { base };

        if !load {
            // A stored PC reads one word further ahead.
            let v = self.r_ahead(rd, 4);
            let v = match width {
                Width::Word => v,
                Width::Byte | Width::SByte => self.b.trunc(v, Ty::I8),
                Width::Half | Width::SHalf => self.b.trunc(v, Ty::I16),
            };
            self.b.store(addr, v);
            if wb && rn != PC {
                self.w(rn, moved);
            }
            return Flow::Next;
        }

        let v = match width {
            Width::Word => self.load_word(addr),
            Width::Byte => {
                let v = self.b.load(addr, Ty::I8);
                self.b.zext(v, Ty::I32)
            }
            Width::SByte => {
                let v = self.b.load(addr, Ty::I8);
                self.b.sext(v, Ty::I32)
            }
            Width::Half => {
                let v = self.b.load(addr, Ty::I16);
                let v = self.b.zext(v, Ty::I32);
                let low = self.b.and(addr, Val::i32(1));
                let amount = self.b.bin(BinOp::Shl, low, Val::i32(3));
                self.b.rotate_right32(v, amount)
            }
            Width::SHalf => {
                // Misaligned LDRSH behaves as LDRSB of the odd byte.
                let v = self.b.load(addr, Ty::I16);
                let v = self.b.sext(v, Ty::I32);
                let low = self.b.and(addr, Val::i32(1));
                let amount = self.b.bin(BinOp::Shl, low, Val::i32(3));
                self.b.bin(BinOp::AShr, v, amount)
            }
        };
        // The loaded value wins if Rd is also the base.
        if wb && rn != PC {
            self.w(rn, moved);
        }
        if rd == PC {
            return self.jump_same_state(v);
        }
        self.w(rd, v);
        Flow::Next
    }

    #[allow(clippy::too_many_arguments)]
    fn transfer_multiple(&mut self, load: bool, rn: u8, list: u16, pre: bool, up: bool, wb: bool, s: bool) -> Flow {
        // An empty list transfers only PC but moves the base by 16 words.
        let (list, bytes) = if list == 0 { (1 << PC, 0x40) } else { (list, list.count_ones() * 4) };
        let base = self.r(rn);
        let end = if up { self.b.add(base, Val::i32(bytes)) } else { self.b.sub(base, Val::i32(bytes)) };
        let lowest = if up { base } else { end };
        // Registers always go to ascending addresses from the lowest one.
        let skew = if pre == up { 4 } else { 0 };
        let regs = (0..16u8).filter(|n| list >> n & 1 != 0);
        let restore = s && load && list >> PC & 1 != 0;
        let user = s && !restore;

        if !load {
            let first = list.trailing_zeros() as u8;
            for (i, n) in regs.enumerate() {
                let v = if user && n != PC {
                    self.b.intrinsic_val(READ_USER, vec![Val::i32(n as u32)], Ty::I32)
                } else if n == rn && wb && n != first {
                    end
                } else {
                    self.r_ahead(n, 4)
                };
                let addr = self.b.add(lowest, Val::i32(skew + 4 * i as u32));
                self.b.store(addr, v);
            }
            if wb && rn != PC {
                self.w(rn, end);
            }
            return Flow::Next;
        }

        // Write back first so that a loaded base wins.
        if wb && rn != PC {
            self.w(rn, end);
        }
        let mut target = None;
        for (i, n) in regs.enumerate() {
            let addr = self.b.add(lowest, Val::i32(skew + 4 * i as u32));
            let v = self.b.load(addr, Ty::I32);
            if n == PC {
                target = Some(v);
            } else if user {
                self.b.intrinsic(WRITE_USER, vec![Val::i32(n as u32), v]);
            } else {
                self.w(n, v);
            }
        }
        match target {
            Some(t) if restore => self.exception_return(t),
            Some(t) => self.jump_same_state(t),
            None => Flow::Next,
        }
    }
}
