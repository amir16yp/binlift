//! The class file format (JVMS chapter 4), as far as lifting needs it.

use anyhow::{bail, ensure, Context, Result};

pub const ACC_PUBLIC: u16 = 0x1;
pub const ACC_PRIVATE: u16 = 0x0002;
pub const ACC_STATIC: u16 = 0x0008;
pub const ACC_NATIVE: u16 = 0x0100;
pub const ACC_INTERFACE: u16 = 0x0200;
pub const ACC_ABSTRACT: u16 = 0x0400;

#[derive(Clone, Debug)]
pub enum Const {
    Empty,
    Utf8(String),
    Int(i32),
    Float(u32),
    Long(i64),
    Double(u64),
    Class(u16),
    String(u16),
    /// Class and name-and-type, of a field, method or interface method.
    Ref(u16, u16),
    NameType(u16, u16),
    Handle(u8, u16),
    MethodType(u16),
    /// Bootstrap method and name-and-type.
    Dynamic(u16, u16),
}

/// What only reflection reads, already in the form the library takes it apart
/// from: see `java/lang/reflect/Notes.java`.
#[derive(Clone, Debug, Default)]
pub struct Meta {
    pub signature: String,
    pub annotations: String,
    pub parameters: String,
    pub default: String,
    /// The classes that those name.
    pub names: Vec<String>,
}

impl Meta {
    fn read(&mut self, attribute: &str, body: &mut Reader, class: &Class) -> Result<()> {
        match attribute {
            "Signature" => {
                self.signature = class.utf8(body.u16()?).to_string();
                let parts = self.signature.split([';', '<', '>', ':', '(', ')', '[', '*', '+', '-', '^', '.']);
                self.names.extend(parts.filter_map(|p| p.strip_prefix('L')).map(String::from));
            }
            "RuntimeVisibleAnnotations" => self.annotations = self.list(body, class)?,
            "RuntimeVisibleParameterAnnotations" => {
                let lists = (0..body.u8()?).map(|_| self.list(body, class)).collect::<Result<Vec<_>>>()?;
                self.parameters = lists.join(";");
            }
            "AnnotationDefault" => self.default = self.value(body, class)?,
            _ => {}
        }
        Ok(())
    }

    fn list(&mut self, body: &mut Reader, class: &Class) -> Result<String> {
        let n = body.u16()?;
        let mut out = n.to_string();
        for _ in 0..n {
            out.push(',');
            out += &self.annotation(body, class)?;
        }
        Ok(out)
    }

    fn name(&mut self, desc: &str) -> String {
        if let Some(n) = desc.trim_start_matches('[').strip_prefix('L').and_then(|n| n.strip_suffix(';')) {
            self.names.push(n.into());
        }
        escape(desc)
    }

    fn annotation(&mut self, body: &mut Reader, class: &Class) -> Result<String> {
        let kind = self.name(class.utf8(body.u16()?));
        let n = body.u16()?;
        let mut out = format!("@{kind},{n}");
        for _ in 0..n {
            let name = escape(class.utf8(body.u16()?));
            out += &format!(",{name},{}", self.value(body, class)?);
        }
        Ok(out)
    }

    fn value(&mut self, body: &mut Reader, class: &Class) -> Result<String> {
        let tag = body.u8()?;
        Ok(match tag {
            b'B' | b'C' | b'D' | b'F' | b'I' | b'J' | b'S' | b'Z' => {
                // Fractions go as their bits.
                let v = match class.pool.get(body.u16()? as usize) {
                    Some(Const::Int(v)) => i64::from(*v),
                    Some(Const::Float(v)) => i64::from(*v),
                    Some(Const::Long(v)) => *v,
                    Some(Const::Double(v)) => *v as i64,
                    _ => bail!("an annotation's number is not one"),
                };
                format!("{}{v}", tag as char)
            }
            b's' => format!("s{}", escape(class.utf8(body.u16()?))),
            b'e' => {
                let kind = self.name(class.utf8(body.u16()?));
                format!("e{kind},{}", escape(class.utf8(body.u16()?)))
            }
            b'c' => format!("c{}", self.name(class.utf8(body.u16()?))),
            b'@' => self.annotation(body, class)?,
            b'[' => {
                let n = body.u16()?;
                let mut out = format!("[{n}");
                for _ in 0..n {
                    out.push(',');
                    out += &self.value(body, class)?;
                }
                out
            }
            _ => bail!("unknown kind of annotation value"),
        })
    }
}

