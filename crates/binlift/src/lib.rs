//! The pipeline: detect, load, observe if necessary, discover, optionally transform, emit, build.

pub mod build;
pub mod bundle;
pub mod disc;
mod facts;
mod interpret;
pub mod metadbs;
mod nasm;
mod observe;
pub mod output;
mod overlays;
pub mod pdb_symbols;
pub mod progress;
pub mod rebuild;
pub mod registry;
pub mod symbols;
pub mod unpack;

pub use interpret::interpret;
pub use overlays::Overlay;

use anyhow::{bail, Context as _, Result};
use lift_analysis::transform::Context;
use lift_analysis::{discover, Options, Transform, TRANSFORMS};
use lift_winapi::{Family, Library, Port, System};
use lift_core::{Architecture, Asset, Flow, Image, Platform, Program};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::{Path, PathBuf};

/// Everything known about a lifted executable.
pub struct Lifted {
    pub image: Image,
    pub arch: &'static dyn Architecture,
    pub platform: &'static dyn Platform,
    pub program: Program,
    /// Code that the program loads while running.
    pub overlays: Vec<Overlay>,
    /// The code of a second processor.
    pub companion: Option<Overlay>,
    /// Name and number of rewritten sites of each transform that ran.
    pub applied: Vec<(&'static str, usize)>,
    /// What transforms found, by transform.
    pub reports: Vec<(&'static str, String)>,
    /// Parts of the image not identified as code or its tables.
    pub data: Vec<Range<u64>>,
    pub assets: Vec<Asset>,
    /// Comments from a [symbol database](symbols).
    pub notes: lift_llvm::Notes,
    /// Where the Windows calls go, if the program is to leave Windows.
    pub port: Option<Port>,
    /// The DLLs that come with such a program, each lifted by itself, by file
    /// name. Those that others need come first.
    pub libraries: Vec<(String, Lifted)>,
    /// The DLLs of a 32-bit program, which are lifted along with it, each at
    /// its own place in the one image: what each is like by itself.
    pub modules: Vec<(String, Image)>,
    /// This is one of those.
    pub library: bool,
    /// Leave guest memory accesses of a program ported to another system to the
    /// compiler to reorder, combine and keep in registers.
    pub fast_memory: bool,
    /// Write every flag back at calls and returns, even those no code reads.
    pub keep_flags: bool,
    /// What shows the picture of a recompiled console program.
    pub backend: build::Backend,
}

/// Parse a transform list: `all`, or names separated by commas.
pub fn select_transforms(spec: &str) -> Result<Vec<&'static dyn Transform>> {
    if spec == "all" {
        return Ok(TRANSFORMS.iter().copied().filter(|t| !t.experimental()).collect());
    }
    let mut out = Vec::new();
    for name in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let known = || TRANSFORMS.iter().map(|t| t.name()).collect::<Vec<_>>().join(", ");
        let t = TRANSFORMS.iter().find(|t| t.name() == name);
        out.push(*t.with_context(|| format!("unknown transform {name:?}; available: all, {}", known()))?);
    }
    // Run in the canonical order, whatever order was given.
    out.sort_by_key(|t| TRANSFORMS.iter().position(|x| x.name() == t.name()));
    Ok(out)
}

