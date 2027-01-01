//! One stage of GLSL as WGSL. What is global is kept in private variables of
//! the module, uniforms in registers of four numbers, and textures are read by
//! functions whose numbers are filled in when it is known which units they are.

use super::parse::{Expression as E, Function, Kind, Shader, Statement as S, Type};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

type Done<T> = Result<T, String>;

/// A value that has been worked out, or where it can be found.
#[derive(Clone)]
enum Value {
    Code(String),
    /// Registers of a uniform: the first, and what is added while running.
    Uniform(u32, String),
    /// Samplers, from the first of these.
    Samplers(u32),
}

#[derive(Clone)]
struct Typed {
    value: Value,
    of: Type,
    /// Whether it can be assigned to.
    place: bool,
    /// Parts of a vector that are meant, when more than one of them.
    parts: Option<(String, Type)>,
}

#[derive(Clone, Debug)]
pub struct Uniform {
    pub name: String,
    pub of: Type,
    /// The first register, or the first sampler.
    pub at: u32,
}

#[derive(Default)]
pub struct Stage {
    /// Structures, variables and functions of the module.
    pub head: String,
    /// What gives the globals their first values.
    pub init: String,
    pub uniforms: Vec<Uniform>,
    pub registers: u32,
    /// The kind of each sampler, and whether it compares depths.
    pub samplers: Vec<(u32, bool)>,
    /// Those that are read, and how: "", "b" with a bias or "l" at a level.
    pub sampled: BTreeSet<(u32, &'static str)>,
    /// Attributes and varyings of the program's own, by name.
    pub attributes: Vec<(String, Type)>,
    pub varyings: Vec<(String, Type)>,
    /// The built-in variables that are named.
    pub builtins: BTreeSet<String>,
    /// Which of `gl_TexCoord` are named, a bit each.
    pub coordinates: u32,
    pub prefix: &'static str,
    /// What fragments give, besides the built-in colors, and what is flat.
    pub outputs: Vec<(String, Type)>,
    pub flat: Vec<String>,
    /// The WGSL names of the globals, but for uniforms.
    pub globals: BTreeMap<String, String>,
}

struct Compiler<'a> {
    shader: &'a Shader,
    pixel: bool,
    out: Stage,
    /// The names that are known, the globals first.
    scopes: Vec<BTreeMap<String, Typed>>,
    /// Functions that are written already, with their names in WGSL, and
    /// those that are being written.
    written: BTreeMap<String, String>,
    writing: Vec<usize>,
    /// Of the function that is being written: what it returns, and what it
    /// copies out before it does.
    result: Type,
    leaving: String,
    structures: BTreeSet<usize>,
    names: u32,
    /// The loops and switches around, and of a switch whether it goes on.
    around: Vec<Option<String>>,
}

const BUILTIN_STATE: &str = "gl_";

fn scalar(of: &Type) -> &Type {
    match of {
        Type::Vector(s, _) => s,
        Type::Matrix(..) => &Type::Float,
        other => other,
    }
}
fn count(of: &Type) -> u32 {
    match of {
        Type::Vector(_, n) => *n,
        Type::Matrix(c, r) => c * r,
        _ => 1,
    }
}
fn vector(s: &Type, n: u32) -> Type {
    if n == 1 {
        s.clone()
    } else {
        Type::Vector(Box::new(s.clone()), n)
    }
}
fn float(v: f32) -> String {
    if v.is_finite() {
        format!("{v:?}f")
    } else {
        "3.4e38f".into()
    }
}
fn integer(v: i32) -> String {
    match v {
        i32::MIN => "i32(-2147483647 - 1)".into(),
        v if v < 0 => format!("({v}i)"),
        v => format!("{v}i"),
    }
}
/// Whether text is a name or a part of one, which can be written again.
fn simple(code: &str) -> bool {
    code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.')
}
fn numeric(of: &Type) -> bool {
    matches!(scalar(of), Type::Float | Type::Int | Type::UInt) && !matches!(of, Type::Struct(_) | Type::Array(..))
}

impl<'a> Compiler<'a> {
    fn fresh(&mut self, base: &str) -> String {
        self.names += 1;
        format!("{}{base}_{}", self.out.prefix, self.names)
    }

    fn wgsl(&mut self, of: &Type) -> String {
        match of {
            Type::Float => "f32".into(),
            Type::Int => "i32".into(),
            Type::UInt => "u32".into(),
            Type::Bool => "bool".into(),
            Type::Vector(s, n) => format!("vec{n}<{}>", self.wgsl(s)),
            Type::Matrix(c, r) => format!("mat{c}x{r}<f32>"),
            Type::Struct(i) => self.structure(*i),
            Type::Array(e, n) => format!("array<{}, {n}>", self.wgsl(e)),
            Type::Void | Type::Sampler(..) => "f32".into(),
        }
    }

    fn structure(&mut self, i: usize) -> String {
        let name = format!("{}S{i}", self.out.prefix);
        if self.structures.insert(i) {
            let shader = self.shader;
            let members: Vec<String> =
                shader.structures[i].members.iter().map(|(m, of)| format!("m_{m}: {}", self.wgsl(of))).collect();
            let _ = writeln!(self.out.head, "struct {name} {{ {} }}", members.join(", "));
        }
        name
    }

    /// How many registers a uniform takes, and samplers, which it adds.
    fn size(&self, of: &Type) -> u32 {
        match of {
            Type::Matrix(c, _) => *c,
            Type::Struct(i) => self.shader.structures[*i].members.iter().map(|m| self.size(&m.1)).sum(),
            Type::Array(e, n) => n * self.size(e),
            Type::Sampler(..) => 0,
            _ => 1,
        }
    }

    fn register(&self, base: u32, added: &str, plus: u32) -> String {
        let file = if self.pixel { "pc" } else { "vc" };
        let most = if self.pixel { 223 } else { 255 };
        if added.is_empty() {
            format!("{file}.f[{}]", (base + plus).min(most))
        } else {
            format!("{file}.f[clamp({}{added}, 0, {most})]", base + plus)
        }
    }

    /// The code that reads a uniform.
    fn load(&mut self, of: &Type, base: u32, added: &str) -> String {
        let r = self.register(base, added, 0);
        match of {
            Type::Float => format!("{r}.x"),
            // Whole numbers are in the registers as their bits.
            Type::Int => format!("bitcast<i32>({r}.x)"),
            Type::UInt => format!("bitcast<u32>({r}.x)"),
            Type::Bool => format!("({r}.x != 0.0)"),
            Type::Vector(s, n) => {
                let parts = &"xyzw"[..*n as usize];
                match **s {
                    Type::Float => format!("{r}.{parts}"),
                    Type::Int => format!("bitcast<vec{n}<i32>>({r}.{parts})"),
                    Type::UInt => format!("bitcast<vec{n}<u32>>({r}.{parts})"),
                    _ => format!("({r}.{parts} != vec{n}<f32>())"),
                }
            }
            Type::Matrix(c, rows) => {
                let parts = &"xyzw"[..*rows as usize];
                let columns: Vec<String> = (0..*c).map(|i| format!("{}.{parts}", self.register(base, added, i))).collect();
                format!("mat{c}x{rows}<f32>({})", columns.join(", "))
            }
            Type::Array(e, n) => {
                let step = self.size(e);
                let all: Vec<String> = (0..*n).map(|i| self.load(e, base + i * step, added)).collect();
                format!("{}({})", self.wgsl(of), all.join(", "))
            }
            Type::Struct(i) => {
                let shader = self.shader;
                let mut at = base;
                let mut all = Vec::new();
                for (_, member) in &shader.structures[*i].members {
                    all.push(self.load(member, at, added));
                    at += self.size(member);
                }
                format!("{}({})", self.wgsl(of), all.join(", "))
            }
            Type::Void | Type::Sampler(..) => "0.0".into(),
        }
    }

    fn code(&mut self, v: &Typed) -> Done<String> {
        if let Some((parts, _)) = &v.parts {
            let base = match &v.value {
                Value::Code(c) => c.clone(),
                _ => return Err("parts of what has none".into()),
            };
            return Ok(format!("{base}.{parts}"));
        }
        Ok(match &v.value {
            Value::Code(c) => c.clone(),
            Value::Uniform(base, added) => self.load(&v.of, *base, added),
            Value::Samplers(_) => return Err("a sampler is no value".into()),
        })
    }

