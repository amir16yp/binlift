//! Bytes to [`Insn`].
//!
//! Operand specifications are a condensed form of the notation in Intel's
//! opcode maps, separated by spaces:
//!
//! | Code | Meaning |
//! | --- | --- |
//! | `Eb Ev Ew Ed Ey` | register or memory: byte, operand size, word, dword, dword or qword |
//! | `Gb Gv Gw Gy` | register in ModRM.reg |
//! | `Zb Zv` | register in the low opcode bits |
//! | `Rm` | register in ModRM.rm, whatever the mod bits say |
//! | `Ib Ibs Iw Iz Iv` | immediate: byte, sign-extended byte, word, up to dword, full |
//! | `Jb Jz` | relative branch target |
//! | `M Mw Md Mq Mdq Mp Ma` | memory only |
//! | `Ap` | far pointer in the instruction |
//! | `Ob Ov` | memory at an absolute offset in the instruction |
//! | `Sw Cd Dd Td` | segment, control, debug, test register |
//! | `V U W Wq Wd Mx` | XMM: reg, rm, rm or memory (128, 64, 32 bits), memory |
//! | `P N Q Qd` | MMX: reg, rm, rm or memory (64, 32 bits) |
//! | `H Hx By` | the register in VEX.vvvv; `H` is skipped without VEX |
//! | `L` | the vector register in the top bits of an immediate |
//! | `Wx Wh Wf We Ww Wb Vx` | XMM or narrower memory: 128 bits, a half, quarter, eighth, word, byte |
//! | `Vsib VsibX` | memory indexed by a vector register |
//! | `AL CL DX rAX XMM0`, `ES`.., `1` | fixed operands |

use crate::insn::*;
use crate::insn::{Op, Op::*};
use crate::{simd, x87, Level, Level::*, MODE_16, MODE_32, MODE_64, MODE_REAL};
use simd::P;
use lift_core::CodeSource;

struct Entry {
    op: Op,
    args: &'static str,
    level: Level,
}

fn e(op: Op, args: &'static str, level: Level) -> Option<Entry> {
    Some(Entry { op, args, level })
}

struct Bytes<'a> {
    code: &'a dyn CodeSource,
    start: u64,
    at: u64,
}

impl Bytes<'_> {
    fn peek(&self) -> Option<u8> {
        // No instruction is longer than 15 bytes.
        (self.at - self.start < 15).then(|| self.code.fetch8(self.at)).flatten()
    }
    fn u8(&mut self) -> Option<u8> {
        let v = self.peek()?;
        self.at += 1;
        Some(v)
    }
    fn le(&mut self, bytes: u32) -> Option<u64> {
        let mut v = 0;
        for i in 0..bytes {
            v |= (self.u8()? as u64) << (8 * i);
        }
        Some(v)
    }
    /// A value of `bits` bits, sign-extended.
    fn signed(&mut self, bits: u32) -> Option<i64> {
        let v = self.le(bits / 8)?;
        Some(((v << (64 - bits)) as i64) >> (64 - bits))
    }
}

#[derive(Default)]
struct Prefixes {
    seg: Option<u8>,
    operand: bool,
    address: bool,
    lock: bool,
    rep: Option<u8>,
    rex: Option<u8>,
}

impl Prefixes {
    fn rex_bit(&self, n: u8) -> u8 {
        self.rex.map_or(0, |r| (r >> n & 1) << 3)
    }
}

const ALU: [Op; 8] = [Add, Or, Adc, Sbb, And, Sub, Xor, Cmp];
const SHIFTS: [Op; 8] = [Rol, Ror, Rcl, Rcr, Shl, Shr, Shl, Sar];

