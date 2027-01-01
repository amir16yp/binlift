//! Turns the programs of ARB_vertex_program and ARB_fragment_program into WGSL
//! as `shader9.js` takes it: the body of a stage, which has its results in
//! variables of fixed names.

use std::collections::BTreeMap;
use std::fmt::Write;

/// What a constant of a shader is filled with before a draw.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Slot {
    Environment(u32),
    Local(u32),
    Given([f32; 4]),
    /// Of a side: 0 diffuse, 1 ambient, 2 specular, 3 emission, 4 shininess.
    Material(usize, usize),
    /// 0 ambient, 1 diffuse, 2 specular, 3 position, 4 attenuation, 5 direction,
    /// 6 half.
    Light(usize, usize),
    Ambient,
    Scene(usize),
    /// Of a light and a side, as those of a light.
    Product(usize, usize, usize),
    /// Of a unit, for the eye or the object, and the coordinate.
    Generated(usize, bool, usize),
    Combined(usize),
    FogColor,
    Fog,
    Plane(usize),
    PointSize,
    PointFade,
    Range,
    /// Which matrix, whether inverted and turned, and the row.
    Row(Matrix, bool, bool, usize),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Matrix {
    Model,
    Projection,
    Both,
    Texture(usize),
    Other(usize),
}

/// A stage in WGSL, with what has to be there for it.
#[derive(Clone, Default, Debug)]
pub struct Code {
    /// The slots of attributes of whole numbers, a bit each.
    pub whole: u32,
    pub text: String,
    pub slots: Vec<Slot>,
    /// The attributes that a vertex stage reads.
    pub attributes: Vec<usize>,
    /// What a pixel stage reads of the one before: 5 for coordinates, 10 for
    /// colors and 11 for the distance of fog, each with a number.
    pub needs: Vec<(u32, u32)>,
    /// Textures, as the unit, the kind of `gl.rs` and whether with a bias.
    pub samples: Vec<(usize, usize, u8)>,
    pub depth: bool,
    /// Which colors besides the first it writes, a bit each from the second.
    pub colors: u8,
    /// Whether the second color is added at the end, if that is asked for.
    pub sum: bool,
    /// Whether vertices are where they would be without the program.
    pub invariant: bool,
    /// Instructions, those of arithmetic and of textures, chains of textures,
    /// temporaries, parameters, attributes and registers for addresses.
    pub counts: [u32; 8],
}
impl Code {
    pub fn need(&mut self, usage: u32, index: u32) -> String {
        if !self.needs.contains(&(usage, index)) {
            self.needs.push((usage, index));
        }
        format!("in.s{usage}_{index}")
    }
    /// The units whose coordinates it reads.
    pub fn coordinates(&self) -> impl Iterator<Item = usize> + '_ {
        let mut all: Vec<usize> = self.needs.iter().filter(|n| n.0 == 5).map(|n| n.1 as usize).collect();
        all.sort();
        all.into_iter()
    }
    /// What a unit's texture has at a place. Textures of alpha only are white
    /// where they are kept, so that a constant has whether colors count.
    pub fn texel(&mut self, unit: usize, kind: usize, at: &str, bias: Option<&str>) -> String {
        let with = bias.is_some() as u8;
        if !self.samples.contains(&(unit, kind, with)) {
            self.samples.push((unit, kind, with));
        }
        let more = bias.map(|b| format!(", {b}")).unwrap_or_default();
        let how = if bias.is_some() { "b" } else { "" };
        let colored = format!("bitcast<f32>(pc.i[{}].{})", 1 + unit / 4, ["x", "y", "z", "w"][unit % 4]);
        format!("(tex{unit}{how}({at}{more}) * vec4f(vec3f({colored}), 1.0))")
    }
}

/// Where a program is wrong, in bytes, and why.
pub type Fault = (usize, String);
type Done<T> = Result<T, Fault>;

#[derive(Clone, PartialEq, Debug)]
enum Token {
    Name(String),
    Number(f32),
    Mark(char),
    /// Two dots, as in a range.
    To,
    End,
}

