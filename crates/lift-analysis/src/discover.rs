//! Recursive-descent code discovery.

use crate::symbolic::{Path, Resolved, Step};
use crate::transform::{Constants, Context, Inlined, LiteralPools, Transform};
use lift_core::program::{merge, JumpTable};
use lift_core::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Debug)]
pub struct Options {
    /// Extra function entry points, for example from an execution trace.
    pub entries: Vec<CodeAddr>,
    /// Addresses the file says the program holds, such as from relocations.
    /// Those that analysis does not reach otherwise are taken for functions.
    pub pointers: Vec<CodeAddr>,
    /// Treat data words that point at function prologues as entry points.
    pub scan_pointers: bool,
    /// Look for functions that nothing leads to where known code ends.
    pub sweep: bool,
    /// Also lift, of what is left when analysis is over, whatever reads as
    /// code, in case something leads there after all. These count as guesses,
    /// so nothing they read is taken to be data.
    pub orphans: bool,
    /// For programs that load their code while they run: the number of pictures
    /// to watch them for.
    pub observe: u64,
    /// The disc in the drive meanwhile.
    pub disc: Option<std::path::PathBuf>,
    /// Hears how far analysis is.
    pub watch: Option<Watch>,
    /// Told what each stage of the search is and what it found.
    pub say: Option<fn(&str)>,
}

impl Default for Options {
    fn default() -> Self {
        Options { entries: vec![], pointers: vec![], scan_pointers: true, sweep: true, orphans: false, observe: 7200, disc: None, watch: None, say: None }
    }
}

/// How far back to look for the bounds check of an indirect jump.
const MAX_PATH: usize = 64;
/// Steps that usually hold a jump's bounds check and little else.
const NEAR_PATH: usize = 8;

/// How many bytes before a call to look for the bank switch.
const MAX_LOOK_BACK: u64 = 24;

/// Longest function considered as a compiler's switch helper.
const MAX_HELPER: usize = 16;

/// So many guesses in a row may fail before the sweep gives up on a gap. This
/// gets past the constants and tables between functions, but not far into data.
const MAX_MISSES: usize = 8;

/// Compilers keep a program's code together, so a function that nothing leads
/// to, and all it leads to, lies this close to code that something does lead to.
const NEAR: u64 = 0x8000;

/// Instructions reached from one entry point.
#[derive(Default)]
pub(crate) struct Walk {
    pub(crate) insns: BTreeMap<CodeAddr, Lifted>,
    leaders: BTreeSet<CodeAddr>,
    /// How each instruction was first reached: from where, and whether by the
    /// taken side of a transfer.
    prev: HashMap<CodeAddr, (CodeAddr, bool)>,
    pub(crate) callees: BTreeSet<CodeAddr>,
    /// Possible code in banks that may or may not be mapped at the time.
    maybe: BTreeSet<CodeAddr>,
    /// Addresses of data that instructions take, such as tables of virtual
    /// functions that a constructor stores.
    named: BTreeSet<u64>,
    tables: Vec<JumpTable>,
    pub(crate) hit_undefined: bool,
    pub(crate) unlikely: bool,
}

pub(crate) struct Walker<'a> {
    pub(crate) arch: &'a dyn Architecture,
    pub(crate) image: &'a Image,
    pub(crate) watch: Option<Watch>,
}

