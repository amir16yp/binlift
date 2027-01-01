//! The whole program: which classes there are, their layout, and the tables
//! that the runtime reads.

use crate::class::*;
use crate::emit::{self, global, Ty};
use crate::{jar, synth};
use anyhow::{bail, Context, Result};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub(crate) struct Program {
    /// Whether a method of the program is written in C.
    pub natives: bool,
    /// The C that is linked into it.
    pub native_source: String,
    declared: std::collections::HashSet<String>,
    pub classes: BTreeMap<String, Class>,
    strings: Vec<String>,
    string_ids: HashMap<String, usize>,
    selectors: HashMap<(String, String), usize>,
    /// Array classes that are referred to, by name.
    arrays: BTreeSet<String>,
    vtables: HashMap<String, Vec<(String, String, Option<String>)>>,
    pub missing: BTreeSet<String>,
    /// C strings of the module.
    text: String,
    texts: usize,
    /// Whether loops let other threads run.
    pub preempt: bool,
}

impl Program {
    pub fn string(&mut self, s: &str) -> usize {
        if let Some(&n) = self.string_ids.get(s) {
            return n;
        }
        self.strings.push(s.into());
        self.string_ids.insert(s.into(), self.strings.len() - 1);
        self.strings.len() - 1
    }

    /// The function `name`, if the program's C has it, and null otherwise.
    pub fn linked(&mut self, name: &str) -> String {
        let named = |c: char| c.is_ascii_alphanumeric() || c == '_';
        if !self.native_source.split(|c| !named(c)).any(|word| word == name) {
            return "null".into();
        }
        if self.declared.insert(name.into()) {
            let _ = writeln!(self.text, "declare void @{name}()");
        }
        format!("@{name}")
    }

    pub fn cstring(&mut self, s: &str) -> String {
        self.texts += 1;
        let bytes: String = s.bytes().chain([0]).map(|b| format!("\\{b:02X}")).collect();
        let _ = writeln!(self.text, "@cs.{} = private constant [{} x i8] c\"{bytes}\"", self.texts, s.len() + 1);
        format!("@cs.{}", self.texts)
    }

    pub fn selector(&mut self, name: &str, desc: &str) -> usize {
        let next = self.selectors.len();
        *self.selectors.entry((name.into(), desc.into())).or_insert(next)
    }

    /// The descriptor of a class of the program, which `name` may be of arrays.
    pub fn class_global(&mut self, name: &str) -> String {
        if name.starts_with('[') {
            let mut n = name;
            while n.starts_with('[') {
                self.arrays.insert(n.into());
                n = &n[1..];
            }
        }
        global(&format!("C:{name}"))
    }

    /// The class and its superclasses.
    fn chain(&self, name: &str) -> Vec<&Class> {
        let mut out = vec![];
        let mut at = self.classes.get(name);
        while let Some(c) = at {
            out.push(c);
            at = c.superclass.as_ref().and_then(|s| self.classes.get(s));
        }
        out
    }

    /// Every interface of a class, nearest first.
    fn interfaces(&self, name: &str) -> Vec<&Class> {
        let mut queue: Vec<&String> = self.chain(name).iter().flat_map(|c| &c.interfaces).collect();
        let mut out: Vec<&Class> = vec![];
        let mut i = 0;
        while i < queue.len() {
            if let Some(c) = self.classes.get(queue[i]) {
                if !out.iter().any(|o| o.name == c.name) {
                    out.push(c);
                    queue.extend(&c.interfaces);
                }
            }
            i += 1;
        }
        out
    }

    pub fn find_method(&self, class: &str, name: &str, desc: &str) -> Option<(String, Method)> {
        let chain = self.chain(class);
        let found = |c: &&Class| {
            c.methods.iter().find(|m| m.name == name && m.desc == desc).map(|m| (c.name.clone(), m.clone()))
        };
        let own = chain.iter().find_map(found);
        own.or_else(|| {
            // A default method, or else an abstract one.
            let all = self.interfaces(class);
            let concrete = all.iter().filter_map(&found).find(|(_, m)| m.code.is_some());
            concrete.or_else(|| all.iter().find_map(found))
        })
    }

    /// The class that declares a field, and its position in that class's
    /// structure, which begins with its superclass's.
    pub fn find_field(&self, class: &str, name: &str) -> Option<(String, usize)> {
        let all = self.chain(class).into_iter().chain(self.interfaces(class));
        for c in all {
            let mut position = 1;
            for f in &c.fields {
                if f.name == name {
                    return Some((c.name.clone(), position));
                }
                position += usize::from(f.flags & ACC_STATIC == 0);
            }
        }
        None
    }

