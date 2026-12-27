//! The data that goes with a program's code: its jump tables and the lists of
//! its functions, without which much of the code cannot be found.
//!
//! The boot code copies its own data along. Rare's games also keep a block
//! compressed, marked `11 72`, which the program unpacks itself. Where to is
//! told by the code: it reads its jump tables from absolute addresses.

use crate::inflate::inflate;
use crate::overlays::Piece;
use std::collections::{BTreeSet, HashMap, HashSet};

/// No block of data is larger than RAM.
const LIMIT: usize = 8 << 20;
/// A block with fewer addresses of code than this is some other resource.
const ENOUGH: usize = 64;

/// A block of data, and where it is in memory.
#[derive(Debug)]
pub struct Data {
    pub ram: u32,
    pub bytes: Vec<u8>,
}

fn words(bytes: &[u8]) -> impl Iterator<Item = u32> + '_ {
    bytes.chunks_exact(4).map(|w| u32::from_be_bytes(w.try_into().expect("four bytes")))
}

/// Whether a function may begin at word `n`: after the return of the one before
/// and what pads it, or by opening a stack frame. Data also names the cases of
/// switches, which are within functions; each taken for one of its own would
/// repeat the rest of the function around it.
fn begins(code: &[u32], n: usize) -> bool {
    let opens_frame = code[n] >> 16 == 0x27bd && code[n] & 0x8000 != 0;
    let before = code[..n].iter().rposition(|&w| w != 0);
    // `jr ra`, whose delay slot may be among the zeros.
    opens_frame || before.is_none_or(|b| code[b] == 0x03e0_0008 || b > 0 && code[b - 1] == 0x03e0_0008)
}

/// The addresses that instructions put together from two halves, and whether a
/// jump to what is loaded from there follows.
fn formed(code: &[u32], mut each: impl FnMut(u32, bool)) {
    let mut high = [None; 32];
    for (n, &w) in code.iter().enumerate() {
        let (op, rs, rt) = (w >> 26, (w >> 21 & 31) as usize, (w >> 16 & 31) as usize);
        let low = w as u16 as i16 as u32;
        match op {
            // `lui`.
            0x0f => high[rt] = Some(w << 16),
            // `addiu` and `ori`.
            0x09 | 0x0d => {
                if let Some(h) = high[rs] {
                    let low = if op == 0x09 { low } else { w & 0xffff };
                    each(h.wrapping_add(low), false);
                }
                high[rt] = None;
            }
            // `addu` of an index keeps the half.
            0 if w & 63 == 0x21 => {
                let rd = (w >> 11 & 31) as usize;
                high[rd] = high[rs].or(high[rt]);
            }
            // `lw`, then `jr` of the same register soon after.
            0x23 => {
                if let Some(h) = high[rs] {
                    let jumps = code[n + 1..].iter().take(4).any(|&j| j == (rt as u32) << 21 | 8);
                    each(h.wrapping_add(low), jumps);
                }
                high[rt] = None;
            }
            _ => {}
        }
    }
}

/// The address a compressed block was unpacked to: the one at which the most
/// tables that the code jumps through begin where lists of code addresses do.
fn place(block: &[u8], tables: &BTreeSet<u32>, is_code: &impl Fn(u32) -> bool) -> Option<u32> {
    let block: Vec<u32> = words(block).collect();
    let starts: Vec<u32> = (0..block.len().saturating_sub(1))
        .filter(|&n| is_code(block[n]) && is_code(block[n + 1]) && (n == 0 || !is_code(block[n - 1])))
        .map(|n| 4 * n as u32)
        .collect();
    let mut votes: HashMap<u32, u32> = HashMap::new();
    for &table in tables {
        for &start in &starts {
            let at = table.wrapping_sub(start);
            if at % 16 == 0 && (0x8000_0000..0x8080_0000).contains(&at) {
                *votes.entry(at).or_default() += 1;
            }
        }
    }
    votes.into_iter().max_by_key(|&(at, n)| (n, at)).filter(|&(_, n)| n >= 4).map(|(at, _)| at)
}

