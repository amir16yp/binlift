//! Decoding and naming of the x87 instructions, which are identified by their
//! escape byte and ModRM. What they do is in [`crate::helpers::fpu`].

use crate::insn::{Arg, Insn, Mem, Op, Operand};
use crate::{Level, Level::*};
use std::fmt;

/// What a memory form does with its operand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Access {
    Load(u8),
    Store(u8),
    LoadEnvironment,
    StoreEnvironment,
    Restore,
    Save,
}

/// Name, access and first CPU of a memory form. `opcode` is the escape byte
/// and ModRM.
pub fn memory_form(opcode: u16) -> Option<(&'static str, Access, Level)> {
    use Access::*;
    let (esc, reg) = ((opcode >> 8) - 0xd8, (opcode >> 3 & 7) as usize);
    const ARITH: [&str; 8] = ["fadd", "fmul", "fcom", "fcomp", "fsub", "fsubr", "fdiv", "fdivr"];
    const INT: [&str; 8] = ["fiadd", "fimul", "ficom", "ficomp", "fisub", "fisubr", "fidiv", "fidivr"];
    Some(match (esc, reg) {
        (0, r) => (ARITH[r], Load(32), I8086),
        (1, 0) => ("fld", Load(32), I8086),
        (1, 2) => ("fst", Store(32), I8086),
        (1, 3) => ("fstp", Store(32), I8086),
        (1, 4) => ("fldenv", LoadEnvironment, I8086),
        (1, 5) => ("fldcw", Load(16), I8086),
        (1, 6) => ("fnstenv", StoreEnvironment, I8086),
        (1, 7) => ("fnstcw", Store(16), I8086),
        (2, r) => (INT[r], Load(32), I8086),
        (3, 0) => ("fild", Load(32), I8086),
        (3, 1) => ("fisttp", Store(32), Prescott),
        (3, 2) => ("fist", Store(32), I8086),
        (3, 3) => ("fistp", Store(32), I8086),
        (3, 5) => ("fld", Load(80), I8086),
        (3, 7) => ("fstp", Store(80), I8086),
        (4, r) => (ARITH[r], Load(64), I8086),
        (5, 0) => ("fld", Load(64), I8086),
        (5, 1) => ("fisttp", Store(64), Prescott),
        (5, 2) => ("fst", Store(64), I8086),
        (5, 3) => ("fstp", Store(64), I8086),
        (5, 4) => ("frstor", Restore, I8086),
        (5, 6) => ("fnsave", Save, I8086),
        (5, 7) => ("fnstsw", Store(16), I8086),
        (6, r) => (INT[r], Load(16), I8086),
        (7, 0) => ("fild", Load(16), I8086),
        (7, 1) => ("fisttp", Store(16), Prescott),
        (7, 2) => ("fist", Store(16), I8086),
        (7, 3) => ("fistp", Store(16), I8086),
        (7, 4) => ("fbld", Load(80), I8086),
        (7, 5) => ("fild", Load(64), I8086),
        (7, 6) => ("fbstp", Store(80), I8086),
        (7, 7) => ("fistp", Store(64), I8086),
        _ => return None,
    })
}

/// How a register form names its operands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Operands {
    None,
    /// `ST(i)`.
    One,
    /// `ST, ST(i)`.
    TopFirst,
    /// `ST(i), ST`.
    TopSecond,
    Ax,
}

