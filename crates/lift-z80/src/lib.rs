//! The Zilog Z80, with its undocumented instructions.
//!
//! Every byte sequence does something, as on the hardware. Instructions state
//! the clock cycles they take, but not when within them memory is accessed.
//! Ports are memory at `$1_0000` and up, and the refresh register `R` is at
//! [`REFRESH`], as it follows from the time, which the runtime knows.
//!
//! Not modelled: the internal address latch that `BIT n,(HL)` shows in the two
//! undocumented flags.

pub mod asm;
mod lift;
pub mod state;
mod text;

pub use state::State;

use lift_core::*;

/// Trap: the bank mapping may have changed, so look up the PC again.
pub const SYNC: &str = "z80_sync";
/// Trap: sleep until an interrupt is requested.
pub const HALT: &str = "z80_halt";

/// Where ports are: this plus the port number.
pub const PORTS: u32 = 0x1_0000;
/// The refresh register.
pub const REFRESH: u32 = 0x2_0000;

pub struct ZilogZ80;

pub static Z80: ZilogZ80 = ZilogZ80;

impl Architecture for ZilogZ80 {
    fn isa(&self) -> Isa {
        Isa::Z80
    }
    fn registers(&self) -> &'static [RegDesc] {
        state::REGISTERS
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
    fn is_undefined(&self, _: &Lifted) -> bool {
        false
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
    let next = |n| code.fetch8(at.addr.wrapping_add(n));
    // The template, and where its operands are.
    let (t, operands) = match op {
        0xcb => (text::bits(next(1)?, None), 2),
        0xed => (text::extended(next(1)?).unwrap_or_else(|| "nop".into()), 2),
        0xdd | 0xfd => {
            let index = if op == 0xdd { "ix" } else { "iy" };
            let second = next(1)?;
            if second == 0xcb {
                (text::bits(next(3)?, Some(index)), 2)
            } else {
                match text::template(second, Some(index)) {
                    Some(t) => (t, 2),
                    None => return Some(format!("db ${op:02x}")),
                }
            }
        }
        _ => (text::template(op, None)?, 1),
    };
    if op == 0xfb && next(1).is_some_and(|n| n != 0xfb) {
        return Some(format!("ei / {}", disassemble(code, at.offset(1))?));
    }
    let mut n = operands;
    let mut out = t;
    let mut byte = || {
        n += 1;
        next(n - 1)
    };
    while let Some(open) = out.find('{') {
        let close = out[open..].find('}')? + open;
        let value = match &out[open + 1..close] {
            "nn" => format!("${:04x}", u16::from_le_bytes([byte()?, byte()?])),
            "r" => {
                let offset = byte()? as i8 as u16;
                format!("${:04x}", (at.addr as u16).wrapping_add(2).wrapping_add(offset))
            }
            "d" => {
                let d = byte()? as i8;
                out = out.replacen("+{d}", &format!("{d:+}"), 1);
                continue;
            }
            _ => format!("${:02x}", byte()?),
        };
        out.replace_range(open..=close, &value);
    }
    Some(out)
}

#[cfg(test)]
mod tests;
