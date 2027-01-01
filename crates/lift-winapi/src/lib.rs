//! Turns the Windows calls of a lifted program into calls of another system.
//!
//! There is no Windows layer that programs link with. A call through the import
//! table is rewritten, in the lifted code itself, into a call of the function
//! that does the same elsewhere: `strlen` stays `strlen`, `DeleteFileW` becomes
//! `unlink`. Where no single function does, the call goes to one written in LLVM
//! IR, which is put into the output folder beside the lifted code and can be
//! read and changed there.
//!
//! * A [`System`] is where calls go, such as [`macos`](macos::MACOS). It has a
//!   core (starting the program, computed calls, threads) and families.
//! * A [`Family`] is one file of LLVM IR about one subject, and a [`Transform`]
//!   that can be chosen by name. Its functions are listed in the file itself, in
//!   the comments described at [`Api`]. To support another function, add it
//!   there; to add a family, add the file to its system's list.
//!
//! Pointers are not translated: the program shares the address space of the
//! process, with its image at [`System::base`].

pub mod identity;
mod marshal;
pub mod macos;
pub mod web;

use lift_analysis::transform::Context;
use lift_analysis::Transform;
use lift_core::*;
use lift_formats::pe::{self, Import, Pe};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

pub struct System {
    pub name: &'static str,
    /// The same system for 32-bit programs, whose pointers are not the
    /// process's: what is declared there has been written for them.
    pub narrow: Option<&'static System>,
    pub wide: bool,
    /// Whether the functions come in a library that is built already, so that
    /// nothing is put beside the lifted code.
    pub prebuilt: bool,
    /// Families that others are written on: compiled, but the program cannot
    /// call them.
    support: &'static [Family],
    core: &'static str,
    /// What the families in Objective-C share: its name and text.
    header: (&'static str, &'static str),
    pub families: &'static [Family],
    /// Where the program goes. Nothing else may ever be there.
    pub base: u64,
    /// Flags for linking any program.
    links: &'static str,
    /// What `${...}` stands for in the IR, for a host CPU as Rust names it.
    substitutions: fn(&str) -> &'static [(&'static str, &'static str)],
}

pub static SYSTEMS: [&System; 2] = [&macos::MACOS, &web::WEB];

pub fn system(name: &str) -> Option<&'static System> {
    SYSTEMS.iter().copied().find(|s| s.name == name)
}

/// Functions on one subject.
pub struct Family {
    pub name: &'static str,
    what: &'static str,
    source: &'static str,
    /// Another file whose functions it offers too, but for those it has itself:
    /// 32-bit programs can use what has no pointers in its structures.
    shares: &'static str,
    /// Flags for linking programs that use it.
    links: &'static str,
    /// Large families are only for programs that import something of them.
    /// Those of one group use each other. The others have no group.
    group: &'static str,
}

/// How a function is replaced. The files declare them one a line:
///
/// ```text
/// ;= i64 strlen(ptr)                          the same function
/// ;= ok DeleteFileW(wpath) = unlink           another one
/// ;= i32 GetACP|GetOEMCP() => 65001           a constant
/// ;= data _fmode = crt.fmode                  a variable
/// ;= i32 connect#4(i64, ptr, i32)             also known by ordinal
/// ;= void Sleep(i32) = time.sleep blocks      other threads run meanwhile
/// ```
///
/// Types are those of LLVM, and these:
///
/// | Type | Windows passes | The function gets |
/// | --- | --- | --- |
/// | `wstr` | UTF-16 | UTF-8, freed afterwards |
/// | `path`, `wpath` | a path in UTF-8, UTF-16 | one of this system, freed afterwards |
/// | `file` | a `FILE *` | the C library's |
/// | `cpu` | nothing | the registers |
/// | `va` | any further arguments | their address, in slots of 8 bytes |
///
/// and as results `ok`, which makes a `BOOL` of zero for success and sets the
/// last error, and `jump`, for functions that set the registers themselves.
#[derive(Clone, Debug, PartialEq)]
pub struct Api {
    pub name: String,
    pub ordinal: Option<u16>,
    pub kind: Kind,
    /// Whether the caller removes the arguments, as for the C library. This
    /// matters to 32-bit programs only.
    pub cdecl: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Call { ret: String, params: Vec<String>, host: String, blocks: bool },
    Constant { ret: String, params: Vec<String>, value: String },
    Data { symbol: String },
}