/// Name, operands and first CPU of a register form.
fn register_form(opcode: u16) -> Option<(&'static str, Operands, Level)> {
    use Operands::*;
    let (esc, modrm) = ((opcode >> 8) - 0xd8, opcode as u8);
    let reg = (modrm >> 3 & 7) as usize;
    let rm = modrm & 7;
    Some(match (esc, reg) {
        (0, r) => (["fadd", "fmul", "fcom", "fcomp", "fsub", "fsubr", "fdiv", "fdivr"][r], TopFirst, I8086),
        (1, 0) => ("fld", One, I8086),
        (1, 1) => ("fxch", One, I8086),
        _ if esc == 1 => {
            let (name, level) = match modrm {
                0xd0 => ("fnop", I8086),
                0xe0 => ("fchs", I8086),
                0xe1 => ("fabs", I8086),
                0xe4 => ("ftst", I8086),
                0xe5 => ("fxam", I8086),
                0xe8 => ("fld1", I8086),
                0xe9 => ("fldl2t", I8086),
                0xea => ("fldl2e", I8086),
                0xeb => ("fldpi", I8086),
                0xec => ("fldlg2", I8086),
                0xed => ("fldln2", I8086),
                0xee => ("fldz", I8086),
                0xf0 => ("f2xm1", I8086),
                0xf1 => ("fyl2x", I8086),
                0xf2 => ("fptan", I8086),
                0xf3 => ("fpatan", I8086),
                0xf4 => ("fxtract", I8086),
                0xf5 => ("fprem1", I386),
                0xf6 => ("fdecstp", I8086),
                0xf7 => ("fincstp", I8086),
                0xf8 => ("fprem", I8086),
                0xf9 => ("fyl2xp1", I8086),
                0xfa => ("fsqrt", I8086),
                0xfb => ("fsincos", I386),
                0xfc => ("frndint", I8086),
                0xfd => ("fscale", I8086),
                0xfe => ("fsin", I386),
                0xff => ("fcos", I386),
                _ => return Option::None,
            };
            (name, None, level)
        }
        (2, r @ 0..=3) => (["fcmovb", "fcmove", "fcmovbe", "fcmovu"][r], TopFirst, PentiumPro),
        (2, 5) if rm == 1 => ("fucompp", None, I386),
        (3, r @ 0..=3) => (["fcmovnb", "fcmovne", "fcmovnbe", "fcmovnu"][r], TopFirst, PentiumPro),
        (3, 4) => match rm {
            0 => ("fneni", None, I8086),
            1 => ("fndisi", None, I8086),
            2 => ("fnclex", None, I8086),
            3 => ("fninit", None, I8086),
            4 => ("fnsetpm", None, I286),
            _ => return Option::None,
        },
        (3, 5) => ("fucomi", TopFirst, PentiumPro),
        (3, 6) => ("fcomi", TopFirst, PentiumPro),
        (4, r) if r != 2 && r != 3 => {
            (["fadd", "fmul", "", "", "fsubr", "fsub", "fdivr", "fdiv"][r], TopSecond, I8086)
        }
        (5, 0) => ("ffree", One, I8086),
        (5, 2) => ("fst", One, I8086),
        (5, 3) => ("fstp", One, I8086),
        (5, 4) => ("fucom", One, I386),
        (5, 5) => ("fucomp", One, I386),
        (6, 3) if rm == 1 => ("fcompp", None, I8086),
        (6, r) if r != 2 && r != 3 => {
            (["faddp", "fmulp", "", "", "fsubrp", "fsubp", "fdivrp", "fdivp"][r], TopSecond, I8086)
        }
        // Undocumented, but executed by every CPU.
        (7, 0) => ("ffreep", One, I286),
        (7, 4) if rm == 0 => ("fnstsw", Ax, I286),
        (7, 5) => ("fucomip", TopFirst, PentiumPro),
        (7, 6) => ("fcomip", TopFirst, PentiumPro),
        _ => return Option::None,
    })
}

pub(crate) fn decode<B>(
    level: Level,
    bytes: &mut B,
    modrm: impl FnOnce(&mut B) -> Option<(u8, Option<Mem>)>,
    escape: u8,
    insn: &mut Insn,
) -> Option<bool> {
    let (byte, mem) = modrm(bytes)?;
    insn.opcode = (escape as u16) << 8 | byte as u16;
    insn.op = Op::X87;
    let found = match mem {
        Some(_) => memory_form(insn.opcode).map(|(_, access, l)| (l, Some(access))),
        None => register_form(insn.opcode).map(|(_, _, l)| (l, None)),
    };
    let Some((needs, access)) = found else { return Some(false) };
    if !level.has(needs) {
        return Some(false);
    }
    insn.level = needs;
    if let (Some(mem), Some(access)) = (mem, access) {
        let width = match access {
            Access::Load(w) | Access::Store(w) => w as u16,
            _ => 0,
        };
        insn.push_arg(Arg::Mem(Mem { width, ..mem }));
    }
    Some(true)
}

pub(crate) fn disassemble(f: &mut fmt::Formatter, opcode: u16, memory: Option<Operand>) -> fmt::Result {
    if let Some(m) = memory {
        let name = memory_form(opcode).map_or("(bad)", |x| x.0);
        return write!(f, "{name} {m}");
    }
    let Some((name, operands, _)) = register_form(opcode) else { return f.write_str("(bad)") };
    let i = opcode & 7;
    match operands {
        Operands::None => f.write_str(name),
        Operands::One => write!(f, "{name} st({i})"),
        Operands::TopFirst => write!(f, "{name} st, st({i})"),
        Operands::TopSecond => write!(f, "{name} st({i}), st"),
        Operands::Ax => write!(f, "{name} ax"),
    }
}
