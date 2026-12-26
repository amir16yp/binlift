//! CPU state shared between generated code and the runtime.

use lift_core::{RegDesc, RegId, StateLayout, Ty};
use std::mem::offset_of;

pub const SP: u32 = 29;
pub const RA: u32 = 31;
pub const HI: RegId = RegId(32);
pub const LO: RegId = RegId(33);
pub const PC: RegId = RegId(34);
/// The first floating point register; the 32 follow each other.
pub const F0: u16 = 35;
/// The floating point control and status register.
pub const FCR31: RegId = RegId(F0 + 32);
/// Its condition bit, which `c.cond.s` sets and `bc1t` tests.
pub const FCR31_CONDITION: u32 = 23;
/// The condition bits of the vector unit, which `vcmp` sets and `bvt` tests.
pub const VCC: RegId = RegId(F0 + 33);

/// Interrupt enable bit (current) of the status register.
pub const SR_IEC: u32 = 1;
/// The interrupt line all PlayStation interrupts arrive on.
pub const SR_IM2: u32 = 1 << 10;

/// Generated code addresses these fields by offset; see [`REGISTERS`].
#[repr(C)]
#[derive(Clone, Debug, Default)]
pub struct MipsState {
    /// `r[0]` is never written.
    pub r: [u32; 32],
    pub hi: u32,
    pub lo: u32,
    pub pc: u32,
    pub budget: i32,
    pub depth: u32,
    /// Coprocessor 0: status, cause and exception return address.
    pub sr: u32,
    pub cause: u32,
    pub epc: u32,
    /// Coprocessor 1, which only the PSP has.
    pub f: [u32; 32],
    pub fcr31: u32,
    pub vcc: u32,
    /// Coprocessor 2 of the PSP.
    pub vfpu: crate::vfpu::Vfpu,
}

impl MipsState {
    pub fn reg(&self, r: RegId) -> u64 {
        (match r {
            HI => self.hi,
            LO => self.lo,
            PC => self.pc,
            FCR31 => self.fcr31,
            VCC => self.vcc,
            RegId(n) if n >= F0 => self.f[(n - F0) as usize],
            RegId(n) => self.r[n as usize],
        }) as u64
    }

    pub fn set_reg(&mut self, r: RegId, v: u64) {
        let v = v as u32;
        match r {
            HI => self.hi = v,
            LO => self.lo = v,
            PC => self.pc = v,
            RegId(0) => {}
            FCR31 => self.fcr31 = v,
            VCC => self.vcc = v,
            RegId(n) if n >= F0 => self.f[(n - F0) as usize] = v,
            RegId(n) => self.r[n as usize] = v,
        }
    }

    pub fn mfc0(&self, reg: u32) -> u32 {
        match reg {
            12 => self.sr,
            13 => self.cause,
            14 => self.epc,
            // Processor revision of the PlayStation.
            15 => 2,
            _ => 0,
        }
    }

    pub fn mtc0(&mut self, reg: u32, v: u32) {
        match reg {
            12 => self.sr = v,
            // Only the two software interrupt bits can be written.
            13 => self.cause = self.cause & !0x300 | v & 0x300,
            _ => {}
        }
    }

    /// Carry out an arithmetic, conversion or compare instruction of
    /// coprocessor 1, given as its word.
    pub fn fpu(&mut self, word: u32) {
        let (format, ft, fs, fd) = (word >> 21 & 31, word >> 16 & 31, word >> 11 & 31, word >> 6 & 31);
        let (fs, ft, fd) = (fs as usize, ft as usize, fd as usize);
        // The only other format is a signed integer, to be converted.
        if format == 20 {
            self.f[fd] = (self.f[fs] as i32 as f32).to_bits();
            return;
        }
        let (x, y) = (f32::from_bits(self.f[fs]), f32::from_bits(self.f[ft]));
        // What does not fit becomes the largest integer.
        let integer = |v: f32| if v.is_nan() || v >= 2147483648.0 { i32::MAX as u32 } else { v as i32 as u32 };
        let funct = word & 63;
        if funct >= 48 {
            let unordered = x.is_nan() || y.is_nan();
            let holds = funct & 1 != 0 && unordered || funct & 2 != 0 && x == y || funct & 4 != 0 && x < y;
            self.fcr31 = self.fcr31 & !(1 << FCR31_CONDITION) | (holds as u32) << FCR31_CONDITION;
            return;
        }
        self.f[fd] = match funct {
            0 => (x + y).to_bits(),
            1 => (x - y).to_bits(),
            2 => (x * y).to_bits(),
            3 => (x / y).to_bits(),
            4 => x.sqrt().to_bits(),
            5 => self.f[fs] & 0x7fff_ffff,
            6 => self.f[fs],
            7 => self.f[fs] ^ 0x8000_0000,
            12 => integer(x.round_ties_even()),
            13 => integer(x.trunc()),
            14 => integer(x.ceil()),
            15 => integer(x.floor()),
            // `cvt.w.s`, rounding as the control register says.
            36 => integer(match self.fcr31 & 3 {
                0 => x.round_ties_even(),
                1 => x.trunc(),
                2 => x.ceil(),
                _ => x.floor(),
            }),
            _ => return,
        };
    }

