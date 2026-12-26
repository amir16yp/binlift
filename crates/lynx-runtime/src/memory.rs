//! RAM, and which of the lifted code is in it.

use lift_lynx::{CODE_BANKS, PATCHED};
use mos6502_machine::{Data, Overlays, WDC65SC02};

const SIZE: usize = 0x1_0000;

pub struct Memory {
    pub bytes: Vec<u8>,
    pub overlays: Overlays,
}

impl Memory {
    pub fn new(data: &Data) -> Memory {
        let unit = |bank: u32| (1..=CODE_BANKS as u32).contains(&bank).then_some(0);
        Memory { bytes: vec![0; SIZE], overlays: Overlays::new(data, &WDC65SC02, SIZE, unit, PATCHED) }
    }

    pub fn set_lifted(&mut self, starts: &[u32]) {
        self.overlays.set_lifted(starts, |_| &self.bytes);
    }

    pub fn write(&mut self, a: u16, v: u8) {
        let old = std::mem::replace(&mut self.bytes[a as usize], v);
        self.overlays.write(0, a as usize, old, v);
    }

    /// The bank whose code is at an address, or 0.
    pub fn bank(&self, a: u16) -> u32 {
        self.overlays.bank(0, a).unwrap_or(0)
    }
}
