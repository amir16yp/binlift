//! Lifting the code that a program loads while it runs, where it can be found
//! in the file.

use crate::observe::Ram;
use crate::progress;
use lift_analysis::{discover, Options};
use lift_core::{Architecture, CodeAddr, Image, Platform, PlatformId, Program, Segment};
use std::collections::BTreeMap;

/// Code that is in memory only at times, with the image it was lifted from.
pub struct Overlay {
    pub image: Image,
    pub program: Program,
}

fn at(a: u32) -> CodeAddr {
    CodeAddr::new(a as u64, 0)
}

fn data(name: String, addr: u64, bytes: Vec<u8>) -> Segment {
    Segment { name, addr, bytes, executable: false, read_only: true }
}

/// Find the pieces and lift each. Adds to the image what the runtime needs to
/// know about them, and to the options the functions of the program itself.
pub fn add(
    file: &[u8],
    image: &mut Image,
    arch: &dyn Architecture,
    platform: &dyn Platform,
    options: &mut Options,
) -> Vec<Overlay> {
    // `known` is data that says where functions are.
    let lift = |number: usize, count: usize, ram: u32, bytes: Vec<u8>, functions: &[u32], known: &[Segment], image: &Image, options: &Options| {
        progress::step(format_args!(
            "analysing later code {number} of {count}: {} KB at {ram:#010x}",
            bytes.len().div_ceil(1024)
        ));
        let segment = Segment {
            name: format!("overlay{number}"),
            addr: ram as u64,
            bytes,
            executable: true,
            read_only: false,
        };
        let entry = at(functions.first().copied().unwrap_or(ram));
        let code = segment.range();
        let known = known.iter().filter(|d| d.range().end <= code.start || d.range().start >= code.end);
        let segments = std::iter::once(segment).chain(known.cloned()).collect();
        let mut part = Image { segments, entry, functions: vec![], ..image.clone() };
        let mut options = options.clone();
        options.entries = functions.iter().map(|&a| at(a)).collect();
        let program = discover(arch, platform, &part, &options);
        // Only the code is this piece's to load.
        part.segments.truncate(1);
        Overlay { image: part, program }
    };
    let mut table: Vec<u32> = vec![];
    let mut out = vec![];
    let mut extra = vec![];
    let address = match image.platform {
        PlatformId::N64 => {
            let Some(rom) = image.segment(lift_n64::ROM).map(|s| s.bytes.clone()) else { return vec![] };
            let code = lift_n64::overlays::find(&rom);
            options.entries.extend(code.boot.iter().map(|&a| at(a)));
            // The program writes to its data: tables can be read from it, but
            // nothing there is a constant.
            let known: Vec<Segment> = code.data.into_iter().map(|d| Segment { read_only: false, ..data("data".into(), d.ram as u64, d.bytes) }).collect();
            for (n, p) in code.pieces.iter().enumerate() {
                let bytes = rom[p.rom..p.rom + p.len].to_vec();
                let mut options = options.clone();
                let from = code.pointers.partition_point(|&a| a < p.ram);
                let to = code.pointers.partition_point(|&a| a < p.ram + p.len as u32);
                options.pointers = code.pointers[from..to].iter().map(|&a| at(a)).collect();
                out.push(lift(n + 1, code.pieces.len(), p.ram, bytes, &p.functions, &known, image, &options));
                table.extend([p.ram, p.rom as u32, p.len as u32]);
            }
            lift_n64::overlays::TABLE
        }
        PlatformId::PlayStation if image.format == "PlayStation disc" => {
            let Some(exe) = image.segments.iter().find(|s| s.executable).map(Segment::range) else { return vec![] };
            let pieces = lift_ps1::overlays::find(file, exe);
            let count = pieces.len();
            for (n, p) in pieces.into_iter().enumerate() {
                let number = n + 1;
                out.push(lift(number, count, p.ram, p.bytes.clone(), &p.functions, &[], image, options));
                table.extend([p.ram, p.bytes.len() as u32]);
                let addr = lift_ps1::overlays::BYTES + ((number as u64) << 24);
                extra.push(data(format!("overlay{number}"), addr, p.bytes));
            }
            lift_ps1::overlays::TABLE
        }
        _ => return vec![],
    };
    if !table.is_empty() {
        let bytes = table.iter().flat_map(|w| w.to_le_bytes()).collect();
        image.segments.push(data("overlays".into(), address, bytes));
    }
    image.segments.extend(extra);
    out
}

