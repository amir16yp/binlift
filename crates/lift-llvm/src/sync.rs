//! Decides which registers must move between the CPU state and the function's
//! local copies.
//!
//! Writing every register back before each call and reading all of them again
//! afterwards would be correct but would dominate the output. Two dataflow
//! analyses trim it: a register is written back only where it may have changed
//! since the last synchronisation, and read only if its value may be used.
//! Writing a register back counts as a use.

use lift_core::*;
use std::collections::{BTreeMap, BTreeSet};

/// A set of registers.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Set(u128);

impl Set {
    pub fn insert(&mut self, r: RegId) {
        assert!(r.0 < 128, "register sets hold 128 registers");
        self.0 |= 1 << r.0;
    }
    pub fn union(self, o: Set) -> Set {
        Set(self.0 | o.0)
    }
    pub fn minus(self, o: Set) -> Set {
        Set(self.0 & !o.0)
    }
    pub fn iter(self) -> impl Iterator<Item = RegId> {
        (0..128).filter(move |n| self.0 >> n & 1 != 0).map(RegId)
    }
}

pub struct Sync {
    /// Registers mentioned anywhere in the function.
    pub used: Set,
    /// Per block: registers that may differ from the CPU state on entry.
    pub dirty_in: BTreeMap<CodeAddr, Set>,
    /// Per block: registers whose local copy must be valid on entry.
    pub live_in: BTreeMap<CodeAddr, Set>,
}

/// The flags that code may read after a call, a return or a jump to another
/// function has handed them over in the CPU state: those read before being
/// written where a direct call or jump leads, or where some call returns. The
/// others need not be written back there, which mostly saves computing them.
///
/// A function called through a pointer is taken not to read the caller's
/// flags: no calling convention passes any, and counting every function would
/// let one piece of data mistaken for code keep them all.
pub fn flags_read(program: &Program, arch: &dyn Architecture, interpreted: bool) -> Set {
    let mut flags = Set::default();
    for (n, d) in arch.registers().iter().enumerate() {
        if d.ty == Ty::I1 {
            flags.insert(RegId(n as u16));
        }
    }
    // Live flags at the start of each block, in whichever function. Returns
    // and both sets below only grow.
    let mut live: BTreeMap<CodeAddr, Set> = BTreeMap::new();
    // Code that was not lifted may be interpreted, and then read anything.
    let lifted: BTreeSet<CodeAddr> = program.functions.values().flat_map(|f| f.blocks.keys().copied()).collect();
    let (mut handed, mut returns) = (Set::default(), Set::default());
    loop {
        let mut changed = false;
        let before = (handed, returns);
        for f in program.functions.values() {
            for (&at, block) in f.blocks.iter().rev() {
                let last = block.last();
                let start = |a: &CodeAddr| match lifted.contains(a) {
                    true => live.get(a).copied().unwrap_or_default(),
                    false if interpreted => flags,
                    false => Set::default(),
                };
                // Going to `a` without a call, which may leave the function.
                let go = |a: &CodeAddr, handed: &mut Set| {
                    let s = start(a);
                    if !f.blocks.contains_key(a) {
                        *handed = handed.union(s);
                    }
                    s
                };
                // What is live once the block's last instruction is done.
                let mut after = match &last.flow {
                    Flow::Next => go(&last.next(), &mut handed),
                    Flow::Jump(t) => go(t, &mut handed),
                    Flow::Call { target, ret } => {
                        let (callee, after_return) = (start(target), start(ret));
                        handed = handed.union(callee);
                        returns = returns.union(after_return);
                        callee.union(after_return)
                    }
                    Flow::IndirectCall { ret, .. } => {
                        let after_return = start(ret);
                        returns = returns.union(after_return);
                        after_return
                    }
                    // A return, or a jump to anywhere.
                    Flow::Indirect { known, .. } => known.iter().map(|a| go(a, &mut handed)).fold(returns, Set::union),
                    Flow::Syscall { next, .. } => go(next, &mut handed),
                };
                if last.cond.is_some() {
                    after = after.union(go(&last.next(), &mut handed));
                }
                for i in block.insns.iter().rev() {
                    backward(i, &mut after, flags, arch);
                }
                // A block shared by functions keeps what any of them needs.
                let old = live.get(&at).copied();
                let now = Set(after.0 & flags.0).union(old.unwrap_or_default());
                if old != Some(now) {
                    changed = true;
                    live.insert(at, now);
                }
            }
        }
        if !changed && before == (handed, returns) {
            return handed.union(Set(returns.0 & flags.0));
        }
    }
}

