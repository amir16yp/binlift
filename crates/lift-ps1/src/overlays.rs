//! Finding the code a game loads from its disc while it runs, in the files of
//! the disc: programs of their own, and pieces (overlays) whether in files by
//! themselves or packed together with data.

use crate::disc::Disc;
use lift_mips::overlays::{join, propagate, runs, vote, Run};
use std::collections::HashSet;
use std::io::{Cursor, Read, Seek};
use std::ops::Range;

/// Where a program's data says which pieces were lifted: an address outside of
/// memory. For each, its RAM address and length, as little endian words. Its
/// functions have the piece's number, from one, in the upper half of their key.
pub const TABLE: u64 = 0x1_0000_0000;
/// The bytes of piece number `n`, from one, are at `BYTES + (n << 24)`.
pub const BYTES: u64 = 0x2_0000_0000;

/// Where the BIOS ends and RAM does.
const RAM: Range<u64> = 0x8001_0000..0x8020_0000;

/// A piece of code on the disc.
pub struct Piece {
    pub ram: u32,
    pub bytes: Vec<u8>,
    /// Addresses of its functions.
    pub functions: Vec<u32>,
}

/// The pieces on a disc, other than the program that starts, which is at `exe`.
pub fn find(image: &[u8], exe: Range<u64>) -> Vec<Piece> {
    let Ok(mut disc) = Disc::open(Cursor::new(image)) else { return vec![] };
    let boot = disc.boot_path();
    let boot = boot.rsplit([':', '\\', '/']).next().unwrap_or("").split(';').next().unwrap_or("").to_ascii_uppercase();
    let mut out = vec![];
    let mut seen = HashSet::new();
    for path in files(&mut disc, "", 0) {
        let name = path.rsplit('\\').next().unwrap_or("");
        if name.eq_ignore_ascii_case(&boot) {
            continue;
        }
        let Some((lba, size)) = disc.find(&path) else { continue };
        let Some(file) = disc.contents(lba, size) else { continue };
        for p in pieces(&file, &exe) {
            // Games often keep the same code in several files.
            if seen.insert((p.ram, p.bytes.clone())) {
                out.push(p);
            }
        }
    }
    out
}

fn files<R: Read + Seek>(disc: &mut Disc<R>, directory: &str, depth: usize) -> Vec<String> {
    let mut out = vec![];
    for (name, _, is_directory) in disc.list(directory).unwrap_or_default() {
        let path = format!("{directory}\\{name}");
        if !is_directory {
            out.push(path);
        } else if depth < 8 {
            out.extend(files(disc, &path, depth + 1));
        }
    }
    out
}

fn words(b: &[u8]) -> Vec<u32> {
    b.chunks_exact(4).map(|w| u32::from_le_bytes(w.try_into().expect("four bytes"))).collect()
}

/// Whether the R3000A has an instruction for a word.
fn valid(w: u32) -> bool {
    lift_mips::decode(w).op != lift_mips::Op::Undefined
}

/// The code in a file.
fn pieces(file: &[u8], exe: &Range<u64>) -> Vec<Piece> {
    // A program says where it goes.
    if file.len() > 0x800 && file.starts_with(b"PS-X EXE") {
        let word = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().expect("four bytes"));
        let (entry, ram, size) = (word(0x10), word(0x18), word(0x1c) as usize);
        let bytes = file[0x800..][..size.min(file.len() - 0x800)].to_vec();
        if !RAM.contains(&(ram as u64)) || bytes.len() as u64 > RAM.end - ram as u64 {
            return vec![];
        }
        let code = runs(&words(&bytes), 0, valid);
        let starts = code.iter().flat_map(|r| r.starts.iter().map(|&s| ram + 4 * s as u32));
        let functions = std::iter::once(entry).chain(starts).collect();
        return vec![Piece { ram, bytes, functions }];
    }

    let words = words(file);
    let mut runs = runs(&words, 0, valid);
    let fits = |r: &Run, delta: u32| {
        let at = delta.wrapping_add(4 * r.begin as u32) as u64;
        let end = at + 4 * (r.end - r.begin) as u64;
        delta % 4 == 0 && at >= RAM.start && end <= RAM.end && (at >= exe.end || end <= exe.start)
    };
    vote(&mut runs, fits);
    propagate(&mut runs, None, fits);
    join(&runs, words.len(), None)
        .1
        .into_iter()
        .map(|p| {
            let room = (RAM.end - p.ram as u64) as usize;
            let len = p.len.min(room).min(file.len() - p.rom);
            Piece { ram: p.ram, bytes: file[p.rom..p.rom + len].to_vec(), functions: p.functions }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_an_overlay_packed_with_data() {
        const AT: u32 = 0x8010_0000;
        // Sizes differ, so that only one address explains all calls.
        let size = |n: u32| 6 + n * n % 7;
        let start = |n: u32| AT + 4 * (0..n % 10).map(size).sum::<u32>();
        let code = (0..10).flat_map(|n| {
            // addiu sp, sp, -24; jal; nop...; addiu sp, sp, 24; jr ra; nop
            let mut f = vec![0x27bd_ffe8, 0x0c00_0000 | start(n + 1) >> 2 & 0x03ff_ffff];
            f.resize(size(n) as usize - 3, 0);
            f.extend([0x27bd_0018, 0x03e0_0008, 0]);
            f
        });
        let mut file = vec![u32::MAX; 0x200];
        file.extend(code);
        let file: Vec<u8> = file.iter().flat_map(|w: &u32| w.to_le_bytes()).collect();

        let found = pieces(&file, &(0x8001_0000..0x8002_0000));
        let [p] = &found[..] else { panic!("{} pieces", found.len()) };
        assert_eq!((p.ram, p.functions.len()), (AT, 10));
        assert_eq!(p.bytes, file[0x800..]);
    }
}