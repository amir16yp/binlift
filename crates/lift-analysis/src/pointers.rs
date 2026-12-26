//! EXPERIMENTAL: which 4-byte values of a 32-bit x86 program are pointers.
//!
//! The first stage of widening a program to 64 bits; it changes nothing. A
//! binary does not say what a value is, so types are inferred from evidence:
//! how values are used, followed through registers, stack slots, globals,
//! fields and calls, plus whatever the caller knows from the file ([`Facts`]).

use crate::transform::{Context, Transform};
use lift_core::*;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fmt::Write as _;
use std::ops::Range;

/// What a signature or symbol says a value is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TypeKind {
    Pointer,
    Number,
    /// Such as `LPARAM`, which holds either.
    Vague,
}

#[derive(Clone, Debug)]
pub struct Hint {
    pub kind: TypeKind,
    /// The type as written.
    pub name: String,
}

/// An imported function.
#[derive(Clone, Debug)]
pub struct Signature {
    pub name: String,
    /// One for each 4-byte stack slot.
    pub params: Vec<Hint>,
    pub ret: Hint,
    /// `stdcall`: it removes its arguments.
    pub callee_pops: bool,
}

#[derive(Clone, Debug)]
pub struct Vtable {
    pub class: Option<String>,
    pub functions: Vec<u64>,
}

/// What the file and its symbols say, beyond the code.
#[derive(Default)]
pub struct Facts {
    pub image: Range<u64>,
    /// Where the loader adjusts an absolute address.
    pub relocations: BTreeSet<u64>,
    /// The 4-byte word at each of those.
    pub relocated_values: HashMap<u64, u32>,
    /// By the address of the import's slot.
    pub imports: HashMap<u64, Signature>,
    pub vtables: Vec<Vtable>,
    /// Parameters of functions the symbols describe.
    pub functions: HashMap<u64, Vec<Hint>>,
    pub globals: HashMap<u64, Hint>,
    /// Which sources could be read, and why others could not.
    pub notes: Vec<String>,
}

const ADDRESS: u8 = 1;
const NUMBER: u8 = 2;

const EAX: u16 = 0;
const ECX: u16 = 1;
const EDX: u16 = 2;
const ESP: u16 = 4;

/// Union-find over values of one type, with the fields reached through them.
#[derive(Default)]
struct Types {
    parent: Vec<u32>,
    evidence: Vec<u8>,
    name: Vec<Option<String>>,
    fields: Vec<BTreeMap<i32, u32>>,
}

impl Types {
    fn new_value(&mut self) -> u32 {
        let n = self.parent.len() as u32;
        self.parent.push(n);
        self.evidence.push(0);
        self.name.push(None);
        self.fields.push(BTreeMap::new());
        n
    }

    fn find(&mut self, mut n: u32) -> u32 {
        while self.parent[n as usize] != n {
            self.parent[n as usize] = self.parent[self.parent[n as usize] as usize];
            n = self.parent[n as usize];
        }
        n
    }

    fn union(&mut self, a: u32, b: u32) {
        let mut work = vec![(a, b)];
        while let Some((a, b)) = work.pop() {
            let (a, b) = (self.find(a) as usize, self.find(b) as usize);
            if a == b {
                continue;
            }
            self.parent[b] = a as u32;
            self.evidence[a] |= self.evidence[b];
            if self.name[a].is_none() {
                self.name[a] = self.name[b].take();
            }
            for (offset, field) in std::mem::take(&mut self.fields[b]) {
                match self.fields[a].get(&offset) {
                    Some(&other) => work.push((other, field)),
                    None => {
                        self.fields[a].insert(offset, field);
                    }
                }
            }
        }
    }

    fn mark(&mut self, n: u32, evidence: u8) {
        let n = self.find(n) as usize;
        self.evidence[n] |= evidence;
    }

    /// The value at `offset` from the pointer `n`.
    fn field(&mut self, n: u32, offset: i32) -> u32 {
        let n = self.find(n) as usize;
        if let Some(&f) = self.fields[n].get(&offset) {
            return f;
        }
        let f = self.new_value();
        self.fields[n].insert(offset, f);
        f
    }

