//! Jump tables, as hand-written 68000 programs make them.
//!
//! They rarely check the index, so their end has to be told from what they
//! hold: a table stops at the first entry that cannot lead to code, and where
//! the code that it leads to begins. What is found here only adds entry points;
//! a wrong one costs some unused code and cannot change what a program does.

use crate::decode::{decode, Op};
use lift_core::CodeSource;

/// The longest table followed.
const MAX_ENTRIES: u32 = 256;

/// Whether code may start at `a`.
fn plausible(code: &dyn CodeSource, a: u32) -> bool {
    if a < 0x200 || a & 1 != 0 || a > 0xff_ffff {
        return false;
    }
    // Zeros decode as `or.b #0,d0`.
    code.fetch32(a as u64).is_some_and(|w| w != 0)
        && decode(code, a).is_some_and(|i| i.op != Op::Illegal)
}

fn extend(v: u16) -> u32 {
    v as i16 as u32
}

/// The entries of a table of `size` bytes each, starting at `table`, that lead
/// somewhere. `target` says where the entry at an address leads.
fn entries(code: &dyn CodeSource, table: u32, size: u32, target: impl Fn(u32) -> Option<u32>) -> Vec<u64> {
    let mut found = vec![];
    let mut end = u32::MAX;
    for n in 0..MAX_ENTRIES {
        let at = table.wrapping_add(n * size);
        if at >= end {
            break;
        }
        match target(at).filter(|&t| plausible(code, t)) {
            Some(t) => {
                if t > table {
                    end = end.min(t);
                }
                found.push(t as u64);
            }
            // Tables indexed from one start an entry early.
            None if n == 0 && size == 4 => {}
            None => break,
        }
    }
    found
}

/// A table of branches, indexed by jumping into it.
fn branches(code: &dyn CodeSource, table: u32) -> Vec<u64> {
    let mut found = vec![];
    let (mut at, mut end) = (table, u32::MAX);
    while at < end && found.len() < MAX_ENTRIES as usize {
        let Some(word) = code.fetch16(at as u64) else { break };
        let (length, to) = match word {
            0x6000 => (4, code.fetch16(at as u64 + 2).map(|d| (at + 2).wrapping_add(extend(d)))),
            0x6001..=0x60ff if word != 0x60ff => (2, Some((at + 2).wrapping_add(word as u8 as i8 as u32))),
            0x4ef8 => (4, code.fetch16(at as u64 + 2).map(extend)),
            0x4ef9 => (6, code.fetch32(at as u64 + 2)),
            _ => break,
        };
        let Some(to) = to.filter(|&t| plausible(code, t & 0xff_ffff)) else { break };
        if to > table {
            end = end.min(to);
        }
        found.push(at as u64);
        at += length;
    }
    found
}

/// Where the table that `lea` or an indexed load at `at` names begins, for a
/// base of `d16(pc)` or `d8(pc,xn)`.
fn pc_base(code: &dyn CodeSource, at: u32, indexed: bool) -> Option<u32> {
    let extension = code.fetch16(at as u64 + 2)?;
    let disp = if indexed { extension as u8 as i8 as u32 } else { extend(extension) };
    Some((at + 2).wrapping_add(disp))
}

/// Where the jump table used at `at` may lead.
pub fn jump_table(code: &dyn CodeSource, at: u32) -> Vec<u64> {
    let word = |a: u32| code.fetch16(a as u64);
    let Some(first) = word(at) else { return vec![] };
    // The instructions shortly before this one, nearest first.
    let before = |reach: u32| (4..=reach).step_by(2).filter_map(move |d| at.checked_sub(d));

    // `jsr` or `jmp` to `d8(pc,xn)`.
    if first == 0x4ebb || first == 0x4efb {
        let Some(base) = pc_base(code, at, true) else { return vec![] };
        // `move.w table(pc,xm),xn`: offsets from the base of the jump.
        let offsets = before(10).find(|&a| {
            word(a).is_some_and(|w| w & 0xf1ff == 0x303b) && pc_base(code, a, true) == Some(base)
        });
        return match offsets {
            Some(_) => entries(code, base, 2, |e| Some(base.wrapping_add(extend(word(e)?)))),
            None => branches(code, base),
        };
    }

    // `jsr` or `jmp` to `d8(an,xn)`, after `lea table(pc),an` and
    // `move.w (an,xm),xn`.
    if first & 0xffb8 == 0x4eb0 {
        let an = first & 7;
        return before(14)
            .find(|&a| word(a) == Some(0x41fa | an << 9))
            .and_then(|a| pc_base(code, a, false))
            .map_or_else(Vec::new, |base| entries(code, base, 2, |e| Some(base.wrapping_add(extend(word(e)?)))));
    }

    // `lea table,an`, then `movea.l (an),am` or `movea.l (an,xn),am`, then a
    // call of `am`: a table of pointers.
    if first & 0xf1ff == 0x41f9 || first & 0xf1ff == 0x41fa {
        let (an, after) = (first >> 9 & 7, if first & 0xf1ff == 0x41f9 { at + 6 } else { at + 4 });
        let load = (0..4).map(|n| after + 2 * n).find_map(|a| {
            let w = word(a)?;
            let am = w >> 9 & 7;
            let length = match w & 0xf1ff {
                v if v == 0x2050 | an => 2,
                v if v == 0x2070 | an => 4,
                _ => return None,
            };
            Some((a + length, am))
        });
        let called = load.is_some_and(|(from, am)| {
            (0..3).any(|n| matches!(word(from + 2 * n), Some(w) if w == 0x4e90 | am || w == 0x4ed0 | am))
        });
        let base = if first & 0xf1ff == 0x41f9 { code.fetch32(at as u64 + 2) } else { pc_base(code, at, false) };
        return match base {
            Some(base) if called => entries(code, base, 4, |e| code.fetch32(e as u64)),
            _ => vec![],
        };
    }

    // `movea.l table(pc,xn),an`: a table of pointers, if `an` is then called.
    if first & 0xf1ff == 0x207b {
        let an = first >> 9 & 7;
        let called = (2..=5).any(|n| matches!(word(at + 2 * n), Some(w) if w == 0x4e90 | an || w == 0x4ed0 | an));
        if let (true, Some(base)) = (called, pc_base(code, at, true)) {
            return entries(code, base, 4, |e| code.fetch32(e as u64));
        }
    }
    vec![]
}