    /// Carry out an arithmetic instruction of the vector unit.
    pub fn vector(&mut self, word: u32) {
        self.vfpu.execute(word, &mut self.vcc)
    }
    pub fn mfv(&self, index: u32) -> u32 {
        self.vfpu.get(index, self.vcc)
    }
    pub fn mtv(&mut self, index: u32, v: u32) {
        self.vfpu.set(index, v, &mut self.vcc)
    }

    /// Return from exception: pop the interrupt enable and mode stack.
    pub fn rfe(&mut self) {
        self.sr = self.sr & !0xf | self.sr >> 2 & 0xf;
    }

    /// Push the interrupt enable and mode stack, as taking an exception does.
    pub fn push_mode(&mut self) {
        self.sr = self.sr & !0x3f | self.sr << 2 & 0x3f;
    }
}

const fn reg(name: &'static str, offset: usize) -> RegDesc {
    RegDesc { name, ty: Ty::I32, offset: offset as u32 }
}
const fn gpr(name: &'static str, n: usize) -> RegDesc {
    reg(name, offset_of!(MipsState, r) + 4 * n)
}

macro_rules! registers {
    ($($n:literal $name:literal),*) => {
        [$(gpr($name, $n),)* reg("hi", offset_of!(MipsState, hi)), reg("lo", offset_of!(MipsState, lo)),
         reg("pc", offset_of!(MipsState, pc)),
         fpr("f0", 0), fpr("f1", 1), fpr("f2", 2), fpr("f3", 3), fpr("f4", 4), fpr("f5", 5), fpr("f6", 6), fpr("f7", 7),
         fpr("f8", 8), fpr("f9", 9), fpr("f10", 10), fpr("f11", 11), fpr("f12", 12), fpr("f13", 13), fpr("f14", 14),
         fpr("f15", 15), fpr("f16", 16), fpr("f17", 17), fpr("f18", 18), fpr("f19", 19), fpr("f20", 20),
         fpr("f21", 21), fpr("f22", 22), fpr("f23", 23), fpr("f24", 24), fpr("f25", 25), fpr("f26", 26),
         fpr("f27", 27), fpr("f28", 28), fpr("f29", 29), fpr("f30", 30), fpr("f31", 31),
         reg("fcr31", offset_of!(MipsState, fcr31)), reg("vcc", offset_of!(MipsState, vcc))]
    };
}

const fn fpr(name: &'static str, n: usize) -> RegDesc {
    reg(name, offset_of!(MipsState, f) + 4 * n)
}

/// Index 0 to 31 are the general registers, by number.
pub static REGISTERS: [RegDesc; 69] = registers!(
    0 "zero", 1 "at", 2 "v0", 3 "v1", 4 "a0", 5 "a1", 6 "a2", 7 "a3",
    8 "t0", 9 "t1", 10 "t2", 11 "t3", 12 "t4", 13 "t5", 14 "t6", 15 "t7",
    16 "s0", 17 "s1", 18 "s2", 19 "s3", 20 "s4", 21 "s5", 22 "s6", 23 "s7",
    24 "t8", 25 "t9", 26 "k0", 27 "k1", 28 "gp", 29 "sp", 30 "fp", 31 "ra"
);

pub const LAYOUT: StateLayout = StateLayout {
    pc: PC,
    mode: None,
    mode_shift: 0,
    budget_offset: offset_of!(MipsState, budget) as u32,
    depth_offset: offset_of!(MipsState, depth) as u32,
    tick_every_block: false,
};
