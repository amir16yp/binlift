//! Which lifted code is in RAM.
//!
//! Programs load code over other code and modify it. Lifted code is valid while
//! memory has the bytes it was lifted from. Such code comes in copies of a unit
//! of memory: all of it, or one of its banks. For each copy we count the bytes
//! of code that differ. This is kept up to date with every write.

use crate::{collect, Data};
use lift_core::{Architecture, CodeAddr, CodeSource, Flow};
use std::collections::{BTreeMap, HashMap, HashSet};

struct Copy {
    /// Its bank in the image.
    bank: u32,
    /// The CPU address it begins at.
    base: u16,
    /// What the code was lifted from.
    bytes: Vec<u8>,
}

/// The copies of one unit, at most 32.
struct Unit {
    copies: Vec<Copy>,
    /// For each address, the copies (as bits) with code there.
    code: Vec<u32>,
    differences: Vec<u32>,
    /// Copies without differences.
    valid: u32,
}

pub struct Overlays {
    cpu: &'static lift_6502::Mos6502,
    /// Bytes in a unit, a power of two.
    size: usize,
    /// Bytes that are part of code but change, as image addresses.
    patched: HashSet<u32>,
    units: HashMap<u32, Unit>,
    /// A copy became valid or stopped being so. The user resets this.
    pub changed: bool,
}

/// Instructions as they were lifted.
struct Lifted<'a> {
    copy: &'a Copy,
    patched: &'a HashSet<u32>,
}

impl CodeSource for Lifted<'_> {
    fn fetch8(&self, a: u64) -> Option<u8> {
        let at = (a as u16).wrapping_sub(self.copy.base) as usize;
        self.copy.bytes.get(at).copied()
    }
    fn patched(&self, a: u64) -> bool {
        self.patched.contains(&(self.copy.bank << 16 | a as u32 & 0xffff))
    }
    fn fetch16(&self, _: u64) -> Option<u16> {
        None
    }
    fn fetch32(&self, _: u64) -> Option<u32> {
        None
    }
}

impl Overlays {
    /// `unit` gives the unit that a bank of the image is a copy of, if any, and
    /// `patched` is the image address of the list of bytes that change.
    pub fn new(
        data: &Data,
        cpu: &'static lift_6502::Mos6502,
        size: usize,
        unit: impl Fn(u32) -> Option<u32>,
        patched: u64,
    ) -> Overlays {
        let mut banks: BTreeMap<u32, u16> = BTreeMap::new();
        for (a, bytes) in data {
            let bank = (a >> 16) as u32;
            if unit(bank).is_some() && !bytes.is_empty() {
                banks.entry(bank).or_insert(*a as u16 & !(size - 1) as u16);
            }
        }
        let mut units: HashMap<u32, Unit> = HashMap::new();
        for (bank, base) in banks {
            let place = |a: u64| (a >> 16 == bank as u64).then(|| (a as u16).wrapping_sub(base) as usize);
            let mut bytes = collect(data, place);
            bytes.resize(size, 0);
            let empty = || Unit { copies: vec![], code: vec![0; size], differences: vec![], valid: 0 };
            let u = units.entry(unit(bank).unwrap()).or_insert_with(empty);
            if u.copies.len() < 32 {
                u.copies.push(Copy { bank, base, bytes });
            }
        }
        let list = collect(data, |a| (a >= patched && a < patched + (1 << 28)).then(|| (a - patched) as usize));
        let patched = list.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect();
        Overlays { cpu, size, patched, units, changed: false }
    }

