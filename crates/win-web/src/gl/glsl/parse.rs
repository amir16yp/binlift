//! GLSL 1.10 and 1.20 as a tree.

use super::lex::{Placed, Token};
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, Debug)]
pub enum Type {
    Void,
    Float,
    Int,
    UInt,
    Bool,
    /// Of floats, integers or booleans.
    Vector(Box<Type>, u32),
    /// Of floats, by columns and rows.
    Matrix(u32, u32),
    /// 0 of one dimension, 1 of two, 2 a cube, 3 of three; and whether it
    /// compares depths.
    Sampler(u32, bool),
    Struct(usize),
    Array(Box<Type>, u32),
}

#[derive(Clone, Debug)]
pub enum Expression {
    Int(i32),
    UInt(u32),
    Float(f32),
    Bool(bool),
    Name(String),
    /// `-`, `!`, `~`, `++`, `--`.
    Unary(&'static str, Box<Expression>),
    /// `++` and `--` after.
    After(&'static str, Box<Expression>),
    Binary(&'static str, Box<Expression>, Box<Expression>),
    Assign(&'static str, Box<Expression>, Box<Expression>),
    Choose(Box<Expression>, Box<Expression>, Box<Expression>),
    Comma(Box<Expression>, Box<Expression>),
    Index(Box<Expression>, Box<Expression>),
    Member(Box<Expression>, String),
    Length(Box<Expression>),
    /// A function by name.
    Call(String, Vec<Expression>),
    /// A value of a type from others.
    Make(Type, Vec<Expression>),
}

#[derive(Clone, Debug)]
pub struct Variable {
    pub name: String,
    pub of: Type,
    pub initial: Option<Expression>,
}

#[derive(Clone, Debug)]
pub enum Statement {
    Declare(Vec<Variable>),
    Do(Expression),
    Block(Vec<Statement>),
    If(Expression, Box<Statement>, Option<Box<Statement>>),
    /// What comes first, the condition, the step and the body.
    For(Box<Statement>, Option<Expression>, Option<Expression>, Box<Statement>),
    While(Expression, Box<Statement>),
    DoWhile(Box<Statement>, Expression),
    Return(Option<Expression>),
    Break,
    Continue,
    Discard,
    Nothing,
    /// The labels, nothing for `default`, each with what follows it.
    Switch(Expression, Vec<(Option<Expression>, Vec<Statement>)>),
}

#[derive(Clone, Debug)]
pub struct Parameter {
    pub name: String,
    pub of: Type,
    pub reads: bool,
    pub writes: bool,
}

#[derive(Clone, Debug)]
pub struct Function {
    pub name: String,
    pub result: Type,
    pub parameters: Vec<Parameter>,
    pub body: Vec<Statement>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Plain,
    Constant,
    Uniform,
    Attribute,
    Varying,
    /// `in` and `out`, which mean what the stage makes of them.
    In,
    Out,
}

pub struct Structure {
    pub name: String,
    pub members: Vec<(String, Type)>,
}

#[derive(Default)]
pub struct Shader {
    pub structures: Vec<Structure>,
    pub globals: Vec<(Kind, Variable)>,
    pub functions: Vec<Function>,
    /// Those that are only named, where another source may have them.
    pub named: Vec<String>,
    /// Varyings that are not interpolated.
    pub flat: Vec<String>,
}

type Done<T> = Result<T, String>;

pub fn named_type(name: &str) -> Option<Type> {
    let vector = |of: Type, n: u8| Type::Vector(Box::new(of), (n - b'0') as u32);
    Some(match name.as_bytes() {
        b"void" => Type::Void,
        b"float" => Type::Float,
        b"int" => Type::Int,
        b"bool" => Type::Bool,
        b"uint" => Type::UInt,
        [b'u', b'v', b'e', b'c', n @ b'2'..=b'4'] => vector(Type::UInt, *n),
        [b'v', b'e', b'c', n @ b'2'..=b'4'] => vector(Type::Float, *n),
        [b'i', b'v', b'e', b'c', n @ b'2'..=b'4'] => vector(Type::Int, *n),
        [b'b', b'v', b'e', b'c', n @ b'2'..=b'4'] => vector(Type::Bool, *n),
        [b'm', b'a', b't', n @ b'2'..=b'4'] => Type::Matrix((n - b'0') as u32, (n - b'0') as u32),
        [b'm', b'a', b't', c @ b'2'..=b'4', b'x', r @ b'2'..=b'4'] => Type::Matrix((c - b'0') as u32, (r - b'0') as u32),
        b"sampler1D" => Type::Sampler(0, false),
        b"sampler2D" => Type::Sampler(1, false),
        b"samplerCube" => Type::Sampler(2, false),
        b"sampler3D" => Type::Sampler(3, false),
        b"sampler2DArray" => Type::Sampler(4, false),
        b"sampler2DArrayShadow" => Type::Sampler(4, true),
        b"sampler1DArray" => Type::Sampler(5, false),
        // Of whole numbers, with 8 for those with a sign and 16 without.
        b"isampler2D" => Type::Sampler(1 | 8, false),
        b"usampler2D" => Type::Sampler(1 | 16, false),
        b"isampler3D" => Type::Sampler(3 | 8, false),
        b"usampler3D" => Type::Sampler(3 | 16, false),
        b"isampler2DArray" => Type::Sampler(4 | 8, false),
        b"usampler2DArray" => Type::Sampler(4 | 16, false),
        b"sampler1DShadow" => Type::Sampler(0, true),
        b"sampler2DShadow" => Type::Sampler(1, true),
        _ => return None,
    })
}

struct Parser<'a> {
    tokens: &'a [Placed],
    at: usize,
    shader: Shader,
    /// Constant integers, for the sizes of arrays.
    constants: BTreeMap<String, i32>,
    depth: u32,
}

impl Parser<'_> {
    fn peek(&self, ahead: usize) -> &Token {
        self.tokens.get(self.at + ahead).map_or(&Token::End, |t| &t.0)
    }
    fn next(&mut self) -> Token {
        let t = self.peek(0).clone();
        self.at += 1;
        t
    }
    fn fail<T>(&self, why: &str) -> Done<T> {
        let line = self.tokens.get(self.at.min(self.tokens.len().saturating_sub(1))).map_or(0, |t| t.1);
        Err(format!("0:{line}: {why}"))
    }
    fn is(&self, mark: &str) -> bool {
        matches!(self.peek(0), Token::Mark(m) if *m == mark)
    }
    fn eat(&mut self, mark: &str) -> bool {
        let is = self.is(mark);
        self.at += is as usize;
        is
    }
    fn expect(&mut self, mark: &str) -> Done<()> {
        if self.eat(mark) {
            Ok(())
        } else {
            self.fail(&format!("there should be a '{mark}'"))
        }
    }
    fn word(&mut self, word: &str) -> bool {
        let is = matches!(self.peek(0), Token::Name(n) if n == word);
        self.at += is as usize;
        is
    }
    fn name(&mut self) -> Done<String> {
        match self.next() {
            Token::Name(n) => Ok(n),
            _ => {
                self.at -= 1;
                self.fail("there should be a name")
            }
        }
    }
    fn structure(&self, name: &str) -> Option<usize> {
        self.shader.structures.iter().position(|s| s.name == name)
    }
    fn type_of(&self, name: &str) -> Option<Type> {
        named_type(name).or_else(|| self.structure(name).map(Type::Struct))
    }

    /// A type, which may declare a structure.
    fn a_type(&mut self) -> Done<Type> {
        while self.word("highp") || self.word("mediump") || self.word("lowp") {}
        let of = if self.word("struct") {
            let name = if let Token::Name(_) = self.peek(0) { self.name()? } else { String::new() };
            self.expect("{")?;
            let mut members = Vec::new();
            while !self.eat("}") {
                let base = self.a_type()?;
                loop {
                    let member = self.name()?;
                    let of = self.sized(base.clone())?;
                    members.push((member, of));
                    if !self.eat(",") {
                        break;
                    }
                }
                self.expect(";")?;
            }
            self.shader.structures.push(Structure { name, members });
            Type::Struct(self.shader.structures.len() - 1)
        } else {
            let name = self.name()?;
            match self.type_of(&name) {
                Some(t) => t,
                None => {
                    self.at -= 1;
                    return self.fail(&format!("'{name}' is no type"));
                }
            }
        };
        // An array of it, as 1.20 also writes it.
        self.sized(of)
    }

    /// `of`, or an array of it if brackets follow.
    fn sized(&mut self, of: Type) -> Done<Type> {
        if !self.eat("[") {
            return Ok(of);
        }
        if self.eat("]") {
            // As large as what it starts with.
            return Ok(Type::Array(Box::new(of), 0));
        }
        let size = self.expression()?;
        let size = self.constant(&size).filter(|v| (1..=4096).contains(v));
        let Some(size) = size else { return self.fail("the size of an array should be a constant") };
        self.expect("]")?;
        Ok(Type::Array(Box::new(of), size as u32))
    }

    fn constant(&self, e: &Expression) -> Option<i32> {
        Some(match e {
            Expression::Int(v) => *v,
            Expression::Name(n) => *self.constants.get(n)?,
            Expression::Unary("-", a) => self.constant(a)?.wrapping_neg(),
            Expression::Binary(op, a, b) => {
                let (a, b) = (self.constant(a)?, self.constant(b)?);
                match *op {
                    "+" => a.wrapping_add(b),
                    "-" => a.wrapping_sub(b),
                    "*" => a.wrapping_mul(b),
                    "/" => a.checked_div(b)?,
                    _ => return None,
                }
            }
            _ => return None,
        })
    }

    fn primary(&mut self) -> Done<Expression> {
        Ok(match self.next() {
            Token::Int(v) => Expression::Int(v),
            Token::UInt(v) => Expression::UInt(v),
            Token::Float(v) => Expression::Float(v),
            Token::Mark("(") => {
                let e = self.expression()?;
                self.expect(")")?;
                e
            }
            Token::Name(n) if n == "true" || n == "false" => Expression::Bool(n == "true"),
            Token::Name(n) => {
                if let Some(mut of) = self.type_of(&n) {
                    of = self.sized(of)?;
                    let arguments = self.arguments()?;
                    if let Type::Array(e, 0) = of {
                        of = Type::Array(e, arguments.len() as u32);
                    }
                    Expression::Make(of, arguments)
                } else if self.is("(") {
                    Expression::Call(n, self.arguments()?)
                } else {
                    Expression::Name(n)
                }
            }
            _ => {
                self.at -= 1;
                return self.fail("there should be an expression");
            }
        })
    }

    fn arguments(&mut self) -> Done<Vec<Expression>> {
        self.expect("(")?;
        let mut all = Vec::new();
        if self.word("void") || self.is(")") {
            self.expect(")")?;
            return Ok(all);
        }
        loop {
            all.push(self.assignment()?);
            if !self.eat(",") {
                break;
            }
        }
        self.expect(")")?;
        Ok(all)
    }

    fn postfix(&mut self) -> Done<Expression> {
        let mut e = self.primary()?;
        loop {
            if self.eat("[") {
                let i = self.expression()?;
                self.expect("]")?;
                e = Expression::Index(Box::new(e), Box::new(i));
            } else if self.eat(".") {
                let member = self.name()?;
                if member == "length" && self.eat("(") {
                    self.expect(")")?;
                    e = Expression::Length(Box::new(e));
                } else {
                    e = Expression::Member(Box::new(e), member);
                }
            } else if self.eat("++") {
                e = Expression::After("++", Box::new(e));
            } else if self.eat("--") {
                e = Expression::After("--", Box::new(e));
            } else {
                return Ok(e);
            }
        }
    }

    fn unary(&mut self) -> Done<Expression> {
        for op in ["++", "--", "-", "+", "!", "~"] {
            if self.eat(op) {
                self.deeper()?;
                let e = self.unary()?;
                self.depth -= 1;
                return Ok(if op == "+" { e } else { Expression::Unary(op, Box::new(e)) });
            }
        }
        self.postfix()
    }

    fn deeper(&mut self) -> Done<()> {
        self.depth += 1;
        if self.depth > 200 {
            return self.fail("this is nested too deeply");
        }
        Ok(())
    }

    fn binary(&mut self, least: u8) -> Done<Expression> {
        let mut left = self.unary()?;
        while let Token::Mark(m) = *self.peek(0) {
            let binds = match m {
                "||" => 1,
                "^^" => 2,
                "&&" => 3,
                "|" => 4,
                "^" => 5,
                "&" => 6,
                "==" | "!=" => 7,
                "<" | ">" | "<=" | ">=" => 8,
                "<<" | ">>" => 9,
                "+" | "-" => 10,
                "*" | "/" | "%" => 11,
                _ => break,
            };
            if binds <= least {
                break;
            }
            self.at += 1;
            let right = self.binary(binds)?;
            left = Expression::Binary(m, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn assignment(&mut self) -> Done<Expression> {
        self.deeper()?;
        let mut e = self.binary(0)?;
        if self.eat("?") {
            let yes = self.expression()?;
            self.expect(":")?;
            let no = self.assignment()?;
            e = Expression::Choose(Box::new(e), Box::new(yes), Box::new(no));
        }
        for op in ["=", "+=", "-=", "*=", "/=", "%=", "<<=", ">>=", "&=", "|=", "^="] {
            if self.eat(op) {
                let value = self.assignment()?;
                e = Expression::Assign(op, Box::new(e), Box::new(value));
                break;
            }
        }
        self.depth -= 1;
        Ok(e)
    }

    fn expression(&mut self) -> Done<Expression> {
        let mut e = self.assignment()?;
        while self.eat(",") {
            e = Expression::Comma(Box::new(e), Box::new(self.assignment()?));
        }
        Ok(e)
    }

    /// Whether a declaration begins here.
    fn declares(&self) -> bool {
        let Token::Name(n) = self.peek(0) else { return false };
        match n.as_str() {
            "const" | "struct" | "highp" | "mediump" | "lowp" => true,
            // A type that a value is made of begins an expression.
            _ => self.type_of(n).is_some() && !matches!(self.peek(1), Token::Mark("(")),
        }
    }

    /// The names of a declaration after its type, up to the semicolon.
    fn variables(&mut self, base: Type, constant: bool) -> Done<Vec<Variable>> {
        let mut all = Vec::new();
        if self.eat(";") {
            return Ok(all);
        }
        loop {
            let name = self.name()?;
            let mut of = self.sized(base.clone())?;
            let initial = if self.eat("=") { Some(self.assignment()?) } else { None };
            if let (Type::Array(e, 0), Some(Expression::Make(Type::Array(_, n), _))) = (&of, &initial) {
                of = Type::Array(e.clone(), *n);
            }
            if constant {
                if let Some(v) = initial.as_ref().and_then(|e| self.constant(e)) {
                    self.constants.insert(name.clone(), v);
                }
            } else {
                self.constants.remove(&name);
            }
            all.push(Variable { name, of, initial });
            if !self.eat(",") {
                break;
            }
        }
        self.expect(";")?;
        Ok(all)
    }

    fn block(&mut self) -> Done<Vec<Statement>> {
        let mut all = Vec::new();
        while !self.eat("}") {
            all.push(self.statement()?);
        }
        Ok(all)
    }

    fn statement(&mut self) -> Done<Statement> {
        self.deeper()?;
        let s = self.statement_inside()?;
        self.depth -= 1;
        Ok(s)
    }

    fn statement_inside(&mut self) -> Done<Statement> {
        if self.eat("{") {
            return Ok(Statement::Block(self.block()?));
        }
        if self.eat(";") {
            return Ok(Statement::Nothing);
        }
        if self.word("if") {
            self.expect("(")?;
            let c = self.expression()?;
            self.expect(")")?;
            let yes = Box::new(self.statement()?);
            let no = if self.word("else") { Some(Box::new(self.statement()?)) } else { None };
            return Ok(Statement::If(c, yes, no));
        }
        if self.word("switch") {
            self.expect("(")?;
            let of = self.expression()?;
            self.expect(")")?;
            self.expect("{")?;
            let mut all: Vec<(Option<Expression>, Vec<Statement>)> = Vec::new();
            while !self.eat("}") {
                if self.word("case") {
                    let label = self.expression()?;
                    self.expect(":")?;
                    all.push((Some(label), Vec::new()));
                } else if self.word("default") {
                    self.expect(":")?;
                    all.push((None, Vec::new()));
                } else {
                    let s = self.statement()?;
                    match all.last_mut() {
                        Some(part) => part.1.push(s),
                        None => return self.fail("there should be a 'case'"),
                    }
                }
            }
            return Ok(Statement::Switch(of, all));
        }
        if self.word("for") {
            self.expect("(")?;
            let first = self.statement()?;
            let c = if self.is(";") { None } else { Some(self.expression()?) };
            self.expect(";")?;
            let step = if self.is(")") { None } else { Some(self.expression()?) };
            self.expect(")")?;
            let body = self.statement()?;
            return Ok(Statement::For(Box::new(first), c, step, Box::new(body)));
        }
        if self.word("while") {
            self.expect("(")?;
            let c = self.expression()?;
            self.expect(")")?;
            return Ok(Statement::While(c, Box::new(self.statement()?)));
        }
        if self.word("do") {
            let body = self.statement()?;
            if !self.word("while") {
                return self.fail("there should be a 'while'");
            }
            self.expect("(")?;
            let c = self.expression()?;
            self.expect(")")?;
            self.expect(";")?;
            return Ok(Statement::DoWhile(Box::new(body), c));
        }
        let simple = if self.word("return") {
            Statement::Return(if self.is(";") { None } else { Some(self.expression()?) })
        } else if self.word("break") {
            Statement::Break
        } else if self.word("continue") {
            Statement::Continue
        } else if self.word("discard") {
            Statement::Discard
        } else if self.declares() {
            let constant = self.word("const");
            let base = self.a_type()?;
            return Ok(Statement::Declare(self.variables(base, constant)?));
        } else {
            Statement::Do(self.expression()?)
        };
        self.expect(";")?;
        Ok(simple)
    }

    fn outside(&mut self) -> Done<()> {
        if self.eat(";") {
            return Ok(());
        }
        if self.word("precision") {
            while !self.eat(";") && *self.peek(0) != Token::End {
                self.at += 1;
            }
            return Ok(());
        }
        let mut kind = Kind::Plain;
        let mut flat = false;
        loop {
            if self.word("const") {
                kind = Kind::Constant;
            } else if self.word("uniform") {
                kind = Kind::Uniform;
            } else if self.word("attribute") {
                kind = Kind::Attribute;
            } else if self.word("varying") {
                kind = Kind::Varying;
            } else if self.word("in") {
                kind = Kind::In;
            } else if self.word("out") {
                kind = Kind::Out;
            } else if self.word("flat") {
                flat = true;
            } else if !(self.word("invariant") || self.word("centroid") || self.word("smooth") || self.word("noperspective")) {
                break;
            }
        }
        // `invariant gl_Position;` says nothing here.
        if matches!(self.peek(0), Token::Name(n) if n.starts_with("gl_") && self.structure(n).is_none()) {
            while !self.eat(";") && *self.peek(0) != Token::End {
                self.at += 1;
            }
            return Ok(());
        }
        let of = self.a_type()?;
        if matches!(self.peek(1), Token::Mark("(")) {
            let name = self.name()?;
            self.expect("(")?;
            let mut parameters = Vec::new();
            if !(self.word("void") || self.is(")")) {
                loop {
                    let (mut reads, mut writes) = (true, false);
                    loop {
                        if self.word("out") {
                            (reads, writes) = (false, true);
                        } else if self.word("inout") {
                            writes = true;
                        } else if !(self.word("in") || self.word("const")) {
                            break;
                        }
                    }
                    let of = self.a_type()?;
                    let name = if let Token::Name(_) = self.peek(0) { self.name()? } else { String::new() };
                    let of = self.sized(of)?;
                    self.constants.remove(&name);
                    parameters.push(Parameter { name, of, reads, writes });
                    if !self.eat(",") {
                        break;
                    }
                }
            }
            self.expect(")")?;
            // A function that is only named here comes later.
            if self.eat(";") {
                self.shader.named.push(name);
                return Ok(());
            }
            self.expect("{")?;
            let body = self.block()?;
            self.shader.functions.push(Function { name, result: of, parameters, body });
            return Ok(());
        }
        let all = self.variables(of, kind == Kind::Constant)?;
        for v in all {
            if flat {
                self.shader.flat.push(v.name.clone());
            }
            // Sources that are compiled apart declare what they share again.
            match self.shader.globals.iter_mut().find(|g| g.1.name == v.name) {
                Some(old) if old.1.initial.is_none() => *old = (kind, v),
                Some(_) => {}
                None => self.shader.globals.push((kind, v)),
            }
        }
        Ok(())
    }
}

pub fn parse(tokens: &[Placed]) -> Done<Shader> {
    let constants = [("gl_MaxTextureCoords", 8), ("gl_MaxTextureUnits", 4), ("gl_MaxLights", 8), ("gl_MaxClipPlanes", 6), ("gl_MaxDrawBuffers", 8)];
    let constants = constants.into_iter().map(|(n, v)| (n.to_string(), v)).collect();
    let mut p = Parser { tokens, at: 0, shader: Shader::default(), constants, depth: 0 };
    while *p.peek(0) != Token::End {
        p.outside()?;
    }
    Ok(p.shader)
}
