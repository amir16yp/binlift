//! Symbolic execution of a straight path of instructions.
//!
//! To resolve an indirect jump we express its target in terms of the register
//! values at the start of the path. If exactly one unknown remains, we try
//! values for it, keep those consistent with the branches taken on the way
//! (the bounds check), and read the jump table from the image. This needs no
//! knowledge of how a particular compiler lays out its tables.
//!
//! 8-bit CPUs assemble a pointer byte by byte in memory before they jump to it,
//! so bytes stored on the path are tracked too. Two addresses are taken to be
//! the same if they are the same expression.

use lift_core::*;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::ops::Range;

pub type Id = usize;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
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
    /// Table entries in windows whose contents are unknown, as CPU addresses.
    pub elsewhere: Vec<u64>,
    /// Table bytes read to compute them.
    pub table: Vec<Range<u64>>,
    /// The target does not depend on anything unknown.
    pub constant: bool,
    /// The program checks the index, so these are all the targets.
    pub bounded: bool,
}

/// Slots that are tried before the first one of an unbounded table.
const MAX_BEFORE: usize = 4;
/// Most entries of a table whose index is masked.
const MASKED: usize = 16;
/// Largest index tried for a bounded table.
const MAX_INDEX: u64 = 4096;
/// Without a bounds check, stop after this many entries.
const MAX_UNBOUNDED: usize = 256;
/// Jump tables stay within the function; allow for very large ones.
const MAX_DISTANCE: u64 = 0x1_0000;

type Read = fn(&Image, CodeAddr, u64, Ty) -> Option<u64>;

pub struct Path<'a> {
    arch: &'a dyn Architecture,
    image: &'a Image,
    /// Operands always precede their users.
    nodes: Vec<Node>,
    /// Finds equal nodes, except leaves, which are all different.
    ids: HashMap<Node, Id>,
    regs: HashMap<RegId, Id>,
    /// What registers hold that the path does not set.
    assumed: HashMap<RegId, u64>,
    /// Bytes stored on the path, by address.
    bytes: HashMap<Id, Id>,
    /// The latest wider value stored, its address and type. Compilers load
    /// small constants by pushing and popping them.
    word: Option<(Id, Ty, Id)>,
    /// The instruction being executed.
    from: CodeAddr,
    /// Conditions known to hold (true) or fail (false) on this path.
    conds: Vec<(Id, bool)>,
    /// Addresses that switch banks when written.
    switch: Range<u64>,
    /// The latest write there, and the value if it is a constant.
    switched: Option<Option<u64>>,
}

impl<'a> Path<'a> {
    pub fn new(arch: &'a dyn Architecture, image: &'a Image) -> Self {
        let from = CodeAddr::new(0, 0);
        Path {
            arch,
            image,
            nodes: vec![],
            ids: HashMap::new(),
            regs: HashMap::new(),
            assumed: HashMap::new(),
            bytes: HashMap::new(),
            word: None,
            from,
            conds: vec![],
            switch: 0..0,
            switched: None,
        }
    }

    /// Take registers that the path does not set to have these values.
    pub fn assume(&mut self, values: HashMap<RegId, u64>) {
        self.assumed = values;
    }

    /// Notice what is written to these addresses.
    pub fn watch_switch(&mut self, addresses: Range<u64>) {
        self.switch = addresses;
    }

    /// The bank selected by the latest such write, `Some(None)` if it is not
    /// known which, and `None` if there was no write since the last call.
    pub fn take_switch(&mut self) -> Option<Option<u64>> {
        self.switched.take()
    }

    /// Something else ran, so nothing is known about the registers.
    pub fn forget(&mut self) {
        self.regs.clear();
        self.bytes.clear();
        self.word = None;
    }

    fn push(&mut self, n: Node) -> Id {
        let n = self.simplify(n);
        if !matches!(n, Node::Leaf(_)) {
            if let Some(&id) = self.ids.get(&n) {
                return id;
            }
            self.ids.insert(n, self.nodes.len());
        }
        self.nodes.push(n);
        self.nodes.len() - 1
    }

