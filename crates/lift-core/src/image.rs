//! A loaded executable, independent of its file format.

use crate::banking::Banking;
use crate::ir::{CodeAddr, Ty};
use std::fmt;
use std::ops::Range;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Isa {
    Arm7tdmi,
    /// 32-bit ARM newer than ARMv4T.
    Arm,
    Aarch64,
    /// NMOS 6502, including its 6507 and 6502C variants.
    Mos6502,
    /// The 6502 in the NES, which lacks decimal mode.
    Rp2a03,
    /// The 65C02 without the bit instructions, as in the Atari Lynx.
    Wdc65sc02,
    /// The 65C02 derivative in the PC Engine.
    Huc6280,
    /// The CPU of the Game Boy, related to the 8080 and Z80.
    /// The CPU of the Super Nintendo, a 16-bit extension of the 6502.
    W65c816,
    Sm83,
    Z80,
    /// 8086 to 80286 code: 16-bit, with segments.
    X86_16,
    X86,
    X86_64,
    Mips,
    /// The MIPS CPU of the PSP, with its own instructions besides MIPS II.
    Allegrex,
    /// The 64-bit, big endian MIPS III CPU of the Nintendo 64.
    Vr4300,
    /// The Emotion Engine's CPU in the PlayStation 2: MIPS III with 128-bit
    /// registers and its own instructions.
    R5900,
    /// The big endian CPU of the Mega Drive.
    M68000,
    PowerPc,
    RiscV,
    Wasm,
    Unknown(u32),
}

impl fmt::Display for Isa {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Isa::Arm7tdmi => "ARM7TDMI (ARMv4T, ARM + Thumb)",
            Isa::Arm => "ARM (32-bit, newer than ARMv4T)",
            Isa::Aarch64 => "AArch64",
            Isa::Mos6502 => "MOS 6502",
            Isa::Rp2a03 => "Ricoh 2A03 (6502 without decimal mode)",
            Isa::Wdc65sc02 => "65SC02",
            Isa::Huc6280 => "Hudson HuC6280",
            Isa::W65c816 => "WDC 65C816",
            Isa::Sm83 => "Sharp SM83",
            Isa::Z80 => "Zilog Z80",
            Isa::X86_16 => "x86 (16-bit)",
            Isa::X86 => "x86",
            Isa::X86_64 => "x86-64",
            Isa::Mips => "MIPS I (R3000A)",
            Isa::Allegrex => "MIPS (PSP Allegrex)",
            Isa::Vr4300 => "MIPS III (VR4300)",
            Isa::R5900 => "MIPS R5900 (PS2 Emotion Engine)",
            Isa::M68000 => "Motorola 68000",
            Isa::PowerPc => "PowerPC",
            Isa::RiscV => "RISC-V",
            Isa::Wasm => "WebAssembly",
            Isa::Unknown(id) => return write!(f, "unknown (machine id {id:#x})"),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlatformId {
    Gba,
    Nes,
    Atari2600,
    Atari5200,
    Atari7800,
    Lynx,
    PcEngine,
    /// Game Boy and Game Boy Color.
    GameBoy,
    Snes,
    MasterSystem,
    MegaDrive,
    PlayStation,
    Psp,
    N64,
    Ps2,
    Generic,
}

#[derive(Clone, Debug)]
pub struct Segment {
    pub name: String,
    pub addr: u64,
    pub bytes: Vec<u8>,
    pub executable: bool,
    /// Never changes at run time, so loads from it may be folded.
    pub read_only: bool,
}

impl Segment {
    pub fn range(&self) -> Range<u64> {
        self.addr..self.addr + self.bytes.len() as u64
    }
}

#[derive(Clone, Debug)]
pub struct Symbol {
    pub at: CodeAddr,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct Image {
    pub format: &'static str,
    pub isa: Isa,
    pub platform: PlatformId,
    pub title: String,
    pub segments: Vec<Segment>,
    /// Holes in segments whose contents mean nothing: device registers, or
    /// bytes known to change. Sorted, without overlap.
    pub volatile: Vec<Range<u64>>,
    /// How CPU addresses relate to image addresses, if they are not the same.
    pub banking: Option<Banking>,
    pub entry: CodeAddr,
    pub functions: Vec<Symbol>,
}

impl Image {
    pub fn segment(&self, addr: u64) -> Option<&Segment> {
        self.segments.iter().find(|s| s.range().contains(&addr))
    }

    /// Bytes at `addr`, if fully inside one segment.
    pub fn bytes(&self, addr: u64, len: usize) -> Option<&[u8]> {
        let s = self.segment(addr)?;
        let o = (addr - s.addr) as usize;
        s.bytes.get(o..o.checked_add(len)?)
    }

