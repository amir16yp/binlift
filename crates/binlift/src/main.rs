use anyhow::{anyhow, Context as _, Result};
use binlift::build::{build, build_web, clang_flags, Backend};
use binlift::{disc, interpret, lift, lift_with, metadbs, output, pdb_symbols, rebuild, registry, select_transforms, symbols, unpack};
use clap::{Args, Parser, Subcommand};
use lift_analysis::transform::Context;
use lift_analysis::{identify, Options, Transform, TRANSFORMS};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Lift executables to recompilable LLVM IR.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Report the format, instruction set, toolchain and applicable transforms
    Detect { file: PathBuf },
    /// Lift to LLVM IR and extract the embedded data
    #[command(args_override_self = true)]
    Lift {
        file: PathBuf,
        /// Output directory
        #[arg(short, long, default_value = "out")]
        output: PathBuf,
        #[command(flatten)]
        lift: LiftArgs,
    },
    /// Compile a lifted directory, or lift and compile an executable
    #[command(args_override_self = true)]
    Build {
        input: PathBuf,
        /// Native program to create [default: <input>.exe, or no extension on Unix]
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Optimisation: none (quickest to build, for debugging), 0, 1, 2, 3,
        /// s, z, or max (3, for this machine's processor, with full LTO)
        #[arg(short = 'O', long = "opt", default_value = "2", value_parser = ["none", "0", "1", "2", "3", "s", "z", "max"])]
        opt_level: String,
        #[command(flatten)]
        lift: LiftArgs,
    },
    /// Report code that nothing is known to lead to, and what may lead to it
    Orphans {
        file: PathBuf,
        /// Islands to list of each verdict
        #[arg(long, default_value_t = 20)]
        most: usize,
        /// Forget the file's function list and its pointers, and report how
        /// many of the orphans are functions that are found with them
        #[arg(long)]
        blind: bool,
    },
    /// Run a ROM in the interpreter, without lifting it
    Interp {
        file: PathBuf,
        /// Options for the runtime, such as --headless --frames 60
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        options: Vec<String>,
    },
}

#[derive(Args)]
struct LiftArgs {
    /// PDB of a Windows program, for names in the LLVM IR and for
    /// find-pointers. Found by itself if it is where the program says, or
    /// beside the program
    #[arg(long)]
    pdb: Option<PathBuf>,
    /// Compiler transforms to undo for readability: `all` or a comma-separated
    /// list (see `detect`). None by default; behaviour is the same either way
    #[arg(long, default_value = "")]
    undo: String,
    /// Additional function entry point in hex, as printed by --verbose. For ARM,
    /// set bit 0 for Thumb code. Repeatable
    #[arg(long = "entry", value_parser = parse_hex)]
    entries: Vec<u64>,
    /// Do not follow data words that look like function pointers
    #[arg(long)]
    no_pointer_scan: bool,
    /// For a Windows program: do not lift code that nothing was found to lead
    /// to. By default what reads as code is lifted all the same, so that the
    /// program can go there if something does after all (see `orphans`)
    #[arg(long)]
    no_orphans: bool,
    /// Pictures to watch a program for that loads its code while it runs, as
    /// those for the Atari Lynx do. Code that it does not load in this time is
    /// interpreted
    #[arg(long, value_name = "N", default_value_t = Options::default().observe)]
    observe: u64,
    /// Disc to watch it with, as a `.cue` file. For PC Engine CDs: the program to
    /// lift is then the ROM of the System Card
    #[arg(long, value_name = "FILE")]
    disc: Option<PathBuf>,
    /// Also make the program buildable for browsers, as WebAssembly (2D
    /// consoles and 32-bit Windows programs). `build` then builds that, into a
    /// folder
    #[arg(long)]
    web: bool,
    /// For a jar or class file: the class to start, where nothing else says
    #[arg(long, value_name = "CLASS")]
    main: Option<String>,
    /// For a jar or class file: a library it needs, besides those that its
    /// manifest names. Repeatable
    #[arg(long = "classpath", value_name = "JAR")]
    class_path: Vec<PathBuf>,
    /// For a jar or class file: C source of its native methods, to link in
    /// (JNI libraries for macOS can be loaded as they are). Repeatable
    #[arg(long, value_name = "FILE.c")]
    native: Vec<PathBuf>,
    /// With --web, for a Windows program: a file, folder or pattern to bundle
    /// besides those that the program names. Repeatable
    #[arg(long, value_name = "PATH")]
    include: Vec<String>,
    /// With --web: do not add the arguments that `metadbs/build-args.json`,
    /// here or beside binlift, has for this program
    #[arg(long)]
    no_build_args: bool,
    /// What a recompiled 2D or 3D console program shows its picture with; only
    /// this is built into it [default: wgpu]
    #[arg(long, value_enum, value_name = "NAME")]
    backend: Option<Backend>,
    /// Runtime library to use instead of the bundled one
    #[arg(long)]
    runtime: Option<PathBuf>,
    /// System that a Windows program is rebuilt for: `windows` keeps its calls,
    /// `macos` turns them into calls of macOS [default: this system]
    #[arg(long, value_name = "SYSTEM", value_parser = ["windows", "macos", "web"], default_value = if cfg!(target_os = "macos") { "macos" } else { "windows" }, hide_default_value = true)]
    to: String,
    /// Windows functions to turn into calls of that system: `all` or a
    /// comma-separated list of families (see `detect`). The program ends when it
    /// calls any other
    #[arg(long, value_name = "FAMILIES", default_value = "all")]
    api: String,
    /// With --to macos: the system that programs find when they check which one
    /// runs them: `libernt`, `windows`, or any product name [default: libernt]
    #[arg(long, value_name = "NAME")]
    identity: Option<String>,
    /// With --to macos: let the compiler optimise accesses to memory. Faster,
    /// but programs whose threads wait on each other may hang
    #[arg(long)]
    fast_memory: bool,
    /// Keep every condition flag up to date across calls and returns, also
    /// those that no code was seen to read
    #[arg(long)]
    keep_flags: bool,
    /// Names of functions and variables: a directory of databases, or one of
    /// them [default: `metadbs/symbols` here or beside binlift]
    #[arg(long, value_name = "PATH")]
    symbols: Option<PathBuf>,
}

