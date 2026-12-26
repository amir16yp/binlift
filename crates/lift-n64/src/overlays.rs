//! Finding the code a program loads after it starts, in the cartridge.
//!
//! Games copy further pieces of code from the cartridge to RAM, to addresses
//! that only their own loader knows. The code itself tells: calls name their
//! targets as absolute addresses, so a piece was linked for the address at which
//! the most of them land on the starts of its functions.

use crate::{entry, BOOT_SIZE, PROGRAM};
use lift_mips::vr4300::{decode, Op};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Where a program's data says which pieces were lifted: an address outside of
/// memory. For each, its RAM address, offset in the cartridge and length, as
/// little endian words. Its functions have the piece's number, from one, in the
/// upper half of their key.
pub const TABLE: u64 = 0x1_1000_0000;
/// `jr $ra`
const RETURN: u32 = 0x03e0_0008;
/// Where RAM ends, with the Expansion Pak.
const RAM_END: u32 = 0x8080_0000;
/// Returns further apart than this belong to different pieces.
const GAP: usize = 0x1000;
/// Zero words that no function has in a row, but the padding after a piece does.
const PADDING: usize = 32;
/// What may follow a piece's last function as its constants.
const CONSTANTS: usize = 0x4_0000;

/// A piece of the cartridge that holds code, and where it runs.
#[derive(Debug)]
pub struct Piece {
    /// Offset in the cartridge.
    pub rom: usize,
    /// Address in RAM.
    pub ram: u32,
    /// Bytes, with the constants that follow the code.
    pub len: usize,
    /// Addresses of its functions.
    pub functions: Vec<u32>,
}

/// What [`find`] found.
#[derive(Debug, Default)]
pub struct Code {
    /// Functions of the program that the boot code copies.
    pub boot: Vec<u32>,
    pub pieces: Vec<Piece>,
}

/// A run of functions in the cartridge. Positions are in words.
struct Run {
    begin: usize,
    end: usize,
    starts: Vec<usize>,
    calls: BTreeSet<u32>,
    /// What to add to an offset in bytes to get the address.
    delta: Option<u32>,
}

/// The runs of valid instructions that return.
fn runs(words: &[u32]) -> Vec<Run> {
    let valid = |w: u32| decode(w).op != Op::Undefined;
    let returns: Vec<usize> = (PROGRAM / 4..words.len()).filter(|&n| words[n] == RETURN).collect();
    let mut groups: Vec<Vec<usize>> = vec![];
    for r in returns {
        let joins = groups.last().and_then(|g| g.last()).is_some_and(|&last| {
            let between = &words[last..r];
            r - last <= GAP && between.iter().all(|&w| valid(w)) && !between.windows(PADDING).any(|w| w == [0; PADDING])
        });
        match groups.last_mut() {
            Some(g) if joins => g.push(r),
            _ => groups.push(vec![r]),
        }
    }
    groups.iter().map(|returns| run(words, returns)).collect()
}

fn run(words: &[u32], returns: &[usize]) -> Run {
    // Back from the first return to where its function can have begun.
    let first = returns[0];
    let mut begin = first;
    while begin > PROGRAM / 4 && first - begin < GAP {
        let w = words[begin - 1];
        // Constants, padding, or the piece before.
        if decode(w).op == Op::Undefined || w == RETURN || begin >= 2 && words[begin - 2] == RETURN {
            break;
        }
        begin -= 1;
    }
    while begin < first && words[begin] == 0 {
        begin += 1;
    }
    let end = (returns[returns.len() - 1] + 2).min(words.len());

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
            starts.extend(next.filter(|&m| reach <= n + 1 || words[m] >> 16 == 0x27bd && words[m] & 0x8000 != 0));
        }
    }
    // And where a stack frame opens, if data ran into the first function.
    starts.extend((begin..first).filter(|&n| words[n] >> 16 == 0x27bd && words[n] & 0x8000 != 0));
    starts.sort_unstable();
    starts.dedup();
    let calls = words[begin..end]
        .iter()
        .filter(|&&w| w >> 26 == 3)
        .map(|&w| 0x8000_0000 | (w & 0x03ff_ffff) << 2)
        .filter(|&t| t < RAM_END)
        .collect();
    Run { begin, end, starts, calls, delta: None }
}

/// Where the CPU goes on an interrupt. Programs copy a jump to their handler
/// there.
const VECTOR: u32 = 0x8000_0180;

/// That jump: `lui k0`, `addiu k0`, `jr k0`, `nop`.
fn vector(words: &[u32]) -> Option<Piece> {
    let at = words.windows(4).position(|w| {
        w[0] >> 16 == 0x3c1a && w[1] >> 16 == 0x275a && w[2] == 0x0340_0008 && w[3] == 0
    })?;
    (4 * at >= PROGRAM).then(|| Piece { rom: 4 * at, ram: VECTOR, len: 16, functions: vec![VECTOR] })
}

