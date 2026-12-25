//! Symbolic execution of a straight path of instructions.
//!
//! To resolve an indirect jump we express its target in terms of the register
//! values at the start of the path. If exactly one unknown remains, we try
//! values for it, keep those consistent with the branches taken on the way
//! (the bounds check), and read the jump table from the image. This needs no
//! knowledge of how a particular compiler lays out its tables.

use lift_core::*;
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

type Id = usize;

enum Node {
    Const(u64),
    Leaf(Ty),
    Bin(BinOp, Ty, Id, Id),
    Cmp(CmpOp, Ty, Id, Id),
    Select(Id, Id, Id),
    Cast(CastOp, Ty, Ty, Id),
    Load(Id, Ty),
}

impl Node {
    fn inputs(&self) -> Vec<Id> {
        match *self {
            Node::Const(_) | Node::Leaf(_) => vec![],
            Node::Bin(_, _, a, b) | Node::Cmp(_, _, a, b) => vec![a, b],
            Node::Select(a, b, c) => vec![a, b, c],
            Node::Cast(_, _, _, a) | Node::Load(a, _) => vec![a],
        }
    }
}

/// One step of the path.
pub struct Step<'a> {
    pub insn: &'a Lifted,
    /// For conditional transfers: whether this path took it.
    pub taken: bool,
}

pub struct Resolved {
    pub targets: Vec<CodeAddr>,
    /// Table bytes read to compute them.
    pub table: Vec<Range<u64>>,
    /// The target does not depend on anything unknown.
    pub constant: bool,
}

/// Largest index tried for a bounded table.
const MAX_INDEX: u64 = 4096;
/// Without a bounds check, stop after this many entries.
const MAX_UNBOUNDED: usize = 256;
/// Jump tables stay within the function; allow for very large ones.
const MAX_DISTANCE: u64 = 0x1_0000;

pub struct Path<'a> {
    arch: &'a dyn Architecture,
    image: &'a Image,
    /// Operands always precede their users.
    nodes: Vec<Node>,
    regs: HashMap<RegId, Id>,
    /// Conditions known to hold (true) or fail (false) on this path.
    conds: Vec<(Id, bool)>,
}

impl<'a> Path<'a> {
    pub fn new(arch: &'a dyn Architecture, image: &'a Image) -> Self {
        Path { arch, image, nodes: vec![], regs: HashMap::new(), conds: vec![] }
    }

    fn push(&mut self, n: Node) -> Id {
        self.nodes.push(n);
        self.nodes.len() - 1
    }

    fn constant(&self, id: Id) -> Option<u64> {
        match self.nodes[id] {
            Node::Const(c) => Some(c),
            _ => None,
        }
    }

    fn reg(&mut self, r: RegId) -> Id {
        if let Some(&id) = self.regs.get(&r) {
            return id;
        }
        let ty = self.arch.registers()[r.0 as usize].ty;
        let id = self.push(Node::Leaf(ty));
        self.regs.insert(r, id);
        id
    }

    /// Value of a register if it is a known constant at the end of the path.
    pub fn reg_constant(&self, r: RegId) -> Option<u64> {
        self.regs.get(&r).and_then(|&id| self.constant(id))
    }

    fn val(&mut self, tmps: &HashMap<u32, Id>, v: Val) -> Id {
        match v {
            Val::Const(c, _) => self.push(Node::Const(c)),
            Val::Tmp(t, _) => tmps[&t],
        }
    }

    /// All nodes `id` depends on, itself included.
    fn cone(&self, id: Id) -> BTreeSet<Id> {
        let mut seen = BTreeSet::new();
        let mut work = vec![id];
        while let Some(i) = work.pop() {
            if seen.insert(i) {
                work.extend(self.nodes[i].inputs());
            }
        }
        seen
    }

