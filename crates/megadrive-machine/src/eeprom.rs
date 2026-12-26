//! The serial EEPROM of some cartridges, on a two-wire (I²C) bus whose lines
//! programs move by hand.

use lift_megadrive::{Eeprom as Chip, Wiring};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    /// Receives the byte that selects the chip.
    Device,
    /// Receives the upper and lower byte of an address.
    High,
    Low,
    Write,
    Read,
}

pub struct Eeprom {
    chip: Chip,
    pub bytes: Vec<u8>,
    pub written: bool,
    scl: bool,
    sda: bool,
    /// What the chip does to the data line: it can only pull it low.
    out: bool,
    phase: Phase,
    /// The phase after the acknowledgement.
    next: Phase,
    /// Clock pulses of the byte so far; the ninth acknowledges.
    bits: u8,
    shift: u8,
    address: usize,
    /// Acclaim 32M: the ROM shows where the chip is read.
    rom_mapped: bool,
}

impl Eeprom {
    pub fn new(chip: Chip, saved: Option<Vec<u8>>) -> Eeprom {
        let mut bytes = saved.unwrap_or_default();
        bytes.resize(chip.size, 0xff);
        Eeprom {
            chip,
            bytes,
            written: false,
            scl: true,
            sda: true,
            out: true,
            phase: Phase::Idle,
            next: Phase::Idle,
            bits: 0,
            shift: 0,
            address: 0,
            rom_mapped: true,
        }
    }

    /// The word at the even address `a`, if the chip answers there.
    pub fn read(&self, a: u32, rom_size: usize) -> Option<u16> {
        let (window, bit) = match self.chip.wiring {
            Wiring::Sega => (0x20_0000..0x40_0000, 0),
            Wiring::ElectronicArts => (0x20_0000..0x40_0000, 7),
            Wiring::Acclaim16M => (0x20_0000..0x40_0000, 1),
            Wiring::Acclaim32M => (0x20_0000..0x30_0000, 0),
            Wiring::Codemasters => (0x38_0000..0x40_0000, 7),
        };
        let hidden = (a as usize) < rom_size && (self.chip.wiring != Wiring::Acclaim32M || self.rom_mapped);
        let line = (self.sda && self.out) as u16;
        (window.contains(&a) && !hidden).then_some(line << bit)
    }

    /// A write of one byte.
    pub fn write8(&mut self, a: u32, v: u8) {
        let bit = |n: u8| v >> n & 1 != 0;
        let odd = a & 1 != 0;
        match self.chip.wiring {
            Wiring::Sega if odd && (0x20_0000..0x40_0000).contains(&a) => self.lines(bit(1), bit(0)),
            Wiring::ElectronicArts if odd && (0x20_0000..0x40_0000).contains(&a) => self.lines(bit(6), bit(7)),
            Wiring::Acclaim16M if (0x20_0000..0x40_0000).contains(&a) => self.lines(bit(1), bit(0)),
            // Each half of the bus drives one line.
            Wiring::Acclaim32M if (0x20_0000..0x30_0000).contains(&a) => {
                if odd {
                    self.lines(self.scl, bit(0));
                } else {
                    self.lines(bit(0), self.sda);
                }
            }
            Wiring::Codemasters if (0x30_0000..0x38_0000).contains(&a) => self.lines(bit(1), bit(0)),
            _ => {}
        }
    }

    /// A write of a word to the even address `a`.
    pub fn write16(&mut self, a: u32, v: u16) {
        if self.chip.wiring == Wiring::Acclaim32M {
            if (0x20_0000..0x30_0000).contains(&a) {
                self.rom_mapped = v & 1 != 0;
            }
        } else {
            self.write8(a | 1, v as u8);
        }
    }

    fn lines(&mut self, scl: bool, sda: bool) {
        let (was_scl, was_sda) = (self.scl, self.sda);
        (self.scl, self.sda) = (scl, sda);
        if was_scl && scl {
            // Data that moves while the clock is high starts or stops.
            if was_sda && !sda {
                (self.phase, self.next, self.bits, self.out) = (Phase::Device, Phase::Device, 0, true);
            } else if !was_sda && sda {
                (self.phase, self.out) = (Phase::Idle, true);
            }
        } else if !was_scl && scl {
            self.rise();
        } else if was_scl && !scl {
            self.fall();
        }
    }

    fn rise(&mut self) {
        if self.phase == Phase::Idle {
            return;
        }
        if self.bits < 8 {
            self.shift = self.shift << 1 | self.sda as u8;
        } else if self.phase == Phase::Read {
            // The program acknowledges to get another byte.
            if self.sda {
                self.phase = Phase::Idle;
            } else {
                self.address = (self.address + 1) % self.chip.size;
            }
        }
        self.bits += 1;
    }

