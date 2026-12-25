//! The opcode matrix.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Imp,
    Acc,
    Imm,
    Zp,
    Zpx,
    Zpy,
    Abs,
    Abx,
    Aby,
    /// `JMP (abs)`
    Ind,
    /// `(zp,X)`
    Izx,
    /// `(zp),Y`
    Izy,
    Rel,
}

impl Mode {
    pub const fn operand_bytes(self) -> u32 {
        match self {
            Mode::Imp | Mode::Acc => 0,
            Mode::Abs | Mode::Abx | Mode::Aby | Mode::Ind => 2,
            _ => 1,
        }
    }
}

#[rustfmt::skip]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Adc, And, Asl, Bcc, Bcs, Beq, Bit, Bmi, Bne, Bpl, Brk, Bvc, Bvs, Clc, Cld, Cli, Clv, Cmp, Cpx, Cpy,
    Dec, Dex, Dey, Eor, Inc, Inx, Iny, Jmp, Jsr, Lda, Ldx, Ldy, Lsr, Nop, Ora, Pha, Php, Pla, Plp, Rol,
    Ror, Rti, Rts, Sbc, Sec, Sed, Sei, Sta, Stx, Sty, Tax, Tay, Tsx, Txa, Txs, Tya,
    // Undocumented.
    Alr, Anc, Arr, Dcp, Isc, Jam, Las, Lax, Lxa, Rla, Rra, Sax, Sbx, Sha, Shs, Shx, Shy, Slo, Sre, Xaa,
}

impl Op {
    pub fn name(self) -> String {
        format!("{self:?}").to_lowercase()
    }
    pub fn is_documented(self) -> bool {
        (self as u8) < Op::Alr as u8
    }
}

pub fn is_official(opcode: u8) -> bool {
    match TABLE[opcode as usize].0 {
        Op::Nop => opcode == 0xea,
        Op::Sbc => opcode != 0xeb,
        op => op.is_documented(),
    }
}

