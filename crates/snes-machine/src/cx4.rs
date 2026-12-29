//! The Cx4 (a Hitachi HG51B): a 24-bit processor on the cartridge that
//! transforms sprites and draws wireframes for two Mega Man X games. Its code
//! is in the cartridge ROM, in pages of 256 instructions; it has 3K of RAM
//! that the console sees too.
//!
//! The table of constants inside the chip is computed here rather than
//! dumped, and is the same to the last bit. The chip runs its code from a cache of two pages, and waits while one is fetched
//! from ROM. A transfer takes its time, though its bytes all arrive at the
//! start of that.

use lift_runtime::chip::{Chip, Code, Step};
use std::ffi::c_void;
use std::sync::OnceLock;

pub const RAM: usize = 0xc00;
/// Instructions per second.
pub const RATE: u64 = 20_000_000;
/// Longer stretches of code are split.
const LONGEST: usize = 64;

/// The cartridge ROM, which the chip sees as the console does with the usual
/// `LoROM` wiring.
pub struct Rom(pub Vec<u8>);

impl Rom {
    fn read(&self, a: u32) -> u8 {
        lift_snes::Mapping::LoRom.rom_offset(a, self.0.len()).map_or(0, |o| self.0[o])
    }
}

#[derive(Clone, PartialEq)]
pub struct Cx4 {
    pub ram: Vec<u8>,
    /// The registers the console writes, `$7F40` to `$7F5F`.
    io: [u8; 0x20],
    pub vectors: [u8; 0x20],
    gpr: [u32; 16],
    a: u32,
    mul: u64,
    mdr: u32,
    rom_buffer: u32,
    ram_buffer: u32,
    mar: u32,
    dpr: u32,
    /// The page to jump to, and the page and place that run.
    p: u16,
    pb: u16,
    pc: u8,
    stack: [u32; 8],
    n: bool,
    z: bool,
    c: bool,
    v: bool,
    running: bool,
    pub irq: bool,
    /// Instruction times until a byte on the bus arrives.
    pending: u32,
    pending_write: bool,
    /// Where that byte is: programs step `mar` before it has arrived.
    pending_at: u32,
    /// Instruction times used beyond one each.
    extra: u64,
    /// Instruction times until a transfer, or a page fetched while it did not
    /// run, is done.
    busy: u64,
    /// The pages in its cache, by address, and the one in use.
    pages: [Option<u32>; 2],
    page: usize,
    landed: bool,
}

/// The constants inside the chip.
fn table(i: usize) -> u32 {
    static TABLE: OnceLock<Vec<u32>> = OnceLock::new();
    TABLE.get_or_init(|| {
        (0..1024)
            .map(|i| {
                let n = (i & 0x7f) as f64;
                // 512 steps make a turn.
                let angle = n * std::f64::consts::TAU / 512.0;
                let v = match i {
                    0..=0xff => 0x80_0000 as f64 / i as f64,
                    0x100..=0x1ff => 0x10_0000 as f64 * ((i - 0x100) as f64).sqrt(),
                    0x200..=0x27f => 0x100_0000 as f64 * angle.sin(),
                    0x280..=0x2ff => 0x80_0000 as f64 / std::f64::consts::FRAC_PI_2 * (n / 128.0).asin(),
                    // Computed, the tangent of 45 degrees falls just short of 1.
                    0x340 => 0x1_0000 as f64,
                    0x300..=0x37f => 0x1_0000 as f64 * angle.tan(),
                    _ => 0x100_0000 as f64 * angle.cos(),
                };
                v.min(0xff_ffff as f64) as u32
            })
            .collect()
    })[i & 0x3ff]
}

fn signed(v: u32) -> i64 {
    ((v as i32) << 8 >> 8) as i64
}

