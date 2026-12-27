//! The bank controllers that only a few games have: MMM01, MBC6, MBC7 and
//! Bandai's TAMA5.

/// MMM01: an MBC1 that a menu first confines to one game.
#[derive(Default)]
pub struct Mmm01 {
    mapped: bool,
    low: u8,
    mid: u8,
    high: u8,
    ram_low: u8,
    ram_high: u8,
    /// Bits of `low` and `ram_low` that the game cannot change.
    rom_mask: u8,
    ram_mask: u8,
    mode: bool,
    mode_locked: bool,
    multiplex: bool,
}

impl Mmm01 {
    pub fn write(&mut self, a: u16, v: u8) {
        let keep = |old: u8, new: u8, mask: u8| old & mask | new & !mask;
        match a >> 13 {
            0 if !self.mapped => {
                self.ram_mask = v >> 4 & 3;
                self.mapped = v & 0x40 != 0;
            }
            1 => {
                self.low = keep(self.low, v & 0x1f, self.rom_mask);
                if !self.mapped {
                    self.mid = v >> 5 & 3;
                }
            }
            2 => {
                let locked = if self.mapped { self.ram_mask } else { 0 };
                self.ram_low = keep(self.ram_low, v & 3, locked);
                if !self.mapped {
                    (self.ram_high, self.high, self.mode_locked) = (v >> 2 & 3, v >> 4 & 3, v & 0x40 != 0);
                }
            }
            3 => {
                if !self.mode_locked {
                    self.mode = v & 1 != 0;
                }
                if !self.mapped {
                    (self.rom_mask, self.multiplex) = (v >> 1 & 0x1e, v & 0x40 != 0);
                }
            }
            _ => {}
        }
    }

    /// The bank in the lower or upper half, of `banks`.
    pub fn bank(&self, upper: bool, banks: usize) -> usize {
        // The menu is at the end of the cartridge.
        if !self.mapped {
            return banks - if upper { 1 } else { 2 };
        }
        let mid = match (self.multiplex, upper || self.mode) {
            (false, _) => self.mid,
            (true, true) => self.ram_low,
            (true, false) => 0,
        };
        let low = match upper {
            // As on the MBC1, the first bank of a game cannot be chosen here.
            true if self.low & !self.rom_mask == 0 => self.low | 1,
            true => self.low,
            false => self.low & self.rom_mask,
        };
        (self.high as usize) << 7 | (mid as usize) << 5 | low as usize
    }

    pub fn ram_bank(&self) -> usize {
        let low = match () {
            _ if self.multiplex => self.mid,
            _ if self.mode => self.ram_low,
            _ => self.ram_low & self.ram_mask,
        };
        (self.ram_high as usize) << 2 | low as usize
    }
}

/// MBC6: two windows of 8K for ROM, two of 4K for RAM, and flash memory,
/// which is only there as far as being blank.
pub struct Mbc6 {
    pub ram_on: bool,
    pub ram: [u8; 2],
    pub rom: [u8; 2],
    pub flash: [bool; 2],
}

impl Default for Mbc6 {
    fn default() -> Mbc6 {
        Mbc6 { ram_on: false, ram: [0, 1], rom: [2, 3], flash: [false; 2] }
    }
}

impl Mbc6 {
    pub fn write(&mut self, a: u16, v: u8) {
        match a {
            0x0000..=0x03ff => self.ram_on = v & 0x0f == 0x0a,
            0x0400..=0x07ff => self.ram[0] = v & 7,
            0x0800..=0x0bff => self.ram[1] = v & 7,
            0x2000..=0x27ff => self.rom[0] = v & 0x7f,
            0x2800..=0x2fff => self.flash[0] = v == 8,
            0x3000..=0x37ff => self.rom[1] = v & 0x7f,
            0x3800..=0x3fff => self.flash[1] = v == 8,
            _ => {}
        }
    }

    pub fn ram_at(&self, a: u16) -> usize {
        self.ram[(a >> 12 & 1) as usize] as usize * 0x1000 + (a as usize & 0xfff)
    }
}

/// MBC7: a two-axis accelerometer and a 93LC56 EEPROM.
#[derive(Default)]
pub struct Mbc7 {
    enabled: [bool; 2],
    /// The d-pad, standing in for tilting: right, left, up, down.
    pub tilt: u8,
    erased: bool,
    x: u16,
    y: u16,
    /// The lines last written, and the one the chip drives.
    lines: u8,
    output: bool,
    /// Bits taken since the start bit, and how many.
    shift: u32,
    bits: u8,
    /// Bits still to send.
    send: u32,
    sending: u8,
    writable: bool,
}

/// What the sensor reads with the machine level, and how far a tilt moves it.
const LEVEL: u16 = 0x81d0;
const TILT: u16 = 0x70;

impl Mbc7 {
    pub fn new() -> Mbc7 {
        Mbc7 { x: 0x8000, y: 0x8000, output: true, ..Mbc7::default() }
    }

