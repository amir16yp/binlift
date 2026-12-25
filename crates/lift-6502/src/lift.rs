//! Instruction semantics.

use crate::opcode::{Mode, Op, TABLE};
use crate::state::*;
use crate::{Mos6502, JAM, SYNC};
use lift_core::*;

fn c8(v: u8) -> Val {
    Val::Const(v as u64, Ty::I8)
}
fn c16(v: u16) -> Val {
    Val::Const(v as u64, Ty::I16)
}

/// What an instruction does with its memory operand.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Access {
    None,
    Read,
    Write,
    Modify,
}

fn access(op: Op, mode: Mode) -> Access {
    use Op::*;
    match (op, mode) {
        (_, Mode::Imp | Mode::Acc | Mode::Imm | Mode::Rel | Mode::Ind) | (Jmp | Jsr, _) => Access::None,
        (Sta | Stx | Sty | Sax | Sha | Shs | Shx | Shy, _) => Access::Write,
        (Asl | Lsr | Rol | Ror | Inc | Dec | Slo | Rla | Sre | Rra | Dcp | Isc, _) => Access::Modify,
        _ => Access::Read,
    }
}

/// Cycles without page crossing penalties.
fn cycles(op: Op, mode: Mode) -> u32 {
    use Op::*;
    match (op, mode) {
        (Brk, _) => return 7,
        (Jsr | Rti | Rts, _) => return 6,
        (Jmp, Mode::Abs) | (Pha | Php, _) => return 3,
        (Jmp, _) => return 5,
        (Pla | Plp, _) => return 4,
        _ => {}
    }
    let indexed = matches!(mode, Mode::Abx | Mode::Aby | Mode::Izy);
    let read = match mode {
        Mode::Zp => 3,
        Mode::Zpx | Mode::Zpy | Mode::Abs | Mode::Abx | Mode::Aby => 4,
        Mode::Izx => 6,
        Mode::Izy => 5,
        _ => 2,
    };
    match access(op, mode) {
        // Writes cannot be undone, so they always take the extra cycle.
        Access::Write => read + indexed as u32,
        Access::Modify => read + 2 + indexed as u32,
        _ => read,
    }
}

struct Lifter<'a> {
    b: Builder,
    cpu: &'a Mos6502,
    code: &'a dyn CodeSource,
    at: CodeAddr,
}

/// The address of a memory operand.
struct Operand {
    addr: Val,
    /// Bounds of `addr`.
    range: (u16, u16),
    /// Set if indexing crossed a page.
    crossed: Val,
}

