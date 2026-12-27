//! Instruction words of the R5900 to operations. It is a MIPS III without the
//! 64-bit multiplications and divisions, with 128-bit loads, a second pair of
//! `hi` and `lo`, parallel instructions (MMI), and the vector unit VU0 as its
//! coprocessor 2.

use super::state::REGISTERS;
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[rustfmt::skip]
pub enum Op {
    Sll, Srl, Sra, Sllv, Srlv, Srav, Dsll, Dsrl, Dsra, Dsll32, Dsrl32, Dsra32, Dsllv, Dsrlv, Dsrav,
    Jr, Jalr, Syscall, Break, Sync, Movz, Movn,
    Mfhi, Mthi, Mflo, Mtlo, Mfsa, Mtsa, Mtsab, Mtsah, Mult, Multu, Div, Divu,
    Mfhi1, Mthi1, Mflo1, Mtlo1, Mult1, Multu1, Div1, Divu1,
    Add, Addu, Sub, Subu, Dadd, Daddu, Dsub, Dsubu, And, Or, Xor, Nor, Slt, Sltu,
    Tge, Tgeu, Tlt, Tltu, Teq, Tne, Tgei, Tgeiu, Tlti, Tltiu, Teqi, Tnei,
    Bltz, Bgez, Bltzl, Bgezl, Bltzal, Bgezal, Bltzall, Bgezall,
    J, Jal, Beq, Bne, Blez, Bgtz, Beql, Bnel, Blezl, Bgtzl,
    Addi, Addiu, Daddi, Daddiu, Slti, Sltiu, Andi, Ori, Xori, Lui,
    Mfc0, Mtc0, Cop0, Eret, Bc0f, Bc0t, Bc0fl, Bc0tl,
    Mfc1, Cfc1, Mtc1, Ctc1, Bc1f, Bc1t, Bc1fl, Bc1tl, Fpu,
    Qmfc2, Cfc2, Qmtc2, Ctc2, Bc2f, Bc2t, Bc2fl, Bc2tl, Vu,
    Mmi,
    Lb, Lh, Lwl, Lw, Lbu, Lhu, Lwr, Lwu, Ld, Ldl, Ldr, Lq,
    Sb, Sh, Swl, Sw, Swr, Sd, Sdl, Sdr, Sq, Cache, Pref,
    Lwc1, Swc1, Lqc2, Sqc2,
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
        matches!(self.op, Beql | Bnel | Blezl | Bgtzl | Bltzl | Bgezl | Bltzall | Bgezall | Bc0fl | Bc0tl | Bc1fl | Bc1tl | Bc2fl | Bc2tl)
    }
    /// Whether the following instruction is its delay slot.
    pub fn has_delay_slot(self) -> bool {
        use Op::*;
        matches!(
            self.op,
            Jr | Jalr | J | Jal | Beq | Bne | Blez | Bgtz | Bltz | Bgez | Bltzal | Bgezal | Bc0f | Bc0t | Bc1f | Bc1t | Bc2f | Bc2t
        ) || self.is_likely()
    }
}

/// The instructions with opcode 28. Those that are not arithmetic on `hi` and
/// `lo` alone are carried out by a helper.
fn mmi(word: u32) -> Op {
    use Op::*;
    let (rs, rt, rd, sa) = (word >> 21 & 31, word >> 16 & 31, word >> 11 & 31, word >> 6 & 31);
    let known = |valid: u32| if valid >> sa & 1 != 0 { Mmi } else { Undefined };
    let bits = |v: &[u32]| v.iter().fold(0u32, |m, &n| m | 1 << n);
    match word & 63 {
        0 | 1 | 32 | 33 if sa == 0 => Mmi,
        4 if rt == 0 && sa == 0 => Mmi,
        8 => known(0xcfff_07ff),
        9 => known(bits(&[0, 2, 3, 4, 8, 9, 10, 12, 13, 14, 16, 17, 18, 19, 20, 21, 26, 27, 28, 29, 30, 31])),
        16 if rs == 0 && rt == 0 && sa == 0 => Mfhi1,
        17 if rt == 0 && rd == 0 && sa == 0 => Mthi1,
        18 if rs == 0 && rt == 0 && sa == 0 => Mflo1,
        19 if rt == 0 && rd == 0 && sa == 0 => Mtlo1,
        24 if sa == 0 => Mult1,
        25 if sa == 0 => Multu1,
        26 if rd == 0 && sa == 0 => Div1,
        27 if rd == 0 && sa == 0 => Divu1,
        40 => known(bits(&[1, 2, 3, 4, 5, 6, 7, 10, 16, 17, 18, 20, 21, 22, 24, 25, 26, 27])),
        41 => known(bits(&[0, 3, 8, 9, 10, 12, 13, 14, 18, 19, 26, 27, 30])),
        48 if rs == 0 && rt == 0 && sa <= 4 => Mmi,
        49 if rt == 0 && rd == 0 && sa == 0 => Mmi,
        52 | 54 | 55 | 60 | 62 | 63 if rs == 0 => Mmi,
        _ => Undefined,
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
            8 => when(rt == 0 && rd == 0, Jr),
            9 => when(rt == 0, Jalr),
            10 => when(sa == 0, Movz),
            11 => when(sa == 0, Movn),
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
            24 => when(sa == 0, Mult),
            25 => when(sa == 0, Multu),
            26 => when(rd == 0 && sa == 0, Div),
            27 => when(rd == 0 && sa == 0, Divu),
            32..=39 => when(sa == 0, [Add, Addu, Sub, Subu, And, Or, Xor, Nor][funct as usize - 32]),
            40 => when(rs == 0 && rt == 0 && sa == 0, Mfsa),
            41 => when(rt == 0 && rd == 0 && sa == 0, Mtsa),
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
            24 => Mtsab,
            25 => Mtsah,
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
            0 => Mfc0,
            4 => Mtc0,
            8 => *[Bc0f, Bc0t, Bc0fl, Bc0tl].get(rt as usize).unwrap_or(&Undefined),
            // TLB maintenance, and enabling and disabling interrupts.
            16 => match word & 0x001f_ffff {
                24 => Eret,
                1 | 2 | 6 | 8 | 56 | 57 => Cop0,
                _ => Undefined,
            },
            _ => Undefined,
        },
        17 => match rs {
            0 => when(word & 0x7ff == 0, Mfc1),
            2 => when(word & 0x7ff == 0, Cfc1),
            4 => when(word & 0x7ff == 0, Mtc1),
            6 => when(word & 0x7ff == 0, Ctc1),
            8 => *[Bc1f, Bc1t, Bc1fl, Bc1tl].get(rt as usize).unwrap_or(&Undefined),
            16 => when(matches!(funct, 0..=7 | 22 | 24..=26 | 28..=31 | 36 | 40 | 41 | 48 | 50 | 52 | 54), Fpu),
            20 => when(funct == 32, Fpu),
            _ => Undefined,
        },
        18 => match rs {
            1 => Qmfc2,
            2 => Cfc2,
            5 => Qmtc2,
            6 => Ctc2,
            8 => *[Bc2f, Bc2t, Bc2fl, Bc2tl].get(rt as usize).unwrap_or(&Undefined),
            16.. => Vu,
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
        28 => mmi(word),
        30 => Lq,
        31 => Sq,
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
        49 => Lwc1,
        51 => Pref,
        54 => Lqc2,
        55 => Ld,
        57 => Swc1,
        62 => Sqc2,
        63 => Sd,
        _ => Undefined,
    };
    Insn { word, op }
}

