//! Walks the paths of known functions on made-up state, to see which code
//! addresses they work out.
//!
//! Nothing runs: instructions are evaluated on registers and memory that exist
//! only here, calls are stepped over, and no import, system call or device is
//! reached. A register or a place in memory whose value is not known holds a
//! marker, so that what is worked out from it names no code.
//!
//! Where a call passes values that are known, the function called is walked
//! again with each set of them: a function pointer or a case number passed down
//! then leads on. What comes from outside the program stays unknown.

use lift_core::eval::{Evaluator, Host, Next};
use lift_core::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Instructions evaluated for one function, on all its paths together.
const BUDGET: usize = 4000;
/// Times one instruction is evaluated, so that loops end.
const VISITS: u8 = 3;
/// Where the markers of unknown values lie, and the made-up stack.
const UNKNOWN: u64 = 0xdead_0000;
const STACK: u64 = 0x7ffd_0000;
/// Sets of arguments that one function is walked with, and how far down calls
/// they are followed.
const MOST_CALLS: usize = 8;
const DEPTH: usize = 3;
/// Arguments taken from the stack of a 32-bit program.
const ON_STACK: u64 = 4;
/// How much of what an imported function is given a pointer to is forgotten.
const BUFFER: u64 = 256;

/// An address of code that a path worked out.
#[derive(Clone, Copy, Debug)]
pub struct Computed {
    /// The instruction that used it.
    pub at: u64,
    /// Whether it was jumped to or called, rather than only stored.
    pub taken: bool,
}

#[derive(Clone)]
struct State<'a> {
    image: &'a Image,
    registers: Vec<u64>,
    /// What this path has written.
    written: HashMap<u64, u8>,
    stored: Vec<u64>,
}

impl Host for State<'_> {
    fn reg(&mut self, r: RegId) -> u64 {
        self.registers.get(r.0 as usize).copied().unwrap_or(UNKNOWN)
    }
    fn set_reg(&mut self, r: RegId, v: u64) {
        if let Some(slot) = self.registers.get_mut(r.0 as usize) {
            *slot = v;
        }
    }
    fn load(&mut self, addr: u64, ty: Ty) -> u64 {
        let initial = self.image.read(addr, ty);
        let mut value = 0;
        for n in (0..u64::from(ty.bytes()).min(8)).rev() {
            let byte = self.written.get(&addr.wrapping_add(n)).map(|&b| u64::from(b));
            let byte = byte.or_else(|| initial.map(|v| v >> (8 * if self.image.big_endian() { u64::from(ty.bytes()) - 1 - n } else { n }) & 0xff));
            let Some(byte) = byte else { return UNKNOWN & ty.mask() };
            value |= byte << (8 * n);
        }
        value
    }
    fn store(&mut self, addr: u64, ty: Ty, v: u64) {
        for n in 0..u64::from(ty.bytes()).min(8) {
            self.written.insert(addr.wrapping_add(n), (v >> (8 * n)) as u8);
        }
        if ty.bytes() >= 2 {
            self.stored.push(v);
        }
    }
    fn intrinsic(&mut self, _: &'static str, _: &[u64]) -> u64 {
        UNKNOWN
    }
}

/// What is known of an imported function.
#[derive(Clone, Default, Debug)]
pub struct Import {
    /// How many stack slots its arguments take, in a 32-bit program, or how
    /// many arguments it has.
    pub slots: u64,
    /// Which of those are pointers, to what it may read or write.
    pub pointers: Vec<u64>,
    /// Whether it removes its arguments from the stack itself.
    pub callee_pops: bool,
    /// The values it may return, where that is a few that programs choose by.
    pub returns: Vec<u64>,
}

/// By the address of the slot that a call reads its target from.
pub type Imports = HashMap<u64, Import>;

/// The addresses of code that the functions of `program` work out, of those
/// that `wanted` accepts.
pub fn computed(
    arch: &dyn Architecture,
    image: &Image,
    program: &Program,
    wanted: impl Fn(u64) -> bool,
    imports: &Imports,
    watch: Option<Watch>,
) -> BTreeMap<u64, Computed> {
    let stack = arch.stack_register();
    // Registers that a call may change.
    let lost: &[usize] = match image.isa {
        Isa::X86 => &[0, 1, 2],
        Isa::X86_64 => &[0, 1, 2, 8, 9, 10, 11],
        _ => &[0, 1, 2, 3],
    };
    let explorer = Explorer { arch, image, lost, stack, imports, program };
    let mut found = BTreeMap::new();
    // What each function has been called with so far.
    let mut seen: HashMap<CodeAddr, BTreeSet<Arguments>> = HashMap::new();
    let mut calls: Vec<(CodeAddr, Arguments)> = Vec::new();
    for (number, function) in program.functions.values().enumerate() {
        if let Some(watch) = watch {
            watch("functions explored", number, program.functions.len());
        }
        explorer.walk(function, &Arguments::default(), &wanted, &mut found, &mut calls);
    }
    for _ in 0..DEPTH {
        for (callee, arguments) in std::mem::take(&mut calls) {
            let Some(function) = program.functions.get(&callee) else { continue };
            let known = seen.entry(callee).or_default();
            if known.len() < MOST_CALLS && known.insert(arguments.clone()) {
                explorer.walk(function, &arguments, &wanted, &mut found, &mut calls);
            }
        }
    }
    found
}