    /// The virtual methods of a class: name, descriptor, and the class whose
    /// code runs.
    fn vtable(&mut self, name: &str) -> Vec<(String, String, Option<String>)> {
        if let Some(t) = self.vtables.get(name) {
            return t.clone();
        }
        let Some(c) = self.classes.get(name) else { return vec![] };
        let superclass = c.superclass.clone();
        let own: Vec<(String, String, bool)> = c
            .methods
            .iter()
            .filter(|m| m.flags & (ACC_STATIC | ACC_PRIVATE) == 0 && !m.name.starts_with('<'))
            .map(|m| (m.name.clone(), m.desc.clone(), m.code.is_some() || m.flags & ACC_NATIVE != 0))
            .collect();
        let mut table = superclass.map_or(vec![], |s| self.vtable(&s));
        for (n, d, has_code) in own {
            let code = has_code.then(|| name.to_string());
            match table.iter_mut().find(|e| e.0 == n && e.1 == d) {
                Some(e) => e.2 = code,
                None => table.push((n, d, code)),
            }
        }
        let inherited: Vec<(String, String, bool, String)> = self
            .interfaces(name)
            .iter()
            .flat_map(|i| {
                i.methods
                    .iter()
                    .filter(|m| m.flags & (ACC_STATIC | ACC_PRIVATE) == 0 && !m.name.starts_with('<'))
                    .map(|m| (m.name.clone(), m.desc.clone(), m.code.is_some(), i.name.clone()))
            })
            .collect();
        for (n, d, has_code, from) in inherited {
            let code = has_code.then_some(from);
            match table.iter_mut().find(|e| e.0 == n && e.1 == d) {
                Some(e) if e.2.is_none() => e.2 = code,
                Some(_) => {}
                None => table.push((n, d, code)),
            }
        }
        self.vtables.insert(name.into(), table.clone());
        table
    }

    pub fn slot(&mut self, class: &str, name: &str, desc: &str) -> Option<usize> {
        self.vtable(class).iter().position(|e| e.0 == name && e.1 == desc)
    }

    /// Whether using the class must first run initialisers.
    pub fn needs_init(&self, class: &str) -> bool {
        self.chain(class).iter().any(|c| {
            c.methods.iter().any(|m| m.name == "<clinit>")
                || c.fields.iter().any(|f| f.flags & ACC_STATIC != 0 && f.value.is_some() && f.desc.starts_with('L'))
        })
    }
}

/// A program as LLVM IR.
pub struct Lifted {
    /// The class with `main`, by its internal name.
    pub main: String,
    pub module: String,
    pub classes: usize,
    pub methods: usize,
    /// Whether it opens windows.
    pub graphical: bool,
    /// Whether some of it is written in C.
    pub natives: bool,
    /// Whether that C has a `JNI_OnLoad`.
    pub onload: bool,
    /// What it uses that nothing stands in for.
    pub missing: Vec<String>,

}

/// The classes of `file`, and of the class files beside a class file.
fn read_program(
    file: &Path,
    class_path: &[PathBuf],
    resources: &mut Vec<(String, Vec<u8>)>,
) -> Result<(Vec<Class>, Option<String>)> {
    let bytes = std::fs::read(file).with_context(|| format!("cannot read {}", file.display()))?;
    let mut classes = vec![];
    let main;
    if crate::is_class(&bytes) {
        let first = crate::class::parse(&bytes)?;
        main = Some(first.name.clone());
        let stem = first.name.rsplit('/').next().unwrap_or_default().to_string();
        // Its nested classes and the others of its folder.
        let folder = file.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let package = first.name.strip_suffix(&stem).unwrap_or_default().to_string();
        classes.push(first);
        for entry in std::fs::read_dir(folder)? {
            let path = entry?.path();
            if path.extension().is_some_and(|e| e == "class") && path.file_name() != file.file_name() {
                let c = crate::class::parse(&std::fs::read(&path)?)?;
                if c.name.starts_with(&package) {
                    classes.push(c);
                }
            }
        }
    } else {
        main = read_jar(&bytes, &mut classes, resources)?.0;
    }
    // The libraries: those named, and those that the jar's manifest names.
    let mut libraries = class_path.to_vec();
    if !crate::is_class(&bytes) {
        let folder = file.parent().unwrap_or(Path::new(""));
        let listed = read_jar(&bytes, &mut vec![], &mut vec![])?.1;
        libraries.extend(listed.iter().map(|p| folder.join(p)).filter(|p| p.is_file()));
    }
    for library in libraries {
        let bytes = std::fs::read(&library).with_context(|| format!("cannot read {}", library.display()))?;
        read_jar(&bytes, &mut classes, resources).with_context(|| library.display().to_string())?;
    }
    Ok((classes, main))
}

