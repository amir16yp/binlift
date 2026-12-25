//! Recursive-descent code discovery.

use crate::symbolic::{Path, Step};
use crate::transform::{Constants, Context, Inlined, LiteralPools, Transform};
use lift_core::program::{merge, JumpTable};
use lift_core::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone, Debug)]
pub struct Options {
    /// Extra function entry points, for example from an execution trace.
    pub entries: Vec<CodeAddr>,
    /// Treat data words that point at function prologues as entry points.
    pub scan_pointers: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { entries: vec![], scan_pointers: true }
    }
}

/// How far back to look for the bounds check of an indirect jump.
const MAX_PATH: usize = 64;

/// Longest function considered as a compiler's switch helper.
const MAX_HELPER: usize = 16;

/// Instructions reached from one entry point.
#[derive(Default)]
struct Walk {
    insns: BTreeMap<CodeAddr, Lifted>,
    leaders: BTreeSet<CodeAddr>,
    /// How each instruction was first reached: from where, and whether by the
    /// taken side of a transfer.
    prev: HashMap<CodeAddr, (CodeAddr, bool)>,
    callees: BTreeSet<CodeAddr>,
    tables: Vec<JumpTable>,
    hit_undefined: bool,
}

struct Walker<'a> {
    arch: &'a dyn Architecture,
    image: &'a Image,
}