fn parse_hex(s: &str) -> Result<u64, std::num::ParseIntError> {
    u64::from_str_radix(s.trim_start_matches("0x"), 16)
}

/// A `.cue` sheet stands for the disc image it names.
fn read(path: &Path) -> Result<Vec<u8>> {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("cue")) {
        let pc_engine = lift_pce::disc::Disc::open(path).is_ok_and(|d| d.is_pc_engine());
        let path = path.display();
        anyhow::ensure!(!pc_engine, "this disc needs the System Card: give its ROM instead, and add --disc {path}");
    }
    let path = &lift_ps1::disc::image_path(path);
    let mut bytes = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    add_firmware(path, &mut bytes);
    Ok(bytes)
}

/// A SNES chip with its program inside needs that program: take it from a file
/// beside the ROM, as if it had been appended.
fn add_firmware(path: &Path, bytes: &mut Vec<u8>) {
    let snes = path.extension().is_some_and(|e| ["sfc", "smc", "swc", "fig"].iter().any(|x| e.eq_ignore_ascii_case(x)));
    let Some((name, size)) = lift_snes::missing_firmware(bytes).filter(|_| snes) else { return };
    for extension in ["rom", "bin"] {
        if let Ok(firmware) = std::fs::read(path.with_file_name(format!("{name}.{extension}"))) {
            if firmware.len() == size {
                return bytes.extend(firmware);
            }
        }
    }
}

