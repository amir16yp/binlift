//! The Super FX (GSU): a 16-bit processor on the cartridge that runs its own
//! code from the ROM and draws into the cartridge's RAM.
//!
//! Time is counted in master clocks. An instruction takes one cycle from the
//! cache, and longer from ROM or RAM, which its own reads and writes wait for
//! too. A byte of ROM is fetched ahead when `r14` changes, and a write to RAM
//! goes on while the next instructions run. The pixels that wait to be written
//! together only show in the time that takes.

pub mod native;
pub mod recompile;

const Z: u16 = 1 << 1;
const CY: u16 = 1 << 2;
const S: u16 = 1 << 3;
const OV: u16 = 1 << 4;
const GO: u16 = 1 << 5;
const IRQ: u16 = 1 << 15;

/// What the processor reaches on the cartridge.
pub struct Cart<'a> {
    pub rom: &'a [u8],
    pub ram: &'a mut [u8],
}

#[derive(Clone, PartialEq)]
pub struct Gsu {
    /// Where execution arrived, as offsets in the ROM, if asked for.
    arrivals: Option<std::collections::BTreeSet<usize>>,
    /// The byte in `pipe` is not the one before `r15`.
    branched: bool,
    /// The instruction before last jumped.
    landed: bool,
    pub r: [u16; 16],
    /// The flags; the prefixes are kept apart.
    sfr: u16,
    alt1: bool,
    alt2: bool,
    /// `WITH` came before.
    b: bool,
    source: usize,
    destination: usize,
    /// The byte already fetched, which runs next even after a jump.
    pipe: u8,
    /// Whether the instruction wrote `r15`.
    jumped: bool,
    pbr: u8,
    rombr: u8,
    rambr: u8,
    cbr: u16,
    scbr: u8,
    scmr: u8,
    cfgr: u8,
    fast: bool,
    color: u8,
    por: u8,
    /// The address last used, for `SBK`.
    last: u16,
    /// The low byte of a register the console has half written.
    latch: u8,
    cache: [u8; 512],
    /// The lines of 16 bytes that hold something, and those of them that the
    /// console wrote, which need not be what the ROM has.
    cached: u32,
    foreign: u32,
    /// Master clocks it may still run for. Less than none once an instruction
    /// took longer.
    left: i64,
    /// Until the byte `r14` points at is there, and the last write is done.
    rom_wait: u32,
    ram_wait: u32,
    /// The eight pixels being collected, by column and row, and which are set.
    pixels: (u8, u8),
    plotted: u8,
}

impl Default for Gsu {
    fn default() -> Gsu {
        Gsu {
            arrivals: None,
            branched: true,
            landed: false,
            r: [0; 16],
            sfr: 0,
            alt1: false,
            alt2: false,
            b: false,
            source: 0,
            destination: 0,
            pipe: 1,
            jumped: false,
            pbr: 0,
            rombr: 0,
            rambr: 0,
            cbr: 0,
            scbr: 0,
            scmr: 0,
            cfgr: 0,
            fast: false,
            color: 0,
            por: 0,
            last: 0,
            latch: 0,
            cache: [0; 512],
            cached: 0,
            foreign: 0,
            left: 0,
            rom_wait: 0,
            ram_wait: 0,
            pixels: (0, 0),
            plotted: 0,
        }
    }
}

/// Where the processor finds a byte of the ROM, in a ROM of `size` bytes.
fn rom_at(bank: u8, address: u16, size: usize) -> usize {
    let at = if bank < 0x40 {
        (bank as usize) << 15 | (address & 0x7fff) as usize
    } else {
        (bank as usize & 0x1f) << 16 | address as usize
    };
    at % size.max(1)
}

impl Gsu {
    pub fn watch(&mut self) {
        self.arrivals = Some(Default::default());
    }

    pub fn arrivals(&mut self) -> std::collections::BTreeSet<usize> {
        self.arrivals.take().unwrap_or_default()
    }

    pub fn running(&self) -> bool {
        self.sfr & GO != 0
    }

