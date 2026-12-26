//! CPU state shared between generated code and the runtime.

use lift_core::{RegDesc, RegId, StateLayout, Ty};
use std::mem::offset_of;

/// Generated code addresses these fields by offset; see [`REGISTERS`].
#[repr(C)]
#[derive(Clone, Debug, Default)]
pub struct State {
    pub a: u8,
    pub b: u8,
    pub c: u8,
    pub d: u8,
    pub e: u8,
    pub h: u8,
    pub l: u8,
    /// The four flags, each 0 or 1.
    pub zf: u8,
    pub nf: u8,
    pub hf: u8,
    pub cf: u8,
    /// Whether interrupts are taken.
    pub ime: u8,
    pub sp: u16,
    /// Address of the next instruction, with the bank above bit 15.
    pub pc: u32,
    pub budget: i32,
    pub depth: u32,
}

pub const A: RegId = RegId(0);
pub const B: RegId = RegId(1);
pub const C: RegId = RegId(2);
pub const D: RegId = RegId(3);
pub const E: RegId = RegId(4);
pub const H: RegId = RegId(5);
pub const L: RegId = RegId(6);
pub const ZF: RegId = RegId(7);
pub const NF: RegId = RegId(8);
pub const HF: RegId = RegId(9);
pub const CF: RegId = RegId(10);
/// Not a flag to the analyses (`I1`), because the runtime reads it at times
/// they do not know about.
pub const IME: RegId = RegId(11);
pub const SP: RegId = RegId(12);
pub const PC: RegId = RegId(13);

impl State {
    pub fn reg(&self, r: RegId) -> u64 {
        (match r {
            A => self.a,
            B => self.b,
            C => self.c,
            D => self.d,
            E => self.e,
            H => self.h,
            L => self.l,
            ZF => self.zf,
            NF => self.nf,
            HF => self.hf,
            CF => self.cf,
            IME => self.ime,
            SP => return self.sp as u64,
            _ => return self.pc as u64,
        }) as u64
    }

    pub fn set_reg(&mut self, r: RegId, v: u64) {
        *match r {
            A => &mut self.a,
            B => &mut self.b,
            C => &mut self.c,
            D => &mut self.d,
            E => &mut self.e,
            H => &mut self.h,
            L => &mut self.l,
            ZF => &mut self.zf,
            NF => &mut self.nf,
            HF => &mut self.hf,
            CF => &mut self.cf,
            IME => &mut self.ime,
            SP => {
                self.sp = v as u16;
                return;
            }
            _ => {
                self.pc = v as u32;
                return;
            }
        } = v as u8;
    }

    /// The flag register, as `PUSH AF` stores it.
    pub fn f(&self) -> u8 {
        self.zf << 7 | self.nf << 6 | self.hf << 5 | self.cf << 4
    }
}

const fn reg(name: &'static str, ty: Ty, offset: usize) -> RegDesc {
    RegDesc { name, ty, offset: offset as u32 }
}

pub static REGISTERS: [RegDesc; 14] = [
    reg("a", Ty::I8, offset_of!(State, a)),
    reg("b", Ty::I8, offset_of!(State, b)),
    reg("c", Ty::I8, offset_of!(State, c)),
    reg("d", Ty::I8, offset_of!(State, d)),
    reg("e", Ty::I8, offset_of!(State, e)),
    reg("h", Ty::I8, offset_of!(State, h)),
    reg("l", Ty::I8, offset_of!(State, l)),
    reg("zf", Ty::I1, offset_of!(State, zf)),
    reg("nf", Ty::I1, offset_of!(State, nf)),
    reg("hf", Ty::I1, offset_of!(State, hf)),
    reg("cf", Ty::I1, offset_of!(State, cf)),
    reg("ime", Ty::I8, offset_of!(State, ime)),
    reg("sp", Ty::I16, offset_of!(State, sp)),
    reg("pc", Ty::I32, offset_of!(State, pc)),
];

pub const LAYOUT: StateLayout = StateLayout {
    pc: PC,
    mode: None,
    mode_shift: 0,
    budget_offset: offset_of!(State, budget) as u32,
    depth_offset: offset_of!(State, depth) as u32,
    tick_every_block: true,
};