    /// Collect constant offsets, so that a stack pointer that moved down and up
    /// again compares equal.
    fn simplify(&mut self, mut n: Node) -> Node {
        // Constants go second, whichever way the program adds.
        if let Node::Bin(BinOp::Add, ty, c, x) = n {
            if self.constant(c).is_some() && self.constant(x).is_none() {
                n = Node::Bin(BinOp::Add, ty, x, c);
            }
        }
        let Node::Bin(op @ (BinOp::Add | BinOp::Sub), ty, x, c) = n else { return n };
        let Some(mut c) = self.constant(c) else { return n };
        if op == BinOp::Sub {
            c = BinOp::Sub.eval(ty, 0, c);
        }
        let mut x = x;
        if let Node::Bin(BinOp::Add, _, y, d) = self.nodes[x] {
            if let Some(d) = self.constant(d) {
                (x, c) = (y, BinOp::Add.eval(ty, c, d));
            }
        }
        let c = self.push(Node::Const(c));
        Node::Bin(BinOp::Add, ty, x, c)
    }

    /// `x + 0` is `x`, and so is `x` widened and cut down again, as 64-bit
    /// processors do with 32-bit values.
    fn same(&self, id: Id) -> Id {
        match self.nodes[id] {
            Node::Cast(CastOp::Trunc, _, to, wide) => match self.nodes[wide] {
                Node::Cast(CastOp::SExt | CastOp::ZExt, from, _, x) if from == to => x,
                _ => id,
            },
            Node::Bin(BinOp::Add, _, x, c) if self.constant(c) == Some(0) => x,
            _ => id,
        }
    }

    fn constant(&self, id: Id) -> Option<u64> {
        match self.nodes[id] {
            Node::Const(c) => Some(c),
            _ => None,
        }
    }

