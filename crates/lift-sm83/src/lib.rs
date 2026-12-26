//! The Sharp SM83, the CPU of the Game Boy and Game Boy Color.
//!
//! All opcodes are defined; the eleven unused ones lock the CPU up, as they do
//! on the hardware. Every instruction states the machine cycles it takes and
//! accesses memory at the end of its cycle. The `HALT` bug, where the byte
//! after it is read twice, is not modelled.

pub mod asm;
mod lift;
pub mod state;
mod text;

pub use state::State;
pub use text::length;

use lift_core::*;

/// Trap: the bank mapping may have changed, so look up the PC again.
pub const SYNC: &str = "sm83_sync";
/// Trap: sleep until an interrupt is requested.
pub const HALT: &str = "sm83_halt";
/// Trap: `STOP`, which the Game Boy Color changes its speed with.
pub const STOP: &str = "sm83_stop";
/// Trap: the CPU has locked up. The argument is the opcode.
pub const JAM: &str = "sm83_jam";

pub struct Sm83;

pub static SM83: Sm83 = Sm83;

impl Architecture for Sm83 {
    fn isa(&self) -> Isa {
        Isa::Sm83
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
        Some(state::SP)
    }
    fn lift(&self, code: &dyn CodeSource, at: CodeAddr) -> Option<Lifted> {
        lift::lift(code, at)
    }
    fn disassemble(&self, code: &dyn CodeSource, at: CodeAddr) -> String {
        disassemble(code, at).unwrap_or_else(|| "<unmapped>".into())
    }
    fn is_undefined(&self, insn: &Lifted) -> bool {
        matches!(insn.flow, Flow::Syscall { name: JAM, .. })
    }
    /// `RST $38` is what erased ROM reads as.
    fn is_unlikely(&self, code: &dyn CodeSource, at: CodeAddr) -> bool {
        code.fetch8(at.addr).is_none_or(|op| op == 0xff)
    }
    /// The bus is eight bits wide.
    fn bus_address(&self, addr: u64, _: Ty) -> u64 {
        addr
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
    let op = code.fetch8(at.addr)?;
    if op == 0xcb {
        return Some(text::prefixed(code.fetch8(at.addr + 1)?));
    }
    let Some(mut t) = text::template(op) else {
        return Some(format!("db ${op:02x}"));
    };
    if op == 0xfb && code.fetch8(at.addr + 1).is_some_and(|n| n != 0xfb) {
        return Some(format!("ei / {}", disassemble(code, at.offset(1))?));
    }
    if (1..length(op) as u64).any(|n| code.patched(at.addr + n)) {
        for hole in ["{nn}", "{n}", "{r}", "{s}", "{h}"] {
            t = t.replace(hole, "<changing>");
        }
        return Some(t);
    }
    let byte = || code.fetch8(at.addr + 1);
    if t.contains("{nn}") {
        let w = u16::from_le_bytes([byte()?, code.fetch8(at.addr + 2)?]);
        t = t.replace("{nn}", &format!("${w:04x}"));
    } else if t.contains("{n}") {
        t = t.replace("{n}", &format!("${:02x}", byte()?));
    } else if t.contains("{r}") {
        let to = (at.addr as u16).wrapping_add(2).wrapping_add(byte()? as i8 as u16);
        t = t.replace("{r}", &format!("${to:04x}"));
    } else if t.contains("{s}") {
        t = t.replace("+{s}", &format!("{:+}", byte()? as i8)).replace("{s}", &(byte()? as i8).to_string());
    } else if t.contains("{h}") {
        t = t.replace("{h}", &format!("$ff{:02x}", byte()?));
    }
    Some(t)
}

#[cfg(test)]
mod tests;
