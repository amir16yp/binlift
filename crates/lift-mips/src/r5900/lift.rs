//! Semantics. General registers have 128 bits; most instructions use the lower
//! 64, which are registers of the IR, and leave the upper ones alone. The upper
//! halves are registers of their own.
//!
//! A branch and its delay slot are lifted as one instruction of 8 bytes. Not
//! modelled: overflow traps and the caches.

use super::decode::{Insn, Op};
use super::state::{f, upper, HI, HI1, LO, LO1, RA, SA};
use lift_core::builder::Builder;
use lift_core::*;

/// Names of the helpers the runtime provides.
pub const SYSCALL: &str = "ee_syscall";
pub const BREAK: &str = "ee_break";
pub const TRAP: &str = "ee_trap";
pub const UNDEFINED: &str = "ee_undefined";
pub const MFC0: &str = "ee_mfc0";
pub const MTC0: &str = "ee_mtc0";
pub const COP0: &str = "ee_cop0";
pub const CPCOND0: &str = "ee_cpcond0";
pub const ERET: &str = "ee_eret";
pub const FPU: &str = "ee_fpu";
pub const FCC: &str = "ee_fcc";
pub const CFC1: &str = "ee_cfc1";
pub const CTC1: &str = "ee_ctc1";
pub const MMI: &str = "ee_mmi";
pub const VU: &str = "ee_vu";
pub const VGET: &str = "ee_vget";
pub const VSET: &str = "ee_vset";
pub const CFC2: &str = "ee_cfc2";
pub const CTC2: &str = "ee_ctc2";

const fn i64c(v: u64) -> Val {
    Val::Const(v, Ty::I64)
}

/// A 32-bit value as a register holds it.
const fn wide(v: u32) -> u64 {
    v as i32 as i64 as u64
}

fn get(b: &mut Builder, r: u32) -> Val {
    if r == 0 {
        i64c(0)
    } else {
        b.reg(RegId(r as u16), Ty::I64)
    }
}

fn get_upper(b: &mut Builder, r: u32) -> Val {
    if r == 0 {
        i64c(0)
    } else {
        b.reg(upper(r), Ty::I64)
    }
}

fn low(b: &mut Builder, r: u32) -> Val {
    let v = get(b, r);
    b.trunc(v, Ty::I32)
}

fn set(b: &mut Builder, r: u32, v: Val) {
    if r != 0 {
        b.set(RegId(r as u16), v);
    }
}

fn set_upper(b: &mut Builder, r: u32, v: Val) {
    if r != 0 {
        b.set(upper(r), v);
    }
}

fn set_low(b: &mut Builder, r: u32, v: Val) {
    let v = b.sext(v, Ty::I64);
    set(b, r, v);
}

fn address(b: &mut Builder, i: Insn) -> Val {
    let base = low(b, i.rs());
    b.add(base, Val::i32(i.simm()))
}

fn flag(b: &mut Builder, op: CmpOp, x: Val, y: Val) -> Val {
    let c = b.cmp(op, x, y);
    b.zext(c, Ty::I64)
}

fn shift_op(op: Op) -> BinOp {
    use Op::*;
    match op {
        Sll | Sllv | Dsll | Dsll32 | Dsllv => BinOp::Shl,
        Srl | Srlv | Dsrl | Dsrl32 | Dsrlv => BinOp::LShr,
        _ => BinOp::AShr,
    }
}

/// `mult` and its relatives also write the low half of the product to `rd`.
fn multiply(b: &mut Builder, i: Insn, extend: CastOp, to: (RegId, RegId)) {
    let (x, y) = (low(b, i.rs()), low(b, i.rt()));
    let (x, y) = (b.cast(extend, x, Ty::I64), b.cast(extend, y, Ty::I64));
    let p = b.bin(BinOp::Mul, x, y);
    let lo = b.trunc(p, Ty::I32);
    let hi = b.bin(BinOp::LShr, p, i64c(32));
    let hi = b.trunc(hi, Ty::I32);
    let (lo, hi) = (b.sext(lo, Ty::I64), b.sext(hi, Ty::I64));
    b.set(to.0, lo);
    b.set(to.1, hi);
    set(b, i.rd(), lo);
}