/// The classes and files of a jar, and what its manifest says of the class to
/// start and of the other jars it needs.
fn read_jar(
    bytes: &[u8],
    classes: &mut Vec<Class>,
    resources: &mut Vec<(String, Vec<u8>)>,
) -> Result<(Option<String>, Vec<String>)> {
    let (mut main, mut path) = (None, vec![]);
    for (name, data) in jar::entries(bytes)? {
        if name.ends_with(".class") {
            if !name.starts_with("META-INF/") && !name.ends_with("module-info.class") {
                classes.push(crate::class::parse(&data).with_context(|| name.clone())?);
            }
        } else if name == "META-INF/MANIFEST.MF" {
            // Long lines go on with a space.
            let text = String::from_utf8_lossy(&data).replace("\r\n", "\n").replace("\n ", "");
            for line in text.lines() {
                if let Some(m) = line.strip_prefix("Main-Class:") {
                    main = Some(m.trim().replace('.', "/"));
                }
                if let Some(p) = line.strip_prefix("Class-Path:") {
                    path = p.split_whitespace().map(String::from).collect();
                }
            }
        } else if !resources.iter().any(|r| r.0 == name) {
            resources.push((name, data));
        }
    }
    Ok((main, path))
}

/// Library classes that the program, or the C linked into it, refers to by
/// type or by name, and what those extend.
fn mentioned(all: &BTreeMap<String, Class>, user: &[String], native_source: &str) -> BTreeSet<String> {
    let mut queue: Vec<String> = [
        "Object", "String", "Boolean", "Byte", "Character", "Short", "Integer", "Long", "Float", "Double", "Number", "Math", "Enum",
    ]
    .iter()
    .map(|n| format!("java/lang/{n}"))
    .collect();
    let word = |c: char| c.is_ascii_alphanumeric() || "/._$".contains(c);
    queue.extend(native_source.split(|c| !word(c)).map(|w| w.replace('.', "/")));
    for class in user {
        for constant in &all[class].pool {
            let Const::Utf8(s) = constant else { continue };
            queue.push(s.replace('.', "/"));
            queue.extend(s.split([';', '(', ')', '<', '>', '[']).filter_map(|p| p.strip_prefix('L')).map(String::from));
        }
    }
    // A library that is only loaded as the program runs may ask for any of the
    // everyday classes.
    let loads = user.iter().any(|n| all[n].methods.iter().any(|m| m.flags & ACC_NATIVE != 0));
    if loads && native_source.is_empty() {
        let everyday = |n: &&String| ["java/lang/", "java/util/", "java/io/"].iter().any(|p| n.strip_prefix(p).is_some_and(|rest| !rest.contains('/')));
        queue.extend(all.keys().filter(everyday).cloned());
    }
    let mut found = BTreeSet::new();
    while let Some(name) = queue.pop() {
        let Some(c) = all.get(&name) else { continue };
        if !user.contains(&name) && found.insert(name.clone()) {
            queue.extend(c.superclass.clone());
            queue.extend(c.interfaces.clone());
        } else if user.contains(&name) {
            queue.extend(c.superclass.iter().chain(&c.interfaces).filter(|n| !user.contains(n)).cloned());
        }
    }
    found
}

/// The methods that a proxy of `interface` hands to its handler, each with the
/// class that declares it.
fn answered(all: &BTreeMap<String, Class>, interface: &str) -> Vec<(String, String, String)> {
    let mut out: Vec<(String, String, String)> = [
        ("equals", "(Ljava/lang/Object;)Z"),
        ("hashCode", "()I"),
        ("toString", "()Ljava/lang/String;"),
    ]
    .iter()
    .map(|(n, d)| ("java/lang/Object".into(), (*n).into(), (*d).into()))
    .collect();
    let mut queue = std::collections::VecDeque::from([interface.to_string()]);
    while let Some(name) = queue.pop_front() {
        let Some(c) = all.get(&name) else { continue };
        for m in &c.methods {
            // Not the bridges that generics leave, which call the others.
            if m.flags & (ACC_STATIC | ACC_PRIVATE | 0x1000) == 0 && !out.iter().any(|o| o.1 == m.name && o.2 == m.desc) {
                out.push((name.clone(), m.name.clone(), m.desc.clone()));
            }
        }
        queue.extend(c.interfaces.clone());
    }
    out
}