/// Lift what a trial run saw run in switched banks of a Mega Drive cartridge,
/// each bank at the addresses it was seen at. Adds to the image the list that
/// says which piece is which. These must be the only overlays.
pub fn in_banks(image: &mut Image, arch: &dyn Architecture, platform: &dyn Platform, options: &Options, ram: &Ram) -> Vec<Overlay> {
    const PAGE: usize = lift_megadrive::PAGE;
    let Some(first) = image.segments.first().map(|s| s.bytes.clone()) else { return vec![] };
    let beyond = image.segment(lift_megadrive::BEYOND).map_or_else(Vec::new, |s| s.bytes.clone());
    let mut out = vec![];
    let mut places = vec![];
    for (place, bank, arrivals) in &ram.banks {
        let Some(&entry) = arrivals.first() else { continue };
        let mut bytes: Vec<u8> = first.iter().chain(&beyond).skip(bank * PAGE).take(PAGE).copied().collect();
        bytes.resize(PAGE, 0xff);
        let start = (place * PAGE) as u64;
        progress::step(format_args!("analysing bank {bank} where it runs at {start:#08x}"));
        let code = Segment { name: format!("bank{bank}"), addr: start, bytes, executable: true, read_only: true };
        // The first bank never moves, so code here can read its tables.
        let fixed = data("fixed".into(), 0, first[..first.len().min(PAGE)].to_vec());
        let segments = vec![code, fixed];
        let mut part = Image { segments, entry, functions: vec![], volatile: vec![], ..image.clone() };
        let options = Options { entries: arrivals.clone(), pointers: vec![], scan_pointers: false, sweep: false, ..options.clone() };
        let program = discover(arch, platform, &part, &options);
        part.segments.truncate(1);
        out.push(Overlay { image: part, program });
        places.extend([*place as u32, *bank as u32]);
    }
    if !places.is_empty() {
        let bytes = places.iter().flat_map(|w| w.to_le_bytes()).collect();
        image.segments.push(data("places".into(), lift_megadrive::PLACES, bytes));
    }
    out
}

/// Instructions this far apart belong to the same routine.
const GAP: u32 = 64;
/// How far a routine is followed past the last instruction that ran.
const TAIL: usize = 0x1000;

/// Whether all of a run of instructions is in `rom` at `at`, with the same
/// spacing.
fn is_at(rom: &[u8], run: &[(u32, &[u8])], at: usize) -> bool {
    let start = run[0].0;
    run.iter().all(|&(a, b)| rom.get(at + (a - start) as usize..).is_some_and(|r| r.starts_with(b)))
}

fn runs(code: &gba_runtime::RamCode) -> Vec<Vec<(u32, &[u8])>> {
    let instructions: Vec<(u32, &[u8])> = code.iter().map(|(&a, b)| (a, &b[..])).collect();
    instructions.chunk_by(|a, b| b.0 - a.0 <= GAP).map(<[_]>::to_vec).collect()
}

/// The copies of parts of `rom` that the instructions seen in RAM belong to:
/// by how far the copy is from the original, what ran there. What was generated
/// in RAM belongs to none, and is left to the interpreter.
fn placements(rom: &[u8], seen: &[gba_runtime::RamCode], step: usize) -> (BTreeMap<i64, gba_runtime::RamCode>, Vec<gba_runtime::RamCode>) {
    let mut all: Vec<_> = seen.iter().flat_map(runs).collect();
    // The longest say best where they are from.
    all.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    all.dedup();
    let mut out: BTreeMap<i64, gba_runtime::RamCode> = BTreeMap::new();
    let mut generated = vec![];
    for run in all {
        let (start, first) = run[0];
        let known = out.keys().copied().find(|&d| usize::try_from(start as i64 - d).is_ok_and(|at| is_at(rom, &run, at)));
        let search = || {
            let ends = rom.len().saturating_sub(first.len());
            let at = (0..ends).step_by(step).find(|&at| rom[at] == first[0] && is_at(rom, &run, at))?;
            Some(start as i64 - at as i64)
        };
        let Some(distance) = known.or_else(search) else {
            generated.push(run.iter().map(|&(a, b)| (a, b.to_vec())).collect());
            continue;
        };
        out.entry(distance).or_default().extend(run.iter().map(|&(a, b)| (a, b.to_vec())));
    }
    (out, generated)
}

