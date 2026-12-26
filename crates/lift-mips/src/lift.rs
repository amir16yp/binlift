//! Semantics.
//!
//! A branch and its delay slot are lifted as one instruction of 8 bytes: the
//! branch reads its operands, then the delay slot runs, then control moves.
//! Code that jumps into a delay slot gets that instruction lifted on its own.
//!
//! Not modelled, because compiled code does not depend on it: the load delay
//! slot (a load is visible at once), and the overflow traps of `add`, `addi`
//! and `sub`.

use crate::decode::{Insn, Op};
use crate::state::{F0, FCR31, FCR31_CONDITION, HI, LO, RA, VCC};
use crate::vfpu::vector;
use lift_core::builder::Builder;
use lift_core::*;

/// Names of the helpers the runtime provides.
pub const SYSCALL: &str = "mips_syscall";
pub const BREAK: &str = "mips_break";
pub const UNDEFINED: &str = "mips_undefined";
pub const MFC0: &str = "mips_mfc0";
pub const MTC0: &str = "mips_mtc0";
pub const RFE: &str = "mips_rfe";
pub const MFC2: &str = "mips_mfc2";
pub const CFC2: &str = "mips_cfc2";
pub const MTC2: &str = "mips_mtc2";
pub const CTC2: &str = "mips_ctc2";
pub const GTE: &str = "mips_gte";
pub const FPU: &str = "mips_fpu";
pub const VFPU: &str = "mips_vfpu";
pub const MFV: &str = "mips_mfv";
pub const MTV: &str = "mips_mtv";
/// Pure: the number of leading zeros, and the bits in reverse order.
pub const CLZ: &str = "mips_clz";
pub const BITREV: &str = "mips_bitrev";

fn get(b: &mut Builder, r: u32) -> Val {
    if r == 0 {
        Val::i32(0)
    } else {
        b.reg(RegId(r as u16), Ty::I32)
    }
}

fn set(b: &mut Builder, r: u32, v: Val) {
    if r != 0 {
        b.set(RegId(r as u16), v);
    }
}

fn address(b: &mut Builder, i: Insn) -> Val {
    let base = get(b, i.rs());
    b.add(base, Val::i32(i.simm()))
}

fn flag(b: &mut Builder, op: CmpOp, x: Val, y: Val) -> Val {
    let c = b.cmp(op, x, y);
    b.zext(c, Ty::I32)
}

fn multiply(b: &mut Builder, i: Insn, extend: CastOp) {
    let (x, y) = (get(b, i.rs()), get(b, i.rt()));
    let (x, y) = (b.cast(extend, x, Ty::I64), b.cast(extend, y, Ty::I64));
    let p = b.bin(BinOp::Mul, x, y);
    let lo = b.trunc(p, Ty::I32);
    let hi = b.bin(BinOp::LShr, p, Val::Const(32, Ty::I64));
    let hi = b.trunc(hi, Ty::I32);
    b.set(LO, lo);
    b.set(HI, hi);
}

/// `madd`, `msub` and their unsigned forms add to `hi` and `lo` as one.
fn accumulate(b: &mut Builder, i: Insn, extend: CastOp, op: BinOp) {
    let (x, y) = (get(b, i.rs()), get(b, i.rt()));
    let (x, y) = (b.cast(extend, x, Ty::I64), b.cast(extend, y, Ty::I64));
    let p = b.bin(BinOp::Mul, x, y);
    let (lo, hi) = (b.reg(LO, Ty::I32), b.reg(HI, Ty::I32));
    let (lo, hi) = (b.zext(lo, Ty::I64), b.zext(hi, Ty::I64));
    let hi = b.bin(BinOp::Shl, hi, Val::Const(32, Ty::I64));
    let old = b.or(hi, lo);
    let v = b.bin(op, old, p);
    let lo = b.trunc(v, Ty::I32);
    let hi = b.bin(BinOp::LShr, v, Val::Const(32, Ty::I64));
    let hi = b.trunc(hi, Ty::I32);
    b.set(LO, lo);
    b.set(HI, hi);
}

fn rotate(b: &mut Builder, v: Val, right: Val) -> Val {
    let low = b.bin(BinOp::LShr, v, right);
    let left = b.sub(Val::i32(32), right);
    let left = b.and(left, Val::i32(31));
    let high = b.bin(BinOp::Shl, v, left);
    b.or(low, high)
}