impl Default for Cx4 {
    fn default() -> Cx4 {
        let mut io = [0; 0x20];
        io[0x10] = 0x33;
        Cx4 {
            ram: vec![0; RAM],
            io,
            vectors: [0; 0x20],
            gpr: [0; 16],
            a: 0,
            mul: 0,
            mdr: 0,
            rom_buffer: 0,
            ram_buffer: 0,
            mar: 0,
            dpr: 0,
            p: 0,
            pb: 0,
            pc: 0,
            stack: [0; 8],
            n: false,
            z: false,
            c: false,
            v: false,
            running: false,
            irq: false,
            pending: 0,
            pending_write: false,
            pending_at: 0,
            extra: 0,
            busy: 0,
            pages: [None; 2],
            page: 0,
            landed: false,
        }
    }
}

impl Cx4 {
    fn long(&self, at: usize) -> u32 {
        u32::from_le_bytes([self.io[at], self.io[at + 1], self.io[at + 2], 0])
    }

    /// While it runs, the console reads the vectors it was given, not ROM's.
    pub fn running_at_vector(&self, a: u32) -> bool {
        self.running && a & 0xff_ffe0 == 0x00_ffe0
    }

    /// The console reads `$6000` to `$7FFF`.
    pub fn console_read(&self, low: u32) -> u8 {
        let a = (low & 0xfff) as usize;
        if a < RAM {
            return self.ram[a];
        }
        match a | 0x7000 {
            0x7f40..=0x7f52 => self.io[a - 0xf40],
            0x7f53..=0x7f5f => {
                let busy = self.busy != 0;
                (self.irq as u8) << 1 | ((self.running || busy) as u8) << 6 | (busy as u8) << 7
            }
            0x7f60..=0x7f7f => self.vectors[a - 0xf60],
            0x7f80..=0x7faf | 0x7fc0..=0x7fef => {
                let n = a & 0x3f;
                (self.gpr[n / 3] >> (8 * (n % 3))) as u8
            }
            _ => 0,
        }
    }

    /// The console writes there.
    pub fn console_write(&mut self, low: u32, v: u8, rom: &Rom) {
        let a = (low & 0xfff) as usize;
        if a < RAM {
            self.ram[a] = v;
            return;
        }
        match a | 0x7000 {
            0x7f40..=0x7f52 => {
                self.io[a - 0xf40] = v;
                match a | 0x7000 {
                    0x7f47 if !self.running => self.transfer(rom),
                    0x7f48 if !self.running => {
                        self.pb = self.page_register();
                        self.page = v as usize & 1;
                        self.busy += self.enter_page().unwrap_or(0);
                    }
                    0x7f4f if !self.running => {
                        self.pb = self.page_register();
                        self.pc = v;
                        self.stack = [0; 8];
                        let fetched = self.enter_page();
                        self.busy += fetched.unwrap_or(0);
                        (self.running, self.landed) = (fetched.is_some(), true);
                    }
                    0x7f51 if v & 1 != 0 => self.irq = false,
                    _ => {}
                }
            }
            0x7f53 => self.running = false,
            0x7f5e => self.irq = false,
            0x7f60..=0x7f7f => self.vectors[a - 0xf60] = v,
            0x7f80..=0x7faf | 0x7fc0..=0x7fef => {
                let n = a & 0x3f;
                let shift = 8 * (n % 3);
                self.gpr[n / 3] = self.gpr[n / 3] & !(0xff << shift) | (v as u32) << shift;
            }
            _ => {}
        }
    }

    fn page_register(&self) -> u16 {
        u16::from_le_bytes([self.io[0x0d], self.io[0x0e]]) & 0x7fff
    }

    /// Instruction times to reach a byte in ROM, or in its own memory.
    fn access(&self, rom: bool) -> u64 {
        1 + (self.io[0x10] >> if rom { 4 } else { 0 } & 7) as u64
    }

    /// Have the page `pb` in the cache: the time that takes, or `None` if both
    /// pages there are to be kept.
    fn enter_page(&mut self) -> Option<u64> {
        let wanted = Some(self.long(9) + self.pb as u32 * 512);
        if self.pages[self.page] == wanted {
            return Some(0);
        }
        self.page ^= 1;
        if self.pages[self.page] == wanted {
            return Some(0);
        }
        if self.io[0x0c] >> self.page & 1 != 0 {
            self.page ^= 1;
            if self.io[0x0c] >> self.page & 1 != 0 {
                return None;
            }
        }
        self.pages[self.page] = wanted;
        Some(512 * self.access(true))
    }

