//! Emits textual LLVM IR.
//!
//! # Execution model
//!
//! Every guest function becomes `void f(ptr %cpu)`. Guest registers live in
//! allocas (which LLVM turns into SSA values) and are written back to the CPU
//! state whenever control leaves the function. A function can be entered at
//! its start, after each call it makes, and at loop headers; it looks at the
//! guest PC to decide where to begin.
//!
//! A guest call is a host call. On return, the caller checks that the guest PC
//! is the expected return address. If not (an interrupt, a context switch, a
//! `longjmp`), it returns too, and the runtime's dispatcher continues from the
//! guest PC. No control flow the guest can do is therefore ever wrong, only
//! slower.
//!
//! If the image has [banks](lift_core::banking), computed targets are CPU
//! addresses, and `blrt_resolve` adds the bank that is mapped there. The guest
//! PC always includes the bank, so returning to a caller whose bank has been
//! switched out is noticed like any other unexpected return.
//!
//! The runtime must provide the `blrt_*` functions declared in the prelude and
//! one function per architecture intrinsic the program uses.
//!
//! Code that a program loads while running can be added as
//! [overlays](Emitter::overlay), each a program of its own. Its functions are
//! listed with the overlay's number above bit 31 of their key. Calls within an
//! overlay are direct, those out of it go through the dispatcher.

mod sync;

use lift_core::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write;
use sync::{Set, Sync};

/// Version of the interface to the runtime.
pub const ABI_VERSION: u32 = 1;
/// Host call depth at which calls fall back to the dispatcher.
const MAX_DEPTH: u32 = 1000;

fn label(a: CodeAddr) -> String {
    format!("b_{a}")
}

fn symbol(f: &Function) -> String {
    let clean: String = f.name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    // The address keeps names unique and out of the C namespace.
    format!("{clean}.{}", f.at)
}

pub struct Emitter<'a> {
    arch: &'a dyn Architecture,
    platform: &'a dyn Platform,
    image: &'a Image,
    program: &'a Program,
    symbols: BTreeMap<CodeAddr, String>,
    /// Added to the keys in the function table.
    tag: u64,
    overlays: Vec<Emitter<'a>>,
}

/// One emitted function and what it needs declared.
struct Unit<'a> {
    at: CodeAddr,
    text: String,
    calls: BTreeSet<CodeAddr>,
    /// Intrinsic name to its declaration.
    externs: BTreeMap<&'static str, String>,
    entries: BTreeSet<CodeAddr>,
    name: &'a str,
}

/// Modules are closed once they reach this size, so that large programs can
/// be compiled in parallel.
const MODULE_BYTES: usize = 6 << 20;

/// Emission state of one function.
struct Body<'a> {
    f: &'a Function,
    out: String,
    sync: Sync,
    /// Registers that may differ from the CPU state at this point.
    dirty: Set,
    calls: BTreeSet<CodeAddr>,
    externs: BTreeMap<&'static str, String>,
    fresh: u32,
    /// Prefix and operand aliases of the current instruction's temporaries.
    prefix: String,
    alias: HashMap<u32, Val>,
}

macro_rules! line {
    ($b:expr, $($arg:tt)*) => {{ let _ = writeln!($b.out, $($arg)*); }};
}

impl Body<'_> {
    fn name(&mut self) -> String {
        self.fresh += 1;
        format!("%x{}", self.fresh)
    }

    fn val(&self, v: Val) -> String {
        match v {
            Val::Const(c, Ty::I1) => (c & 1 != 0).to_string(),
            Val::Const(c, ty) => ty.sign_extend(c).to_string(),
            Val::Tmp(t, _) => match self.alias.get(&t) {
                Some(a) => self.val(*a),
                None => format!("%{}{t}", self.prefix),
            },
        }
    }

    fn typed(&self, v: Val) -> String {
        format!("{} {}", v.ty(), self.val(v))
    }
}

impl<'a> Emitter<'a> {
    pub fn new(arch: &'a dyn Architecture, platform: &'a dyn Platform, image: &'a Image, program: &'a Program) -> Self {
        let symbols = program.functions.iter().map(|(a, f)| (*a, symbol(f))).collect();
        Emitter { arch, platform, image, program, symbols, tag: 0, overlays: vec![] }
    }

