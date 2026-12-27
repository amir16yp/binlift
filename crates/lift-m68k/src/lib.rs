//! The Motorola 68000, the CPU of the Sega Mega Drive.
//!
//! Addresses are the 24 bits that the CPU puts on its bus, and memory is big
//! endian: loads and stores in the IR mean that for this instruction set.
//!
//! Time is counted in master clocks of the Mega Drive, seven to a CPU cycle.
//! Cycle counts are approximations: branches cost the same whether taken or
//! not, and multiplication, division and shifts by a register an average.
//!
//! Not modelled: address errors, the trace bit and privilege violations.

pub mod asm;
pub mod decode;
mod lift;
pub mod state;
mod tables;

pub use state::State;

use decode::{Ea, Insn, Op, Size};
use lift_core::*;

/// Pure helper: addition and subtraction in decimal. See [`bcd`].
pub const BCD: &str = "m68k_bcd";
/// Trap: an exception, with the number of its vector.
pub const TRAP: &str = "m68k_trap";
/// Trap: wait for an interrupt.
pub const STOP: &str = "m68k_stop";

pub const CLOCKS_PER_CYCLE: u32 = 7;

/// `a + b + x` or `a - b - x` in decimal. `how` holds X in bit 0 and
/// subtraction in bit 1. Returns the result, with the carry in bit 8.
pub fn bcd(a: u32, b: u32, how: u32) -> u32 {
    let (x, a, b) = ((how & 1) as i32, a as i32, b as i32);
    let (result, carry) = if how & 2 == 0 {
        let mut r = (a & 15) + (b & 15) + x;
        if r > 9 {
            r += 6;
        }
        r += (a & 0xf0) + (b & 0xf0);
        let carry = r > 0x99;
        if carry {
            r -= 0xa0;
        }
        (r, carry)
    } else {
        let mut r = (a & 15) - (b & 15) - x;
        if r < 0 {
            r -= 6;
        }
        r += (a & 0xf0) - (b & 0xf0);
        let carry = r < 0;
        if carry {
            r += 0xa0;
        }
        (r, carry)
    };
    result as u32 & 0xff | (carry as u32) << 8
}

/// Time to fetch and compute an operand, in CPU cycles.
fn ea_cycles(e: Ea, size: Size) -> u32 {
    let long = if size == Size::Long { 4 } else { 0 };
    match e {
        Ea::None | Ea::D(_) | Ea::A(_) => 0,
        Ea::Ind(_) | Ea::PostInc(_) | Ea::Imm(_) => 4 + long,
        Ea::PreDec(_) => 6 + long,
        Ea::Disp(..) | Ea::AbsW(_) | Ea::PcDisp(_) => 8 + long,
        Ea::Indexed(..) | Ea::PcIndexed(..) => 10 + long,
        Ea::AbsL(_) => 12 + long,
    }
}

/// Approximate CPU cycles of an instruction.
pub fn cycles(i: &Insn) -> u32 {
    let long = i.size == Size::Long;
    let operands = ea_cycles(i.src, i.size) + ea_cycles(i.dst, i.size);
    let memory = !matches!(i.dst, Ea::D(_) | Ea::A(_) | Ea::None);
    match i.op {
        Op::Move | Op::MoveA => 4 + operands,
        Op::Lea => ea_cycles(i.src, Size::Word).max(4),
        Op::Pea => 8 + ea_cycles(i.src, Size::Word),
        Op::Jmp => 4 + ea_cycles(i.src, Size::Word),
        Op::Jsr => 12 + ea_cycles(i.src, Size::Word),
        Op::Bcc(_) | Op::Dbcc(_) => 10,
        Op::Bsr => 18,
        Op::Rts => 16,
        Op::Rte | Op::Rtr => 20,
        Op::Link => 16,
        Op::Unlk => 12,
        Op::MovemStore | Op::MovemLoad => {
            let Ea::Imm(list) = i.src else { return 12 };
            12 + list.count_ones() * if long { 8 } else { 4 } + ea_cycles(i.dst, Size::Word)
        }
        Op::Mulu | Op::Muls => 54 + ea_cycles(i.src, i.size),
        Op::Divu => 118 + ea_cycles(i.src, i.size),
        Op::Divs => 138 + ea_cycles(i.src, i.size),
        Op::Shift(..) if memory => 8 + ea_cycles(i.dst, i.size),
        Op::Shift(..) => {
            let count = match i.src {
                Ea::Imm(n) => n,
                _ => 4,
            };
            if long { 8 + 2 * count } else { 6 + 2 * count }
        }
        Op::Trap | Op::Trapv | Op::Illegal | Op::Chk => 34,
        Op::Reset => 132,
        _ => {
            let base = if long { 8 } else { 4 };
            base + operands + if memory { 4 } else { 0 }
        }
    }
}

pub struct M68000;

pub static CPU: M68000 = M68000;

impl Architecture for M68000 {
    fn isa(&self) -> Isa {
        Isa::M68000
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
        decode::decode(code, at.addr as u32).map_or_else(|| "<unmapped>".into(), |i| i.text())
    }
    fn is_undefined(&self, insn: &Lifted) -> bool {
        // Exceptions that only a word that is no instruction raises.
        matches!(&insn.flow, Flow::Syscall { name: TRAP, args, .. }
            if matches!(args[0].as_const(), Some(3 | 4 | 10 | 11)))
    }
    fn is_unlikely(&self, code: &dyn CodeSource, at: CodeAddr) -> bool {
        // Zeros decode as `or.b #0,d0`.
        code.fetch32(at.addr) == Some(0)
    }
    fn bus_address(&self, addr: u64, _: Ty) -> u64 {
        addr & 0xff_ffff
    }
    fn code_pointer(&self, value: u64) -> CodeAddr {
        CodeAddr::new(value & 0xff_ffff, 0)
    }
    fn address_taken(&self, code: &dyn CodeSource, at: CodeAddr) -> Option<u64> {
        let i = decode::decode(code, at.addr as u32)?;
        match (i.op, i.src) {
            (Op::Lea | Op::Pea, Ea::AbsL(v) | Ea::PcDisp(v)) if v & 1 == 0 => Some(v as u64),
            _ => None,
        }
    }
    fn table_targets(&self, code: &dyn CodeSource, at: CodeAddr) -> Vec<u64> {
        tables::jump_table(code, at.addr as u32)
    }
    /// `link a6` and `movem.l ...,-(sp)`.
    fn alignment(&self, _mode: u8) -> u64 {
        2
    }
    fn is_prologue(&self, code: &dyn CodeSource, at: CodeAddr) -> bool {
        matches!(code.fetch16(at.addr), Some(0x4e56 | 0x48e7))
    }
}

#[cfg(test)]
mod tests;
