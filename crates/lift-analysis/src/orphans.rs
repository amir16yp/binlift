//! A report on code that nothing is known to lead to. It changes nothing in
//! what is lifted.
//!
//! Orphan functions that call or jump to one another make an island. For each
//! island, the file is searched for something that refers to one of its
//! functions. Each stage throws out what does not hold up, as much of what
//! lies outside the known code is data, and some of it is code that never runs:
//!
//! 1. decoding: it must read as a function, without running into what is known;
//! 2. content: it must not look like text, tables or filler;
//! 3. paths: known functions are walked on made-up state, for the addresses
//!    that they work out, which no search for bytes can find;
//! 4. overlap: of two readings of the same bytes, only the better one stays;
//! 5. references: each one found is weighed by where it sits, and compared with
//!    how often the same search finds addresses that nothing can refer to;
//! 6. verdict: every function left is code, reached or not, and every byte that
//!    is not known already is given to one class. These are decisions, not
//!    proofs; how often they are wrong is measured on the program's own code
//!    and data, held back from what the decision is learned from.

use crate::discover::{constants_read, within, Walk, Walker};
use crate::likeness::{key, Key, Model};
pub use crate::headless::{Import, Imports};
use crate::{discover, headless, Options};
use lift_core::program::merge;
use lift_core::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::ops::Range;

/// How a reference spells the address.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    /// The address itself, as wide as the CPU's.
    Pointer,
    /// The offset from where a Windows program is loaded.
    ImageOffset,
    /// An x86 call or jump that names it, among bytes not decoded so far.
    Branch,
    /// MIPS `LUI` and `ADDIU` or `ORI`.
    Halves,
    /// 16 bits of the address, or one less, for a CPU with 16-bit addresses.
    Short,
    /// Low and high bytes in two tables.
    Split,
    /// Worked out by a path through known code.
    Computed,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Strength {
    Chance,
    Possible,
    Strong,
}

#[derive(Clone, Debug)]
pub struct Reference {
    pub at: u64,
    pub to: CodeAddr,
    pub kind: Kind,
    pub strength: Strength,
    pub why: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Verdict {
    /// Code that something was found to lead to.
    Linked,
    /// Code that no reference was found for: dead, or reached by an address
    /// that is worked out while the program runs.
    Unlinked,
}

/// What a byte that was not known already is taken to be.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Class {
    LinkedCode,
    UnlinkedCode,
    /// Reads as code, but no function could be made of it: the reason is in
    /// the list of rejections.
    LooseCode,
    Padding,
    Text,
    Addresses,
    Data,
}

/// Wrong decisions, of so many, about what is known to be code or data.
#[derive(Clone, Copy, Default, Debug)]
pub struct Trial {
    pub wrong: usize,
    pub of: usize,
}

#[derive(Clone, Debug)]
pub struct Island {
    pub functions: Vec<CodeAddr>,
    /// Those that no other function of the island calls or jumps to.
    pub roots: Vec<CodeAddr>,
    pub bytes: u64,
    /// Calls and jumps to functions that are known.
    pub known_calls: usize,
    pub references: Vec<Reference>,
    pub verdict: Verdict,
    /// Functions that lifting, with all its guesses, does not have today.
    pub missed: Vec<CodeAddr>,
}

#[derive(Default, Debug)]
pub struct Report {
    pub connected: usize,
    /// Bytes of code segments that are neither known code nor its data.
    pub unexplained: u64,
    pub tried: usize,
    /// How many candidates each reason has thrown out.
    pub rejected: BTreeMap<&'static str, usize>,
    pub islands: Vec<Island>,
    /// Of this many addresses that nothing can refer to, how many each search
    /// found all the same.
    pub decoys: usize,
    pub decoy_hits: BTreeMap<Kind, usize>,
    /// Orphans that paths through known code arrive at, and of those, the ones
    /// that no search for bytes found.
    pub on_paths: usize,
    pub only_on_paths: usize,
    /// Every byte that was not known already, in order.
    pub map: Vec<(Range<u64>, Class)>,
    /// Functions taken for data, and data taken for code, when the model is
    /// asked about what it did not learn from: of up to 8 bytes, and longer.
    pub code_trials: [Trial; 2],
    pub data_trials: [Trial; 2],
}

struct Candidate {
    ranges: Vec<Range<u64>>,
    /// Functions it calls or jumps to.
    calls: BTreeSet<CodeAddr>,
    /// How its instructions begin.
    keys: Vec<Key>,
    /// Those that it calls.
    called: BTreeSet<CodeAddr>,
    known_calls: usize,
    score: i64,
}

/// What of the image is accounted for by what is reached.
struct Known {
    functions: BTreeSet<CodeAddr>,
    /// Instructions, and data that belongs to them.
    taken: Vec<Range<u64>>,
    code: Vec<Range<u64>>,
    starts: BTreeSet<u64>,
}

