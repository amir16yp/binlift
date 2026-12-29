//! Extension points.

use crate::banking::Switch;
use crate::image::{Image, Isa};
use crate::ir::{CodeAddr, Lifted, RegId, Ty};
use std::ops::Range;

/// What a format recogniser concluded about a file.
#[derive(Clone, Debug)]
pub struct Detection {
    pub format: &'static str,
    pub isa: Isa,
    /// 0..=100. The highest-scoring format wins.
    pub confidence: u8,
    /// Human-readable reasons.
    pub evidence: Vec<String>,
}

pub trait BinaryFormat {
    fn detect(&self, bytes: &[u8]) -> Option<Detection>;
    /// Formats that are only recognised return an error saying so.
    fn load(&self, bytes: &[u8]) -> Result<Image, String>;
}

#[derive(Clone, Copy, Debug)]
pub struct RegDesc {
    pub name: &'static str,
    pub ty: Ty,
    /// Byte offset in the architecture's `repr(C)` state struct.
    pub offset: u32,
}

/// Offsets of the bookkeeping fields generated code needs.
#[derive(Clone, Copy, Debug)]
pub struct StateLayout {
    pub pc: RegId,
    /// Register holding the decoder mode, if the ISA has one.
    pub mode: Option<RegId>,
    /// Where the mode goes when it is packed into one integer with an address:
    /// at bits that no code address uses.
    pub mode_shift: u32,
    /// Signed 32-bit count of cycles until the platform needs control.
    pub budget_offset: u32,
    /// 32-bit host call depth, used to bound native stack use.
    pub depth_offset: u32,
    /// Let the platform take over before every block instead of only at loops
    /// and calls, so interrupts are never late by more than a few instructions.
    pub tick_every_block: bool,
}

/// Source of instruction bytes: an [`Image`] when lifting, live memory when
/// interpreting.
pub trait CodeSource {
    fn fetch8(&self, addr: u64) -> Option<u8> {
        self.fetch16(addr).map(|v| v as u8)
    }
    fn fetch16(&self, addr: u64) -> Option<u16>;
    fn fetch32(&self, addr: u64) -> Option<u32>;
    /// See [`Image::resolve`]. Live memory has no need for banks: whoever
    /// interprets from it looks up the bank before each instruction.
    fn resolve(&self, _from: CodeAddr, addr: u64) -> Option<u64> {
        Some(addr)
    }
    fn switch(&self) -> Option<Switch> {
        None
    }
    /// Whether the program changes the byte at `addr`, so that code lifted from
    /// it has to read it when it runs. Live memory has what is there now.
    fn patched(&self, _addr: u64) -> bool {
        false
    }
}

impl CodeSource for Image {
    fn fetch8(&self, addr: u64) -> Option<u8> {
        // In memory that never changes, holes only concern data.
        let s = self.segment(addr).filter(|s| s.executable && (s.read_only || !self.is_volatile(addr, 1)))?;
        s.bytes.get((addr - s.addr) as usize).copied()
    }
    fn fetch16(&self, addr: u64) -> Option<u16> {
        self.is_executable(addr).then(|| self.read(addr, Ty::I16)).flatten().map(|v| v as u16)
    }
    fn fetch32(&self, addr: u64) -> Option<u32> {
        self.is_executable(addr).then(|| self.read(addr, Ty::I32)).flatten().map(|v| v as u32)
    }
    fn resolve(&self, from: CodeAddr, addr: u64) -> Option<u64> {
        Image::resolve(self, from, addr)
    }
    fn switch(&self) -> Option<Switch> {
        self.banking.as_ref()?.switch
    }
    fn patched(&self, addr: u64) -> bool {
        self.segment(addr).is_some_and(|s| s.executable && !s.read_only) && self.is_volatile(addr, 1)
    }
}

