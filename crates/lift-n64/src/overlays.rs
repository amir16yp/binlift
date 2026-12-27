//! Finding the code a program loads after it starts, in the cartridge.
//!
//! Games copy further pieces of code from the cartridge to RAM, to addresses
//! that only their own loader knows. The code itself tells: calls name their
//! targets as absolute addresses, so a piece was linked for the address at which
//! the most of them land on the starts of its functions.

use crate::data::{self, Data};
use crate::{entry, BOOT_SIZE, PROGRAM};
use lift_mips::overlays::{join, propagate, runs, vote, Run};
use std::collections::HashSet;

pub use lift_mips::overlays::Piece;

/// Where a program's data says which pieces were lifted: an address outside of
/// memory. For each, its RAM address, offset in the cartridge and length, as
/// little endian words. Its functions have the piece's number, from one, in the
/// upper half of their key.
pub const TABLE: u64 = 0x1_1000_0000;
/// Where RAM ends, with the Expansion Pak.
const RAM_END: u32 = 0x8080_0000;
/// Where programs map code through the TLB: what they call, and a second view
/// of their boot program.
const MAPPED: u32 = 0x7f00_0000;
const MIRROR: u32 = 0x7000_0000;
/// What [`find`] found.
#[derive(Debug, Default)]
pub struct Code {
    /// Functions of the program that the boot code copies.
    pub boot: Vec<u32>,
    pub pieces: Vec<Piece>,
    /// The program's data, for finding what the code alone does not tell.
    pub data: Vec<Data>,
    /// Addresses of code in the pieces that the program names. Not all are
    /// those of functions.
    pub pointers: Vec<u32>,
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

/// Some programs run their boot code a second time through the TLB, at
/// [`MIRROR`]. Only the addresses they form tell: whether enough of them are
/// those of its functions there.
fn mirrors(words: &[u32], boot: &[u32]) -> bool {
    let functions: HashSet<u32> = boot.iter().map(|&a| mirror(a)).collect();
    let mut high = [None; 32];
    let mut named = HashSet::new();
    for &w in words {
        let (op, rs, rt) = (w >> 26, (w >> 21 & 31) as usize, (w >> 16 & 31) as usize);
        match op {
            // `lui`, then `addiu` or `ori`.
            0x0f => high[rt] = Some(w << 16),
            0x09 | 0x0d => {
                if let Some(h) = high[rs] {
                    let low = if op == 0x09 { w as u16 as i16 as u32 } else { w & 0xffff };
                    named.extend(Some(h.wrapping_add(low)).filter(|a| functions.contains(a)));
                }
            }
            _ => {}
        }
    }
    named.len() >= 4
}

fn mirror(a: u32) -> u32 {
    MIRROR | a & 0x1fff_ffff
}

/// Everything in RAM once more, as seen at [`MIRROR`].
fn mirrored(words: &[u32], boot: &[u32], start: u32, pieces: &[Piece]) -> Vec<Piece> {
    let Some(&last) = boot.iter().max() else { return vec![] };
    if !mirrors(words, boot) {
        return vec![];
    }
    // The last function ends within the boot program.
    let len = ((last - start) as usize + 0x1000).min(4 * words.len() - PROGRAM).min(BOOT_SIZE);
    let mut out = vec![Piece { rom: PROGRAM, ram: mirror(start), len, functions: boot.iter().map(|&a| mirror(a)).collect() }];
    out.extend(pieces.iter().filter(|p| p.ram >= 0x8000_0000 && p.ram != VECTOR).map(|p| Piece {
        rom: p.rom,
        ram: mirror(p.ram),
        len: p.len,
        functions: p.functions.iter().map(|&a| mirror(a)).collect(),
    }));
    out
}

/// The code in a cartridge, in its own byte order.
pub fn find(rom: &[u8]) -> Code {
    let words: Vec<u32> = rom.chunks_exact(4).map(|w| u32::from_be_bytes(w.try_into().expect("four bytes"))).collect();
    let valid = |w| lift_mips::vr4300::decode(w).op != lift_mips::vr4300::Op::Undefined;
    let mut runs = runs(&words, PROGRAM / 4, valid);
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
        let lies = at >= 0x8000_0000 && end <= RAM_END as u64 && (at >= code.end || end <= code.start as u64);
        delta % 16 == 0 && (lies || at >= MAPPED && end <= 0x8000_0000)
    };

    vote(&mut runs, fits);
    // The mapped code begins where its region does. Whatever precedes it in the
    // cartridge is not part of it, though nothing may lie between the two.
    let mapped = runs
        .iter()
        .filter_map(|r| Some((r.starts.len(), r.delta?, r.end)))
        .filter(|&(_, d, end)| d.wrapping_add(4 * end as u32) > MAPPED && d.wrapping_add(4 * end as u32) <= 0x8000_0000)
        .max();
    let split = mapped.map(|(_, d, _)| MAPPED.wrapping_sub(d) as usize / 4);
    if let Some(split) = split.filter(|&s| s > PROGRAM / 4 && s < words.len()) {
        let boot_runs = runs.into_iter().take_while(|r| r.end <= split).filter(|r| r.delta == Some(boot_delta));
        let boot_runs: Vec<Run> = boot_runs.collect();
        runs = lift_mips::overlays::runs(&words[..split], PROGRAM / 4, valid);
        for r in &mut runs {
            r.delta = boot_runs.iter().find(|b| b.begin == r.begin).and_then(|b| b.delta);
        }
        runs.extend(lift_mips::overlays::runs(&words, split, valid));
        vote(&mut runs, fits);
    }
    propagate(&mut runs, Some(boot_delta), fits);
    let (boot, mut pieces) = join(&runs, words.len(), Some(boot_delta));
    pieces.extend(vector(&words));
    pieces.extend(mirrored(&words, &boot, start, &pieces));
    let (data, pointers) = data::find(rom, &pieces, start, PROGRAM, BOOT_SIZE);
    Code { boot, pieces, data, pointers }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RETURN: u32 = 0x03e0_0008;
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

    #[test]
    fn finds_code_mapped_through_the_tlb() {
        let mut words = vec![0; 0x8000 / 4];
        words[0] = 0x8037_1240;
        words[2] = 0x8000_0400;
        let (program, mapped) = (piece(0x8000_0400, 8), piece(0x7f00_0000, 10));
        words[PROGRAM / 4..][..program.len()].copy_from_slice(&program);
        // Code that runs elsewhere comes right before it, with nothing between.
        let before = piece(0x8030_0000, 6);
        let at = 0x4000 / 4;
        words[at - before.len()..at].copy_from_slice(&before);
        words[at..][..mapped.len()].copy_from_slice(&mapped);
        // More of it further on, past some zeros: this tells where it all runs.
        let more = piece(0x7f00_1000, 10);
        words[0x5000 / 4..][..more.len()].copy_from_slice(&more);
        let rom: Vec<u8> = words.iter().flat_map(|w| w.to_be_bytes()).collect();

        let code = find(&rom);
        let p = code.pieces.iter().find(|p| p.ram == 0x7f00_0000).expect("the mapped code");
        assert_eq!((p.rom, p.functions.len()), (0x4000, 20), "{:?}", code.pieces);
    }
}
