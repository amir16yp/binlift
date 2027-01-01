//! Each method's bytecode as LLVM IR.
//!
//! The operand stack and the locals become variables. Those that hold
//! references are in a frame that the collector walks; the rest are plain
//! allocas, which clang turns into registers. An exception is a global that is
//! looked at after everything that may raise one.

use crate::class::*;
use crate::ops::{self, be32};
use crate::synth::signature;
use crate::Program;
use anyhow::{bail, Context, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// A type as the operand stack knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    I,
    J,
    F,
    D,
    A,
}

impl Ty {
    pub fn of(desc: &str) -> Ty {
        match desc.as_bytes().first() {
            Some(b'J') => Ty::J,
            Some(b'F') => Ty::F,
            Some(b'D') => Ty::D,
            Some(b'L' | b'[') => Ty::A,
            _ => Ty::I,
        }
    }
    pub fn ir(self) -> &'static str {
        match self {
            Ty::I => "i32",
            Ty::J => "i64",
            Ty::F => "float",
            Ty::D => "double",
            Ty::A => "ptr",
        }
    }
    fn zero(self) -> &'static str {
        match self {
            Ty::I | Ty::J => "0",
            Ty::F | Ty::D => "0.0",
            Ty::A => "null",
        }
    }
    fn wide(self) -> bool {
        matches!(self, Ty::J | Ty::D)
    }
}

/// The type a field or element is stored as.
pub fn stored(desc: &str) -> &'static str {
    match desc.as_bytes().first() {
        Some(b'B' | b'Z') => "i8",
        Some(b'C' | b'S') => "i16",
        _ => Ty::of(desc).ir(),
    }
}

/// `name` as a global of LLVM.
pub fn global(name: &str) -> String {
    format!("@\"{}\"", name.replace('\\', "\\5C").replace('"', "\\22"))
}

pub fn result_ir(desc: &str) -> &'static str {
    if desc == "V" {
        "void"
    } else {
        Ty::of(desc).ir()
    }
}

/// The parameters of a method, with the receiver.
pub fn parameters(m: &Method) -> Vec<Ty> {
    let receiver = (m.flags & ACC_STATIC == 0).then_some(Ty::A);
    receiver.into_iter().chain(signature(&m.desc).0.into_iter().map(Ty::of)).collect()
}

pub fn symbol(class: &str, m: &Method) -> String {
    global(&format!("{class}.{}{}", m.name, m.desc))
}

struct Emitter<'a> {
    p: &'a mut Program,
    class: &'a Class,
    method: &'a Method,
    code: &'a crate::class::Code,
    out: String,
    stack: Vec<Ty>,
    slots: BTreeSet<(String, &'static str)>,
    frame_slots: BTreeSet<usize>,
    value: usize,
    label: usize,
    pc: usize,
    /// What a synchronized method holds.
    lock: Option<String>,
}