pub fn find(
    arch: &dyn Architecture,
    platform: &dyn Platform,
    image: &Image,
    opts: &Options,
    imports: &Imports,
) -> Report {
    let program = discover(arch, platform, image, &Options { sweep: false, ..opts.clone() });
    let walker = Walker { arch, image, watch: opts.watch };
    let insns = || program.functions.values().flat_map(|f| f.blocks.values()).flat_map(|b| &b.insns);
    let code = merge(insns().map(|i| i.at.addr..i.next().addr).collect());
    let mut data = program.literal_pools.clone();
    data.extend(program.jump_tables.iter().flat_map(|t| t.data.clone()));
    data.extend(insns().flat_map(|i| constants_read(image, i)));
    data.extend(walker.pointer_runs());
    let known = Known {
        functions: program.functions.keys().copied().collect(),
        starts: insns().map(|i| i.at.addr).collect(),
        taken: merge(code.iter().cloned().chain(data).collect()),
        code,
    };
    let gaps = gaps(&walker, &known.taken);
    let mut report = Report {
        connected: known.functions.len(),
        unexplained: gaps.iter().map(|g| g.0.end - g.0.start).sum(),
        ..Report::default()
    };

    // Stages 1 and 2. A first round only learns where the orphans call, so that
    // in the second no function swallows the next.
    let starts = positions(&walker, &gaps);
    let mut boundaries = known.functions.clone();
    for &c in &starts {
        if let Ok(found) = judge(&walker, &known, &known.functions, c) {
            boundaries.extend(found.called.iter().copied().filter(|t| !within(&known.taken, t.addr)));
        }
    }
    let mut candidates = BTreeMap::new();
    let all: BTreeSet<CodeAddr> = starts.iter().chain(boundaries.difference(&known.functions)).copied().collect();
    report.tried = all.len();
    for (n, &c) in all.iter().enumerate() {
        if let Some(watch) = opts.watch {
            watch("orphans judged", n, all.len());
        }
        match judge(&walker, &known, &boundaries, c) {
            Ok(found) => _ = candidates.insert(c, found),
            Err(why) => *report.rejected.entry(why).or_default() += 1,
        }
    }

    // Stage 3. What paths through the known code work out, which may also be
    // code that no position above was tried at.
    let worked_out = headless::computed(
        arch,
        image,
        &program,
        |a| image.is_executable(a) && !within(&known.taken, a),
        imports,
        opts.watch,
    );
    for (&a, found) in &worked_out {
        let c = arch.code_pointer(a);
        if found.taken && !candidates.contains_key(&c) {
            if let Ok(candidate) = judge(&walker, &known, &boundaries, c) {
                candidates.insert(c, candidate);
            }
        }
    }

    // References are looked for before overlaps are settled, as one that a
    // table names is more likely the right reading.
    let targets: BTreeSet<CodeAddr> = candidates.keys().copied().collect();
    let mut references = search(&walker, &known, &targets, &targets);
    references.extend(worked(&worked_out, &targets));
    for r in references.iter().filter(|r| r.strength == Strength::Strong) {
        if let Some(c) = candidates.get_mut(&r.to) {
            c.score += 16;
        }
    }

    // Stage 4.
    let dropped = settle_overlaps(&mut candidates);
    if dropped > 0 {
        report.rejected.insert("another reading of the same bytes is better", dropped);
    }

    // Stage 5.
    let targets: BTreeSet<CodeAddr> = candidates.keys().copied().collect();
    references.retain(|r| targets.contains(&r.to));
    // Addresses in the middle of the orphans' instructions, which nothing
    // should name: what is found for them is chance.
    let decoys: BTreeSet<CodeAddr> = candidates
        .iter()
        .map(|(c, f)| CodeAddr::new(f.ranges[0].start + 1, c.mode))
        .filter(|d| !targets.contains(d))
        .collect();
    report.decoys = decoys.len();
    let mut hit: BTreeMap<Kind, BTreeSet<CodeAddr>> = BTreeMap::new();
    let mut chance = search(&walker, &known, &decoys, &targets);
    chance.extend(worked(&worked_out, &decoys));
    for r in chance {
        if r.strength > Strength::Chance {
            hit.entry(r.kind).or_default().insert(r.to);
        }
    }
    report.decoy_hits = hit.into_iter().map(|(k, v)| (k, v.len())).collect();
    // A search that finds decoys nearly as often as candidates tells nothing.
    let mut found: BTreeMap<Kind, BTreeSet<CodeAddr>> = BTreeMap::new();
    for r in references.iter().filter(|r| r.strength > Strength::Chance) {
        found.entry(r.kind).or_default().insert(r.to);
    }
    for r in &mut references {
        let real = found.get(&r.kind).map_or(0, BTreeSet::len) as f64 / targets.len().max(1) as f64;
        let chance = report.decoy_hits.get(&r.kind).copied().unwrap_or(0) as f64 / report.decoys.max(1) as f64;
        if r.strength > Strength::Chance && chance > 0.0 && real < 4.0 * chance {
            r.strength = Strength::Chance;
            r.why = "this search finds addresses that nothing names about as often";
        }
    }

    let strong = |computed: bool| -> BTreeSet<CodeAddr> {
        let all = references.iter().filter(|r| r.strength > Strength::Chance && (r.kind == Kind::Computed) == computed);
        all.map(|r| r.to).collect()
    };
    let (paths, bytes) = (strong(true), strong(false));
    report.on_paths = paths.len();
    report.only_on_paths = paths.difference(&bytes).count();

    // Stage 6. What reads more like data than like code goes, unless enough
    // else speaks for it.
    let (model, code_trials, data_trials) = learn(&walker, function_keys(image, &program));
    (report.code_trials, report.data_trials) = (code_trials, data_trials);
    let mut best: HashMap<CodeAddr, Strength> = HashMap::new();
    for r in &references {
        let s = best.entry(r.to).or_insert(r.strength);
        *s = (*s).max(r.strength);
    }
    let before = candidates.len();
    candidates.retain(|a, c| {
        let named = match best.get(a) {
            Some(Strength::Strong) => 12.0,
            Some(Strength::Possible) => 4.0,
            _ => 0.0,
        };
        model.score(c.keys.iter().copied()) + named + 4.0 * c.known_calls as f64 >= 0.0
    });
    if before > candidates.len() {
        report.rejected.insert("reads more like the program's data than its code", before - candidates.len());
    }
    references.retain(|r| candidates.contains_key(&r.to));
    let spans: Vec<(CodeAddr, Vec<Range<u64>>)> = candidates.iter().map(|(a, c)| (*a, c.ranges.clone())).collect();
    report.islands = islands(candidates, references);
    report.map = account(&walker, &model, &gaps, &spans, &report.islands);
    let today = discover(arch, platform, image, opts);
    // Guesses count here, which `Program::code_ranges` leaves out.
    let blocks = today.functions.values().flat_map(|f| f.blocks.values());
    let covered = merge(blocks.map(|b| b.at.addr..b.last().next().addr).collect());
    for i in &mut report.islands {
        i.missed = i.functions.iter().copied().filter(|f| !within(&covered, f.addr)).collect();
    }
    // Those come first.
    report.islands.sort_by_key(|i| (i.verdict, std::cmp::Reverse(i.missed.len()), std::cmp::Reverse(i.bytes), i.functions[0]));
    report
}

