//! RAM, and which of the lifted code is in it.
//!
//! Programs load code over other code and modify it. Lifted code is valid while
//! memory has the bytes it was lifted from, so for each bank of the image
//! (see [`lift_lynx::CODE_BANKS`]) we count those that differ. This is kept up
//! to date with every write, whoever makes it.

use lift_core::{Architecture, CodeAddr, CodeSource, Flow};
use lift_lynx::{CODE_BANKS, PATCHED};
use mos6502_machine::{collect, Data, WDC65SC02};
use std::collections::HashSet;

const SIZE: usize = 0x1_0000;

pub struct Memory {
    pub bytes: Vec<u8>,
    /// The banks in order, starting with bank 1.
    banks: Vec<Vec<u8>>,
    patched: HashSet<u32>,
    /// For each address, the banks (as bits) with lifted code there.
    code: Vec<u32>,
    differences: Vec<u32>,
    /// Banks without differences.
    valid: u32,
    /// That changed since the CPU was last told.
    pub changed: bool,
}

/// Instructions as they were lifted.
struct Bank<'a>(&'a Memory, u32);

impl CodeSource for Bank<'_> {
    fn fetch8(&self, a: u64) -> Option<u8> {
        let at = self.1 << 16 | a as u32 & 0xffff;
        (!self.0.patched.contains(&at)).then(|| self.0.banks[self.1 as usize - 1][a as usize & 0xffff])
    }
    fn fetch16(&self, _: u64) -> Option<u16> {
        None
    }
    fn fetch32(&self, _: u64) -> Option<u32> {
        None
    }
}

impl Memory {
    pub fn new(data: &Data) -> Memory {
        let count = data.iter().map(|d| d.0 >> 16).filter(|n| *n <= CODE_BANKS as u64).max().unwrap_or(0);
        let bank = |n: u64| {
            let mut b = collect(data, |a| (a >> 16 == n).then_some(a as usize & 0xffff));
            b.resize(SIZE, 0);
            b
        };
        let list = collect(data, |a| (a >= PATCHED).then(|| (a - PATCHED) as usize));
        Memory {
            bytes: vec![0; SIZE],
            banks: (1..=count).map(bank).collect(),
            patched: list.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect(),
            code: vec![0; SIZE],
            differences: vec![],
            valid: 0,
            changed: false,
        }
    }

    /// Follow the lifted code from the beginning of each block.
    pub fn set_lifted(&mut self, starts: &[u32]) {
        let known: HashSet<u32> = starts.iter().copied().collect();
        let mut code = std::mem::take(&mut self.code);
        let mut follow = |start: u32, limit: usize| {
            let bank = start >> 16;
            if bank == 0 || bank as usize > self.banks.len() {
                return None;
            }
            let mut at = CodeAddr::new(start as u64, 0);
            for _ in 0..limit {
                let i = WDC65SC02.lift(&Bank(self, bank), at)?;
                for n in 0..i.size as u64 {
                    code[(at.addr + n) as usize & 0xffff] |= 1 << (bank - 1);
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
        for &start in starts {
            if let Some(Flow::Call { target, .. }) = follow(start, usize::MAX) {
                // A short routine may have become part of its caller. What it
                // calls is an address without a bank.
                follow(start & !0xffff | target.addr as u32 & 0xffff, 16);
            }
        }
        self.code = code;
        self.differences = vec![0; self.banks.len()];
        for (n, bank) in self.banks.iter().enumerate() {
            let differs = |a: &usize| self.code[*a] >> n & 1 != 0 && self.bytes[*a] != bank[*a];
            self.differences[n] = (0..SIZE).filter(differs).count() as u32;
            self.valid |= ((self.differences[n] == 0) as u32) << n;
        }
    }

    pub fn write(&mut self, a: u16, v: u8) {
        let a = a as usize;
        let old = std::mem::replace(&mut self.bytes[a], v);
        let mut banks = self.code[a];
        if banks == 0 || old == v {
            return;
        }
        let before = self.valid;
        while banks != 0 {
            let n = banks.trailing_zeros() as usize;
            banks &= banks - 1;
            let original = self.banks[n][a];
            let d = &mut self.differences[n];
            *d = *d + (v != original) as u32 - (old != original) as u32;
            self.valid = self.valid & !(1 << n) | ((*d == 0) as u32) << n;
        }
        self.changed |= self.valid != before;
    }

    /// The bank whose code is at an address, or 0.
    pub fn bank(&self, a: u16) -> u32 {
        let here = self.valid & self.code[a as usize];
        let best = if here != 0 { here } else { self.valid };
        if best == 0 {
            0
        } else {
            best.trailing_zeros() + 1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_is_valid_while_unchanged() {
        // Bank 1: LDA #1, STA $80, JMP $200. Bank 2 has another constant, and
        // the program changes the address of the store.
        let one: &[u8] = &[0xa9, 1, 0x85, 0x80, 0x4c, 0, 2];
        let two: &[u8] = &[0xa9, 2, 0x85, 0x80, 0x4c, 0, 2];
        let patched: &[u8] = &[3, 2, 2, 0];
        let mut m = Memory::new(&[(0x1_0200, one), (0x2_0200, two), (PATCHED, patched)]);
        m.set_lifted(&[0x1_0200, 0x2_0200, 0x2_0204]);
        assert_eq!(m.bank(0x200), 0);
        let load =
            |m: &mut Memory, code: &[u8]| code.iter().enumerate().for_each(|(n, v)| m.write(0x200 + n as u16, *v));
        load(&mut m, one);
        assert_eq!((m.bank(0x200), m.bank(0x206), m.changed), (1, 1, true));
        load(&mut m, two);
        assert_eq!(m.bank(0x200), 2);
        m.changed = false;
        m.write(0x203, 0x90);
        m.write(0x300, 5);
        assert_eq!((m.bank(0x200), m.changed), (2, false), "known to change, and no code");
        m.write(0x201, 9);
        assert_eq!((m.bank(0x200), m.changed), (0, true));
        m.write(0x201, 1);
        assert_eq!(m.bank(0x200), 0, "bank 1 still has another address");
        m.write(0x203, 0x80);
        assert_eq!(m.bank(0x200), 1);
    }
}