    fn value(of: Type, code: String) -> Typed {
        Typed { value: Value::Code(code), of, place: false, parts: None }
    }

    /// Keep a value in a variable of its own, if writing it twice would work it
    /// out twice.
    fn kept(&mut self, code: String, out: &mut String) -> String {
        if simple(&code) {
            return code;
        }
        let name = self.fresh("t");
        let _ = writeln!(out, "let {name} = {code};");
        name
    }

    /// `v` as a value of `to`, where only the numbers are of another type.
    fn convert(&mut self, v: &Typed, to: &Type, out: &mut String) -> Done<String> {
        let code = self.code(v)?;
        if v.of == *to {
            return Ok(code);
        }
        let (from, into) = (scalar(&v.of).clone(), scalar(to).clone());
        if count(&v.of) != count(to) || matches!(to, Type::Struct(_) | Type::Array(..) | Type::Matrix(..)) {
            return Err("types that do not go together".into());
        }
        if from == into {
            return Ok(code);
        }
        let _ = out;
        let name = self.wgsl(to);
        Ok(if into == Type::Bool { format!("({code} != {}())", self.wgsl(&v.of)) } else { format!("{name}({code})") })
    }

    /// The numbers of a value, one by one.
    fn numbers(&mut self, v: &Typed, out: &mut String) -> Done<Vec<(String, Type)>> {
        let code = self.code(v)?;
        Ok(match &v.of {
            Type::Vector(s, n) => {
                let code = self.kept(code, out);
                (0..*n).map(|i| (format!("{code}.{}", &"xyzw"[i as usize..=i as usize]), (**s).clone())).collect()
            }
            Type::Matrix(c, r) => {
                let code = self.kept(code, out);
                (0..c * r).map(|i| (format!("{code}[{}].{}", i / r, &"xyzw"[(i % r) as usize..=(i % r) as usize]), Type::Float)).collect()
            }
            Type::Float | Type::Int | Type::UInt | Type::Bool => vec![(code, v.of.clone())],
            _ => return Err("this takes numbers".into()),
        })
    }

    fn number(&mut self, (code, from): &(String, Type), to: &Type) -> String {
        if from == to {
            code.clone()
        } else if *to == Type::Bool {
            format!("({code} != {}())", self.wgsl(from))
        } else {
            format!("{}({code})", self.wgsl(to))
        }
    }

    fn make(&mut self, of: &Type, arguments: &[Typed], out: &mut String) -> Done<String> {
        let name = self.wgsl(of);
        match of {
            Type::Struct(i) => {
                let members = &self.shader.structures[*i].members;
                if members.len() != arguments.len() {
                    return Err("a structure takes as many values as it has members".into());
                }
                let mut all = Vec::new();
                for (v, (_, to)) in arguments.iter().zip(members) {
                    all.push(if v.of == *to { self.code(v)? } else { self.convert(v, to, out)? });
                }
                Ok(format!("{name}({})", all.join(", ")))
            }
            Type::Array(e, n) => {
                if *n as usize != arguments.len() {
                    return Err("an array takes as many values as it is long".into());
                }
                let mut all = Vec::new();
                for v in arguments {
                    all.push(if v.of == **e { self.code(v)? } else { self.convert(v, e, out)? });
                }
                Ok(format!("{name}({})", all.join(", ")))
            }
            Type::Float | Type::Int | Type::UInt | Type::Bool => {
                let first = arguments.first().ok_or("a value is made of something")?;
                let n = self.numbers(first, out)?;
                Ok(self.number(&n[0], of))
            }
            Type::Vector(s, n) => {
                if let [one] = arguments {
                    if count(&one.of) == 1 {
                        let code = self.convert(one, s, out)?;
                        return Ok(format!("{name}({code})"));
                    }
                    if matches!(one.of, Type::Vector(..)) && count(&one.of) >= *n {
                        let code = self.code(one)?;
                        let cut = if count(&one.of) > *n { format!("({code}).{}", &"xyzw"[..*n as usize]) } else { code };
                        return Ok(if scalar(&one.of) == &**s {
                            cut
                        } else if **s == Type::Bool {
                            let from = self.wgsl(&vector(scalar(&one.of), *n));
                            format!("({cut} != {from}())")
                        } else {
                            format!("{name}({cut})")
                        });
                    }
                }
                let mut all = Vec::new();
                for v in arguments {
                    for number in self.numbers(v, out)? {
                        all.push(self.number(&number, s));
                    }
                }
                if all.len() < *n as usize {
                    return Err("too few numbers for a vector".into());
                }
                all.truncate(*n as usize);
                Ok(format!("{name}({})", all.join(", ")))
            }
            Type::Matrix(c, r) => {
                let all: Vec<String> = match arguments {
                    [one] if count(&one.of) == 1 => {
                        let v = self.convert(one, &Type::Float, out)?;
                        let v = self.kept(v, out);
                        (0..c * r).map(|i| if i / r == i % r { v.clone() } else { "0.0f".into() }).collect()
                    }
                    [one] if matches!(one.of, Type::Matrix(..)) => {
                        let Type::Matrix(from_c, from_r) = one.of else { unreachable!() };
                        let v = self.code(one)?;
                        let v = self.kept(v, out);
                        (0..c * r)
                            .map(|i| {
                                let (x, y) = (i / r, i % r);
                                if x < from_c && y < from_r {
                                    format!("{v}[{x}].{}", &"xyzw"[y as usize..=y as usize])
                                } else {
                                    format!("{}.0f", (x == y) as u8)
                                }
                            })
                            .collect()
                    }
                    _ => {
                        let mut all = Vec::new();
                        for v in arguments {
                            for number in self.numbers(v, out)? {
                                all.push(self.number(&number, &Type::Float));
                            }
                        }
                        if all.len() < (c * r) as usize {
                            return Err("too few numbers for a matrix".into());
                        }
                        all.truncate((c * r) as usize);
                        all
                    }
                };
                Ok(format!("{name}({})", all.join(", ")))
            }
            Type::Void | Type::Sampler(..) => Err("no value of this type can be made".into()),
        }
    }

