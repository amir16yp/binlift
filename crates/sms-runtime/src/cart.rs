//! The cartridge: ROM banks, the mapper, and memory some have for saves.

use lift_sms::{Mapper, BANK};

pub struct Cart {
    rom: Vec<u8>,
    pub mapper: Mapper,
    /// The bank in each slot, of the mapper's size.
    banks: [u8; 6],
    /// The Sega mapper's register for cartridge memory.
    control: u8,
    ram: Box<[u8; 0x8000]>,
    /// Whether the program ever used that memory.
    used: bool,
}

impl Cart {
    pub fn new(data: &[(u64, &[u8])], saved: Option<Vec<u8>>) -> Result<Cart, String> {
        let mut banks = data.to_vec();
        banks.sort_by_key(|&(addr, _)| addr >> 16);
        let rom: Vec<u8> = banks.iter().flat_map(|&(_, b)| b.iter().copied()).collect();
        if rom.is_empty() || !rom.len().is_multiple_of(BANK / 2) {
            return Err("the program has no ROM".into());
        }
        let mapper = Mapper::of(&rom);
        let mut ram = Box::new([0; 0x8000]);
        let used = saved.is_some();
        if let Some(s) = saved {
            let n = s.len().min(ram.len());
            ram[..n].copy_from_slice(&s[..n]);
        }
        let last = (rom.len() / mapper.bank_size() - 1) as u8;
        let start = match mapper {
            Mapper::Codemasters => [0, 1, 0, 0, 0, 0],
            Mapper::Msx => [0, 1, 2, 3, 4, 5],
            Mapper::Nemesis => [last, 1, 2, 3, 4, 5],
            _ => [0, 1, 2, 0, 0, 0],
        };
        Ok(Cart { rom, mapper, banks: start, control: 0, ram, used })
    }

    fn bank(&self, slot: usize) -> usize {
        self.banks[slot] as usize % (self.rom.len() / self.mapper.bank_size())
    }

    /// The bank at CPU address `a` below `$C000`, or `None` for cartridge memory.
    fn mapped(&self, a: u16) -> Option<usize> {
        let slot = a as usize / self.mapper.bank_size();
        if self.mapper == Mapper::Sega {
            if a < 0x400 {
                return Some(0);
            }
            if slot == 2 && self.control & 8 != 0 {
                return None;
            }
        }
        if self.mapper == Mapper::Codemasters && self.control & 0x80 != 0 && (0xa000..0xc000).contains(&a) {
            return None;
        }
        Some(self.bank(slot))
    }

    /// The image address of what the CPU sees at `a` below `$C000`.
    pub fn resolve(&self, a: u16) -> u32 {
        match self.mapped(a) {
            Some(bank) => (bank as u32) << 16 | a as u32,
            None => a as u32,
        }
    }

    fn ram_at(&self, a: u16) -> usize {
        let page = if self.mapper == Mapper::Sega { self.control as usize >> 2 & 1 } else { 0 };
        page * BANK + (a as usize & (BANK - 1))
    }

    pub fn read(&self, a: u16) -> u8 {
        match self.mapped(a) {
            // Cartridges without a mapper may be smaller than the slots.
            Some(bank) => {
                let size = self.mapper.bank_size();
                self.rom.get(bank * size + (a as usize & (size - 1))).copied().unwrap_or(0xff)
            }
            None => self.ram[self.ram_at(a)],
        }
    }

    /// A write below `$C000`, or to the registers in RAM.
    pub fn write(&mut self, a: u16, v: u8) {
        match self.mapper {
            Mapper::Sega => match a {
                0xfffc => {
                    self.control = v;
                    self.used |= v & 8 != 0;
                }
                0xfffd..=0xffff => self.banks[(a - 0xfffd) as usize] = v,
                0x8000..=0xbfff if self.control & 8 != 0 => self.ram[self.ram_at(a)] = v,
                _ => {}
            },
            Mapper::Codemasters => {
                if a < 0xc000 && (a as usize).is_multiple_of(BANK) {
                    self.banks[a as usize / BANK] = v;
                    // The top bit of the second register maps RAM at $A000.
                    if a == 0x4000 {
                        self.control = v & 0x80;
                        self.used |= v & 0x80 != 0;
                    }
                } else if self.control & 0x80 != 0 && (0xa000..0xc000).contains(&a) {
                    self.ram[self.ram_at(a)] = v;
                }
            }
            Mapper::Korean => {
                if a == 0xa000 {
                    self.banks[2] = v;
                }
            }
            // The registers select the slots at $8000, $A000, $4000 and $6000.
            Mapper::Msx | Mapper::Nemesis => {
                if a < 4 {
                    self.banks[[4, 5, 2, 3][a as usize]] = v;
                }
            }
            Mapper::FourPak => match a {
                0x3ffe => self.banks[0] = v,
                0x7fff => self.banks[1] = v,
                0xbfff => self.banks[2] = (self.banks[0] & 0x30).wrapping_add(v),
                _ => {}
            },
            Mapper::None => {}
        }
    }

    pub fn save_data(&self) -> Option<&[u8]> {
        self.used.then_some(&self.ram[..])
    }
}
