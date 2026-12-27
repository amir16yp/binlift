//! Finding the code a MIPS program loads after it starts, in its cartridge or
//! the files of its disc.
//!
//! Only the program's loader knows where a piece goes. The code itself tells:
//! calls name their targets as absolute addresses, so a piece was linked for
//! the address at which the most of them land on the starts of its functions.
//!
//! Positions are in words of the file, and `delta` is what to add to an offset
//! in bytes to get the address.

use crate::vr4300::{decode, Op};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// `jr $ra`
const RETURN: u32 = 0x03e0_0008;
/// No console has more RAM than this reaches.
const RAM_END: u32 = 0x8080_0000;
/// Returns further apart than this belong to different pieces.
const GAP: usize = 0x1000;
/// Zero words that no function has in a row, but the padding after a piece does.
const PADDING: usize = 32;
/// What may follow a piece's last function as its constants.
const CONSTANTS: usize = 0x4_0000;

/// A piece of a file that holds code, and where it runs.
#[derive(Debug)]
pub struct Piece {
    /// Offset in the file.
    pub rom: usize,
    /// Address in RAM.
    pub ram: u32,
    /// Bytes, with the constants that follow the code.
    pub len: usize,
    /// Addresses of its functions.
    pub functions: Vec<u32>,
}

/// A run of functions in a file.
pub struct Run {
    pub begin: usize,
    pub end: usize,
    pub starts: Vec<usize>,
    pub calls: BTreeSet<u32>,
    pub delta: Option<u32>,
}

/// The runs of valid instructions that return, from word `from` on. `valid`
/// tells whether the CPU has an instruction for a word.
pub fn runs(words: &[u32], from: usize, valid: fn(u32) -> bool) -> Vec<Run> {
    let returns: Vec<usize> = (from..words.len()).filter(|&n| words[n] == RETURN).collect();
    let mut groups: Vec<Vec<usize>> = vec![];
    for r in returns {
        let joins = groups.last().and_then(|g| g.last()).is_some_and(|&last| {
            r - last <= GAP
                && words[last..r].iter().all(|&w| valid(w))
                && !words[last..r].windows(PADDING).any(|w| w == [0; PADDING])
        });
        match groups.last_mut() {
            Some(g) if joins => g.push(r),
            _ => groups.push(vec![r]),
        }
    }
    groups.iter().map(|returns| run(words, from, valid, returns)).collect()
}

fn run(words: &[u32], from: usize, valid: fn(u32) -> bool, returns: &[usize]) -> Run {
    // Back from the first return to where its function can have begun.
    let first = returns[0];
    let mut begin = first;
    while begin > from && first - begin < GAP {
        let w = words[begin - 1];
        // Constants, padding, or the piece before.
        if !valid(w) || w == RETURN || begin >= 2 && words[begin - 2] == RETURN {
            break;
        }
        begin -= 1;
    }
    while begin < first && words[begin] == 0 {
        begin += 1;
    }
    let end = (returns[returns.len() - 1] + 2).min(words.len());
    let opens_frame = |w: u32| w >> 16 == 0x27bd && w & 0x8000 != 0;

    // A function begins after the return of the one before it, unless a branch
    // of that one leads further.
    let mut starts = vec![begin];
    let mut reach = 0;
    for n in begin..end {
        let i = decode(words[n]);
        if matches!(i.op, Op::Beq | Op::Bne | Op::Blez | Op::Bgtz | Op::Beql | Op::Bnel | Op::Blezl | Op::Bgtzl)
            || matches!(i.op, Op::Bltz | Op::Bgez | Op::Bltzl | Op::Bgezl | Op::Bc1f | Op::Bc1t | Op::Bc1fl | Op::Bc1tl)
        {
            reach = reach.max((n + 1).saturating_add_signed(i.simm() as i32 as isize));
        }
        if words[n] == RETURN {
            let next = (n + 2..end).find(|&m| words[m] != 0);
            // A new stack frame is a sure sign, whatever seemed to lead past:
            // data that reads as a branch leads anywhere.
            starts.extend(next.filter(|&m| reach <= n + 1 || opens_frame(words[m])));
        }
    }
    // And where a stack frame opens, if data ran into the first function.
    starts.extend((begin..first).filter(|&n| opens_frame(words[n])));
    starts.sort_unstable();
    starts.dedup();
    let calls = words[begin..end]
        .iter()
        .filter(|&&w| w >> 26 == 3)
        .filter_map(|&w| target((w & 0x03ff_ffff) << 2))
        .collect();
    Run { begin, end, starts, calls, delta: None }
}