impl Lifter<'_> {
    fn pc(&self) -> u16 {
        self.at.addr as u16
    }
    fn r8(&mut self, r: RegId) -> Val {
        self.b.reg(r, Ty::I8)
    }
    fn flag(&mut self, r: RegId) -> Val {
        self.b.reg(r, Ty::I1)
    }
    fn set_nz(&mut self, v: Val) {
        let (n, z) = (self.b.is_negative(v), self.b.is_zero(v));
        self.b.set(N, n);
        self.b.set(Z, z);
    }
    fn set_with_nz(&mut self, r: RegId, v: Val) {
        self.b.set(r, v);
        self.set_nz(v);
    }

    fn push(&mut self, v: Val) {
        let s = self.r8(S);
        let a = self.stack(s);
        self.b.store(a, v);
        let s = self.b.sub(s, c8(1));
        self.b.set(S, s);
    }
    fn pull(&mut self) -> Val {
        let s = self.r8(S);
        let s = self.b.add(s, c8(1));
        self.b.set(S, s);
        let a = self.stack(s);
        self.b.load(a, Ty::I8)
    }
    fn stack(&mut self, s: Val) -> Val {
        let w = self.b.zext(s, Ty::I16);
        self.b.or(w, c16(0x100))
    }

    fn word(&mut self, lo: Val, hi: Val) -> Val {
        let (lo, hi) = (self.b.zext(lo, Ty::I16), self.b.zext(hi, Ty::I16));
        let hi = self.b.bin(BinOp::Shl, hi, c16(8));
        self.b.or(hi, lo)
    }
    fn load(&mut self, a: Val) -> Val {
        self.b.load(a, Ty::I8)
    }

    fn pack_p(&mut self) -> Val {
        let mut p = c8(0x30);
        for (r, bit) in [(N, 7), (V, 6), (D, 3), (Z, 1), (C, 0)] {
            let f = self.flag(r);
            let f = self.b.zext(f, Ty::I8);
            let f = self.b.bin(BinOp::Shl, f, c8(bit));
            p = self.b.or(p, f);
        }
        let i = self.r8(I);
        let i = self.b.bin(BinOp::Shl, i, c8(2));
        self.b.or(p, i)
    }
    fn unpack_p(&mut self, p: Val) {
        for (r, bit) in [(N, 7), (V, 6), (D, 3), (Z, 1), (C, 0)] {
            let f = self.b.bit(p, bit);
            self.b.set(r, f);
        }
        let i = self.b.bit(p, 2);
        let i = self.b.zext(i, Ty::I8);
        self.b.set(I, i);
    }

    fn index(&mut self, base: u16, r: RegId) -> Operand {
        let i = self.r8(r);
        let i = self.b.zext(i, Ty::I16);
        let addr = self.b.add(c16(base), i);
        let crossed = if base & 0xff == 0 { Val::i1(false) } else { self.other_page(addr, c16(base)) };
        let end = base.checked_add(0xff);
        Operand { addr, range: end.map_or((0, 0xffff), |e| (base, e)), crossed }
    }
    fn other_page(&mut self, a: Val, b: Val) -> Val {
        let d = self.b.xor(a, b);
        self.b.cmp(CmpOp::Ule, c16(0x100), d)
    }

    fn operand(&mut self, mode: Mode, raw: u16) -> Operand {
        let fixed = |a: u16| Operand { addr: c16(a), range: (a, a), crossed: Val::i1(false) };
        let zp = |l: &mut Self, r| {
            let i = l.r8(r);
            let a = l.b.add(c8(raw as u8), i);
            Operand { addr: l.b.zext(a, Ty::I16), range: (0, 0xff), crossed: Val::i1(false) }
        };
        match mode {
            Mode::Zp | Mode::Abs => fixed(raw),
            Mode::Zpx => zp(self, X),
            Mode::Zpy => zp(self, Y),
            Mode::Abx => self.index(raw, X),
            Mode::Aby => self.index(raw, Y),
            Mode::Izx => {
                let x = self.r8(X);
                let p = self.b.add(c8(raw as u8), x);
                let q = self.b.add(p, c8(1));
                let (p, q) = (self.b.zext(p, Ty::I16), self.b.zext(q, Ty::I16));
                let (lo, hi) = (self.load(p), self.load(q));
                Operand { addr: self.word(lo, hi), range: (0, 0xffff), crossed: Val::i1(false) }
            }
            Mode::Izy => {
                let (lo, hi) = (self.load(c16(raw)), self.load(c16((raw + 1) & 0xff)));
                let base = self.word(lo, hi);
                let y = self.r8(Y);
                let y = self.b.zext(y, Ty::I16);
                let addr = self.b.add(base, y);
                Operand { addr, range: (0, 0xffff), crossed: self.other_page(addr, base) }
            }
            _ => unreachable!("{mode:?} has no address"),
        }
    }

    /// Jump to a CPU address. Without knowing its bank that is up to the runtime.
    fn jump(&self, to: u16) -> Flow {
        match self.code.resolve(self.at, to as u64) {
            Some(a) => Flow::Jump(CodeAddr::new(a, 0)),
            None => Flow::Indirect { target: Val::i32(to as u32), mode: Val::i1(false), known: vec![] },
        }
    }
    fn indirect(&mut self, to: Val) -> Flow {
        Flow::Indirect { target: self.b.zext(to, Ty::I32), mode: Val::i1(false), known: vec![] }
    }

    fn set_v(&mut self, v: Val) {
        self.b.set(V, v);
    }

    fn adc(&mut self, m: Val) {
        let (a, c) = (self.r8(A), self.flag(C));
        let (r, f) = self.b.add_with_carry(a, m, c);
        self.b.set(Z, f.zero);
        if !self.cpu.decimal {
            self.b.set(A, r);
            self.b.set(N, f.negative);
            self.set_v(f.overflow);
            self.b.set(C, f.carry);
            return;
        }
        // N and V come from the sum before the high digit is corrected.
        let b = &mut self.b;
        let (wa, wm, wc) = (b.zext(a, Ty::I16), b.zext(m, Ty::I16), b.zext(c, Ty::I16));
        let (la, lm) = (b.and(wa, c16(15)), b.and(wm, c16(15)));
        let lo = b.add(la, lm);
        let lo = b.add(lo, wc);
        let fixed = b.add(lo, c16(6));
        let fixed = b.and(fixed, c16(15));
        let fixed = b.or(fixed, c16(16));
        let over = b.cmp(CmpOp::Ult, c16(9), lo);
        let lo = b.select(over, fixed, lo);
        let (ha, hm) = (b.and(wa, c16(0xf0)), b.and(wm, c16(0xf0)));
        let sum = b.add(ha, hm);
        let sum = b.add(sum, lo);
        let s8 = b.trunc(sum, Ty::I8);
        let n = b.is_negative(s8);
        let (x, y) = (b.xor(a, s8), b.xor(m, s8));
        let v = b.and(x, y);
        let v = b.is_negative(v);
        let over = b.cmp(CmpOp::Ult, c16(0x9f), sum);
        let fixed = b.add(sum, c16(0x60));
        let sum = b.select(over, fixed, sum);
        let carry = b.cmp(CmpOp::Ult, c16(0xff), sum);
        let dec = b.trunc(sum, Ty::I8);
        let d = b.reg(D, Ty::I1);
        for (r, dec, bin) in [(A, dec, r), (N, n, f.negative), (V, v, f.overflow), (C, carry, f.carry)] {
            let v = b.select(d, dec, bin);
            b.set(r, v);
        }
    }

    fn sbc(&mut self, m: Val) {
        let (a, c) = (self.r8(A), self.flag(C));
        let inv = self.b.not(m);
        let (r, f) = self.b.add_with_carry(a, inv, c);
        for (r, v) in [(N, f.negative), (Z, f.zero), (C, f.carry), (V, f.overflow)] {
            self.b.set(r, v);
        }
        if !self.cpu.decimal {
            self.b.set(A, r);
            return;
        }
        // All flags are those of the binary subtraction.
        let b = &mut self.b;
        let (wa, wm, wc) = (b.zext(a, Ty::I16), b.zext(m, Ty::I16), b.zext(c, Ty::I16));
        let (la, lm) = (b.and(wa, c16(15)), b.and(wm, c16(15)));
        let lo = b.sub(la, lm);
        let lo = b.add(lo, wc);
        let lo = b.sub(lo, c16(1));
        let borrow = b.is_negative(lo);
        let fixed = b.sub(lo, c16(6));
        let fixed = b.and(fixed, c16(15));
        let fixed = b.sub(fixed, c16(16));
        let lo = b.select(borrow, fixed, lo);
        let (ha, hm) = (b.and(wa, c16(0xf0)), b.and(wm, c16(0xf0)));
        let diff = b.sub(ha, hm);
        let diff = b.add(diff, lo);
        let borrow = b.is_negative(diff);
        let fixed = b.sub(diff, c16(0x60));
        let diff = b.select(borrow, fixed, diff);
        let dec = b.trunc(diff, Ty::I8);
        let d = b.reg(D, Ty::I1);
        let r = b.select(d, dec, r);
        b.set(A, r);
    }

    fn compare(&mut self, r: Val, m: Val) -> Val {
        let (d, f) = self.b.sub_with_flags(r, m);
        self.b.set(N, f.negative);
        self.b.set(Z, f.zero);
        self.b.set(C, f.carry);
        d
    }

    fn logic(&mut self, op: BinOp, m: Val) {
        let a = self.r8(A);
        let r = self.b.bin(op, a, m);
        self.set_with_nz(A, r);
    }

    /// Shifts and rotates, setting N, Z and C.
    fn shift(&mut self, left: bool, rotate: bool, v: Val) -> Val {
        let old = if rotate { self.flag(C) } else { Val::i1(false) };
        let b = &mut self.b;
        let (out, moved) =
            if left { (b.bit(v, 7), b.bin(BinOp::Shl, v, c8(1))) } else { (b.bit(v, 0), b.bin(BinOp::LShr, v, c8(1))) };
        let old = b.zext(old, Ty::I8);
        let old = b.bin(BinOp::Shl, old, c8(if left { 0 } else { 7 }));
        let r = b.or(moved, old);
        b.set(C, out);
        self.set_nz(r);
        r
    }

    /// The new value of a read-modify-write operand, and any further effect.
    fn modify(&mut self, op: Op, v: Val) -> Val {
        use Op::*;
        match op {
            Asl => self.shift(true, false, v),
            Lsr => self.shift(false, false, v),
            Rol => self.shift(true, true, v),
            Ror => self.shift(false, true, v),
            Inc | Dec => {
                let r = self.b.add(v, c8(if op == Inc { 1 } else { 0xff }));
                self.set_nz(r);
                r
            }
            Slo | Rla | Sre | Rra => {
                let r = self.shift(matches!(op, Slo | Rla), matches!(op, Rla | Rra), v);
                match op {
                    Slo => self.logic(BinOp::Or, r),
                    Rla => self.logic(BinOp::And, r),
                    Sre => self.logic(BinOp::Xor, r),
                    _ => self.adc(r),
                }
                r
            }
            Dcp => {
                let r = self.b.sub(v, c8(1));
                let a = self.r8(A);
                self.compare(a, r);
                r
            }
            Isc => {
                let r = self.b.add(v, c8(1));
                self.sbc(r);
                r
            }
            _ => unreachable!("{op:?} does not modify memory"),
        }
    }

    /// The value a store instruction writes to `addr`.
    fn stored(&mut self, op: Op, addr: Val) -> Val {
        use Op::*;
        let v = match op {
            Sta => return self.r8(A),
            Stx => return self.r8(X),
            Sty => return self.r8(Y),
            Shx => self.r8(X),
            Shy => self.r8(Y),
            _ => {
                let (a, x) = (self.r8(A), self.r8(X));
                self.b.and(a, x)
            }
        };
        if op == Sax {
            return v;
        }
        if op == Shs {
            self.b.set(S, v);
        }
        let hi = self.b.bin(BinOp::LShr, addr, c16(8));
        let hi = self.b.trunc(hi, Ty::I8);
        let hi = self.b.add(hi, c8(1));
        self.b.and(v, hi)
    }

    /// Instructions that take a value from memory or the operand byte.
    fn read(&mut self, op: Op, m: Val) {
        use Op::*;
        match op {
            Lda => self.set_with_nz(A, m),
            Ldx => self.set_with_nz(X, m),
            Ldy => self.set_with_nz(Y, m),
            Lax => {
                self.b.set(A, m);
                self.set_with_nz(X, m);
            }
            Las => {
                let s = self.r8(S);
                let v = self.b.and(s, m);
                self.b.set(S, v);
                self.b.set(A, v);
                self.set_with_nz(X, v);
            }
            Lxa | Xaa => {
                let a = self.r8(A);
                let a = self.b.or(a, c8(0xee));
                let mut v = self.b.and(a, m);
                if op == Xaa {
                    let x = self.r8(X);
                    v = self.b.and(v, x);
                } else {
                    self.b.set(X, v);
                }
                self.set_with_nz(A, v);
            }
            Ora => self.logic(BinOp::Or, m),
            And => self.logic(BinOp::And, m),
            Eor => self.logic(BinOp::Xor, m),
            Adc => self.adc(m),
            Sbc => self.sbc(m),
            Cmp | Cpx | Cpy => {
                let r = self.r8(match op {
                    Cmp => A,
                    Cpx => X,
                    _ => Y,
                });
                self.compare(r, m);
            }
            Bit => {
                let a = self.r8(A);
                let r = self.b.and(a, m);
                let (n, v, z) = (self.b.bit(m, 7), self.b.bit(m, 6), self.b.is_zero(r));
                self.b.set(N, n);
                self.set_v(v);
                self.b.set(Z, z);
            }
            Anc => {
                self.logic(BinOp::And, m);
                let r = self.r8(A);
                let c = self.b.bit(r, 7);
                self.b.set(C, c);
            }
            Alr => {
                let a = self.r8(A);
                let v = self.b.and(a, m);
                let r = self.shift(false, false, v);
                self.b.set(A, r);
            }
            Arr => {
                let a = self.r8(A);
                let v = self.b.and(a, m);
                let r = self.shift(false, true, v);
                self.b.set(A, r);
                let (c, o) = (self.b.bit(r, 6), self.b.bit(r, 5));
                let v = self.b.xor(c, o);
                self.b.set(C, c);
                self.set_v(v);
            }
            Sbx => {
                let (a, x) = (self.r8(A), self.r8(X));
                let v = self.b.and(a, x);
                let d = self.compare(v, m);
                self.b.set(X, d);
            }
            Nop => {}
            _ => unreachable!("{op:?} does not read"),
        }
    }

    /// Register and stack instructions.
    fn implied(&mut self, op: Op) {
        use Op::*;
        match op {
            Clc => self.b.set(C, Val::i1(false)),
            Sec => self.b.set(C, Val::i1(true)),
            Cld => self.b.set(D, Val::i1(false)),
            Sed => self.b.set(D, Val::i1(true)),
            Clv => self.set_v(Val::i1(false)),
            Cli => self.b.set(I, c8(0)),
            Sei => self.b.set(I, c8(1)),
            Tax | Tay | Txa | Tya | Tsx => {
                let (from, to) = match op {
                    Tax => (A, X),
                    Tay => (A, Y),
                    Txa => (X, A),
                    Tya => (Y, A),
                    _ => (S, X),
                };
                let v = self.r8(from);
                self.set_with_nz(to, v);
            }
            Txs => {
                let v = self.r8(X);
                self.b.set(S, v);
            }
            Inx | Iny | Dex | Dey => {
                let r = if matches!(op, Inx | Dex) { X } else { Y };
                let v = self.r8(r);
                let v = self.b.add(v, c8(if matches!(op, Inx | Iny) { 1 } else { 0xff }));
                self.set_with_nz(r, v);
            }
            Pha => {
                let v = self.r8(A);
                self.push(v);
            }
            Php => {
                let p = self.pack_p();
                self.push(p);
            }
            Pla => {
                let v = self.pull();
                self.set_with_nz(A, v);
            }
            Plp => {
                let p = self.pull();
                self.unpack_p(p);
            }
            Nop => {}
            _ => unreachable!("{op:?} is not implied"),
        }
    }
}