    /// The program goes on in the page `pb`.
    fn change_page(&mut self) {
        match self.enter_page() {
            Some(time) => self.extra += time,
            None => self.running = false,
        }
    }

    /// Of `count` instruction times, those left after a transfer.
    pub fn wait(&mut self, count: u64) -> u64 {
        let waited = count.min(self.busy);
        self.busy -= waited;
        count - waited
    }

    fn transfer(&mut self, rom: &Rom) {
        let (from, to) = (self.long(0), self.long(5));
        let count = u16::from_le_bytes([self.io[3], self.io[4]]) as u32;
        let own = |a: u32| a >> 16 & 0x40 == 0 && (0x6000..0x8000).contains(&(a & 0xffff));
        self.busy += count as u64 * (self.access(!own(from)) + self.access(!own(to)));
        for n in 0..count {
            let v = self.bus_read(rom, from + n);
            self.bus_write(to + n, v);
        }
    }

    fn bus_read(&self, rom: &Rom, a: u32) -> u8 {
        let (bank, low) = (a >> 16 & 0xff, a & 0xffff);
        if bank & 0x40 == 0 && (0x6000..0x8000).contains(&low) {
            self.console_read(low)
        } else {
            rom.read(a)
        }
    }

    fn bus_write(&mut self, a: u32, v: u8) {
        let (bank, low) = (a >> 16 & 0xff, a & 0xffff);
        if bank & 0x40 == 0 && (0x6000..0x8000).contains(&low) {
            let at = (low & 0xfff) as usize;
            if at < RAM {
                self.ram[at] = v;
            }
        }
    }

    /// The place in ROM of the next instruction.
    fn address(&self) -> u32 {
        let base = self.long(9);
        let linear = lift_snes::Mapping::LoRom.rom_offset(base, 0x40_0000).unwrap_or(0) as u32;
        linear + self.pb as u32 * 512 + self.pc as u32 * 2
    }

    /// The next place in the program. At the end of a page it goes on in the
    /// page `P` names.
    fn advance(&mut self) -> bool {
        self.pc = self.pc.wrapping_add(1);
        if self.pc == 0 {
            (self.pb, self.landed) = (self.p, true);
            self.change_page();
            return true;
        }
        false
    }

    /// Instruction times used so far beyond one for each instruction.
    pub fn take_extra(&mut self) -> u64 {
        std::mem::take(&mut self.extra)
    }

    fn register(&mut self, r: u32) -> u32 {
        const CONSTANTS: [u32; 16] = [
            0x00_0000, 0xff_ffff, 0x00_ff00, 0xff_0000, 0x00_ffff, 0xff_ff00, 0x80_0000, 0x7f_ffff, //
            0x00_8000, 0x00_7fff, 0xff_7fff, 0xff_ff7f, 0x01_0000, 0xfe_ffff, 0x00_0100, 0x00_feff,
        ];
        match r {
            0x00 => self.a,
            0x01 => (self.mul >> 24) as u32 & 0xff_ffff,
            0x02 => self.mul as u32 & 0xff_ffff,
            0x03 => self.mdr,
            0x08 => self.rom_buffer,
            0x0c => self.ram_buffer,
            0x13 => self.mar,
            0x1c => self.dpr,
            0x20 => self.pc as u32,
            0x28 => self.p as u32,
            // Reading starts fetching a byte.
            0x2e | 0x2f => {
                let wait = self.io[0x10] >> if r == 0x2e { 4 } else { 0 } & 7;
                (self.pending, self.pending_write, self.pending_at) = (1 + wait as u32, false, self.mar);
                0
            }
            0x50..=0x5f => CONSTANTS[(r & 15) as usize],
            0x60..=0x7f => self.gpr[(r & 15) as usize],
            _ => 0,
        }
    }