/// The functions to lift of what analysis has left: those that read as code.
/// This is the report's judging without its search for references, which
/// lifting has no use for.
pub(crate) fn left_over(
    walker: &Walker,
    functions: &BTreeSet<CodeAddr>,
    taken: Vec<Range<u64>>,
    code: Vec<Range<u64>>,
    starts: BTreeSet<u64>,
) -> Vec<CodeAddr> {
    let known = Known { functions: functions.clone(), taken, code, starts };
    let places = positions(walker, &gaps(walker, &known.taken));
    // A first round only learns where these call.
    let mut boundaries = known.functions.clone();
    for &c in &places {
        if let Ok(found) = judge(walker, &known, &known.functions, c) {
            boundaries.extend(found.called.iter().copied().filter(|t| !within(&known.taken, t.addr)));
        }
    }
    let all: BTreeSet<CodeAddr> = places.iter().chain(boundaries.difference(&known.functions)).copied().collect();
    let mut candidates: BTreeMap<CodeAddr, Candidate> =
        all.into_iter().filter_map(|c| Some((c, judge(walker, &known, &boundaries, c).ok()?))).collect();
    settle_overlaps(&mut candidates);
    // What the model learns from: the instructions that are known.
    let mode = walker.arch.modes()[0];
    let mut insns = Vec::new();
    for range in &known.code {
        let mut at = range.start;
        let mut keys = Vec::new();
        while let Some(i) = (at < range.end).then(|| walker.arch.lift(walker.image, CodeAddr::new(at, mode))).flatten() {
            keys.push(key(walker.image, &i));
            at = i.next().addr;
        }
        insns.push((range.end - range.start, keys));
    }
    let model = learn(walker, insns).0;
    candidates.retain(|_, c| model.score(c.keys.iter().copied()) + 4.0 * c.known_calls as f64 >= 0.0);
    candidates.into_keys().collect()
}

/// The bytes of one segment, for decoding what is not executable.
struct Raw<'a> {
    segment: &'a Segment,
    big: bool,
}

impl Raw<'_> {
    fn fetch<const N: usize>(&self, addr: u64) -> Option<u64> {
        let at = usize::try_from(addr.checked_sub(self.segment.addr)?).ok()?;
        let bytes = self.segment.bytes.get(at..at + N)?;
        let join = |a: u64, &x: &u8| a << 8 | u64::from(x);
        Some(if self.big { bytes.iter().fold(0, join) } else { bytes.iter().rev().fold(0, join) })
    }
}

impl CodeSource for Raw<'_> {
    fn fetch8(&self, addr: u64) -> Option<u8> {
        self.fetch::<1>(addr).map(|v| v as u8)
    }
    fn fetch16(&self, addr: u64) -> Option<u16> {
        self.fetch::<2>(addr).map(|v| v as u16)
    }
    fn fetch32(&self, addr: u64) -> Option<u32> {
        self.fetch::<4>(addr).map(|v| v as u32)
    }
}

/// How the instructions of each known function begin.
fn function_keys(image: &Image, program: &Program) -> Vec<(u64, Vec<Key>)> {
    program
        .functions
        .values()
        .map(|f| {
            let insns = f.blocks.values().flat_map(|b| &b.insns);
            (insns.clone().map(|i| u64::from(i.size)).sum(), insns.map(|i| key(image, i)).collect())
        })
        .collect()
}