/// Without the characters that the lists are made with.
fn escape(s: &str) -> String {
    let mut out = String::new();
    for unit in s.encode_utf16() {
        match char::from_u32(unit.into()) {
            Some(c) if c.is_ascii_graphic() && !",;%".contains(c) => out.push(c),
            _ => out += &format!("%{unit:04x}"),
        }
    }
    out
}

#[derive(Clone, Debug)]
pub struct Field {
    pub flags: u16,
    pub name: String,
    pub desc: String,
    /// The constant pool entry of a static field's first value.
    pub value: Option<u16>,
    pub meta: Meta,
}

#[derive(Clone, Debug)]
pub struct Handler {
    pub start: usize,
    pub end: usize,
    pub target: usize,
    pub class: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Code {
    pub max_stack: usize,
    pub max_locals: usize,
    pub bytes: Vec<u8>,
    pub handlers: Vec<Handler>,
    /// Where each line of the source begins.
    pub lines: Vec<(usize, u16)>,
}

#[derive(Clone, Debug)]
pub struct Method {
    pub flags: u16,
    pub name: String,
    pub desc: String,
    pub code: Option<Code>,
    pub meta: Meta,
}

#[derive(Clone, Debug, Default)]
pub struct Class {
    pub flags: u16,
    pub name: String,
    pub superclass: Option<String>,
    pub interfaces: Vec<String>,
    pub fields: Vec<Field>,
    pub methods: Vec<Method>,
    pub pool: Vec<Const>,
    /// Each a method handle and its static arguments.
    pub bootstraps: Vec<(u16, Vec<u16>)>,
    pub source: Option<String>,
    /// What a nested class was declared with.
    pub declared: Option<u16>,
    pub meta: Meta,
}

impl Class {
    pub fn utf8(&self, at: u16) -> &str {
        match self.pool.get(at as usize) {
            Some(Const::Utf8(s)) => s,
            _ => "",
        }
    }

    pub fn class_name(&self, at: u16) -> &str {
        match self.pool.get(at as usize) {
            Some(Const::Class(n)) => self.utf8(*n),
            _ => "",
        }
    }

    pub fn name_type(&self, at: u16) -> (&str, &str) {
        match self.pool.get(at as usize) {
            Some(Const::NameType(n, d)) => (self.utf8(*n), self.utf8(*d)),
            _ => ("", ""),
        }
    }

    /// Class, name and descriptor of a field or method reference.
    pub fn member(&self, at: u16) -> (String, String, String) {
        match self.pool.get(at as usize) {
            Some(Const::Ref(c, nt)) => {
                let (n, d) = self.name_type(*nt);
                (self.class_name(*c).into(), n.into(), d.into())
            }
            _ => Default::default(),
        }
    }

    pub fn add(&mut self, c: Const) -> u16 {
        self.pool.push(c);
        (self.pool.len() - 1) as u16
    }

    pub fn add_utf8(&mut self, s: &str) -> u16 {
        self.add(Const::Utf8(s.into()))
    }

    pub fn add_class(&mut self, name: &str) -> u16 {
        let n = self.add_utf8(name);
        self.add(Const::Class(n))
    }

    pub fn add_ref(&mut self, class: &str, name: &str, desc: &str) -> u16 {
        let c = self.add_class(class);
        let n = self.add_utf8(name);
        let d = self.add_utf8(desc);
        let nt = self.add(Const::NameType(n, d));
        self.add(Const::Ref(c, nt))
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        ensure!(self.0.len() >= n, "class file ends early");
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(self.take(2)?.try_into()?))
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_be_bytes(self.take(4)?.try_into()?))
    }
    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_be_bytes(self.take(8)?.try_into()?))
    }
}

/// The "modified UTF-8" of class files, which writes NUL in two bytes and
/// characters above U+FFFF as two surrogates.
fn modified_utf8(b: &[u8]) -> String {
    let mut units = vec![];
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let next = |k: usize| u16::from(b.get(i + k).copied().unwrap_or(0) & 0x3f);
        if c < 0x80 {
            units.push(u16::from(c));
            i += 1;
        } else if c & 0xe0 == 0xc0 {
            units.push(u16::from(c & 0x1f) << 6 | next(1));
            i += 2;
        } else {
            units.push(u16::from(c & 0x0f) << 12 | next(1) << 6 | next(2));
            i += 3;
        }
    }
    String::from_utf16_lossy(&units)
}