    /// Also emit `program`, lifted from `image`, as code that is at its
    /// addresses only at times.
    pub fn overlay(&mut self, image: &'a Image, program: &'a Program) {
        let number = self.overlays.len() + 1;
        let mut e = Emitter::new(self.arch, self.platform, image, program);
        e.tag = (number as u64) << 32;
        e.symbols.values_mut().for_each(|s| *s += &format!(".o{number}"));
        self.overlays.push(e);
    }
    /// Address and mode packed into one integer.
    fn key(&self, a: CodeAddr) -> u64 {
        a.addr | (a.mode as u64) << self.arch.layout().mode_shift
    }

    fn desc(&self, r: RegId) -> &RegDesc {
        &self.arch.registers()[r.0 as usize]
    }

    /// Emit the code as one or more modules, to be compiled separately and
    /// linked together.
    pub fn code(&self) -> Vec<String> {
        let parts: Vec<(&Emitter, Vec<Unit>)> =
            std::iter::once(self).chain(&self.overlays).map(|e| (e, e.units())).collect();

        let mut table = BTreeMap::new();
        for (e, units) in &parts {
            for u in units {
                for a in &u.entries {
                    // A function's own entry takes precedence over the same
                    // address reached inside another one.
                    if *a == u.at || !e.symbols.contains_key(a) {
                        table.entry(e.tag | e.key(*a)).or_insert(u.name);
                    }
                }
            }
        }

        let mut modules = vec![self.main_module(&table)];
        for (e, units) in &parts {
            let mut rest = units.as_slice();
            while !rest.is_empty() {
                let mut size = 0;
                let fits = |u: &&Unit| {
                    let room = size < MODULE_BYTES;
                    size += u.text.len();
                    room
                };
                let n = rest.iter().take_while(fits).count();
                let (now, later) = rest.split_at(n);
                modules.push(e.module(now));
                rest = later;
            }
        }
        modules
    }