impl Walker<'_> {
    fn report(&self, what: &'static str, done: usize, total: usize) {
        if let Some(watch) = self.watch {
            watch(what, done, total);
        }
    }

    pub(crate) fn walk(&self, entry: CodeAddr, functions: &BTreeSet<CodeAddr>) -> Walk {
        let mut w = Walk::default();
        let mut work = vec![(entry, None)];
        // Continuations of a bank switch, which may never run. What they look
        // like says nothing about the rest, so they come last.
        let mut doubtful = Vec::new();
        let mut doubt = false;
        while let Some((start, from)) = work.pop().or_else(|| {
            doubt = true;
            doubtful.pop()
        }) {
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
                if self.arch.is_data(self.image, at) {
                    break;
                }
                if self.arch.is_empty(self.image, at) {
                    w.unlikely |= !doubt;
                    break;
                }
                let Some(mut i) = self.arch.lift(self.image, at) else { break };
                if let Some(f) = from {
                    w.prev.insert(at, f);
                }
                if self.arch.is_undefined(&i) {
                    w.hit_undefined |= !doubt && !self.stops_on_purpose(at);
                    w.insns.insert(at, i);
                    break;
                }
                w.unlikely |= !doubt && self.arch.is_unlikely(self.image, at);
                if let Some(a) = self.arch.address_taken(self.image, at) {
                    if self.image.is_executable(a) {
                        w.maybe.insert(CodeAddr::new(a, at.mode));
                    } else if self.image.segment(a).is_some() {
                        w.named.insert(a);
                    }
                }
                for a in self.arch.table_targets(self.image, at) {
                    if self.image.is_executable(a) {
                        w.maybe.insert(CodeAddr::new(a, at.mode));
                    }
                }
                self.other_banks(&mut w, &i);
                self.resolve_indirect(&mut w, &mut i);
                self.computed_calls(&mut w, &i);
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
                    Flow::Syscall { next, .. } if i.cond.is_none() && self.switches_itself() => {
                        doubtful.push((*next, None))
                    }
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

    /// Whether an instruction that has no meaning is there on purpose: GCC and
    /// Clang put UD2, or UD1 with a reason, where a program must not get to.
    fn stops_on_purpose(&self, at: CodeAddr) -> bool {
        let byte = |n: u64| self.image.read(at.addr + n, Ty::I8);
        // UD1 has a prefix that says it is one of these.
        let from = u64::from(byte(0) == Some(0x67));
        matches!(self.arch.isa(), Isa::X86 | Isa::X86_64)
            && byte(from) == Some(0x0f)
            && byte(from + 1) == Some(if from == 0 { 0x0b } else { 0xb9 })
    }

    /// Whether what is at an address only jumps on: to another function, or
    /// through a pointer, as to what a library has.
    fn jumps_on(&self, at: u64) -> bool {
        let byte = |n: u64| self.image.read(at + n, Ty::I8);
        let to = |n: u64| self.image.read(at + n, Ty::I32).map(|v| v as i32 as i64);
        // A prefix that changes nothing.
        let from = u64::from(byte(0) == Some(0x48) && self.width() == 8);
        let after = at + from + 6;
        match (byte(from), byte(from + 1)) {
            (Some(0xe9), _) if from == 0 => to(1).is_some_and(|by| self.image.is_executable((at + 5).wrapping_add_signed(by))),
            (Some(0xff), Some(0x25)) => to(from + 2).is_some_and(|a| {
                let slot = if self.width() == 8 { after.wrapping_add_signed(a) } else { a as u32 as u64 };
                self.image.segment(slot).is_some_and(|s| !s.executable)
            }),
            _ => false,
        }
    }

    /// With a single window a program can only switch banks under its own feet,
    /// and continues at the same address in another one.
    fn switches_itself(&self) -> bool {
        self.image.banking.as_ref().is_some_and(|b| b.windows.len() == 1 && b.switch.is_some())
    }

    /// Transfers to a fixed CPU address where any of several banks may be.
    fn other_banks(&self, w: &mut Walk, i: &Lifted) {
        if self.image.banking.is_none() {
            return;
        }
        let addr = match &i.flow {
            Flow::Indirect { target: Val::Const(a, _), .. } | Flow::IndirectCall { target: Val::Const(a, _), .. } => *a,
            Flow::Syscall { next, .. } if i.cond.is_none() && self.switches_itself() => {
                let cpu = next.addr & 0xffff;
                let all = self.image.segments.iter().map(|s| CodeAddr::new(s.addr & !0xffff | cpu, next.mode));
                w.maybe.extend(all.filter(|a| a != next && self.image.is_executable(a.addr)));
                return;
            }
            _ => return,
        };
        let mut all = self.image.candidates(i.at, addr);
        if all.len() > 1 {
            if let Some(bank) = self.selected_bank(i.at) {
                if all.iter().any(|a| a >> 16 == bank) {
                    all.retain(|a| a >> 16 == bank);
                }
            }
        }
        w.maybe.extend(all.into_iter().map(|a| CodeAddr::new(a, i.at.mode)));
    }

    /// The bank that the program has just switched to on the way to `at`, if it
    /// is a constant. Only the Game Boy's bank controllers are understood.
    fn selected_bank(&self, at: CodeAddr) -> Option<u64> {
        if self.image.platform != PlatformId::GameBoy {
            return None;
        }
        // The instructions that run into this one, decoded from the bytes
        // before it: a function that was guessed may start in the middle.
        let before = (1..=MAX_LOOK_BACK.min(at.addr & 0xffff)).rev().find_map(|back| {
            let mut run = Vec::new();
            let mut next = CodeAddr::new(at.addr - back, at.mode);
            while next.addr < at.addr {
                let i = self.arch.lift(self.image, next)?;
                next = i.next();
                // Calls and traps come back to the instruction after them.
                let returns = matches!(i.flow, Flow::Call { .. } | Flow::IndirectCall { .. } | Flow::Syscall { .. });
                if returns || i.falls_through() {
                    run.push(i);
                } else {
                    run.clear();
                }
            }
            (next == at).then_some(run)
        })?;
        let mut path = Path::new(self.arch, self.image);
        path.watch_switch(0x2000..0x3000);
        let mut bank = None;
        for i in &before {
            path.run(&Step { insn: i, taken: false });
            let Flow::Call { target, .. } = i.flow else {
                // What is in another bank is taken to return to this one.
                if matches!(i.flow, Flow::IndirectCall { .. }) {
                    path.forget();
                }
                bank = path.take_switch().unwrap_or(bank);
                continue;
            };
            // A short subroutine may be what does the switching.
            let mut next = target;
            let mut returned = false;
            for _ in 0..MAX_HELPER {
                let Some(h) = self.arch.lift(self.image, next) else { break };
                next = h.next();
                // Writing the bank number is a trap.
                if !matches!(h.flow, Flow::Next | Flow::Syscall { .. }) {
                    returned = matches!(h.flow, Flow::Indirect { .. });
                    break;
                }
                path.run(&Step { insn: &h, taken: false });
            }
            let switched = path.take_switch();
            // Longer ones are taken to leave the bank as they found it.
            if returned {
                bank = switched.unwrap_or(bank);
            }
            path.forget();
        }
        bank
    }

    /// Symbolic state on arrival at `at`, along the way it was first reached.
    fn path_to(&self, w: &Walk, at: CodeAddr) -> Path<'_> {
        self.path_assuming(w, at, HashMap::new(), MAX_PATH)
    }

    /// The same for the last steps of the way only.
    fn path_assuming(&self, w: &Walk, mut at: CodeAddr, values: HashMap<RegId, u64>, steps: usize) -> Path<'_> {
        let mut path = Vec::new();
        while let (Some(&(p, taken)), true) = (w.prev.get(&at), path.len() < steps) {
            path.push(Step { insn: &w.insns[&p], taken });
            at = p;
        }
        let mut s = Path::new(self.arch, self.image);
        s.assume(values);
        for step in path.iter().rev() {
            s.run(step);
        }
        s
    }

    /// The constants that registers are set to in what was walked so far.
    /// Compilers put the address of a jump table into one before a loop, and a
    /// call in the loop ends the path that the table is looked for on.
    fn constants_set(&self, w: &Walk) -> BTreeSet<(RegId, u64)> {
        // Tables are in the image.
        self.constants(w, |v| self.image.segment(v).is_some())
    }

    fn constants(&self, w: &Walk, wanted: impl Fn(u64) -> bool) -> BTreeSet<(RegId, u64)> {
        let pointer = |r: RegId| self.arch.registers()[r.0 as usize].ty.bytes() >= 4;
        let sets = |i: &&Lifted| i.pre.iter().chain(&i.body).any(|s| matches!(s, Stmt::SetReg(r, _) if pointer(*r)));
        let mut found = BTreeSet::new();
        for i in w.insns.values().filter(sets) {
            let mut alone = Path::new(self.arch, self.image);
            alone.run(&Step { insn: i, taken: true });
            for s in i.pre.iter().chain(&i.body) {
                let Stmt::SetReg(r, _) = s else { continue };
                let v = alone.reg_constant(*r).filter(|&v| pointer(*r) && wanted(v));
                found.extend(v.map(|v| (*r, v)));
            }
        }
        found
    }

    /// Resolve a jump whose limit is in a register, by each small number that
    /// a register is set to.
    fn resolve_limited(&self, w: &Walk, i: &Lifted) -> Vec<Resolved> {
        let small = self.constants(w, |v| v > 0 && v < 0x100);
        let resolve = |&(r, v): &(RegId, u64)| self.path_assuming(w, i.at, HashMap::from([(r, v)]), NEAR_PATH).resolve(i);
        small.iter().filter_map(resolve).filter(|n| n.bounded && !n.constant).collect()
    }

    /// Resolve a jump that depends on such a register, if just one of the
    /// constants makes sense of it.
    fn resolve_assuming(&self, w: &Walk, i: &Lifted) -> Option<Resolved> {
        let stack = self.arch.stack_register()?;
        // Returns read the stack, and there are too many of them to try this.
        if i.body.iter().any(|s| matches!(s, Stmt::Let(_, _, Expr::Reg(r)) if *r == stack)) {
            return None;
        }
        // The way it was first reached can also give the index a value that it
        // only has then, so look at less of it.
        let all = self.constants_set(w);
        let found = [MAX_PATH, 24, 12, 6].into_iter().filter_map(|steps| {
            let mut good = all.iter().filter_map(|&(r, v)| {
                let resolved = self.path_assuming(w, i.at, HashMap::from([(r, v)]), steps).resolve(i)?;
                (resolved.bounded && !resolved.constant).then_some(resolved)
            });
            let first = good.next()?;
            good.all(|other| other.targets == first.targets).then_some(first)
        });
        // A longer way knows more about the index than holds on every way, so
        // the one that admits most cases is taken.
        found.reduce(|most, other| if other.targets.len() > most.targets.len() { other } else { most })
    }

    /// Some compilers implement `switch` as a call to a helper that looks up
    /// its return address in a table placed after the call (libgcc's
    /// `__gnu_thumb1_case_*`), or on the stack of a CPU without a link register
    /// (common in 6502 assembly). It never returns to the call, so merge the
    /// helper into the call and treat the whole as an indirect jump.
    fn inline_switch_helper(&self, w: &mut Walk, i: &mut Lifted) {
        let Flow::Call { target: helper, .. } = &i.flow else { return };
        let link = self.arch.link_register();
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
        let sets_link = |h: &Lifted| h.body.iter().any(|s| matches!(s, Stmt::SetReg(r, _) if Some(*r) == link));
        if link.is_some() && !insns.iter().any(sets_link) {
            return;
        }
        let Some(inlined) = Inlined::new(&insns) else { return };
        let mut merged = i.clone();
        let (target, mode) = inlined.append_to(&mut merged);
        merged.flow = Flow::Indirect { target, mode, known: vec![] };
        let mut path = self.path_to(w, i.at);
        let stack = self.arch.stack_register();
        let before = stack.map(|s| path.reg(s));
        let Some(r) = path.resolve(&merged) else { return };
        if stack.map(|s| path.reg(s)) != before {
            // The return address is still there, so the helper only calls.
            return;
        }
        let returns = r.targets.first() == Some(&i.next());
        if r.constant && (link.is_some() || returns) || !r.constant && r.table.is_empty() {
            return;
        }
        self.add_elsewhere(w, i.at, &r.elsewhere);
        if !r.constant {
            w.tables.push(JumpTable { at: i.at, targets: r.targets.clone(), data: r.table });
        }
        merged.flow = Flow::Indirect { target, mode, known: r.targets };
        *i = merged;
    }

    fn add_elsewhere(&self, w: &mut Walk, at: CodeAddr, cpu: &[u64]) {
        let all = cpu.iter().flat_map(|&a| self.image.candidates(at, a));
        w.maybe.extend(all.map(|a| CodeAddr::new(a, at.mode)));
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
        let resolved = match resolved {
            // What the first way to the jump says of the index need not hold on
            // others, so its last steps, with the bounds check, may admit more.
            Some(r) if !r.constant && r.bounded => {
                // The table's address may have been loaded before them.
                let admits_more = |n: &Resolved| n.bounded && r.targets.iter().all(|t| n.targets.contains(t));
                let near = self.path_assuming(w, i.at, HashMap::new(), NEAR_PATH).resolve(i);
                let more = near.filter(admits_more).or_else(|| self.resolve_assuming(w, i).filter(admits_more));
                Some(more.unwrap_or(r))
            }
            // Nor need a constant index: a state machine enters its switch with
            // the first state, and only the bounds check shows the others.
            Some(r) if r.constant && i.pre.iter().chain(&i.body).any(|s| matches!(s, Stmt::Let(_, _, Expr::Load(_)))) => {
                let admits_more = |n: &Resolved| !n.constant && n.bounded && r.targets.iter().all(|t| n.targets.contains(t));
                let near = [NEAR_PATH, 6, 3, 2].into_iter().find_map(|steps| {
                    self.path_assuming(w, i.at, HashMap::new(), steps).resolve(i).filter(admits_more)
                });
                // The limit it is checked against may be in a register that
                // was loaded before those steps.
                let near = near.or_else(|| self.resolve_limited(w, i).into_iter().filter(admits_more).max_by_key(|n| n.targets.len()));
                Some(near.unwrap_or(r))
            }
            r => r.or_else(|| self.resolve_assuming(w, i)),
        };
        let Some(r) = resolved else { return };
        self.add_elsewhere(w, i.at, &r.elsewhere);
        if !r.constant {
            w.tables.push(JumpTable { at: i.at, targets: r.targets.clone(), data: r.table });
        }
        i.flow = Flow::Indirect { target, mode, known: r.targets };
    }

    /// What a call to a computed address goes to, where the instructions before
    /// it tell: a constant, or a table that they check the index of. The call
    /// stays as it is; its targets are more places to look at.
    fn computed_calls(&self, w: &mut Walk, i: &Lifted) {
        let Flow::IndirectCall { .. } = i.flow else { return };
        self.kept_pointers(w, i);
        let Some(r) = self.path_to(w, i.at).resolve(i).filter(|r| r.constant || r.bounded) else { return };
        self.add_elsewhere(w, i.at, &r.elsewhere);
        w.maybe.extend(r.targets);
    }

    /// A call through a pointer that the program keeps in a global, read by the
    /// call or shortly before it: what the file has there is called until the
    /// program changes it.
    fn kept_pointers(&self, w: &mut Walk, call: &Lifted) {
        const BEFORE: usize = 4;
        let before = std::iter::successors(w.prev.get(&call.at), |p| w.prev.get(&p.0));
        let insns = before.take(BEFORE).filter_map(|p| w.insns.get(&p.0)).chain([call]);
        let mut found = Vec::new();
        for s in insns.flat_map(|i| i.pre.iter().chain(&i.body)) {
            let Stmt::Let(_, ty, Expr::Load(Val::Const(at, _))) = *s else { continue };
            if u64::from(ty.bytes()) != self.width() || self.image.volatile.iter().any(|v| v.contains(&at)) {
                continue;
            }
            let pointer = self.pointer(at).filter(|&a| self.image.is_executable(a));
            found.extend(pointer.map(|a| self.arch.code_pointer(a)));
        }
        w.maybe.extend(found);
    }

    /// Whether what was walked from a guessed address reads like a function:
    /// it is made of valid instructions that are nothing else already, never
    /// runs off into something else, and ends somewhere.
    fn plausible(
        &self,
        w: &Walk,
        covered: &[std::ops::Range<u64>],
        near: &[std::ops::Range<u64>],
        functions: &BTreeSet<CodeAddr>,
    ) -> bool {
        let known = |a: CodeAddr| w.insns.contains_key(&a) || functions.contains(&a);
        !w.hit_undefined
            && !w.unlikely
            && w.insns.keys().chain(&w.callees).all(|a| within(near, a.addr) || functions.contains(a))
            && !w.insns.keys().any(|a| within(covered, a.addr))
            && (w.insns.len() > 1 || w.insns.values().any(|i| matches!(i.flow, Flow::Jump(t) if functions.contains(&t))))
            && w.insns.values().any(|i| !i.falls_through())
            && w.insns.values().all(|i| {
                let target = match i.flow {
                    Flow::Jump(t) => self.image.is_executable(t.addr),
                    _ => true,
                };
                target && (!i.falls_through() || known(i.next()))
            })
    }

    /// Guess where functions that nothing leads to begin: compilers and
    /// programmers put them one after another, so look where known code ends.
    /// `ends` has the addresses at which it does, with the decoder mode.
    fn sweep(
        &self,
        ends: &BTreeSet<CodeAddr>,
        covered: &[std::ops::Range<u64>],
        near: &[std::ops::Range<u64>],
        functions: &BTreeSet<CodeAddr>,
        rejected: &mut BTreeSet<CodeAddr>,
    ) -> Vec<CodeAddr> {
        let mut found = Vec::new();
        for (number, &end) in ends.iter().enumerate() {
            self.report("gaps searched for more functions", number, ends.len());
            let n = covered.partition_point(|r| r.end <= end.addr);
            if covered.get(n).is_some_and(|r| r.contains(&end.addr)) {
                continue;
            }
            let Some(s) = self.image.segment(end.addr).filter(|s| self.searchable(s)) else { continue };
            let limit = covered.get(n).map_or(u64::MAX, |r| r.start).min(s.range().end);
            let align = self.arch.alignment(end.mode);
            let mut at = end.addr;
            let mut misses = 0;
            while at < limit && misses < MAX_MISSES {
                // Skip what fills the space between functions.
                let x86 = matches!(self.arch.isa(), Isa::X86 | Isa::X86_64);
                let padding = |a: &u64| match s.bytes[(*a - s.addr) as usize] {
                    0 => true,
                    // INT3 and NOP. There, FF begins jumps through pointers.
                    0xcc | 0x90 => x86,
                    b => b == 0xff && !x86,
                };
                let Some(next) = (at..limit).find(|a| !padding(a)) else { break };
                at = (next - next % align).max(at);
                let c = CodeAddr::new(at, end.mode);
                if !rejected.contains(&c) && !functions.contains(&c) {
                    if self.plausible(&self.walk(c, functions), covered, near, functions) {
                        found.push(c);
                        break;
                    }
                    rejected.insert(c);
                }
                misses += 1;
                // Try again after the next instruction that does not go on.
                while at < limit {
                    let Some(i) = self.arch.lift(self.image, CodeAddr::new(at, end.mode)) else {
                        at += align;
                        break;
                    };
                    at = i.next().addr;
                    if !i.falls_through() {
                        break;
                    }
                }
            }
        }
        found
    }

    /// Look all through the code, as Ghidra does, for what reads like the
    /// start of a function after the end of something else: of the code, the
    /// constants or the padding before it, or with a pointer to it in data.
    /// `known` is what is code or constants already.
    fn pattern_search(
        &self,
        known: &[std::ops::Range<u64>],
        near: &[std::ops::Range<u64>],
        functions: &BTreeSet<CodeAddr>,
        rejected: &mut BTreeSet<CodeAddr>,
        follow_pointers: bool,
    ) -> Vec<CodeAddr> {
        let pointed: BTreeSet<CodeAddr> =
            self.words().filter(|(a, _)| follow_pointers && !within(known, *a)).map(|(_, w)| self.arch.code_pointer(w)).collect();
        let mut found = Vec::new();
        // What the candidates so far take up, so that no other starts inside.
        let mut claimed: BTreeMap<u64, u64> = BTreeMap::new();
        for s in self.image.segments.iter().filter(|s| self.searchable(s)) {
            for &mode in self.arch.modes() {
                let align = self.arch.alignment(mode);
                for at in (s.range().start.next_multiple_of(align)..s.range().end).step_by(align as usize) {
                    if at % 0x4_0000 == 0 {
                        self.report("bytes searched for function starts", (at - s.addr) as usize, s.bytes.len());
                    }
                    let c = CodeAddr::new(at, mode);
                    if within(known, at) || !within(near, at) || claimed.range(..=at).next_back().is_some_and(|(_, &end)| at < end) {
                        continue;
                    }
                    let start = self.arch.function_start(self.image, c);
                    let likely = start == Start::Anywhere
                        || start == Start::AfterEnd
                            && (pointed.contains(&c)
                                || at.checked_sub(1).is_some_and(|a| within(known, a))
                                || self.arch.follows_end(self.image, c));
                    if !likely || functions.contains(&c) || rejected.contains(&c) {
                        continue;
                    }
                    let w = self.walk(c, functions);
                    if self.plausible(&w, known, near, functions) {
                        claimed.extend(w.insns.values().map(|i| (i.at.addr, i.next().addr)));
                        found.push(c);
                    } else {
                        rejected.insert(c);
                    }
                }
            }
        }
        found
    }

    /// A last guess, at what no other one took: code that goes on into other
    /// code, as the hand-written maths routines of the C library do, which jump
    /// into the middle of one another. That is only believed where it meets
    /// instructions that are known, at their beginnings. `tried` has what an
    /// earlier look has been at.
    fn leftovers(
        &self,
        taken: &[std::ops::Range<u64>],
        starts: &BTreeSet<u64>,
        near: &[std::ops::Range<u64>],
        functions: &BTreeSet<CodeAddr>,
        tried: &mut BTreeSet<CodeAddr>,
    ) -> Vec<CodeAddr> {
        let mut found = Vec::new();
        for s in self.image.segments.iter().filter(|s| self.searchable(s)) {
            for &mode in self.arch.modes() {
                let mut at = s.range().start;
                // Whether a function may begin here: nothing runs on to it.
                let mut begins = true;
                while at < s.range().end {
                    let n = taken.partition_point(|r| r.end <= at);
                    if let Some(r) = taken.get(n).filter(|r| r.start <= at) {
                        (at, begins) = (r.end, true);
                        continue;
                    }
                    // Zeros, INT3 and NOP fill the space between functions.
                    if matches!(s.bytes[(at - s.addr) as usize], 0 | 0x90 | 0xcc) {
                        (at, begins) = (at + 1, true);
                        continue;
                    }
                    let c = CodeAddr::new(at, mode);
                    if begins && within(near, at) && !functions.contains(&c) && tried.insert(c) {
                        let w = self.walk(c, functions);
                        if self.joins(&w, taken, starts, near, functions) {
                            found.push(c);
                        }
                    }
                    let i = self.arch.lift(self.image, c);
                    begins = i.as_ref().is_none_or(|i| !i.falls_through());
                    at = i.map_or(at + 1, |i| i.next().addr);
                }
            }
        }
        found
    }

    /// Like [`Self::plausible`], for code that may share what is known.
    fn joins(
        &self,
        w: &Walk,
        taken: &[std::ops::Range<u64>],
        starts: &BTreeSet<u64>,
        near: &[std::ops::Range<u64>],
        functions: &BTreeSet<CodeAddr>,
    ) -> bool {
        !w.hit_undefined
            && !w.unlikely
            // One instruction that runs on into a function counts only if it
            // does something that the fillers between functions do not.
            && (w.insns.len() > 1 || w.insns.values().any(|i| i.falls_through() && i.pre.iter().chain(&i.body).any(|s| matches!(s, Stmt::Let(_, _, Expr::Load(_))))))
            && w.callees.iter().all(|a| within(near, a.addr) || functions.contains(a))
            && w.insns.values().all(|i| {
                let shared = !within(taken, i.at.addr) || starts.contains(&i.at.addr);
                let target = !matches!(i.flow, Flow::Jump(t) if !self.image.is_executable(t.addr));
                let next = i.next();
                shared && target && (!i.falls_through() || w.insns.contains_key(&next) || functions.contains(&next))
            })
    }

    /// Whether guesses may be made in a segment. Memory that changes holds too
    /// many things that only look like code. The 2600's segments are all ROM;
    /// some are not marked so because a cartridge's chip answers for a few bytes.
    pub(crate) fn searchable(&self, s: &Segment) -> bool {
        let rom = s.read_only || self.image.platform == PlatformId::Atari2600;
        s.executable && (rom || self.image.volatile.is_empty())
    }

    /// The tables of code pointers among the code of a Windows program, such
    /// as those of virtual functions. Their bytes decode as instructions, but
    /// no code reads like several of its own addresses in a row.
    pub(crate) fn pointer_runs(&self) -> Vec<std::ops::Range<u64>> {
        const ENOUGH: u64 = 3;
        if self.image.format != "PE" {
            return vec![];
        }
        let (mut runs, mut run): (Vec<std::ops::Range<u64>>, std::ops::Range<u64>) = (vec![], 0..0);
        let words = self.words().filter(|&(a, _)| self.image.is_executable(a));
        for (at, word) in words.chain([(u64::MAX, 0)]) {
            if at != run.end || !self.image.is_executable(word) {
                if run.end - run.start >= self.width() * ENOUGH {
                    runs.push(run.clone());
                }
                run = at..at;
            }
            if self.image.is_executable(word) {
                run.end = at + self.width();
            }
        }
        runs
    }

    /// The size of an address in memory.
    pub(crate) fn width(&self) -> u64 {
        if self.image.isa == Isa::X86_64 {
            8
        } else {
            4
        }
    }

    /// The address in memory at `at`.
    fn pointer(&self, at: u64) -> Option<u64> {
        self.image.read(at, if self.width() == 8 { Ty::I64 } else { Ty::I32 })
    }

    /// The aligned words of the image that can be addresses, and where they are.
    fn words(&self) -> impl Iterator<Item = (u64, u64)> + '_ {
        let big = self.image.big_endian();
        let join = |a, &x: &u8| a << 8 | x as u64;
        self.image.segments.iter().flat_map(move |s| {
            s.bytes.chunks_exact(self.width() as usize).enumerate().map(move |(i, w)| {
                let w = if big { w.iter().fold(0, join) } else { w.iter().rev().fold(0, join) };
                (s.addr + self.width() * i as u64, w)
            })
        })
    }

    fn pointer_candidates(&self, covered: &[std::ops::Range<u64>]) -> Vec<CodeAddr> {
        let in_code = |a: u64| {
            let n = covered.partition_point(|r| r.end <= a);
            covered.get(n).is_some_and(|r| r.contains(&a))
        };
        let found: BTreeSet<CodeAddr> = self
            .words()
            .filter(|(a, _)| !in_code(*a))
            .map(|(_, w)| self.arch.code_pointer(w))
            .filter(|t| self.image.is_executable(t.addr) && !in_code(t.addr) && self.arch.is_prologue(self.image, *t))
            .collect();
        let mut found = found;
        found.extend(self.table_candidates(&in_code).into_iter().filter(|t| !in_code(t.addr)));
        found.into_iter().collect()
    }

    /// Whether what comes before is a return, with or without bytes to take off
    /// the stack.
    fn returns_before(&self, at: u64) -> bool {
        let Some(s) = self.image.segment(at) else { return false };
        let n = (at - s.addr) as usize;
        let byte = |back: usize| n.checked_sub(back).and_then(|i| s.bytes.get(i)).copied();
        byte(1) == Some(0xc3) || byte(3) == Some(0xc2) && byte(1) == Some(0)
    }

    /// Whether an address is on a boundary that instructions of several bytes
    /// without effect lead up to. GCC and Clang fill up with them, and Visual
    /// C++ 7 has a few of its own.
    fn filled_before(&self, at: u64) -> bool {
        const FILLERS: [&[u8]; 17] = [
            // MOV EDI, EDI and LEA of a register to itself.
            &[0x8b, 0xff],
            &[0x8d, 0x49, 0],
            &[0x8d, 0x76, 0],
            &[0x8d, 0x7f, 0],
            &[0x8d, 0x74, 0x26, 0],
            &[0x8d, 0x9b, 0, 0, 0, 0],
            &[0x8d, 0xb6, 0, 0, 0, 0],
            &[0x8d, 0xbf, 0, 0, 0, 0],
            &[0x8d, 0xa4, 0x24, 0, 0, 0, 0],
            &[0x8d, 0xb4, 0x26, 0, 0, 0, 0],
            &[0x8d, 0xbc, 0x27, 0, 0, 0, 0],
            // NOP with an operand.
            &[0x0f, 0x1f, 0],
            &[0x0f, 0x1f, 0x40, 0],
            &[0x0f, 0x1f, 0x44, 0, 0],
            &[0x0f, 0x1f, 0x80, 0, 0, 0, 0],
            &[0x0f, 0x1f, 0x84, 0, 0, 0, 0, 0],
            &[0x66, 0x90],
        ];
        let Some(s) = self.image.segment(at) else { return false };
        let before = &s.bytes[..(at - s.addr) as usize];
        at % 16 == 0 && FILLERS.iter().any(|f| before.ends_with(f))
    }

    /// Whether what comes before is a jump to an address in the code.
    fn jumps_before(&self, at: u64) -> bool {
        let Some(s) = self.image.segment(at) else { return false };
        let n = (at - s.addr) as usize;
        let jumps = |length: usize, opcode: u8| {
            n.checked_sub(length).is_some_and(|from| {
                let by = match length {
                    2 => i64::from(s.bytes[from + 1] as i8),
                    _ => i64::from(i32::from_le_bytes(s.bytes[from + 1..n].try_into().unwrap())),
                };
                s.bytes[from] == opcode && by > 0 && self.image.is_executable(at.wrapping_add_signed(by) & 0xffff_ffff)
            })
        };
        jumps(2, 0xeb) || jumps(5, 0xe9)
    }

    /// Whether what comes before is a jump out of the function before, or a
    /// call, which may be to what never returns. Compilers put nothing between
    /// that and the next function if it ends on a boundary.
    fn leaves_before(&self, at: u64) -> bool {
        let Some(s) = self.image.segment(at) else { return false };
        let n = (at - s.addr) as usize;
        let byte = |back: usize| n.checked_sub(back).and_then(|i| s.bytes.get(i)).copied();
        // JMP or CALL to an address.
        let relative = matches!(byte(5), Some(0xe8 | 0xe9)) && {
            let by = i32::from_le_bytes(s.bytes[n - 4..n].try_into().unwrap());
            let to = at.wrapping_add_signed(by as i64);
            self.image.is_executable(if self.width() == 4 { to & 0xffff_ffff } else { to })
        };
        // JMP through a register, through what it points at, and through an
        // address, such as that of an import.
        let through = |back: usize, modes: &[u8]| {
            byte(back) == Some(0xff) && byte(back - 1).is_some_and(|m| m >> 3 & 7 == 4 && m & 7 != 4 && modes.contains(&(m >> 6)))
        };
        let import = byte(6) == Some(0xff) && byte(5) == Some(0x25);
        relative || through(2, &[0, 3]) || through(3, &[1]) || through(6, &[2]) || import
    }

    /// The code that the tables of Visual C++ for exceptions lead to: what
    /// destroys objects on the way out of a function, and `catch` blocks. A
    /// number that tells the version of the compiler begins each table.
    fn exception_code(&self) -> BTreeSet<u64> {
        // Of versions up to 6, of 7, and of 8 and later.
        const VERSIONS: std::ops::RangeInclusive<u64> = 0x1993_0520..=0x1993_0522;
        // More than any function has.
        const MOST: u64 = 0x4000;
        let word = |a: u64| self.image.read(a, Ty::I32);
        let mut found = BTreeSet::new();
        for (at, _) in self.words().filter(|(_, w)| VERSIONS.contains(w)) {
            let field = |n: u64| word(at + 4 * n).unwrap_or(0);
            let (states, unwind, tries, blocks) = (field(1), field(2), field(3), field(4));
            if states > MOST || tries > MOST {
                continue;
            }
            // The state to go to next, and what to run.
            found.extend((0..states).map_while(|n| word(unwind + 8 * n + 4)));
            for block in (0..tries).map(|n| blocks + 20 * n) {
                let (Some(catches), Some(list)) = (word(block + 12), word(block + 16)) else { break };
                if catches <= MOST {
                    for catch in (0..catches).map_while(|n| word(list + 16 * n + 12)) {
                        found.insert(catch);
                        found.extend(self.resumes(catch));
                    }
                }
            }
        }
        found.retain(|&a| self.image.is_executable(a));
        found
    }

    /// Where a function goes on after a `catch` block of 32-bit Visual C++,
    /// which returns the address: `mov eax, address` and `ret`. Nothing else
    /// may lead there.
    fn resumes(&self, catch: u64) -> Vec<u64> {
        // More than such a block has, before the padding after it.
        const MOST: u64 = 0x1000;
        let byte = |a: u64| self.image.read(a, Ty::I8);
        (catch..catch + MOST)
            .take_while(|&a| !(byte(a) == Some(0xcc) && byte(a + 1) == Some(0xcc)))
            .filter(|&a| byte(a) == Some(0xb8) && byte(a + 5) == Some(0xc3))
            .filter_map(|a| self.image.read(a + 1, Ty::I32))
            .filter(|&to| self.image.is_executable(to))
            .collect()
    }

    /// Functions of a Windows program that too few pointers in a row lead to for
    /// `table_candidates`, but where something else speaks for each pointer:
    ///
    /// * A class with one or two virtual functions, as those of exceptions,
    ///   where code takes the address of the table. Those are in `named`. The
    ///   functions come right after a return or padding.
    /// * The methods in the class tables of Delphi.
    /// * The filters and handlers of `__try`, also after a return. Each entry of
    ///   their tables is the number of the block around it, the filter, which
    ///   `__finally` has none of, and the handler. The body of a `__try` often
    ///   ends by jumping over them, so one after a jump counts too, where all
    ///   three words of its entry are as they should be.
    /// * What the tables of C++ exceptions lead to.
    fn set_apart(&self, named: &BTreeSet<u64>, listed: &BTreeSet<u64>) -> BTreeSet<CodeAddr> {
        const MOST_STATES: u32 = 0x1000;
        if self.image.format != "PE" {
            return BTreeSet::new();
        }
        let begins = |w: u64| self.image.is_executable(w) && (self.returns_before(w) || self.filled_before(w));
        let width = self.width();
        let slots = |table: u64| (0..).map_while(move |i| self.pointer(table + width * i)).take_while(|&w| self.image.is_executable(w));
        let mut found: BTreeSet<u64> =
            named.iter().filter(|&&a| a % width == 0).flat_map(|&a| slots(a).take(2).filter(|&w| begins(w))).collect();
        let code = |found: BTreeSet<u64>| found.into_iter().map(|a| self.arch.code_pointer(a)).collect();
        // The loader has read the tables for exceptions of 64-bit programs.
        if width == 8 {
            return code(found);
        }
        found.extend(listed);
        found.extend(self.virtual_methods());
        // The C library has the cases of each function of the x87, among them
        // those for infinity, right after the function's name: often unaligned,
        // and where not, 16 bytes past the length that begins the name.
        let byte = |a: u64| self.image.read(a, Ty::I8).unwrap_or(0);
        let math = |a: u64| {
            let n = byte(a);
            (2..=14).contains(&n) && (1..=n).all(|i| (byte(a + i) as u8).is_ascii_alphanumeric()) && byte(a + n + 1) == 0
        };
        let unaligned = named.iter().flat_map(|&a| a..a + 32).filter(|a| a % 4 != 0);
        let aligned = named.iter().filter(|&&a| math(a)).map(|&a| a + 16).filter(|a| a % 4 == 0);
        for table in unaligned.chain(aligned) {
            const ENOUGH: usize = 3;
            let cases: Vec<u64> = slots(table).take(64).collect();
            if cases.len() >= ENOUGH && cases.iter().any(|&w| begins(w)) {
                found.extend(cases);
            }
        }
        // Outside them all is -1, and -2 from Visual C++ 2005 on.
        let state = |w: u64| (w as u32).wrapping_add(2) <= MOST_STATES;
        let (mut last, mut before) = (None, None);
        for (at, w) in self.words() {
            if self.image.is_executable(at) {
                (last, before) = (None, None);
                continue;
            }
            let filter = |f: u64| f == 0 || self.image.is_executable(f);
            let listed = last.is_some_and(state) || last.is_some_and(filter) && before.is_some_and(state);
            if listed && begins(w) {
                found.insert(w);
            }
            // The whole entry: a level, then a filter or none, then a handler.
            let code = |a: u64| self.image.is_executable(a);
            let handler = before.is_some_and(state) && last.is_some_and(filter) && code(w);
            if handler && at >= 8 {
                found.extend(last.into_iter().chain([w]).filter(|&a| code(a) && self.jumps_before(a)));
            }
            (last, before) = (Some(w), last);
        }
        code(found)
    }

    /// The methods in the class tables of Delphi, which are among the code and
    /// start with a pointer to the end of their fixed part. That has the name
    /// of the class and methods that every class has, and the virtual methods
    /// of the class follow it.
    fn virtual_methods(&self) -> Vec<u64> {
        // The size of the fixed part, and where in it the class name is: of
        // Delphi 3, of 4 to 2007, and of 2009 and later.
        const VERSIONS: [(u64, u64); 3] = [(64, 28), (76, 32), (88, 32)];
        // More virtual methods than any class has.
        const MOST: u64 = 0x1000;
        // A length, and then letters.
        let is_name = |a: u64| {
            let Some(b) = self.image.segment(a).and_then(|s| s.bytes.get((a - s.addr) as usize..)) else { return false };
            let name = b.first().and_then(|&n| b.get(1..1 + n as usize)).unwrap_or_default();
            name.first().is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_') && name.iter().all(|c| (0x20..0x7f).contains(c))
        };
        let mut found = Vec::new();
        for (at, word) in self.words() {
            let Some(&(_, name)) = VERSIONS.iter().find(|v| at + v.0 == word) else { continue };
            let field = |n: u64| self.pointer(at + n).unwrap_or(0);
            if !is_name(field(name)) {
                continue;
            }
            // The class's other tables come after its methods.
            let end = (4..=name).step_by(4).map(field).filter(|&a| a >= word).min().unwrap_or(word);
            let end = end.min(word + 4 * MOST);
            // The name, the size of an object and the parent class come first.
            let methods = (at + name + 12..end).step_by(4).filter_map(|a| self.pointer(a));
            found.extend(methods.filter(|&m| self.image.is_executable(m)));
        }
        found
    }

    /// Targets of tables of code pointers in a Windows program, such as those
    /// of virtual functions and of what runs before `main`. Several in a row
    /// are no chance, so a function there need not begin like most do: it is
    /// enough that it is aligned, after padding, or that it comes right after a
    /// return, as in libraries built to be small. A few empty slots do not end a
    /// table: the lists of what the C library runs before `main` and at exit
    /// have them. In what was unpacked, code and data are one writable section
    /// and nothing is aligned.
    fn table_candidates(&self, in_code: &dyn Fn(u64) -> bool) -> Vec<CodeAddr> {
        const ENOUGH: usize = 3;
        if self.image.format != "PE" {
            return vec![];
        }
        let width = self.width();
        // The tables of switches in 64-bit code count from the image, whose
        // headers are its first segment.
        let table_base = self.image.segments.first().filter(|_| width == 8).map_or(0, |s| s.addr);
        let unpacked = |a: u64| self.image.segment(a).is_some_and(|s| s.executable && !s.read_only);
        // Whether what is before ends a function: a return, a jump or padding.
        let ends_before = |at: u64| {
            let Some(s) = self.image.segment(at) else { return false };
            let n = (at - s.addr) as usize;
            let byte = |back: usize| n.checked_sub(back).and_then(|i| s.bytes.get(i)).copied();
            matches!(byte(1), Some(0x90 | 0xc3 | 0xcc))
                || byte(3) == Some(0xc2) && byte(1) == Some(0)
                || byte(2) == Some(0xeb)
                || byte(5) == Some(0xe9)
        };
        let begins = |at: u64| {
            if unpacked(at) {
                return ends_before(at);
            }
            if self.image.is_executable(at) && self.returns_before(at) {
                return true;
            }
            let before = at.checked_sub(1).and_then(|a| {
                let s = self.image.segment(a)?;
                s.bytes.get((a - s.addr) as usize)
            });
            // Or set off by nothing but the table of a switch before it, and
            // there are those that open in a way that nothing else does.
            let code_word = |back: u64| {
                let s = self.image.segment(at.checked_sub(back)?)?;
                let n = (at - back - s.addr) as usize;
                let word = u32::from_le_bytes(s.bytes.get(n..n + 4)?.try_into().ok()?);
                Some(self.image.is_executable(table_base + word as u64))
            };
            // Compilers told to make small code align nothing, and fill at most
            // with INT3.
            let first = self.image.segment(at).is_some_and(|s| s.executable && s.addr == at);
            if first || self.image.is_executable(at) && (before == Some(&0xcc) || self.leaves_before(at)) {
                return true;
            }
            let after_table = code_word(4) == Some(true) && code_word(8) == Some(true);
            // Or the small numbers that index such a table, right behind it.
            let after_picks = || {
                let s = self.image.segment(at)?;
                let small = |back: u64| at.checked_sub(back + s.addr).is_some_and(|n| s.bytes[n as usize] < 0x20);
                (1..=256).take_while(|&n| small(n)).find(|&n| code_word(n + 4) == Some(true) && code_word(n + 8) == Some(true))
            };
            self.image.is_executable(at) && after_table
                || at % 16 == 0
                && self.image.is_executable(at)
                && (matches!(before, Some(0x90 | 0xc3 | 0xcc)) || after_picks().is_some() || self.leaves_before(at) || self.filled_before(at))
                || self.arch.is_prologue(self.image, self.arch.code_pointer(at))
        };
        // Aligned, with padding before it that follows a return, a jump, or what a
        // switch picks with: its table, or the small numbers that index it.
        let after_padding = |at: u64| {
            let Some(s) = self.image.segment(at) else { return false };
            let mut n = (at - s.addr) as usize;
            let padding = |n: usize| n > 0 && matches!(s.bytes.get(n - 1), Some(0x90 | 0xcc));
            if at % 16 != 0 || !padding(n) {
                return false;
            }
            while padding(n) {
                n -= 1;
            }
            let picks = n.checked_sub(4).and_then(|from| s.bytes.get(from..n)).is_some_and(|b| b.iter().all(|&b| b < 0x20));
            // Or the table of addresses of one.
            let table = [4, 8].iter().all(|&back| {
                let word = n.checked_sub(back).and_then(|from| s.bytes.get(from..from + 4));
                word.is_some_and(|w| self.image.is_executable(table_base + u32::from_le_bytes(w.try_into().unwrap()) as u64))
            });
            picks || table || ends_before(s.addr + n as u64) || self.leaves_before(s.addr + n as u64)
        };
        let mut found = Vec::new();
        let mut run: Vec<u64> = Vec::new();
        let mut last = 0;
        let mut alone = Vec::new();
        let mut empty = 0;
        let words = self.words().filter(|&(a, _)| !self.image.is_executable(a) || unpacked(a) && !in_code(a));
        for (at, word) in words.chain([(0, 0)]) {
            empty = if word == 0 { empty + 1 } else { 0 };
            if at != last + width || !self.image.is_executable(word) && !(1..=4).contains(&empty) {
                if run.len() >= ENOUGH {
                    found.extend(run.iter().filter(|&&t| begins(t)).map(|&t| self.arch.code_pointer(t)));
                }
                run.clear();
            }
            if self.image.is_executable(word) {
                run.push(word);
            }
            // Unpacked programs keep single pointers among other values.
            // Elsewhere a single pointer is believed if what it points at is
            // set off as compilers set functions off, whatever it begins with.
            // So it is if that does nothing but jump on.
            let set_off = |a| after_padding(a) || ends_before(a) && self.jumps_on(a);
            if self.image.is_executable(word) && (unpacked(at) && ends_before(word) || set_off(word)) {
                alone.push(self.arch.code_pointer(word));
            }
            last = at;
        }
        found.extend(alone);
        // Nor are their tables aligned.
        for s in self.image.segments.iter().filter(|s| unpacked(s.addr)) {
            for shift in 1..width as usize {
                let mut run: Vec<u64> = Vec::new();
                let words = s.bytes.get(shift..).unwrap_or_default().chunks_exact(width as usize);
                for (i, w) in words.chain([&[0; 8][..width as usize]]).enumerate() {
                    let word = w.iter().rev().fold(0, |a, &x| a << 8 | x as u64);
                    let at = s.addr + shift as u64 + width * i as u64;
                    if !in_code(at) && self.image.is_executable(word) {
                        run.push(word);
                        continue;
                    }
                    if run.len() >= ENOUGH {
                        found.extend(run.iter().filter(|&&t| ends_before(t)).map(|&t| self.arch.code_pointer(t)));
                    }
                    run.clear();
                }
            }
        }
        found
    }
}