    /// `a op b`, with the numbers of one brought to those of the other.
    fn binary(&mut self, op: &str, a: Typed, b: Typed, out: &mut String) -> Done<Typed> {
        if op == "==" || op == "!=" {
            let (a, b) = self.alike(a, b, out)?;
            let (x, y) = (self.code(&a)?, self.code(&b)?);
            let same = self.same(&a.of, x, y, out);
            return Ok(Self::value(Type::Bool, if op == "==" { same } else { format!("!({same})") }));
        }
        if matches!(op, "&&" | "||" | "^^") {
            let (x, y) = (self.code(&a)?, self.code(&b)?);
            let op = if op == "^^" { "!=" } else { op };
            return Ok(Self::value(Type::Bool, format!("({x} {op} {y})")));
        }
        if !numeric(&a.of) || !numeric(&b.of) {
            return Err(format!("'{op}' takes numbers"));
        }
        let (mut a, mut b) = (a, b);
        if matches!(op, "<<" | ">>" | "&" | "|" | "^") {
            if *scalar(&a.of) == Type::Float || *scalar(&b.of) == Type::Float {
                return Err(format!("'{op}' takes whole numbers"));
            }
            let shift = matches!(op, "<<" | ">>");
            if !shift && scalar(&a.of) != scalar(&b.of) {
                return Err(format!("'{op}' takes numbers of one type"));
            }
            let (n, m) = (count(&a.of), count(&b.of));
            let wide = n.max(m);
            let mut x = self.code(&a)?;
            let mut y = self.code(&b)?;
            if n < wide {
                let ty = self.wgsl(&vector(scalar(&a.of), wide));
                x = format!("{ty}({x})");
            }
            let right = if shift { Type::UInt } else { scalar(&b.of).clone() };
            if m < wide || shift {
                let ty = self.wgsl(&vector(&right, wide));
                y = format!("{ty}({y})");
            }
            let of = vector(scalar(&a.of), wide);
            return Ok(Self::value(of, format!("({x} {op} {y})")));
        }
        if scalar(&a.of) != scalar(&b.of) {
            let (whole, other) = if *scalar(&a.of) == Type::Int { (&mut a, &b) } else { (&mut b, &a) };
            if *scalar(&other.of) != Type::Float {
                return Err(format!("'{op}' takes numbers of one type"));
            }
            let to = vector(&Type::Float, count(&whole.of));
            let code = self.convert(whole, &to, out)?;
            *whole = Self::value(to, code);
        }
        if matches!(op, "<" | ">" | "<=" | ">=") {
            let (x, y) = (self.code(&a)?, self.code(&b)?);
            return Ok(Self::value(Type::Bool, format!("({x} {op} {y})")));
        }
        let (x, y) = (self.code(&a)?, self.code(&b)?);
        let of = match (&a.of, &b.of, op) {
            (Type::Matrix(c, r), Type::Vector(_, n), "*") if c == n => vector(&Type::Float, *r),
            (Type::Vector(_, n), Type::Matrix(c, r), "*") if r == n => vector(&Type::Float, *c),
            (Type::Matrix(c, r), Type::Matrix(c2, r2), "*") if c == r2 => Type::Matrix(*c2, *r),
            (Type::Matrix(..), Type::Float, "*") => a.of.clone(),
            (Type::Float, Type::Matrix(..), "*") => b.of.clone(),
            (Type::Matrix(..), Type::Float, "/") => return Ok(Self::value(a.of.clone(), format!("({x} * (1.0f / {y}))"))),
            // By parts, which WGSL does not do to all of them.
            (Type::Matrix(c, r), _, _) | (_, Type::Matrix(c, r), _) => {
                let of = Type::Matrix(*c, *r);
                if matches!(op, "+" | "-") && a.of == b.of {
                    of
                } else {
                    let (x, y) = (self.kept(x, out), self.kept(y, out));
                    let column = |v: &str, t: &Type, i: u32| {
                        if matches!(t, Type::Matrix(..)) {
                            format!("{v}[{i}]")
                        } else {
                            format!("vec{r}<f32>({v})")
                        }
                    };
                    let all: Vec<String> = (0..*c).map(|i| format!("{} {op} {}", column(&x, &a.of, i), column(&y, &b.of, i))).collect();
                    let name = self.wgsl(&of);
                    return Ok(Self::value(of, format!("{name}({})", all.join(", "))));
                }
            }
            (Type::Vector(_, n), Type::Vector(_, m), _) if n != m => return Err(format!("'{op}' takes vectors of one size")),
            (Type::Vector(..), _, _) => a.of.clone(),
            _ => b.of.clone(),
        };
        Ok(Self::value(of, format!("({x} {op} {y})")))
    }

    /// Both of one type, if only their numbers differ.
    fn alike(&mut self, a: Typed, b: Typed, out: &mut String) -> Done<(Typed, Typed)> {
        if a.of == b.of {
            return Ok((a, b));
        }
        if *scalar(&a.of) == Type::Int {
            let to = b.of.clone();
            let code = self.convert(&a, &to, out)?;
            Ok((Self::value(to, code), b))
        } else {
            let to = a.of.clone();
            let code = self.convert(&b, &to, out)?;
            Ok((a, Self::value(to, code)))
        }
    }

    /// Whether two values of a type are the same in every part.
    fn same(&mut self, of: &Type, x: String, y: String, out: &mut String) -> String {
        match of {
            Type::Vector(..) => format!("all({x} == {y})"),
            Type::Matrix(c, _) => {
                let (x, y) = (self.kept(x, out), self.kept(y, out));
                (0..*c).map(|i| format!("all({x}[{i}] == {y}[{i}])")).collect::<Vec<_>>().join(" && ")
            }
            Type::Struct(i) => {
                let (x, y) = (self.kept(x, out), self.kept(y, out));
                let shader = self.shader;
                let all: Vec<String> = shader.structures[*i]
                    .members
                    .iter()
                    .map(|(m, of)| format!("({})", self.same(of, format!("{x}.m_{m}"), format!("{y}.m_{m}"), out)))
                    .collect();
                all.join(" && ")
            }
            Type::Array(e, n) => {
                let (x, y) = (self.kept(x, out), self.kept(y, out));
                let all: Vec<String> = (0..*n).map(|i| format!("({})", self.same(e, format!("{x}[{i}]"), format!("{y}[{i}]"), out))).collect();
                all.join(" && ")
            }
            _ => format!("({x} == {y})"),
        }
    }

    /// Put a value into a place.
    fn store(&mut self, to: &Typed, from: &Typed, out: &mut String) -> Done<()> {
        if !to.place {
            return Err("this cannot be assigned to".into());
        }
        let of = to.parts.as_ref().map_or(&to.of, |p| &p.1).clone();
        let code = if from.of == of { self.code(from)? } else { self.convert(from, &of, out)? };
        let Value::Code(base) = &to.value else { return Err("this cannot be assigned to".into()) };
        match &to.parts {
            None => {
                let _ = writeln!(out, "{base} = {code};");
            }
            Some((parts, _)) => {
                let name = self.fresh("t");
                let _ = writeln!(out, "let {name} = {code};");
                for (i, part) in parts.chars().enumerate() {
                    let _ = writeln!(out, "{base}.{part} = {name}.{};", &"xyzw"[i..=i]);
                }
            }
        }
        Ok(())
    }

    fn lookup(&mut self, name: &str) -> Done<Typed> {
        if let Some(v) = self.scopes.iter().rev().find_map(|s| s.get(name)) {
            return Ok(v.clone());
        }
        // Uniforms and built-ins are made when they are first named.
        let shader = self.shader;
        let found = if let Some((_, v)) = shader.globals.iter().find(|(k, v)| *k == Kind::Uniform && v.name == name) {
            self.uniform(name, &v.of)?
        } else if let Some(of) = self.builtin(name) {
            let wgsl = format!("{}{name}", self.out.prefix);
            let ty = self.wgsl(&of);
            let _ = writeln!(self.out.head, "var<private> {wgsl}: {ty};");
            self.out.builtins.insert(name.into());
            Typed { value: Value::Code(wgsl), of, place: true, parts: None }
        } else {
            return Err(format!("'{name}' is not declared"));
        };
        self.scopes[0].insert(name.into(), found.clone());
        Ok(found)
    }

    fn uniform(&mut self, name: &str, of: &Type) -> Done<Typed> {
        let mut inner = of;
        while let Type::Array(e, _) = inner {
            inner = e;
        }
        let (at, value) = if let Type::Sampler(kind, shadow) = *inner {
            let at = self.out.samplers.len() as u32;
            let n = if let Type::Array(_, n) = of { *n } else { 1 };
            self.out.samplers.extend((0..n).map(|_| (kind & 7, shadow)));
            (at, Value::Samplers(at))
        } else {
            let at = self.out.registers;
            self.out.registers += self.size(of);
            let limit = if self.pixel { 224 } else { 256 };
            if self.out.registers > limit {
                return Err(format!("more than {limit} vectors of uniforms"));
            }
            (at, Value::Uniform(at, String::new()))
        };
        self.out.uniforms.push(Uniform { name: name.into(), of: of.clone(), at });
        Ok(Typed { value, of: of.clone(), place: false, parts: None })
    }

