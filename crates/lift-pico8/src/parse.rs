//! Parses PICO-8's Lua, and resolves each name to a local or a global.

use crate::lex::{lex, Tok, Token};
use anyhow::{bail, Result};

pub type Id = usize;

pub enum Expr {
    Nil,
    Bool(bool),
    Num(i32),
    Str(Vec<u8>),
    Vararg,
    Local(Id),
    Global(Vec<u8>),
    Index(Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Option<Vec<u8>>, Vec<Expr>),
    Function(usize),
    /// Fields without a key take the next index.
    Table(Vec<(Option<Expr>, Expr)>),
    Binary(&'static str, Box<Expr>, Box<Expr>),
    Unary(&'static str, Box<Expr>),
    /// Brackets keep only the first value.
    Paren(Box<Expr>),
}

pub enum Stmt {
    /// The source line of what follows, for errors to name.
    Line(u32),
    Local(Vec<Id>, Vec<Expr>),
    LocalFunction(Id, usize),
    Assign(Vec<Expr>, Vec<Expr>),
    Compound(Expr, &'static str, Expr),
    Call(Expr),
    Do(Block),
    While(Expr, Block),
    Repeat(Block, Expr),
    If(Vec<(Expr, Block)>, Block),
    NumericFor(Id, Expr, Expr, Option<Expr>, Block),
    GenericFor(Vec<Id>, Vec<Expr>, Block),
    Return(Vec<Expr>),
    Break,
    Goto(String),
    Label(String),
}

pub type Block = Vec<Stmt>;

pub struct Function {
    pub params: Vec<Id>,
    pub vararg: bool,
    /// Locals of enclosing functions that this one uses.
    pub upvalues: Vec<Id>,
    pub body: Block,
}

pub struct Program {
    /// The first is the cart's own code.
    pub functions: Vec<Function>,
    /// Whether each local is used by a function inside the one that has it.
    pub captured: Vec<bool>,
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
    functions: Vec<Function>,
    captured: Vec<bool>,
    /// The functions that are open, and for each the names that are in scope.
    open: Vec<(usize, Vec<(String, Id)>)>,
}

pub fn parse(code: &[u8]) -> Result<Program> {
    let mut p = Parser { tokens: lex(code)?, at: 0, functions: vec![], captured: vec![], open: vec![] };
    p.function(vec![], true, false)?;
    if p.peek() != &Tok::End {
        return p.fail("unexpected");
    }
    Ok(Program { functions: p.functions, captured: p.captured })
}

const BINARY: [(&str, u8); 24] = [
    ("or", 1),
    ("and", 2),
    ("<", 3),
    (">", 3),
    ("<=", 3),
    (">=", 3),
    ("==", 3),
    ("~=", 3),
    ("!=", 3),
    ("|", 4),
    ("^^", 5),
    ("&", 6),
    ("<<", 7),
    (">>", 7),
    (">>>", 7),
    ("<<>", 7),
    (">><", 7),
    ("..", 8),
    ("+", 9),
    ("-", 9),
    ("*", 10),
    ("/", 10),
    ("\\", 10),
    ("%", 10),
];
const UNARY_LEVEL: u8 = 11;

impl Parser {
    fn peek(&self) -> &Tok {
        &self.tokens[self.at].tok
    }
    fn line(&self) -> u32 {
        self.tokens[self.at].line
    }
    fn next(&mut self) -> Tok {
        let t = self.tokens[self.at].tok.clone();
        self.at = (self.at + 1).min(self.tokens.len() - 1);
        t
    }
    fn fail<T>(&self, what: &str) -> Result<T> {
        let t = &self.tokens[self.at.min(self.tokens.len().saturating_sub(2))];
        bail!("line {}: {what} near {:?}", t.line, self.peek())
    }
    fn accept(&mut self, s: &str) -> bool {
        let yes = matches!(self.peek(), Tok::Sym(t) if *t == s);
        if yes {
            self.next();
        }
        yes
    }
    fn expect(&mut self, s: &str) -> Result<()> {
        if !self.accept(s) {
            return self.fail(&format!("expected '{s}'"));
        }
        Ok(())
    }
    fn name(&mut self) -> Result<String> {
        match self.peek() {
            Tok::Name(n) => {
                let n = n.clone();
                self.next();
                Ok(n)
            }
            _ => self.fail("expected a name"),
        }
    }

    fn declare(&mut self, name: &str) -> Id {
        let id = self.captured.len();
        self.captured.push(false);
        self.open.last_mut().unwrap().1.push((name.into(), id));
        id
    }
    fn mark(&self) -> usize {
        self.open.last().unwrap().1.len()
    }
    fn release(&mut self, mark: usize) {
        self.open.last_mut().unwrap().1.truncate(mark);
    }

    fn lookup(&mut self, name: &str) -> Option<Id> {
        let (depth, id) = self
            .open
            .iter()
            .enumerate()
            .rev()
            .find_map(|(d, f)| f.1.iter().rev().find(|l| l.0 == name).map(|l| (d, l.1)))?;
        for inner in depth + 1..self.open.len() {
            self.captured[id] = true;
            let f = self.open[inner].0;
            if !self.functions[f].upvalues.contains(&id) {
                self.functions[f].upvalues.push(id);
            }
        }
        Some(id)
    }

    fn variable(&mut self, name: String) -> Expr {
        if let Some(id) = self.lookup(&name) {
            return Expr::Local(id);
        }
        let key = name.chars().map(|c| c as u8).collect();
        // A global is a field of _ENV, where a local has taken that name.
        match self.lookup("_ENV") {
            Some(env) if name != "_ENV" => Expr::Index(Box::new(Expr::Local(env)), Box::new(Expr::Str(key))),
            _ => Expr::Global(key),
        }
    }

    fn function(&mut self, params: Vec<String>, vararg: bool, _method: bool) -> Result<usize> {
        let index = self.functions.len();
        self.functions.push(Function { params: vec![], vararg, upvalues: vec![], body: vec![] });
        self.open.push((index, vec![]));
        let ids = params.iter().map(|p| self.declare(p)).collect();
        self.functions[index].params = ids;
        let body = self.block()?;
        self.functions[index].body = body;
        self.open.pop();
        Ok(index)
    }

    /// The rest of a function, after its name.
    fn body(&mut self, method: bool) -> Result<usize> {
        self.expect("(")?;
        let mut params = if method { vec!["self".to_string()] } else { vec![] };
        let mut vararg = false;
        while !self.accept(")") {
            if self.accept("...") {
                vararg = true;
            } else {
                params.push(self.name()?);
            }
            self.accept(",");
        }
        let f = self.function(params, vararg, method)?;
        self.expect("end")?;
        Ok(f)
    }

    fn block_ends(&self) -> bool {
        matches!(self.peek(), Tok::End | Tok::Sym("end" | "else" | "elseif" | "until"))
    }

    fn block(&mut self) -> Result<Block> {
        let mark = self.mark();
        let mut b = vec![];
        let mut last = 0;
        while !self.block_ends() {
            if self.line() != last {
                last = self.line();
                b.push(Stmt::Line(last));
            }
            self.statement(&mut b)?;
        }
        self.release(mark);
        Ok(b)
    }

    /// The statements up to the end of a line, for the short forms.
    fn rest_of_line(&mut self, line: u32) -> Result<Block> {
        let mark = self.mark();
        let mut b = vec![];
        while self.line() == line && !self.block_ends() {
            self.statement(&mut b)?;
        }
        self.release(mark);
        Ok(b)
    }

    fn statement(&mut self, b: &mut Block) -> Result<()> {
        let line = self.line();
        if self.accept(";") {
        } else if self.accept("?") {
            let args = self.list()?;
            let print = Box::new(self.variable("print".into()));
            b.push(Stmt::Call(Expr::Call(print, None, args)));
        } else if self.accept("if") {
            b.push(self.condition(line)?);
        } else if self.accept("while") {
            let bracketed = matches!(self.peek(), Tok::Sym("("));
            let c = self.expr()?;
            if self.accept("do") {
                let body = self.block()?;
                self.expect("end")?;
                b.push(Stmt::While(c, body));
            } else if bracketed && self.line() == line {
                b.push(Stmt::While(c, self.rest_of_line(line)?));
            } else {
                return self.fail("expected 'do'");
            }
        } else if self.accept("do") {
            let body = self.block()?;
            self.expect("end")?;
            b.push(Stmt::Do(body));
        } else if self.accept("repeat") {
            // The condition can use the body's locals.
            let mark = self.mark();
            let mut body = vec![];
            while !self.block_ends() {
                self.statement(&mut body)?;
            }
            self.expect("until")?;
            let c = self.expr()?;
            self.release(mark);
            b.push(Stmt::Repeat(body, c));
        } else if self.accept("for") {
            b.push(self.for_loop()?);
        } else if self.accept("local") {
            if self.accept("function") {
                let name = self.name()?;
                let id = self.declare(&name);
                let f = self.body(false)?;
                b.push(Stmt::LocalFunction(id, f));
            } else {
                let mut names = vec![self.name()?];
                while self.accept(",") {
                    names.push(self.name()?);
                }
                let values = if self.accept("=") { self.list()? } else { vec![] };
                let ids = names.iter().map(|n| self.declare(n)).collect();
                b.push(Stmt::Local(ids, values));
            }
        } else if self.accept("function") {
            let name = self.name()?;
            let mut target = self.variable(name);
            let mut method = false;
            while !method && matches!(self.peek(), Tok::Sym("." | ":")) {
                method = self.next() == Tok::Sym(":");
                let key = self.key_name()?;
                target = Expr::Index(Box::new(target), Box::new(key));
            }
            let f = self.body(method)?;
            b.push(Stmt::Assign(vec![target], vec![Expr::Function(f)]));
        } else if self.accept("return") {
            let none = self.block_ends() || matches!(self.peek(), Tok::Sym(";")) || self.line() != line;
            let values = if none { vec![] } else { self.list()? };
            self.accept(";");
            b.push(Stmt::Return(values));
        } else if self.accept("break") {
            b.push(Stmt::Break);
        } else if self.accept("goto") {
            b.push(Stmt::Goto(self.name()?));
        } else if self.accept("::") {
            let name = self.name()?;
            self.expect("::")?;
            b.push(Stmt::Label(name));
        } else {
            b.push(self.expression_statement()?);
        }
        Ok(())
    }

    fn expression_statement(&mut self) -> Result<Stmt> {
        let first = self.suffixed()?;
        if let Tok::Sym(s) = *self.peek() {
            let op = s.strip_suffix('=').filter(|o| !matches!(*o, "" | "=" | "<" | ">" | "~" | "!"));
            // `<<=` and `>>=` end in `=` as `<=` does, but are longer.
            if let Some(op) = op {
                self.next();
                return Ok(Stmt::Compound(first, op, self.expr()?));
            }
        }
        if matches!(self.peek(), Tok::Sym("=" | ",")) {
            let mut targets = vec![first];
            while self.accept(",") {
                targets.push(self.suffixed()?);
            }
            self.expect("=")?;
            return Ok(Stmt::Assign(targets, self.list()?));
        }
        if !matches!(first, Expr::Call(..)) {
            return self.fail("expected a statement");
        }
        Ok(Stmt::Call(first))
    }

    fn condition(&mut self, line: u32) -> Result<Stmt> {
        let bracketed = matches!(self.peek(), Tok::Sym("("));
        let c = self.expr()?;
        if self.accept("then") || self.accept("do") {
            let mut arms = vec![(c, self.block()?)];
            while self.accept("elseif") {
                let c = self.expr()?;
                self.expect("then")?;
                arms.push((c, self.block()?));
            }
            let other = if self.accept("else") { self.block()? } else { vec![] };
            self.expect("end")?;
            return Ok(Stmt::If(arms, other));
        }
        if !bracketed || self.line() != line {
            return self.fail("expected 'then'");
        }
        let body = self.rest_of_line(line)?;
        let other = if self.line() == line && self.accept("else") { self.rest_of_line(line)? } else { vec![] };
        Ok(Stmt::If(vec![(c, body)], other))
    }

    fn for_loop(&mut self) -> Result<Stmt> {
        let mut names = vec![self.name()?];
        let mark = self.mark();
        let s = if self.accept("=") {
            let from = self.expr()?;
            self.expect(",")?;
            let to = self.expr()?;
            let step = if self.accept(",") { Some(self.expr()?) } else { None };
            self.expect("do")?;
            let id = self.declare(&names[0]);
            Stmt::NumericFor(id, from, to, step, self.block()?)
        } else {
            while self.accept(",") {
                names.push(self.name()?);
            }
            self.expect("in")?;
            let values = self.list()?;
            self.expect("do")?;
            let ids = names.iter().map(|n| self.declare(n)).collect();
            Stmt::GenericFor(ids, values, self.block()?)
        };
        self.release(mark);
        self.expect("end")?;
        Ok(s)
    }

    fn list(&mut self) -> Result<Vec<Expr>> {
        let mut v = vec![self.expr()?];
        while self.accept(",") {
            v.push(self.expr()?);
        }
        Ok(v)
    }

    fn expr(&mut self) -> Result<Expr> {
        self.binary(1)
    }

    fn binary(&mut self, level: u8) -> Result<Expr> {
        let op = match self.peek() {
            Tok::Sym(s @ ("not" | "-" | "#" | "~" | "@" | "%" | "$")) => Some(*s),
            _ => None,
        };
        let mut left = if let Some(op) = op {
            self.next();
            Expr::Unary(op, Box::new(self.binary(UNARY_LEVEL)?))
        } else {
            let mut e = self.simple()?;
            // Binds tighter than a sign before it, and to the right.
            if self.accept("^") {
                e = Expr::Binary("^", Box::new(e), Box::new(self.binary(UNARY_LEVEL)?));
            }
            e
        };
        while let Tok::Sym(s) = *self.peek() {
            let Some(&(op, l)) = BINARY.iter().find(|b| b.0 == s) else { break };
            if l < level {
                break;
            }
            self.next();
            let right = self.binary(if op == ".." { l } else { l + 1 })?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn simple(&mut self) -> Result<Expr> {
        Ok(match self.peek().clone() {
            Tok::Num(n) => {
                self.next();
                Expr::Num(n)
            }
            Tok::Str(s) => {
                self.next();
                Expr::Str(s)
            }
            Tok::Sym("nil") => {
                self.next();
                Expr::Nil
            }
            Tok::Sym(s @ ("true" | "false")) => {
                self.next();
                Expr::Bool(s == "true")
            }
            Tok::Sym("...") => {
                if !self.functions[self.open.last().unwrap().0].vararg {
                    return self.fail("'...' outside a function that takes it");
                }
                self.next();
                Expr::Vararg
            }
            Tok::Sym("function") => {
                self.next();
                Expr::Function(self.body(false)?)
            }
            Tok::Sym("{") => self.table()?,
            _ => self.suffixed()?,
        })
    }

    fn key_name(&mut self) -> Result<Expr> {
        Ok(Expr::Str(self.name()?.chars().map(|c| c as u8).collect()))
    }

    fn suffixed(&mut self) -> Result<Expr> {
        let mut e = if self.accept("(") {
            let e = self.expr()?;
            self.expect(")")?;
            Expr::Paren(Box::new(e))
        } else {
            let name = self.name()?;
            self.variable(name)
        };
        loop {
            if self.accept(".") {
                let key = self.key_name()?;
                e = Expr::Index(Box::new(e), Box::new(key));
            } else if self.accept("[") {
                let key = self.expr()?;
                self.expect("]")?;
                e = Expr::Index(Box::new(e), Box::new(key));
            } else if self.accept(":") {
                let method = self.name()?.chars().map(|c| c as u8).collect();
                let args = self.arguments()?;
                e = Expr::Call(Box::new(e), Some(method), args);
            } else if matches!(self.peek(), Tok::Sym("(" | "{") | Tok::Str(_)) {
                let args = self.arguments()?;
                e = Expr::Call(Box::new(e), None, args);
            } else {
                return Ok(e);
            }
        }
    }

    fn arguments(&mut self) -> Result<Vec<Expr>> {
        if let Tok::Str(s) = self.peek().clone() {
            self.next();
            return Ok(vec![Expr::Str(s)]);
        }
        if matches!(self.peek(), Tok::Sym("{")) {
            return Ok(vec![self.table()?]);
        }
        self.expect("(")?;
        if self.accept(")") {
            return Ok(vec![]);
        }
        let args = self.list()?;
        self.expect(")")?;
        Ok(args)
    }

    fn table(&mut self) -> Result<Expr> {
        self.expect("{")?;
        let mut fields = vec![];
        while !self.accept("}") {
            if self.accept("[") {
                let key = self.expr()?;
                self.expect("]")?;
                self.expect("=")?;
                fields.push((Some(key), self.expr()?));
            } else if matches!(self.peek(), Tok::Name(_)) && self.tokens[self.at + 1].tok == Tok::Sym("=") {
                let key = self.key_name()?;
                self.next();
                fields.push((Some(key), self.expr()?));
            } else {
                fields.push((None, self.expr()?));
            }
            if !self.accept(",") && !self.accept(";") {
                self.expect("}")?;
                break;
            }
        }
        Ok(Expr::Table(fields))
    }
}
