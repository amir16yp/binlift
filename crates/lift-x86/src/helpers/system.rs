//! Operations on state that is not in IR registers: the FPU, segmentation,
//! control registers and identification.

mod strings;
mod xsave;

use super::fpu;
use super::soft::{Kind, Num};
use crate::state::{State, Table};
use crate::{Level, MODE_16, MODE_32, MODE_64};

macro_rules! operations {
    ($($(#[$doc:meta])* $name:ident,)*) => {
        /// The low byte of the operation argument; the rest is a detail of it.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Operation { $($(#[$doc])* $name,)* }
        const OPERATIONS: &[Operation] = &[$(Operation::$name,)*];
    };
}

operations! {
    /// Detail: the x87 opcode.
    Fpu,
    /// Detail: the x87 opcode of an 80-bit store.
    FpuHigh,
    /// Detail: word of the environment; `a`: its size in bytes.
    EnvironmentRead,
    /// Detail: word of the environment; `a`: its value.
    EnvironmentWrite,
    /// Mask all exceptions, as `FNSTENV` does.
    EnvironmentStored,
    /// Detail: `ST` index, plus 8 for the sign and exponent.
    FpuRead,
    /// Detail: `ST` index; `a`: significand; `b`: sign and exponent.
    FpuWrite,
    MmxRead,
    MmxWrite,
    Emms,
    /// Detail: a quadword of the 64 of a string comparison's operands;
    /// `a`: its value.
    StringOperand,
    /// Detail: the immediate, plus 256 if the lengths are `a` and `b`, plus 512
    /// for 64-bit lengths. Returns the index in the low word and CF, ZF, SF
    /// and OF in bits 32 to 35.
    StringCompare,
    /// The mask of the last comparison: detail 0 low, 1 high quadword.
    StringMask,
    /// Detail: quadword of the XSAVE area; `a`: the requested components.
    /// Returns its value.
    Xsave,
    /// Detail: as for `Xsave`; returns whether that quadword is written.
    XsaveWrites,
    /// Detail: quadword of the area; `a`: its value; `b`: the requested
    /// components. The header is restored first.
    Xrstor,
    Random,
    /// Detail: quadword of the image; `a`: whether in 64-bit mode.
    Fxsave,
    /// Detail: quadword of the image; `a`: its value; `b`: 64-bit mode.
    Fxrstor,
    /// `a`: selector. Returns the address of its descriptor.
    DescriptorAddress,
    /// Detail: segment register; `a`: selector; `b`: descriptor. Returns the
    /// mode that code in the segment runs in.
    LoadSegment,
    /// `a`: selector; `b`: descriptor.
    LoadLdt,
    LoadTask,
    /// Detail: 0 `LAR`, 1 `LSL`, 2 `VERR`, 3 `VERW`; `a`: selector; `b`:
    /// descriptor. Bit 63 of the result says whether it is accessible.
    Query,
    ReadControl,
    WriteControl,
    ReadDebug,
    WriteDebug,
    ReadTest,
    WriteTest,
    ReadMsr,
    WriteMsr,
    Tsc,
    /// Detail: register 0 to 3 (EAX, EBX, ECX, EDX), then the CPU level;
    /// `a`: leaf.
    Cpuid,
    /// Detail: 0 GDT limit, 1 GDT base, 2 IDT limit, 3 IDT base, 4 LDT
    /// selector, 5 task register.
    ReadTable,
    /// Detail: 0 GDT, 1 IDT; `a`: base; `b`: limit.
    WriteTable,
    SwapGs,
}

impl Operation {
    /// The operation argument.
    pub fn with(self, detail: u32) -> u32 {
        self as u32 | detail << 8
    }
}

const EFER: u32 = 0xc000_0080;
const FS_BASE: u32 = 0xc000_0100;
const GS_BASE: u32 = 0xc000_0101;
const KERNEL_GS_BASE: u32 = 0xc000_0102;

fn descriptor_base(d: u64) -> u64 {
    (d >> 16 & 0xff_ffff) | (d >> 56) << 24
}

fn descriptor_limit(d: u64) -> u32 {
    let limit = (d & 0xffff) as u32 | (d >> 32) as u32 & 0xf_0000;
    if d >> 55 & 1 != 0 {
        limit << 12 | 0xfff
    } else {
        limit
    }
}

/// The table a selector refers to and its offset in it.
fn entry(s: &State, selector: u16) -> Option<u64> {
    let table = if selector & 4 != 0 { s.system.ldt.1 } else { s.system.gdtr };
    let offset = selector & !7;
    (offset as u32 + 7 <= table.limit as u32).then(|| table.base + offset as u64)
}

fn load_segment(s: &mut State, seg: u8, selector: u16, descriptor: u64) -> u64 {
    s.sel[seg as usize] = selector;
    // Without a descriptor table, as in a hosted program, bases stay as the
    // platform set them.
    if entry(s, selector).is_none() || selector & !3 == 0 {
        return s.mode as u64;
    }
    s.base[seg as usize] = descriptor_base(descriptor);
    if seg != crate::insn::CS {
        return s.mode as u64;
    }
    let (long, big) = (descriptor >> 53 & 1 != 0, descriptor >> 54 & 1 != 0);
    let long_active = s.system.msr.get(&EFER).is_some_and(|v| v & 0x400 != 0) || s.mode == MODE_64;
    (if long && long_active {
        MODE_64
    } else if big {
        MODE_32
    } else {
        MODE_16
    }) as u64
}

fn query(s: &State, kind: u32, selector: u16, d: u64) -> u64 {
    if selector & !3 == 0 || entry(s, selector).is_none() {
        return 0;
    }
    let (system, ty) = (d >> 44 & 1 == 0, d >> 40 & 15);
    let ok = 1u64 << 63;
    match kind {
        0 => ok | d >> 32 & 0x00f0_ff00,
        1 if !system || matches!(ty, 1 | 2 | 3 | 9 | 11) => ok | descriptor_limit(d) as u64,
        // Readable: data, or readable code.
        2 if !system && (ty & 8 == 0 || ty & 2 != 0) => ok,
        // Writable data.
        3 if !system && ty & 8 == 0 && ty & 2 != 0 => ok,
        _ => 0,
    }
}

fn read_msr(s: &State, n: u32) -> u64 {
    match n {
        FS_BASE => s.base[4],
        GS_BASE => s.base[5],
        0x10 => s.system.tsc,
        n => s.system.msr.get(&n).copied().unwrap_or(0),
    }
}

fn write_msr(s: &mut State, n: u32, v: u64) {
    match n {
        FS_BASE => s.base[4] = v,
        GS_BASE => s.base[5] = v,
        0x10 => s.system.tsc = v,
        n => {
            s.system.msr.insert(n, v);
        }
    }
}

/// What a CPU of this level says about itself. The values are those of the
/// last CPU of each generation; only features that are lifted are claimed.
fn cpuid(level: u32, leaf: u32, subleaf: u32) -> [u32; 4] {
    use Level::*;
    let at_least = |l: Level| level >= l as u32;
    let signatures = [
        (Skylake, 0x0005_06e3),
        (Broadwell, 0x0004_0671),
        (Haswell, 0x0003_06c3),
        (IvyBridge, 0x0003_06a9),
        (SandyBridge, 0x0002_06a7),
        (Westmere, 0x0002_06c2),
        (Nehalem, 0x0001_06a5),
        (Penryn, 0x0001_067a),
        (Core2, 0x06fb),
        (PentiumD, 0x0f64),
        (Prescott, 0x0f34),
        (Pentium4, 0x0f27),
        (Pentium3, 0x068a),
        (Pentium2, 0x0652),
        (PentiumPro, 0x0619),
        (PentiumMmx, 0x0543),
        (Pentium, 0x052c),
    ];
    let signature = signatures.iter().find(|s| at_least(s.0)).map_or(0x0480, |s| s.1);
    let flags = |list: &[(Level, u32)]| list.iter().filter(|f| at_least(f.0)).fold(0, |v, f| v | 1u32 << f.1);
    let edx = 1
        | flags(&[
            (Pentium, 4),
            (Pentium, 5),
            (Pentium, 8),
            (PentiumPro, 15),
            (PentiumMmx, 23),
            (Pentium2, 11),
            (Pentium2, 24),
            (Pentium3, 25),
            (Pentium4, 19),
            (Pentium4, 26),
        ]);
    let ecx = flags(&[
        (Prescott, 0),
        (Prescott, 3),
        (PentiumD, 13),
        (Core2, 9),
        (Penryn, 19),
        (Nehalem, 20),
        (Nehalem, 23),
        (Westmere, 1),
        (Westmere, 25),
        (SandyBridge, 26),
        (SandyBridge, 27),
        (SandyBridge, 28),
        (IvyBridge, 29),
        (IvyBridge, 30),
        (Haswell, 12),
        (Haswell, 22),
    ]);
    let vendor = [u32::from_le_bytes(*b"Genu"), u32::from_le_bytes(*b"ntel"), u32::from_le_bytes(*b"ineI")];
    let highest = match () {
        _ if at_least(SandyBridge) => 0xd,
        _ if at_least(Prescott) => 5,
        _ => 2,
    };
    let extended = if at_least(Pentium4) { 0x8000_0004 } else { 0 };
    let brand = *b"Intel(R) CPU (binlift)\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";
    match leaf {
        0 => [highest, vendor[0], vendor[2], vendor[1]],
        1 => [signature, 0x0800, ecx, edx],
        // RTM is not claimed, though XBEGIN works: it always aborts.
        7 if subleaf == 0 => {
            let ebx = flags(&[
                (IvyBridge, 0),
                (Haswell, 3),
                (Haswell, 5),
                (Haswell, 8),
                (IvyBridge, 9),
                (Haswell, 10),
                (Broadwell, 18),
                (Broadwell, 19),
                (Broadwell, 20),
                (Skylake, 23),
            ]);
            [0, ebx, 0, 0]
        }
        // The XSAVE area: x87, SSE and AVX state.
        0xd if at_least(SandyBridge) => match subleaf {
            0 => [7, 832, 832, 0],
            1 => [flags(&[(Haswell, 0), (Skylake, 1), (Skylake, 3)]), 832, 0, 0],
            2 => [256, 576, 0, 0],
            _ => [0; 4],
        },
        0x8000_0000 => [extended, 0, 0, 0],
        0x8000_0001 if extended != 0 => {
            let ecx = flags(&[(PentiumD, 0), (Haswell, 5), (Broadwell, 8)]);
            let edx = flags(&[(PentiumD, 11), (PentiumD, 20), (PentiumD, 29), (Nehalem, 27)]);
            [0, 0, ecx, edx]
        }
        0x8000_0002..=0x8000_0004 if extended != 0 => {
            let part = &brand[(leaf - 0x8000_0002) as usize * 16..][..16];
            std::array::from_fn(|i| u32::from_le_bytes(part[4 * i..][..4].try_into().expect("four bytes")))
        }
        _ => [0; 4],
    }
}

/// The two-bit tags of `FSTENV`.
fn full_tags(s: &State) -> u16 {
    (0..8).fold(0, |tags, i| {
        let tag = if s.fpu.empty >> i & 1 != 0 {
            3
        } else {
            let (m, e) = s.fpu.regs[i];
            match Num::from_f80(m, e).kind {
                Kind::Zero => 1,
                Kind::Finite if e & 0x7fff != 0 && m >> 63 != 0 => 0,
                _ => 2,
            }
        };
        tags | tag << (2 * i)
    })
}

fn st(s: &State, i: u32) -> usize {
    ((s.fpu.top() as u32 + i) & 7) as usize
}

/// Quadword `n` of the 512-byte `FXSAVE` image.
fn fxsave_quad(s: &State, n: u32) -> u64 {
    match n {
        0 => {
            let tags = !s.fpu.empty as u64;
            s.fpu.control as u64 | (s.fpu.status as u64) << 16 | tags << 32 | (s.fpu.opcode as u64) << 48
        }
        3 => s.mxcsr as u64 | 0xffff << 32,
        4..=19 => {
            let (m, e) = s.fpu.regs[st(s, (n - 4) / 2)];
            if n & 1 == 0 {
                m
            } else {
                e as u64
            }
        }
        20..=51 => s.ymm[(n as usize - 20) / 2][n as usize % 2],
        _ => 0,
    }
}

fn fxrstor_quad(s: &mut State, n: u32, a: u64) {
    match n {
        0 => {
            s.fpu.control = a as u16 | 0x40;
            s.fpu.status = (a >> 16) as u16;
            s.fpu.empty = !(a >> 32) as u8;
            s.fpu.opcode = (a >> 48) as u16 & 0x7ff;
        }
        3 => s.mxcsr = a as u32 & 0xffff,
        4..=19 => {
            let i = st(s, (n - 4) / 2);
            if n & 1 == 0 {
                s.fpu.regs[i].0 = a;
            } else {
                s.fpu.regs[i].1 = a as u16;
            }
        }
        20..=51 => s.ymm[(n as usize - 20) / 2][n as usize % 2] = a,
        _ => {}
    }
}

/// Any MMX instruction but `EMMS` marks all registers as in use.
fn use_mmx(s: &mut State) {
    s.fpu.set_top(0);
    s.fpu.empty = 0;
}

pub fn execute(s: &mut State, operation: u32, a: u64, b: u64) -> u64 {
    use Operation as O;
    let detail = operation >> 8;
    let n = detail as usize;
    match OPERATIONS[(operation & 0xff) as usize] {
        O::Fpu => return fpu::execute(s, detail as u16, a, b),
        O::FpuHigh => return fpu::high(s, detail as u16),
        O::EnvironmentRead => {
            let value = match detail {
                0 => s.fpu.control as u64,
                1 => s.fpu.status as u64,
                2 => full_tags(s) as u64,
                _ => 0,
            };
            // The 32-bit format fills the unused halves with ones.
            return value | if a == 4 && matches!(detail, 0 | 1 | 2 | 6) { 0xffff_0000 } else { 0 };
        }
        O::EnvironmentWrite => match detail {
            0 => s.fpu.control = a as u16 | 0x40,
            1 => s.fpu.status = a as u16,
            2 => s.fpu.empty = (0..8).fold(0, |e, i| e | ((a >> (2 * i) & 3 == 3) as u8) << i),
            _ => {}
        },
        O::EnvironmentStored => s.fpu.control |= 0x3f,
        O::FpuRead => {
            let (m, e) = s.fpu.regs[st(s, detail & 7)];
            return if detail & 8 == 0 { m } else { e as u64 };
        }
        O::FpuWrite => {
            let i = st(s, detail);
            s.fpu.regs[i] = (a, b as u16);
        }
        O::MmxRead => {
            use_mmx(s);
            return s.fpu.regs[n].0;
        }
        O::MmxWrite => {
            use_mmx(s);
            s.fpu.regs[n] = (a, 0xffff);
        }
        O::Emms => {
            s.fpu.set_top(0);
            s.fpu.empty = 0xff;
        }
        O::Fxsave => {
            return fxsave_quad(s, detail);
        }
        O::Fxrstor => fxrstor_quad(s, detail, a),
        O::StringOperand => s.system.strings[n] = a,
        O::StringCompare => return strings::compare(s, detail, a, b),
        O::StringMask => return s.system.strings[n],
        O::Xsave => return xsave::quad(s, detail, a).unwrap_or(0),
        O::XsaveWrites => return xsave::quad(s, detail, a).is_some() as u64,
        O::Xrstor => xsave::restore(s, detail, a, b),
        O::Random => {
            let mut x = s.system.random ^ 0x9e37_79b9_7f4a_7c15 ^ s.system.tsc;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            s.system.random = x;
            return x;
        }
        O::DescriptorAddress => {
            let table = if a & 4 != 0 { s.system.ldt.1 } else { s.system.gdtr };
            return entry(s, a as u16).unwrap_or(table.base);
        }
        O::LoadSegment => return load_segment(s, detail as u8, a as u16, b),
        O::LoadLdt => {
            let table = Table { base: descriptor_base(b), limit: descriptor_limit(b).min(0xffff) as u16 };
            s.system.ldt = (a as u16, if a & !3 == 0 { Table::default() } else { table });
        }
        O::LoadTask => s.system.task = a as u16,
        O::Query => return query(s, detail, a as u16, b),
        O::ReadControl => return s.system.cr[n],
        O::WriteControl => s.system.cr[n] = a,
        O::ReadDebug => return s.system.dr[n],
        O::WriteDebug => s.system.dr[n] = a,
        O::ReadTest => return s.system.tr[n],
        O::WriteTest => s.system.tr[n] = a,
        O::ReadMsr => return read_msr(s, a as u32),
        O::WriteMsr => write_msr(s, a as u32, b),
        O::Tsc => {
            // A platform that keeps time sets the counter; otherwise it only
            // has to advance.
            s.system.tsc += 64;
            return s.system.tsc;
        }
        O::Cpuid => return cpuid(detail >> 2, a as u32, b as u32)[(detail & 3) as usize] as u64,
        O::ReadTable => {
            return match detail {
                0 => s.system.gdtr.limit as u64,
                1 => s.system.gdtr.base,
                2 => s.system.idtr.limit as u64,
                3 => s.system.idtr.base,
                4 => s.system.ldt.0 as u64,
                _ => s.system.task as u64,
            };
        }
        O::WriteTable => {
            let table = Table { base: a, limit: b as u16 };
            if detail == 0 {
                s.system.gdtr = table;
            } else {
                s.system.idtr = table;
            }
        }
        O::SwapGs => {
            let other = read_msr(s, KERNEL_GS_BASE);
            write_msr(s, KERNEL_GS_BASE, s.base[5]);
            s.base[5] = other;
        }
    }
    0
}
