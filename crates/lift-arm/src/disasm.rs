//! Unified-syntax disassembly.

use crate::insn::*;
use std::fmt;

const REGS: [&str; 16] =
    ["r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7", "r8", "r9", "r10", "r11", "r12", "sp", "lr", "pc"];

fn r(n: u8) -> &'static str {
    REGS[n as usize]
}

fn list(l: u16) -> String {
    let regs: Vec<_> = (0..16).filter(|n| l >> n & 1 != 0).map(r).collect();
    format!("{{{}}}", regs.join(", "))
}

fn psr(spsr: bool) -> &'static str {
    if spsr {
        "spsr"
    } else {
        "cpsr"
    }
}

impl fmt::Display for Operand2 {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            Operand2::Imm { value, .. } => write!(f, "#{value:#x}"),
            Operand2::ShiftImm { rm, shift: Shift::Lsl, amount: 0 } => f.write_str(r(rm)),
            Operand2::ShiftImm { rm, shift: Shift::Ror, amount: 0 } => write!(f, "{}, rrx", r(rm)),
            Operand2::ShiftImm { rm, shift, amount } => {
                write!(f, "{}, {} #{}", r(rm), shift.name(), if amount == 0 { 32 } else { amount })
            }
            Operand2::ShiftReg { rm, shift, rs } => write!(f, "{}, {} {}", r(rm), shift.name(), r(rs)),
        }
    }
}

impl fmt::Display for Insn {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let c = self.cond.suffix();
        let sf = |s: bool| if s { "s" } else { "" };
        match self.op {
            // Shifts are MOV with a shifted operand; print the usual names.
            Op::Dp { op: DpOp::Mov, s, rd, op2: Operand2::ShiftImm { rm, shift, amount }, .. }
                if (shift, amount) != (Shift::Lsl, 0) =>
            {
                if (shift, amount) == (Shift::Ror, 0) {
                    return write!(f, "rrx{}{c} {}, {}", sf(s), r(rd), r(rm));
                }
                let n = if amount == 0 { 32 } else { amount };
                write!(f, "{}{}{c} {}, {}, #{n}", shift.name(), sf(s), r(rd), r(rm))
            }
            Op::Dp { op: DpOp::Mov, s, rd, op2: Operand2::ShiftReg { rm, shift, rs }, .. } => {
                write!(f, "{}{}{c} {}, {}, {}", shift.name(), sf(s), r(rd), r(rm), r(rs))
            }
            Op::Dp { op, rn, op2, .. } if op.is_test() => write!(f, "{}{c} {}, {op2}", op.name(), r(rn)),
            Op::Dp { op, s, rd, op2, .. } if op.is_move() => write!(f, "{}{}{c} {}, {op2}", op.name(), sf(s), r(rd)),
            Op::Dp { op, s, rd, rn, op2 } => write!(f, "{}{}{c} {}, {}, {op2}", op.name(), sf(s), r(rd), r(rn)),
            Op::Mul { s, rd, rm, rs, acc: None } => write!(f, "mul{}{c} {}, {}, {}", sf(s), r(rd), r(rm), r(rs)),
            Op::Mul { s, rd, rm, rs, acc: Some(rn) } => {
                write!(f, "mla{}{c} {}, {}, {}, {}", sf(s), r(rd), r(rm), r(rs), r(rn))
            }
            Op::MulLong { signed, acc, s, lo, hi, rm, rs } => {
                let name = match (signed, acc) {
                    (false, false) => "umull",
                    (false, true) => "umlal",
                    (true, false) => "smull",
                    (true, true) => "smlal",
                };
                write!(f, "{name}{}{c} {}, {}, {}, {}", sf(s), r(lo), r(hi), r(rm), r(rs))
            }
            Op::Mrs { spsr, rd } => write!(f, "mrs{c} {}, {}", r(rd), psr(spsr)),
            Op::Msr { spsr, mask, src } => {
                let fields: String =
                    "fsxc".chars().zip([8, 4, 2, 1]).filter(|(_, b)| mask & b != 0).map(|x| x.0).collect();
                write!(f, "msr{c} {}_{fields}, {src}", psr(spsr))
            }
            Op::Swp { byte, rd, rm, rn } => {
                write!(f, "swp{}{c} {}, {}, [{}]", if byte { "b" } else { "" }, r(rd), r(rm), r(rn))
            }
            Op::Mem { load, width, rd, rn, off, pre, up, wb, user } => {
                let w = match width {
                    Width::Word => "",
                    Width::Byte => "b",
                    Width::Half => "h",
                    Width::SByte => "sb",
                    Width::SHalf => "sh",
                };
                let t = if user { "t" } else { "" };
                write!(f, "{}{w}{t}{c} {}, [{}", if load { "ldr" } else { "str" }, r(rd), r(rn))?;
                if !pre {
                    f.write_str("]")?;
                }
                let sign = if up { "" } else { "-" };
                match off {
                    Operand2::Imm { value, .. } => write!(f, ", #{sign}{value:#x}")?,
                    _ => write!(f, ", {sign}{off}")?,
                }
                if pre {
                    f.write_str(if wb { "]!" } else { "]" })?;
                }
                Ok(())
            }
            Op::Multi { load, rn, list: l, pre, up, wb, s } => {
                if self.thumb && rn == SP {
                    return write!(f, "{} {}", if load { "pop" } else { "push" }, list(l));
                }
                let am = ["da", "ia", "db", "ib"][(pre as usize) << 1 | up as usize];
                // Thumb LDMIA with the base in the list is written without "!".
                let bang = wb && !(self.thumb && load && l >> rn & 1 != 0);
                write!(
                    f,
                    "{}{am}{c} {}{}, {}{}",
                    if load { "ldm" } else { "stm" },
                    r(rn),
                    if bang { "!" } else { "" },
                    list(l),
                    if s { "^" } else { "" }
                )
            }
            Op::Branch { target, link } => write!(f, "b{}{c} {target:#010x}", if link { "l" } else { "" }),
            Op::Bx { rm } => write!(f, "bx{c} {}", r(rm)),
            Op::BlHigh { off } => write!(f, "bl.high lr = pc + {off:#x}"),
            Op::BlLow { off } => write!(f, "bl.low lr + {off:#x}"),
            Op::Swi { imm } => write!(f, "svc{c} #{imm:#x}"),
            Op::Custom { def, raw } => write!(f, "{}{c} {}", def.name, (def.operands)(raw)),
            Op::Undefined { raw } if self.thumb => write!(f, ".inst.n {raw:#06x}"),
            Op::Undefined { raw } => write!(f, ".inst {raw:#010x}"),
        }
    }
}