    fn set_register(&mut self, r: u32, v: u32) -> bool {
        let v = v & 0xff_ffff;
        match r {
            0x01 => self.mul = self.mul & 0xff_ffff | (v as u64) << 24,
            0x02 => self.mul = self.mul & !0xff_ffff | v as u64,
            0x03 => self.mdr = v,
            0x08 => self.rom_buffer = v,
            0x0c => self.ram_buffer = v,
            0x13 => self.mar = v,
            0x1c => self.dpr = v,
            0x20 => {
                (self.pc, self.landed) = (v as u8, true);
                return true;
            }
            0x28 => self.p = v as u16 & 0x7fff,
            0x2e | 0x2f => {
                let wait = self.io[0x10] >> if r == 0x2e { 4 } else { 0 } & 7;
                (self.pending, self.pending_write, self.pending_at) = (1 + wait as u32, true, self.mar);
            }
            0x60..=0x7f => self.gpr[(r & 15) as usize] = v,
            _ => {}
        }
        false
    }

    fn bus_time(&mut self, rom: &Rom, times: u32) {
        if self.pending == 0 {
            return;
        }
        if times < self.pending {
            self.pending -= times;
        } else {
            self.pending = 0;
            if self.pending_write {
                self.bus_write(self.pending_at, self.mdr as u8);
            } else {
                self.mdr = self.bus_read(rom, self.pending_at) as u32;
            }
        }
    }

    fn nz(&mut self, v: u32) -> u32 {
        let v = v & 0xff_ffff;
        (self.n, self.z) = (v & 0x80_0000 != 0, v == 0);
        v
    }

    fn add(&mut self, x: u32, y: u32) -> u32 {
        let sum = x + y;
        self.c = sum > 0xff_ffff;
        self.v = !(x ^ y) & (x ^ sum) & 0x80_0000 != 0;
        self.nz(sum)
    }

    /// The carry is set when nothing was borrowed.
    fn subtract(&mut self, x: u32, y: u32) -> u32 {
        let difference = x.wrapping_sub(y);
        self.c = x >= y;
        self.v = (x ^ y) & (x ^ difference) & 0x80_0000 != 0;
        self.nz(difference)
    }

    fn jump(&mut self, far: bool, to: u8) {
        if far {
            self.pb = self.p;
            self.change_page();
        }
        (self.pc, self.landed) = (to, true);
        self.extra += 2;
    }

