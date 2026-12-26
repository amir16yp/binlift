//! Instruction words to operations. Fields that must be zero are checked, so
//! that data is unlikely to pass for code.

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[rustfmt::skip]
pub enum Op {
    Sll, Srl, Sra, Sllv, Srlv, Srav,
    Jr, Jalr, Syscall, Break,
    Mfhi, Mthi, Mflo, Mtlo, Mult, Multu, Div, Divu,
    Add, Addu, Sub, Subu, And, Or, Xor, Nor, Slt, Sltu,
    Bltz, Bgez, Bltzal, Bgezal,
    J, Jal, Beq, Bne, Blez, Bgtz,
    Addi, Addiu, Slti, Sltiu, Andi, Ori, Xori, Lui,
    Mfc0, Mtc0, Rfe,
    Mfc2, Cfc2, Mtc2, Ctc2, Gte,
    Lb, Lh, Lwl, Lw, Lbu, Lhu, Lwr, Sb, Sh, Swl, Sw, Swr, Lwc2, Swc2,
    // What the Allegrex of the PSP has besides.
    Rotr, Rotrv, Movz, Movn, Sync, Clz, Clo, Madd, Maddu, Msub, Msubu, Max, Min, Trap,
    Ext, Ins, Seb, Seh, Wsbh, Wsbw, Bitrev,
    Beql, Bnel, Blezl, Bgtzl, Bltzl, Bgezl, Bltzall, Bgezall,
    Ll, Sc, Cache,
    Mfc1, Cfc1, Mtc1, Ctc1, Bc1f, Bc1t, Bc1fl, Bc1tl, Fpu, Lwc1, Swc1,
    // Its vector unit.
    Bvf, Bvt, Bvfl, Bvtl, Mfv, Mtv, Vfpu, LvS, SvS, LvQ, SvQ, LvlQ, LvrQ, SvlQ, SvrQ,
    Undefined,
}

#[derive(Clone, Copy, Debug)]
pub struct Insn {
    pub word: u32,
    pub op: Op,
}

impl Insn {
    pub fn rs(self) -> u32 {
        self.word >> 21 & 31
    }
    pub fn rt(self) -> u32 {
        self.word >> 16 & 31
    }
    pub fn rd(self) -> u32 {
        self.word >> 11 & 31
    }
    pub fn shamt(self) -> u32 {
        self.word >> 6 & 31
    }
    pub fn imm(self) -> u32 {
        self.word & 0xffff
    }
    /// The immediate, sign extended.
    pub fn simm(self) -> u32 {
        self.word as u16 as i16 as u32
    }
    /// Target of a conditional branch at `addr`.
    pub fn branch_target(self, addr: u32) -> u32 {
        addr.wrapping_add(4).wrapping_add(self.simm() << 2)
    }
    /// Target of `j` or `jal` at `addr`.
    pub fn jump_target(self, addr: u32) -> u32 {
        addr.wrapping_add(4) & 0xf000_0000 | (self.word & 0x03ff_ffff) << 2
    }
    /// The vector register a load or store names.
    pub fn vfpu_register(self) -> u32 {
        // A single value takes two more bits from the offset, a quad one.
        let more = if matches!(self.op, Op::LvS | Op::SvS) { 3 } else { 1 };
        self.rt() | (self.word & more) << 5
    }
    /// Whether the following instruction is its delay slot.
    pub fn has_delay_slot(self) -> bool {
        use Op::*;
        matches!(self.op, Jr | Jalr | J | Jal | Beq | Bne | Blez | Bgtz | Bltz | Bgez | Bltzal | Bgezal)
            || matches!(self.op, Bc1f | Bc1t | Bvf | Bvt)
            || self.is_likely()
    }
    /// A branch whose delay slot only runs if it is taken.
    pub fn is_likely(self) -> bool {
        use Op::*;
        matches!(self.op, Beql | Bnel | Blezl | Bgtzl | Bltzl | Bgezl | Bltzall | Bgezall | Bc1fl | Bc1tl | Bvfl | Bvtl)
    }
}

