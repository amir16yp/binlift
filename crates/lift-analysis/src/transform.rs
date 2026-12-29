//! Optional rewrites that undo compiler and ISA artefacts.
//!
//! They exist for readers and decompilers downstream. Each preserves
//! behaviour, works on its own, and combines with the others in any order
//! ([`TRANSFORMS`] lists the most effective one).

use lift_core::*;
use std::collections::{BTreeMap, HashMap, HashSet};

pub struct Context<'a> {
    pub arch: &'a dyn Architecture,
    pub image: &'a Image,
    /// What the file says beyond its code, where that was gathered.
    pub facts: &'a crate::pointers::Facts,
}

pub trait Transform: Sync {
    fn name(&self) -> &'static str;
    fn describe(&self) -> &'static str;
    /// Rewrite the program and return how many sites changed.
    fn run(&self, p: &mut Program, cx: &Context) -> usize;
    /// Experimental ones run only when asked for by name.
    fn experimental(&self) -> bool {
        false
    }
    /// Findings to write out beside the lifted program.
    fn report(&self, _: &Program, _: &Context) -> Option<String> {
        None
    }
}

pub static TRANSFORMS: [&dyn Transform; 5] =
    [&LiteralPools, &CallVeneers, &Constants, &DeadCode, &crate::pointers::FindPointers];

fn insns(p: &mut Program) -> impl Iterator<Item = &mut Lifted> {
    p.functions.values_mut().flat_map(|f| f.blocks.values_mut()).flat_map(|b| &mut b.insns)
}

/// Replaces loads from constant pools with the constants.
pub struct LiteralPools;

impl Transform for LiteralPools {
    fn name(&self) -> &'static str {
        "literal-pools"
    }
    fn describe(&self) -> &'static str {
        "replace constant pool loads with their values"
    }
    fn run(&self, p: &mut Program, cx: &Context) -> usize {
        if cx.arch.loads_take_time() {
            return 0;
        }
        let mut n = 0;
        for i in insns(p) {
            let at = i.at;
            for s in i.pre.iter_mut().chain(&mut i.body) {
                if let Stmt::Let(_, ty, e) = s {
                    if let Expr::Load(Val::Const(a, _)) = e {
                        let a = cx.arch.bus_address(*a, *ty);
                        if let Some(v) = cx.image.read_const_from(at, a, *ty) {
                            *e = Expr::Copy(Val::Const(v, *ty));
                            n += 1;
                        }
                    }
                }
            }
        }
        n
    }
}

/// Inlines functions that only forward to an address in a register, such as
/// libgcc's `_call_via_rX` and linker long-branch veneers.
pub struct CallVeneers;

/// The combined effect of a straight run of unconditional instructions ending
/// in an indirect jump, ready to be appended to a call to it.
pub(crate) struct Inlined {
    stmts: Vec<Stmt>,
    tmps: u32,
    target: Val,
    mode: Val,
}

fn shift_val(v: Val, by: u32) -> Val {
    match v {
        Val::Tmp(t, ty) => Val::Tmp(t + by, ty),
        c => c,
    }
}

fn map_expr(e: &mut Expr, f: &mut impl FnMut(Val) -> Val) {
    match e {
        Expr::Reg(_) => {}
        Expr::Copy(a) | Expr::Cast(_, a) | Expr::Load(a) => *a = f(*a),
        Expr::Bin(_, a, b) | Expr::Cmp(_, a, b) => (*a, *b) = (f(*a), f(*b)),
        Expr::Select(a, b, c) => (*a, *b, *c) = (f(*a), f(*b), f(*c)),
        Expr::Intrinsic(_, v) | Expr::Pure(_, v) => v.iter_mut().for_each(|a| *a = f(*a)),
    }
}

/// Apply `f` to every value a statement reads.
fn map_stmt(s: &mut Stmt, f: &mut impl FnMut(Val) -> Val) {
    match s {
        Stmt::Let(_, _, e) => map_expr(e, f),
        Stmt::SetReg(_, v) => *v = f(*v),
        Stmt::Store { addr, val } => (*addr, *val) = (f(*addr), f(*val)),
        Stmt::Spend(n) => *n = f(*n),
        Stmt::Intrinsic(_, v) => v.iter_mut().for_each(|a| *a = f(*a)),
    }
}

