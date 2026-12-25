//! Statement builder with constant folding.

use crate::ir::*;

#[derive(Default)]
pub struct Builder {
    pub stmts: Vec<Stmt>,
    pub tmps: u32,
}

impl Builder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Detach the statements so far, keeping temporary numbering.
    pub fn take(&mut self) -> Vec<Stmt> {
        std::mem::take(&mut self.stmts)
    }

    pub fn emit(&mut self, ty: Ty, e: Expr) -> Val {
        let t = self.tmps;
        self.tmps += 1;
        self.stmts.push(Stmt::Let(t, ty, e));
        Val::Tmp(t, ty)
    }

    pub fn reg(&mut self, r: RegId, ty: Ty) -> Val {
        self.emit(ty, Expr::Reg(r))
    }
    pub fn set(&mut self, r: RegId, v: Val) {
        self.stmts.push(Stmt::SetReg(r, v));
    }

    pub fn bin(&mut self, op: BinOp, a: Val, b: Val) -> Val {
        let ty = a.ty();
        assert_eq!(ty, b.ty(), "operand types differ in {op:?}");
        match (op, a.as_const(), b.as_const()) {
            (_, Some(x), Some(y)) => return Val::Const(op.eval(ty, x, y), ty),
            (BinOp::And, _, Some(0)) => return b,
            (BinOp::And, _, Some(m)) if m == ty.mask() => return a,
            (BinOp::Mul | BinOp::And | BinOp::UDiv | BinOp::URem | BinOp::SDiv | BinOp::SRem, ..) => {}
            (_, _, Some(0)) => return a,
            (BinOp::Add | BinOp::Or | BinOp::Xor, Some(0), _) => return b,
            _ => {}
        }
        self.emit(ty, Expr::Bin(op, a, b))
    }
    pub fn add(&mut self, a: Val, b: Val) -> Val {
        self.bin(BinOp::Add, a, b)
    }
    pub fn sub(&mut self, a: Val, b: Val) -> Val {
        self.bin(BinOp::Sub, a, b)
    }
    pub fn and(&mut self, a: Val, b: Val) -> Val {
        self.bin(BinOp::And, a, b)
    }
    pub fn or(&mut self, a: Val, b: Val) -> Val {
        self.bin(BinOp::Or, a, b)
    }
    pub fn xor(&mut self, a: Val, b: Val) -> Val {
        self.bin(BinOp::Xor, a, b)
    }
    pub fn not(&mut self, a: Val) -> Val {
        self.xor(a, Val::Const(a.ty().mask(), a.ty()))
    }

    pub fn cmp(&mut self, op: CmpOp, a: Val, b: Val) -> Val {
        assert_eq!(a.ty(), b.ty());
        if let (Some(x), Some(y)) = (a.as_const(), b.as_const()) {
            return Val::i1(op.eval(a.ty(), x, y));
        }
        self.emit(Ty::I1, Expr::Cmp(op, a, b))
    }
    pub fn select(&mut self, c: Val, a: Val, b: Val) -> Val {
        match c.as_const() {
            Some(0) => b,
            Some(_) => a,
            None if a == b => a,
            None => self.emit(a.ty(), Expr::Select(c, a, b)),
        }
    }
    pub fn cast(&mut self, op: CastOp, v: Val, to: Ty) -> Val {
        if v.ty() == to {
            return v;
        }
        match v.as_const() {
            Some(c) => Val::Const(op.eval(v.ty(), to, c), to),
            None => self.emit(to, Expr::Cast(op, v)),
        }
    }
    pub fn zext(&mut self, v: Val, to: Ty) -> Val {
        self.cast(CastOp::ZExt, v, to)
    }
    pub fn sext(&mut self, v: Val, to: Ty) -> Val {
        self.cast(CastOp::SExt, v, to)
    }
    pub fn trunc(&mut self, v: Val, to: Ty) -> Val {
        self.cast(CastOp::Trunc, v, to)
    }
    /// Extract one bit as an `I1`.
    pub fn bit(&mut self, v: Val, n: u32) -> Val {
        let s = self.bin(BinOp::LShr, v, Val::Const(n as u64, v.ty()));
        self.trunc(s, Ty::I1)
    }
    pub fn load(&mut self, addr: Val, ty: Ty) -> Val {
        self.emit(ty, Expr::Load(addr))
    }
    pub fn store(&mut self, addr: Val, val: Val) {
        self.stmts.push(Stmt::Store { addr, val });
    }
    pub fn spend(&mut self, cycles: Val) {
        if cycles.as_const() != Some(0) {
            self.stmts.push(Stmt::Spend(cycles));
        }
    }
    pub fn intrinsic(&mut self, name: &'static str, args: Vec<Val>) {
        self.stmts.push(Stmt::Intrinsic(name, args));
    }
    pub fn intrinsic_val(&mut self, name: &'static str, args: Vec<Val>, ty: Ty) -> Val {
        self.emit(ty, Expr::Intrinsic(name, args))
    }
    /// See [`Expr::Pure`].
    pub fn pure(&mut self, name: &'static str, args: Vec<Val>, ty: Ty) -> Val {
        self.emit(ty, Expr::Pure(name, args))
    }
}
