//! Battery-backed cartridge memory.

mod eeprom;

use eeprom::Eeprom;

pub enum Save {
    None,
    Sram { data: Vec<u8>, dirty: bool },
    Flash(Flash),
    Eeprom(Eeprom),
}

pub struct Flash {
    data: Vec<u8>,
    dirty: bool,
    bank: usize,
    /// Progress through the AA-55-command unlock sequence.
    unlock: u8,
    erase: bool,
    identify: bool,
    program: bool,
    select_bank: bool,
}

const SECTOR: usize = 0x1000;

fn contains(rom: &[u8], s: &[u8]) -> bool {
    rom.windows(s.len()).any(|w| w == s)
}

impl Save {
    /// Choose the chip by the SDK's library identification string.
    pub fn detect(rom: &[u8], saved: Option<Vec<u8>>) -> Save {
        if contains(rom, b"EEPROM_V") {
            return Save::Eeprom(Eeprom::new(saved));
        }
        let sized = |n: usize| {
            let mut d = saved.unwrap_or_default();
            d.resize(n, 0xff);
            d
        };
        let flash = |data| {
            Save::Flash(Flash {
                data,
                dirty: false,
                bank: 0,
                unlock: 0,
                erase: false,
                identify: false,
                program: false,
                select_bank: false,
            })
        };
        if contains(rom, b"FLASH1M_V") {
            flash(sized(0x2_0000))
        } else if contains(rom, b"FLASH_V") || contains(rom, b"FLASH512_V") {
            flash(sized(0x1_0000))
        } else if contains(rom, b"SRAM_") {
            Save::Sram { data: sized(0x8000), dirty: false }
        } else {
            Save::None
        }
    }

    pub fn modified(&self) -> Option<&[u8]> {
        match self {
            Save::Sram { data, dirty: true } | Save::Flash(Flash { data, dirty: true, .. }) => Some(data),
            Save::Eeprom(e) if e.dirty => Some(&e.data),
            _ => None,
        }
    }

    /// Whether the chip answers at `a`, which is above the ROM. Beside a ROM of
    /// more than 16 MB it has only the last 256 bytes.
    pub fn on_serial_line(&self, a: u32, rom_size: usize) -> bool {
        matches!(self, Save::Eeprom(_)) && a >> 24 == 0x0d && (rom_size <= 0x100_0000 || a >= 0x0dff_ff00)
    }

    pub fn read_bit(&mut self) -> bool {
        match self {
            Save::Eeprom(e) => e.read(),
            _ => true,
        }
    }

    pub fn write_bit(&mut self, bit: bool) {
        if let Save::Eeprom(e) = self {
            e.write(bit);
        }
    }

    /// A DMA transfer has ended.
    pub fn finish_transfer(&mut self) {
        if let Save::Eeprom(e) = self {
            e.finish();
        }
    }

    pub fn read(&self, a: u32) -> u8 {
        let a = a as usize & 0xffff;
        match self {
            // The EEPROM is not on this bus.
            Save::None | Save::Eeprom(_) => 0xff,
            Save::Sram { data, .. } => data[a & 0x7fff],
            // Macronix 128K or Panasonic 64K.
            Save::Flash(f) if f.identify && a < 2 => {
                if f.data.len() > 0x1_0000 {
                    [0xc2, 0x09][a]
                } else {
                    [0x32, 0x1b][a]
                }
            }
            Save::Flash(f) => f.data[f.bank + a],
        }
    }

    pub fn write(&mut self, a: u32, v: u8) {
        let a = a as usize & 0xffff;
        match self {
            Save::None | Save::Eeprom(_) => {}
            Save::Sram { data, dirty } => {
                data[a & 0x7fff] = v;
                *dirty = true;
            }
            Save::Flash(f) => f.write(a, v),
        }
    }
}

