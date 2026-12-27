//! The SVP (a Samsung SSP1601): a 16-bit signal processor on the cartridge of
//! Virtua Racing, with 2K of program RAM and 128K of its own DRAM that the
//! console reads pictures from.
//!
//! What it does follows the descriptions of the chip by notaz and `PicoDrive`.
//! It runs from ROM and from the program RAM, which the program fills with one
//! routine or another. Both are recompiled: code in ROM is known by its place
//! there, code in program RAM by what the whole of that RAM holds.

use lift_runtime::chip::{Chip, Code, Step};
use std::collections::BTreeMap;
use std::ffi::c_void;

/// Words of program RAM, which the addresses below this one reach.
const IRAM: usize = 0x400;
const DRAM: usize = 0x1_0000;
/// Longer stretches of code are split.
const LONGEST: usize = 64;
/// Marks the place of a block that is in program RAM.
const IN_RAM: usize = 1 << 31;
/// More contents of program RAM than this are not worth remembering.
const MAX_IMAGES: usize = 64;

/// The cartridge ROM.
pub struct Rom(pub Vec<u8>);

impl Rom {
    fn word(&self, at: usize) -> u16 {
        self.0.get(at * 2..at * 2 + 2).map_or(0xffff, |b| u16::from_be_bytes([b[0], b[1]]))
    }
}

#[derive(Clone, PartialEq)]
pub struct Svp {
    pub dram: Vec<u16>,
    iram: Vec<u16>,
    /// The two banks of its data RAM, 256 words each.
    ram: Vec<u16>,
    r: [u8; 8],
    x: u16,
    y: u16,
    a: u32,
    st: u16,
    pc: u16,
    stack: [u16; 6],
    depth: u8,
    /// The registers that are memory or mailboxes, `PM0` to `PM4`.
    pm: [u16; 8],
    pub xst: u16,
    /// How each of them reads and writes: an address and a mode.
    pmac: [[u32; 8]; 2],
    pmc: u32,
    /// The first of the two writes of `PMC` has happened, and both have.
    pmc_half: bool,
    pmc_set: bool,
    landed: bool,
    /// A hash of the program RAM, kept up to date.
    contents: u32,
    /// On a trial run: the contents of the program RAM that code ran from.
    images: Option<BTreeMap<u32, Vec<u16>>>,
}