/// The one-byte opcode map. `reg` is ModRM.reg of the following byte.
fn one_byte(op: u8, reg: u8, mode: u8) -> Option<Entry> {
    let long = mode == MODE_64;
    // Instructions that were removed from 64-bit mode.
    let legacy = |x: Option<Entry>| if long { None } else { x };
    match op {
        0x00..=0x3f if op & 7 < 6 => {
            let args = ["Eb Gb", "Ev Gv", "Gb Eb", "Gv Ev", "AL Ib", "rAX Iz"][(op & 7) as usize];
            e(ALU[(op >> 3) as usize], args, I8086)
        }
        0x06 => legacy(e(Push, "ES", I8086)),
        0x07 => legacy(e(Pop, "ES", I8086)),
        0x0e => legacy(e(Push, "CS", I8086)),
        0x16 => legacy(e(Push, "SS", I8086)),
        0x17 => legacy(e(Pop, "SS", I8086)),
        0x1e => legacy(e(Push, "DS", I8086)),
        0x1f => legacy(e(Pop, "DS", I8086)),
        0x27 => legacy(e(Daa, "", I8086)),
        0x2f => legacy(e(Das, "", I8086)),
        0x37 => legacy(e(Aaa, "", I8086)),
        0x3f => legacy(e(Aas, "", I8086)),
        0x40..=0x47 => e(Inc, "Zv", I8086),
        0x48..=0x4f => e(Dec, "Zv", I8086),
        0x50..=0x57 => e(Push, "Zv", I8086),
        0x58..=0x5f => e(Pop, "Zv", I8086),
        0x60 => legacy(e(Pusha, "", I186)),
        0x61 => legacy(e(Popa, "", I186)),
        0x62 => legacy(e(Bound, "Gv Ma", I186)),
        0x63 if long => e(Movsxd, "Gv Ed", PentiumD),
        0x63 => e(Arpl, "Ew Gw", I286),
        0x68 => e(Push, "Iz", I186),
        0x69 => e(Imul, "Gv Ev Iz", I186),
        0x6a => e(Push, "Ibs", I186),
        0x6b => e(Imul, "Gv Ev Ibs", I186),
        0x6c => e(Ins, "b", I186),
        0x6d => e(Ins, "v", I186),
        0x6e => e(Outs, "b", I186),
        0x6f => e(Outs, "v", I186),
        0x70..=0x7f => e(Jcc, "Jb", I8086),
        0x80 => e(ALU[reg as usize], "Eb Ib", I8086),
        0x81 => e(ALU[reg as usize], "Ev Iz", I8086),
        0x82 => legacy(e(ALU[reg as usize], "Eb Ib", I8086)),
        0x83 => e(ALU[reg as usize], "Ev Ibs", I8086),
        0x84 => e(Test, "Eb Gb", I8086),
        0x85 => e(Test, "Ev Gv", I8086),
        0x86 => e(Xchg, "Eb Gb", I8086),
        0x87 => e(Xchg, "Ev Gv", I8086),
        0x88 => e(Mov, "Eb Gb", I8086),
        0x89 => e(Mov, "Ev Gv", I8086),
        0x8a => e(Mov, "Gb Eb", I8086),
        0x8b => e(Mov, "Gv Ev", I8086),
        0x8c if reg < 6 => e(Mov, "Ev Sw", I8086),
        0x8d => e(Lea, "Gv M", I8086),
        // Loading CS this way is undefined.
        0x8e if reg < 6 && reg != CS => e(Mov, "Sw Ew", I8086),
        0x8f if reg == 0 => e(Pop, "Ev", I8086),
        0x90 => e(Nop, "", I8086),
        0x91..=0x97 => e(Xchg, "Zv rAX", I8086),
        0x98 => e(Cbw, "v", I8086),
        0x99 => e(Cwd, "v", I8086),
        0x9a => legacy(e(CallFar, "Ap", I8086)),
        0x9b => e(Wait, "", I8086),
        0x9c => e(Pushf, "v", I8086),
        0x9d => e(Popf, "v", I8086),
        0x9e => e(Sahf, "", I8086),
        0x9f => e(Lahf, "", I8086),
        0xa0 => e(Mov, "AL Ob", I8086),
        0xa1 => e(Mov, "rAX Ov", I8086),
        0xa2 => e(Mov, "Ob AL", I8086),
        0xa3 => e(Mov, "Ov rAX", I8086),
        0xa4 => e(Movs, "b", I8086),
        0xa5 => e(Movs, "v", I8086),
        0xa6 => e(Cmps, "b", I8086),
        0xa7 => e(Cmps, "v", I8086),
        0xa8 => e(Test, "AL Ib", I8086),
        0xa9 => e(Test, "rAX Iz", I8086),
        0xaa => e(Stos, "b", I8086),
        0xab => e(Stos, "v", I8086),
        0xac => e(Lods, "b", I8086),
        0xad => e(Lods, "v", I8086),
        0xae => e(Scas, "b", I8086),
        0xaf => e(Scas, "v", I8086),
        0xb0..=0xb7 => e(Mov, "Zb Ib", I8086),
        0xb8..=0xbf => e(Mov, "Zv Iv", I8086),
        0xc0 => e(SHIFTS[reg as usize], "Eb Ib", I186),
        0xc1 => e(SHIFTS[reg as usize], "Ev Ib", I186),
        0xc2 => e(Ret, "Iw", I8086),
        0xc3 => e(Ret, "", I8086),
        0xc4 => legacy(e(Les, "Gv Mp", I8086)),
        0xc5 => legacy(e(Lds, "Gv Mp", I8086)),
        0xc6 if reg == 0 => e(Mov, "Eb Ib", I8086),
        0xc7 if reg == 0 => e(Mov, "Ev Iz", I8086),
        0xc8 => e(Enter, "Iw Ib", I186),
        0xc9 => e(Leave, "", I186),
        0xca => e(RetFar, "Iw", I8086),
        0xcb => e(RetFar, "", I8086),
        0xcc => e(Int3, "", I8086),
        0xcd => e(Int, "Ib", I8086),
        0xce => legacy(e(Into, "", I8086)),
        0xcf => e(Iret, "v", I8086),
        0xd0 => e(SHIFTS[reg as usize], "Eb 1", I8086),
        0xd1 => e(SHIFTS[reg as usize], "Ev 1", I8086),
        0xd2 => e(SHIFTS[reg as usize], "Eb CL", I8086),
        0xd3 => e(SHIFTS[reg as usize], "Ev CL", I8086),
        0xd4 => legacy(e(Aam, "Ib", I8086)),
        0xd5 => legacy(e(Aad, "Ib", I8086)),
        0xd6 => legacy(e(Salc, "", I8086)),
        0xd7 => e(Xlat, "", I8086),
        0xe0 => e(Loopne, "Jb", I8086),
        0xe1 => e(Loope, "Jb", I8086),
        0xe2 => e(Loop, "Jb", I8086),
        0xe3 => e(Jcxz, "Jb", I8086),
        0xe4 => e(In, "AL Ib", I8086),
        0xe5 => e(In, "eAX Ib", I8086),
        0xe6 => e(Out, "Ib AL", I8086),
        0xe7 => e(Out, "Ib eAX", I8086),
        0xe8 => e(Call, "Jz", I8086),
        0xe9 => e(Jmp, "Jz", I8086),
        0xea => legacy(e(JmpFar, "Ap", I8086)),
        0xeb => e(Jmp, "Jb", I8086),
        0xec => e(In, "AL DX", I8086),
        0xed => e(In, "eAX DX", I8086),
        0xee => e(Out, "DX AL", I8086),
        0xef => e(Out, "DX eAX", I8086),
        0xf1 => e(Int1, "", I386),
        0xf4 => e(Hlt, "", I8086),
        0xf5 => e(Cmc, "", I8086),
        0xf6 | 0xf7 => {
            let b = op == 0xf6;
            let op = [Test, Test, Not, Neg, Mul, Imul, Div, Idiv][reg as usize];
            let args = match (op, b) {
                (Test, true) => "Eb Ib",
                (Test, false) => "Ev Iz",
                (_, true) => "Eb",
                (_, false) => "Ev",
            };
            e(op, args, I8086)
        }
        0xf8 => e(Clc, "", I8086),
        0xf9 => e(Stc, "", I8086),
        0xfa => e(Cli, "", I8086),
        0xfb => e(Sti, "", I8086),
        0xfc => e(Cld, "", I8086),
        0xfd => e(Std, "", I8086),
        0xfe if reg < 2 => e([Inc, Dec][reg as usize], "Eb", I8086),
        0xff => match reg {
            0 => e(Inc, "Ev", I8086),
            1 => e(Dec, "Ev", I8086),
            2 => e(Call, "Ev", I8086),
            3 => e(CallFar, "Mp", I8086),
            4 => e(Jmp, "Ev", I8086),
            5 => e(JmpFar, "Mp", I8086),
            6 => e(Push, "Ev", I8086),
            _ => None,
        },
        _ => None,
    }
}

