//! Cartridge boards.

use crate::eeprom::Eeprom;
use crate::mmc5::{Mmc5, IN_RAM};
use lift_nes::{Header, CHR, HEADER};
use mos6502_machine::{collect, Data};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mirroring {
    Vertical,
    Horizontal,
    Single(u8),
    FourScreen,
    /// The page of video memory behind each of the four tables.
    Pages([u8; 4]),
}

/// The mirroring most boards encode in two bits.
fn mirroring(v: u8) -> Mirroring {
    match v & 3 {
        0 => Mirroring::Vertical,
        1 => Mirroring::Horizontal,
        n => Mirroring::Single(n - 2),
    }
}

/// An interrupt counter that runs on CPU cycles.
#[derive(Clone, Copy, Default)]
struct Timer {
    latch: u16,
    counter: u16,
    enabled: bool,
    /// Konami: whether acknowledging enables again.
    again: bool,
    /// Konami: count cycles instead of lines.
    cycles: bool,
    /// Konami: cycles left of the line, in thirds.
    scaler: i32,
    /// Jaleco and Konami: the bits of the counter that count.
    mask: u16,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Counting {
    Never,
    /// Konami VRC4, VRC6 and VRC7: up to 255, once a line or cycle.
    Vrc,
    /// Konami VRC3: up, to the top of the mask.
    Up,
    /// Down, and fire on passing zero.
    Down,
    /// Down, and fire on reaching zero.
    ToZero,
    /// Namco: up to $7FFF.
    Namco,
}

fn counting(mapper: u16) -> Counting {
    match mapper {
        19 => Counting::Namco,
        21 | 23..=26 | 85 => Counting::Vrc,
        73 => Counting::Up,
        18 | 67 | 69 => Counting::Down,
        16 | 65 | 159 => Counting::ToZero,
        _ => Counting::Never,
    }
}

pub struct Cart {
    header: Header,
    prg: Vec<u8>,
    chr: Vec<u8>,
    /// Pattern memory from here on can be written.
    chr_ram: usize,
    pub ram: Vec<u8>,
    pub ram_written: bool,
    /// Size of the banks in the image.
    unit: usize,
    /// Offsets of the 8K at $8000, $A000, $C000 and $E000.
    prg_map: [usize; 4],
    /// The offset of the ROM shown at $6000, if any.
    prg_low: Option<usize>,
    /// Offsets of each 1K of pattern memory.
    chr_map: [usize; 8],
    mirroring: Mirroring,
    /// Name tables that show pattern memory: the offset of each.
    tables: [Option<usize>; 4],
    /// Mapper registers. MMC1: control, CHR 0, CHR 1, PRG. MMC3: R0-R7.
    /// Others: see [`Cart::update`].
    regs: [u8; 16],
    shift: u8,
    select: u8,
    /// MMC2 and MMC4: which of two banks each half of pattern memory shows.
    latches: [usize; 2],
    irq_latch: u8,
    irq_counter: u8,
    irq_reload: bool,
    irq_enabled: bool,
    pub irq: bool,
    timer: Timer,
    mmc5: Option<Box<Mmc5>>,
    /// The pattern banks of the background, where the MMC5 has its own.
    background: [usize; 8],
    eeprom: Option<Eeprom>,
    /// CPU cycles the timer has seen.
    cycle: u64,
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
        let ram_size = match header.mapper {
            13 => 0x4000,
            30 => 0x8000,
            _ => 0x2000,
        };
        // The MMC5 can have 64K; the Bandai boards only a serial chip.
        let work = match header.mapper {
            5 => 0x1_0000,
            16 => 0x100,
            159 => 0x80,
            _ => 0x2000,
        };
        let mut chr_ram = chr.len();
        if chr.is_empty() {
            chr.resize(ram_size, 0);
        } else if header.mapper == 119 {
            // Both at once.
            chr.resize(chr.len() + 0x2000, 0);
        } else {
            chr_ram = chr.len();
        }
        let mut ram = vec![0; work];
        if let Some(s) = saved.filter(|s| s.len() == ram.len()) {
            ram = s;
        }
        let mirroring = match header {
            h if h.four_screen && h.mapper != 78 => Mirroring::FourScreen,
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
            prg_low: None,
            chr_map: [0; 8],
            mirroring,
            tables: [None; 4],
            regs: [0; 16],
            shift: 0x10,
            select: 0,
            latches: [1; 2],
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: false,
            irq_enabled: false,
            irq: false,
            timer: Timer { mask: 0xffff, scaler: 341, ..Timer::default() },
            mmc5: (header.mapper == 5).then(|| Box::new(Mmc5::new())),
            background: [0; 8],
            eeprom: matches!(header.mapper, 16 | 159).then(|| Eeprom::new(header.mapper == 159)),
            cycle: 0,
        };
        c.power_on();
        c.update();
        Ok(c)
    }