    fn builtin(&self, name: &str) -> Option<Type> {
        let v4 = vector(&Type::Float, 4);
        let v3 = vector(&Type::Float, 3);
        let coordinates = Type::Array(Box::new(v4.clone()), 8);
        if self.pixel {
            return Some(match name {
                "gl_FragCoord" | "gl_FragColor" | "gl_Color" | "gl_SecondaryColor" => v4,
                "gl_FragData" => Type::Array(Box::new(v4), 8),
                "gl_FragDepth" | "gl_FogFragCoord" => Type::Float,
                "gl_ClipDistance" => Type::Array(Box::new(Type::Float), 8),
                "gl_FrontFacing" => Type::Bool,
                "gl_PointCoord" => vector(&Type::Float, 2),
                "gl_TexCoord" => coordinates,
                _ => return None,
            });
        }
        Some(match name {
            "gl_Vertex" | "gl_Color" | "gl_SecondaryColor" | "gl_Position" | "gl_ClipVertex" | "gl_FrontColor" | "gl_BackColor"
            | "gl_FrontSecondaryColor" | "gl_BackSecondaryColor" => v4,
            "gl_Normal" => v3,
            "gl_FogCoord" | "gl_FogFragCoord" | "gl_PointSize" => Type::Float,
            "gl_TexCoord" => coordinates,
            "gl_VertexID" => Type::Int,
            "gl_ClipDistance" => Type::Array(Box::new(Type::Float), 8),
            _ if name.strip_prefix("gl_MultiTexCoord").is_some_and(|n| n.parse::<u32>().is_ok_and(|n| n < 8)) => v4,
            _ => return None,
        })
    }

    fn expression(&mut self, e: &E, out: &mut String) -> Done<Typed> {
        Ok(match e {
            E::Int(v) => Self::value(Type::Int, integer(*v)),
            E::UInt(v) => Self::value(Type::UInt, format!("{v}u")),
            E::Float(v) => Self::value(Type::Float, float(*v)),
            E::Bool(v) => Self::value(Type::Bool, v.to_string()),
            E::Name(n) => {
                let v = self.lookup(n)?;
                if n == "gl_TexCoord" {
                    // All of them, unless an index says which, which takes this back.
                    self.out.coordinates |= 255;
                }
                v
            }
            E::Comma(a, b) => {
                self.statement(&S::Do((**a).clone()), out)?;
                self.expression(b, out)?
            }
            E::Unary(op @ ("++" | "--"), a) => {
                let op = if *op == "++" { "+=" } else { "-=" };
                self.assign(op, a, &E::Int(1), out)?
            }
            E::After(op, a) => {
                let before = self.expression(a, out)?;
                let code = self.code(&before)?;
                let name = self.fresh("t");
                let _ = writeln!(out, "let {name} = {code};");
                self.assign(if *op == "++" { "+=" } else { "-=" }, a, &E::Int(1), out)?;
                Self::value(before.parts.map_or(before.of, |p| p.1), name)
            }
            E::Unary(op, a) => {
                let v = self.expression(a, out)?;
                let v = self.plain(v)?;
                let code = self.code(&v)?;
                let of = v.of.clone();
                match (*op, &of) {
                    ("-", Type::Matrix(..)) => Self::value(of, format!("({code} * -1.0f)")),
                    _ => Self::value(of, format!("({op}({code}))")),
                }
            }
            E::Binary(op @ ("&&" | "||"), a, b) => {
                let a = self.expression(a, out)?;
                let x = self.code(&a)?;
                let mut inside = String::new();
                let b = self.expression(b, &mut inside)?;
                let y = self.code(&b)?;
                if inside.is_empty() {
                    Self::value(Type::Bool, format!("({x} {op} {y})"))
                } else {
                    // The right side only happens if it counts.
                    let name = self.fresh("t");
                    let when = if *op == "&&" { name.clone() } else { format!("!{name}") };
                    let _ = writeln!(out, "var {name} = {x};\nif {when} {{\n{inside}{name} = {y};\n}}");
                    Self::value(Type::Bool, name)
                }
            }
            E::Binary(op, a, b) => {
                let a = self.expression(a, out)?;
                let a = self.plain(a)?;
                let b = self.expression(b, out)?;
                let b = self.plain(b)?;
                self.binary(op, a, b, out)?
            }
            E::Assign(op, to, from) => self.assign(op, to, from, out)?,
            E::Choose(c, a, b) => {
                let c = self.expression(c, out)?;
                let c = self.code(&c)?;
                let (mut yes, mut no) = (String::new(), String::new());
                let a = self.expression(a, &mut yes)?;
                let b = self.expression(b, &mut no)?;
                let of = a.parts.as_ref().map_or(&a.of, |p| &p.1).clone();
                let name = self.fresh("t");
                let ty = self.wgsl(&of);
                let x = self.code(&a)?;
                let b = self.plain(b)?;
                let y = if b.of == of { self.code(&b)? } else { self.convert(&b, &of, &mut no)? };
                let _ = writeln!(out, "var {name}: {ty};\nif {c} {{\n{yes}{name} = {x};\n}} else {{\n{no}{name} = {y};\n}}");
                Self::value(of, name)
            }
            E::Index(a, i) => {
                let coordinates = matches!(&**a, E::Name(n) if n == "gl_TexCoord" && !self.scopes[1..].iter().any(|s| s.contains_key(n)));
                let a = if coordinates {
                    let v = self.lookup("gl_TexCoord")?;
                    match **i {
                        E::Int(n) => self.out.coordinates |= 1 << (n as u32).min(7),
                        _ => self.out.coordinates |= 255,
                    }
                    v
                } else {
                    self.expression(a, out)?
                };
                let i = self.expression(i, out)?;
                self.index(a, i, out)?
            }
            E::Member(a, member) => {
                let a = self.expression(a, out)?;
                self.member(a, member, out)?
            }
            E::Length(a) => {
                let a = self.expression(a, out)?;
                let n = match a.of {
                    Type::Array(_, n) | Type::Vector(_, n) | Type::Matrix(n, _) => n,
                    _ => return Err("this has no length".into()),
                };
                Self::value(Type::Int, integer(n as i32))
            }
            E::Make(of, arguments) => {
                let mut all = Vec::new();
                for a in arguments {
                    let v = self.expression(a, out)?;
                    all.push(self.plain(v)?);
                }
                let code = self.make(of, &all, out)?;
                Self::value(of.clone(), code)
            }
            E::Call(name, arguments) => self.call(name, arguments, out)?,
        })
    }

    /// Parts of a vector as the vector that they are.
    fn plain(&mut self, v: Typed) -> Done<Typed> {
        if v.parts.is_none() {
            return Ok(v);
        }
        let code = self.code(&v)?;
        Ok(Self::value(v.parts.map_or(v.of, |p| p.1), code))
    }

    fn assign(&mut self, op: &str, to: &E, from: &E, out: &mut String) -> Done<Typed> {
        let from = self.expression(from, out)?;
        let from = self.plain(from)?;
        let to = self.expression(to, out)?;
        let value = if op == "=" {
            from
        } else {
            let old = self.plain(to.clone())?;
            self.binary(&op[..op.len() - 1], old, from, out)?
        };
        self.store(&to, &value, out)?;
        Ok(to)
    }

    fn index(&mut self, a: Typed, i: Typed, out: &mut String) -> Done<Typed> {
        let a = self.plain(a)?;
        let mut at = self.convert(&i, &Type::Int, out)?;
        let constant = at.strip_suffix('i').and_then(|n| n.parse::<u32>().ok());
        let (of, long) = match &a.of {
            Type::Array(e, n) => ((**e).clone(), *n),
            Type::Vector(s, n) => ((**s).clone(), *n),
            Type::Matrix(c, r) => (vector(&Type::Float, *r), *c),
            _ => return Err("only arrays, vectors and matrices have indices".into()),
        };
        if constant.is_some_and(|c| c >= long) {
            return Err("an index is past the end".into());
        }
        let value = match &a.value {
            Value::Code(code) => {
                if constant.is_none() {
                    at = format!("clamp({at}, 0i, {}i)", long - 1);
                }
                Value::Code(format!("{code}[{at}]"))
            }
            Value::Uniform(base, added) => {
                if matches!(a.of, Type::Vector(..)) {
                    let code = self.load(&a.of, *base, added);
                    return Ok(Self::value(of, format!("{code}[{at}]")));
                }
                let step = if matches!(a.of, Type::Matrix(..)) { 1 } else { self.size(&of) };
                match constant {
                    Some(c) => Value::Uniform(base + c * step, added.clone()),
                    None => Value::Uniform(*base, format!("{added} + clamp({at}, 0i, {}i) * {step}i", long - 1)),
                }
            }
            Value::Samplers(first) => match constant {
                Some(c) => Value::Samplers(first + c),
                None => return Err("an array of samplers takes a constant index".into()),
            },
        };
        Ok(Typed { value, of, place: a.place, parts: None })
    }