fn tokens(text: &str) -> Done<Vec<(usize, Token)>> {
    let b = text.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    let digit = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    while i < b.len() {
        let from = i;
        match b[i] {
            c if c.is_ascii_whitespace() || c == 0 => i += 1,
            b'#' => {
                while i < b.len() && b[i] != b'\n' && b[i] != b'\r' {
                    i += 1;
                }
            }
            c if c.is_ascii_alphabetic() || c == b'_' || c == b'$' => {
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'$') {
                    i += 1;
                }
                out.push((from, Token::Name(text[from..i].into())));
            }
            c if c.is_ascii_digit() || (c == b'.' && digit(i + 1)) => {
                while digit(i) {
                    i += 1;
                }
                // The kinds of textures begin with a digit.
                if b.get(i) == Some(&b'D') {
                    i += 1;
                    out.push((from, Token::Name(text[from..i].into())));
                    continue;
                }
                if b.get(i) == Some(&b'.') && b.get(i + 1) != Some(&b'.') {
                    i += 1;
                    while digit(i) {
                        i += 1;
                    }
                }
                if matches!(b.get(i), Some(b'e' | b'E')) {
                    let sign = matches!(b.get(i + 1), Some(b'+' | b'-')) as usize;
                    if digit(i + 1 + sign) {
                        i += 1 + sign;
                        while digit(i) {
                            i += 1;
                        }
                    }
                }
                out.push((from, Token::Number(text[from..i].parse().map_err(|_| (from, "no number".to_string()))?)));
            }
            b'.' if b.get(i + 1) == Some(&b'.') => {
                i += 2;
                out.push((from, Token::To));
            }
            c @ (b'.' | b',' | b';' | b'=' | b'[' | b']' | b'{' | b'}' | b'+' | b'-') => {
                i += 1;
                out.push((from, Token::Mark(c as char)));
            }
            _ => return Err((from, "a character that means nothing".into())),
        }
    }
    out.push((b.len(), Token::End));
    Ok(out)
}

/// What a name stands for.
#[derive(Clone)]
enum Named {
    /// A register or a result, by its variable.
    Variable(String),
    Attribute(String),
    /// The first constant, how many, and whether it is an array.
    Parameter(usize, usize, bool),
    Address(String),
}

struct Reader {
    tokens: Vec<(usize, Token)>,
    at: usize,
    pixel: bool,
    names: BTreeMap<String, Named>,
    code: Code,
    lines: String,
    temporaries: u32,
    addresses: u32,
    fog: Option<&'static str>,
}

/// The most of each: constants there are for vertices and for pixels, and units.
pub const CONSTANTS: [usize; 2] = [256, 224];
pub const PARAMETERS: u32 = 256;
pub const TEMPORARIES: u32 = 256;
const UNITS: usize = super::UNITS;

const LETTERS: [char; 4] = ['x', 'y', 'z', 'w'];
fn letter(c: char, pixel: bool) -> Option<usize> {
    LETTERS.iter().position(|l| *l == c).or_else(|| "rgba".find(c).filter(|_| pixel))
}

impl Reader {
    fn peek(&self) -> &Token {
        &self.tokens[self.at].1
    }
    fn next(&mut self) -> Token {
        let t = self.tokens[self.at].1.clone();
        self.at = (self.at + 1).min(self.tokens.len() - 1);
        t
    }
    /// The error that what comes now is wrong, or what came just before.
    fn fault<T>(&self, why: &str) -> Done<T> {
        Err((self.tokens[self.at].0, why.into()))
    }
    fn before<T>(&self, why: &str) -> Done<T> {
        Err((self.tokens[self.at.saturating_sub(1)].0, why.into()))
    }
    fn is(&mut self, mark: char) -> bool {
        let yes = *self.peek() == Token::Mark(mark);
        if yes {
            self.next();
        }
        yes
    }
    fn must(&mut self, mark: char) -> Done<()> {
        if self.is(mark) { Ok(()) } else { self.fault(&format!("there should be a {mark}")) }
    }
    fn name(&mut self) -> Done<String> {
        match self.peek().clone() {
            Token::Name(n) => {
                self.next();
                Ok(n)
            }
            _ => self.fault("there should be a name"),
        }
    }
    fn whole(&mut self) -> Done<usize> {
        match *self.peek() {
            Token::Number(n) if n.fract() == 0.0 && n >= 0.0 => {
                self.next();
                Ok(n as usize)
            }
            _ => self.fault("there should be a whole number"),
        }
    }
    /// What follows a dot.
    fn part(&mut self) -> Done<String> {
        self.must('.')?;
        self.name()
    }
    /// A dot with one of these names, if that is what follows.
    fn maybe(&mut self, names: &[&str]) -> Option<usize> {
        let Some((_, Token::Name(n))) = self.tokens.get(self.at + 1).filter(|_| *self.peek() == Token::Mark('.')) else { return None };
        let found = names.iter().position(|name| name == n)?;
        self.at += 2;
        Some(found)
    }
    /// A number in brackets, which must be less than `most`.
    fn index(&mut self, most: usize) -> Done<usize> {
        self.must('[')?;
        let n = self.whole()?;
        if n >= most {
            return self.before("there are not that many");
        }
        self.must(']')?;
        Ok(n)
    }
    fn index_or_first(&mut self, most: usize) -> Done<usize> {
        if *self.peek() == Token::Mark('[') { self.index(most) } else { Ok(0) }
    }
    /// One or several of them.
    fn range(&mut self, most: usize) -> Done<std::ops::RangeInclusive<usize>> {
        self.must('[')?;
        let first = self.whole()?;
        let last = if *self.peek() == Token::To {
            self.next();
            self.whole()?
        } else {
            first
        };
        if last < first || last >= most {
            return self.before("there are not that many");
        }
        self.must(']')?;
        Ok(first..=last)
    }

