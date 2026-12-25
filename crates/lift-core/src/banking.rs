//! Machines that show a large cartridge through a small address space.
//!
//! On a 16-bit CPU with bank switching one address can hold different code at
//! different times. An image keeps every bank, each at the address it normally
//! appears at, and distinguishes them by the bits above bit 15:
//!
//! ```text
//! image address = bank << 16 | CPU address
//! ```
//!
//! Lifted code only runs while its own bank is mapped. It therefore knows what
//! is at an address in its own window, and in windows that never change; the
//! runtime decides about the rest. An instruction that may switch banks gives
//! the runtime a chance to redirect execution right after it.

use std::ops::Range;

#[derive(Clone, Debug)]
pub struct Window {
    /// CPU addresses that are switched together.
    pub range: Range<u64>,
    /// The bank that is always here. Must hold at all times.
    pub fixed: Option<u64>,
    /// The bank that is normally here. Only a hint to find code.
    pub usual: Option<u64>,
}

/// Accesses that switch banks: those with `first <= addr & mask <= last`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Switch {
    pub mask: u16,
    pub first: u16,
    pub last: u16,
    /// Reading has the same effect as writing.
    pub on_read: bool,
}

impl Switch {
    pub fn hit(&self, addr: u16, write: bool) -> bool {
        (write || self.on_read) && (self.first..=self.last).contains(&(addr & self.mask))
    }
}

#[derive(Clone, Debug)]
pub struct Banking {
    /// Addresses outside of all windows belong to RAM and devices.
    pub windows: Vec<Window>,
    /// Maps mirrored CPU addresses to a single one.
    pub canonical: fn(u64) -> u64,
    /// `None` if nothing ever changes.
    pub switch: Option<Switch>,
}

impl Banking {
    pub fn window(&self, cpu: u64) -> Option<&Window> {
        self.windows.iter().find(|w| w.range.contains(&cpu))
    }

    pub fn resolve(&self, from: u64, addr: u64) -> Option<u64> {
        let cpu = (self.canonical)(addr & 0xffff);
        let Some(w) = self.window(cpu) else { return Some(cpu) };
        if let Some(bank) = w.fixed {
            return Some(bank << 16 | cpu);
        }
        w.range.contains(&(from & 0xffff)).then_some(from & !0xffff | cpu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_only_what_is_certain() {
        let b = Banking {
            windows: vec![
                Window { range: 0x8000..0xc000, fixed: None, usual: None },
                Window { range: 0xc000..0x1_0000, fixed: Some(7), usual: None },
            ],
            canonical: |a| if a < 0x2000 { a & 0x7ff } else { a },
            switch: None,
        };
        assert_eq!(b.resolve(0x2_8123, 0xbfff), Some(0x2_bfff), "same window, same bank");
        assert_eq!(b.resolve(0x2_8123, 0xc000), Some(0x7_c000), "fixed bank");
        assert_eq!(b.resolve(0x7_c000, 0x8000), None);
        assert_eq!(b.resolve(0x7_c000, 0x0801), Some(1), "mirrored RAM");
    }

    #[test]
    fn switch_mirrors() {
        let s = Switch { mask: 0x1fff, first: 0x1ff8, last: 0x1ff9, on_read: true };
        assert!(s.hit(0xfff8, false) && s.hit(0x1ff9, true));
        assert!(!s.hit(0xfffa, true) && !s.hit(0xeff8, true));
        assert!(!Switch { on_read: false, ..s }.hit(0xfff8, false));
    }
}