    fn member(&mut self, a: Typed, member: &str, out: &mut String) -> Done<Typed> {
        match a.of.clone() {
            Type::Struct(i) => {
                let members = &self.shader.structures[i].members;
                let n = members.iter().position(|m| m.0 == member).ok_or_else(|| format!("there is no member '{member}'"))?;
                let of = members[n].1.clone();
                let value = match &a.value {
                    Value::Code(c) => Value::Code(format!("{c}.m_{member}")),
                    Value::Uniform(base, added) => {
                        let before: u32 = members[..n].iter().map(|m| self.size(&m.1)).sum();
                        Value::Uniform(base + before, added.clone())
                    }
                    Value::Samplers(_) => return Err("samplers in structures are not supported".into()),
                };
                Ok(Typed { value, of, place: a.place, parts: None })
            }
            of @ (Type::Vector(..) | Type::Float | Type::Int | Type::UInt | Type::Bool) => {
                let a = self.plain(a)?;
                let long = count(&of);
                let mut parts = String::new();
                for c in member.chars() {
                    let n = ["xyzw", "rgba", "stpq"].iter().find_map(|set| set.find(c));
                    let n = n.filter(|n| (*n as u32) < long).ok_or_else(|| format!("there is no part '{c}'"))?;
                    parts.push_str(&"xyzw"[n..=n]);
                }
                if parts.len() > 4 || parts.is_empty() {
                    return Err("a vector has up to four parts".into());
                }
                let base = self.code(&a)?;
                let s = scalar(&of).clone();
                if long == 1 {
                    // A number read as a vector of itself.
                    if parts.len() == 1 {
                        return Ok(a);
                    }
                    let of = vector(&s, parts.len() as u32);
                    let name = self.wgsl(&of);
                    return Ok(Self::value(of, format!("{name}({base})")));
                }
                let place = a.place && parts.chars().collect::<BTreeSet<_>>().len() == parts.len();
                if parts.len() == 1 {
                    return Ok(Typed { value: Value::Code(format!("{base}.{parts}")), of: s, place, parts: None });
                }
                let picked = vector(&s, parts.len() as u32);
                let base = if place { base } else { self.kept(base, out) };
                Ok(Typed { value: Value::Code(base), of, place, parts: Some((parts, picked)) })
            }
            _ => Err(format!("this has no member '{member}'")),
        }
    }

    /// Of the functions of a name, the one whose parameters take these.
    fn choose(&self, name: &str, arguments: &[Typed]) -> Option<usize> {
        let shader = self.shader;
        let fits = |f: &Function, exact: bool| {
            f.name == name
                && f.parameters.len() == arguments.len()
                && f.parameters.iter().zip(arguments).all(|(p, a)| {
                    p.of == a.of || !exact && *scalar(&a.of) == Type::Int && *scalar(&p.of) == Type::Float && count(&a.of) == count(&p.of)
                })
        };
        let all = &shader.functions;
        all.iter().position(|f| fits(f, true)).or_else(|| all.iter().position(|f| fits(f, false)))
    }

    fn call(&mut self, name: &str, arguments: &[E], out: &mut String) -> Done<Typed> {
        let mut all = Vec::new();
        for a in arguments {
            let v = self.expression(a, out)?;
            all.push(self.plain(v)?);
        }
        if self.shader.functions.iter().any(|f| f.name == name) {
            let n = self.choose(name, &all).ok_or_else(|| format!("no '{name}' takes these"))?;
            return self.own(n, arguments, all, out);
        }
        self.built_in(name, all, out)
    }

    /// A call of a function of the shader's, which is written for the samplers
    /// that it is given.
    fn own(&mut self, n: usize, expressions: &[E], arguments: Vec<Typed>, out: &mut String) -> Done<Typed> {
        let shader = self.shader;
        let f = &shader.functions[n];
        let samplers: Vec<u32> = arguments.iter().filter_map(|a| if let Value::Samplers(s) = a.value { Some(s) } else { None }).collect();
        let key = format!("{n} {samplers:?}");
        if !self.written.contains_key(&key) {
            if self.writing.contains(&n) {
                return Err(format!("'{}' calls itself", f.name));
            }
            self.writing.push(n);
            let wgsl = self.function(n, &arguments)?;
            self.writing.pop();
            self.written.insert(key.clone(), wgsl);
        }
        let wgsl = self.written[&key].clone();
        let mut given = Vec::new();
        for (p, a) in f.parameters.iter().zip(&arguments) {
            if matches!(p.of, Type::Sampler(..)) || !p.reads {
                continue;
            }
            given.push(if a.of == p.of { self.code(a)? } else { self.convert(a, &p.of, out)? });
        }
        let call = format!("{wgsl}({})", given.join(", "));
        let writes = f.parameters.iter().any(|p| p.writes);
        let result = if f.result == Type::Void {
            let _ = writeln!(out, "{call};");
            Self::value(Type::Void, String::new())
        } else if writes {
            let name = self.fresh("t");
            let _ = writeln!(out, "let {name} = {call};");
            Self::value(f.result.clone(), name)
        } else {
            Self::value(f.result.clone(), call)
        };
        for (i, p) in f.parameters.iter().enumerate().filter(|(_, p)| p.writes) {
            let to = self.expression(&expressions[i], out)?;
            let from = Self::value(p.of.clone(), format!("{wgsl}_o{i}"));
            self.store(&to, &from, out)?;
        }
        Ok(result)
    }

    fn function(&mut self, n: usize, arguments: &[Typed]) -> Done<String> {
        let shader = self.shader;
        let f = &shader.functions[n];
        let wgsl = self.fresh(&format!("f{}", f.name));
        let mut body = String::new();
        let mut takes = Vec::new();
        let mut scope = BTreeMap::new();
        let mut leaving = String::new();
        for (i, (p, a)) in f.parameters.iter().zip(arguments).enumerate() {
            if matches!(p.of, Type::Sampler(..)) {
                scope.insert(p.name.clone(), a.clone());
                continue;
            }
            let name = self.fresh("p");
            let ty = self.wgsl(&p.of);
            if p.reads {
                takes.push(format!("{name}_in: {ty}"));
                let _ = writeln!(body, "var {name} = {name}_in;");
            } else {
                let _ = writeln!(body, "var {name}: {ty};");
            }
            if p.writes {
                let _ = writeln!(self.out.head, "var<private> {wgsl}_o{i}: {ty};");
                let _ = writeln!(leaving, "{wgsl}_o{i} = {name};");
            }
            scope.insert(p.name.clone(), Typed { value: Value::Code(name), of: p.of.clone(), place: true, parts: None });
        }
        // It sees the globals and its parameters, not what its caller has.
        let callers = self.scopes.split_off(1);
        let was = (std::mem::replace(&mut self.result, f.result.clone()), std::mem::replace(&mut self.leaving, leaving));
        self.scopes.push(scope);
        for s in &f.body {
            self.statement(s, &mut body)?;
        }
        body += &self.leaving;
        let returns = if f.result == Type::Void {
            String::new()
        } else {
            let ty = self.wgsl(&f.result);
            let _ = writeln!(body, "return {ty}();");
            format!(" -> {ty}")
        };
        self.scopes.truncate(1);
        self.scopes.extend(callers);
        (self.result, self.leaving) = was;
        let _ = writeln!(self.out.head, "fn {wgsl}({}){returns} {{\n{body}}}", takes.join(", "));
        Ok(wgsl)
    }

    fn condition(&mut self, e: &E, out: &mut String) -> Done<String> {
        let v = self.expression(e, out)?;
        if v.of != Type::Bool {
            return Err("a condition should be a bool".into());
        }
        self.code(&v)
    }

    fn scoped(&mut self, s: &S, out: &mut String) -> Done<()> {
        self.scopes.push(BTreeMap::new());
        let done = self.statement(s, out);
        self.scopes.pop();
        done
    }