    // ---- What programs read ------------------------------------------------------

    /// An attribute, after `vertex` or `fragment`.
    fn attribute(&mut self) -> Done<String> {
        let what = self.part()?;
        if self.pixel {
            return Ok(match &what[..] {
                "color" => {
                    let n = self.maybe(&["primary", "secondary"]).unwrap_or(0);
                    self.code.need(10, n as u32)
                }
                "texcoord" => {
                    let n = self.index_or_first(UNITS)?;
                    self.code.need(5, n as u32)
                }
                "fogcoord" => self.code.need(11, 0),
                "position" => "pixelAt".into(),
                _ => return self.before("fragments do not have that"),
            });
        }
        let n = match &what[..] {
            "position" => 0,
            "weight" => {
                self.index_or_first(1)?;
                1
            }
            "normal" => 2,
            "color" => 3 + self.maybe(&["primary", "secondary"]).unwrap_or(0),
            "fogcoord" => 5,
            "texcoord" => 8 + self.index_or_first(UNITS)?,
            "attrib" => self.index(16)?,
            _ => return self.before("vertices do not have that"),
        };
        if !self.code.attributes.contains(&n) {
            self.code.attributes.push(n);
        }
        Ok(format!("in.a13_{n}"))
    }

    fn side(&mut self) -> usize {
        self.maybe(&["front", "back"]).unwrap_or(0)
    }
    /// A part of the state, after `state`: several only if it is a matrix.
    fn state(&mut self) -> Done<Vec<Slot>> {
        const COLORS: [&str; 3] = ["ambient", "diffuse", "specular"];
        let what = self.part()?;
        let unknown = |r: &Self| r.fault("the state does not have that");
        Ok(vec![match &what[..] {
            "material" => {
                let side = self.side();
                match self.maybe(&["diffuse", "ambient", "specular", "emission", "shininess"]) {
                    Some(n) => Slot::Material(side, n),
                    None => return unknown(self),
                }
            }
            "light" => {
                let light = self.index(super::LIGHTS)?;
                match self.maybe(&["ambient", "diffuse", "specular", "position", "attenuation", "spot", "half"]) {
                    Some(5) => {
                        if self.part()? != "direction" {
                            return self.before("the state does not have that");
                        }
                        Slot::Light(light, 5)
                    }
                    Some(n) => Slot::Light(light, n),
                    None => return unknown(self),
                }
            }
            "lightmodel" => {
                if self.maybe(&["ambient"]).is_some() {
                    Slot::Ambient
                } else {
                    let side = self.side();
                    if self.maybe(&["scenecolor"]).is_none() {
                        return unknown(self);
                    }
                    Slot::Scene(side)
                }
            }
            "lightprod" => {
                let light = self.index(super::LIGHTS)?;
                let side = self.side();
                match self.maybe(&COLORS) {
                    Some(n) => Slot::Product(light, side, n),
                    None => return unknown(self),
                }
            }
            "texgen" => {
                let unit = self.index_or_first(UNITS)?;
                let Some(object) = self.maybe(&["eye", "object"]) else { return unknown(self) };
                match self.maybe(&["s", "t", "r", "q"]) {
                    Some(n) => Slot::Generated(unit, object == 1, n),
                    None => return unknown(self),
                }
            }
            "texenv" => {
                let unit = self.index_or_first(UNITS)?;
                if self.maybe(&["color"]).is_none() {
                    return unknown(self);
                }
                Slot::Combined(unit)
            }
            "fog" => match self.maybe(&["color", "params"]) {
                Some(0) => Slot::FogColor,
                Some(_) => Slot::Fog,
                None => return unknown(self),
            },
            "clip" => {
                let n = self.index(6)?;
                if self.maybe(&["plane"]).is_none() {
                    return unknown(self);
                }
                Slot::Plane(n)
            }
            "point" => match self.maybe(&["size", "attenuation"]) {
                Some(0) => Slot::PointSize,
                Some(_) => Slot::PointFade,
                None => return unknown(self),
            },
            "depth" => {
                if self.maybe(&["range"]).is_none() {
                    return unknown(self);
                }
                Slot::Range
            }
            "matrix" => {
                let which = match &self.part()?[..] {
                    "modelview" => {
                        self.index_or_first(1)?;
                        Matrix::Model
                    }
                    "projection" => Matrix::Projection,
                    "mvp" => Matrix::Both,
                    "texture" => Matrix::Texture(self.index_or_first(UNITS)?),
                    "program" => Matrix::Other(self.index(super::OTHERS)?),
                    _ => return self.before("there is no such matrix"),
                };
                let (inverse, across) = match self.maybe(&["inverse", "transpose", "invtrans"]) {
                    Some(n) => (n != 1, n != 0),
                    None => (false, false),
                };
                let rows = if self.maybe(&["row"]).is_some() { self.range(4)? } else { 0..=3 };
                return Ok(rows.map(|row| Slot::Row(which, inverse, across, row)).collect());
            }
            _ => return self.before("the state does not have that"),
        }])
    }