    /// Follow the lifted code from the beginning of each block. `memory` has
    /// the contents of a unit.
    pub fn set_lifted<'a>(&mut self, starts: &[u32], memory: impl Fn(u32) -> &'a [u8]) {
        let known: HashSet<u32> = starts.iter().copied().collect();
        for (&number, u) in &mut self.units {
            for (n, copy) in u.copies.iter().enumerate() {
                let source = Lifted { copy, patched: &self.patched };
                let code = &mut u.code;
                let mut follow = |start: u32, limit: usize| {
                    let mut at = CodeAddr::new(start as u64, 0);
                    for _ in 0..limit {
                        // Lifted code stops before an opcode that changes, and
                        // reads operands that do.
                        if source.patched(at.addr) {
                            return None;
                        }
                        let i = self.cpu.lift(&source, at)?;
                        for a in 0..i.size as u64 {
                            if !source.patched(at.addr + a) {
                                let a = (at.addr as u16).wrapping_add(a as u16);
                                code[a.wrapping_sub(copy.base) as usize] |= 1 << n;
                            }
                        }
                        at = i.next();
                        if i.flow != Flow::Next {
                            return Some(i.flow);
                        }
                        if known.contains(&(at.addr as u32)) {
                            return None;
                        }
                    }
                    None
                };
                for &start in starts.iter().filter(|s| *s >> 16 == copy.bank) {
                    if let Some(Flow::Call { target, .. }) = follow(start, usize::MAX) {
                        // A short routine may have become part of its caller.
                        // What it calls is an address without a bank.
                        follow(start & !0xffff | target.addr as u32 & 0xffff, 16);
                    }
                }
            }
            let now = memory(number);
            u.valid = 0;
            u.differences.clear();
            for (n, copy) in u.copies.iter().enumerate() {
                let differs = |a: &usize| u.code[*a] >> n & 1 != 0 && now[*a] != copy.bytes[*a];
                let count = (0..self.size).filter(differs).count() as u32;
                u.differences.push(count);
                u.valid |= ((count == 0) as u32) << n;
            }
        }
    }

    /// Byte `at` of a unit changes from `old` to `new`.
    pub fn write(&mut self, unit: u32, at: usize, old: u8, new: u8) {
        if old == new {
            return;
        }
        let Some(u) = self.units.get_mut(&unit) else { return };
        let mut copies = u.code[at];
        let before = u.valid;
        while copies != 0 {
            let n = copies.trailing_zeros() as usize;
            copies &= copies - 1;
            let original = u.copies[n].bytes[at];
            let d = &mut u.differences[n];
            *d = *d + (new != original) as u32 - (old != original) as u32;
            u.valid = u.valid & !(1 << n) | ((*d == 0) as u32) << n;
        }
        self.changed |= u.valid != before;
    }

    /// The bank of the image whose code is at a CPU address that shows `unit`.
    pub fn bank(&self, unit: u32, a: u16) -> Option<u32> {
        let u = self.units.get(&unit)?;
        let base = a & !(self.size - 1) as u16;
        let here = u.valid & u.code[(a - base) as usize];
        let fits = |valid: u32| {
            let mut found = u.copies.iter().enumerate().filter(|(n, c)| valid >> n & 1 != 0 && c.base == base);
            found.next().map(|(_, c)| c.bank)
        };
        fits(here).or_else(|| fits(u.valid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WDC65SC02;

    const PATCHED: u64 = 0x3000_0000;

    struct Memory(Vec<u8>, Overlays);

    impl Memory {
        fn load(&mut self, at: usize, bytes: &[u8]) {
            for (a, v) in (at..).zip(bytes) {
                let old = std::mem::replace(&mut self.0[a], *v);
                self.1.write(7, a, old, *v);
            }
        }
    }

    #[test]
    fn code_is_valid_while_unchanged() {
        // Bank 1: LDA #1, STA $80, JMP $6200. Bank 2 has another constant, and
        // the program changes the address of the store. Bank 3 is the same as
        // bank 1, but for another window.
        let one: &[u8] = &[0xa9, 1, 0x85, 0x80, 0x4c, 0, 0x62];
        let two: &[u8] = &[0xa9, 2, 0x85, 0x80, 0x4c, 0, 0x62];
        let patched: &[u8] = &[3, 0x62, 2, 0];
        let data = [(0x1_6200, one), (0x2_6200, two), (0x3_8200, one), (PATCHED, patched)];
        let overlays = Overlays::new(&data, &WDC65SC02, 0x2000, |b| (b < 4).then_some(7), PATCHED);
        let mut m = Memory(vec![0; 0x2000], overlays);
        m.1.set_lifted(&[0x1_6200, 0x2_6200, 0x2_6204, 0x3_8200], |_| &[0; 0x2000]);
        assert_eq!(m.1.bank(7, 0x6200), None);
        m.load(0x200, one);
        assert_eq!((m.1.bank(7, 0x6200), m.1.bank(7, 0x6206), m.1.changed), (Some(1), Some(1), true));
        assert_eq!((m.1.bank(7, 0x8200), m.1.bank(7, 0xa200), m.1.bank(6, 0x6200)), (Some(3), None, None));
        m.load(0x200, two);
        assert_eq!(m.1.bank(7, 0x6200), Some(2));
        m.1.changed = false;
        m.load(0x203, &[0x90]);
        m.load(0x300, &[5]);
        assert_eq!((m.1.bank(7, 0x6200), m.1.changed), (Some(2), false), "known to change, and no code");
        m.load(0x201, &[9]);
        assert_eq!((m.1.bank(7, 0x6200), m.1.changed), (None, true));
        m.load(0x201, &[1]);
        assert_eq!(m.1.bank(7, 0x6200), None, "bank 1 still has another address");
        m.load(0x203, &[0x80]);
        assert_eq!(m.1.bank(7, 0x6200), Some(1));
    }
}
