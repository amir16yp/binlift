//! The registers and memory of the MMC5.

/// Set in an offset of the program map that points into RAM.
pub const IN_RAM: usize = 1 << 30;

pub struct Mmc5 {
    prg_mode: u8,
    chr_mode: u8,
    protect: [u8; 2],
    ex_mode: u8,
    /// Two bits for each name table.
    tables: u8,
    fill: u8,
    fill_colour: u8,
    ram_bank: u8,
    /// $5114-$5117.
    prg: [u8; 4],
    /// $5120-$512B, with the bits of $5130 above them.
    chr: [u16; 12],
    chr_high: u8,
    split: u8,
    split_scroll: u8,
    split_bank: u8,
    target: u8,
    enabled: bool,
    pending: bool,
    in_frame: bool,
    factors: [u8; 2],
    ex: [u8; 0x400],
    /// Sprites are 8 by 16, so the background has its own banks.
    pub tall: bool,
}

impl Mmc5 {
    pub fn new() -> Mmc5 {
        Mmc5 {
            prg_mode: 3,
            chr_mode: 3,
            protect: [0; 2],
            ex_mode: 0,
            tables: 0,
            fill: 0,
            fill_colour: 0,
            ram_bank: 0,
            prg: [0xff; 4],
            chr: std::array::from_fn(|n| n as u16 & 7),
            chr_high: 0,
            split: 0,
            split_scroll: 0,
            split_bank: 0,
            target: 0,
            enabled: false,
            pending: false,
            in_frame: false,
            factors: [0xff; 2],
            ex: [0; 0x400],
            tall: false,
        }
    }

    pub fn write(&mut self, a: u16, v: u8) {
        match a {
            0x5100 => self.prg_mode = v & 3,
            0x5101 => self.chr_mode = v & 3,
            0x5102 | 0x5103 => self.protect[(a - 0x5102) as usize] = v & 3,
            0x5104 => self.ex_mode = v & 3,
            0x5105 => self.tables = v,
            0x5106 => self.fill = v,
            0x5107 => self.fill_colour = v & 3,
            0x5113 => self.ram_bank = v & 7,
            0x5114..=0x5117 => self.prg[(a - 0x5114) as usize] = v,
            0x5120..=0x512b => self.chr[(a - 0x5120) as usize] = v as u16 | (self.chr_high as u16) << 8,
            0x5130 => self.chr_high = v & 3,
            0x5200 => self.split = v,
            0x5201 => self.split_scroll = v,
            0x5202 => self.split_bank = v,
            0x5203 => self.target = v,
            0x5204 => self.enabled = v & 0x80 != 0,
            0x5205 | 0x5206 => self.factors[(a - 0x5205) as usize] = v,
            0x5c00..=0x5fff if self.ex_mode != 3 => self.ex[a as usize & 0x3ff] = v,
            _ => {}
        }
    }

    pub fn read(&self, a: u16) -> Option<u8> {
        let product = self.factors[0] as u16 * self.factors[1] as u16;
        match a {
            0x5204 => Some((self.pending as u8) << 7 | (self.in_frame as u8) << 6),
            0x5205 => Some(product as u8),
            0x5206 => Some((product >> 8) as u8),
            0x5c00..=0x5fff if self.ex_mode >= 2 => Some(self.ex[a as usize & 0x3ff]),
            _ => None,
        }
    }

    /// Reading the status acknowledges the interrupt.
    pub fn was_read(&mut self, a: u16) {
        if a == 0x5204 {
            self.pending = false;
        }
    }

    pub fn irq(&self) -> bool {
        self.pending && self.enabled
    }

    /// The line on which the interrupt is to come, if one is.
    pub fn awaited(&self) -> Option<u16> {
        (self.enabled && !self.pending && self.target > 0 && self.target < 240).then_some(self.target as u16)
    }

    /// A visible line is being rendered, or with `None` the picture is over.
    pub fn line(&mut self, line: Option<u16>) {
        self.in_frame = line.is_some();
        match line {
            Some(0) => self.pending = false,
            Some(n) if n == self.target as u16 => self.pending = true,
            _ => {}
        }
    }

    pub fn ram_writable(&self) -> bool {
        self.protect == [2, 1]
    }

