//! Instruction semantics.

use crate::opcode::{Mode, Op};
use crate::state::*;
use crate::{Family, Mos6502, BLOCK, JAM, PORTS, PORT_MAP, PORT_SPEED, PORT_VIDEO, SYNC};
use lift_core::*;

fn c8(v: u8) -> Val {
    Val::Const(v as u64, Ty::I8)
}
fn c16(v: u16) -> Val {
    Val::Const(v as u64, Ty::I16)
}
fn port(n: u16) -> Val {
    Val::i32(PORTS + n as u32)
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
        (Sta | Stx | Sty | Stz | Sax | Sha | Shs | Shx | Shy, _) => Access::Write,
        (Asl | Lsr | Rol | Ror | Inc | Dec | Slo | Rla | Sre | Rra | Dcp | Isc | Trb | Tsb | Rmb | Smb, _) => {
            Access::Modify
        }
        _ => Access::Read,
    }
}

/// Cycles without penalties for page crossing or decimal mode. Branches are
/// not taken.
fn cycles(cpu: &Mos6502, opcode: u8) -> u32 {
    let (op, mode) = cpu.table[opcode as usize];
    match cpu.family {
        Family::Nmos => nmos_cycles(op, mode),
        Family::Cmos => cmos_cycles(opcode, op, mode),
        Family::Huc6280 => huc6280_cycles(op, mode),
    }
}

fn cmos_cycles(opcode: u8, op: Op, mode: Mode) -> u32 {
    use Op::*;
    match (op, mode) {
        (Nop, _) => match opcode {
            0x44 => 3,
            0x54 | 0xd4 | 0xf4 | 0xdc | 0xfc => 4,
            0x5c => 8,
            _ if opcode & 3 == 3 => 1,
            _ => 2,
        },
        (Jmp, Mode::Ind | Mode::Iax) => 6,
        (Asl | Lsr | Rol | Ror, Mode::Abx) => 6,
        (Phx | Phy, _) => 3,
        (Plx | Ply, _) => 4,
        _ => nmos_cycles(op, mode),
    }
}

fn huc6280_cycles(op: Op, mode: Mode) -> u32 {
    use Op::*;
    let base = match mode {
        Mode::Zp | Mode::Zpx | Mode::Zpy => 4,
        Mode::Abs | Mode::Abx | Mode::Aby => 5,
        Mode::Izp | Mode::Izx | Mode::Izy => 7,
        _ => 2,
    };
    match op {
        Brk | Bsr => 8,
        Jsr | Rts | Rti | Rmb | Smb => 7,
        Jmp if mode == Mode::Abs => 4,
        Jmp => 7,
        Pha | Php | Phx | Phy | Swap | Say | Sxy | Csh | Csl => 3,
        Pla | Plp | Plx | Ply | Tma => 4,
        // Another one passes while the video chip is written to.
        St0 | St1 | St2 => 4,
        Tam => 5,
        Bbr | Bbs => 6,
        Tst if matches!(mode, Mode::ImmZp | Mode::ImmZpx) => 7,
        Tst => 8,
        // Each byte takes six more.
        Tii | Tdd | Tin | Tia | Tai => 17,
        _ if access(op, mode) == Access::Modify => base + 2,
        _ => base,
    }
}