/// Swaps the bytes of each half.
fn swap_bytes(b: &mut Builder, v: Val) -> Val {
    let up = b.bin(BinOp::Shl, v, Val::i32(8));
    let up = b.and(up, Val::i32(0xff00_ff00));
    let down = b.bin(BinOp::LShr, v, Val::i32(8));
    let down = b.and(down, Val::i32(0x00ff_00ff));
    b.or(up, down)
}

/// Division never traps; by zero and on overflow it has fixed results.
fn divide(b: &mut Builder, i: Insn, signed: bool) {
    let (n, d) = (get(b, i.rs()), get(b, i.rt()));
    let zero = b.cmp(CmpOp::Eq, d, Val::i32(0));
    let overflow = if signed {
        let min = b.cmp(CmpOp::Eq, n, Val::i32(0x8000_0000));
        let minus = b.cmp(CmpOp::Eq, d, Val::i32(u32::MAX));
        b.and(min, minus)
    } else {
        Val::i1(false)
    };
    let bad = b.or(zero, overflow);
    let safe = b.select(bad, Val::i32(1), d);
    let (div, rem) = if signed { (BinOp::SDiv, BinOp::SRem) } else { (BinOp::UDiv, BinOp::URem) };
    let q = b.bin(div, n, safe);
    let r = b.bin(rem, n, safe);
    let by_zero = if signed {
        let negative = b.cmp(CmpOp::Slt, n, Val::i32(0));
        b.select(negative, Val::i32(1), Val::i32(u32::MAX))
    } else {
        Val::i32(u32::MAX)
    };
    let q = b.select(overflow, n, q);
    let q = b.select(zero, by_zero, q);
    let r = b.select(overflow, Val::i32(0), r);
    let r = b.select(zero, n, r);
    b.set(LO, q);
    b.set(HI, r);
}

/// The unaligned accesses: merge part of the word containing the address with
/// part of a register.
fn partial(b: &mut Builder, i: Insn) {
    let a = address(b, i);
    let word = b.and(a, Val::i32(!3));
    let low = b.and(a, Val::i32(3));
    let shift = b.bin(BinOp::Shl, low, Val::i32(3));
    let rest = b.sub(Val::i32(24), shift);
    let mem = b.load(word, Ty::I32);
    let reg = get(b, i.rt());
    // (kept part of the old value, moved part of the other)
    let mut merge = |old: Val, mask: u32, by: BinOp, amount: Val, new: Val, to: BinOp, move_by: Val| {
        let mask = b.bin(by, Val::i32(mask), amount);
        let kept = b.and(old, mask);
        let moved = b.bin(to, new, move_by);
        b.or(kept, moved)
    };
    match i.op {
        Op::Lwl => {
            let v = merge(reg, 0x00ff_ffff, BinOp::LShr, shift, mem, BinOp::Shl, rest);
            set(b, i.rt(), v);
        }
        Op::Lwr => {
            let v = merge(reg, 0xffff_ff00, BinOp::Shl, rest, mem, BinOp::LShr, shift);
            set(b, i.rt(), v);
        }
        Op::Swl => {
            let v = merge(mem, 0xffff_ff00, BinOp::Shl, shift, reg, BinOp::LShr, rest);
            b.store(word, v);
        }
        _ => {
            let v = merge(mem, 0x00ff_ffff, BinOp::LShr, rest, reg, BinOp::Shl, shift);
            b.store(word, v);
        }
    }
}

fn from_vector(b: &mut Builder, index: usize) -> Val {
    b.intrinsic_val(MFV, vec![Val::i32(index as u32)], Ty::I32)
}

fn to_vector(b: &mut Builder, index: usize, v: Val) {
    b.intrinsic(MTV, vec![Val::i32(index as u32), v]);
}

