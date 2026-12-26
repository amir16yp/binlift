//! The cartridge: ROM banks, the mapper, and memory some have for saves.

use lift_sms::{Mapper, BANK};

pub struct Cart {
    rom: Vec<u8>,
    pub mapper: Mapper,
    /// The bank in each of the three slots.
    banks: [u8; 3],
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
        if rom.is_empty() || !rom.len().is_multiple_of(BANK) {
            return Err("the program has no ROM".into());
        }
        let mapper = Mapper::of(&rom);
        let mut ram = Box::new([0; 0x8000]);
        let used = saved.is_some();
        if let Some(s) = saved {
            let n = s.len().min(ram.len());
            ram[..n].copy_from_slice(&s[..n]);
        }
        let start = if mapper == Mapper::Codemasters { [0, 1, 0] } else { [0, 1, 2] };
        Ok(Cart { rom, mapper, banks: start, control: 0, ram, used })
    }

    fn bank(&self, slot: usize) -> usize {
        self.banks[slot] as usize % (self.rom.len() / BANK)
    }

    /// The bank at CPU address `a` below `$C000`, or `None` for cartridge memory.
    fn mapped(&self, a: u16) -> Option<usize> {
        let slot = a as usize / BANK;
        if self.mapper == Mapper::Sega {
            if a < 0x400 {
                return Some(0);
            }
            if slot == 2 && self.control & 8 != 0 {
                return None;
            }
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
        (self.control as usize >> 2 & 1) * BANK + (a as usize & (BANK - 1))
    }

    pub fn read(&self, a: u16) -> u8 {
        match self.mapped(a) {
            // Cartridges without a mapper may be smaller than the slots.
            Some(bank) => self.rom.get(bank * BANK + (a as usize & (BANK - 1))).copied().unwrap_or(0xff),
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
                }
            }
            Mapper::None => {}
        }
    }

    pub fn save_data(&self) -> Option<&[u8]> {
        self.used.then_some(&self.ram[..])
    }
}
