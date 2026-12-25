//! Semantics: decoded instruction to IR. This module has the parts every
//! instruction uses: operands, addresses, the stack and the flags.

mod control;
mod extensions;
mod integer;
mod simd;
mod system;
mod x87;

use crate::helpers::system::Operation;
use crate::helpers::vector::Code;
use crate::helpers::{PURE, STATE};
use crate::insn::*;
use crate::state::{self, *};
use crate::{Level, MODE_16, MODE_32, MODE_64, MODE_REAL, X86};
use lift_core::*;

struct Ctx<'a> {
    b: Builder,
    i: &'a Insn,
    level: Level,
    flat: bool,
    /// Statements to run before the condition is tested.
    pre: Vec<Stmt>,
    cond: Option<Val>,
}

pub fn lift(cpu: &X86, insn: &Insn) -> Lifted {
    let mut c = Ctx { b: Builder::new(), i: insn, level: cpu.level, flat: cpu.flat, pre: vec![], cond: None };
    let flow = c.instruction();
    Lifted {
        at: CodeAddr::new(insn.addr, insn.mode),
        size: insn.len as u32,
        pre: c.pre,
        cond: c.cond,
        body: c.b.take(),
        flow,
        tmps: c.b.tmps,
    }
}

/// An operand that can be read and written.
#[derive(Clone, Copy)]
enum Place {
    Reg(Reg),
    /// At this linear address.
    Mem(Val),
}

fn ty(bits: u8) -> Ty {
    match bits {
        8 => Ty::I8,
        16 => Ty::I16,
        32 => Ty::I32,
        _ => Ty::I64,
    }
}

fn k(v: u64, t: Ty) -> Val {
    Val::Const(v & t.mask(), t)
}

fn k64(v: u64) -> Val {
    Val::Const(v, Ty::I64)
}

