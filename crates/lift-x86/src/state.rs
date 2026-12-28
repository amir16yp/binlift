//! CPU state shared between generated code and the runtime.

use lift_core::{RegDesc, RegId, StateLayout, Ty};
use std::mem::offset_of;

/// The x87 unit. The MMX registers are the significands of its registers.
/// `helpers/x87.c` addresses the fields by offset.
#[repr(C)]
#[derive(Clone, Debug)]
pub struct Fpu {
    /// Physical registers: significand, then sign and exponent. `ST(i)` is
    /// `regs[(top + i) % 8]`.
    pub regs: [(u64, u16); 8],
    pub control: u16,
    /// Includes the top-of-stack field.
    pub status: u16,
    /// One bit per physical register; set if it is empty.
    pub empty: u8,
    /// Opcode of the last instruction, as `FXSAVE` reports it.
    pub opcode: u16,
    /// Whether the current instruction read an empty register, which makes its
    /// results the default NaN.
    pub underflow: bool,
}

impl Default for Fpu {
    fn default() -> Self {
        Fpu { regs: [(0, 0); 8], control: 0x037f, status: 0, empty: 0xff, opcode: 0, underflow: false }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Table {
    pub base: u64,
    pub limit: u16,
}

/// State only the helpers touch.
#[derive(Clone, Debug, Default)]
pub struct System {
    pub gdtr: Table,
    pub idtr: Table,
    /// Selector and descriptor table of the LDT.
    pub ldt: (u16, Table),
    pub task: u16,
    pub cr: [u64; 9],
    pub dr: [u64; 8],
    pub tr: [u64; 8],
    pub msr: std::collections::BTreeMap<u32, u64>,
    pub tsc: u64,
    /// The operands of the string comparison being executed.
    pub strings: [u64; 4],
    /// `XSTATE_BV` of the area being restored.
    pub restoring: u64,
    /// Seed of `RDRAND`.
    pub random: u64,
}

/// Generated code addresses the leading fields by offset; see [`REGISTERS`].
#[repr(C)]
#[derive(Clone, Debug)]
pub struct State {
    /// RAX, RCX, RDX, RBX, RSP, RBP, RSI, RDI, R8 to R15.
    pub gpr: [u64; 16],
    /// Linear address of the next instruction.
    pub rip: u64,
    /// One of the `MODE_*` constants.
    pub mode: u8,
    pub cf: u8,
    pub pf: u8,
    pub af: u8,
    pub zf: u8,
    pub sf: u8,
    pub of: u8,
    pub df: u8,
    /// The interrupt enable flag.
    pub if_: u8,
    /// Selectors: ES, CS, SS, DS, FS, GS.
    pub sel: [u16; 6],
    /// The other bits of EFLAGS, in place.
    pub eflags_rest: u32,
    pub mxcsr: u32,
    pub base: [u64; 6],
    pub budget: i32,
    pub depth: u32,
    /// The vector registers in quadwords, lowest first; XMM is the first two.
    pub ymm: [[u64; 4]; 16],
    pub fpu: Fpu,
    pub system: System,
}

pub const CF: u32 = 1 << 0;
pub const PF: u32 = 1 << 2;
pub const AF: u32 = 1 << 4;
pub const ZF: u32 = 1 << 6;
pub const SF: u32 = 1 << 7;
pub const TF: u32 = 1 << 8;
pub const IF: u32 = 1 << 9;
pub const DF: u32 = 1 << 10;
pub const OF: u32 = 1 << 11;

impl Default for State {
    fn default() -> Self {
        State {
            gpr: [0; 16],
            rip: 0,
            mode: crate::MODE_32,
            cf: 0,
            pf: 0,
            af: 0,
            zf: 0,
            sf: 0,
            of: 0,
            df: 0,
            if_: 0,
            sel: [0; 6],
            eflags_rest: 0,
            mxcsr: 0x1f80,
            base: [0; 6],
            budget: 0,
            depth: 0,
            ymm: [[0; 4]; 16],
            fpu: Fpu::default(),
            system: System::default(),
        }
    }
}

impl State {
    pub fn eflags(&self) -> u32 {
        let flags = [
            (self.cf, CF),
            (self.pf, PF),
            (self.af, AF),
            (self.zf, ZF),
            (self.sf, SF),
            (self.if_, IF),
            (self.df, DF),
            (self.of, OF),
        ];
        flags.iter().fold(self.eflags_rest | 2, |v, &(f, bit)| if f != 0 { v | bit } else { v })
    }

    pub fn set_eflags(&mut self, v: u32) {
        let bit = |mask: u32| (v & mask != 0) as u8;
        (self.cf, self.pf, self.af) = (bit(CF), bit(PF), bit(AF));
        (self.zf, self.sf, self.of) = (bit(ZF), bit(SF), bit(OF));
        (self.if_, self.df) = (bit(IF), bit(DF));
        self.eflags_rest = v & !(CF | PF | AF | ZF | SF | OF | IF | DF | 2);
    }

    /// Load a segment register as real mode does.
    pub fn set_real_segment(&mut self, seg: u8, selector: u16) {
        self.sel[seg as usize] = selector;
        self.base[seg as usize] = (selector as u64) << 4;
    }

    pub fn reg(&self, r: RegId) -> u64 {
        let n = r.0 as usize;
        match n {
            0..=15 => self.gpr[n],
            16 => self.rip,
            17 => self.mode as u64,
            18..=23 => self.sel[n - 18] as u64,
            24..=29 => self.base[n - 24],
            30 => self.cf as u64,
            31 => self.pf as u64,
            32 => self.af as u64,
            33 => self.zf as u64,
            34 => self.sf as u64,
            35 => self.of as u64,
            36 => self.df as u64,
            37 => self.if_ as u64,
            38 => self.eflags_rest as u64,
            39 => self.mxcsr as u64,
            40..=103 => self.ymm[(n - 40) / 4][n % 4],
            104..=111 => self.fpu.regs[n - 104].0,
            112..=119 => self.fpu.regs[n - 112].1 as u64,
            120 => self.fpu.empty as u64,
            _ => self.fpu.status as u64,
        }
    }

    pub fn set_reg(&mut self, r: RegId, v: u64) {
        let n = r.0 as usize;
        match n {
            0..=15 => self.gpr[n] = v,
            16 => self.rip = v,
            17 => self.mode = v as u8,
            18..=23 => self.sel[n - 18] = v as u16,
            24..=29 => self.base[n - 24] = v,
            30 => self.cf = v as u8,
            31 => self.pf = v as u8,
            32 => self.af = v as u8,
            33 => self.zf = v as u8,
            34 => self.sf = v as u8,
            35 => self.of = v as u8,
            36 => self.df = v as u8,
            37 => self.if_ = v as u8,
            38 => self.eflags_rest = v as u32,
            39 => self.mxcsr = v as u32,
            40..=103 => self.ymm[(n - 40) / 4][n % 4] = v,
            104..=111 => self.fpu.regs[n - 104].0 = v,
            112..=119 => self.fpu.regs[n - 112].1 = v as u16,
            120 => self.fpu.empty = v as u8,
            _ => self.fpu.status = v as u16,
        }
    }
}

pub const PC: RegId = RegId(16);
pub const MODE: RegId = RegId(17);
pub const CF_REG: RegId = RegId(30);
pub const PF_REG: RegId = RegId(31);
pub const AF_REG: RegId = RegId(32);
pub const ZF_REG: RegId = RegId(33);
pub const SF_REG: RegId = RegId(34);
pub const OF_REG: RegId = RegId(35);
pub const DF_REG: RegId = RegId(36);
/// Not a flag to the analyses (`I1`), because the runtime reads it at times
/// they do not know about.
pub const IF_REG: RegId = RegId(37);
pub const EFLAGS_REST: RegId = RegId(38);
pub const MXCSR: RegId = RegId(39);

pub const fn gpr(n: u8) -> RegId {
    RegId(n as u16)
}
pub const fn selector(seg: u8) -> RegId {
    RegId(18 + seg as u16)
}
pub const fn segment_base(seg: u8) -> RegId {
    RegId(24 + seg as u16)
}
/// Quadword `q` of a vector register, 0 being the lowest.
pub const fn ymm(n: u8, q: u8) -> RegId {
    RegId(40 + 4 * n as u16 + q as u16)
}

/// An MMX register: the significand of an x87 register. Generated code uses
/// these directly, so that an MMX instruction is not a call.
pub const fn mm(n: u8) -> RegId {
    RegId(104 + n as u16)
}
/// The sign and exponent above an MMX register.
pub const fn mm_exponent(n: u8) -> RegId {
    RegId(112 + n as u16)
}
pub const FPU_EMPTY: RegId = RegId(120);
pub const FPU_STATUS: RegId = RegId(121);

const fn reg(name: &'static str, ty: Ty, offset: usize) -> RegDesc {
    RegDesc { name, ty, offset: offset as u32 }
}

const fn build() -> [RegDesc; 122] {
    let mut out = [reg("", Ty::I64, 0); 122];
    let gprs = crate::insn::GPR64;
    let mut i = 0;
    while i < 16 {
        out[i] = reg(gprs[i], Ty::I64, offset_of!(State, gpr) + 8 * i);
        i += 1;
    }
    out[16] = reg("rip", Ty::I64, offset_of!(State, rip));
    out[17] = reg("mode", Ty::I8, offset_of!(State, mode));
    let sels = ["es", "cs", "ss", "ds", "fs", "gs"];
    let bases = ["es_base", "cs_base", "ss_base", "ds_base", "fs_base", "gs_base"];
    let mut i = 0;
    while i < 6 {
        out[18 + i] = reg(sels[i], Ty::I16, offset_of!(State, sel) + 2 * i);
        out[24 + i] = reg(bases[i], Ty::I64, offset_of!(State, base) + 8 * i);
        i += 1;
    }
    out[30] = reg("cf", Ty::I1, offset_of!(State, cf));
    out[31] = reg("pf", Ty::I1, offset_of!(State, pf));
    out[32] = reg("af", Ty::I1, offset_of!(State, af));
    out[33] = reg("zf", Ty::I1, offset_of!(State, zf));
    out[34] = reg("sf", Ty::I1, offset_of!(State, sf));
    out[35] = reg("of", Ty::I1, offset_of!(State, of));
    out[36] = reg("df", Ty::I1, offset_of!(State, df));
    out[37] = reg("if", Ty::I8, offset_of!(State, if_));
    out[38] = reg("eflags_rest", Ty::I32, offset_of!(State, eflags_rest));
    out[39] = reg("mxcsr", Ty::I32, offset_of!(State, mxcsr));
    let quads = [
        "ymm0_0", "ymm0_1", "ymm0_2", "ymm0_3",
        "ymm1_0", "ymm1_1", "ymm1_2", "ymm1_3",
        "ymm2_0", "ymm2_1", "ymm2_2", "ymm2_3",
        "ymm3_0", "ymm3_1", "ymm3_2", "ymm3_3",
        "ymm4_0", "ymm4_1", "ymm4_2", "ymm4_3",
        "ymm5_0", "ymm5_1", "ymm5_2", "ymm5_3",
        "ymm6_0", "ymm6_1", "ymm6_2", "ymm6_3",
        "ymm7_0", "ymm7_1", "ymm7_2", "ymm7_3",
        "ymm8_0", "ymm8_1", "ymm8_2", "ymm8_3",
        "ymm9_0", "ymm9_1", "ymm9_2", "ymm9_3",
        "ymm10_0", "ymm10_1", "ymm10_2", "ymm10_3",
        "ymm11_0", "ymm11_1", "ymm11_2", "ymm11_3",
        "ymm12_0", "ymm12_1", "ymm12_2", "ymm12_3",
        "ymm13_0", "ymm13_1", "ymm13_2", "ymm13_3",
        "ymm14_0", "ymm14_1", "ymm14_2", "ymm14_3",
        "ymm15_0", "ymm15_1", "ymm15_2", "ymm15_3",
    ];
    let mut i = 0;
    while i < 64 {
        out[40 + i] = reg(quads[i], Ty::I64, offset_of!(State, ymm) + 8 * i);
        i += 1;
    }
    let mmx = ["mm0", "mm1", "mm2", "mm3", "mm4", "mm5", "mm6", "mm7"];
    let exponents = ["mm0_se", "mm1_se", "mm2_se", "mm3_se", "mm4_se", "mm5_se", "mm6_se", "mm7_se"];
    let regs = offset_of!(State, fpu) + offset_of!(Fpu, regs);
    let mut i = 0;
    while i < 8 {
        let at = regs + i * std::mem::size_of::<(u64, u16)>();
        out[104 + i] = reg(mmx[i], Ty::I64, at + offset_of!((u64, u16), 0));
        out[112 + i] = reg(exponents[i], Ty::I16, at + offset_of!((u64, u16), 1));
        i += 1;
    }
    out[120] = reg("fpu_empty", Ty::I8, offset_of!(State, fpu) + offset_of!(Fpu, empty));
    out[121] = reg("fpu_status", Ty::I16, offset_of!(State, fpu) + offset_of!(Fpu, status));
    out
}

pub static REGISTERS: [RegDesc; 122] = build();

pub const LAYOUT: StateLayout = StateLayout {
    pc: PC,
    mode: Some(MODE),
    mode_shift: 61,
    budget_offset: offset_of!(State, budget) as u32,
    depth_offset: offset_of!(State, depth) as u32,
    tick_every_block: false,
};