/// The known values a function is called with.
#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Arguments {
    registers: Vec<(usize, u64)>,
    /// Those on the stack, by their place above the return address.
    stack: Vec<(u64, u64)>,
}

/// Whether a value comes from no marker.
fn known(v: u64) -> bool {
    !(UNKNOWN - 0x1_0000..UNKNOWN + 0x2_0000).contains(&v) && !(STACK - 0x10_0000..STACK + 0x1_0000).contains(&v)
}

struct Explorer<'a> {
    arch: &'a dyn Architecture,
    image: &'a Image,
    lost: &'static [usize],
    stack: Option<RegId>,
    imports: &'a Imports,
    program: &'a Program,
}

impl<'a> Explorer<'a> {
    /// The registers that may hold arguments.
    fn passing(&self) -> &'static [usize] {
        match self.image.isa {
            // ECX and EDX, of `thiscall` and `fastcall`.
            Isa::X86 => &[1, 2],
            Isa::X86_64 => &[1, 2, 8, 9],
            _ => &[0, 1, 2, 3],
        }
    }

    fn width(&self) -> u64 {
        if self.image.isa == Isa::X86_64 {
            8
        } else {
            4
        }
    }

    /// The imported function that an instruction calls: through a slot, or by
    /// way of a function that only jumps on through it.
    fn imported(&self, i: &Lifted) -> Option<&'a Import> {
        let slot = |i: &Lifted| {
            i.pre.iter().chain(&i.body).find_map(|s| match s {
                Stmt::Let(_, _, Expr::Load(Val::Const(a, _))) => self.imports.get(a),
                _ => None,
            })
        };
        match i.flow {
            Flow::IndirectCall { .. } => slot(i),
            Flow::Call { target, .. } => {
                let first = self.program.functions.get(&target)?.blocks.get(&target)?.insns.first()?;
                matches!(first.flow, Flow::Indirect { .. }).then(|| slot(first))?
            }
            _ => None,
        }
    }

    /// What the function called removes from the stack besides the return
    /// address: what its `RET` with a number says.
    fn popped(&self, callee: CodeAddr) -> u64 {
        let Some(f) = self.program.functions.get(&callee) else { return 0 };
        let mut insns = f.blocks.values().flat_map(|b| &b.insns);
        let byte = |a: u64| self.image.read(a, Ty::I8);
        insns
            .find(|i| byte(i.at.addr) == Some(0xc2) && i.size == 3)
            .and_then(|i| self.image.read(i.at.addr + 1, Ty::I16))
            .unwrap_or(0)
    }

    /// What an imported function does with its arguments: code that it is
    /// handed is called, and what a pointer to a local points at is written.
    fn pass(&self, import: &Import, state: &mut State, at: u64, wanted: &impl Fn(u64) -> bool, found: &mut BTreeMap<u64, Computed>) {
        let Some(s) = self.stack else { return };
        let top = state.registers[s.0 as usize];
        for n in 0..import.slots.min(16) {
            let v = match self.image.isa {
                Isa::X86 => state.load(top + 4 + 4 * n, Ty::I32),
                _ => match self.passing().get(n as usize) {
                    Some(&r) => state.registers[r],
                    None => break,
                },
            };
            if wanted(v) {
                found.insert(v, Computed { at, taken: true });
            }
            // It may write any data there, of a length that is not known, so
            // nothing that was there before is relied on.
            let local = (STACK - 0x10_0000..STACK + 0x1_0000).contains(&v);
            if import.pointers.contains(&n) && (local || self.image.segment(v).is_some_and(|s| !s.read_only)) {
                for at in 0..BUFFER / 4 {
                    state.store(v + 4 * at, Ty::I32, UNKNOWN);
                }
            }
        }
        state.stored.clear();
    }

    /// What a call that is about to enter its callee passes to it.
    fn arguments(&self, state: &mut State) -> Arguments {
        let registers = self.passing().iter().filter_map(|&r| state.registers.get(r).map(|&v| (r, v))).filter(|a| known(a.1)).collect();
        let mut stack = vec![];
        if let (Some(s), Isa::X86) = (self.stack, self.image.isa) {
            let top = state.registers[s.0 as usize];
            stack = (1..=ON_STACK).map(|n| (n, state.load(top + 4 * n, Ty::I32))).filter(|a| known(a.1)).collect();
        }
        Arguments { registers, stack }
    }

    fn walk(
        &self,
        function: &Function,
        arguments: &Arguments,
        wanted: &impl Fn(u64) -> bool,
        found: &mut BTreeMap<u64, Computed>,
        calls: &mut Vec<(CodeAddr, Arguments)>,
    ) {
        let (image, stack, width) = (self.image, self.stack, self.width());
        let insns: HashMap<CodeAddr, &Lifted> = function.blocks.values().flat_map(|b| &b.insns).map(|i| (i.at, i)).collect();
        let mut registers: Vec<u64> = (0..self.arch.registers().len() as u64).map(|n| UNKNOWN + n * 0x100).collect();
        if let Some(s) = stack {
            registers[s.0 as usize] = STACK;
        }
        for &(r, v) in &arguments.registers {
            registers[r] = v;
        }
        let mut start = State { image, registers, written: HashMap::new(), stored: vec![] };
        for &(n, v) in &arguments.stack {
            start.store(STACK + 4 * n, Ty::I32, v);
        }
        start.stored.clear();
        let mut work = vec![(function.at, start)];
        let mut visits: HashMap<CodeAddr, u8> = HashMap::new();
        let mut evaluator = Evaluator::default();
        let mut left = BUDGET;
        while let Some((mut at, mut state)) = work.pop() {
            while let Some(&i) = insns.get(&at) {
                let seen = visits.entry(at).or_default();
                if *seen >= VISITS || left == 0 {
                    break;
                }
                *seen += 1;
                left -= 1;
                // Both sides of a branch, whatever the made-up state says.
                let mut chosen = None;
                if i.cond.is_some() {
                    let mut other = state.clone();
                    let mut skipped = i.clone();
                    (skipped.cond, skipped.body, skipped.flow) = (None, vec![], Flow::Next);
                    evaluator.step(&skipped, &mut other);
                    work.push((i.next(), other));
                    let mut taken = i.clone();
                    taken.cond = None;
                    chosen = Some(taken);
                }
                let next = evaluator.step(chosen.as_ref().unwrap_or(i), &mut state);
                for v in state.stored.drain(..) {
                    if wanted(v) {
                        found.entry(v).or_insert(Computed { at: at.addr, taken: false });
                    }
                }
                let target = match next {
                    Next::Goto { addr, mode } => CodeAddr::new(addr, mode),
                    Next::Syscall { next, .. } => next,
                };
                if matches!(i.flow, Flow::Indirect { .. } | Flow::IndirectCall { .. }) && wanted(target.addr) {
                    found.insert(target.addr, Computed { at: at.addr, taken: true });
                }
                match &i.flow {
                    Flow::Call { ret, .. } | Flow::IndirectCall { ret, .. } => {
                        let passed = self.arguments(&mut state);
                        if passed != Arguments::default() {
                            calls.push((target, passed));
                        }
                        let import = self.imported(i);
                        if let Some(import) = import {
                            self.pass(import, &mut state, at.addr, wanted, found);
                        }
                        for &r in self.lost {
                            if let Some(slot) = state.registers.get_mut(r) {
                                *slot = UNKNOWN + r as u64 * 0x100;
                            }
                        }
                        // The callee takes the return address off again.
                        if let (Some(s), Isa::X86 | Isa::X86_64) = (stack, image.isa) {
                            let arguments = match (image.isa, import) {
                                (Isa::X86, Some(i)) if i.callee_pops => 4 * i.slots,
                                (Isa::X86, None) => self.popped(target),
                                _ => 0,
                            };
                            state.registers[s.0 as usize] = state.registers[s.0 as usize].wrapping_add(width + arguments);
                        }
                        at = *ret;
                        // A path for each value the call may return. The
                        // first register holds it on these CPUs.
                        for &v in import.map(|i| &i.returns).into_iter().flatten() {
                            let mut with = state.clone();
                            with.registers[0] = v;
                            work.push((*ret, with));
                        }
                    }
                    Flow::Indirect { known, .. } if !known.is_empty() => {
                        work.extend(known.iter().map(|&t| (t, state.clone())));
                        break;
                    }
                    _ => at = target,
                }
            }
        }
    }
}