impl Walker<'_> {
    fn walk(&self, entry: CodeAddr, functions: &BTreeSet<CodeAddr>) -> Walk {
        let mut w = Walk::default();
        let mut work = vec![(entry, None)];
        while let Some((start, from)) = work.pop() {
            w.leaders.insert(start);
            let (mut at, mut from) = (start, from);
            loop {
                // Running or jumping into another function is a tail call.
                if at != entry && functions.contains(&at) {
                    break;
                }
                if w.insns.contains_key(&at) {
                    w.leaders.insert(at);
                    break;
                }
                let Some(mut i) = self.arch.lift(self.image, at) else { break };
                if let Some(f) = from {
                    w.prev.insert(at, f);
                }
                if self.arch.is_undefined(&i) {
                    w.hit_undefined = true;
                    w.insns.insert(at, i);
                    break;
                }
                self.resolve_indirect(&mut w, &mut i);
                self.inline_switch_helper(&mut w, &mut i);

                let taken = Some((at, true));
                match &i.flow {
                    Flow::Next => {}
                    Flow::Jump(t) => work.push((*t, taken)),
                    Flow::Call { target, ret } => {
                        w.callees.insert(*target);
                        work.push((*ret, None));
                    }
                    Flow::IndirectCall { ret, .. } => work.push((*ret, None)),
                    Flow::Syscall { next, .. } => work.push((*next, None)),
                    Flow::Indirect { known, .. } => work.extend(known.iter().map(|t| (*t, taken))),
                }
                let transfers = i.flow != Flow::Next;
                let next = i.falls_through().then(|| i.next());
                w.insns.insert(at, i);
                match next {
                    Some(n) if transfers => {
                        // Explore the fall-through side first: it usually
                        // holds the code guarded by a bounds check.
                        work.push((n, Some((at, false))));
                        break;
                    }
                    Some(n) => (at, from) = (n, Some((at, false))),
                    None => break,
                }
            }
        }
        w
    }

    /// Symbolic state on arrival at `at`, along the way it was first reached.
    fn path_to(&self, w: &Walk, mut at: CodeAddr) -> Path<'_> {
        let mut path = Vec::new();
        while let (Some(&(p, taken)), true) = (w.prev.get(&at), path.len() < MAX_PATH) {
            path.push(Step { insn: &w.insns[&p], taken });
            at = p;
        }
        let mut s = Path::new(self.arch, self.image);
        for step in path.iter().rev() {
            s.run(step);
        }
        s
    }

    /// Some compilers implement `switch` as a call to a helper that looks up
    /// its return address in a table placed after the call (libgcc's
    /// `__gnu_thumb1_case_*`). It never returns to the call, so merge the
    /// helper into the call and treat the whole as an indirect jump.
    fn inline_switch_helper(&self, w: &mut Walk, i: &mut Lifted) {
        let (Flow::Call { target: helper, .. }, Some(link)) = (&i.flow, self.arch.link_register()) else { return };
        let mut insns = Vec::new();
        let mut at = *helper;
        while insns.len() < MAX_HELPER {
            let Some(h) = self.arch.lift(self.image, at) else { return };
            at = h.next();
            let more = h.flow == Flow::Next;
            insns.push(h);
            if !more {
                break;
            }
        }
        // The tell-tale sign is a function that changes its return address.
        let sets_link = |h: &Lifted| h.body.iter().any(|s| matches!(s, Stmt::SetReg(r, _) if *r == link));
        if !insns.iter().any(sets_link) {
            return;
        }
        let Some(inlined) = Inlined::new(&insns) else { return };
        let mut merged = i.clone();
        let (target, mode) = inlined.append_to(&mut merged);
        merged.flow = Flow::Indirect { target, mode, known: vec![] };
        let Some(r) = self.path_to(w, i.at).resolve(&merged).filter(|r| !r.constant && !r.table.is_empty()) else {
            return;
        };
        w.tables.push(JumpTable { at: i.at, targets: r.targets.clone(), data: r.table });
        merged.flow = Flow::Indirect { target, mode, known: r.targets };
        *i = merged;
    }

    /// Recover jump tables, constant targets, and calls made by setting the
    /// link register before a plain jump.
    fn resolve_indirect(&self, w: &mut Walk, i: &mut Lifted) {
        let Flow::Indirect { target, mode, .. } = i.flow else { return };
        let mut s = self.path_to(w, i.at);
        let link = self.arch.link_register().and_then(|r| s.reg_constant(r));
        let ret = link.map(|v| self.arch.code_pointer(v)).filter(|a| self.image.is_executable(a.addr));
        let resolved = s.resolve(i);

        if let Some(ret) = ret {
            if let Some(r) = resolved.filter(|r| r.constant) {
                w.callees.extend(r.targets);
            }
            i.flow = Flow::IndirectCall { target, mode, ret };
            return;
        }
        let Some(r) = resolved else { return };
        if !r.constant {
            w.tables.push(JumpTable { at: i.at, targets: r.targets.clone(), data: r.table });
        }
        i.flow = Flow::Indirect { target, mode, known: r.targets };
    }

    fn pointer_candidates(&self, covered: &[std::ops::Range<u64>]) -> Vec<CodeAddr> {
        let in_code = |a: u64| {
            let n = covered.partition_point(|r| r.end <= a);
            covered.get(n).is_some_and(|r| r.contains(&a))
        };
        let words = self.image.segments.iter().flat_map(|s| {
            s.bytes
                .chunks_exact(4)
                .enumerate()
                .map(|(i, w)| (s.addr + 4 * i as u64, u32::from_le_bytes(w.try_into().unwrap())))
        });
        let found: BTreeSet<CodeAddr> = words
            .filter(|(a, _)| !in_code(*a))
            .map(|(_, w)| self.arch.code_pointer(w as u64))
            .filter(|t| self.image.is_executable(t.addr) && !in_code(t.addr) && self.arch.is_prologue(self.image, *t))
            .collect();
        found.into_iter().collect()
    }
}

fn build(at: CodeAddr, name: String, w: Walk) -> Function {
    let mut blocks = BTreeMap::new();
    for &leader in &w.leaders {
        let mut insns = Vec::new();
        let mut a = leader;
        while let Some(i) = w.insns.get(&a) {
            insns.push(i.clone());
            a = i.next();
            if i.flow != Flow::Next || w.leaders.contains(&a) {
                break;
            }
        }
        if !insns.is_empty() {
            blocks.insert(leader, Block { at: leader, insns });
        }
    }
    Function { at, name, blocks }
}

