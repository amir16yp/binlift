//! `invokedynamic` becomes an ordinary call of bytecode that is written here:
//! string concatenation becomes a `StringBuilder`, and a lambda or method
//! reference becomes a class.

use crate::class::*;
use crate::ops;
use anyhow::{bail, Context, Result};

/// Bytecode under construction.
#[derive(Default)]
struct Asm(Vec<u8>);

impl Asm {
    fn op(&mut self, op: u8) {
        self.0.push(op);
    }
    fn with(&mut self, op: u8, index: u16) {
        self.0.push(op);
        self.0.extend(index.to_be_bytes());
    }
    fn load(&mut self, kind: char, local: usize) {
        let op = match kind {
            'J' => 0x16,
            'F' => 0x17,
            'D' => 0x18,
            'L' | '[' => 0x19,
            _ => 0x15,
        };
        self.0.extend([op, local as u8]);
    }
    fn ret(&mut self, kind: char) {
        self.op(match kind {
            'V' => 0xb1,
            'J' => 0xad,
            'F' => 0xae,
            'D' => 0xaf,
            'L' | '[' => 0xb0,
            _ => 0xac,
        });
    }
    fn method(self, flags: u16, name: &str, desc: &str) -> Method {
        let code = Code { max_stack: 64, max_locals: 256, bytes: self.0, ..Default::default() };
        Method { flags, name: name.into(), desc: desc.into(), code: Some(code), meta: Default::default() }
    }
}

/// The parameter types and the result type of a method descriptor.
pub fn signature(desc: &str) -> (Vec<&str>, &str) {
    let mut params = vec![];
    let mut at = 1;
    let b = desc.as_bytes();
    while at < b.len() && b[at] != b')' {
        let from = at;
        while b[at] == b'[' {
            at += 1;
        }
        if b[at] == b'L' {
            at += desc[at..].find(';').unwrap_or(0);
        }
        at += 1;
        params.push(&desc[from..at]);
    }
    (params, desc.get(at + 1..).unwrap_or("V"))
}

fn kind(t: &str) -> char {
    t.chars().next().unwrap_or('V')
}

fn wide(t: &str) -> usize {
    1 + usize::from(t == "J" || t == "D")
}

const BOXES: [(char, &str); 8] = [
    ('Z', "java/lang/Boolean"),
    ('B', "java/lang/Byte"),
    ('C', "java/lang/Character"),
    ('S', "java/lang/Short"),
    ('I', "java/lang/Integer"),
    ('J', "java/lang/Long"),
    ('F', "java/lang/Float"),
    ('D', "java/lang/Double"),
];

const PRIMITIVE_NAMES: [(char, &str); 8] = [
    ('Z', "boolean"),
    ('B', "byte"),
    ('C', "char"),
    ('S', "short"),
    ('I', "int"),
    ('J', "long"),
    ('F', "float"),
    ('D', "double"),
];

/// Turn the value on the stack, of type `from`, into one of type `to`.
fn convert(class: &mut Class, a: &mut Asm, from: &str, to: &str) {
    let (f, t) = (kind(from), kind(to));
    let reference = |c| c == 'L' || c == '[';
    if t == 'V' {
        if f != 'V' {
            a.op(if wide(from) == 2 { 0x58 } else { 0x57 });
        }
        return;
    }
    if reference(f) && reference(t) {
        if to != "Ljava/lang/Object;" {
            let name = if t == 'L' { &to[1..to.len() - 1] } else { to };
            let c = class.add_class(name);
            a.with(0xc0, c);
        }
    } else if reference(t) {
        if let Some((_, b)) = BOXES.iter().find(|b| b.0 == f) {
            let r = class.add_ref(b, "valueOf", &format!("({f})L{b};"));
            a.with(0xb8, r);
        }
    } else if reference(f) {
        // Unboxed by what the reference says it is, or else by what is wanted.
        let found = BOXES.iter().find(|b| from == format!("L{};", b.1));
        let (p, b) = *found.unwrap_or_else(|| BOXES.iter().find(|b| b.0 == t).expect("primitive"));
        let c = class.add_class(b);
        a.with(0xc0, c);
        let name = PRIMITIVE_NAMES.iter().find(|n| n.0 == p).expect("primitive").1;
        let r = class.add_ref(b, &format!("{name}Value"), &format!("(){p}"));
        a.with(0xb6, r);
        convert(class, a, &p.to_string(), to);
    } else {
        let stack = |c| match c {
            'J' => 1,
            'F' => 2,
            'D' => 3,
            _ => 0,
        };
        let op = match (stack(f), stack(t)) {
            (0, 1) => 0x85,
            (0, 2) => 0x86,
            (0, 3) => 0x87,
            (1, 2) => 0x89,
            (1, 3) => 0x8a,
            (2, 3) => 0x8d,
            _ => return,
        };
        a.op(op);
    }
}

