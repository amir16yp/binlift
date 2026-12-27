//! The translation lookaside buffer: the mappings that a program makes beyond
//! the ones the kernel sets up, which are taken as fixed. It is only asked
//! about addresses that those do not cover.

const ENTRIES: usize = 48;
/// Entries below this are left to the kernel by random writes.
const WIRED: usize = 8;
const SCRATCHPAD: u32 = 0x7000_0000;
const VALID: u32 = 2;

/// One entry as the registers hold it: a pair of pages.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(crate) struct Entry {
    pub mask: u32,
    pub high: u32,
    pub low: [u32; 2],
}

impl Entry {
    /// The bits of an address that lie within the pair of pages.
    fn within(&self) -> u32 {
        self.mask | 0x1fff
    }

    fn matches(&self, a: u32) -> bool {
        (self.low[0] | self.low[1]) & VALID != 0 && (a ^ self.high) & !self.within() == 0
    }
}

pub(crate) struct Tlb {
    entries: [Entry; ENTRIES],
    next: usize,
}

impl Default for Tlb {
    fn default() -> Tlb {
        Tlb { entries: [Entry::default(); ENTRIES], next: WIRED }
    }
}

impl Tlb {
    pub fn write(&mut self, index: usize, entry: Entry) {
        if let Some(e) = self.entries.get_mut(index) {
            *e = entry;
        }
    }

    /// Write an entry of the machine's choice, and say which.
    pub fn write_random(&mut self, entry: Entry) -> usize {
        let index = self.next;
        self.next = if index + 1 < ENTRIES { index + 1 } else { WIRED };
        self.write(index, entry);
        index
    }

    pub fn read(&self, index: usize) -> Option<Entry> {
        self.entries.get(index).copied()
    }

    pub fn probe(&self, high: u32) -> Option<usize> {
        self.entries.iter().position(|e| e.matches(high))
    }

    /// Where an address leads: a physical address, or one in the scratchpad.
    pub fn translate(&self, a: u32) -> Option<u32> {
        let e = &self.entries[self.probe(a)?];
        let half = e.within() >> 1;
        let low = e.low[usize::from(a & (half + 1) != 0)];
        if low & VALID == 0 {
            return None;
        }
        // The highest bit of the first page's register says that the pair is the
        // scratchpad.
        if e.low[0] >> 31 != 0 {
            return Some(SCRATCHPAD + (a & 0x3fff));
        }
        let frame = (low >> 6 & 0xf_ffff) << 12;
        Some(frame & !half | a & half)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_are_mapped_in_pairs() {
        let mut tlb = Tlb::default();
        // Two pages of 4 KB at 0x40000000 onto 0x00100000 and 0x00200000.
        let entry = Entry { mask: 0, high: 0x4000_0000, low: [0x100 << 6 | VALID, 0x200 << 6 | VALID] };
        let index = tlb.write_random(entry);
        assert_eq!(tlb.probe(0x4000_0000), Some(index));
        assert_eq!(tlb.translate(0x4000_0123), Some(0x0010_0123));
        assert_eq!(tlb.translate(0x4000_1123), Some(0x0020_0123));
        assert_eq!(tlb.translate(0x4000_2000), None);
    }
}