impl Api {
    /// All names that one line declares.
    fn parse(line: &str) -> Option<Vec<Api>> {
        let (ret, rest) = line.trim().split_once(' ')?;
        let all = |names: &str, kind: Kind| {
            let one = |n: &str| {
                let (name, ordinal) = match n.split_once('#') {
                    Some((name, o)) => (name, Some(o.parse().ok()?)),
                    None => (n, None),
                };
                Some(Api { name: name.trim().into(), ordinal, kind: kind.clone(), cdecl: false })
            };
            names.split('|').map(one).collect::<Option<Vec<_>>>()
        };
        if ret == "data" {
            let (names, symbol) = rest.split_once('=')?;
            return all(names, Kind::Data { symbol: symbol.trim().into() });
        }
        let (names, rest) = rest.split_once('(')?;
        let (params, rest) = rest.split_once(')')?;
        let ret = ret.to_string();
        let rest = rest.trim();
        let params: Vec<String> = params.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
        if let Some(value) = rest.strip_prefix("=>") {
            return all(names, Kind::Constant { ret, params, value: value.trim().into() });
        }
        let (rest, blocks) = match rest.strip_suffix("blocks") {
            Some(r) => (r.trim(), true),
            None => (rest, false),
        };
        let mut apis = all(names, Kind::Call { ret, params, host: String::new(), blocks })?;
        let named = match rest.strip_prefix('=') {
            Some(h) => Some(h.trim()),
            None if rest.is_empty() => None,
            None => return None,
        };
        for a in &mut apis {
            if let Kind::Call { host, .. } = &mut a.kind {
                // Empty until the family says what its own are called.
                *host = named.map(String::from).unwrap_or_default();
            }
        }
        Some(apis)
    }

    /// The name of the code that takes a call's arguments from the registers.
    pub fn symbol(&self) -> String {
        let clean = |c: char| if c.is_ascii_alphanumeric() || c == '_' { c } else { '.' };
        format!("api.{}", self.name.chars().map(clean).collect::<String>())
    }
}

impl Family {
    pub fn apis(&self) -> Vec<Api> {
        let c = self.is_c();
        let lines = self.source.lines().filter_map(|l| l.strip_prefix(if c { "//= " } else { ";= " }));
        let mut all: Vec<Api> =
            lines.flat_map(|l| Api::parse(l).unwrap_or_else(|| panic!("{}: cannot parse {l:?}", self.name))).collect();
        for a in &mut all {
            a.cdecl = self.name.starts_with("win32-crt") || self.name.starts_with("win32-sdl2");
            if let Kind::Call { host, .. } = &mut a.kind {
                if host.is_empty() {
                    // C has names of its own, which these must not be.
                    let prefix = if self.name.starts_with("win32-") { "x_" } else { "w_" };
                    *host = if c { format!("{prefix}{}", a.name) } else { a.name.clone() };
                }
            }
        }
        if !self.shares.is_empty() {
            let own: BTreeSet<String> = all.iter().map(|a| a.name.clone()).collect();
            let shared = Family { name: "win-", what: "", source: self.shares, shares: "", links: "", group: "" };
            all.extend(shared.apis().into_iter().filter(|a| !own.contains(&a.name)));
        }
        all
    }

    /// Frameworks take structures by value, which every CPU does differently.
    /// Families that need them are in Objective-C, and clang decides.
    fn is_c(&self) -> bool {
        self.source.starts_with("//")
    }

    /// Those of its functions that the program imports, by the slot.
    fn imported(&self, image: &Image) -> HashMap<u64, Api> {
        let apis = Lookup::new(self.apis());
        imports(image).iter().filter_map(|i| Some((i.slot, apis.find(i)?.clone()))).collect()
    }
}

struct Lookup {
    names: HashMap<String, Api>,
    ordinals: HashMap<u16, Api>,
}

impl Lookup {
    fn new(apis: Vec<Api>) -> Lookup {
        Lookup {
            ordinals: apis.iter().filter_map(|a| Some((a.ordinal?, a.clone()))).collect(),
            names: apis.into_iter().map(|a| (a.name.clone(), a)).collect(),
        }
    }