/// `name` is what the program to build is called, unless the file names itself.
fn run_lift(file: &Path, dir: &Path, name: &Path, args: &LiftArgs) -> Result<()> {
    let original = read(file)?;
    let mut bytes = unpack::if_packed(original.clone());
    let mut image = registry::load(&bytes)?;
    // For a Windows program, --web is --to web.
    let to = if args.web { "web" } else { &args.to };
    let system = lift_winapi::system(to).filter(|_| image.format == "PE");
    let linked_at = lift_formats::pe::Pe::parse(&bytes).map(|pe| pe.image_base);
    if let Some(system) = system {
        bytes = binlift::rebase(bytes, system)?;
        image = registry::load(&bytes)?;
    }
    if args.backend.is_some() {
        anyhow::ensure!(
            image.format != "PE" && registry::runtime_library(image.platform).is_some(),
            "--backend is for console programs"
        );
    }
    let arch = registry::architecture(image.isa);
    // Hashed as the file is, and moved along if the program was.
    let mut known = symbols::find(&original, image.platform, args.symbols.as_deref())?;
    if let (Some(db), Some(from), Some(pe)) = (&mut known, linked_at, lift_formats::pe::Pe::parse(&bytes)) {
        db.moved(pe.image_base.wrapping_sub(from));
    }
    let entries: Vec<_> = arch.map_or(vec![], |arch| args.entries.iter().map(|&e| arch.code_pointer(e)).collect());
    let options =
        Options { entries, pointers: vec![], scan_pointers: !args.no_pointer_scan, orphans: image.format == "PE" && !args.no_orphans, observe: args.observe, disc: args.disc.clone(), ..Default::default() };
    // A 32-bit program's DLLs are lifted with it.
    let narrow = system.is_some() && lift_formats::pe::Pe::parse(&bytes).is_some_and(|pe| !pe.wide);
    // In a browser it has the first 512 MB (`GUEST_END` in win-web).
    let end = if system.is_some_and(|s| s.prebuilt) { 0x2000_0000 } else { 0x7000_0000 };
    // The browser's and the Mac's runtimes stand in for these.
    let replaced: &[&str] = if system.is_some_and(|s| s.prebuilt || s.name == "macos") { &["sdl2.dll"] } else { &[] };
    let together = if narrow { binlift::together(file, &bytes, end, replaced)? } else { vec![] };
    // The PDBs of the program and of the DLLs lifted with it, then what is
    // known by hand, which counts over them.
    let mut database: Option<symbols::Database> = None;
    let mut pdb = args.pdb.clone();
    let modules = together.iter().map(|(name, bytes)| (file.with_file_name(name), bytes, None));
    for (path, bytes, given) in std::iter::once((file.to_path_buf(), &bytes, args.pdb.as_deref())).chain(modules) {
        match pdb_symbols::read(bytes, Some(&path), given) {
            Ok(Some(mut names)) => {
                // find-pointers takes its types from the program's.
                if pdb.is_none() && path == file {
                    pdb = names.sources.first().map(|s| PathBuf::from(&s.url));
                }
                // What the PDB calls a function surely is code.
                if let Some(arch) = arch {
                    for s in names.symbols.iter_mut().filter(|s| s.kind == symbols::Kind::Function) {
                        s.mode = u64::from_str_radix(&s.addr, 16).ok().map(|at| arch.code_pointer(at).mode);
                    }
                }
                match &mut database {
                    Some(all) => all.add(names),
                    None => database = Some(names),
                }
            }
            Ok(None) => {}
            Err(why) => eprintln!("{why}"),
        }
    }
    if let Some(known) = known {
        match &mut database {
            Some(all) => all.add(known),
            None => database = Some(known),
        }
    }
    let mut options = options;
    options.entries.extend(database.iter().flat_map(|d| d.entries()));
    let mut l = lift_with(&bytes, &options, &select_transforms(&args.undo)?, pdb.as_deref(), &together)?;
    if l.image.title.is_empty() {
        l.image.title = name.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    }
    if let Some(system) = system {
        let transforms = select_transforms(&args.undo)?;
        // 32-bit programs have their own set of what is replaced.
        let system = match system.narrow {
            Some(narrow) if l.image.isa == lift_core::Isa::X86 => narrow,
            _ => system,
        };
        anyhow::ensure!(!(system.wide && system.prebuilt), "only 32-bit programs can be built for the web");
        if system.wide {
        l.lift_libraries(file, system, &options, &transforms)?;
        }
        l.port(system, lift_winapi::select(system, &args.api).map_err(|e| anyhow!(e))?, args.identity.as_deref());
        l.fast_memory = args.fast_memory;
    }
    l.keep_flags = args.keep_flags;
    l.backend = args.backend.unwrap_or_default();
    let named = database.as_ref().map(|d| d.apply(&mut l));
    let m = output::write(&l, dir, args.runtime.as_deref())?;
    if l.port.as_ref().is_some_and(|p| p.system.prebuilt) {
        binlift::bundle::collect(file, &bytes, &args.include, dir)?;
    } else if args.web {
        anyhow::ensure!(args.include.is_empty(), "--include is for Windows programs");
        let name = m.runtime.as_deref().context("this program has no runtime, so it cannot be built for the web")?;
        binlift::build::install_web(dir, name, &output::program_name(&m.title))?;
    }
    if l.image.format == "PE" && l.port.is_none() {
        rebuild::install(dir, &l, &bytes, &output::program_name(&m.title), args.runtime.as_deref())?;
    }

    let size = |v: &[std::ops::Range<u64>]| v.iter().map(|r| r.end - r.start).sum::<u64>();
    let decoded = l.assets.iter().filter(|a| a.decoded.is_some()).count();
    println!("{} {:?}, {}", l.image.format, l.image.title, l.image.isa);
    println!(
        "  {} functions, {} bytes of code, {} jump tables",
        l.program.functions.len(),
        size(&l.program.code_ranges()),
        l.program.jump_tables.len()
    );
    if !l.overlays.is_empty() {
        println!(
            "  {} more functions, {} bytes of code, in {} pieces that are loaded later",
            l.overlays.iter().map(|o| o.program.functions.len()).sum::<usize>(),
            l.overlays.iter().map(|o| size(&o.program.code_ranges())).sum::<u64>(),
            l.overlays.len()
        );
    }    println!(
        "  {} bytes of data in {} pieces, {decoded} compressed resources, {} strings",
        size(&l.data),
        m.pieces.iter().filter(|p| p.kind == "data").count(),
        l.assets.len() - decoded
    );
    if let (Some(d), Some(n)) = (&database, &named) {
        println!("  symbols: {} functions named, {} instructions commented", n.functions, n.comments);
        for s in &d.sources {
            let license = if s.license.is_empty() { String::new() } else { format!(" ({})", s.license) };
            println!("    {}: {}{license}", s.id, s.url);
        }
    }
    for (name, sites) in &l.applied {
        println!("  {name}: {sites} sites");
    }
    for (name, library) in &l.libraries {
        println!("  {name}: {} functions, built as a library of the program", library.program.functions.len());
    }
    if let Some(port) = &l.port {
        let (report, missing) = port.report(&l.image);
        let all = report.lines().count();
        println!("  {} of {all} Windows functions mapped to {}; see imports.txt", all - missing, port.system.name);
    }
    println!("wrote {}", dir.display());
    let disc = args.disc.as_deref().or((l.image.format == "PlayStation disc").then_some(file));
    // Nothing to say of a disc the program will find by itself.
    if let Some(disc) = disc.filter(|d| d.parent() != dir.parent()) {
        println!("  run the program with --disc {}, or put the disc image beside it", disc.display());
    }
    Ok(())
}