/// The two-byte map, apart from SIMD instructions.
fn two_byte(op: u8, modrm: u8, p: &Prefixes, mode: u8) -> Option<Entry> {
    let long = mode == MODE_64;
    let (memory, reg, rm) = (modrm < 0xc0, modrm >> 3 & 7, modrm & 7);
    match op {
        0x00 => match reg {
            0 => e(Sldt, "Ev", I286),
            1 => e(Str, "Ev", I286),
            2 => e(Lldt, "Ew", I286),
            3 => e(Ltr, "Ew", I286),
            4 => e(Verr, "Ew", I286),
            5 => e(Verw, "Ew", I286),
            _ => None,
        },
        0x01 => match (memory, reg) {
            (true, 0) => e(Sgdt, "M", I286),
            (true, 1) => e(Sidt, "M", I286),
            (true, 2) => e(Lgdt, "M", I286),
            (true, 3) => e(Lidt, "M", I286),
            (_, 4) => e(Smsw, "Ev", I286),
            (_, 6) => e(Lmsw, "Ew", I286),
            (true, 7) => e(Invlpg, "M", I486),
            (false, 0) => match rm {
                1 => e(Vmcall, "", PentiumD),
                2 => e(Vmlaunch, "", PentiumD),
                3 => e(Vmresume, "", PentiumD),
                4 => e(Vmxoff, "", PentiumD),
                _ => None,
            },
            (false, 1) if rm == 0 => e(Monitor, "", Prescott),
            (false, 1) if rm == 1 => e(Mwait, "", Prescott),
            (false, 1) if rm == 2 => e(Clac, "", Broadwell),
            (false, 1) if rm == 3 => e(Stac, "", Broadwell),
            (false, 1) if rm == 7 => e(Encls, "", Skylake),
            (false, 2) if rm == 0 => e(Xgetbv, "", SandyBridge),
            (false, 2) if rm == 1 => e(Xsetbv, "", SandyBridge),
            (false, 2) if rm == 4 => e(Vmfunc, "", Haswell),
            (false, 2) if rm == 5 => e(Xend, "", Haswell),
            (false, 2) if rm == 6 => e(Xtest, "", Haswell),
            (false, 2) if rm == 7 => e(Enclu, "", Skylake),
            (false, 7) if rm == 1 => e(Rdtscp, "", Nehalem),
            (false, 7) if rm == 0 && long => e(Swapgs, "", PentiumD),
            _ => None,
        },
        0x02 => e(Lar, "Gv Ew", I286),
        0x03 => e(Lsl, "Gv Ew", I286),
        0x05 if long => e(Syscall, "", PentiumD),
        0x06 => e(Clts, "", I286),
        0x07 if long => e(Sysret, "v", PentiumD),
        0x08 => e(Invd, "", I486),
        0x09 => e(Wbinvd, "", I486),
        0x0b => e(Ud2, "", PentiumPro),
        0x0d if memory && reg < 2 => e(Prefetch, "M", Broadwell),
        0x37 => e(Getsec, "", Core2),
        0x18 if memory && reg < 4 => e(Prefetch, "M", Pentium3),
        // Hint NOPs, of which 0F 1F is the documented one.
        0x18..=0x1f => e(Nop, "Ev", PentiumPro),
        0x20 => e(MovCr, "Rm Cd", I386),
        0x21 => e(MovDr, "Rm Dd", I386),
        0x22 => e(MovCr, "Cd Rm", I386),
        0x23 => e(MovDr, "Dd Rm", I386),
        0x24 if !long => e(MovTr, "Rm Td", I386),
        0x26 if !long => e(MovTr, "Td Rm", I386),
        0x30 => e(Wrmsr, "", Pentium),
        0x31 => e(Rdtsc, "", Pentium),
        0x32 => e(Rdmsr, "", Pentium),
        0x33 => e(Rdpmc, "", PentiumPro),
        0x34 => e(Sysenter, "", Pentium2),
        0x35 => e(Sysexit, "v", Pentium2),
        0x40..=0x4f => e(Cmovcc, "Gv Ev", PentiumPro),
        0x77 => e(Emms, "", PentiumMmx),
        0x78 => e(Vmread, "Ey Gy", PentiumD),
        0x79 => e(Vmwrite, "Gy Ey", PentiumD),
        0x80..=0x8f => e(Jcc, "Jz", I386),
        0x90..=0x9f => e(Setcc, "Eb", I386),
        0xa0 => e(Push, "FS", I386),
        0xa1 => e(Pop, "FS", I386),
        0xa2 => e(Cpuid, "", I486),
        0xa3 => e(Bt, "Ev Gv", I386),
        0xa4 => e(Shld, "Ev Gv Ib", I386),
        0xa5 => e(Shld, "Ev Gv CL", I386),
        0xa8 => e(Push, "GS", I386),
        0xa9 => e(Pop, "GS", I386),
        0xaa => e(Rsm, "", I386),
        0xab => e(Bts, "Ev Gv", I386),
        0xac => e(Shrd, "Ev Gv Ib", I386),
        0xad => e(Shrd, "Ev Gv CL", I386),
        0xae if p.rep == Some(0xf3) => match (memory, reg) {
            (false, 0) if long => e(Rdfsbase, "Ry", IvyBridge),
            (false, 1) if long => e(Rdgsbase, "Ry", IvyBridge),
            (false, 2) if long => e(Wrfsbase, "Ry", IvyBridge),
            (false, 3) if long => e(Wrgsbase, "Ry", IvyBridge),
            _ => None,
        },
        0xae => match (memory, reg) {
            (true, 4) if !p.operand => e(Xsave, "M", SandyBridge),
            (true, 5) if !p.operand => e(Xrstor, "M", SandyBridge),
            (true, 6) if !p.operand => e(Xsaveopt, "M", SandyBridge),
            (true, 7) if p.operand => e(Clflushopt, "M", Skylake),
            (true, 0) => e(Fxsave, "M", Pentium2),
            (true, 1) => e(Fxrstor, "M", Pentium2),
            (true, 2) => e(Ldmxcsr, "Md", Pentium3),
            (true, 3) => e(Stmxcsr, "Md", Pentium3),
            (true, 7) => e(Clflush, "M", Pentium4),
            (false, 5 | 6) => e(Fence, "", Pentium4),
            (false, 7) => e(Fence, "", Pentium3),
            _ => None,
        },
        0xaf => e(Imul, "Gv Ev", I386),
        0xb0 => e(Cmpxchg, "Eb Gb", I486),
        0xb1 => e(Cmpxchg, "Ev Gv", I486),
        0xb2 => e(Lss, "Gv Mp", I386),
        0xb3 => e(Btr, "Ev Gv", I386),
        0xb4 => e(Lfs, "Gv Mp", I386),
        0xb5 => e(Lgs, "Gv Mp", I386),
        0xb6 => e(Movzx, "Gv Eb", I386),
        0xb7 => e(Movzx, "Gv Ew", I386),
        0xba if reg >= 4 => e([Bt, Bts, Btr, Btc][(reg - 4) as usize], "Ev Ib", I386),
        0xbb => e(Btc, "Ev Gv", I386),
        0xbc => e(Bsf, "Gv Ev", I386),
        0xbd => e(Bsr, "Gv Ev", I386),
        0xbe => e(Movsx, "Gv Eb", I386),
        0xbf => e(Movsx, "Gv Ew", I386),
        0xc0 => e(Xadd, "Eb Gb", I486),
        0xc1 => e(Xadd, "Ev Gv", I486),
        0xc3 if memory && !p.operand && p.rep.is_none() => e(Movnti, "Ey Gy", Pentium4),
        0xc7 if !memory => match reg {
            6 => e(Rdrand, "Rv", IvyBridge),
            7 if p.rep.is_none() => e(Rdseed, "Rv", Broadwell),
            _ => None,
        },
        0xc7 => match reg {
            1 => e(Cmpxchg8b, "M", Pentium),
            3 => e(Xrstors, "M", Skylake),
            4 => e(Xsavec, "M", Skylake),
            5 => e(Xsaves, "M", Skylake),
            6 if p.rep == Some(0xf3) => e(Vmxon, "Mq", PentiumD),
            6 if p.operand => e(Vmclear, "Mq", PentiumD),
            6 => e(Vmptrld, "Mq", PentiumD),
            7 => e(Vmptrst, "Mq", PentiumD),
            _ => None,
        },
        0xc8..=0xcf => e(Bswap, "Zv", I486),
        _ => None,
    }
}