    pub fn enable(&mut self, a: u16, v: u8) {
        match a >> 13 {
            0 => self.enabled[0] = v == 0x0a,
            2 => self.enabled[1] = v == 0x40,
            _ => {}
        }
    }

    pub fn read(&self, a: u16) -> u8 {
        if self.enabled != [true; 2] || a >= 0xb000 {
            return 0xff;
        }
        match a >> 4 & 15 {
            2 => self.x as u8,
            3 => (self.x >> 8) as u8,
            4 => self.y as u8,
            5 => (self.y >> 8) as u8,
            6 => 0,
            8 => self.lines & 0xc2 | self.output as u8,
            _ => 0xff,
        }
    }

    /// Returns whether the EEPROM was changed.
    pub fn write(&mut self, a: u16, v: u8, memory: &mut [u8]) -> bool {
        if self.enabled != [true; 2] || a >= 0xb000 {
            return false;
        }
        match a >> 4 & 15 {
            0 if v == 0x55 => {
                (self.x, self.y, self.erased) = (0x8000, 0x8000, true);
            }
            1 if v == 0xaa && self.erased => {
                let way = |plus: u8, minus: u8| {
                    let held = |bit: u8| (self.tilt >> bit & 1) as u16;
                    LEVEL + TILT * held(plus) - TILT * held(minus)
                };
                // Higher is to the left, and up.
                (self.x, self.y, self.erased) = (way(1, 0), way(2, 3), false);
            }
            8 => return self.serial(v, memory),
            _ => {}
        }
        false
    }

    fn serial(&mut self, v: u8, memory: &mut [u8]) -> bool {
        let rising = v & 0x40 != 0 && self.lines & 0x40 == 0;
        self.lines = v;
        if v & 0x80 == 0 {
            (self.shift, self.bits, self.sending, self.output) = (0, 0, 0, true);
            return false;
        }
        if !rising {
            return false;
        }
        if self.sending > 0 {
            self.sending -= 1;
            self.output = self.send >> self.sending & 1 != 0;
            return false;
        }
        let bit = (v >> 1 & 1) as u32;
        // Zeros before the start bit are not counted.
        if self.bits == 0 && bit == 0 {
            return false;
        }
        self.shift = self.shift << 1 | bit;
        self.bits += 1;
        // A start bit, two of command and eight of address.
        if self.bits < 11 {
            return false;
        }
        let writes = |command: u32| command >> 8 == 1 || command >> 6 == 1;
        let command = self.shift >> (self.bits - 11) & 0x3ff;
        if writes(command) && self.bits < 27 {
            return false;
        }
        let data = (self.shift as u16).to_le_bytes();
        let at = (command as usize & 0x7f) * 2;
        let mut changed = false;
        match command >> 8 {
            // A zero comes before the word.
            2 => {
                self.send = u16::from_le_bytes([memory[at], memory[at + 1]]) as u32;
                (self.sending, self.output) = (16, false);
            }
            1 if self.writable => {
                memory[at..at + 2].copy_from_slice(&data);
                changed = true;
            }
            3 if self.writable => {
                memory[at..at + 2].fill(0xff);
                changed = true;
            }
            0 => match command >> 6 {
                0 => self.writable = false,
                3 => self.writable = true,
                1 if self.writable => {
                    memory.chunks_mut(2).for_each(|w| w.copy_from_slice(&data));
                    changed = true;
                }
                2 if self.writable => {
                    memory.fill(0xff);
                    changed = true;
                }
                _ => {}
            },
            _ => {}
        }
        if command >> 8 != 2 {
            self.output = true;
        }
        (self.shift, self.bits) = (0, 0);
        changed
    }
}

/// TAMA5: registers of four bits, through which its memory is reached. The
/// clock of the chip behind it is not there.
#[derive(Default)]
pub struct Tama5 {
    selected: u8,
    registers: [u8; 8],
    /// What was last read from memory.
    value: u8,
}

impl Tama5 {
    pub fn rom_bank(&self) -> usize {
        self.registers[0] as usize | (self.registers[1] as usize) << 4
    }

    pub fn read(&self, a: u16) -> u8 {
        if a & 1 != 0 {
            return 0xff;
        }
        0xf0 | match self.selected {
            0x0c => self.value & 15,
            0x0d => self.value >> 4,
            // Ready.
            _ => 1,
        }
    }

    /// Returns whether the memory was changed.
    pub fn write(&mut self, a: u16, v: u8, memory: &mut [u8]) -> bool {
        if a & 1 != 0 {
            self.selected = v;
            return false;
        }
        let Some(register) = self.registers.get_mut(self.selected as usize) else { return false };
        *register = v & 15;
        // Writing the low half of the address runs the command.
        if self.selected != 7 {
            return false;
        }
        let command = self.registers[6] >> 1;
        let at = ((self.registers[6] as usize & 1) << 4 | self.registers[7] as usize) % memory.len();
        match command {
            0 => {
                memory[at] = self.registers[5] << 4 | self.registers[4];
                return true;
            }
            1 => self.value = memory[at],
            // The clock reads as zero.
            _ => self.value = 0,
        }
        false
    }
}