/// Give an already lifted console program another backend.
fn set_backend(dir: &Path, backend: Backend, runtime: Option<&Path>) -> Result<()> {
    let path = dir.join("manifest.json");
    let text = std::fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
    let m: output::Manifest = serde_json::from_str(&text).with_context(|| format!("cannot read {}", path.display()))?;
    let name = m.runtime.context("--backend is for console programs")?;
    binlift::build::install(dir, &name, &output::program_name(&m.title), runtime, backend)
}

/// Whether a file is Java bytecode, which is lifted by its own path.
fn is_java(file: &Path) -> bool {
    use std::io::Read as _;
    let mut head = [0; 8];
    let Ok(mut f) = std::fs::File::open(file) else { return false };
    if f.read_exact(&mut head).is_err() {
        return false;
    }
    lift_jvm::is_class(&head)
        || head.starts_with(b"PK") && std::fs::read(file).is_ok_and(|b| lift_jvm::is_jar(&b))
}

fn run_java(file: &Path, dir: &Path, args: &LiftArgs) -> Result<()> {
    let l = lift_jvm::build::write(file, dir, args.main.as_deref(), &args.class_path, &args.native)?;
    println!("Java bytecode, starting at {}", l.main.replace('/', "."));
    println!("  {} classes, {} methods, with the library that stands in for the JDK's", l.classes, l.methods);
    if l.graphical {
        println!("  AWT and Swing drawn with Metal on macOS, WebGPU in a browser");
    }
    if !l.missing.is_empty() {
        println!("  {} things it uses have no replacement; see missing.txt", l.missing.len());
    }
    println!("wrote {}", dir.display());
    Ok(())
}