    fn find(&self, i: &Import) -> Option<&Api> {
        // The browser's runtime has SDL 2 of its own; no other system declares
        // its functions.
        if !is_system(&i.dll) && !i.dll.eq_ignore_ascii_case("sdl2.dll") {
            return None;
        }
        match &i.name {
            Some(name) => self.names.get(name),
            None => {
                let dll = i.dll.to_ascii_lowercase();
                // The socket library's ordinals are all the same everywhere,
                // and a few others are by custom imported by number.
                if dll.starts_with("ws") {
                    return self.ordinals.get(&i.ordinal);
                }
                match (dll.trim_end_matches(".dll"), i.ordinal) {
                    ("comctl32", 17) => self.names.get("InitCommonControls"),
                    ("oleaut32", n) => self.names.get(match n {
                        2 => "SysAllocString",
                        6 => "SysFreeString",
                        7 => "SysStringLen",
                        8 => "VariantInit",
                        9 => "VariantClear",
                        _ => return None,
                    }),
                    ("dsound", n) => {
                        // Its exports by number, 4 and 5 being those of COM.
                        const DSOUND: [(u16, &str); 10] = [
                            (1, "DirectSoundCreate"), (2, "DirectSoundEnumerateA"), (3, "DirectSoundEnumerateW"),
                            (6, "DirectSoundCaptureCreate"), (7, "DirectSoundCaptureEnumerateA"), (8, "DirectSoundCaptureEnumerateW"),
                            (9, "GetDeviceID"), (10, "DirectSoundFullDuplexCreate"), (11, "DirectSoundCreate8"),
                            (12, "DirectSoundCaptureCreate8"),
                        ];
                        self.names.get(DSOUND.iter().find(|(o, _)| *o == n)?.1)
                    }
                    _ => None,
                }
            }
        }
    }
}

/// Whether a DLL comes with Windows or a compiler, and not with the program.
pub fn is_system(dll: &str) -> bool {
    const DLLS: [&str; 49] = [
        "kernel32", "kernelbase", "ntdll", "user32", "advapi32", "shell32", "ole32", "winmm", "bcrypt", "bcryptprimitives",
        "ucrtbase", "ucrtbased", "msvcrt", "vcruntime140", "vcruntime140d", "vcruntime140_1", "cryptbase", "ws2_32",
        "wsock32", "version", "shlwapi", "synchronization", "gdi32", "gdiplus", "comctl32", "comdlg32", "dwmapi", "uxtheme", "opengl32", "glu32",
        "oleaut32", "setupapi", "wtsapi32", "iphlpapi", "getuname", "powrprof", "d3d9", "d3d8", "dinput8", "dinput", "dsound", "ddraw", "msacm32",
        "slc", "usp10", "secur32", "oleacc", "wmvcore", "xinput9_1_0",
    ];
    let dll = dll.to_ascii_lowercase();
    let dll = dll.strip_suffix(".dll").unwrap_or(&dll);
    let numbered = dll.strip_prefix("msvcr").is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit()));
    DLLS.contains(&dll) || numbered || dll.starts_with("api-ms-win-") || dll.starts_with("ext-ms-win-")
}

/// The headers of a loaded PE file, and the image as in memory, where
/// everything is at its relative address.
fn in_memory(image: &Image) -> Option<(Pe, Vec<u8>)> {
    let base = image.segments.first().map(|s| s.addr).filter(|_| image.format == "PE")?;
    let mut pe = Pe::parse(&image.segments[0].bytes)?;
    let mut memory = Vec::new();
    for s in image.segments.iter().filter(|s| s.addr < base + pe.size_of_image.max(1) as u64) {
        let at = (s.addr - base) as usize;
        memory.resize(memory.len().max(at + s.bytes.len()), 0);
        memory[at..at + s.bytes.len()].copy_from_slice(&s.bytes);
    }
    for s in &mut pe.sections {
        (s.raw_offset, s.raw_size) = (s.rva, s.virtual_size.max(s.raw_size));
    }
    Some((pe, memory))
}

/// What a loaded PE file imports.
pub fn imports(image: &Image) -> Vec<Import> {
    in_memory(image).map(|(pe, memory)| pe.imports(&memory)).unwrap_or_default()
}

/// The declarations of every function that any system has a replacement for,
/// of those a 32-bit or 64-bit program imports, by the slot; and the names of
/// the imports that have none.
pub fn declared(image: &Image) -> (HashMap<u64, Api>, Vec<String>) {
    let apis = SYSTEMS.iter().flat_map(|s| s.families).flat_map(|f| f.apis()).collect();
    let apis = Lookup::new(apis);
    let (mut found, mut missing) = (HashMap::new(), Vec::new());
    for i in imports(image) {
        match apis.find(&i) {
            Some(a) => _ = found.insert(i.slot, a.clone()),
            None => missing.push(format!("{}!{}", i.dll, i.name.unwrap_or_else(|| format!("#{}", i.ordinal)))),
        }
    }
    (found, missing)
}

/// A DLL that comes with the program. It is rebuilt as a library of its own.
pub struct Library {
    /// The file's name, in small letters.
    pub name: String,
    base: u64,
    size: u64,
    /// Its `DllMain`, or 0.
    entry: u64,
    imports: Vec<Import>,
    exports: Vec<(u32, Option<String>, u64)>,
    code: Vec<std::ops::Range<u64>>,
}