    /// The constants after `program`.
    fn own(&mut self) -> Done<Vec<Slot>> {
        let slot: fn(u32) -> Slot = match &self.part()?[..] {
            "env" => Slot::Environment,
            "local" => Slot::Local,
            _ => return self.before("programs do not have that"),
        };
        Ok(self.range(PARAMETERS as usize)?.map(|n| slot(n as u32)).collect())
    }

    fn signed(&mut self) -> Done<f32> {
        let negative = self.is('-');
        if !negative {
            self.is('+');
        }
        match *self.peek() {
            Token::Number(n) => {
                self.next();
                Ok(if negative { -n } else { n })
            }
            _ => self.fault("there should be a number"),
        }
    }
    /// Up to four numbers in braces.
    fn numbers(&mut self) -> Done<Slot> {
        self.must('{')?;
        let mut v = [0.0, 0.0, 0.0, 1.0];
        for i in 0.. {
            if i == 4 {
                return self.fault("a vector has four numbers");
            }
            v[i] = self.signed()?;
            if !self.is(',') {
                break;
            }
        }
        self.must('}')?;
        Ok(Slot::Given(v))
    }
    /// Constants that are written out where they are used or named.
    fn constants(&mut self) -> Done<Vec<Slot>> {
        match self.peek().clone() {
            Token::Mark('{') => Ok(vec![self.numbers()?]),
            Token::Mark('-' | '+') | Token::Number(_) => Ok(vec![Slot::Given([self.signed()?; 4])]),
            Token::Name(n) if n == "state" => {
                self.next();
                self.state()
            }
            Token::Name(n) if n == "program" => {
                self.next();
                self.own()
            }
            _ => self.fault("there should be a constant"),
        }
    }
    /// The place of a single constant, which may have one already.
    fn keep(&mut self, all: Vec<Slot>) -> Done<usize> {
        let [one] = all[..] else { return self.before("only one of them can be used") };
        if let Some(n) = self.code.slots.iter().position(|s| *s == one) {
            return Ok(n);
        }
        self.add(vec![one])
    }
    fn add(&mut self, all: Vec<Slot>) -> Done<usize> {
        let first = self.code.slots.len();
        self.code.slots.extend(all);
        if self.code.slots.len() > CONSTANTS[self.pixel as usize] {
            return self.before("there are too many constants");
        }
        Ok(first)
    }
    fn constant(&self, n: usize) -> String {
        format!("{}.f[{n}]", if self.pixel { "pc" } else { "vc" })
    }

    // ---- Operands ------------------------------------------------------------------