pub fn lift(bytes: &[u8], options: &Options, transforms: &[&'static dyn Transform]) -> Result<Lifted> {
    lift_with(bytes, options, transforms, None, &[])
}

/// [lift], naming the PDB of a Windows program whose own record of it is
/// out of date.
pub fn lift_with(
    bytes: &[u8],
    options: &Options,
    transforms: &[&'static dyn Transform],
    pdb: Option<&std::path::Path>,
    together: &[(String, Vec<u8>)],
) -> Result<Lifted> {
    progress::step("loading the program");
    let mut image = registry::load(bytes)?;
    let Some(arch) = registry::architecture(image.isa) else {
        bail!("no instruction set crate for {} yet", image.isa);
    };
    let platform = registry::platform(image.platform);
    let mut options = options.clone();
    let mut modules = Vec::new();
    for (name, bytes) in together {
        let module = registry::load(bytes).with_context(|| format!("cannot load {name}"))?;
        anyhow::ensure!(module.isa == image.isa, "{name} is for another processor than the program");
        options.entries.extend(module.functions.iter().map(|f| f.at));
        if module.is_executable(module.entry.addr) {
            options.entries.push(module.entry);
        }
        image.segments.extend(module.segments.iter().cloned());
        image.volatile.extend(module.volatile.iter().cloned());
        image.functions.extend(module.functions.iter().cloned());
        modules.push((name.clone(), module));
    }
    image.segments.sort_by_key(|s| s.addr);
    image.volatile.sort_by_key(|r| r.start);
    options.watch = Some(progress::detail);
    options.say = Some(progress::note);
    let mut ram = observe::Ram::default();
    let loaded = observe::add_code(&mut image, arch, platform, &options, &mut ram)?;
    options.entries.extend(loaded);
    if matches!(image.platform, lift_core::PlatformId::N64 | lift_core::PlatformId::PlayStation) {
        progress::step("analysing code that is loaded later");
    }
    let mut overlays = overlays::add(bytes, &mut image, arch, platform, &mut options);
    overlays.extend(overlays::in_ram(&mut image, arch, platform, &options, &ram));
    overlays.extend(overlays::in_banks(&mut image, arch, platform, &options, &ram));
    let companion = (image.platform == lift_core::PlatformId::Ps2).then(|| second_processor(bytes)).flatten();
    progress::step("analysing code");
    let mut program = discover(arch, platform, &image, &options);
    if let Some(to) = unpacked_code(&image, arch, &program) {
        bail!(
            "this program is packed: it starts at {:#x} by unpacking its real code, which begins at {to:#x} \
             and is not in the file as such. binlift could not unpack it",
            image.entry.addr
        );
    }
    progress::step(format_args!("found {} functions; extracting data", program.functions.len()));
    let data = data_ranges(&image, &program);
    let assets = platform.extract_assets(&image, &data);

    // Only the pointer analysis uses these, and gathering them takes a while.
    if transforms.iter().any(|t| t.name() == "find-pointers") {
        progress::step("gathering type information");
    }
    let facts = transforms
        .iter()
        .any(|t| t.name() == "find-pointers")
        .then(|| facts::gather(bytes, pdb))
        .flatten()
        .unwrap_or_default();
    let cx = Context { arch, image: &image, facts: &facts };
    let applied = transforms.iter().map(|t| (t.name(), t.run(&mut program, &cx))).collect();
    let reports = transforms.iter().filter_map(|t| Some((t.name(), t.report(&program, &cx)?))).collect();
    Ok(Lifted { image, arch, platform, program, overlays, companion, applied, reports, data, assets, notes: Default::default(), port: None, libraries: vec![], modules, library: false, fast_memory: false, keep_flags: false, backend: Default::default() })
}

/// Where a packed Windows program goes once it has unpacked itself: its first
/// function jumps to memory that the file leaves empty. What follows a call
/// does not count, as the call may never return.
fn unpacked_code(image: &Image, arch: &dyn Architecture, program: &Program) -> Option<u64> {
    if image.format != "PE" {
        return None;
    }
    let blocks = program.functions.get(&image.entry)?.blocks.values();
    let mut targets = blocks.flat_map(|b| match &b.last().flow {
        Flow::Jump(t) => vec![*t],
        Flow::Indirect { known, .. } => known.clone(),
        _ => vec![],
    });
    targets.find(|t| image.is_executable(t.addr) && arch.is_empty(image, *t)).map(|t| t.addr)
}

/// The modules that a PlayStation 2 disc brings for its second processor,
/// linked as the runtime links them.
fn second_processor(bytes: &[u8]) -> Option<Overlay> {
    let mut disc = lift_ps1::disc::Disc::open(std::io::Cursor::new(bytes)).ok()?;
    let linked = match lift_ps2::irx::collect(&mut disc)?.link() {
        Ok(linked) => linked,
        Err(e) => {
            progress::step(format_args!("the modules of the second processor do not link: {e}"));
            return None;
        }
    };
    progress::step(format_args!("analysing {} modules of the second processor", linked.modules.len()));
    let image = linked.image();
    let options = Options { entries: linked.entries(), watch: Some(progress::detail), ..Options::default() };
    let program = discover(&lift_mips::R3000A, registry::platform(image.platform), &image, &options);
    Some(Overlay { image, program })
}

fn data_ranges(image: &Image, p: &Program) -> Vec<Range<u64>> {
    let mut code = p.code_ranges();
    code.extend(p.literal_pools.iter().cloned());
    code.extend(p.jump_tables.iter().flat_map(|t| t.data.clone()));
    let code = lift_core::program::merge(code);
    let mut out = Vec::new();
    for s in &image.segments {
        let mut at = s.range().start;
        for c in code.iter().filter(|c| c.end > s.range().start && c.start < s.range().end) {
            if c.start > at {
                out.push(at..c.start);
            }
            at = at.max(c.end);
        }
        if at < s.range().end {
            out.push(at..s.range().end);
        }
    }
    out
}

/// Move a 64-bit Windows program to where nothing is on `system`. One that
/// cannot be moved keeps its address.
pub fn rebase(bytes: Vec<u8>, system: &System) -> Result<Vec<u8>> {
    use lift_formats::pe::{Pe, MACHINE_AMD64, MACHINE_I386};
    let pe = Pe::parse(&bytes).context("not a PE file")?;
    anyhow::ensure!(matches!(pe.machine, MACHINE_AMD64 | MACHINE_I386), "only x86 programs can be rebuilt for {}", system.name);
    anyhow::ensure!(pe.characteristics & 0x2000 == 0, "a DLL is rebuilt with the program that uses it");
    anyhow::ensure!(pe.directory(14).is_none(), ".NET programs hold no native code to rebuild");
    // A 32-bit program stays where it was linked for: its addresses are not the
    // process's.
    if pe.machine == MACHINE_I386 {
        return Ok(bytes);
    }
    Ok(pe.rebased(&bytes, system.base).unwrap_or(bytes))
}

/// The DLLs and plugins that a 32-bit program at `file` brings with it, to be
/// lifted into one image with it. Each stays at the address it was linked for
/// if that is free, above the program and below `end`, and is moved otherwise.
/// The program stays first: its headers are those of the image.
pub fn together(file: &Path, bytes: &[u8], end: u64, replaced: &[&str]) -> Result<Vec<(String, Vec<u8>)>> {
    use lift_formats::pe::{Pe, MACHINE_I386};
    let folder = file.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let list = |folder: &Path| -> Result<Vec<PathBuf>> {
        let entries = std::fs::read_dir(folder).with_context(|| format!("cannot read {}", folder.display()))?;
        let mut all: Vec<PathBuf> = entries.map(|e| Ok(e?.path())).collect::<Result<_>>()?;
        all.sort();
        Ok(all)
    };
    let kind = |p: &Path| p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let here = list(folder)?;
    let mut found: Vec<PathBuf> = here.iter().filter(|p| p.is_file() && kind(p) == "dll").cloned().collect();
    // Plugins are in folders of their own, under names of their own.
    for sub in here.iter().filter(|p| p.is_dir()) {
        found.extend(list(sub)?.into_iter().filter(|p| matches!(kind(p).as_str(), "asi" | "m3d" | "flt")));
    }
    let program = Pe::parse(bytes).context("not a PE file")?;
    let span = |pe: &Pe| pe.image_base..pe.image_base + (pe.size_of_image as u64).next_multiple_of(0x1_0000);
    let mut taken = vec![span(&program)];
    let mut out = Vec::new();
    for path in found {
        let name = path.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if lift_winapi::is_system(&name) || replaced.contains(&name.as_str()) {
            continue;
        }
        let mut bytes = std::fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
        let Some(pe) = Pe::parse(&bytes).filter(|pe| pe.machine == MACHINE_I386) else { continue };
        let free = |r: &std::ops::Range<u64>, taken: &[std::ops::Range<u64>]| {
            r.start >= taken[0].start && r.end <= end && taken.iter().all(|t| r.end <= t.start || t.end <= r.start)
        };
        let mut at = span(&pe);
        if !free(&at, &taken) {
            let length = at.end - at.start;
            let base = (0x1000_0000..end)
                .step_by(0x10_0000)
                .find(|&b| free(&(b..b + length), &taken))
                .with_context(|| format!("there is no room for {name}"))?;
            bytes = pe.rebased(&bytes, base).with_context(|| format!("{name} has no relocation table to move it by"))?;
            at = base..base + length;
        }
        taken.push(at);
        progress::step(format_args!("lifting {name} with the program, at {:#x}", taken[taken.len() - 1].start));
        out.push((name, bytes));
    }
    Ok(out)
}

/// Images of libraries follow that of the program, this far apart.
const LIBRARY_SPACING: u64 = 0x1_0000_0000;

/// The DLL files beside `file` that the program brings with it: those it
/// imports, and those it names and may load itself; and what they need in turn.
fn shipped(file: &Path, image: &Image) -> Result<Vec<(String, Vec<u8>)>> {
    let folder = file.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut there = BTreeMap::new();
    for entry in std::fs::read_dir(folder).with_context(|| format!("cannot read {}", folder.display()))? {
        let path = entry?.path();
        let name = path.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if name.ends_with(".dll") && !lift_winapi::is_system(&name) && path.is_file() {
            there.insert(name, path);
        }
    }
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    let mut wanted = wanted_dlls(image, &there, true);
    while let Some(name) = wanted.pop() {
        visit(&name, &there, &mut seen, &mut found)?;
    }
    Ok(found)
}

/// The names of DLLs that an image imports from, and if `named` those of the
/// folder's that it holds as text.
fn wanted_dlls(image: &Image, there: &BTreeMap<String, PathBuf>, named: bool) -> Vec<String> {
    let mut out: BTreeSet<String> = lift_winapi::imports(image).iter().map(|i| i.dll.to_ascii_lowercase()).collect();
    for dll in out.iter().filter(|d| !lift_winapi::is_system(d) && !there.contains_key(*d)) {
        progress::step(format_args!("{dll} is not beside the program, so calls of it will end the program"));
    }
    if named {
        let held = |needle: &[u8]| {
            image.segments.iter().any(|s| s.bytes.windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle)))
        };
        let wide = |s: &str| s.bytes().flat_map(|b| [b, 0]).collect::<Vec<u8>>();
        out.extend(there.keys().filter(|n| held(n.as_bytes()) || held(&wide(n))).cloned());
    }
    out.retain(|n| there.contains_key(n));
    out.into_iter().collect()
}

