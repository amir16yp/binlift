//! Arithmetic, logic, data movement and strings.

use super::*;
use crate::helpers::{FAULT, IN, OUT};

impl Ctx<'_> {
    /// Every instruction outside the SIMD and x87 sets.
    pub(super) fn integer(&mut self) -> Flow {
        use Op::*;
        match self.i.op {
            Add | Or | Adc | Sbb | And | Sub | Xor | Cmp | Test => self.alu(),
            Inc | Dec => {
                let p = self.place(self.i.arg(0));
                let bits = self.bits(self.i.arg(0));
                let a = self.load(p, bits);
                let one = k(1, a.ty());
                let (r, f) = if self.i.op == Inc {
                    self.b.add_with_carry(a, one, Val::i1(false))
                } else {
                    self.b.sub_with_flags(a, one)
                };
                self.store(p, r);
                self.set_flag(OF_REG, f.overflow);
                self.adjust_flag(a, one, r);
                self.result_flags(r);
            }
            Neg => {
                let p = self.place(self.i.arg(0));
                let bits = self.bits(self.i.arg(0));
                let a = self.load(p, bits);
                let zero = k(0, a.ty());
                let (r, f) = self.b.sub_with_flags(zero, a);
                self.store(p, r);
                let carry = self.b.not(f.carry);
                self.set_flag(CF_REG, carry);
                self.set_flag(OF_REG, f.overflow);
                self.adjust_flag(zero, a, r);
                self.result_flags(r);
            }
            Not => {
                let p = self.place(self.i.arg(0));
                let bits = self.bits(self.i.arg(0));
                let a = self.load(p, bits);
                let r = self.b.not(a);
                self.store(p, r);
            }
            Rol | Ror | Rcl | Rcr | Shl | Shr | Sar => self.shift(),
            Shld | Shrd => self.shift_double(),
            Mul => self.multiply(false),
            Imul if !self.i.has_arg(1) => self.multiply(true),
            Imul => self.multiply_truncating(),
            Div => return self.divide(false),
            Idiv => return self.divide(true),
            Mov => {
                let (to, from) = (self.i.arg(0), self.i.arg(1));
                match (to, from) {
                    (Arg::Reg(Reg { class: RegClass::Seg, num }), _) => {
                        let v = self.value(from);
                        let v = self.b.trunc(v, Ty::I16);
                        self.load_segment(num, v);
                    }
                    (_, Arg::Reg(Reg { class: RegClass::Seg, .. })) => {
                        let p = self.place(to);
                        let mut v = self.value(from);
                        // A register takes the selector zero-extended.
                        if matches!(to, Arg::Reg(_)) {
                            v = self.b.zext(v, ty(self.i.width));
                        }
                        self.store(p, v);
                    }
                    _ => {
                        let p = self.place(to);
                        let v = self.value(from);
                        self.store(p, v);
                    }
                }
            }
            Movzx | Movsx | Movsxd => {
                let v = self.value(self.i.arg(1));
                let cast = if self.i.op == Movzx { CastOp::ZExt } else { CastOp::SExt };
                let to = ty(self.i.width);
                let v = if v.ty().bits() > to.bits() { self.b.trunc(v, to) } else { self.b.cast(cast, v, to) };
                let p = self.place(self.i.arg(0));
                self.store(p, v);
            }
            Xchg => {
                let (x, y) = (self.i.arg(0), self.i.arg(1));
                let (p, q) = (self.place(x), self.place(y));
                let bits = self.bits(x);
                let (a, b) = (self.load(p, bits), self.load(q, bits));
                self.store(p, b);
                self.store(q, a);
            }
            Lea => {
                let Arg::Mem(m) = self.i.arg(1) else { unreachable!("LEA takes memory") };
                let v = self.offset(m);
                let to = ty(self.i.width);
                let v = if v.ty().bits() > to.bits() { self.b.trunc(v, to) } else { self.b.zext(v, to) };
                let p = self.place(self.i.arg(0));
                self.store(p, v);
            }
            Cbw => {
                let w = self.i.width;
                let v = self.gpr(0, w / 2);
                let v = self.b.sext(v, ty(w));
                self.set_gpr(0, v);
            }
            Cwd => {
                let w = self.i.width;
                let v = self.gpr(0, w);
                let v = self.b.bin(BinOp::AShr, v, k(w as u64 - 1, ty(w)));
                self.set_gpr(2, v);
            }
            Xlat => {
                let al = self.gpr(0, 8);
                let t = ty(self.i.addr_size);
                let al = self.b.zext(al, t);
                let bx = self.gpr(3, self.i.addr_size);
                let off = self.b.add(bx, al);
                let at = self.linear(self.i.seg.unwrap_or(DS), off);
                let v = self.b.load(at, Ty::I8);
                self.set_gpr(0, v);
            }
            Cmc => {
                let c = self.flag(CF_REG);
                let c = self.b.not(c);
                self.set_flag(CF_REG, c);
            }
            Clc | Stc => self.set_flag(CF_REG, Val::i1(self.i.op == Stc)),
            Cld | Std => self.set_flag(DF_REG, Val::i1(self.i.op == Std)),
            Cli | Sti => self.b.set(IF_REG, k((self.i.op == Sti) as u64, Ty::I8)),
            Setcc => {
                let v = self.condition(self.i.cc);
                let v = self.b.zext(v, Ty::I8);
                let p = self.place(self.i.arg(0));
                self.store(p, v);
            }
            Cmovcc => {
                let take = self.condition(self.i.cc);
                let w = self.i.width;
                // The source is read, and a 32-bit destination cleared above,
                // whether or not the move happens.
                let new = self.value(self.i.arg(1));
                let p = self.place(self.i.arg(0));
                let old = self.load(p, w);
                let v = self.b.select(take, new, old);
                self.store(p, v);
            }
            Bt | Bts | Btr | Btc => self.bit_test(),
            Bsf | Bsr => self.bit_scan(),
            Bswap => {
                let Arg::Reg(r) = self.i.arg(0) else { unreachable!("BSWAP takes a register") };
                let v = self.read_reg(r);
                // Undefined for 16 bits; hardware clears the register.
                let out = if v.ty() == Ty::I16 { k(0, Ty::I16) } else { self.swap_bytes(v) };
                self.write_reg(r, out);
            }
            Xadd => {
                let (x, y) = (self.i.arg(0), self.i.arg(1));
                let (p, q) = (self.place(x), self.place(y));
                let bits = self.bits(x);
                let (a, b) = (self.load(p, bits), self.load(q, bits));
                let (r, f) = self.b.add_with_carry(a, b, Val::i1(false));
                // In this order, so that XADD with one register doubles it.
                self.store(q, a);
                self.store(p, r);
                self.set_flag(CF_REG, f.carry);
                self.set_flag(OF_REG, f.overflow);
                self.adjust_flag(a, b, r);
                self.result_flags(r);
            }
            Cmpxchg => self.compare_exchange(),
            Cmpxchg8b => self.compare_exchange_wide(),
            Movnti => {
                let p = self.place(self.i.arg(0));
                let v = self.value(self.i.arg(1));
                self.store(p, v);
            }
            Daa | Das => self.decimal_adjust(),
            Aaa | Aas => self.ascii_adjust(),
            Aam => {
                let Arg::Imm(n, _) = self.i.arg(0) else { unreachable!("AAM takes an immediate") };
                if n == 0 {
                    let here = self.here();
                    return self.trap(FAULT, 0, here);
                }
                let al = self.gpr(0, 8);
                let n = k(n, Ty::I8);
                let high = self.b.bin(BinOp::UDiv, al, n);
                let low = self.b.bin(BinOp::URem, al, n);
                self.set_ax(high, low);
                self.result_flags(low);
            }
            Aad => {
                let n = self.value(self.i.arg(0));
                let al = self.gpr(0, 8);
                let ax = self.gpr(0, 16);
                let ah = self.b.bin(BinOp::LShr, ax, k(8, Ty::I16));
                let ah = self.b.trunc(ah, Ty::I8);
                let product = self.b.bin(BinOp::Mul, ah, n);
                let low = self.b.add(al, product);
                self.set_ax(k(0, Ty::I8), low);
                self.result_flags(low);
            }
            Salc => {
                let c = self.flag(CF_REG);
                let v = self.b.sext(c, Ty::I8);
                self.set_gpr(0, v);
            }
            Sahf => {
                let ax = self.gpr(0, 16);
                for (r, bit) in FLAG_BITS.into_iter().take(5) {
                    let f = self.b.bit(ax, 8 + bit);
                    self.set_flag(r, f);
                }
            }
            Lahf => {
                let flags = self.eflags();
                let low = self.b.and(flags, Val::i32(0xd5));
                let low = self.b.or(low, Val::i32(2));
                let low = self.b.trunc(low, Ty::I8);
                self.write_reg(Reg { class: RegClass::High, num: 0 }, low);
            }
            Arpl => {
                let p = self.place(self.i.arg(0));
                let dest = self.load(p, 16);
                let source = self.value(self.i.arg(1));
                let (a, b) = (self.b.and(dest, k(3, Ty::I16)), self.b.and(source, k(3, Ty::I16)));
                let raise = self.b.cmp(CmpOp::Ult, a, b);
                let cleared = self.b.and(dest, k(!3, Ty::I16));
                let raised = self.b.or(cleared, b);
                let v = self.b.select(raise, raised, dest);
                self.store(p, v);
                self.set_flag(ZF_REG, raise);
            }
            Bound => {
                let index = self.value(self.i.arg(0));
                let Arg::Mem(m) = self.i.arg(1) else { unreachable!("BOUND takes memory") };
                let at = self.address(m);
                let lower = self.b.load(at, index.ty());
                let above = self.plus(at, index.ty().bytes() as u64);
                let upper = self.b.load(above, index.ty());
                let below = self.b.cmp(CmpOp::Slt, index, lower);
                let over = self.b.cmp(CmpOp::Slt, upper, index);
                let out = self.b.or(below, over);
                let here = self.here();
                return self.trap_if(out, FAULT, 5, here);
            }
            Movs | Cmps | Stos | Lods | Scas | Ins | Outs => return self.string(),
            In => {
                let w = self.i.width.min(32);
                let w = if self.bits(self.i.arg(0)) == 8 { 8 } else { w };
                let port = self.port(self.i.arg(1));
                let v = self.input(port, w);
                let p = self.place(self.i.arg(0));
                self.store(p, v);
            }
            Out => {
                let port = self.port(self.i.arg(0));
                let v = self.value(self.i.arg(1));
                self.output(port, v);
            }
            Popcnt | Tzcnt | Lzcnt | Movbe | Crc32 | Adcx | Adox | Andn | Bextr | Blsi | Blsmsk | Blsr | Bzhi
            | Mulx | Pdep | Pext | Rorx | Sarx | Shlx | Shrx | Rdrand | Rdseed | Rdfsbase | Rdgsbase | Wrfsbase
            | Wrgsbase | Xsave | Xrstor | Xsaveopt | Xsavec | Xsaves | Xrstors | Xgetbv | Xsetbv | Rdtscp | Clac
            | Stac | Clflushopt | Invpcid | Xbegin | Xabort | Xend | Xtest => return self.extension(),
            _ => return self.control(),
        }
        Flow::Next
    }

    pub(super) fn swap_bytes(&mut self, v: Val) -> Val {
        let t = v.ty();
        (0..t.bytes()).fold(k(0, t), |out, n| {
            let byte = self.b.bin(BinOp::LShr, v, k(8 * n as u64, t));
            let byte = self.b.and(byte, k(0xff, t));
            let to = 8 * (t.bytes() - 1 - n) as u64;
            let byte = self.b.bin(BinOp::Shl, byte, k(to, t));
            self.b.or(out, byte)
        })
    }

    fn alu(&mut self) {
        let (x, y) = (self.i.arg(0), self.i.arg(1));
        let bits = self.bits(x);
        let p = self.place(x);
        let a = self.load(p, bits);
        let b = self.value(y);
        let op = self.i.op;
        let (r, flags) = match op {
            Op::Add => {
                let (r, f) = self.b.add_with_carry(a, b, Val::i1(false));
                (r, Some((f.carry, f.overflow)))
            }
            Op::Adc => {
                let c = self.flag(CF_REG);
                let (r, f) = self.b.add_with_carry(a, b, c);
                (r, Some((f.carry, f.overflow)))
            }
            Op::Sub | Op::Cmp => {
                let (r, f) = self.b.sub_with_flags(a, b);
                (r, Some((self.b.not(f.carry), f.overflow)))
            }
            Op::Sbb => {
                let c = self.flag(CF_REG);
                let (nb, nc) = (self.b.not(b), self.b.not(c));
                let (r, f) = self.b.add_with_carry(a, nb, nc);
                (r, Some((self.b.not(f.carry), f.overflow)))
            }
            Op::Or => (self.b.or(a, b), None),
            Op::Xor if x == y => (k(0, a.ty()), None),
            Op::Xor => (self.b.xor(a, b), None),
            _ => (self.b.and(a, b), None),
        };
        if !matches!(op, Op::Cmp | Op::Test) {
            self.store(p, r);
        }
        match flags {
            Some((carry, overflow)) => {
                self.set_flag(CF_REG, carry);
                self.set_flag(OF_REG, overflow);
                self.adjust_flag(a, b, r);
            }
            None => {
                self.set_flag(CF_REG, Val::i1(false));
                self.set_flag(OF_REG, Val::i1(false));
                self.set_flag(AF_REG, Val::i1(false));
            }
        }
        self.result_flags(r);
    }

    /// The shift count, masked as the hardware does, in 64 bits.
    fn count(&mut self, a: Arg, bits: u8) -> Val {
        let v = self.value(a);
        let v = self.b.zext(v, Ty::I64);
        // The 8086 does not mask; no program means a count above 31 there.
        self.b.and(v, k64(if bits == 64 { 63 } else { 31 }))
    }

    /// Bit `n` of a 64-bit value; `n` is taken modulo 64.
    fn bit_at(&mut self, v: Val, n: Val) -> Val {
        let n = self.b.and(n, k64(63));
        let v = self.b.bin(BinOp::LShr, v, n);
        self.b.trunc(v, Ty::I1)
    }

    fn shift(&mut self) {
        use BinOp::{AShr, LShr, Shl};
        let target = self.i.arg(0);
        let bits = self.bits(target);
        let w = bits as u64;
        let p = self.place(target);
        let v = self.load(p, bits);
        let count = self.count(self.i.arg(1), bits);
        let unchanged = self.b.cmp(CmpOp::Eq, count, k64(0));
        let op = self.i.op;
        let x = if op == Op::Sar { self.b.sext(v, Ty::I64) } else { self.b.zext(v, Ty::I64) };
        let one_less = self.b.sub(count, k64(1));
        match op {
            Op::Shl | Op::Shr | Op::Sar => {
                let by = match op {
                    Op::Shl => Shl,
                    Op::Shr => LShr,
                    _ => AShr,
                };
                let wide = self.b.bin(by, x, count);
                let r = self.b.trunc(wide, ty(bits));
                let (carry, overflow) = match op {
                    Op::Shl => {
                        let from = self.b.sub(k64(w), count);
                        let inside = self.b.cmp(CmpOp::Ule, count, k64(w));
                        let c = self.bit_at(x, from);
                        let c = self.b.and(c, inside);
                        let top = self.msb(r);
                        (c, self.b.xor(top, c))
                    }
                    Op::Shr => (self.bit_at(x, one_less), self.msb(v)),
                    _ => (self.bit_at(x, one_less), Val::i1(false)),
                };
                self.store(p, r);
                self.set_unless(unchanged, CF_REG, carry);
                self.set_unless(unchanged, OF_REG, overflow);
                let z = self.b.is_zero(r);
                let s = self.b.is_negative(r);
                let parity = self.parity(r);
                self.set_unless(unchanged, ZF_REG, z);
                self.set_unless(unchanged, SF_REG, s);
                self.set_unless(unchanged, PF_REG, parity);
            }
            Op::Rol | Op::Ror => {
                let m = self.b.and(count, k64(w - 1));
                let other = self.b.sub(k64(w), m);
                let other = self.b.and(other, k64(63));
                let (near, far) = if op == Op::Rol { (Shl, LShr) } else { (LShr, Shl) };
                let a = self.b.bin(near, x, m);
                let b = self.b.bin(far, x, other);
                let r = self.b.or(a, b);
                let r = self.b.trunc(r, ty(bits));
                self.store(p, r);
                let top = self.msb(r);
                let (carry, overflow) = if op == Op::Rol {
                    let low = self.b.trunc(r, Ty::I1);
                    (low, self.b.xor(top, low))
                } else {
                    let next = self.b.bit(r, bits as u32 - 2);
                    (top, self.b.xor(top, next))
                };
                self.set_unless(unchanged, CF_REG, carry);
                self.set_unless(unchanged, OF_REG, overflow);
            }
            _ => {
                // Rotate through carry: w + 1 bits.
                let m = if bits < 32 { self.b.bin(BinOp::URem, count, k64(w + 1)) } else { count };
                let none = self.b.cmp(CmpOp::Eq, m, k64(0));
                let old = self.flag(CF_REG);
                let c = self.b.zext(old, Ty::I64);
                let rest = self.b.sub(k64(w), m);
                let rest = self.b.and(rest, k64(63));
                let below = self.b.sub(m, k64(1));
                let below = self.b.and(below, k64(63));
                let (r, carry) = if op == Op::Rcl {
                    let high = self.b.bin(Shl, x, m);
                    let c = self.b.bin(Shl, c, below);
                    let low = self.b.bin(LShr, x, rest);
                    let low = self.b.bin(LShr, low, k64(1));
                    let r = self.b.or(high, c);
                    (self.b.or(r, low), self.bit_at(x, rest))
                } else {
                    let low = self.b.bin(LShr, x, m);
                    let c = self.b.bin(Shl, c, rest);
                    let high = self.b.bin(Shl, x, rest);
                    let high = self.b.bin(Shl, high, k64(1));
                    let r = self.b.or(low, c);
                    (self.b.or(r, high), self.bit_at(x, below))
                };
                let r = self.b.select(none, x, r);
                let r = self.b.trunc(r, ty(bits));
                self.store(p, r);
                let top = self.msb(r);
                let overflow = if op == Op::Rcl {
                    self.b.xor(top, carry)
                } else {
                    let next = self.b.bit(r, bits as u32 - 2);
                    self.b.xor(top, next)
                };
                self.set_unless(none, CF_REG, carry);
                self.set_unless(none, OF_REG, overflow);
            }
        }
    }

    fn shift_double(&mut self) {
        let target = self.i.arg(0);
        let bits = self.bits(target);
        let w = bits as u64;
        let p = self.place(target);
        let d = self.load(p, bits);
        let s = self.value(self.i.arg(1));
        let count = self.count(self.i.arg(2), bits);
        let unchanged = self.b.cmp(CmpOp::Eq, count, k64(0));
        let (x, y) = (self.b.zext(d, Ty::I64), self.b.zext(s, Ty::I64));
        let other = self.b.sub(k64(w), count);
        let other = self.b.and(other, k64(63));
        let left = self.i.op == Op::Shld;
        let (near, far) = if left { (BinOp::Shl, BinOp::LShr) } else { (BinOp::LShr, BinOp::Shl) };
        let a = self.b.bin(near, x, count);
        let b = self.b.bin(far, y, other);
        let r = self.b.or(a, b);
        let r = self.b.select(unchanged, x, r);
        let r = self.b.trunc(r, ty(bits));
        let from = if left { other } else { self.b.sub(count, k64(1)) };
        let carry = self.bit_at(x, from);
        self.store(p, r);
        let (before, after) = (self.msb(d), self.msb(r));
        let overflow = self.b.xor(before, after);
        self.set_unless(unchanged, CF_REG, carry);
        self.set_unless(unchanged, OF_REG, overflow);
        let z = self.b.is_zero(r);
        let sign = self.b.is_negative(r);
        let parity = self.parity(r);
        self.set_unless(unchanged, ZF_REG, z);
        self.set_unless(unchanged, SF_REG, sign);
        self.set_unless(unchanged, PF_REG, parity);
    }

    fn set_ax(&mut self, ah: Val, al: Val) {
        let (h, l) = (self.b.zext(ah, Ty::I16), self.b.zext(al, Ty::I16));
        let h = self.b.bin(BinOp::Shl, h, k(8, Ty::I16));
        let v = self.b.or(h, l);
        self.set_gpr(0, v);
    }

    /// The low and high half of a double-width product.
    pub(super) fn product(&mut self, a: Val, b: Val, signed: bool) -> (Val, Val) {
        let t = a.ty();
        if t == Ty::I64 {
            let low = self.b.bin(BinOp::Mul, a, b);
            let code = if signed { Code::SMulHi } else { Code::UMulHi };
            let high = self.pure3(code, a, b, k64(0));
            return (low, high);
        }
        let cast = if signed { CastOp::SExt } else { CastOp::ZExt };
        let (a, b) = (self.b.cast(cast, a, Ty::I64), self.b.cast(cast, b, Ty::I64));
        let full = self.b.bin(BinOp::Mul, a, b);
        let high = self.b.bin(BinOp::LShr, full, k64(t.bits() as u64));
        (self.b.trunc(full, t), self.b.trunc(high, t))
    }

    /// Whether a product does not fit in its low half.
    fn product_overflows(&mut self, low: Val, high: Val, signed: bool) -> Val {
        let extension = if signed {
            self.b.bin(BinOp::AShr, low, k(low.ty().bits() as u64 - 1, low.ty()))
        } else {
            k(0, low.ty())
        };
        self.b.cmp(CmpOp::Ne, high, extension)
    }

    fn multiply(&mut self, signed: bool) {
        let source = self.i.arg(0);
        let bits = self.bits(source);
        let b = self.value(source);
        let a = self.gpr(0, bits);
        let (low, high) = self.product(a, b, signed);
        if bits == 8 {
            self.set_ax(high, low);
        } else {
            self.set_gpr(0, low);
            self.set_gpr(2, high);
        }
        let over = self.product_overflows(low, high, signed);
        self.set_flag(CF_REG, over);
        self.set_flag(OF_REG, over);
    }

    /// The two and three operand forms of `IMUL`.
    fn multiply_truncating(&mut self) {
        let dest = self.i.arg(0);
        let a = self.value(self.i.arg(1));
        let b = if self.i.has_arg(2) { self.value(self.i.arg(2)) } else { self.value(dest) };
        let (low, high) = self.product(a, b, true);
        let p = self.place(dest);
        self.store(p, low);
        let over = self.product_overflows(low, high, true);
        self.set_flag(CF_REG, over);
        self.set_flag(OF_REG, over);
    }

    /// `DIV` and `IDIV`. A fault leaves the registers alone and traps.
    fn divide(&mut self, signed: bool) -> Flow {
        let source = self.i.arg(0);
        let bits = self.bits(source);
        let divisor = self.value(source);
        let t = ty(bits);
        let zero = self.b.is_zero(divisor);
        let (fault, quotient, remainder) = if bits == 64 {
            let (low, high) = (self.gpr(0, 64), self.gpr(2, 64));
            let fault = if signed {
                let f = self.pure3(Code::SDivFault, low, divisor, high);
                self.b.trunc(f, Ty::I1)
            } else {
                let over = self.b.cmp(CmpOp::Ule, divisor, high);
                self.b.or(zero, over)
            };
            // Divide something harmless when faulting.
            let (d, h) = (self.b.select(fault, k64(1), divisor), self.b.select(fault, k64(0), high));
            let (q, r) = if signed { (Code::SDivQ, Code::SDivR) } else { (Code::UDivQ, Code::UDivR) };
            (fault, self.pure3(q, low, d, h), self.pure3(r, low, d, h))
        } else {
            let dividend = if bits == 8 {
                let ax = self.gpr(0, 16);
                let cast = if signed { CastOp::SExt } else { CastOp::ZExt };
                self.b.cast(cast, ax, Ty::I64)
            } else {
                let (low, high) = (self.gpr(0, bits), self.gpr(2, bits));
                let (low, high) = (self.b.zext(low, Ty::I64), self.b.zext(high, Ty::I64));
                let high = self.b.bin(BinOp::Shl, high, k64(bits as u64));
                let joined = self.b.or(high, low);
                if signed && bits == 16 {
                    let half = self.b.trunc(joined, Ty::I32);
                    self.b.sext(half, Ty::I64)
                } else {
                    joined
                }
            };
            let cast = if signed { CastOp::SExt } else { CastOp::ZExt };
            let d = self.b.cast(cast, divisor, Ty::I64);
            let mut bad = zero;
            if signed {
                // The one quotient that does not exist.
                let least = self.b.cmp(CmpOp::Eq, dividend, k64(1 << 63));
                let minus = self.b.cmp(CmpOp::Eq, d, k64(u64::MAX));
                let both = self.b.and(least, minus);
                bad = self.b.or(bad, both);
            }
            let d = self.b.select(bad, k64(1), d);
            let (div, rem) = if signed { (BinOp::SDiv, BinOp::SRem) } else { (BinOp::UDiv, BinOp::URem) };
            let q = self.b.bin(div, dividend, d);
            let r = self.b.bin(rem, dividend, d);
            let narrow = self.b.trunc(q, t);
            let back = self.b.cast(cast, narrow, Ty::I64);
            let over = self.b.cmp(CmpOp::Ne, back, q);
            let fault = self.b.or(bad, over);
            (fault, narrow, self.b.trunc(r, t))
        };
        if bits == 8 {
            let old = self.gpr(0, 16);
            let (r, q) = (self.b.zext(remainder, Ty::I16), self.b.zext(quotient, Ty::I16));
            let r = self.b.bin(BinOp::Shl, r, k(8, Ty::I16));
            let new = self.b.or(r, q);
            let v = self.b.select(fault, old, new);
            self.set_gpr(0, v);
        } else {
            for (n, new) in [(0, quotient), (2, remainder)] {
                let old = self.b.reg(state::gpr(n), Ty::I64);
                let new = match new.ty() {
                    Ty::I64 => new,
                    Ty::I32 => self.b.zext(new, Ty::I64),
                    _ => {
                        let kept = self.b.and(old, k64(!0xffff));
                        let new = self.b.zext(new, Ty::I64);
                        self.b.or(kept, new)
                    }
                };
                let v = self.b.select(fault, old, new);
                self.b.set(state::gpr(n), v);
            }
        }
        let here = self.here();
        self.trap_if(fault, FAULT, 0, here)
    }

    fn bit_test(&mut self) {
        let (target, source) = (self.i.arg(0), self.i.arg(1));
        let bits = self.bits(target);
        let t = ty(bits);
        let index = self.value(source);
        let index = if index.ty().bits() > t.bits() { self.b.trunc(index, t) } else { self.b.zext(index, t) };
        let p = match (target, source) {
            // A register index reaches beyond the operand, in both directions.
            (Arg::Mem(m), Arg::Reg(_)) => {
                let element = bits.trailing_zeros() as u64;
                let n = self.b.bin(BinOp::AShr, index, k(element, t));
                let a = ty(self.i.addr_size);
                let n = if n.ty().bits() > a.bits() { self.b.trunc(n, a) } else { self.b.sext(n, a) };
                let n = self.b.bin(BinOp::Shl, n, k(element - 3, a));
                let off = self.offset(m);
                let off = self.b.add(off, n);
                Place::Mem(self.linear(m.seg, off))
            }
            _ => self.place(target),
        };
        let v = self.load(p, bits);
        let n = self.b.and(index, k(bits as u64 - 1, t));
        let shifted = self.b.bin(BinOp::LShr, v, n);
        let carry = self.b.trunc(shifted, Ty::I1);
        let mask = self.b.bin(BinOp::Shl, k(1, t), n);
        let new = match self.i.op {
            Op::Bts => Some(self.b.or(v, mask)),
            Op::Btr => {
                let keep = self.b.not(mask);
                Some(self.b.and(v, keep))
            }
            Op::Btc => Some(self.b.xor(v, mask)),
            _ => None,
        };
        if let Some(new) = new {
            self.store(p, new);
        }
        self.set_flag(CF_REG, carry);
    }

    fn bit_scan(&mut self) {
        let dest = self.i.arg(0);
        let source = self.value(self.i.arg(1));
        let zero = self.b.is_zero(source);
        let code = if self.i.op == Op::Bsf { Code::Bsf } else { Code::Bsr };
        let n = self.pure3(code, source, k64(0), k64(0));
        // With no bit set the destination keeps its value, all of it.
        let Arg::Reg(r) = dest else { unreachable!("the destination is a register") };
        let old = self.b.reg(state::gpr(r.num), Ty::I64);
        let new = match source.ty() {
            Ty::I16 => {
                let kept = self.b.and(old, k64(!0xffff));
                self.b.or(kept, n)
            }
            _ => n,
        };
        let v = self.b.select(zero, old, new);
        self.b.set(state::gpr(r.num), v);
        self.set_flag(ZF_REG, zero);
    }

    fn compare_exchange(&mut self) {
        let (x, y) = (self.i.arg(0), self.i.arg(1));
        let bits = self.bits(x);
        let p = self.place(x);
        let current = self.load(p, bits);
        let new = self.value(y);
        let expected = self.gpr(0, bits);
        let (r, f) = self.b.sub_with_flags(expected, current);
        let equal = self.b.is_zero(r);
        // Registers are only written on the side that changes them.
        let old_accumulator = self.b.reg(state::gpr(0), Ty::I64);
        match p {
            Place::Reg(reg) => {
                let old = self.b.reg(state::gpr(reg.num), Ty::I64);
                self.write_reg(reg, new);
                let written = self.b.reg(state::gpr(reg.num), Ty::I64);
                let v = self.b.select(equal, written, old);
                self.b.set(state::gpr(reg.num), v);
            }
            Place::Mem(_) => {
                let v = self.b.select(equal, new, current);
                self.store(p, v);
            }
        }
        let before = self.b.reg(state::gpr(0), Ty::I64);
        self.set_gpr(0, current);
        let loaded = self.b.reg(state::gpr(0), Ty::I64);
        // If the destination is the accumulator, it was written above.
        let unchanged = if matches!(p, Place::Reg(r) if r.num == 0) { before } else { old_accumulator };
        let v = self.b.select(equal, unchanged, loaded);
        self.b.set(state::gpr(0), v);
        let carry = self.b.not(f.carry);
        self.set_flag(CF_REG, carry);
        self.set_flag(OF_REG, f.overflow);
        self.adjust_flag(expected, current, r);
        self.result_flags(r);
    }

    /// `CMPXCHG8B` and `CMPXCHG16B`.
    fn compare_exchange_wide(&mut self) {
        let Arg::Mem(m) = self.i.arg(0) else { unreachable!("CMPXCHG8B takes memory") };
        let half: u8 = if self.i.width == 64 { 64 } else { 32 };
        let at = self.address(m);
        let above = self.plus(at, half as u64 / 8);
        let (low, high) = (self.b.load(at, ty(half)), self.b.load(above, ty(half)));
        let (a, d) = (self.gpr(0, half), self.gpr(2, half));
        let (b, c) = (self.gpr(3, half), self.gpr(1, half));
        let x = self.b.xor(low, a);
        let y = self.b.xor(high, d);
        let differences = self.b.or(x, y);
        let equal = self.b.is_zero(differences);
        let new_low = self.b.select(equal, b, low);
        let new_high = self.b.select(equal, c, high);
        self.b.store(at, new_low);
        self.b.store(above, new_high);
        for (n, v) in [(0, low), (2, high)] {
            let old = self.b.reg(state::gpr(n), Ty::I64);
            let v = self.b.zext(v, Ty::I64);
            let v = self.b.select(equal, old, v);
            self.b.set(state::gpr(n), v);
        }
        self.set_flag(ZF_REG, equal);
    }

    fn decimal_adjust(&mut self) {
        let subtract = self.i.op == Op::Das;
        let al = self.gpr(0, 8);
        let (af, cf) = (self.flag(AF_REG), self.flag(CF_REG));
        let low = self.b.and(al, k(0xf, Ty::I8));
        let big = self.b.cmp(CmpOp::Ult, k(9, Ty::I8), low);
        let adjust_low = self.b.or(big, af);
        let high = self.b.cmp(CmpOp::Ult, k(0x99, Ty::I8), al);
        let adjust_high = self.b.or(high, cf);
        let six = self.b.select(adjust_low, k(6, Ty::I8), k(0, Ty::I8));
        let sixty = self.b.select(adjust_high, k(0x60, Ty::I8), k(0, Ty::I8));
        let total = self.b.add(six, sixty);
        let r = if subtract { self.b.sub(al, total) } else { self.b.add(al, total) };
        let mut carry = adjust_high;
        if subtract {
            // Borrowing for the low digit also shows.
            let small = self.b.cmp(CmpOp::Ult, al, k(6, Ty::I8));
            let borrow = self.b.and(adjust_low, small);
            carry = self.b.or(carry, borrow);
        }
        self.set_gpr(0, r);
        self.set_flag(AF_REG, adjust_low);
        self.set_flag(CF_REG, carry);
        self.result_flags(r);
    }

    fn ascii_adjust(&mut self) {
        let ax = self.gpr(0, 16);
        let af = self.flag(AF_REG);
        let low = self.b.and(ax, k(0xf, Ty::I16));
        let big = self.b.cmp(CmpOp::Ult, k(9, Ty::I16), low);
        let adjust = self.b.or(big, af);
        let delta = k(0x106, Ty::I16);
        let adjusted = if self.i.op == Op::Aaa { self.b.add(ax, delta) } else { self.b.sub(ax, delta) };
        let v = self.b.select(adjust, adjusted, ax);
        let v = self.b.and(v, k(0xff0f, Ty::I16));
        self.set_gpr(0, v);
        self.set_flag(AF_REG, adjust);
        self.set_flag(CF_REG, adjust);
    }

    fn port(&mut self, a: Arg) -> Val {
        let v = self.value(a);
        self.b.zext(v, Ty::I32)
    }

    fn input(&mut self, port: Val, bits: u8) -> Val {
        let v = self.b.intrinsic_val(IN, vec![port, Val::i32(bits as u32 / 8)], Ty::I64);
        self.b.trunc(v, ty(bits))
    }

    fn output(&mut self, port: Val, v: Val) {
        let bytes = v.ty().bytes();
        let v = self.b.zext(v, Ty::I64);
        self.b.intrinsic_val(OUT, vec![port, Val::i32(bytes), v], Ty::I64);
    }

    /// A string instruction does one element; with `REP` it runs again until
    /// the count is used up.
    fn string(&mut self) -> Flow {
        let width = self.i.width;
        let asize = self.i.addr_size;
        let a = ty(asize);
        let repeat = self.i.rep;
        if repeat.is_some() {
            let count = self.gpr(1, asize);
            let any = self.b.cmp(CmpOp::Ne, count, k(0, a));
            self.when(any);
        }
        let size = (width / 8) as u64;
        let down = self.flag(DF_REG);
        let step = self.b.select(down, k(size.wrapping_neg(), a), k(size, a));
        let op = self.i.op;
        let source_segment = self.i.seg.unwrap_or(DS);
        let mut used = Vec::new();
        let mut at = |c: &mut Ctx, index: u8, seg: u8| {
            let off = c.gpr(index, asize);
            used.push((index, off));
            c.linear(seg, off)
        };
        match op {
            Op::Movs => {
                let from = at(self, 6, source_segment);
                let to = at(self, 7, ES);
                let v = self.b.load(from, ty(width));
                self.b.store(to, v);
            }
            Op::Cmps | Op::Scas => {
                let left = if op == Op::Cmps {
                    let from = at(self, 6, source_segment);
                    self.b.load(from, ty(width))
                } else {
                    self.gpr(0, width)
                };
                let from = at(self, 7, ES);
                let right = self.b.load(from, ty(width));
                let (r, f) = self.b.sub_with_flags(left, right);
                let carry = self.b.not(f.carry);
                self.set_flag(CF_REG, carry);
                self.set_flag(OF_REG, f.overflow);
                self.adjust_flag(left, right, r);
                self.result_flags(r);
            }
            Op::Stos => {
                let to = at(self, 7, ES);
                let v = self.gpr(0, width);
                self.b.store(to, v);
            }
            Op::Lods => {
                let from = at(self, 6, source_segment);
                let v = self.b.load(from, ty(width));
                self.set_gpr(0, v);
            }
            Op::Ins => {
                let port = self.gpr(2, 16);
                let port = self.b.zext(port, Ty::I32);
                let to = at(self, 7, ES);
                let v = self.input(port, width);
                self.b.store(to, v);
            }
            _ => {
                let port = self.gpr(2, 16);
                let port = self.b.zext(port, Ty::I32);
                let from = at(self, 6, source_segment);
                let v = self.b.load(from, ty(width));
                self.output(port, v);
            }
        }
        for (index, old) in used {
            let new = self.b.add(old, step);
            self.set_gpr(index, new);
        }
        let Some(prefix) = repeat else { return Flow::Next };
        let count = self.gpr(1, asize);
        let count = self.b.sub(count, k(1, a));
        self.set_gpr(1, count);
        if !matches!(op, Op::Cmps | Op::Scas) {
            return Flow::Jump(self.here());
        }
        // REPE goes on while equal, REPNE while not.
        let zf = self.flag(ZF_REG);
        let again = if prefix == 0xf3 { zf } else { self.b.not(zf) };
        let target = self.b.select(again, k64(self.i.addr), k64(self.i.next()));
        let mode = k(self.i.mode as u64, Ty::I8);
        Flow::Indirect { target, mode, known: vec![self.here(), self.after()] }
    }
}
