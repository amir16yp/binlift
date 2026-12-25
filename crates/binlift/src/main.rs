use anyhow::{anyhow, Context as _, Result};
use binlift::build::build;
use binlift::{lift, output, registry, select_transforms};
use clap::{Args, Parser, Subcommand};
use lift_analysis::transform::Context;
use lift_analysis::{identify, Options, TRANSFORMS};
use lift_core::CodeAddr;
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
    Lift {
        file: PathBuf,
        /// Output directory
        #[arg(short, long, default_value = "out")]
        output: PathBuf,
        #[command(flatten)]
        lift: LiftArgs,
    },
    /// Compile a lifted directory, or lift and compile an executable
    Build {
        input: PathBuf,
        /// Native program to create [default: <input>.exe, or no extension on Unix]
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Optimisation level passed to clang
        #[arg(short = 'O', default_value = "2")]
        opt_level: String,
        #[command(flatten)]
        lift: LiftArgs,
    },
    /// Run a GBA ROM in the interpreter, without lifting it
    Interp {
        file: PathBuf,
        /// Options for the runtime, such as --headless --frames 60
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        options: Vec<String>,
    },
}

#[derive(Args)]
struct LiftArgs {
    /// Compiler transforms to undo for readability: `all` or a comma-separated
    /// list (see `detect`). None by default; behaviour is the same either way
    #[arg(long, default_value = "")]
    undo: String,
    /// Additional function entry point in hex; set bit 0 for Thumb. Repeatable
    #[arg(long = "entry", value_parser = parse_hex)]
    entries: Vec<u64>,
    /// Do not follow data words that look like function pointers
    #[arg(long)]
    no_pointer_scan: bool,
    /// Runtime library to use instead of the bundled one
    #[arg(long)]
    runtime: Option<PathBuf>,
}

fn parse_hex(s: &str) -> Result<u64, std::num::ParseIntError> {
    u64::from_str_radix(s.trim_start_matches("0x"), 16)
}

fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))
}

fn run_lift(file: &Path, dir: &Path, args: &LiftArgs) -> Result<()> {
    let entries = args.entries.iter().map(|&e| CodeAddr::new(e & !1, (e & 1) as u8)).collect();
    let options = Options { entries, scan_pointers: !args.no_pointer_scan };
    let l = lift(&read(file)?, &options, &select_transforms(&args.undo)?)?;
    let m = output::write(&l, dir, args.runtime.as_deref())?;

    let size = |v: &[std::ops::Range<u64>]| v.iter().map(|r| r.end - r.start).sum::<u64>();
    let decoded = l.assets.iter().filter(|a| a.decoded.is_some()).count();
    println!("{} {:?}, {}", l.image.format, l.image.title, l.image.isa);
    println!(
        "  {} functions, {} bytes of code, {} jump tables",
        l.program.functions.len(),
        size(&l.program.code_ranges()),
        l.program.jump_tables.len()
    );
    println!(
        "  {} bytes of data in {} pieces, {decoded} compressed resources, {} strings",
        size(&l.data),
        m.pieces.iter().filter(|p| p.kind == "data").count(),
        l.assets.len() - decoded
    );
    for (name, sites) in &l.applied {
        println!("  undid {name}: {sites} sites");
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
        let sites = t.run(&mut l.program.clone(), &Context { arch: l.arch, image: &l.image });
        println!("  {:<14} {sites:>7}  {}", t.name(), t.describe());
    }
    Ok(())
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Detect { file } => run_detect(&file),
        Command::Lift { file, output, lift } => run_lift(&file, &output, &lift),
        Command::Build { input, output, opt_level, lift } => {
            let stem = input.file_stem().context("input has no file name")?;
            let output = output.unwrap_or_else(|| PathBuf::from(stem).with_extension(std::env::consts::EXE_EXTENSION));
            let dir = if input.is_dir() {
                input
            } else {
                let dir = output.with_extension("lifted");
                run_lift(&input, &dir, &lift)?;
                dir
            };
            build(&dir, &output, &opt_level)?;
            println!("built {}", output.display());
            Ok(())
        }
        Command::Interp { file, options } => {
            let mut config = lift_runtime::Config::parse(options).map_err(|e| anyhow!(e))?;
            config.title = file.display().to_string();
            config.fps = gba_runtime::FPS;
            let bytes = read(&file)?;
            let image = registry::load(&bytes)?;
            anyhow::ensure!(image.format == "GBA ROM", "only raw GBA ROMs can be interpreted");
            gba_runtime::Gba::interpret(&bytes, config).map_err(|e| anyhow!(e))?.run();
            Ok(())
        }
    }
}
