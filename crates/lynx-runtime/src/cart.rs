//! The cartridge: a tape of pages, on up to four banks.

use crate::eeprom::Eeprom;
use lift_lynx::{Boot, Cartridge};

/// Addresses within a page have this many bits.
const COUNTER: usize = 0x7ff;

pub struct Cart {
    banks: [(Vec<u8>, usize); 2],
    others: Option<[Vec<u8>; 2]>,
    /// The second bank is memory, as there is no ROM.
    ram: bool,
    pub eeprom: Option<Eeprom>,
    page: u8,
    counter: usize,
    strobe: bool,
    /// The line that switches banks or allows writing, and whether Mikey
    /// drives it.
    line: bool,
    drives: bool,
}

impl Cart {
    pub fn new(cart: Cartridge, boot: &Boot, saved: Option<Vec<u8>>) -> Cart {
        let (mut banks, others, eeprom) = match cart {
            Cartridge::Rom { banks, others, eeprom, .. } => (banks, others, eeprom.map(|e| Eeprom::new(e, saved))),
            Cartridge::Program { .. } => Default::default(),
        };
        let ram = banks[1].1 == 0;
        if ram {
            banks[1] = (vec![0xff; 0x1_0000], 256);
        }
        let counter = boot.consumed;
        Cart { banks, others, ram, eeprom, page: 0, counter, strobe: false, line: false, drives: false }
    }

    pub fn select_page(&mut self, page: u8) {
        (self.page, self.counter) = (page, 0);
        self.clock();
    }

    /// The lines of Mikey: the strobe, and the data for it. Pages are selected
    /// bit by bit.
    pub fn strobe(&mut self, on: bool, data: bool) {
        if on {
            self.counter = 0;
            if !self.strobe {
                self.page = self.page << 1 | data as u8;
            }
        }
        self.strobe = on;
        self.clock();
    }

    pub fn set_line(&mut self, on: bool, drives: bool) {
        (self.line, self.drives) = (on, drives);
    }

    /// What Mikey sees on that line if it does not drive it.
    pub fn line(&self) -> Option<bool> {
        self.eeprom.as_ref().map(|e| e.output)
    }

    fn clock(&mut self) {
        if let Some(e) = &mut self.eeprom {
            e.sync(self.counter, self.line && self.drives);
        }
    }

    /// The place in a bank, moving on to the next.
    fn advance(&mut self, bank: usize) -> usize {
        let size = self.banks[bank].1;
        let at = self.page as usize * size + (self.counter & size.saturating_sub(1));
        if !self.strobe {
            self.counter = (self.counter + 1) & COUNTER;
        }
        self.clock();
        at
    }

    pub fn read(&mut self, bank: usize) -> u8 {
        let at = self.advance(bank);
        let bytes = match &self.others {
            Some(o) if self.line => &o[bank],
            _ => &self.banks[bank].0,
        };
        bytes.get(at).copied().unwrap_or(0xff)
    }

    pub fn write(&mut self, bank: usize, v: u8) {
        let at = self.advance(bank);
        if bank == 1 && self.ram && self.line && self.drives {
            self.banks[1].0[at] = v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lift_lynx::Rotation;

    #[test]
    fn switching_and_writing() {
        let boot = Boot { address: 0, bytes: vec![], consumed: 0 };
        let rom = |banks, others| Cartridge::Rom {
            title: String::new(),
            rotation: Rotation::None,
            banks,
            others,
            eeprom: None,
        };
        let chip = |v: u8| vec![v; 0x2_0000];
        let banks = [(chip(1), 512), (chip(2), 512)];
        let mut c = Cart::new(rom(banks.clone(), Some([chip(3), chip(4)])), &boot, None);
        assert_eq!((c.read(0), c.read(1)), (1, 2));
        c.set_line(true, true);
        assert_eq!((c.read(0), c.read(1)), (3, 4));

        let mut c = Cart::new(rom([banks[0].clone(), (vec![], 0)], None), &boot, None);
        c.select_page(3);
        c.write(1, 7);
        c.set_line(true, true);
        c.write(1, 8);
        c.select_page(3);
        assert_eq!((c.read(1), c.read(1)), (0xff, 8), "writable while the line is high");
    }
}
