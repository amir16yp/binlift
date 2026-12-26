//! CPU state shared between generated code and the runtime.

use lift_core::{RegDesc, RegId, StateLayout, Ty};
use std::mem::offset_of;

/// Generated code addresses these fields by offset; see [`REGISTERS`].
#[repr(C)]
#[derive(Clone, Debug, Default)]
pub struct State {
    pub d: [u32; 8],
    /// `a[7]` is the stack pointer in use.
    pub a: [u32; 8],
    /// Address of the next instruction, 24 bits.
    pub pc: u32,
    /// The stack pointer not in use: the user's in supervisor mode, and the
    /// supervisor's in user mode.
    pub other_sp: u32,
    pub x: u8,
    pub n: u8,
    pub z: u8,
    pub v: u8,
    pub c: u8,
    /// Supervisor mode.
    pub s: u8,
    /// Interrupts up to this level are masked.
    pub mask: u8,
    pub budget: i32,
    pub depth: u32,
}

pub const fn d(n: u8) -> RegId {
    RegId(n as u16)
}
pub const fn a(n: u8) -> RegId {
    RegId(8 + n as u16)
}
/// Data registers 0 to 7, then address registers 0 to 7.
pub const fn r(n: u8) -> RegId {
    RegId(n as u16)
}
pub const SP: RegId = a(7);
pub const PC: RegId = RegId(16);
pub const OTHER_SP: RegId = RegId(17);
pub const X: RegId = RegId(18);
pub const N: RegId = RegId(19);
pub const Z: RegId = RegId(20);
pub const V: RegId = RegId(21);
pub const C: RegId = RegId(22);
/// Not flags to the analyses (`I1`), because the runtime reads them at times
/// they do not know about.
pub const S: RegId = RegId(23);
pub const MASK: RegId = RegId(24);

impl State {
    pub fn reg(&self, r: RegId) -> u64 {
        match r.0 {
            0..=7 => self.d[r.0 as usize] as u64,
            8..=15 => self.a[r.0 as usize - 8] as u64,
            _ => match r {
                PC => self.pc as u64,
                OTHER_SP => self.other_sp as u64,
                X => self.x as u64,
                N => self.n as u64,
                Z => self.z as u64,
                V => self.v as u64,
                C => self.c as u64,
                S => self.s as u64,
                _ => self.mask as u64,
            },
        }
    }

    pub fn set_reg(&mut self, r: RegId, v: u64) {
        match r.0 {
            0..=7 => self.d[r.0 as usize] = v as u32,
            8..=15 => self.a[r.0 as usize - 8] = v as u32,
            _ => match r {
                PC => self.pc = v as u32,
                OTHER_SP => self.other_sp = v as u32,
                X => self.x = v as u8,
                N => self.n = v as u8,
                Z => self.z = v as u8,
                V => self.v = v as u8,
                C => self.c = v as u8,
                S => self.s = v as u8,
                _ => self.mask = v as u8,
            },
        }
    }

    /// The status register.
    pub fn sr(&self) -> u16 {
        (self.s as u16) << 13
            | (self.mask as u16) << 8
            | (self.x << 4 | self.n << 3 | self.z << 2 | self.v << 1 | self.c) as u16
    }

    /// Write the status register, changing stacks with the mode.
    pub fn set_sr(&mut self, sr: u16) {
        let s = (sr >> 13 & 1) as u8;
        if s != self.s {
            std::mem::swap(&mut self.a[7], &mut self.other_sp);
        }
        self.s = s;
        self.mask = (sr >> 8 & 7) as u8;
        let bit = |n: u16| (sr >> n & 1) as u8;
        (self.x, self.n, self.z, self.v, self.c) = (bit(4), bit(3), bit(2), bit(1), bit(0));
    }
}

const fn reg(name: &'static str, ty: Ty, offset: usize) -> RegDesc {
    RegDesc { name, ty, offset: offset as u32 }
}

macro_rules! file {
    ($($name:literal $field:ident $n:literal),*) => {
        [$(reg($name, Ty::I32, offset_of!(State, $field) + 4 * $n)),*]
    };
}

const FILE: [RegDesc; 16] = file!(
    "d0" d 0, "d1" d 1, "d2" d 2, "d3" d 3, "d4" d 4, "d5" d 5, "d6" d 6, "d7" d 7,
    "a0" a 0, "a1" a 1, "a2" a 2, "a3" a 3, "a4" a 4, "a5" a 5, "a6" a 6, "sp" a 7
);

pub static REGISTERS: [RegDesc; 25] = {
    let rest = [
        reg("pc", Ty::I32, offset_of!(State, pc)),
        reg("othersp", Ty::I32, offset_of!(State, other_sp)),
        reg("xf", Ty::I1, offset_of!(State, x)),
        reg("nf", Ty::I1, offset_of!(State, n)),
        reg("zf", Ty::I1, offset_of!(State, z)),
        reg("vf", Ty::I1, offset_of!(State, v)),
        reg("cf", Ty::I1, offset_of!(State, c)),
        reg("super", Ty::I8, offset_of!(State, s)),
        reg("irqmask", Ty::I8, offset_of!(State, mask)),
    ];
    let mut all = [FILE[0]; 25];
    let mut n = 0;
    while n < 25 {
        all[n] = if n < 16 { FILE[n] } else { rest[n - 16] };
        n += 1;
    }
    all
};

pub const LAYOUT: StateLayout = StateLayout {
    pc: PC,
    mode: None,
    mode_shift: 32,
    budget_offset: offset_of!(State, budget) as u32,
    depth_offset: offset_of!(State, depth) as u32,
    tick_every_block: true,
};