impl Emitter<'_> {
    fn line(&mut self, s: impl AsRef<str>) {
        self.out.push_str("  ");
        self.out.push_str(s.as_ref());
        self.out.push('\n');
    }

    fn new_value(&mut self) -> String {
        self.value += 1;
        format!("%v{}", self.value)
    }

    fn def(&mut self, s: impl AsRef<str>) -> String {
        let v = self.new_value();
        self.line(format!("{v} = {}", s.as_ref()));
        v
    }

    fn new_label(&mut self) -> String {
        self.label += 1;
        format!("b{}", self.label)
    }

    fn place(&mut self, label: &str) {
        let _ = writeln!(self.out, "{label}:");
    }

    fn frame_slot(&mut self, i: usize) -> String {
        self.frame_slots.insert(i);
        format!("%f{i}")
    }

    fn local(&mut self, i: usize, t: Ty) -> String {
        if t == Ty::A {
            return self.frame_slot(i);
        }
        let name = format!("%l{i}.{}", t.ir());
        self.slots.insert((name.clone(), t.ir()));
        name
    }

    fn operand(&mut self, depth: usize, t: Ty) -> String {
        if t == Ty::A {
            return self.frame_slot(self.code.max_locals + depth);
        }
        let name = format!("%s{depth}.{}", t.ir());
        self.slots.insert((name.clone(), t.ir()));
        name
    }

    fn push(&mut self, t: Ty, v: &str) {
        let slot = self.operand(self.stack.len(), t);
        self.line(format!("store {} {v}, ptr {slot}", t.ir()));
        self.stack.push(t);
    }

    fn pop(&mut self) -> Result<(Ty, String)> {
        let t = self.stack.pop().with_context(|| format!("the stack is empty at {}", self.pc))?;
        let slot = self.operand(self.stack.len(), t);
        let v = self.def(format!("load {}, ptr {slot}", t.ir()));
        Ok((t, v))
    }

    fn val(&mut self) -> Result<String> {
        Ok(self.pop()?.1)
    }

    fn load_local(&mut self, i: usize, t: Ty) {
        let from = self.local(i, t);
        let v = self.def(format!("load {}, ptr {from}", t.ir()));
        self.push(t, &v);
    }

    fn store_local(&mut self, i: usize) -> Result<()> {
        let (t, v) = self.pop()?;
        let to = self.local(i, t);
        self.line(format!("store {} {v}, ptr {to}", t.ir()));
        Ok(())
    }

    /// Where an exception raised here goes.
    fn raise(&self) -> String {
        format!("X{}", self.pc)
    }

    /// Leave for the handlers if an exception is pending.
    fn check_pending(&mut self) {
        let e = self.def("load ptr, ptr @jrt_exc");
        let c = self.def(format!("icmp eq ptr {e}, null"));
        let next = self.new_label();
        let raise = self.raise();
        self.line(format!("br i1 {c}, label %{next}, label %{raise}"));
        self.place(&next);
    }

    /// Raise `what` unless `ok`.
    fn require(&mut self, ok: &str, thrower: &str) {
        let (bad, next) = (self.new_label(), self.new_label());
        self.line(format!("br i1 {ok}, label %{next}, label %{bad}"));
        self.place(&bad);
        self.line(format!("call void {thrower}"));
        let raise = self.raise();
        self.line(format!("br label %{raise}"));
        self.place(&next);
    }

    fn not_null(&mut self, v: &str) {
        let c = self.def(format!("icmp ne ptr {v}, null"));
        self.require(&c, "@jrt_throw_null()");
    }

    /// The address of an element, after the checks.
    fn element(&mut self, array: &str, index: &str, ty: &str) -> String {
        self.not_null(array);
        let lp = self.def(format!("getelementptr %jarray, ptr {array}, i32 0, i32 1"));
        let n = self.def(format!("load i32, ptr {lp}"));
        let ok = self.def(format!("icmp ult i32 {index}, {n}"));
        self.require(&ok, &format!("@jrt_throw_index(i32 {index}, i32 {n})"));
        let data = self.def(format!("getelementptr %jarray, ptr {array}, i32 1"));
        self.def(format!("getelementptr {ty}, ptr {data}, i32 {index}"))
    }

    /// Widen a loaded value to what the stack holds.
    fn widen(&mut self, v: String, desc: &str) -> String {
        match desc.as_bytes()[0] {
            b'B' => self.def(format!("sext i8 {v} to i32")),
            b'Z' => self.def(format!("zext i8 {v} to i32")),
            b'S' => self.def(format!("sext i16 {v} to i32")),
            b'C' => self.def(format!("zext i16 {v} to i32")),
            _ => v,
        }
    }

    fn narrow(&mut self, v: String, desc: &str) -> String {
        match stored(desc) {
            t @ ("i8" | "i16") => self.def(format!("trunc i32 {v} to {t}")),
            _ => v,
        }
    }

    fn init_class(&mut self, class: &str) {
        // Reflection may be the first to touch its own class.
        if self.p.needs_init(class) && (class != self.class.name || matches!(self.method.name.as_str(), "$$reflect" | "values")) {
            self.line(format!("call void {}()", global(&format!("{class}.init"))));
            self.check_pending();
        }
    }

    fn missing(&mut self, what: String) {
        let text = self.p.string(&what);
        self.p.missing.insert(what);
        self.line(format!("call void @jrt_missing(i32 {text})"));
        self.check_pending();
    }

    fn push_result(&mut self, result: &str, v: Option<String>) {
        if result != "V" {
            let t = Ty::of(result);
            self.push(t, &v.unwrap_or_else(|| t.zero().into()));
        }
    }

    fn invoke(&mut self, op: u8, index: u16) -> Result<()> {
        let (owner, name, desc) = self.class.member(index);
        let (params, result) = signature(&desc);
        let has_receiver = op != 0xb8;
        let count = params.len() + usize::from(has_receiver);
        let base = self.stack.len().checked_sub(count).context("too few operands")?;
        let mut args = vec![];
        for _ in 0..count {
            let (t, v) = self.pop()?;
            args.push(format!("{} {v}", t.ir()));
        }
        args.reverse();
        debug_assert_eq!(self.stack.len(), base);
        let receiver = has_receiver.then(|| args[0].trim_start_matches("ptr ").to_string());
        let r = result_ir(result);

        if owner.starts_with('[') && name == "clone" {
            let array = receiver.context("no array")?;
            self.not_null(&array);
            let v = self.def(format!("call ptr @jrt_clone(ptr {array})"));
            self.check_pending();
            self.push_result(result, Some(v));
            return Ok(());
        }
        let owner = if owner.starts_with('[') { "java/lang/Object".to_string() } else { owner };
        let Some((declaring, found)) = self.p.find_method(&owner, &name, &desc) else {
            self.missing(format!("{owner}.{name}{desc}"));
            self.push_result(result, None);
            return Ok(());
        };
        let direct = op == 0xb8
            || op == 0xb7
            || found.flags & (ACC_PRIVATE | 0x10) != 0
            || self.p.classes[&declaring].flags & 0x10 != 0;
        let target = if let Some(obj) = &receiver {
            self.not_null(obj);
            if direct {
                symbol(&declaring, &found)
            } else if self.p.classes[&owner].flags & ACC_INTERFACE != 0 {
                let selector = self.p.selector(&name, &desc);
                let f = self.def(format!("call ptr @jrt_lookup(ptr {obj}, i32 {selector})"));
                self.check_pending();
                f
            } else {
                let slot = self.p.slot(&owner, &name, &desc).context("no virtual slot")?;
                let cp = self.def(format!("load ptr, ptr {obj}"));
                let tp = self.def(format!("getelementptr %jclass, ptr {cp}, i32 0, i32 5"));
                let table = self.def(format!("load ptr, ptr {tp}"));
                let ep = self.def(format!("getelementptr ptr, ptr {table}, i32 {slot}"));
                self.def(format!("load ptr, ptr {ep}"))
            }
        } else {
            self.init_class(&declaring);
            symbol(&declaring, &found)
        };
        let args = args.join(", ");
        let v = if r == "void" {
            self.line(format!("call void {target}({args})"));
            None
        } else {
            Some(self.def(format!("call {r} {target}({args})")))
        };
        self.check_pending();
        self.push_result(result, v);
        Ok(())
    }

    fn field(&mut self, op: u8, index: u16) -> Result<()> {
        let (owner, name, desc) = self.class.member(index);
        let is_static = op == 0xb2 || op == 0xb3;
        let write = op == 0xb3 || op == 0xb5;
        let t = Ty::of(&desc);
        let Some((declaring, position)) = self.p.find_field(&owner, &name) else {
            self.missing(format!("{owner}.{name}"));
            if write {
                self.pop()?;
            }
            if !is_static {
                self.pop()?;
            }
            if !write {
                self.push(t, t.zero());
            }
            return Ok(());
        };
        let value = if write { Some(self.val()?) } else { None };
        let address = if is_static {
            self.init_class(&declaring);
            global(&format!("S:{declaring}.{name}"))
        } else {
            let obj = self.val()?;
            self.not_null(&obj);
            let ty = global(&format!("T:{declaring}")).replacen('@', "%", 1);
            self.def(format!("getelementptr {ty}, ptr {obj}, i32 0, i32 {position}"))
        };
        match value {
            Some(v) => {
                let v = self.narrow(v, &desc);
                self.line(format!("store {} {v}, ptr {address}", stored(&desc)));
            }
            None => {
                let v = self.def(format!("load {}, ptr {address}", stored(&desc)));
                let v = self.widen(v, &desc);
                self.push(t, &v);
            }
        }
        Ok(())
    }

    fn constant(&mut self, index: u16) -> Result<()> {
        match self.class.pool.get(index as usize).context("no constant")?.clone() {
            Const::Int(v) => self.push(Ty::I, &v.to_string()),
            Const::Long(v) => self.push(Ty::J, &v.to_string()),
            Const::Float(bits) => {
                let v = self.def(format!("bitcast i32 {} to float", bits as i32));
                self.push(Ty::F, &v);
            }
            Const::Double(bits) => {
                let v = self.def(format!("bitcast i64 {} to double", bits as i64));
                self.push(Ty::D, &v);
            }
            Const::String(s) => {
                let text = self.class.utf8(s).to_string();
                let n = self.p.string(&text);
                let v = self.def(format!("call ptr @jrt_literal(i32 {n})"));
                self.push(Ty::A, &v);
            }
            Const::Class(n) => {
                let name = self.class.utf8(n).to_string();
                if name.starts_with('[') || self.p.classes.contains_key(&name) {
                    let c = self.p.class_global(&name);
                    let v = self.def(format!("call ptr @jrt_mirror(ptr {c})"));
                    self.push(Ty::A, &v);
                } else {
                    // A class that nothing has a replacement for.
                    self.missing(name);
                    self.push(Ty::A, "null");
                }
            }
            _ => bail!("a constant that is not supported"),
        }
        Ok(())
    }

    fn binary(&mut self, op: &str) -> Result<()> {
        let b = self.val()?;
        let (t, a) = self.pop()?;
        let v = self.def(format!("{op} {} {a}, {b}", t.ir()));
        self.push(t, &v);
        Ok(())
    }

    fn shift(&mut self, op: &str) -> Result<()> {
        let n = self.val()?;
        let (t, a) = self.pop()?;
        let mask = if t == Ty::J { 63 } else { 31 };
        let mut n = self.def(format!("and i32 {n}, {mask}"));
        if t == Ty::J {
            n = self.def(format!("zext i32 {n} to i64"));
        }
        let v = self.def(format!("{op} {} {a}, {n}", t.ir()));
        self.push(t, &v);
        Ok(())
    }

    fn divide(&mut self, remainder: bool) -> Result<()> {
        let b = self.val()?;
        let (t, a) = self.pop()?;
        let ty = t.ir();
        let ok = self.def(format!("icmp ne {ty} {b}, 0"));
        self.require(&ok, "@jrt_throw_arithmetic()");
        // The least number by -1 has no quotient: Java gives it back.
        let minus = self.def(format!("icmp eq {ty} {b}, -1"));
        let safe = self.def(format!("select i1 {minus}, {ty} 1, {ty} {b}"));
        let v = if remainder {
            let r = self.def(format!("srem {ty} {a}, {safe}"));
            self.def(format!("select i1 {minus}, {ty} 0, {ty} {r}"))
        } else {
            let q = self.def(format!("sdiv {ty} {a}, {safe}"));
            let n = self.def(format!("sub {ty} 0, {a}"));
            self.def(format!("select i1 {minus}, {ty} {n}, {ty} {q}"))
        };
        self.push(t, &v);
        Ok(())
    }

    fn convert(&mut self, op: &str, to: Ty) -> Result<()> {
        let (t, a) = self.pop()?;
        let v = self.def(format!("{op} {} {a} to {}", t.ir(), to.ir()));
        self.push(to, &v);
        Ok(())
    }

    fn saturate(&mut self, to: Ty) -> Result<()> {
        let (t, a) = self.pop()?;
        let from = if t == Ty::F { "f32" } else { "f64" };
        let v = self.def(format!("call {0} @llvm.fptosi.sat.{0}.{from}({1} {a})", to.ir(), t.ir()));
        self.push(to, &v);
        Ok(())
    }

    /// -1, 0 or 1; `unordered` is the result for a NaN.
    fn compare(&mut self, greater: &str, less: &str) -> Result<()> {
        let b = self.val()?;
        let (t, a) = self.pop()?;
        let ty = t.ir();
        let g = self.def(format!("{greater} {ty} {a}, {b}"));
        let l = self.def(format!("{less} {ty} {a}, {b}"));
        let g = self.def(format!("zext i1 {g} to i32"));
        let l = self.def(format!("zext i1 {l} to i32"));
        let v = self.def(format!("sub i32 {g}, {l}"));
        self.push(Ty::I, &v);
        Ok(())
    }

    fn dup(&mut self, take: usize, under: usize) -> Result<()> {
        // `take` and `under` count slots of the JVM, of which wide types have two.
        let group = |slots: usize, e: &mut Self| -> Result<Vec<(Ty, String)>> {
            let (mut got, mut n) = (vec![], 0);
            while n < slots {
                let (t, v) = e.pop()?;
                n += 1 + usize::from(t.wide());
                got.push((t, v));
            }
            got.reverse();
            Ok(got)
        };
        let top = group(take, self)?;
        let below = group(under, self)?;
        for (t, v) in top.iter().chain(&below).chain(&top) {
            self.push(*t, v);
        }
        Ok(())
    }

    fn array_class(&mut self, element: &str) -> String {
        self.p.class_global(&format!("[{element}"))
    }

    /// What every way out of the method does first.
    fn leave(&mut self) {
        if let Some(lock) = self.lock.clone() {
            let o = self.def(format!("load ptr, ptr {lock}"));
            self.line(format!("call void @jrt_unlock(ptr {o})"));
        }
        self.line("store ptr %previous, ptr @jrt_frames");
    }

    /// Let other threads run, before a jump that goes back.
    fn poll(&mut self, to: usize) {
        if to <= self.pc && self.p.preempt {
            self.line("call void @jrt_poll()");
        }
    }

    /// One instruction; the places it may go next are returned.
    fn instruction(&mut self, pc: usize) -> Result<Vec<usize>> {
        let code = &self.code.bytes;
        let op = code[pc];
        let len = ops::length(code, pc).context("truncated instruction")?;
        let u8at = |i: usize| code[pc + i] as usize;
        let u16at = |i: usize| u16::from_be_bytes([code[pc + i], code[pc + i + 1]]);
        let jump = |offset: i32| (pc as i64 + i64::from(offset)) as usize;
        let next = pc + len;
        const TYPES: [Ty; 5] = [Ty::I, Ty::J, Ty::F, Ty::D, Ty::A];
        const ELEMENTS: [&str; 8] = ["I", "J", "F", "D", "Ljava/lang/Object;", "B", "C", "S"];
        match op {
            0x00 => {}
            0x01 => self.push(Ty::A, "null"),
            0x02..=0x08 => self.push(Ty::I, &(i32::from(op) - 3).to_string()),
            0x09 | 0x0a => self.push(Ty::J, &(op - 9).to_string()),
            0x0b..=0x0d => self.push(Ty::F, &format!("{}.0", op - 0x0b)),
            0x0e | 0x0f => self.push(Ty::D, &format!("{}.0", op - 0x0e)),
            0x10 => self.push(Ty::I, &(code[pc + 1] as i8).to_string()),
            0x11 => self.push(Ty::I, &(u16at(1) as i16).to_string()),
            0x12 => self.constant(u8at(1) as u16)?,
            0x13 | 0x14 => self.constant(u16at(1))?,
            0x15..=0x19 => self.load_local(u8at(1), TYPES[(op - 0x15) as usize]),
            0x1a..=0x2d => self.load_local(((op - 0x1a) % 4) as usize, TYPES[((op - 0x1a) / 4) as usize]),
            0x2e..=0x35 => {
                let element = ELEMENTS[(op - 0x2e) as usize];
                let index = self.val()?;
                let array = self.val()?;
                let address = self.element(&array, &index, stored(element));
                let v = self.def(format!("load {}, ptr {address}", stored(element)));
                let v = self.widen(v, element);
                self.push(Ty::of(element), &v);
            }
            0x36..=0x3a => self.store_local(u8at(1))?,
            0x3b..=0x4e => self.store_local(((op - 0x3b) % 4) as usize)?,
            0x4f..=0x56 => {
                let element = ELEMENTS[(op - 0x4f) as usize];
                let v = self.val()?;
                let index = self.val()?;
                let array = self.val()?;
                let address = self.element(&array, &index, stored(element));
                let v = self.narrow(v, element);
                self.line(format!("store {} {v}, ptr {address}", stored(element)));
            }
            0x57 => {
                self.pop()?;
            }
            0x58 => {
                if !self.pop()?.0.wide() {
                    self.pop()?;
                }
            }
            0x59 => self.dup(1, 0)?,
            0x5a => self.dup(1, 1)?,
            0x5b => self.dup(1, 2)?,
            0x5c => self.dup(2, 0)?,
            0x5d => self.dup(2, 1)?,
            0x5e => self.dup(2, 2)?,
            0x5f => {
                let (t1, a) = self.pop()?;
                let (t2, b) = self.pop()?;
                self.push(t1, &a);
                self.push(t2, &b);
            }
            0x60..=0x73 => {
                let float = matches!(self.stack.last(), Some(Ty::F | Ty::D));
                match (op - 0x60) / 4 {
                    0 => self.binary(if float { "fadd" } else { "add" })?,
                    1 => self.binary(if float { "fsub" } else { "sub" })?,
                    2 => self.binary(if float { "fmul" } else { "mul" })?,
                    3 if float => self.binary("fdiv")?,
                    3 => self.divide(false)?,
                    _ if float => self.binary("frem")?,
                    _ => self.divide(true)?,
                }
            }
            0x74..=0x77 => {
                let (t, a) = self.pop()?;
                let v = if matches!(t, Ty::F | Ty::D) {
                    self.def(format!("fneg {} {a}", t.ir()))
                } else {
                    self.def(format!("sub {} 0, {a}", t.ir()))
                };
                self.push(t, &v);
            }
            0x78 | 0x79 => self.shift("shl")?,
            0x7a | 0x7b => self.shift("ashr")?,
            0x7c | 0x7d => self.shift("lshr")?,
            0x7e | 0x7f => self.binary("and")?,
            0x80 | 0x81 => self.binary("or")?,
            0x82 | 0x83 => self.binary("xor")?,
            0x84 | 0xc4 if op == 0x84 || code[pc + 1] == 0x84 => {
                let (i, by) = if op == 0x84 {
                    (u8at(1), i32::from(code[pc + 2] as i8))
                } else {
                    (u16at(2) as usize, i32::from(u16at(4) as i16))
                };
                let at = self.local(i, Ty::I);
                let v = self.def(format!("load i32, ptr {at}"));
                let v = self.def(format!("add i32 {v}, {by}"));
                self.line(format!("store i32 {v}, ptr {at}"));
            }
            0xc4 => {
                let i = u16at(2) as usize;
                match code[pc + 1] {
                    o @ 0x15..=0x19 => self.load_local(i, TYPES[(o - 0x15) as usize]),
                    0x36..=0x3a => self.store_local(i)?,
                    _ => bail!("jsr and ret are not supported"),
                }
            }
            0x85 => self.convert("sext", Ty::J)?,
            0x86 => self.convert("sitofp", Ty::F)?,
            0x87 => self.convert("sitofp", Ty::D)?,
            0x88 => self.convert("trunc", Ty::I)?,
            0x89 => self.convert("sitofp", Ty::F)?,
            0x8a => self.convert("sitofp", Ty::D)?,
            0x8b | 0x8e => self.saturate(Ty::I)?,
            0x8c | 0x8f => self.saturate(Ty::J)?,
            0x8d => self.convert("fpext", Ty::D)?,
            0x90 => self.convert("fptrunc", Ty::F)?,
            0x91..=0x93 => {
                let element = ["B", "C", "S"][(op - 0x91) as usize];
                let v = self.val()?;
                let v = self.narrow(v, element);
                let v = self.widen(v, element);
                self.push(Ty::I, &v);
            }
            0x94 => self.compare("icmp sgt", "icmp slt")?,
            // `l` gives -1 for a NaN, `g` 1.
            0x95 | 0x97 => self.compare("fcmp ogt", "fcmp ult")?,
            0x96 | 0x98 => self.compare("fcmp ugt", "fcmp olt")?,
            0x99..=0xa6 | 0xc6 | 0xc7 => {
                let conditions = ["eq", "ne", "slt", "sge", "sgt", "sle"];
                let c = match op {
                    0x99..=0x9e => {
                        let a = self.val()?;
                        self.def(format!("icmp {} i32 {a}, 0", conditions[(op - 0x99) as usize]))
                    }
                    0x9f..=0xa4 => {
                        let b = self.val()?;
                        let a = self.val()?;
                        self.def(format!("icmp {} i32 {a}, {b}", conditions[(op - 0x9f) as usize]))
                    }
                    0xa5 | 0xa6 => {
                        let b = self.val()?;
                        let a = self.val()?;
                        self.def(format!("icmp {} ptr {a}, {b}", conditions[(op - 0xa5) as usize]))
                    }
                    _ => {
                        let a = self.val()?;
                        self.def(format!("icmp {} ptr {a}, null", conditions[(op - 0xc6) as usize]))
                    }
                };
                let to = jump(i32::from(u16at(1) as i16));
                self.poll(to);
                self.line(format!("br i1 {c}, label %L{to}, label %L{next}"));
                return Ok(vec![to, next]);
            }
            0xa7 | 0xc8 => {
                let to = jump(if op == 0xa7 { i32::from(u16at(1) as i16) } else { be32(code, pc + 1) });
                self.poll(to);
                self.line(format!("br label %L{to}"));
                return Ok(vec![to]);
            }
            0xaa | 0xab => {
                let at = pc + 1 + (3 - (pc & 3));
                let default = jump(be32(code, at));
                let mut cases = vec![];
                if op == 0xaa {
                    let (low, high) = (be32(code, at + 4), be32(code, at + 8));
                    for (i, key) in (low..=high).enumerate() {
                        cases.push((key, jump(be32(code, at + 12 + 4 * i))));
                    }
                } else {
                    for i in 0..be32(code, at + 4) as usize {
                        cases.push((be32(code, at + 8 + 8 * i), jump(be32(code, at + 12 + 8 * i))));
                    }
                }
                let v = self.val()?;
                let list: String = cases.iter().map(|(k, to)| format!(" i32 {k}, label %L{to}")).collect();
                self.line(format!("switch i32 {v}, label %L{default} [{list} ]"));
                return Ok(cases.iter().map(|c| c.1).chain([default]).collect());
            }
            0xac..=0xb0 => {
                let (t, v) = self.pop()?;
                self.leave();
                self.line(format!("ret {} {v}", t.ir()));
                return Ok(vec![]);
            }
            0xb1 => {
                self.leave();
                self.line("ret void");
                return Ok(vec![]);
            }
            0xb2..=0xb5 => self.field(op, u16at(1))?,
            0xb6..=0xb9 => self.invoke(op, u16at(1))?,
            0xbb => {
                let name = self.class.class_name(u16at(1)).to_string();
                if self.p.classes.contains_key(&name) {
                    self.init_class(&name);
                    let c = self.p.class_global(&name);
                    let v = self.def(format!("call ptr @jrt_new(ptr {c})"));
                    self.push(Ty::A, &v);
                } else {
                    self.missing(name);
                    self.push(Ty::A, "null");
                }
            }
            0xbc => {
                let element = ["Z", "C", "F", "D", "B", "S", "I", "J"]
                    .get(u8at(1).wrapping_sub(4))
                    .context("bad array type")?;
                let c = self.array_class(element);
                let n = self.val()?;
                let v = self.def(format!("call ptr @jrt_new_array(ptr {c}, i32 {n})"));
                self.check_pending();
                self.push(Ty::A, &v);
            }
            0xbd => {
                let name = self.class.class_name(u16at(1)).to_string();
                let element = if name.starts_with('[') { name } else { format!("L{name};") };
                let c = self.array_class(&element);
                let n = self.val()?;
                let v = self.def(format!("call ptr @jrt_new_array(ptr {c}, i32 {n})"));
                self.check_pending();
                self.push(Ty::A, &v);
            }
            0xc5 => {
                let name = self.class.class_name(u16at(1)).to_string();
                let c = self.p.class_global(&name);
                let dims = u8at(3);
                let list = format!("%dims{pc}");
                self.slots.insert((list.clone(), "[256 x i32]"));
                for i in (0..dims).rev() {
                    let n = self.val()?;
                    let at = self.def(format!("getelementptr i32, ptr {list}, i32 {i}"));
                    self.line(format!("store i32 {n}, ptr {at}"));
                }
                let v = self.def(format!("call ptr @jrt_new_multi(ptr {c}, i32 {dims}, ptr {list})"));
                self.check_pending();
                self.push(Ty::A, &v);
            }
            0xbe => {
                let a = self.val()?;
                self.not_null(&a);
                let at = self.def(format!("getelementptr %jarray, ptr {a}, i32 0, i32 1"));
                let v = self.def(format!("load i32, ptr {at}"));
                self.push(Ty::I, &v);
            }
            0xbf => {
                let e = self.val()?;
                self.not_null(&e);
                self.line(format!("store ptr {e}, ptr @jrt_exc"));
                let raise = self.raise();
                self.line(format!("br label %{raise}"));
                return Ok(vec![]);
            }
            0xc0 | 0xc1 => {
                let name = self.class.class_name(u16at(1)).to_string();
                let v = self.val()?;
                let known = name.starts_with('[') || self.p.classes.contains_key(&name);
                let c = if known { self.p.class_global(&name) } else { "null".into() };
                let is = self.def(format!("call i32 @jrt_instanceof(ptr {v}, ptr {c})"));
                if op == 0xc1 {
                    self.push(Ty::I, &is);
                } else {
                    let null = self.def(format!("icmp eq ptr {v}, null"));
                    let yes = self.def(format!("icmp ne i32 {is}, 0"));
                    let ok = self.def(format!("or i1 {null}, {yes}"));
                    self.require(&ok, "@jrt_throw_cast()");
                    self.push(Ty::A, &v);
                }
            }
            0xc2 => {
                let o = self.val()?;
                self.not_null(&o);
                self.line(format!("call void @jrt_lock(ptr {o})"));
            }
            0xc3 => {
                let o = self.val()?;
                self.not_null(&o);
                self.line(format!("call void @jrt_unlock(ptr {o})"));
            }
            _ => bail!("{} is not supported", ops::name(op)),
        }
        self.line(format!("br label %L{next}"));
        Ok(vec![next])
    }

    /// Where an exception raised at `pc` goes: a handler of this method, or out.
    fn handlers(&mut self, pc: usize, states: &mut Vec<(usize, Vec<Ty>)>) {
        self.place(&format!("X{pc}"));
        let handlers: Vec<Handler> =
            self.code.handlers.iter().filter(|h| (h.start..h.end).contains(&pc)).cloned().collect();
        for h in &handlers {
            let (yes, no) = (self.new_label(), self.new_label());
            let e = self.def("load ptr, ptr @jrt_exc");
            match &h.class {
                Some(class) if self.p.classes.contains_key(class) => {
                    let c = self.p.class_global(class);
                    let is = self.def(format!("call i32 @jrt_instanceof(ptr {e}, ptr {c})"));
                    let is = self.def(format!("icmp ne i32 {is}, 0"));
                    self.line(format!("br i1 {is}, label %{yes}, label %{no}"));
                }
                Some(_) => self.line(format!("br label %{no}")),
                None => self.line(format!("br label %{yes}")),
            }
            self.place(&yes);
            let slot = self.operand(0, Ty::A);
            self.line(format!("store ptr {e}, ptr {slot}"));
            self.line("store ptr null, ptr @jrt_exc");
            self.line(format!("br label %L{}", h.target));
            self.place(&no);
            states.push((h.target, vec![Ty::A]));
        }
        self.leave();
        let (_, result) = signature(&self.method.desc);
        match result_ir(result) {
            "void" => self.line("ret void"),
            t => self.line(format!("ret {t} {}", Ty::of(result).zero())),
        }
    }
}