    fn statement(&mut self, s: &S, out: &mut String) -> Done<()> {
        match s {
            S::Nothing => {}
            S::Declare(all) => {
                for v in all {
                    let name = self.fresh("l");
                    let ty = self.wgsl(&v.of);
                    match &v.initial {
                        Some(e) => {
                            let from = self.expression(e, out)?;
                            let from = self.plain(from)?;
                            let code = if from.of == v.of { self.code(&from)? } else { self.convert(&from, &v.of, out)? };
                            let _ = writeln!(out, "var {name}: {ty} = {code};");
                        }
                        None => {
                            let _ = writeln!(out, "var {name}: {ty};");
                        }
                    }
                    let typed = Typed { value: Value::Code(name), of: v.of.clone(), place: true, parts: None };
                    self.scopes.last_mut().into_iter().for_each(|s| {
                        s.insert(v.name.clone(), typed.clone());
                    });
                }
            }
            S::Do(e) => {
                let v = self.expression(e, out)?;
                // A call that is not used still happens; other values do not matter.
                if let Value::Code(c) = &v.value {
                    if matches!(e, E::Call(..)) && v.of != Type::Void && c.ends_with(')') {
                        let _ = writeln!(out, "_ = {c};");
                    }
                }
            }
            S::Block(all) => {
                self.scopes.push(BTreeMap::new());
                out.push_str("{\n");
                for s in all {
                    self.statement(s, out)?;
                }
                out.push_str("}\n");
                self.scopes.pop();
            }
            S::If(c, yes, no) => {
                let c = self.condition(c, out)?;
                let _ = writeln!(out, "if {c} {{");
                self.scoped(yes, out)?;
                if let Some(no) = no {
                    out.push_str("} else {\n");
                    self.scoped(no, out)?;
                }
                out.push_str("}\n");
            }
            S::For(first, c, step, body) => {
                self.scopes.push(BTreeMap::new());
                out.push_str("{\n");
                self.statement(first, out)?;
                out.push_str("loop {\n");
                if let Some(c) = c {
                    let c = self.condition(c, out)?;
                    let _ = writeln!(out, "if !({c}) {{ break; }}");
                }
                out.push_str("{\n");
                self.around.push(None);
                self.scoped(body, out)?;
                self.around.pop();
                out.push_str("}\ncontinuing {\n");
                if let Some(step) = step {
                    self.statement(&S::Do(step.clone()), out)?;
                }
                out.push_str("}\n}\n}\n");
                self.scopes.pop();
            }
            S::While(c, body) => {
                out.push_str("loop {\n");
                let c = self.condition(c, out)?;
                let _ = writeln!(out, "if !({c}) {{ break; }}\n{{");
                self.around.push(None);
                self.scoped(body, out)?;
                self.around.pop();
                out.push_str("}\n}\n");
            }
            S::DoWhile(body, c) => {
                out.push_str("loop {\n{\n");
                self.around.push(None);
                self.scoped(body, out)?;
                self.around.pop();
                out.push_str("}\ncontinuing {\n");
                let c = self.condition(c, out)?;
                let _ = writeln!(out, "break if !({c});\n}}\n}}");
            }
            S::Return(e) => {
                let code = match e {
                    Some(e) => {
                        let v = self.expression(e, out)?;
                        let v = self.plain(v)?;
                        let to = self.result.clone();
                        let code = if v.of == to { self.code(&v)? } else { self.convert(&v, &to, out)? };
                        format!(" {code}")
                    }
                    None => String::new(),
                };
                if self.writing.is_empty() {
                    // Out of `main`, where what comes after still happens.
                    out.push_str("return;\n");
                } else if self.leaving.is_empty() || code.is_empty() {
                    let _ = writeln!(out, "{}return{code};", self.leaving);
                } else {
                    let name = self.fresh("t");
                    let _ = writeln!(out, "let {name} ={code};\n{}return {name};", self.leaving);
                }
            }
            S::Break => out.push_str("break;\n"),
            S::Continue => match self.around.last() {
                Some(Some(again)) => {
                    let _ = writeln!(out, "{again} = true;\nbreak;");
                }
                _ => out.push_str("continue;\n"),
            },
            S::Switch(of, parts) => {
                let v = self.expression(of, out)?;
                let code = self.code(&v)?;
                let (of, fell, again) = (self.fresh("t"), self.fresh("t"), self.fresh("t"));
                let _ = writeln!(out, "{{\nlet {of} = {code};\nvar {fell} = false;\nvar {again} = false;");
                let mut labels = Vec::new();
                for (label, _) in parts {
                    if let Some(e) = label {
                        let v = self.expression(e, out)?;
                        labels.push(self.code(&v)?);
                    }
                }
                // A loop that runs once, which `break` leaves.
                let mut inside = String::new();
                self.around.push(Some(again.clone()));
                self.scopes.push(BTreeMap::new());
                let mut next = labels.iter();
                for (label, statements) in parts {
                    let when = match label {
                        Some(_) => format!("{of} == {}", next.next().map_or("0", |l| l)),
                        None if labels.is_empty() => "true".into(),
                        None => labels.iter().map(|l| format!("{of} != {l}")).collect::<Vec<_>>().join(" && "),
                    };
                    let _ = writeln!(inside, "{fell} = {fell} || ({when});\nif {fell} {{");
                    for s in statements {
                        self.statement(s, &mut inside)?;
                    }
                    inside.push_str("}\n");
                }
                self.scopes.pop();
                self.around.pop();
                let goes_on = inside.contains(&format!("{again} = true;"));
                let _ = writeln!(out, "loop {{\n{inside}break;\n}}");
                if goes_on {
                    let _ = writeln!(out, "if {again} {{");
                    self.statement(&S::Continue, out)?;
                    out.push_str("}\n");
                }
                out.push_str("}\n");
            }
            S::Discard => {
                if !self.pixel {
                    return Err("only fragments are discarded".into());
                }
                out.push_str("discard;\n");
            }
        }
        Ok(())
    }

    // ---- The functions of the language ------------------------------------------

