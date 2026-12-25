//! The opcode matrices.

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
    /// `(zp)`
    Izp,
    /// `JMP (abs,X)`
    Iax,
    /// A zero page address and a branch target.
    Zpr,
    /// An immediate byte, then an address.
    ImmZp,
    ImmZpx,
    ImmAbs,
    ImmAbx,
    /// Source, destination and length of a block.
    Blk,
}

impl Mode {
    pub const fn operand_bytes(self) -> u32 {
        match self {
            Mode::Imp | Mode::Acc => 0,
            Mode::Abs | Mode::Abx | Mode::Aby | Mode::Ind | Mode::Iax | Mode::Zpr | Mode::ImmZp | Mode::ImmZpx => 2,
            Mode::ImmAbs | Mode::ImmAbx => 3,
            Mode::Blk => 6,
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
    // 65C02.
    Bra, Phx, Phy, Plx, Ply, Stz, Trb, Tsb,
    // HuC6280. `Swap` is its SAX, which has nothing to do with the NMOS one.
    Bbr, Bbs, Bsr, Cla, Clx, Cly, Csh, Csl, Rmb, Say, Set, Smb, St0, St1, St2, Swap, Sxy,
    Tai, Tam, Tdd, Tia, Tii, Tin, Tma, Tst,
    // Undocumented.
    Alr, Anc, Arr, Dcp, Isc, Jam, Las, Lax, Lxa, Rla, Rra, Sax, Sbx, Sha, Shs, Shx, Shy, Slo, Sre, Xaa,
}

impl Op {
    pub fn name(self) -> String {
        match self {
            Op::Swap => "sax".into(),
            _ => format!("{self:?}").to_lowercase(),
        }
    }
    pub fn is_documented(self) -> bool {
        (self as u8) < Op::Alr as u8
    }
}

/// Operation and addressing mode of every opcode.
pub type Table = [(Op, Mode); 256];

const fn patch(mut t: Table, changes: &[(u8, Op, Mode)]) -> Table {
    let mut n = 0;
    while n < changes.len() {
        t[changes[n].0 as usize] = (changes[n].1, changes[n].2);
        n += 1;
    }
    t
}

/// The 65SC02: what is not defined does nothing.
pub static CMOS: Table = SC02;

#[rustfmt::skip]
const SC02: Table = {
    use Mode::*;
    use Op::*;
    let mut t = NMOS;
    let mut n = 3;
    while n < 256 {
        t[n] = (Nop, Imp);
        n += 4;
    }
    patch(t, &[
        (0x02,Nop,Imm),(0x22,Nop,Imm),(0x42,Nop,Imm),(0x62,Nop,Imm),
        (0x04,Tsb,Zp ),(0x0c,Tsb,Abs),(0x14,Trb,Zp ),(0x1c,Trb,Abs),
        (0x12,Ora,Izp),(0x32,And,Izp),(0x52,Eor,Izp),(0x72,Adc,Izp),
        (0x92,Sta,Izp),(0xb2,Lda,Izp),(0xd2,Cmp,Izp),(0xf2,Sbc,Izp),
        (0x1a,Inc,Acc),(0x3a,Dec,Acc),(0x34,Bit,Zpx),(0x3c,Bit,Abx),(0x89,Bit,Imm),
        (0x5a,Phy,Imp),(0x7a,Ply,Imp),(0xda,Phx,Imp),(0xfa,Plx,Imp),
        (0x64,Stz,Zp ),(0x74,Stz,Zpx),(0x9c,Stz,Abs),(0x9e,Stz,Abx),
        (0x7c,Jmp,Iax),(0x80,Bra,Rel),
        (0x5c,Nop,Abs),(0xdc,Nop,Abs),(0xfc,Nop,Abs),
    ])
};

#[rustfmt::skip]
pub static HUC6280: Table = {
    use Mode::*;
    use Op::*;
    let mut t = patch(SC02, &[
        (0x02,Sxy,Imp),(0x22,Swap,Imp),(0x42,Say,Imp),(0x62,Cla,Imp),(0x82,Clx,Imp),(0xc2,Cly,Imp),
        (0xe2,Nop,Imp),(0x5c,Nop,Imp),(0xdc,Nop,Imp),(0xfc,Nop,Imp),
        (0x03,St0,Imm),(0x13,St1,Imm),(0x23,St2,Imm),(0x43,Tma,Imm),(0x53,Tam,Imm),
        (0x44,Bsr,Rel),(0x54,Csl,Imp),(0xd4,Csh,Imp),(0xf4,Set,Imp),
        (0x73,Tii,Blk),(0xc3,Tdd,Blk),(0xd3,Tin,Blk),(0xe3,Tia,Blk),(0xf3,Tai,Blk),
        (0x83,Tst,ImmZp),(0x93,Tst,ImmAbs),(0xa3,Tst,ImmZpx),(0xb3,Tst,ImmAbx),
    ]);
    let mut n = 0;
    while n < 8 {
        t[n << 4 | 0x07] = (Rmb, Zp);
        t[n << 4 | 0x87] = (Smb, Zp);
        t[n << 4 | 0x0f] = (Bbr, Zpr);
        t[n << 4 | 0x8f] = (Bbs, Zpr);
        n += 1;
    }
    t
};

/// The NMOS 6502 with its undocumented instructions.
pub static TABLE: Table = NMOS;

#[rustfmt::skip]
const NMOS: Table = {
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
