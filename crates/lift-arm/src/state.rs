//! CPU state shared between generated code and the runtime.

use crate::lift::{C, N, T, V, Z};
use lift_core::{RegDesc, RegId, StateLayout, Ty};
use std::mem::offset_of;

pub const MODE_USR: u32 = 0x10;
pub const MODE_FIQ: u32 = 0x11;
pub const MODE_IRQ: u32 = 0x12;
pub const MODE_SVC: u32 = 0x13;
pub const MODE_ABT: u32 = 0x17;
pub const MODE_UND: u32 = 0x1b;
pub const MODE_SYS: u32 = 0x1f;
pub const CPSR_I: u32 = 0x80;
pub const CPSR_F: u32 = 0x40;
pub const CPSR_T: u32 = 0x20;

/// Generated code addresses these fields by offset; see [`REGISTERS`].
#[repr(C)]
#[derive(Clone, Debug, PartialEq)]
pub struct ArmState {
    /// Registers of the current mode. `r[15]` is the address of the next
    /// instruction, without prefetch offset.
    pub r: [u32; 16],
    pub n: u8,
    pub z: u8,
    pub c: u8,
    pub v: u8,
    pub t: u8,
    _pad: [u8; 3],
    pub budget: i32,
    pub depth: u32,
    /// CPSR bits I, F and mode.
    pub control: u32,
    /// Saved R13, R14 and SPSR of the inactive modes, by bank index.
    banked: [[u32; 3]; 6],
    /// R8-R12 of whichever of FIQ / non-FIQ is inactive.
    banked_high: [u32; 5],
    pub spsr: u32,
}

/// 0 is shared by user and system mode.
fn bank(mode: u32) -> usize {
    match mode & 0x1f {
        MODE_FIQ => 1,
        MODE_IRQ => 2,
        MODE_SVC => 3,
        MODE_ABT => 4,
        MODE_UND => 5,
        _ => 0,
    }
}

impl Default for ArmState {
    fn default() -> Self {
        ArmState {
            r: [0; 16],
            n: 0,
            z: 0,
            c: 0,
            v: 0,
            t: 0,
            _pad: [0; 3],
            budget: 0,
            depth: 0,
            control: MODE_SYS,
            banked: [[0; 3]; 6],
            banked_high: [0; 5],
            spsr: 0,
        }
    }
}

impl ArmState {
    pub fn cpsr(&self) -> u32 {
        (self.n as u32) << 31
            | (self.z as u32) << 30
            | (self.c as u32) << 29
            | (self.v as u32) << 28
            | (self.t as u32) << 5
            | self.control
    }

    pub fn mode(&self) -> u32 {
        self.control & 0x1f
    }

    pub fn irq_enabled(&self) -> bool {
        self.control & CPSR_I == 0
    }

    pub fn set_cpsr(&mut self, v: u32) {
        self.switch_mode(v & 0x1f);
        self.control = v & 0xdf;
        self.n = (v >> 31 & 1) as u8;
        self.z = (v >> 30 & 1) as u8;
        self.c = (v >> 29 & 1) as u8;
        self.v = (v >> 28 & 1) as u8;
        self.t = (v >> 5 & 1) as u8;
    }

    fn switch_mode(&mut self, to: u32) {
        let (old, new) = (bank(self.mode()), bank(to));
        if old == new {
            return;
        }
        self.banked[old] = [self.r[13], self.r[14], self.spsr];
        [self.r[13], self.r[14], self.spsr] = self.banked[new];
        if (old == 1) != (new == 1) {
            for (live, saved) in self.r[8..13].iter_mut().zip(&mut self.banked_high) {
                std::mem::swap(live, saved);
            }
        }
    }

    /// Initialise the stack pointer of a mode, as boot code does.
    pub fn set_banked_sp(&mut self, mode: u32, sp: u32) {
        if bank(mode) == bank(self.mode()) {
            self.r[13] = sp;
        } else {
            self.banked[bank(mode)][0] = sp;
        }
    }

    pub fn mrs(&self, spsr: bool) -> u32 {
        if spsr && bank(self.mode()) != 0 {
            self.spsr
        } else {
            self.cpsr()
        }
    }

    pub fn msr(&mut self, spsr: bool, mask: u32, v: u32) {
        if spsr {
            if bank(self.mode()) != 0 {
                self.spsr = self.spsr & !mask | v & mask;
            }
            return;
        }
        // User mode may only change flags, and nobody may change T this way.
        let mask = if self.mode() == MODE_USR { mask & 0xff00_0000 } else { mask } & !CPSR_T;
        self.set_cpsr(self.cpsr() & !mask | v & mask);
    }

    pub fn restore_cpsr(&mut self) {
        if bank(self.mode()) != 0 {
            self.set_cpsr(self.spsr);
        }
    }

    pub fn user_reg(&mut self, n: usize) -> &mut u32 {
        let b = bank(self.mode());
        match n {
            13 | 14 if b != 0 => &mut self.banked[0][n - 13],
            8..=12 if b == 1 => &mut self.banked_high[n - 8],
            _ => &mut self.r[n],
        }
    }

    /// Enter an exception: bank CPSR, disable IRQs, switch to ARM state.
    /// The caller sets PC.
    pub fn enter_exception(&mut self, mode: u32, lr: u32) {
        let old = self.cpsr();
        self.switch_mode(mode);
        self.control = self.control & !0x1f | mode | CPSR_I;
        self.t = 0;
        self.spsr = old;
        self.r[14] = lr;
    }

    pub fn reg(&self, r: RegId) -> u64 {
        match r {
            N => self.n as u64,
            Z => self.z as u64,
            C => self.c as u64,
            V => self.v as u64,
            T => self.t as u64,
            RegId(n) => self.r[n as usize] as u64,
        }
    }

    pub fn set_reg(&mut self, r: RegId, v: u64) {
        match r {
            N => self.n = v as u8,
            Z => self.z = v as u8,
            C => self.c = v as u8,
            V => self.v = v as u8,
            T => self.t = v as u8,
            RegId(n) => self.r[n as usize] = v as u32,
        }
    }
}

const fn gpr(name: &'static str, n: u32) -> RegDesc {
    RegDesc { name, ty: Ty::I32, offset: offset_of!(ArmState, r) as u32 + 4 * n }
}
const fn flag(name: &'static str, offset: usize) -> RegDesc {
    RegDesc { name, ty: Ty::I1, offset: offset as u32 }
}

pub static REGISTERS: [RegDesc; 21] = [
    gpr("r0", 0),
    gpr("r1", 1),
    gpr("r2", 2),
    gpr("r3", 3),
    gpr("r4", 4),
    gpr("r5", 5),
    gpr("r6", 6),
    gpr("r7", 7),
    gpr("r8", 8),
    gpr("r9", 9),
    gpr("r10", 10),
    gpr("r11", 11),
    gpr("r12", 12),
    gpr("sp", 13),
    gpr("lr", 14),
    gpr("pc", 15),
    flag("nf", offset_of!(ArmState, n)),
    flag("zf", offset_of!(ArmState, z)),
    flag("cf", offset_of!(ArmState, c)),
    flag("vf", offset_of!(ArmState, v)),
    flag("tf", offset_of!(ArmState, t)),
];

pub const LAYOUT: StateLayout = StateLayout {
    pc: RegId(15),
    mode: Some(T),
    mode_shift: 0,
    budget_offset: offset_of!(ArmState, budget) as u32,
    depth_offset: offset_of!(ArmState, depth) as u32,
    tick_every_block: false,
};