/// `items.iter().map(f)`, on all processors. The results are in the order of
/// the items.
fn map_in_parallel<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(items.len());
    // Items differ a lot in cost, so each thread takes the next one when free.
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let n = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(n) else { return done };
            done.push((n, f(item)));
        }
    };
    let mut done: Vec<(usize, R)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        workers.into_iter().flat_map(|w| w.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    });
    done.sort_unstable_by_key(|&(n, _)| n);
    done.into_iter().map(|(_, r)| r).collect()
}

/// The constant memory that an instruction reads at a fixed address.
pub(crate) fn constants_read<'a>(image: &'a Image, i: &'a Lifted) -> impl Iterator<Item = std::ops::Range<u64>> + 'a {
    i.pre.iter().chain(&i.body).filter_map(|s| match s {
        Stmt::Let(_, ty, Expr::Load(Val::Const(a, _))) if image.read_const_from(i.at, *a, *ty).is_some() => {
            let a = image.resolve(i.at, *a).unwrap_or(*a);
            Some(a..a + ty.bytes() as u64)
        }
        _ => None,
    })
}

/// Whether sorted, merged ranges hold an address.
pub(crate) fn within(ranges: &[std::ops::Range<u64>], a: u64) -> bool {
    ranges.get(ranges.partition_point(|r| r.end <= a)).is_some_and(|r| r.start <= a)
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
    let cx = Context { arch, image, facts: &Default::default() };
    LiteralPools.run(&mut p, &cx);
    Constants.run(&mut p, &cx);
    let insns = p.functions.values().flat_map(|f| f.blocks.values()).flat_map(|b| &b.insns);
    let mut halves = Vec::new();
    for f in p.functions.values() {
        for i in f.blocks.values().flat_map(|b| &b.insns) {
            for s in &i.body {
                if let Stmt::Store { addr: Val::Const(a, _), val: Val::Const(v, Ty::I8) } = s {
                    halves.push((f.at, *a, *v));
                }
            }
        }
    }
    // An 8-bit CPU stores the two halves of a pointer separately. A function
    // that installs several handlers does so in some order, so pair them up.
    let half = |f: CodeAddr, at: u64| halves.iter().filter(move |h| h.0 == f && h.1 == at).map(|h| h.2);
    let mut pairs = BTreeSet::new();
    for &f in p.functions.keys() {
        for &v in vectors {
            pairs.extend(half(f, v).zip(half(f, v + 1)).map(|(lo, hi)| lo | hi << 8));
        }
    }
    let pairs = pairs.into_iter().flat_map(|a| image.candidates(image.entry, a)).map(|a| arch.code_pointer(a));
    insns
        .flat_map(|i| &i.body)
        .filter_map(|s| match s {
            Stmt::Store { val: Val::Const(_, Ty::I8), .. } => None,
            Stmt::Store { addr: Val::Const(a, _), val: Val::Const(v, _) } if vectors.contains(a) => {
                Some(arch.code_pointer(*v))
            }
            _ => None,
        })
        .chain(pairs)
        .filter(|h| image.is_executable(h.addr) && !p.functions.contains_key(h))
        .collect()
}

