//! Decoders for the compression formats built into the GBA BIOS.
//!
//! Used both to extract embedded data and by the runtime to implement the
//! BIOS calls. Sources are read through a callback so they can come from a
//! ROM image or live memory.

#[derive(Debug)]
pub struct Decoded {
    pub data: Vec<u8>,
    /// Bytes read from the source, header included.
    pub consumed: u32,
    /// False if the stream did something no real encoder would, such as
    /// referring to data before the start. The BIOS does not check.
    pub valid: bool,
}

struct Source<'a> {
    read: &'a mut dyn FnMut(u32) -> u8,
    pos: u32,
}

impl Source<'_> {
    fn u8(&mut self) -> u8 {
        let b = (self.read)(self.pos);
        self.pos = self.pos.wrapping_add(1);
        b
    }
    fn u32(&mut self) -> u32 {
        u32::from_le_bytes([self.u8(), self.u8(), self.u8(), self.u8()])
    }
}

/// Decompress whatever the header at `src` announces, if it is LZ77, Huffman,
/// run-length or difference data.
pub fn decode(read: &mut dyn FnMut(u32) -> u8, src: u32) -> Option<Decoded> {
    let mut s = Source { read, pos: src };
    let header = s.u32();
    let size = (header >> 8) as usize;
    let (data, valid) = match header as u8 {
        0x10 => lz77(&mut s, size),
        0x24 | 0x28 => huffman(&mut s, size, header & 15),
        0x30 => run_length(&mut s, size),
        0x81 | 0x82 => difference(&mut s, size, header & 15),
        _ => return None,
    };
    Some(Decoded { data, consumed: s.pos.wrapping_sub(src), valid })
}

fn lz77(s: &mut Source, size: usize) -> (Vec<u8>, bool) {
    let mut out = Vec::with_capacity(size);
    let mut valid = true;
    while out.len() < size {
        let flags = s.u8();
        for i in (0..8).rev() {
            if out.len() >= size {
                // Unused flag bits are zero.
                valid &= flags & ((2u16 << i) - 1) as u8 == 0;
                break;
            }
            if flags >> i & 1 == 0 {
                out.push(s.u8());
                continue;
            }
            let (a, b) = (s.u8() as usize, s.u8() as usize);
            let (len, back) = ((a >> 4) + 3, (a & 15) << 8 | b);
            for _ in 0..len {
                if out.len() == size {
                    valid = false;
                    break;
                }
                let byte = out.len().checked_sub(back + 1).map(|p| out[p]);
                valid &= byte.is_some();
                out.push(byte.unwrap_or(0));
            }
        }
    }
    (out, valid)
}

fn huffman(s: &mut Source, size: usize, bits: u32) -> (Vec<u8>, bool) {
    let tree = s.pos;
    let stream = tree.wrapping_add((s.u8() as u32 + 1) * 2);
    let root = tree.wrapping_add(1);
    let mut out = Vec::with_capacity(size);
    let mut valid = true;
    let (mut node, mut partial, mut have) = (root, 0u8, 0);
    s.pos = stream;
    while out.len() < size {
        let word = s.u32();
        for i in (0..32).rev() {
            let bit = word >> i & 1;
            let n = (s.read)(node) as u32;
            node = (node & !1).wrapping_add((n & 0x3f) * 2 + 2 + bit);
            valid &= node < stream;
            // Bit 7 marks child 0 as a leaf, bit 6 child 1.
            if n >> (7 - bit) & 1 == 0 {
                continue;
            }
            let leaf = (s.read)(node);
            valid &= bits == 8 || leaf < 16;
            partial |= leaf << have;
            have += bits;
            node = root;
            if have == 8 {
                out.push(partial);
                (partial, have) = (0, 0);
                if out.len() == size {
                    break;
                }
            }
        }
        // Having left the tree, the walk may never reach a leaf again.
        if !valid {
            out.resize(size, 0);
        }
    }
    (out, valid)
}

fn run_length(s: &mut Source, size: usize) -> (Vec<u8>, bool) {
    let mut out = Vec::with_capacity(size);
    let mut valid = true;
    while out.len() < size {
        let flag = s.u8();
        let room = size - out.len();
        let n = (flag & 0x7f) as usize + if flag & 0x80 != 0 { 3 } else { 1 };
        valid &= n <= room;
        if flag & 0x80 != 0 {
            let b = s.u8();
            out.resize(out.len() + n.min(room), b);
        } else {
            for _ in 0..n.min(room) {
                out.push(s.u8());
            }
        }
    }
    (out, valid)
}

fn difference(s: &mut Source, size: usize, unit: u32) -> (Vec<u8>, bool) {
    let mut out = Vec::with_capacity(size);
    let mut acc = 0u16;
    while out.len() < size {
        if unit == 1 {
            acc = (acc as u8).wrapping_add(s.u8()) as u16;
            out.push(acc as u8);
        } else {
            acc = acc.wrapping_add(u16::from_le_bytes([s.u8(), s.u8()]));
            out.extend(acc.to_le_bytes());
        }
    }
    out.truncate(size);
    (out, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &[u8]) -> Decoded {
        decode(&mut |a| src.get(a as usize).copied().unwrap_or(0), 0).unwrap()
    }

    #[test]
    fn lz77_overlapping_copy() {
        // "ab" then a copy of length 6 from distance 2.
        let d = run(&[0x10, 8, 0, 0, 0b0010_0000, b'a', b'b', 0x30, 0x01]);
        assert_eq!((d.data.as_slice(), d.consumed, d.valid), (&b"abababab"[..], 9, true));
        // A copy with nothing before it.
        assert!(!run(&[0x10, 3, 0, 0, 0x80, 0x00, 0x05]).valid);
    }

    #[test]
    fn run_lengths() {
        let d = run(&[0x30, 7, 0, 0, 0x81, b'x', 0x02, 1, 2, 3]);
        assert_eq!((d.data.as_slice(), d.valid), (&b"xxxx\x01\x02\x03"[..], true));
    }

    #[test]
    fn huffman_two_symbols() {
        // Root with two leaves: 0 -> 'A', 1 -> 'B'. Stream bits 0110 from the top.
        let d = run(&[0x28, 4, 0, 0, 1, 0xc0, b'A', b'B', 0, 0, 0, 0x60]);
        assert_eq!((d.data.as_slice(), d.valid), (&b"ABBA"[..], true));
        // 4-bit symbols fill the low nibble first.
        let d = run(&[0x24, 2, 0, 0, 1, 0xc0, 1, 2, 0, 0, 0, 0x60]);
        assert_eq!(d.data, [0x21, 0x12]);
    }

    #[test]
    fn huffman_garbage_terminates() {
        let d = run(&[0x28, 0, 1, 0, 0, 0, 0, 0]);
        assert!(!d.valid);
    }

    #[test]
    fn differences() {
        assert_eq!(run(&[0x81, 3, 0, 0, 10, 1, 0xff]).data, [10, 11, 10]);
        assert_eq!(run(&[0x82, 4, 0, 0, 0xff, 0, 1, 0]).data, [0xff, 0, 0, 1]);
    }
}