/// The data of the program in a cartridge whose code is in these pieces, and the
/// addresses in them that the code or the data name. `boot` is where the boot
/// program's copy of `copied` bytes of the cartridge from `from` on starts.
pub fn find(rom: &[u8], pieces: &[Piece], boot: u32, from: usize, copied: usize) -> (Vec<Data>, Vec<u32>) {
    let ranges: Vec<(u32, u32)> = pieces.iter().map(|p| (p.ram, p.ram + p.len as u32)).collect();
    let is_code = |a: u32| a % 4 == 0 && ranges.iter().any(|&(start, end)| start <= a && a < end);
    let code: Vec<Vec<u32>> = pieces.iter().map(|p| words(&rom[p.rom..p.rom + p.len]).collect()).collect();

    let mut tables = BTreeSet::new();
    let mut named = HashSet::new();
    for piece in &code {
        formed(piece, |a, jumps| {
            if jumps {
                tables.insert(a);
            } else if is_code(a) {
                named.insert(a);
            }
        });
    }

    let mut data = vec![];
    for at in (from..rom.len().saturating_sub(2)).step_by(2) {
        if rom[at..at + 2] != [0x11, 0x72] {
            continue;
        }
        let Some(bytes) = inflate(&rom[at + 2..], LIMIT) else { continue };
        if words(&bytes).filter(|&w| is_code(w)).count() < ENOUGH {
            continue;
        }
        if let Some(ram) = place(&bytes, &tables, &is_code) {
            data.push(Data { ram, bytes });
        }
    }
    // The boot program's own, as far as nothing was unpacked over it.
    let end = data.iter().map(|d| d.ram).filter(|&a| a > boot).min().map_or(copied, |a| copied.min((a - boot) as usize));
    let end = end.min(rom.len() - from);
    data.push(Data { ram: boot, bytes: rom[from..from + end].to_vec() });

    named.extend(data.iter().flat_map(|d| words(&d.bytes)).filter(|&w| is_code(w)));
    let starts = |a: u32| {
        let found = pieces.iter().zip(&code).find(|(p, _)| p.ram <= a && a - p.ram < p.len as u32);
        found.is_some_and(|(p, code)| begins(code, ((a - p.ram) / 4) as usize))
    };
    let mut named: Vec<u32> = named.into_iter().filter(|&a| starts(a)).collect();
    named.sort_unstable();
    (data, named)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_case_of_a_switch_begins_no_function() {
        // addiu v0, 1; jr ra; nop; nop; addiu v0, 2; b; nop; addiu v0, 3
        let code = [0x2442_0001, 0x03e0_0008, 0, 0, 0x2442_0002, 0x1000_0001, 0, 0x2442_0003];
        assert!(begins(&code, 0) && begins(&code, 4));
        assert!(!begins(&code, 7));
    }

    #[test]
    fn places_a_block_where_its_tables_are_read() {
        // Four switches: `lui at`, `addu at, at, t0`, `lw t1, lo(at)`, `jr t1`.
        let code: Vec<u32> = (0..4)
            .flat_map(|n| [0x3c01_8003, 0x0028_0821, 0x8c29_0000 | (0x1000 + 0x20 * n), 0x0120_0008])
            .collect();
        let mut tables = BTreeSet::new();
        formed(&code, |a, jumps| {
            assert!(jumps);
            tables.insert(a);
        });
        assert_eq!(tables.iter().copied().collect::<Vec<_>>(), [0x8003_1000, 0x8003_1020, 0x8003_1040, 0x8003_1060]);

        // The same tables, 0x100 bytes into a block.
        let mut block = vec![0u32; 0x100 / 4];
        for _ in 0..4 {
            block.extend([0x7f00_0000, 0x7f00_0010, 0x7f00_0020, 0, 0, 0, 0, 0]);
        }
        let block: Vec<u8> = block.iter().flat_map(|w| w.to_be_bytes()).collect();
        assert_eq!(place(&block, &tables, &|a| a >> 24 == 0x7f), Some(0x8003_0f00));
    }
}
