//! What came after SSE3 outside the vector registers: bit manipulation, random
//! numbers, XSAVE and the rest.

use super::*;
use crate::helpers::FAULT;

/// Quadword of the XSAVE area where the header starts, and the AVX state.
const HEADER: u32 = 64;
const AVX: u32 = 72;
const TSC_AUX: u64 = 0xc000_0103;

impl Ctx<'_> {
    pub(super) fn extension(&mut self) -> Flow {
        use Op::*;
        match self.i.op {
            Popcnt => {
                let source = self.value(self.i.arg(1));
                let n = self.pure(Code::Popcnt, source, k64(0), 0);
                self.store_first(n);
                let zero = self.b.is_zero(source);
                self.only_flags(&[(ZF_REG, zero)]);
            }
            Tzcnt | Lzcnt => {
                let source = self.value(self.i.arg(1));
                let code = if self.i.op == Tzcnt { Code::Tzcnt } else { Code::Lzcnt };
                let n = self.pure(code, source, k64(0), self.i.width as u32);
                self.store_first(n);
                let none = self.b.is_zero(source);
                let zero = self.b.is_zero(n);
                self.only_flags(&[(CF_REG, none), (ZF_REG, zero)]);
            }
            Movbe => {
                let v = self.value(self.i.arg(1));
                let v = self.swap_bytes(v);
                let p = self.place(self.i.arg(0));
                self.store(p, v);
            }
            Crc32 => {
                let so_far = self.value(self.i.arg(0));
                let source = self.value(self.i.arg(1));
                let bytes = source.ty().bytes();
                let v = self.pure(Code::Crc32, so_far, source, bytes);
                self.store_first(v);
            }
            Adcx | Adox => {
                let flag = if self.i.op == Adcx { CF_REG } else { OF_REG };
                let a = self.value(self.i.arg(0));
                let b = self.value(self.i.arg(1));
                let carry = self.flag(flag);
                let (r, f) = self.b.add_with_carry(a, b, carry);
                self.store_first(r);
                self.set_flag(flag, f.carry);
            }
            Andn => {
                let (a, b) = (self.value(self.i.arg(1)), self.value(self.i.arg(2)));
                let not = self.b.not(a);
                let r = self.b.and(not, b);
                self.store_first(r);
                self.logic_flags(r, Val::i1(false));
            }
            Blsr | Blsmsk | Blsi => {
                let v = self.value(self.i.arg(1));
                let t = v.ty();
                let below = self.b.sub(v, k(1, t));
                let zero = self.b.is_zero(v);
                let (r, carry) = match self.i.op {
                    Blsr => (self.b.and(v, below), zero),
                    Blsmsk => (self.b.xor(v, below), zero),
                    _ => {
                        let negated = self.b.sub(k(0, t), v);
                        (self.b.and(v, negated), self.b.not(zero))
                    }
                };
                self.store_first(r);
                self.logic_flags(r, carry);
            }
            Bextr => {
                let (v, control) = (self.value(self.i.arg(1)), self.value(self.i.arg(2)));
                let r = self.pure(Code::Bextr, v, control, self.i.width as u32);
                let r = self.b.trunc(r, v.ty());
                self.store_first(r);
                let zero = self.b.is_zero(r);
                self.only_flags(&[(ZF_REG, zero)]);
            }
            Bzhi => {
                let (v, index) = (self.value(self.i.arg(1)), self.value(self.i.arg(2)));
                let r = self.pure(Code::Bzhi, v, index, self.i.width as u32);
                let r = self.b.trunc(r, v.ty());
                self.store_first(r);
                let n = self.b.and(index, k(0xff, index.ty()));
                let beyond = self.b.cmp(CmpOp::Ult, k(self.i.width as u64 - 1, n.ty()), n);
                self.logic_flags(r, beyond);
            }
            Pdep | Pext => {
                let (a, b) = (self.value(self.i.arg(1)), self.value(self.i.arg(2)));
                let code = if self.i.op == Pdep { Code::Pdep } else { Code::Pext };
                let r = self.pure(code, a, b, 0);
                self.store_first(r);
            }
            Mulx => {
                let w = self.i.width;
                let a = self.gpr(2, w);
                let b = self.value(self.i.arg(2));
                let (low, high) = self.product(a, b, false);
                let Arg::Reg(second) = self.i.arg(1) else { unreachable!("MULX writes registers") };
                // In this order, so that one register gets the high half.
                self.write_reg(second, low);
                self.store_first(high);
            }
            Rorx | Sarx | Shlx | Shrx => {
                let v = self.value(self.i.arg(1));
                let t = v.ty();
                let count = self.value(self.i.arg(2));
                let count = self.b.zext(count, Ty::I64);
                let count = self.b.and(count, k64(t.bits() as u64 - 1));
                let count = self.b.trunc(count, t);
                let r = match self.i.op {
                    Sarx => self.b.bin(BinOp::AShr, v, count),
                    Shlx => self.b.bin(BinOp::Shl, v, count),
                    Shrx => self.b.bin(BinOp::LShr, v, count),
                    _ => {
                        let back = self.b.sub(k(0, t), count);
                        let back = self.b.and(back, k(t.bits() as u64 - 1, t));
                        let low = self.b.bin(BinOp::LShr, v, count);
                        let high = self.b.bin(BinOp::Shl, v, back);
                        self.b.or(low, high)
                    }
                };
                self.store_first(r);
            }
            Rdrand | Rdseed => {
                let v = self.state(Operation::Random, 0, k64(0), k64(0));
                let v = self.b.trunc(v, ty(self.i.width));
                self.store_first(v);
                self.only_flags(&[(CF_REG, Val::i1(true))]);
            }
            Rdfsbase | Rdgsbase => {
                let base = segment_base(if self.i.op == Rdfsbase { FS } else { GS });
                let v = self.b.reg(base, Ty::I64);
                let Arg::Reg(r) = self.i.arg(0) else { unreachable!("a register") };
                let v = if r.class == RegClass::Gpr(64) { v } else { self.b.trunc(v, Ty::I32) };
                self.write_reg(r, v);
            }
            Wrfsbase | Wrgsbase => {
                let base = segment_base(if self.i.op == Wrfsbase { FS } else { GS });
                let v = self.value(self.i.arg(0));
                let v = self.b.zext(v, Ty::I64);
                self.b.set(base, v);
            }
            Xsave | Xsaveopt | Xsavec | Xsaves => self.xsave(matches!(self.i.op, Xsavec | Xsaves)),
            Xrstor | Xrstors => self.xrstor(),
            // x87, SSE and AVX state are enabled, and stay so.
            Xgetbv => {
                self.set_gpr(0, k(7, Ty::I32));
                self.set_gpr(2, k(0, Ty::I32));
            }
            Xsetbv | Invpcid | Clflushopt | Xabort => {}
            Rdtscp => {
                let v = self.state(Operation::Tsc, 0, k64(0), k64(0));
                self.split_into_edx_eax(v);
                let aux = self.state(Operation::ReadMsr, 0, k64(TSC_AUX), k64(0));
                let aux = self.b.trunc(aux, Ty::I32);
                self.set_gpr(1, aux);
            }
            Clac | Stac => {
                let old = self.b.reg(EFLAGS_REST, Ty::I32);
                let v = if self.i.op == Stac {
                    self.b.or(old, Val::i32(1 << 18))
                } else {
                    self.b.and(old, Val::i32(!(1 << 18)))
                };
                self.b.set(EFLAGS_REST, v);
            }
            // Transactions abort at once, so the fallback path runs.
            Xbegin => {
                let Arg::Rel(fallback) = self.i.arg(0) else { unreachable!("a relative branch") };
                self.set_gpr(0, k(0, Ty::I32));
                return Flow::Jump(CodeAddr::new(fallback, self.i.mode));
            }
            // There is never a transaction to end.
            Xend => {
                let here = self.here();
                return self.trap(FAULT, 13, here);
            }
            Xtest => self.only_flags(&[(ZF_REG, Val::i1(true))]),
            other => unreachable!("{other:?} is not an extension"),
        }
        Flow::Next
    }

    fn store_first(&mut self, v: Val) {
        let dest = self.i.arg(0);
        let bits = self.bits(dest);
        let v = if v.ty().bits() > ty(bits).bits() { self.b.trunc(v, ty(bits)) } else { v };
        let p = self.place(dest);
        self.store(p, v);
    }

    /// Set the given arithmetic flags and clear the others.
    fn only_flags(&mut self, set: &[(RegId, Val)]) {
        for flag in [CF_REG, PF_REG, AF_REG, ZF_REG, SF_REG, OF_REG] {
            let v = set.iter().find(|s| s.0 == flag).map_or(Val::i1(false), |s| s.1);
            self.set_flag(flag, v);
        }
    }

    fn logic_flags(&mut self, r: Val, carry: Val) {
        let zero = self.b.is_zero(r);
        let sign = self.b.is_negative(r);
        self.only_flags(&[(CF_REG, carry), (ZF_REG, zero), (SF_REG, sign)]);
    }

    /// The quadwords of the XSAVE area that hold registers.
    fn xsave_quads(&self) -> impl Iterator<Item = u32> {
        let registers = if self.long() { 16 } else { 8 };
        (0..20 + 2 * registers).chain(AVX..AVX + 2 * registers)
    }

    fn requested(&mut self) -> Val {
        let (low, high) = (self.gpr(0, 32), self.gpr(2, 32));
        let (low, high) = (self.b.zext(low, Ty::I64), self.b.zext(high, Ty::I64));
        let high = self.b.bin(BinOp::Shl, high, k64(32));
        self.b.or(high, low)
    }

    fn xsave(&mut self, compacted: bool) {
        let Arg::Mem(m) = self.i.arg(0) else { unreachable!("XSAVE takes memory") };
        let at = self.address(m);
        let requested = self.requested();
        for n in self.xsave_quads().chain([HEADER]) {
            let at = self.plus(at, 8 * n as u64);
            let written = self.state(Operation::XsaveWrites, n, requested, k64(0));
            let written = self.b.trunc(written, Ty::I1);
            let new = self.state(Operation::Xsave, n, requested, k64(0));
            let old = self.b.load(at, Ty::I64);
            let v = self.b.select(written, new, old);
            self.b.store(at, v);
        }
        if compacted {
            // With AVX the only extension, the compacted layout is the standard
            // one.
            let at = self.plus(at, 8 * (HEADER as u64 + 1));
            let enabled = self.b.and(requested, k64(7));
            let v = self.b.or(enabled, k64(1 << 63));
            self.b.store(at, v);
        }
    }

    fn xrstor(&mut self) {
        let Arg::Mem(m) = self.i.arg(0) else { unreachable!("XRSTOR takes memory") };
        let at = self.address(m);
        let requested = self.requested();
        for n in [HEADER].into_iter().chain(self.xsave_quads()) {
            let at = self.plus(at, 8 * n as u64);
            let v = self.b.load(at, Ty::I64);
            self.state(Operation::Xrstor, n, v, requested);
        }
    }
}
