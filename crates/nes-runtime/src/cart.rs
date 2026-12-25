//! Cartridge boards.

use lift_nes::{Header, CHR, HEADER};
use mos6502_machine::{collect, Data};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mirroring {
    Vertical,
    Horizontal,
    Single(u8),
    FourScreen,
}

pub struct Cart {
    header: Header,
    prg: Vec<u8>,
    chr: Vec<u8>,
    chr_ram: bool,
    pub ram: Vec<u8>,
    pub ram_written: bool,
    /// Size of the banks in the image.
    unit: usize,
    /// Offsets of the 8K at $8000, $A000, $C000 and $E000.
    prg_map: [usize; 4],
    /// Offsets of each 1K of pattern memory.
    chr_map: [usize; 8],
    mirroring: Mirroring,
    /// Mapper registers. MMC1: control, CHR 0, CHR 1, PRG. MMC3: R0-R7.
    /// Others: the last value written.
    regs: [u8; 8],
    shift: u8,
    select: u8,
    irq_latch: u8,
    irq_counter: u8,
    irq_reload: bool,
    irq_enabled: bool,
    pub irq: bool,
}

impl Cart {
    pub fn new(data: &Data, saved: Option<Vec<u8>>) -> Result<Cart, String> {
        let header = data.iter().find(|d| d.0 == HEADER).and_then(|d| Header::parse(d.1)).ok_or("no iNES header")?;
        let (unit, _) = header.windows();
        let prg = collect(data, |a| (a < CHR).then_some((a >> 16) as usize * unit + (a as usize & (unit - 1))));
        let mut chr = collect(data, |a| (CHR..HEADER).contains(&a).then(|| (a - CHR) as usize));
        if prg.len() < 0x2000 {
            return Err("the program ROM is missing".into());
        }
        let chr_ram = chr.is_empty();
        if chr_ram {
            chr.resize(0x2000, 0);
        }
        let mut ram = vec![0; 0x2000];
        if let Some(s) = saved.filter(|s| s.len() == ram.len()) {
            ram = s;
        }
        let mirroring = match header {
            h if h.four_screen => Mirroring::FourScreen,
            h if h.vertical => Mirroring::Vertical,
            _ => Mirroring::Horizontal,
        };
        let mut c = Cart {
            header,
            prg,
            chr,
            chr_ram,
            ram,
            ram_written: false,
            unit,
            prg_map: [0; 4],
            chr_map: [0; 8],
            mirroring,
            regs: [0; 8],
            shift: 0x10,
            select: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: false,
            irq_enabled: false,
            irq: false,
        };
        match header.mapper {
            1 => c.regs[0] = 0x0c,
            4 => c.regs = [0, 2, 4, 5, 6, 7, 0, 1],
            _ => {}
        }
        c.update();
        Ok(c)
    }

    fn map_prg(&mut self, at: usize, size: usize, bank: usize) {
        for n in 0..size / 0x2000 {
            self.prg_map[at + n] = (bank * size + n * 0x2000) % self.prg.len();
        }
    }
    fn map_chr(&mut self, at: usize, size: usize, bank: usize) {
        for n in 0..size / 0x400 {
            self.chr_map[at + n] = (bank * size + n * 0x400) % self.chr.len();
        }
    }

    /// Derive the memory map from the registers.
    fn update(&mut self) {
        let r = self.regs.map(usize::from);
        let last = |size: usize| self.prg.len() / size - 1;
        let last16 = if self.prg.len() >= 0x4000 { last(0x4000) } else { 0 };
        match self.header.mapper {
            0 | 3 => {
                self.map_prg(0, 0x4000, 0);
                self.map_prg(2, 0x4000, last16);
                self.map_chr(0, 0x2000, r[0]);
            }
            1 => {
                // Boards with 512K use a CHR line to select the half.
                let outer = if self.prg.len() > 0x4_0000 { r[1] & 0x10 } else { 0 };
                let (bank, end) = (r[3] & 15 | outer, last16.min(15) | outer);
                let (a, b) = match r[0] >> 2 & 3 {
                    0 | 1 => (bank & !1, bank | 1),
                    2 => (outer, bank),
                    _ => (bank, end),
                };
                self.map_prg(0, 0x4000, a);
                self.map_prg(2, 0x4000, b);
                if r[0] & 0x10 != 0 {
                    self.map_chr(0, 0x1000, r[1]);
                    self.map_chr(4, 0x1000, r[2]);
                } else {
                    self.map_chr(0, 0x2000, r[1] >> 1);
                }
                self.mirroring = match r[0] & 3 {
                    2 => Mirroring::Vertical,
                    3 => Mirroring::Horizontal,
                    n => Mirroring::Single(n as u8),
                };
            }
            4 => {
                let end = last(0x2000);
                let (a, b) = if self.select & 0x40 == 0 { (r[6], end - 1) } else { (end - 1, r[6]) };
                self.map_prg(0, 0x2000, a);
                self.map_prg(1, 0x2000, r[7]);
                self.map_prg(2, 0x2000, b);
                self.map_prg(3, 0x2000, end);
                let flip = if self.select & 0x80 != 0 { 4 } else { 0 };
                self.map_chr(flip, 0x800, r[0] >> 1);
                self.map_chr(2 ^ flip, 0x800, r[1] >> 1);
                for n in 0..4 {
                    self.map_chr((4 ^ flip) + n, 0x400, r[2 + n]);
                }
            }
            7 => {
                self.map_prg(0, 0x8000, r[0] & 7);
                self.map_chr(0, 0x2000, 0);
                self.mirroring = Mirroring::Single((r[0] >> 4 & 1) as u8);
            }
            11 | 34 | 66 => {
                let (prg, chr) = match self.header.mapper {
                    11 => (r[0] & 3, r[0] >> 4),
                    34 => (r[0], 0),
                    _ => (r[0] >> 4 & 3, r[0] & 3),
                };
                self.map_prg(0, 0x8000, prg);
                self.map_chr(0, 0x2000, chr);
            }
            // UxROM and its relatives.
            _ => {
                self.map_prg(0, 0x4000, r[0]);
                self.map_prg(2, 0x4000, last16);
                self.map_chr(0, 0x2000, 0);
            }
        }
    }