pub fn decode(word: u32) -> Insn {
    use Op::*;
    let i = Insn { word, op: Undefined };
    let (rs, rt, rd, sa) = (i.rs(), i.rt(), i.rd(), i.shamt());
    let when = |ok: bool, op: Op| if ok { op } else { Undefined };
    let op = match word >> 26 {
        0 => match word & 63 {
            0 => when(rs == 0, Sll),
            2 => when(rs == 0, Srl),
            3 => when(rs == 0, Sra),
            4 => when(sa == 0, Sllv),
            6 => when(sa == 0, Srlv),
            7 => when(sa == 0, Srav),
            8 => when(rt == 0 && rd == 0 && sa == 0, Jr),
            9 => when(rt == 0 && sa == 0, Jalr),
            12 => Syscall,
            13 => Break,
            16 => when(rs == 0 && rt == 0 && sa == 0, Mfhi),
            17 => when(rt == 0 && rd == 0 && sa == 0, Mthi),
            18 => when(rs == 0 && rt == 0 && sa == 0, Mflo),
            19 => when(rt == 0 && rd == 0 && sa == 0, Mtlo),
            24 => when(rd == 0 && sa == 0, Mult),
            25 => when(rd == 0 && sa == 0, Multu),
            26 => when(rd == 0 && sa == 0, Div),
            27 => when(rd == 0 && sa == 0, Divu),
            32 => when(sa == 0, Add),
            33 => when(sa == 0, Addu),
            34 => when(sa == 0, Sub),
            35 => when(sa == 0, Subu),
            36 => when(sa == 0, And),
            37 => when(sa == 0, Or),
            38 => when(sa == 0, Xor),
            39 => when(sa == 0, Nor),
            42 => when(sa == 0, Slt),
            43 => when(sa == 0, Sltu),
            _ => Undefined,
        },
        1 => match rt {
            0 => Bltz,
            1 => Bgez,
            16 => Bltzal,
            17 => Bgezal,
            _ => Undefined,
        },
        2 => J,
        3 => Jal,
        4 => Beq,
        5 => Bne,
        6 => when(rt == 0, Blez),
        7 => when(rt == 0, Bgtz),
        8 => Addi,
        9 => Addiu,
        10 => Slti,
        11 => Sltiu,
        12 => Andi,
        13 => Ori,
        14 => Xori,
        15 => when(rs == 0, Lui),
        16 => match rs {
            0 => when(word & 0x7ff == 0, Mfc0),
            4 => when(word & 0x7ff == 0, Mtc0),
            16 => when(word & 0x001f_ffff == 16, Rfe),
            _ => Undefined,
        },
        18 => match rs {
            0 => when(word & 0x7ff == 0, Mfc2),
            2 => when(word & 0x7ff == 0, Cfc2),
            4 => when(word & 0x7ff == 0, Mtc2),
            6 => when(word & 0x7ff == 0, Ctc2),
            16..=31 => Gte,
            _ => Undefined,
        },
        32 => Lb,
        33 => Lh,
        34 => Lwl,
        35 => Lw,
        36 => Lbu,
        37 => Lhu,
        38 => Lwr,
        40 => Sb,
        41 => Sh,
        42 => Swl,
        43 => Sw,
        46 => Swr,
        50 => Lwc2,
        58 => Swc2,
        _ => Undefined,
    };
    Insn { word, op }
}