fn string_constant(class: &mut Class, s: &str) -> u16 {
    let n = class.add_utf8(s);
    class.add(Const::String(n))
}

/// Replace every `invokedynamic` of `class` by a call. The classes of lambdas
/// are returned; what cannot be done is listed in `missing`.
pub fn rewrite(class: &mut Class, missing: &mut Vec<String>) -> Result<Vec<Class>> {
    let mut made = vec![];
    let mut added = vec![];
    for m in 0..class.methods.len() {
        let Some(mut code) = class.methods[m].code.take() else { continue };
        let mut pc = 0;
        while pc < code.bytes.len() {
            let len = ops::length(&code.bytes, pc).with_context(|| format!("bad code in {}", class.name))?;
            if code.bytes[pc] == 0xba {
                let index = u16::from_be_bytes([code.bytes[pc + 1], code.bytes[pc + 2]]);
                let number = format!("{}$$site{}", class.name, made.len() + added.len());
                let call = site(class, index, &number, &mut made, &mut added)?;
                let call = match call {
                    Ok(call) => call,
                    Err(what) => {
                        let text = format!("{what} in {}.{}", class.name, class.methods[m].name);
                        missing.push(text);
                        // A call of a class that is not there, which throws.
                        let (_, desc) = match class.pool.get(index as usize) {
                            Some(Const::Dynamic(_, nt)) => class.name_type(*nt),
                            _ => bail!("bad invokedynamic"),
                        };
                        let desc = desc.to_string();
                        class.add_ref("missing/Dynamic", "call", &desc)
                    }
                };
                let [high, low] = call.to_be_bytes();
                code.bytes[pc..pc + 5].copy_from_slice(&[0xb8, high, low, 0, 0]);
            }
            pc += len;
        }
        class.methods[m].code = Some(code);
    }
    class.methods.extend(added);
    Ok(made)
}

