//! MIPS, little endian: MIPS I as the R3000A in the PlayStation runs it,
//! including the moves to and commands of the GTE (coprocessor 2), and the
//! Allegrex of the PSP, with its floating point and vector units. The
//! runtimes carry out the coprocessors' arithmetic.

pub mod decode;
pub mod lift;
pub mod overlays;
pub mod r5900;
pub mod state;
#[cfg(test)]
mod tests;
pub mod vfpu;
pub mod vr4300;

pub use decode::{decode, decode_allegrex, Insn, Op};
pub use state::MipsState;

use lift_core::*;

/// `jr $ra`
const RETURN: u32 = 0x03e0_0008;

pub struct Mips {
    isa: Isa,
    decode: fn(u32) -> Insn,
}

pub static R3000A: Mips = Mips { isa: Isa::Mips, decode };
pub static ALLEGREX: Mips = Mips { isa: Isa::Allegrex, decode: decode_allegrex };

fn word(code: &dyn CodeSource, addr: u64) -> Option<u32> {
    if addr % 4 != 0 {
        return None;
    }
    code.fetch32(addr)
}

/// `addiu sp, sp, -n` or `daddiu sp, sp, -n`.
fn frame(w: u32) -> bool {
    matches!(w >> 16, 0x27bd | 0x67bd) && w & 0x8000 != 0
}

/// Ghidra's MIPS function start patterns, for the three MIPS processors.
fn function_start(code: &dyn CodeSource, at: CodeAddr) -> Start {
    let w = |n: u64| word(code, at.addr + 4 * n);
    let (Some(first), Some(second), Some(third)) = (w(0), w(1), w(2)) else { return Start::No };
    // `sw gp, n(sp)` or `sd gp, n(sp)` after the frame is how code that finds
    // its own globals begins.
    if frame(first) && matches!(second >> 16, 0xafbc | 0xffbc) {
        return Start::Anywhere;
    }
    // The frame, or `lui`, `lw` or both before it, or setting up `gp`.
    let lui = |w: u32| w >> 21 == 0x1e0;
    let lw = |w: u32| w >> 26 == 0x23;
    let opens = frame(first)
        || (lui(first) || lw(first)) && frame(second)
        || lui(first) && lw(second) && frame(third)
        || first >> 16 == 0x3c1c && second >> 16 == 0x279c;
    if opens {
        Start::AfterEnd
    } else {
        Start::No
    }
}

/// A return, or a jump elsewhere, then its delay slot and any padding.
fn follows_end(code: &dyn CodeSource, at: CodeAddr) -> bool {
    // The delay slot and up to three words of padding.
    (2..=5).any(|n| {
        let before = |m: u64| at.addr.checked_sub(4 * m).and_then(|a| word(code, a));
        let jumps = before(n).is_some_and(|w| {
            w == RETURN
                || w == 0x0320_0008             // jr t9
                || w >> 26 == 2                 // j
                || w >> 16 == 0x1000            // b
        });
        jumps && (1..n - 1).all(|m| before(m) == Some(0))
    })
}

impl Mips {
    /// Whether valid instructions from `a` on soon return or open a stack
    /// frame, as those of a function do and data hardly ever.
    fn reads_like_code(&self, code: &dyn CodeSource, a: u64) -> bool {
        if word(code, a) == Some(0) {
            return false;
        }
        for at in (a..).step_by(4).take(32) {
            let Some(w) = word(code, at) else { return false };
            if (self.decode)(w).op == Op::Undefined || self.is_unlikely(code, CodeAddr::new(at, 0)) {
                return false;
            }
            if w == RETURN || w >> 16 == 0x27bd && w & 0x8000 != 0 {
                return true;
            }
        }
        false
    }
}

impl Architecture for Mips {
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
        Some(RegId(state::RA as u16))
    }
    fn lift(&self, code: &dyn CodeSource, at: CodeAddr) -> Option<Lifted> {
        let i = (self.decode)(word(code, at.addr)?);
        let slot = i.has_delay_slot().then(|| word(code, at.addr + 4).map(self.decode)).flatten();
        Some(lift::lift(at, i, slot))
    }
    fn disassemble(&self, code: &dyn CodeSource, at: CodeAddr) -> String {
        let Some(w) = word(code, at.addr) else { return "<unmapped>".into() };
        let i = (self.decode)(w);
        let mut text = i.text(at.addr as u32).to_string();
        if let Some(slot) = i.has_delay_slot().then(|| word(code, at.addr + 4)).flatten() {
            text += &format!("; {}", (self.decode)(slot).text(at.addr as u32 + 4));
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
            let i = (self.decode)(w);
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
        // A pointer into RAM reads as a load relative to the zero register,
        // which compiled code has no use for.
        word(code, at.addr).is_some_and(|w| match self.isa {
            // On the PSP the same words are jumps, but to where nothing is.
            Isa::Allegrex => (0x0880_0000..0x0a00_0000).contains(&w),
            _ => w >> 24 == 0x80 && w & 0x00ff_ffff < 0x20_0000,
        })
    }
    fn bus_address(&self, addr: u64, ty: Ty) -> u64 {
        addr & !(ty.bytes() as u64 - 1)
    }
    fn code_pointer(&self, value: u64) -> CodeAddr {
        CodeAddr::new(value & !3, 0)
    }
    fn address_taken(&self, code: &dyn CodeSource, at: CodeAddr) -> Option<u64> {
        // The second half of a `lui` / `addiu` pair.
        let i = (self.decode)(word(code, at.addr)?);
        if !matches!(i.op, Op::Addiu | Op::Ori) || i.rs() == 0 {
            return None;
        }
        let high = (1..=8).find_map(|n| {
            let h = (self.decode)(word(code, at.addr.checked_sub(4 * n)?)?);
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
        // `addiu sp, sp, -n` opens a stack frame.
        let frame = w >> 16 == 0x27bd && w & 0x8000 != 0;
        // A function without one begins where the one before it returned.
        let after_return = w != 0 && at.addr.checked_sub(8).and_then(|a| word(code, a)) == Some(RETURN);
        frame || after_return
    }
    fn function_start(&self, code: &dyn CodeSource, at: CodeAddr) -> Start {
        // Nothing here runs PSP programs, so their Allegrex is left out.
        if self.isa == Isa::Allegrex {
            return Start::No;
        }
        function_start(code, at)
    }
    fn follows_end(&self, code: &dyn CodeSource, at: CodeAddr) -> bool {
        follows_end(code, at)
    }
}
