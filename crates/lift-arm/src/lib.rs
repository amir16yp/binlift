//! The 32-bit ARM family.
//!
//! Every instruction is defined once here. A CPU is an [`ArmCpu`]: an ordered
//! list of [`Extension`] layers over shared semantics. A layer only has to
//! decode what it adds:
//!
//! * a new *encoding* of an existing operation returns the existing [`Op`]
//!   (this is how all of Thumb works);
//! * a new *operation* returns [`Op::Custom`] with its own semantics.
//!
//! Known approximations: the C flag after multiplies (documented as
//! meaningless) is left unchanged.

pub mod decode;
mod disasm;
pub mod insn;
pub mod lift;
pub mod state;

pub use decode::{ArmV4, ThumbV1};
pub use state::ArmState;

use insn::{Cond, Insn, Op, LR, SP};
use lift_core::*;

/// Raw instruction bits at an address.
#[derive(Clone, Copy, Debug)]
pub enum Encoding {
    Arm(u32),
    /// A halfword and, if mapped, the one after it.
    Thumb(u16, Option<u16>),
}

/// One increment of the architecture.
pub trait Extension: Sync {
    fn name(&self) -> &'static str;
    /// Decode an encoding this layer defines; `None` passes it to older layers.
    fn decode(&self, bits: Encoding, addr: u32) -> Option<Insn>;
}

/// A CPU model: which layers it implements, newest first.
pub struct ArmCpu {
    pub isa: Isa,
    pub layers: &'static [&'static dyn Extension],
}

impl ArmCpu {
    pub fn decode(&self, code: &dyn CodeSource, at: CodeAddr) -> Option<Insn> {
        let addr = at.addr as u32;
        let (bits, size, raw) = if at.mode == 0 {
            let w = code.fetch32(at.addr)?;
            (Encoding::Arm(w), 4, w)
        } else {
            let h = code.fetch16(at.addr)?;
            (Encoding::Thumb(h, code.fetch16(at.addr + 2)), 2, h as u32)
        };
        Some(self.layers.iter().find_map(|l| l.decode(bits, addr)).unwrap_or(Insn {
            addr,
            size,
            thumb: at.mode != 0,
            cond: if at.mode == 0 { Cond::from_bits(raw >> 28) } else { Cond::Al },
            op: Op::Undefined { raw },
        }))
    }
}

impl Architecture for ArmCpu {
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
        Some(RegId(LR as u16))
    }
    fn lift(&self, code: &dyn CodeSource, at: CodeAddr) -> Option<Lifted> {
        self.decode(code, at).map(lift::lift)
    }
    fn disassemble(&self, code: &dyn CodeSource, at: CodeAddr) -> String {
        self.decode(code, at).map_or_else(|| "<unmapped>".into(), |i| i.to_string())
    }
    fn is_undefined(&self, insn: &Lifted) -> bool {
        matches!(insn.flow, Flow::Syscall { name: lift::UNDEFINED, .. })
    }
    fn code_pointer(&self, value: u64) -> CodeAddr {
        if value & 1 != 0 {
            CodeAddr::new(value & !1, 1)
        } else {
            CodeAddr::new(value & !3, 0)
        }
    }
    fn alignment(&self, mode: u8) -> u64 {
        if mode == 0 {
            4
        } else {
            2
        }
    }
    fn is_prologue(&self, code: &dyn CodeSource, at: CodeAddr) -> bool {
        // PUSH {..., lr} in Thumb; STMDB sp!, {..., lr} in ARM, which may
        // follow MOV ip, sp in APCS frames. ARM saves a lone LR or frame
        // pointer with STR.
        let pushes_lr = |i: Insn| matches!(i.op, Op::Multi { load: false, rn: SP, list, pre: true, up: false, wb: true, s: false } if list >> LR & 1 != 0);
        let Some(i) = self.decode(code, at) else { return false };
        let saves_one = matches!(i.op,
            Op::Mem { load: false, width: insn::Width::Word, rd: 11 | LR, rn: SP, pre: true, up: false, wb: true, off, .. }
                if off == insn::Operand2::imm(4));
        pushes_lr(i)
            || saves_one
            || at.mode == 0
                && code.fetch32(at.addr) == Some(0xe1a0_c00d)
                && self.decode(code, at.offset(4)).is_some_and(pushes_lr)
    }
    fn modes(&self) -> &'static [u8] {
        &[0, 1]
    }
    fn function_start(&self, code: &dyn CodeSource, at: CodeAddr) -> Start {
        if at.mode == 0 {
            return if at.addr % 4 == 0 && self.is_prologue(code, at) { Start::AfterEnd } else { Start::No };
        }
        let Some(first) = code.fetch16(at.addr) else { return Start::No };
        let second = code.fetch16(at.addr + 2).unwrap_or(0);
        // `push {..., lr}`.
        let pushes = |h: u16| h & 0xff00 == 0xb500;
        // What compilers do right after it: make room, set up a frame pointer,
        // copy arguments or load.
        let follows = |h: u16| {
            h & 0xff80 == 0xb080 || h & 0xff00 == 0xaf00 || h & 0xff00 == 0x4600 || h & 0xffc0 == 0x1c00
                || h & 0xf800 == 0x4800
                || h & 0xf800 == 0x6800
        };
        // And what may come before it: the same, without the frame pointer.
        let leads = |h: u16| h & 0xff80 == 0xb080 || h & 0xffc0 == 0x1c00 || h & 0xff00 == 0x6800;
        if pushes(first) && follows(second) || leads(first) && pushes(second) {
            Start::Anywhere
        } else if pushes(first) {
            Start::AfterEnd
        } else {
            Start::No
        }
    }
    fn follows_end(&self, code: &dyn CodeSource, at: CodeAddr) -> bool {
        if at.mode == 0 {
            let word = |n: u64| at.addr.checked_sub(4 * n).and_then(|a| code.fetch32(a));
            // `nop` or `mov r0, r0` as padding.
            let last = match word(1) {
                Some(0xe1a0_0000 | 0xe320_f000) => word(2),
                w => w,
            };
            return last.is_some_and(|w| {
                w & 0xffff_fff0 == 0xe12f_ff10          // bx rN
                    || w & 0xff00_0000 == 0xea00_0000   // b
                    || w & 0xffff_8000 == 0xe8bd_8000   // ldmfd sp!, {..., pc}
                    || w == 0xe49d_f008                 // ldr pc, [sp], #8
                    || w == 0xe1a0_f00e                 // mov pc, lr
            });
        }
        let half = |n: u64| at.addr.checked_sub(2 * n).and_then(|a| code.fetch16(a));
        // Padding to a word boundary.
        let last = match half(1) {
            Some(0x0000 | 0x46c0 | 0xbf00) => half(2),
            h => h,
        };
        last.is_some_and(|h| {
            h & 0xff00 == 0xbd00            // pop {..., pc}
                || h & 0xff87 == 0x4700     // bx rN
                || h == 0x46f7              // mov pc, lr
                || h & 0xf800 == 0xe000     // b
        })
    }
}