    pub fn write_register(&mut self, a: u16, v: u8) {
        match self.header.mapper {
            0 => return,
            1 => {
                if v & 0x80 != 0 {
                    self.shift = 0x10;
                    self.regs[0] |= 0x0c;
                } else {
                    // A marker bit falls out with the fifth write.
                    let full = self.shift & 1 != 0;
                    self.shift = self.shift >> 1 | (v & 1) << 4;
                    if full {
                        self.regs[(a >> 13 & 3) as usize] = self.shift;
                        self.shift = 0x10;
                    }
                }
            }
            4 => match a & 0xe001 {
                0x8000 => self.select = v,
                0x8001 => self.regs[(self.select & 7) as usize] = v,
                0xa000 if self.mirroring != Mirroring::FourScreen => {
                    self.mirroring = if v & 1 == 0 { Mirroring::Vertical } else { Mirroring::Horizontal };
                }
                0xc000 => self.irq_latch = v,
                0xc001 => {
                    self.irq_counter = 0;
                    self.irq_reload = true;
                }
                0xe000 => {
                    self.irq_enabled = false;
                    self.irq = false;
                }
                0xe001 => self.irq_enabled = true,
                _ => {}
            },
            71 if a < 0xc000 => {
                if a & 0xf000 == 0x9000 {
                    self.mirroring = Mirroring::Single(v >> 4 & 1);
                }
                return;
            }
            _ => self.regs[0] = v,
        }
        self.update();
    }

    /// Once per scanline while rendering.
    pub fn clock_line(&mut self) {
        if self.header.mapper != 4 {
            return;
        }
        if self.irq_counter == 0 || self.irq_reload {
            self.irq_counter = self.irq_latch;
            self.irq_reload = false;
        } else {
            self.irq_counter -= 1;
        }
        if self.irq_counter == 0 && self.irq_enabled {
            self.irq = true;
        }
    }

    /// Whether [`Cart::clock_line`] may raise an interrupt.
    pub fn counts_lines(&self) -> bool {
        self.irq_enabled && !self.irq
    }

    fn prg_offset(&self, a: u16) -> usize {
        self.prg_map[(a as usize >> 13) - 4] + (a as usize & 0x1fff)
    }
    pub fn prg(&self, a: u16) -> u8 {
        self.prg[self.prg_offset(a)]
    }

    /// Image address of a CPU address in ROM.
    pub fn resolve(&self, a: u16) -> u32 {
        let a = if self.prg.len() <= 0x4000 { a | 0x4000 } else { a };
        let bank = self.prg_offset(a) / self.unit;
        (bank as u32) << 16 | a as u32
    }

    pub fn chr(&self, a: u16) -> u8 {
        self.chr[self.chr_map[a as usize >> 10] + (a as usize & 0x3ff)]
    }
    pub fn write_chr(&mut self, a: u16, v: u8) {
        if self.chr_ram {
            self.chr[self.chr_map[a as usize >> 10] + (a as usize & 0x3ff)] = v;
        }
    }

    pub fn nametable(&self, a: u16) -> usize {
        let (table, at) = (a as usize >> 10 & 3, a as usize & 0x3ff);
        let page = match self.mirroring {
            Mirroring::Vertical => table & 1,
            Mirroring::Horizontal => table >> 1,
            Mirroring::Single(n) => n as usize,
            Mirroring::FourScreen => table,
        };
        page << 10 | at
    }

    pub fn battery(&self) -> bool {
        self.header.battery
    }
}