/// The reference that replaces one site, or why there is none.
fn site(
    class: &mut Class,
    index: u16,
    name: &str,
    made: &mut Vec<Class>,
    added: &mut Vec<Method>,
) -> Result<std::result::Result<u16, String>> {
    let Some(Const::Dynamic(bootstrap, nt)) = class.pool.get(index as usize).cloned() else {
        bail!("bad invokedynamic");
    };
    let (method_name, desc) = class.name_type(nt);
    let (method_name, desc) = (method_name.to_string(), desc.to_string());
    let (handle, args) = class.bootstraps.get(bootstrap as usize).cloned().context("missing bootstrap")?;
    let Some(Const::Handle(_, target)) = class.pool.get(handle as usize).cloned() else {
        bail!("bad bootstrap");
    };
    let (factory, factory_method, _) = class.member(target);
    let (params, result) = signature(&desc);
    let mut a = Asm::default();
    match (factory.as_str(), factory_method.as_str()) {
        ("java/lang/invoke/StringConcatFactory", _) => {
            let recipe = match args.first().and_then(|&r| class.pool.get(r as usize)) {
                Some(Const::String(s)) => class.utf8(*s).to_string(),
                _ => "\u{1}".repeat(params.len()),
            };
            let builder = "java/lang/StringBuilder";
            let b = class.add_class(builder);
            a.with(0xbb, b);
            a.op(0x59);
            let init = class.add_ref(builder, "<init>", "()V");
            a.with(0xb7, init);
            let (mut local, mut param, mut constant) = (0, 0, 1);
            let mut text = String::new();
            let append = |class: &mut Class, a: &mut Asm, t: &str| {
                let t = match kind(t) {
                    'B' | 'S' => "I",
                    'L' if t != "Ljava/lang/String;" => "Ljava/lang/Object;",
                    '[' => "Ljava/lang/Object;",
                    _ => t,
                };
                let r = class.add_ref(builder, "append", &format!("({t})L{builder};"));
                a.with(0xb6, r);
            };
            for c in recipe.chars().map(Some).chain([None]) {
                if !matches!(c, Some('\u{1}' | '\u{2}') | None) {
                    text.extend(c);
                    continue;
                }
                if !text.is_empty() {
                    let s = string_constant(class, &text);
                    a.with(0x13, s);
                    append(class, &mut a, "Ljava/lang/String;");
                    text.clear();
                }
                match c {
                    Some('\u{1}') => {
                        let t = params.get(param).context("bad recipe")?;
                        a.load(kind(t), local);
                        append(class, &mut a, t);
                        local += wide(t);
                        param += 1;
                    }
                    Some(_) => {
                        let at = *args.get(constant).context("bad recipe")?;
                        constant += 1;
                        a.with(0x13, at);
                        let t = match class.pool.get(at as usize) {
                            Some(Const::Int(_)) => "I",
                            Some(Const::Float(_)) => "F",
                            _ => "Ljava/lang/String;",
                        };
                        append(class, &mut a, t);
                    }
                    None => {}
                }
            }
            let done = class.add_ref(builder, "toString", "()Ljava/lang/String;");
            a.with(0xb6, done);
            a.op(0xb0);
            let short = name.rsplit('$').next().unwrap_or_default().to_string();
            added.push(a.method(ACC_STATIC | ACC_PRIVATE, &short, &desc));
            Ok(Ok(class.add_ref(&class.name.clone(), &short, &desc)))
        }
        ("java/lang/invoke/LambdaMetafactory", "metafactory" | "altMetafactory") => {
            let method_desc = |class: &Class, at: u16| match class.pool.get(at as usize) {
                Some(Const::MethodType(d)) => class.utf8(*d).to_string(),
                _ => String::new(),
            };
            let erased = method_desc(class, args[0]);
            let dynamic = method_desc(class, args[2]);
            let Some(Const::Handle(how, implementation)) = class.pool.get(args[1] as usize).cloned() else {
                bail!("bad lambda");
            };
            let (owner, target, target_desc) = class.member(implementation);
            let interface = result.trim_start_matches('L').trim_end_matches(';').to_string();
            let mut lambda = Class {
                name: name.into(),
                superclass: Some("java/lang/Object".into()),
                interfaces: vec![interface],
                pool: vec![Const::Empty],
                ..Default::default()
            };
            // The factory keeps what is captured.
            let c = lambda.add_class(name);
            let mut make = Asm::default();
            let total: usize = params.iter().map(|t| wide(t)).sum();
            make.with(0xbb, c);
            make.0.extend([0x3a, total as u8]);
            let mut local = 0;
            let mut run = Asm::default();
            for (i, t) in params.iter().enumerate() {
                let field = format!("c{i}");
                lambda.fields.push(Field { flags: 0, name: field.clone(), desc: t.to_string(), value: None, meta: Default::default() });
                let r = lambda.add_ref(name, &field, t);
                make.load('L', total);
                make.load(kind(t), local);
                make.with(0xb5, r);
                local += wide(t);
            }
            make.load('L', total);
            make.op(0xb0);
            lambda.methods.push(make.method(ACC_STATIC, "make", &format!("({})L{name};", params.concat())));

            let (arguments, returned) = signature(&erased);
            let (refined, _) = signature(&dynamic);
            // What the target takes: its receiver, if it has one, and its parameters.
            let (target_params, target_result) = signature(&target_desc);
            let receiver = format!("L{owner};");
            let mut wanted: Vec<&str> = vec![];
            if matches!(how, 5 | 7 | 9) {
                wanted.push(&receiver);
            }
            wanted.extend(target_params);
            let constructs = how == 8;
            if constructs {
                let o = lambda.add_class(&owner);
                run.with(0xbb, o);
                run.op(0x59);
            }
            // Each is made what the target takes while it is on top.
            let mut at = 0;
            for (i, t) in params.iter().enumerate() {
                let r = lambda.add_ref(name, &format!("c{i}"), t);
                run.load('L', 0);
                run.with(0xb4, r);
                if let Some(w) = wanted.get(at) {
                    convert(&mut lambda, &mut run, t, w);
                }
                at += 1;
            }
            let mut local = 1;
            for (i, t) in arguments.iter().enumerate() {
                run.load(kind(t), local);
                local += wide(t);
                let refined = refined.get(i).copied().unwrap_or(t);
                if let Some(w) = wanted.get(at) {
                    convert(&mut lambda, &mut run, t, refined);
                    convert(&mut lambda, &mut run, refined, w);
                }
                at += 1;
            }
            let r = lambda.add_ref(&owner, &target, &target_desc);
            run.with(
                match how {
                    6 => 0xb8,
                    7 | 8 => 0xb7,
                    9 => 0xb9,
                    _ => 0xb6,
                },
                r,
            );
            if how == 9 {
                run.0.extend([1, 0]);
            }
            let produced = if constructs { receiver.as_str() } else { target_result };
            convert(&mut lambda, &mut run, produced, returned);
            run.ret(kind(returned));
            lambda.methods.push(run.method(0, &method_name, &erased));
            let call = class.add_ref(name, "make", &format!("({})L{name};", params.concat()));
            made.push(lambda);
            Ok(Ok(call))
        }
        ("java/lang/runtime/ObjectMethods", "bootstrap") => {
            let record = match args.first() {
                Some(&at) => class.class_name(at).to_string(),
                None => bail!("bad record"),
            };
            let names = match args.get(1).and_then(|&a| class.pool.get(a as usize)) {
                Some(Const::String(s)) => class.utf8(*s).to_string(),
                _ => String::new(),
            };
            let mut fields = vec![];
            for &at in args.iter().skip(2) {
                let Some(Const::Handle(_, r)) = class.pool.get(at as usize) else { bail!("bad record") };
                let r = *r;
                fields.push((r, class.member(r).2));
            }
            let names: Vec<&str> = names.split(';').collect();
            // The value of a component of the record in `local`, as an object.
            let value = |class: &mut Class, a: &mut Asm, local: usize, i: usize| {
                let (r, t): &(u16, String) = &fields[i];
                a.load('L', local);
                if local != 0 {
                    let c = class.add_class(&record);
                    a.with(0xc0, c);
                }
                a.with(0xb4, *r);
                convert(class, a, t, "Ljava/lang/Object;");
            };
            match method_name.as_str() {
                "toString" => {
                    let builder = "java/lang/StringBuilder";
                    let b = class.add_class(builder);
                    a.with(0xbb, b);
                    a.op(0x59);
                    let init = class.add_ref(builder, "<init>", "()V");
                    a.with(0xb7, init);
                    let text = class.add_ref(builder, "append", &format!("(Ljava/lang/String;)L{builder};"));
                    let object = class.add_ref(builder, "append", &format!("(Ljava/lang/Object;)L{builder};"));
                    let simple = record.rsplit(['/', '$']).next().unwrap_or_default();
                    let mut lead = format!("{simple}[");
                    for (i, n) in names.iter().take(fields.len()).enumerate() {
                        let s = string_constant(class, &format!("{lead}{n}="));
                        a.with(0x13, s);
                        a.with(0xb6, text);
                        value(class, &mut a, 0, i);
                        a.with(0xb6, object);
                        lead = ", ".into();
                    }
                    let s = string_constant(class, if fields.is_empty() { &lead } else { "" });
                    a.with(0x13, s);
                    a.with(0xb6, text);
                    let s = string_constant(class, "]");
                    a.with(0x13, s);
                    a.with(0xb6, text);
                    let done = class.add_ref(builder, "toString", "()Ljava/lang/String;");
                    a.with(0xb6, done);
                    a.op(0xb0);
                }
                "hashCode" => {
                    let hash = class.add_ref("java/util/Objects", "hashCode", "(Ljava/lang/Object;)I");
                    a.op(0x03);
                    for i in 0..fields.len() {
                        a.0.extend([0x10, 31, 0x68]);
                        value(class, &mut a, 0, i);
                        a.with(0xb8, hash);
                        a.op(0x60);
                    }
                    a.op(0xac);
                }
                _ => {
                    let c = class.add_class(&record);
                    a.load('L', 1);
                    a.with(0xc1, c);
                    a.0.extend([0x9a, 0, 5, 0x03, 0xac]);
                    let same = class.add_ref("java/util/Objects", "equals", "(Ljava/lang/Object;Ljava/lang/Object;)Z");
                    a.op(0x04);
                    for i in 0..fields.len() {
                        value(class, &mut a, 0, i);
                        value(class, &mut a, 1, i);
                        a.with(0xb8, same);
                        a.op(0x7e);
                    }
                    a.op(0xac);
                }
            }
            let short = name.rsplit('$').next().unwrap_or_default().to_string();
            added.push(a.method(ACC_STATIC | ACC_PRIVATE, &short, &desc));
            Ok(Ok(class.add_ref(&class.name.clone(), &short, &desc)))
        }
        ("java/lang/runtime/SwitchBootstraps", "typeSwitch" | "enumSwitch") => {
            // The first label at or after the second argument that fits the
            // first; -1 for null.
            a.load('L', 0);
            a.0.extend([0xc7, 0, 5, 0x02, 0xac]);
            for (i, &at) in args.iter().enumerate() {
                let mut test = Asm::default();
                match class.pool.get(at as usize).cloned() {
                    Some(Const::Class(n)) => {
                        let label = class.utf8(n).to_string();
                        let c = class.add_class(&label);
                        test.load('L', 0);
                        test.with(0xc1, c);
                    }
                    Some(Const::String(_)) => {
                        test.with(0x13, at);
                        test.load('L', 0);
                        if factory_method == "enumSwitch" {
                            let e = class.add_class("java/lang/Enum");
                            test.with(0xc0, e);
                            let get = class.add_ref("java/lang/Enum", "name", "()Ljava/lang/String;");
                            test.with(0xb6, get);
                        }
                        let same = class.add_ref("java/lang/String", "equals", "(Ljava/lang/Object;)Z");
                        test.with(0xb6, same);
                    }
                    Some(Const::Int(_)) => {
                        test.with(0x13, at);
                        let boxed = class.add_ref("java/lang/Integer", "valueOf", "(I)Ljava/lang/Integer;");
                        test.with(0xb8, boxed);
                        test.load('L', 0);
                        let same = class.add_ref("java/lang/Object", "equals", "(Ljava/lang/Object;)Z");
                        test.with(0xb6, same);
                    }
                    _ => return Ok(Err("a pattern switch with labels that are not supported".into())),
                }
                // Past this label: its test, ifeq, sipush and ireturn.
                let past = (test.0.len() + 3 + 3 + 1) as u16;
                a.load('I', 1);
                a.with(0x11, i as u16);
                a.with(0xa3, past + 3);
                a.0.extend(test.0);
                a.with(0x99, 7);
                a.with(0x11, i as u16);
                a.op(0xac);
            }
            a.with(0x11, args.len() as u16);
            a.op(0xac);
            let short = name.rsplit('$').next().unwrap_or_default().to_string();
            added.push(a.method(ACC_STATIC | ACC_PRIVATE, &short, &desc));
            Ok(Ok(class.add_ref(&class.name.clone(), &short, &desc)))
        }
        _ => Ok(Err(format!("invokedynamic of {factory}.{factory_method}"))),
    }
}