/// A name as the Java Native Interface writes it in C.
fn mangle(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        match c {
            '/' => out.push('_'),
            '_' => out.push_str("_1"),
            ';' => out.push_str("_2"),
            '[' => out.push_str("_3"),
            c if c.is_ascii_alphanumeric() => out.push(c),
            c => {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    let _ = write!(out, "_0{unit:04x}");
                }
            }
        }
    }
    out
}

/// The body of a method written in C: find the function and call it.
fn jni(p: &mut Program, class: &Class, m: &Method, params: &[Ty], result: &str) -> String {
    p.natives = true;
    let r = result_ir(result);
    let zero = if r == "void" { String::new() } else { format!(" {}", Ty::of(result).zero()) };
    let descriptors = signature(&m.desc).0;
    let is_static = m.flags & ACC_STATIC != 0;
    let brief = format!("Java_{}_{}", mangle(&class.name), mangle(&m.name));
    let full = format!("{brief}__{}", descriptors.iter().map(|d| mangle(d)).collect::<String>());
    let linked = [&brief, &full].map(|name| p.linked(name));
    let own = p.class_global(&class.name);
    let texts = [&m.name, &m.desc, &brief, &full].map(|t| p.cstring(t));

    let mut out = String::from("  %mark = call i32 @jrt_jni_enter()\n");
    let first = usize::from(!is_static);
    for (i, t) in params.iter().enumerate() {
        if t.ir() == "ptr" {
            let _ = writeln!(out, "  call void @jrt_jni_hold(ptr %a{i})");
        }
    }
    let _ = writeln!(
        out,
        "  %f = call ptr @jrt_jni_find(ptr {own}, ptr {}, ptr {}, ptr {}, ptr {}, ptr {}, ptr {})\n  %none = icmp eq ptr %f, null\n  br i1 %none, label %fail, label %go\nfail:\n  call void @jrt_jni_leave(i32 %mark)\n  ret {r}{zero}\ngo:\n  %env = call ptr @jrt_jni_env()",
        texts[0], texts[1], texts[2], texts[3], linked[0], linked[1]
    );
    let this = if is_static {
        let _ = writeln!(out, "  %self = call ptr @jrt_mirror(ptr {own})");
        "%self"
    } else {
        "%a0"
    };
    // Java's narrow types, as C takes them.
    let narrow = |d: &str| match d {
        "Z" => Some(("i8", "zeroext", "zext")),
        "B" => Some(("i8", "signext", "sext")),
        "C" => Some(("i16", "zeroext", "zext")),
        "S" => Some(("i16", "signext", "sext")),
        _ => None,
    };
    let mut args = vec!["ptr %env".to_string(), format!("ptr {this}")];
    for (i, d) in descriptors.iter().enumerate() {
        let at = i + first;
        match narrow(d) {
            Some((ir, how, _)) => {
                let _ = writeln!(out, "  %n{at} = trunc {} %a{at} to {ir}", params[at].ir());
                args.push(format!("{ir} {how} %n{at}"));
            }
            None => args.push(format!("{} %a{at}", params[at].ir())),
        }
    }
    let args = args.join(", ");
    match narrow(result) {
        _ if r == "void" => {
            let _ = writeln!(out, "  call void %f({args})\n  call void @jrt_jni_leave(i32 %mark)\n  ret void");
        }
        Some((ir, how, extend)) => {
            let _ = writeln!(out, "  %v = call {how} {ir} %f({args})\n  %w = {extend} {ir} %v to {r}\n  call void @jrt_jni_leave(i32 %mark)\n  ret {r} %w");
        }
        None => {
            let _ = writeln!(out, "  %v = call {r} %f({args})\n  call void @jrt_jni_leave(i32 %mark)\n  ret {r} %v");
        }
    }
    out.push_str("}\n\n");
    out
}