/// Learn what the program's code and data look like, and see how well that
/// tells apart the parts that were not learned from.
fn learn(walker: &Walker, code: Vec<(u64, Vec<Key>)>) -> (Model, [Trial; 2], [Trial; 2]) {
    let image = walker.image;
    // Data, decoded as if it were code and cut where code would end.
    let mut data: Vec<(u64, Vec<Key>)> = Vec::new();
    let mode = walker.arch.modes()[0];
    for s in image.segments.iter().filter(|s| !s.executable) {
        let (mut at, mut size, mut keys) = (s.range().start, 0, vec![]);
        while at < s.range().end {
            let source = Raw { segment: s, big: image.big_endian() };
            let i = walker.arch.lift(&source, CodeAddr::new(at, mode)).filter(|i| !walker.arch.is_undefined(i));
            match &i {
                Some(i) => {
                    keys.push(key(image, i));
                    size += u64::from(i.size);
                    at = i.next().addr;
                }
                None => at += 1,
            }
            if i.is_none_or(|i| !i.falls_through()) || keys.len() >= 12 {
                if !keys.is_empty() {
                    data.push((size, std::mem::take(&mut keys)));
                }
                size = 0;
            }
        }
    }
    let teach = |half: Option<usize>| {
        let mut model = Model::default();
        let mine = |n: usize| half.is_none_or(|h| n / 16 % 2 == h);
        code.iter().enumerate().filter(|(n, _)| mine(*n)).flat_map(|(_, f)| &f.1).for_each(|&k| model.code(k));
        data.iter().enumerate().filter(|(n, _)| mine(*n)).flat_map(|(_, f)| &f.1).for_each(|&k| model.data(k));
        model
    };
    let (mut code_trials, mut data_trials) = ([Trial::default(); 2], [Trial::default(); 2]);
    for half in 0..2 {
        let model = teach(Some(half));
        if !model.taught() {
            continue;
        }
        let try_out = |from: &[(u64, Vec<Key>)], is_code: bool, trials: &mut [Trial; 2]| {
            for (_, (size, keys)) in from.iter().enumerate().filter(|(n, _)| n / 16 % 2 != half) {
                let trial = &mut trials[usize::from(*size > 8)];
                trial.of += 1;
                trial.wrong += usize::from((model.score(keys.iter().copied()) >= 0.0) != is_code);
            }
        };
        try_out(&code, true, &mut code_trials);
        try_out(&data, false, &mut data_trials);
    }
    (teach(None), code_trials, data_trials)
}

/// Give every unexplained byte to a class.
fn account(
    walker: &Walker,
    model: &Model,
    gaps: &[(Range<u64>, &Segment)],
    spans: &[(CodeAddr, Vec<Range<u64>>)],
    islands: &[Island],
) -> Vec<(Range<u64>, Class)> {
    let linked: BTreeSet<CodeAddr> =
        islands.iter().filter(|i| i.verdict == Verdict::Linked).flat_map(|i| i.functions.iter().copied()).collect();
    let mut taken: Vec<(Range<u64>, Class)> = spans
        .iter()
        .flat_map(|(a, ranges)| {
            let class = if linked.contains(a) { Class::LinkedCode } else { Class::UnlinkedCode };
            ranges.iter().map(move |r| (r.clone(), class))
        })
        .collect();
    taken.sort_by_key(|t| t.0.start);
    let mut out: Vec<(Range<u64>, Class)> = Vec::new();
    for (gap, s) in gaps {
        let mut at = gap.start;
        let first = taken.partition_point(|t| t.0.end <= gap.start);
        for (r, class) in taken[first..].iter().take_while(|t| t.0.start < gap.end) {
            loose(walker, model, s, at..r.start.max(at), &mut out);
            let part = r.start.max(at)..r.end.min(gap.end);
            if !part.is_empty() {
                at = part.end;
                out.push((part, *class));
            }
        }
        loose(walker, model, s, at..gap.end, &mut out);
    }
    let mut joined: Vec<(Range<u64>, Class)> = Vec::new();
    for (r, class) in out {
        match joined.last_mut() {
            Some((last, c)) if *c == class && last.end == r.start => last.end = r.end,
            _ => joined.push((r, class)),
        }
    }
    joined
}

/// Classify what no function took.
fn loose(walker: &Walker, model: &Model, s: &Segment, range: Range<u64>, out: &mut Vec<(Range<u64>, Class)>) {
    let image = walker.image;
    let width = walker.width();
    let byte = |a: u64| s.bytes[(a - s.addr) as usize];
    let filler = |a: u64| matches!(byte(a), 0 | 0x90 | 0xcc);
    let printable = |a: u64| matches!(byte(a), 0x20..0x7f | b'\t' | b'\n' | b'\r');
    let address = |a: u64| {
        a % width == 0
            && a + width <= range.end
            && image.read(a, if width == 8 { Ty::I64 } else { Ty::I32 }).is_some_and(|w| w != 0 && image.segment(w).is_some())
    };
    let mode = walker.arch.modes()[0];
    let mut at = range.start;
    while at < range.end {
        let run = |f: &dyn Fn(u64) -> bool, from: u64| (from..range.end).find(|&a| !f(a)).unwrap_or(range.end);
        let fill = run(&filler, at);
        // One filler byte may be part of what follows.
        if fill - at >= 2 || fill == range.end && fill > at {
            out.push((at..fill, Class::Padding));
            at = fill;
            continue;
        }
        let text = run(&printable, at);
        if text - at >= 6 && text < range.end && byte(text) == 0 {
            out.push((at..text + 1, Class::Text));
            at = text + 1;
            continue;
        }
        if address(at) && address(at + width) {
            let end = (at..range.end).step_by(width as usize).find(|&a| !address(a)).unwrap_or(range.end);
            out.push((at..end.min(range.end), Class::Addresses));
            at = end.min(range.end);
            continue;
        }
        // Instructions up to where they stop going on.
        let (mut end, mut keys, mut broken) = (at, vec![], false);
        while end < range.end && keys.len() < 32 {
            let i = walker.arch.lift(image, CodeAddr::new(end, mode));
            let Some(i) = i.filter(|i| !walker.arch.is_undefined(i)) else {
                broken = true;
                break;
            };
            keys.push(key(image, &i));
            end = i.next().addr;
            if !i.falls_through() {
                break;
            }
        }
        let code = !broken && !keys.is_empty() && model.taught() && model.score(keys.iter().copied()) > 0.0;
        let next = end.max(at + 1).min(range.end);
        out.push((at..next, if code { Class::LooseCode } else { Class::Data }));
        at = next;
    }
}