    fn expr(&mut self, tmps: &HashMap<u32, Id>, ty: Ty, e: &Expr) -> Id {
        let node = match e {
            Expr::Reg(r) => return self.reg(*r),
            Expr::Copy(v) => return self.val(tmps, *v),
            Expr::Bin(op, a, b) => Node::Bin(*op, ty, self.val(tmps, *a), self.val(tmps, *b)),
            Expr::Cmp(op, a, b) => Node::Cmp(*op, a.ty(), self.val(tmps, *a), self.val(tmps, *b)),
            Expr::Select(c, a, b) => Node::Select(self.val(tmps, *c), self.val(tmps, *a), self.val(tmps, *b)),
            Expr::Cast(op, a) => Node::Cast(*op, a.ty(), ty, self.val(tmps, *a)),
            Expr::Load(a) => {
                let a = self.val(tmps, *a);
                // A load based on a read-only address may be a table lookup.
                // Any other is an opaque input, such as a spilled variable.
                let in_table = |c| self.image.segment(c).is_some_and(|s| s.read_only);
                if self.cone(a).iter().any(|&i| self.constant(i).is_some_and(in_table)) {
                    Node::Load(a, ty)
                } else {
                    Node::Leaf(ty)
                }
            }
            Expr::Intrinsic(..) => Node::Leaf(ty),
        };
        // Fold as we go so constant addresses stay visible.
        let inputs = node.inputs();
        let foldable = !matches!(node, Node::Leaf(_)) && inputs.iter().all(|&i| self.constant(i).is_some());
        let id = self.push(node);
        if foldable {
            match self.eval_node(id, |i| self.constant(i)) {
                Some(c) => self.nodes[id] = Node::Const(c),
                None => self.nodes[id] = Node::Leaf(ty),
            }
        }
        id
    }

    fn eval_node(&self, id: Id, v: impl Fn(Id) -> Option<u64>) -> Option<u64> {
        Some(match self.nodes[id] {
            Node::Const(c) => c,
            Node::Leaf(_) => return None,
            Node::Bin(op, ty, a, b) => op.eval(ty, v(a)?, v(b)?),
            Node::Cmp(op, ty, a, b) => op.eval(ty, v(a)?, v(b)?) as u64,
            Node::Select(c, a, b) => v(if v(c)? != 0 { a } else { b })?,
            Node::Cast(op, from, to, a) => op.eval(from, to, v(a)?),
            Node::Load(a, ty) => {
                // Same alignment rule as the bus.
                let a = v(a)? & !(ty.bytes() as u64 - 1);
                self.image.read_const(a, ty)?
            }
        })
    }

    fn stmts(&mut self, tmps: &mut HashMap<u32, Id>, stmts: &[Stmt], guard: Option<Id>) {
        for s in stmts {
            match s {
                Stmt::Let(t, ty, e) => {
                    let id = self.expr(tmps, *ty, e);
                    tmps.insert(*t, id);
                }
                Stmt::SetReg(r, v) => {
                    let mut id = self.val(tmps, *v);
                    if let Some(c) = guard {
                        let old = self.reg(*r);
                        id = self.push(Node::Select(c, id, old));
                    }
                    self.regs.insert(*r, id);
                }
                Stmt::Store { .. } => {}
                Stmt::Intrinsic(..) => self.regs.clear(),
            }
        }
    }

    pub fn run(&mut self, step: &Step) {
        let i = step.insn;
        let mut tmps = HashMap::new();
        self.stmts(&mut tmps, &i.pre, None);
        let cond = i.cond.map(|c| self.val(&tmps, c));
        if let (Some(c), true) = (cond, i.flow != Flow::Next) {
            self.conds.push((c, step.taken));
            if step.taken {
                self.stmts(&mut tmps, &i.body, None);
            }
        } else {
            self.stmts(&mut tmps, &i.body, cond);
        }
    }