    fn built_in(&mut self, name: &str, mut a: Vec<Typed>, out: &mut String) -> Done<Typed> {
        let wrong = || format!("no '{name}' takes these");
        if name.starts_with("texture") || name.starts_with("shadow") || name == "texelFetch" {
            return self.texture(name, a, out);
        }
        if name == "ftransform" && !self.pixel {
            let m = self.lookup("gl_ModelViewProjectionMatrix")?;
            let v = self.lookup("gl_Vertex")?;
            return self.binary("*", m, v, out);
        }
        if let Some(size) = name.strip_prefix("noise") {
            let n: u32 = size.parse().unwrap_or(1);
            let of = vector(&Type::Float, n);
            let ty = self.wgsl(&of);
            let given = a.first().ok_or_else(wrong)?;
            let missing = match &given.of {
                Type::Vector(_, m) => 4 - *m as usize,
                _ => 3,
            };
            let x = format!("vec4f({}{})", self.code(given)?, ", 0.0".repeat(missing));
            let each: Vec<String> = (0..n).map(|k| format!("binlift_noise({x} + vec4f({}.0))", 19 * k)).collect();
            return Ok(Self::value(of, format!("{ty}({})", each.join(", "))));
        }
        let first = a.first().ok_or_else(wrong)?.of.clone();
        // Whole numbers are taken as floats where only those are meant.
        let whole = matches!(name, "abs" | "sign" | "min" | "max" | "clamp") && a.iter().all(|v| matches!(scalar(&v.of), Type::Int | Type::UInt));
        let compares = matches!(name, "lessThan" | "lessThanEqual" | "greaterThan" | "greaterThanEqual" | "equal" | "notEqual" | "any" | "all" | "not");
        if !whole && !compares {
            for v in &mut a {
                if *scalar(&v.of) == Type::Int {
                    let to = vector(&Type::Float, count(&v.of));
                    let code = self.convert(v, &to, out)?;
                    *v = Self::value(to, code);
                }
            }
        }
        // The widest of them, which single numbers are spread to.
        let wide = a.iter().map(|v| v.of.clone()).max_by_key(count).unwrap_or(first);
        let spread = matches!(name, "mod" | "min" | "max" | "clamp" | "mix" | "step" | "smoothstep" | "pow" | "atan");
        let mut x = Vec::new();
        for v in &a {
            let code = self.code(v)?;
            x.push(if spread && count(&v.of) == 1 && count(&wide) > 1 {
                format!("{}({code})", self.wgsl(&wide))
            } else {
                code
            });
        }
        let need = |n: usize| if x.len() == n { Ok(()) } else { Err(wrong()) };
        let single = count(&wide) == 1;
        let result = |of: &Type, code: String| Ok(Self::value(of.clone(), code));
        let same = match name {
            "sin" | "cos" | "tan" | "asin" | "acos" | "exp" | "log" | "exp2" | "log2" | "sqrt" | "abs" | "sign" | "floor" | "ceil"
            | "fract" | "radians" | "degrees" | "fwidth" | "round" | "trunc" | "sinh" | "cosh" | "tanh" | "asinh" | "acosh" | "atanh" => 1,
            "pow" | "min" | "max" | "step" => 2,
            "clamp" | "mix" | "smoothstep" => 3,
            _ => 0,
        };
        if same != 0 {
            need(same)?;
            if name == "fwidth" && !self.pixel {
                return Err(wrong());
            }
            return result(&wide, format!("{name}({})", x.join(", ")));
        }
        match name {
            "atan" if x.len() == 2 => result(&wide, format!("atan2({}, {})", x[0], x[1])),
            "atan" => result(&wide, format!("atan({})", x[0])),
            "roundEven" => result(&wide, format!("round({})", x[0])),
            "isnan" | "isinf" => {
                need(1)?;
                let of = vector(&Type::Bool, count(&wide));
                let v = self.kept(x[0].clone(), out);
                let ty = self.wgsl(&wide);
                let code = if name == "isnan" { format!("({v} != {v})") } else { format!("(abs({v}) > {ty}(3.4e38f))") };
                result(&of, code)
            }
            "modf" => {
                need(2)?;
                let v = self.kept(x[0].clone(), out);
                Ok(Self::value(wide.clone(), format!("({v} - trunc({v}))")))
            }
            "inversesqrt" => result(&wide, format!("inverseSqrt({})", x[0])),
            "mod" => {
                need(2)?;
                let (p, q) = (self.kept(x[0].clone(), out), self.kept(x[1].clone(), out));
                result(&wide, format!("({p} - {q} * floor({p} / {q}))"))
            }
            "dFdx" if self.pixel => result(&wide, format!("dpdx({})", x[0])),
            // Rows are counted from the bottom.
            "dFdy" if self.pixel => result(&wide, format!("(dpdy({}) * bitcast<f32>(pc.i[0].z))", x[0])),
            "length" if single => result(&Type::Float, format!("abs({})", x[0])),
            "length" => result(&Type::Float, format!("length({})", x[0])),
            "distance" => {
                need(2)?;
                let d = format!("({} - {})", x[0], x[1]);
                result(&Type::Float, if single { format!("abs({d})") } else { format!("length({d})") })
            }
            "dot" => {
                need(2)?;
                result(&Type::Float, if single { format!("({} * {})", x[0], x[1]) } else { format!("dot({}, {})", x[0], x[1]) })
            }
            "cross" => {
                need(2)?;
                result(&wide, format!("cross({}, {})", x[0], x[1]))
            }
            "normalize" if single => result(&wide, format!("sign({})", x[0])),
            "normalize" => result(&wide, format!("normalize({})", x[0])),
            "faceforward" => {
                need(3)?;
                let d = if single { format!("{} * {}", x[2], x[1]) } else { format!("dot({}, {})", x[2], x[1]) };
                let n = self.kept(x[0].clone(), out);
                let ty = self.wgsl(&wide);
                result(&wide, format!("select({ty}() - {n}, {n}, {d} < 0.0f)"))
            }
            "reflect" => {
                need(2)?;
                if single {
                    let n = self.kept(x[1].clone(), out);
                    result(&wide, format!("({} - 2.0f * {n} * {} * {n})", x[0], x[0]))
                } else {
                    result(&wide, format!("reflect({}, {})", x[0], x[1]))
                }
            }
            "refract" => {
                need(3)?;
                if single {
                    return Err(wrong());
                }
                result(&wide, format!("refract({}, {}, {})", x[0], x[1], x[2]))
            }
            "matrixCompMult" => {
                need(2)?;
                let Type::Matrix(c, _) = wide else { return Err(wrong()) };
                let (p, q) = (self.kept(x[0].clone(), out), self.kept(x[1].clone(), out));
                let columns: Vec<String> = (0..c).map(|i| format!("{p}[{i}] * {q}[{i}]")).collect();
                let ty = self.wgsl(&wide);
                result(&wide, format!("{ty}({})", columns.join(", ")))
            }
            "transpose" => {
                let Type::Matrix(c, r) = wide else { return Err(wrong()) };
                result(&Type::Matrix(r, c), format!("transpose({})", x[0]))
            }
            "outerProduct" => {
                need(2)?;
                let (r, c) = (count(&a[0].of), count(&a[1].of));
                let (p, q) = (self.kept(x[0].clone(), out), self.kept(x[1].clone(), out));
                let of = Type::Matrix(c, r);
                let columns: Vec<String> = (0..c as usize).map(|i| format!("{p} * {q}.{}", &"xyzw"[i..=i])).collect();
                let ty = self.wgsl(&of);
                result(&of, format!("{ty}({})", columns.join(", ")))
            }
            "lessThan" | "lessThanEqual" | "greaterThan" | "greaterThanEqual" | "equal" | "notEqual" => {
                need(2)?;
                let op = match name {
                    "lessThan" => "<",
                    "lessThanEqual" => "<=",
                    "greaterThan" => ">",
                    "greaterThanEqual" => ">=",
                    "equal" => "==",
                    _ => "!=",
                };
                result(&vector(&Type::Bool, count(&wide)), format!("({} {op} {})", x[0], x[1]))
            }
            "any" | "all" => result(&Type::Bool, format!("{name}({})", x[0])),
            "not" => result(&wide, format!("(!({}))", x[0])),
            _ => Err(format!("'{name}' is not declared")),
        }
    }

