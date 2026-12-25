//! CPU state shared between generated code and the runtime.

use lift_core::{RegDesc, RegId, StateLayout, Ty};
use std::mem::offset_of;

/// Generated code addresses these fields by offset; see [`REGISTERS`].
#[repr(C)]
#[derive(Clone, Debug, Default)]
pub struct State {
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub s: u8,
    pub n: u8,
    pub z: u8,
    pub c: u8,
    pub v: u8,
    pub d: u8,
    pub i: u8,
    /// Address of the next instruction, with the bank above bit 15.
    pub pc: u32,
    pub budget: i32,
    pub depth: u32,
}

pub const A: RegId = RegId(0);
pub const X: RegId = RegId(1);
pub const Y: RegId = RegId(2);
pub const S: RegId = RegId(3);
pub const PC: RegId = RegId(4);
pub const N: RegId = RegId(5);
pub const Z: RegId = RegId(6);
pub const C: RegId = RegId(7);
pub const V: RegId = RegId(8);
pub const D: RegId = RegId(9);
/// The interrupt mask. Not a flag to the analyses (`I1`), because the runtime
/// reads it at times they do not know about.
pub const I: RegId = RegId(10);

impl State {
    pub fn reg(&self, r: RegId) -> u64 {
        (match r {
            A => self.a,
            X => self.x,
            Y => self.y,
            S => self.s,
            PC => return self.pc as u64,
            N => self.n,
            Z => self.z,
            C => self.c,
            V => self.v,
            D => self.d,
            _ => self.i,
        }) as u64
    }

    pub fn set_reg(&mut self, r: RegId, v: u64) {
        *match r {
            A => &mut self.a,
            X => &mut self.x,
            Y => &mut self.y,
            S => &mut self.s,
            PC => {
                self.pc = v as u32;
                return;
            }
            N => &mut self.n,
            Z => &mut self.z,
            C => &mut self.c,
            V => &mut self.v,
            D => &mut self.d,
            _ => &mut self.i,
        } = v as u8;
    }

    /// The status byte as an interrupt pushes it (bit 5 set, B clear).
    pub fn p(&self) -> u8 {
        self.n << 7 | self.v << 6 | 0x20 | self.d << 3 | self.i << 2 | self.z << 1 | self.c
    }
}

const fn reg(name: &'static str, ty: Ty, offset: usize) -> RegDesc {
    RegDesc { name, ty, offset: offset as u32 }
}

pub static REGISTERS: [RegDesc; 11] = [
    reg("a", Ty::I8, offset_of!(State, a)),
    reg("x", Ty::I8, offset_of!(State, x)),
    reg("y", Ty::I8, offset_of!(State, y)),
    reg("s", Ty::I8, offset_of!(State, s)),
    reg("pc", Ty::I32, offset_of!(State, pc)),
    reg("nf", Ty::I1, offset_of!(State, n)),
    reg("zf", Ty::I1, offset_of!(State, z)),
    reg("cf", Ty::I1, offset_of!(State, c)),
    reg("vf", Ty::I1, offset_of!(State, v)),
    reg("df", Ty::I1, offset_of!(State, d)),
    reg("irqmask", Ty::I8, offset_of!(State, i)),
];

pub const LAYOUT: StateLayout = StateLayout {
    pc: PC,
    mode: None,
    mode_shift: 0,
    budget_offset: offset_of!(State, budget) as u32,
    depth_offset: offset_of!(State, depth) as u32,
    tick_every_block: true,
};
