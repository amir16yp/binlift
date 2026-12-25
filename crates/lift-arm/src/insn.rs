//! Decoded instruction forms. Thumb decodes to the same forms as ARM, since
//! nearly every Thumb instruction is a restricted ARM one.

pub const SP: u8 = 13;
pub const LR: u8 = 14;
pub const PC: u8 = 15;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Cond {
    Eq,
    Ne,
    Cs,
    Cc,
    Mi,
    Pl,
    Vs,
    Vc,
    Hi,
    Ls,
    Ge,
    Lt,
    Gt,
    Le,
    Al,
    /// Reserved in ARMv4: never executes.
    Nv,
}

impl Cond {
    pub fn from_bits(b: u32) -> Cond {
        use Cond::*;
        [Eq, Ne, Cs, Cc, Mi, Pl, Vs, Vc, Hi, Ls, Ge, Lt, Gt, Le, Al, Nv][(b & 15) as usize]
    }
    pub fn suffix(self) -> &'static str {
        ["eq", "ne", "hs", "lo", "mi", "pl", "vs", "vc", "hi", "ls", "ge", "lt", "gt", "le", "", "nv"][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum DpOp {
    And,
    Eor,
    Sub,
    Rsb,
    Add,
    Adc,
    Sbc,
    Rsc,
    Tst,
    Teq,
    Cmp,
    Cmn,
    Orr,
    Mov,
    Bic,
    Mvn,
}

impl DpOp {
    pub fn from_bits(b: u32) -> DpOp {
        use DpOp::*;
        [And, Eor, Sub, Rsb, Add, Adc, Sbc, Rsc, Tst, Teq, Cmp, Cmn, Orr, Mov, Bic, Mvn][(b & 15) as usize]
    }
    pub fn name(self) -> &'static str {
        ["and", "eor", "sub", "rsb", "add", "adc", "sbc", "rsc", "tst", "teq", "cmp", "cmn", "orr", "mov", "bic", "mvn"]
            [self as usize]
    }
    /// TST, TEQ, CMP, CMN: flags only.
    pub fn is_test(self) -> bool {
        matches!(self, DpOp::Tst | DpOp::Teq | DpOp::Cmp | DpOp::Cmn)
    }
    /// MOV, MVN: Rn is ignored.
    pub fn is_move(self) -> bool {
        matches!(self, DpOp::Mov | DpOp::Mvn)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shift {
    Lsl,
    Lsr,
    Asr,
    Ror,
}

impl Shift {
    pub fn from_bits(b: u32) -> Shift {
        [Shift::Lsl, Shift::Lsr, Shift::Asr, Shift::Ror][(b & 3) as usize]
    }
    pub fn name(self) -> &'static str {
        ["lsl", "lsr", "asr", "ror"][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Operand2 {
    /// `carry` is the shifter carry-out, or `None` when C is unaffected.
    Imm {
        value: u32,
        carry: Option<bool>,
    },
    /// Raw immediate shift amount: 0 means LSL #0, LSR/ASR #32 or RRX.
    ShiftImm {
        rm: u8,
        shift: Shift,
        amount: u8,
    },
    ShiftReg {
        rm: u8,
        shift: Shift,
        rs: u8,
    },
}

impl Operand2 {
    pub fn reg(rm: u8) -> Operand2 {
        Operand2::ShiftImm { rm, shift: Shift::Lsl, amount: 0 }
    }
    pub fn imm(value: u32) -> Operand2 {
        Operand2::Imm { value, carry: None }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Width {
    Word,
    Byte,
    Half,
    SByte,
    SHalf,
}

/// An operation the base instruction set does not have.
#[derive(Debug)]
pub struct CustomOp {
    pub name: &'static str,
    /// Lift the encoding `raw`; the condition is already handled.
    pub lift: fn(&mut crate::lift::Ctx, raw: u32) -> lift_core::Flow,
    /// Operands as assembly text.
    pub operands: fn(raw: u32) -> String,
}

impl PartialEq for CustomOp {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}
impl Eq for CustomOp {}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Dp {
        op: DpOp,
        s: bool,
        rd: u8,
        rn: u8,
        op2: Operand2,
    },
    Mul {
        s: bool,
        rd: u8,
        rm: u8,
        rs: u8,
        acc: Option<u8>,
    },
    MulLong {
        signed: bool,
        acc: bool,
        s: bool,
        lo: u8,
        hi: u8,
        rm: u8,
        rs: u8,
    },
    Mrs {
        spsr: bool,
        rd: u8,
    },
    /// `mask` has one bit per PSR byte (c, x, s, f from bit 0).
    Msr {
        spsr: bool,
        mask: u8,
        src: Operand2,
    },
    Swp {
        byte: bool,
        rd: u8,
        rm: u8,
        rn: u8,
    },
    /// `user` marks the LDRT/STRT forms.
    Mem {
        load: bool,
        width: Width,
        rd: u8,
        rn: u8,
        off: Operand2,
        pre: bool,
        up: bool,
        wb: bool,
        user: bool,
    },
    Multi {
        load: bool,
        rn: u8,
        list: u16,
        pre: bool,
        up: bool,
        wb: bool,
        s: bool,
    },
    Branch {
        target: u32,
        link: bool,
    },
    Bx {
        rm: u8,
    },
    /// First half of a Thumb BL on its own: LR = PC + off.
    BlHigh {
        off: u32,
    },
    /// Second half of a Thumb BL on its own.
    BlLow {
        off: u32,
    },
    Swi {
        imm: u32,
    },
    /// An instruction defined by an extension layer; see [`crate::Extension`].
    Custom {
        def: &'static CustomOp,
        raw: u32,
    },
    /// Not claimed by any layer of the CPU.
    Undefined {
        raw: u32,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Insn {
    pub addr: u32,
    pub size: u8,
    pub thumb: bool,
    pub cond: Cond,
    pub op: Op,
}
