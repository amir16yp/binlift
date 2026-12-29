//! The tables that compilers write for exceptions. Nothing but the runtime
//! library jumps to much of what they lead to: `catch` blocks, and what
//! destroys objects on the way out of a function.

use crate::{u16le, u32le, u64le};

/// More entries than a table of one function has.
const MOST: u32 = 0x4000;

/// The memory of a program.
pub(crate) trait Memory {
    /// What is at an address, to the end of its section.
    fn at(&self, addr: u64) -> Option<&[u8]>;
    fn is_code(&self, addr: u64) -> bool;
    /// Whether addresses have 64 bits.
    fn wide(&self) -> bool;
}

/// Reads one thing after another.
struct Reader<'a> {
    memory: &'a dyn Memory,
    addr: u64,
}

impl Reader<'_> {
    fn take<T>(&mut self, size: u64, read: fn(&[u8], usize) -> Option<T>) -> Option<T> {
        let v = read(self.memory.at(self.addr)?, 0)?;
        self.addr += size;
        Some(v)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1, |b, _| b.first().copied())
    }

    fn u32(&mut self) -> Option<u32> {
        self.take(4, u32le)
    }

    fn pointer(&mut self) -> Option<u64> {
        if self.memory.wide() {
            self.take(8, u64le)
        } else {
            self.u32().map(u64::from)
        }
    }

    /// A number in groups of 7 bits, the lowest first.
    fn leb(&mut self, signed: bool) -> Option<u64> {
        let (mut v, mut shift) = (0u64, 0);
        loop {
            let b = self.u8()?;
            v |= u64::from(b & 0x7f).checked_shl(shift)?;
            shift += 7;
            if b & 0x80 == 0 {
                if signed && b & 0x40 != 0 && shift < 64 {
                    v |= u64::MAX << shift;
                }
                return Some(v);
            }
        }
    }

    /// A number whose lowest bits say how long it is, as Visual C++ 2019 and
    /// later write them.
    fn packed(&mut self) -> Option<u32> {
        let low = self.memory.at(self.addr)?.first()? & 15;
        // As many bytes as there are ones at the end, and another.
        let bytes = if low == 15 { 5 } else { low.trailing_ones() + 1 };
        let mut v = 0u64;
        for i in 0..bytes {
            v |= u64::from(self.u8()?) << (8 * i);
        }
        Some(if bytes == 5 { (v >> 8) as u32 } else { (v >> bytes) as u32 })
    }

    /// A pointer written as `encoding` says (`DW_EH_PE_*`).
    fn encoded(&mut self, encoding: u8, function: u64) -> Option<u64> {
        let from = self.addr;
        let v = match encoding & 15 {
            0 => self.pointer()?,
            1 => self.leb(false)?,
            2 => self.take(2, u16le)?.into(),
            3 => self.u32()?.into(),
            4 | 12 => self.take(8, u64le)?,
            9 => self.leb(true)?,
            10 => self.take(2, u16le)? as i16 as u64,
            11 => self.u32()? as i32 as u64,
            _ => return None,
        };
        let base = match encoding >> 4 & 7 {
            0 => 0,
            1 if v != 0 => from,
            4 => function,
            1 => 0,
            _ => return None,
        };
        let v = v.wrapping_add(base);
        let v = if self.memory.wide() { v } else { v & 0xffff_ffff };
        if encoding & 0x80 == 0 || v == 0 {
            return Some(v);
        }
        Reader { memory: self.memory, addr: v }.pointer()
    }
}

const OMITTED: u8 = 0xff;

/// The functions that `.eh_frame` describes, as GCC and Clang write it, and
/// what they jump to for exceptions. `None` if it is something else.
pub(crate) fn eh_frame(memory: &dyn Memory, start: u64, end: u64) -> Option<Vec<u64>> {
    let mut found = Vec::new();
    let mut r = Reader { memory, addr: start };
    let mut first = true;
    while r.addr + 4 <= end {
        let length = r.u32()?;
        // The end, though a linker may have put more after it.
        if length == 0 {
            if first {
                return None;
            }
            continue;
        }
        let from = r.addr;
        let next = from.checked_add(length.into()).filter(|&n| length < 0xffff_fff0 && n <= end);
        let Some(next) = next else { return (!first).then_some(found) };
        let back = r.u32()?;
        if back == 0 {
            // Past the end there may be other tables.
            if common(memory, from).is_none() {
                return (!first).then_some(found);
            }
            first = false;
        } else {
            if first {
                return None;
            }
            // One that cannot be read does not spoil the others.
            found.extend(description(memory, from, back).unwrap_or_default());
        }
        r.addr = next;
    }
    (!first).then_some(found)
}