/// The loads and stores of the vector unit.
fn vector_memory(b: &mut Builder, i: Insn) {
    use Op::*;
    let base = get(b, i.rs());
    let a = b.add(base, Val::i32(i.simm() & !3));
    let name = i.vfpu_register();
    match i.op {
        LvS => {
            let v = b.load(a, Ty::I32);
            to_vector(b, vector(name, 1)[0], v);
        }
        SvS => {
            let v = from_vector(b, vector(name, 1)[0]);
            b.store(a, v);
        }
        LvQ | SvQ => {
            for (lane, index) in vector(name, 4).into_iter().enumerate() {
                let at = b.add(a, Val::i32(4 * lane as u32));
                if i.op == LvQ {
                    let v = b.load(at, Ty::I32);
                    to_vector(b, index, v);
                } else {
                    let v = from_vector(b, index);
                    b.store(at, v);
                }
            }
        }
        // The two halves of an unaligned quad: the words of one aligned quad
        // that belong to it. `left` ones end at the address, `right` ones
        // start there.
        _ => {
            let left = matches!(i.op, LvlQ | SvlQ);
            let offset = b.bin(BinOp::LShr, a, Val::i32(2));
            let offset = b.and(offset, Val::i32(3));
            for (lane, index) in vector(name, 4).into_iter().enumerate() {
                let lane = lane as u32;
                let (at, inside) = if left {
                    let at = b.sub(a, Val::i32(4 * (3 - lane)));
                    (at, b.cmp(CmpOp::Ule, Val::i32(3 - lane), offset))
                } else {
                    let at = b.add(a, Val::i32(4 * lane));
                    (at, b.cmp(CmpOp::Ule, offset, Val::i32(3 - lane)))
                };
                let memory = b.load(at, Ty::I32);
                let register = from_vector(b, index);
                if matches!(i.op, LvlQ | LvrQ) {
                    let v = b.select(inside, memory, register);
                    to_vector(b, index, v);
                } else {
                    let v = b.select(inside, register, memory);
                    b.store(at, v);
                }
            }
        }
    }
}