/// Whether a file is a PICO-8 cart, which is lifted by its own path.
fn is_pico8(file: &Path) -> bool {
    use std::io::Read as _;
    let mut head = Vec::new();
    let Ok(f) = std::fs::File::open(file) else { return false };
    f.take(16).read_to_end(&mut head).is_ok() && lift_pico8::is_cart(&file.to_string_lossy(), &head)
}

fn run_pico8(file: &Path, dir: &Path, args: &LiftArgs) -> Result<()> {
    let include: Vec<PathBuf> = args.include.iter().map(PathBuf::from).collect();
    let w = lift_pico8::build::write(file, dir, &include)?;
    println!("PICO-8 cart with {} bytes of Lua", w.code);
    if w.carts.len() > 1 {
        println!("  with the carts it loads: {}", w.carts[1..].join(", "));
    }
    println!("wrote {}", dir.display());
    Ok(())
}

fn run_disc(file: &Path, dir: &Path, name: &Path) -> Result<()> {
    let name = name.file_stem().unwrap_or_default().to_string_lossy();
    let r = disc::lift(&read(file)?, dir, &name, |source| println!("  {source}"))?;
    println!("{}: {} binaries ({} with code followed), {} other files", r.kind, r.binaries, r.with_code, r.other_files);
    if r.llvm > 0 {
        println!("  {} 32 and 64-bit programs also as LLVM IR", r.llvm);
    }
    if r.cabinets > 0 {
        println!("  {} cabinet files are kept packed; the binaries inside them are not lifted yet", r.cabinets);
    }
    println!("wrote {}", dir.display());
    Ok(())
}

fn run_detect(file: &Path) -> Result<()> {
    let bytes = read(file)?;
    let found = registry::detect(&bytes);
    anyhow::ensure!(!found.is_empty(), "unrecognised file format");
    for (_, d) in &found {
        println!("format       {} ({}%): {}", d.format, d.confidence, d.evidence.join(", "));
    }
    let image = registry::load(&bytes)?;
    println!("instructions {}", image.isa);
    println!("platform     {:?}", image.platform);
    println!("sha1         {}", symbols::sha1(&bytes, image.platform));
    println!("sha256       {}", metadbs::sha256(&std::fs::read(file)?));
    let guesses = identify(&image);
    if guesses.is_empty() {
        println!("toolchain    unknown");
    }
    for g in guesses {
        println!("toolchain    {}: {}", g.toolchain, g.evidence);
    }
    println!("transforms   (sites when each is applied alone)");
    let l = lift(&bytes, &Options::default(), &[])?;
    for t in TRANSFORMS {
        let sites =
            t.run(&mut l.program.clone(), &Context { arch: l.arch, image: &l.image, facts: &Default::default() });
        println!("  {:<14} {sites:>7}  {}", t.name(), t.describe());
    }
    for system in lift_winapi::SYSTEMS.iter().filter(|_| l.image.format == "PE" && l.image.isa.to_string().contains("64")) {
        println!("Windows calls (sites that --to {} --api changes)", system.name);
        for f in system.families {
            let sites =
                f.run(&mut l.program.clone(), &Context { arch: l.arch, image: &l.image, facts: &Default::default() });
            println!("  {:<14} {sites:>7}  {}", f.name(), f.describe());
        }
    }
    Ok(())
}

/// The command line, with the arguments that are known for the program put before
/// those that were given: of an option that takes one value, the last one counts.
fn parse(mut line: Vec<OsString>) -> Result<Cli> {
    let cli = Cli::parse_from(&line);
    let (Command::Lift { file, lift, .. } | Command::Build { input: file, lift, .. }) = &cli.command else {
        return Ok(cli);
    };
    if !lift.web || lift.no_build_args || !file.is_file() {
        return Ok(cli);
    }
    let bytes = std::fs::read(file).with_context(|| format!("cannot read {}", file.display()))?;
    let Some(known) = metadbs::build_args(&bytes)?.filter(|k| !k.web.is_empty()) else { return Ok(cli) };
    println!("{}: adding {} from build-args.json", known.name, known.web.join(" "));
    // After the name of binlift and the command.
    line.splice(2..2, known.web.iter().map(OsString::from));
    Cli::try_parse_from(line).with_context(|| format!("build-args.json has wrong arguments for {}", known.name))
}