impl Library {
    pub fn new(name: &str, image: &Image) -> Library {
        let base = image.segments.first().map_or(0, |s| s.addr);
        let exports = in_memory(image).map(|(pe, memory)| pe.export_table(&memory)).unwrap_or_default();
        Library {
            name: name.to_ascii_lowercase(),
            base,
            size: image.segments.iter().map(|s| s.range().end).max().unwrap_or(base) - base,
            entry: if image.entry.addr != base && image.is_executable(image.entry.addr) { image.entry.addr } else { 0 },
            imports: imports(image),
            exports: exports.into_iter().map(|(o, n, rva)| (o, n, base + rva as u64)).collect(),
            code: image.segments.iter().filter(|s| s.executable).map(|s| s.range()).collect(),
        }
    }

    /// The name of what it is built as, without the extension.
    pub fn stem(&self) -> &str {
        self.name.strip_suffix(".dll").unwrap_or(&self.name)
    }

    /// The DLLs it takes something from.
    pub fn needs(&self) -> impl Iterator<Item = &str> {
        self.imports.iter().map(|i| i.dll.as_str())
    }

    fn export(&self, i: &Import) -> Option<u64> {
        let found = self.exports.iter().find(|(o, n, _)| match &i.name {
            Some(name) => n.as_ref() == Some(name),
            None => *o == i.ordinal as u32,
        });
        Some(found?.2)
    }
}

/// The library an import is from, if it comes with the program.
fn from<'a>(libraries: &'a [Library], i: &Import) -> Option<&'a Library> {
    libraries.iter().find(|l| l.name.eq_ignore_ascii_case(&i.dll))
}

/// The import slot that a jump or call reads its target from.
fn slot(i: &Lifted) -> Option<(usize, u64)> {
    let (Flow::IndirectCall { target, .. } | Flow::Indirect { target, .. }) = &i.flow else { return None };
    let Val::Tmp(mut wanted, _) = *target else { return None };
    for (n, s) in i.body.iter().enumerate().rev() {
        match s {
            Stmt::Let(t, _, e) if *t == wanted => match e {
                Expr::Load(Val::Const(a, _)) => return Some((n, *a)),
                Expr::Copy(Val::Tmp(from, _)) | Expr::Cast(_, Val::Tmp(from, _)) => wanted = *from,
                _ => return None,
            },
            _ => {}
        }
    }
    None
}

/// Send what a support file allocates to the guest's window.
fn redirect(ir: &str) -> String {
    let mut out = ir.to_string();
    for name in ["malloc", "calloc", "realloc", "free", "strdup", "mmap", "munmap"] {
        out = out.replace(&format!("@{name}("), &format!("@bl32.{name}("));
    }
    out
}

/// Names of rewritten calls; the IR wants them to live as long as the program.
fn leak(name: String) -> &'static str {
    Box::leak(name.into_boxed_str())
}

impl Transform for Family {
    fn name(&self) -> &'static str {
        self.name
    }
    fn describe(&self) -> &'static str {
        self.what
    }
    fn run(&self, p: &mut Program, cx: &Context) -> usize {
        let mut names = HashMap::new();
        for (slot, api) in self.imported(cx.image) {
            if !matches!(api.kind, Kind::Data { .. }) {
                names.insert(slot, leak(api.symbol()));
            }
        }
        // Compilers call `jmp [slot]` instead of the slot.
        let thunk = |f: &Function| {
            let first = f.blocks.get(&f.at)?.insns.first()?;
            matches!(first.flow, Flow::Indirect { .. }).then(|| names.get(&slot(first)?.1).copied()).flatten()
        };
        let thunks: HashMap<CodeAddr, &'static str> =
            p.functions.iter().filter_map(|(a, f)| Some((*a, thunk(f)?))).collect();
        let mut n = 0;
        let blocks = p.functions.values_mut().flat_map(|f| f.blocks.values_mut());
        for i in blocks.flat_map(|b| &mut b.insns) {
            let next = match i.flow {
                Flow::Call { ret, .. } | Flow::IndirectCall { ret, .. } => ret,
                _ => i.next(),
            };
            let name = match &i.flow {
                Flow::Call { target, .. } => thunks.get(target).copied(),
                _ => slot(i).and_then(|(at, slot)| {
                    let name = names.get(&slot).copied()?;
                    // The slot need not be read any more.
                    if let Stmt::Let(_, ty, e) = &mut i.body[at] {
                        *e = Expr::Copy(Val::Const(0, *ty));
                    }
                    Some(name)
                }),
            };
            if let Some(name) = name {
                i.flow = Flow::Syscall { name, args: vec![], next };
                n += 1;
            }
        }
        n
    }
}