    /// Where $6000 is in RAM.
    pub fn ram_at(&self) -> usize {
        self.ram_bank as usize * 0x2000
    }

    /// The 8K at $8000, $A000, $C000 and $E000, as offsets into ROM of
    /// `len` bytes, or into RAM with [`IN_RAM`].
    pub fn prg_map(&self, len: usize) -> [usize; 4] {
        // The register for each window, and the bank within its block.
        let slots: [(usize, u8, u8); 4] = match self.prg_mode {
            0 => [(3, 3, 0), (3, 3, 1), (3, 3, 2), (3, 3, 3)],
            1 => [(1, 1, 0), (1, 1, 1), (3, 1, 0), (3, 1, 1)],
            2 => [(1, 1, 0), (1, 1, 1), (2, 0, 0), (3, 0, 0)],
            _ => [(0, 0, 0), (1, 0, 0), (2, 0, 0), (3, 0, 0)],
        };
        slots.map(|(register, mask, n)| {
            let v = self.prg[register];
            let bank = (v & !mask | n) as usize;
            // The last register always selects ROM.
            if register == 3 || v & 0x80 != 0 {
                (bank & 0x7f) * 0x2000 % len
            } else {
                IN_RAM | (bank & 7) * 0x2000
            }
        })
    }

    /// The 1K pattern banks of the sprites, or of the background.
    pub fn chr_map(&self, background: bool, len: usize) -> [usize; 8] {
        // Banks of 8K, 4K, 2K or 1K, in units of their own size.
        let size = 8 >> self.chr_mode;
        std::array::from_fn(|n| {
            let last = n / size * size + size - 1;
            let register = if background { 8 + (last & 3) } else { last };
            (self.chr[register] as usize * size + n % size) * 0x400 % len
        })
    }

    /// A read of a name table that is not video memory.
    pub fn table_read(&self, a: u16) -> Option<u8> {
        let at = a as usize & 0x3ff;
        match self.tables >> (a >> 9 & 6) & 3 {
            2 => Some(if self.ex_mode < 2 { self.ex[at] } else { 0 }),
            3 if at < 0x3c0 => Some(self.fill),
            3 => Some(self.fill_colour * 0x55),
            _ => None,
        }
    }

    /// Whether the write was to a table that is not video memory.
    pub fn table_write(&mut self, a: u16, v: u8) -> bool {
        match self.tables >> (a >> 9 & 6) & 3 {
            2 if self.ex_mode < 2 => self.ex[a as usize & 0x3ff] = v,
            2 | 3 => {}
            _ => return false,
        }
        true
    }

    /// Which pages of video memory the tables use.
    pub fn pages(&self) -> [u8; 4] {
        std::array::from_fn(|n| self.tables >> (2 * n) & 1)
    }

    /// A background tile the chip supplies itself: its place in pattern ROM
    /// and its palette. `column` and `line` are on screen, `v` is the PPU's
    /// address and `tile` what the name table holds there.
    pub fn tile(&self, v: u16, tile: u8, column: u16, line: u16) -> Option<(usize, u8)> {
        let split = self.split & 0x80 != 0 && self.ex_mode < 2 && {
            let at = (self.split & 31) as u16;
            if self.split & 0x40 == 0 {
                column < at
            } else {
                column >= at
            }
        };
        if split {
            let (x, y) = (column as usize & 31, (line as usize + self.split_scroll as usize) % 240);
            let tile = self.ex[y / 8 * 32 + x] as usize;
            let colours = self.ex[0x3c0 + y / 32 * 8 + x / 4];
            let palette = colours >> ((y / 8 & 2) << 1 | (x & 2)) & 3;
            return Some((self.split_bank as usize * 0x1000 + (tile << 4) + (y & 7), palette));
        }
        // Extended attributes: a bank and a palette for every tile.
        (self.ex_mode == 1).then(|| {
            let ex = self.ex[v as usize & 0x3ff];
            let bank = (ex & 0x3f) as usize | (self.chr_high as usize) << 6;
            (bank * 0x1000 + ((tile as usize) << 4) + (v >> 12) as usize, ex >> 6)
        })
    }
}
