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
    fn minus(self, o: Set) -> Set {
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