/// More routines that the program made itself than this are not lifted: it
/// may be writing new ones all the time.
const MAX_GENERATED: usize = 64;

/// Code to lift: where it runs, its bytes, and how many of them ran.
type Piece = (u32, Vec<u8>, usize);

/// The routines that the program wrote to RAM itself, as far as they ran
/// without a gap. The runtime only uses them while memory holds these bytes.
fn made(runs_seen: &[gba_runtime::RamCode]) -> Vec<Piece> {
    let mut out: Vec<Piece> = vec![];
    for run in runs_seen {
        let mut pieces: Vec<(u32, Vec<u8>)> = vec![];
        for (&at, bytes) in run {
            match pieces.last_mut() {
                Some((start, all)) if *start + all.len() as u32 == at => all.extend(bytes),
                _ => pieces.push((at, bytes.clone())),
            }
        }
        for (start, bytes) in pieces {
            if out.len() < MAX_GENERATED && !out.iter().any(|p| p.0 == start && p.1 == bytes) {
                let ran = bytes.len();
                out.push((start, bytes, ran));
            }
        }
    }
    out
}

/// Lift the routines that a program copies from its ROM to RAM. Adds to the
/// image what the runtime needs to tell whether they are there.
pub fn in_ram(image: &mut Image, arch: &dyn Architecture, platform: &dyn Platform, options: &Options, ram: &Ram) -> Vec<Overlay> {
    // The Super Nintendo's ROM is in banks, and its instructions start anywhere.
    // On the Game Boy what runs in RAM is taken as it was seen.
    let (rom, step) = match lift_snes::wiring(image).filter(|_| image.platform == PlatformId::Snes) {
        Some((mapping, size)) => {
            let pieces = image.segments.iter().map(|s| (s.addr, &s.bytes[..]));
            (lift_snes::rom_of(mapping, size, pieces), 1)
        }
        None if image.platform == PlatformId::GameBoy => (vec![], 1),
        None => {
            let Some(s) = image.segments.iter().find(|s| s.executable) else { return vec![] };
            (s.bytes.clone(), 2)
        }
    };
    let (copied, generated) = placements(&rom, &ram.copies, step);
    let mut pieces: Vec<Piece> = vec![];
    for (distance, code) in copied {
        for run in runs(&code) {
            let start = run[0].0;
            let (last, bytes) = run[run.len() - 1];
            let ran = (last - start) as usize + bytes.len();
            let at = (start as i64 - distance) as usize;
            pieces.push((start, rom[at..rom.len().min(at + ran + TAIL)].to_vec(), ran));
        }
    }
    if image.platform != PlatformId::Gba {
        pieces.extend(made(&generated));
    }
    let mut out: Vec<Overlay> = vec![];
    for (start, bytes, ran) in pieces {
        let segment = Segment {
            name: format!("ram{}", out.len() + 1),
            addr: start as u64,
            bytes,
            executable: true,
            read_only: false,
        };
        let code = segment.range();
        // Only where this run was entered: what follows may be another's.
        let inside = start as u64..(start as usize + ran) as u64;
        let entries: Vec<CodeAddr> = ram.arrivals.iter().copied().filter(|a| inside.contains(&a.addr)).collect();
        let Some(&entry) = entries.first() else { continue };
        progress::step(format_args!("analysing code that runs at {start:#010x}"));
        let mut part = Image { segments: vec![segment], entry, functions: vec![], volatile: vec![], ..image.clone() };
        let options = Options { entries, pointers: vec![], scan_pointers: false, sweep: false, ..options.clone() };
        let program = discover(arch, platform, &part, &options);
        // Keep no more than the code and its constants: what follows in RAM
        // may be anything.
        let used = program.code_ranges().into_iter().chain(program.literal_pools.iter().cloned());
        let end = used.map(|r| r.end).max().unwrap_or(code.start).min(code.end);
        part.segments[0].bytes.truncate((end - code.start) as usize);
        let bytes = part.segments[0].bytes.clone();
        out.push(Overlay { image: part, program });
        let number = out.len() as u64;
        image.segments.push(data(format!("ram{number}"), lift_gba::RAM_CODE | number << 32 | start as u64, bytes));
    }
    out
}