fn map_flow(flow: &mut Flow, f: &mut impl FnMut(Val) -> Val) {
    match flow {
        Flow::Indirect { target, mode, .. } | Flow::IndirectCall { target, mode, .. } => {
            (*target, *mode) = (f(*target), f(*mode))
        }
        Flow::Syscall { args, .. } => args.iter_mut().for_each(|a| *a = f(*a)),
        _ => {}
    }
}

impl Inlined {
    pub(crate) fn new<'i>(insns: impl IntoIterator<Item = &'i Lifted>) -> Option<Inlined> {
        let zero = Val::Const(0, Ty::I1);
        let mut v = Inlined { stmts: vec![], tmps: 0, target: zero, mode: zero };
        let mut done = false;
        for i in insns {
            if i.cond.is_some() || done {
                return None;
            }
            match i.flow {
                Flow::Next => {}
                Flow::Indirect { target, mode, .. } => {
                    (v.target, v.mode) = (shift_val(target, v.tmps), shift_val(mode, v.tmps));
                    done = true;
                }
                _ => return None,
            }
            v.stmts.extend(i.body.iter().map(|s| renumber(s, v.tmps)));
            v.tmps += i.tmps;
        }
        done.then_some(v)
    }

    /// Append to a call instruction. The caller sets the new flow from the
    /// returned target and mode.
    pub(crate) fn append_to(&self, i: &mut Lifted) -> (Val, Val) {
        i.body.extend(self.stmts.iter().map(|s| renumber(s, i.tmps)));
        let r = (shift_val(self.target, i.tmps), shift_val(self.mode, i.tmps));
        i.tmps += self.tmps;
        r
    }
}

fn renumber(s: &Stmt, by: u32) -> Stmt {
    let mut s = s.clone();
    if let Stmt::Let(t, ..) = &mut s {
        *t += by;
    }
    map_stmt(&mut s, &mut |x| shift_val(x, by));
    s
}

impl CallVeneers {
    fn recognise(f: &Function, image: &Image, link: Option<RegId>) -> Option<Inlined> {
        let b = f.blocks.values().next().filter(|_| f.blocks.len() == 1)?;
        if b.at != f.at || b.insns.len() > 3 {
            return None;
        }
        let harmless = |s: &Stmt| match s {
            // `bx lr` alone is an empty function, not a veneer.
            Stmt::Let(_, _, Expr::Reg(r)) => Some(*r) != link,
            Stmt::Let(_, ty, Expr::Load(Val::Const(a, _))) => image.read_const_from(f.at, *a, *ty).is_some(),
            Stmt::Let(_, _, e) => !e.has_effect(),
            Stmt::SetReg(..) => true,
            _ => false,
        };
        Inlined::new(&b.insns).filter(|v| v.stmts.iter().all(harmless))
    }
}

impl Transform for CallVeneers {
    fn name(&self) -> &'static str {
        "call-veneers"
    }
    fn describe(&self) -> &'static str {
        "turn calls through register veneers into indirect calls"
    }
    fn run(&self, p: &mut Program, cx: &Context) -> usize {
        let link = cx.arch.link_register();
        let veneers: HashMap<CodeAddr, Inlined> =
            p.functions.iter().filter_map(|(a, f)| Some((*a, Self::recognise(f, cx.image, link)?))).collect();
        let mut n = 0;
        for i in insns(p) {
            let Flow::Call { target, ret } = i.flow else { continue };
            let Some(v) = veneers.get(&target) else { continue };
            let (target, mode) = v.append_to(i);
            i.flow = Flow::IndirectCall { target, mode, ret };
            n += 1;
        }
        n
    }
}

/// Propagates constants through registers within each block, collapsing
/// multi-instruction constant synthesis and computed branches to fixed
/// addresses.
pub struct Constants;

type Known = HashMap<RegId, Val>;