impl Flash {
    fn write(&mut self, a: usize, v: u8) {
        if std::mem::take(&mut self.program) {
            // Programming can only clear bits.
            self.data[self.bank + a] &= v;
            self.dirty = true;
            return;
        }
        if std::mem::take(&mut self.select_bank) {
            self.bank = (v as usize & 1) * 0x1_0000 % self.data.len();
            return;
        }
        match (self.unlock, a, v) {
            (0, 0x5555, 0xaa) => self.unlock = 1,
            (1, 0x2aaa, 0x55) => self.unlock = 2,
            (2, _, 0x30) if self.erase => {
                let at = self.bank + (a & !(SECTOR - 1));
                self.data[at..at + SECTOR].fill(0xff);
                (self.dirty, self.erase, self.unlock) = (true, false, 0);
            }
            (2, 0x5555, command) => {
                self.unlock = 0;
                match command {
                    0x10 if self.erase => {
                        self.data.fill(0xff);
                        (self.dirty, self.erase) = (true, false);
                    }
                    0x80 => self.erase = true,
                    0x90 => self.identify = true,
                    0xa0 => self.program = true,
                    0xb0 => self.select_bank = self.data.len() > 0x1_0000,
                    0xf0 => self.identify = false,
                    _ => {}
                }
            }
            (_, _, 0xf0) => (self.identify, self.erase, self.unlock) = (false, false, 0),
            _ => self.unlock = 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eeprom_requests() {
        let send = |s: &mut Save, bits: &str| {
            bits.bytes().filter(|b| *b != b' ').for_each(|b| s.write_bit(b == b'1'));
            s.finish_transfer();
        };
        let receive = |s: &mut Save| {
            (0..4).for_each(|_| assert!(!s.read_bit()));
            (0..64).fold(0u64, |v, _| v << 1 | s.read_bit() as u64)
        };
        let value = 0x0123_4567_89ab_cdefu64;

        // A 6-bit address: the small chip.
        let mut s = Save::detect(b"..EEPROM_V124..", None);
        send(&mut s, &format!("10 000011 {value:064b} 0"));
        assert!(s.read_bit(), "ready");
        assert_eq!(s.modified().map(<[u8]>::len), Some(0x200));
        assert_eq!(s.modified().unwrap()[24..32], value.to_be_bytes());
        send(&mut s, "11 000011 0");
        assert_eq!(receive(&mut s), value);
        assert!(s.read_bit());

        // A 14-bit address, and what was saved before.
        let mut saved = vec![0; 0x2000];
        saved[8..16].copy_from_slice(&value.to_be_bytes());
        let mut s = Save::detect(b"..EEPROM_V124..", Some(saved));
        send(&mut s, "11 11110000000001 0");
        assert_eq!(receive(&mut s), value);
        assert!(s.modified().is_none());
        assert!(s.on_serial_line(0x0d00_0000, 0x80_0000));
        assert!(!s.on_serial_line(0x0d00_0000, 0x200_0000));
        assert!(s.on_serial_line(0x0dff_ff00, 0x200_0000));
    }

    #[test]
    fn flash_commands() {
        let mut s = Save::detect(b"..FLASH1M_V103..", None);
        let command = |s: &mut Save, c| {
            s.write(0x5555, 0xaa);
            s.write(0x2aaa, 0x55);
            s.write(0x5555, c);
        };
        command(&mut s, 0x90);
        assert_eq!((s.read(0), s.read(1)), (0xc2, 0x09));
        command(&mut s, 0xf0);
        command(&mut s, 0xb0);
        s.write(0, 1);
        command(&mut s, 0xa0);
        s.write(0x1234, 0x42);
        assert_eq!(s.read(0x1234), 0x42);
        command(&mut s, 0xb0);
        s.write(0, 0);
        assert_eq!(s.read(0x1234), 0xff);
        command(&mut s, 0xb0);
        s.write(0, 1);
        command(&mut s, 0x80);
        s.write(0x5555, 0xaa);
        s.write(0x2aaa, 0x55);
        s.write(0x1000, 0x30);
        assert_eq!(s.read(0x1234), 0xff);
        assert!(s.modified().is_some());
    }
}
