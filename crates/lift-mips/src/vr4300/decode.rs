//! Instruction words of the VR4300, a 64-bit MIPS III, to operations. Fields
//! that must be zero are checked, so that data is unlikely to pass for code.

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[rustfmt::skip]
pub enum Op {
    Sll, Srl, Sra, Sllv, Srlv, Srav,
    Dsll, Dsrl, Dsra, Dsll32, Dsrl32, Dsra32, Dsllv, Dsrlv, Dsrav,
    Jr, Jalr, Syscall, Break, Sync,
    Mfhi, Mthi, Mflo, Mtlo, Mult, Multu, Div, Divu, Dmult, Dmultu, Ddiv, Ddivu,
    Add, Addu, Sub, Subu, Dadd, Daddu, Dsub, Dsubu, And, Or, Xor, Nor, Slt, Sltu,
    Tge, Tgeu, Tlt, Tltu, Teq, Tne, Tgei, Tgeiu, Tlti, Tltiu, Teqi, Tnei,
    Bltz, Bgez, Bltzl, Bgezl, Bltzal, Bgezal, Bltzall, Bgezall,
    J, Jal, Beq, Bne, Blez, Bgtz, Beql, Bnel, Blezl, Bgtzl,
    Addi, Addiu, Daddi, Daddiu, Slti, Sltiu, Andi, Ori, Xori, Lui,
    Mfc0, Dmfc0, Mtc0, Dmtc0, Tlbr, Tlbwi, Tlbwr, Tlbp, Eret,
    Mfc1, Dmfc1, Cfc1, Mtc1, Dmtc1, Ctc1, Bc1f, Bc1t, Bc1fl, Bc1tl, Fpu,
    Lb, Lh, Lwl, Lw, Lbu, Lhu, Lwr, Lwu, Ld, Ldl, Ldr, Ll, Lld,
    Sb, Sh, Swl, Sw, Swr, Sd, Sdl, Sdr, Sc, Scd, Cache,
    Lwc1, Ldc1, Swc1, Sdc1,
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
    pub fn branch_target(self, addr: u32) -> u32 {
        addr.wrapping_add(4).wrapping_add(self.simm() << 2)
    }
    pub fn jump_target(self, addr: u32) -> u32 {
        addr.wrapping_add(4) & 0xf000_0000 | (self.word & 0x03ff_ffff) << 2
    }
    /// A branch whose delay slot only runs if it is taken.
    pub fn is_likely(self) -> bool {
        use Op::*;
        matches!(self.op, Beql | Bnel | Blezl | Bgtzl | Bltzl | Bgezl | Bltzall | Bgezall | Bc1fl | Bc1tl)
    }
    /// Whether the following instruction is its delay slot.
    pub fn has_delay_slot(self) -> bool {
        use Op::*;
        matches!(self.op, Jr | Jalr | J | Jal | Beq | Bne | Blez | Bgtz | Bltz | Bgez | Bltzal | Bgezal | Bc1f | Bc1t)
            || self.is_likely()
    }
}

pub fn decode(word: u32) -> Insn {
    use Op::*;
    let i = Insn { word, op: Undefined };
    let (rs, rt, rd, sa, funct) = (i.rs(), i.rt(), i.rd(), i.shamt(), word & 63);
    let when = |ok: bool, op: Op| if ok { op } else { Undefined };
    let op = match word >> 26 {
        0 => match funct {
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
            15 => when(word >> 11 == 0, Sync),
            16 => when(rs == 0 && rt == 0 && sa == 0, Mfhi),
            17 => when(rt == 0 && rd == 0 && sa == 0, Mthi),
            18 => when(rs == 0 && rt == 0 && sa == 0, Mflo),
            19 => when(rt == 0 && rd == 0 && sa == 0, Mtlo),
            20 => when(sa == 0, Dsllv),
            22 => when(sa == 0, Dsrlv),
            23 => when(sa == 0, Dsrav),
            24..=31 => {
                let op = [Mult, Multu, Div, Divu, Dmult, Dmultu, Ddiv, Ddivu][funct as usize - 24];
                when(rd == 0 && sa == 0, op)
            }
            32..=39 => when(sa == 0, [Add, Addu, Sub, Subu, And, Or, Xor, Nor][funct as usize - 32]),
            42..=47 => when(sa == 0, [Slt, Sltu, Dadd, Daddu, Dsub, Dsubu][funct as usize - 42]),
            48 => Tge,
            49 => Tgeu,
            50 => Tlt,
            51 => Tltu,
            52 => Teq,
            54 => Tne,
            56 => when(rs == 0, Dsll),
            58 => when(rs == 0, Dsrl),
            59 => when(rs == 0, Dsra),
            60 => when(rs == 0, Dsll32),
            62 => when(rs == 0, Dsrl32),
            63 => when(rs == 0, Dsra32),
            _ => Undefined,
        },
        1 => match rt {
            0 => Bltz,
            1 => Bgez,
            2 => Bltzl,
            3 => Bgezl,
            8 => Tgei,
            9 => Tgeiu,
            10 => Tlti,
            11 => Tltiu,
            12 => Teqi,
            14 => Tnei,
            16 => Bltzal,
            17 => Bgezal,
            18 => Bltzall,
            19 => Bgezall,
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
            1 => when(word & 0x7ff == 0, Dmfc0),
            4 => when(word & 0x7ff == 0, Mtc0),
            5 => when(word & 0x7ff == 0, Dmtc0),
            16 => match word & 0x001f_ffff {
                1 => Tlbr,
                2 => Tlbwi,
                6 => Tlbwr,
                8 => Tlbp,
                24 => Eret,
                _ => Undefined,
            },
            _ => Undefined,
        },
        17 => match rs {
            0 => when(word & 0x7ff == 0, Mfc1),
            1 => when(word & 0x7ff == 0, Dmfc1),
            2 => when(word & 0x7ff == 0, Cfc1),
            4 => when(word & 0x7ff == 0, Mtc1),
            5 => when(word & 0x7ff == 0, Dmtc1),
            6 => when(word & 0x7ff == 0, Ctc1),
            8 => match rt {
                0 => Bc1f,
                1 => Bc1t,
                2 => Bc1fl,
                3 => Bc1tl,
                _ => Undefined,
            },
            16 | 17 => when(matches!(funct, 0..=15 | 32 | 33 | 36 | 37 | 48..=63) && funct != 32 + (rs - 16), Fpu),
            20 | 21 => when(matches!(funct, 32 | 33), Fpu),
            _ => Undefined,
        },
        20 => Beql,
        21 => Bnel,
        22 => when(rt == 0, Blezl),
        23 => when(rt == 0, Bgtzl),
        24 => Daddi,
        25 => Daddiu,
        26 => Ldl,
        27 => Ldr,
        32 => Lb,
        33 => Lh,
        34 => Lwl,
        35 => Lw,
        36 => Lbu,
        37 => Lhu,
        38 => Lwr,
        39 => Lwu,
        40 => Sb,
        41 => Sh,
        42 => Swl,
        43 => Sw,
        44 => Sdl,
        45 => Sdr,
        46 => Swr,
        47 => Cache,
        48 => Ll,
        49 => Lwc1,
        52 => Lld,
        53 => Ldc1,
        55 => Ld,
        56 => Sc,
        57 => Swc1,
        60 => Scd,
        61 => Sdc1,
        63 => Sd,
        _ => Undefined,
    };
    Insn { word, op }
}

