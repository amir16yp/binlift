//! CPU state shared between generated code and the runtime.

use lift_core::{RegDesc, RegId, StateLayout, Ty};
use std::mem::offset_of;

/// The index registers are 8 bits wide.
pub const MODE_X: u8 = 1;
/// The accumulator and memory accesses are 8 bits wide.
pub const MODE_M: u8 = 2;
/// Emulation mode. It implies the other two.
pub const MODE_E: u8 = 4;
/// The mode after a reset.
pub const MODE_RESET: u8 = MODE_E | MODE_M | MODE_X;

/// Generated code addresses these fields by offset; see [`REGISTERS`].
#[repr(C)]
#[derive(Clone, Debug, Default)]
pub struct State {
    pub a: u16,
    pub x: u16,
    pub y: u16,
    pub s: u16,
    /// Direct page.
    pub dp: u16,
    /// Data bank.
    pub db: u8,
    pub n: u8,
    pub z: u8,
    pub c: u8,
    pub v: u8,
    pub d: u8,
    pub i: u8,
    /// The `MODE_*` bits: the register widths decide how instructions decode.
    pub mode: u8,
    /// Address of the next instruction, with the program bank above bit 15.
    pub pc: u32,
    pub budget: i32,
    pub depth: u32,
    /// Clocks that it takes to fetch a byte of code from the lower half of the
    /// banks, to fetch one from ROM in the upper half, and for a cycle without
    /// an access. The runtime sets them, and changes them only while it has
    /// control: see [`crate::W65816`].
    pub slow: u32,
    pub fast: u32,
    pub idle: u32,
}

pub const A: RegId = RegId(0);
pub const X: RegId = RegId(1);
pub const Y: RegId = RegId(2);
pub const S: RegId = RegId(3);
pub const DP: RegId = RegId(4);
pub const DB: RegId = RegId(5);
pub const PC: RegId = RegId(6);
pub const N: RegId = RegId(7);
pub const Z: RegId = RegId(8);
pub const C: RegId = RegId(9);
pub const V: RegId = RegId(10);
pub const D: RegId = RegId(11);
/// The interrupt mask. Not a flag to the analyses (`I1`), because the runtime
/// reads it at times they do not know about.
pub const I: RegId = RegId(12);
pub const MODE: RegId = RegId(13);
pub const SLOW: RegId = RegId(14);
pub const FAST: RegId = RegId(15);
pub const IDLE: RegId = RegId(16);

impl State {
    pub fn reg(&self, r: RegId) -> u64 {
        match r {
            A => self.a as u64,
            X => self.x as u64,
            Y => self.y as u64,
            S => self.s as u64,
            DP => self.dp as u64,
            DB => self.db as u64,
            PC => self.pc as u64,
            N => self.n as u64,
            Z => self.z as u64,
            C => self.c as u64,
            V => self.v as u64,
            D => self.d as u64,
            I => self.i as u64,
            SLOW => self.slow as u64,
            FAST => self.fast as u64,
            IDLE => self.idle as u64,
            _ => self.mode as u64,
        }
    }

    pub fn set_reg(&mut self, r: RegId, v: u64) {
        match r {
            A => self.a = v as u16,
            X => self.x = v as u16,
            Y => self.y = v as u16,
            S => self.s = v as u16,
            DP => self.dp = v as u16,
            DB => self.db = v as u8,
            PC => self.pc = v as u32,
            N => self.n = v as u8,
            Z => self.z = v as u8,
            C => self.c = v as u8,
            V => self.v = v as u8,
            D => self.d = v as u8,
            I => self.i = v as u8,
            SLOW => self.slow = v as u32,
            FAST => self.fast = v as u32,
            IDLE => self.idle = v as u32,
            _ => self.mode = v as u8,
        }
    }

    /// The status byte as an interrupt pushes it.
    pub fn p(&self) -> u8 {
        let widths = if self.mode & MODE_E != 0 {
            0x20
        } else {
            (self.mode & MODE_M != 0) as u8 * 0x20 | (self.mode & MODE_X != 0) as u8 * 0x10
        };
        self.n << 7 | self.v << 6 | widths | self.d << 3 | self.i << 2 | self.z << 1 | self.c
    }
}

const fn reg(name: &'static str, ty: Ty, offset: usize) -> RegDesc {
    RegDesc { name, ty, offset: offset as u32 }
}

pub static REGISTERS: [RegDesc; 17] = [
    reg("a", Ty::I16, offset_of!(State, a)),
    reg("x", Ty::I16, offset_of!(State, x)),
    reg("y", Ty::I16, offset_of!(State, y)),
    reg("s", Ty::I16, offset_of!(State, s)),
    reg("dp", Ty::I16, offset_of!(State, dp)),
    reg("db", Ty::I8, offset_of!(State, db)),
    reg("pc", Ty::I32, offset_of!(State, pc)),
    reg("nf", Ty::I1, offset_of!(State, n)),
    reg("zf", Ty::I1, offset_of!(State, z)),
    reg("cf", Ty::I1, offset_of!(State, c)),
    reg("vf", Ty::I1, offset_of!(State, v)),
    reg("df", Ty::I1, offset_of!(State, d)),
    reg("irqmask", Ty::I8, offset_of!(State, i)),
    reg("widths", Ty::I8, offset_of!(State, mode)),
    reg("slow", Ty::I32, offset_of!(State, slow)),
    reg("fast", Ty::I32, offset_of!(State, fast)),
    reg("idle", Ty::I32, offset_of!(State, idle)),
];

pub const LAYOUT: StateLayout = StateLayout {
    pc: PC,
    mode: Some(MODE),
    mode_shift: 24,
    budget_offset: offset_of!(State, budget) as u32,
    depth_offset: offset_of!(State, depth) as u32,
    tick_every_block: true,
};
