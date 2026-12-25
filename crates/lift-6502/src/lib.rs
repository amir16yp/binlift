//! The NMOS 6502 family.
//!
//! All 256 opcodes are defined, including the undocumented ones that software
//! relies on. A CPU is a [`Mos6502`], which only says whether decimal mode
//! exists; the parts used in consoles do not differ in anything else a program
//! can observe.
//!
//! Every instruction states the cycles it takes, page crossings included, and
//! accesses memory at the end of its last cycle. Known approximations: the
//! extra bus accesses the hardware makes in otherwise idle cycles are not
//! modelled, read-modify-write instructions write once, and the handful of
//! undocumented instructions with analog behaviour use its usual outcome.

pub mod asm;
mod lift;
pub mod opcode;
pub mod state;

pub use state::State;

use lift_core::*;
use opcode::{Mode, Op, TABLE};
use std::ops::Range;

/// Trap: the bank mapping may have changed, so look up the PC again.
pub const SYNC: &str = "m6502_sync";
/// Trap: the CPU has locked up. The argument is the opcode.
pub const JAM: &str = "m6502_jam";

pub struct Mos6502 {
    pub isa: Isa,
    pub decimal: bool,
}

pub static MOS6502: Mos6502 = Mos6502 { isa: Isa::Mos6502, decimal: true };
pub static RP2A03: Mos6502 = Mos6502 { isa: Isa::Rp2a03, decimal: false };

impl Architecture for Mos6502 {
    fn isa(&self) -> Isa {
        self.isa
    }
    fn registers(&self) -> &'static [RegDesc] {
        &state::REGISTERS
    }
    fn layout(&self) -> StateLayout {
        state::LAYOUT
    }
    fn link_register(&self) -> Option<RegId> {
        None
    }
    fn stack_register(&self) -> Option<RegId> {
        Some(state::S)
    }
    fn lift(&self, code: &dyn CodeSource, at: CodeAddr) -> Option<Lifted> {
        lift::lift(self, code, at)
    }
    fn disassemble(&self, code: &dyn CodeSource, at: CodeAddr) -> String {
        disassemble(code, at).unwrap_or_else(|| "<unmapped>".into())
    }
    fn is_undefined(&self, insn: &Lifted) -> bool {
        matches!(insn.flow, Flow::Syscall { name: JAM, .. })
    }
    fn is_unlikely(&self, code: &dyn CodeSource, at: CodeAddr) -> bool {
        code.fetch8(at.addr).is_none_or(|op| op == 0 || !opcode::is_official(op))
    }
    fn code_pointer(&self, value: u64) -> CodeAddr {
        CodeAddr::new(value, 0)
    }
    /// Subroutines have no recognisable beginning.
    fn is_prologue(&self, _: &dyn CodeSource, _: CodeAddr) -> bool {
        false
    }
}

fn disassemble(code: &dyn CodeSource, at: CodeAddr) -> Option<String> {
    let (op, mode) = TABLE[code.fetch8(at.addr)? as usize];
    let lo = || code.fetch8(at.addr + 1);
    let word = || Some(u16::from_le_bytes([lo()?, code.fetch8(at.addr + 2)?]));
    let name = op.name();
    Some(match mode {
        Mode::Imp => name,
        Mode::Acc => format!("{name} a"),
        Mode::Imm => format!("{name} #${:02x}", lo()?),
        Mode::Zp => format!("{name} ${:02x}", lo()?),
        Mode::Zpx => format!("{name} ${:02x},x", lo()?),
        Mode::Zpy => format!("{name} ${:02x},y", lo()?),
        Mode::Abs => format!("{name} ${:04x}", word()?),
        Mode::Abx => format!("{name} ${:04x},x", word()?),
        Mode::Aby => format!("{name} ${:04x},y", word()?),
        Mode::Ind => format!("{name} (${:04x})", word()?),
        Mode::Izx => format!("{name} (${:02x},x)", lo()?),
        Mode::Izy => format!("{name} (${:02x}),y", lo()?),
        Mode::Rel => format!("{name} ${:04x}", (at.addr as u16).wrapping_add(2).wrapping_add(lo()? as i8 as u16)),
    })
}

/// Absolute operands of what look like `JMP`, `JSR` and common loads and
/// stores in raw bytes. Good for statistics only.
pub fn absolute_operands(bytes: &[u8]) -> impl Iterator<Item = (Op, u16)> + '_ {
    bytes.windows(3).filter_map(|w| {
        let (op, mode) = TABLE[w[0] as usize];
        let usual = matches!(op, Op::Jmp | Op::Jsr | Op::Lda | Op::Sta | Op::Ldx | Op::Stx | Op::Ldy | Op::Sty);
        (usual && matches!(mode, Mode::Abs | Mode::Abx | Mode::Aby)).then_some((op, u16::from_le_bytes([w[1], w[2]])))
    })
}

/// Which of several windows a bank was linked for: the one it jumps to most.
pub fn home_window(bank: &[u8], windows: &[Range<u64>], canonical: fn(u64) -> u64) -> usize {
    let mut votes = vec![0; windows.len()];
    for (op, a) in absolute_operands(bank) {
        if matches!(op, Op::Jmp | Op::Jsr) {
            if let Some(n) = windows.iter().position(|w| w.contains(&canonical(a as u64))) {
                votes[n] += 1;
            }
        }
    }
    let best = votes.iter().copied().max().unwrap_or(0);
    votes.iter().position(|v| *v == best).unwrap_or(0)
}

#[cfg(test)]
mod tests;