    /// Whether it has stopped and asks for the console's attention.
    pub fn interrupt(&self) -> bool {
        self.sfr & IRQ != 0
    }

    /// Whether the console must keep off the ROM.
    pub fn owns_rom(&self) -> bool {
        self.running() && self.scmr & 0x10 != 0
    }

    /// Whether the console must keep off the RAM.
    pub fn owns_ram(&self) -> bool {
        self.running() && self.scmr & 8 != 0
    }

    /// Master clocks of a cycle.
    fn cycle(&self) -> u32 {
        if self.fast {
            1
        } else {
            2
        }
    }

    /// Master clocks to reach a byte of ROM or RAM.
    fn access(&self) -> u32 {
        if self.fast {
            5
        } else {
            6
        }
    }

    fn spend(&mut self, clocks: u32) {
        self.left -= clocks as i64;
        self.rom_wait = self.rom_wait.saturating_sub(clocks);
        self.ram_wait = self.ram_wait.saturating_sub(clocks);
    }

    /// Whether the instruction that is next must wait until the console lets
    /// go of the ROM or RAM.
    fn held_up(&self) -> bool {
        let (rom, ram) = (self.scmr & 0x10 == 0, self.scmr & 8 == 0);
        if !(rom || ram) {
            return false;
        }
        let into = self.r[15].wrapping_sub(self.cbr);
        let cached = into < 512 && self.cached >> (into / 16) & 1 != 0;
        let code = !cached && if self.pbr < 0x60 { rom } else { ram };
        let prefixed = self.alt1 || self.alt2;
        let data = match self.pipe {
            0x30..=0x3b | 0x40..=0x4c | 0x90 => ram,
            0xa0..=0xaf | 0xf0..=0xff => ram && prefixed,
            0xdf => rom && !self.alt2,
            0xef => rom,
            _ => false,
        };
        code || data
    }

    /// The console reads `$3000` to `$32FF`.
    pub fn read(&mut self, a: u32) -> u8 {
        match a {
            0x3000..=0x301f => (self.r[(a as usize & 31) / 2] >> (8 * (a & 1))) as u8,
            0x3030 => self.status() as u8,
            0x3031 => {
                let v = (self.status() >> 8) as u8;
                self.sfr &= !IRQ;
                v
            }
            0x3034 => self.pbr,
            0x3036 => self.rombr,
            0x303b => 4,
            0x303c => self.rambr,
            0x303e => self.cbr as u8,
            0x303f => (self.cbr >> 8) as u8,
            0x3100..=0x32ff => self.cache[(self.cbr as usize + a as usize - 0x3100) & 511],
            _ => 0,
        }
    }

    /// The console writes.
    pub fn write(&mut self, a: u32, v: u8) {
        match a {
            0x3000..=0x301f => {
                if a & 1 == 0 {
                    self.latch = v;
                } else {
                    self.r[(a as usize & 31) / 2] = (v as u16) << 8 | self.latch as u16;
                    if a == 0x301d {
                        self.rom_wait = self.access();
                    }
                    // The high byte of the program counter starts it.
                    if a == 0x301f {
                        self.sfr |= GO;
                        self.pipe = 1;
                        self.branched = true;
                    }
                }
            }
            0x3030 => {
                let was = self.running();
                self.sfr = self.sfr & !0x7e | v as u16 & 0x7e;
                if was && !self.running() {
                    self.cbr = 0;
                    self.empty_cache();
                }
            }
            // `$3033` guards a second memory that no cartridge has.
            0x3034 => {
                self.pbr = v & 0x7f;
                self.empty_cache();
            }
            0x3037 => self.cfgr = v,
            0x3038 => self.scbr = v,
            0x3039 => self.fast = v & 1 != 0,
            0x303a => self.scmr = v,
            0x3100..=0x32ff => {
                let at = (self.cbr as usize + a as usize - 0x3100) & 511;
                self.cache[at] = v;
                self.foreign |= 1 << (at / 16);
                if at & 15 == 15 {
                    self.cached |= 1 << (at / 16);
                }
            }
            _ => {}
        }
    }