impl Ctx<'_> {
    fn instruction(&mut self) -> Flow {
        match self.i.op {
            Op::Simd(s) => self.simd(s.shape),
            Op::X87 => self.x87(),
            _ => self.integer(),
        }
    }

    fn long(&self) -> bool {
        self.i.mode == MODE_64
    }

    fn here(&self) -> CodeAddr {
        CodeAddr::new(self.i.addr, self.i.mode)
    }

    fn after(&self) -> CodeAddr {
        CodeAddr::new(self.i.next(), self.i.mode)
    }

    /// Stop executing what follows unless `cond` holds. Everything emitted so
    /// far always runs.
    fn when(&mut self, cond: Val) {
        debug_assert!(self.cond.is_none());
        match cond.as_const() {
            Some(1) => {}
            _ => {
                self.pre = self.b.take();
                self.cond = Some(cond);
            }
        }
    }

    /// Trap if `cond`, having done everything emitted so far.
    fn trap_if(&mut self, cond: Val, name: &'static str, argument: u64, resume: CodeAddr) -> Flow {
        if cond.as_const() == Some(0) {
            return Flow::Next;
        }
        self.when(cond);
        Flow::Syscall { name, args: vec![Val::i32(argument as u32)], next: resume }
    }

    fn trap(&mut self, name: &'static str, argument: u64, resume: CodeAddr) -> Flow {
        Flow::Syscall { name, args: vec![Val::i32(argument as u32)], next: resume }
    }

    fn state(&mut self, op: Operation, detail: u32, a: Val, b: Val) -> Val {
        let (a, b) = (self.b.zext(a, Ty::I64), self.b.zext(b, Ty::I64));
        self.b.intrinsic_val(STATE, vec![Val::i32(op.with(detail)), a, b], Ty::I64)
    }

    /// A function of two values, with an instruction-specific parameter.
    fn pure(&mut self, code: Code, a: Val, b: Val, param: u32) -> Val {
        self.pure_full(code, a, b, k64(0), param)
    }

    /// A function of three values.
    fn pure3(&mut self, code: Code, a: Val, b: Val, c: Val) -> Val {
        self.pure_full(code, a, b, c, 0)
    }

    fn pure_full(&mut self, code: Code, a: Val, b: Val, c: Val, param: u32) -> Val {
        let mut control = k64((param as u64) << 32);
        if code.uses_mxcsr() {
            let mxcsr = self.b.reg(MXCSR, Ty::I32);
            let mxcsr = self.b.zext(mxcsr, Ty::I64);
            control = self.b.or(mxcsr, control);
        }
        let (a, b, c) = (self.b.zext(a, Ty::I64), self.b.zext(b, Ty::I64), self.b.zext(c, Ty::I64));
        self.b.pure(PURE, vec![Val::i32(code as u32), a, b, c, control], Ty::I64)
    }

    // Registers.

    fn gpr(&mut self, n: u8, bits: u8) -> Val {
        let v = self.b.reg(state::gpr(n), Ty::I64);
        self.b.trunc(v, ty(bits))
    }

    /// Writing 32 bits clears the upper half; 8 and 16 bits leave the rest.
    fn set_gpr(&mut self, n: u8, v: Val) {
        let v = match v.ty() {
            Ty::I64 => v,
            Ty::I32 => self.b.zext(v, Ty::I64),
            t => {
                let old = self.b.reg(state::gpr(n), Ty::I64);
                let kept = self.b.and(old, k64(!t.mask()));
                let v = self.b.zext(v, Ty::I64);
                self.b.or(kept, v)
            }
        };
        self.b.set(state::gpr(n), v);
    }

    fn read_reg(&mut self, r: Reg) -> Val {
        match r.class {
            RegClass::Gpr(w) => self.gpr(r.num, w),
            RegClass::High => {
                let v = self.gpr(r.num, 16);
                let v = self.b.bin(BinOp::LShr, v, k(8, Ty::I16));
                self.b.trunc(v, Ty::I8)
            }
            RegClass::Seg => self.b.reg(selector(r.num), Ty::I16),
            _ => unreachable!("{r} is not read this way"),
        }
    }

    fn write_reg(&mut self, r: Reg, v: Val) {
        match r.class {
            RegClass::Gpr(_) => self.set_gpr(r.num, v),
            RegClass::High => {
                let old = self.b.reg(state::gpr(r.num), Ty::I64);
                let kept = self.b.and(old, k64(!0xff00));
                let v = self.b.zext(v, Ty::I64);
                let v = self.b.bin(BinOp::Shl, v, k64(8));
                let v = self.b.or(kept, v);
                self.b.set(state::gpr(r.num), v);
            }
            _ => unreachable!("{r} is not written this way"),
        }
    }

    // Addresses.

    /// The offset of a memory operand within its segment, with the width of the
    /// address size.
    fn offset(&mut self, m: Mem) -> Val {
        let t = ty(self.i.addr_size);
        let mut v = k(m.disp as u64, t);
        if let Some(base) = m.base {
            let r = self.gpr(base, self.i.addr_size);
            v = self.b.add(r, v);
        }
        if let Some(index) = m.index {
            let mut r = self.gpr(index, self.i.addr_size);
            if m.scale > 1 {
                r = self.b.bin(BinOp::Shl, r, k(m.scale.trailing_zeros() as u64, t));
            }
            v = self.b.add(v, r);
        }
        v
    }

    fn needs_base(&self, seg: u8) -> bool {
        match self.i.mode {
            MODE_64 => matches!(seg, FS | GS),
            MODE_32 => !self.flat || matches!(seg, FS | GS),
            _ => true,
        }
    }

    fn linear(&mut self, seg: u8, offset: Val) -> Val {
        let v = self.b.zext(offset, Ty::I64);
        if !self.needs_base(seg) {
            return v;
        }
        let base = self.b.reg(segment_base(seg), Ty::I64);
        let v = self.b.add(base, v);
        if self.long() {
            v
        } else {
            self.b.and(v, k64(0xffff_ffff))
        }
    }

    fn address(&mut self, m: Mem) -> Val {
        let off = self.offset(m);
        self.linear(m.seg, off)
    }

    /// `base + n`.
    fn plus(&mut self, base: Val, n: u64) -> Val {
        self.b.add(base, k64(n))
    }

    // Operands.

    fn place(&mut self, a: Arg) -> Place {
        match a {
            Arg::Reg(r) => Place::Reg(r),
            Arg::Mem(m) => Place::Mem(self.address(m)),
            _ => unreachable!("not an assignable operand"),
        }
    }

    fn load(&mut self, p: Place, bits: u8) -> Val {
        match p {
            Place::Reg(r) => self.read_reg(r),
            Place::Mem(a) => self.b.load(a, ty(bits)),
        }
    }

    fn store(&mut self, p: Place, v: Val) {
        match p {
            Place::Reg(r) => self.write_reg(r, v),
            Place::Mem(a) => self.b.store(a, v),
        }
    }

    fn bits(&self, a: Arg) -> u8 {
        match a {
            Arg::Reg(Reg { class: RegClass::Gpr(w), .. }) => w,
            Arg::Reg(Reg { class: RegClass::High, .. }) => 8,
            Arg::Reg(Reg { class: RegClass::Seg, .. }) => 16,
            Arg::Mem(m) => m.width as u8,
            Arg::Imm(_, w) => w,
            _ => self.i.width,
        }
    }

    fn value(&mut self, a: Arg) -> Val {
        match a {
            Arg::Imm(v, w) => k(v, ty(w)),
            Arg::Reg(r) => self.read_reg(r),
            Arg::Mem(m) => {
                let at = self.address(m);
                self.b.load(at, ty(m.width as u8))
            }
            _ => unreachable!("not a value"),
        }
    }

    // The stack.

    fn stack_bits(&self) -> u8 {
        match self.i.mode {
            MODE_64 => 64,
            MODE_32 => 32,
            _ => 16,
        }
    }

    fn sp(&mut self) -> Val {
        let bits = self.stack_bits();
        self.gpr(4, bits)
    }

    fn set_sp(&mut self, v: Val) {
        self.set_gpr(4, v);
    }

    fn stack_address(&mut self, offset: Val) -> Val {
        self.linear(SS, offset)
    }

    fn push(&mut self, v: Val) {
        let sp = self.sp();
        let sp = self.b.sub(sp, k(v.ty().bytes() as u64, sp.ty()));
        let at = self.stack_address(sp);
        self.b.store(at, v);
        self.set_sp(sp);
    }

    fn pop(&mut self, bits: u8) -> Val {
        let sp = self.sp();
        let at = self.stack_address(sp);
        let v = self.b.load(at, ty(bits));
        let sp = self.b.add(sp, k((bits / 8) as u64, sp.ty()));
        self.set_sp(sp);
        v
    }

    // Flags.

    fn flag(&mut self, r: RegId) -> Val {
        self.b.reg(r, Ty::I1)
    }

    fn set_flag(&mut self, r: RegId, v: Val) {
        self.b.set(r, v);
    }

    /// Set a flag only if `keep` is false.
    fn set_unless(&mut self, keep: Val, r: RegId, v: Val) {
        let v = match keep.as_const() {
            Some(0) => v,
            Some(_) => return,
            None => {
                let old = self.flag(r);
                self.b.select(keep, old, v)
            }
        };
        self.set_flag(r, v);
    }

    /// Even parity of the low byte.
    fn parity(&mut self, v: Val) -> Val {
        let mut x = self.b.trunc(v, Ty::I8);
        for n in [4, 2, 1] {
            let s = self.b.bin(BinOp::LShr, x, k(n, Ty::I8));
            x = self.b.xor(x, s);
        }
        let odd = self.b.trunc(x, Ty::I1);
        self.b.not(odd)
    }

    /// SF, ZF and PF of a result.
    fn result_flags(&mut self, r: Val) {
        let z = self.b.is_zero(r);
        let s = self.b.is_negative(r);
        let p = self.parity(r);
        self.set_flag(ZF_REG, z);
        self.set_flag(SF_REG, s);
        self.set_flag(PF_REG, p);
    }

    /// The carry out of bit 3.
    fn adjust_flag(&mut self, a: Val, b: Val, r: Val) {
        let x = self.b.xor(a, b);
        let x = self.b.xor(x, r);
        let af = self.b.bit(x, 4);
        self.set_flag(AF_REG, af);
    }

    fn msb(&mut self, v: Val) -> Val {
        self.b.is_negative(v)
    }

    /// The whole EFLAGS register.
    fn eflags(&mut self) -> Val {
        let rest = self.b.reg(EFLAGS_REST, Ty::I32);
        let mut v = self.b.or(rest, Val::i32(2));
        for (r, bit) in FLAG_BITS {
            let f = self.flag(r);
            let f = self.b.zext(f, Ty::I32);
            let f = self.b.bin(BinOp::Shl, f, Val::i32(bit));
            v = self.b.or(v, f);
        }
        let enabled = self.b.reg(IF_REG, Ty::I8);
        let enabled = self.b.zext(enabled, Ty::I32);
        let enabled = self.b.bin(BinOp::Shl, enabled, Val::i32(9));
        self.b.or(v, enabled)
    }

    /// Load flags from a value of 16 or 32 bits.
    fn set_eflags(&mut self, v: Val) {
        for (r, bit) in FLAG_BITS {
            let f = self.b.bit(v, bit);
            self.set_flag(r, f);
        }
        let enabled = self.b.bit(v, 9);
        let enabled = self.b.zext(enabled, Ty::I8);
        self.b.set(IF_REG, enabled);
        // TF, IOPL, NT, and on newer CPUs AC and ID.
        let mut writable = 0x7100;
        if self.level >= Level::I486 {
            writable |= 1 << 18;
        }
        if self.level >= Level::Pentium {
            writable |= 1 << 21;
        }
        if v.ty() == Ty::I16 {
            writable &= 0xffff;
        }
        let v = self.b.zext(v, Ty::I32);
        let new = self.b.and(v, Val::i32(writable));
        let old = self.b.reg(EFLAGS_REST, Ty::I32);
        let old = self.b.and(old, Val::i32(!writable));
        let rest = self.b.or(old, new);
        self.b.set(EFLAGS_REST, rest);
    }

    /// The condition of `Jcc` and relatives; odd codes negate.
    fn condition(&mut self, cc: u8) -> Val {
        let base = match cc >> 1 {
            0 => self.flag(OF_REG),
            1 => self.flag(CF_REG),
            2 => self.flag(ZF_REG),
            3 => {
                let (c, z) = (self.flag(CF_REG), self.flag(ZF_REG));
                self.b.or(c, z)
            }
            4 => self.flag(SF_REG),
            5 => self.flag(PF_REG),
            n => {
                let (s, o) = (self.flag(SF_REG), self.flag(OF_REG));
                let less = self.b.xor(s, o);
                if n == 6 {
                    less
                } else {
                    let z = self.flag(ZF_REG);
                    self.b.or(less, z)
                }
            }
        };
        if cc & 1 != 0 {
            self.b.not(base)
        } else {
            base
        }
    }

    // Segments.

    /// Load a segment register. In real mode this is arithmetic; otherwise the
    /// descriptor table says what the selector means. Returns the mode that
    /// code would run in, for CS.
    fn load_segment(&mut self, seg: u8, value: Val) -> Val {
        if self.i.mode == MODE_REAL {
            self.b.set(selector(seg), value);
            let base = self.b.zext(value, Ty::I64);
            let base = self.b.bin(BinOp::Shl, base, k64(4));
            self.b.set(segment_base(seg), base);
            return k(MODE_REAL as u64, Ty::I8);
        }
        let descriptor = self.descriptor(value);
        let mode = self.state(Operation::LoadSegment, seg as u32, value, descriptor);
        self.b.trunc(mode, Ty::I8)
    }

    /// The descriptor a selector names.
    fn descriptor(&mut self, sel: Val) -> Val {
        let at = self.state(Operation::DescriptorAddress, 0, sel, k64(0));
        self.b.load(at, Ty::I64)
    }
}

/// Where the arithmetic flags are in EFLAGS, apart from IF.
const FLAG_BITS: [(RegId, u32); 7] =
    [(CF_REG, 0), (PF_REG, 2), (AF_REG, 4), (ZF_REG, 6), (SF_REG, 7), (DF_REG, 10), (OF_REG, 11)];
