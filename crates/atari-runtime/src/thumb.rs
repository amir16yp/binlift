//! The ARM7TDMI of a Harmony cartridge, which runs only Thumb code. Its
//! program is in the cartridge's ROM, so it is recompiled.

use lift_runtime::chip::{Chip, Code, Step};
use std::collections::BTreeSet;
use std::ffi::c_void;

const RAM_BASE: u32 = 0x4000_0000;
/// Longer stretches of code are split.
const LONGEST: usize = 64;

/// The cartridge's ROM.
pub struct Rom {
    pub bytes: Vec<u8>,
    /// Where the driver's functions are, which are ARM code that C calls.
    pub calls: u32,
}

impl Rom {
    fn half(&self, at: usize) -> u16 {
        self.bytes.get(at..at + 2).map_or(0xde00, |b| u16::from_le_bytes([b[0], b[1]]))
    }
}

/// What C asks the driver to do, for the music.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Voices {
    pub frequency: [u32; 3],
    pub counter: [u32; 3],
    pub size: [u32; 3],
}

#[derive(Clone, PartialEq, Default)]
pub struct Thumb {
    pub r: [u32; 16],
    n: bool,
    z: bool,
    c: bool,
    v: bool,
    pub ram: Vec<u8>,
    pub voices: Voices,
    /// The second timer: whether it counts, and its value.
    pub timer_control: u32,
    pub timer: u32,
    running: bool,
    landed: bool,
}

impl Thumb {
    pub fn new(ram: usize) -> Thumb {
        Thumb { ram: vec![0; ram], voices: Voices { size: [27; 3], ..Voices::default() }, ..Thumb::default() }
    }

    /// Enter the C code.
    pub fn call(&mut self, entry: u32, stack: u32, base: u32) {
        (self.r[13], self.r[14], self.r[15]) = (stack, base, entry);
        (self.n, self.z, self.c, self.v) = (false, false, false, false);
        (self.running, self.landed) = (true, true);
    }

    pub fn stop(&mut self) {
        self.running = false;
    }

    fn load8(&self, rom: &Rom, a: u32) -> u8 {
        let from = if a >= RAM_BASE { &self.ram } else { &rom.bytes };
        let at = if a >= RAM_BASE { a - RAM_BASE } else { a };
        from.get(at as usize).copied().unwrap_or(0)
    }

    fn load(&mut self, rom: &Rom, a: u32, size: u32) -> u32 {
        let a = a & !(size - 1);
        match a {
            0xe000_8004 => self.timer_control,
            0xe000_8008 => self.timer,
            0xe000_0000.. => 0,
            _ => (0..size).fold(0, |v, n| v | (self.load8(rom, a + n) as u32) << (8 * n)),
        }
    }

    fn store(&mut self, a: u32, size: u32, v: u32) {
        let a = a & !(size - 1);
        match a {
            0xe000_8004 => self.timer_control = v,
            0xe000_8008 => self.timer = v,
            _ => {
                for n in 0..size {
                    let at = (a.wrapping_add(n)).wrapping_sub(RAM_BASE) as usize;
                    if let Some(b) = self.ram.get_mut(at) {
                        *b = (v >> (8 * n)) as u8;
                    }
                }
            }
        }
    }

    fn set_nz(&mut self, v: u32) {
        (self.n, self.z) = (v >> 31 != 0, v == 0);
    }

    fn add(&mut self, a: u32, b: u32, carry: bool) -> u32 {
        let wide = a as u64 + b as u64 + carry as u64;
        let r = wide as u32;
        self.set_nz(r);
        self.c = wide >> 32 != 0;
        self.v = (!(a ^ b) & (a ^ r)) >> 31 != 0;
        r
    }

    fn sub(&mut self, a: u32, b: u32) -> u32 {
        self.add(a, !b, true)
    }

    /// The shifts, by `by` of 0 to 255: kinds are left, right, arithmetic and
    /// rotation.
    fn shift(&mut self, kind: u32, v: u32, by: u32) -> u32 {
        if by == 0 {
            self.set_nz(v);
            return v;
        }
        let (r, out) = match kind {
            0 => (if by < 32 { v << by } else { 0 }, by <= 32 && v >> (32 - by) & 1 != 0),
            1 => (if by < 32 { v >> by } else { 0 }, by <= 32 && v >> (by - 1) & 1 != 0),
            2 => ((v as i32 >> by.min(31)) as u32, v >> (by - 1).min(31) & 1 != 0),
            _ => {
                let r = v.rotate_right(by & 31);
                (r, r >> 31 != 0)
            }
        };
        self.c = out;
        self.set_nz(r);
        r
    }

