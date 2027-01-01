//! Raw deflate (RFC 1951), which Rare's games compress their data with.

/// The lengths and distances that codes stand for: a base, and how many bits
/// follow to add to it.
const LENGTHS: [(u16, u8); 29] = [
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
    (11, 1),
    (13, 1),
    (15, 1),
    (17, 1),
    (19, 2),
    (23, 2),
    (27, 2),
    (31, 2),
    (35, 3),
    (43, 3),
    (51, 3),
    (59, 3),
    (67, 4),
    (83, 4),
    (99, 4),
    (115, 4),
    (131, 5),
    (163, 5),
    (195, 5),
    (227, 5),
    (258, 0),
];
const DISTANCES: [(u16, u8); 30] = [
    (1, 0),
    (2, 0),
    (3, 0),
    (4, 0),
    (5, 1),
    (7, 1),
    (9, 2),
    (13, 2),
    (17, 3),
    (25, 3),
    (33, 4),
    (49, 4),
    (65, 5),
    (97, 5),
    (129, 6),
    (193, 6),
    (257, 7),
    (385, 7),
    (513, 8),
    (769, 8),
    (1025, 9),
    (1537, 9),
    (2049, 10),
    (3073, 10),
    (4097, 11),
    (6145, 11),
    (8193, 12),
    (12289, 12),
    (16385, 13),
    (24577, 13),
];
/// The order in which the lengths of the code for code lengths are stored.
const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, count: u8) -> Option<u32> {
        let mut v = 0;
        for n in 0..count {
            let byte = self.bytes.get(self.at / 8)?;
            v |= u32::from(byte >> (self.at % 8) & 1) << n;
            self.at += 1;
        }
        Some(v)
    }
}

/// A canonical Huffman code: how many codes each length has, and the symbols in
/// the order of their codes.
struct Code {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Code {
    fn new(lengths: &[u8]) -> Code {
        let mut counts = [0; 16];
        for &l in lengths {
            counts[l as usize] += 1;
        }
        counts[0] = 0;
        let symbols =
            (1..16).flat_map(|l| (0..lengths.len() as u16).filter(move |&s| lengths[s as usize] == l)).collect();
        Code { counts, symbols }
    }

    fn decode(&self, bits: &mut Bits) -> Option<u16> {
        let (mut code, mut first, mut index) = (0, 0, 0);
        for length in 1..16 {
            code |= bits.take(1)?;
            let count = u32::from(self.counts[length]);
            if code < first + count {
                return self.symbols.get((index + code - first) as usize).copied();
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }
}

/// Decompress a stream of at most `limit` bytes. `None` unless all of it is
/// well formed.
pub fn inflate(bytes: &[u8], limit: usize) -> Option<Vec<u8>> {
    let mut bits = Bits { bytes, at: 0 };
    let mut out = vec![];
    loop {
        let last = bits.take(1)? != 0;
        match bits.take(2)? {
            0 => {
                let at = bits.at.div_ceil(8);
                let header = bytes.get(at..at + 4)?;
                let length = u16::from_le_bytes([header[0], header[1]]);
                if length != !u16::from_le_bytes([header[2], header[3]]) {
                    return None;
                }
                out.extend_from_slice(bytes.get(at + 4..at + 4 + length as usize)?);
                bits.at = 8 * (at + 4 + length as usize);
            }
            kind @ (1 | 2) => {
                let (literals, distances) = codes(&mut bits, kind == 2)?;
                loop {
                    let symbol = literals.decode(&mut bits)?;
                    match symbol {
                        0..=255 => out.push(symbol as u8),
                        256 => break,
                        _ => {
                            let &(base, extra) = LENGTHS.get(symbol as usize - 257)?;
                            let length = base as usize + bits.take(extra)? as usize;
                            let &(base, extra) = DISTANCES.get(distances.decode(&mut bits)? as usize)?;
                            let back = base as usize + bits.take(extra)? as usize;
                            let from = out.len().checked_sub(back)?;
                            for n in 0..length {
                                out.push(out[from + n]);
                            }
                        }
                    }
                    if out.len() > limit {
                        return None;
                    }
                }
            }
            _ => return None,
        }
        if out.len() > limit {
            return None;
        }
        if last {
            return Some(out);
        }
    }
}

/// The codes of a compressed block: the fixed ones, or those it describes.
fn codes(bits: &mut Bits, described: bool) -> Option<(Code, Code)> {
    if !described {
        let lengths: Vec<u8> = (0..288)
            .map(|n| {
                if n < 144 {
                    8
                } else if n < 256 {
                    9
                } else if n < 280 {
                    7
                } else {
                    8
                }
            })
            .collect();
        return Some((Code::new(&lengths), Code::new(&[5; 30])));
    }
    let literals = bits.take(5)? as usize + 257;
    let distances = bits.take(5)? as usize + 1;
    let count = bits.take(4)? as usize + 4;
    let mut of_lengths = [0; 19];
    for &n in &ORDER[..count] {
        of_lengths[n] = bits.take(3)? as u8;
    }
    let of_lengths = Code::new(&of_lengths);
    let mut lengths = vec![];
    while lengths.len() < literals + distances {
        let (value, times) = match of_lengths.decode(bits)? {
            v @ 0..=15 => (v as u8, 1),
            16 => (*lengths.last()?, 3 + bits.take(2)?),
            17 => (0, 3 + bits.take(3)?),
            _ => (0, 11 + bits.take(7)?),
        };
        lengths.extend(std::iter::repeat_n(value, times as usize));
    }
    (lengths.len() == literals + distances).then(|| (Code::new(&lengths[..literals]), Code::new(&lengths[literals..])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inflates_each_kind_of_block() {
        // Stored.
        assert_eq!(inflate(&[1, 3, 0, 0xfc, 0xff, b'a', b'b', b'c'], 16).as_deref(), Some(&b"abc"[..]));
        // Fixed codes, with a copy that overlaps what it writes.
        assert_eq!(inflate(&[0x4b, 0x4c, 0x4a, 0x04, 0x43, 0x00], 16).as_deref(), Some(&b"abababab"[..]));
        // Cut off, too long, and a stored length that does not match.
        assert_eq!(inflate(&[0x4b, 0x4c], 16), None);
        assert_eq!(inflate(&[0x4b, 0x4c, 0x4a, 0x04, 0x43, 0x00], 4), None);
        assert_eq!(inflate(&[1, 3, 0, 0, 0], 16), None);
    }
}