    fn status(&self) -> u16 {
        self.sfr | ((self.rom_wait != 0) as u16) << 6 | (self.alt1 as u16) << 8 | (self.alt2 as u16) << 9 | (self.b as u16) << 12
    }

    fn empty_cache(&mut self) {
        (self.cached, self.foreign) = (0, 0);
    }

    /// A byte of the program where it is stored, once that can be reached.
    fn code(&mut self, cart: &Cart, address: u16) -> u8 {
        if self.pbr >= 0x60 {
            self.spend(self.ram_wait + self.access());
            self.ram_read(cart, self.pbr, address)
        } else {
            self.spend(self.rom_wait + self.access());
            cart.rom.get(rom_at(self.pbr, address, cart.rom.len())).copied().unwrap_or(0)
        }
    }

    /// The program near the cache's base is run from the cache, which fills a
    /// line at a time.
    fn fetch(&mut self, cart: &Cart, address: u16) -> u8 {
        let into = address.wrapping_sub(self.cbr);
        if into >= 512 {
            return self.code(cart, address);
        }
        let line = 1 << (into / 16);
        if self.cached & line != 0 {
            self.spend(self.cycle());
        } else {
            for n in 0..16 {
                let at = into & !15 | n;
                self.cache[at as usize] = self.code(cart, self.cbr.wrapping_add(at));
            }
            self.cached |= line;
            self.foreign &= !line;
        }
        self.cache[into as usize]
    }

    fn ram_index(cart: &Cart, bank: u8, address: u16) -> usize {
        ((bank as usize & 1) << 16 | address as usize) % cart.ram.len().max(1)
    }

    fn ram_read(&self, cart: &Cart, bank: u8, address: u16) -> u8 {
        cart.ram.get(Self::ram_index(cart, bank, address)).copied().unwrap_or(0)
    }

    fn load8(&mut self, cart: &Cart, address: u16) -> u8 {
        self.last = address;
        self.spend(self.ram_wait + self.access());
        self.ram_read(cart, self.rambr, address)
    }

    fn load16(&mut self, cart: &Cart, address: u16) -> u16 {
        self.last = address;
        self.spend(self.ram_wait + self.access() + self.cycle());
        u16::from_le_bytes([self.ram_read(cart, self.rambr, address), self.ram_read(cart, self.rambr, address ^ 1)])
    }

    fn store8(&mut self, cart: &mut Cart, address: u16, v: u8) {
        self.last = address;
        self.spend(self.ram_wait);
        self.ram_wait = self.access();
        let at = Self::ram_index(cart, self.rambr, address);
        if let Some(b) = cart.ram.get_mut(at) {
            *b = v;
        }
    }

    fn store16(&mut self, cart: &mut Cart, address: u16, v: u16) {
        self.store8(cart, address, v as u8);
        self.store8(cart, address ^ 1, (v >> 8) as u8);
        self.last = address;
    }

    /// The byte `r14` points at.
    fn rom_byte(&mut self, cart: &Cart) -> u8 {
        self.spend(self.rom_wait);
        cart.rom.get(rom_at(self.rombr, self.r[14], cart.rom.len())).copied().unwrap_or(0)
    }

    fn set(&mut self, n: usize, v: u16) {
        self.r[n] = v;
        self.jumped |= n == 15;
        if n == 14 {
            self.rom_wait = self.access();
        }
    }

    /// Write the destination register.
    fn result(&mut self, v: u16) {
        self.set(self.destination, v);
    }

    /// Forget the prefixes: an instruction is done.
    fn done(&mut self) {
        (self.b, self.alt1, self.alt2) = (false, false, false);
        (self.source, self.destination) = (0, 0);
    }

    fn flag(&mut self, flag: u16, on: bool) {
        self.sfr = self.sfr & !flag | if on { flag } else { 0 };
    }

    fn has(&self, flag: u16) -> bool {
        self.sfr & flag != 0
    }

