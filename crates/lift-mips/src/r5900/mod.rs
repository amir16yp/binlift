//! The R5900 of the PlayStation 2's Emotion Engine, little endian. The runtime
//! carries out what the coprocessors and the parallel instructions do.

pub mod decode;
pub mod lift;
pub mod micro;
pub mod state;
#[cfg(test)]
mod tests;

pub use decode::{decode, Insn, Op};
pub use micro::{Call, Micro};
pub use state::State;

use lift_core::*;

/// `jr $ra`
const RETURN: u32 = 0x03e0_0008;
/// Main memory.
const RAM: u64 = 32 << 20;

pub struct R5900;

pub static EE: R5900 = R5900;

fn word(code: &dyn CodeSource, addr: u64) -> Option<u32> {
    if addr % 4 != 0 {
        return None;
    }
    code.fetch32(addr)
}

fn opens_frame(w: u32) -> bool {
    // `addiu sp, sp, -n` or `daddiu sp, sp, -n`.
    matches!(w >> 16, 0x27bd | 0x67bd) && w & 0x8000 != 0
}

impl R5900 {
    /// Whether valid instructions from `a` on soon return or open a stack
    /// frame, as those of a function do and data hardly ever.
    fn reads_like_code(&self, code: &dyn CodeSource, a: u64) -> bool {
        if word(code, a) == Some(0) {
            return false;
        }
        for at in (a..).step_by(4).take(32) {
            let Some(w) = word(code, at) else { return false };
            if decode(w).op == Op::Undefined || self.is_unlikely(code, CodeAddr::new(at, 0)) {
                return false;
            }
            if w == RETURN || opens_frame(w) {
                return true;
            }
        }
        false
    }
}

impl Architecture for R5900 {
    fn isa(&self) -> Isa {
        Isa::R5900
    }
    fn registers(&self) -> &'static [RegDesc] {
        &state::REGISTERS
    }
    fn layout(&self) -> StateLayout {
        state::LAYOUT
    }
    fn link_register(&self) -> Option<RegId> {
        Some(RegId(state::RA as u16))
    }
    fn lift(&self, code: &dyn CodeSource, at: CodeAddr) -> Option<Lifted> {
        let i = decode(word(code, at.addr)?);
        let slot = i.has_delay_slot().then(|| word(code, at.addr + 4).map(decode)).flatten();
        Some(lift::lift(at, i, slot))
    }
    fn disassemble(&self, code: &dyn CodeSource, at: CodeAddr) -> String {
        let Some(w) = word(code, at.addr) else { return "<unmapped>".into() };
        let i = decode(w);
        let mut text = i.text(at.addr as u32).to_string();
        if let Some(slot) = i.has_delay_slot().then(|| word(code, at.addr + 4)).flatten() {
            text += &format!("; {}", decode(slot).text(at.addr as u32 + 4));
        }
        text
    }
    fn is_undefined(&self, insn: &Lifted) -> bool {
        matches!(insn.flow, Flow::Syscall { name: lift::UNDEFINED, .. })
    }
    fn is_unlikely(&self, code: &dyn CodeSource, at: CodeAddr) -> bool {
        // Compilers write nothing to the zero register, except as `nop`.
        word(code, at.addr).is_some_and(|w| {
            use Op::*;
            let i = decode(w);
            let dest = match i.op {
                Sll | Srl | Sra | Sllv | Srlv | Srav | Add | Addu | Sub | Subu | And | Or | Xor | Nor | Slt | Sltu => {
                    Some(i.rd())
                }
                Addi | Addiu | Slti | Sltiu | Andi | Ori | Xori | Lui => Some(i.rt()),
                _ => None,
            };
            w != 0 && dest == Some(0)
        })
    }
    fn is_data(&self, code: &dyn CodeSource, at: CodeAddr) -> bool {
        // A pointer into RAM reads as a branch-free instruction that does not
        // exist or as a shift into nowhere; only the latter needs saying.
        word(code, at.addr).is_some_and(|w| w != 0 && w < RAM as u32 && w >> 11 & 31 == 0 && w & 63 == 0)
    }
    fn code_pointer(&self, value: u64) -> CodeAddr {
        CodeAddr::new(value & 0xffff_fffc, 0)
    }
    fn address_taken(&self, code: &dyn CodeSource, at: CodeAddr) -> Option<u64> {
        // The second half of a `lui` / `addiu` pair.
        let i = decode(word(code, at.addr)?);
        if !matches!(i.op, Op::Addiu | Op::Daddiu | Op::Ori) || i.rs() == 0 {
            return None;
        }
        let high = (1..=8).find_map(|n| {
            let h = decode(word(code, at.addr.checked_sub(4 * n)?)?);
            (h.op == Op::Lui && h.rt() == i.rs()).then(|| h.imm() << 16)
        })?;
        let a = if i.op == Op::Ori { high | i.imm() } else { high.wrapping_add(i.simm()) } as u64;
        // Data has such addresses too; only take what reads like a function.
        self.reads_like_code(code, a).then_some(a)
    }
    fn alignment(&self, _mode: u8) -> u64 {
        4
    }
    fn is_prologue(&self, code: &dyn CodeSource, at: CodeAddr) -> bool {
        let Some(w) = word(code, at.addr) else { return false };
        // A function without a frame begins where the one before it returned.
        let after_return = w != 0 && at.addr.checked_sub(8).and_then(|a| word(code, a)) == Some(RETURN);
        opens_frame(w) || after_return
    }
    fn function_start(&self, code: &dyn CodeSource, at: CodeAddr) -> Start {
        crate::function_start(code, at)
    }
    fn follows_end(&self, code: &dyn CodeSource, at: CodeAddr) -> bool {
        crate::follows_end(code, at)
    }
}