    /// The register that an operand reads, without its swizzle.
    fn register(&mut self) -> Done<String> {
        let Token::Name(n) = self.peek().clone() else {
            let all = self.constants()?;
            let n = self.keep(all)?;
            return Ok(self.constant(n));
        };
        match self.names.get(&n).cloned() {
            Some(Named::Variable(v) | Named::Attribute(v)) => {
                self.next();
                Ok(v)
            }
            Some(Named::Parameter(first, _, false)) => {
                self.next();
                Ok(self.constant(first))
            }
            Some(Named::Parameter(first, count, true)) => {
                self.next();
                self.must('[')?;
                if let Token::Number(_) = self.peek() {
                    let i = self.whole()?;
                    if i >= count {
                        return self.before("the array is not that long");
                    }
                    self.must(']')?;
                    return Ok(self.constant(first + i));
                }
                let register = self.address()?;
                let mut away = first as i32;
                if self.is('+') {
                    away += self.whole()? as i32;
                } else if self.is('-') {
                    away -= self.whole()? as i32;
                }
                self.must(']')?;
                Ok(format!("vc.f[clamp({register} + {away}, 0, 255)]"))
            }
            Some(Named::Address(_)) => self.fault("addresses cannot be read"),
            None if n == if self.pixel { "fragment" } else { "vertex" } => {
                self.next();
                self.attribute()
            }
            None => {
                let all = self.constants()?;
                let n = self.keep(all)?;
                Ok(self.constant(n))
            }
        }
    }
    /// A register for addresses, with its only part.
    fn address(&mut self) -> Done<String> {
        let n = self.name()?;
        let Some(Named::Address(v)) = self.names.get(&n).cloned() else { return self.before("that is no address") };
        if self.part()? != "x" {
            return self.before("an address has only an x");
        }
        Ok(v)
    }
    /// An operand as four numbers; the first is what a scalar is.
    fn operand(&mut self, scalar: bool) -> Done<String> {
        // Numbers have a sign of their own.
        let mut negative = false;
        if let (Token::Mark(sign @ ('-' | '+')), Token::Name(_) | Token::Mark('{')) = (self.peek().clone(), &self.tokens[self.at + 1].1) {
            negative = sign == '-';
            self.next();
        }
        let mut v = self.register()?;
        if *self.peek() == Token::Mark('.') {
            let part = self.part()?;
            let all: Option<Vec<usize>> = part.chars().map(|c| letter(c, self.pixel)).collect();
            let all = match all {
                Some(all) if all.len() == 4 && !scalar => all,
                Some(all) if all.len() == 1 => vec![all[0]; 4],
                _ => return self.before("that is no swizzle"),
            };
            if all != [0, 1, 2, 3] {
                v += ".";
                v.extend(all.iter().map(|i| LETTERS[*i]));
            }
        } else if scalar && !v.contains(".f[") {
            return self.fault("this needs a single part");
        }
        Ok(if negative { format!("(-{v})") } else { v })
    }

    // ---- Results ---------------------------------------------------------------------

    /// A result, after `result`.
    fn result(&mut self) -> Done<String> {
        let what = self.part()?;
        if self.pixel {
            return match &what[..] {
                "color" => Ok("oC0".into()),
                "depth" => {
                    self.code.depth = true;
                    Ok("oZ".into())
                }
                _ => self.before("fragments do not have that"),
            };
        }
        Ok(match &what[..] {
            "position" if self.code.invariant => return self.before("the position is already there"),
            "position" => "oPos".into(),
            "color" => {
                let back = self.side();
                format!("oD{}", 2 * back + self.maybe(&["primary", "secondary"]).unwrap_or(0))
            }
            "fogcoord" => "oFog".into(),
            "pointsize" => "oSize".into(),
            "texcoord" => format!("oT{}", self.index_or_first(UNITS)?),
            _ => return self.before("vertices do not have that"),
        })
    }
    /// Where an instruction writes, and which parts.
    fn target(&mut self) -> Done<(String, Vec<usize>)> {
        let n = self.name()?;
        let v = match self.names.get(&n).cloned() {
            Some(Named::Variable(v)) => v,
            Some(_) => return self.before("that cannot be written"),
            None if n == "result" => self.result()?,
            None => return self.before("the name stands for nothing"),
        };
        let mut mask = vec![0, 1, 2, 3];
        if self.is('.') {
            let part = self.name()?;
            let all: Option<Vec<usize>> = part.chars().map(|c| letter(c, self.pixel)).collect();
            mask = match all {
                Some(all) if all.windows(2).all(|w| w[0] < w[1]) => all,
                _ => return self.before("that is no mask"),
            };
        }
        Ok((v, mask))
    }

    // ---- Statements --------------------------------------------------------------------