    fn sign_zero(&mut self, v: u16) {
        self.flag(S, v & 0x8000 != 0);
        self.flag(Z, v == 0);
    }

    /// Take the byte after the current one, as part of this instruction.
    fn operand(&mut self, cart: &Cart) -> u8 {
        let v = self.pipe;
        self.r[15] = self.r[15].wrapping_add(1);
        self.pipe = self.fetch(cart, self.r[15]);
        v
    }

    fn operand16(&mut self, cart: &Cart) -> u16 {
        u16::from_le_bytes([self.operand(cart), self.operand(cart)])
    }

    /// Where in the ROM the byte in the pipe is from, if that is where the
    /// program counter says and the console has not put code in the cache.
    fn position(&self, size: usize) -> Option<usize> {
        let known = !self.branched && self.pbr < 0x60 && self.foreign == 0;
        known.then(|| rom_at(self.pbr, self.r[15].wrapping_sub(1), size))
    }

    pub fn step(&mut self, cart: &mut Cart) {
        let opcode = self.pipe;
        self.pipe = self.fetch(cart, self.r[15]);
        self.jumped = false;
        self.execute(opcode, cart);
        self.advance();
    }

    fn advance(&mut self) {
        if !self.jumped {
            self.r[15] = self.r[15].wrapping_add(1);
        }
        (self.landed, self.branched) = (self.branched, self.jumped);
    }

    /// [`Gsu::step`] for an instruction that is known to be `OPCODE`. Whether
    /// the code that follows it must not simply go on: the time is up, or
    /// something else is next. The byte after a jump always is next.
    #[inline(always)]
    fn step_known<const OPCODE: u8>(&mut self, cart: &mut Cart) -> bool {
        self.pipe = self.fetch(cart, self.r[15]);
        self.jumped = false;
        let jump = matches!(OPCODE, 0x05..=0x0f | 0x3c | 0x98..=0x9d) || OPCODE == 0xff && !(self.alt1 || self.alt2);
        self.execute(OPCODE, cart);
        self.advance();
        self.left <= 0 || self.jumped && !jump || !self.running()
    }

    /// Where the screen keeps the pixel at (`x`, `y`): its offset in RAM and
    /// the number of bit planes.
    fn pixel(&self, x: u8, y: u8) -> (usize, usize) {
        let (x, y) = (x as usize, y as usize);
        let height = if self.por & 0x10 != 0 { 3 } else { self.scmr >> 2 & 1 | self.scmr >> 4 & 2 };
        let column = x & 0xf8;
        let character = match height {
            0 => (column << 1) + ((y & 0xf8) >> 3),
            1 => (column << 1) + (column >> 1) + ((y & 0xf8) >> 3),
            2 => (column << 1) + column + ((y & 0xf8) >> 3),
            _ => ((y & 0x80) << 2) + ((x & 0x80) << 1) + ((y & 0x78) << 1) + ((x & 0x78) >> 3),
        };
        let planes = 2 << (self.depth() - (self.depth() >> 1));
        (character * (planes << 3) + ((self.scbr as usize) << 10) + (y & 7) * 2, planes)
    }

    /// 0 for 4 colors, 1 and 2 for 16, 3 for 256.
    fn depth(&self) -> u8 {
        self.scmr & 3
    }

    fn plot(&mut self, cart: &mut Cart) {
        let (x, y) = (self.r[1] as u8, self.r[2] as u8);
        if self.por & 1 == 0 {
            let whole = self.depth() == 3 && self.por & 8 == 0;
            if self.color & if whole { 0xff } else { 0x0f } == 0 {
                return;
            }
        }
        let mut color = self.color;
        if self.por & 2 != 0 && self.depth() != 3 {
            if (x ^ y) & 1 != 0 {
                color >>= 4;
            }
            color &= 0x0f;
        }
        let (at, planes) = self.pixel(x, y);
        let bit = 0x80 >> (x & 7);
        if self.pixels != (x >> 3, y) {
            self.write_pixels(planes as u32);
            self.pixels = (x >> 3, y);
        }
        self.plotted |= bit;
        for plane in 0..planes {
            let i = (at + (plane / 2) * 16 + plane % 2) % cart.ram.len().max(1);
            if let Some(b) = cart.ram.get_mut(i) {
                *b = *b & !bit | if color >> plane & 1 != 0 { bit } else { 0 };
            }
        }
    }

