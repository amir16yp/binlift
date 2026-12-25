//! Direct evaluation of the IR.
//!
//! The runtime uses this to execute code that was not lifted ahead of time
//! (RAM routines, undiscovered functions), so interpreted and compiled code
//! share one definition of every instruction.

use crate::ir::*;

pub trait Host {
    fn reg(&mut self, r: RegId) -> u64;
    fn set_reg(&mut self, r: RegId, v: u64);
    fn load(&mut self, addr: u64, ty: Ty) -> u64;
    fn store(&mut self, addr: u64, ty: Ty, v: u64);
    /// Also evaluates [`Expr::Pure`].
    fn intrinsic(&mut self, name: &'static str, args: &[u64]) -> u64;
    /// See [`Stmt::Spend`].
    fn spend(&mut self, _cycles: u64) {}
}

/// Where control goes after an instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Goto {
        addr: u64,
        mode: u8,
    },
    /// Set the PC to `next`, then invoke the named trap.
    Syscall {
        name: &'static str,
        arg: u64,
        next: CodeAddr,
    },
}

#[derive(Default)]
pub struct Evaluator {
    tmps: Vec<u64>,
}

impl Evaluator {
    fn val(&self, v: Val) -> u64 {
        match v {
            Val::Const(c, _) => c,
            Val::Tmp(t, _) => self.tmps[t as usize],
        }
    }

    fn run(&mut self, stmts: &[Stmt], h: &mut impl Host) {
        for s in stmts {
            match s {
                Stmt::Let(t, ty, e) => {
                    let v = match e {
                        Expr::Reg(r) => h.reg(*r),
                        Expr::Copy(a) => self.val(*a),
                        Expr::Bin(op, a, b) => op.eval(*ty, self.val(*a), self.val(*b)),
                        Expr::Cmp(op, a, b) => op.eval(a.ty(), self.val(*a), self.val(*b)) as u64,
                        Expr::Select(c, a, b) => self.val(if self.val(*c) != 0 { *a } else { *b }),
                        Expr::Cast(op, a) => op.eval(a.ty(), *ty, self.val(*a)),
                        Expr::Load(a) => h.load(self.val(*a), *ty),
                        Expr::Intrinsic(n, args) | Expr::Pure(n, args) => {
                            let args: Vec<u64> = args.iter().map(|a| self.val(*a)).collect();
                            h.intrinsic(n, &args)
                        }
                    };
                    self.tmps[*t as usize] = v & ty.mask();
                }
                Stmt::SetReg(r, v) => h.set_reg(*r, self.val(*v)),
                Stmt::Store { addr, val } => h.store(self.val(*addr), val.ty(), self.val(*val)),
                Stmt::Spend(n) => h.spend(self.val(*n)),
                Stmt::Intrinsic(n, args) => {
                    let args: Vec<u64> = args.iter().map(|a| self.val(*a)).collect();
                    h.intrinsic(n, &args);
                }
            }
        }
    }

    pub fn step(&mut self, i: &Lifted, h: &mut impl Host) -> Next {
        if self.tmps.len() < i.tmps as usize {
            self.tmps.resize(i.tmps as usize, 0);
        }
        let goto = |a: CodeAddr| Next::Goto { addr: a.addr, mode: a.mode };
        self.run(&i.pre, h);
        if i.cond.is_some_and(|c| self.val(c) == 0) {
            return goto(i.next());
        }
        self.run(&i.body, h);
        match &i.flow {
            Flow::Next => goto(i.next()),
            Flow::Jump(t) | Flow::Call { target: t, .. } => goto(*t),
            Flow::Indirect { target, mode, .. } | Flow::IndirectCall { target, mode, .. } => {
                Next::Goto { addr: self.val(*target), mode: self.val(*mode) as u8 }
            }
            Flow::Syscall { name, args, next } => {
                Next::Syscall { name, arg: args.first().map_or(0, |a| self.val(*a)), next: *next }
            }
        }
    }
}