/// The descriptor of the one method through which reflection reaches the
/// members of a class.
pub const REFLECT: &str = "(ILjava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;";

/// Take the object on the stack as a value of type `to`, as reflection does:
/// any number does for a wider primitive.
fn unbox(class: &mut Class, a: &mut Asm, to: &str) {
    let (owner, method, made, then) = match kind(to) {
        'Z' => ("java/lang/Boolean", "booleanValue", "()Z", None),
        'C' => ("java/lang/Character", "charValue", "()C", None),
        'J' => ("java/lang/Number", "longValue", "()J", None),
        'F' => ("java/lang/Number", "floatValue", "()F", None),
        'D' => ("java/lang/Number", "doubleValue", "()D", None),
        'B' => ("java/lang/Number", "intValue", "()I", Some(0x91)),
        'S' => ("java/lang/Number", "intValue", "()I", Some(0x93)),
        'I' => ("java/lang/Number", "intValue", "()I", None),
        _ => return convert(class, a, "Ljava/lang/Object;", to),
    };
    let c = class.add_class(owner);
    a.with(0xc0, c);
    let r = class.add_ref(owner, method, made);
    a.with(0xb6, r);
    if let Some(op) = then {
        a.op(op);
    }
}

/// Give `class` a method that reads and writes its fields and calls its
/// methods and constructors by number, with their values as objects. Returns
/// the list of what the numbers stand for, a line each: kind, flags, name and
/// descriptor.
pub fn reflect(class: &mut Class, public: bool) -> String {
    const SYNTHETIC: u16 = 0x1000;
    let owner = class.name.clone();
    let interface = class.flags & ACC_INTERFACE != 0;
    let dash = |s: &str| if s.is_empty() { "-".to_string() } else { s.to_string() };
    let notes = |m: &Meta| format!("{} {} {} {}", dash(&m.signature), dash(&m.annotations), dash(&m.parameters), dash(&m.default));
    // The library shows what it makes public, and not how it works.
    let shown = |flags: u16| flags & SYNTHETIC == 0 && (!public || flags & ACC_PUBLIC != 0);
    let mut list = format!("T 0 . . {}\n", notes(&class.meta));
    let mut names = class.meta.names.clone();
    let mut members = vec![];
    for f in class.fields.iter().filter(|f| shown(f.flags)) {
        names.extend(f.meta.names.clone());
        members.push(('F', f.flags, f.name.clone(), f.desc.clone(), notes(&f.meta)));
    }
    for m in class.methods.iter().filter(|m| shown(m.flags) && m.name != "<clinit>" && !m.name.contains("$$")) {
        names.extend(m.meta.names.clone());
        let kind = if m.name == "<init>" { 'C' } else { 'M' };
        members.push((kind, m.flags, m.name.clone(), m.desc.clone(), notes(&m.meta)));
    }
    let mut a = Asm::default();
    // So that the program has the classes that only those name.
    for name in names {
        class.add_class(&name);
    }
    for (i, (what, flags, name, desc, notes)) in members.iter().enumerate() {
        list += &format!("{what} {flags} {name} {desc} {notes}\n");
        let is_static = flags & ACC_STATIC != 0;
        let mut body = Asm::default();
        let take_self = |class: &mut Class, body: &mut Asm| {
            body.load('L', 1);
            let c = class.add_class(&owner);
            body.with(0xc0, c);
        };
        match what {
            'F' => {
                let r = class.add_ref(&owner, name, desc);
                // With arguments it writes, without it reads.
                let mut write = Asm::default();
                if !is_static {
                    take_self(class, &mut write);
                }
                write.load('L', 2);
                write.0.extend([0x03, 0x32]);
                unbox(class, &mut write, desc);
                write.with(if is_static { 0xb3 } else { 0xb5 }, r);
                write.0.extend([0x01, 0xb0]);
                body.load('L', 2);
                body.with(0xc6, write.0.len() as u16 + 3);
                body.0.extend(write.0);
                if !is_static {
                    take_self(class, &mut body);
                }
                body.with(if is_static { 0xb2 } else { 0xb4 }, r);
                convert(class, &mut body, desc, "Ljava/lang/Object;");
                body.op(0xb0);
            }
            _ => {
                if *what == 'C' && class.flags & (ACC_ABSTRACT | ACC_INTERFACE) != 0 {
                    continue;
                }
                let (params, result) = signature(desc);
                if *what == 'C' {
                    let c = class.add_class(&owner);
                    body.with(0xbb, c);
                    body.op(0x59);
                } else if !is_static {
                    take_self(class, &mut body);
                }
                for (k, t) in params.iter().enumerate() {
                    body.load('L', 2);
                    body.with(0x11, k as u16);
                    body.op(0x32);
                    unbox(class, &mut body, t);
                }
                let r = class.add_ref(&owner, name, desc);
                if *what == 'C' || (!is_static && flags & ACC_PRIVATE != 0) {
                    body.with(0xb7, r);
                } else if is_static {
                    body.with(0xb8, r);
                } else if interface {
                    body.with(0xb9, r);
                    body.0.extend([1, 0]);
                } else {
                    body.with(0xb6, r);
                }
                if *what == 'C' {
                } else if result == "V" {
                    body.op(0x01);
                } else {
                    convert(class, &mut body, result, "Ljava/lang/Object;");
                }
                body.op(0xb0);
            }
        }
        a.load('I', 0);
        a.with(0x11, i as u16);
        a.with(0xa0, body.0.len() as u16 + 3);
        a.0.extend(body.0);
    }
    a.0.extend([0x01, 0xb0]);
    class.methods.push(a.method(ACC_STATIC, "$$reflect", REFLECT));
    list
}