/// The references among what paths worked out.
fn worked(found: &BTreeMap<u64, headless::Computed>, targets: &BTreeSet<CodeAddr>) -> Vec<Reference> {
    let reference = |&to: &CodeAddr| {
        let c = found.get(&to.addr)?;
        let (strength, why) = match c.taken {
            true => (Strength::Strong, "a path of known code goes there"),
            false => (Strength::Possible, "a path of known code stores it"),
        };
        Some(Reference { at: c.at, to, kind: Kind::Computed, strength, why })
    };
    targets.iter().filter_map(reference).collect()
}

/// The unexplained stretches of the segments that guesses may be made in.
fn gaps<'a>(walker: &Walker<'a>, taken: &[Range<u64>]) -> Vec<(Range<u64>, &'a Segment)> {
    let mut out = Vec::new();
    for s in walker.image.segments.iter().filter(|s| walker.searchable(s)) {
        let mut at = s.range().start;
        for r in taken.iter().filter(|r| r.end > s.range().start && r.start < s.range().end) {
            if r.start > at {
                out.push((at..r.start, s));
            }
            at = at.max(r.end);
        }
        if at < s.range().end {
            out.push((at..s.range().end, s));
        }
    }
    out
}

/// Where functions may begin: after what fills the space between them, after
/// an instruction that does not go on, and where it looks like a start.
fn positions(walker: &Walker, gaps: &[(Range<u64>, &Segment)]) -> BTreeSet<CodeAddr> {
    let arch = walker.arch;
    let mut out = BTreeSet::new();
    for (gap, s) in gaps {
        for &mode in arch.modes() {
            let align = arch.alignment(mode);
            let filler = |a: u64| matches!(s.bytes[(a - s.addr) as usize], 0 | 0x90 | 0xcc | 0xff);
            let mut at = gap.start.next_multiple_of(align);
            let mut begins = true;
            while at < gap.end {
                if filler(at) {
                    (at, begins) = (at + align, true);
                    continue;
                }
                let c = CodeAddr::new(at, mode);
                if begins || arch.function_start(walker.image, c) != Start::No {
                    out.insert(c);
                }
                let i = arch.lift(walker.image, c);
                begins = i.as_ref().is_none_or(|i| !i.falls_through());
                at = i.map_or(at + align, |i| i.next().addr.max(at + align));
            }
        }
    }
    out
}

/// Stages 1 and 2 for one address.
fn judge(walker: &Walker, known: &Known, functions: &BTreeSet<CodeAddr>, c: CodeAddr) -> Result<Candidate, &'static str> {
    let image = walker.image;
    let w = walker.walk(c, functions);
    decodes(walker, known, functions, &w)?;
    let ranges = merge(w.insns.values().map(|i| i.at.addr..i.next().addr).collect());
    let bytes: Vec<u8> = ranges.iter().flat_map(|r| r.clone().filter_map(|a| image.read(a, Ty::I8)).map(|b| b as u8)).collect();
    looks_like_data(walker, &ranges, &bytes)?;
    let mut calls = w.callees.clone();
    calls.extend(w.insns.values().filter_map(|i| match i.flow {
        Flow::Jump(t) if functions.contains(&t) && t != c => Some(t),
        _ => None,
    }));
    let known_calls = calls.iter().filter(|t| known.functions.contains(t)).count();
    let returns = w.insns.values().any(|i| matches!(i.flow, Flow::Indirect { .. }));
    let opens = walker.arch.is_prologue(image, c);
    let score = 8 * known_calls as i64 + 4 * i64::from(opens) + 2 * i64::from(returns) + (w.insns.len() as i64).min(16) / 4;
    let keys = w.insns.values().map(|i| key(image, i)).collect();
    Ok(Candidate { ranges, calls, keys, called: w.callees.clone(), known_calls, score })
}

/// Stage 1: whether it reads as a function.
fn decodes(walker: &Walker, known: &Known, functions: &BTreeSet<CodeAddr>, w: &Walk) -> Result<(), &'static str> {
    let image = walker.image;
    if w.insns.is_empty() {
        return Err("no instruction there");
    }
    if w.hit_undefined {
        return Err("runs into an invalid instruction");
    }
    if w.unlikely {
        return Err("has instructions that programs do not use");
    }
    if w.insns.keys().any(|a| within(&known.taken, a.addr)) {
        return Err("runs into known code or its data");
    }
    if !w.insns.values().any(|i| !i.falls_through()) {
        return Err("never ends");
    }
    for i in w.insns.values() {
        let next = i.next();
        if i.falls_through() && !w.insns.contains_key(&next) && !functions.contains(&next) {
            return Err("runs off the end");
        }
        let target = match i.flow {
            Flow::Jump(t) | Flow::Call { target: t, .. } => Some(t),
            _ => None,
        };
        let Some(t) = target else { continue };
        if !image.is_executable(t.addr) {
            return Err("calls or jumps out of the code");
        }
        if within(&known.code, t.addr) && !known.starts.contains(&t.addr) {
            return Err("calls or jumps into the middle of a known instruction");
        }
    }
    Ok(())
}