    fn units(&self) -> Vec<Unit<'_>> {
        let functions: Vec<&Function> = self.program.functions.values().collect();
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        std::thread::scope(|s| {
            let chunks = functions.chunks(functions.len().div_ceil(threads).max(1));
            let jobs: Vec<_> =
                chunks.map(|c| s.spawn(|| c.iter().map(|f| self.function(f)).collect::<Vec<_>>())).collect();
            jobs.into_iter().flat_map(|j| j.join().expect("emitter thread panicked")).collect()
        })
    }
    fn module(&self, units: &[Unit]) -> String {
        let mut out = self.prelude();
        let externs: BTreeMap<_, _> = units.iter().flat_map(|u| &u.externs).collect();
        for declaration in externs.values() {
            let _ = writeln!(out, "{declaration}");
        }
        let here: BTreeSet<CodeAddr> = units.iter().map(|u| u.at).collect();
        let calls: BTreeSet<CodeAddr> = units.iter().flat_map(|u| u.calls.iter().copied()).collect();
        for a in calls.difference(&here) {
            let _ = writeln!(out, "declare void @{}(ptr)", self.symbols[a]);
        }
        out.push('\n');
        out.reserve(units.iter().map(|u| u.text.len()).sum());
        for u in units {
            out += &u.text;
        }
        out
    }

    /// The function table, the program descriptor and `main`.
    fn main_module(&self, table: &BTreeMap<u64, &str>) -> String {
        let mut out = self.banner();
        out += "@bl_data = external constant { i64, ptr }\n";
        out += "declare i32 @blrt_main(ptr, i32, ptr)\n\n";
        for f in table.values().collect::<BTreeSet<_>>() {
            let _ = writeln!(out, "declare void @{f}(ptr)");
        }
        let _ = writeln!(out, "\n@bl_functions = internal constant [{} x {{ i64, ptr }}] [", table.len());
        let rows: Vec<String> =
            table.iter().map(|(k, f)| format!("  {{ i64, ptr }} {{ i64 {k}, ptr @{f} }}")).collect();
        let _ = writeln!(out, "{}\n]\n", rows.join(",\n"));
        let _ = writeln!(
            out,
            "@bl_program = constant {{ i32, i32, i64, ptr, i64, ptr }} {{ i32 {ABI_VERSION}, i32 0, i64 {}, ptr @bl_functions, i64 {}, ptr @bl_data }}\n",
            self.key(self.program.entry),
            table.len()
        );
        out += "define i32 @main(i32 %argc, ptr %argv) {\n  %r = call i32 @blrt_main(ptr @bl_program, i32 %argc, ptr %argv)\n  ret i32 %r\n}\n";
        out
    }

    fn banner(&self) -> String {
        format!(
            "; {} \"{}\", {}\n; Generated by binlift. See the lift-llvm crate for the execution model.\n\n",
            self.image.format, self.image.title, self.image.isa
        )
    }
    fn prelude(&self) -> String {
        let l = self.arch.layout();
        let pc = self.desc(l.pc);
        let (ty, pc) = (pc.ty, pc.offset);
        let mut o = self.banner();
        if self.image.banking.is_some() {
            o += "; Add the current bank to a CPU address.\n";
            o += "declare i64 @blrt_resolve(ptr, i64)\n";
        }
        o += "; Give the platform control because the cycle budget ran out.\n";
        o += "declare void @blrt_tick(ptr)\n";
        o += "; Run from the guest PC until it reaches the given return address.\n";
        o += "declare void @blrt_call_indirect(ptr, i64)\n";
        for bits in [8, 16, 32, 64] {
            let _ = writeln!(o, "declare zeroext i{bits} @blrt_load{bits}(ptr, i64)");
            let _ = writeln!(o, "declare void @blrt_store{bits}(ptr, i64, i{bits} zeroext)");
        }

        // PC and mode accessors.
        let _ = writeln!(o, "\ndefine internal void @bl_set_pc(ptr %cpu, {ty} %pc, i8 %mode) alwaysinline {{");
        let _ = writeln!(o, "  %p = getelementptr i8, ptr %cpu, i64 {pc}\n  store {ty} %pc, ptr %p");
        if let Some(m) = l.mode {
            let _ =
                writeln!(o, "  %m = getelementptr i8, ptr %cpu, i64 {}\n  store i8 %mode, ptr %m", self.desc(m).offset);
        }
        o += "  ret void\n}\n\ndefine internal i64 @bl_key(ptr %cpu) alwaysinline {\n";
        let _ = writeln!(o, "  %p = getelementptr i8, ptr %cpu, i64 {pc}\n  %pc = load {ty}, ptr %p");
        let widen = if ty == Ty::I64 { "or i64 %pc, 0".to_string() } else { format!("zext {ty} %pc to i64") };
        let _ = writeln!(o, "  %a = {widen}");
        if let Some(m) = l.mode {
            let _ = writeln!(o, "  %mp = getelementptr i8, ptr %cpu, i64 {}", self.desc(m).offset);
            let _ = writeln!(
                o,
                "  %m = load i8, ptr %mp\n  %mw = zext i8 %m to i64\n  %ms = shl i64 %mw, {}",
                l.mode_shift
            );
            o += "  %k = or i64 %a, %ms\n  ret i64 %k\n}\n";
        } else {
            o += "  ret i64 %a\n}\n";
        }

        let _ = write!(
            o,
            "
; Spend cycles; true once the budget is exhausted.
define internal i1 @bl_spend(ptr %cpu, i32 %cycles) alwaysinline {{
  %p = getelementptr i8, ptr %cpu, i64 {budget}
  %b = load i32, ptr %p
  %n = sub i32 %b, %cycles
  store i32 %n, ptr %p
  %e = icmp slt i32 %n, 0
  ret i1 %e
}}

; Call a lifted function. True if it returned to %ret as expected.
define internal i1 @bl_call(ptr %cpu, ptr %f, i64 %ret) alwaysinline {{
  %p = getelementptr i8, ptr %cpu, i64 {depth}
  %d = load i32, ptr %p
  %deep = icmp uge i32 %d, {MAX_DEPTH}
  br i1 %deep, label %refuse, label %go
go:
  %n = add i32 %d, 1
  store i32 %n, ptr %p
  call void %f(ptr %cpu)
  store i32 %d, ptr %p
  %k = call i64 @bl_key(ptr %cpu)
  %ok = icmp eq i64 %k, %ret
  ret i1 %ok
refuse:
  ret i1 false
}}

",
            budget = l.budget_offset,
            depth = l.depth_offset
        );
        o
    }

    /// Blocks where the platform may take over: the function's start and loop
    /// headers, which together bound the time between checks.
    fn tick_points(&self, f: &Function) -> BTreeSet<CodeAddr> {
        if self.arch.layout().tick_every_block {
            return f.blocks.keys().copied().collect();
        }
        let mut out = BTreeSet::from([f.at]);
        for b in f.blocks.values() {
            out.extend(b.successors().into_iter().filter(|s| *s <= b.at && f.blocks.contains_key(s)));
        }
        out
    }

    /// Where the dispatcher may enter: also wherever a tick may have diverted
    /// execution, to continue afterwards.
    fn entry_points(&self, f: &Function) -> BTreeSet<CodeAddr> {
        let mut out = f.entry_points();
        // A switch may be reached through a jump whose targets were not all
        // recognised, so a function with one can be entered at any block.
        let switches = self.program.jump_tables.iter().any(|t| f.blocks.values().any(|b| b.last().at == t.at));
        if self.arch.layout().tick_every_block || switches {
            out.extend(f.blocks.keys());
        }
        out
    }

    fn function<'s>(&'s self, f: &'s Function) -> Unit<'s> {
        let ticks = self.tick_points(f);
        let entries = self.entry_points(f);
        let mut b = Body {
            f,
            out: String::new(),
            sync: Sync::analyse(f, &ticks),
            dirty: Set::default(),
            calls: BTreeSet::new(),
            externs: BTreeMap::new(),
            fresh: 0,
            prefix: String::new(),
            alias: HashMap::new(),
        };
        let name = &self.symbols[&f.at];
        line!(b, "define void @{name}(ptr %cpu) {{");
        for r in b.sync.used.iter() {
            let d = self.desc(r);
            line!(b, "  %{0} = alloca {1}\n  %{0}.p = getelementptr i8, ptr %cpu, i64 {2}", d.name, d.ty, d.offset);
        }
        let live = entries.iter().fold(Set::default(), |s, a| s.union(b.sync.live_in[a]));
        self.reload(&mut b, live);
        if entries.len() == 1 {
            line!(b, "  br label %{}", label(f.at));
        } else {
            line!(b, "  %key = call i64 @bl_key(ptr %cpu)");
            line!(b, "  switch i64 %key, label %{} [", label(f.at));
            for &a in entries.iter().filter(|a| **a != f.at) {
                line!(b, "    i64 {}, label %{}", self.key(a), label(a));
            }
            line!(b, "  ]");
        }
        for block in f.blocks.values() {
            self.block(&mut b, block, ticks.contains(&block.at));
        }
        b.out += "}\n\n";
        Unit { at: f.at, text: b.out, calls: b.calls, externs: b.externs, entries, name }
    }

    /// Read local copies from the CPU state.
    fn reload(&self, b: &mut Body, regs: Set) {
        for r in regs.iter() {
            let (d, v) = (self.desc(r), b.name());
            if d.ty == Ty::I1 {
                line!(b, "  {v}.b = load i8, ptr %{}.p\n  {v} = trunc i8 {v}.b to i1", d.name);
            } else {
                line!(b, "  {v} = load {}, ptr %{}.p", d.ty, d.name);
            }
            line!(b, "  store {} {v}, ptr %{}", d.ty, d.name);
        }
    }

    /// Write changed registers back to the CPU state.
    fn flush(&self, b: &mut Body) {
        for r in b.dirty.iter() {
            let (d, v) = (self.desc(r), b.name());
            line!(b, "  {v} = load {}, ptr %{}", d.ty, d.name);
            if d.ty == Ty::I1 {
                line!(b, "  {v}.b = zext i1 {v} to i8\n  store i8 {v}.b, ptr %{}.p", d.name);
            } else {
                line!(b, "  store {} {v}, ptr %{}.p", d.ty, d.name);
            }
        }
    }

    fn set_pc(&self, b: &mut Body, a: CodeAddr) {
        let ty = self.desc(self.arch.layout().pc).ty;
        line!(b, "  call void @bl_set_pc(ptr %cpu, {ty} {}, i8 {})", a.addr, a.mode);
    }

    /// Continue at a fixed address, by whatever means is most direct.
    fn goto(&self, b: &mut Body, a: CodeAddr) {
        if b.f.blocks.contains_key(&a) {
            line!(b, "  br label %{}", label(a));
            return;
        }
        self.flush(b);
        self.set_pc(b, a);
        if let Some(s) = self.symbols.get(&a) {
            b.calls.insert(a);
            line!(b, "  musttail call void @{s}(ptr %cpu)");
        }
        line!(b, "  ret void");
    }

    /// After a call or trap: carry on at `next` if `ok`, else unwind.
    fn resume(&self, b: &mut Body, ok: &str, next: CodeAddr) {
        let l = b.name();
        let l = &l[1..];
        line!(b, "  br i1 {ok}, label %{l}.ok, label %{l}.unwind");
        line!(b, "{l}.unwind:\n  ret void\n{l}.ok:");
        let dirty = std::mem::take(&mut b.dirty);
        if let Some(&live) = b.sync.live_in.get(&next) {
            self.reload(b, live);
        }
        self.goto(b, next);
        b.dirty = dirty;
    }

    fn at_address(&self, b: &mut Body, a: CodeAddr) -> String {
        let v = b.name();
        line!(b, "  {v}.k = call i64 @bl_key(ptr %cpu)\n  {v} = icmp eq i64 {v}.k, {}", self.key(a));
        v
    }

    fn block(&self, b: &mut Body, block: &Block, tick: bool) {
        b.dirty = b.sync.dirty_in[&block.at];
        line!(b, "{}:", label(block.at));
        let cycles: u32 = block.insns.iter().map(|i| self.platform.cycles(i.at, i.size)).sum();
        let v = b.name();
        line!(b, "  {v} = call i1 @bl_spend(ptr %cpu, i32 {cycles})");
        if tick {
            let l = v[1..].to_string();
            line!(b, "  br i1 {v}, label %{l}.tick, label %{l}.run, !prof !{{!\"branch_weights\", i32 1, i32 1000}}\n{l}.tick:");
            self.flush(b);
            self.set_pc(b, block.at);
            line!(b, "  call void @blrt_tick(ptr %cpu)");
            let ok = self.at_address(b, block.at);
            line!(b, "  br i1 {ok}, label %{l}.resume, label %{l}.unwind\n{l}.unwind:\n  ret void\n{l}.resume:");
            self.reload(b, b.sync.live_in[&block.at]);
            line!(b, "  br label %{l}.run\n{l}.run:");
        }
        for i in &block.insns {
            self.insn(b, i);
        }
        if block.last().flow == Flow::Next {
            self.goto(b, block.last().next());
        }
    }

    fn insn(&self, b: &mut Body, i: &Lifted) {
        line!(b, "  ; {:08x}  {}", i.at.addr, self.arch.disassemble(self.image, i.at));
        b.prefix = format!("i{}.", i.at);
        b.alias.clear();
        self.stmts(b, i, &i.pre);
        let dirty_if_skipped = b.dirty;
        let skip = i.cond.map(|c| {
            let l = format!("s_{}", i.at);
            let c = b.val(c);
            line!(b, "  br i1 {c}, label %{l}.do, label %{l}\n{l}.do:");
            l
        });
        self.stmts(b, i, &i.body);

        match &i.flow {
            Flow::Next => {
                if let Some(l) = &skip {
                    line!(b, "  br label %{l}");
                }
            }
            Flow::Jump(t) => self.goto(b, *t),
            Flow::Call { target, ret } => {
                self.flush(b);
                self.set_pc(b, *target);
                let ok = match self.symbols.get(target) {
                    Some(s) => {
                        b.calls.insert(*target);
                        let ok = b.name();
                        line!(b, "  {ok} = call i1 @bl_call(ptr %cpu, ptr @{s}, i64 {})", self.key(*ret));
                        ok
                    }
                    None => {
                        line!(b, "  call void @blrt_call_indirect(ptr %cpu, i64 {})", self.key(*ret));
                        self.at_address(b, *ret)
                    }
                };
                self.resume(b, &ok, *ret);
            }
            Flow::IndirectCall { target, mode, ret } => {
                self.flush(b);
                let target = self.with_bank(b, *target);
                self.set_pc_dynamic(b, &target, *mode);
                line!(b, "  call void @blrt_call_indirect(ptr %cpu, i64 {})", self.key(*ret));
                let ok = self.at_address(b, *ret);
                self.resume(b, &ok, *ret);
            }
            Flow::Indirect { target, mode, known } => {
                let local: Vec<_> = known.iter().filter(|a| b.f.blocks.contains_key(a)).collect();
                let target = self.with_bank(b, *target);
                if !local.is_empty() {
                    let k = b.name();
                    let (t, m) = (target.clone(), b.typed(*mode));
                    if target.starts_with("i64") {
                        line!(b, "  {k}.t = or {t}, 0");
                    } else {
                        line!(b, "  {k}.t = zext {t} to i64");
                    }
                    let shift = self.arch.layout().mode_shift;
                    line!(
                        b,
                        "  {k}.w = zext {m} to i64\n  {k}.m = shl i64 {k}.w, {shift}\n  {k} = or i64 {k}.t, {k}.m"
                    );
                    line!(b, "  switch i64 {k}, label %{}.other [", &k[1..]);
                    for a in local {
                        line!(b, "    i64 {}, label %{}", self.key(*a), label(*a));
                    }
                    line!(b, "  ]\n{}.other:", &k[1..]);
                }
                self.flush(b);
                self.set_pc_dynamic(b, &target, *mode);
                line!(b, "  ret void");
            }
            Flow::Syscall { name, args, next } => {
                self.flush(b);
                self.set_pc(b, *next);
                self.call_extern(b, name, args, None);
                let ok = self.at_address(b, *next);
                self.resume(b, &ok, *next);
            }
        }
        if let Some(l) = skip {
            b.dirty = b.dirty.union(dirty_if_skipped);
            line!(b, "{l}:");
            if i.flow != Flow::Next {
                self.goto(b, i.next());
            }
        }
    }

    /// A computed target as a typed operand holding an image address.
    fn with_bank(&self, b: &mut Body, target: Val) -> String {
        if self.image.banking.is_none() {
            return b.typed(target);
        }
        let (a, v, ty) = (self.address(b, target), b.name(), target.ty());
        line!(b, "  {v}.w = call i64 @blrt_resolve(ptr %cpu, i64 {a})\n  {v} = trunc i64 {v}.w to {ty}");
        format!("{ty} {v}")
    }

    /// `target` is a typed operand.
    fn set_pc_dynamic(&self, b: &mut Body, target: &str, mode: Val) {
        let mut m = b.val(mode);
        if mode.ty() != Ty::I8 {
            let mode = b.typed(mode);
            m = b.name();
            line!(b, "  {m} = zext {mode} to i8");
        }
        line!(b, "  call void @bl_set_pc(ptr %cpu, {target}, i8 {m})");
    }

    fn call_extern(&self, b: &mut Body, name: &'static str, args: &[Val], ret: Option<(String, Ty)>) {
        let types: String = args.iter().map(|a| format!(", {}", a.ty())).collect();
        let values: String = args.iter().map(|a| format!(", {}", b.typed(*a))).collect();
        let ty = ret.as_ref().map_or("void".to_string(), |r| r.1.to_string());
        let assign = ret.map_or(String::new(), |r| format!("{} = ", r.0));
        line!(b, "  {assign}call {ty} @{name}(ptr %cpu{values})");
        b.externs.insert(name, format!("declare {ty} @{name}(ptr{types})"));
    }

    fn pure(&self, b: &mut Body, name: &'static str, args: &[Val], ret: &str, ty: Ty) {
        let list = |f: &dyn Fn(&Val) -> String| args.iter().map(f).collect::<Vec<_>>().join(", ");
        let (types, values) = (list(&|a| a.ty().to_string()), list(&|a| b.typed(*a)));
        line!(b, "  {ret} = call {ty} @{name}({values})");
        b.externs.insert(name, format!("declare {ty} @{name}({types}) nounwind willreturn memory(none)"));
    }

    /// Intrinsics see and may change the whole CPU state.
    fn intrinsic(&self, b: &mut Body, i: &Lifted, name: &'static str, args: &[Val], ret: Option<(String, Ty)>) {
        self.flush(b);
        self.set_pc(b, i.at);
        self.call_extern(b, name, args, ret);
        b.dirty = Set::default();
        self.reload(b, b.sync.used);
    }

    fn address(&self, b: &mut Body, a: Val) -> String {
        if let Some(c) = a.as_const() {
            return c.to_string();
        }
        if a.ty() == Ty::I64 {
            return b.val(a);
        }
        let (v, a) = (b.name(), b.typed(a));
        line!(b, "  {v} = zext {a} to i64");
        v
    }

    fn stmts(&self, b: &mut Body, i: &Lifted, stmts: &[Stmt]) {
        for s in stmts {
            match s {
                Stmt::Let(t, ty, e) => {
                    let d = format!("%{}{t}", b.prefix);
                    match e {
                        Expr::Copy(v) => {
                            b.alias.insert(*t, *v);
                        }
                        Expr::Reg(r) => line!(b, "  {d} = load {ty}, ptr %{}", self.desc(*r).name),
                        Expr::Bin(op, x, y) => {
                            let op = match op {
                                BinOp::Add => "add",
                                BinOp::Sub => "sub",
                                BinOp::Mul => "mul",
                                BinOp::And => "and",
                                BinOp::Or => "or",
                                BinOp::Xor => "xor",
                                BinOp::Shl => "shl",
                                BinOp::LShr => "lshr",
                                BinOp::AShr => "ashr",
                                BinOp::UDiv => "udiv",
                                BinOp::URem => "urem",
                                BinOp::SDiv => "sdiv",
                                BinOp::SRem => "srem",
                            };
                            line!(b, "  {d} = {op} {}, {}", b.typed(*x), b.val(*y));
                        }
                        Expr::Cmp(op, x, y) => {
                            let op = match op {
                                CmpOp::Eq => "eq",
                                CmpOp::Ne => "ne",
                                CmpOp::Ult => "ult",
                                CmpOp::Ule => "ule",
                                CmpOp::Slt => "slt",
                                CmpOp::Sle => "sle",
                            };
                            line!(b, "  {d} = icmp {op} {}, {}", b.typed(*x), b.val(*y));
                        }
                        Expr::Select(c, x, y) => {
                            line!(b, "  {d} = select {}, {}, {}", b.typed(*c), b.typed(*x), b.typed(*y))
                        }
                        Expr::Cast(op, x) => {
                            let op = match op {
                                CastOp::ZExt => "zext",
                                CastOp::SExt => "sext",
                                CastOp::Trunc => "trunc",
                            };
                            line!(b, "  {d} = {op} {} to {ty}", b.typed(*x));
                        }
                        Expr::Load(a) => {
                            let a = self.address(b, *a);
                            line!(b, "  {d} = call zeroext {ty} @blrt_load{}(ptr %cpu, i64 {a})", ty.bits());
                        }
                        Expr::Intrinsic(name, args) => self.intrinsic(b, i, name, args, Some((d, *ty))),
                        Expr::Pure(name, args) => self.pure(b, name, args, &d, *ty),
                    }
                }
                Stmt::SetReg(r, v) => {
                    b.dirty.insert(*r);
                    line!(b, "  store {}, ptr %{}", b.typed(*v), self.desc(*r).name);
                }
                Stmt::Store { addr, val } => {
                    let a = self.address(b, *addr);
                    let (bits, ty, v) = (val.ty().bits(), val.ty(), b.val(*val));
                    line!(b, "  call void @blrt_store{bits}(ptr %cpu, i64 {a}, {ty} zeroext {v})");
                }
                Stmt::Spend(n) => {
                    let (v, n) = (b.name(), b.val(*n));
                    line!(b, "  {v} = call i1 @bl_spend(ptr %cpu, i32 {n})");
                }
                Stmt::Intrinsic(name, args) => self.intrinsic(b, i, name, args, None),
            }
        }
    }
}