/// The general-register instructions of the `0F 38` and `0F 3A` maps, and of
/// VEX.
fn extended(map: u8, op: u8, prefix: P, vex: bool, reg: u8) -> Option<Entry> {
    match (vex, map, op, prefix) {
        (false, 2, 0xf0, P::No | P::P66) => e(Movbe, "Gv Mv", Haswell),
        (false, 2, 0xf1, P::No | P::P66) => e(Movbe, "Mv Gv", Haswell),
        (false, 2, 0xf0, P::F2) => e(Crc32, "Gy Eb", Nehalem),
        (false, 2, 0xf1, P::F2) => e(Crc32, "Gy Ev", Nehalem),
        (false, 2, 0xf6, P::P66) => e(Adcx, "Gy Ey", Broadwell),
        (false, 2, 0xf6, P::F3) => e(Adox, "Gy Ey", Broadwell),
        (false, 2, 0x80, P::P66) => e(Invept, "Gy Mdq", Nehalem),
        (false, 2, 0x81, P::P66) => e(Invvpid, "Gy Mdq", Nehalem),
        (false, 2, 0x82, P::P66) => e(Invpcid, "Gy Mdq", Haswell),
        (true, 2, 0xf2, P::No) => e(Andn, "Gy By Ey", Haswell),
        (true, 2, 0xf3, P::No) => match reg {
            1 => e(Blsr, "By Ey", Haswell),
            2 => e(Blsmsk, "By Ey", Haswell),
            3 => e(Blsi, "By Ey", Haswell),
            _ => None,
        },
        (true, 2, 0xf5, P::No) => e(Bzhi, "Gy Ey By", Haswell),
        (true, 2, 0xf5, P::F3) => e(Pext, "Gy By Ey", Haswell),
        (true, 2, 0xf5, P::F2) => e(Pdep, "Gy By Ey", Haswell),
        (true, 2, 0xf6, P::F2) => e(Mulx, "Gy By Ey", Haswell),
        (true, 2, 0xf7, P::No) => e(Bextr, "Gy Ey By", Haswell),
        (true, 2, 0xf7, P::P66) => e(Shlx, "Gy Ey By", Haswell),
        (true, 2, 0xf7, P::F3) => e(Sarx, "Gy Ey By", Haswell),
        (true, 2, 0xf7, P::F2) => e(Shrx, "Gy Ey By", Haswell),
        (true, 3, 0xf0, P::F2) => e(Rorx, "Gy Ey Ib", Haswell),
        _ => None,
    }
}

/// The fields of a VEX prefix not folded into the legacy ones.
#[derive(Clone, Copy)]
struct Vex {
    map: u8,
    wide: bool,
    long: bool,
    vvvv: u8,
    prefix: P,
}

struct ModRm {
    mode: u8,
    reg: u8,
    rm: u8,
    /// Set when the operand is in memory.
    mem: Option<Mem>,
    rip_relative: bool,
}