/// Stage 2: whether the bytes are more likely something else.
fn looks_like_data(walker: &Walker, ranges: &[Range<u64>], bytes: &[u8]) -> Result<(), &'static str> {
    let n = bytes.len();
    if n == 0 {
        return Err("no instruction there");
    }
    let share = |f: &dyn Fn(u8) -> bool| bytes.iter().filter(|&&b| f(b)).count() * 100 / n;
    if n >= 8 && share(&|b| (0x20..0x7f).contains(&b) || matches!(b, 0 | b'\n' | b'\r' | b'\t')) >= 90 {
        return Err("reads as text");
    }
    if n >= 8 && share(&|b| b == 0 || b == 0xff) >= 60 {
        return Err("mostly zeros or ones");
    }
    if n >= 16 && bytes.iter().collect::<BTreeSet<_>>().len() * 100 / n.min(256) < 20 {
        return Err("repeats a few bytes");
    }
    let width = walker.width();
    let words: Vec<u64> = ranges
        .iter()
        .flat_map(|r| (r.start.next_multiple_of(width)..r.end.saturating_sub(width - 1)).step_by(width as usize))
        .filter_map(|a| walker.image.read(a, if width == 8 { Ty::I64 } else { Ty::I32 }))
        .collect();
    let pointers = words.iter().filter(|&&w| w != 0 && walker.image.segment(w).is_some()).count();
    if pointers >= 3 && pointers * 2 >= words.len() {
        return Err("is a table of addresses");
    }
    Ok(())
}

/// Stage 3: keep the best reading of each stretch of bytes.
fn settle_overlaps(candidates: &mut BTreeMap<CodeAddr, Candidate>) -> usize {
    let called: BTreeSet<CodeAddr> = candidates.values().flat_map(|c| c.calls.iter().copied()).collect();
    let mut order: Vec<(i64, u64, CodeAddr)> = candidates
        .iter()
        .map(|(&a, c)| {
            let size: u64 = c.ranges.iter().map(|r| r.end - r.start).sum();
            (c.score + 8 * i64::from(called.contains(&a)), size, a)
        })
        .collect();
    order.sort_by_key(|&(score, size, a)| (std::cmp::Reverse(score), std::cmp::Reverse(size), a));
    let mut claimed: BTreeMap<u64, u64> = BTreeMap::new();
    let mut dropped = 0;
    for (_, _, a) in order {
        let ranges = &candidates[&a].ranges;
        let overlaps = |r: &Range<u64>| claimed.range(..r.end).next_back().is_some_and(|(_, &end)| end > r.start);
        if ranges.iter().any(overlaps) {
            candidates.remove(&a);
            dropped += 1;
        } else {
            claimed.extend(ranges.iter().map(|r| (r.start, r.end)));
        }
    }
    dropped
}

/// Everything in the file that may name one of `targets`. `orphans` are the
/// functions whose neighbours in a table speak for a reference.
fn search(walker: &Walker, known: &Known, targets: &BTreeSet<CodeAddr>, orphans: &BTreeSet<CodeAddr>) -> Vec<Reference> {
    let image = walker.image;
    let width = walker.width();
    let big = image.big_endian();
    let x86 = matches!(image.isa, Isa::X86 | Isa::X86_64);
    let short = image.segments.iter().all(|s| s.addr + s.bytes.len() as u64 <= 0x100_0000)
        && image.segments.iter().any(|s| s.executable)
        && matches!(image.isa, Isa::Mos6502 | Isa::Rp2a03 | Isa::Wdc65sc02 | Isa::Huc6280 | Isa::W65c816 | Isa::Sm83 | Isa::Z80);
    let base = image.segments.first().map_or(0, |s| s.addr);
    let starts: BTreeSet<u64> = known.functions.iter().chain(orphans).map(|a| a.addr).collect();
    let by_addr: HashMap<u64, CodeAddr> = targets.iter().map(|&t| (t.addr, t)).collect();
    let read = |s: &Segment, n: usize, len: usize| -> Option<u64> {
        let b = s.bytes.get(n..n + len)?;
        let join = |a: u64, &x: &u8| a << 8 | x as u64;
        Some(if big { b.iter().fold(0, join) } else { b.iter().rev().fold(0, join) })
    };
    let mut out = Vec::new();
    // By the target's address, with the address of the word that names it.
    let mut push = |s: &Segment, n: usize, to: u64, kind: Kind, len: usize, run: usize| {
        let Some(&to) = by_addr.get(&to) else { return };
        let at = s.addr + n as u64;
        let aligned = at.is_multiple_of(len as u64);
        let in_code = within(&known.code, at);
        let (strength, why) = if at == to.addr {
            return;
        } else if kind == Kind::Branch {
            if in_code {
                return;
            }
            (Strength::Possible, "a call or jump in bytes that were not decoded")
        } else if run >= 3 && !in_code {
            (Strength::Strong, "in a table of functions")
        } else if run >= 2 && aligned && !in_code {
            (Strength::Strong, "in a table beside another function")
        } else if run >= 2 {
            (Strength::Possible, "beside another function, but out of place")
        } else if in_code {
            (Strength::Possible, "inside an instruction of known code")
        } else if aligned && !s.executable && len >= 4 {
            (Strength::Possible, "an aligned word of data")
        } else {
            (Strength::Chance, "alone and out of place")
        };
        out.push(Reference { at, to, kind, strength, why });
    };
    for s in &image.segments {
        for n in 0..s.bytes.len() {
            // How many words in a row, this one among them, name functions.
            let run = |len: usize, value: &dyn Fn(u64) -> u64| {
                let names = |m: usize| read(s, m, len).is_some_and(|w| w != 0 && starts.contains(&value(w)));
                let after = (1..3).take_while(|i| names(n + i * len)).count();
                let before = (1..3).take_while(|i| n.checked_sub(i * len).is_some_and(names)).count();
                1 + before + after
            };
            let code_address = |w: u64| walker.arch.code_pointer(w).addr;
            if short {
                if let Some(w) = read(s, n, 2) {
                    for (add, _) in [(0, ()), (1, ())] {
                        for to in image.candidates(CodeAddr::new(s.addr + n as u64, 0), (w + add) & 0xffff) {
                            push(s, n, to, Kind::Short, 2, run(2, &|v| (v + add) & 0xffff | to & !0xffff));
                        }
                    }
                }
                continue;
            }
            if let Some(w) = read(s, n, width as usize) {
                push(s, n, code_address(w), Kind::Pointer, width as usize, run(width as usize, &code_address));
            }
            let Some(w) = read(s, n, 4) else { continue };
            if image.format == "PE" && width == 8 && w != 0 {
                push(s, n, base + w, Kind::ImageOffset, 4, run(4, &|v| base + v));
            }
            if x86 && s.executable && n > 0 {
                let before = |back: usize| n.checked_sub(back).map(|m| s.bytes[m]);
                if matches!(before(1), Some(0xe8 | 0xe9)) || before(2) == Some(0x0f) && matches!(before(1), Some(0x80..=0x8f)) {
                    let to = (s.addr + n as u64 + 4).wrapping_add_signed(w as u32 as i32 as i64);
                    push(s, n, to, Kind::Branch, 4, 1);
                }
            }
            if image.isa == Isa::Mips && n % 4 == 0 && w >> 26 == 0x0f {
                let register = w >> 16 & 31;
                for m in (n + 4..n + 36).step_by(4) {
                    let Some(low) = read(s, m, 4) else { break };
                    let value = match low >> 26 {
                        0x09 => ((w << 16) as u32).wrapping_add(low as u16 as i16 as u32),
                        0x0d => (w << 16) as u32 | low as u16 as u32,
                        _ => continue,
                    };
                    if low >> 21 & 31 == register {
                        push(s, n, u64::from(value), Kind::Halves, 4, 2);
                        break;
                    }
                }
            }
        }
    }
    if short {
        out.extend(split_tables(image, known, targets, &starts));
    }
    out
}