    fn passes(&self, condition: u32) -> bool {
        let yes = match condition >> 1 {
            0 => self.z,
            1 => self.c,
            2 => self.n,
            3 => self.v,
            4 => self.c && !self.z,
            5 => self.n == self.v,
            _ => !self.z && self.n == self.v,
        };
        yes != (condition & 1 != 0)
    }

    /// A register as an operand: the program counter reads ahead. `next` is
    /// the address after the instruction.
    fn get(&self, n: u32, next: u32) -> u32 {
        if n == 15 {
            next.wrapping_add(2)
        } else {
            self.r[n as usize]
        }
    }

    fn goto(&mut self, to: u32) {
        (self.r[15], self.landed) = (to & !1, true);
    }

    /// A branch to ARM code at `at`, among the driver's functions. They begin on
    /// a multiple of sixteen, four bytes each.
    fn leave(&mut self, at: u32) {
        let function = at & 15;
        let n = (self.r[2] as usize).min(2);
        match function >> 2 {
            0 => self.voices.frequency[n] = self.r[3],
            1 => self.voices.counter[n] = 0,
            2 => self.r[2] = self.voices.counter[n],
            _ => self.voices.size[n] = self.r[3],
        }
        let back = self.r[14];
        self.goto(back);
    }

    /// Execute one instruction whose upper byte is `H`, the program counter
    /// being at it.
    #[inline]
    fn execute<const H: u8>(&mut self, rom: &Rom, w: u32) -> bool {
        self.landed = false;
        let next = self.r[15].wrapping_add(2);
        self.r[15] = next;
        let (d, s, m) = ((w & 7) as usize, (w >> 3 & 7) as usize, (w >> 6 & 7) as usize);
        let (top, imm) = ((w >> 8 & 7) as usize, w & 0xff);
        let five = w >> 6 & 31;
        match H {
            0x00..=0x17 => {
                // A shift by nothing to the right is one by 32.
                let by = if five == 0 && H >= 0x08 { 32 } else { five };
                let v = self.r[s];
                self.r[d] = self.shift((H >> 3) as u32, v, by);
            }
            0x18..=0x1f => {
                let b = if H & 4 != 0 { m as u32 } else { self.r[m] };
                let a = self.r[s];
                self.r[d] = if H & 2 != 0 { self.sub(a, b) } else { self.add(a, b, false) };
            }
            0x20..=0x27 => {
                self.r[top] = imm;
                self.set_nz(imm);
            }
            0x28..=0x2f => {
                self.sub(self.r[top], imm);
            }
            0x30..=0x37 => self.r[top] = self.add(self.r[top], imm, false),
            0x38..=0x3f => self.r[top] = self.sub(self.r[top], imm),
            0x40..=0x43 => {
                let (a, b) = (self.r[d], self.r[s]);
                let op = w >> 6 & 15;
                let r = match op {
                    0 | 8 => a & b,
                    1 => a ^ b,
                    2 => self.shift(0, a, b & 0xff),
                    3 => self.shift(1, a, b & 0xff),
                    4 => self.shift(2, a, b & 0xff),
                    5 => self.add(a, b, self.c),
                    6 => self.add(a, !b, self.c),
                    7 => self.shift(3, a, b & 0xff),
                    9 => self.sub(0, b),
                    10 => self.sub(a, b),
                    11 => self.add(a, b, false),
                    12 => a | b,
                    13 => a.wrapping_mul(b),
                    14 => a & !b,
                    _ => !b,
                };
                if matches!(op, 0 | 1 | 8 | 12..=15) {
                    self.set_nz(r);
                }
                if !matches!(op, 8 | 10 | 11) {
                    self.r[d] = r;
                }
            }
            0x44..=0x47 => {
                let (to, from) = (w & 7 | w >> 4 & 8, w >> 3 & 15);
                let v = self.get(from, next);
                match H {
                    0x45 => {
                        self.sub(self.get(to, next), v);
                    }
                    0x47 => {
                        if w & 0x80 != 0 {
                            self.r[14] = next | 1;
                        }
                        if v & 1 != 0 {
                            self.goto(v);
                        } else if next.wrapping_sub(2).wrapping_sub(rom.calls) < 16 {
                            self.leave(next.wrapping_sub(2));
                        } else {
                            self.running = false;
                            self.landed = true;
                        }
                    }
                    _ => {
                        let r = if H == 0x44 { self.get(to, next).wrapping_add(v) } else { v };
                        if to == 15 {
                            self.goto(r);
                        } else {
                            self.r[to as usize] = r;
                        }
                    }
                }
            }
            0x48..=0x4f => {
                let at = (next.wrapping_add(2) & !3).wrapping_add(imm * 4);
                self.r[top] = self.load(rom, at, 4);
            }
            0x50..=0x5f => {
                let at = self.r[s].wrapping_add(self.r[m]);
                match w >> 9 & 7 {
                    0 => self.store(at, 4, self.r[d]),
                    1 => self.store(at, 2, self.r[d]),
                    2 => self.store(at, 1, self.r[d]),
                    3 => self.r[d] = self.load(rom, at, 1) as i8 as u32,
                    4 => self.r[d] = self.load(rom, at, 4),
                    5 => self.r[d] = self.load(rom, at, 2),
                    6 => self.r[d] = self.load(rom, at, 1),
                    _ => self.r[d] = self.load(rom, at, 2) as i16 as u32,
                }
            }
            0x60..=0x8f => {
                let size = match H >> 4 {
                    6 => 4,
                    7 => 1,
                    _ => 2,
                };
                let at = self.r[s].wrapping_add(five * size);
                if H & 8 != 0 {
                    self.r[d] = self.load(rom, at, size);
                } else {
                    self.store(at, size, self.r[d]);
                }
            }
            0x90..=0x9f => {
                let at = self.r[13].wrapping_add(imm * 4);
                if H & 8 != 0 {
                    self.r[top] = self.load(rom, at, 4);
                } else {
                    self.store(at, 4, self.r[top]);
                }
            }
            0xa0..=0xaf => {
                let from = if H & 8 != 0 { self.r[13] } else { next.wrapping_add(2) & !3 };
                self.r[top] = from.wrapping_add(imm * 4);
            }
            0xb0 => {
                let by = (w & 0x7f) * 4;
                self.r[13] = if w & 0x80 != 0 { self.r[13].wrapping_sub(by) } else { self.r[13].wrapping_add(by) };
            }
            0xb4 | 0xb5 => {
                let list = imm | (H as u32 & 1) << 14;
                let mut at = self.r[13].wrapping_sub(list.count_ones() * 4);
                self.r[13] = at;
                for n in 0..15 {
                    if list >> n & 1 != 0 {
                        self.store(at, 4, self.r[n]);
                        at = at.wrapping_add(4);
                    }
                }
            }
            0xbc | 0xbd => {
                let mut at = self.r[13];
                for n in 0..8 {
                    if imm >> n & 1 != 0 {
                        self.r[n] = self.load(rom, at, 4);
                        at = at.wrapping_add(4);
                    }
                }
                if H & 1 != 0 {
                    let to = self.load(rom, at, 4);
                    at = at.wrapping_add(4);
                    self.goto(to);
                }
                self.r[13] = at;
            }
            0xc0..=0xcf => {
                let mut at = self.r[top];
                for n in 0..8 {
                    if imm >> n & 1 != 0 {
                        if H & 8 != 0 {
                            self.r[n] = self.load(rom, at, 4);
                        } else {
                            self.store(at, 4, self.r[n]);
                        }
                        at = at.wrapping_add(4);
                    }
                }
                // A base that was loaded keeps what was loaded.
                if H & 8 == 0 || imm >> top & 1 == 0 {
                    self.r[top] = at;
                }
            }
            0xd0..=0xdd => {
                if self.passes(H as u32 & 15) {
                    self.goto(next.wrapping_add(2).wrapping_add((imm as i8 as i32 * 2) as u32));
                }
            }
            0xe0..=0xe7 => {
                let by = ((w << 21) as i32 >> 20) as u32;
                self.goto(next.wrapping_add(2).wrapping_add(by));
            }
            // The two halves of a call.
            0xf0..=0xf7 => self.r[14] = next.wrapping_add(2).wrapping_add(((w << 21) as i32 >> 9) as u32),
            0xf8..=0xff => {
                let to = self.r[14].wrapping_add((w & 0x7ff) * 2);
                self.r[14] = next | 1;
                self.goto(to);
            }
            _ => {
                self.running = false;
                self.landed = true;
            }
        }
        self.landed
    }
}