/// The code in a cartridge, in its own byte order.
pub fn find(rom: &[u8]) -> Code {
    let words: Vec<u32> = rom.chunks_exact(4).map(|w| u32::from_be_bytes(w.try_into().expect("four bytes"))).collect();
    let mut runs = runs(&words);
    let start = entry(rom);
    let boot_delta = start.wrapping_sub(PROGRAM as u32);

    // The boot program ends with the last run of the first megabyte whose calls
    // land in it where the boot code copies it to.
    let lands = |run: &Run, delta: u32, starts: &HashSet<u32>| {
        run.calls.iter().filter(|&&t| starts.contains(&t.wrapping_sub(delta))).count()
    };
    let addresses = |run: &Run| run.starts.iter().map(|&s| 4 * s as u32).collect::<HashSet<u32>>();
    let mut boot_end = PROGRAM;
    for r in runs.iter_mut().filter(|r| 4 * r.begin < PROGRAM + BOOT_SIZE) {
        let own = addresses(r);
        if lands(r, boot_delta, &own) >= 3 {
            r.delta = Some(boot_delta);
            boot_end = boot_end.max(4 * r.end);
        }
    }
    let code = start..boot_delta.wrapping_add(boot_end as u32);

    // Anything else cannot lie where the boot program's code is.
    let fits = |r: &Run, delta: u32| {
        let at = delta.wrapping_add(4 * r.begin as u32);
        let end = at as u64 + 4 * (r.end - r.begin) as u64;
        delta % 16 == 0 && at >= 0x8000_0000 && end <= RAM_END as u64 && (at >= code.end || end <= code.start as u64)
    };

    // Vote for the address of each run that has not one.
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

    // Runs with too few calls of their own go with those they exchange calls
    // with.
    loop {
        let mut known: BTreeMap<u32, (HashSet<u32>, BTreeSet<u32>)> = BTreeMap::new();
        for r in &runs {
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
                (if d == boot_delta { back } else { out + back }, d)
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

    // Join neighbours with the same address into pieces.
    let mut out = Code::default();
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
        if d == boot_delta {
            out.boot.extend(functions);
        } else {
            let begin = 4 * group[0].begin;
            let end = 4 * group[group.len() - 1].end;
            // Its constants reach to the next code.
            let next = runs[last + 1..].iter().find(|r| r.delta.is_some()).map_or(words.len(), |r| r.begin);
            let room = (RAM_END - address(d, group[0].begin)) as usize;
            let len = (4 * next).min(end + CONSTANTS).saturating_sub(begin).min(room);
            out.pieces.push(Piece { rom: begin, ram: address(d, group[0].begin), len, functions: functions.collect() });
        }
        at = last + 1;
    }
    out.pieces.extend(vector(&words));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOP: u32 = 0;

    /// `count` functions, each calling the next, linked to run at `at`.
    fn piece(at: u32, count: u32) -> Vec<u32> {
        // Sizes differ, so that only one address explains all calls.
        let size = |n: u32| 6 + n * n % 7;
        let start = |n: u32| at + 4 * (0..n % count).map(size).sum::<u32>();
        let call = |n: u32| 0x0c00_0000 | start(n) >> 2 & 0x03ff_ffff;
        (0..count)
            .flat_map(|n| {
                // addiu sp, sp, -24; jal; nop...; addiu sp, sp, 24; jr ra; nop
                let mut f = vec![0x27bd_ffe8, call(n + 1)];
                f.resize(size(n) as usize - 3, NOP);
                f.extend([0x27bd_0018, RETURN, NOP]);
                f
            })
            .collect()
    }

    #[test]
    fn finds_where_code_is_loaded() {
        let mut words = vec![0; 0x8000 / 4];
        words[0] = 0x8037_1240;
        words[2] = 0x8000_0400;
        let (program, later) = (piece(0x8000_0400, 8), piece(0x8030_0000, 10));
        words[PROGRAM / 4..][..program.len()].copy_from_slice(&program);
        words[0x4000 / 4..][..later.len()].copy_from_slice(&later);
        let rom: Vec<u8> = words.iter().flat_map(|w| w.to_be_bytes()).collect();

        let code = find(&rom);
        assert_eq!(code.boot.len(), 8);
        let [p] = &code.pieces[..] else { panic!("{:?}", code.pieces) };
        assert_eq!((p.rom, p.ram, p.functions.len()), (0x4000, 0x8030_0000, 10));
    }
}