    fn fall(&mut self) {
        match (self.phase, self.bits) {
            (Phase::Idle, _) => self.out = true,
            (Phase::Read, 8) => self.out = true,
            (_, 8) => self.receive(),
            (_, 9) => {
                (self.phase, self.bits, self.out) = (self.next, 0, true);
                self.send();
            }
            _ => self.send(),
        }
    }

    /// Put the next bit of a read on the line.
    fn send(&mut self) {
        if self.phase == Phase::Read {
            self.out = self.bytes[self.address] >> (7 - self.bits) & 1 != 0;
        }
    }

    fn receive(&mut self) {
        let v = self.shift as usize;
        let size = self.chip.size;
        self.out = false;
        self.next = match self.phase {
            // The smallest chip has no name: its address comes first.
            Phase::Device if size == 128 => {
                self.address = v >> 1;
                if v & 1 != 0 {
                    Phase::Read
                } else {
                    Phase::Write
                }
            }
            Phase::Device => {
                // Chips up to 2 KB take upper address bits here.
                let high = if size <= 0x800 { (v >> 1 & 7) << 8 } else { self.address & !0xff };
                self.address = (high | self.address & 0xff) % size;
                if v & 1 != 0 {
                    Phase::Read
                } else if size > 0x800 {
                    Phase::High
                } else {
                    Phase::Low
                }
            }
            Phase::High => {
                self.address = (v << 8) % size;
                Phase::Low
            }
            Phase::Low => {
                self.address = (self.address & !0xff | v) % size;
                Phase::Write
            }
            Phase::Write => {
                self.bytes[self.address] = v as u8;
                self.written = true;
                // Writes stay within their page.
                let page = self.chip.page - 1;
                self.address = self.address & !page | (self.address + 1) & page;
                Phase::Write
            }
            Phase::Idle | Phase::Read => self.phase,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Drives the lines as a program on a Sega board does.
    struct Program(Eeprom);

    impl Program {
        fn set(&mut self, scl: u8, sda: u8) {
            self.0.write8(0x20_0001, scl << 1 | sda);
        }
        fn start(&mut self) {
            self.set(0, 1);
            self.set(1, 1);
            self.set(1, 0);
            self.set(0, 0);
        }
        fn stop(&mut self) {
            self.set(0, 0);
            self.set(1, 0);
            self.set(1, 1);
        }
        fn clock(&mut self, sda: u8) -> u8 {
            self.set(0, sda);
            self.set(1, sda);
            let read = self.0.read(0x20_0000, 0x8000).unwrap() as u8 & 1;
            self.set(0, sda);
            read
        }
        /// Whether the chip acknowledged.
        fn send(&mut self, v: u8) -> bool {
            (0..8).rev().for_each(|n| {
                self.clock(v >> n & 1);
            });
            self.clock(1) == 0
        }
        fn receive(&mut self, more: bool) -> u8 {
            let v = (0..8).fold(0, |v, _| v << 1 | self.clock(1));
            self.clock(!more as u8);
            v
        }
    }

    #[test]
    fn address_first() {
        let chip = Chip { size: 128, page: 4, wiring: Wiring::Sega };
        let mut p = Program(Eeprom::new(chip, None));
        p.start();
        assert!(p.send(5 << 1));
        assert!(p.send(0x12) && p.send(0x34));
        p.stop();
        assert!(p.0.written);
        assert_eq!(p.0.bytes[5..7], [0x12, 0x34]);
        p.start();
        p.send(5 << 1 | 1);
        assert_eq!((p.receive(true), p.receive(false)), (0x12, 0x34));
        p.stop();
    }

    #[test]
    fn chip_first() {
        let chip = Chip { size: 2048, page: 16, wiring: Wiring::Sega };
        let mut p = Program(Eeprom::new(chip, None));
        p.start();
        assert!(p.send(0xa0 | 3 << 1) && p.send(0x0f) && p.send(1) && p.send(2));
        p.stop();
        // The second byte wrapped to the start of the page.
        assert_eq!((p.0.bytes[0x30f], p.0.bytes[0x300]), (1, 2));
        p.start();
        p.send(0xa0 | 3 << 1);
        p.send(0x0f);
        p.start();
        p.send(0xa1 | 3 << 1);
        assert_eq!(p.receive(false), 1);

        let chip = Chip { size: 8192, page: 64, wiring: Wiring::Sega };
        let mut p = Program(Eeprom::new(chip, None));
        p.start();
        assert!(p.send(0xa0) && p.send(0x12) && p.send(0x34) && p.send(0x56));
        p.stop();
        assert_eq!(p.0.bytes[0x1234], 0x56);
    }

    #[test]
    fn rom_hides_the_chip() {
        let chip = Chip { size: 256, page: 8, wiring: Wiring::Acclaim32M };
        let mut e = Eeprom::new(chip, None);
        assert_eq!(e.read(0x20_0000, 0x30_0000), None);
        e.write16(0x20_0000, 0);
        assert_eq!(e.read(0x20_0000, 0x30_0000), Some(1));
    }
}