/// The families to use: `all`, or names separated by commas.
pub fn select(system: &'static System, spec: &str) -> Result<Vec<&'static Family>, String> {
    if spec == "all" {
        return Ok(system.families.iter().collect());
    }
    let wanted: Vec<&str> = spec.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
    if let Some(name) = wanted.iter().find(|n| !system.families.iter().any(|f| f.name == **n)) {
        let known: Vec<_> = system.families.iter().map(|f| f.name).collect();
        return Err(format!("unknown Windows API family {name:?}; available: all, {}", known.join(", ")));
    }
    Ok(system.families.iter().filter(|f| wanted.contains(&f.name)).collect())
}

/// A lifted Windows program on its way to another system.
pub struct Port {
    pub system: &'static System,
    pub families: Vec<&'static Family>,
    /// The CPU the IR is for, as Rust names it.
    pub cpu: &'static str,
    /// The product name that the system's files have, for programs that look.
    pub identity: String,
    /// The DLLs that come with the program, those that others need first.
    pub libraries: Vec<Library>,
}

impl Port {
    /// Leaves out large families that the program does not use.
    pub fn new(
        system: &'static System,
        families: Vec<&'static Family>,
        cpu: &'static str,
        identity: String,
        image: &Image,
        libraries: Vec<Library>,
    ) -> Port {
        let used = |f: &Family| {
            let apis = Lookup::new(f.apis());
            let mut theirs = libraries.iter().flat_map(|l| &l.imports);
            !f.imported(image).is_empty() || theirs.any(|i| from(&libraries, i).is_none() && apis.find(i).is_some())
        };
        let mut families: Vec<_> = families.into_iter().filter(|f| f.group.is_empty() || used(f)).collect();
        // Windows can be of the standard classes, so the code for those goes
        // with them.
        let has = |fs: &[&Family], name: &str| fs.iter().any(|f| f.name == name);
        if has(&families, "win-windows") || has(&families, "win-controls") {
            for name in ["win-windows", "win-drawing", "win-controls", "win-resources"] {
                if !has(&families, name) {
                    families.extend(system.families.iter().filter(|f| f.name == name));
                }
            }
        }
        // OpenGL and Direct3D draw into the windows, so their code comes with them.
        if families.iter().any(|f| f.group == "opengl" || f.group == "d3d9") && !families.iter().any(|f| f.group == "windows") {
            families.extend(system.families.iter().filter(|f| f.name == "win-windows" || f.name == "win-drawing"));
        }
        Port { system, families, cpu, identity, libraries }
    }

    /// What goes into the output: families can use each other, even if the
    /// program's calls do not go to all of them.
    fn parts(&self) -> impl Iterator<Item = &'static Family> + '_ {
        let used = |f: &&Family| f.group.is_empty() || self.families.iter().any(|x| x.group == f.group);
        self.system.families.iter().filter(used)
    }

    /// The flags that link the program.
    pub fn links(&self) -> String {
        let all = self.parts().chain(self.system.support).map(|f| f.links);
        std::iter::once(self.system.links).chain(all).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")
    }

    /// Modules to put beside the lifted code: file name and text.
    pub fn support(&self) -> Vec<(String, String)> {
        if self.system.prebuilt {
            return Vec::new();
        }
        let core = if self.system.wide {
            vec![("core", "ll", self.system.core.to_string())]
        } else {
            // Text and paths are the same for both.
            let shared = self.system.core.find("; ---- Text").map_or("", |at| &self.system.core[at..]);
            vec![("core", "m", macos::CORE32.to_string()), ("shared", "ll", format!("{}{shared}", macos::SHARED32))]
        };
        let kind = |f: &Family| if f.is_c() { "m" } else { "ll" };
        let parts = self.parts().chain(self.system.support).map(|f| {
            let mut text = f.source.to_string();
            // What the program may be given has to be where it can reach.
            if !self.system.wide && !f.name.starts_with("win32-") {
                text = if f.is_c() { format!("#define BL32 1\n{text}") } else { redirect(&text) };
            }
            // And the other way round: DirectX and the sound are written for
            // 32-bit programs and serve 64-bit ones too.
            if self.system.wide && f.name.starts_with("win32-") {
                text = format!("#define BL64 1\n{text}");
            }
            (f.name.trim_start_matches("win-"), kind(f), text)
        });
        core.into_iter()
            .map(|(name, kind, text)| {
                (name, kind, if name == "shared" { redirect(&text) } else { text })
            })
            .chain(parts)
            .map(|(name, kind, text)| (format!("windows_{}.{kind}", name.replace('-', "_")), self.fill(&text)))
            .chain([
                (self.system.header.0.to_string(), self.system.header.1.replace("\r\n", "\n")),
                ("guest.h".to_string(), macos::GUEST_H.replace("\r\n", "\n")),
                ("d3d9_core.h".to_string(), format!("#pragma once\n{}", macos::D3D9_CORE.replace("\r\n", "\n"))),
            ])
            .collect()
    }

    fn fill(&self, text: &str) -> String {
        let mut text = marshal::fill(&text.replace("\r\n", "\n"));
        for (from, to) in (self.system.substitutions)(self.cpu) {
            text = text.replace(&format!("${{{from}}}"), to);
        }
        text
    }

    /// Fit the emitted modules, the first of which has the entry point.
    pub fn adapt(&self, image: &Image, modules: &mut [String]) {
        let apis: Vec<Api> = self.families.iter().flat_map(|f| f.apis()).collect();
        modules[0] += &tables(image, &self.libraries, apis.clone(), &self.identity, self.system);
        let take = if self.system.wide { marshal::take_arguments } else { marshal::take_arguments32 };
        let apis: BTreeMap<String, Api> = apis.into_iter().map(|a| (a.symbol(), a)).collect();
        for m in &mut modules[1..] {
            let mut externs = BTreeMap::new();
            let mut out = String::with_capacity(m.len());
            for line in m.split_inclusive('\n') {
                let name = line.strip_prefix("declare void @").and_then(|l| l.strip_suffix("(ptr)\n"));
                match name.and_then(|n| apis.get(n)) {
                    Some(api) => out += &take(api, &mut externs),
                    None => out += line,
                }
            }
            for e in externs.values() {
                out += e;
            }
            *m = out;
        }
    }

    /// What became of each import, and how many have no replacement.
    pub fn report(&self, image: &Image) -> (String, usize) {
        let found: Vec<_> = self.families.iter().map(|f| (f.name, Lookup::new(f.apis()))).collect();
        let (mut out, mut missing) = (String::new(), 0);
        let theirs = self.libraries.iter().flat_map(|l| l.imports.iter().cloned());
        for i in imports(image).into_iter().chain(theirs) {
            let name = i.name.clone().unwrap_or_else(|| format!("#{}", i.ordinal));
            let to = found.iter().find_map(|(family, apis)| Some((family, apis.find(&i)?)));
            if let Some(l) = from(&self.libraries, &i) {
                if l.export(&i).is_some() {
                    let _ = writeln!(out, "{}!{name} -> {}.dylib", i.dll, l.stem());
                } else {
                    missing += 1;
                    let _ = writeln!(out, "{}!{name} -> NOT THERE: {} does not export it", i.dll, l.name);
                }
                continue;
            }
            let what = match to {
                Some((family, Api { kind: Kind::Call { host, .. }, .. })) => format!("{host}  ({family})"),
                Some((family, Api { kind: Kind::Constant { value, .. }, .. })) => format!("the value {value}  ({family})"),
                Some((family, Api { kind: Kind::Data { symbol }, .. })) => format!("{symbol}  ({family})"),
                None => {
                    missing += 1;
                    "NOT MAPPED: the program ends if it calls this".into()
                }
            };
            let _ = writeln!(out, "{}!{name} -> {what}", i.dll);
        }
        (out, missing)
    }
}

/// What the core needs to know about the program: where its code was, what goes
/// into the import table, and every function by name.
fn tables(image: &Image, libraries: &[Library], apis: Vec<Api>, identity: &str, system: &System) -> String {
    let wide = system.wide;
    let mut externs = BTreeMap::new();
    let mut out = String::from("\n; The functions that replace those of Windows.\n");
    let mut strings = String::new();
    let mut rows = Vec::new();
    let mut data = BTreeSet::new();
    let mut row = |function: Option<String>, name: &str| {
        let n = rows.len();
        let _ = writeln!(strings, "@bl.name{n} = private constant [{} x i8] c\"{}\\00\"", name.len() + 1, quote(name));
        rows.push(format!("  {{ ptr, ptr }} {{ ptr {}, ptr @bl.name{n} }}", function.map_or("null".into(), |f| format!("@{f}"))));
        n
    };
    let mut index = HashMap::new();
    for a in &apis {
        if let Kind::Data { symbol } = &a.kind {
            data.insert(symbol.clone());
        } else if !index.contains_key(&a.name) {
            out += &if wide { marshal::take_arguments(a, &mut externs) } else { marshal::take_arguments32(a, &mut externs) };
            index.insert(a.name.clone(), row(Some(a.symbol()), &a.name));
        }
    }
    let lookup = Lookup::new(apis);
    let theirs = libraries.iter().flat_map(|l| l.imports.iter().cloned());
    let slots: Vec<String> = imports(image)
        .into_iter()
        .chain(theirs)
        .map(|i| {
            let library = from(libraries, &i);
            if let Some(at) = library.and_then(|l| l.export(&i)) {
                return format!("  {{ i64, ptr }} {{ i64 {}, ptr inttoptr (i64 {at} to ptr) }}", i.slot);
            }
            let value = match lookup.find(&i).filter(|_| library.is_none()) {
                Some(Api { kind: Kind::Data { symbol }, .. }) => format!("@{symbol}"),
                found => {
                    let n = found.map(|a| index[&a.name]).unwrap_or_else(|| {
                        let name = i.name.clone().unwrap_or_else(|| format!("#{}", i.ordinal));
                        row(None, &format!("{}!{name}", i.dll))
                    });
                    format!("getelementptr ({{ ptr, ptr }}, ptr @bl.apis, i64 {n})")
                }
            };
            format!("  {{ i64, ptr }} {{ i64 {}, ptr {value} }}", i.slot)
        })
        .collect();
    for e in externs.values() {
        out += e;
    }
    for d in data {
        let _ = writeln!(out, "@{d} = external global i8");
    }
    let code: Vec<String> = image
        .segments
        .iter()
        .filter(|s| s.executable)
        .map(|s| s.range())
        .chain(libraries.iter().flat_map(|l| l.code.iter().cloned()))
        .map(|r| format!("[2 x i64] [i64 {}, i64 {}]", r.start, r.end))
        .collect();
    let base = image.segments.first().map_or(0, |s| s.addr);
    let headers = image.segments.first().and_then(|s| Pe::parse(&s.bytes));
    let limit = headers.as_ref().map_or(u64::MAX, |pe| base + pe.size_of_image as u64);
    let end = image.segments.iter().filter(|s| s.addr < limit).map(|s| s.range().end).max().unwrap_or(base);
    // Where the process has the image: for 32 bits, inside the guest's window.
    let window = if wide { 0 } else { system.base };
    let tls = headers.and_then(|pe| pe.directory(pe::directory::TLS)).map_or(0, |d| window + base + d.0 as u64);
    let _ = write!(
        out,
        "{strings}
@bl.apis = constant [{} x {{ ptr, ptr }}] [\n{}\n]
@bl.api_count = constant i64 {}
@bl.imports = constant [{} x {{ i64, ptr }}] [\n{}\n]
@bl.import_count = constant i64 {}
@bl.code = constant [{} x [2 x i64]] [{}]
@bl.code_count = constant i64 {}
; Address and size of the image, and its TLS directory.
@bl.image = constant {{ i64, i64, i64 }} {{ i64 {}, i64 {}, i64 {tls} }}
",
        rows.len(),
        rows.join(",\n"),
        rows.len(),
        slots.len(),
        slots.join(",\n"),
        slots.len(),
        code.len(),
        code.join(", "),
        code.len(),
        window + base,
        end - base,
    );
    if !wide {
        return out + &module_tables(image, libraries);
    }
    out + &library_tables(libraries) + &identity::ir(identity, base, end - base)
}

/// The DLLs that 32-bit programs have in their image: where they are, whether
/// they are to be started before the program, and what they export.
fn module_tables(image: &Image, modules: &[Library]) -> String {
    let mut strings = String::new();
    let mut n = 0;
    let mut string = |s: &str| {
        n += 1;
        let _ = writeln!(strings, "@bl.module{n} = private constant [{} x i8] c\"{}\\00\"", s.len() + 1, quote(s));
        format!("@bl.module{n}")
    };
    let imported = imports(image);
    let mut rows = Vec::new();
    let mut exports = Vec::new();
    for m in modules {
        let name = string(&m.name);
        let needed = imported.iter().any(|i| i.dll.eq_ignore_ascii_case(&m.name));
        rows.push(format!(
            "  {{ ptr, i32, i32, i32, i32 }} {{ ptr {name}, i32 {}, i32 {}, i32 {}, i32 {} }}",
            m.base, m.size, m.entry, needed as u8
        ));
        for (ordinal, name, at) in &m.exports {
            let name = name.as_ref().map_or("null".into(), |s| string(s));
            exports.push(format!("  {{ ptr, i32, i32, i32 }} {{ ptr {name}, i32 {}, i32 {ordinal}, i32 {at} }}", m.base));
        }
    }
    format!(
        "{strings}@bl.modules = constant [{} x {{ ptr, i32, i32, i32, i32 }}] [\n{}\n]
@bl.module_count = constant i64 {}
@bl.module_exports = constant [{} x {{ ptr, i32, i32, i32 }}] [\n{}\n]
@bl.module_export_count = constant i64 {}
",
        rows.len(),
        rows.join(",\n"),
        rows.len(),
        exports.len(),
        exports.join(",\n"),
        exports.len(),
    )
}

/// Which libraries to load, and what they export, for programs that ask.
fn library_tables(libraries: &[Library]) -> String {
    let mut strings = String::new();
    let mut n = 0;
    let mut string = |s: &str| {
        n += 1;
        let _ = writeln!(strings, "@bl.lib{n} = private constant [{} x i8] c\"{}\\00\"", s.len() + 1, quote(s));
        format!("@bl.lib{n}")
    };
    let mut rows = Vec::new();
    let mut exports = Vec::new();
    for l in libraries {
        let (name, file) = (string(&l.name), string(&format!("{}.dylib", l.stem())));
        rows.push(format!(
            "  {{ ptr, ptr, i64, i64, i64 }} {{ ptr {name}, ptr {file}, i64 {}, i64 {}, i64 {} }}",
            l.base, l.size, l.entry
        ));
        for (ordinal, name, at) in &l.exports {
            let name = name.as_ref().map_or("null".into(), |s| string(s));
            exports.push(format!("  {{ i64, ptr, i64, i64 }} {{ i64 {}, ptr {name}, i64 {ordinal}, i64 {at} }}", l.base));
        }
    }
    format!(
        "{strings}@bl.libs = constant [{} x {{ ptr, ptr, i64, i64, i64 }}] [\n{}\n]
@bl.lib_count = constant i64 {}
@bl.exports = constant [{} x {{ i64, ptr, i64, i64 }}] [\n{}\n]
@bl.export_count = constant i64 {}
",
        rows.len(),
        rows.join(",\n"),
        rows.len(),
        exports.len(),
        exports.join(",\n"),
        exports.len(),
    )
}

fn quote(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_graphic() && b != b'"' && b != b'\\' { (b as char).to_string() } else { format!("\\{b:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declarations() {
        let a = Api::parse("ok DeleteFileW(wpath) = unlink").unwrap();
        let kind = Kind::Call { ret: "ok".into(), params: vec!["wpath".into()], host: "unlink".into(), blocks: false };
        assert_eq!(a, [Api { name: "DeleteFileW".into(), ordinal: None, kind, cdecl: false }]);
        let a = Api::parse("i32 GetACP|GetOEMCP() => 65001").unwrap();
        assert_eq!(a.len(), 2);
        assert_eq!(a[1].kind, Kind::Constant { ret: "i32".into(), params: vec![], value: "65001".into() });
        let a = Api::parse("i32 recv#16(i64, ptr) blocks").unwrap();
        assert_eq!(a[0].ordinal, Some(16));
        // A host that is not named is filled in by the family, as C needs a
        // name of its own.
        assert!(matches!(&a[0].kind, Kind::Call { host, blocks: true, .. } if host.is_empty()));
        for (source, want) in [(";= i32 recv(i64)", "recv"), ("//= i32 recv(i64)", "w_recv"), ("//= i32 recv(i64) = recv", "recv")] {
            let family = Family { name: "test", what: "", source, shares: "", links: "", group: "" };
            assert!(matches!(&family.apis()[0].kind, Kind::Call { host, .. } if host == want), "{source}");
        }
        assert!(Api::parse("i32 broken(i32) unlink").is_none());
    }

    /// Each name belongs to one family, and what the files refer to exists.
    #[test]
    fn families_are_consistent() {
        for s in SYSTEMS.iter().copied().flat_map(|s| [Some(s), s.narrow]).flatten() {
            let mut seen = BTreeSet::new();
            let all: String = s.families.iter().chain(s.support).map(|f| f.source).chain([s.core]).collect();
            for a in s.families.iter().flat_map(|f| f.apis()) {
                assert!(seen.insert(a.name.clone()), "{} is declared twice", a.name);
                let own = match &a.kind {
                    Kind::Call { host, .. } => host,
                    Kind::Data { symbol } => symbol,
                    Kind::Constant { .. } => continue,
                };
                let defined = all.contains(&format!("@{own}(")) || all.contains(&format!("@{own} ="));
                assert!(!own.contains('.') || defined, "{} needs {own}", a.name);
            }
        }
    }

    #[test]
    fn system_dlls() {
        for dll in ["KERNEL32.dll", "msvcr120.dll", "api-ms-win-crt-runtime-l1-1-0.dll", "WS2_32.dll"] {
            assert!(is_system(dll), "{dll}");
        }
        assert!(!is_system("game.dll"));
    }
}