/// Operation and addressing mode of every opcode.
#[rustfmt::skip]
pub static TABLE: [(Op, Mode); 256] = {
    use Mode::*;
    use Op::*;
    [
        (Brk,Imp),(Ora,Izx),(Jam,Imp),(Slo,Izx),(Nop,Zp ),(Ora,Zp ),(Asl,Zp ),(Slo,Zp ),
        (Php,Imp),(Ora,Imm),(Asl,Acc),(Anc,Imm),(Nop,Abs),(Ora,Abs),(Asl,Abs),(Slo,Abs),
        (Bpl,Rel),(Ora,Izy),(Jam,Imp),(Slo,Izy),(Nop,Zpx),(Ora,Zpx),(Asl,Zpx),(Slo,Zpx),
        (Clc,Imp),(Ora,Aby),(Nop,Imp),(Slo,Aby),(Nop,Abx),(Ora,Abx),(Asl,Abx),(Slo,Abx),
        (Jsr,Abs),(And,Izx),(Jam,Imp),(Rla,Izx),(Bit,Zp ),(And,Zp ),(Rol,Zp ),(Rla,Zp ),
        (Plp,Imp),(And,Imm),(Rol,Acc),(Anc,Imm),(Bit,Abs),(And,Abs),(Rol,Abs),(Rla,Abs),
        (Bmi,Rel),(And,Izy),(Jam,Imp),(Rla,Izy),(Nop,Zpx),(And,Zpx),(Rol,Zpx),(Rla,Zpx),
        (Sec,Imp),(And,Aby),(Nop,Imp),(Rla,Aby),(Nop,Abx),(And,Abx),(Rol,Abx),(Rla,Abx),
        (Rti,Imp),(Eor,Izx),(Jam,Imp),(Sre,Izx),(Nop,Zp ),(Eor,Zp ),(Lsr,Zp ),(Sre,Zp ),
        (Pha,Imp),(Eor,Imm),(Lsr,Acc),(Alr,Imm),(Jmp,Abs),(Eor,Abs),(Lsr,Abs),(Sre,Abs),
        (Bvc,Rel),(Eor,Izy),(Jam,Imp),(Sre,Izy),(Nop,Zpx),(Eor,Zpx),(Lsr,Zpx),(Sre,Zpx),
        (Cli,Imp),(Eor,Aby),(Nop,Imp),(Sre,Aby),(Nop,Abx),(Eor,Abx),(Lsr,Abx),(Sre,Abx),
        (Rts,Imp),(Adc,Izx),(Jam,Imp),(Rra,Izx),(Nop,Zp ),(Adc,Zp ),(Ror,Zp ),(Rra,Zp ),
        (Pla,Imp),(Adc,Imm),(Ror,Acc),(Arr,Imm),(Jmp,Ind),(Adc,Abs),(Ror,Abs),(Rra,Abs),
        (Bvs,Rel),(Adc,Izy),(Jam,Imp),(Rra,Izy),(Nop,Zpx),(Adc,Zpx),(Ror,Zpx),(Rra,Zpx),
        (Sei,Imp),(Adc,Aby),(Nop,Imp),(Rra,Aby),(Nop,Abx),(Adc,Abx),(Ror,Abx),(Rra,Abx),
        (Nop,Imm),(Sta,Izx),(Nop,Imm),(Sax,Izx),(Sty,Zp ),(Sta,Zp ),(Stx,Zp ),(Sax,Zp ),
        (Dey,Imp),(Nop,Imm),(Txa,Imp),(Xaa,Imm),(Sty,Abs),(Sta,Abs),(Stx,Abs),(Sax,Abs),
        (Bcc,Rel),(Sta,Izy),(Jam,Imp),(Sha,Izy),(Sty,Zpx),(Sta,Zpx),(Stx,Zpy),(Sax,Zpy),
        (Tya,Imp),(Sta,Aby),(Txs,Imp),(Shs,Aby),(Shy,Abx),(Sta,Abx),(Shx,Aby),(Sha,Aby),
        (Ldy,Imm),(Lda,Izx),(Ldx,Imm),(Lax,Izx),(Ldy,Zp ),(Lda,Zp ),(Ldx,Zp ),(Lax,Zp ),
        (Tay,Imp),(Lda,Imm),(Tax,Imp),(Lxa,Imm),(Ldy,Abs),(Lda,Abs),(Ldx,Abs),(Lax,Abs),
        (Bcs,Rel),(Lda,Izy),(Jam,Imp),(Lax,Izy),(Ldy,Zpx),(Lda,Zpx),(Ldx,Zpy),(Lax,Zpy),
        (Clv,Imp),(Lda,Aby),(Tsx,Imp),(Las,Aby),(Ldy,Abx),(Lda,Abx),(Ldx,Aby),(Lax,Aby),
        (Cpy,Imm),(Cmp,Izx),(Nop,Imm),(Dcp,Izx),(Cpy,Zp ),(Cmp,Zp ),(Dec,Zp ),(Dcp,Zp ),
        (Iny,Imp),(Cmp,Imm),(Dex,Imp),(Sbx,Imm),(Cpy,Abs),(Cmp,Abs),(Dec,Abs),(Dcp,Abs),
        (Bne,Rel),(Cmp,Izy),(Jam,Imp),(Dcp,Izy),(Nop,Zpx),(Cmp,Zpx),(Dec,Zpx),(Dcp,Zpx),
        (Cld,Imp),(Cmp,Aby),(Nop,Imp),(Dcp,Aby),(Nop,Abx),(Cmp,Abx),(Dec,Abx),(Dcp,Abx),
        (Cpx,Imm),(Sbc,Izx),(Nop,Imm),(Isc,Izx),(Cpx,Zp ),(Sbc,Zp ),(Inc,Zp ),(Isc,Zp ),
        (Inx,Imp),(Sbc,Imm),(Nop,Imp),(Sbc,Imm),(Cpx,Abs),(Sbc,Abs),(Inc,Abs),(Isc,Abs),
        (Beq,Rel),(Sbc,Izy),(Jam,Imp),(Isc,Izy),(Nop,Zpx),(Sbc,Zpx),(Inc,Zpx),(Isc,Zpx),
        (Sed,Imp),(Sbc,Aby),(Nop,Imp),(Isc,Aby),(Nop,Abx),(Sbc,Abx),(Inc,Abx),(Isc,Abx),
    ]
};