fn name(r: u32) -> &'static str {
    super::state::REGISTERS[r as usize].name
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
            Sll | Srl | Sra | Dsll | Dsrl | Dsra | Dsll32 | Dsrl32 | Dsra32 => {
                write!(f, "{op} ${rd}, ${rt}, {}", i.shamt())
            }
            Sllv | Srlv | Srav | Dsllv | Dsrlv | Dsrav => write!(f, "{op} ${rd}, ${rt}, ${rs}"),
            Jr | Mthi | Mtlo => write!(f, "{op} ${rs}"),
            Jalr => write!(f, "{op} ${rd}, ${rs}"),
            Mfhi | Mflo => write!(f, "{op} ${rd}"),
            Mult | Multu | Div | Divu | Dmult | Dmultu | Ddiv | Ddivu | Tge | Tgeu | Tlt | Tltu | Teq | Tne => {
                write!(f, "{op} ${rs}, ${rt}")
            }
            Add | Addu | Sub | Subu | Dadd | Daddu | Dsub | Dsubu | And | Or | Xor | Nor | Slt | Sltu => {
                write!(f, "{op} ${rd}, ${rs}, ${rt}")
            }
            Syscall | Break => write!(f, "{op} {}", i.word >> 6 & 0xf_ffff),
            Tgei | Tgeiu | Tlti | Tltiu | Teqi | Tnei => write!(f, "{op} ${rs}, {}", i.simm() as i32),
            Bltz | Bgez | Bltzal | Bgezal | Blez | Bgtz | Bltzl | Bgezl | Bltzall | Bgezall | Blezl | Bgtzl => {
                write!(f, "{op} ${rs}, {:#x}", i.branch_target(addr))
            }
            Beq | Bne | Beql | Bnel => write!(f, "{op} ${rs}, ${rt}, {:#x}", i.branch_target(addr)),
            J | Jal => write!(f, "{op} {:#x}", i.jump_target(addr)),
            Addi | Addiu | Daddi | Daddiu | Slti | Sltiu => write!(f, "{op} ${rt}, ${rs}, {}", i.simm() as i32),
            Andi | Ori | Xori => write!(f, "{op} ${rt}, ${rs}, {:#x}", i.imm()),
            Lui => write!(f, "{op} ${rt}, {:#x}", i.imm()),
            Mfc0 | Dmfc0 | Mtc0 | Dmtc0 => write!(f, "{op} ${rt}, ${}", i.rd()),
            Mfc1 | Dmfc1 | Cfc1 | Mtc1 | Dmtc1 | Ctc1 => write!(f, "{op} ${rt}, $f{}", i.rd()),
            Sync | Tlbr | Tlbwi | Tlbwr | Tlbp | Eret | Cache => f.write_str(&op),
            Bc1f | Bc1t | Bc1fl | Bc1tl => write!(f, "{op} {:#x}", i.branch_target(addr)),
            Fpu => write!(f, "cop1 {:#x}", i.word & 0x03ff_ffff),
            Lwc1 | Ldc1 | Swc1 | Sdc1 => write!(f, "{op} $f{}, {}(${rs})", i.rt(), i.simm() as i32),
            _ => write!(f, "{op} ${rt}, {}(${rs})", i.simm() as i32),
        }
    }
}
