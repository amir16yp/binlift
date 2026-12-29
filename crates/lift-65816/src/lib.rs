//! The WDC 65C816, the CPU of the Super Nintendo.
//!
//! How wide the accumulator and the index registers are decides how long many
//! instructions are. That is the decoder mode of an address: see
//! [`state::MODE_M`] and its neighbours.
//!
//! Addresses are the 24 bits that the CPU puts on its bus. Time is counted in
//! master clocks, of which a CPU cycle takes 6, 8 or 12. An instruction spends
//! what its own bytes and the cycles without an access take, as the state says
//! they do. The runtime adds the time of each access to memory, as only it knows
//! where that goes.

pub mod asm;
mod lift;
pub mod opcode;
pub mod state;

pub use state::State;

use lift_core::*;
use opcode::{Mode, Op, TABLE};

/// Pure helper: addition and subtraction in decimal mode. See [`decimal`].
pub const DECIMAL: &str = "w65816_decimal";
/// Trap: wait for an interrupt.
pub const WAI: &str = "w65816_wai";
/// Trap: the CPU stops until a reset.
pub const STP: &str = "w65816_stp";

/// `a + m + carry` or `a - m - borrow` in decimal. `how` holds the carry in
/// bit 0, subtraction in bit 1 and 16-bit width in bit 2. Returns the result,
/// with the carry in bit 16 and the overflow in bit 17.
pub fn decimal(a: u32, m: u32, how: u32) -> u32 {
    let (sub, bits) = (how & 2 != 0, if how & 4 != 0 { 16 } else { 8 });
    let mask = (1u32 << bits) - 1;
    let top = 1u32 << (bits - 1);
    let n = if sub { !m & mask } else { m & mask };
    let mut carry = (how & 1) as i32;
    let mut r = 0i32;
    let mut overflow = 0;
    for shift in (0..bits).step_by(4) {
        let mut digit = (a >> shift & 15) as i32 + (n >> shift & 15) as i32 + carry;
        if shift == bits - 4 {
            // The overflow flag sees the sum before the last correction.
            let sum = (r as u32) | (digit as u32 & 15) << shift;
            overflow = (!(a ^ n) & (a ^ sum) & top != 0) as u32;
        }
        if sub {
            if digit <= 15 {
                digit -= 6;
            }
        } else if digit > 9 {
            digit += 6;
        }
        carry = (digit > 15) as i32;
        r |= (digit & 15) << shift;
    }
    r as u32 & mask | (carry as u32) << 16 | overflow << 17
}

pub struct W65816;

pub static CPU: W65816 = W65816;

impl Architecture for W65816 {
    fn isa(&self) -> Isa {
        Isa::W65c816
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
        lift::lift(code, at)
    }
    fn disassemble(&self, code: &dyn CodeSource, at: CodeAddr) -> String {
        disassemble(code, at).unwrap_or_else(|| "<unmapped>".into())
    }
    fn is_undefined(&self, _: &Lifted) -> bool {
        false
    }
    fn is_unlikely(&self, code: &dyn CodeSource, at: CodeAddr) -> bool {
        code.fetch8(at.addr).is_none_or(|b| matches!(TABLE[b as usize].0, Op::Brk | Op::Cop | Op::Wdm | Op::Stp))
    }
    fn bus_address(&self, addr: u64, _: Ty) -> u64 {
        addr
    }
    /// The runtime counts it.
    fn loads_take_time(&self) -> bool {
        true
    }
    fn code_pointer(&self, value: u64) -> CodeAddr {
        CodeAddr::new(value, 0)
    }
    /// Subroutines have no recognisable beginning.
    fn is_prologue(&self, _: &dyn CodeSource, _: CodeAddr) -> bool {
        false
    }
}

/// The instruction at `at`: its operation, addressing mode, operand as one
/// number, and how many bytes the operand takes.
pub fn decode(code: &dyn CodeSource, at: CodeAddr) -> Option<(Op, Mode, u32, u32)> {
    let (op, mode) = TABLE[code.fetch8(at.addr)? as usize];
    let len = mode.operand_bytes(at.mode & state::MODE_M != 0, at.mode & state::MODE_X != 0);
    let mut v = 0u32;
    for n in 0..len {
        v |= (code.fetch8(at.addr + 1 + n as u64)? as u32) << (8 * n);
    }
    Some((op, mode, v, len))
}

fn disassemble(code: &dyn CodeSource, at: CodeAddr) -> Option<String> {
    let (op, mode, v, len) = decode(code, at)?;
    let name = op.name();
    let relative = |off: u16| (at.addr as u16).wrapping_add(1 + len as u16).wrapping_add(off);
    Some(match mode {
        Mode::Imp => name,
        Mode::Acc => format!("{name} a"),
        Mode::ImmM | Mode::ImmX | Mode::Imm8 => format!("{name} #${v:0w$x}", w = 2 * len as usize),
        Mode::Dp => format!("{name} ${v:02x}"),
        Mode::Dpx => format!("{name} ${v:02x},x"),
        Mode::Dpy => format!("{name} ${v:02x},y"),
        Mode::Ind => format!("{name} (${v:02x})"),
        Mode::Izx => format!("{name} (${v:02x},x)"),
        Mode::Izy => format!("{name} (${v:02x}),y"),
        Mode::Indl => format!("{name} [${v:02x}]"),
        Mode::Indly => format!("{name} [${v:02x}],y"),
        Mode::Abs => format!("{name} ${v:04x}"),
        Mode::Abx => format!("{name} ${v:04x},x"),
        Mode::Aby => format!("{name} ${v:04x},y"),
        Mode::Long => format!("{name} ${v:06x}"),
        Mode::Longx => format!("{name} ${v:06x},x"),
        Mode::Sr => format!("{name} ${v:02x},s"),
        Mode::Sry => format!("{name} (${v:02x},s),y"),
        Mode::Rel => format!("{name} ${:04x}", relative(v as u8 as i8 as u16)),
        Mode::Rell => format!("{name} ${:04x}", relative(v as u16)),
        Mode::AbsInd => format!("{name} (${v:04x})"),
        Mode::AbsIndx => format!("{name} (${v:04x},x)"),
        Mode::AbsIndl => format!("{name} [${v:04x}]"),
        Mode::Move => format!("{name} ${:02x},${:02x}", v >> 8, v & 0xff),
    })
}

#[cfg(test)]
mod tests;