fn modrm(b: &mut Bytes, p: &Prefixes, addr_size: u8, long: bool, vsib: bool) -> Option<ModRm> {
    let byte = b.u8()?;
    let (mode, reg, rm) = (byte >> 6, byte >> 3 & 7, byte & 7);
    let mut out = ModRm { mode, reg, rm, mem: None, rip_relative: false };
    if mode == 3 {
        return Some(out);
    }
    let mut m = Mem { base: None, index: None, scale: 1, disp: 0, seg: DS, width: 0, vector: 0 };
    let disp_bits;
    if addr_size == 16 {
        // bx=3, bp=5, si=6, di=7.
        let (base, index) = [(3, 6), (3, 7), (5, 6), (5, 7), (6, 8), (7, 8), (5, 8), (3, 8)][rm as usize];
        m.base = Some(base);
        m.index = (index < 8).then_some(index);
        disp_bits = match mode {
            0 if rm == 6 => {
                m.base = None;
                16
            }
            0 => 0,
            1 => 8,
            _ => 16,
        };
    } else {
        let mut base = rm | p.rex_bit(0);
        let mut no_base = false;
        if rm == 4 {
            let sib = b.u8()?;
            let index = (sib >> 3 & 7) | p.rex_bit(1);
            // Index 100 means none, but R12 can be an index.
            m.index = (index != 4 || vsib).then_some(index);
            m.scale = 1 << (sib >> 6);
            base = (sib & 7) | p.rex_bit(0);
            no_base = mode == 0 && sib & 7 == 5;
        } else if rm == 5 && mode == 0 {
            no_base = true;
            out.rip_relative = long;
        }
        m.base = (!no_base).then_some(base);
        disp_bits = match mode {
            0 if no_base => 32,
            0 => 0,
            1 => 8,
            _ => 32,
        };
    }
    if disp_bits != 0 {
        m.disp = b.signed(disp_bits)?;
    }
    if matches!(m.base, Some(4 | 5)) {
        m.seg = SS;
    }
    if let Some(s) = p.seg {
        m.seg = s;
    }
    out.mem = Some(m);
    Some(out)
}

/// Decode the instruction at `addr`. `None` if its bytes cannot be fetched.
/// Encodings the CPU `level` does not have decode as [`Op::Undefined`].
pub fn decode(level: Level, code: &dyn CodeSource, addr: u64, mode: u8) -> Option<Insn> {
    let mut b = Bytes { code, start: addr, at: addr };
    let mut insn = Insn::blank(addr, mode);
    match decode_into(level, &mut b, mode, &mut insn) {
        Some(true) => {}
        // Not an instruction of this CPU, or too long: fault on the first byte.
        Some(false) => undefine(&mut insn),
        // Too long. What was decoded of it may lack operands.
        None if b.at - b.start >= 15 => undefine(&mut insn),
        None => return None,
    }
    insn.len = (b.at - addr) as u8;
    Some(insn)
}

fn undefine(insn: &mut Insn) {
    let opcode = insn.opcode;
    *insn = Insn::blank(insn.addr, insn.mode);
    insn.opcode = opcode;
}