/// Where `.eh_frame` is, by the header that ELF files have for it.
pub(crate) fn eh_frame_at(memory: &dyn Memory, header: u64) -> Option<u64> {
    let mut r = Reader { memory, addr: header };
    r.u8().filter(|&version| version == 1)?;
    let encoding = r.u8()?;
    // How the table for searching is written, which nothing here needs.
    r.addr += 2;
    r.encoded(encoding, 0)
}

/// How the entries that share this one are written: the function's address,
/// that of its table, and whether they have a length before the latter.
fn common(memory: &dyn Memory, at: u64) -> Option<(u8, u8, bool)> {
    let mut r = Reader { memory, addr: at + 4 };
    let version = r.u8().filter(|v| matches!(v, 1 | 3 | 4))?;
    let text = memory.at(r.addr)?.split(|&c| c == 0).next()?.to_vec();
    r.addr += text.len() as u64 + 1;
    if version == 4 {
        r.addr += 2;
    }
    let mut encodings = (0, OMITTED, false);
    r.leb(false)?;
    r.leb(true)?;
    if version == 1 {
        r.u8()?;
    } else {
        r.leb(false)?;
    }
    for (i, c) in text.iter().enumerate() {
        match c {
            b'z' if i == 0 => {
                encodings.2 = true;
                r.leb(false)?;
            }
            b'L' => encodings.1 = r.u8()?,
            b'R' => encodings.0 = r.u8()?,
            b'P' => {
                let encoding = r.u8()?;
                // Only its length matters.
                r.encoded(encoding & 15, 0)?;
            }
            b'S' | b'B' => {}
            _ => return None,
        }
    }
    Some(encodings)
}

fn description(memory: &dyn Memory, at: u64, back: u32) -> Option<Vec<u64>> {
    let (encoding, table, sized) = common(memory, at.checked_sub(back.into())? + 4)?;
    let mut r = Reader { memory, addr: at + 4 };
    let function = r.encoded(encoding, 0).filter(|&f| memory.is_code(f))?;
    r.encoded(encoding & 15, 0)?;
    let mut found = vec![function];
    if sized && table != OMITTED {
        r.leb(false)?;
        let table = r.encoded(table, function).filter(|&t| t != 0);
        found.extend(table.and_then(|t| landing_pads(memory, t, function)).unwrap_or_default());
    }
    Some(found)
}

/// Where a function goes on after an exception, by the table that GCC and
/// Clang write for each (`.gcc_except_table`). `None` if it is not one.
pub(crate) fn landing_pads(memory: &dyn Memory, table: u64, function: u64) -> Option<Vec<u64>> {
    let mut r = Reader { memory, addr: table };
    let base = match r.u8()? {
        OMITTED => function,
        encoding => r.encoded(encoding, function)?,
    };
    if r.u8()? != OMITTED {
        r.leb(false)?;
    }
    let encoding = r.u8().filter(|e| matches!(e, 1 | 3 | 11))?;
    let length = r.leb(false).filter(|&n| n <= u64::from(MOST) * 16)?;
    let end = r.addr + length;
    let mut found = Vec::new();
    while r.addr < end {
        let mut offset = || r.encoded(encoding, 0);
        let (_start, _length, pad) = (offset()?, offset()?, offset()?);
        r.leb(false)?;
        if pad != 0 {
            found.push(base.wrapping_add(pad));
        }
    }
    (r.addr == end && found.iter().all(|&a| memory.is_code(a))).then_some(found)
}

