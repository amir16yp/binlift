//! Finds resources embedded in cartridge data.

use crate::codec;
use lift_core::{Asset, Image};
use std::collections::HashSet;
use std::ops::Range;

const SAVE_TYPES: [&str; 6] = ["EEPROM_V", "SRAM_V", "SRAM_F_V", "FLASH_V", "FLASH512_V", "FLASH1M_V"];
const MIN_STRING: usize = 6;
/// Decompressed data has to fit in work RAM.
const MAX_DECODED: usize = 0x4_0000;
/// Smaller streams look too much like ordinary data.
const MIN_DECODED: usize = 32;

pub fn scan(image: &Image, data: &[Range<u64>]) -> Vec<Asset> {
    let pointers: HashSet<u32> = image
        .segments
        .iter()
        .flat_map(|s| s.bytes.chunks_exact(4))
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
        .collect();

    let mut out = Vec::new();
    for r in data {
        let Some(bytes) = image.bytes(r.start, (r.end - r.start) as usize) else { continue };
        let mut a = r.start.next_multiple_of(4);
        while a + 8 <= r.end {
            match compressed(bytes, r, a, &pointers) {
                Some(asset) => {
                    a = asset.range.end.next_multiple_of(4);
                    out.push(asset);
                }
                None => a += 4,
            }
        }
        strings(bytes, r.start, &pointers, &mut out);
    }
    // Text found inside a compressed stream is a coincidence.
    let streams: Vec<_> = out.iter().filter(|a| a.decoded.is_some()).map(|a| a.range.clone()).collect();
    out.retain(|a| a.decoded.is_some() || !streams.iter().any(|s| s.contains(&a.range.start)));
    out.sort_by_key(|a| a.range.start);
    out
}

fn compressed(bytes: &[u8], range: &Range<u64>, at: u64, pointers: &HashSet<u32>) -> Option<Asset> {
    let src = &bytes[(at - range.start) as usize..];
    let kind = match src[0] {
        0x10 => "lz77",
        0x24 | 0x28 => "huffman",
        0x30 => "rle",
        _ => return None,
    };
    let size = u32::from_le_bytes([src[1], src[2], src[3], 0]) as usize;
    let referenced = pointers.contains(&(at as u32));
    // Plausible streams occur by chance; without a pointer to one, accept only
    // LZ77, whose structure is the most distinctive.
    if !(MIN_DECODED..=MAX_DECODED).contains(&size) || !(referenced || kind == "lz77") {
        return None;
    }
    let mut overrun = false;
    let d = codec::decode(
        &mut |a| {
            src.get(a as usize).copied().unwrap_or_else(|| {
                overrun = true;
                0
            })
        },
        0,
    )?;
    if overrun || !d.valid || d.consumed as usize >= size {
        return None;
    }
    Some(Asset {
        kind,
        range: at..at + d.consumed as u64,
        note: format!("{} -> {} bytes", d.consumed, size),
        decoded: Some(d.data),
        referenced,
    })
}

fn strings(bytes: &[u8], base: u64, pointers: &HashSet<u32>, out: &mut Vec<Asset>) {
    let mut start = 0;
    for (i, &b) in bytes.iter().enumerate() {
        if (0x20..0x7f).contains(&b) || matches!(b, b'\n' | b'\t') {
            continue;
        }
        if b == 0 && i - start >= MIN_STRING {
            let text = String::from_utf8_lossy(&bytes[start..i]).into_owned();
            let kind = if SAVE_TYPES.iter().any(|s| text.starts_with(s)) { "save-type" } else { "string" };
            let at = base + start as u64;
            out.push(Asset {
                kind,
                range: at..base + i as u64 + 1,
                decoded: None,
                referenced: pointers.contains(&(at as u32)),
                note: text,
            });
        }
        start = i + 1;
    }
}