    fn declare(&mut self, name: String, what: Named) -> Done<()> {
        if self.names.contains_key(&name) || matches!(&name[..], "vertex" | "fragment" | "program" | "state" | "result") {
            return self.before("the name is taken");
        }
        self.names.insert(name, what);
        Ok(())
    }

    fn statement(&mut self, word: &str) -> Done<()> {
        match word {
            "OPTION" => {
                let option = self.name()?;
                match (&option[..], self.pixel) {
                    ("ARB_position_invariant", false) => self.code.invariant = true,
                    ("ARB_fog_exp", true) => self.fog = Some("exp(-d * u.fog.z)"),
                    ("ARB_fog_exp2", true) => self.fog = Some("exp(-pow(d * u.fog.z, 2.0))"),
                    ("ARB_fog_linear", true) => self.fog = Some("(u.fog.y - d) / (u.fog.y - u.fog.x)"),
                    ("ARB_precision_hint_fastest" | "ARB_precision_hint_nicest", true) => {}
                    _ => return self.before("there is no such option"),
                }
            }
            "TEMP" | "ADDRESS" => loop {
                let name = self.name()?;
                if word == "TEMP" {
                    let v = format!("R{}", self.temporaries);
                    self.temporaries += 1;
                    if self.temporaries > TEMPORARIES {
                        return self.before("there are too many registers");
                    }
                    self.declare(name, Named::Variable(v))?;
                } else {
                    if self.pixel {
                        return self.before("fragments have no addresses");
                    }
                    let v = format!("A{}", self.addresses);
                    self.addresses += 1;
                    self.declare(name, Named::Address(v))?;
                }
                if !self.is(',') {
                    break;
                }
            },
            "ATTRIB" => {
                let name = self.name()?;
                self.must('=')?;
                if self.name()? != if self.pixel { "fragment" } else { "vertex" } {
                    return self.before("there should be an attribute");
                }
                let v = self.attribute()?;
                self.declare(name, Named::Attribute(v))?;
            }
            "OUTPUT" => {
                let name = self.name()?;
                self.must('=')?;
                if self.name()? != "result" {
                    return self.before("there should be a result");
                }
                let v = self.result()?;
                self.declare(name, Named::Variable(v))?;
            }
            "ALIAS" => {
                let name = self.name()?;
                self.must('=')?;
                let other = self.name()?;
                let Some(what) = self.names.get(&other).cloned() else { return self.before("the name stands for nothing") };
                self.declare(name, what)?;
            }
            "PARAM" => {
                let name = self.name()?;
                if !self.is('[') {
                    self.must('=')?;
                    let all = self.constants()?;
                    let n = self.keep(all)?;
                    return self.declare(name, Named::Parameter(n, 1, false));
                }
                let count = if *self.peek() == Token::Mark(']') { None } else { Some(self.whole()?) };
                self.must(']')?;
                self.must('=')?;
                self.must('{')?;
                let mut all = Vec::new();
                loop {
                    all.extend(self.constants()?);
                    if !self.is(',') {
                        break;
                    }
                }
                self.must('}')?;
                if count.is_some_and(|n| n != all.len()) {
                    return self.before("the array has another length");
                }
                let count = all.len();
                let first = self.add(all)?;
                self.declare(name, Named::Parameter(first, count, true))?;
            }
            _ => self.instruction(word)?,
        }
        Ok(())
    }

    /// The unit and the kind of a texture.
    fn texture(&mut self) -> Done<(usize, usize)> {
        self.must(',')?;
        if self.name()? != "texture" {
            return self.before("there should be a texture");
        }
        let unit = self.index_or_first(UNITS)?;
        self.must(',')?;
        let kind = match &self.name()?[..] {
            "1D" => 0,
            "2D" => 1,
            "CUBE" => 2,
            "3D" => 3,
            _ => return self.before("there is no such texture"),
        };
        if self.code.samples.iter().any(|s| s.0 == unit && s.1 != kind) {
            return self.before("a unit has one texture");
        }
        Ok((unit, kind))
    }