/// Classes that the runtime makes itself.
const ALWAYS: &[&str] = &[
    "java/lang/Object",
    "java/lang/Class",
    "java/lang/String",
    "java/lang/System",
    "java/lang/Throwable",
    "java/lang/NullPointerException",
    "java/lang/ArithmeticException",
    "java/lang/ArrayIndexOutOfBoundsException",
    "java/lang/ClassCastException",
    "java/lang/NegativeArraySizeException",
    "java/lang/OutOfMemoryError",
    "java/lang/UnsatisfiedLinkError",
    "java/lang/AssertionError",
    "java/lang/Thread",
    "java/lang/InterruptedException",
    "java/lang/IllegalMonitorStateException",
    "java/lang/ClassNotFoundException",
    "java/lang/NoClassDefFoundError",
    "java/lang/NoSuchMethodError",
    "java/lang/NoSuchFieldError",
];

/// Lift the program in `file`, with the library whose compiled classes are
/// under `library`.
pub fn lift(file: &Path, library: &Path, main: Option<&str>, class_path: &[PathBuf], native_source: String) -> Result<Lifted> {
    let mut resources = vec![];
    let (user, declared) = read_program(file, class_path, &mut resources)?;
    let mut all = BTreeMap::new();
    let mut folders = vec![library.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder)? {
            let path = entry?.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "class") {
                let c = crate::class::parse(&std::fs::read(&path)?)?;
                all.insert(c.name.clone(), c);
            }
        }
    }
    let user_names: Vec<String> = user.iter().map(|c| c.name.clone()).collect();
    for c in user {
        all.insert(c.name.clone(), c);
    }
    let has_main = |c: &Class| {
        c.methods.iter().any(|m| m.name == "main" && m.desc == "([Ljava/lang/String;)V" && m.flags & ACC_STATIC != 0)
    };
    let main = match main.map(|m| m.replace('.', "/")).or(declared) {
        Some(m) => m,
        None => {
            let found: Vec<&String> = user_names.iter().filter(|n| has_main(&all[*n])).collect();
            match found.as_slice() {
                [one] => (*one).clone(),
                _ => bail!("name the class to start with --main; these have a main method: {found:?}"),
            }
        }
    };
    anyhow::ensure!(all.get(&main).is_some_and(has_main), "{main} has no `static void main(String[])`");

    // What the program can reach: every class that one of them names.
    let mut missing = vec![];
    let mut classes = BTreeMap::new();
    // Whether the program looks at itself, or has methods written in C.
    const LOOKS: &[&str] = &[
        "getDeclaredFields", "getDeclaredField", "getFields", "getField", "getDeclaredMethods", "getDeclaredMethod",
        "getMethods", "getMethod", "getConstructors", "getConstructor", "getDeclaredConstructors",
        "getDeclaredConstructor", "getAnnotation", "getAnnotations", "getDeclaredAnnotation", "getDeclaredAnnotations",
        "getAnnotationsByType", "isAnnotationPresent", "getParameterAnnotations", "getParameters", "getGenericSuperclass",
        "getGenericInterfaces", "getTypeParameters", "forName",
    ];
    let reflective = user_names.iter().any(|n| {
        let c = &all[n];
        c.methods.iter().any(|m| m.flags & ACC_NATIVE != 0)
            || c.pool.iter().any(|k| matches!(k, Const::Utf8(s) if LOOKS.contains(&s.as_str()) || s.starts_with("java/lang/reflect/")))
    });
    let mut listed_members = HashMap::new();
    let mut queue: Vec<String> = user_names.clone();
    queue.extend(ALWAYS.iter().map(|s| s.to_string()));
    // Of the library, reflection reaches what the program or its C names.
    let mut named: BTreeSet<String> = BTreeSet::new();
    if reflective {
        named = mentioned(&all, &user_names, &native_source);
        queue.extend(named.iter().cloned());
        // Proxies, which are also what annotations are.
        let proxies: Vec<Class> = named
            .iter()
            .chain(&user_names)
            .filter(|n| all.get(*n).is_some_and(|c| c.flags & ACC_INTERFACE != 0))
            .map(|n| synth::proxy(n, &answered(&all, n)))
            .collect();
        for c in proxies {
            queue.push(c.name.clone());
            all.insert(c.name.clone(), c);
        }
    }
    let mut graphical = false;
    while let Some(name) = queue.pop() {
        if classes.contains_key(&name) {
            continue;
        }
        let Some(mut c) = all.remove(&name) else { continue };
        for lambda in synth::rewrite(&mut c, &mut missing)? {
            queue.push(lambda.name.clone());
            all.insert(lambda.name.clone(), lambda);
        }
        if reflective && (user_names.contains(&name) || named.contains(&name)) {
            listed_members.insert(name.clone(), synth::reflect(&mut c, !user_names.contains(&name)));
        }
        if !graphical && (name.starts_with("java/awt/") || name.starts_with("javax/swing/")) {
            graphical = true;
            queue.push("java/awt/Toolkit".into());
        }
        for constant in &c.pool {
            if let Const::Class(n) = constant {
                let n = c.utf8(*n).trim_start_matches('[');
                let n = n.strip_prefix('L').and_then(|n| n.strip_suffix(';')).unwrap_or(n);
                queue.push(n.into());
            }
        }
        queue.extend(c.superclass.clone());
        queue.extend(c.interfaces.clone());
        classes.insert(name, c);
    }
    for name in ALWAYS {
        anyhow::ensure!(classes.contains_key(*name), "the library has no {name}");
    }

    // Whether the program itself starts threads.
    let threaded = user_names.iter().any(|n| {
        classes.get(n).is_some_and(|c| {
            c.pool.iter().any(|k| matches!(k, Const::Class(n) if { let n = c.utf8(*n); n == "java/lang/Thread" || n == "java/util/Timer" || n.starts_with("javax/sound/midi/") || n.starts_with("java/util/concurrent/") || n.starts_with("java/net/") }))
                || c.superclass.as_deref() == Some("java/lang/Thread")
        })
    });
    let mut p = Program {
        classes,
        strings: vec![],
        string_ids: HashMap::new(),
        selectors: HashMap::new(),
        arrays: BTreeSet::new(),
        vtables: HashMap::new(),
        missing: missing.into_iter().collect(),
        text: String::new(),
        texts: 0,
        preempt: graphical || threaded,
        natives: false,
        native_source,
        declared: Default::default(),
    };
    p.class_global("[C");
    p.class_global("[Ljava/lang/Class;");
    p.class_global("[Ljava/lang/String;");
    let names: Vec<String> = p.classes.keys().cloned().collect();

    let mut code = String::new();
    let mut methods = 0;
    for name in &names {
        let class = p.classes[name].clone();
        for m in &class.methods {
            if m.flags & ACC_NATIVE != 0 && name.starts_with("java") {
                let args: Vec<&str> = emit::parameters(m).iter().map(|t| t.ir()).collect();
                let r = emit::result_ir(synth::signature(&m.desc).1);
                let native = native_name(name, &m.name);
                // The method is its C function.
                let list: Vec<String> = args.iter().enumerate().map(|(i, t)| format!("{t} %a{i}")).collect();
                let list = list.join(", ");
                let _ = writeln!(code, "declare {r} @{native}({})", args.join(", "));
                let _ = writeln!(code, "define {r} {}({list}) {{", emit::symbol(name, m));
                if r == "void" {
                    let _ = writeln!(code, "  call void @{native}({list})\n  ret void\n}}\n");
                } else {
                    let _ = writeln!(code, "  %r = call {r} @{native}({list})\n  ret {r} %r\n}}\n");
                }
            } else {
                code.push_str(&emit::method(&mut p, &class, m).with_context(|| format!("{name}.{}{}", m.name, m.desc))?);
            }
            methods += 1;
        }
    }

    let mut types = String::from("%jobj = type { ptr, ptr, i32, i32 }\n%jarray = type { %jobj, i32, i32 }\n%jclass = type { ptr, ptr, i32, i32, ptr, ptr, i32, ptr, i32, ptr, i32, i32, ptr, ptr, ptr, ptr, ptr, ptr, i32 }\n");
    let mut data = String::new();
    let mut roots = vec![];
    let local_type = |name: &str| global(&format!("T:{name}")).replacen('@', "%", 1);
    let array = |data: &mut String, name: &str, items: Vec<String>| -> String {
        if items.is_empty() {
            return "null".into();
        }
        let g = global(name);
        let _ = writeln!(data, "{g} = private global [{} x ptr] [ptr {}]", items.len(), items.join(", ptr "));
        g
    };
    let mut table = vec![];

    for name in &names {
        let c = p.classes[name].clone();
        let parent = c.superclass.as_deref().filter(|s| p.classes.contains_key(*s));
        let mut members = vec![parent.map_or("%jobj".to_string(), local_type)];
        let mut refs = vec![];
        let ty = local_type(name);
        for f in c.fields.iter().filter(|f| f.flags & ACC_STATIC == 0) {
            if Ty::of(&f.desc) == Ty::A {
                refs.push(format!(
                    "i32 ptrtoint (ptr getelementptr ({ty}, ptr null, i32 0, i32 {}) to i32)",
                    members.len()
                ));
            }
            members.push(emit::stored(&f.desc).into());
        }
        let _ = writeln!(types, "{ty} = type {{ {} }}", members.join(", "));
        for f in c.fields.iter().filter(|f| f.flags & ACC_STATIC != 0) {
            let g = global(&format!("S:{name}.{}", f.name));
            let t = emit::stored(&f.desc);
            let initial = match f.value.and_then(|v| c.pool.get(v as usize)) {
                Some(Const::Int(v)) => v.to_string(),
                Some(Const::Long(v)) => v.to_string(),
                Some(Const::Float(b)) => format!("bitcast (i32 {} to float)", *b as i32),
                Some(Const::Double(b)) => format!("bitcast (i64 {} to double)", *b as i64),
                _ if t == "ptr" => "null".into(),
                _ if t == "float" || t == "double" => "0.0".into(),
                _ => "0".into(),
            };
            let _ = writeln!(data, "{g} = global {t} {initial}");
            if t == "ptr" {
                roots.push(g);
            }
        }
        // Initialisation runs once, the superclass first.
        if p.needs_init(name) {
            let flag = global(&format!("I:{name}"));
            let _ = writeln!(data, "{flag} = private global i8 0");
            let _ = writeln!(
                code,
                "define void {}() {{\n  %f = load i8, ptr {flag}\n  %c = icmp eq i8 %f, 0\n  br i1 %c, label %run, label %done\nrun:\n  store i8 1, ptr {flag}",
                global(&format!("{name}.init"))
            );
            if let Some(parent) = parent.filter(|s| p.needs_init(s)) {
                let _ = writeln!(code, "  call void {}()", global(&format!("{parent}.init")));
            }
            for (i, f) in c.fields.iter().enumerate() {
                if let Some(Const::String(s)) = f.value.and_then(|v| c.pool.get(v as usize)) {
                    if f.flags & ACC_STATIC != 0 {
                        let n = p.string(c.utf8(*s));
                        let _ = writeln!(
                            code,
                            "  %s{i} = call ptr @jrt_literal(i32 {n})\n  store ptr %s{i}, ptr {}",
                            global(&format!("S:{name}.{}", f.name))
                        );
                    }
                }
            }
            if c.methods.iter().any(|m| m.name == "<clinit>") {
                let _ = writeln!(code, "  call void {}()", global(&format!("{name}.<clinit>()V")));
            }
            code.push_str("  br label %done\ndone:\n  ret void\n}\n\n");
        }

        let vtable = p.vtable(name);
        let entry = |p: &Program, e: &(String, String, Option<String>)| match &e.2 {
            Some(owner) if p.find_method(owner, &e.0, &e.1).is_some() => {
                global(&format!("{owner}.{}{}", e.0, e.1))
            }
            _ => "@jrt_abstract".into(),
        };
        let slots: Vec<String> = vtable.iter().map(|e| entry(&p, e)).collect();
        let mut by_selector: Vec<(usize, String)> =
            vtable.iter().map(|e| (p.selector(&e.0, &e.1), entry(&p, e))).collect();
        by_selector.sort();
        let vt = array(&mut data, &format!("V:{name}"), slots.clone());
        let sels = if by_selector.is_empty() {
            "null".into()
        } else {
            let g = global(&format!("M:{name}"));
            let items: Vec<String> =
                by_selector.iter().map(|(s, f)| format!("{{ i32, ptr }} {{ i32 {s}, ptr {f} }}")).collect();
            let _ = writeln!(data, "{g} = private global [{} x {{ i32, ptr }}] [{}]", items.len(), items.join(", "));
            g
        };
        let interfaces: Vec<String> = p.interfaces(name).iter().map(|i| global(&format!("C:{}", i.name))).collect();
        let ni = interfaces.len();
        let ifaces = array(&mut data, &format!("N:{name}"), interfaces);
        let nrefs = refs.len();
        let refs = if refs.is_empty() {
            "null".into()
        } else {
            let g = global(&format!("R:{name}"));
            let _ = writeln!(data, "{g} = private global [{nrefs} x i32] [{}]", refs.join(", "));
            g
        };
        // What reflection may call.
        let find = |method: &str, desc: &str| {
            c.methods.iter().any(|m| m.name == method && m.desc == desc).then(|| global(&format!("{name}.{method}{desc}")))
        };
        let constructor =
            find("<init>", "()V").filter(|_| c.flags & (ACC_ABSTRACT | ACC_INTERFACE) == 0).unwrap_or("null".into());
        let values = find("values", &format!("()[L{name};")).filter(|_| c.flags & 0x4000 != 0).unwrap_or("null".into());
        let dotted = p.cstring(&name.replace('/', "."));
        let (listed, reflect) = match listed_members.get(name) {
            Some(list) => (p.cstring(list), global(&format!("{name}.$$reflect{}", synth::REFLECT))),
            None => ("null".into(), "null".into()),
        };
        let flags = c.declared.unwrap_or(c.flags);
        let super_global = parent.map_or("null".into(), |s| global(&format!("C:{s}")));
        let _ = writeln!(
            data,
            "{} = global %jclass {{ ptr {super_global}, ptr {dotted}, i32 ptrtoint (ptr getelementptr ({ty}, ptr null, i32 1) to i32), i32 {nrefs}, ptr {refs}, ptr {vt}, i32 {}, ptr {sels}, i32 {ni}, ptr {ifaces}, i32 0, i32 0, ptr null, ptr null, ptr {constructor}, ptr {values}, ptr {listed}, ptr {reflect}, i32 {flags} }}",
            global(&format!("C:{name}")),
            by_selector.len()
        );
        table.push(global(&format!("C:{name}")));
    }

    for name in p.arrays.clone() {
        let element = &name[1..];
        let (kind, size, class) = match element.as_bytes()[0] {
            b'L' => {
                let n = &element[1..element.len() - 1];
                let n = if p.classes.contains_key(n) { n } else { "java/lang/Object" };
                (1, 0, global(&format!("C:{n}")))
            }
            b'[' => (1, 0, global(&format!("C:{element}"))),
            b'B' | b'Z' => (2, 1, "null".into()),
            b'C' | b'S' => (2, 2, "null".into()),
            b'I' | b'F' => (2, 4, "null".into()),
            _ => (2, 8, "null".into()),
        };
        let text = p.cstring(&name.replace('/', "."));
        let object = global("C:java/lang/Object");
        let vt = if p.vtable("java/lang/Object").is_empty() { "null".into() } else { global("V:java/lang/Object") };
        let sels = p.vtable("java/lang/Object").len();
        let s = if sels == 0 { "null".into() } else { global("M:java/lang/Object") };
        let _ = writeln!(
            data,
            "{} = global %jclass {{ ptr {object}, ptr {text}, i32 0, i32 0, ptr null, ptr {vt}, i32 {sels}, ptr {s}, i32 0, ptr null, i32 {kind}, i32 {size}, ptr {class}, ptr null, ptr null, ptr null, ptr null, ptr null, i32 1041 }}",
            global(&format!("C:{name}"))
        );
        table.push(global(&format!("C:{name}")));
    }

    // The tables the runtime reads.
    let mut start = String::from("define void @jrt_java_main() {\n");
    if p.needs_init(&main) {
        let _ = writeln!(start, "  call void {}()", global(&format!("{main}.init")));
    }
    let _ = writeln!(
        start,
        "  %args = call ptr @jrt_new_array(ptr {}, i32 0)\n  call void {}(ptr %args)\n  ret void\n}}\n",
        global("C:[Ljava/lang/String;"),
        global(&format!("{main}.main([Ljava/lang/String;)V"))
    );
    if graphical {
        let init = if p.needs_init("java/awt/Toolkit") { "  call void @\"java/awt/Toolkit.init\"()\n" } else { "" };
        let _ = writeln!(start, "define void @jrt_java_tick() {{\n{init}  call void @\"java/awt/Toolkit.tick()V\"()\n  ret void\n}}");
        let _ = writeln!(start, "define void @jrt_java_event(i32 %t, i32 %a, i32 %b) {{\n{init}  call void @\"java/awt/Toolkit.event(III)V\"(i32 %t, i32 %a, i32 %b)\n  ret void\n}}");
        let _ = writeln!(start, "define i32 @jrt_java_alive() {{\n{init}  %r = call i32 @\"java/awt/Toolkit.alive()Z\"()\n  ret i32 %r\n}}");
    } else {
        start.push_str("define void @jrt_java_tick() { ret void }\ndefine void @jrt_java_event(i32 %t, i32 %a, i32 %b) { ret void }\ndefine i32 @jrt_java_alive() { ret i32 0 }\n");
    }
    if p.natives {
        start.push_str("define ptr @jrt_java_box(i32 %t, i64 %b) {\n  %r = call ptr @\"java/lang/System.box(IJ)Ljava/lang/Object;\"(i32 %t, i64 %b)\n  ret ptr %r\n}\n");
        start.push_str("define i64 @jrt_java_bits(ptr %o) {\n  %r = call i64 @\"java/lang/System.bits(Ljava/lang/Object;)J\"(ptr %o)\n  ret i64 %r\n}\n");
    }
    // The files of the jars.
    let mut entries = vec![];
    for (i, (name, bytes)) in resources.iter().enumerate() {
        let text: String = bytes.iter().map(|b| format!("\\{b:02X}")).collect();
        let _ = writeln!(data, "@res.{i} = private constant [{} x i8] c\"{text}\"", bytes.len());
        let name = p.cstring(name);
        entries.push(format!("{{ ptr, ptr, i32 }} {{ ptr {name}, ptr @res.{i}, i32 {} }}", bytes.len()));
    }
    let n = entries.len();
    let _ = writeln!(data, "@jrt_resources = constant [{n} x {{ ptr, ptr, i32 }}] [{}]", entries.join(", "));
    let _ = writeln!(data, "@jrt_resource_count = constant i32 {n}");
    let _ = writeln!(data, "@jrt_graphical = constant i32 {}", i32::from(graphical));
    start.push_str("define void @jrt_java_run(ptr %t) {\n  call void @\"java/lang/Thread.runThread(Ljava/lang/Thread;)V\"(ptr %t)\n  ret void\n}\n");
    start.push_str("define void @jrt_java_uncaught(ptr %t, ptr %e) {\n  call void @\"java/lang/Thread.uncaught(Ljava/lang/Thread;Ljava/lang/Throwable;)V\"(ptr %t, ptr %e)\n  ret void\n}\n");
    start.push_str("define ptr @jrt_java_main_thread() {\n  %r = call ptr @\"java/lang/Thread.mainThread()Ljava/lang/Thread;\"()\n  ret ptr %r\n}\n");
    start.push_str("define void @jrt_java_construct(ptr %f, ptr %o) {\n  call void %f(ptr %o)\n  ret void\n}\ndefine ptr @jrt_java_values(ptr %f) {\n  %r = call ptr %f()\n  ret ptr %r\n}\n");

    let n = table.len();
    array(&mut data, "jrt_class_table", table);
    let _ = writeln!(data, "@jrt_classes = global ptr @\"jrt_class_table\"\n@jrt_class_count = global i32 {n}");
    let n = roots.len();
    let r = array(&mut data, "jrt_root_table", roots);
    let _ = writeln!(data, "@jrt_static_roots = global ptr {r}\n@jrt_static_root_count = global i32 {n}");
    let mut literals = vec![];
    for (i, s) in p.strings.iter().enumerate() {
        let units: Vec<String> = s.encode_utf16().map(|u| format!("i16 {u}")).collect();
        let _ = writeln!(data, "@lit.{i} = private constant [{} x i16] [{}]", units.len(), units.join(", "));
        literals.push(format!("{{ ptr, i32 }} {{ ptr @lit.{i}, i32 {} }}", units.len()));
    }
    let n = literals.len();
    let _ = writeln!(data, "@jrt_literal_table = constant [{n} x {{ ptr, i32 }}] [{}]", literals.join(", "));
    let _ = writeln!(data, "@jrt_literal_count = constant i32 {n}");

    let declarations = "\
@jrt_exc = external global ptr
@jrt_frames = external global ptr
declare void @jrt_abstract()
declare void @jrt_lock(ptr)
declare void @jrt_unlock(ptr)
declare void @jrt_poll()
declare void @jrt_missing(i32)
declare void @jrt_throw_null()
declare void @jrt_throw_index(i32, i32)
declare void @jrt_throw_arithmetic()
declare void @jrt_throw_cast()
declare ptr @jrt_new(ptr)
declare ptr @jrt_new_array(ptr, i32)
declare ptr @jrt_new_multi(ptr, i32, ptr)
declare ptr @jrt_clone(ptr)
declare ptr @jrt_literal(i32)
declare ptr @jrt_mirror(ptr)
declare i32 @jrt_jni_enter()
declare void @jrt_jni_leave(i32)
declare void @jrt_jni_hold(ptr)
declare ptr @jrt_jni_env()
declare ptr @jrt_jni_find(ptr, ptr, ptr, ptr, ptr, ptr, ptr)
declare ptr @jrt_lookup(ptr, i32)
declare i32 @jrt_instanceof(ptr, ptr)
declare i32 @llvm.fptosi.sat.i32.f32(float)
declare i32 @llvm.fptosi.sat.i32.f64(double)
declare i64 @llvm.fptosi.sat.i64.f32(float)
declare i64 @llvm.fptosi.sat.i64.f64(double)
";
    data.push_str(&p.text);
    let module = format!("; Java bytecode lifted by binlift. Main class: {main}\n{types}\n{declarations}\n{data}\n{code}{start}");
    Ok(Lifted {
        main,
        module,
        classes: names.len(),
        methods,
        graphical,
        natives: p.natives,
        onload: p.native_source.contains("JNI_OnLoad"),
        missing: p.missing.into_iter().collect(),
    })
}

/// The C function of a native method of the library.
fn native_name(class: &str, method: &str) -> String {
    format!("J_{}_{method}", class.replace(['/', '$'], "_"))
}