/// An instruction word as the Allegrex reads it. It has no GTE; coprocessor 2
/// is its vector unit.
pub fn decode_allegrex(word: u32) -> Insn {
    use Op::*;
    let i = Insn { word, op: Undefined };
    let (rs, rt, rd, sa, funct) = (i.rs(), i.rt(), i.rd(), i.shamt(), word & 63);
    let when = |ok: bool, op: Op| if ok { op } else { Undefined };
    let op = match word >> 26 {
        0 => match funct {
            2 if rs == 1 => Rotr,
            6 if sa == 1 => Rotrv,
            10 => when(sa == 0, Movz),
            11 => when(sa == 0, Movn),
            15 => when(word >> 11 == 0, Sync),
            22 => when(rt == 0 && sa == 0, Clz),
            23 => when(rt == 0 && sa == 0, Clo),
            28 => when(rd == 0 && sa == 0, Madd),
            29 => when(rd == 0 && sa == 0, Maddu),
            44 => when(sa == 0, Max),
            45 => when(sa == 0, Min),
            46 => when(rd == 0 && sa == 0, Msub),
            47 => when(rd == 0 && sa == 0, Msubu),
            48..=52 | 54 => Trap,
            _ => return decode(word),
        },
        1 => match rt {
            2 => Bltzl,
            3 => Bgezl,
            18 => Bltzall,
            19 => Bgezall,
            _ => return decode(word),
        },
        17 => match rs {
            0 => when(word & 0x7ff == 0, Mfc1),
            2 => when(word & 0x7ff == 0, Cfc1),
            4 => when(word & 0x7ff == 0, Mtc1),
            6 => when(word & 0x7ff == 0, Ctc1),
            8 => match rt {
                0 => Bc1f,
                1 => Bc1t,
                2 => Bc1fl,
                3 => Bc1tl,
                _ => Undefined,
            },
            16 => when(matches!(funct, 0..=7 | 12..=15 | 36 | 48..=63), Fpu),
            20 => when(funct == 32, Fpu),
            _ => Undefined,
        },
        20 => Beql,
        21 => Bnel,
        22 => when(rt == 0, Blezl),
        23 => when(rt == 0, Bgtzl),
        31 => match funct {
            0 => Ext,
            4 => Ins,
            32 if rs == 0 => match sa {
                2 => Wsbh,
                3 => Wsbw,
                16 => Seb,
                20 => Bitrev,
                24 => Seh,
                _ => Undefined,
            },
            _ => Undefined,
        },
        47 => Cache,
        48 => Ll,
        49 => Lwc1,
        56 => Sc,
        57 => Swc1,
        16 if rs == 16 => Undefined,
        18 => match rs {
            3 => when(word & 0xff00 == 0, Mfv),
            7 => when(word & 0xff00 == 0, Mtv),
            8 => match rt & 3 {
                0 => Bvf,
                1 => Bvt,
                2 => Bvfl,
                _ => Bvtl,
            },
            _ => Undefined,
        },
        24 | 25 | 27 | 52 | 55 | 60 => when(crate::vfpu::known(word), Vfpu),
        50 => LvS,
        53 if word & 2 == 0 => LvlQ,
        53 => LvrQ,
        54 => LvQ,
        58 => SvS,
        61 if word & 2 == 0 => SvlQ,
        61 => SvrQ,
        62 => SvQ,
        // `vnop`, `vsync` and `vflush`.
        63 => when(word >> 16 == 0xffff, Sync),
        _ => return decode(word),
    };
    Insn { word, op }
}

fn name(r: u32) -> &'static str {
    crate::state::REGISTERS[r as usize].name
}

impl Insn {
    /// Assembly text of the instruction at `addr`.
    pub fn text(self, addr: u32) -> Text {
        Text(self, addr)
    }
}