/// Handlers the program installs by storing a constant to an interrupt vector.
/// They are entered by hardware only, so no call leads to them.
fn installed_handlers(p: &Program, arch: &dyn Architecture, vectors: &[u64], image: &Image) -> Vec<CodeAddr> {
    let mut p = p.clone();
    let cx = Context { arch, image };
    LiteralPools.run(&mut p, &cx);
    Constants.run(&mut p, &cx);
    let insns = p.functions.values().flat_map(|f| f.blocks.values()).flat_map(|b| &b.insns);
    insns
        .flat_map(|i| &i.body)
        .filter_map(|s| match s {
            Stmt::Store { addr: Val::Const(a, _), val: Val::Const(v, _) } if vectors.contains(a) => {
                Some(arch.code_pointer(*v))
            }
            _ => None,
        })
        .filter(|h| image.is_executable(h.addr) && !p.functions.contains_key(h))
        .collect()
}

pub fn discover(arch: &dyn Architecture, platform: &dyn Platform, image: &Image, opts: &Options) -> Program {
    let p = discover_from(arch, image, opts);
    let handlers = installed_handlers(&p, arch, platform.vectors(), image);
    if handlers.is_empty() {
        return p;
    }
    let mut opts = opts.clone();
    opts.entries.extend(handlers);
    discover_from(arch, image, &opts)
}

fn discover_from(arch: &dyn Architecture, image: &Image, opts: &Options) -> Program {
    let walker = Walker { arch, image };
    let names: HashMap<CodeAddr, &str> = image.functions.iter().map(|s| (s.at, s.name.as_str())).collect();

    let mut functions = BTreeSet::new();
    let mut covered = Vec::new();
    let mut work: Vec<CodeAddr> = vec![image.entry];
    work.extend(image.functions.iter().map(|s| s.at));
    work.extend(&opts.entries);

    // First find every function. Each new batch of pointer candidates can
    // reveal more calls, so repeat until nothing is added.
    loop {
        while let Some(f) = work.pop() {
            if functions.contains(&f) || !image.is_executable(f.addr) {
                continue;
            }
            functions.insert(f);
            let w = walker.walk(f, &functions);
            covered.extend(w.insns.values().map(|i| i.at.addr..i.next().addr));
            work.extend(w.callees);
        }
        covered = merge(covered);
        if opts.scan_pointers {
            for c in walker.pointer_candidates(&covered) {
                // Real code does not run into undefined instructions.
                if !functions.contains(&c) && !walker.walk(c, &functions).hit_undefined {
                    work.push(c);
                }
            }
        }
        if work.is_empty() {
            break;
        }
    }

    // Then rebuild them all with complete knowledge of the boundaries.
    let mut p = Program { entry: image.entry, functions: BTreeMap::new(), literal_pools: vec![], jump_tables: vec![] };
    let mut tables = BTreeMap::new();
    for &f in &functions {
        let mut w = walker.walk(f, &functions);
        if w.insns.is_empty() {
            continue;
        }
        tables.extend(std::mem::take(&mut w.tables).into_iter().map(|t| (t.at, t)));
        for i in w.insns.values() {
            for s in i.pre.iter().chain(&i.body) {
                if let Stmt::Let(_, ty, Expr::Load(Val::Const(a, _))) = s {
                    if image.read_const(*a, *ty).is_some() {
                        p.literal_pools.push(*a..*a + ty.bytes() as u64);
                    }
                }
            }
        }
        let name = names.get(&f).map_or_else(|| format!("sub_{:08x}", f.addr), |n| n.to_string());
        p.functions.insert(f, build(f, name, w));
    }
    p.literal_pools = merge(p.literal_pools);
    p.jump_tables = tables.into_values().collect();
    p
}