/// One contiguous piece of the original image, stored in its own file.
pub struct DataPiece {
    /// Path relative to the generated source.
    pub file: String,
    pub addr: u64,
    pub len: usize,
}

/// Emit the embedded data as a C23 source file. It includes the pieces by
/// name, so they can be edited and rebuilt without running the lifter again.
pub fn data(pieces: &[DataPiece]) -> String {
    let mut out = String::from(
        "// Data carried over from the original image, by guest address.
// Lifted code uses absolute addresses: contents may change, sizes may not.

struct piece { unsigned long long addr, len; const unsigned char *bytes; };
",
    );
    let mut rows = String::new();
    for (n, p) in pieces.iter().enumerate() {
        let (file, len) = (&p.file, p.len);
        let _ = writeln!(out, "\n_Alignas(4) static const unsigned char d{n}[] = {{\n#embed \"{file}\"\n}};");
        let _ = writeln!(out, "_Static_assert(sizeof d{n} == {len}, \"{file} must stay {len} bytes long\");");
        let _ = writeln!(rows, "    {{{:#010x}, {len}, d{n}}},", p.addr);
    }
    let _ = writeln!(out, "\nstatic const struct piece pieces[] = {{\n{rows}}};");
    let _ = writeln!(
        out,
        "const struct {{ unsigned long long count; const struct piece *pieces; }} bl_data = {{{}, pieces}};",
        pieces.len()
    );
    out
}
