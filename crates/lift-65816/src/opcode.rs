//! All 256 opcodes of the 65C816. None is undefined.

macro_rules! ops {
    ($($op:ident)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Op { $($op),* }
        impl Op {
            pub const ALL: &'static [Op] = &[$(Op::$op),*];
        }
    };
}

ops!(Adc And Asl Bcc Bcs Beq Bit Bmi Bne Bpl Bra Brk Brl Bvc Bvs Clc Cld Cli Clv Cmp Cop Cpx Cpy Dec Dex Dey
    Eor Inc Inx Iny Jml Jmp Jsl Jsr Lda Ldx Ldy Lsr Mvn Mvp Nop Ora Pea Pei Per Pha Phb Phd Phk Php Phx Phy Pla
    Plb Pld Plp Plx Ply Rep Rol Ror Rti Rtl Rts Sbc Sec Sed Sei Sep Sta Stp Stx Sty Stz Tax Tay Tcd Tcs Tdc Trb
    Tsb Tsc Tsx Txa Txs Txy Tya Tyx Wai Wdm Xba Xce);

impl Op {
    pub fn name(self) -> String {
        format!("{self:?}").to_ascii_lowercase()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// No operand.
    Imp,
    /// The accumulator.
    Acc,
    /// An immediate as wide as the accumulator.
    ImmM,
    /// An immediate as wide as the index registers.
    ImmX,
    /// A one byte immediate.
    Imm8,
    /// `$12`
    Dp,
    /// `$12,x`
    Dpx,
    /// `$12,y`
    Dpy,
    /// `($12)`
    Ind,
    /// `($12,x)`
    Izx,
    /// `($12),y`
    Izy,
    /// `[$12]`
    Indl,
    /// `[$12],y`
    Indly,
    /// `$1234`
    Abs,
    /// `$1234,x`
    Abx,
    /// `$1234,y`
    Aby,
    /// `$123456`
    Long,
    /// `$123456,x`
    Longx,
    /// `$12,s`
    Sr,
    /// `($12,s),y`
    Sry,
    Rel,
    Rell,
    /// `($1234)`
    AbsInd,
    /// `($1234,x)`
    AbsIndx,
    /// `[$1234]`
    AbsIndl,
    /// Two banks.
    Move,
}

impl Mode {
    /// Bytes after the opcode, when the accumulator is 8 bits wide or not, and
    /// likewise the index registers.
    pub fn operand_bytes(self, m8: bool, x8: bool) -> u32 {
        use Mode::*;
        match self {
            Imp | Acc => 0,
            ImmM => 2 - m8 as u32,
            ImmX => 2 - x8 as u32,
            Imm8 | Dp | Dpx | Dpy | Ind | Izx | Izy | Indl | Indly | Sr | Sry | Rel => 1,
            Abs | Abx | Aby | Rell | AbsInd | AbsIndx | AbsIndl | Move => 2,
            Long | Longx => 3,
        }
    }
}

use Mode as M;
use Op::*;

#[rustfmt::skip]
pub static TABLE: [(Op, Mode); 256] = [
    // 0x00
    (Brk, M::Imm8), (Ora, M::Izx), (Cop, M::Imm8), (Ora, M::Sr), (Tsb, M::Dp), (Ora, M::Dp), (Asl, M::Dp), (Ora, M::Indl),
    (Php, M::Imp), (Ora, M::ImmM), (Asl, M::Acc), (Phd, M::Imp), (Tsb, M::Abs), (Ora, M::Abs), (Asl, M::Abs), (Ora, M::Long),
    // 0x10
    (Bpl, M::Rel), (Ora, M::Izy), (Ora, M::Ind), (Ora, M::Sry), (Trb, M::Dp), (Ora, M::Dpx), (Asl, M::Dpx), (Ora, M::Indly),
    (Clc, M::Imp), (Ora, M::Aby), (Inc, M::Acc), (Tcs, M::Imp), (Trb, M::Abs), (Ora, M::Abx), (Asl, M::Abx), (Ora, M::Longx),
    // 0x20
    (Jsr, M::Abs), (And, M::Izx), (Jsl, M::Long), (And, M::Sr), (Bit, M::Dp), (And, M::Dp), (Rol, M::Dp), (And, M::Indl),
    (Plp, M::Imp), (And, M::ImmM), (Rol, M::Acc), (Pld, M::Imp), (Bit, M::Abs), (And, M::Abs), (Rol, M::Abs), (And, M::Long),
    // 0x30
    (Bmi, M::Rel), (And, M::Izy), (And, M::Ind), (And, M::Sry), (Bit, M::Dpx), (And, M::Dpx), (Rol, M::Dpx), (And, M::Indly),
    (Sec, M::Imp), (And, M::Aby), (Dec, M::Acc), (Tsc, M::Imp), (Bit, M::Abx), (And, M::Abx), (Rol, M::Abx), (And, M::Longx),
    // 0x40
    (Rti, M::Imp), (Eor, M::Izx), (Wdm, M::Imm8), (Eor, M::Sr), (Mvp, M::Move), (Eor, M::Dp), (Lsr, M::Dp), (Eor, M::Indl),
    (Pha, M::Imp), (Eor, M::ImmM), (Lsr, M::Acc), (Phk, M::Imp), (Jmp, M::Abs), (Eor, M::Abs), (Lsr, M::Abs), (Eor, M::Long),
    // 0x50
    (Bvc, M::Rel), (Eor, M::Izy), (Eor, M::Ind), (Eor, M::Sry), (Mvn, M::Move), (Eor, M::Dpx), (Lsr, M::Dpx), (Eor, M::Indly),
    (Cli, M::Imp), (Eor, M::Aby), (Phy, M::Imp), (Tcd, M::Imp), (Jml, M::Long), (Eor, M::Abx), (Lsr, M::Abx), (Eor, M::Longx),
    // 0x60
    (Rts, M::Imp), (Adc, M::Izx), (Per, M::Rell), (Adc, M::Sr), (Stz, M::Dp), (Adc, M::Dp), (Ror, M::Dp), (Adc, M::Indl),
    (Pla, M::Imp), (Adc, M::ImmM), (Ror, M::Acc), (Rtl, M::Imp), (Jmp, M::AbsInd), (Adc, M::Abs), (Ror, M::Abs), (Adc, M::Long),
    // 0x70
    (Bvs, M::Rel), (Adc, M::Izy), (Adc, M::Ind), (Adc, M::Sry), (Stz, M::Dpx), (Adc, M::Dpx), (Ror, M::Dpx), (Adc, M::Indly),
    (Sei, M::Imp), (Adc, M::Aby), (Ply, M::Imp), (Tdc, M::Imp), (Jmp, M::AbsIndx), (Adc, M::Abx), (Ror, M::Abx), (Adc, M::Longx),
    // 0x80
    (Bra, M::Rel), (Sta, M::Izx), (Brl, M::Rell), (Sta, M::Sr), (Sty, M::Dp), (Sta, M::Dp), (Stx, M::Dp), (Sta, M::Indl),
    (Dey, M::Imp), (Bit, M::ImmM), (Txa, M::Imp), (Phb, M::Imp), (Sty, M::Abs), (Sta, M::Abs), (Stx, M::Abs), (Sta, M::Long),
    // 0x90
    (Bcc, M::Rel), (Sta, M::Izy), (Sta, M::Ind), (Sta, M::Sry), (Sty, M::Dpx), (Sta, M::Dpx), (Stx, M::Dpy), (Sta, M::Indly),
    (Tya, M::Imp), (Sta, M::Aby), (Txs, M::Imp), (Txy, M::Imp), (Stz, M::Abs), (Sta, M::Abx), (Stz, M::Abx), (Sta, M::Longx),
    // 0xa0
    (Ldy, M::ImmX), (Lda, M::Izx), (Ldx, M::ImmX), (Lda, M::Sr), (Ldy, M::Dp), (Lda, M::Dp), (Ldx, M::Dp), (Lda, M::Indl),
    (Tay, M::Imp), (Lda, M::ImmM), (Tax, M::Imp), (Plb, M::Imp), (Ldy, M::Abs), (Lda, M::Abs), (Ldx, M::Abs), (Lda, M::Long),
    // 0xb0
    (Bcs, M::Rel), (Lda, M::Izy), (Lda, M::Ind), (Lda, M::Sry), (Ldy, M::Dpx), (Lda, M::Dpx), (Ldx, M::Dpy), (Lda, M::Indly),
    (Clv, M::Imp), (Lda, M::Aby), (Tsx, M::Imp), (Tyx, M::Imp), (Ldy, M::Abx), (Lda, M::Abx), (Ldx, M::Aby), (Lda, M::Longx),
    // 0xc0
    (Cpy, M::ImmX), (Cmp, M::Izx), (Rep, M::Imm8), (Cmp, M::Sr), (Cpy, M::Dp), (Cmp, M::Dp), (Dec, M::Dp), (Cmp, M::Indl),
    (Iny, M::Imp), (Cmp, M::ImmM), (Dex, M::Imp), (Wai, M::Imp), (Cpy, M::Abs), (Cmp, M::Abs), (Dec, M::Abs), (Cmp, M::Long),
    // 0xd0
    (Bne, M::Rel), (Cmp, M::Izy), (Cmp, M::Ind), (Cmp, M::Sry), (Pei, M::Dp), (Cmp, M::Dpx), (Dec, M::Dpx), (Cmp, M::Indly),
    (Cld, M::Imp), (Cmp, M::Aby), (Phx, M::Imp), (Stp, M::Imp), (Jml, M::AbsIndl), (Cmp, M::Abx), (Dec, M::Abx), (Cmp, M::Longx),
    // 0xe0
    (Cpx, M::ImmX), (Sbc, M::Izx), (Sep, M::Imm8), (Sbc, M::Sr), (Cpx, M::Dp), (Sbc, M::Dp), (Inc, M::Dp), (Sbc, M::Indl),
    (Inx, M::Imp), (Sbc, M::ImmM), (Nop, M::Imp), (Xba, M::Imp), (Cpx, M::Abs), (Sbc, M::Abs), (Inc, M::Abs), (Sbc, M::Long),
    // 0xf0
    (Beq, M::Rel), (Sbc, M::Izy), (Sbc, M::Ind), (Sbc, M::Sry), (Pea, M::Abs), (Sbc, M::Dpx), (Inc, M::Dpx), (Sbc, M::Indly),
    (Sed, M::Imp), (Sbc, M::Aby), (Plx, M::Imp), (Xce, M::Imp), (Jsr, M::AbsIndx), (Sbc, M::Abx), (Inc, M::Abx), (Sbc, M::Longx),
];