impl Constants {
    fn fold(ty: Ty, e: &Expr) -> Option<Val> {
        let c = |v: &Val| v.as_const();
        let r = match e {
            Expr::Copy(v) => return Some(*v),
            Expr::Bin(op, a, b) => match (c(a), c(b)) {
                (Some(x), Some(y)) => op.eval(ty, x, y),
                (None, Some(0)) if !matches!(op, BinOp::And | BinOp::Mul) => return Some(*a),
                (Some(0), None) if matches!(op, BinOp::Add | BinOp::Or | BinOp::Xor) => return Some(*b),
                (Some(0), None) | (None, Some(0)) if matches!(op, BinOp::And | BinOp::Mul) => 0,
                _ => return None,
            },
            Expr::Cmp(op, a, b) => op.eval(a.ty(), c(a)?, c(b)?) as u64,
            Expr::Select(k, a, b) => return Some(if c(k)? != 0 { *a } else { *b }),
            Expr::Cast(op, a) => op.eval(a.ty(), ty, c(a)?),
            _ => return None,
        };
        Some(Val::Const(r, ty))
    }

    /// Returns the number of register reads and operations folded.
    fn stmts(stmts: &mut Vec<Stmt>, tmps: &mut HashMap<u32, Val>, regs: &mut Known, conditional: bool) -> usize {
        let mut n = 0;
        stmts.retain_mut(|s| {
            map_stmt(s, &mut |v| match v {
                Val::Tmp(t, _) => tmps.get(&t).copied().unwrap_or(v),
                v => v,
            });
            match s {
                Stmt::Let(t, ty, e) => {
                    let folded = if let Expr::Reg(r) = e { regs.get(r).copied() } else { Self::fold(*ty, e) };
                    if let Some(v) = folded {
                        tmps.insert(*t, v);
                        n += 1;
                        return false;
                    }
                    if matches!(e, Expr::Intrinsic(..)) {
                        regs.clear();
                    }
                }
                Stmt::SetReg(r, v) => {
                    let same = regs.get(r) == Some(v);
                    match v {
                        Val::Const(..) if !conditional || same => regs.insert(*r, *v),
                        _ => regs.remove(r),
                    };
                }
                Stmt::Store { .. } | Stmt::Spend(_) => {}
                Stmt::Intrinsic(..) => regs.clear(),
            }
            true
        });
        n
    }
}

impl Transform for Constants {
    fn name(&self) -> &'static str {
        "constants"
    }
    fn describe(&self) -> &'static str {
        "propagate constants through registers and make fixed branches direct"
    }
    fn run(&self, p: &mut Program, cx: &Context) -> usize {
        let mut n = 0;
        for b in p.functions.values_mut().flat_map(|f| f.blocks.values_mut()) {
            let mut regs = Known::new();
            for i in &mut b.insns {
                let mut tmps = HashMap::new();
                n += Self::stmts(&mut i.pre, &mut tmps, &mut regs, false);
                if let Some(Val::Tmp(t, _)) = i.cond {
                    i.cond = tmps.get(&t).copied().or(i.cond);
                }
                match i.cond.and_then(Val::as_const) {
                    Some(0) => {
                        i.cond = None;
                        i.body.clear();
                        i.flow = Flow::Next;
                    }
                    Some(_) => i.cond = None,
                    None => {}
                }
                n += Self::stmts(&mut i.body, &mut tmps, &mut regs, i.cond.is_some());
                map_flow(&mut i.flow, &mut |v| match v {
                    Val::Tmp(t, _) => tmps.get(&t).copied().unwrap_or(v),
                    v => v,
                });
                let at = i.at;
                let fixed =
                    |t: &Val, m: &Val| Some(CodeAddr::new(cx.image.resolve(at, t.as_const()?)?, m.as_const()? as u8));
                let direct = match &i.flow {
                    Flow::Indirect { target, mode, .. } => fixed(target, mode).map(Flow::Jump),
                    Flow::IndirectCall { target, mode, ret } => {
                        fixed(target, mode).map(|target| Flow::Call { target, ret: *ret })
                    }
                    _ => None,
                };
                if let Some(f) = direct {
                    i.flow = f;
                    n += 1;
                }
            }
        }
        n
    }
}