fn name(r: u32) -> &'static str {
    REGISTERS[r as usize].name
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
            Jr | Mthi | Mtlo | Mthi1 | Mtlo1 | Mtsa => write!(f, "{op} ${rs}"),
            Jalr => write!(f, "{op} ${rd}, ${rs}"),
            Mfhi | Mflo | Mfhi1 | Mflo1 | Mfsa => write!(f, "{op} ${rd}"),
            Div | Divu | Div1 | Divu1 | Tge | Tgeu | Tlt | Tltu | Teq | Tne => write!(f, "{op} ${rs}, ${rt}"),
            Mult | Multu | Mult1 | Multu1 | Movz | Movn | Add | Addu | Sub | Subu | Dadd | Daddu | Dsub | Dsubu | And
            | Or | Xor | Nor | Slt | Sltu => write!(f, "{op} ${rd}, ${rs}, ${rt}"),
            Syscall | Break => write!(f, "{op} {}", i.word >> 6 & 0xf_ffff),
            Tgei | Tgeiu | Tlti | Tltiu | Teqi | Tnei | Mtsab | Mtsah => write!(f, "{op} ${rs}, {}", i.simm() as i32),
            Bltz | Bgez | Bltzal | Bgezal | Blez | Bgtz | Bltzl | Bgezl | Bltzall | Bgezall | Blezl | Bgtzl => {
                write!(f, "{op} ${rs}, {:#x}", i.branch_target(addr))
            }
            Beq | Bne | Beql | Bnel => write!(f, "{op} ${rs}, ${rt}, {:#x}", i.branch_target(addr)),
            Bc0f | Bc0t | Bc0fl | Bc0tl | Bc1f | Bc1t | Bc1fl | Bc1tl | Bc2f | Bc2t | Bc2fl | Bc2tl => {
                write!(f, "{op} {:#x}", i.branch_target(addr))
            }
            J | Jal => write!(f, "{op} {:#x}", i.jump_target(addr)),
            Addi | Addiu | Daddi | Daddiu | Slti | Sltiu => write!(f, "{op} ${rt}, ${rs}, {}", i.simm() as i32),
            Andi | Ori | Xori => write!(f, "{op} ${rt}, ${rs}, {:#x}", i.imm()),
            Lui => write!(f, "{op} ${rt}, {:#x}", i.imm()),
            Mfc0 | Mtc0 => write!(f, "{op} ${rt}, ${}", i.rd()),
            Mfc1 | Cfc1 | Mtc1 | Ctc1 => write!(f, "{op} ${rt}, $f{}", i.rd()),
            Qmfc2 | Cfc2 | Qmtc2 | Ctc2 => write!(f, "{op} ${rt}, $vf{}", i.rd()),
            Sync | Cop0 | Eret | Cache | Pref => f.write_str(&op),
            Fpu => write!(f, "cop1 {:#x}", i.word & 0x03ff_ffff),
            Vu => write!(f, "cop2 {:#x}", i.word & 0x01ff_ffff),
            Mmi => write!(f, "mmi{}.{} ${rd}, ${rs}, ${rt}", i.word & 63, i.shamt()),
            Lwc1 | Swc1 => write!(f, "{op} $f{}, {}(${rs})", i.rt(), i.simm() as i32),
            Lqc2 | Sqc2 => write!(f, "{op} $vf{}, {}(${rs})", i.rt(), i.simm() as i32),
            _ => write!(f, "{op} ${rt}, {}(${rs})", i.simm() as i32),
        }
    }
}