    fn texture(&mut self, name: &str, a: Vec<Typed>, out: &mut String) -> Done<Typed> {
        let wrong = || format!("no '{name}' takes these");
        let Some((Value::Samplers(sampler), Type::Sampler(kind, shadow))) = a.first().map(|s| (&s.value, &s.of)) else { return Err(wrong()) };
        let (sampler, kind, shadow) = (*sampler, *kind, *shadow);
        // A sampler of whole numbers says which: its texture holds them, and the
        // stand-in of floating numbers carries their bits.
        let (kind, of, made, integer) = match kind >> 3 {
            1 => (kind & 7, vector(&Type::Int, 4), "vec4i", "i"),
            2 => (kind & 7, vector(&Type::UInt, 4), "vec4u", "u"),
            _ => (kind, vector(&Type::Float, 4), "", ""),
        };
        // As 1.30 has them: the sampler says of what it is.
        let plain = name.strip_prefix("texture").is_some_and(|r| !r.starts_with(['1', '2', '3', 'C']));
        if name == "textureSize" || name == "texelFetch" {
            let dimensions = [1, 2, 2, 3, 3, 2][kind as usize];
            if a.len() < 2 && name == "textureSize" || a.len() < 3 && name == "texelFetch" {
                return Err(wrong());
            }
            // The texture is there for a sampler that is read.
            self.out.sampled.insert((sampler, integer));
            let last = self.code(&a[a.len() - 1])?;
            if name == "textureSize" {
                let sizes = vector(&Type::Int, dimensions);
                let size = format!("textureDimensions(tx\u{a7}{sampler}\u{a7}, {last})");
                let code = match kind {
                    0 => format!("i32({size}.x)"),
                    3 => format!("vec3<i32>({size})"),
                    4 => format!("vec3<i32>(vec2<i32>({size}), i32(textureNumLayers(tx\u{a7}{sampler}\u{a7})))"),
                    5 => format!("vec2<i32>(i32({size}.x), i32(textureNumLayers(tx\u{a7}{sampler}\u{a7})))"),
                    _ => format!("vec2<i32>({size}.xy)"),
                };
                return Ok(Self::value(sizes, code));
            }
            if kind == 2 {
                return Err(wrong());
            }
            let at = self.code(&a[1])?;
            let at = match kind {
                0 => format!("vec2<i32>({at}, 0i)"),
                4 => format!("({at}).xy, ({at}).z"),
                5 => format!("vec2<i32>(({at}).x, 0i), ({at}).y"),
                _ => at,
            };
            return Ok(Self::value(of, format!("textureLoad(tx\u{a7}{sampler}\u{a7}, {at}, {last})")));
        }
        let (dimension, rest) = if plain {
            (kind, &name[7..])
        } else if let Some(rest) = name.strip_prefix("texture") {
            if let Some(rest) = rest.strip_prefix("Cube") {
                (2, rest)
            } else {
                let d = rest.get(..2).ok_or_else(wrong)?;
                (match d {
                    "1D" => 0,
                    "2D" => 1,
                    "3D" => 3,
                    _ => return Err(wrong()),
                }, &rest[2..])
            }
        } else {
            let rest = name.strip_prefix("shadow").ok_or_else(wrong)?;
            (match rest.get(..2) {
                Some("1D") => 0,
                Some("2D") => 1,
                _ => return Err(wrong()),
            }, &rest[2..])
        };
        let projected = rest.starts_with("Proj");
        let rest = rest.strip_prefix("Proj").unwrap_or(rest);
        let (rest, offset) = rest.strip_suffix("Offset").map_or((rest, false), |r| (r, true));
        let (level, slopes) = match rest {
            "" => (false, false),
            "Lod" => (true, false),
            "Grad" => (false, true),
            _ => return Err(wrong()),
        };
        let least = 2 + level as usize + 2 * slopes as usize + offset as usize;
        if a.len() < least || a.len() > least + !(level || slopes) as usize {
            return Err(wrong());
        }
        if kind != dimension || !plain && shadow != name.starts_with("shadow") {
            return Err(wrong());
        }
        let at = self.code(&a[1])?;
        let size = count(&a[1].of);
        let at = self.kept(at, out);
        let part = |i: u32| if size == 1 { at.clone() } else { format!("{at}.{}", &"xyzw"[i as usize..=i as usize]) };
        let mut c = match (dimension, shadow) {
            (0, false) => [part(0), "0.5f".into(), "0.0f".into()],
            (0, true) => [part(0), "0.5f".into(), part(2)],
            (1, false) => [part(0), part(1), "0.0f".into()],
            (5, _) => [part(0), "0.5f".into(), part(1)],
            _ => [part(0), part(1), part(2)],
        };
        if projected {
            if size < 2 {
                return Err(wrong());
            }
            let last = part(size - 1);
            let divided: &[usize] = match (dimension, shadow) {
                (0, false) => &[0],
                (0, true) => &[0, 2],
                (1, false) => &[0, 1],
                _ => &[0, 1, 2],
            };
            for &i in divided {
                c[i] = format!("{} / {last}", c[i]);
            }
        }
        let mut next = 2;
        let (how, more) = if level {
            next += 1;
            ("l", format!(", {}", self.convert(&a[2], &Type::Float, out)?))
        } else if slopes {
            next += 2;
            let mut both = String::new();
            for v in &a[2..4] {
                let code = self.code(v)?;
                let fill = [", 0.0f, 0.0f, 0.0f", ", 0.0f, 0.0f", ", 0.0f", ""][count(&v.of) as usize - 1];
                let _ = write!(both, ", vec4f({code}{fill})");
            }
            ("g", both)
        } else {
            ("", String::new())
        };
        if offset {
            let by = self.code(&a[next])?;
            next += 1;
            let size = format!("textureDimensions(tx\u{a7}{sampler}\u{a7})");
            let parts: &[(usize, &str)] = match dimension {
                0 | 5 => &[(0, "x")],
                1 | 4 => &[(0, "x"), (1, "y")],
                _ => &[(0, "x"), (1, "y"), (2, "z")],
            };
            for &(i, p) in parts {
                let by = if parts.len() == 1 { by.clone() } else { format!("{by}.{p}") };
                c[i] = format!("{} + f32({by}) / f32({size}.{p})", c[i]);
            }
        }
        let (how, more) = match a.get(next) {
            Some(bias) => ("b", format!(", {}", self.convert(bias, &Type::Float, out)?)),
            None => (how, more),
        };
        // Vertices have no size on the screen: they say the level, or get the
        // first.
        let (how, more) = match how {
            "" if !self.pixel => ("l", ", 0.0f".to_string()),
            "b" if !self.pixel => return Err("a vertex shader takes no bias".into()),
            _ => (how, more),
        };
        // Whole numbers are not smoothed, and are read of the largest level.
        if !integer.is_empty() {
            self.out.sampled.insert((sampler, integer));
            let code = format!("bitcast<{made}>(tex\u{a7}{sampler}\u{a7}{integer}(vec4f({}, 1.0f)))", c.join(", "));
            return Ok(Self::value(of, code));
        }
        // An array of depths is compared with the fourth.
        let last = if kind == 4 && shadow { part(3) } else { "1.0f".into() };
        self.out.sampled.insert((sampler, how));
        let code = format!("(tex\u{a7}{sampler}\u{a7}{how}(vec4f({}, {last}){more}) * \u{a7}c{sampler}\u{a7})", c.join(", "));
        // 1.30 gives the one number of a comparison.
        if plain && shadow {
            return Ok(Self::value(Type::Float, format!("{code}.x")));
        }
        Ok(Self::value(of, code))
    }
}

/// A stage of a shader, which begins with the declarations of the built-in
/// state.
pub fn stage(shader: &Shader, pixel: bool) -> Done<Stage> {
    let prefix = if pixel { "f_" } else { "v_" };
    let mut c = Compiler {
        shader,
        pixel,
        out: Stage { prefix, ..Default::default() },
        scopes: vec![BTreeMap::new()],
        written: BTreeMap::new(),
        writing: Vec::new(),
        result: Type::Void,
        leaving: String::new(),
        structures: BTreeSet::new(),
        names: 0,
        around: Vec::new(),
    };
    let mut init = String::new();
    for (kind, v) in &shader.globals {
        if *kind == Kind::Uniform || v.name.starts_with(BUILTIN_STATE) {
            continue;
        }
        let output = *kind == Kind::Out && pixel;
        let kind = &match kind {
            Kind::In if pixel => Kind::Varying,
            Kind::In => Kind::Attribute,
            Kind::Out if !pixel => Kind::Varying,
            other => *other,
        };
        if shader.flat.contains(&v.name) {
            c.out.flat.push(v.name.clone());
        }
        let name = c.fresh("g");
        let ty = c.wgsl(&v.of);
        let _ = writeln!(c.out.head, "var<private> {name}: {ty};");
        if let Some(e) = &v.initial {
            let from = c.expression(e, &mut init)?;
            let from = c.plain(from)?;
            let code = if from.of == v.of { c.code(&from)? } else { c.convert(&from, &v.of, &mut init)? };
            let _ = writeln!(init, "{name} = {code};");
        }
        let place = output || matches!(kind, Kind::Plain) || (*kind == Kind::Varying && !pixel);
        c.out.globals.insert(v.name.clone(), name.clone());
        c.scopes[0].insert(v.name.clone(), Typed { value: Value::Code(name.clone()), of: v.of.clone(), place, parts: None });
        match kind {
            Kind::Attribute if pixel => return Err("fragments have no attributes".into()),
            Kind::Attribute => c.out.attributes.push((v.name.clone(), v.of.clone())),
            Kind::Varying => c.out.varyings.push((v.name.clone(), v.of.clone())),
            _ if output => c.out.outputs.push((v.name.clone(), v.of.clone())),
            _ => {}
        }
    }
    c.out.init = init;
    let main = shader.functions.iter().position(|f| f.name == "main" && f.parameters.is_empty());
    let main = main.ok_or("there is no main")?;
    c.writing.push(main);
    let mut body = String::new();
    c.scopes.push(BTreeMap::new());
    // `return` in `main` leaves only it.
    let was = c.writing.split_off(0);
    for s in &shader.functions[main].body {
        c.statement(s, &mut body)?;
    }
    c.writing = was;
    let _ = writeln!(c.out.head, "fn {prefix}main() {{\n{body}}}");
    Ok(c.out)
}