/// The class of `java.lang.reflect.Proxy` objects for one interface: each of
/// `methods`, with the interface that declares it, asks the object's handler.
pub fn proxy(name: &str, methods: &[(String, String, String)]) -> Class {
    let mut class = Class {
        flags: 0x1011,
        name: format!("{name}$$Proxy"),
        superclass: Some("java/lang/reflect/Proxy".into()),
        interfaces: vec![name.into()],
        pool: vec![Const::Empty],
        ..Default::default()
    };
    for (from, method, desc) in methods {
        let (params, result) = signature(desc);
        let mut a = Asm::default();
        a.load('L', 0);
        let from = class.add_class(from);
        a.with(0x13, from);
        for text in [method, desc] {
            let utf8 = class.add_utf8(text);
            let string = class.add(Const::String(utf8));
            a.with(0x13, string);
        }
        a.with(0x11, params.len() as u16);
        let object = class.add_class("java/lang/Object");
        a.with(0xbd, object);
        let mut local = 1;
        for (i, t) in params.iter().enumerate() {
            a.op(0x59);
            a.with(0x11, i as u16);
            a.load(kind(t), local);
            local += wide(t);
            convert(&mut class, &mut a, t, "Ljava/lang/Object;");
            a.op(0x53);
        }
        let call = class.add_ref(
            "java/lang/reflect/Proxy",
            "call",
            "(Ljava/lang/reflect/Proxy;Ljava/lang/Class;Ljava/lang/String;Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/Object;",
        );
        a.with(0xb8, call);
        if result == "V" {
            a.op(0x57);
        } else {
            unbox(&mut class, &mut a, result);
        }
        a.ret(kind(result));
        class.methods.push(a.method(ACC_PUBLIC, method, desc));
    }
    class
}
