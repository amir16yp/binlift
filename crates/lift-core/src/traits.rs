//! Extension points.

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
    /// Signed 32-bit count of cycles until the platform needs control.
    pub budget_offset: u32,
    /// 32-bit host call depth, used to bound native stack use.
    pub depth_offset: u32,
}

/// Source of instruction bytes: an [`Image`] when lifting, live memory when
/// interpreting.
pub trait CodeSource {
    fn fetch16(&self, addr: u64) -> Option<u16>;
    fn fetch32(&self, addr: u64) -> Option<u32>;
}

impl CodeSource for Image {
    fn fetch16(&self, addr: u64) -> Option<u16> {
        self.is_executable(addr).then(|| self.read(addr, Ty::I16)).flatten().map(|v| v as u16)
    }
    fn fetch32(&self, addr: u64) -> Option<u32> {
        self.is_executable(addr).then(|| self.read(addr, Ty::I32)).flatten().map(|v| v as u32)
    }
}

/// An instruction set.
pub trait Architecture: Sync {
    fn isa(&self) -> Isa;
    fn registers(&self) -> &'static [RegDesc];
    fn layout(&self) -> StateLayout;
    /// Register that receives return addresses, if any.
    fn link_register(&self) -> Option<RegId>;
    /// Lift one instruction. `None` only if the bytes cannot be fetched;
    /// undefined encodings lift to a trap.
    fn lift(&self, code: &dyn CodeSource, at: CodeAddr) -> Option<Lifted>;
    fn disassemble(&self, code: &dyn CodeSource, at: CodeAddr) -> String;
    fn is_undefined(&self, insn: &Lifted) -> bool;
    /// Interpret a data word as a code pointer.
    fn code_pointer(&self, value: u64) -> CodeAddr;
    /// Cheap test for a compiler-generated function prologue.
    fn is_prologue(&self, code: &dyn CodeSource, at: CodeAddr) -> bool;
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
    /// Memory locations that hold pointers to interrupt handlers.
    fn vectors(&self) -> &'static [u64] {
        &[]
    }
    /// Look for embedded resources in the given data ranges.
    fn extract_assets(&self, image: &Image, data: &[Range<u64>]) -> Vec<Asset>;
}