/// Removes condition flags nobody reads, and computations feeding only them.
/// Flags are assumed live wherever control leaves the function.
pub struct DeadCode;

impl DeadCode {
    /// Walk one instruction backwards, updating the live flags. With `prune`
    /// set, delete dead assignments and count them.
    fn backward(i: &mut Lifted, live: &mut HashSet<RegId>, flags: &HashSet<RegId>, prune: bool) -> usize {
        let mut n = 0;
        let conditional = i.cond.is_some();
        for (part, may_skip) in [(&mut i.body, conditional), (&mut i.pre, false)] {
            let mut keep = vec![true; part.len()];
            for (s, keep) in part.iter().zip(&mut keep).rev() {
                match s {
                    Stmt::SetReg(r, _) if flags.contains(r) => {
                        *keep = live.contains(r);
                        if !may_skip {
                            live.remove(r);
                        }
                    }
                    Stmt::Let(_, _, Expr::Reg(r)) if flags.contains(r) => {
                        live.insert(*r);
                    }
                    Stmt::Let(_, _, Expr::Intrinsic(..)) | Stmt::Intrinsic(..) => live.extend(flags),
                    _ => {}
                }
            }
            if prune {
                let mut keep = keep.into_iter();
                let before = part.len();
                part.retain(|_| keep.next().unwrap());
                n += before - part.len();
            }
        }
        n
    }

    fn unused_temporaries(i: &mut Lifted) {
        let mut used = HashSet::new();
        let mut mark = |v: Val| {
            if let Val::Tmp(t, _) = v {
                used.insert(t);
            }
            v
        };
        map_flow(&mut i.flow.clone(), &mut mark);
        i.cond.map(&mut mark);
        for part in [&mut i.body, &mut i.pre] {
            let mut keep: Vec<bool> = part
                .iter()
                .rev()
                .map(|s| {
                    let keep = !matches!(s, Stmt::Let(t, _, e) if !used.contains(t) && !e.has_effect());
                    if keep {
                        map_stmt(&mut s.clone(), &mut |v| {
                            if let Val::Tmp(t, _) = v {
                                used.insert(t);
                            }
                            v
                        });
                    }
                    keep
                })
                .collect();
            part.retain(|_| keep.pop().unwrap());
        }
    }
}

impl Transform for DeadCode {
    fn name(&self) -> &'static str {
        "dead-flags"
    }
    fn describe(&self) -> &'static str {
        "remove condition flag updates that are never read"
    }
    fn run(&self, p: &mut Program, cx: &Context) -> usize {
        let regs = cx.arch.registers().iter().enumerate();
        let flags: HashSet<RegId> = regs.filter(|(_, d)| d.ty == Ty::I1).map(|(n, _)| RegId(n as u16)).collect();
        let mut n = 0;
        for f in p.functions.values_mut() {
            let mut live_in: BTreeMap<CodeAddr, HashSet<RegId>> =
                f.blocks.keys().map(|a| (*a, HashSet::new())).collect();
            let live_out = |b: &Block, live_in: &BTreeMap<CodeAddr, HashSet<RegId>>| -> HashSet<RegId> {
                // Only fixed jumps and falling through stay in the function
                // for certain.
                if !matches!(b.last().flow, Flow::Next | Flow::Jump(_)) {
                    return flags.clone();
                }
                let mut out = HashSet::new();
                for s in b.successors() {
                    out.extend(live_in.get(&s).unwrap_or(&flags));
                }
                out
            };
            loop {
                let mut changed = false;
                for (a, b) in f.blocks.iter_mut().rev() {
                    let mut live = live_out(b, &live_in);
                    for i in b.insns.iter_mut().rev() {
                        Self::backward(i, &mut live, &flags, false);
                    }
                    if live != live_in[a] {
                        live_in.insert(*a, live);
                        changed = true;
                    }
                }
                if !changed {
                    break;
                }
            }
            for b in f.blocks.values_mut() {
                let mut live = live_out(b, &live_in);
                for i in b.insns.iter_mut().rev() {
                    n += Self::backward(i, &mut live, &flags, true);
                    Self::unused_temporaries(i);
                }
            }
        }
        n
    }
}