pub fn discover(arch: &dyn Architecture, platform: &dyn Platform, image: &Image, opts: &Options) -> Program {
    // Without interrupt vectors there are no handlers to look for first.
    if platform.vectors().is_empty() {
        return discover_from(arch, image, opts);
    }
    // Guesses must not count as installing handlers, so they come last.
    let plain = Options { sweep: false, orphans: false, ..opts.clone() };
    let p = discover_from(arch, image, &plain);
    let handlers = installed_handlers(&p, arch, platform.vectors(), image);
    if handlers.is_empty() && !opts.sweep {
        return p;
    }
    let mut opts = opts.clone();
    opts.entries.extend(handlers);
    discover_from(arch, image, &opts)
}

fn discover_from(arch: &dyn Architecture, image: &Image, opts: &Options) -> Program {
    let walker = Walker { arch, image, watch: opts.watch };
    let names: HashMap<CodeAddr, &str> = image.functions.iter().map(|s| (s.at, s.name.as_str())).collect();

    let mut functions = BTreeSet::new();
    let mut covered = Vec::new();
    let mut rejected = BTreeSet::new();
    let mut ends = BTreeSet::new();
    // Where the known instructions begin, and what the last guesses were about.
    let (mut starts, mut tried) = (BTreeSet::new(), BTreeSet::new());
    let runs = walker.pointer_runs();
    let mut table_data = runs.clone();
    // The first word of a run may be the end of the code before a table, with
    // its padding, which happens to read as an address. So only what is past
    // that word is taken to be table.
    // Nor is the last word: a function after a table may read as one more.
    let in_table = |w: &Walk| w.insns.keys().any(|a| [a.addr - 4, a.addr, a.addr + 4].iter().all(|&a| within(&runs, a)));
    // A function that code or data points at can have instructions that read as
    // a table, as ones that move vectors to and from the stack do. It is still
    // one if it starts outside every table, right after a return or on a
    // boundary that padding leads up to.
    let set_off = |c: CodeAddr| {
        let Some(s) = image.segment(c.addr) else { return false };
        let n = (c.addr - s.addr) as usize;
        let byte = |back: usize| n.checked_sub(back).and_then(|i| s.bytes.get(i)).copied();
        let returned = byte(1) == Some(0xc3) || byte(3) == Some(0xc2) && byte(1) == Some(0);
        let padded = c.addr % 16 == 0 && matches!(byte(1), Some(0x90 | 0xcc));
        matches!(arch.isa(), Isa::X86 | Isa::X86_64) && (returned || padded) && !within(&runs, c.addr)
    };
    // Constants that instructions read from among the code.
    let mut pools = Vec::new();
    let mut named = BTreeSet::new();
    // The functions there were before any guessing.
    let mut sure = None;
    let mut near = Vec::new();
    let mut work: Vec<CodeAddr> = vec![image.entry];
    work.extend(image.functions.iter().map(|s| s.at));
    work.extend(&opts.entries);

    // What the tables of C++ exceptions of a 32-bit program name. A 64-bit
    // one has these among what the loader found.
    let listed = match opts.scan_pointers && image.format == "PE" && walker.width() == 4 {
        true => walker.exception_code(),
        false => BTreeSet::new(),
    };

    let say = |what: String| _ = opts.say.map(|say| say(&what));
    say(format!("{} functions listed by the file, {} by its tables of C++ exceptions", image.functions.len(), listed.len()));
    // Where the batch of work at hand comes from, and how many functions the
    // batches from one place have added so far.
    let mut source = "the entry point, what the file lists, and calls";
    let mut tally = (source, 0);
    let tell = |(from, added): (&str, usize), total: usize| {
        if added > 0 {
            say(format!("  {added} more functions from {from}: {total} in all"));
        }
    };

    // First find every function. Each new batch of pointer candidates can
    // reveal more calls, so repeat until nothing is added.
    loop {
        let had = functions.len();
        while let Some(f) = work.pop() {
            if functions.contains(&f) || !image.is_executable(f.addr) {
                continue;
            }
            functions.insert(f);
            walker.report("functions found", functions.len(), 0);
            let w = walker.walk(f, &functions);
            covered.extend(w.insns.values().map(|i| i.at.addr..i.next().addr));
            starts.extend(w.insns.keys().map(|a| a.addr));
            table_data.extend(w.tables.iter().flat_map(|t| t.data.iter().cloned()));
            ends.extend(w.insns.values().filter(|i| !i.falls_through()).map(|i| i.next()));
            pools.extend(w.insns.values().flat_map(|i| constants_read(image, i)));
            work.extend(w.callees);
            named.extend(w.named);
            for c in w.maybe {
                if functions.contains(&c) || rejected.contains(&c) {
                    continue;
                }
                let t = walker.walk(c, &functions);
                if t.hit_undefined || t.unlikely || in_table(&t) && !set_off(c) {
                    rejected.insert(c);
                } else {
                    work.push(c);
                }
            }
        }
        if tally.0 != source {
            tell(tally, had);
            tally = (source, 0);
        }
        tally.1 += functions.len() - had;
        covered = merge(covered);
        let in_code = |a: u64| {
            let n = covered.partition_point(|r| r.end <= a);
            covered.get(n).is_some_and(|r| r.contains(&a))
        };
        let apart = if opts.scan_pointers { walker.set_apart(&named, &listed) } else { BTreeSet::new() };
        for &c in opts.pointers.iter().chain(&apart) {
            // What the tables name is entered from outside, also where a walk
            // ran into it: from a call to throw, which does not return.
            if (!in_code(c.addr) || listed.contains(&c.addr)) && !functions.contains(&c) {
                let t = walker.walk(c, &functions);
                if !t.hit_undefined && !t.unlikely {
                    work.push(c);
                }
            }
        }
        if opts.scan_pointers {
            for c in walker.pointer_candidates(&covered) {
                // Real code does not run into undefined instructions.
                if !functions.contains(&c) {
                    let w = walker.walk(c, &functions);
                    // Code can read like a table by chance, so one that opens as
                    // functions do is believed.
                    if !w.hit_undefined && (!in_table(&w) || arch.is_prologue(image, c) || set_off(c)) {
                        work.push(c);
                    }
                }
            }
        }
        source = "pointers and tables in data";
        // Guesses come once nothing else is left to follow, the surer first.
        if work.is_empty() && opts.sweep {
            if sure.is_none() {
                sure = Some(functions.clone());
                let around = covered.iter().map(|r| r.start.saturating_sub(NEAR)..r.end.saturating_add(NEAR));
                near = merge(around.collect());
                say("nothing leads further: guessing where the rest begin".into());
            }
            let taken = merge(covered.iter().chain(&table_data).chain(&pools).cloned().collect());
            source = "what reads like the start of a function";
            work = walker.pattern_search(&taken, &near, &functions, &mut rejected, opts.scan_pointers);
            if work.is_empty() {
                source = "what follows where code ends";
                work = walker.sweep(&ends, &taken, &near, &functions, &mut rejected);
            }
            if work.is_empty() && image.format == "PE" {
                source = "code that goes on into other code";
                work = walker.leftovers(&taken, &starts, &near, &functions, &mut tried);
            }
        }
        if work.is_empty() {
            break;
        }
    }

    tell(tally, functions.len());
    let mut also = Vec::new();
    if opts.orphans {
        let taken = merge(covered.iter().chain(&table_data).chain(&pools).cloned().collect());
        also = crate::orphans::left_over(&walker, &functions, taken, merge(covered.clone()), starts.clone());
        also.retain(|c| functions.insert(*c));
    }
    if !also.is_empty() {
        say(format!("  {} more functions that nothing is known to lead to", also.len()));
    }
    say(format!("rebuilding {} functions, {} of them guesses", functions.len(), sure.as_ref().map_or(0, |s| functions.len() - s.len())));

    // Then rebuild them all with complete knowledge of the boundaries.
    let mut p = Program { entry: image.entry, functions: BTreeMap::new(), literal_pools: vec![], jump_tables: vec![], guessed: BTreeSet::new() };
    if let Some(sure) = sure {
        p.guessed = functions.difference(&sure).copied().collect();
    }
    p.guessed.extend(also);
    // The boundaries are settled, so each function can be rebuilt on its own.
    let all: Vec<CodeAddr> = functions.iter().copied().collect();
    let done = AtomicUsize::new(0);
    let rebuilt = map_in_parallel(&all, |&f| {
        walker.report("functions rebuilt", done.fetch_add(1, Ordering::Relaxed), all.len());
        let mut w = walker.walk(f, &functions);
        if w.insns.is_empty() {
            return None;
        }
        // What a guess reads is not taken to be anything but data.
        let guessed = p.guessed.contains(&f);
        let mut tables = std::mem::take(&mut w.tables);
        let mut pools: Vec<_> = w.insns.values().flat_map(|i| constants_read(image, i)).collect();
        if guessed {
            tables.clear();
            pools.clear();
        }
        let name = names.get(&f).map_or_else(|| format!("sub_{:08x}", f.addr), |n| n.to_string());
        Some((build(f, name, w), tables, pools))
    });
    // In address order, so that a later function's table wins, as ever.
    let mut tables = BTreeMap::new();
    for (function, found, pools) in rebuilt.into_iter().flatten() {
        tables.extend(found.into_iter().map(|t| (t.at, t)));
        p.literal_pools.extend(pools);
        p.functions.insert(function.at, function);
    }
    p.literal_pools = merge(p.literal_pools);
    p.jump_tables = tables.into_values().collect();
    say(format!("{} jump tables", p.jump_tables.len()));
    p
}
