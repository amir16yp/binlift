//! The 6502 family.
//!
//! All 256 opcodes are defined, including the undocumented ones that software
//! relies on. A CPU is a [`Mos6502`]: an opcode table, and a [`Family`] for
//! what the same instructions do differently.
//!
//! The HuC6280 has an MMU, a video port and a clock switch. Its instructions
//! for them are accesses to addresses from [`PORTS`] on, which are out of reach
//! for all others.
//!
//! Every instruction states the cycles it takes, page crossings included, and
//! accesses memory at the end of its last cycle. Known approximations: the
//! extra bus accesses the hardware makes in otherwise idle cycles are not
//! modelled, read-modify-write instructions write once, and the handful of
//! undocumented instructions with analog behaviour use its usual outcome. The T
//! flag of the HuC6280 exists only as part of `SET` and the instruction after
//! it, which are lifted as one; block transfers do not use the stack.

pub mod asm;
mod lift;
pub mod opcode;
pub mod state;

pub use state::State;

use lift_core::*;
use opcode::{Mode, Op, Table, TABLE};
use std::ops::Range;

/// Trap: the bank mapping may have changed, so look up the PC again.
pub const SYNC: &str = "m6502_sync";
/// Trap: the CPU has locked up. The argument is the opcode.
pub const JAM: &str = "m6502_jam";

/// Trap: copy a block. The argument is `opcode << 48 | source << 32 |
/// destination << 16 | length`.
pub const BLOCK: &str = "m6502_block";

/// First address that is not memory.
pub const PORTS: u32 = 0x1_0000;
/// `ST0` to `ST2` write to this and the next two ports.
pub const PORT_VIDEO: u16 = 0;
/// `CSH` and `CSL` write 1 and 0.
pub const PORT_SPEED: u16 = 3;
/// `TAM` and `TMA` access this port plus their operand.
pub const PORT_MAP: u16 = 0x100;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    Nmos,
    Cmos,
    Huc6280,
}

pub struct Mos6502 {
    pub isa: Isa,
    pub family: Family,
    pub decimal: bool,
    pub table: &'static Table,
}

pub static MOS6502: Mos6502 = Mos6502 { isa: Isa::Mos6502, family: Family::Nmos, decimal: true, table: &TABLE };
pub static RP2A03: Mos6502 = Mos6502 { isa: Isa::Rp2a03, family: Family::Nmos, decimal: false, table: &TABLE };
pub static WDC65SC02: Mos6502 =
    Mos6502 { isa: Isa::Wdc65sc02, family: Family::Cmos, decimal: true, table: &opcode::CMOS };
pub static HUC6280: Mos6502 =
    Mos6502 { isa: Isa::Huc6280, family: Family::Huc6280, decimal: true, table: &opcode::HUC6280 };

impl Mos6502 {
    /// Where the zero page is. The stack follows it.
    pub fn zero_page(&self) -> u16 {
        if self.family == Family::Huc6280 {
            0x2000
        } else {
            0
        }
    }
    /// The bits of the status byte that are always set when it is pushed,
    /// except for B.
    pub fn status_ones(&self) -> u8 {
        if self.family == Family::Huc6280 {
            0
        } else {
            0x20
        }
    }
    /// Interrupts, `BRK` among them, clear the decimal flag.
    pub fn interrupts_clear_decimal(&self) -> bool {
        self.family != Family::Nmos
    }
    pub fn break_vector(&self) -> u16 {
        if self.family == Family::Huc6280 {
            0xfff6
        } else {
            0xfffe
        }
    }
    pub fn is_official(&self, opcode: u8) -> bool {
        match self.table[opcode as usize].0 {
            Op::Nop => opcode == 0xea,
            Op::Sbc => opcode != 0xeb,
            op => op.is_documented(),
        }
    }
    /// The name of an instruction, with the number of the bit it is about.
    pub fn mnemonic(&self, opcode: u8) -> String {
        let op = self.table[opcode as usize].0;
        match op {
            Op::Rmb | Op::Smb | Op::Bbr | Op::Bbs => format!("{}{}", op.name(), opcode >> 4 & 7),
            _ => op.name(),
        }
    }
}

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
        disassemble(self, code, at).unwrap_or_else(|| "<unmapped>".into())
    }
    fn is_undefined(&self, insn: &Lifted) -> bool {
        matches!(insn.flow, Flow::Syscall { name: JAM, .. })
    }
    fn is_unlikely(&self, code: &dyn CodeSource, at: CodeAddr) -> bool {
        code.fetch8(at.addr).is_none_or(|op| op == 0 || !self.is_official(op))
    }
    fn code_pointer(&self, value: u64) -> CodeAddr {
        CodeAddr::new(value, 0)
    }
    /// Subroutines have no recognisable beginning.
    fn is_prologue(&self, _: &dyn CodeSource, _: CodeAddr) -> bool {
        false
    }
}

fn disassemble(cpu: &Mos6502, code: &dyn CodeSource, at: CodeAddr) -> Option<String> {
    let opcode = code.fetch8(at.addr)?;
    let (op, mode) = cpu.table[opcode as usize];
    if op == Op::Set && lift::uses_t(cpu, code, at) {
        return Some(format!("set / {}", disassemble(cpu, code, at.offset(1))?));
    }
    let lo = || code.fetch8(at.addr + 1);
    let word_at = |n| Some(u16::from_le_bytes([code.fetch8(at.addr + n)?, code.fetch8(at.addr + n + 1)?]));
    let word = || word_at(1);
    let relative =
        |n: u64| Some((at.addr as u16).wrapping_add(n as u16 + 1).wrapping_add(code.fetch8(at.addr + n)? as i8 as u16));
    let name = cpu.mnemonic(opcode);
    if (1..=mode.operand_bytes() as u64).any(|n| code.patched(at.addr + n)) {
        return Some(format!("{name} <changing>"));
    }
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
        Mode::Rel => format!("{name} ${:04x}", relative(1)?),
        Mode::Izp => format!("{name} (${:02x})", lo()?),
        Mode::Iax => format!("{name} (${:04x},x)", word()?),
        Mode::Zpr => format!("{name} ${:02x},${:04x}", lo()?, relative(2)?),
        Mode::ImmZp => format!("{name} #${:02x},${:02x}", lo()?, code.fetch8(at.addr + 2)?),
        Mode::ImmZpx => format!("{name} #${:02x},${:02x},x", lo()?, code.fetch8(at.addr + 2)?),
        Mode::ImmAbs => format!("{name} #${:02x},${:04x}", lo()?, word_at(2)?),
        Mode::ImmAbx => format!("{name} #${:02x},${:04x},x", lo()?, word_at(2)?),
        Mode::Blk => format!("{name} ${:04x},${:04x},${:04x}", word()?, word_at(3)?, word_at(5)?),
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