fn branch(op: Op) -> Option<(RegId, bool)> {
    Some(match op {
        Op::Bpl => (N, false),
        Op::Bmi => (N, true),
        Op::Bvc => (V, false),
        Op::Bvs => (V, true),
        Op::Bcc => (C, false),
        Op::Bcs => (C, true),
        Op::Bne => (Z, false),
        Op::Beq => (Z, true),
        _ => return None,
    })
}

pub fn lift(cpu: &Mos6502, code: &dyn CodeSource, at: CodeAddr) -> Option<Lifted> {
    let opcode = code.fetch8(at.addr)?;
    let (op, mode) = TABLE[opcode as usize];
    let raw = match mode.operand_bytes() {
        0 => 0,
        1 => code.fetch8(at.addr + 1)? as u16,
        _ => u16::from_le_bytes([code.fetch8(at.addr + 1)?, code.fetch8(at.addr + 2)?]),
    };
    let size = 1 + mode.operand_bytes();
    let next = at.offset(size as u64);
    let mut l = Lifter { b: Builder::new(), cpu, code, at };
    let total = Val::i32(cycles(op, mode));

    if let Some((flag, want)) = branch(op) {
        l.b.spend(total);
        let f = l.flag(flag);
        let cond = if want { f } else { l.b.not(f) };
        let pre = l.b.take();
        let from = l.pc().wrapping_add(2);
        let to = from.wrapping_add(raw as i8 as u16);
        l.b.spend(Val::i32(if from >> 8 == to >> 8 { 1 } else { 2 }));
        let flow = l.jump(to);
        return Some(Lifted { at, size, pre, cond: Some(cond), body: l.b.take(), flow, tmps: l.b.tmps });
    }

    l.b.spend(total);
    let mut pre = vec![];
    let mut cond = None;
    let mut flow = Flow::Next;
    match (op, mode) {
        (Op::Jam, _) => flow = Flow::Syscall { name: JAM, args: vec![Val::i32(opcode as u32)], next },
        (Op::Jmp, Mode::Abs) => flow = l.jump(raw),
        (Op::Jmp, _) => {
            // The pointer's high byte does not come from the next page.
            let (lo, hi) = (l.load(c16(raw)), l.load(c16(raw & 0xff00 | raw.wrapping_add(1) & 0xff)));
            let to = l.word(lo, hi);
            flow = l.indirect(to);
        }
        (Op::Jsr, _) => {
            let ret = l.pc().wrapping_add(2);
            l.push(c8((ret >> 8) as u8));
            l.push(c8(ret as u8));
            flow = match l.jump(raw) {
                Flow::Jump(target) => Flow::Call { target, ret: next },
                Flow::Indirect { target, mode, .. } => Flow::IndirectCall { target, mode, ret: next },
                _ => unreachable!(),
            };
        }
        (Op::Rts, _) => {
            let (lo, hi) = (l.pull(), l.pull());
            let to = l.word(lo, hi);
            let to = l.b.add(to, c16(1));
            flow = l.indirect(to);
        }
        (Op::Rti, _) => {
            let p = l.pull();
            l.unpack_p(p);
            let (lo, hi) = (l.pull(), l.pull());
            let to = l.word(lo, hi);
            flow = l.indirect(to);
        }
        (Op::Brk, _) => {
            // Skips a byte, which some programs use to identify the call.
            let ret = l.pc().wrapping_add(2);
            l.push(c8((ret >> 8) as u8));
            l.push(c8(ret as u8));
            let p = l.pack_p();
            l.push(p);
            l.b.set(I, c8(1));
            let (lo, hi) = (l.load(c16(0xfffe)), l.load(c16(0xffff)));
            let to = l.word(lo, hi);
            flow = l.indirect(to);
        }
        (_, Mode::Imp) => l.implied(op),
        (_, Mode::Imm) => l.read(op, c8(raw as u8)),
        (_, Mode::Acc) => {
            let a = l.r8(A);
            let r = l.modify(op, a);
            l.b.set(A, r);
        }
        _ => {
            let kind = access(op, mode);
            let o = l.operand(mode, raw);
            if kind == Access::Read {
                let extra = l.b.zext(o.crossed, Ty::I32);
                l.b.spend(extra);
            }
            match kind {
                Access::Read => {
                    let v = l.load(o.addr);
                    l.read(op, v);
                }
                Access::Write => {
                    let v = l.stored(op, o.addr);
                    l.b.store(o.addr, v);
                }
                _ => {
                    let v = l.load(o.addr);
                    let r = l.modify(op, v);
                    l.b.store(o.addr, r);
                }
            }
            if let Some(s) = code.switch().filter(|s| kind != Access::Read || s.on_read) {
                match may_hit(&s, o.range) {
                    Some(true) => flow = Flow::Syscall { name: SYNC, args: vec![], next },
                    Some(false) => {}
                    None => {
                        let a = l.b.and(o.addr, c16(s.mask));
                        let a = l.b.sub(a, c16(s.first));
                        cond = Some(l.b.cmp(CmpOp::Ule, a, c16(s.last - s.first)));
                        pre = l.b.take();
                        flow = Flow::Syscall { name: SYNC, args: vec![], next };
                    }
                }
            }
        }
    }
    Some(Lifted { at, size, pre, cond, body: l.b.take(), flow, tmps: l.b.tmps })
}

/// Whether an access somewhere in `range` switches banks, if that is certain.
fn may_hit(s: &Switch, (first, last): (u16, u16)) -> Option<bool> {
    let hits = (first..=last).filter(|a| s.hit(*a, true)).count();
    match hits {
        0 => Some(false),
        n if n == (last - first) as usize + 1 => Some(true),
        _ => None,
    }
}