fn nmos_cycles(op: Op, mode: Mode) -> u32 {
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
        Mode::Izy | Mode::Izp => 5,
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
    opcode: u8,
    /// Set after `SET`: the address of the operand to use instead of A.
    accumulator: Option<Val>,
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
    fn accumulator(&mut self) -> Val {
        match self.accumulator {
            Some(a) => self.load(a),
            None => self.r8(A),
        }
    }
    fn set_accumulator(&mut self, v: Val) {
        match self.accumulator {
            Some(a) => self.b.store(a, v),
            None => self.b.set(A, v),
        }
    }
    /// An address in the zero page.
    fn zero_page(&mut self, a: Val) -> Val {
        let a = self.b.zext(a, Ty::I16);
        self.b.or(a, c16(self.cpu.zero_page()))
    }
    /// The bit that is part of some opcodes, as a mask.
    fn bit_mask(&self) -> u8 {
        1 << (self.opcode >> 4 & 7)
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
        self.b.or(w, c16(self.cpu.zero_page() | 0x100))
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
        let mut p = c8(self.cpu.status_ones() | 0x10);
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

    /// The memory operand of an instruction with the operand bytes `raw`, or
    /// `live` if the program changes them.
    fn operand(&mut self, mode: Mode, raw: u16, live: Option<Val>) -> Operand {
        let fixed = |a: u16| Operand { addr: c16(a), range: (a, a), crossed: Val::i1(false) };
        let low = match live {
            Some(v) => self.b.trunc(v, Ty::I8),
            None => c8(raw as u8),
        };
        let zp = |l: &mut Self, r| {
            let i = l.r8(r);
            let a = l.b.add(low, i);
            let base = l.cpu.zero_page();
            Operand { addr: l.zero_page(a), range: (base, base + 0xff), crossed: Val::i1(false) }
        };
        match mode {
            Mode::Zp if live.is_none() => fixed(raw | self.cpu.zero_page()),
            Mode::Zp => {
                let base = self.cpu.zero_page();
                Operand { addr: self.zero_page(low), range: (base, base + 0xff), crossed: Val::i1(false) }
            }
            Mode::Abs => match live {
                None => fixed(raw),
                Some(addr) => Operand { addr, range: (0, 0xffff), crossed: Val::i1(false) },
            },
            Mode::Zpx => zp(self, X),
            Mode::Zpy => zp(self, Y),
            Mode::Abx | Mode::Aby => {
                let r = if mode == Mode::Abx { X } else { Y };
                let Some(base) = live else { return self.index(raw, r) };
                let i = self.r8(r);
                let i = self.b.zext(i, Ty::I16);
                let addr = self.b.add(base, i);
                Operand { addr, range: (0, 0xffff), crossed: self.other_page(addr, base) }
            }
            Mode::Izx => {
                let x = self.r8(X);
                let p = self.b.add(low, x);
                let q = self.b.add(p, c8(1));
                let (p, q) = (self.zero_page(p), self.zero_page(q));
                let (lo, hi) = (self.load(p), self.load(q));
                Operand { addr: self.word(lo, hi), range: (0, 0xffff), crossed: Val::i1(false) }
            }
            Mode::Izp | Mode::Izy => {
                let next = match live {
                    Some(_) => self.b.add(low, c8(1)),
                    None => c8((raw as u8).wrapping_add(1)),
                };
                let (p, q) = (self.zero_page(low), self.zero_page(next));
                let (lo, hi) = (self.load(p), self.load(q));
                let base = self.word(lo, hi);
                if mode == Mode::Izp {
                    return Operand { addr: base, range: (0, 0xffff), crossed: Val::i1(false) };
                }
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

    /// Where a branch with a changing `offset` goes from `after`, and the cycles
    /// that taking it costs.
    fn relative(&mut self, offset: Val, after: u16) -> (Val, Val) {
        let negative = self.b.is_negative(offset);
        let high = self.b.select(negative, c16(0xff00), c16(0));
        let low = self.b.zext(offset, Ty::I16);
        let offset = self.b.or(high, low);
        let to = self.b.add(c16(after), offset);
        if self.cpu.family == Family::Huc6280 {
            return (to, Val::i32(2));
        }
        let crossed = self.other_page(to, c16(after));
        let crossed = self.b.zext(crossed, Ty::I32);
        (to, self.b.add(Val::i32(1), crossed))
    }

    fn set_v(&mut self, v: Val) {
        self.b.set(V, v);
    }

    /// In decimal mode, newer CPUs take another cycle to get N and Z right.
    fn finish_decimal(&mut self, result: Val) {
        if self.cpu.family != Family::Nmos {
            self.set_nz(result);
            let d = self.flag(D);
            let extra = self.b.zext(d, Ty::I32);
            self.b.spend(extra);
        }
    }

    fn adc(&mut self, m: Val) {
        let (a, c) = (self.accumulator(), self.flag(C));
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
        for (r, dec, bin) in [(N, n, f.negative), (V, v, f.overflow), (C, carry, f.carry)] {
            let v = b.select(d, dec, bin);
            b.set(r, v);
        }
        let r = b.select(d, dec, r);
        self.set_accumulator(r);
        self.finish_decimal(r);
    }

    fn sbc(&mut self, m: Val) {
        let (a, c) = (self.r8(A), self.flag(C));
        let inv = self.b.not(m);
        let (mut r, f) = self.b.add_with_carry(a, inv, c);
        for (r, v) in [(N, f.negative), (Z, f.zero), (C, f.carry), (V, f.overflow)] {
            self.b.set(r, v);
        }
        if !self.cpu.decimal {
            self.b.set(A, r);
            return;
        }
        if self.cpu.family != Family::Nmos {
            let b = &mut self.b;
            let (wa, wm, wc) = (b.zext(a, Ty::I16), b.zext(m, Ty::I16), b.zext(c, Ty::I16));
            let less = b.sub(wc, c16(1));
            let (la, lm) = (b.and(wa, c16(15)), b.and(wm, c16(15)));
            let lo = b.sub(la, lm);
            let lo = b.add(lo, less);
            let all = b.sub(wa, wm);
            let all = b.add(all, less);
            for (part, by) in [(all, 0x60), (lo, 6)] {
                let borrow = b.is_negative(part);
                let by = b.select(borrow, c16(by), c16(0));
                let by = b.trunc(by, Ty::I8);
                let fixed = b.sub(r, by);
                let d = b.reg(D, Ty::I1);
                r = b.select(d, fixed, r);
            }
            b.set(A, r);
            self.finish_decimal(r);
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
        r = b.select(d, dec, r);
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
        let a = self.accumulator();
        let r = self.b.bin(op, a, m);
        self.set_accumulator(r);
        self.set_nz(r);
    }

    /// N, V and Z after testing the bits `mask` of `m`.
    fn test_bits(&mut self, mask: Val, m: Val, only_zero: bool) {
        let r = self.b.and(mask, m);
        let z = self.b.is_zero(r);
        self.b.set(Z, z);
        if !only_zero {
            let (n, v) = (self.b.bit(m, 7), self.b.bit(m, 6));
            self.b.set(N, n);
            self.set_v(v);
        }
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
            Tsb | Trb => {
                let a = self.r8(A);
                self.test_bits(a, v, self.cpu.family == Family::Cmos);
                if op == Tsb {
                    self.b.or(v, a)
                } else {
                    let keep = self.b.not(a);
                    self.b.and(v, keep)
                }
            }
            Rmb => self.b.and(v, c8(!self.bit_mask())),
            Smb => self.b.or(v, c8(self.bit_mask())),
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
            Stz => return c8(0),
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
                let immediate = self.opcode == 0x89;
                self.test_bits(a, m, immediate && self.cpu.family == Family::Cmos);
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
            Pha | Phx | Phy => {
                let v = self.r8(match op {
                    Pha => A,
                    Phx => X,
                    _ => Y,
                });
                self.push(v);
            }
            Php => {
                let p = self.pack_p();
                self.push(p);
            }
            Pla | Plx | Ply => {
                let v = self.pull();
                let r = match op {
                    Pla => A,
                    Plx => X,
                    _ => Y,
                };
                self.set_with_nz(r, v);
            }
            Cla => self.b.set(A, c8(0)),
            Clx => self.b.set(X, c8(0)),
            Cly => self.b.set(Y, c8(0)),
            Swap | Say | Sxy => {
                let (p, q) = match op {
                    Swap => (A, X),
                    Say => (A, Y),
                    _ => (X, Y),
                };
                let (v, w) = (self.r8(p), self.r8(q));
                self.b.set(p, w);
                self.b.set(q, v);
            }
            Csh | Csl => self.b.store(port(PORT_SPEED), c8((op == Csh) as u8)),
            Plp => {
                let p = self.pull();
                self.unpack_p(p);
            }
            // Without an instruction that takes notice, SET has no effect.
            Nop | Set => {}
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

/// Whether the `SET` at `at` changes the meaning of what follows.
pub fn uses_t(cpu: &Mos6502, code: &dyn CodeSource, at: CodeAddr) -> bool {
    let next = code.fetch8(at.addr + 1).map(|o| cpu.table[o as usize].0);
    matches!(next, Some(Op::Ora | Op::And | Op::Eor | Op::Adc))
}

pub fn lift(cpu: &Mos6502, code: &dyn CodeSource, at: CodeAddr) -> Option<Lifted> {
    let mut opcode = code.fetch8(at.addr)?;
    let mut start = at.addr;
    let mut total = cycles(cpu, opcode);
    let set = cpu.table[opcode as usize].0 == Op::Set;
    if set {
        // Where the next instruction is in another bank, this cannot be told.
        code.fetch8(start + 1)?;
    }
    let set = set && uses_t(cpu, code, at);
    if set {
        start += 1;
        opcode = code.fetch8(start)?;
        total += cycles(cpu, opcode) + 3;
    }
    let (op, mode) = cpu.table[opcode as usize];
    let len = mode.operand_bytes() as usize;
    let mut operand = [0; 6];
    let mut changing = [false; 6];
    for n in 0..len {
        let a = start + 1 + n as u64;
        changing[n] = code.patched(a);
        if !changing[n] {
            operand[n] = code.fetch8(a)?;
        }
    }
    let patched = changing.contains(&true);
    // These are part of what the instruction is.
    if patched && (mode == Mode::Blk || matches!(op, Op::St0 | Op::St1 | Op::St2 | Op::Tam | Op::Tma | Op::Tst)) {
        return None;
    }
    let word = |n: usize| u16::from_le_bytes([operand[n], operand[n + 1]]);
    let raw = word(0);
    let size = 1 + mode.operand_bytes() + set as u32;
    let next = at.offset(size as u64);
    let after = next.addr as u16;
    let mut l = Lifter { b: Builder::new(), cpu, code, at, opcode, accumulator: None };
    if set {
        let x = l.r8(X);
        l.accumulator = Some(l.zero_page(x));
    }
    // Branch targets are relative to the next instruction.
    let to = after.wrapping_add(operand[mode.operand_bytes().saturating_sub(1) as usize] as i8 as u16);
    let taken = Val::i32(match cpu.family {
        Family::Huc6280 => 2,
        _ if after >> 8 == to >> 8 => 1,
        _ => 2,
    });

    // An operand byte, which is read from the code if the program changes it.
    let byte = |l: &mut Lifter, n: usize| match changing[n] {
        true => l.load(c16((start as u16).wrapping_add(1 + n as u16))),
        false => c8(operand[n]),
    };

    l.b.spend(Val::i32(total));
    let condition = match (branch(op), op) {
        (Some((flag, want)), _) => Some((l.flag(flag), want)),
        (_, Op::Bbr | Op::Bbs) => {
            let a = byte(&mut l, 0);
            let a = l.zero_page(a);
            let v = l.load(a);
            Some((l.b.bit(v, opcode as u32 >> 4 & 7), op == Op::Bbs))
        }
        _ => None,
    };
    if let Some((f, want)) = condition {
        let cond = if want { f } else { l.b.not(f) };
        let pre = l.b.take();
        let flow = if changing[len - 1] {
            let offset = byte(&mut l, len - 1);
            let (to, extra) = l.relative(offset, after);
            l.b.spend(extra);
            l.indirect(to)
        } else {
            l.b.spend(taken);
            l.jump(to)
        };
        return Some(Lifted { at, size, pre, cond: Some(cond), body: l.b.take(), flow, tmps: l.b.tmps });
    }

    let mut pre = vec![];
    let mut cond = None;
    let mut flow = Flow::Next;
    // All of the operand, if the program changes it.
    let live = patched.then(|| match len {
        1 => {
            let v = byte(&mut l, 0);
            l.b.zext(v, Ty::I16)
        }
        _ => {
            let (lo, hi) = (byte(&mut l, 0), byte(&mut l, 1));
            l.word(lo, hi)
        }
    });
    let absolute = live.unwrap_or(c16(raw));
    match (op, mode) {
        (Op::Jam, _) => flow = Flow::Syscall { name: JAM, args: vec![Val::i32(opcode as u32)], next },
        (Op::Jmp, Mode::Abs) => flow = if patched { l.indirect(absolute) } else { l.jump(raw) },
        (Op::Bra, _) if patched => {
            let offset = byte(&mut l, 0);
            let (to, extra) = l.relative(offset, after);
            l.b.spend(extra);
            flow = l.indirect(to);
        }
        (Op::Bra, _) => {
            l.b.spend(taken);
            flow = l.jump(to);
        }
        (Op::Jmp, Mode::Iax) => {
            let x = l.r8(X);
            let x = l.b.zext(x, Ty::I16);
            let second = if patched { l.b.add(absolute, c16(1)) } else { c16(raw.wrapping_add(1)) };
            let (p, q) = (l.b.add(absolute, x), l.b.add(second, x));
            let (lo, hi) = (l.load(p), l.load(q));
            let to = l.word(lo, hi);
            flow = l.indirect(to);
        }
        (Op::Jmp, _) => {
            // On the NMOS part, the pointer's high byte does not come from the
            // next page.
            let second = match (cpu.family, patched) {
                (Family::Nmos, false) => c16(raw & 0xff00 | raw.wrapping_add(1) & 0xff),
                (Family::Nmos, true) => {
                    let next = l.b.add(absolute, c16(1));
                    let (page, low) = (l.b.and(absolute, c16(0xff00)), l.b.and(next, c16(0xff)));
                    l.b.or(page, low)
                }
                (_, false) => c16(raw.wrapping_add(1)),
                (_, true) => l.b.add(absolute, c16(1)),
            };
            let (lo, hi) = (l.load(absolute), l.load(second));
            let to = l.word(lo, hi);
            flow = l.indirect(to);
        }
        (Op::Jsr | Op::Bsr, _) => {
            let ret = after.wrapping_sub(1);
            l.push(c8((ret >> 8) as u8));
            l.push(c8(ret as u8));
            let fixed = if patched {
                let target = match op {
                    Op::Bsr => {
                        let offset = byte(&mut l, 0);
                        l.relative(offset, after).0
                    }
                    _ => absolute,
                };
                l.indirect(target)
            } else {
                l.jump(if op == Op::Bsr { to } else { raw })
            };
            flow = match fixed {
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
            let ret = after.wrapping_add(1);
            l.push(c8((ret >> 8) as u8));
            l.push(c8(ret as u8));
            let p = l.pack_p();
            l.push(p);
            l.b.set(I, c8(1));
            if cpu.interrupts_clear_decimal() {
                l.b.set(D, Val::i1(false));
            }
            let vector = cpu.break_vector();
            let (lo, hi) = (l.load(c16(vector)), l.load(c16(vector + 1)));
            let to = l.word(lo, hi);
            flow = l.indirect(to);
        }
        (Op::St0 | Op::St1 | Op::St2, _) => {
            let n = match op {
                Op::St0 => 0,
                Op::St1 => 1,
                _ => 2,
            };
            l.b.store(port(PORT_VIDEO + n), c8(operand[0]));
        }
        (Op::Tam, _) => {
            let a = l.r8(A);
            l.b.store(port(PORT_MAP + raw), a);
            flow = Flow::Syscall { name: SYNC, args: vec![], next };
        }
        (Op::Tma, _) => {
            let v = l.load(port(PORT_MAP + raw));
            l.b.set(A, v);
        }
        (Op::Tst, _) => {
            let (mode, raw) = match mode {
                Mode::ImmZp => (Mode::Zp, operand[1] as u16),
                Mode::ImmZpx => (Mode::Zpx, operand[1] as u16),
                Mode::ImmAbs => (Mode::Abs, word(1)),
                _ => (Mode::Abx, word(1)),
            };
            let o = l.operand(mode, raw, None);
            let m = l.load(o.addr);
            l.test_bits(c8(operand[0]), m, false);
        }
        (_, Mode::Blk) => {
            let what = [opcode as u16, word(0), word(2), word(4)];
            let what = what.iter().fold(0, |v, w| v << 16 | *w as u64);
            flow = Flow::Syscall { name: BLOCK, args: vec![Val::Const(what, Ty::I64)], next };
        }
        (_, Mode::Imp) => l.implied(op),
        (_, Mode::Imm) => {
            let v = match live {
                Some(v) => l.b.trunc(v, Ty::I8),
                None => c8(raw as u8),
            };
            l.read(op, v);
        }
        (_, Mode::Acc) => {
            let a = l.r8(A);
            let r = l.modify(op, a);
            l.b.set(A, r);
        }
        _ => {
            let kind = access(op, mode);
            let o = l.operand(mode, raw, live);
            // The 65C02 shifts faster if it can.
            let shifts = matches!(op, Op::Asl | Op::Lsr | Op::Rol | Op::Ror) && cpu.family == Family::Cmos;
            if (kind == Access::Read || shifts) && cpu.family != Family::Huc6280 {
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