/// Everything but transfers of control.
fn simple(b: &mut Builder, i: Insn) {
    use Op::*;
    let (rs, rt, rd) = (i.rs(), i.rt(), i.rd());
    match i.op {
        Sll | Srl | Sra => {
            let v = get(b, rt);
            let op = match i.op {
                Sll => BinOp::Shl,
                Srl => BinOp::LShr,
                _ => BinOp::AShr,
            };
            let v = b.bin(op, v, Val::i32(i.shamt()));
            set(b, rd, v);
        }
        Sllv | Srlv | Srav => {
            let (v, n) = (get(b, rt), get(b, rs));
            let n = b.and(n, Val::i32(31));
            let op = match i.op {
                Sllv => BinOp::Shl,
                Srlv => BinOp::LShr,
                _ => BinOp::AShr,
            };
            let v = b.bin(op, v, n);
            set(b, rd, v);
        }
        Add | Addu | Sub | Subu | And | Or | Xor | Nor | Slt | Sltu => {
            let (x, y) = (get(b, rs), get(b, rt));
            let v = match i.op {
                Add | Addu => b.add(x, y),
                Sub | Subu => b.sub(x, y),
                And => b.and(x, y),
                Or => b.or(x, y),
                Xor => b.xor(x, y),
                Nor => {
                    let v = b.or(x, y);
                    b.not(v)
                }
                Slt => flag(b, CmpOp::Slt, x, y),
                _ => flag(b, CmpOp::Ult, x, y),
            };
            set(b, rd, v);
        }
        Addi | Addiu | Slti | Sltiu | Andi | Ori | Xori => {
            let x = get(b, rs);
            let v = match i.op {
                Addi | Addiu => b.add(x, Val::i32(i.simm())),
                Slti => flag(b, CmpOp::Slt, x, Val::i32(i.simm())),
                Sltiu => flag(b, CmpOp::Ult, x, Val::i32(i.simm())),
                Andi => b.and(x, Val::i32(i.imm())),
                Ori => b.or(x, Val::i32(i.imm())),
                _ => b.xor(x, Val::i32(i.imm())),
            };
            set(b, rt, v);
        }
        Lui => set(b, rt, Val::i32(i.imm() << 16)),
        Mfhi => {
            let v = b.reg(HI, Ty::I32);
            set(b, rd, v);
        }
        Mflo => {
            let v = b.reg(LO, Ty::I32);
            set(b, rd, v);
        }
        Mthi | Mtlo => {
            let v = get(b, rs);
            b.set(if i.op == Mthi { HI } else { LO }, v);
        }
        Mult => multiply(b, i, CastOp::SExt),
        Multu => multiply(b, i, CastOp::ZExt),
        Div => divide(b, i, true),
        Divu => divide(b, i, false),
        Lb | Lbu | Lh | Lhu | Lw => {
            let a = address(b, i);
            let (ty, extend) = match i.op {
                Lb => (Ty::I8, CastOp::SExt),
                Lbu => (Ty::I8, CastOp::ZExt),
                Lh => (Ty::I16, CastOp::SExt),
                Lhu => (Ty::I16, CastOp::ZExt),
                _ => (Ty::I32, CastOp::ZExt),
            };
            let v = b.load(a, ty);
            let v = b.cast(extend, v, Ty::I32);
            set(b, rt, v);
        }
        Sb | Sh | Sw => {
            let a = address(b, i);
            let v = get(b, rt);
            let ty = match i.op {
                Sb => Ty::I8,
                Sh => Ty::I16,
                _ => Ty::I32,
            };
            let v = b.trunc(v, ty);
            b.store(a, v);
        }
        Lwl | Lwr | Swl | Swr => partial(b, i),
        Mfc0 | Mfc2 | Cfc2 => {
            let helper = match i.op {
                Mfc0 => MFC0,
                Mfc2 => MFC2,
                _ => CFC2,
            };
            let v = b.intrinsic_val(helper, vec![Val::i32(rd)], Ty::I32);
            set(b, rt, v);
        }
        Mtc0 | Mtc2 | Ctc2 => {
            let helper = match i.op {
                Mtc0 => MTC0,
                Mtc2 => MTC2,
                _ => CTC2,
            };
            let v = get(b, rt);
            b.intrinsic(helper, vec![Val::i32(rd), v]);
        }
        Rfe => b.intrinsic(RFE, vec![]),
        Gte => b.intrinsic(GTE, vec![Val::i32(i.word & 0x01ff_ffff)]),
        Lwc2 => {
            let a = address(b, i);
            let v = b.load(a, Ty::I32);
            b.intrinsic(MTC2, vec![Val::i32(rt), v]);
        }
        Swc2 => {
            let a = address(b, i);
            let v = b.intrinsic_val(MFC2, vec![Val::i32(rt)], Ty::I32);
            b.store(a, v);
        }
        Jr | Jalr | J | Jal | Beq | Bne | Blez | Bgtz | Bltz | Bgez | Bltzal | Bgezal | Syscall | Break | Undefined => {
            unreachable!("handled by the caller")
        }
        Beql | Bnel | Blezl | Bgtzl | Bltzl | Bgezl | Bltzall | Bgezall | Bc1f | Bc1t | Bc1fl | Bc1tl | Bvf | Bvt
        | Bvfl | Bvtl => {
            unreachable!("handled by the caller")
        }
        // Memory is coherent, and the division checks compilers trap with only
        // guard against what has a fixed result anyway.
        Sync | Cache | Trap => {}
        Rotr => {
            let v = get(b, rt);
            let v = rotate(b, v, Val::i32(i.shamt()));
            set(b, rd, v);
        }
        Rotrv => {
            let (v, n) = (get(b, rt), get(b, rs));
            let n = b.and(n, Val::i32(31));
            let v = rotate(b, v, n);
            set(b, rd, v);
        }
        Movz | Movn => {
            let (x, t, old) = (get(b, rs), get(b, rt), get(b, rd));
            let c = b.cmp(if i.op == Movz { CmpOp::Eq } else { CmpOp::Ne }, t, Val::i32(0));
            let v = b.select(c, x, old);
            set(b, rd, v);
        }
        Max | Min => {
            let (x, y) = (get(b, rs), get(b, rt));
            let less = b.cmp(CmpOp::Slt, x, y);
            let v = if i.op == Min { b.select(less, x, y) } else { b.select(less, y, x) };
            set(b, rd, v);
        }
        Clz | Clo => {
            let mut v = get(b, rs);
            if i.op == Clo {
                v = b.not(v);
            }
            let v = b.pure(CLZ, vec![v], Ty::I32);
            set(b, rd, v);
        }
        Madd => accumulate(b, i, CastOp::SExt, BinOp::Add),
        Maddu => accumulate(b, i, CastOp::ZExt, BinOp::Add),
        Msub => accumulate(b, i, CastOp::SExt, BinOp::Sub),
        Msubu => accumulate(b, i, CastOp::ZExt, BinOp::Sub),
        Ext => {
            // `rd` holds the width less one, `shamt` the lowest bit.
            let v = get(b, rs);
            let v = b.bin(BinOp::LShr, v, Val::i32(i.shamt()));
            let v = b.and(v, Val::i32(u32::MAX >> (31 - rd)));
            set(b, rt, v);
        }
        Ins => {
            // `rd` holds the highest bit, `shamt` the lowest.
            let low = i.shamt();
            let mask = u32::MAX >> (31 - rd) & u32::MAX << low;
            let (v, old) = (get(b, rs), get(b, rt));
            let v = b.bin(BinOp::Shl, v, Val::i32(low));
            let v = b.and(v, Val::i32(mask));
            let old = b.and(old, Val::i32(!mask));
            let v = b.or(old, v);
            set(b, rt, v);
        }
        Seb | Seh => {
            let v = get(b, rt);
            let v = b.trunc(v, if i.op == Seb { Ty::I8 } else { Ty::I16 });
            let v = b.sext(v, Ty::I32);
            set(b, rd, v);
        }
        Wsbh => {
            let v = get(b, rt);
            let v = swap_bytes(b, v);
            set(b, rd, v);
        }
        Wsbw => {
            let v = get(b, rt);
            let v = rotate(b, v, Val::i32(16));
            let v = swap_bytes(b, v);
            set(b, rd, v);
        }
        Bitrev => {
            let v = get(b, rt);
            let v = b.pure(BITREV, vec![v], Ty::I32);
            set(b, rd, v);
        }
        Ll => {
            let a = address(b, i);
            let v = b.load(a, Ty::I32);
            set(b, rt, v);
        }
        Sc => {
            // Nothing can come between an `ll` and its `sc`.
            let a = address(b, i);
            let v = get(b, rt);
            b.store(a, v);
            set(b, rt, Val::i32(1));
        }
        Mfc1 => {
            let v = b.reg(RegId(F0 + rd as u16), Ty::I32);
            set(b, rt, v);
        }
        Mtc1 => {
            let v = get(b, rt);
            b.set(RegId(F0 + rd as u16), v);
        }
        Cfc1 => {
            let v = if rd == 31 { b.reg(FCR31, Ty::I32) } else { Val::i32(0) };
            set(b, rt, v);
        }
        Ctc1 => {
            if rd == 31 {
                let v = get(b, rt);
                b.set(FCR31, v);
            }
        }
        Lwc1 => {
            let a = address(b, i);
            let v = b.load(a, Ty::I32);
            b.set(RegId(F0 + rt as u16), v);
        }
        Swc1 => {
            let a = address(b, i);
            let v = b.reg(RegId(F0 + rt as u16), Ty::I32);
            b.store(a, v);
        }
        Fpu => b.intrinsic(FPU, vec![Val::i32(i.word)]),
        Vfpu => b.intrinsic(VFPU, vec![Val::i32(i.word)]),
        Mfv => {
            let v = from_vector(b, (i.word & 0xff) as usize);
            set(b, rt, v);
        }
        Mtv => {
            let v = get(b, rt);
            to_vector(b, (i.word & 0xff) as usize, v);
        }
        LvS | SvS | LvQ | SvQ | LvlQ | LvrQ | SvlQ | SvrQ => vector_memory(b, i),
    }
}