/// Add a DLL after all that it needs.
fn visit(
    name: &str,
    there: &BTreeMap<String, PathBuf>,
    seen: &mut BTreeSet<String>,
    found: &mut Vec<(String, Vec<u8>)>,
) -> Result<()> {
    if !seen.insert(name.to_string()) {
        return Ok(());
    }
    let path = &there[name];
    let bytes = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    let image = registry::load(&bytes).with_context(|| format!("cannot load {name}"))?;
    for needed in wanted_dlls(&image, there, true) {
        visit(&needed, there, seen, found)?;
    }
    found.push((name.to_string(), bytes));
    Ok(())
}

/// Move a DLL of such a program to `base`.
fn place_library(bytes: &[u8], system: &System, base: u64) -> Result<Vec<u8>> {
    use lift_formats::pe::{Pe, MACHINE_AMD64};
    let pe = Pe::parse(bytes).context("not a PE file")?;
    anyhow::ensure!(pe.machine == MACHINE_AMD64, "only 64-bit x86 libraries can be rebuilt for {}", system.name);
    anyhow::ensure!(pe.directory(14).is_none(), ".NET libraries hold no native code to rebuild");
    pe.rebased(bytes, base).context("it has no relocation table, so it cannot be moved")
}

impl Lifted {
    /// Lift the DLLs that come with the program at `file`, which is to go to
    /// `system`, each to a place of its own.
    pub fn lift_libraries(
        &mut self,
        file: &Path,
        system: &System,
        options: &Options,
        transforms: &[&'static dyn Transform],
    ) -> Result<()> {
        for (n, (name, bytes)) in shipped(file, &self.image)?.into_iter().enumerate() {
            progress::step(format_args!("lifting {name}"));
            let base = system.base + (n as u64 + 1) * LIBRARY_SPACING;
            let bytes = place_library(&bytes, system, base).with_context(|| format!("cannot rebuild {name}"))?;
            let options = Options { entries: vec![], pointers: vec![], ..options.clone() };
            let mut lifted = lift(&bytes, &options, transforms).with_context(|| format!("cannot lift {name}"))?;
            lifted.library = true;
            match pdb_symbols::read(&bytes, Some(&file.with_file_name(&name)), None) {
                Ok(Some(names)) => drop(names.apply(&mut lifted)),
                Ok(None) => {}
                Err(why) => progress::step(why),
            }
            self.libraries.push((name, lifted));
        }
        Ok(())
    }

    /// Turn the Windows calls of these families into those of `system`. After
    /// all other transforms, which do not know the result. `identity` is the
    /// product name of the system for programs that check it.
    pub fn port(&mut self, system: &'static System, families: Vec<&'static Family>, identity: Option<&str>) {
        let identity = lift_winapi::identity::product(identity).to_string();
        let separate = self.libraries.iter().map(|(name, l)| Library::new(name, &l.image));
        let merged = self.modules.iter().map(|(name, image)| Library::new(name, image));
        let libraries = separate.chain(merged).collect();
        let port = Port::new(system, families, std::env::consts::ARCH, identity, &self.image, libraries);
        let cx = Context { arch: self.arch, image: &self.image, facts: &Default::default() };
        for f in &port.families {
            let sites = f.run(&mut self.program, &cx);
            if sites > 0 {
                self.applied.push((f.name(), sites));
            }
        }
        self.port = Some(port);
    }

    /// LLVM modules; the first holds the entry point.
    pub fn llvm(&self) -> Vec<String> {
        let mut emitter = lift_llvm::Emitter::new(self.arch, self.platform, &self.image, &self.program);
        emitter.annotate(&self.notes);
        emitter.watch(progress::detail);
        if self.library {
            emitter.library();
        }
        for o in &self.overlays {
            emitter.overlay(&o.image, &o.program);
        }
        if !self.keep_flags {
            emitter.drop_unread_flags();
        }
        let mut modules = emitter.code();
        if let Some(c) = &self.companion {
            let mut emitter =
                lift_llvm::Emitter::new(&lift_mips::R3000A, registry::platform(c.image.platform), &c.image, &c.program);
            emitter.companion("iop");
            modules.extend(emitter.code());
        }
        modules
    }
}