pub fn parse(bytes: &[u8]) -> Result<Class> {
    let mut r = Reader(bytes);
    ensure!(r.u32()? == 0xcafe_babe, "not a class file");
    r.u32()?;
    let count = r.u16()?;
    let mut class = Class { pool: vec![Const::Empty], ..Default::default() };
    while class.pool.len() < count as usize {
        let tag = r.u8()?;
        let c = match tag {
            1 => {
                let n = r.u16()? as usize;
                Const::Utf8(modified_utf8(r.take(n)?))
            }
            3 => Const::Int(r.u32()? as i32),
            4 => Const::Float(r.u32()?),
            5 => Const::Long(r.u64()? as i64),
            6 => Const::Double(r.u64()?),
            7 | 19 | 20 => Const::Class(r.u16()?),
            8 => Const::String(r.u16()?),
            9..=11 => Const::Ref(r.u16()?, r.u16()?),
            12 => Const::NameType(r.u16()?, r.u16()?),
            15 => Const::Handle(r.u8()?, r.u16()?),
            16 => Const::MethodType(r.u16()?),
            17 | 18 => Const::Dynamic(r.u16()?, r.u16()?),
            _ => bail!("unknown constant {tag}"),
        };
        class.pool.push(c);
        if tag == 5 || tag == 6 {
            class.pool.push(Const::Empty);
        }
    }
    class.flags = r.u16()?;
    let this = r.u16()?;
    class.name = class.class_name(this).to_string();
    let superclass = r.u16()?;
    class.superclass = (superclass != 0).then(|| class.class_name(superclass).to_string());
    for _ in 0..r.u16()? {
        let i = r.u16()?;
        class.interfaces.push(class.class_name(i).to_string());
    }
    for _ in 0..r.u16()? {
        let flags = r.u16()?;
        let name = class.utf8(r.u16()?).to_string();
        let desc = class.utf8(r.u16()?).to_string();
        let mut value = None;
        let mut meta = Meta::default();
        for (attribute, mut body) in attributes(&mut r, &class)? {
            meta.read(&attribute, &mut body, &class)?;
            if attribute == "ConstantValue" {
                value = Some(body.u16()?);
            }
        }
        class.fields.push(Field { flags, name, desc, value, meta });
    }
    for _ in 0..r.u16()? {
        let flags = r.u16()?;
        let name = class.utf8(r.u16()?).to_string();
        let desc = class.utf8(r.u16()?).to_string();
        let mut code = None;
        let mut meta = Meta::default();
        for (attribute, mut body) in attributes(&mut r, &class)? {
            meta.read(&attribute, &mut body, &class)?;
            if attribute == "Code" {
                let max_stack = body.u16()? as usize;
                let max_locals = body.u16()? as usize;
                let n = body.u32()? as usize;
                let bytes = body.take(n)?.to_vec();
                let mut handlers = vec![];
                for _ in 0..body.u16()? {
                    let (start, end, target) = (body.u16()? as usize, body.u16()? as usize, body.u16()? as usize);
                    let t = body.u16()?;
                    let class = (t != 0).then(|| class.class_name(t).to_string());
                    handlers.push(Handler { start, end, target, class });
                }
                let mut lines = vec![];
                for (attribute, mut body) in attributes(&mut body, &class)? {
                    if attribute == "LineNumberTable" {
                        for _ in 0..body.u16()? {
                            lines.push((body.u16()? as usize, body.u16()?));
                        }
                    }
                }
                code = Some(Code { max_stack, max_locals, bytes, handlers, lines });
            }
        }
        class.methods.push(Method { flags, name, desc, code, meta });
    }
    let mut meta = Meta::default();
    for (attribute, mut body) in attributes(&mut r, &class).context("class attributes")? {
        meta.read(&attribute, &mut body, &class)?;
        if attribute == "InnerClasses" {
            for _ in 0..body.u16()? {
                let (inner, _outer, _name, flags) = (body.u16()?, body.u16()?, body.u16()?, body.u16()?);
                if class.class_name(inner) == class.name {
                    class.declared = Some(flags);
                }
            }
        }
        if attribute == "SourceFile" {
            class.source = Some(class.utf8(body.u16()?).to_string());
        }
        if attribute == "BootstrapMethods" {
            for _ in 0..body.u16()? {
                let handle = body.u16()?;
                let args = (0..body.u16()?).map(|_| body.u16()).collect::<Result<_>>()?;
                class.bootstraps.push((handle, args));
            }
        }
    }
    class.meta = meta;
    Ok(class)
}

fn attributes<'a>(r: &mut Reader<'a>, class: &Class) -> Result<Vec<(String, Reader<'a>)>> {
    (0..r.u16()?)
        .map(|_| {
            let name = class.utf8(r.u16()?).to_string();
            let n = r.u32()? as usize;
            Ok((name, Reader(r.take(n)?)))
        })
        .collect()
}