fn trap(at: CodeAddr, size: u32, name: &'static str, code: u32, tmps: u32) -> Lifted {
    Lifted {
        at,
        size,
        pre: vec![],
        cond: None,
        body: vec![],
        flow: Flow::Syscall { name, args: vec![Val::i32(code)], next: at.offset(size as u64) },
        tmps,
    }
}

/// `slot` is the word after `i`, needed if `i` is a branch or jump.
pub fn lift(at: CodeAddr, i: Insn, slot: Option<Insn>) -> Lifted {
    use Op::*;
    let addr = at.addr as u32;
    let mut b = Builder::new();
    match i.op {
        Syscall => return trap(at, 4, SYSCALL, i.word >> 6 & 0xf_ffff, 0),
        Break => return trap(at, 4, BREAK, i.word >> 6 & 0xf_ffff, 0),
        Undefined => return trap(at, 4, UNDEFINED, i.word, 0),
        _ if !i.has_delay_slot() => {
            simple(&mut b, i);
            let tmps = b.tmps;
            return Lifted { at, size: 4, pre: vec![], cond: None, body: b.take(), flow: Flow::Next, tmps };
        }
        _ => {}
    }
    // A transfer in a delay slot has no sensible meaning.
    let slot = match slot {
        Some(s) if !s.has_delay_slot() && !matches!(s.op, Syscall | Undefined) => s,
        _ => return trap(at, 4, UNDEFINED, i.word, 0),
    };

    // Read the operands before anything changes them.
    let cond = match i.op {
        Beq | Bne | Beql | Bnel => {
            let (x, y) = (get(&mut b, i.rs()), get(&mut b, i.rt()));
            Some(b.cmp(if matches!(i.op, Beq | Beql) { CmpOp::Eq } else { CmpOp::Ne }, x, y))
        }
        Bc1f | Bc1t | Bc1fl | Bc1tl => {
            let v = b.reg(FCR31, Ty::I32);
            let v = b.and(v, Val::i32(1 << FCR31_CONDITION));
            Some(b.cmp(if matches!(i.op, Bc1t | Bc1tl) { CmpOp::Ne } else { CmpOp::Eq }, v, Val::i32(0)))
        }
        Bvf | Bvt | Bvfl | Bvtl => {
            let v = b.reg(VCC, Ty::I32);
            let v = b.and(v, Val::i32(1 << (i.word >> 18 & 7)));
            Some(b.cmp(if matches!(i.op, Bvt | Bvtl) { CmpOp::Ne } else { CmpOp::Eq }, v, Val::i32(0)))
        }
        Blez | Bgtz | Bltz | Bgez | Bltzal | Bgezal | Blezl | Bgtzl | Bltzl | Bgezl | Bltzall | Bgezall => {
            let x = get(&mut b, i.rs());
            let zero = Val::i32(0);
            Some(match i.op {
                Blez | Blezl => b.cmp(CmpOp::Sle, x, zero),
                Bgtz | Bgtzl => b.cmp(CmpOp::Slt, zero, x),
                Bltz | Bltzal | Bltzl | Bltzall => b.cmp(CmpOp::Slt, x, zero),
                _ => b.cmp(CmpOp::Sle, zero, x),
            })
        }
        _ => None,
    };
    let target = matches!(i.op, Jr | Jalr).then(|| {
        let t = get(&mut b, i.rs());
        b.and(t, Val::i32(!3))
    });
    let next = at.offset(8);
    let link = match i.op {
        Jal | Bltzal | Bgezal | Bltzall | Bgezall => RA,
        Jalr => i.rd(),
        _ => 0,
    };
    set(&mut b, link, Val::i32(addr.wrapping_add(8)));
    // What runs before the branch is decided, when the delay slot is not part of it.
    let before = i.is_likely().then(|| b.take());
    // `break` in a delay slot belongs to a compiler's division check.
    if slot.op != Break {
        simple(&mut b, slot);
    }

    let fixed = |t: u32| CodeAddr::new(t as u64, 0);
    let mut flow = match i.op {
        J => Flow::Jump(fixed(i.jump_target(addr))),
        Jal => Flow::Call { target: fixed(i.jump_target(addr)), ret: next },
        Bltzal | Bgezal | Bltzall | Bgezall => Flow::Call { target: fixed(i.branch_target(addr)), ret: next },
        Jr | Jalr => {
            let target = target.expect("read above");
            let mode = Val::Const(0, Ty::I8);
            if link == 0 {
                Flow::Indirect { target, mode, known: vec![] }
            } else {
                Flow::IndirectCall { target, mode, ret: next }
            }
        }
        _ => Flow::Jump(fixed(i.branch_target(addr))),
    };
    let tmps = b.tmps;
    let stmts = b.take();
    let (pre, cond, body) = match (cond.map(|c| (c, c.as_const())), before) {
        (None, _) => (vec![], None, stmts),
        (Some((_, Some(0))), before) => {
            flow = Flow::Next;
            (vec![], None, before.unwrap_or(stmts))
        }
        (Some((_, Some(_))), Some(mut before)) => {
            before.extend(stmts);
            (vec![], None, before)
        }
        (Some((_, Some(_))), None) => (vec![], None, stmts),
        (Some((c, None)), Some(before)) => (before, Some(c), stmts),
        (Some((c, None)), None) => (stmts, Some(c), vec![]),
    };
    Lifted { at, size: 8, pre, cond, body, flow, tmps }
}