/// `Some(false)` for an undefined encoding.
fn decode_into(level: Level, b: &mut Bytes, mode: u8, insn: &mut Insn) -> Option<bool> {
    let long = mode == MODE_64;
    if long && level < PentiumD {
        b.u8()?;
        return Some(false);
    }
    let mut p = Prefixes::default();
    let opcode = loop {
        let byte = b.u8()?;
        match byte {
            0x26 => p.seg = Some(ES),
            0x2e => p.seg = Some(CS),
            0x36 => p.seg = Some(SS),
            0x3e => p.seg = Some(DS),
            0x64 if level >= I386 => p.seg = Some(FS),
            0x65 if level >= I386 => p.seg = Some(GS),
            0x66 if level >= I386 => p.operand = true,
            0x67 if level >= I386 => p.address = true,
            0xf0 => p.lock = true,
            0xf2 | 0xf3 => p.rep = Some(byte),
            0x40..=0x4f if long => {
                p.rex = Some(byte);
                continue;
            }
            _ => break byte,
        }
        // A REX prefix only counts directly before the opcode.
        p.rex = None;
    };

    let narrow = matches!(mode, MODE_16 | MODE_REAL);
    let mut wide = p.rex.is_some_and(|r| r & 8 != 0);
    let mut op_size: u8 = if wide {
        64
    } else if narrow != p.operand {
        16
    } else {
        32
    };
    let addr_size: u8 = match mode {
        MODE_64 => {
            if p.address {
                32
            } else {
                64
            }
        }
        MODE_32 => {
            if p.address {
                16
            } else {
                32
            }
        }
        _ => {
            if p.address {
                32
            } else {
                16
            }
        }
    };

    // Segment overrides for CS, SS, DS and ES do nothing in 64-bit mode.
    if long && !matches!(p.seg, Some(FS | GS)) {
        p.seg = None;
    }
    insn.seg = p.seg;
    insn.lock = p.lock;
    insn.addr_size = addr_size;
    insn.opcode = opcode as u16;

    if (0xd8..=0xdf).contains(&opcode) {
        let operand = |b: &mut Bytes| {
            let byte = b.peek()?;
            modrm(b, &p, addr_size, long, false).map(|mut m| {
                let relative = m.rip_relative;
                if let Some(mem) = m.mem.as_mut().filter(|_| relative) {
                    mem.disp = mem.disp.wrapping_add(b.at as i64);
                    if addr_size == 32 {
                        mem.disp &= 0xffff_ffff;
                    }
                }
                (byte, m.mem)
            })
        };
        return x87::decode(level, b, operand, opcode, insn);
    }

    let escaped = opcode == 0x0f && level >= I286;
    let prefix = match (p.rep, p.operand) {
        (Some(0xf3), _) => P::F3,
        (Some(_), _) => P::F2,
        (None, true) => P::P66,
        (None, false) => P::No,
    };
    // In other modes than 64-bit, VEX is LDS or LES of a register, which do not
    // exist.
    let is_vex = matches!(opcode, 0xc4 | 0xc5)
        && level >= SandyBridge
        && mode != MODE_REAL
        && (long || b.peek()? >= 0xc0);
    let mut vex = None;
    if is_vex {
        if p.operand || p.rep.is_some() || p.lock || p.rex.is_some() {
            return Some(false);
        }
        let first = b.u8()?;
        let (map, last, inverted) = if opcode == 0xc5 {
            (1, first, first & 0x80 | 0x60)
        } else {
            (first & 0x1f, b.u8()?, first & 0xe0)
        };
        let w = opcode == 0xc4 && last & 0x80 != 0;
        if long {
            p.rex = Some(0x40 | (w as u8) << 3 | (!inverted >> 5 & 7));
            wide = w;
            op_size = if w { 64 } else { 32 };
        } else {
            op_size = 32;
        }
        let vvvv = !last >> 3 & if long { 15 } else { 7 };
        let prefix = [P::No, P::P66, P::F3, P::F2][(last & 3) as usize];
        vex = Some(Vex { map, wide: w, long: last & 4 != 0, vvvv, prefix });
        insn.vex = true;
        insn.vl = if last & 4 != 0 { 256 } else { 128 };
    }

    // The map, the opcode in it, and the entry for it.
    let (map, opcode) = match vex {
        Some(v) if matches!(v.map, 1..=3) => (v.map, b.u8()?),
        Some(_) => return Some(false),
        None if escaped => match b.u8()? {
            second @ (0x38 | 0x3a) if level >= Core2 => (if second == 0x38 { 2 } else { 3 }, b.u8()?),
            second => (1, second),
        },
        None => (0, opcode),
    };
    if map != 0 {
        insn.opcode = [0x0f00, 0x3800, 0x3a00][map as usize - 1] | opcode as u16;
    }
    let mut is_simd = false;
    let mut first_source = false;
    let entry = if map == 0 {
        if opcode == 0x0f {
            // Before the 80286 gave it a meaning, 0F popped CS.
            e(Pop, "CS", I8086)
        } else {
            let reg = if one_byte_is_group(opcode) { b.peek()? >> 3 & 7 } else { b.peek().map_or(0, |m| m >> 3 & 7) };
            match (opcode, b.peek()) {
                (0xc6, Some(0xf8)) if level >= Haswell => e(Xabort, "Ib", Haswell),
                (0xc7, Some(0xf8)) if level >= Haswell => e(Xbegin, "Jz", Haswell),
                _ => one_byte(opcode, reg, mode),
            }
        }
    } else {
        let next = b.peek();
        let key = simd::Key {
            map,
            opcode,
            modrm: next,
            prefix: vex.map_or(prefix, |v| v.prefix),
            // W picks among vector instructions in any mode, but only 64-bit
            // mode has PEXTRQ and PINSRQ.
            wide: vex.map_or(wide, |v| v.wide && (long || !(map == 3 && matches!(opcode, 0x16 | 0x22)))),
            vex: vex.map(|v| v.long),
        };
        let found = simd::lookup(&key);
        if let Some(found) = found {
            is_simd = true;
            first_source = found.first_source;
            if found.has_modrm {
                next?;
            }
            e(Op::Simd(found.simd), found.args, found.level)
        } else if let Some(entry) = extended(map, opcode, key.prefix, vex.is_some(), next.map_or(0, |m| m >> 3 & 7)) {
            // These have no 256-bit forms.
            next?;
            entry.filter_vector_length(vex)
        } else if map == 1 && vex.is_none() {
            let m = if two_byte_has_modrm(opcode) { next? } else { 0 };
            match opcode {
                0xb8 if p.rep == Some(0xf3) && level >= Nehalem => e(Popcnt, "Gv Ev", Nehalem),
                0xbc if p.rep == Some(0xf3) && level >= Haswell => e(Tzcnt, "Gv Ev", Haswell),
                0xbd if p.rep == Some(0xf3) && level >= Haswell => e(Lzcnt, "Gv Ev", Haswell),
                _ => two_byte(opcode, m, &p, mode),
            }
        } else {
            None
        }
    };
    let Some(entry) = entry else { return Some(false) };
    if !level.has(entry.level) {
        return Some(false);
    }
    insn.op = entry.op;
    insn.level = entry.level;
    // Where F2 or F3 is part of the opcode, or an MPX bound prefix, it repeats
    // nothing.
    let repeats = !is_simd
        && vex.is_none()
        && map < 2
        && !matches!(entry.op, Movnti | Popcnt | Tzcnt | Lzcnt | Rdfsbase | Rdgsbase | Wrfsbase | Wrgsbase | Vmxon)
        && !matches!(entry.op, Jcc | Jmp | Call | Ret);
    if repeats {
        insn.rep = p.rep;
    }
    let escaped = map != 0;

    // XCHG with the accumulator is NOP, unless REX.B picks R8.
    if !escaped && opcode == 0x90 {
        if p.rex_bit(0) != 0 {
            insn.op = Xchg;
        } else if p.rep == Some(0xf3) && level >= Pentium4 {
            insn.op = Pause;
            insn.rep = None;
        }
    }

    // In 64-bit mode, near branches and stack operations are 64 bits wide.
    if long {
        let branch = matches!(insn.op, Jcc | Jmp | Call | Ret | Loop | Loope | Loopne | Jcxz)
            || matches!(insn.op, Enter | Leave) && !p.operand;
        let stack = matches!(insn.op, Push | Pop | Pushf | Popf) && !p.operand;
        if branch || stack {
            op_size = 64;
        }
    }
    insn.width = op_size;
    let args = if !escaped && opcode == 0x90 && insn.op == Xchg { "Zv rAX" } else { entry.args };

    // The VEX source that SSE forms do not name goes after the destination,
    // except where the destination is the register it replaces.
    let mut specs: Vec<&str> = args.split(' ').filter(|s| !s.is_empty()).collect();
    if first_source {
        let at = if specs.first() == Some(&"U") { 0 } else { 1 };
        specs.insert(at, "H");
    }
    // An unused VEX.vvvv must be all ones.
    if vex.is_some_and(|v| v.vvvv != 0 && !specs.iter().any(|s| matches!(*s, "H" | "Hx" | "By"))) {
        return Some(false);
    }

    let needs_modrm = specs.iter().any(|a| {
        // The named segment registers are part of the opcode.
        !matches!(*a, "ES" | "CS" | "SS" | "DS" | "FS" | "GS")
            && matches!(a.as_bytes().first(), Some(b'E' | b'G' | b'R' | b'M' | b'S' | b'V' | b'U' | b'W' | b'P' | b'N' | b'Q'))
            || matches!(*a, "Cd" | "Dd" | "Td" | "By")
    });
    // Groups and hint NOPs spend a ModRM byte even without operands for it.
    let consumes_modrm = needs_modrm
        || map == 1 && vex.is_none() && !is_simd && two_byte_has_modrm(opcode)
        || map == 0 && (one_byte_is_group(opcode) || matches!(insn.op, Xabort | Xbegin));
    let vsib = specs.iter().any(|s| s.starts_with("Vsib"));
    let m = if consumes_modrm {
        // A vector index needs a SIB byte.
        if vsib && (addr_size == 16 || b.peek()? & 7 != 4) {
            return Some(false);
        }
        let mut m = modrm(b, &p, addr_size, long, vsib)?;
        // MOV to and from control registers ignores the mod bits.
        if matches!(insn.op, MovCr | MovDr | MovTr) {
            m.mem = None;
            m.mode = 3;
        }
        if matches!(insn.op, Fence | Prefetch) {
            insn.cc = m.reg;
        }
        Some(m)
    } else {
        None
    };

    let gpr = |num: u8, width: u8| {
        if width == 8 && p.rex.is_none() && (4..8).contains(&num) {
            Arg::Reg(Reg { class: RegClass::High, num: num - 4 })
        } else {
            Arg::Reg(Reg { class: RegClass::Gpr(width), num })
        }
    };
    let reg_of = |class, num| Arg::Reg(Reg { class, num });
    let y_size = if wide || long && matches!(insn.op, Vmread | Vmwrite | Invept | Invvpid | Invpcid) { 64 } else { 32 };

    let vl = insn.vl;
    let vector = |num: u8, bits: u16| reg_of(if bits == 256 { RegClass::Ymm } else { RegClass::Xmm }, num);
    for spec in specs {
        let arg = match spec {
            "b" => {
                insn.width = 8;
                continue;
            }
            "v" => continue,
            "Eb" | "Ev" | "Ew" | "Ed" | "Ey" => {
                let m = m.as_ref()?;
                let width = match spec {
                    "Eb" => 8,
                    "Ew" => 16,
                    "Ed" => 32,
                    "Ey" => y_size,
                    _ => op_size,
                };
                match m.mem {
                    Some(mem) => Arg::Mem(Mem { width: width as u16, ..mem }),
                    None => gpr(m.rm | p.rex_bit(0), width),
                }
            }
            "Gb" => gpr(m.as_ref()?.reg | p.rex_bit(2), 8),
            "Gw" => gpr(m.as_ref()?.reg | p.rex_bit(2), 16),
            "Gv" => gpr(m.as_ref()?.reg | p.rex_bit(2), op_size),
            "Gy" => gpr(m.as_ref()?.reg | p.rex_bit(2), y_size),
            "Zb" => gpr(opcode & 7 | p.rex_bit(0), 8),
            "Zv" => gpr(opcode & 7 | p.rex_bit(0), op_size),
            "Rm" => gpr(m.as_ref()?.rm | p.rex_bit(0), if long { 64 } else { 32 }),
            "Ry" => gpr(m.as_ref()?.rm | p.rex_bit(0), y_size),
            "Rv" => gpr(m.as_ref()?.rm | p.rex_bit(0), op_size),
            "By" => gpr(vex?.vvvv, y_size),
            // A register or memory narrower than the register used for it.
            "Eb32" | "Rb" | "Rw" => {
                let m = m.as_ref()?;
                let width = if spec == "Rw" { 16 } else { 8 };
                match m.mem {
                    Some(mem) => Arg::Mem(Mem { width, ..mem }),
                    None => gpr(m.rm | p.rex_bit(0), 32),
                }
            }
            "Mv" => {
                let Some(mem) = m.as_ref()?.mem else { return Some(false) };
                Arg::Mem(Mem { width: op_size as u16, ..mem })
            }
            "H" => match vex {
                Some(v) => vector(v.vvvv, vl),
                None => continue,
            },
            "Hx" => vector(vex?.vvvv, 128),
            "XMM0" => match vex {
                Some(_) => continue,
                None => vector(0, 128),
            },
            "L" => {
                let n = (b.le(1)? >> 4) as u8;
                vector(if long { n } else { n & 7 }, vl)
            }
            "Vsib" | "VsibX" => {
                let Some(mem) = m.as_ref()?.mem else { return Some(false) };
                let width = match insn.op {
                    Op::Simd(s) => match s.shape {
                        simd::Shape::Gather { element, .. } => element as u16,
                        _ => 0,
                    },
                    _ => 0,
                };
                Arg::Mem(Mem { width, vector: if spec == "VsibX" { 128 } else { vl }, ..mem })
            }
            "AL" => gpr(0, 8),
            "CL" => gpr(1, 8),
            "DX" => gpr(2, 16),
            "rAX" => gpr(0, op_size),
            "eAX" => gpr(0, op_size.min(32)),
            "ES" => reg_of(RegClass::Seg, ES),
            "CS" => reg_of(RegClass::Seg, CS),
            "SS" => reg_of(RegClass::Seg, SS),
            "DS" => reg_of(RegClass::Seg, DS),
            "FS" => reg_of(RegClass::Seg, FS),
            "GS" => reg_of(RegClass::Seg, GS),
            "Sw" => reg_of(RegClass::Seg, m.as_ref()?.reg),
            "Cd" => reg_of(RegClass::Cr, m.as_ref()?.reg | p.rex_bit(2)),
            "Dd" => reg_of(RegClass::Dr, m.as_ref()?.reg),
            "Td" => reg_of(RegClass::Tr, m.as_ref()?.reg),
            "1" => Arg::Imm(1, 8),
            "Ib" => {
                Arg::Imm(b.le(1)?, 8)
            }
            "Ibs" => Arg::Imm(b.signed(8)? as u64 & mask(op_size), op_size),
            "Iw" => Arg::Imm(b.le(2)?, 16),
            "Iz" => Arg::Imm(b.signed(op_size.min(32) as u32)? as u64 & mask(op_size), op_size),
            "Iv" => Arg::Imm(b.le(op_size as u32 / 8)?, op_size),
            "Jb" | "Jz" => {
                let bits = if spec == "Jb" { 8 } else { op_size.min(32) as u32 };
                let off = b.signed(bits)?;
                // Nothing follows a relative operand.
                let mut target = b.at.wrapping_add(off as u64);
                if !long {
                    // Outside real and 16-bit code the segment starts at zero
                    // in any flat program, so the truncation shows here.
                    target &= if op_size == 16 && !narrow { 0xffff } else { 0xffff_ffff };
                }
                Arg::Rel(target)
            }
            "Ap" => {
                let off = b.le(op_size as u32 / 8)? as u32;
                Arg::Far { sel: b.le(2)? as u16, off }
            }
            "Ob" | "Ov" => {
                let width = if spec == "Ob" { 8 } else { op_size };
                let disp = b.le(addr_size as u32 / 8)? as i64;
                let seg = p.seg.unwrap_or(DS);
                Arg::Mem(Mem { base: None, index: None, scale: 1, disp, seg, width: width as u16, vector: 0 })
            }
            "M" | "Mw" | "Md" | "Mq" | "Mdq" | "Mx" | "Mp" | "Ma" => {
                let Some(mem) = m.as_ref()?.mem else { return Some(false) };
                let width = match spec {
                    "Mw" => 16,
                    "Md" => 32,
                    "Mq" => 64,
                    "Mdq" => 128,
                    "Mx" => vl,
                    _ => 0,
                };
                Arg::Mem(Mem { width, ..mem })
            }
            "V" => vector(m.as_ref()?.reg | p.rex_bit(2), vl),
            "Vx" => vector(m.as_ref()?.reg | p.rex_bit(2), 128),
            "U" => {
                let m = m.as_ref()?;
                if m.mem.is_some() {
                    return Some(false);
                }
                vector(m.rm | p.rex_bit(0), vl)
            }
            "W" | "Wx" | "Wh" | "Wf" | "We" | "Wq" | "Wd" | "Ww" | "Wb" => {
                let m = m.as_ref()?;
                let width = match spec {
                    "W" => vl,
                    "Wx" => 128,
                    "Wh" => vl / 2,
                    "Wf" => vl / 4,
                    "We" => vl / 8,
                    "Wq" => 64,
                    "Wd" => 32,
                    "Ww" => 16,
                    _ => 8,
                };
                match m.mem {
                    Some(mem) => Arg::Mem(Mem { width, ..mem }),
                    None => vector(m.rm | p.rex_bit(0), if spec == "W" { vl } else { 128 }),
                }
            }
            "P" => reg_of(RegClass::Mm, m.as_ref()?.reg),
            "N" => {
                let m = m.as_ref()?;
                if m.mem.is_some() {
                    return Some(false);
                }
                reg_of(RegClass::Mm, m.rm)
            }
            "Q" | "Qd" => {
                let m = m.as_ref()?;
                match m.mem {
                    Some(mem) => Arg::Mem(Mem { width: if spec == "Q" { 64 } else { 32 }, ..mem }),
                    None => reg_of(RegClass::Mm, m.rm),
                }
            }
            _ => unreachable!("unknown operand specification {spec}"),
        };
        insn.push_arg(arg);
    }

    // RIP-relative addresses count from the end of the instruction.
    if m.as_ref().is_some_and(|m| m.rip_relative) {
        insn.add_to_displacement(b.at, addr_size);
    }

    if matches!(insn.op, Jcc | Setcc | Cmovcc) {
        insn.cc = opcode & 15;
    }
    if insn.lock && !lockable(insn) {
        return Some(false);
    }
    // The memory form is required, or the register form.
    if matches!(insn.op, Lea | Les | Lds | Lss | Lfs | Lgs | Bound) && m.as_ref().is_some_and(|m| m.mem.is_none()) {
        return Some(false);
    }
    // A gather's destination, indices and mask must all differ.
    if vsib {
        let number = |n: usize| match insn.arg(n) {
            Arg::Reg(r) => Some(r.num),
            Arg::Mem(m) => m.index,
            _ => None,
        };
        let (d, i, mask) = (number(0), number(1), number(2));
        if d == i || d == mask || i == mask {
            return Some(false);
        }
    }
    // CR1, CR5 to CR7 and CR9 up do not exist; CR8 is reached with REX.
    if insn.op == MovCr && insn.args().any(|a| matches!(a, Arg::Reg(Reg { class: RegClass::Cr, num: 1 | 5..=7 | 9.. }))) {
        return Some(false);
    }
    Some(true)
}