    fn instruction(&mut self, word: &str) -> Done<()> {
        let (op, saturated) = match word.strip_suffix("_SAT").filter(|_| self.pixel) {
            Some(op) => (op, true),
            None => (word, false),
        };
        // How many operands there are, and whether they are scalars.
        let (count, scalar) = match (op, self.pixel) {
            ("ARL", false) => {
                let to = self.address()?;
                self.must(',')?;
                let from = self.operand(true)?;
                let _ = writeln!(self.lines, "{to} = i32(floor({from}.x));");
                self.code.counts[1] += 1;
                return Ok(());
            }
            ("KIL", true) => {
                let from = self.operand(false)?;
                let _ = writeln!(self.lines, "if (any({from} < vec4f(0.0))) {{ discard; }}");
                self.code.counts[2] += 1;
                return Ok(());
            }
            ("ABS" | "FLR" | "FRC" | "LIT" | "MOV" | "SWZ", _) | ("TEX" | "TXB" | "TXP", true) => (1, false),
            ("EX2" | "LG2" | "RCP" | "RSQ", _) | ("COS" | "SIN" | "SCS", true) | ("EXP" | "LOG", false) => (1, true),
            ("ADD" | "DP3" | "DP4" | "DPH" | "DST" | "MAX" | "MIN" | "MUL" | "SGE" | "SLT" | "SUB" | "XPD", _) => (2, false),
            ("POW", _) => (2, true),
            ("MAD", _) | ("CMP" | "LRP", true) => (3, false),
            _ => return self.before("there is no such instruction"),
        };
        let (to, mask) = self.target()?;
        let mut from = Vec::new();
        if op == "SWZ" {
            self.must(',')?;
            let v = self.register()?;
            let mut parts = Vec::new();
            for _ in 0..4 {
                self.must(',')?;
                let sign = if self.is('-') { "-" } else { "" };
                self.is('+');
                parts.push(match self.next() {
                    Token::Number(n) if n == 0.0 || n == 1.0 => format!("{sign}{n:?}"),
                    Token::Name(n) if n.len() == 1 && letter(n.chars().next().unwrap_or(' '), self.pixel).is_some() => format!("{sign}{v}.{n}"),
                    _ => return self.before("that is no swizzle"),
                });
            }
            from.push(format!("vec4f({})", parts.join(", ")));
        } else {
            for _ in 0..count {
                self.must(',')?;
                from.push(self.operand(scalar)?);
            }
        }
        let part = |i: usize| from.get(i).map_or("", |s| &s[..]);
        let (a, b, c) = (part(0), part(1), part(2));
        let value = match op {
            "ABS" => format!("abs({a})"),
            "FLR" => format!("floor({a})"),
            "FRC" => format!("fract({a})"),
            "LIT" => format!("shine({a})"),
            "MOV" | "SWZ" => a.into(),
            "EX2" => format!("vec4f(exp2({a}.x))"),
            "LG2" => format!("vec4f(lg({a}.x))"),
            "RCP" => format!("vec4f(rcp({a}.x))"),
            "RSQ" => format!("vec4f(rsq({a}.x))"),
            "COS" => format!("vec4f(cos({a}.x))"),
            "SIN" => format!("vec4f(sin({a}.x))"),
            "SCS" => format!("vec4f(cos({a}.x), sin({a}.x), 0.0, 1.0)"),
            "EXP" => format!("vec4f(exp2(floor({a}.x)), fract({a}.x), exp2({a}.x), 1.0)"),
            "LOG" => format!("vec4f(floor(lg({a}.x)), abs({a}.x) * exp2(-floor(lg({a}.x))), lg({a}.x), 1.0)"),
            "ADD" => format!("{a} + {b}"),
            "SUB" => format!("{a} - {b}"),
            "MUL" => format!("{a} * {b}"),
            "MAX" => format!("max({a}, {b})"),
            "MIN" => format!("min({a}, {b})"),
            "DP3" => format!("vec4f(dot({a}.xyz, {b}.xyz))"),
            "DP4" => format!("vec4f(dot({a}, {b}))"),
            "DPH" => format!("vec4f(dot({a}.xyz, {b}.xyz) + {b}.w)"),
            "DST" => format!("vec4f(1.0, {a}.y * {b}.y, {a}.z, {b}.w)"),
            "XPD" => format!("vec4f(cross({a}.xyz, {b}.xyz), 1.0)"),
            "SGE" => format!("select(vec4f(0.0), vec4f(1.0), {a} >= {b})"),
            "SLT" => format!("select(vec4f(0.0), vec4f(1.0), {a} < {b})"),
            "POW" => format!("vec4f(power({a}.x, {b}.x))"),
            "MAD" => format!("{a} * {b} + {c}"),
            "LRP" => format!("mix({c}, {b}, {a})"),
            "CMP" => format!("select({c}, {b}, {a} < vec4f(0.0))"),
            _ => {
                let (unit, kind) = self.texture()?;
                match op {
                    "TXP" => self.code.texel(unit, kind, &format!("({a} / {a}.w)"), None),
                    "TXB" => self.code.texel(unit, kind, a, Some(&format!("{a}.w"))),
                    _ => self.code.texel(unit, kind, a, None),
                }
            }
        };
        let textured = matches!(op, "TEX" | "TXB" | "TXP");
        self.code.counts[if textured { 2 } else { 1 }] += 1;
        let value = if saturated { format!("saturate({value})") } else { value };
        if mask.len() == 4 {
            let _ = writeln!(self.lines, "{to} = {value};");
        } else {
            let parts: String = mask.iter().map(|i| format!(" {to}.{0} = value.{0};", LETTERS[*i])).collect();
            let _ = writeln!(self.lines, "{{ let value = {value};{parts} }}");
        }
        Ok(())
    }
}