/// The address a call names, from the 28 bits it holds: in RAM, or else at the
/// top of the region below, where programs map code through the TLB.
fn target(low: u32) -> Option<u32> {
    match low {
        0..0x0080_0000 => Some(0x8000_0000 | low),
        0x0f00_0000.. => Some(0x7000_0000 | low),
        _ => None,
    }
}

/// Give each run without an address the one that most of its calls point to,
/// among those that `fits` allows.
pub fn vote(runs: &mut [Run], fits: impl Fn(&Run, u32) -> bool) {
    for r in runs.iter_mut().filter(|r| r.delta.is_none()) {
        let mut votes: HashMap<u32, u32> = HashMap::new();
        for &t in &r.calls {
            for &s in &r.starts {
                *votes.entry(t.wrapping_sub(4 * s as u32)).or_default() += 1;
            }
        }
        let mut votes: Vec<(u32, u32)> = votes.into_iter().map(|(d, n)| (n, d)).filter(|&(_, d)| fits(r, d)).collect();
        votes.sort_unstable_by(|a, b| b.cmp(a));
        let second = votes.get(1).map_or(0, |v| v.0);
        r.delta = votes.first().filter(|&&(n, _)| n >= 4 && 2 * n >= 3 * second).map(|v| v.1);
    }
}

/// Runs with too few calls of their own go with those they exchange calls
/// with. `boot` is the address of the program that is loaded at the start.
pub fn propagate(runs: &mut [Run], boot: Option<u32>, fits: impl Fn(&Run, u32) -> bool) {
    loop {
        let mut known: BTreeMap<u32, (HashSet<u32>, BTreeSet<u32>)> = BTreeMap::new();
        for r in runs.iter() {
            if let Some(d) = r.delta {
                let (starts, calls) = known.entry(d).or_default();
                starts.extend(r.starts.iter().map(|&s| d.wrapping_add(4 * s as u32)));
                calls.extend(&r.calls);
            }
        }
        let mut found = false;
        for r in runs.iter_mut().filter(|r| r.delta.is_none()) {
            let score = |(&d, (starts, calls)): (&u32, &(HashSet<u32>, BTreeSet<u32>))| {
                let out = r.calls.iter().filter(|t| starts.contains(t)).count();
                let back = r.starts.iter().filter(|&&s| calls.contains(&d.wrapping_add(4 * s as u32))).count();
                // Calls into the boot program say nothing about the caller.
                (if Some(d) == boot { back } else { out + back }, d)
            };
            if let Some((_, d)) = known.iter().map(score).filter(|&(n, d)| n >= 2 && fits(r, d)).max() {
                r.delta = Some(d);
                found = true;
            }
        }
        if !found {
            break;
        }
    }
}

/// Join neighbours with the same address into pieces, in a file of `words`
/// words. Also returns the functions of the boot program.
pub fn join(runs: &[Run], words: usize, boot: Option<u32>) -> (Vec<u32>, Vec<Piece>) {
    let (mut own, mut out) = (vec![], vec![]);
    let address = |d: u32, word: usize| d.wrapping_add(4 * word as u32);
    let mut at = 0;
    while at < runs.len() {
        let Some(d) = runs[at].delta else {
            at += 1;
            continue;
        };
        let mut last = at;
        for n in at + 1..runs.len() {
            if 4 * (runs[n].begin - runs[last].end) > CONSTANTS {
                break;
            }
            match runs[n].delta {
                Some(x) if x == d => last = n,
                Some(_) => break,
                None => {}
            }
        }
        let group = &runs[at..=last];
        let functions = group.iter().flat_map(|r| r.starts.iter().map(move |&s| address(d, s)));
        if Some(d) == boot {
            own.extend(functions);
        } else {
            let begin = 4 * group[0].begin;
            let end = 4 * group[group.len() - 1].end;
            // Its constants reach to the next code.
            let next = runs[last + 1..].iter().find(|r| r.delta.is_some()).map_or(words, |r| r.begin);
            let room = (RAM_END - address(d, group[0].begin)) as usize;
            let len = (4 * next).min(end + CONSTANTS).saturating_sub(begin).min(room);
            out.push(Piece { rom: begin, ram: address(d, group[0].begin), len, functions: functions.collect() });
        }
        at = last + 1;
    }
    (own, out)
}