fn run_orphans(file: &Path, most: usize, blind: bool) -> Result<()> {
    let mut image = registry::load(&read(file)?)?;
    let arch = registry::architecture(image.isa).context("no instruction set crate for this program")?;
    let platform = registry::platform(image.platform);
    let mut options = Options::default();
    let truth = blind.then(|| lift_analysis::discover(arch, platform, &image, &options));
    if blind {
        image.functions.clear();
        options.scan_pointers = false;
    }
    let (imports, undeclared) = import_models(&image);
    println!("{} imports with a declaration, {} without", imports.len(), undeclared.len());
    for names in undeclared.chunks(6) {
        println!("  {}", names.join(" "));
    }
    let report = lift_analysis::orphans::find(arch, platform, &image, &options, &imports);
    print!("{}", report.text(most));
    if let Some(truth) = truth {
        println!("\nagainst the {} functions found with the file's lists and pointers:", truth.functions.len());
        let starts: std::collections::BTreeSet<u64> =
            truth.functions.values().flat_map(|f| f.blocks.values()).flat_map(|b| &b.insns).map(|i| i.at.addr).collect();
        let mut tally = std::collections::BTreeMap::new();
        for island in &report.islands {
            let (function, code, all): &mut (usize, usize, usize) = tally.entry(island.verdict).or_default();
            *function += island.functions.iter().filter(|f| truth.functions.contains_key(f)).count();
            *code += island.functions.iter().filter(|f| starts.contains(&f.addr)).count();
            *all += island.functions.len();
        }
        for (verdict, (function, code, all)) in tally {
            println!("  {verdict:?}: of {all}, {function} are function starts and {code} are instructions");
        }
    }
    Ok(())
}

/// What is known of the Windows functions a program imports, and the names of
/// those nothing is known of.
fn import_models(image: &lift_core::Image) -> (lift_analysis::orphans::Imports, Vec<String>) {
    use lift_winapi::Kind;
    if image.format != "PE" {
        return Default::default();
    }
    let (declared, missing) = lift_winapi::declared(image);
    let models = declared.into_iter().filter_map(|(slot, api)| {
        let params = match &api.kind {
            Kind::Call { params, .. } | Kind::Constant { params, .. } => params,
            Kind::Data { .. } => return None,
        };
        let (mut slots, mut pointers) = (0, vec![]);
        for p in params {
            match p.as_str() {
                "cpu" | "va" => continue,
                "ptr" | "wstr" | "path" | "wpath" | "file" => pointers.push(slots),
                _ => {}
            }
            slots += if image.isa == lift_core::Isa::X86 && matches!(p.as_str(), "i64" | "double") { 2 } else { 1 };
        }
        let import = lift_analysis::orphans::Import {
            slots,
            pointers,
            callee_pops: !api.cdecl && !params.iter().any(|p| p == "va"),
            returns: return_values(&api.name),
        };
        Some((slot, import))
    });
    (models.collect(), missing)
}

/// What a function of Windows returns, where that is a few small numbers that
/// programs choose between. A declaration gives only the type.
fn return_values(name: &str) -> Vec<u64> {
    let upto = |n: u64| (0..n).collect::<Vec<_>>();
    match name.trim_end_matches(['A', 'W']) {
        // The button pressed.
        "MessageBox" | "MessageBoxEx" => (1..=11).collect(),
        "GetDriveType" => upto(7),
        // Not pressed, pressed, and pressed since last asked.
        "GetAsyncKeyState" | "GetKeyState" => vec![0, 1, 0x8000, 0xffff_8001],
        "GetMessage" => vec![0, 1, 0xffff_ffff],
        "PeekMessage" => upto(2),
        "WaitForSingleObject" => vec![0, 0x80, 0x102, 0xffff_ffff],
        // Which of the programs of Windows this is, and its processor.
        "GetACP" => vec![932, 936, 949, 950, 1250, 1251, 1252],
        "GetSystemMetrics" => upto(3),
        _ => vec![],
    }
}