    pub fn read(&self, addr: u64, ty: Ty) -> Option<u64> {
        let b = self.bytes(addr, ty.bytes() as usize)?;
        let join = |a, &x: &u8| a << 8 | x as u64;
        Some(if self.big_endian() { b.iter().fold(0, join) } else { b.iter().rev().fold(0, join) })
    }

    /// Whether the machine stores the most significant byte first.
    pub fn big_endian(&self) -> bool {
        matches!(self.isa, Isa::Vr4300 | Isa::M68000)
    }

    /// Whether any of `len` bytes is in a hole.
    pub fn is_volatile(&self, addr: u64, len: u64) -> bool {
        let n = self.volatile.partition_point(|v| v.end <= addr);
        self.volatile.get(n).is_some_and(|v| v.start < addr + len)
    }

    /// Like [`Image::read`], but only where the value is a true constant.
    pub fn read_const(&self, addr: u64, ty: Ty) -> Option<u64> {
        if !self.segment(addr)?.read_only || self.is_volatile(addr, ty.bytes() as u64) {
            return None;
        }
        self.read(addr, ty)
    }

    /// Image address of CPU address `addr` for code running at `from`, if that
    /// does not depend on the state of the machine.
    pub fn resolve(&self, from: CodeAddr, addr: u64) -> Option<u64> {
        match &self.banking {
            Some(b) => b.resolve(from.addr, addr),
            None => Some(addr),
        }
    }

    /// [`Image::read_const`] at an address as code running at `from` sees it.
    pub fn read_const_from(&self, from: CodeAddr, addr: u64, ty: Ty) -> Option<u64> {
        if self.banking.is_some() && addr > 0xffff {
            // Not memory, but a port of the CPU.
            return None;
        }
        self.read_const(self.resolve(from, addr)?, ty)
    }

    /// Whether CPU address `addr` may be part of a jump table. Besides constant
    /// memory, that is RAM that code was loaded to, but not the zero page and
    /// the stack.
    pub fn may_be_table(&self, from: CodeAddr, addr: u64) -> bool {
        let segment = self.resolve(from, addr).and_then(|a| self.segment(a));
        segment.is_some_and(|s| s.read_only || self.in_code_ram(s, addr))
    }

    /// An entry of a jump table as it was when the code was loaded. Good for
    /// finding code, but unlike [`Image::read_const_from`] it may change.
    pub fn read_table_from(&self, from: CodeAddr, addr: u64, ty: Ty) -> Option<u64> {
        self.read_const_from(from, addr, ty).or_else(|| {
            let a = self.resolve(from, addr)?;
            let readable = self.in_code_ram(self.segment(a)?, addr) && !self.is_volatile(a, ty.bytes() as u64);
            readable.then(|| self.read(a, ty)).flatten()
        })
    }

    /// Whether `s` holds code that was loaded to RAM, tables included.
    fn in_code_ram(&self, s: &Segment, cpu: u64) -> bool {
        let banked = self.banking.is_some() && (0x200..0x1_0000).contains(&cpu);
        // The N64's data is unpacked next to its code, tables and variables alike.
        let data = self.platform == PlatformId::N64 && !s.read_only;
        // What was unpacked is all writable, its jump tables with it.
        let loaded = matches!(self.platform, PlatformId::PlayStation | PlatformId::Psp | PlatformId::N64 | PlatformId::Ps2 | PlatformId::Generic);
        data || s.executable && (banked || loaded)
    }

    /// All code that CPU address `addr` might refer to, most likely first.
    pub fn candidates(&self, from: CodeAddr, addr: u64) -> Vec<u64> {
        if let Some(a) = self.resolve(from, addr) {
            return vec![a];
        }
        let Some(b) = &self.banking else { return vec![] };
        let cpu = (b.canonical)(addr & 0xffff);
        let usual = b.window(cpu).and_then(|w| w.usual);
        let mut out: Vec<u64> = self
            .segments
            .iter()
            .map(|s| s.addr & !0xffff | cpu)
            .filter(|&a| self.is_executable(a) && usual.is_none_or(|u| a >> 16 == u))
            .collect();
        out.sort();
        out.dedup();
        out
    }

    pub fn is_executable(&self, addr: u64) -> bool {
        self.segment(addr).is_some_and(|s| s.executable)
    }
}

/// Where data segments describe lifted copies of code that runs in RAM: this,
/// plus the number of the piece times 2^32, plus its RAM address.
pub const RAM_CODE: u64 = 1 << 48;