/// # Safety
/// `c` must point to a [`Thumb`] and `rom` to its [`Rom`].
unsafe extern "C" fn step<const H: u8>(c: *mut c_void, rom: *const c_void, w: u32) -> bool {
    (*(c as *mut Thumb)).execute::<H>(&*(rom as *const Rom), w)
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
pub static blrt_thumb_steps: [Step; 256] = row!(
    0x00 0x10 0x20 0x30 0x40 0x50 0x60 0x70 0x80 0x90 0xa0 0xb0 0xc0 0xd0 0xe0 0xf0
);

impl Chip for Thumb {
    type Env = Rom;
    const KIND: u32 = 5;
    const NAME: &'static str = "Harmony";

    fn running(&self) -> bool {
        self.running
    }

    fn position(&self, rom: &Rom) -> Option<usize> {
        let pc = self.r[15] as usize;
        (pc < rom.bytes.len()).then_some(pc)
    }

    fn step(&mut self, rom: &Rom) {
        let pc = self.r[15];
        let w = if pc >= RAM_BASE {
            let at = (pc - RAM_BASE) as usize;
            self.ram.get(at..at + 2).map_or(0xde00, |b| u16::from_le_bytes([b[0], b[1]]))
        } else {
            rom.half(pc as usize)
        };
        // SAFETY: the pointers are to the types the table is for.
        unsafe { blrt_thumb_steps[(w >> 8) as usize](self as *mut Thumb as *mut c_void, rom as *const Rom as *const c_void, w as u32) };
    }

    fn landed(&self) -> bool {
        self.landed
    }
}

/// Where the code starts: the C entry, and every word that looks like a
/// pointer to Thumb code, as function tables hold.
pub fn leaders(rom: &[u8], entry: u32) -> BTreeSet<usize> {
    let code = entry as usize..rom.len();
    let mut out: BTreeSet<usize> = rom[code.start.min(rom.len())..]
        .chunks_exact(4)
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()) as usize)
        .filter(|&p| p & 1 != 0 && code.contains(&p))
        .map(|p| p & !1)
        .collect();
    out.insert(entry as usize);
    out
}