/// Which flags are live before `i`, given those live after it. A flag that is
/// read only to be kept, as by a shift whose count may be zero, is used only if
/// it is after.
fn backward(i: &Lifted, live: &mut Set, flags: Set, arch: &dyn Architecture) {
    let has = |s: Set, r: RegId| s.0 >> r.0 & 1 != 0;
    let mut used = BTreeSet::new();
    let need = |used: &mut BTreeSet<u32>, v: Val| {
        if let Val::Tmp(t, _) = v {
            used.insert(t);
        }
    };
    // What decides where control goes, and whether the body runs.
    if let Some(c) = i.cond {
        need(&mut used, c);
    }
    match &i.flow {
        Flow::Indirect { target, mode, .. } | Flow::IndirectCall { target, mode, .. } => {
            need(&mut used, *target);
            need(&mut used, *mode);
        }
        Flow::Syscall { args, .. } => args.iter().for_each(|a| need(&mut used, *a)),
        _ => {}
    }
    for (stmts, certain) in [(&i.body, i.cond.is_none()), (&i.pre, true)] {
        for st in stmts.iter().rev() {
            match st {
                Stmt::SetReg(r, v) => {
                    if !has(flags, *r) || has(*live, *r) {
                        need(&mut used, *v);
                    }
                    if certain && has(flags, *r) {
                        let mut one = Set::default();
                        one.insert(*r);
                        *live = live.minus(one);
                    }
                }
                Stmt::Store { addr, val } => {
                    need(&mut used, *addr);
                    need(&mut used, *val);
                }
                Stmt::Spend(v) => need(&mut used, *v),
                Stmt::Intrinsic(name, args) => {
                    args.iter().for_each(|a| need(&mut used, *a));
                    through(arch, name, args, live);
                }
                Stmt::Let(t, _, e) => {
                    let effect = e.has_effect();
                    if let Expr::Intrinsic(name, args) = e {
                        through(arch, name, args, live);
                    }
                    if used.contains(t) || effect {
                        e.operands().into_iter().for_each(|v| need(&mut used, v));
                        if let Expr::Reg(r) = e {
                            if has(flags, *r) {
                                live.insert(*r);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The same for a call of a helper.
fn through(arch: &dyn Architecture, helper: &str, args: &[Val], live: &mut Set) {
    let (reads, sets) = arch.flag_effects(helper, args);
    for &r in sets {
        let mut one = Set::default();
        one.insert(r);
        *live = live.minus(one);
    }
    reads.iter().for_each(|&r| live.insert(r));
}

/// Effects of one block, independent of its surroundings.
struct Summary {
    /// Read before being written.
    reads: Set,
    /// Certainly written.
    kills: Set,
    /// Possibly written, since the last intrinsic if there is one.
    writes: Set,
    /// Contains an intrinsic, which synchronises everything.
    synced: bool,
}

fn summarise(b: &Block, all_written: Set) -> Summary {
    let mut s = Summary { reads: Set::default(), kills: Set::default(), writes: Set::default(), synced: false };
    for i in &b.insns {
        let certain = i.cond.is_none();
        for (stmts, certain) in [(&i.pre, true), (&i.body, certain)] {
            for st in stmts {
                match st {
                    Stmt::Let(_, _, Expr::Intrinsic(..)) | Stmt::Intrinsic(..) => {
                        // Everything changed so far is written back here.
                        s.reads = s.reads.union(all_written.minus(s.kills));
                        s.synced |= certain;
                    }
                    Stmt::Let(_, _, Expr::Reg(r)) => {
                        let mut one = Set::default();
                        one.insert(*r);
                        s.reads = s.reads.union(one.minus(s.kills));
                    }
                    Stmt::SetReg(r, _) => {
                        s.writes.insert(*r);
                        if certain {
                            s.kills.insert(*r);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    s
}

/// Whether control leaves the function (or synchronises for a call) after the
/// block, and the blocks it may continue in with local copies intact.
fn exits(f: &Function, b: &Block) -> (bool, Vec<CodeAddr>) {
    let l = b.last();
    let (mut leaves, mut to) = match &l.flow {
        Flow::Next => (false, vec![l.next()]),
        Flow::Jump(t) => (false, vec![*t]),
        Flow::Indirect { known, .. } => (true, known.clone()),
        Flow::Call { .. } | Flow::IndirectCall { .. } | Flow::Syscall { .. } => (true, vec![]),
    };
    if l.cond.is_some() {
        to.push(l.next());
    }
    let n = to.len();
    to.retain(|t| f.blocks.contains_key(t));
    leaves |= to.len() < n;
    (leaves, to)
}

impl Sync {
    /// `ticks` are the blocks that synchronise on entry.
    pub fn analyse(f: &Function, ticks: &BTreeSet<CodeAddr>) -> Sync {
        let (mut used, mut written) = (Set::default(), Set::default());
        for s in f.blocks.values().flat_map(|b| &b.insns).flat_map(|i| i.pre.iter().chain(&i.body)) {
            match s {
                Stmt::Let(_, _, Expr::Reg(r)) => used.insert(*r),
                Stmt::SetReg(r, _) => written.insert(*r),
                _ => {}
            }
        }
        let used = used.union(written);
        let info: Vec<_> = f.blocks.values().map(|b| (b.at, summarise(b, written), exits(f, b))).collect();
        let empty: BTreeMap<CodeAddr, Set> = f.blocks.keys().map(|a| (*a, Set::default())).collect();

        let mut dirty_in = empty.clone();
        let mut dirty_out = empty.clone();
        loop {
            let mut changed = false;
            for (at, s, (_, to)) in &info {
                // A conditional intrinsic may be skipped, so it cleans nothing.
                let out = if s.synced { written } else { dirty_in[at].union(s.writes) };
                dirty_out.insert(*at, out);
                for t in to {
                    let new = dirty_in[t].union(out);
                    changed |= new != dirty_in[t];
                    dirty_in.insert(*t, new);
                }
            }
            if !changed {
                break;
            }
        }

        let mut live_in = empty;
        loop {
            let mut changed = false;
            for (at, s, (leaves, to)) in info.iter().rev() {
                let mut live = if *leaves { dirty_out[at] } else { Set::default() };
                for t in to {
                    live = live.union(live_in[t]);
                }
                live = live.minus(s.kills).union(s.reads);
                if ticks.contains(at) {
                    live = live.union(dirty_in[at]);
                }
                changed |= live != live_in[at];
                live_in.insert(*at, live);
            }
            if !changed {
                break;
            }
        }
        Sync { used, dirty_in, live_in }
    }
}