impl Entry {
    /// The general-register VEX instructions require L = 0.
    fn filter_vector_length(self, vex: Option<Vex>) -> Option<Entry> {
        (!vex.is_some_and(|v| v.long)).then_some(self)
    }
}

fn mask(bits: u8) -> u64 {
    u64::MAX >> (64 - bits)
}

fn one_byte_is_group(op: u8) -> bool {
    matches!(op, 0x80..=0x83 | 0x8c | 0x8e | 0x8f | 0xc0 | 0xc1 | 0xc6 | 0xc7 | 0xd0..=0xd3 | 0xf6 | 0xf7 | 0xfe | 0xff)
}

fn two_byte_has_modrm(op: u8) -> bool {
    matches!(
        op,
        0x00..=0x03 | 0x18..=0x26 | 0x40..=0x4f | 0x78 | 0x79 | 0x90..=0x9f | 0xa3..=0xa5 | 0xab..=0xc1 | 0xc3 | 0xc7
    )
}

/// LOCK is only allowed on read-modify-write instructions on memory.
fn lockable(i: &Insn) -> bool {
    let op = matches!(i.op, Add | Or | Adc | Sbb | And | Sub | Xor | Not | Neg | Inc | Dec | Xchg)
        || matches!(i.op, Bts | Btr | Btc | Xadd | Cmpxchg | Cmpxchg8b);
    op && matches!(i.args().next(), Some(Arg::Mem(_)))
}