/// Division never traps; by zero and on overflow it has fixed results.
fn divide(b: &mut Builder, i: Insn, signed: bool, to: (RegId, RegId)) {
    let (n, d) = (low(b, i.rs()), low(b, i.rt()));
    let (zero_value, one, all) = (Val::i32(0), Val::i32(1), Val::i32(!0));
    let zero = b.cmp(CmpOp::Eq, d, zero_value);
    let overflow = if signed {
        let min = b.cmp(CmpOp::Eq, n, Val::i32(1 << 31));
        let minus = b.cmp(CmpOp::Eq, d, all);
        b.and(min, minus)
    } else {
        Val::i1(false)
    };
    let bad = b.or(zero, overflow);
    let safe = b.select(bad, one, d);
    let (div, rem) = if signed { (BinOp::SDiv, BinOp::SRem) } else { (BinOp::UDiv, BinOp::URem) };
    let q = b.bin(div, n, safe);
    let r = b.bin(rem, n, safe);
    let by_zero = if signed {
        let negative = b.cmp(CmpOp::Slt, n, zero_value);
        b.select(negative, one, all)
    } else {
        all
    };
    let q = b.select(overflow, n, q);
    let q = b.select(zero, by_zero, q);
    let r = b.select(overflow, zero_value, r);
    let r = b.select(zero, n, r);
    let (q, r) = (b.sext(q, Ty::I64), b.sext(r, Ty::I64));
    b.set(to.0, q);
    b.set(to.1, r);
}

/// `lwl`, `ldr` and the others: merge part of the aligned word or doubleword
/// containing the address with part of a register. Little endian, so the right
/// ones take the bytes from the address to the end.
fn partial(b: &mut Builder, i: Insn) {
    use Op::*;
    let a = address(b, i);
    let ty = if matches!(i.op, Ldl | Ldr | Sdl | Sdr) { Ty::I64 } else { Ty::I32 };
    let last = ty.bytes() - 1;
    let aligned = b.and(a, Val::i32(!last));
    let mut at = b.and(a, Val::i32(last));
    let left = matches!(i.op, Lwl | Ldl | Swl | Sdl);
    if left {
        at = b.sub(Val::i32(last), at);
    }
    let shift = b.bin(BinOp::Shl, at, Val::i32(3));
    let shift = if ty == Ty::I64 { b.zext(shift, Ty::I64) } else { shift };
    let mem = b.load(aligned, ty);
    let reg = if ty == Ty::I64 { get(b, i.rt()) } else { low(b, i.rt()) };
    let all = Val::Const(ty.mask(), ty);
    let load = matches!(i.op, Lwl | Lwr | Ldl | Ldr);
    let (old, new) = if load { (reg, mem) } else { (mem, reg) };
    // Loading to the left moves memory up, storing to the left moves the
    // register down.
    let by = if left == load { BinOp::Shl } else { BinOp::LShr };
    let mask = b.bin(by, all, shift);
    let moved = b.bin(by, new, shift);
    let kept = b.not(mask);
    let kept = b.and(old, kept);
    let v = b.or(kept, moved);
    if !load {
        b.store(aligned, v);
    } else if ty == Ty::I64 {
        set(b, i.rt(), v);
    } else {
        set_low(b, i.rt(), v);
    }
}

fn helper(b: &mut Builder, name: &'static str, args: Vec<Val>, ty: Ty) -> Val {
    b.intrinsic_val(name, args, ty)
}

/// The condition of a trap instruction.
fn trap_condition(b: &mut Builder, i: Insn) -> Val {
    use Op::*;
    let x = get(b, i.rs());
    let y = if matches!(i.op, Tgei | Tgeiu | Tlti | Tltiu | Teqi | Tnei) {
        i64c(wide(i.simm()))
    } else {
        get(b, i.rt())
    };
    match i.op {
        Tge | Tgei => b.cmp(CmpOp::Sle, y, x),
        Tgeu | Tgeiu => b.cmp(CmpOp::Ule, y, x),
        Tlt | Tlti => b.cmp(CmpOp::Slt, x, y),
        Tltu | Tltiu => b.cmp(CmpOp::Ult, x, y),
        Teq | Teqi => b.cmp(CmpOp::Eq, x, y),
        _ => b.cmp(CmpOp::Ne, x, y),
    }
}

fn is_trap(op: Op) -> bool {
    use Op::*;
    matches!(op, Tge | Tgeu | Tlt | Tltu | Teq | Tne | Tgei | Tgeiu | Tlti | Tltiu | Teqi | Tnei)
}