/// Low bytes of addresses in one table and high bytes in another, some way
/// apart. Two bytes match by chance all the time, so it takes three entries in
/// a row that name functions, one of them a target.
fn split_tables(image: &Image, known: &Known, targets: &BTreeSet<CodeAddr>, starts: &BTreeSet<u64>) -> Vec<Reference> {
    const ENTRIES: usize = 3;
    const FARTHEST: usize = 64;
    let cpu: BTreeSet<u64> = starts.iter().map(|a| a & 0xffff).collect();
    let mut out = Vec::new();
    for s in &image.segments {
        for apart in ENTRIES..=FARTHEST {
            for n in 0..s.bytes.len().saturating_sub(apart + ENTRIES - 1) {
                if within(&known.code, s.addr + n as u64) {
                    continue;
                }
                for add in [0, 1] {
                    let entry = |i: usize| (u64::from(s.bytes[n + i]) | u64::from(s.bytes[n + apart + i]) << 8) + add & 0xffff;
                    let all: Vec<u64> = (0..ENTRIES).map(entry).collect();
                    if !all.iter().all(|a| cpu.contains(a)) || all.iter().collect::<BTreeSet<_>>().len() < ENTRIES {
                        continue;
                    }
                    for (i, &a) in all.iter().enumerate() {
                        let at = s.addr + (n + i) as u64;
                        out.extend(targets.iter().filter(|t| t.addr & 0xffff == a && t.addr >> 16 == at >> 16).map(|&to| {
                            Reference { at, to, kind: Kind::Split, strength: Strength::Possible, why: "in tables of low and high bytes" }
                        }));
                    }
                }
            }
        }
    }
    out
}