/// The definition of one method.
pub fn method(p: &mut Program, class: &Class, m: &Method) -> Result<String> {
    let params = parameters(m);
    let (_, result) = signature(&m.desc);
    let r = result_ir(result);
    let list: Vec<String> = params.iter().enumerate().map(|(i, t)| format!("{} %a{i}", t.ir())).collect();
    let head = format!("define {r} {}({}) {{\n", symbol(&class.name, m), list.join(", "));
    let Some(code) = &m.code else {
        let mut out = head;
        if m.flags & ACC_NATIVE != 0 && !class.name.starts_with("java") {
            out.push_str(&jni(p, class, m, &params, result));
            return Ok(out);
        }
        if m.flags & ACC_ABSTRACT != 0 {
            out.push_str("  call void @jrt_abstract()\n");
        } else {
            let what = format!("native {}.{}{}", class.name, m.name, m.desc);
            let n = p.string(&what);
            p.missing.insert(what);
            let _ = writeln!(out, "  call void @jrt_missing(i32 {n})");
        }
        let zero = if r == "void" { String::new() } else { format!(" {}", Ty::of(result).zero()) };
        let _ = writeln!(out, "  ret {r}{zero}\n}}\n");
        return Ok(out);
    };

    let mut e = Emitter {
        p,
        class,
        method: m,
        code,
        out: String::new(),
        stack: vec![],
        slots: BTreeSet::new(),
        frame_slots: BTreeSet::new(),
        value: 0,
        label: 0,
        pc: 0,
        lock: None,
    };
    // The parameters, in the locals they start in.
    let mut local = 0;
    for (i, t) in params.iter().enumerate() {
        let at = e.local(local, *t);
        e.line(format!("store {} %a{i}, ptr {at}", t.ir()));
        local += 1 + usize::from(t.wide());
    }
    if m.flags & 0x20 != 0 {
        // The object, or for a static method its class, kept in a slot of its own.
        let slot = e.frame_slot(code.max_locals + code.max_stack + 1);
        let o = if m.flags & ACC_STATIC == 0 {
            "%a0".to_string()
        } else {
            let c = e.p.class_global(&class.name);
            e.def(format!("call ptr @jrt_mirror(ptr {c})"))
        };
        e.line(format!("store ptr {o}, ptr {slot}"));
        e.line(format!("call void @jrt_lock(ptr {o})"));
        e.lock = Some(slot);
    }
    e.line("br label %L0");
    let entry = std::mem::take(&mut e.out);

    // Follow the code from its start, with the types of the stack, which at
    // every place are the same however it is reached.
    let mut blocks = BTreeMap::new();
    let mut states = vec![(0, vec![])];
    while let Some((pc, stack)) = states.pop() {
        if blocks.contains_key(&pc) {
            continue;
        }
        anyhow::ensure!(pc < code.bytes.len(), "a jump out of the code");
        e.pc = pc;
        e.stack = stack;
        e.place(&format!("L{pc}"));
        let _ = writeln!(e.out, "  ; {pc}: {}", ops::name(code.bytes[pc]));
        if let Some(&(_, line)) = code.lines.iter().find(|l| l.0 == pc) {
            e.line(format!("store i64 {line}, ptr %line"));
        }
        let next = e.instruction(pc)?;
        let after = e.stack.clone();
        states.extend(next.into_iter().map(|n| (n, after.clone())));
        if e.out.contains(&format!("label %X{pc}\n")) || e.out.contains(&format!("label %X{pc},")) {
            e.handlers(pc, &mut states);
        }
        blocks.insert(pc, std::mem::take(&mut e.out));
    }

    let mut out = head;
    let size = (e.frame_slots.iter().max().map_or(0, |m| m + 1)).max(1);
    // The frame: the one before, how many slots, what and where for a trace,
    // and the slots.
    let frame = format!("{{ ptr, i64, ptr, i64, [{size} x ptr] }}");
    let _ = writeln!(out, "entry:\n  %frame = alloca {frame}");
    for (name, ty) in &e.slots {
        let _ = writeln!(out, "  {name} = alloca {ty}");
    }
    let simple = class.name.replace('/', ".");
    let source = class.source.as_deref().unwrap_or("Unknown Source");
    let place = e.p.cstring(&format!("{simple}.{}({source}", m.name));
    let first = code.lines.first().map_or(0, |l| l.1);
    let _ = writeln!(out, "  store {frame} zeroinitializer, ptr %frame");
    let _ = writeln!(out, "  %previous = load ptr, ptr @jrt_frames\n  store ptr %previous, ptr %frame");
    let _ = writeln!(out, "  %count = getelementptr {frame}, ptr %frame, i32 0, i32 1");
    let _ = writeln!(out, "  store i64 {size}, ptr %count");
    let _ = writeln!(out, "  %where = getelementptr {frame}, ptr %frame, i32 0, i32 2");
    let _ = writeln!(out, "  store ptr {place}, ptr %where");
    let _ = writeln!(out, "  %line = getelementptr {frame}, ptr %frame, i32 0, i32 3");
    let _ = writeln!(out, "  store i64 {first}, ptr %line");
    for i in &e.frame_slots {
        let _ = writeln!(out, "  %f{i} = getelementptr {frame}, ptr %frame, i32 0, i32 4, i32 {i}");
    }
    out.push_str("  store ptr %frame, ptr @jrt_frames\n");
    out.push_str(&entry);
    for block in blocks.values() {
        out.push_str(block);
    }
    out.push_str("}\n\n");
    Ok(out)
}