/// An instruction set.
pub trait Architecture: Sync {
    fn isa(&self) -> Isa;
    fn registers(&self) -> &'static [RegDesc];
    /// A helper that lifted code is to inline: what to call instead of it, and
    /// the IR that defines that.
    fn inline(&self, _helper: &str) -> Option<(&'static str, &'static str)> {
        None
    }
    /// The condition flags this call of a helper reads out of the CPU state,
    /// and those it is certain to set there.
    fn flag_effects(&self, _helper: &str, _args: &[crate::Val]) -> (&'static [RegId], &'static [RegId]) {
        (&[], &[])
    }
    fn layout(&self) -> StateLayout;
    /// Register that receives return addresses, if any.
    fn link_register(&self) -> Option<RegId>;
    /// Register that points to return addresses, if calls push them.
    fn stack_register(&self) -> Option<RegId> {
        None
    }
    /// Lift one instruction. `None` only if the bytes cannot be fetched;
    /// undefined encodings lift to a trap.
    fn lift(&self, code: &dyn CodeSource, at: CodeAddr) -> Option<Lifted>;
    fn disassemble(&self, code: &dyn CodeSource, at: CodeAddr) -> String;
    fn is_undefined(&self, insn: &Lifted) -> bool;
    /// Valid, but so rare that a guessed address holding it is probably data.
    fn is_unlikely(&self, _code: &dyn CodeSource, _at: CodeAddr) -> bool {
        false
    }
    /// A word that is certainly not code, such as a pointer, so that walking
    /// stops rather than run into the data after a call that never returns.
    fn is_data(&self, _code: &dyn CodeSource, _at: CodeAddr) -> bool {
        false
    }
    /// Memory that the file leaves empty, so that walking stops rather than
    /// run through all of it. Packed programs jump to where they will have
    /// unpacked their code.
    fn is_empty(&self, _code: &dyn CodeSource, _at: CodeAddr) -> bool {
        false
    }
    /// The address the bus uses for a load. By default the low bits are ignored,
    /// as on CPUs that cannot access misaligned data.
    fn bus_address(&self, addr: u64, ty: Ty) -> u64 {
        addr & !(ty.bytes() as u64 - 1)
    }
    /// Whether the runtime counts the time of every load, so that not even one
    /// of a constant may be left out.
    fn loads_take_time(&self) -> bool {
        false
    }
    /// Interpret a data word as a code pointer.
    fn code_pointer(&self, value: u64) -> CodeAddr;
    /// An address the instruction computes without using it, which may be that
    /// of a function called through a pointer later.
    fn address_taken(&self, _code: &dyn CodeSource, _at: CodeAddr) -> Option<u64> {
        None
    }
    /// Where a jump table used by the instruction may lead, for tables that
    /// the general analysis cannot follow. They become entry points.
    fn table_targets(&self, _code: &dyn CodeSource, _at: CodeAddr) -> Vec<u64> {
        vec![]
    }
    /// What the address of an instruction is a multiple of.
    fn alignment(&self, _mode: u8) -> u64 {
        1
    }
    /// Cheap test for a compiler-generated function prologue.
    fn is_prologue(&self, code: &dyn CodeSource, at: CodeAddr) -> bool;
    /// How strongly the instructions at `at` read as the start of a function,
    /// for finding functions that nothing leads to. After Ghidra's function
    /// start patterns.
    fn function_start(&self, _code: &dyn CodeSource, _at: CodeAddr) -> Start {
        Start::No
    }
    /// Whether what is just before `at` is how a function ends: a return or a
    /// jump elsewhere, with any padding after it.
    fn follows_end(&self, _code: &dyn CodeSource, _at: CodeAddr) -> bool {
        false
    }
    /// The decoder modes to search for functions in.
    fn modes(&self) -> &'static [u8] {
        &[0]
    }
}

/// See [`Architecture::function_start`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Start {
    No,
    /// Only where the bytes before say that something else ended.
    AfterEnd,
    /// Distinctive enough to be taken wherever it is.
    Anywhere,
}

#[derive(Clone, Debug)]
pub struct Asset {
    pub kind: &'static str,
    pub range: Range<u64>,
    pub decoded: Option<Vec<u8>>,
    /// Some pointer in the image refers to it.
    pub referenced: bool,
    pub note: String,
}

/// The machine around the CPU.
pub trait Platform: Sync {
    /// Approximate cycles to execute one instruction fetched from `at`.
    fn cycles(&self, at: CodeAddr, size: u32) -> u32;
    /// Whether lifted code must let the platform take over before the very
    /// instruction at which the budget is used up, as the interpreter does, and
    /// not only where blocks begin. Set it where the time an interrupt arrives
    /// shows.
    fn exact_interrupts(&self) -> bool {
        false
    }
    /// Whether what is at `to` may have been switched since lifting, as code at
    /// `from` sees it. Lifted code then goes there through the runtime, which
    /// knows what is mapped. For machines whose switching [`Image::banking`]
    /// does not describe.
    fn may_switch(&self, _image: &Image, _from: u64, _to: u64) -> bool {
        false
    }
    /// LLVM definitions of `@bl_load8/16/32(ptr, i64)` and
    /// `@bl_store8/16/32(ptr, i64, iN)`, which access plain memory where it
    /// stands and call the runtime's `@blrt_load8` and so on for the rest.
    /// Without them every access is a call.
    fn memory_access(&self) -> Option<String> {
        None
    }
    /// Whether code that was not lifted is run by an interpreter, which reads
    /// the CPU state as lifted code left it.
    fn interprets(&self) -> bool {
        true
    }
    /// Memory locations that hold pointers to interrupt handlers.
    fn vectors(&self) -> &'static [u64] {
        &[]
    }
    /// Look for embedded resources in the given data ranges.
    fn extract_assets(&self, image: &Image, data: &[Range<u64>]) -> Vec<Asset>;
}

/// Told how far a long job is: what is counted, how many are done, and how
/// many there are, or zero if that is not known.
pub type Watch = fn(&'static str, usize, usize);