/// Stage 5: group the orphans and weigh what was found for each group.
fn islands(candidates: BTreeMap<CodeAddr, Candidate>, references: Vec<Reference>) -> Vec<Island> {
    let members: Vec<CodeAddr> = candidates.keys().copied().collect();
    let number: HashMap<CodeAddr, usize> = members.iter().enumerate().map(|(n, &a)| (a, n)).collect();
    let mut parent: Vec<usize> = (0..members.len()).collect();
    fn find(parent: &mut [usize], mut n: usize) -> usize {
        while parent[n] != n {
            parent[n] = parent[parent[n]];
            n = parent[n];
        }
        n
    }
    for (a, c) in &candidates {
        for t in c.calls.iter().filter_map(|t| number.get(t)) {
            let (x, y) = (find(&mut parent, number[a]), find(&mut parent, *t));
            parent[x] = y;
        }
    }
    let mut groups: BTreeMap<usize, Vec<CodeAddr>> = BTreeMap::new();
    for (n, &a) in members.iter().enumerate() {
        groups.entry(find(&mut parent, n)).or_default().push(a);
    }
    let group_of: HashMap<CodeAddr, usize> = groups.iter().flat_map(|(&g, m)| m.iter().map(move |&a| (a, g))).collect();
    // Which island each reference comes from, if from one.
    let spans: BTreeMap<u64, (u64, usize)> = candidates
        .iter()
        .flat_map(|(a, c)| c.ranges.iter().map(|r| (r.start, (r.end, group_of[a]))))
        .collect();
    let from = |at: u64| spans.range(..=at).next_back().filter(|(_, v)| at < v.0).map(|(_, v)| v.1);
    let mut found: HashMap<usize, Vec<Reference>> = HashMap::new();
    for r in references {
        let group = group_of[&r.to];
        if r.strength > Strength::Chance && from(r.at) != Some(group) {
            found.entry(group).or_default().push(r);
        }
    }
    // A reference from an orphan counts only once that one is linked itself.
    let mut linked: HashMap<usize, Strength> = HashMap::new();
    loop {
        let mut changed = false;
        for (&group, references) in &found {
            let best = references
                .iter()
                .filter_map(|r| match from(r.at) {
                    None => Some(r.strength),
                    Some(other) => linked.get(&other).map(|&s| s.min(r.strength)),
                })
                .max();
            if best > linked.get(&group).copied() {
                linked.insert(group, best.unwrap());
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut out: Vec<Island> = groups
        .into_iter()
        .map(|(group, functions)| {
            let called: BTreeSet<CodeAddr> = functions
                .iter()
                .flat_map(|a| candidates[a].calls.iter().copied().filter(move |t| t != a))
                .collect();
            let mut roots: Vec<CodeAddr> = functions.iter().copied().filter(|a| !called.contains(a)).collect();
            if roots.is_empty() {
                roots = functions.clone();
            }
            let bytes = functions.iter().flat_map(|a| &candidates[a].ranges).map(|r| r.end - r.start).sum();
            let known_calls = functions.iter().map(|a| candidates[a].known_calls).sum();
            let mut references = found.remove(&group).unwrap_or_default();
            references.sort_by_key(|r| (std::cmp::Reverse(r.strength), r.at, r.kind));
            references.dedup_by_key(|r| (r.at, r.to));
            let verdict = if linked.contains_key(&group) { Verdict::Linked } else { Verdict::Unlinked };
            Island { functions, roots, bytes, known_calls, references, verdict, missed: vec![] }
        })
        .collect();
    out.sort_by_key(|i| (i.verdict, std::cmp::Reverse(i.bytes), i.functions[0]));
    out
}

impl Report {
    /// The report as text, with at most `most` islands of each verdict.
    pub fn text(&self, most: usize) -> String {
        let mut t = String::new();
        let _ = writeln!(t, "{} connected functions; {} bytes of code segments unexplained", self.connected, self.unexplained);
        let _ = writeln!(t, "{} places tried, thrown out:", self.tried);
        for (why, n) in &self.rejected {
            let _ = writeln!(t, "  {n:7}  {why}");
        }
        let _ = writeln!(t, "paths of known code arrive at {} orphans, {} that no search for bytes found", self.on_paths, self.only_on_paths);
        let _ = writeln!(t, "searches that also found some of {} addresses that nothing names:", self.decoys);
        for (kind, n) in &self.decoy_hits {
            let _ = writeln!(t, "  {n:7}  {kind:?}");
        }
        let _ = writeln!(t, "\nwhat the unexplained bytes are taken to be:");
        let mut classes: BTreeMap<Class, (u64, usize)> = BTreeMap::new();
        for (r, class) in &self.map {
            let (bytes, ranges) = classes.entry(*class).or_default();
            (*bytes, *ranges) = (*bytes + (r.end - r.start), *ranges + 1);
        }
        for (class, (bytes, ranges)) in classes {
            let _ = writeln!(t, "  {bytes:7} bytes in {ranges:5} stretches: {class:?}");
        }
        let share = |a: Trial| format!("{} of {} ({:.1}%)", a.wrong, a.of, a.wrong as f64 * 100.0 / a.of.max(1) as f64);
        for (what, trials) in [("functions taken for data", self.code_trials), ("data taken for code", self.data_trials)] {
            let _ = writeln!(t, "  {what}: up to 8 bytes {}, longer {}", share(trials[0]), share(trials[1]));
        }
        for verdict in [Verdict::Linked, Verdict::Unlinked] {
            let all: Vec<&Island> = self.islands.iter().filter(|i| i.verdict == verdict).collect();
            let functions: usize = all.iter().map(|i| i.functions.len()).sum();
            let bytes: u64 = all.iter().map(|i| i.bytes).sum();
            let missed: usize = all.iter().map(|i| i.missed.len()).sum();
            let _ = writeln!(t, "\n{verdict:?}: {} islands, {functions} functions, {bytes} bytes, {missed} missed by lifting today", all.len());
            for i in all.iter().take(most) {
                let roots: Vec<String> = i.roots.iter().take(4).map(|r| format!("{:#x}", r.addr)).collect();
                let _ = writeln!(
                    t,
                    "  {} functions ({} missed today), {} bytes, {} calls into known code, roots {}",
                    i.functions.len(),
                    i.missed.len(),
                    i.bytes,
                    i.known_calls,
                    roots.join(" ")
                );
                for r in i.references.iter().take(3) {
                    let _ = writeln!(t, "      {:?} {:?} at {:#x} to {:#x}: {}", r.strength, r.kind, r.at, r.to.addr, r.why);
                }
            }
            if all.len() > most {
                let _ = writeln!(t, "  and {} more", all.len() - most);
            }
        }
        t
    }
}