    /// The time to write the pixels that were collected. Unless there are
    /// eight, the others have to be read first.
    fn write_pixels(&mut self, planes: u32) {
        let accesses = match self.plotted {
            0 => return,
            0xff => planes,
            _ => 2 * planes,
        };
        self.plotted = 0;
        self.spend(self.ram_wait + accesses * self.access());
    }

    fn read_pixel(&mut self, cart: &Cart) -> u16 {
        let (x, y) = (self.r[1] as u8, self.r[2] as u8);
        let (at, planes) = self.pixel(x, y);
        self.write_pixels(planes as u32);
        self.spend(planes as u32 * self.access());
        (0..planes).fold(0, |v, plane| {
            let i = (at + (plane / 2) * 16 + plane % 2) % cart.ram.len().max(1);
            let b = cart.ram.get(i).copied().unwrap_or(0);
            v | ((b >> (7 - (x & 7)) & 1) as u16) << plane
        })
    }

    /// The color a source byte gives, as the plot options have it.
    fn colored(&self, v: u8) -> u8 {
        if self.por & 4 != 0 {
            self.color & 0xf0 | v >> 4
        } else if self.por & 8 != 0 {
            self.color & 0xf0 | v & 0x0f
        } else {
            v
        }
    }

    fn add(&mut self, a: u16, b: u16, carry: u16) -> u16 {
        let wide = a as u32 + b as u32 + carry as u32;
        let v = wide as u16;
        self.flag(OV, !(a ^ b) & (b ^ v) & 0x8000 != 0);
        self.flag(CY, wide >= 0x1_0000);
        self.sign_zero(v);
        v
    }

    fn subtract(&mut self, a: u16, b: u16, borrow: u16) -> u16 {
        let wide = a as i32 - b as i32 - borrow as i32;
        let v = wide as u16;
        self.flag(OV, (a ^ b) & (a ^ v) & 0x8000 != 0);
        self.flag(CY, wide >= 0);
        self.sign_zero(v);
        v
    }