    /// Resolve the indirect jump ending this path. Call instead of `run`.
    pub fn resolve(&mut self, i: &Lifted) -> Option<Resolved> {
        let (Flow::Indirect { target, mode, .. } | Flow::IndirectCall { target, mode, .. }) = &i.flow else {
            return None;
        };
        let mut tmps = HashMap::new();
        self.stmts(&mut tmps, &i.pre, None);
        if let Some(c) = i.cond {
            let c = self.val(&tmps, c);
            self.conds.push((c, true));
        }
        self.stmts(&mut tmps, &i.body, None);
        let (target, mode) = (self.val(&tmps, *target), self.val(&tmps, *mode));

        if let (Some(a), Some(m)) = (self.constant(target), self.constant(mode)) {
            let targets = vec![CodeAddr::new(a, m as u8)];
            return self.image.is_executable(a).then_some(Resolved { targets, table: vec![], constant: true });
        }

        let cone: BTreeSet<Id> = self.cone(target).union(&self.cone(mode)).copied().collect();
        let is_leaf = |i: &&Id| matches!(self.nodes[**i], Node::Leaf(_));
        let mut leaves = cone.iter().filter(is_leaf);
        let (Some(&leaf), None) = (leaves.next(), leaves.next()) else { return None };
        let loads: Vec<Id> = cone.iter().copied().filter(|&i| matches!(self.nodes[i], Node::Load(..))).collect();
        let Node::Leaf(leaf_ty) = self.nodes[leaf] else { unreachable!() };

        let window = MAX_INDEX.min(leaf_ty.mask().saturating_add(1));
        let mut values: Vec<Option<u64>> = vec![None; self.nodes.len()];
        let mut feasible = Vec::new();
        let mut bounded = true;
        for x in 0..window {
            for n in 0..self.nodes.len() {
                values[n] = if n == leaf { Some(x) } else { self.eval_node(n, |i| values[i]) };
            }
            let excluded = self.conds.iter().any(|&(c, want)| values[c].is_some_and(|v| (v != 0) != want));
            if excluded {
                continue;
            }
            let reads: Vec<Range<u64>> = loads
                .iter()
                .filter_map(|&l| match self.nodes[l] {
                    Node::Load(a, ty) => values[a].map(|a| a..a + ty.bytes() as u64),
                    _ => None,
                })
                .collect();
            let t = values[target].zip(values[mode]).map(|(a, m)| CodeAddr::new(a, m as u8));
            let t = t.filter(|t| self.plausible(i.at, *t));
            // Without a table this is either a checked computed branch, whose
            // targets are all good, or an ordinary return or call.
            if loads.is_empty() && (t.is_none() || x == window - 1) {
                return None;
            }
            bounded = x < window - 1;
            feasible.push((t, reads));
        }

        let mut out = Resolved { targets: vec![], table: vec![], constant: false };
        for (t, reads) in feasible {
            match t {
                Some(t) => {
                    // An unbounded table ends at the latest where the code it
                    // points to begins.
                    let overlaps = |r: &Range<u64>| out.targets.iter().any(|t| r.contains(&t.addr));
                    if !bounded && (reads.iter().any(overlaps) || out.targets.len() >= MAX_UNBOUNDED) {
                        break;
                    }
                    out.table.extend(reads);
                    if !out.targets.contains(&t) {
                        out.targets.push(t);
                    }
                }
                // A bounds check that admits garbage was misunderstood.
                None if bounded => return None,
                None => break,
            }
        }
        out.table = program::merge(out.table);
        // One lone entry of an unbounded "table" is no evidence at all.
        (out.targets.len() >= if bounded { 1 } else { 2 }).then_some(out)
    }

    fn plausible(&self, from: CodeAddr, t: CodeAddr) -> bool {
        self.image.is_executable(t.addr)
            && t.addr.abs_diff(from.addr) < MAX_DISTANCE
            && self.arch.lift(self.image, t).is_some_and(|i| !self.arch.is_undefined(&i))
    }
}
