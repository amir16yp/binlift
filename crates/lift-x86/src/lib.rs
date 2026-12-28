//! The x86 family: every instruction of Intel's CPUs from the 8086 to
//! Skylake, in real, protected (16 and 32 bit) and 64-bit mode.
//!
//! A CPU is an [`X86`]: a [`Level`] that says which instructions exist, and the
//! mode code starts in. [`decode`] holds the opcode maps (the SIMD ones are
//! data in [`simd`]), [`lift`] turns instructions into IR, and [`helpers`] has
//! what the IR cannot express: the FPU, lane arithmetic and system state.
//!
//! # Addresses and modes
//!
//! Code addresses are linear. The `mode` of a [`CodeAddr`] is one of the
//! `MODE_*` constants; far transfers and `MOV CR0` can change it at run time.
//!
//! # What a platform has to add
//!
//! Memory, the traps and ports named in [`helpers`], and the initial state:
//! segment bases, `CR0` and, for protected mode, the descriptor tables.
//!
//! # Approximations
//!
//! * Segment limits, privilege levels, paging and alignment checks do not fault.
//!   Interrupts, task switches, gates and virtual-8086 mode are the platform's.
//! * Flags the manual calls undefined may differ from hardware.
//! * SSE exceptions do not set the MXCSR status flags; `RCPSS` and `RSQRTSS`
//!   are more precise than the hardware. See [`helpers::fpu`] for the x87.
//! * In 16-bit code a relative branch does not wrap around its segment, and the
//!   stack is 16 bits wide in 16-bit code and 32 bits in 32-bit code.
//! * `LOCK` has no effect, as there is one processor.

pub mod decode;
pub mod helpers;
pub mod insn;
pub mod lift;
pub mod simd;
pub mod state;
mod x87;

pub use decode::decode;
pub use insn::Insn;
pub use state::State;

use insn::{Arg, Op};
use lift_core::*;

/// 32-bit protected mode.
pub const MODE_32: u8 = 0;
/// 16-bit protected mode.
pub const MODE_16: u8 = 1;
/// 64-bit mode.
pub const MODE_64: u8 = 2;
/// Real mode: 16-bit, with segments at sixteen times their selector.
pub const MODE_REAL: u8 = 3;

/// A CPU generation. Each has the instructions of those before it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Level {
    /// Includes the 8087.
    I8086,
    I186,
    I286,
    I386,
    I486,
    Pentium,
    PentiumPro,
    /// The Pentium with MMX. Sorted here so that the Pentium II and later have
    /// both MMX and the P6 instructions.
    PentiumMmx,
    Pentium2,
    /// Adds SSE.
    Pentium3,
    /// Adds SSE2.
    Pentium4,
    /// Adds SSE3.
    Prescott,
    /// Adds 64-bit mode and VT-x.
    PentiumD,
    /// Adds SSSE3.
    Core2,
    /// Adds SSE4.1.
    Penryn,
    /// Adds SSE4.2 and POPCNT.
    Nehalem,
    /// Adds AES and PCLMULQDQ.
    Westmere,
    /// Adds AVX and XSAVE.
    SandyBridge,
    /// Adds F16C, RDRAND and FSGSBASE.
    IvyBridge,
    /// Adds AVX2, FMA, BMI1 and 2, LZCNT, MOVBE and TSX.
    Haswell,
    /// Adds ADX, RDSEED, PREFETCHW and SMAP.
    Broadwell,
    /// Adds MPX (which lifts as the NOPs it is when disabled), SGX, CLFLUSHOPT
    /// and compacted XSAVE. The desktop part: no AVX-512.
    Skylake,
}