    /// Registers that do not start at zero.
    fn power_on(&mut self) {
        match self.header.mapper {
            1 => self.regs[0] = 0x0c,
            4 | 118 | 119 => self.regs[..8].copy_from_slice(&[0, 2, 4, 5, 6, 7, 0, 1]),
            // Fixed banks follow the last one, so these count from the end.
            65 => self.regs[..3].copy_from_slice(&[0, 1, 0xfe]),
            // Pattern banks in order, for programs that set only some.
            18 | 19 | 21..=26 | 32 | 69 | 85 => {
                for n in 0..8 {
                    self.regs[8 + n] = n as u8;
                }
            }
            _ => {}
        }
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
    /// 1K pattern banks from `regs[8..]`.
    fn map_chr_each(&mut self, shift: u8) {
        for n in 0..8 {
            self.map_chr(n, 0x400, (self.regs[8 + n] >> shift) as usize);
        }
    }

    /// The banks of the MMC3 and the Namco chips it grew from.
    fn map_mmc3(&mut self, flip_prg: bool, flip_chr: bool) {
        let r: [usize; 8] = std::array::from_fn(|n| self.regs[n] as usize);
        let end = self.prg.len() / 0x2000 - 1;
        let (a, b) = if flip_prg { (end - 1, r[6]) } else { (r[6], end - 1) };
        self.map_prg(0, 0x2000, a);
        self.map_prg(1, 0x2000, r[7]);
        self.map_prg(2, 0x2000, b);
        self.map_prg(3, 0x2000, end);
        let flip = if flip_chr { 4 } else { 0 };
        self.map_chr(flip, 0x800, r[0] >> 1);
        self.map_chr(2 ^ flip, 0x800, r[1] >> 1);
        for n in 0..4 {
            self.map_chr((4 ^ flip) + n, 0x400, r[2 + n]);
        }
    }

    /// Derive the memory map from the registers.
    fn update(&mut self) {
        let r = self.regs.map(usize::from);
        let prg_len = self.prg.len();
        let last = |size: usize| (prg_len / size).saturating_sub(1);
        let (last16, end) = (last(0x4000), last(0x2000));
        let flip_prg = self.select & 0x40 != 0;
        let flip_chr = self.select & 0x80 != 0;
        match self.header.mapper {
            5 => {
                if let Some(m) = &self.mmc5 {
                    self.prg_map = m.prg_map(prg_len);
                    self.chr_map = m.chr_map(false, self.chr.len());
                    self.background = m.chr_map(m.tall, self.chr.len());
                    self.mirroring = Mirroring::Pages(m.pages());
                }
            }
            // Bandai FCG. Registers 0: PRG, 1: mirroring, 8-15: CHR.
            16 | 159 => {
                self.map_prg(0, 0x4000, r[0] & 15);
                self.map_prg(2, 0x4000, last16);
                self.map_chr_each(0);
                self.mirroring = mirroring(self.regs[1]);
            }
            0 | 3 => {
                self.map_prg(0, 0x4000, 0);
                self.map_prg(2, 0x4000, last16);
                self.map_chr(0, 0x2000, r[0]);
            }
            1 => {
                // Boards with 512K use a CHR line to select the half.
                let outer = if prg_len > 0x4_0000 { r[1] & 0x10 } else { 0 };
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
            4 => self.map_mmc3(flip_prg, flip_chr),
            // The top bit of each pattern bank says which page of video memory
            // the table next to it uses.
            118 => {
                self.map_mmc3(flip_prg, flip_chr);
                let page = |n: usize| self.regs[n] >> 7;
                let pages = if flip_chr {
                    [page(2), page(3), page(4), page(5)]
                } else {
                    [page(0), page(0), page(1), page(1)]
                };
                self.mirroring = Mirroring::Pages(pages);
            }
            // Bit 6 of a pattern bank selects RAM.
            119 => {
                self.map_mmc3(flip_prg, flip_chr);
                let ram = self.chr_ram;
                let flip = if flip_chr { 4 } else { 0 };
                let banks = [r[0] & !1, r[0] | 1, r[1] & !1, r[1] | 1, r[2], r[3], r[4], r[5]];
                for (n, b) in banks.into_iter().enumerate() {
                    self.chr_map[n ^ flip] = match b & 0x40 {
                        0 => (b & 0x3f) * 0x400 % ram,
                        _ => ram + (b & 7) * 0x400,
                    };
                }
            }
            76 => {
                self.map_mmc3(false, false);
                for n in 0..4 {
                    self.map_chr(n * 2, 0x800, r[2 + n]);
                }
            }
            88 | 154 | 95 | 206 => {
                self.map_mmc3(false, false);
                if matches!(self.header.mapper, 88 | 154) {
                    for n in 0..2 {
                        self.map_chr(n * 2, 0x800, (r[n] & 0x3f) >> 1);
                    }
                    for n in 0..4 {
                        self.map_chr(4 + n, 0x400, r[2 + n] & 0x3f | 0x40);
                    }
                }
                if self.header.mapper == 154 {
                    self.mirroring = Mirroring::Single(self.select >> 6 & 1);
                }
                if self.header.mapper == 95 {
                    let (a, b) = ((r[0] >> 5 & 1) as u8, (r[1] >> 5 & 1) as u8);
                    self.mirroring = Mirroring::Pages([a, a, b, b]);
                }
            }
            7 => {
                self.map_prg(0, 0x8000, r[0] & 7);
                self.map_chr(0, 0x2000, 0);
                self.mirroring = Mirroring::Single((r[0] >> 4 & 1) as u8);
            }
            // MMC2 and MMC4. Registers: PRG, then two CHR banks for each half.
            9 | 10 => {
                if self.header.mapper == 9 {
                    self.map_prg(0, 0x2000, r[0] & 15);
                    for n in 1..4 {
                        self.map_prg(n, 0x2000, end - 3 + n);
                    }
                } else {
                    self.map_prg(0, 0x4000, r[0] & 15);
                    self.map_prg(2, 0x4000, last16);
                }
                self.map_chr(0, 0x1000, r[1 + self.latches[0]]);
                self.map_chr(4, 0x1000, r[3 + self.latches[1]]);
            }
            13 => {
                self.map_prg(0, 0x8000, 0);
                self.map_chr(0, 0x1000, 0);
                self.map_chr(4, 0x1000, r[0] & 3);
            }
            // Boards that switch 32K and 8K at once.
            11 | 66 | 79 | 86 | 87 | 101 | 113 | 140 | 146 | 240 | 241 => {
                let v = r[0];
                let (prg, chr) = match self.header.mapper {
                    11 => (v & 3, v >> 4),
                    66 => (v >> 4 & 3, v & 3),
                    79 | 146 => (v >> 3 & 1, v & 7),
                    86 => (v >> 4 & 3, v & 3 | v >> 4 & 4),
                    87 => (0, (v & 1) << 1 | (v >> 1 & 1)),
                    101 => (0, v),
                    113 => (v >> 3 & 7, v & 7 | v >> 3 & 8),
                    140 => (v >> 4 & 3, v & 15),
                    240 => (v >> 4, v & 15),
                    _ => (v, 0),
                };
                self.map_prg(0, 0x8000, prg);
                self.map_chr(0, 0x2000, chr);
                if self.header.mapper == 113 {
                    self.mirroring = if v & 0x80 != 0 { Mirroring::Vertical } else { Mirroring::Horizontal };
                }
            }
            // With more than 8K of patterns this is NINA-001, else BNROM.
            34 => {
                self.map_prg(0, 0x8000, r[0]);
                if self.header.chr_len > 0x2000 {
                    self.map_chr(0, 0x1000, r[1] & 15);
                    self.map_chr(4, 0x1000, r[2] & 15);
                } else {
                    self.map_chr(0, 0x2000, 0);
                }
            }
            // Jaleco SS88006. Registers 0-2: PRG.
            18 => {
                for n in 0..3 {
                    self.map_prg(n, 0x2000, r[n]);
                }
                self.map_prg(3, 0x2000, end);
                self.map_chr_each(0);
            }
            // Namco 163. Registers 0-2: PRG, 4-7: tables, 3: CHR RAM control.
            19 => {
                for n in 0..3 {
                    self.map_prg(n, 0x2000, r[n] & 0x3f);
                }
                self.map_prg(3, 0x2000, end);
                self.map_chr_each(0);
                let mut pages = [0; 4];
                for (n, page) in pages.iter_mut().enumerate() {
                    let v = self.regs[4 + n];
                    *page = v & 1;
                    self.tables[n] = (v < 0xe0).then(|| v as usize * 0x400 % self.chr.len());
                }
                self.mirroring = Mirroring::Pages(pages);
            }
            // Konami VRC2 and VRC4. Registers 0, 1: PRG, 2: swap; high bits
            // of the CHR banks in `latches`.
            21 | 22 | 23 | 25 => {
                let swap = self.regs[2] & 2 != 0;
                let (a, c) = if swap { (end - 1, r[0] & 31) } else { (r[0] & 31, end - 1) };
                self.map_prg(0, 0x2000, a);
                self.map_prg(1, 0x2000, r[1] & 31);
                self.map_prg(2, 0x2000, c);
                self.map_prg(3, 0x2000, end);
                for n in 0..8 {
                    let v = r[8 + n] | (self.select as usize >> n & 1) << 8;
                    self.map_chr(n, 0x400, v >> (self.header.mapper == 22) as u8);
                }
            }
            // Konami VRC6. Registers 0: 16K PRG, 1: 8K PRG.
            24 | 26 => {
                self.map_prg(0, 0x4000, r[0] & 15);
                self.map_prg(2, 0x2000, r[1] & 31);
                self.map_prg(3, 0x2000, end);
                self.map_chr_each(0);
                self.mirroring = mirroring(self.regs[2] >> 2);
            }
            // Konami VRC7.
            85 => {
                for n in 0..3 {
                    self.map_prg(n, 0x2000, r[n] & 63);
                }
                self.map_prg(3, 0x2000, end);
                self.map_chr_each(0);
                self.mirroring = mirroring(self.regs[3]);
            }
            // UNROM 512: 32K of CHR RAM, and single-screen boards.
            30 => {
                self.map_prg(0, 0x4000, r[0] & 31);
                self.map_prg(2, 0x4000, last16);
                self.map_chr(0, 0x2000, r[0] >> 5 & 3);
                if self.header.four_screen {
                    self.mirroring = Mirroring::Single((r[0] >> 7) as u8);
                }
            }
            // Irem G101. Registers 0, 1: PRG, 2: control.
            32 => {
                let swap = self.regs[2] & 2 != 0;
                let (a, c) = if swap { (end - 1, r[0] & 31) } else { (r[0] & 31, end - 1) };
                self.map_prg(0, 0x2000, a);
                self.map_prg(1, 0x2000, r[1] & 31);
                self.map_prg(2, 0x2000, c);
                self.map_prg(3, 0x2000, end);
                self.map_chr_each(0);
            }
            // Taito TC0190. Registers 0, 1: PRG, 2-7: CHR.
            33 => {
                self.map_prg(0, 0x2000, r[0] & 63);
                self.map_prg(1, 0x2000, r[1] & 63);
                self.map_prg(2, 0x2000, end - 1);
                self.map_prg(3, 0x2000, end);
                self.map_chr(0, 0x800, r[2]);
                self.map_chr(2, 0x800, r[3]);
                for n in 0..4 {
                    self.map_chr(4 + n, 0x400, r[4 + n]);
                }
            }
            // Irem H3001. Registers 0-2: PRG; a bank near the end counts back.
            65 => {
                for n in 0..3 {
                    let bank = if r[n] >= 0xfe { end - (0xff - r[n]) } else { r[n] };
                    self.map_prg(n, 0x2000, bank);
                }
                self.map_prg(3, 0x2000, end);
                self.map_chr_each(0);
            }
            // Sunsoft-3. Registers 0: PRG, 1-4: CHR.
            67 => {
                self.map_prg(0, 0x4000, r[0]);
                self.map_prg(2, 0x4000, last16);
                for n in 0..4 {
                    self.map_chr(n * 2, 0x800, r[1 + n]);
                }
            }
            // Sunsoft-4. Registers 0: PRG, 1-4: CHR, 5, 6: tables, 7: control.
            68 => {
                self.map_prg(0, 0x4000, r[0] & 15);
                self.map_prg(2, 0x4000, last16);
                for n in 0..4 {
                    self.map_chr(n * 2, 0x800, r[1 + n]);
                }
                self.mirroring = mirroring(self.regs[7]);
                let rom = self.regs[7] & 0x10 != 0;
                let pick = match self.regs[7] & 3 {
                    0 => [5, 6, 5, 6],
                    1 => [5, 5, 6, 6],
                    2 => [5; 4],
                    _ => [6; 4],
                };
                self.tables = pick.map(|n| rom.then(|| (r[n] | 0x80) * 0x400 % self.chr.len()));
            }
            // Sunsoft FME-7. Registers 0-2: PRG, 3: $6000, 4: mirroring.
            69 => {
                for n in 0..3 {
                    self.map_prg(n, 0x2000, r[n] & 63);
                }
                self.map_prg(3, 0x2000, end);
                self.prg_low = (self.regs[3] & 0x40 == 0).then(|| (r[3] & 63) * 0x2000 % prg_len);
                self.map_chr_each(0);
                self.mirroring = mirroring(self.regs[4]);
            }
            // Discrete boards with 16K of PRG and 8K of CHR in one register.
            70 | 152 => {
                let prg = if self.header.mapper == 152 { r[0] >> 4 & 7 } else { r[0] >> 4 };
                self.map_prg(0, 0x4000, prg);
                self.map_prg(2, 0x4000, last16);
                self.map_chr(0, 0x2000, r[0] & 15);
                if self.header.mapper == 152 {
                    self.mirroring = Mirroring::Single((r[0] >> 7) as u8);
                }
            }
            // Konami VRC3.
            73 => {
                self.map_prg(0, 0x4000, r[0] & 7);
                self.map_prg(2, 0x4000, last16);
                self.map_chr(0, 0x2000, 0);
            }
            // Konami VRC1. Registers 0-2: PRG, 3: control, 4, 5: CHR.
            75 => {
                for n in 0..3 {
                    self.map_prg(n, 0x2000, r[n] & 15);
                }
                self.map_prg(3, 0x2000, end);
                self.map_chr(0, 0x1000, r[4] & 15 | (r[3] & 2) << 3);
                self.map_chr(4, 0x1000, r[5] & 15 | (r[3] & 4) << 2);
                self.mirroring = if r[3] & 1 == 0 { Mirroring::Vertical } else { Mirroring::Horizontal };
            }
            78 => {
                self.map_prg(0, 0x4000, r[0] & 7);
                self.map_prg(2, 0x4000, last16);
                self.map_chr(0, 0x2000, r[0] >> 4);
                let bit = r[0] >> 3 & 1;
                // Dumps of Holy Diver are marked as having four screens.
                self.mirroring = match (self.header.four_screen, bit) {
                    (true, 0) => Mirroring::Horizontal,
                    (true, _) => Mirroring::Vertical,
                    (false, n) => Mirroring::Single(n as u8),
                };
            }
            // Taito X1-005. Registers 0-2: PRG, 8-13: CHR.
            80 => {
                for n in 0..3 {
                    self.map_prg(n, 0x2000, r[n]);
                }
                self.map_prg(3, 0x2000, end);
                self.map_chr(0, 0x800, r[8] >> 1);
                self.map_chr(2, 0x800, r[9] >> 1);
                for n in 0..4 {
                    self.map_chr(4 + n, 0x400, r[10 + n]);
                }
            }
            89 => {
                self.map_prg(0, 0x4000, r[0] >> 4 & 7);
                self.map_prg(2, 0x4000, last16);
                self.map_chr(0, 0x2000, r[0] & 7 | r[0] >> 4 & 8);
                self.mirroring = Mirroring::Single((r[0] >> 3 & 1) as u8);
            }
            93 | 94 => {
                let prg = if self.header.mapper == 93 { r[0] >> 4 & 7 } else { r[0] >> 2 & 15 };
                self.map_prg(0, 0x4000, prg);
                self.map_prg(2, 0x4000, last16);
                self.map_chr(0, 0x2000, 0);
            }
            184 => {
                self.map_prg(0, 0x8000, 0);
                self.map_chr(0, 0x1000, r[0] & 7);
                self.map_chr(4, 0x1000, r[0] >> 4 & 7 | 4);
            }
            // Camerica Quattro. Registers 0: block, 1: page.
            232 => {
                let block = r[0] >> 3 & 3;
                self.map_prg(0, 0x4000, block * 4 + (r[1] & 3));
                self.map_prg(2, 0x4000, block * 4 + 3);
                self.map_chr(0, 0x2000, 0);
            }
            // UxROM and its relatives.
            _ => {
                self.map_prg(0, 0x4000, r[0]);
                self.map_prg(2, 0x4000, last16);
                self.map_chr(0, 0x2000, 0);
            }
        }
    }

    /// A write to $8000 and up.
    pub fn write_register(&mut self, a: u16, v: u8) {
        let low = |r: u8| r & 0xf0 | v & 0x0f;
        let high = |r: u8| r & 0x0f | v << 4;
        match self.header.mapper {
            0 => return,
            5 => {
                // RAM can be mapped up here.
                let at = self.prg_offset(a);
                if at & IN_RAM != 0 && self.mmc5.as_ref().is_some_and(|m| m.ram_writable()) {
                    self.ram[at & !IN_RAM] = v;
                    self.ram_written = true;
                }
                return;
            }
            16 | 159 => return self.write_bandai(a, v),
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
            4 | 118 | 119 => match a & 0xe001 {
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
            76 | 88 | 95 | 154 | 206 => {
                if self.header.mapper == 154 {
                    self.select = self.select & !0x40 | v & 0x40;
                }
                match a & 0xe001 {
                    0x8000 => self.select = self.select & 0x40 | v & 7,
                    0x8001 => self.regs[(self.select & 7) as usize] = v & 0x3f,
                    _ => {}
                }
            }
            9 | 10 => match a >> 12 {
                0xa => self.regs[0] = v,
                n @ 0xb..=0xe => self.regs[n as usize - 0xa] = v & 31,
                0xf => self.mirroring = mirroring(v & 1),
                _ => {}
            },
            18 => {
                let (group, n) = (a >> 12, (a & 3) as usize);
                let nibble = |r: u8| if n & 1 == 0 { low(r) } else { high(r) };
                match group {
                    8 if n < 2 => self.regs[0] = nibble(self.regs[0]),
                    8 => self.regs[1] = nibble(self.regs[1]),
                    9 if n < 2 => self.regs[2] = nibble(self.regs[2]),
                    0xa..=0xd => {
                        let at = 8 + (group as usize - 0xa) * 2 + n / 2;
                        self.regs[at] = nibble(self.regs[at]);
                    }
                    0xe => {
                        let shift = n * 4;
                        self.timer.latch = self.timer.latch & !(0xf << shift) | (v as u16 & 0xf) << shift;
                    }
                    0xf => match n {
                        0 => {
                            self.timer.counter = self.timer.latch;
                            self.irq = false;
                        }
                        1 => {
                            self.timer.enabled = v & 1 != 0;
                            self.timer.mask = match v {
                                v if v & 8 != 0 => 0x000f,
                                v if v & 4 != 0 => 0x00ff,
                                v if v & 2 != 0 => 0x0fff,
                                _ => 0xffff,
                            };
                            self.irq = false;
                        }
                        2 => self.mirroring = [mirroring(1), mirroring(0), mirroring(2), mirroring(3)][v as usize & 3],
                        _ => {}
                    },
                    _ => {}
                }
            }
            19 => match a >> 11 {
                n @ 0x10..=0x17 => self.regs[8 + n as usize - 0x10] = v,
                n @ 0x18..=0x1b => self.regs[4 + n as usize - 0x18] = v,
                n @ 0x1c..=0x1e => self.regs[n as usize - 0x1c] = v,
                _ => {}
            },
            21 | 22 | 23 | 25 => {
                // Boards differ in which address lines select the register.
                let line = |n: u16| a >> n & 1;
                let (b0, b1) = match self.header.mapper {
                    21 => (line(1) | line(6), line(2) | line(7)),
                    22 => (line(1), line(0)),
                    23 => (line(0) | line(2), line(1) | line(3)),
                    _ => (line(1) | line(3), line(0) | line(2)),
                };
                let n = (b0 | b1 << 1) as usize;
                match a >> 12 {
                    8 => self.regs[0] = v,
                    9 if n < 2 => self.mirroring = mirroring(v),
                    9 => self.regs[2] = v,
                    0xa => self.regs[1] = v,
                    group @ 0xb..=0xe => {
                        let bank = (group as usize - 0xb) * 2 + n / 2;
                        if n & 1 == 0 {
                            self.regs[8 + bank] = low(self.regs[8 + bank]);
                        } else {
                            self.regs[8 + bank] = high(self.regs[8 + bank]);
                            self.select = self.select & !(1 << bank) | (v >> 4 & 1) << bank;
                        }
                    }
                    0xf if self.header.mapper != 22 => match n {
                        0 => self.timer.latch = self.timer.latch & 0xf0 | v as u16 & 15,
                        1 => self.timer.latch = self.timer.latch & 0x0f | (v as u16 & 15) << 4,
                        2 => self.vrc_control(v),
                        _ => self.vrc_acknowledge(),
                    },
                    _ => {}
                }
            }
            24 | 26 => {
                let mut n = (a & 3) as usize;
                if self.header.mapper == 26 {
                    n = n >> 1 | (n & 1) << 1;
                }
                match a >> 12 {
                    8 => self.regs[0] = v,
                    0xb if n == 3 => self.regs[2] = v,
                    0xc => self.regs[1] = v,
                    group @ (0xd | 0xe) => self.regs[8 + (group as usize - 0xd) * 4 + n] = v,
                    0xf => match n {
                        0 => self.timer.latch = v as u16,
                        1 => self.vrc_control(v),
                        2 => self.vrc_acknowledge(),
                        _ => {}
                    },
                    _ => {}
                }
            }
            85 => {
                // $9010 and $9030 are the sound chip.
                let second = (a & 0x18 != 0) as usize;
                match a >> 12 {
                    8 => self.regs[second] = v,
                    9 if a & 0x20 == 0 && second == 0 => self.regs[2] = v,
                    group @ 0xa..=0xd => self.regs[8 + (group as usize - 0xa) * 2 + second] = v,
                    0xe if second == 0 => self.regs[3] = v,
                    0xe => self.timer.latch = v as u16,
                    0xf if second == 0 => self.vrc_control(v),
                    0xf => self.vrc_acknowledge(),
                    _ => {}
                }
            }
            32 => match a >> 12 {
                8 => self.regs[0] = v,
                9 => {
                    self.regs[2] = v;
                    self.mirroring = mirroring(v & 1);
                }
                0xa => self.regs[1] = v,
                0xb => self.regs[8 + (a & 7) as usize] = v,
                _ => {}
            },
            33 => match a & 0xa003 {
                0x8000 => {
                    self.regs[0] = v;
                    self.mirroring = mirroring(v >> 6 & 1);
                }
                n @ 0x8001..=0x8003 => self.regs[(n & 3) as usize] = v,
                n => self.regs[4 + (n & 3) as usize] = v,
            },
            34 if self.header.chr_len > 0x2000 => return,
            65 => match a {
                0x8000 => self.regs[0] = v,
                0x9001 => self.mirroring = mirroring(v >> 7),
                0x9003 => {
                    self.timer.enabled = v & 0x80 != 0;
                    self.irq = false;
                }
                0x9004 => {
                    self.timer.counter = self.timer.latch;
                    self.irq = false;
                }
                0x9005 => self.timer.latch = self.timer.latch & 0xff | (v as u16) << 8,
                0x9006 => self.timer.latch = self.timer.latch & 0xff00 | v as u16,
                0xa000 => self.regs[1] = v,
                0xb000..=0xb007 => self.regs[8 + (a & 7) as usize] = v,
                0xc000 => self.regs[2] = v,
                _ => {}
            },
            67 => match a & 0xf800 {
                n @ (0x8800 | 0x9800 | 0xa800 | 0xb800) => self.regs[1 + ((n >> 12) - 8) as usize] = v,
                // The high byte first; `shift` remembers which is next.
                0xc800 => {
                    let second = self.shift == 0;
                    self.timer.counter = if second {
                        self.timer.counter & 0xff00 | v as u16
                    } else {
                        self.timer.counter & 0x00ff | (v as u16) << 8
                    };
                    self.shift = if second { 0x10 } else { 0 };
                }
                0xd800 => {
                    self.timer.enabled = v & 0x10 != 0;
                    self.shift = 0x10;
                }
                0xe800 => self.mirroring = mirroring(v),
                0xf800 => self.regs[0] = v,
                _ => self.irq = false,
            },
            68 => match a >> 12 {
                n @ 8..=0xb => self.regs[1 + n as usize - 8] = v,
                0xc => self.regs[5] = v,
                0xd => self.regs[6] = v,
                0xe => self.regs[7] = v,
                _ => self.regs[0] = v,
            },
            69 => match a >> 13 {
                4 => self.select = v & 15,
                5 => match self.select {
                    n @ 0..=7 => self.regs[8 + n as usize] = v,
                    8 => self.regs[3] = v,
                    n @ 9..=11 => self.regs[n as usize - 9] = v,
                    12 => self.regs[4] = v,
                    13 => {
                        self.timer.enabled = v & 0x80 != 0;
                        // Whether it raises interrupts.
                        self.timer.again = v & 1 != 0;
                        self.irq = false;
                    }
                    14 => self.timer.counter = self.timer.counter & 0xff00 | v as u16,
                    _ => self.timer.counter = self.timer.counter & 0x00ff | (v as u16) << 8,
                },
                // $C000 and $E000 are the sound chip.
                _ => return,
            },
            73 => match a >> 12 {
                n @ 8..=0xb => {
                    let shift = (n - 8) * 4;
                    self.timer.latch = self.timer.latch & !(0xf << shift) | (v as u16 & 0xf) << shift;
                }
                0xc => {
                    self.timer.again = v & 1 != 0;
                    self.timer.enabled = v & 2 != 0;
                    self.timer.mask = if v & 4 != 0 { 0x00ff } else { 0xffff };
                    if self.timer.enabled {
                        self.timer.counter = self.timer.latch;
                    }
                    self.irq = false;
                }
                0xd => self.vrc_acknowledge(),
                0xf => self.regs[0] = v,
                _ => {}
            },
            75 => match a >> 12 {
                8 => self.regs[0] = v,
                9 => self.regs[3] = v,
                0xa => self.regs[1] = v,
                0xc => self.regs[2] = v,
                0xe => self.regs[4] = v,
                0xf => self.regs[5] = v,
                _ => {}
            },
            // Writes above $8000 do nothing on these.
            13 if a < 0x8000 => return,
            71 if a < 0xc000 => {
                if a & 0xf000 == 0x9000 {
                    self.mirroring = Mirroring::Single(v >> 4 & 1);
                }
                return;
            }
            79 | 80 | 86 | 87 | 101 | 113 | 140 | 146 | 184 | 240 => return,
            232 => self.regs[(a >= 0xc000) as usize] = v,
            _ => self.regs[0] = v,
        }
        self.update();
    }

    /// The registers of the Bandai chips, at $6000 or at $8000.
    fn write_bandai(&mut self, a: u16, v: u8) {
        match a & 15 {
            n @ 0..=7 => self.regs[8 + n as usize] = v,
            8 => self.regs[0] = v,
            9 => self.regs[1] = v,
            10 => {
                // The later chip loads the counter here.
                if a >= 0x8000 {
                    self.timer.counter = self.timer.latch;
                }
                self.timer.enabled = v & 1 != 0;
                self.irq = self.timer.enabled && self.timer.counter == 0;
            }
            11 | 12 => {
                let at = if a >= 0x8000 { &mut self.timer.latch } else { &mut self.timer.counter };
                *at = if a & 15 == 11 { *at & 0xff00 | v as u16 } else { *at & 0x00ff | (v as u16) << 8 };
            }
            13 => {
                if let Some(e) = &mut self.eeprom {
                    // With bit 7 set the program is listening.
                    let data = v & 0x80 != 0 || v & 0x40 != 0;
                    self.ram_written |= e.set(v & 0x20 != 0, data, &mut self.ram);
                }
            }
            _ => {}
        }
        self.update();
    }

    fn vrc_control(&mut self, v: u8) {
        self.timer.again = v & 1 != 0;
        self.timer.enabled = v & 2 != 0;
        self.timer.cycles = v & 4 != 0;
        if self.timer.enabled {
            self.timer.counter = self.timer.latch;
            self.timer.scaler = 341;
        }
        self.irq = false;
    }

    fn vrc_acknowledge(&mut self) {
        self.timer.enabled = self.timer.again;
        self.irq = false;
    }

    /// A write to $4020..$8000.
    pub fn write_low(&mut self, a: u16, v: u8) {
        match (self.header.mapper, a) {
            (5, 0x5000..=0x5fff) => {
                if let Some(m) = &mut self.mmc5 {
                    m.write(a, v);
                    self.irq = m.irq();
                }
            }
            (5, 0x6000..=0x7fff) => {
                if let Some(m) = self.mmc5.as_ref().filter(|m| m.ram_writable()) {
                    self.ram[m.ram_at() + (a as usize & 0x1fff)] = v;
                    self.ram_written = true;
                }
                return;
            }
            (16 | 159, 0x6000..=0x7fff) => return self.write_bandai(a, v),
            (19, 0x5000..=0x57ff) => {
                self.timer.counter = self.timer.counter & 0x7f00 | v as u16;
                self.irq = false;
            }
            (19, 0x5800..=0x5fff) => {
                self.timer.counter = self.timer.counter & 0x00ff | (v as u16 & 0x7f) << 8;
                self.timer.enabled = v & 0x80 != 0;
                self.irq = false;
            }
            (34, 0x7ffd..=0x7fff) if self.header.chr_len > 0x2000 => {
                self.regs[(a - 0x7ffd) as usize] = v;
                self.ram[a as usize & 0x1fff] = v;
            }
            (79 | 113 | 146, _) if a & 0xe100 == 0x4100 => self.regs[0] = v,
            (240, 0x4020..=0x5fff) => self.regs[0] = v,
            (86, 0x6000..=0x6fff) | (87 | 101 | 140 | 184, 0x6000..=0x7fff) => self.regs[0] = v,
            (80, 0x7ef0..=0x7eff) => match a & 15 {
                n @ 0..=5 => self.regs[8 + n as usize] = v,
                6 | 7 => self.mirroring = mirroring(!v & 1),
                n @ 10..=15 => self.regs[(n as usize - 10) / 2] = v,
                _ => return,
            },
            (_, 0x6000..=0x7fff) => {
                // FME-7 can show ROM here, or RAM that is turned off.
                if self.header.mapper != 69 || self.regs[3] & 0xc0 == 0xc0 || self.regs[3] == 0 {
                    self.ram[a as usize & 0x1fff] = v;
                    self.ram_written = true;
                }
                return;
            }
            _ => return,
        }
        self.update();
    }

    /// A read from $4020..$8000, if anything answers.
    pub fn read_low(&self, a: u16) -> Option<u8> {
        match (self.header.mapper, a) {
            (19, 0x5000..=0x57ff) => Some(self.timer.counter as u8),
            (19, 0x5800..=0x5fff) => Some((self.timer.counter >> 8) as u8 | (self.timer.enabled as u8) << 7),
            (5, 0x5000..=0x5fff) => self.mmc5.as_ref().and_then(|m| m.read(a)),
            (5, 0x6000..=0x7fff) => {
                self.mmc5.as_ref().map(|m| self.ram[m.ram_at() + (a as usize & 0x1fff)])
            }
            // Only the serial chip answers, on one line.
            (16 | 159, 0x6000..=0x7fff) => self.eeprom.as_ref().map(|e| (e.output as u8) << 4),
            (_, 0x6000..=0x7fff) => Some(match self.prg_low {
                Some(at) => self.prg[at + (a as usize & 0x1fff)],
                None => self.ram[a as usize & 0x1fff],
            }),
            _ => None,
        }
    }

    /// What reading does beyond giving a value.
    pub fn was_read(&mut self, a: u16) {
        if let Some(m) = &mut self.mmc5 {
            m.was_read(a);
            self.irq = m.irq();
        }
    }

    /// The program sets the size of sprites, which the MMC5 overhears.
    pub fn sprite_size(&mut self, tall: bool) {
        if let Some(m) = &mut self.mmc5 {
            if m.tall != tall {
                m.tall = tall;
                self.update();
            }
        }
    }

    /// The MMC5 follows the lines being drawn.
    pub fn scanline(&mut self, line: Option<u16>) {
        if let Some(m) = &mut self.mmc5 {
            m.line(line);
            self.irq = m.irq();
        }
    }

    pub fn awaited_line(&self) -> Option<u16> {
        self.mmc5.as_ref().and_then(|m| m.awaited())
    }

    /// The two planes and the palette of a background tile, on boards that do
    /// more than switch banks.
    pub fn background(&self, v: u16, tile: u8, column: u16, line: u16) -> Option<(u8, u8, Option<u8>)> {
        let m = self.mmc5.as_ref()?;
        if let Some((at, palette)) = m.tile(v, tile, column, line) {
            let at = at % self.chr.len();
            return Some((self.chr[at], self.chr[(at + 8) % self.chr.len()], Some(palette)));
        }
        // The background may have banks of its own.
        let a = (tile as usize) << 4 | (v >> 12) as usize;
        let plane = |a: usize| self.chr[self.background[a >> 10] + (a & 0x3ff)];
        Some((plane(a), plane(a | 8), None))
    }

    /// The same as [`Cart::background`] needs: whether sprites and background
    /// use the upper half of pattern memory.
    pub fn has_background(&self) -> bool {
        self.mmc5.is_some()
    }

    /// Let the interrupt counter catch up with the CPU.
    pub fn clock(&mut self, now: u64) {
        let kind = counting(self.header.mapper);
        let passed = now.saturating_sub(self.cycle);
        self.cycle = self.cycle.max(now);
        if kind == Counting::Never {
            return;
        }
        let t = &mut self.timer;
        for _ in 0..passed {
            if !t.enabled {
                break;
            }
            match kind {
                Counting::Vrc => {
                    if !t.cycles {
                        t.scaler -= 3;
                        if t.scaler > 0 {
                            continue;
                        }
                        t.scaler += 341;
                    }
                    if t.counter >= 0xff {
                        t.counter = t.latch;
                        self.irq = true;
                    } else {
                        t.counter += 1;
                    }
                }
                Counting::Up => {
                    if t.counter & t.mask == t.mask {
                        t.counter = t.counter & !t.mask | t.latch & t.mask;
                        self.irq = true;
                    } else {
                        t.counter += 1;
                    }
                }
                Counting::Down => {
                    let wraps = t.counter & t.mask == 0;
                    t.counter = t.counter & !t.mask | t.counter.wrapping_sub(1) & t.mask;
                    if wraps && (self.header.mapper != 69 || t.again) {
                        self.irq = true;
                    }
                    // Sunsoft-3 stops there.
                    if wraps && self.header.mapper == 67 {
                        t.enabled = false;
                    }
                }
                Counting::ToZero => {
                    if t.counter > 0 {
                        t.counter -= 1;
                        self.irq |= t.counter == 0;
                    } else {
                        break;
                    }
                }
                Counting::Namco => {
                    if t.counter < 0x7fff {
                        t.counter += 1;
                        self.irq |= t.counter == 0x7fff;
                    } else {
                        break;
                    }
                }
                Counting::Never => break,
            }
        }
    }

    /// The cycle at which the counter next raises an interrupt.
    pub fn next_irq(&self) -> u64 {
        let t = &self.timer;
        if !t.enabled || self.irq {
            return u64::MAX;
        }
        let left = match counting(self.header.mapper) {
            Counting::Never => return u64::MAX,
            Counting::Vrc => {
                let steps = 0x100 - t.counter.min(0xff) as u64;
                match t.cycles {
                    true => steps,
                    false => (t.scaler as u64 + 341 * (steps - 1)).div_ceil(3),
                }
            }
            Counting::Up => (t.mask - (t.counter & t.mask)) as u64 + 1,
            Counting::Down if self.header.mapper == 69 && !t.again => return u64::MAX,
            Counting::Down => (t.counter & t.mask) as u64 + 1,
            Counting::ToZero if t.counter == 0 => return u64::MAX,
            Counting::ToZero => t.counter as u64,
            Counting::Namco if t.counter >= 0x7fff => return u64::MAX,
            Counting::Namco => 0x7fff - t.counter as u64,
        };
        self.cycle + left
    }

    /// The picture processor has read pattern memory, which MMC2 and MMC4
    /// watch for two special tiles.
    pub fn fetched(&mut self, a: u16) {
        if !matches!(self.header.mapper, 9 | 10) || !matches!(a & 0x0fc8, 0x0fc8) {
            return;
        }
        let half = (a >> 12 & 1) as usize;
        // MMC2 looks at one address only in the lower half.
        if self.header.mapper == 9 && half == 0 && a & 7 != 0 {
            return;
        }
        let latch = match a & 0x0ff8 {
            0x0fd8 => 0,
            0x0fe8 => 1,
            _ => return,
        };
        if self.latches[half] != latch {
            self.latches[half] = latch;
            self.update();
        }
    }

    /// Once per scanline while rendering.
    pub fn clock_line(&mut self) {
        if !matches!(self.header.mapper, 4 | 118 | 119) {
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
        let at = self.prg_offset(a);
        if at & IN_RAM != 0 {
            self.ram[at & !IN_RAM]
        } else {
            self.prg[at]
        }
    }

    /// Image address of a CPU address in ROM.
    pub fn resolve(&self, a: u16) -> u32 {
        let a = if self.prg.len() <= 0x4000 { a | 0x4000 } else { a };
        let at = self.prg_offset(a);
        // No lifted code is in RAM.
        let bank = if at & IN_RAM != 0 { 0x7fff } else { at / self.unit };
        (bank as u32) << 16 | a as u32
    }

    fn chr_offset(&self, a: u16) -> usize {
        self.chr_map[a as usize >> 10] + (a as usize & 0x3ff)
    }
    pub fn chr(&self, a: u16) -> u8 {
        self.chr[self.chr_offset(a)]
    }
    pub fn write_chr(&mut self, a: u16, v: u8) {
        let at = self.chr_offset(a);
        if at >= self.chr_ram {
            self.chr[at] = v;
        }
    }

    /// The byte of a name table, if the board shows ROM there.
    pub fn table_rom(&self, a: u16) -> Option<u8> {
        if let Some(m) = &self.mmc5 {
            return m.table_read(a);
        }
        self.tables[a as usize >> 10 & 3].map(|at| self.chr[at + (a as usize & 0x3ff)])
    }

    /// Writes to a name table. False if video memory is to take it.
    pub fn write_table(&mut self, a: u16, v: u8) -> bool {
        match &mut self.mmc5 {
            Some(m) => m.table_write(a, v),
            None => self.tables[a as usize >> 10 & 3].is_some(),
        }
    }

    pub fn nametable(&self, a: u16) -> usize {
        let (table, at) = (a as usize >> 10 & 3, a as usize & 0x3ff);
        let page = match self.mirroring {
            Mirroring::Vertical => table & 1,
            Mirroring::Horizontal => table >> 1,
            Mirroring::Single(n) => n as usize,
            Mirroring::FourScreen => table,
            Mirroring::Pages(p) => p[table] as usize,
        };
        page << 10 | at
    }

    pub fn battery(&self) -> bool {
        self.header.battery || self.eeprom.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lift_core::BinaryFormat;
    use lift_nes::{NesRom, MAPPERS};

    /// A cartridge whose every 8K of program and 1K of patterns starts with
    /// its number.
    fn cart(mapper: u16) -> Cart {
        let mut b = b"NES\x1a".to_vec();
        // Boards without banks hold 32K at most.
        let size = if matches!(mapper, 0 | 3) { 2 } else { 8 };
        b.extend([size, 16, (mapper << 4) as u8, mapper as u8 & 0xf0]);
        b.resize(16, 0);
        let mut prg = vec![0; size as usize * 0x4000];
        for (n, bank) in prg.chunks_mut(0x2000).enumerate() {
            bank[0] = n as u8;
        }
        let mut chr = vec![0; 0x2_0000];
        for (n, bank) in chr.chunks_mut(0x400).enumerate() {
            bank[0] = n as u8;
        }
        b.extend(prg);
        b.extend(chr);
        let image = NesRom.load(&b).unwrap();
        let data: Vec<(u64, &[u8])> = image.segments.iter().map(|s| (s.addr, &s.bytes[..])).collect();
        Cart::new(&data, None).unwrap()
    }

    fn banks(c: &Cart) -> [u8; 4] {
        [0x8000, 0xa000, 0xc000, 0xe000].map(|a| c.prg(a))
    }

    /// Every board starts with ROM at the reset vector and maps it.
    #[test]
    fn every_board_powers_on() {
        for mapper in MAPPERS {
            let mut c = cart(mapper);
            for n in 0..4u16 {
                let a = 0x8000 + n * 0x2000;
                assert_eq!(c.resolve(a) & 0xffff, a as u32, "mapper {mapper}");
            }
            for a in (0x8000..=0xffffu16).step_by(0x3ff) {
                c.write_register(a, 0xff);
                c.write_register(a, 0x05);
            }
            for a in (0x4020..=0x7fffu16).step_by(0x0f) {
                c.write_low(a, 0xa5);
            }
            c.clock(100_000);
            c.fetched(0x0fd8);
            for a in 0..8 {
                c.chr(a * 0x400);
            }
        }
    }

    #[test]
    fn switched_and_fixed_banks() {
        let mut c = cart(23);
        c.write_register(0x8000, 3);
        c.write_register(0xa000, 4);
        assert_eq!(banks(&c), [3, 4, 14, 15]);
        c.write_register(0x9002, 2);
        assert_eq!(banks(&c), [14, 4, 3, 15]);
        c.write_register(0xb000, 0x5);
        c.write_register(0xb001, 0x2);
        assert_eq!(c.chr(0), 0x25);

        let mut c = cart(69);
        for (command, v) in [(9, 5), (8, 2), (0, 9)] {
            c.write_register(0x8000, command);
            c.write_register(0xa000, v);
        }
        assert_eq!((c.prg(0x8000), c.read_low(0x6000), c.chr(0)), (5, Some(2), 9));

        let mut c = cart(232);
        c.write_register(0x8000, 0x08);
        c.write_register(0xc000, 1);
        assert_eq!((c.prg(0x8000), c.prg(0xc000)), (10, 14));
    }

    #[test]
    fn mmc5_and_bandai() {
        let mut c = cart(5);
        assert_eq!(c.prg(0xe000), 15, "the last bank at power-on");
        for (a, v) in [(0x5114, 0x83), (0x5115, 0x84), (0x5116, 0x00), (0x5102, 2), (0x5103, 1)] {
            c.write_low(a, v);
        }
        assert_eq!((c.prg(0x8000), c.prg(0xa000)), (3, 4));
        c.write_register(0xc000, 77);
        assert_eq!(c.prg(0xc000), 77, "RAM in a ROM window");
        assert_eq!(c.resolve(0xc000) >> 16, 0x7fff);
        c.write_low(0x5205, 20);
        c.write_low(0x5206, 30);
        assert_eq!((c.read_low(0x5205), c.read_low(0x5206)), (Some(0x58), Some(2)));
        c.write_low(0x5105, 0xf0);
        c.write_low(0x5106, 9);
        assert_eq!(c.table_rom(0x2800), Some(9), "fill mode");
        c.write_low(0x5203, 100);
        c.write_low(0x5204, 0x80);
        c.scanline(Some(99));
        assert!(!c.irq);
        c.scanline(Some(100));
        assert!(c.irq);
        c.was_read(0x5204);
        assert!(!c.irq);

        let mut c = cart(16);
        c.write_register(0x8008, 2);
        assert_eq!(c.prg(0x8000), 4);
        c.write_register(0x800b, 50);
        c.write_register(0x800a, 1);
        assert_eq!(c.next_irq(), 50);
        c.clock(50);
        assert!(c.irq);
    }

    #[test]
    fn latches_follow_the_tiles() {
        let mut c = cart(9);
        c.write_register(0xb000, 4);
        c.write_register(0xc000, 8);
        assert_eq!(c.chr(0), 32);
        c.fetched(0x0fd8);
        assert_eq!(c.chr(0), 16);
        c.fetched(0x0fe8);
        assert_eq!(c.chr(0), 32);
    }

    #[test]
    fn timers_fire_when_they_say() {
        // Konami, counting cycles; Sunsoft, counting down; Namco, up.
        for (mapper, setup) in [
            (23, &[(0xf000, 0x0), (0xf001, 0xf), (0xf002, 0x6)][..]),
            (69, &[(0x8000, 14), (0xa000, 16), (0x8000, 13), (0xa000, 0x81)][..]),
            (19, &[(0x5000, 0xf0), (0x5800, 0xff)][..]),
        ] {
            let mut c = cart(mapper);
            for &(a, v) in setup {
                if a < 0x8000 {
                    c.write_low(a, v);
                } else {
                    c.write_register(a, v);
                }
            }
            let at = c.next_irq();
            c.clock(at - 1);
            assert!(!c.irq, "mapper {mapper} early");
            c.clock(at);
            assert!(c.irq, "mapper {mapper} late");
        }
    }
}