    fn describe(&mut self, n: u32, h: &Hint) {
        let evidence = match h.kind {
            TypeKind::Pointer => ADDRESS,
            TypeKind::Number => NUMBER,
            TypeKind::Vague => return,
        };
        let n = self.find(n) as usize;
        self.evidence[n] |= evidence;
        self.name[n].get_or_insert_with(|| h.name.clone());
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Value {
    Unknown,
    /// A value of some type, plus an offset.
    Of(u32, i32),
    /// An address in this function's frame, from the stack pointer on entry.
    Stack(i32),
    /// And whether the loader relocates it.
    Const(u64, bool),
    /// The function in an import slot.
    Import(u64),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
enum Key {
    Register(u16),
    Slot(i32),
}

type State = HashMap<Key, Value>;

struct Call {
    target: CodeAddr,
    /// The argument registers and stack at the call, from the callee's view.
    arguments: HashMap<Key, u32>,
    result: u32,
}

#[derive(Default)]
struct Summary {
    /// Values each function takes on entry.
    parameters: BTreeMap<Key, u32>,
    returns: Vec<u32>,
    /// Bytes a `RET n` removes beyond the return address.
    purge: Option<i32>,
}

struct Analysis<'a> {
    facts: &'a Facts,
    types: Types,
    globals: HashMap<u64, u32>,
    /// Values known to be multiplied, so not the base of an address.
    scaled: HashSet<u32>,
    /// Each 4-byte load and the value it gives.
    loads: Vec<(u64, u32)>,
    calls: Vec<Call>,
    summaries: BTreeMap<CodeAddr, Summary>,
    /// Import slots of one-jump functions.
    thunks: HashMap<CodeAddr, u64>,
    /// From the first pass.
    purges: HashMap<CodeAddr, i32>,
    imports_called: BTreeSet<String>,
}

/// One block being followed.
struct Block {
    at: CodeAddr,
    state: State,
    temporaries: HashMap<u32, Value>,
    /// Constants of the current instruction that are relocated.
    relocated: Vec<u64>,
}

/// Values a block takes from its predecessors.
type Entries = HashMap<(CodeAddr, Key), u32>;

impl Analysis<'_> {
    fn global(&mut self, address: u64) -> u32 {
        if let Some(&n) = self.globals.get(&address) {
            return n;
        }
        let n = self.types.new_value();
        if self.facts.relocations.contains(&address) {
            self.types.mark(n, ADDRESS);
        }
        if let Some(h) = self.facts.globals.get(&address).cloned() {
            self.types.describe(n, &h);
        }
        self.globals.insert(address, n);
        n
    }

    fn read(&mut self, b: &mut Block, entries: &mut Entries, key: Key) -> Value {
        if let Some(&v) = b.state.get(&key) {
            return v;
        }
        // A lost stack pointer is not an object with fields.
        if key == Key::Register(ESP) {
            return Value::Unknown;
        }
        let n = *entries.entry((b.at, key)).or_insert_with(|| self.types.new_value());
        b.state.insert(key, Value::Of(n, 0));
        Value::Of(n, 0)
    }

    fn value(&self, b: &Block, v: Val) -> Value {
        match v {
            Val::Tmp(t, _) => b.temporaries.get(&t).copied().unwrap_or(Value::Unknown),
            Val::Const(c, _) => Value::Const(c, b.relocated.contains(&c)),
        }
    }

    /// The type a value has, making one for constants and frame addresses.
    fn typed(&mut self, v: Value) -> Option<u32> {
        let evidence = match v {
            Value::Unknown => return None,
            Value::Of(n, _) => return Some(n),
            Value::Stack(_) | Value::Import(_) | Value::Const(_, true) => ADDRESS,
            // Null and the invalid handle are pointers as much as numbers.
            Value::Const(c, false) if c == 0 || c as u32 == u32::MAX => return None,
            Value::Const(..) if self.facts.relocations.is_empty() => return None,
            Value::Const(..) => NUMBER,
        };
        let n = self.types.new_value();
        self.types.mark(n, evidence);
        Some(n)
    }

    fn number(&mut self, v: Value) {
        if let Value::Of(n, _) = v {
            self.types.mark(n, NUMBER);
        }
    }

    /// Whether this constant can only be where something is, not a distance.
    fn is_static(&self, c: u64, relocated: bool) -> bool {
        relocated || self.facts.relocations.is_empty() && self.facts.image.contains(&c)
    }

    /// The type of what is at address `a`; marks what `a` is made of.
    fn cell(&mut self, a: Value) -> Option<u32> {
        match a {
            Value::Const(c, _) => self.facts.image.contains(&c).then(|| self.global(c)),
            Value::Of(n, offset) => {
                self.types.mark(n, ADDRESS);
                Some(self.types.field(n, offset))
            }
            _ => None,
        }
    }

    fn add(&mut self, x: Value, y: Value) -> Value {
        use Value::*;
        match (x, y) {
            (Stack(s), Const(c, _)) | (Const(c, _), Stack(s)) => Stack(s.wrapping_add(c as i32)),
            // A global array: the other value is an index, not a pointer.
            (Of(n, _), Const(c, r)) | (Const(c, r), Of(n, _)) if self.is_static(c, r) => {
                self.types.mark(n, NUMBER);
                Const(c, r)
            }
            (Of(n, o), Const(c, _)) | (Const(c, _), Of(n, o)) => Of(n, o.wrapping_add(c as i32)),
            (Const(a, r), Const(c, s)) => Const(a.wrapping_add(c) & 0xffff_ffff, r || s),
            (Of(a, o), Of(c, _)) if self.scaled.contains(&c) => Of(a, o),
            (Of(a, _), Of(c, o)) if self.scaled.contains(&a) => Of(c, o),
            (Const(c, r), _) | (_, Const(c, r)) if self.is_static(c, r) => Const(c, r),
            _ => Unknown,
        }
    }

    fn expression(&mut self, b: &mut Block, entries: &mut Entries, ty: Ty, e: &Expr) -> Value {
        match e {
            Expr::Reg(r) if r.0 < 8 => self.read(b, entries, Key::Register(r.0)),
            Expr::Copy(a) => self.value(b, *a),
            // Addresses are widened before use; bytes of a pointer are not it.
            Expr::Cast(_, a) if ty == Ty::I32 || ty == Ty::I64 => {
                if matches!(a.ty(), Ty::I32 | Ty::I64) {
                    self.value(b, *a)
                } else {
                    Value::Unknown
                }
            }
            Expr::Load(a) => {
                let a = self.value(b, *a);
                if let Value::Const(c, _) = a {
                    if self.facts.imports.contains_key(&c) {
                        return Value::Import(c);
                    }
                }
                if let Value::Stack(s) = a {
                    return if ty == Ty::I32 { self.read(b, entries, Key::Slot(s)) } else { Value::Unknown };
                }
                let cell = self.cell(a);
                if ty != Ty::I32 {
                    return Value::Unknown;
                }
                let n = cell.unwrap_or_else(|| self.types.new_value());
                self.loads.push((b.relocated_at(), n));
                Value::Of(n, 0)
            }
            Expr::Bin(op, x, y) => {
                let (x, y) = (self.value(b, *x), self.value(b, *y));
                match op {
                    BinOp::Add => self.add(x, y),
                    BinOp::Sub => match (x, y) {
                        (Value::Stack(s), Value::Const(c, _)) => Value::Stack(s.wrapping_sub(c as i32)),
                        (Value::Of(n, o), Value::Const(c, _)) => Value::Of(n, o.wrapping_sub(c as i32)),
                        _ => Value::Unknown,
                    },
                    BinOp::And if matches!(y, Value::Const(0xffff_ffff, _)) => x,
                    // XOR and right shifts also build the CPU flags of every
                    // addition and comparison, so they say nothing.
                    BinOp::Mul | BinOp::Shl => {
                        self.number(x);
                        self.number(y);
                        let n = self.types.new_value();
                        self.types.mark(n, NUMBER);
                        self.scaled.insert(n);
                        Value::Of(n, 0)
                    }
                    BinOp::UDiv | BinOp::SDiv | BinOp::URem | BinOp::SRem => {
                        self.number(x);
                        self.number(y);
                        Value::Unknown
                    }
                    // Alignment and tag bits are fine on pointers.
                    _ => Value::Unknown,
                }
            }
            _ => Value::Unknown,
        }
    }

    fn statement(&mut self, b: &mut Block, entries: &mut Entries, s: &Stmt, conditional: bool) {
        match s {
            Stmt::Let(t, ty, e) => {
                let v = self.expression(b, entries, *ty, e);
                b.temporaries.insert(*t, v);
            }
            Stmt::SetReg(r, v) if r.0 < 8 => {
                let v = self.value(b, *v);
                let key = Key::Register(r.0);
                // Either value can be there afterwards, so they share a type.
                if conditional {
                    if let (Some(Value::Of(a, _)), Value::Of(c, _)) = (b.state.get(&key).copied(), v) {
                        self.types.union(a, c);
                    }
                }
                b.state.insert(key, v);
            }
            Stmt::Store { addr, val } => {
                let (a, v) = (self.value(b, *addr), self.value(b, *val));
                let wide = val.ty() == Ty::I32;
                if let Value::Stack(s) = a {
                    b.state.insert(Key::Slot(s), if wide { v } else { Value::Unknown });
                } else if let Some(cell) = self.cell(a).filter(|_| wide) {
                    match v {
                        Value::Of(n, 0) => self.types.union(cell, n),
                        Value::Of(n, _) => {
                            // Inside the same object, so a pointer if it is.
                            let evidence = self.types.find(n) as usize;
                            let evidence = self.types.evidence[evidence];
                            self.types.mark(cell, evidence);
                        }
                        v => {
                            if let Some(n) = self.typed(v) {
                                let n = self.types.find(n) as usize;
                                let evidence = self.types.evidence[n];
                                self.types.mark(cell, evidence);
                            }
                        }
                    }
                }
            }
            Stmt::Intrinsic(..) => {
                for n in 0..8 {
                    b.state.insert(Key::Register(n), Value::Unknown);
                }
            }
            _ => {}
        }
    }

    /// Apply a call to the state after its instruction has run.
    fn call(
        &mut self,
        b: &mut Block,
        entries: &mut Entries,
        target: Option<CodeAddr>,
        import: Option<u64>,
        cleans: bool,
    ) {
        let top = match self.read(b, entries, Key::Register(ESP)) {
            Value::Stack(s) => Some(s),
            _ => None,
        };
        let result = self.types.new_value();
        let facts = self.facts;
        let signature = import.and_then(|slot| facts.imports.get(&slot));
        let mut purge = None;
        if let Some(s) = signature {
            self.imports_called.insert(s.name.clone());
            for (i, hint) in s.params.iter().enumerate() {
                let Some(top) = top else { break };
                let v = b.state.get(&Key::Slot(top + 4 + 4 * i as i32)).copied().unwrap_or(Value::Unknown);
                if let Value::Of(n, _) = v {
                    self.types.describe(n, hint);
                }
                // A function taking the address of a local may change it.
                if let Value::Stack(local) = v {
                    for k in 0..16 {
                        if b.state.contains_key(&Key::Slot(local + 4 * k)) {
                            b.state.insert(Key::Slot(local + 4 * k), Value::Unknown);
                        }
                    }
                }
            }
            self.types.describe(result, &s.ret);
            purge = Some(if s.callee_pops { 4 * s.params.len() as i32 } else { 0 });
        } else if let Some(target) = target {
            let mut arguments = HashMap::new();
            for r in [ECX, EDX] {
                let v = self.read(b, entries, Key::Register(r));
                if let Some(n) = self.typed(v) {
                    arguments.insert(Key::Register(r), n);
                }
            }
            if let Some(top) = top {
                for i in 0..12 {
                    let at = 4 + 4 * i;
                    if let Some(&v) = b.state.get(&Key::Slot(top + at)) {
                        if let Some(n) = self.typed(v) {
                            arguments.insert(Key::Slot(at), n);
                        }
                    }
                }
            }
            self.calls.push(Call { target, arguments, result });
            purge = self.purges.get(&target).copied();
        }
        // Without knowing who removes the arguments, the stack pointer is only
        // known if the caller visibly does.
        if purge.is_none() && cleans {
            purge = Some(0);
        }
        let esp = match (top, purge) {
            (Some(s), Some(p)) => Value::Stack(s + 4 + p),
            _ => Value::Unknown,
        };
        b.state.insert(Key::Register(ESP), esp);
        b.state.insert(Key::Register(EAX), Value::Of(result, 0));
        b.state.insert(Key::Register(ECX), Value::Unknown);
        b.state.insert(Key::Register(EDX), Value::Unknown);
    }

    fn function(&mut self, program: &Program, f: &Function) {
        let mut entries = Entries::new();
        let mut exits: HashMap<CodeAddr, State> = HashMap::new();
        let mut predecessors: HashMap<CodeAddr, Vec<CodeAddr>> = HashMap::new();
        for b in f.blocks.values() {
            for s in b.successors() {
                if f.blocks.contains_key(&s) {
                    predecessors.entry(s).or_default().push(b.at);
                }
            }
        }
        let mut summary = Summary::default();
        let mut queue = VecDeque::from([(f.at, State::from([(Key::Register(ESP), Value::Stack(0))]))]);
        let mut seen = HashSet::from([f.at]);
        while let Some((at, state)) = queue.pop_front() {
            let Some(block) = f.blocks.get(&at) else { continue };
            let mut b = Block { at, state, temporaries: HashMap::new(), relocated: vec![] };
            for (index, i) in block.insns.iter().enumerate() {
                b.temporaries.clear();
                b.relocated = self.relocated_in(i);
                for s in &i.pre {
                    self.statement(&mut b, &mut entries, s, false);
                }
                for s in &i.body {
                    self.statement(&mut b, &mut entries, s, i.cond.is_some());
                }
                if index + 1 != block.insns.len() {
                    continue;
                }
                // Whether what follows removes arguments itself.
                let cleans = f.blocks.get(&i.next()).is_some_and(|n| adds_to_esp(&n.insns[0]));
                match &i.flow {
                    Flow::Call { target, .. } => {
                        let import = self.thunks.get(target).copied();
                        self.call(&mut b, &mut entries, Some(*target), import, cleans);
                    }
                    Flow::IndirectCall { target, .. } => {
                        let import = match self.value(&b, *target) {
                            Value::Import(slot) => Some(slot),
                            v => {
                                if let Value::Of(n, _) = v {
                                    self.types.mark(n, ADDRESS);
                                }
                                None
                            }
                        };
                        self.call(&mut b, &mut entries, None, import, cleans);
                    }
                    Flow::Indirect { .. } => {
                        // A return leaves the stack above where it began.
                        if let Some(&Value::Stack(s)) = b.state.get(&Key::Register(ESP)) {
                            if s >= 4 {
                                summary.purge = Some(s - 4);
                                let v = self.read(&mut b, &mut entries, Key::Register(EAX));
                                summary.returns.extend(self.typed(v));
                            }
                        }
                    }
                    // A jump into another function passes this one's arguments on.
                    Flow::Jump(t) if !f.blocks.contains_key(t) && program.functions.contains_key(t) => {
                        if let Some(&p) = self.purges.get(t) {
                            summary.purge = Some(p);
                        }
                    }
                    _ => {}
                }
            }
            for s in block.successors() {
                if f.blocks.contains_key(&s) && seen.insert(s) {
                    // Only what is the same however a block is reached: the frame
                    // and import pointers. The rest is joined afterwards.
                    let carried = b.state.iter().filter(|(_, v)| matches!(v, Value::Stack(_) | Value::Import(_)));
                    queue.push_back((s, carried.map(|(&k, &v)| (k, v)).collect()));
                }
            }
            exits.insert(at, b.state);
        }

        // Give each value a block took from its predecessors their types.
        let mut wanted: Vec<(CodeAddr, Key)> = entries.keys().copied().collect();
        wanted.sort();
        while let Some((at, key)) = wanted.pop() {
            let n = entries[&(at, key)];
            for &p in predecessors.get(&at).into_iter().flatten() {
                match exits.get(&p).and_then(|s| s.get(&key)).copied() {
                    Some(Value::Of(m, _)) => self.types.union(n, m),
                    Some(v) => {
                        if let Some(m) = self.typed(v) {
                            let m = self.types.find(m) as usize;
                            let evidence = self.types.evidence[m];
                            self.types.mark(n, evidence);
                        }
                    }
                    None => {
                        let m = match entries.get(&(p, key)) {
                            Some(&m) => m,
                            None => {
                                let m = self.types.new_value();
                                entries.insert((p, key), m);
                                wanted.push((p, key));
                                m
                            }
                        };
                        self.types.union(n, m);
                    }
                }
            }
        }
        for (&(at, key), &n) in &entries {
            if at == f.at {
                summary.parameters.insert(key, n);
            }
        }
        self.summaries.insert(f.at, summary);
    }

    fn relocated_in(&self, i: &Lifted) -> Vec<u64> {
        let range = i.at.addr..i.next().addr;
        let mut out: Vec<u64> = self
            .facts
            .relocations
            .range(range)
            .filter_map(|a| self.facts.relocated_values.get(a))
            .map(|&v| v as u64)
            .collect();
        // Lets a load say where it is.
        out.push(AT | i.at.addr);
        out
    }

    /// What the symbols and class tables say about parameters.
    fn declared(&mut self) {
        let facts = self.facts;
        for (at, summary) in &self.summaries {
            let Some(params) = facts.functions.get(&at.addr) else { continue };
            let on_stack = summary.parameters.keys().any(|k| matches!(k, Key::Slot(s) if *s >= 4));
            for (i, hint) in params.iter().enumerate() {
                // Functions private to a program often take registers.
                let key = match (on_stack, i) {
                    (true, _) => Key::Slot(4 + 4 * i as i32),
                    (false, 0) => Key::Register(ECX),
                    (false, 1) => Key::Register(EDX),
                    _ => continue,
                };
                if let Some(&n) = summary.parameters.get(&key) {
                    self.types.describe(n, hint);
                }
            }
        }
        for table in &facts.vtables {
            let name = table.class.as_ref().map_or_else(|| "object*".into(), |c| format!("{c}*"));
            let this = Hint { kind: TypeKind::Pointer, name };
            for f in &table.functions {
                // A method that reads ECX takes its object there.
                let summaries = self.summaries.range(CodeAddr::new(*f, 0)..=CodeAddr::new(*f, u8::MAX));
                let found: Vec<u32> =
                    summaries.filter_map(|s| s.1.parameters.get(&Key::Register(ECX)).copied()).collect();
                for n in found {
                    self.types.describe(n, &this);
                }
            }
        }
    }

    /// Spread evidence between callers and the functions they call. Calls do
    /// not merge types: one function may serve several.
    fn interprocedural(&mut self) {
        // What a parameter needs flows out to arguments; what every caller
        // passes flows in.
        let mut inward: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let mut outward = Vec::new();
        for c in &self.calls {
            let Some(s) = self.summaries.get(&c.target) else { continue };
            for (key, &parameter) in &s.parameters {
                if let Some(&argument) = c.arguments.get(key) {
                    outward.push((parameter, argument));
                    inward.entry(parameter).or_default().push(argument);
                }
            }
            outward.extend(s.returns.iter().map(|&r| (r, c.result)));
        }
        loop {
            let mut changed = false;
            for &(from, to) in &outward {
                let (from, to) = (self.types.find(from) as usize, self.types.find(to) as usize);
                let new = self.types.evidence[from] & !self.types.evidence[to];
                if new != 0 {
                    self.types.evidence[to] |= new;
                    if self.types.name[to].is_none() {
                        self.types.name[to] = self.types.name[from].clone();
                    }
                    changed = true;
                }
            }
            for (&parameter, arguments) in &inward {
                let p = self.types.find(parameter) as usize;
                if self.types.evidence[p] != 0 {
                    continue;
                }
                let first = self.types.find(arguments[0]) as usize;
                let kind = self.types.evidence[first];
                let agree = arguments.iter().all(|&a| {
                    let a = self.types.find(a) as usize;
                    self.types.evidence[a] == kind
                });
                if agree && (kind == ADDRESS || kind == NUMBER) {
                    self.types.evidence[p] = kind;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
    }
}

/// Marks the entry of `Block::relocated` holding the instruction's address.
const AT: u64 = 1 << 63;

impl Block {
    fn relocated_at(&self) -> u64 {
        self.relocated.last().map_or(0, |a| a & !AT)
    }
}

/// `ADD ESP, n`.
fn adds_to_esp(i: &Lifted) -> bool {
    let reads: Vec<u32> = i
        .body
        .iter()
        .filter_map(|s| match s {
            Stmt::Let(t, _, Expr::Reg(r)) if r.0 == ESP => Some(*t),
            _ => None,
        })
        .collect();
    let narrowed: Vec<u32> = i
        .body
        .iter()
        .filter_map(|s| match s {
            Stmt::Let(t, _, Expr::Cast(_, Val::Tmp(r, _))) if reads.contains(r) => Some(*t),
            _ => None,
        })
        .collect();
    i.body.iter().any(|s| {
        matches!(s, Stmt::Let(_, _, Expr::Bin(BinOp::Add, Val::Tmp(t, _), Val::Const(..)))
            if narrowed.contains(t) || reads.contains(t))
    })
}

/// The import slot of a function that only jumps through it.
fn thunk(f: &Function, facts: &Facts) -> Option<u64> {
    let block = f.blocks.get(&f.at)?;
    let [i] = block.insns.as_slice() else { return None };
    if !matches!(i.flow, Flow::Indirect { .. }) {
        return None;
    }
    i.body.iter().find_map(|s| match s {
        Stmt::Let(_, _, Expr::Load(Val::Const(a, _))) if facts.imports.contains_key(a) => Some(*a),
        _ => None,
    })
}

fn analyse<'a>(program: &Program, facts: &'a Facts) -> Analysis<'a> {
    let thunks: HashMap<CodeAddr, u64> =
        program.functions.values().filter_map(|f| Some((f.at, thunk(f, facts)?))).collect();
    let mut purges = HashMap::new();
    // Once to learn which functions remove their arguments, then again using it.
    for pass in 0..2 {
        let mut a = Analysis {
            facts,
            types: Types::default(),
            globals: HashMap::new(),
            scaled: HashSet::new(),
            loads: vec![],
            calls: vec![],
            summaries: BTreeMap::new(),
            thunks: thunks.clone(),
            purges: std::mem::take(&mut purges),
            imports_called: BTreeSet::new(),
        };
        for f in program.functions.values() {
            a.function(program, f);
        }
        if pass == 1 {
            a.declared();
            a.interprocedural();
            return a;
        }
        purges = a.summaries.iter().filter_map(|(&at, s)| Some((at, s.purge?))).collect();
    }
    unreachable!()
}

fn kind(evidence: u8) -> &'static str {
    match evidence {
        ADDRESS => "pointer",
        NUMBER => "number",
        0 => "unproven",
        _ => "both",
    }
}

/// What each 4-byte load gives, and its type if one is known.
fn classify(a: &mut Analysis) -> BTreeMap<u64, (u8, Option<String>)> {
    let mut sites: BTreeMap<u64, (u8, Option<String>)> = BTreeMap::new();
    for &(site, n) in &a.loads {
        let n = a.types.find(n) as usize;
        let entry = sites.entry(site).or_default();
        entry.0 |= a.types.evidence[n];
        if entry.1.is_none() {
            entry.1 = a.types.name[n].clone();
        }
    }
    sites
}

pub struct FindPointers;

impl Transform for FindPointers {
    fn name(&self) -> &'static str {
        "find-pointers"
    }
    fn describe(&self) -> &'static str {
        "experimental: report which 32-bit loads are pointers (changes nothing)"
    }
    fn experimental(&self) -> bool {
        true
    }
    fn run(&self, p: &mut Program, cx: &Context) -> usize {
        let mut a = analyse(p, cx.facts);
        classify(&mut a).values().filter(|s| s.0 == ADDRESS).count()
    }
    fn report(&self, p: &Program, cx: &Context) -> Option<String> {
        let mut a = analyse(p, cx.facts);
        let sites = classify(&mut a);
        let count = |k: &str| sites.values().filter(|s| kind(s.0) == k).count();
        let mut out = format!(
            "EXPERIMENTAL. What each 4-byte load of this 32-bit program gives, inferred from\n\
             the evidence. Nothing was widened: this is not a 64-bit build.\n\n\
             {:>7} loads\n{:>7} pointer\n{:>7} number\n{:>7} both (conflicting evidence)\n{:>7} unproven\n\n",
            sites.len(),
            count("pointer"),
            count("number"),
            count("both"),
            count("unproven"),
        );
        let facts = cx.facts;
        let classes = facts.vtables.iter().filter(|t| t.class.is_some()).count();
        let _ = writeln!(out, "relocated addresses in the file: {}", facts.relocations.len());
        let _ = writeln!(out, "imports with signatures: {}, {} called", facts.imports.len(), a.imports_called.len());
        let _ = writeln!(out, "vtables: {}, {classes} with a class name", facts.vtables.len());
        let _ = writeln!(out, "from symbols: {} functions, {} globals", facts.functions.len(), facts.globals.len());
        for note in &facts.notes {
            let _ = writeln!(out, "note: {note}");
        }
        out.push('\n');
        for (site, (evidence, name)) in &sites {
            let name = name.as_deref().unwrap_or_default();
            let _ = writeln!(out, "{site:#010x} {:<8} {name}", kind(*evidence));
        }
        out.push_str("\nglobals\n");
        let globals: BTreeMap<u64, u32> = a.globals.iter().map(|(&k, &v)| (k, v)).collect();
        for (address, n) in globals {
            let n = a.types.find(n) as usize;
            let name = a.types.name[n].as_deref().unwrap_or_default();
            let _ = writeln!(out, "{address:#010x} {:<8} {name}", kind(a.types.evidence[n]));
        }
        Some(out)
    }
}