    /// Execute one instruction whose upper byte is `H`, the program counter
    /// being at it.
    #[inline]
    fn execute<const H: u8>(&mut self, rom: &Rom, low: u32) -> bool {
        self.landed = false;
        let mut left = self.advance();
        self.bus_time(rom, 1);
        let imm = low & 0xff;
        let reg = low & 0x7f;
        let ram_at = |base: u32, c: &Cx4| {
            let at = if H & 4 != 0 { c.dpr + base } else { c.a } as usize & 0xfff;
            if at >= RAM {
                at - 0x400
            } else {
                at
            }
        };
        let shifted = match H & 3 {
            0 => self.a,
            1 => self.a << 1,
            2 => self.a << 8,
            _ => self.a << 16,
        } & 0xff_ffff;
        let operand = |c: &mut Cx4| if H & 4 != 0 { imm } else { c.register(reg) };
        match H {
            0x08..=0x1b | 0x28..=0x3b => {
                let call = H >= 0x28;
                let which = (H - if call { 0x28 } else { 0x08 }) / 4;
                let taken = match which {
                    0 => true,
                    1 => self.z,
                    2 => self.c,
                    3 => self.n,
                    _ => self.v,
                };
                if taken {
                    if call {
                        self.stack.copy_within(0..7, 1);
                        self.stack[0] = (self.pb as u32) << 8 | self.pc as u32;
                    }
                    self.jump(H & 2 != 0, imm as u8);
                    left = true;
                }
            }
            0x1c..=0x1f => {
                let pending = self.pending;
                self.extra += pending as u64;
                self.bus_time(rom, pending);
            }
            0x24..=0x27 => {
                let flag = match H & 3 {
                    0 => self.v,
                    1 => self.c,
                    2 => self.z,
                    _ => self.n,
                };
                if flag == (low & 1 != 0) {
                    self.advance();
                    (self.landed, left) = (true, true);
                    self.extra += 1;
                }
            }
            0x3c..=0x3f => {
                let back = self.stack[0];
                self.stack.copy_within(1..8, 0);
                self.stack[7] = 0;
                (self.pb, self.pc, self.landed) = ((back >> 8) as u16, back as u8, true);
                self.extra += 2;
                self.change_page();
                left = true;
            }
            0x40..=0x43 => self.mar = (self.mar + 1) & 0xff_ffff,
            0x48..=0x4f => {
                let v = operand(self);
                self.subtract(v, shifted);
            }
            0x50..=0x57 => {
                let v = operand(self);
                self.subtract(shifted, v);
            }
            0x59 => self.a = self.nz(self.a as u8 as i8 as u32),
            0x5a => self.a = self.nz(self.a as u16 as i16 as u32),
            0x60 => self.a = self.register(reg),
            0x61 => self.mdr = self.register(reg),
            0x62 => self.mar = self.register(reg),
            0x63 => self.p = self.gpr[(low & 15) as usize] as u16 & 0x7fff,
            0x64 => self.a = imm,
            0x65 => self.mdr = imm,
            0x66 => self.mar = imm,
            0x67 => self.p = imm as u16,
            0x68..=0x6a | 0x6c..=0x6e => {
                let shift = 8 * (H as u32 & 3);
                let byte = self.ram[ram_at(imm, self)] as u32;
                self.ram_buffer = self.ram_buffer & !(0xff << shift) | byte << shift;
            }
            0x70..=0x73 => self.rom_buffer = table(self.a as usize),
            0x74..=0x77 => self.rom_buffer = table(((H as usize & 3) << 8) | imm as usize),
            0x7c => self.p = self.p & 0x7f00 | imm as u16,
            0x7d => self.p = self.p & 0x00ff | (imm as u16 & 0x7f) << 8,
            0x80..=0x87 => {
                let v = operand(self);
                self.a = self.add(shifted, v);
            }
            0x88..=0x8f => {
                let v = operand(self);
                self.a = self.subtract(v, shifted);
            }
            0x90..=0x97 => {
                let v = operand(self);
                self.a = self.subtract(shifted, v);
            }
            0x98..=0x9f => {
                let v = operand(self);
                self.mul = (signed(self.a) * signed(v)) as u64 & 0xffff_ffff_ffff;
            }
            0xa0..=0xa7 => {
                let v = operand(self);
                self.a = self.nz(!shifted ^ v);
            }
            0xa8..=0xaf => {
                let v = operand(self);
                self.a = self.nz(shifted ^ v);
            }
            0xb0..=0xb7 => {
                let v = operand(self);
                self.a = self.nz(shifted & v);
            }
            0xb8..=0xbf => {
                let v = operand(self);
                self.a = self.nz(shifted | v);
            }
            0xc0..=0xdf => {
                let mut by = operand(self) & 31;
                if by > 24 {
                    by = 0;
                }
                let a = self.a;
                let v = match (H - 0xc0) / 8 {
                    0 => (a as u64 >> by) as u32,
                    1 => (signed(a) >> by) as u32,
                    2 => ((a as u64 >> by) | (a as u64) << (24 - by)) as u32,
                    _ => ((a as u64) << by) as u32,
                };
                self.a = self.nz(v);
            }
            0xe0 | 0xe1 => {
                let v = if H == 0xe0 { self.a } else { self.mdr };
                if self.set_register(reg, v) {
                    left = true;
                }
            }
            0xe8..=0xea | 0xec..=0xee => {
                let at = ram_at(imm, self);
                self.ram[at] = (self.ram_buffer >> (8 * (H as u32 & 3))) as u8;
            }
            0xf0..=0xf3 => std::mem::swap(&mut self.a, &mut self.gpr[(low & 15) as usize]),
            0xf8..=0xfb => (self.a, self.p, self.ram_buffer, self.dpr) = (0, 0, 0, 0),
            0xfc..=0xff => {
                self.running = false;
                if self.io[0x11] & 1 == 0 {
                    self.irq = true;
                }
                left = true;
            }
            _ => {}
        }
        left
    }
}