/// Translate a program, whose first line says whether it is for fragments.
pub fn assemble(text: &str, pixel: bool) -> Done<Code> {
    let head = if pixel { "!!ARBfp1.0" } else { "!!ARBvp1.0" };
    let Some(rest) = text.strip_prefix(head) else { return Err((0, format!("the program does not begin with {head}"))) };
    let mut tokens = tokens(rest).map_err(|(at, why)| (at + head.len(), why))?;
    tokens.iter_mut().for_each(|t| t.0 += head.len());
    let mut r = Reader {
        tokens,
        at: 0,
        pixel,
        names: BTreeMap::new(),
        code: Code::default(),
        lines: String::new(),
        temporaries: 0,
        addresses: 0,
        fog: None,
    };
    loop {
        let word = r.name()?;
        if word == "END" {
            break;
        }
        r.statement(&word)?;
        r.must(';')?;
    }
    let mut start = String::new();
    (0..r.temporaries).for_each(|n| start += &format!("var R{n} = vec4f(0.0); "));
    (0..r.addresses).for_each(|n| start += &format!("var A{n} = 0i; "));
    let body = std::mem::take(&mut r.lines);
    if pixel {
        // Rows are counted from the bottom.
        start += "let pixelAt = vec4f(in.position.x, bitcast<f32>(pc.i[0].x) - in.position.y, in.position.zw);\n\
            var oC0 = vec4f(0.0); var oZ = vec4f(in.position.z); var oDepth = vec4f(0.0);\n";
        let mut end = String::from("oDepth = vec4f(oZ.z);\n");
        if let Some(fog) = r.fog {
            let d = r.code.need(11, 0);
            end += &format!("{{ let d = {d}.x; oC0 = vec4f(mix(u.fogColor.rgb, saturate(oC0.rgb), saturate({fog})), oC0.a); }}\n");
        }
        r.code.text = start + &body + &end;
    } else {
        start += &results();
        let end = if r.code.invariant {
            if !r.code.attributes.contains(&0) {
                r.code.attributes.push(0);
            }
            "let oEye = u.world * in.a13_0; oPos = u.projection * (u.view * oEye);\n"
        } else {
            // Depth goes from 0 to 1 there, and lines are moved a little.
            "let nudge = bitcast<vec4f>(vc.i[0]);\n\
                oPos = vec4f(oPos.xy - nudge.xy * oPos.w, (oPos.z + oPos.w) * 0.5, oPos.w);\n"
        };
        r.code.text = start + &body + end + "oFog = vec4f(oFog.x, 0.0, 0.0, 1.0);\n";
    }
    let c = &mut r.code;
    c.counts[0] = c.counts[1] + c.counts[2];
    c.counts[3] = (c.counts[2] != 0) as u32;
    (c.counts[4], c.counts[5]) = (r.temporaries, c.slots.len() as u32);
    (c.counts[6], c.counts[7]) = ((c.attributes.len() + c.needs.len()) as u32, r.addresses);
    c.attributes.sort();
    Ok(r.code)
}

/// The variables that a vertex stage has its results in.
fn results() -> String {
    let mut out = String::from("var oPos = vec4f(0.0, 0.0, 0.0, 1.0); var oFog = vec4f(0.0); var oSize = vec4f(1.0);");
    (0..4).for_each(|n| out += &format!(" var oD{n} = vec4f(0.0, 0.0, 0.0, 1.0);"));
    (0..UNITS).for_each(|n| out += &format!(" var oT{n} = vec4f(0.0, 0.0, 0.0, 1.0);"));
    out + "\n"
}
