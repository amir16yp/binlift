//! A small typed register-transfer IR.
//!
//! One guest instruction becomes one [`Lifted`]. Temporaries are single
//! assignment and local to their instruction; values cross instructions only
//! through guest registers and memory.

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Ty {
    I1,
    I8,
    I16,
    I32,
    I64,
}

impl Ty {
    pub const fn bits(self) -> u32 {
        match self {
            Ty::I1 => 1,
            Ty::I8 => 8,
            Ty::I16 => 16,
            Ty::I32 => 32,
            Ty::I64 => 64,
        }
    }
    pub const fn mask(self) -> u64 {
        u64::MAX >> (64 - self.bits())
    }
    /// Size in memory. `I1` is stored as a byte.
    pub const fn bytes(self) -> u32 {
        self.bits().div_ceil(8)
    }
    pub const fn sign_extend(self, v: u64) -> i64 {
        let s = 64 - self.bits();
        ((v << s) as i64) >> s
    }
}

impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "i{}", self.bits())
    }
}

/// Index into [`crate::Architecture::registers`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub struct RegId(pub u16);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Val {
    Tmp(u32, Ty),
    Const(u64, Ty),
}

impl Val {
    pub const fn ty(self) -> Ty {
        match self {
            Val::Tmp(_, t) | Val::Const(_, t) => t,
        }
    }
    pub const fn as_const(self) -> Option<u64> {
        match self {
            Val::Const(c, _) => Some(c),
            _ => None,
        }
    }
    pub const fn i32(v: u32) -> Val {
        Val::Const(v as u64, Ty::I32)
    }
    pub const fn i1(v: bool) -> Val {
        Val::Const(v as u64, Ty::I1)
    }
}

/// Shift amounts must be below the operand width; lifters are responsible for
/// widening or clamping where the guest allows more. Likewise divisors must not
/// be zero, and signed divisions must not overflow.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    And,
    Or,
    Xor,
    Shl,
    LShr,
    AShr,
    UDiv,
    URem,
    SDiv,
    SRem,
}

