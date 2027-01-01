//! Writes the program as LLVM IR.
//!
//! Every value is an `i64` that the runtime understands. Calls go over a stack
//! of values that the runtime keeps: the function and its arguments are pushed,
//! and `p8_call` leaves the results where the function was. A function gets its
//! arguments there, pushes its results, and returns where they begin.

use crate::parse::*;
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;

// As in p8.h.
const NIL: u64 = 0;
const NUMBER: u64 = 1 << 48;
const FALSE: u64 = 2 << 48;
const TRUE: u64 = 3 << 48;

struct Module<'a> {
    program: &'a Program,
    strings: Vec<Vec<u8>>,
    interned: HashMap<Vec<u8>, usize>,
    /// Runtime functions that are called, with their types.
    declares: BTreeSet<String>,
}

struct Function<'a, 'm> {
    m: &'m mut Module<'a>,
    index: usize,
    body: String,
    allocas: String,
    temps: usize,
    blocks: usize,
    /// Where `break` goes.
    breaks: Vec<String>,
    labels: Vec<HashMap<&'a str, String>>,
}

impl Module<'_> {
    fn string(&mut self, s: &[u8]) -> usize {
        *self.interned.entry(s.to_vec()).or_insert_with(|| {
            self.strings.push(s.to_vec());
            self.strings.len() - 1
        })
    }
}

fn binary(op: &str) -> &'static str {
    match op {
        "+" => "add",
        "-" => "sub",
        "*" => "mul",
        "/" => "div",
        "\\" => "idiv",
        "%" => "mod",
        "^" => "pow",
        ".." => "concat",
        "&" => "band",
        "|" => "bor",
        "^^" => "bxor",
        "<<" => "shl",
        ">>" => "shr",
        ">>>" => "lshr",
        "<<>" => "rotl",
        ">><" => "rotr",
        "==" => "eq",
        "~=" | "!=" => "ne",
        "<" => "lt",
        "<=" => "le",
        ">" => "gt",
        ">=" => "ge",
        other => unreachable!("no operator {other}"),
    }
}