fn main() -> Result<()> {
    binlift::progress::enable();
    match parse(std::env::args_os().collect())?.command {
        Command::Detect { file } if is_java(&file) => {
            println!("format       Java bytecode ({})", file.display());
            Ok(())
        }
        Command::Detect { file } if is_pico8(&file) => {
            println!("format       PICO-8 cart ({})", file.display());
            Ok(())
        }
        Command::Detect { file } => run_detect(&file),
        Command::Lift { file, output, lift } if is_pico8(&file) => run_pico8(&file, &output, &lift),
        Command::Build { input, output, opt_level, lift } if is_pico8(&input) => {
            let name = input.file_name().context("input has no file name")?.to_string_lossy().into_owned();
            let stem = name.strip_suffix(".p8.png").or_else(|| name.strip_suffix(".p8")).unwrap_or(&name);
            let stem = if lift.web { format!("{stem}-web") } else { stem.to_string() };
            let output = output.unwrap_or_else(|| PathBuf::from(stem));
            let dir = PathBuf::from(format!("{}.lifted", output.display()));
            run_pico8(&input, &dir, &lift)?;
            lift_pico8::build::build(&dir, &output, &clang_flags(&opt_level, lift.web), lift.web)
        }
        Command::Lift { file, output, lift } if is_java(&file) => run_java(&file, &output, &lift),
        Command::Build { input, output, opt_level, lift } if is_java(&input) => {
            let stem = input.file_stem().context("input has no file name")?.to_string_lossy().into_owned();
            let name = if lift.web { format!("{stem}-web") } else { stem };
            let output = output.unwrap_or_else(|| PathBuf::from(&name));
            // Beside the program, and never the jar's or the class's own name.
            let dir = PathBuf::from(format!("{}.lifted", output.display()));
            run_java(&input, &dir, &lift)?;
            lift_jvm::build::build(&dir, &output, &clang_flags(&opt_level, lift.web), lift.web)
        }
        Command::Lift { file, output, lift } => {
            if !file.is_dir() && disc::detect(&read(&file)?) {
                anyhow::ensure!(lift.backend.is_none(), "--backend is for console programs");
                run_disc(&file, &output, &file)
            } else {
                run_lift(&file, &output, &file, &lift)
            }
        }
        Command::Build { input, output, opt_level, lift } => {
            let stem = input.file_stem().context("input has no file name")?;
            let output = match output {
                Some(output) => output,
                None if lift.web => PathBuf::from(format!("{}-web", stem.to_string_lossy())),
                None => {
                    let name = PathBuf::from(stem).with_extension(std::env::consts::EXE_EXTENSION);
                    // A game on a disc finds the image beside it, so that is
                    // where it goes.
                    let game = !input.is_dir() && {
                        let bytes = read(&input)?;
                        lift_ps1::is_disc(&bytes)
                    };
                    if game {
                        input.with_file_name(name)
                    } else {
                        name
                    }
                }
            };            if !input.is_dir() && disc::detect(&read(&input)?) {
                // The input has the extension the output would get.
                let output = if output.extension().is_some_and(|e| e == "exe") || output.extension().is_none() {
                    PathBuf::from(format!("{}-rebuilt.iso", stem.to_string_lossy()))
                } else {
                    output
                };
                anyhow::ensure!(lift.backend.is_none(), "--backend is for console programs");
                let dir = output.with_extension("lifted");
                run_disc(&input, &dir, &output)?;
                build(&dir, &output, &opt_level)?;
                return Ok(());
            }
            let dir = if input.is_dir() {
                if let Some(backend) = lift.backend {
                    set_backend(&input, backend, lift.runtime.as_deref())?;
                }
                input
            } else {
                let dir = output.with_extension("lifted");
                run_lift(&input, &dir, &output, &lift)?;
                dir
            };
            if lift.web {
                build_web(&dir, &output, &opt_level)
            } else {
                build(&dir, &output, &opt_level)
            }
        }
        Command::Orphans { file, most, blind } => run_orphans(&file, most, blind),
        Command::Interp { file, options } => {
            let mut config = lift_runtime::Config::parse(options).map_err(|e| anyhow!(e))?;
            config.title = file.display().to_string();
            if config.disc.is_none() && file.extension().is_some_and(|e| e.eq_ignore_ascii_case("iso")) {
                config.disc = Some(file.clone());
            }
            interpret(&read(&file)?, config)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_arguments_win_over_known_ones() {
        let line = "binlift build --include a --observe 1 -O 1 --include b game.exe --observe 2 -O 3 --web";
        let Command::Build { opt_level, lift, .. } = Cli::parse_from(line.split(' ')).command else { panic!() };
        assert_eq!(lift.include, ["a", "b"]);
        assert_eq!((lift.observe, opt_level.as_str()), (2, "3"));
    }
}