    #[inline(always)]
    fn execute(&mut self, opcode: u8, cart: &mut Cart) {
        let n = (opcode & 15) as usize;
        let sr = self.r[self.source];
        let (alt1, alt2) = (self.alt1, self.alt2);
        match opcode {
            // `STOP`
            0x00 => {
                if self.cfgr & 0x80 == 0 {
                    self.sfr |= IRQ;
                }
                self.sfr &= !GO;
                self.pipe = 1;
            }
            0x01 => {}
            // `CACHE`
            0x02 => {
                if self.cbr != self.r[15] & 0xfff0 {
                    self.cbr = self.r[15] & 0xfff0;
                    self.empty_cache();
                }
            }
            0x03 => {
                self.flag(CY, sr & 1 != 0);
                self.result(sr >> 1);
                self.sign_zero(sr >> 1);
            }
            0x04 => {
                let v = sr << 1 | self.has(CY) as u16;
                self.flag(CY, sr & 0x8000 != 0);
                self.result(v);
                self.sign_zero(v);
            }
            // Branches, which keep the prefixes.
            0x05..=0x0f => {
                let offset = self.operand(cart) as i8;
                let less = self.has(S) != self.has(OV);
                let taken = match opcode {
                    0x05 => true,
                    0x06 => !less,
                    0x07 => less,
                    0x08 => !self.has(Z),
                    0x09 => self.has(Z),
                    0x0a => !self.has(S),
                    0x0b => self.has(S),
                    0x0c => !self.has(CY),
                    0x0d => self.has(CY),
                    0x0e => !self.has(OV),
                    _ => self.has(OV),
                };
                if taken {
                    let to = self.r[15].wrapping_add(offset as u16);
                    self.set(15, to);
                }
                return;
            }
            // `TO`, or `MOVE` after `WITH`.
            0x10..=0x1f => {
                if !self.b {
                    self.destination = n;
                    return;
                }
                self.set(n, sr);
            }
            // `WITH`
            0x20..=0x2f => {
                (self.source, self.destination, self.b) = (n, n, true);
                return;
            }
            // `STW`, `STB`
            0x30..=0x3b => {
                if alt1 {
                    self.store8(cart, self.r[n], sr as u8);
                } else {
                    self.store16(cart, self.r[n], sr);
                }
            }
            // `LOOP`
            0x3c => {
                let v = self.r[12].wrapping_sub(1);
                self.r[12] = v;
                self.sign_zero(v);
                if v != 0 {
                    let to = self.r[13];
                    self.set(15, to);
                }
            }
            // The prefixes.
            0x3d..=0x3f => {
                self.b = false;
                self.alt1 |= opcode != 0x3e;
                self.alt2 |= opcode != 0x3d;
                return;
            }
            // `LDW`, `LDB`
            0x40..=0x4b => {
                let v = if alt1 { self.load8(cart, self.r[n]) as u16 } else { self.load16(cart, self.r[n]) };
                self.result(v);
            }
            // `PLOT`, `RPIX`
            0x4c => {
                if alt1 {
                    let v = self.read_pixel(cart);
                    self.result(v);
                    self.sign_zero(v);
                } else {
                    self.plot(cart);
                    self.r[1] = self.r[1].wrapping_add(1);
                }
            }
            0x4d => {
                let v = sr.rotate_right(8);
                self.result(v);
                self.sign_zero(v);
            }
            // `COLOR`, `CMODE`
            0x4e => {
                if alt1 {
                    self.por = sr as u8;
                } else {
                    self.color = self.colored(sr as u8);
                }
            }
            0x4f => {
                self.result(!sr);
                self.sign_zero(!sr);
            }
            // `ADD`, `ADC`
            0x50..=0x5f => {
                let b = if alt2 { n as u16 } else { self.r[n] };
                let carry = (alt1 && self.has(CY)) as u16;
                let v = self.add(sr, b, carry);
                self.result(v);
            }
            // `SUB`, `SBC`, `SUB #`, `CMP`
            0x60..=0x6f => {
                let b = if alt2 && !alt1 { n as u16 } else { self.r[n] };
                let borrow = (alt1 && !alt2 && !self.has(CY)) as u16;
                let v = self.subtract(sr, b, borrow);
                if !(alt1 && alt2) {
                    self.result(v);
                }
            }
            // `MERGE`
            0x70 => {
                let v = self.r[7] & 0xff00 | self.r[8] >> 8;
                self.result(v);
                self.flag(OV, v & 0xc0c0 != 0);
                self.flag(S, v & 0x8080 != 0);
                self.flag(CY, v & 0xe0e0 != 0);
                self.flag(Z, v & 0xf0f0 != 0);
            }
            // `AND`, `BIC`
            0x71..=0x7f => {
                let b = if alt2 { n as u16 } else { self.r[n] };
                let v = sr & if alt1 { !b } else { b };
                self.result(v);
                self.sign_zero(v);
            }
            // `MULT`, `UMULT`
            0x80..=0x8f => {
                let b = if alt2 { n as u16 } else { self.r[n] };
                let v = if alt1 {
                    (sr & 0xff) * (b & 0xff)
                } else {
                    (sr as i8 as i16 * b as i8 as i16) as u16
                };
                if self.cfgr & 0x20 == 0 {
                    self.spend(self.cycle());
                }
                self.result(v);
                self.sign_zero(v);
            }
            // `SBK`
            0x90 => self.store16(cart, self.last, sr),
            // `LINK`
            0x91..=0x94 => self.r[11] = self.r[15].wrapping_add(n as u16),
            0x95 => {
                let v = sr as i8 as u16;
                self.result(v);
                self.sign_zero(v);
            }
            // `ASR`, `DIV2`
            0x96 => {
                let mut v = ((sr as i16) >> 1) as u16;
                if alt1 && sr == 0xffff {
                    v = 0;
                }
                self.flag(CY, sr & 1 != 0);
                self.result(v);
                self.sign_zero(v);
            }
            0x97 => {
                let v = (self.has(CY) as u16) << 15 | sr >> 1;
                self.flag(CY, sr & 1 != 0);
                self.result(v);
                self.sign_zero(v);
            }
            // `JMP`, `LJMP`
            0x98..=0x9d => {
                if alt1 {
                    self.pbr = self.r[n] as u8 & 0x7f;
                    self.set(15, sr);
                    self.cbr = sr & 0xfff0;
                    self.empty_cache();
                } else {
                    let to = self.r[n];
                    self.set(15, to);
                }
            }
            0x9e => {
                let v = sr & 0xff;
                self.result(v);
                self.flag(S, v & 0x80 != 0);
                self.flag(Z, v == 0);
            }
            // `FMULT`, `LMULT`
            0x9f => {
                let wide = (sr as i16 as i32 * self.r[6] as i16 as i32) as u32;
                if alt1 {
                    self.set(4, wide as u16);
                }
                self.spend(if self.cfgr & 0x20 == 0 { 7 } else { 3 } * self.cycle());
                let v = (wide >> 16) as u16;
                self.result(v);
                self.sign_zero(v);
                self.flag(CY, wide & 0x8000 != 0);
            }
            // `IBT`, `LMS`, `SMS`
            0xa0..=0xaf => {
                let byte = self.operand(cart);
                if alt1 {
                    let v = self.load16(cart, (byte as u16) << 1);
                    self.set(n, v);
                } else if alt2 {
                    self.store16(cart, (byte as u16) << 1, self.r[n]);
                } else {
                    self.set(n, byte as i8 as u16);
                }
            }
            // `FROM`, or `MOVES` after `WITH`.
            0xb0..=0xbf => {
                if !self.b {
                    self.source = n;
                    return;
                }
                let v = self.r[n];
                self.result(v);
                self.flag(OV, v & 0x80 != 0);
                self.sign_zero(v);
            }
            0xc0 => {
                let v = sr >> 8;
                self.result(v);
                self.flag(S, v & 0x80 != 0);
                self.flag(Z, v == 0);
            }
            // `OR`, `XOR`
            0xc1..=0xcf => {
                let b = if alt2 { n as u16 } else { self.r[n] };
                let v = if alt1 { sr ^ b } else { sr | b };
                self.result(v);
                self.sign_zero(v);
            }
            0xd0..=0xde => {
                let v = self.r[n].wrapping_add(1);
                self.set(n, v);
                self.sign_zero(v);
            }
            // `GETC`, `RAMB`, `ROMB`
            0xdf => {
                if alt1 && alt2 {
                    self.rombr = sr as u8 & 0x7f;
                } else if alt2 {
                    self.rambr = sr as u8 & 1;
                } else {
                    let byte = self.rom_byte(cart);
                    self.color = self.colored(byte);
                }
            }
            0xe0..=0xee => {
                let v = self.r[n].wrapping_sub(1);
                self.set(n, v);
                self.sign_zero(v);
            }
            // `GETB`, `GETBH`, `GETBL`, `GETBS`
            0xef => {
                let byte = self.rom_byte(cart) as u16;
                let v = match (alt1, alt2) {
                    (false, false) => byte,
                    (true, false) => byte << 8 | sr & 0xff,
                    (false, true) => sr & 0xff00 | byte,
                    (true, true) => byte as u8 as i8 as u16,
                };
                self.result(v);
            }
            // `IWT`, `LM`, `SM`
            0xf0..=0xff => {
                let word = self.operand16(cart);
                if alt1 {
                    let v = self.load16(cart, word);
                    self.set(n, v);
                } else if alt2 {
                    self.store16(cart, word, self.r[n]);
                } else {
                    self.set(n, word);
                }
            }
        }
        self.done();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Start a program at `00:8000` and run it until it stops.
    fn run(code: &[u8], setup: impl FnOnce(&mut Gsu)) -> (Gsu, Vec<u8>) {
        let mut rom = vec![0; 0x8000];
        rom[..code.len()].copy_from_slice(code);
        let mut ram = vec![0; 0x8000];
        let mut g = Gsu::default();
        setup(&mut g);
        g.write(0x301e, 0x00);
        g.write(0x301f, 0x80);
        let mut cart = Cart { rom: &rom, ram: &mut ram };
        for _ in 0..10_000 {
            if g.running() {
                g.step(&mut cart);
            }
        }
        assert!(!g.running() && g.interrupt(), "did not stop");
        (g, ram)
    }

    #[test]
    fn counts_in_a_loop() {
        // iwt r12,#10; iwt r13,#loop; ibt r0,#0; loop: add r0,#3; loop; nop; stop; nop
        let code = [0xfc, 10, 0, 0xfd, 0x08, 0x80, 0xa0, 0, 0x3e, 0x53, 0x3c, 0x01, 0x00, 0x01];
        let (g, _) = run(&code, |_| {});
        assert_eq!((g.r[0], g.r[12]), (30, 0));
    }

    #[test]
    fn the_byte_after_a_jump_runs() {
        // ibt r0,#1; bra over; inc r0; inc r0; over: stop; nop
        let (g, _) = run(&[0xa0, 1, 0x05, 0x02, 0xd0, 0xd0, 0x00, 0x01], |_| {});
        assert_eq!(g.r[0], 2);
    }

    #[test]
    fn registers_and_memory() {
        // iwt r1,#$1234; iwt r2,#$100; from r1; stw (r2); to r3; ldw (r2);
        // with r3; add r1; move r4,r3; stop; nop
        let code = [0xf1, 0x34, 0x12, 0xf2, 0, 1, 0xb1, 0x32, 0x13, 0x42, 0x23, 0x51, 0x23, 0x14, 0x00, 0x01];
        let (g, ram) = run(&code, |_| {});
        assert_eq!(&ram[0x100..0x102], [0x34, 0x12]);
        assert_eq!((g.r[3], g.r[4]), (0x2468, 0x2468));
    }

    #[test]
    fn runs_from_the_cache_and_keeps_time() {
        // iwt r13,#loop; iwt r12,#100; cache; loop: loop; nop; stop; nop
        let code = [0xfd, 0x07, 0x80, 0xfc, 100, 0, 0x02, 0x3c, 0x01, 0x00, 0x01];
        let (g, _) = run(&code, |_| {});
        assert_eq!((g.cbr, g.cached, g.cache[7]), (0x8000, 1, 0x3c));
        // Seven fetches from ROM, a line of the cache, then two cycles a turn.
        let clocks = -g.left;
        assert!((7 * 6 + 16 * 6 + 200 * 2..7 * 6 + 16 * 6 + 200 * 2 + 20).contains(&clocks), "{clocks}");
    }

    #[test]
    fn waits_for_the_console_to_let_go() {
        let mut g = Gsu::default();
        g.write(0x301e, 0);
        g.write(0x301f, 0x80);
        assert!(g.held_up());
        g.write(0x303a, 0x18);
        assert!(!g.held_up() && g.owns_ram() && g.owns_rom());
    }

    #[test]
    fn plots() {
        // ibt r0,#5; color; ibt r1,#2; ibt r2,#0; plot; plot; dec r1; rpix; stop; nop
        let code = [0xa0, 5, 0x4e, 0xa1, 2, 0xa2, 0, 0x4c, 0x4c, 0xe1, 0x3d, 0x4c, 0x00, 0x01];
        // 16 colors.
        let (g, ram) = run(&code, |g| g.write(0x303a, 0x01));
        assert_eq!((ram[0], ram[1], ram[16], ram[17]), (0x30, 0, 0x30, 0));
        assert_eq!((g.r[0], g.r[1]), (5, 3));
    }
}