    pub fn reg(&mut self, r: RegId) -> Id {
        if let Some(&id) = self.regs.get(&r) {
            return id;
        }
        let node = match self.assumed.get(&r) {
            Some(&v) => Node::Const(v),
            None => Node::Leaf(self.arch.registers()[r.0 as usize].ty),
        };
        let id = self.push(node);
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
                if let (Ty::I8, Some(&v)) = (ty, self.bytes.get(&a)) {
                    return v;
                }
                if let Some((_, _, v)) = self.word.filter(|w| (w.0, w.1) == (a, ty)) {
                    return v;
                }
                // A load based on the address of a table may be a lookup. Any
                // other is an opaque input, such as a spilled variable.
                let in_table = |c| self.image.may_be_table(self.from, c);
                if self.cone(a).iter().any(|&i| self.constant(i).is_some_and(in_table)) {
                    Node::Load(a, ty)
                } else {
                    Node::Leaf(ty)
                }
            }
            Expr::Intrinsic(..) | Expr::Pure(..) => Node::Leaf(ty),
        };
        // Fold as we go so constant addresses stay visible.
        let inputs = node.inputs();
        let foldable = !matches!(node, Node::Leaf(_)) && inputs.iter().all(|&i| self.constant(i).is_some());
        let node = match foldable.then(|| self.eval_node(node, |i| self.constant(i), Image::read_const_from)) {
            Some(Some(c)) => Node::Const(c),
            Some(None) => Node::Leaf(ty),
            None => node,
        };
        let id = self.push(node);
        self.same(id)
    }

    fn eval_node(&self, node: Node, v: impl Fn(Id) -> Option<u64>, read: Read) -> Option<u64> {
        Some(match node {
            Node::Const(c) => c,
            Node::Leaf(_) => return None,
            Node::Bin(op, ty, a, b) => op.eval(ty, v(a)?, v(b)?),
            Node::Cmp(op, ty, a, b) => op.eval(ty, v(a)?, v(b)?) as u64,
            Node::Select(c, a, b) => v(if v(c)? != 0 { a } else { b })?,
            Node::Cast(op, from, to, a) => op.eval(from, to, v(a)?),
            Node::Load(a, ty) => {
                let a = self.arch.bus_address(v(a)?, ty);
                read(self.image, self.from, a, ty)?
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
                Stmt::Store { addr, val } => {
                    let (a, v) = (self.val(tmps, *addr), self.val(tmps, *val));
                    if self.constant(a).is_some_and(|a| self.switch.contains(&a)) {
                        self.switched = Some(self.constant(v).filter(|_| guard.is_none()));
                    }
                    match (val.ty(), guard) {
                        (Ty::I8, None) => _ = self.bytes.insert(a, v),
                        (Ty::I8, Some(_)) => _ = self.bytes.remove(&a),
                        // May overlap any of them.
                        _ => self.bytes.clear(),
                    }
                    // Any other store may overlap it.
                    self.word = (val.ty() != Ty::I8 && guard.is_none()).then(|| (a, val.ty(), v));
                }
                Stmt::Spend(_) => {}
                Stmt::Intrinsic(..) => {
                    self.regs.clear();
                    self.bytes.clear();
                    self.word = None;
                }
            }
        }
    }

    pub fn run(&mut self, step: &Step) {
        let i = step.insn;
        self.from = i.at;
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
        self.from = i.at;
        let mut tmps = HashMap::new();
        self.stmts(&mut tmps, &i.pre, None);
        if let Some(c) = i.cond {
            let c = self.val(&tmps, c);
            self.conds.push((c, true));
        }
        self.stmts(&mut tmps, &i.body, None);
        let (target, mode) = (self.val(&tmps, *target), self.val(&tmps, *mode));

        if let (Some(a), Some(m)) = (self.constant(target), self.constant(mode)) {
            let a = self.image.resolve(i.at, a)?;
            let targets = vec![CodeAddr::new(a, m as u8)];
            return self.image.is_executable(a).then_some(Resolved {
                targets,
                elsewhere: vec![],
                table: vec![],
                constant: true,
                bounded: true,
            });
        }

        let mut cone: BTreeSet<Id> = self.cone(target).union(&self.cone(mode)).copied().collect();
        let is_leaf = |i: &&Id| matches!(self.nodes[**i], Node::Leaf(_));
        let mut leaves = cone.iter().filter(is_leaf);
        // The unknown to try values for.
        let (leaf, leaf_ty, checked) = match (leaves.next(), leaves.next()) {
            (Some(&leaf), None) => {
                let Node::Leaf(ty) = self.nodes[leaf] else { unreachable!() };
                (leaf, ty, false)
            }
            (Some(_), Some(_)) => {
                let roots = [target, mode];
                let bounded_by = self.checked_values(&roots).into_iter().next();
                let Some((at, ty, below)) = bounded_by.or_else(|| self.masked_values(&roots).into_iter().next()) else {
                    return self.through_table(i.at, target, mode);
                };
                cone = below;
                (at, ty, true)
            }
            _ => return None,
        };
        // Where the index is a number less a large one, no small value of the
        // number passes the check. Then the values of what is checked are
        // tried instead.
        let (mut leaf, mut leaf_ty, mut checked) = (leaf, leaf_ty, checked);
        let mut others = None;
        let mut first = None;
        let (loads, feasible, bounded) = loop {
            let loads: Vec<Id> = cone.iter().copied().filter(|&i| matches!(self.nodes[i], Node::Load(..))).collect();

            // What is tried may itself be masked, `n & 3`: then these are
            // all the values it has, and nothing else bounds it.
            let masked = match self.nodes[leaf] {
                Node::Bin(BinOp::And, _, _, c) => self.constant(c).filter(|&c| c < MAX_INDEX && c & (c + 1) == 0),
                _ => None,
            };
            let window = masked.map_or(MAX_INDEX.min(leaf_ty.mask().saturating_add(1)), |m| m + 1);
            let first_case = masked.map_or_else(|| self.first_case(leaf, leaf_ty), |_| 0);
            let mut values: Vec<Option<u64>> = vec![None; self.nodes.len()];
            let mut feasible = Vec::new();
            let mut bounded = true;
            // Where the value tried is a number plus a constant, the number
            // follows from it. The path's conditions can be about either.
            let under = match self.nodes[leaf] {
                Node::Bin(BinOp::Add, ty, a, c) if checked => self.constant(c).map(|c| (a, c, ty.mask())),
                _ => None,
            };
            for x in 0..window {
                for n in 0..self.nodes.len() {
                    let value = || self.eval_node(self.nodes[n], |i| values[i], Image::read_table_from);
                    values[n] = match under {
                        _ if n == leaf => Some(x + first_case),
                        Some((a, c, mask)) if n == a => Some((x + first_case).wrapping_sub(c) & mask),
                        _ => value(),
                    };
                }
                // A condition that is constant says nothing about the index. It can
                // contradict the path: inside a loop, the way first found may take a
                // branch that only a later pass takes.
                let excluded = self
                    .conds
                    .iter()
                    .any(|&(c, want)| self.constant(c).is_none() && values[c].is_some_and(|v| (v != 0) != want));
                if excluded {
                    continue;
                }
                let reads: Vec<Range<u64>> = loads
                    .iter()
                    .filter_map(|&l| match self.nodes[l] {
                        Node::Load(a, ty) => {
                            let a = self.image.resolve(i.at, values[a]?)?;
                            Some(a..a + ty.bytes() as u64)
                        }
                        _ => None,
                    })
                    .collect();
                let t = values[target].zip(values[mode]).and_then(|(a, m)| self.locate(i.at, a, m as u8));
                // Without a table this is either a checked computed branch, whose
                // targets are all good, or an ordinary return or call.
                if loads.is_empty() && (t.is_none() || x == window - 1) {
                    return None;
                }
                bounded = masked.is_some() || x < window - 1;
                feasible.push((t, reads));
            }
            // So is one whose cases only just begin among the values tried. A
            // value that the path checks is tried in place of the unknown, the
            // one closest to the jump first.
            if bounded && !feasible.is_empty() {
                break (loads, feasible, bounded);
            }
            let others = others.get_or_insert_with(|| self.checked_values(&[target, mode]).into_iter());
            first.get_or_insert((loads, feasible, bounded, checked));
            if let Some((at, ty, below)) = others.next() {
                (leaf, leaf_ty, cone, checked) = (at, ty, below, true);
                continue;
            }
            // None bounds it, so it stays as it was.
            let (loads, feasible, bounded, was_checked) = first.take().expect("set above");
            checked = was_checked;
            break (loads, feasible, bounded);
        };

        // Trying values of the unknown finds only some entries, or none, if
        // nothing bounds it and another table picks the entry.
        if !bounded || feasible.is_empty() {
            if let Some(all) = self.through_table(i.at, target, mode) {
                return Some(all);
            }
        }

        let mut out = Resolved { targets: vec![], elsewhere: vec![], table: vec![], constant: false, bounded };
        let bytewise = loads.len() > 1 && loads.iter().all(|&l| matches!(self.nodes[l], Node::Load(_, Ty::I8)));
        let mut columns = Columns::default();
        // An index that is masked, `n & 3`, wraps around: every value passes,
        // but they only ever read the same few entries.
        let (mut feasible, mut bounded) = (feasible, bounded);
        if !bounded && loads.len() == 1 && feasible.len() >= 4 * MASKED {
            let mut seen = HashSet::new();
            let fresh = |r: &Vec<Range<u64>>, seen: &mut HashSet<u64>| r.first().is_some_and(|r| seen.insert(r.start));
            let distinct: Vec<usize> = (0..feasible.len()).filter(|&i| fresh(&feasible[i].1, &mut seen)).collect();
            if distinct.len() > 1 && distinct.len() <= MASKED {
                feasible = distinct.iter().map(|&i| feasible[i].clone()).collect();
                bounded = true;
            }
        }
        // A switch whose first case is not zero may read just before its table.
        let mut before = 0;
        for (t, reads) in feasible {
            if bytewise {
                match columns.next(&reads) {
                    Row::New => {}
                    Row::Skip => continue,
                    Row::End if bounded => return None,
                    Row::End => break,
                }
            }
            match t {
                Some(Err(cpu)) => {
                    if !bounded && out.elsewhere.len() >= MAX_UNBOUNDED {
                        break;
                    }
                    out.table.extend(reads);
                    out.elsewhere.push(cpu);
                }
                Some(Ok(t)) => {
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
                // Compilers' copy loops never use entry zero, and put their
                // table so that it lies on the code before.
                None if bounded && out.targets.is_empty() && out.elsewhere.is_empty() && before == 0 => before += 1,
                // A bounds check that admits garbage was misunderstood.
                None if bounded => return None,
                None if out.targets.is_empty() && out.elsewhere.is_empty() && before < MAX_BEFORE => before += 1,
                None => break,
            }
        }
        // A value standing in for several unknowns is only trusted if its
        // check really bounds it.
        if checked && !bounded {
            return None;
        }
        out.table = program::merge(out.table);
        // One lone entry of an unbounded "table" is no evidence at all.
        (out.targets.len() + out.elsewhere.len() >= if bounded { 1 } else { 2 }).then_some(out)
    }

    /// A jump through a table of addresses, at an offset that is itself read
    /// from a table of bytes or halfwords: `table[small[n]]`. What `n` can be
    /// may be unknown, but the addresses stand one after another, so all of
    /// them are taken, up to the first that cannot be code.
    fn through_table(&self, from: CodeAddr, target: Id, mode: Id) -> Option<Resolved> {
        let cone = self.cone(target);
        // The load of an address at a constant plus what another load gave.
        let (entry, offset, size) = cone.iter().find_map(|&n| {
            let Node::Load(address, ty) = self.nodes[n] else { return None };
            let Node::Bin(BinOp::Add, _, offset, base) = self.nodes[address] else { return None };
            self.constant(base)?;
            let mut at = offset;
            // Widening, and scaling to the size of an entry.
            loop {
                match self.nodes[at] {
                    Node::Cast(_, _, _, x) => at = x,
                    Node::Bin(BinOp::Shl, _, x, by) if self.constant(by).is_some() => at = x,
                    Node::Load(_, small) if small.bytes() < ty.bytes() => return Some((n, offset, u64::from(ty.bytes()))),
                    _ => return None,
                }
            }
        })?;

        let mut out = Resolved { targets: vec![], elsewhere: vec![], table: vec![], constant: false, bounded: false };
        let mut values: Vec<Option<u64>> = vec![None; self.nodes.len()];
        for index in 0..MAX_UNBOUNDED as u64 {
            for n in 0..self.nodes.len() {
                let value = || self.eval_node(self.nodes[n], |i| values[i], Image::read_table_from);
                values[n] = if n == offset { Some(index * size) } else { value() };
            }
            let Some(Ok(t)) = values[target].zip(values[mode]).and_then(|(a, m)| self.locate(from, a, m as u8)) else {
                break;
            };
            let Node::Load(address, _) = self.nodes[entry] else { return None };
            let read = self.image.resolve(from, values[address]?)?;
            out.table.push(read..read + size);
            if !out.targets.contains(&t) {
                out.targets.push(t);
            }
        }
        out.table = program::merge(out.table);
        (out.targets.len() >= 2).then_some(out)
    }

    /// Values that the path compares with a constant and that are all `roots`
    /// depend on, such as a length adjusted for alignment before its bounds
    /// check. Returns each, its type, and what the roots then consist of.
    fn checked_values(&self, roots: &[Id]) -> Vec<(Id, Ty, BTreeSet<Id>)> {
        let mut checked: Vec<(Id, Ty)> = self
            .conds
            .iter()
            .flat_map(|&(c, _)| self.cone(c))
            .filter_map(|i| match self.nodes[i] {
                Node::Cmp(_, ty, a, b) if self.constant(b).is_some() && self.constant(a).is_none() => Some((a, ty)),
                // `ja` asks whether the limit is below or the same.
                Node::Cmp(_, ty, a, b) if self.constant(a).is_some() && self.constant(b).is_none() => Some((b, ty)),
                _ => None,
            })
            .collect();
        // Constant offsets are collected, so the check and the jump may hold
        // different offsets from a common value.
        for (value, ty) in checked.clone() {
            if let Node::Bin(BinOp::Add, _, base, c) = self.nodes[value] {
                if self.constant(c).is_some() {
                    checked.push((base, ty));
                }
            }
        }
        // The latest one is the closest to the jump.
        checked.sort_by_key(|c| std::cmp::Reverse(c.0));
        checked.dedup_by_key(|c| c.0);
        self.cuts(roots, checked)
    }

    /// Where to begin trying values of `leaf`: cases that are numbered from
    /// past what is tried begin where the check takes their first from it, as
    /// in `case 0x1001:` of a window's messages or of an API's constants.
    fn first_case(&self, leaf: Id, ty: Ty) -> u64 {
        let checked = self.conds.iter().flat_map(|&(c, _)| self.cone(c)).filter_map(|i| {
            let Node::Cmp(_, _, a, b) = self.nodes[i] else { return None };
            [a, b].into_iter().find(|&v| self.constant(v).is_none())
        });
        let less = checked.filter_map(|v| match self.nodes[v] {
            Node::Bin(BinOp::Add, _, x, c) if x == leaf => self.constant(c).map(|c| c.wrapping_neg() & ty.mask()),
            _ => None,
        });
        // The least of them: more is taken off to test for cases after.
        less.min().filter(|&n| n >= MAX_INDEX - MAX_INDEX / 4 && n <= ty.mask() / 2).unwrap_or(0)
    }

    /// Like [`Self::checked_values`], for a mask of low bits, which bounds what
    /// it gives whatever goes into it, such as a carry rotated in.
    fn masked_values(&self, roots: &[Id]) -> Vec<(Id, Ty, BTreeSet<Id>)> {
        let cone = roots.iter().flat_map(|&r| self.cone(r));
        let masked = cone.filter_map(|i| match self.nodes[i] {
            Node::Bin(BinOp::And, ty, _, c) => {
                let low = self.constant(c).filter(|&c| c < MAX_INDEX && c & (c + 1) == 0);
                low.map(|_| (i, ty))
            }
            _ => None,
        });
        let mut masked: Vec<(Id, Ty)> = masked.collect();
        masked.sort_by_key(|c| std::cmp::Reverse(c.0));
        masked.dedup_by_key(|c| c.0);
        self.cuts(roots, masked)
    }

    /// Those of `values` that are all `roots` depend on, each with what the
    /// roots then consist of.
    fn cuts(&self, roots: &[Id], values: Vec<(Id, Ty)>) -> Vec<(Id, Ty, BTreeSet<Id>)> {
        let all = values.into_iter().filter_map(|(value, ty)| {
            let mut below = BTreeSet::new();
            let mut work = roots.to_vec();
            while let Some(i) = work.pop() {
                if below.insert(i) && i != value {
                    if matches!(self.nodes[i], Node::Leaf(_)) {
                        return None;
                    }
                    work.extend(self.nodes[i].inputs());
                }
            }
            below.contains(&value).then_some((value, ty, below))
        });
        all.collect()
    }

    /// The code at a computed address: `Ok` if there is only one possibility,
    /// or else `Err` with the address. `None` if there cannot be code.
    fn locate(&self, from: CodeAddr, a: u64, mode: u8) -> Option<Result<CodeAddr, u64>> {
        let all: Vec<_> = self.image.candidates(from, a).into_iter().map(|a| CodeAddr::new(a, mode)).collect();
        if !all.iter().any(|&t| self.plausible(from, t)) {
            return None;
        }
        Some(self.image.resolve(from, a).map(|a| CodeAddr::new(a, mode)).ok_or(a))
    }

    fn plausible(&self, from: CodeAddr, t: CodeAddr) -> bool {
        self.image.is_executable(t.addr)
            && (self.image.banking.is_some() || t.addr.abs_diff(from.addr) < MAX_DISTANCE)
            && !self.arch.is_unlikely(self.image, t)
            && self.arch.lift(self.image, t).is_some_and(|i| !self.arch.is_undefined(&i))
    }
}

/// Follows a table whose entries are read as separate bytes. The bytes are
/// either next to each other or in tables of their own.
#[derive(Default)]
struct Columns {
    first: Vec<u64>,
    /// Address read, and by which load.
    seen: HashMap<u64, usize>,
}

enum Row {
    New,
    /// A repetition, or it straddles two entries.
    Skip,
    /// One table ran into the next.
    End,
}

impl Columns {
    fn next(&mut self, reads: &[Range<u64>]) -> Row {
        let row: Vec<u64> = reads.iter().map(|r| r.start).collect();
        if self.first.is_empty() {
            self.first = row.clone();
        }
        let adjacent = self.first.iter().any(|a| self.first.iter().any(|b| a.abs_diff(*b) == 1));
        if adjacent && row.iter().zip(&self.first).any(|(a, b)| a.abs_diff(*b) % self.first.len() as u64 != 0) {
            return Row::Skip;
        }
        if row.iter().enumerate().all(|(n, a)| self.seen.get(a) == Some(&n)) {
            return Row::Skip;
        }
        if row.iter().enumerate().any(|(n, a)| self.seen.get(a).is_some_and(|m| *m != n)) {
            return Row::End;
        }
        self.seen.extend(row.into_iter().enumerate().map(|(n, a)| (a, n)));
        Row::New
    }
}