/// # Safety
/// `c` must point to a [`Cx4`] and `rom` to its [`Rom`].
unsafe extern "C" fn step<const H: u8>(c: *mut c_void, rom: *const c_void, low: u32) -> bool {
    (*(c as *mut Cx4)).execute::<H>(&*(rom as *const Rom), low)
}

macro_rules! row {
    ($($h:literal)*) => {
        [$(
            step::<{ $h }>, step::<{ $h + 1 }>, step::<{ $h + 2 }>, step::<{ $h + 3 }>,
            step::<{ $h + 4 }>, step::<{ $h + 5 }>, step::<{ $h + 6 }>, step::<{ $h + 7 }>,
            step::<{ $h + 8 }>, step::<{ $h + 9 }>, step::<{ $h + 10 }>, step::<{ $h + 11 }>,
            step::<{ $h + 12 }>, step::<{ $h + 13 }>, step::<{ $h + 14 }>, step::<{ $h + 15 }>,
        )*]
    };
}

/// The code of each kind of instruction, for the generated code to call.
#[no_mangle]
pub static blrt_cx4_steps: [Step; 256] = row!(
    0x00 0x10 0x20 0x30 0x40 0x50 0x60 0x70 0x80 0x90 0xa0 0xb0 0xc0 0xd0 0xe0 0xf0
);

impl Chip for Cx4 {
    type Env = Rom;
    const KIND: u32 = 1;
    const NAME: &'static str = "Cx4";

    fn running(&self) -> bool {
        self.running
    }

    fn position(&self, rom: &Rom) -> Option<usize> {
        let at = self.address() as usize;
        (at + 1 < rom.0.len()).then_some(at)
    }

    fn step(&mut self, rom: &Rom) {
        let Some(at) = self.position(rom) else {
            self.running = false;
            return;
        };
        let (low, high) = (rom.0[at] as u32, rom.0[at + 1]);
        // SAFETY: the pointers are to the types the table is for.
        unsafe { blrt_cx4_steps[high as usize](self as *mut Cx4 as *mut c_void, rom as *const Rom as *const c_void, low) };
    }

    fn landed(&self) -> bool {
        self.landed
    }
}