impl<'a> Function<'a, '_> {
    fn temp(&mut self) -> String {
        self.temps += 1;
        format!("%t{}", self.temps)
    }
    fn label(&mut self) -> String {
        self.blocks += 1;
        format!("b{}", self.blocks)
    }
    fn line(&mut self, s: impl AsRef<str>) {
        let _ = writeln!(self.body, "  {}", s.as_ref());
    }
    fn start(&mut self, label: &str) {
        let _ = writeln!(self.body, "{label}:");
    }
    fn jump(&mut self, to: &str) {
        self.line(format!("br label %{to}"));
    }
    /// After a jump out, what follows is in a block that nothing reaches.
    fn dead(&mut self) {
        let l = self.label();
        self.start(&l);
    }

    /// Call a runtime function; arguments are written with their types.
    fn call(&mut self, ret: &str, name: &str, args: &[(&str, String)]) -> String {
        let types: Vec<_> = args.iter().map(|a| a.0).collect();
        self.m.declares.insert(format!("declare {ret} @p8_{name}({})", types.join(", ")));
        let args = args.iter().map(|a| format!("{} {}", a.0, a.1)).collect::<Vec<_>>().join(", ");
        if ret == "void" {
            self.line(format!("call void @p8_{name}({args})"));
            String::new()
        } else {
            let t = self.temp();
            self.line(format!("{t} = call {ret} @p8_{name}({args})"));
            if ret == "i64" {
                self.root(&t);
            }
            t
        }
    }
    fn value(&mut self, name: &str, args: &[&str]) -> String {
        let args: Vec<_> = args.iter().map(|a| ("i64", a.to_string())).collect();
        self.call("i64", name, &args)
    }
    fn act(&mut self, name: &str, args: &[&str]) {
        let args: Vec<_> = args.iter().map(|a| ("i64", a.to_string())).collect();
        self.call("void", name, &args);
    }

    fn alloca(&mut self) -> String {
        self.temps += 1;
        let a = format!("%a{}", self.temps);
        let _ = writeln!(self.allocas, "  {a} = alloca i64");
        a
    }
    fn load(&mut self, from: &str) -> String {
        let t = self.temp();
        self.line(format!("{t} = load i64, ptr {from}"));
        self.root(&t);
        t
    }
    /// Keep a value in memory while it may be used. The runtime finds what is
    /// alive by reading the stack, and a WebAssembly local is not on it.
    fn root(&mut self, value: &str) {
        let slot = self.alloca();
        self.line(format!("store volatile i64 {value}, ptr {slot}"));
    }
    fn store(&mut self, value: &str, to: &str) {
        self.line(format!("store i64 {value}, ptr {to}"));
    }

    /// Give a new local its first value. A captured one lives in a cell of
    /// its own, so that each time round a loop has its own.
    fn define(&mut self, id: Id, value: &str) {
        let v = if self.m.program.captured[id] { self.value("cell", &[value]) } else { value.into() };
        self.store(&v, &format!("%l{id}"));
    }
    fn upvalue(&self, id: Id) -> Option<usize> {
        self.m.program.functions[self.index].upvalues.iter().position(|&u| u == id)
    }
    fn cell(&mut self, id: Id) -> String {
        match self.upvalue(id) {
            Some(i) => self.call("i64", "upvalue", &[("ptr", "%fn".into()), ("i32", i.to_string())]),
            None => self.load(&format!("%l{id}")),
        }
    }
    fn get(&mut self, id: Id) -> String {
        if self.m.program.captured[id] {
            let c = self.cell(id);
            self.value("cell_get", &[&c])
        } else {
            self.load(&format!("%l{id}"))
        }
    }
    fn set(&mut self, id: Id, value: &str) {
        if self.m.program.captured[id] {
            let c = self.cell(id);
            self.act("cell_set", &[&c, value]);
        } else {
            self.store(value, &format!("%l{id}"));
        }
    }

    fn constant(&mut self, s: &[u8]) -> String {
        let i = self.m.string(s);
        let p = self.temp();
        self.line(format!("{p} = getelementptr i64, ptr @strings, i64 {i}"));
        self.load(&p)
    }

    fn top(&mut self) -> String {
        self.call("i64", "top", &[])
    }
    fn truthy(&mut self, v: &str) -> String {
        // nil is 0 and false is the only other value that is not true.
        let n = self.temp();
        self.line(format!("{n} = icmp ne i64 {v}, {NIL}"));
        let m = self.temp();
        self.line(format!("{m} = icmp ne i64 {v}, {FALSE}"));
        let r = self.temp();
        self.line(format!("{r} = and i1 {n}, {m}"));
        r
    }
    fn branch(&mut self, c: &Expr, yes: &str, no: &str) {
        let v = self.expr(c);
        let t = self.truthy(&v);
        self.line(format!("br i1 {t}, label %{yes}, label %{no}"));
    }

    /// Push the function and arguments of a call, and make it. Returns where
    /// its results begin.
    fn invoke(&mut self, f: &Expr, method: &Option<Vec<u8>>, args: &[Expr]) -> String {
        let object = self.expr(f);
        let callee = match method {
            Some(name) => {
                let key = self.constant(name);
                self.value("index", &[&object, &key])
            }
            None => object.clone(),
        };
        let base = self.top();
        self.act("push", &[&callee]);
        if method.is_some() {
            self.act("push", &[&object]);
        }
        self.push_list(args);
        self.act("call", &[&base]);
        base
    }

    /// Push each value; a call or `...` at the end pushes all that it has.
    fn push_list(&mut self, list: &[Expr]) {
        for (i, e) in list.iter().enumerate() {
            let last = i + 1 == list.len();
            match e {
                Expr::Call(f, method, args) if last => {
                    self.invoke(f, method, args);
                }
                Expr::Vararg if last => self.act("push_varargs", &["%va"]),
                _ => {
                    let v = self.expr(e);
                    self.act("push", &[&v]);
                }
            }
        }
    }

    /// The first `n` values of a list, with all of it evaluated.
    fn values(&mut self, list: &[Expr], n: usize) -> Vec<String> {
        let spreads = matches!(list.last(), Some(Expr::Call(..) | Expr::Vararg));
        if !spreads || n < list.len() {
            let mut v: Vec<_> = list.iter().map(|e| self.expr(e)).collect();
            v.resize(n, NIL.to_string());
            return v;
        }
        let base = self.top();
        self.push_list(list);
        let v = (0..n).map(|i| self.value("get", &[&base, &i.to_string()])).collect();
        self.act("settop", &[&base]);
        v
    }

    fn expr(&mut self, e: &Expr) -> String {
        match e {
            Expr::Nil => NIL.to_string(),
            Expr::Bool(b) => if *b { TRUE } else { FALSE }.to_string(),
            Expr::Num(n) => (NUMBER | *n as u32 as u64).to_string(),
            Expr::Str(s) => self.constant(s),
            Expr::Vararg => self.value("vararg_first", &["%va"]),
            Expr::Local(id) => self.get(*id),
            Expr::Global(name) => {
                let key = self.constant(name);
                self.value("global", &[&key])
            }
            Expr::Index(t, k) => {
                let (t, k) = (self.expr(t), self.expr(k));
                self.value("index", &[&t, &k])
            }
            Expr::Call(f, method, args) => {
                let base = self.invoke(f, method, args);
                self.value("take", &[&base])
            }
            Expr::Paren(e) => self.expr(e),
            Expr::Function(f) => self.closure(*f),
            Expr::Table(fields) => {
                let t = self.value("table", &[]);
                let mut next = 1u64;
                for (i, (key, value)) in fields.iter().enumerate() {
                    match key {
                        Some(k) => {
                            let (k, v) = (self.expr(k), self.expr(value));
                            self.act("rawset", &[&t, &k, &v]);
                        }
                        None if i + 1 == fields.len() && matches!(value, Expr::Call(..) | Expr::Vararg) => {
                            let base = self.top();
                            self.push_list(std::slice::from_ref(value));
                            self.act("spread", &[&t, &next.to_string(), &base]);
                        }
                        None => {
                            let k = (NUMBER | next << 16).to_string();
                            let v = self.expr(value);
                            self.act("rawset", &[&t, &k, &v]);
                            next += 1;
                        }
                    }
                }
                t
            }
            Expr::Binary(op @ ("and" | "or"), a, b) => {
                let result = self.alloca();
                let a = self.expr(a);
                self.store(&a, &result);
                let (more, done) = (self.label(), self.label());
                let t = self.truthy(&a);
                let (yes, no) = if *op == "and" { (&more, &done) } else { (&done, &more) };
                self.line(format!("br i1 {t}, label %{yes}, label %{no}"));
                self.start(&more);
                let b = self.expr(b);
                self.store(&b, &result);
                self.jump(&done);
                self.start(&done);
                self.load(&result)
            }
            Expr::Binary(op, a, b) => {
                let (a, b) = (self.expr(a), self.expr(b));
                self.value(binary(op), &[&a, &b])
            }
            Expr::Unary(op, a) => {
                let a = self.expr(a);
                let name = match *op {
                    "not" => "not",
                    "-" => "neg",
                    "#" => "len",
                    "~" => "bnot",
                    "@" => "peek1",
                    "%" => "peek2",
                    _ => "peek4",
                };
                self.value(name, &[&a])
            }
        }
    }

    fn closure(&mut self, index: usize) -> String {
        let upvalues = self.m.program.functions[index].upvalues.clone();
        let args = [("ptr", format!("@f{index}")), ("i32", upvalues.len().to_string())];
        let f = self.call("i64", "closure", &args);
        for (i, id) in upvalues.into_iter().enumerate() {
            let c = self.cell(id);
            self.call("void", "capture", &[("i64", f.clone()), ("i32", i.to_string()), ("i64", c)]);
        }
        f
    }

    /// Where an assignment goes, with the table and key already evaluated.
    fn target(&mut self, e: &'a Expr) -> Target {
        match e {
            Expr::Local(id) => Target::Local(*id),
            Expr::Global(name) => Target::Global(self.constant(name)),
            Expr::Index(t, k) => Target::Field(self.expr(t), self.expr(k)),
            _ => unreachable!("the parser lets nothing else be assigned"),
        }
    }
    fn assign(&mut self, t: &Target, v: &str) {
        match t {
            Target::Local(id) => self.set(*id, v),
            Target::Global(k) => self.act("set_global", &[k, v]),
            Target::Field(t, k) => self.act("newindex", &[t, k, v]),
        }
    }

    fn block(&mut self, block: &'a Block) {
        let mut labels = HashMap::new();
        for s in block {
            if let Stmt::Label(name) = s {
                labels.insert(name.as_str(), self.label());
            }
        }
        self.labels.push(labels);
        for s in block {
            self.statement(s);
        }
        self.labels.pop();
    }

    fn looping(&mut self, body: &'a Block, exit: &str) {
        self.breaks.push(exit.into());
        self.block(body);
        self.breaks.pop();
    }

    fn statement(&mut self, s: &'a Stmt) {
        match s {
            Stmt::Line(n) => self.line(format!("store i32 {n}, ptr @p8_line")),
            Stmt::Local(ids, exprs) => {
                let v = self.values(exprs, ids.len());
                for (id, v) in ids.iter().zip(v) {
                    self.define(*id, &v);
                }
            }
            Stmt::LocalFunction(id, f) => {
                // The name is in scope inside, so it comes first.
                self.define(*id, &NIL.to_string());
                let v = self.closure(*f);
                self.set(*id, &v);
            }
            Stmt::Assign(targets, exprs) => {
                let t: Vec<_> = targets.iter().map(|t| self.target(t)).collect();
                let v = self.values(exprs, t.len());
                for (t, v) in t.iter().zip(v) {
                    self.assign(t, &v);
                }
            }
            Stmt::Compound(target, op, value) => {
                let t = self.target(target);
                let old = match &t {
                    Target::Local(id) => self.get(*id),
                    Target::Global(k) => self.value("global", &[k]),
                    Target::Field(t, k) => self.value("index", &[t, k]),
                };
                let v = self.expr(value);
                let v = self.value(binary(op), &[&old, &v]);
                self.assign(&t, &v);
            }
            Stmt::Call(Expr::Call(f, method, args)) => {
                let base = self.invoke(f, method, args);
                self.act("settop", &[&base]);
            }
            Stmt::Call(_) => unreachable!("only calls are statements"),
            Stmt::Do(b) => self.block(b),
            Stmt::If(arms, other) => {
                let done = self.label();
                for (c, body) in arms {
                    let (yes, no) = (self.label(), self.label());
                    self.branch(c, &yes, &no);
                    self.start(&yes);
                    self.block(body);
                    self.jump(&done);
                    self.start(&no);
                }
                self.block(other);
                self.jump(&done);
                self.start(&done);
            }
            Stmt::While(c, body) => {
                let (head, inside, exit) = (self.label(), self.label(), self.label());
                self.jump(&head);
                self.start(&head);
                self.branch(c, &inside, &exit);
                self.start(&inside);
                self.looping(body, &exit);
                self.jump(&head);
                self.start(&exit);
            }
            Stmt::Repeat(body, c) => {
                let (head, exit) = (self.label(), self.label());
                self.jump(&head);
                self.start(&head);
                self.looping(body, &exit);
                self.branch(c, &exit, &head);
                self.start(&exit);
            }
            Stmt::NumericFor(id, from, to, step, body) => {
                let (from, to) = (self.expr(from), self.expr(to));
                let step = match step {
                    Some(e) => self.expr(e),
                    None => (NUMBER | 1 << 16).to_string(),
                };
                let at = self.alloca();
                let first = self.value("for_start", &[&from, &to, &step]);
                self.store(&first, &at);
                let (head, inside, exit) = (self.label(), self.label(), self.label());
                self.jump(&head);
                self.start(&head);
                let i = self.load(&at);
                let t = self.truthy(&i);
                self.line(format!("br i1 {t}, label %{inside}, label %{exit}"));
                self.start(&inside);
                self.define(*id, &i);
                self.looping(body, &exit);
                let i = self.load(&at);
                let next = self.value("for_next", &[&i, &to, &step]);
                self.store(&next, &at);
                self.jump(&head);
                self.start(&exit);
            }
            Stmt::GenericFor(ids, exprs, body) => {
                let v = self.values(exprs, 3);
                let control = self.alloca();
                self.store(&v[2], &control);
                let (head, inside, exit) = (self.label(), self.label(), self.label());
                self.jump(&head);
                self.start(&head);
                let base = self.top();
                let c = self.load(&control);
                for x in [&v[0], &v[1], &c] {
                    self.act("push", &[x]);
                }
                self.act("call", &[&base]);
                let results: Vec<_> = (0..ids.len()).map(|i| self.value("get", &[&base, &i.to_string()])).collect();
                self.act("settop", &[&base]);
                self.store(&results[0], &control);
                let some = self.temp();
                self.line(format!("{some} = icmp ne i64 {}, {NIL}", results[0]));
                self.line(format!("br i1 {some}, label %{inside}, label %{exit}"));
                self.start(&inside);
                for (id, r) in ids.iter().zip(&results) {
                    self.define(*id, r);
                }
                self.looping(body, &exit);
                self.jump(&head);
                self.start(&exit);
            }
            Stmt::Return(list) => {
                let base = self.top();
                self.push_list(list);
                self.line(format!("ret i64 {base}"));
                self.dead();
            }
            Stmt::Break => {
                if let Some(to) = self.breaks.last().cloned() {
                    self.jump(&to);
                    self.dead();
                }
            }
            Stmt::Goto(name) => {
                let to = self.labels.iter().rev().find_map(|l| l.get(name.as_str())).cloned();
                match to {
                    Some(to) => self.jump(&to),
                    None => {
                        let key = self.constant(format!("no label '{name}' to go to").as_bytes());
                        self.act("error", &[&key]);
                        self.line("unreachable");
                    }
                }
                self.dead();
            }
            Stmt::Label(name) => {
                let l = self.labels.last().unwrap()[name.as_str()].clone();
                self.jump(&l);
                self.start(&l);
            }
        }
    }
}