/// What the tables of Visual C++ for a 64-bit function lead to, or those that
/// GCC and Clang write for Windows. `data` is what follows the address of the
/// function's handler. Which kind it is, only the handler knows, so it is what
/// makes sense.
pub(crate) fn handlers(memory: &dyn Memory, image_base: u64, function: u64, data: u64) -> Vec<u64> {
    let cx = Tables { memory, image_base, function };
    let found = cx.scopes(data).or_else(|| {
        let table = cx.address(Reader { memory, addr: data }.u32()?).filter(|&t| !memory.is_code(t))?;
        cx.states(table).or_else(|| cx.packed_states(table))
    });
    found.or_else(|| landing_pads(memory, data, function)).unwrap_or_default()
}

struct Tables<'a> {
    memory: &'a dyn Memory,
    image_base: u64,
    function: u64,
}

impl Tables<'_> {
    fn reader(&self, addr: u64) -> Reader<'_> {
        Reader { memory: self.memory, addr }
    }

    /// An address relative to the image, if something is there.
    fn address(&self, rva: u32) -> Option<u64> {
        let a = self.image_base + u64::from(rva);
        self.memory.at(a).filter(|_| rva != 0).map(|_| a)
    }

    fn code(&self, rva: u32) -> Option<u64> {
        self.address(rva).filter(|&a| self.memory.is_code(a))
    }

    /// `__try`: the instructions, the filter or what `__finally` runs, and the
    /// `__except` block, which `__finally` has none of.
    fn scopes(&self, at: u64) -> Option<Vec<u64>> {
        let mut r = self.reader(at);
        let count = r.u32().filter(|n| (1..=MOST).contains(n))?;
        let mut found = Vec::new();
        for _ in 0..count {
            let (begin, end) = (self.code(r.u32()?)?, r.u32()?);
            if self.image_base + u64::from(end) < begin {
                return None;
            }
            // 1 stands for a filter that takes everything.
            for rva in [r.u32()?, r.u32()?] {
                if rva > 1 {
                    found.push(self.code(rva)?);
                }
            }
        }
        Some(found)
    }

    /// C++ exceptions up to Visual C++ 2017, and later without optimization.
    fn states(&self, at: u64) -> Option<Vec<u64>> {
        let mut r = self.reader(at);
        r.u32().filter(|v| (0x1993_0520..=0x1993_0522).contains(v))?;
        let mut field = || r.u32();
        let (states, unwind, tries, blocks) = (field()?, field()?, field()?, field()?);
        if states > MOST || tries > MOST {
            return None;
        }
        let mut found = Vec::new();
        if let Some(unwind) = self.address(unwind) {
            // The state to go to next, and what to run.
            found.extend((0..u64::from(states)).filter_map(|n| self.code(self.reader(unwind + 8 * n + 4).u32()?)));
        }
        for n in 0..u64::from(tries) {
            let mut r = self.reader(self.address(blocks)? + 20 * n + 12);
            let (catches, list) = (r.u32().filter(|&c| c <= MOST)?, self.address(r.u32()?)?);
            found.extend((0..u64::from(catches)).filter_map(|n| self.code(self.reader(list + 20 * n + 12).u32()?)));
        }
        Some(found)
    }

    /// C++ exceptions from Visual C++ 2019 on (`ehdata4_export.h`).
    fn packed_states(&self, at: u64) -> Option<Vec<u64>> {
        const IS_CATCH: u8 = 1;
        const HAS_FLAGS: u8 = 4;
        const HAS_UNWIND: u8 = 8;
        const HAS_TRIES: u8 = 16;
        const RESERVED: u8 = 128;
        let mut r = self.reader(at);
        let header = r.u8().filter(|h| h & RESERVED == 0)?;
        if header & HAS_FLAGS != 0 {
            r.packed()?;
        }
        let mut table = |bit| if header & bit == 0 { Some(None) } else { Some(Some(self.address(r.u32()?)?)) };
        let (unwind, tries) = (table(HAS_UNWIND)?, table(HAS_TRIES)?);
        // There is always one that tells the state by the instruction.
        self.address(r.u32()?)?;

        let mut found = Vec::new();
        if let Some(at) = unwind {
            let mut r = self.reader(at);
            for _ in 0..r.packed().filter(|&n| n <= MOST)? {
                let kind = r.packed()? & 3;
                if kind != 0 {
                    found.push(self.code(r.u32()?)?);
                }
                if matches!(kind, 1 | 2) {
                    r.packed()?;
                }
            }
        }
        if let Some(at) = tries {
            let mut r = self.reader(at);
            for _ in 0..r.packed().filter(|&n| n <= MOST)? {
                for _states in 0..3 {
                    r.packed()?;
                }
                self.catches(self.address(r.u32()?)?, header & IS_CATCH != 0, &mut found)?;
            }
        }
        Some(found)
    }

    fn catches(&self, at: u64, nested: bool, found: &mut Vec<u64>) -> Option<()> {
        const HAS_FLAGS: u8 = 1;
        const HAS_TYPE: u8 = 2;
        const HAS_OBJECT: u8 = 4;
        const FROM_IMAGE: u8 = 8;
        let mut r = self.reader(at);
        for _ in 0..r.packed().filter(|&n| n <= MOST)? {
            let header = r.u8()?;
            if header & HAS_FLAGS != 0 {
                r.packed()?;
            }
            if header & HAS_TYPE != 0 {
                r.u32()?;
            }
            if header & HAS_OBJECT != 0 {
                r.packed()?;
            }
            found.push(self.code(r.u32()?)?);
            // Where the function goes on after the block.
            for _ in 0..header >> 4 & 3 {
                let to = if header & FROM_IMAGE != 0 {
                    self.image_base + u64::from(r.u32()?)
                } else {
                    self.function + u64::from(r.packed()?)
                };
                // Inside another block it counts from something else.
                if !nested && self.memory.is_code(to) {
                    found.push(to);
                }
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Code from 0x1000 and tables from 0x2000.
    struct Fake(Vec<u8>, bool);

    impl Memory for Fake {
        fn at(&self, addr: u64) -> Option<&[u8]> {
            self.0.get(addr.checked_sub(0x2000)? as usize..).filter(|b| !b.is_empty())
        }
        fn is_code(&self, addr: u64) -> bool {
            (0x1000..0x2000).contains(&addr)
        }
        fn wide(&self) -> bool {
            self.1
        }
    }

    #[test]
    fn packed_numbers() {
        // One byte for each length.
        let cases: [(&[u8], u32); 5] = [
            (&[0x0e], 7),
            (&[0x01, 1], 64),
            (&[0x03, 0, 1], 0x2000),
            (&[0x07, 0, 0, 1], 0x10_0000),
            (&[0x0f, 4, 3, 2, 1], 0x0102_0304),
        ];
        for (bytes, value) in cases {
            let memory = Fake(bytes.to_vec(), true);
            let mut r = Reader { memory: &memory, addr: 0x2000 };
            assert_eq!(r.packed(), Some(value), "{bytes:x?}");
            assert_eq!(r.addr, 0x2000 + bytes.len() as u64);
        }
    }

    #[test]
    fn landing_pads_of_a_function() {
        // No base, no types, LEB128; one call that is not caught, one that is.
        let table = [0xff, 0xff, 1, 8, 0, 4, 0, 0, 4, 5, 0x20, 1];
        assert_eq!(landing_pads(&Fake(table.to_vec(), true), 0x2000, 0x1100), Some(vec![0x1120]));
        // Out of the code, it is another kind of table.
        assert_eq!(landing_pads(&Fake(table.to_vec(), true), 0x2000, 0x5000), None);
    }

    #[test]
    fn functions_of_eh_frame() {
        for wide in [false, true] {
            let mut b = vec![];
            // "zR" with PC-relative numbers of 32 bits.
            b.extend([16, 0, 0, 0, 0, 0, 0, 0, 1, b'z', b'R', 0, 1, 0x7c, 8, 1, 0x1b, 0, 0, 0]);
            let at = 0x2000 + b.len() as i32;
            b.extend([16, 0, 0, 0, 24, 0, 0, 0]);
            b.extend((0x1040 - (at + 8)).to_le_bytes());
            b.extend([0x10, 0, 0, 0, 0, 0, 0, 0]);
            b.extend([0; 4]);
            let end = 0x2000 + b.len() as u64;
            assert_eq!(eh_frame(&Fake(b, wide), 0x2000, end), Some(vec![0x1040]));
        }
        assert_eq!(eh_frame(&Fake(vec![7; 64], false), 0x2000, 0x2040), None);
    }
}