/// The block at `start` of the ROM.
pub fn decode(rom: &[u8], start: usize) -> Code {
    let (mut instructions, mut next) = (vec![], vec![]);
    let mut at = start;
    // Jumps stay within their page of 512 bytes, which programs keep aligned.
    let near = |at: usize, to: u8| at & !0x1ff | to as usize * 2;
    while at + 1 < rom.len() {
        let (low, high) = (rom[at] as u32, rom[at + 1]);
        instructions.push((high as u32, low, at));
        at += 2;
        match high {
            0x08..=0x1b | 0x28..=0x3b => {
                let which = (high - if high >= 0x28 { 0x28 } else { 0x08 }) / 4;
                if high & 2 == 0 {
                    next.push(near(at - 2, low as u8));
                }
                // A call comes back; a condition may not be met.
                if high >= 0x28 || which != 0 {
                    next.push(at);
                }
                break;
            }
            0x24..=0x27 => {
                next.extend([at, at + 2]);
                break;
            }
            0x3c..=0x3f | 0xfc..=0xff => break,
            0xe0 | 0xe1 if low & 0x7f == 0x20 => break,
            _ => {}
        }
        if instructions.len() >= LONGEST {
            next.push(at);
            break;
        }
    }
    next.retain(|&n| n + 1 < rom.len());
    Code { instructions, next }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A program at the start of the ROM, run until it halts.
    fn run(code: &[u16]) -> Cx4 {
        let mut rom = vec![0; 0x8000];
        for (n, op) in code.iter().enumerate() {
            rom[n * 2..n * 2 + 2].copy_from_slice(&op.to_le_bytes());
        }
        let rom = Rom(rom);
        let mut c = Cx4::default();
        // The program base is the first byte of the ROM.
        for (n, b) in [0x00, 0x80, 0x00].into_iter().enumerate() {
            c.console_write(0x7f49 + n as u32, b, &rom);
        }
        c.console_write(0x7f4f, 0, &rom);
        for _ in 0..1000 {
            if c.running {
                c.step(&rom);
            }
        }
        assert!(!c.running);
        c
    }

    #[test]
    fn counts_in_a_loop_and_multiplies() {
        // A = 0; repeat A += 3 until A = 30; R0 = A; MUL A, 100; R1 = low.
        let c = run(&[
            0x6400, // ld a,0
            0x8403, // add a,3
            0x541e, // cmp a,30
            0x2601, // skip if z
            0x0801, // jmp 1
            0xe060, // st r0,a
            0x9c64, // mul a,100
            0x6002, // ld a,mull
            0xe061, // st r1,a
            0xfc00, // halt
        ]);
        assert_eq!((c.gpr[0], c.gpr[1]), (30, 3000));
        assert!(c.irq);
    }

    #[test]
    fn calls_shifts_and_uses_its_ram_and_table() {
        let c = run(&[
            0x2806, // jsr 6
            0xe060, // st r0,a
            0x7500, // rdrom $100: the square root of 0
            0x7502, // rdrom $102
            0x6008, // ld a,romb
            0x0807, // jmp 7
            0x3c00, // 6: rts
            0x6481, // 7: ld a,$81
            0x5900, // sxb
            0xc401, // shr a,1
            0x6c00, // rdram 0,dpr+0
            0xf001, // swap a,r1
            0xfc00, // halt
        ]);
        assert_eq!(c.gpr[1], 0x7f_ffc0);
        assert_eq!(table(0x102), 0x16_a09e);
        assert_eq!(table(0x200 + 127), 0xff_fb10);
    }

    /// The sum that Mega Man X2 and X3 compare with when they start.
    #[test]
    fn the_constants_are_those_of_the_chip() {
        let sum: u32 = (0..1024).flat_map(|i| table(i).to_le_bytes()).map(u32::from).sum();
        assert_eq!(sum, 0x05_4336);
    }

    #[test]
    fn a_byte_comes_from_where_it_was_asked_for() {
        let c = run(&[
            0x6480, // ld a,$80
            0x8600, // add a,a<<8,0: $8000
            0xe013, // st mar,a
            0x612e, // ld mdr,rom: the byte at $008000, the first of the program
            0x4000, // inc mar
            0x1c00, // wait
            0x6003, // ld a,mdr
            0xe060, // st r0,a
            0x612e, // the byte after it
            0x4000, 0x1c00, 0x6003, 0xe061, // st r1,a
            0xfc00, // halt
        ]);
        assert_eq!((c.gpr[0], c.gpr[1]), (0x80, 0x64));
    }

    #[test]
    fn a_transfer_and_a_page_take_time() {
        let rom = Rom((0..0x8000).map(|n| n as u8).collect());
        let mut c = Cx4::default();
        // 16 bytes from $008010 to its memory, which then waits 3 more cycles.
        for (n, b) in [0x10, 0x80, 0, 16, 0, 0, 0x60, 0].into_iter().enumerate() {
            c.console_write(0x7f40 + n as u32, b, &rom);
        }
        assert_eq!((c.ram[0], c.ram[15], c.console_read(0x7f5e)), (0x10, 0x1f, 0xc0));
        assert_eq!((c.wait(100), c.wait(100), c.console_read(0x7f5e)), (0, 100 - 28, 0));
        // The same page is only fetched once.
        assert_eq!((c.enter_page(), c.enter_page()), (Some(512 * 4), Some(0)));
    }

    #[test]
    fn decodes_a_block_and_where_it_leads() {
        let rom = [0x01, 0x64, 0x00, 0x0c, 0x00, 0xfc];
        let b = decode(&rom, 0);
        assert_eq!(b.instructions, [(0x64, 1, 0), (0x0c, 0, 2)]);
        assert_eq!(b.next, [0, 4]);
    }
}