impl BinOp {
    pub fn eval(self, ty: Ty, a: u64, b: u64) -> u64 {
        let over = b >= ty.bits() as u64;
        let (sa, sb) = (ty.sign_extend(a), ty.sign_extend(b));
        let r = match self {
            BinOp::Add => a.wrapping_add(b),
            BinOp::Sub => a.wrapping_sub(b),
            BinOp::Mul => a.wrapping_mul(b),
            BinOp::And => a & b,
            BinOp::Or => a | b,
            BinOp::Xor => a ^ b,
            BinOp::Shl | BinOp::LShr if over => 0,
            BinOp::Shl => a << b,
            BinOp::LShr => a >> b,
            BinOp::AShr => (sa >> b.min(ty.bits() as u64 - 1)) as u64,
            BinOp::UDiv => a.checked_div(b).unwrap_or(0),
            BinOp::URem => a.checked_rem(b).unwrap_or(0),
            BinOp::SDiv => sa.checked_div(sb).unwrap_or(0) as u64,
            BinOp::SRem => sa.checked_rem(sb).unwrap_or(0) as u64,
        };
        r & ty.mask()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum CmpOp {
    Eq,
    Ne,
    Ult,
    Ule,
    Slt,
    Sle,
}

impl CmpOp {
    pub fn eval(self, ty: Ty, a: u64, b: u64) -> bool {
        let (sa, sb) = (ty.sign_extend(a), ty.sign_extend(b));
        match self {
            CmpOp::Eq => a == b,
            CmpOp::Ne => a != b,
            CmpOp::Ult => a < b,
            CmpOp::Ule => a <= b,
            CmpOp::Slt => sa < sb,
            CmpOp::Sle => sa <= sb,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum CastOp {
    ZExt,
    SExt,
    Trunc,
}

impl CastOp {
    pub fn eval(self, from: Ty, to: Ty, v: u64) -> u64 {
        match self {
            CastOp::SExt => from.sign_extend(v) as u64 & to.mask(),
            _ => v & to.mask(),
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Expr {
    Reg(RegId),
    /// A plain copy; passes leave these behind when they fold something.
    Copy(Val),
    Bin(BinOp, Val, Val),
    Cmp(CmpOp, Val, Val),
    Select(Val, Val, Val),
    Cast(CastOp, Val),
    /// Little-endian load of the statement's type. The address is passed to
    /// the bus unmodified, including misaligned low bits.
    Load(Val),
    /// Architecture helper that may read or write any guest register.
    Intrinsic(&'static str, Vec<Val>),
    /// Architecture helper that only computes a value from its arguments. All
    /// types involved are `I32` or `I64`.
    Pure(&'static str, Vec<Val>),
}

impl Expr {
    pub fn operands(&self) -> Vec<Val> {
        match self {
            Expr::Reg(_) => vec![],
            Expr::Copy(a) | Expr::Cast(_, a) | Expr::Load(a) => vec![*a],
            Expr::Bin(_, a, b) | Expr::Cmp(_, a, b) => vec![*a, *b],
            Expr::Select(a, b, c) => vec![*a, *b, *c],
            Expr::Intrinsic(_, v) | Expr::Pure(_, v) => v.clone(),
        }
    }
    /// Loads count as effects: on real hardware reading I/O can matter.
    pub fn has_effect(&self) -> bool {
        matches!(self, Expr::Load(_) | Expr::Intrinsic(..))
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Stmt {
    Let(u32, Ty, Expr),
    SetReg(RegId, Val),
    Store {
        addr: Val,
        val: Val,
    },
    /// Let this many cycles (`I32`) pass. For machines where the exact time of
    /// an access matters; the others are charged through `Platform::cycles`.
    Spend(Val),
    Intrinsic(&'static str, Vec<Val>),
}

/// A code address plus the decoder mode it runs in (ARM = 0, Thumb = 1; for x86
/// see its crate; an ISA without modes always uses 0).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub struct CodeAddr {
    pub addr: u64,
    pub mode: u8,
}

impl CodeAddr {
    pub const fn new(addr: u64, mode: u8) -> Self {
        CodeAddr { addr, mode }
    }
    pub const fn offset(self, by: u64) -> Self {
        CodeAddr { addr: self.addr.wrapping_add(by), mode: self.mode }
    }
}

impl fmt::Display for CodeAddr {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:08x}", self.addr)?;
        if self.mode != 0 {
            write!(f, "_m{}", self.mode)?;
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Flow {
    Next,
    Jump(CodeAddr),
    Call {
        target: CodeAddr,
        ret: CodeAddr,
    },
    /// Computed jump, including returns. `known` lists targets recovered by
    /// analysis; it is a hint, so an incomplete list is still correct.
    ///
    /// With a [banked](crate::Banking) image, `target` is an address as the CPU
    /// sees it, and the runtime finds the bank. `known` has image addresses.
    Indirect {
        target: Val,
        mode: Val,
        known: Vec<CodeAddr>,
    },
    IndirectCall {
        target: Val,
        mode: Val,
        ret: CodeAddr,
    },
    /// Traps to the platform, which normally resumes at `next`.
    Syscall {
        name: &'static str,
        args: Vec<Val>,
        next: CodeAddr,
    },
}

/// The semantics of one guest instruction: run `pre`; if `cond` is absent or
/// true run `body` and follow `flow`; otherwise continue after the instruction.
#[derive(Clone, PartialEq, Debug)]
pub struct Lifted {
    pub at: CodeAddr,
    pub size: u32,
    pub pre: Vec<Stmt>,
    pub cond: Option<Val>,
    pub body: Vec<Stmt>,
    pub flow: Flow,
    pub tmps: u32,
}

impl Lifted {
    pub fn next(&self) -> CodeAddr {
        self.at.offset(self.size as u64)
    }
    /// True if control can reach the following instruction without a transfer.
    pub fn falls_through(&self) -> bool {
        self.cond.is_some() || self.flow == Flow::Next
    }
}
