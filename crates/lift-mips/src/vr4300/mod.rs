//! The NEC VR4300 of the Nintendo 64: MIPS III, big endian, 64-bit registers,
//! with system control and floating point coprocessors. The runtime carries out
//! what the coprocessors do.

pub mod decode;
pub mod lift;
pub mod state;

pub use decode::{decode, Insn, Op};
pub use state::State;

use lift_core::*;

/// `jr $ra`
const RETURN: u32 = 0x03e0_0008;

pub struct Vr4300;

pub static VR4300: Vr4300 = Vr4300;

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

impl Vr4300 {
    /// Whether valid instructions from `a` on soon return or open a stack
    /// frame, as those of a function do and data hardly ever.
    fn reads_like_code(&self, code: &dyn CodeSource, a: u64) -> bool {
        match word(code, a).map(decode) {
            Some(i) if i.word == 0 => return false,
            // Only exception handlers begin by using the kernel's registers.
            Some(i) if matches!(i.op, Op::Lui | Op::Mfc0) && matches!(i.rt(), 26 | 27) => return true,
            _ => {}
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

impl Architecture for Vr4300 {
    fn isa(&self) -> Isa {
        Isa::Vr4300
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
        // A pointer into RAM reads as a load relative to the zero register.
        word(code, at.addr).is_some_and(|w| w >> 21 == 0x400)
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
    fn table_targets(&self, code: &dyn CodeSource, at: CodeAddr) -> Vec<u64> {
        // A jump through a table that is indexed without a bounds check, as
        // handwritten dispatchers do. Those with one, the analysis follows.
        let before = |from: u64, n: u64| from.checked_sub(4 * n).and_then(|a| Some((a, decode(word(code, a)?))));
        let Some((_, jump)) = before(at.addr, 0) else { return vec![] };
        if jump.op != Op::Jr || jump.rs() == 31 {
            return vec![];
        }
        let checked = (1..=16).filter_map(|n| before(at.addr, n)).any(|(_, i)| i.op == Op::Sltiu);
        let load = (1..=4).filter_map(|n| before(at.addr, n)).find(|(_, i)| i.op == Op::Lw && i.rt() == jump.rs());
        let Some((load_at, load)) = load.filter(|_| !checked) else { return vec![] };
        let high = (1..=4).filter_map(|n| before(load_at, n)).find(|(_, i)| i.op == Op::Lui && i.rt() == load.rs());
        let Some((_, high)) = high else { return vec![] };
        let table = (high.imm() << 16).wrapping_add(load.simm()) as u64;
        // As long as it leads near the jump.
        (0..64)
            .map_while(|n| word(code, table + 4 * n).map(u64::from))
            .take_while(|&t| t % 4 == 0 && t.abs_diff(at.addr) < 0x2000)
            .collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    struct Word(u32);

    impl CodeSource for Word {
        fn fetch16(&self, _: u64) -> Option<u16> {
            Some((self.0 >> 16) as u16)
        }
        fn fetch32(&self, _: u64) -> Option<u32> {
            Some(self.0)
        }
    }

    #[test]
    fn a_byte_load_is_not_a_pointer() {
        let at = CodeAddr::new(0, 0);
        // A pointer, then `lb v1, 7(v0)`, which begins with the same byte.
        assert!(VR4300.is_data(&Word(0x8003_1000), at));
        assert!(!VR4300.is_data(&Word(0x8043_0007), at));
    }
}