enum Target {
    Local(Id),
    Global(String),
    Field(String, String),
}

fn function(m: &mut Module, index: usize) -> String {
    let program = m.program;
    let f = &program.functions[index];
    let mut w = Function {
        m,
        index,
        body: String::new(),
        allocas: String::new(),
        temps: 0,
        blocks: 0,
        breaks: vec![],
        labels: vec![],
    };
    // Every local that is declared here gets its slot at the start.
    let mut locals = f.params.clone();
    declared(&f.body, &mut locals);
    for id in &locals {
        let _ = writeln!(w.allocas, "  %l{id} = alloca i64");
    }
    for (i, id) in f.params.iter().enumerate() {
        let a = [("i64", "%base".to_string()), ("i32", "%n".into()), ("i32", i.to_string())];
        let v = w.call("i64", "arg", &a);
        w.define(*id, &v);
    }
    if f.vararg {
        let a = [("i64", "%base".to_string()), ("i32", "%n".into()), ("i32", f.params.len().to_string())];
        let v = w.call("i64", "varargs", &a);
        let _ = writeln!(w.allocas, "  %va.slot = alloca i64");
        w.store(&v, "%va.slot");
        w.line("%va = load i64, ptr %va.slot");
    }
    w.block(&f.body);
    let top = w.top();
    w.line(format!("ret i64 {top}"));
    format!("define internal i64 @f{index}(ptr %fn, i64 %base, i32 %n) {{\nentry:\n{}{}}}\n\n", w.allocas, w.body)
}