pub fn decode(rom: &Rom, start: usize) -> Code {
    let (mut instructions, mut next) = (vec![], vec![]);
    let mut at = start;
    let mut call = None;
    while at + 2 <= rom.bytes.len() {
        let w = rom.half(at) as u32;
        let h = w >> 8;
        instructions.push((h, w, at));
        at += 2;
        let relative = |by: i32| (at + 2).checked_add_signed(by as isize);
        let leaves = match h {
            0xd0..=0xdd => {
                next.extend(relative((w & 0xff) as i8 as i32 * 2));
                next.push(at);
                true
            }
            0xe0..=0xe7 => {
                next.extend(relative((w << 21) as i32 >> 20));
                true
            }
            0xf0..=0xf7 => {
                call = relative((w << 21) as i32 >> 9);
                false
            }
            0xf8..=0xff => {
                next.extend(call.map(|c| c + (w as usize & 0x7ff) * 2));
                next.push(at);
                true
            }
            // Perhaps a call, made by setting the link register first.
            0x47 => {
                next.push(at);
                true
            }
            0x44 | 0x46 => w & 0x87 == 0x87,
            0xbd => true,
            0xde | 0xdf => true,
            _ => false,
        };
        if leaves {
            break;
        }
        if instructions.len() >= LONGEST {
            next.push(at);
            break;
        }
    }
    next.retain(|&n| n + 2 <= rom.bytes.len());
    Code { instructions, next }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Adds the numbers from 10 down, keeps the sum, and returns.
    pub const SUM: [u16; 8] = [
        0x2000, // movs r0, #0
        0x210a, // movs r1, #10
        0x1840, // adds r0, r0, r1
        0x3901, // subs r1, #1
        0xd1fc, // bne -4
        0x4a01, // ldr r2, [pc, #4]
        0x6010, // str r0, [r2]
        0x4770, // bx lr
    ];

    fn rom(code: &[u16]) -> Rom {
        let mut bytes: Vec<u8> = code.iter().flat_map(|h| h.to_le_bytes()).collect();
        bytes.resize(0x400, 0);
        Rom { bytes, calls: 0x300 }
    }

    #[test]
    fn runs_a_loop_and_returns() {
        let mut program = SUM.to_vec();
        program.extend([0x0100, 0x4000]);
        let rom = rom(&program);
        let mut t = Thumb::new(0x2000);
        t.call(0, 0x4000_1ffc, 0x800);
        for _ in 0..100 {
            if t.running() {
                t.step(&rom);
            }
        }
        assert!(!t.running());
        assert_eq!(t.ram[0x100], 55);
        assert_eq!(decode(&rom, 4).next, [4, 10]);
    }

    #[test]
    fn calls_the_driver() {
        // push {lr}; movs r2, #1; movs r3, #99; bl 0x300; pop {r0}; bx r0
        let mut rom = rom(&[0xb500, 0x2201, 0x2363, 0xf000, 0xf97b, 0xbc01, 0x4700]);
        // ldr r4, [pc]; bx r4, to ARM code
        rom.bytes[0x300..0x308].copy_from_slice(&[0x00, 0x4c, 0x20, 0x47, 0, 0, 0, 0]);
        let mut t = Thumb::new(0x2000);
        t.call(0, 0x4000_1ffc, 0x800);
        for _ in 0..100 {
            if t.running() {
                t.step(&rom);
            }
        }
        assert!(!t.running());
        assert_eq!(t.voices.frequency, [0, 99, 0]);
    }
}