pub struct Text(Insn, u32);

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use Op::*;
        let Text(i, addr) = *self;
        if i.word == 0 {
            return f.write_str("nop");
        }
        if i.op == Undefined {
            return write!(f, ".word {:#010x}", i.word);
        }
        let op = format!("{:?}", i.op).to_lowercase();
        let (rs, rt, rd) = (name(i.rs()), name(i.rt()), name(i.rd()));
        match i.op {
            Sll | Srl | Sra => write!(f, "{op} ${rd}, ${rt}, {}", i.shamt()),
            Sllv | Srlv | Srav => write!(f, "{op} ${rd}, ${rt}, ${rs}"),
            Jr | Mthi | Mtlo => write!(f, "{op} ${rs}"),
            Jalr => write!(f, "{op} ${rd}, ${rs}"),
            Mfhi | Mflo => write!(f, "{op} ${rd}"),
            Mult | Multu | Div | Divu => write!(f, "{op} ${rs}, ${rt}"),
            Add | Addu | Sub | Subu | And | Or | Xor | Nor | Slt | Sltu => write!(f, "{op} ${rd}, ${rs}, ${rt}"),
            Syscall | Break => write!(f, "{op} {}", i.word >> 6 & 0xf_ffff),
            Bltz | Bgez | Bltzal | Bgezal | Blez | Bgtz => write!(f, "{op} ${rs}, {:#x}", i.branch_target(addr)),
            Beq | Bne => write!(f, "{op} ${rs}, ${rt}, {:#x}", i.branch_target(addr)),
            J | Jal => write!(f, "{op} {:#x}", i.jump_target(addr)),
            Addi | Addiu | Slti | Sltiu => write!(f, "{op} ${rt}, ${rs}, {}", i.simm() as i32),
            Andi | Ori | Xori => write!(f, "{op} ${rt}, ${rs}, {:#x}", i.imm()),
            Lui => write!(f, "{op} ${rt}, {:#x}", i.imm()),
            Mfc0 | Mtc0 | Mfc2 | Cfc2 | Mtc2 | Ctc2 => write!(f, "{op} ${rt}, ${}", i.rd()),
            Rfe => f.write_str("rfe"),
            Gte => write!(f, "cop2 {:#x}", i.word & 0x01ff_ffff),
            Lb | Lh | Lwl | Lw | Lbu | Lhu | Lwr | Sb | Sh | Swl | Sw | Swr => {
                write!(f, "{op} ${rt}, {}(${rs})", i.simm() as i32)
            }
            Lwc2 | Swc2 => write!(f, "{op} ${}, {}(${rs})", i.rt(), i.simm() as i32),
            Rotr => write!(f, "{op} ${rd}, ${rt}, {}", i.shamt()),
            Rotrv => write!(f, "{op} ${rd}, ${rt}, ${rs}"),
            Movz | Movn | Max | Min => write!(f, "{op} ${rd}, ${rs}, ${rt}"),
            Clz | Clo => write!(f, "{op} ${rd}, ${rs}"),
            Madd | Maddu | Msub | Msubu => write!(f, "{op} ${rs}, ${rt}"),
            Ext => write!(f, "{op} ${rt}, ${rs}, {}, {}", i.shamt(), i.rd() + 1),
            Ins => write!(f, "{op} ${rt}, ${rs}, {}, {}", i.shamt(), (i.rd() + 1).wrapping_sub(i.shamt())),
            Seb | Seh | Wsbh | Wsbw | Bitrev => write!(f, "{op} ${rd}, ${rt}"),
            Beql | Bnel => write!(f, "{op} ${rs}, ${rt}, {:#x}", i.branch_target(addr)),
            Blezl | Bgtzl | Bltzl | Bgezl | Bltzall | Bgezall => {
                write!(f, "{op} ${rs}, {:#x}", i.branch_target(addr))
            }
            Bc1f | Bc1t | Bc1fl | Bc1tl => write!(f, "{op} {:#x}", i.branch_target(addr)),
            Sync | Cache | Trap => f.write_str(&op),
            Mfc1 | Cfc1 | Mtc1 | Ctc1 => write!(f, "{op} ${rt}, $f{}", i.rd()),
            Fpu => write!(f, "cop1 {:#x}", i.word & 0x03ff_ffff),
            Ll | Sc => write!(f, "{op} ${rt}, {}(${rs})", i.simm() as i32),
            Mfv | Mtv => write!(f, "{op} ${rt}, {}", i.word & 0xff),
            Bvf | Bvt | Bvfl | Bvtl => write!(f, "{op} {}, {:#x}", i.word >> 18 & 7, i.branch_target(addr)),
            Vfpu => write!(f, "vfpu {:#010x}", i.word),
            LvS | SvS | LvQ | SvQ | LvlQ | LvrQ | SvlQ | SvrQ => {
                write!(f, "{op} {}, {}(${rs})", i.vfpu_register(), (i.simm() & !3) as i32)
            }
            Lwc1 | Swc1 => write!(f, "{op} $f{}, {}(${rs})", i.rt(), i.simm() as i32),
            Undefined => unreachable!(),
        }
    }
}