/// The locals that a block declares, not those of functions in it.
fn declared(block: &Block, out: &mut Vec<Id>) {
    for s in block {
        match s {
            Stmt::Local(ids, _) => out.extend(ids),
            Stmt::LocalFunction(id, _) => out.push(*id),
            Stmt::Do(b) | Stmt::While(_, b) | Stmt::Repeat(b, _) => declared(b, out),
            Stmt::If(arms, other) => {
                arms.iter().for_each(|a| declared(&a.1, out));
                declared(other, out);
            }
            Stmt::NumericFor(id, .., b) => {
                out.push(*id);
                declared(b, out);
            }
            Stmt::GenericFor(ids, _, b) => {
                out.extend(ids);
                declared(b, out);
            }
            _ => {}
        }
    }
}

fn bytes(s: &[u8]) -> String {
    s.iter().fold(String::from("c\""), |mut o, &b| {
        if (32..127).contains(&b) && b != b'"' && b != b'\\' {
            o.push(b as char);
        } else {
            let _ = write!(o, "\\{b:02X}");
        }
        o
    }) + "\""
}

/// `index` tells apart the carts that are built into one program.
pub fn module(program: &Program, rom: &[u8], index: usize) -> String {
    let mut m = Module { program, strings: vec![], interned: HashMap::new(), declares: BTreeSet::new() };
    let code: String = (0..program.functions.len()).map(|i| function(&mut m, i)).collect();
    let mut out = String::from("; A PICO-8 cart, lifted.\n\n");
    let _ = writeln!(out, "@p8_rom_{index} = constant [{} x i8] {}", rom.len(), bytes(rom));
    let count = m.strings.len().max(1);
    let _ = writeln!(out, "@strings = internal global [{count} x i64] zeroinitializer");
    for (i, s) in m.strings.iter().enumerate() {
        let _ = writeln!(out, "@s{i} = private constant [{} x i8] {}", s.len(), bytes(s));
    }
    out.push_str("\ndeclare void @p8_constants(ptr, i32)\ndeclare i64 @p8_string(ptr, i32)\n");
    out.push_str("declare i64 @p8_closure_main(ptr)\n@p8_line = external global i32\n");
    for d in &m.declares {
        let _ = writeln!(out, "{d}");
    }
    out.push('\n');
    out.push_str(&code);
    // What the runtime calls first: make the strings, and hand over the code.
    let _ = writeln!(out, "define i64 @p8_load_{index}() {{");
    let _ = writeln!(out, "  call void @p8_constants(ptr @strings, i32 {count})");
    for (i, s) in m.strings.iter().enumerate() {
        let _ = writeln!(out, "  %s{i} = call i64 @p8_string(ptr @s{i}, i32 {})", s.len());
        let _ = writeln!(out, "  %p{i} = getelementptr i64, ptr @strings, i64 {i}");
        let _ = writeln!(out, "  store i64 %s{i}, ptr %p{i}");
    }
    out.push_str("  %main = call i64 @p8_closure_main(ptr @f0)\n  ret i64 %main\n}\n");
    out
}