impl Level {
    /// Whether this CPU has the instructions introduced by `needs`. The
    /// Pentium MMX and the Pentium Pro are siblings: neither has the other's.
    pub fn has(self, needs: Level) -> bool {
        match (self, needs) {
            (Level::PentiumMmx, Level::PentiumPro) => false,
            (Level::PentiumPro, Level::PentiumMmx) => false,
            _ => self >= needs,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct X86 {
    pub level: Level,
    /// The mode of the entry point and of code pointers found in data.
    pub mode: u8,
    /// Whether 32-bit code may assume that CS, DS, ES and SS start at zero, as
    /// every mainstream operating system arranges. FS and GS are always added.
    pub flat: bool,
}

impl X86 {
    pub const fn new(level: Level, mode: u8) -> X86 {
        X86 { level, mode, flat: true }
    }
}

/// A Skylake starting in real mode, as at reset.
pub static REAL_MODE: X86 = X86::new(Level::Skylake, MODE_REAL);
/// A Skylake running 32-bit flat programs.
pub static PROTECTED_MODE: X86 = X86::new(Level::Skylake, MODE_32);
/// A Skylake running 64-bit programs.
pub static LONG_MODE: X86 = X86::new(Level::Skylake, MODE_64);
/// The original: nothing but the 8086 and 8087.
pub static I8086: X86 = X86::new(Level::I8086, MODE_REAL);

impl Architecture for X86 {
    fn isa(&self) -> Isa {
        match self.mode {
            MODE_64 => Isa::X86_64,
            MODE_32 => Isa::X86,
            _ => Isa::X86_16,
        }
    }
    fn flag_effects(&self, helper: &str, args: &[Val]) -> (&'static [RegId], &'static [RegId]) {
        use state::{AF_REG, CF_REG, OF_REG, PF_REG, SF_REG, ZF_REG};
        const NONE: (&[RegId], &[RegId]) = (&[], &[]);
        let Some(operation) = args.first().and_then(|a| a.as_const()) else { return NONE };
        // An x87 instruction, by its two opcode bytes.
        if helper != helpers::STATE || operation & 0xff != 0 {
            return NONE;
        }
        match ((operation >> 16) & 0xff, (operation >> 8) & 0xff) {
            // FCMOVcc and FCMOVNcc.
            (0xda | 0xdb, 0xc0..=0xc7) => (&[CF_REG], &[]),
            (0xda | 0xdb, 0xc8..=0xcf) => (&[ZF_REG], &[]),
            (0xda | 0xdb, 0xd0..=0xd7) => (&[CF_REG, ZF_REG], &[]),
            (0xda | 0xdb, 0xd8..=0xdf) => (&[PF_REG], &[]),
            // FCOMI, FUCOMI and their popping forms.
            (0xdb | 0xdf, 0xe8..=0xf7) => (&[], &[CF_REG, PF_REG, AF_REG, ZF_REG, SF_REG, OF_REG]),
            _ => NONE,
        }
    }
    fn inline(&self, helper: &str) -> Option<(&'static str, &'static str)> {
        helpers::inline::inline(helper)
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
        Some(state::gpr(4))
    }
    fn lift(&self, code: &dyn CodeSource, at: CodeAddr) -> Option<Lifted> {
        decode(self.level, code, at.addr, at.mode).map(|i| lift::lift(self, &i))
    }
    fn disassemble(&self, code: &dyn CodeSource, at: CodeAddr) -> String {
        decode(self.level, code, at.addr, at.mode).map_or_else(|| "<unmapped>".into(), |i| i.to_string())
    }
    fn is_undefined(&self, insn: &Lifted) -> bool {
        matches!(insn.flow, Flow::Syscall { name: helpers::UNDEFINED, .. })
    }
    fn is_unlikely(&self, code: &dyn CodeSource, at: CodeAddr) -> bool {
        let Some(i) = decode(self.level, code, at.addr, at.mode) else { return true };
        // Zeroes decode as `ADD [rAX], AL`.
        let zeroes = i.opcode == 0 && matches!(i.args().next(), Some(Arg::Mem(m)) if m.index.is_none() && m.disp == 0);
        let rare = matches!(i.op, Op::Hlt | Op::In | Op::Out | Op::Ins | Op::Outs | Op::Int1 | Op::Into | Op::Bound)
            || matches!(i.op, Op::Arpl | Op::Salc | Op::Daa | Op::Das | Op::Aaa | Op::Aas | Op::Iret);
        zeroes || rare && self.mode != MODE_REAL
    }
    fn is_empty(&self, code: &dyn CodeSource, at: CodeAddr) -> bool {
        // A few zeroes can be the end of an instruction that was misread, but
        // no code has this many.
        (0..16).all(|i| code.fetch8(at.addr + i) == Some(0))
    }
    fn address_taken(&self, code: &dyn CodeSource, at: CodeAddr) -> Option<u64> {
        let i = decode(self.level, code, at.addr, at.mode)?;
        let address = i.args().find_map(|a| match a {
            // RIP-relative, or in 32-bit code an absolute address.
            Arg::Mem(m) if i.op == Op::Lea && m.base.is_none() && m.index.is_none() => Some(m.disp as u64),
            // A constant that is pushed or stored.
            Arg::Imm(v, _) if self.mode == MODE_32 && matches!(i.op, Op::Mov | Op::Push) => Some(v),
            _ => None,
        });
        address.filter(|&a| a != 0)
    }
    fn code_pointer(&self, value: u64) -> CodeAddr {
        CodeAddr::new(value, self.mode)
    }
    fn is_prologue(&self, code: &dyn CodeSource, at: CodeAddr) -> bool {
        let mut bytes = [0; 4];
        for (i, b) in bytes.iter_mut().enumerate() {
            *b = code.fetch8(at.addr + i as u64).unwrap_or(0);
        }
        // PUSH rBP; MOV rBP, rSP, in either encoding.
        // Windows has `MOV EDI, EDI` before, for functions that can be patched.
        matches!(bytes, [0x55, 0x89, 0xe5, _] | [0x55, 0x8b, 0xec, _])
            || at.mode == MODE_32 && bytes == [0x8b, 0xff, 0x55, 0x8b]
            || at.mode == MODE_64 && matches!(bytes, [0x55, 0x48, 0x89, 0xe5] | [0x55, 0x48, 0x8b, 0xec])
    }
    fn bus_address(&self, addr: u64, _: Ty) -> u64 {
        // Misaligned accesses are allowed.
        addr
    }
}
