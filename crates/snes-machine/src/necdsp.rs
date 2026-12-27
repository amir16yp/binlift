//! The NEC signal processors: the uPD7725 of the DSP-1 to DSP-4 cartridges and
//! the uPD96050 of the ST010 and ST011.
//!
//! Their program and tables are inside the chip, so they come from a firmware
//! dump. It never changes, so all of it that execution can reach is
//! recompiled. Where the descriptions differ on the overflow flags, this does
//! as `ares` does.

use lift_runtime::chip::{Chip, Code, Step};
use std::collections::BTreeSet;
use std::ffi::c_void;

/// Longer stretches of code are split.
const LONGEST: usize = 64;

/// The inside of one chip.
pub struct Firmware {
    program: Vec<u32>,
    data: Vec<u16>,
    /// The larger uPD96050.
    pub large: bool,
}

impl Firmware {
    /// From a dump: the program in words of 24 bits, then the data in words of
    /// 16, little-endian or, as older dumps are, big-endian.
    pub fn parse(dump: &[u8]) -> Option<Firmware> {
        let (program, data, large) = match dump.len() {
            0x2000 => (2048, 1024, false),
            0xd000 => (16384, 2048, true),
            _ => return None,
        };
        // Every program begins by waiting for the console.
        let big = dump[..12].chunks(3).any(|w| w[0] == 0x97 && w[1] == 0xc0);
        let (code, rest) = dump.split_at(program * 3);
        let word = |w: &[u8]| {
            let w = [w[0], w[1], w[2]].map(u32::from);
            if big {
                w[0] << 16 | w[1] << 8 | w[2]
            } else {
                w[2] << 16 | w[1] << 8 | w[0]
            }
        };
        let short = |w: &[u8]| if big { u16::from_be_bytes([w[0], w[1]]) } else { u16::from_le_bytes([w[0], w[1]]) };
        debug_assert_eq!(rest.len(), data * 2);
        Some(Firmware { program: code.chunks(3).map(word).collect(), data: rest.chunks(2).map(short).collect(), large })
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Flags {
    ov0: bool,
    ov1: bool,
    z: bool,
    c: bool,
    s0: bool,
    s1: bool,
}

/// Bits of the status register.
const RQM: u16 = 0x8000;
const DRS: u16 = 0x1000;
const DRC: u16 = 0x0400;

#[derive(Clone, PartialEq, Default)]
pub struct Dsp {
    pub ram: Vec<u16>,
    large: bool,
    pc: u16,
    stack: [u16; 8],
    sp: u8,
    rp: u16,
    dp: u16,
    k: u16,
    l: u16,
    acc: [u16; 2],
    flags: [Flags; 2],
    tr: u16,
    trb: u16,
    dr: u16,
    sr: u16,
    so: u16,
    /// Set while it can only wait for the console.
    waiting: bool,
    landed: bool,
}

impl Dsp {
    pub fn new(large: bool) -> Dsp {
        Dsp { ram: vec![0; if large { 2048 } else { 256 }], large, rp: 0x3ff, landed: true, ..Dsp::default() }
    }

    /// The console reads the status register.
    pub fn status(&self) -> u8 {
        (self.sr >> 8) as u8
    }

    /// The console takes a byte from the data register, or gives one.
    fn transfer(&mut self, v: Option<u8>) -> u8 {
        self.waiting = false;
        let high = self.sr & (DRC | DRS) == DRS;
        if self.sr & DRC == 0 {
            self.sr ^= DRS;
        }
        // A byte, or the second of two, completes it.
        if self.sr & DRC != 0 || high {
            self.sr &= !RQM;
        }
        let shift = if high { 8 } else { 0 };
        if let Some(v) = v {
            self.dr = self.dr & !(0xff << shift) | (v as u16) << shift;
        }
        (self.dr >> shift) as u8
    }

    pub fn read_data(&mut self) -> u8 {
        self.transfer(None)
    }

    pub fn write_data(&mut self, v: u8) {
        self.transfer(Some(v));
    }

    fn product(&self) -> i32 {
        (self.k as i16 as i32) * (self.l as i16 as i32)
    }

    fn ram_at(&self, a: u16) -> usize {
        a as usize & (self.ram.len() - 1)
    }

    fn table(&self, f: &Firmware) -> u16 {
        f.data[self.rp as usize & (f.data.len() - 1)]
    }

    fn source(&mut self, n: u32, f: &Firmware) -> u16 {
        match n {
            0 => self.trb,
            1 => self.acc[0],
            2 => self.acc[1],
            3 => self.tr,
            4 => self.dp,
            5 => self.rp,
            6 => self.table(f),
            7 => 0x8000 - self.flags[0].s1 as u16,
            8 => {
                self.sr |= RQM;
                self.dr
            }
            9 => self.dr,
            10 => self.sr,
            13 => self.k,
            14 => self.l,
            15 => self.ram[self.ram_at(self.dp)],
            // The serial port is not wired up.
            _ => 0,
        }
    }

    fn destination(&mut self, n: u32, v: u16, f: &Firmware) {
        match n {
            1 => self.acc[0] = v,
            2 => self.acc[1] = v,
            3 => self.tr = v,
            4 => self.dp = v & (self.ram.len() - 1) as u16,
            5 => self.rp = v & (f.data.len() - 1) as u16,
            6 => {
                self.dr = v;
                self.sr |= RQM;
            }
            7 => self.sr = self.sr & !0x6f83 | v & 0x6f83,
            8 | 9 => self.so = v,
            10 => self.k = v,
            11 => (self.k, self.l) = (v, self.table(f)),
            12 => (self.l, self.k) = (v, self.ram[self.ram_at(self.dp | 0x40)]),
            13 => self.l = v,
            14 => self.trb = v,
            15 => {
                let at = self.ram_at(self.dp);
                self.ram[at] = v;
            }
            _ => {}
        }
    }

    fn arithmetic(&mut self, op: u32, operand: u16, which: usize) {
        let q = self.acc[which];
        let other = self.flags[which ^ 1].c as u16;
        let p = if matches!(op, 8 | 9) { 1 } else { operand };
        let r = match op {
            1 => q | p,
            2 => q & p,
            3 => q ^ p,
            4 | 8 => q.wrapping_sub(p),
            5 | 9 => q.wrapping_add(p),
            6 => q.wrapping_sub(p).wrapping_sub(other),
            7 => q.wrapping_add(p).wrapping_add(other),
            10 => !q,
            11 => (q >> 1) | q & 0x8000,
            12 => q << 1 | other,
            13 => q << 2 | 3,
            14 => q << 4 | 15,
            _ => q.rotate_left(8),
        };
        let mut f = self.flags[which];
        f.z = r == 0;
        f.s0 = r & 0x8000 != 0;
        if !f.ov1 {
            f.s1 = f.s0;
        }
        if matches!(op, 4..=9) {
            let overflows = (q ^ r) & (p ^ if op & 1 != 0 { r } else { q });
            f.ov0 = overflows & 0x8000 != 0;
            f.c = (q ^ p ^ r ^ overflows) & 0x8000 != 0;
            f.ov1 = if f.ov0 && f.ov1 { f.s0 == f.s1 } else { f.ov0 || f.ov1 };
        } else {
            (f.ov0, f.ov1) = (false, false);
            f.c = match op {
                11 => q & 1 != 0,
                12 => q & 0x8000 != 0,
                _ => false,
            };
        }
        self.acc[which] = r;
        self.flags[which] = f;
    }

    fn jump(&mut self, w: u32) -> bool {
        let condition = w >> 13 & 0x1ff;
        let na = (w >> 2 & 0x7ff) as u16;
        let near = if self.large { self.pc & 0x2000 | ((w & 3) as u16) << 11 | na } else { na };
        let low_dp = self.dp & 15;
        let (taken, to, call) = match condition {
            0x000 => (true, self.so, false),
            0x100 => (true, near & !0x2000, false),
            0x101 => (true, near | 0x2000, false),
            0x140 => (true, near & !0x2000, true),
            0x141 => (true, near | 0x2000, true),
            0x080..=0x0af => {
                let n = (condition - 0x80) >> 1;
                let f = self.flags[(n >> 1 & 1) as usize];
                let flag = [f.c, f.z, f.ov0, f.ov1, f.s0, f.s1][(n >> 2) as usize];
                (flag == (n & 1 != 0), near, false)
            }
            0x0b0 => (low_dp == 0, near, false),
            0x0b1 => (low_dp != 0, near, false),
            0x0b2 => (low_dp == 15, near, false),
            0x0b3 => (low_dp != 15, near, false),
            // Nothing is ever acknowledged on the serial port.
            0x0b4 | 0x0b8 => (true, near, false),
            0x0bc => (self.sr & RQM == 0, near, false),
            0x0be => (self.sr & RQM != 0, near, false),
            _ => (false, near, false),
        };
        if !taken {
            return false;
        }
        if call {
            let depth = if self.large { 8 } else { 4 };
            self.stack[self.sp as usize] = self.pc;
            self.sp = (self.sp + 1) % depth;
        }
        // A loop that waits for the console gets nothing done until it comes.
        if matches!(condition, 0x0bc | 0x0be) && to == self.pc.wrapping_sub(1) {
            self.waiting = true;
        }
        (self.pc, self.landed) = (to, true);
        true
    }

    /// Execute one instruction whose upper byte is `H`, the program counter
    /// being at it.
    #[inline]
    fn execute<const H: u8>(&mut self, f: &Firmware, w: u32) -> bool {
        self.landed = false;
        self.pc = (self.pc + 1) & (f.program.len() - 1) as u16;
        match H >> 6 {
            2 => return self.jump(w),
            3 => {
                self.destination(w & 15, (w >> 6) as u16, f);
                return false;
            }
            _ => {}
        }
        let (source, to) = (w >> 4 & 15, w & 15);
        let bus = self.source(source, f);
        let op = (H & 15) as u32;
        if op != 0 {
            let operand = match H >> 4 & 3 {
                0 => self.ram[self.ram_at(self.dp)],
                1 => bus,
                2 => (self.product() >> 15) as u16,
                _ => (self.product() << 1) as u16,
            };
            self.arithmetic(op, operand, (w >> 15 & 1) as usize);
        }
        self.destination(to, bus, f);
        if to != 4 {
            let low = match w >> 13 & 3 {
                1 => self.dp.wrapping_add(1) & 15,
                2 => self.dp.wrapping_sub(1) & 15,
                3 => 0,
                _ => self.dp & 15,
            };
            self.dp = (self.dp & !15 | low) ^ ((w >> 9 & 15) as u16) << 4;
            self.dp &= (self.ram.len() - 1) as u16;
        }
        if to != 5 && w & 0x100 != 0 {
            self.rp = self.rp.wrapping_sub(1) & (f.data.len() - 1) as u16;
        }
        if H >> 6 == 1 {
            let depth = if self.large { 8 } else { 4 };
            self.sp = (self.sp + depth - 1) % depth;
            (self.pc, self.landed) = (self.stack[self.sp as usize], true);
            return true;
        }
        false
    }
}

/// # Safety
/// `c` must point to a [`Dsp`] and `f` to its [`Firmware`].
unsafe extern "C" fn step<const H: u8>(c: *mut c_void, f: *const c_void, w: u32) -> bool {
    (*(c as *mut Dsp)).execute::<H>(&*(f as *const Firmware), w)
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
pub static blrt_dsp_steps: [Step; 256] = row!(
    0x00 0x10 0x20 0x30 0x40 0x50 0x60 0x70 0x80 0x90 0xa0 0xb0 0xc0 0xd0 0xe0 0xf0
);

impl Chip for Dsp {
    type Env = Firmware;
    const KIND: u32 = 3;
    const NAME: &'static str = "DSP";

    fn running(&self) -> bool {
        !self.waiting
    }

    fn position(&self, _: &Firmware) -> Option<usize> {
        Some(self.pc as usize)
    }

    fn step(&mut self, f: &Firmware) {
        let w = f.program[self.pc as usize % f.program.len()];
        // SAFETY: the pointers are to the types the table is for.
        unsafe { blrt_dsp_steps[(w >> 16) as usize](self as *mut Dsp as *mut c_void, f as *const Firmware as *const c_void, w) };
    }

    fn landed(&self) -> bool {
        self.landed
    }
}

/// Where blocks begin: the reset, what jumps name, what follows them, and what
/// a trial run `seen`.
pub fn leaders(f: &Firmware, seen: &BTreeSet<usize>) -> BTreeSet<usize> {
    let mut out: BTreeSet<usize> = seen.clone();
    out.insert(0);
    for (at, &w) in f.program.iter().enumerate() {
        match w >> 22 {
            2 => {
                let near = (at & 0x2000) | (w as usize & 3) << 11 | (w >> 2 & 0x7ff) as usize;
                match w >> 13 & 0x1ff {
                    0x101 | 0x141 => out.insert(near | 0x2000),
                    0x100 | 0x140 => out.insert(near & !0x2000),
                    _ => out.insert(if f.large { near } else { near & 0x7ff }),
                };
                out.insert(at + 1);
            }
            1 => {
                out.insert(at + 1);
            }
            _ => {}
        }
    }
    out.retain(|&a| a < f.program.len());
    out
}

pub fn decode(f: &Firmware, start: usize) -> Code {
    let mut instructions = vec![];
    for at in start..f.program.len() {
        let w = f.program[at];
        instructions.push((w >> 16, w, at));
        if matches!(w >> 22, 1 | 2) || instructions.len() >= LONGEST {
            break;
        }
    }
    let next = if instructions.len() >= LONGEST { vec![start + LONGEST] } else { vec![] };
    Code { instructions, next }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(imm: u16, to: u32) -> u32 {
        3 << 22 | (imm as u32) << 6 | to
    }

    fn operation(op: u32, p: u32, source: u32, to: u32) -> u32 {
        p << 20 | op << 16 | source << 4 | to
    }

    fn jump(condition: u32, to: u32) -> u32 {
        2 << 22 | condition << 13 | to << 2
    }

    /// A program that doubles what it is given, plus one.
    pub fn doubler() -> Vec<u8> {
        let program = [
            jump(0x0be, 0),
            load(0, 6),             // ask for a word
            jump(0x0be, 2),
            operation(0, 0, 8, 1),  // a = dr
            operation(5, 1, 1, 0),  // a += a
            operation(9, 0, 0, 0),  // a += 1
            operation(0, 0, 1, 6),  // dr = a
            jump(0x0be, 7),
            jump(0x100, 1),
        ];
        let mut dump = vec![0; 0x2000];
        for (n, w) in program.iter().enumerate() {
            dump[n * 3..n * 3 + 3].copy_from_slice(&w.to_le_bytes()[..3]);
        }
        dump
    }

    fn run(d: &mut Dsp, f: &Firmware) {
        for _ in 0..50 {
            if d.running() {
                d.step(f);
            }
        }
    }

    #[test]
    fn talks_to_the_console() {
        let f = Firmware::parse(&doubler()).unwrap();
        let mut d = Dsp::new(false);
        run(&mut d, &f);
        // It waits for the console to take what reset left in DR.
        for (give, want) in [(5u16, 11u16), (1000, 2001)] {
            while d.status() & 0x80 == 0 {
                run(&mut d, &f);
            }
            d.write_data(give as u8);
            d.write_data((give >> 8) as u8);
            run(&mut d, &f);
            let got = d.read_data() as u16 | (d.read_data() as u16) << 8;
            assert_eq!(got, want);
            run(&mut d, &f);
        }
    }

    #[test]
    fn overflow_and_carry() {
        let mut d = Dsp::new(false);
        d.acc[0] = 0x7fff;
        d.arithmetic(5, 1, 0);
        let f = d.flags[0];
        assert!(f.ov0 && f.ov1 && !f.c && f.s0 && !f.z);
        d.acc[0] = 0;
        d.arithmetic(4, 1, 0);
        assert!(d.flags[0].c && !d.flags[0].ov0 && d.acc[0] == 0xffff);
    }
}