fn mix(at: usize, v: u16) -> u32 {
    if v == 0 {
        return 0;
    }
    let mut h = ((at as u64) << 16 | v as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h ^= h >> 29;
    (h.wrapping_mul(0xbf58_476d_1ce4_e5b9) >> 40) as u32 & 0x1f_ffff
}

impl Default for Svp {
    fn default() -> Svp {
        Svp {
            dram: vec![0; DRAM],
            iram: vec![0; IRAM],
            ram: vec![0; 0x200],
            r: [0; 8],
            x: 0,
            y: 0,
            a: 0,
            st: 0,
            pc: IRAM as u16,
            stack: [0; 6],
            depth: 0,
            pm: [0; 8],
            xst: 0,
            pmac: [[0; 8]; 2],
            pmc: 0,
            pmc_half: false,
            pmc_set: false,
            landed: true,
            contents: 0,
            images: None,
        }
    }
}

/// How far an access moves the address on.
fn step_of(mode: u32) -> u32 {
    let n = mode >> 27 & 7;
    let by: u32 = match n {
        0 => 0,
        7 => 128,
        _ => 1 << (n - 1),
    };
    if mode & 0x8000_0000 != 0 {
        by.wrapping_neg()
    } else {
        by
    }
}

impl Svp {
    /// The console reads a register at `$A15000` on.
    pub fn console_read(&mut self, a: u32) -> u16 {
        match a & 0xf {
            0 | 2 => self.xst,
            4 => {
                let status = self.pm[0];
                self.pm[0] &= !1;
                status
            }
            _ => 0,
        }
    }

    pub fn console_write(&mut self, a: u32, v: u16) {
        if matches!(a & 0xf, 0 | 2) {
            self.xst = v;
            self.pm[0] |= 2;
        }
    }

    /// The console reads DRAM through one of the windows that reorder words
    /// from tiles into lines.
    pub fn arranged(&self, a: u32) -> u16 {
        let w = (a >> 1) as usize & 0x7fff;
        let at = if a & 0x1_0000 == 0 {
            (w & 0x7001) | (w & 0x3e) << 6 | (w & 0xfc0) >> 5
        } else {
            (w & 0x7801) | (w & 0x1e) << 6 | (w & 0x7e0) >> 4
        };
        self.dram[at]
    }

    pub fn watch(&mut self) {
        self.images = Some(BTreeMap::new());
    }

    pub fn images(&mut self) -> BTreeMap<u32, Vec<u16>> {
        self.images.take().unwrap_or_default()
    }

    fn program(&self, rom: &Rom, at: u16) -> u16 {
        match self.iram.get(at as usize) {
            Some(&w) => w,
            None => rom.word(at as usize),
        }
    }

    fn fetch(&mut self, rom: &Rom) -> u16 {
        let w = self.program(rom, self.pc);
        self.pc = self.pc.wrapping_add(1);
        w
    }

    fn set_iram(&mut self, at: usize, v: u16) {
        let old = std::mem::replace(&mut self.iram[at], v);
        self.contents ^= mix(at, old) ^ mix(at, v);
    }

    fn push(&mut self, v: u16) {
        self.stack[self.depth as usize] = v;
        self.depth = (self.depth + 1) % 6;
    }

    fn pop(&mut self) -> u16 {
        self.depth = (self.depth + 5) % 6;
        self.stack[self.depth as usize]
    }

    fn product(&self) -> u32 {
        (self.x as i16 as i32).wrapping_mul(self.y as i16 as i32).wrapping_mul(2) as u32
    }

    /// Whether an access to register `n` goes outside the chip.
    fn external(&self, n: usize) -> bool {
        n == 12 || self.st & 0x60 != 0
    }

    /// An access to `PM0`, `PM1`, `PM2`, `XST` or `PM4`. `v` is the value of a
    /// write. Returns what is read, or `None` if the register is a plain one.
    fn port(&mut self, n: usize, v: Option<u16>, rom: &Rom, left: &mut bool) -> Option<u16> {
        let (which, dir) = (n - 8, v.is_some() as usize);
        if self.pmc_set {
            // The access only names the register that `PMC` was for.
            self.pmac[dir][which] = self.pmc;
            self.pmc_set = false;
            return Some(0);
        }
        self.pmc_half = false;
        if !self.external(n) {
            return None;
        }
        let access = self.pmac[dir][which];
        let (mode, address) = (access >> 16, access as u16 as usize);
        let (region, step) = (mode & 0x1f, step_of(access));
        let mut read = 0;
        match v {
            None => {
                if region < 0x10 {
                    read = rom.word((region as usize) << 16 | address);
                } else if region == 0x18 {
                    read = self.dram[address];
                }
                self.pmac[dir][which] = access.wrapping_add(step);
            }
            Some(v) if region == 0x18 => {
                if mode & 0x400 != 0 {
                    // Only the nibbles that are not zero are written.
                    let mask = (0..4).map(|n| 0xf << (4 * n)).filter(|m| v & m != 0).fold(0, |a, m| a | m);
                    self.dram[address] = self.dram[address] & !mask | v & mask;
                } else {
                    self.dram[address] = v;
                }
                let by = match mode & 0x4000 {
                    0 => step,
                    _ if address & 1 != 0 => 31,
                    _ => 1,
                };
                self.pmac[dir][which] = access.wrapping_add(by);
            }
            Some(v) if region == 0x1c => {
                self.set_iram(address & (IRAM - 1), v);
                // What runs from there may be what has just changed.
                *left |= (self.pc as usize) < IRAM;
                self.pmac[dir][which] = access.wrapping_add(step);
            }
            Some(_) => {}
        }
        self.pmc = self.pmac[dir][which];
        Some(read)
    }

    fn read(&mut self, n: usize, rom: &Rom, left: &mut bool) -> u16 {
        match n {
            0 => 0xffff,
            1 => self.x,
            2 => self.y,
            3 => (self.a >> 16) as u16,
            4 => self.st,
            5 => self.pop(),
            6 => self.pc,
            7 => (self.product() >> 16) as u16,
            8 => self.port(8, None, rom, left).unwrap_or_else(|| {
                let status = self.pm[0];
                self.pm[0] &= !2;
                status
            }),
            9 | 10 | 12 => self.port(n, None, rom, left).unwrap_or(self.pm[n - 8]),
            11 => self.port(11, None, rom, left).unwrap_or(self.xst),
            14 => {
                if self.pmc_half {
                    (self.pmc_half, self.pmc_set) = (false, true);
                    (self.pmc as u16).rotate_left(4) & 0xfff0 | (self.pmc as u16) >> 4 & 0xf
                } else {
                    self.pmc_half = true;
                    self.pmc as u16
                }
            }
            15 => self.a as u16,
            _ => 0xffff,
        }
    }

    fn write(&mut self, n: usize, v: u16, rom: &Rom, left: &mut bool) {
        match n {
            1 => self.x = v,
            2 => self.y = v,
            3 => self.a = self.a & 0xffff | (v as u32) << 16,
            4 => self.st = v,
            5 => self.push(v),
            6 => {
                (self.pc, self.landed) = (v, true);
                *left = true;
            }
            8..=10 | 12 => {
                if self.port(n, Some(v), rom, left).is_none() {
                    self.pm[n - 8] = v;
                }
            }
            11 => {
                if self.port(11, Some(v), rom, left).is_none() {
                    self.xst = v;
                    self.pm[0] |= 1;
                }
            }
            14 => {
                if self.pmc_half {
                    (self.pmc_half, self.pmc_set) = (false, true);
                    self.pmc = self.pmc & 0xffff | (v as u32) << 16;
                } else {
                    self.pmc_half = true;
                    self.pmc = self.pmc & 0xffff_0000 | v as u32;
                }
            }
            15 => self.a = self.a & 0xffff_0000 | v as u32,
            _ => {}
        }
    }

    /// The data RAM address that pointer `p` with modifier `m` names, moving
    /// the pointer on. The last pointer of each bank is a fixed address.
    fn pointer(&mut self, p: usize, m: u32, writes: bool) -> usize {
        let bank = (p & 4) << 6;
        if p & 3 == 3 {
            return bank | m as usize;
        }
        let v = self.r[p];
        let by: u8 = match m {
            0 => 0,
            2 => 0xff,
            _ => 1,
        };
        // Only reads wrap within the block that the status register names.
        let wraps = self.st & 7;
        let mask = if m >= 2 && wraps != 0 && !writes { (1u8 << wraps) - 1 } else { 0xff };
        self.r[p] = v & !mask | v.wrapping_add(by) & mask;
        bank | v as usize
    }

    /// The word of program that the RAM cell at pointer `p` names, which then
    /// names the next one.
    fn indirect(&mut self, p: usize, m: u32, rom: &Rom) -> u16 {
        let cell = if p & 3 == 3 { (p & 4) << 6 | m as usize } else { (p & 4) << 6 | self.r[p] as usize };
        let at = self.ram[cell];
        self.ram[cell] = at.wrapping_add(1);
        self.program(rom, at)
    }

    fn flags(&mut self) {
        self.st &= 0x0fff;
        self.st |= ((self.a == 0) as u16) << 13 | ((self.a >> 31) as u16) << 15;
    }

    /// The arithmetic of the three bits `op`, on the accumulator.
    fn arithmetic(&mut self, op: u8, v: u32) {
        let (lv, a) = (self.st & 0x5000, self.a);
        match op {
            1 => self.a = a.wrapping_sub(v),
            3 => self.a = a.wrapping_sub(v),
            4 => self.a = a.wrapping_add(v),
            5 => self.a &= v,
            6 => self.a |= v,
            _ => self.a ^= v,
        }
        self.flags();
        if op >= 5 {
            self.st |= lv;
        }
        // A comparison keeps the accumulator.
        if op == 3 {
            self.a = a;
        }
    }

    fn condition(&self, low: u32, f: bool) -> bool {
        match low >> 4 & 15 {
            0 => true,
            5 => (self.st & 0x2000 != 0) == f,
            7 => (self.st & 0x8000 != 0) == f,
            _ => false,
        }
    }

    /// Execute one instruction whose upper byte is `H`, the program counter
    /// being at it.
    #[inline]
    fn execute<const H: u8>(&mut self, rom: &Rom, low: u32) -> bool {
        self.landed = false;
        self.pc = self.pc.wrapping_add(1);
        let mut left = false;
        let j = (H & 1) as usize;
        let (d, s) = ((low >> 4 & 15) as usize, (low & 15) as usize);
        let p = j * 4 + (low & 3) as usize;
        let m = low >> 2 & 3;
        match H >> 1 {
            0x00 => match (H, low) {
                (0, 0) => {}
                (0, 0x37) => self.a = self.product(),
                (0, 0x65) => {
                    self.pc = self.pop();
                    (self.landed, left) = (true, true);
                }
                (0, _) => {
                    // Reading `AL` for nothing makes `PMC` start over.
                    if low == 0x0f {
                        (self.pmc_half, self.pmc_set) = (false, false);
                    }
                    let v = self.read(s, rom, &mut left);
                    self.write(d, v, rom, &mut left);
                }
                _ => {}
            },
            0x01 => {
                let at = self.pointer(p, m, false);
                let v = self.ram[at];
                self.write(d, v, rom, &mut left);
            }
            0x02 => {
                let v = self.read(d, rom, &mut left);
                let at = self.pointer(p, m, true);
                self.ram[at] = v;
            }
            0x03 => self.a = self.a & 0xffff | (self.ram[j << 8 | low as usize] as u32) << 16,
            0x04 => {
                let v = self.fetch(rom);
                self.write(d, v, rom, &mut left);
            }
            0x05 => {
                let v = self.indirect(p, m, rom);
                self.write(d, v, rom, &mut left);
            }
            0x06 => {
                let v = self.fetch(rom);
                let at = self.pointer(p, m, true);
                self.ram[at] = v;
            }
            0x07 => self.ram[j << 8 | low as usize] = (self.a >> 16) as u16,
            0x09 => {
                let v = self.r[p] as u16;
                self.write(d, v, rom, &mut left);
            }
            0x0a => {
                let v = self.read(d, rom, &mut left);
                self.r[p] = v as u8;
            }
            0x0c..=0x0f => self.r[(H & 7) as usize] = low as u8,
            0x25 => {
                let v = self.program(rom, (self.a >> 16) as u16);
                self.write(d, v, rom, &mut left);
            }
            // Call and branch.
            0x24 | 0x26 => {
                let to = self.fetch(rom);
                if self.condition(low, H & 1 != 0) {
                    if H >> 1 == 0x24 {
                        self.push(self.pc);
                    }
                    (self.pc, self.landed, left) = (to, true, true);
                }
            }
            0x48 => {
                if self.condition(low, H & 1 != 0) {
                    match low & 7 {
                        2 => self.a = (self.a as i32 >> 1) as u32,
                        3 => self.a <<= 1,
                        6 => self.a = self.a.wrapping_neg(),
                        7 => self.a = (self.a as i32).wrapping_abs() as u32,
                        _ => {}
                    }
                    self.flags();
                }
            }
            // Multiply and accumulate: the product of what was loaded before.
            0x1b | 0x4b | 0x5b => {
                let product = self.product();
                match H >> 1 {
                    0x1b => self.a = self.a.wrapping_sub(product),
                    0x4b => self.a = self.a.wrapping_add(product),
                    _ => self.a = 0,
                }
                let lv = if H >> 1 == 0x5b { 0 } else { self.st & 0x5000 };
                self.flags();
                self.st |= lv;
                let at = self.pointer((low & 3) as usize, m, false);
                self.x = self.ram[at];
                let at = self.pointer(4 + (low >> 4 & 3) as usize, low >> 6 & 3, false);
                self.y = self.ram[at];
            }
            // The arithmetic group: the operation in the upper three bits,
            // where its operand comes from in the next four.
            _ => {
                let (op, from) = (H >> 5, H >> 1 & 15);
                if matches!(op, 1 | 3..=7) {
                    let high = |v: u16| (v as u32) << 16;
                    let v = match from {
                        0 if s == 3 => Some(self.a),
                        0 if s == 7 => Some(self.product()),
                        0 => Some(high(self.read(s, rom, &mut left))),
                        1 => {
                            let at = self.pointer(p, m, false);
                            Some(high(self.ram[at]))
                        }
                        3 => Some(high(self.ram[j << 8 | low as usize])),
                        4 => Some(high(self.fetch(rom))),
                        5 => Some(high(self.indirect(p, m, rom))),
                        9 => Some(high(self.r[p] as u16)),
                        12 => Some(high(low as u16)),
                        _ => None,
                    };
                    if let Some(v) = v {
                        self.arithmetic(op, v);
                    }
                }
            }
        }
        left
    }
}

/// # Safety
/// `c` must point to an [`Svp`] and `rom` to its [`Rom`].
unsafe extern "C" fn step<const H: u8>(c: *mut c_void, rom: *const c_void, low: u32) -> bool {
    (*(c as *mut Svp)).execute::<H>(&*(rom as *const Rom), low)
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
pub static blrt_svp_steps: [Step; 256] = row!(
    0x00 0x10 0x20 0x30 0x40 0x50 0x60 0x70 0x80 0x90 0xa0 0xb0 0xc0 0xd0 0xe0 0xf0
);

impl Chip for Svp {
    type Env = Rom;
    const KIND: u32 = 2;
    const NAME: &'static str = "SVP";

    fn running(&self) -> bool {
        true
    }

    fn position(&self, rom: &Rom) -> Option<usize> {
        let pc = self.pc as usize;
        if pc < IRAM {
            return Some(IN_RAM | (self.contents as usize) << 10 | pc);
        }
        (pc * 2 < rom.0.len()).then_some(pc * 2)
    }

    fn step(&mut self, rom: &Rom) {
        if (self.pc as usize) < IRAM && self.landed {
            if let Some(images) = &mut self.images {
                if images.len() < MAX_IMAGES {
                    images.entry(self.contents).or_insert_with(|| self.iram.clone());
                }
            }
        }
        let op = self.program(rom, self.pc);
        // SAFETY: the pointers are to the types the table is for.
        unsafe {
            blrt_svp_steps[(op >> 8) as usize](self as *mut Svp as *mut c_void, rom as *const Rom as *const c_void, op as u32 & 0xff)
        };
    }

    fn landed(&self) -> bool {
        self.landed
    }
}

/// The block at a place that [`Chip::position`] gave.
pub fn decode(rom: &[u8], images: &BTreeMap<u32, Vec<u16>>, start: usize) -> Code {
    let (mut instructions, mut next) = (vec![], vec![]);
    let image = (start & IN_RAM != 0).then(|| images.get(&((start >> 10 & 0x1f_ffff) as u32))).flatten();
    // Words are numbered as the program counter has them.
    let mut at = if start & IN_RAM != 0 { start & (IRAM - 1) } else { start / 2 };
    let base = if start & IN_RAM != 0 { start & !(IRAM - 1) } else { 0 };
    let word = |at: usize| match (start & IN_RAM != 0, image) {
        (true, Some(i)) => i.get(at).copied(),
        (true, None) => None,
        _ => rom.get(at * 2..at * 2 + 2).map(|b| u16::from_be_bytes([b[0], b[1]])),
    };
    // A branch into the other kind of memory cannot be followed.
    let place = |to: usize| {
        if start & IN_RAM != 0 {
            (to < IRAM).then_some(base | to)
        } else {
            (to >= IRAM).then_some(to * 2)
        }
    };
    while let Some(op) = word(at) {
        let (high, low) = (op >> 8, op & 0xff);
        let here = if start & IN_RAM != 0 { base | at } else { at * 2 };
        instructions.push((high as u32, low as u32, here));
        let group = high >> 1;
        let immediate = matches!(group, 0x04 | 0x06 | 0x24 | 0x26) || high & 0x1e == 0x08 && matches!(high >> 5, 1 | 3..=7);
        let after = at + 1 + immediate as usize;
        let conditional = low >> 4 & 15 != 0;
        match group {
            0x24 | 0x26 => {
                next.extend(word(at + 1).and_then(|to| place(to as usize)));
                if group == 0x24 || conditional {
                    next.extend(place(after));
                }
                break;
            }
            0x00 if op == 0x0065 => break,
            // A write to the program counter.
            0x00 | 0x01 | 0x04 | 0x05 | 0x09 | 0x25 if low >> 4 == 6 => {
                if group == 0x04 {
                    next.extend(word(at + 1).and_then(|to| place(to as usize)));
                }
                break;
            }
            _ => {}
        }
        at = after;
        if instructions.len() >= LONGEST {
            next.extend(place(at));
            break;
        }
    }
    Code { instructions, next }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rom_with(code: &[u16]) -> Rom {
        let mut rom = vec![0; 0x2000];
        for (n, w) in code.iter().enumerate() {
            rom[0x800 + n * 2..0x802 + n * 2].copy_from_slice(&w.to_be_bytes());
        }
        Rom(rom)
    }

    #[test]
    fn counts_multiplies_and_writes_to_dram() {
        let rom = rom_with(&[
            // ld a, 0; add a, 3; cmp a, 30; bra nz back
            0x0830, 0x0000, 0x9803, 0x781e, 0x4c50, 0x0402, //
            // ld x, 100; ld y, a; ld a, p
            0x0810, 100, 0x0023, 0x0037, //
            // Point PM4 at the start of DRAM and write AL there.
            0x08e0, 0x0000, 0x08e0, 0x0818, 0x00c0, 0x00cf, //
            // bra self
            0x4c00, 0x0410,
        ]);
        let mut s = Svp::default();
        for _ in 0..100 {
            s.step(&rom);
        }
        assert_eq!((s.a, s.dram[0]), (6000, 6000));
    }

    #[test]
    fn decodes_blocks_with_immediates() {
        let rom = rom_with(&[0x0830, 0x0000, 0x9803, 0x781e, 0x4c50, 0x0402]);
        let b = decode(&rom.0, &BTreeMap::new(), 0x800);
        // Where an instruction is, as the next block's `next` counts.
        let want = [(0x08, 0x30, 0x800), (0x98, 0x03, 0x804), (0x78, 0x1e, 0x806), (0x4c, 0x50, 0x808)];
        assert_eq!(b.instructions, want);
        assert_eq!(b.next, [0x804, 0x80c]);
    }
}