/// Everything but transfers of control.
fn simple(b: &mut Builder, i: Insn) {
    use Op::*;
    let (rs, rt, rd) = (i.rs(), i.rt(), i.rd());
    match i.op {
        Sll | Srl | Sra => {
            let v = low(b, rt);
            let v = b.bin(shift_op(i.op), v, Val::i32(i.shamt()));
            set_low(b, rd, v);
        }
        Sllv | Srlv | Srav => {
            let (v, n) = (low(b, rt), low(b, rs));
            let n = b.and(n, Val::i32(31));
            let v = b.bin(shift_op(i.op), v, n);
            set_low(b, rd, v);
        }
        Dsll | Dsrl | Dsra | Dsll32 | Dsrl32 | Dsra32 => {
            let v = get(b, rt);
            let more = if matches!(i.op, Dsll32 | Dsrl32 | Dsra32) { 32 } else { 0 };
            let v = b.bin(shift_op(i.op), v, i64c((i.shamt() + more) as u64));
            set(b, rd, v);
        }
        Dsllv | Dsrlv | Dsrav => {
            let (v, n) = (get(b, rt), get(b, rs));
            let n = b.and(n, i64c(63));
            let v = b.bin(shift_op(i.op), v, n);
            set(b, rd, v);
        }
        Add | Addu | Sub | Subu => {
            let (x, y) = (low(b, rs), low(b, rt));
            let v = if matches!(i.op, Add | Addu) { b.add(x, y) } else { b.sub(x, y) };
            set_low(b, rd, v);
        }
        Dadd | Daddu | Dsub | Dsubu | And | Or | Xor | Nor | Slt | Sltu => {
            let (x, y) = (get(b, rs), get(b, rt));
            let v = match i.op {
                Dadd | Daddu => b.add(x, y),
                Dsub | Dsubu => b.sub(x, y),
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
        Movz | Movn => {
            let (x, y, old) = (get(b, rs), get(b, rt), get(b, rd));
            let c = b.cmp(if i.op == Movz { CmpOp::Eq } else { CmpOp::Ne }, y, i64c(0));
            let v = b.select(c, x, old);
            set(b, rd, v);
        }
        Addi | Addiu => {
            let x = low(b, rs);
            let v = b.add(x, Val::i32(i.simm()));
            set_low(b, rt, v);
        }
        Daddi | Daddiu | Slti | Sltiu | Andi | Ori | Xori => {
            let x = get(b, rs);
            let signed = i64c(wide(i.simm()));
            let unsigned = i64c(i.imm() as u64);
            let v = match i.op {
                Daddi | Daddiu => b.add(x, signed),
                Slti => flag(b, CmpOp::Slt, x, signed),
                Sltiu => flag(b, CmpOp::Ult, x, signed),
                Andi => b.and(x, unsigned),
                Ori => b.or(x, unsigned),
                _ => b.xor(x, unsigned),
            };
            set(b, rt, v);
        }
        Lui => set(b, rt, i64c(wide(i.imm() << 16))),
        Mfhi | Mflo | Mfhi1 | Mflo1 | Mfsa => {
            let from = match i.op {
                Mfhi => HI,
                Mflo => LO,
                Mfhi1 => HI1,
                Mflo1 => LO1,
                _ => SA,
            };
            let v = b.reg(from, Ty::I64);
            set(b, rd, v);
        }
        Mthi | Mtlo | Mthi1 | Mtlo1 | Mtsa => {
            let v = get(b, rs);
            let to = match i.op {
                Mthi => HI,
                Mtlo => LO,
                Mthi1 => HI1,
                Mtlo1 => LO1,
                _ => SA,
            };
            b.set(to, v);
        }
        // The amount of the next `qfsrv`, in bits.
        Mtsab | Mtsah => {
            let v = get(b, rs);
            let (mask, unit) = if i.op == Mtsab { (15, 3) } else { (7, 4) };
            let v = b.and(v, i64c(mask));
            let v = b.xor(v, i64c(i.imm() as u64 & mask));
            let v = b.bin(BinOp::Shl, v, i64c(unit));
            b.set(SA, v);
        }
        Mult => multiply(b, i, CastOp::SExt, (LO, HI)),
        Multu => multiply(b, i, CastOp::ZExt, (LO, HI)),
        Mult1 => multiply(b, i, CastOp::SExt, (LO1, HI1)),
        Multu1 => multiply(b, i, CastOp::ZExt, (LO1, HI1)),
        Div => divide(b, i, true, (LO, HI)),
        Divu => divide(b, i, false, (LO, HI)),
        Div1 => divide(b, i, true, (LO1, HI1)),
        Divu1 => divide(b, i, false, (LO1, HI1)),
        Lb | Lbu | Lh | Lhu | Lw | Lwu => {
            let a = address(b, i);
            let (ty, extend) = match i.op {
                Lb => (Ty::I8, CastOp::SExt),
                Lbu => (Ty::I8, CastOp::ZExt),
                Lh => (Ty::I16, CastOp::SExt),
                Lhu => (Ty::I16, CastOp::ZExt),
                Lwu => (Ty::I32, CastOp::ZExt),
                _ => (Ty::I32, CastOp::SExt),
            };
            let v = b.load(a, ty);
            let v = b.cast(extend, v, Ty::I64);
            set(b, rt, v);
        }
        Ld => {
            let a = address(b, i);
            let v = b.load(a, Ty::I64);
            set(b, rt, v);
        }
        Sb | Sh | Sw | Sd => {
            let a = address(b, i);
            let v = get(b, rt);
            let v = match i.op {
                Sb => b.trunc(v, Ty::I8),
                Sh => b.trunc(v, Ty::I16),
                Sw => b.trunc(v, Ty::I32),
                _ => v,
            };
            b.store(a, v);
        }
        // 128 bits, from and to an aligned address.
        Lq | Sq | Lqc2 | Sqc2 => {
            let a = address(b, i);
            let a = b.and(a, Val::i32(!15));
            let above = b.add(a, Val::i32(8));
            match i.op {
                Lq => {
                    let (x, y) = (b.load(a, Ty::I64), b.load(above, Ty::I64));
                    set(b, rt, x);
                    set_upper(b, rt, y);
                }
                Sq => {
                    let (x, y) = (get(b, rt), get_upper(b, rt));
                    b.store(a, x);
                    b.store(above, y);
                }
                Lqc2 => {
                    let (x, y) = (b.load(a, Ty::I64), b.load(above, Ty::I64));
                    b.intrinsic(VSET, vec![Val::i32(2 * rt), x]);
                    b.intrinsic(VSET, vec![Val::i32(2 * rt + 1), y]);
                }
                _ => {
                    let x = helper(b, VGET, vec![Val::i32(2 * rt)], Ty::I64);
                    b.store(a, x);
                    let y = helper(b, VGET, vec![Val::i32(2 * rt + 1)], Ty::I64);
                    b.store(above, y);
                }
            }
        }
        Lwl | Lwr | Swl | Swr | Ldl | Ldr | Sdl | Sdr => partial(b, i),
        Sync | Cache | Pref => {}
        Mfc0 => {
            let v = helper(b, MFC0, vec![Val::i32(rd)], Ty::I32);
            set_low(b, rt, v);
        }
        Mtc0 => {
            let v = low(b, rt);
            b.intrinsic(MTC0, vec![Val::i32(rd), v]);
        }
        Cop0 => b.intrinsic(COP0, vec![Val::i32(i.word & 63)]),
        Mfc1 => {
            let v = b.reg(f(rd), Ty::I32);
            set_low(b, rt, v);
        }
        Mtc1 => {
            let v = low(b, rt);
            b.set(f(rd), v);
        }
        Cfc1 => {
            let v = helper(b, CFC1, vec![Val::i32(rd)], Ty::I32);
            set_low(b, rt, v);
        }
        Ctc1 => {
            let v = low(b, rt);
            b.intrinsic(CTC1, vec![Val::i32(rd), v]);
        }
        Lwc1 => {
            let a = address(b, i);
            let v = b.load(a, Ty::I32);
            b.set(f(rt), v);
        }
        Swc1 => {
            let a = address(b, i);
            let v = b.reg(f(rt), Ty::I32);
            b.store(a, v);
        }
        Fpu => b.intrinsic(FPU, vec![Val::i32(i.word)]),
        Qmfc2 => {
            let x = helper(b, VGET, vec![Val::i32(2 * rd)], Ty::I64);
            set(b, rt, x);
            let y = helper(b, VGET, vec![Val::i32(2 * rd + 1)], Ty::I64);
            set_upper(b, rt, y);
        }
        Qmtc2 => {
            let (x, y) = (get(b, rt), get_upper(b, rt));
            b.intrinsic(VSET, vec![Val::i32(2 * rd), x]);
            b.intrinsic(VSET, vec![Val::i32(2 * rd + 1), y]);
        }
        Cfc2 => {
            let v = helper(b, CFC2, vec![Val::i32(rd)], Ty::I32);
            set_low(b, rt, v);
        }
        Ctc2 => {
            let v = low(b, rt);
            b.intrinsic(CTC2, vec![Val::i32(rd), v]);
        }
        Vu => b.intrinsic(VU, vec![Val::i32(i.word)]),
        Mmi => b.intrinsic(MMI, vec![Val::i32(i.word)]),
        _ => unreachable!("handled by the caller: {:?}", i.op),
    }
}

fn trap(at: CodeAddr, name: &'static str, code: u32) -> Lifted {
    Lifted {
        at,
        size: 4,
        pre: vec![],
        cond: None,
        body: vec![],
        flow: Flow::Syscall { name, args: vec![Val::i32(code)], next: at.offset(4) },
        tmps: 0,
    }
}

/// `slot` is the word after `i`, needed if `i` is a branch or jump.
pub fn lift(at: CodeAddr, i: Insn, slot: Option<Insn>) -> Lifted {
    use Op::*;
    let addr = at.addr as u32;
    let mut b = Builder::new();
    match i.op {
        Syscall => return trap(at, SYSCALL, i.word >> 6 & 0xf_ffff),
        Break => return trap(at, BREAK, i.word >> 6 & 0xf_ffff),
        Undefined => return trap(at, UNDEFINED, i.word),
        op if is_trap(op) => {
            let cond = trap_condition(&mut b, i);
            let flow = Flow::Syscall { name: TRAP, args: vec![Val::i32(i.word)], next: at.offset(4) };
            let tmps = b.tmps;
            return Lifted { at, size: 4, pre: b.take(), cond: Some(cond), body: vec![], flow, tmps };
        }
        Eret => {
            let target = helper(&mut b, ERET, vec![], Ty::I32);
            let flow = Flow::Indirect { target, mode: Val::Const(0, Ty::I8), known: vec![] };
            let tmps = b.tmps;
            return Lifted { at, size: 4, pre: vec![], cond: None, body: b.take(), flow, tmps };
        }
        _ if !i.has_delay_slot() => {
            simple(&mut b, i);
            let tmps = b.tmps;
            return Lifted { at, size: 4, pre: vec![], cond: None, body: b.take(), flow: Flow::Next, tmps };
        }
        _ => {}
    }
    // A transfer in a delay slot has no sensible meaning.
    let slot = match slot {
        Some(s) if !s.has_delay_slot() && !matches!(s.op, Syscall | Undefined | Eret) && !is_trap(s.op) => s,
        _ => return trap(at, UNDEFINED, i.word),
    };

    // Read the operands before anything changes them.
    let cond = match i.op {
        Beq | Bne | Beql | Bnel => {
            let (x, y) = (get(&mut b, i.rs()), get(&mut b, i.rt()));
            Some(b.cmp(if matches!(i.op, Beq | Beql) { CmpOp::Eq } else { CmpOp::Ne }, x, y))
        }
        Bc0f | Bc0t | Bc0fl | Bc0tl | Bc1f | Bc1t | Bc1fl | Bc1tl => {
            let name = if matches!(i.op, Bc0f | Bc0t | Bc0fl | Bc0tl) { CPCOND0 } else { FCC };
            let v = helper(&mut b, name, vec![], Ty::I32);
            let op = if matches!(i.op, Bc0t | Bc0tl | Bc1t | Bc1tl) { CmpOp::Ne } else { CmpOp::Eq };
            Some(b.cmp(op, v, Val::i32(0)))
        }
        // VU0 runs no microprograms, so it is never busy.
        Bc2f | Bc2fl => Some(Val::i1(true)),
        Bc2t | Bc2tl => Some(Val::i1(false)),
        Blez | Bgtz | Bltz | Bgez | Bltzal | Bgezal | Blezl | Bgtzl | Bltzl | Bgezl | Bltzall | Bgezall => {
            let x = get(&mut b, i.rs());
            let zero = i64c(0);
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
        let t = low(&mut b, i.rs());
        b.and(t, Val::i32(!3))
    });
    let next = at.offset(8);
    let link = match i.op {
        Jal | Bltzal | Bgezal | Bltzall | Bgezall => RA,
        Jalr => i.rd(),
        _ => 0,
    };
    set(&mut b, link, i64c(wide(addr.wrapping_add(8))));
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
