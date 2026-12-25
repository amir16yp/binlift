//! Decoded instructions and their Intel syntax.

use crate::Level;
use std::fmt;

macro_rules! ops {
    ($($v:ident = $n:literal,)*) => {
        /// Every operation outside the SIMD and x87 sets, which are described
        /// by [`Simd`] and by their encoding.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Op { $($v,)* Simd(&'static crate::simd::Simd), }
        impl Op {
            pub fn name(self) -> &'static str {
                match self { $(Op::$v => $n,)* Op::Simd(s) => s.name, }
            }
        }
    };
}

ops! {
    Add = "add", Or = "or", Adc = "adc", Sbb = "sbb", And = "and", Sub = "sub", Xor = "xor", Cmp = "cmp",
    Rol = "rol", Ror = "ror", Rcl = "rcl", Rcr = "rcr", Shl = "shl", Shr = "shr", Sar = "sar",
    Test = "test", Not = "not", Neg = "neg", Mul = "mul", Imul = "imul", Div = "div", Idiv = "idiv",
    Inc = "inc", Dec = "dec", Mov = "mov", Xchg = "xchg", Lea = "lea", Movzx = "movzx", Movsx = "movsx",
    Movsxd = "movsxd", Push = "push", Pop = "pop", Pusha = "pusha", Popa = "popa", Pushf = "pushf",
    Popf = "popf", Sahf = "sahf", Lahf = "lahf", Cbw = "cbw", Cwd = "cwd",
    Daa = "daa", Das = "das", Aaa = "aaa", Aas = "aas", Aam = "aam", Aad = "aad", Salc = "salc",
    Xlat = "xlatb", Movs = "movs", Cmps = "cmps", Stos = "stos", Lods = "lods", Scas = "scas",
    Ins = "ins", Outs = "outs", In = "in", Out = "out",
    Jcc = "j", Jmp = "jmp", Call = "call", Ret = "ret", JmpFar = "ljmp", CallFar = "lcall", RetFar = "retf",
    Loop = "loop", Loope = "loope", Loopne = "loopne", Jcxz = "jcxz",
    Int = "int", Int3 = "int3", Int1 = "int1", Into = "into", Iret = "iret", Hlt = "hlt", Wait = "wait",
    Cmc = "cmc", Clc = "clc", Stc = "stc", Cli = "cli", Sti = "sti", Cld = "cld", Std = "std",
    Les = "les", Lds = "lds", Lss = "lss", Lfs = "lfs", Lgs = "lgs",
    Nop = "nop", Pause = "pause",
    Enter = "enter", Leave = "leave", Bound = "bound",
    Arpl = "arpl", Sldt = "sldt", Str = "str", Lldt = "lldt", Ltr = "ltr", Verr = "verr", Verw = "verw",
    Sgdt = "sgdt", Sidt = "sidt", Lgdt = "lgdt", Lidt = "lidt", Smsw = "smsw", Lmsw = "lmsw",
    Invlpg = "invlpg", Lar = "lar", Lsl = "lsl", Clts = "clts",
    MovCr = "mov", MovDr = "mov", MovTr = "mov",
    Setcc = "set", Cmovcc = "cmov", Bt = "bt", Bts = "bts", Btr = "btr", Btc = "btc",
    Bsf = "bsf", Bsr = "bsr", Shld = "shld", Shrd = "shrd",
    Bswap = "bswap", Xadd = "xadd", Cmpxchg = "cmpxchg", Cpuid = "cpuid", Invd = "invd", Wbinvd = "wbinvd",
    Cmpxchg8b = "cmpxchg8b", Rdtsc = "rdtsc", Rdmsr = "rdmsr", Wrmsr = "wrmsr", Rsm = "rsm",
    Rdpmc = "rdpmc", Ud2 = "ud2", Sysenter = "sysenter", Sysexit = "sysexit",
    Syscall = "syscall", Sysret = "sysret", Swapgs = "swapgs",
    Fxsave = "fxsave", Fxrstor = "fxrstor", Ldmxcsr = "ldmxcsr", Stmxcsr = "stmxcsr", Emms = "emms",
    Prefetch = "prefetch", Fence = "fence", Clflush = "clflush", Movnti = "movnti",
    Monitor = "monitor", Mwait = "mwait",
    Vmcall = "vmcall", Vmlaunch = "vmlaunch", Vmresume = "vmresume", Vmxoff = "vmxoff",
    Vmread = "vmread", Vmwrite = "vmwrite", Vmptrld = "vmptrld", Vmptrst = "vmptrst",
    Vmclear = "vmclear", Vmxon = "vmxon",
    Popcnt = "popcnt", Tzcnt = "tzcnt", Lzcnt = "lzcnt", Movbe = "movbe", Crc32 = "crc32",
    Adcx = "adcx", Adox = "adox", Andn = "andn", Bextr = "bextr", Blsi = "blsi",
    Blsmsk = "blsmsk", Blsr = "blsr", Bzhi = "bzhi", Mulx = "mulx", Pdep = "pdep", Pext = "pext",
    Rorx = "rorx", Sarx = "sarx", Shlx = "shlx", Shrx = "shrx",
    Rdrand = "rdrand", Rdseed = "rdseed", Rdfsbase = "rdfsbase", Rdgsbase = "rdgsbase",
    Wrfsbase = "wrfsbase", Wrgsbase = "wrgsbase",
    Xsave = "xsave", Xrstor = "xrstor", Xsaveopt = "xsaveopt", Xsavec = "xsavec",
    Xsaves = "xsaves", Xrstors = "xrstors", Xgetbv = "xgetbv", Xsetbv = "xsetbv",
    Rdtscp = "rdtscp", Clac = "clac", Stac = "stac", Clflushopt = "clflushopt",
    Xbegin = "xbegin", Xabort = "xabort", Xend = "xend", Xtest = "xtest",
    Encls = "encls", Enclu = "enclu", Getsec = "getsec", Vmfunc = "vmfunc",
    Invept = "invept", Invvpid = "invvpid", Invpcid = "invpcid",
    X87 = "x87",
    Undefined = "(bad)",
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RegClass {
    /// General-purpose register of 8, 16, 32 or 64 bits.
    Gpr(u8),
    /// AH, CH, DH, BH.
    High,
    Seg,
    Cr,
    Dr,
    Tr,
    Mm,
    Xmm,
    Ymm,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reg {
    pub class: RegClass,
    pub num: u8,
}

pub const ES: u8 = 0;
pub const CS: u8 = 1;
pub const SS: u8 = 2;
pub const DS: u8 = 3;
pub const FS: u8 = 4;
pub const GS: u8 = 5;

const GPR8: [&str; 16] =
    ["al", "cl", "dl", "bl", "spl", "bpl", "sil", "dil", "r8b", "r9b", "r10b", "r11b", "r12b", "r13b", "r14b", "r15b"];
const GPR16: [&str; 16] =
    ["ax", "cx", "dx", "bx", "sp", "bp", "si", "di", "r8w", "r9w", "r10w", "r11w", "r12w", "r13w", "r14w", "r15w"];
const GPR32: [&str; 16] = [
    "eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi", "r8d", "r9d", "r10d", "r11d", "r12d", "r13d", "r14d",
    "r15d",
];
pub const GPR64: [&str; 16] =
    ["rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15"];
const SEG: [&str; 8] = ["es", "cs", "ss", "ds", "fs", "gs", "?", "?"];

impl fmt::Display for Reg {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let n = self.num as usize;
        match self.class {
            RegClass::Gpr(8) => f.write_str(GPR8[n]),
            RegClass::Gpr(16) => f.write_str(GPR16[n]),
            RegClass::Gpr(32) => f.write_str(GPR32[n]),
            RegClass::Gpr(_) => f.write_str(GPR64[n]),
            RegClass::High => f.write_str(["ah", "ch", "dh", "bh"][n]),
            RegClass::Seg => f.write_str(SEG[n]),
            RegClass::Cr => write!(f, "cr{n}"),
            RegClass::Dr => write!(f, "dr{n}"),
            RegClass::Tr => write!(f, "tr{n}"),
            RegClass::Mm => write!(f, "mm{n}"),
            RegClass::Xmm => write!(f, "xmm{n}"),
            RegClass::Ymm => write!(f, "ymm{n}"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mem {
    pub base: Option<u8>,
    pub index: Option<u8>,
    pub scale: u8,
    /// Sign-extended. For RIP-relative operands, the absolute address.
    pub disp: i64,
    /// The segment in effect, after any override.
    pub seg: u8,
    /// Operand size in bits; 0 if the instruction implies another layout.
    pub width: u16,
    /// The index is a vector register of this many bits, as gathers have.
    pub vector: u16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arg {
    Reg(Reg),
    Mem(Mem),
    /// Already extended to the width it is used at.
    Imm(u64, u8),
    /// Linear address of a relative branch target.
    Rel(u64),
    Far {
        sel: u16,
        off: u32,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Insn {
    /// Linear address.
    pub addr: u64,
    pub len: u8,
    pub mode: u8,
    pub op: Op,
    args: [Option<Arg>; 4],
    /// Operand size of the operation: 8, 16, 32 or 64.
    pub width: u8,
    /// Address size: 16, 32 or 64.
    pub addr_size: u8,
    /// Segment override prefix.
    pub seg: Option<u8>,
    pub lock: bool,
    /// `0xf2` or `0xf3`, if not part of the opcode.
    pub rep: Option<u8>,
    /// Condition of `Jcc`, `SETcc` and `CMOVcc`; which form for `Fence`
    /// and `Prefetch`.
    pub cc: u8,
    /// The opcode byte, with `0x0f00` for the two-byte map. For x87, the
    /// escape byte and ModRM.
    pub opcode: u16,
    pub level: Level,
    /// Encoded with a VEX prefix.
    pub vex: bool,
    /// Vector length of a VEX instruction: 128 or 256.
    pub vl: u16,
}

pub const CONDITIONS: [&str; 16] =
    ["o", "no", "b", "ae", "e", "ne", "be", "a", "s", "ns", "p", "np", "l", "ge", "le", "g"];

impl Insn {
    pub(crate) fn blank(addr: u64, mode: u8) -> Insn {
        Insn {
            addr,
            len: 1,
            mode,
            op: Op::Undefined,
            args: [None; 4],
            width: 32,
            addr_size: 32,
            seg: None,
            lock: false,
            rep: None,
            cc: 0,
            opcode: 0,
            level: Level::I8086,
            vex: false,
            vl: 128,
        }
    }

    pub(crate) fn push_arg(&mut self, a: Arg) {
        let slot = self.args.iter_mut().find(|a| a.is_none()).expect("at most four operands");
        *slot = Some(a);
    }

    /// Resolve a RIP-relative displacement against the end of the instruction.
    pub(crate) fn add_to_displacement(&mut self, end: u64, addr_size: u8) {
        for a in self.args.iter_mut().flatten() {
            if let Arg::Mem(m) = a {
                m.disp = m.disp.wrapping_add(end as i64);
                if addr_size == 32 {
                    m.disp &= 0xffff_ffff;
                }
            }
        }
    }

    pub fn args(&self) -> impl Iterator<Item = Arg> + '_ {
        self.args.iter().flatten().copied()
    }

    /// Operand `n`; the instruction must have it.
    pub fn arg(&self, n: usize) -> Arg {
        self.args[n].unwrap_or_else(|| panic!("{} has no operand {n}", self.op.name()))
    }

    pub fn has_arg(&self, n: usize) -> bool {
        self.args.get(n).is_some_and(|a| a.is_some())
    }

    pub fn next(&self) -> u64 {
        self.addr.wrapping_add(self.len as u64)
    }

    fn mnemonic(&self) -> String {
        let suffix = |w: u8| match w {
            8 => "b",
            16 => "w",
            32 => "d",
            _ => "q",
        };
        match self.op {
            Op::Jcc | Op::Setcc | Op::Cmovcc => format!("{}{}", self.op.name(), CONDITIONS[self.cc as usize]),
            Op::Movs | Op::Cmps | Op::Stos | Op::Lods | Op::Scas | Op::Ins | Op::Outs => {
                format!("{}{}", self.op.name(), suffix(self.width))
            }
            // The VEX form of an SSE instruction.
            Op::Simd(s) if self.vex && !s.name.starts_with('v') => {
                let wide = s.name == "movd" && self.args().any(|a| matches!(a, Arg::Reg(r) if r.class == RegClass::Gpr(64)));
                format!("v{}", if wide { "movq" } else { s.name })
            }
            Op::Prefetch if self.opcode == 0x0f0d => ["prefetch", "prefetchw"][self.cc as usize & 1].into(),
            // The opcode's ModRM `reg` field tells them apart.
            Op::Fence => ["lfence", "mfence", "sfence"][match self.cc {
                5 => 0,
                6 => 1,
                _ => 2,
            }]
            .into(),
            // With REX.W it moves a quadword, and is written so.
            Op::Simd(s) if s.name == "movd" && self.args().any(|a| matches!(a, Arg::Reg(r) if r.class == RegClass::Gpr(64))) => {
                "movq".into()
            }
            Op::Prefetch if self.opcode == 0x0f18 => {
                ["prefetchnta", "prefetcht0", "prefetcht1", "prefetcht2"][self.cc as usize & 3].into()
            }
            Op::RetFar if self.width == 64 => "retfq".into(),
            Op::Cbw => ["cbw", "cwde", "cdqe"][(self.width / 32) as usize].into(),
            Op::Cwd => ["cwd", "cdq", "cqo"][(self.width / 32) as usize].into(),
            Op::Pushf | Op::Popf | Op::Iret if self.width != 16 => format!("{}{}", self.op.name(), suffix(self.width)),
            Op::Pusha | Op::Popa if self.width != 16 => format!("{}d", self.op.name()),
            Op::Jcxz => ["jcxz", "jecxz", "jrcxz"][(self.addr_size / 32) as usize].into(),
            Op::Cmpxchg8b if self.width == 64 => "cmpxchg16b".into(),
            _ => self.op.name().into(),
        }
    }
}

impl Mem {
    fn write(&self, f: &mut fmt::Formatter, addr_size: u8) -> fmt::Result {
        let name = |num| Reg { class: RegClass::Gpr(addr_size), num };
        let size = match self.width {
            8 => "byte ptr ",
            16 => "word ptr ",
            32 => "dword ptr ",
            64 => "qword ptr ",
            80 => "tbyte ptr ",
            128 => "xmmword ptr ",
            256 => "ymmword ptr ",
            _ => "",
        };
        write!(f, "{size}{}:[", SEG[self.seg as usize])?;
        let mut any = false;
        if let Some(b) = self.base {
            write!(f, "{}", name(b))?;
            any = true;
        }
        if let Some(i) = self.index {
            let register = match self.vector {
                0 => name(i),
                128 => Reg { class: RegClass::Xmm, num: i },
                _ => Reg { class: RegClass::Ymm, num: i },
            };
            write!(f, "{}{register}*{}", if any { "+" } else { "" }, self.scale)?;
            any = true;
        }
        if !any {
            write!(f, "{:#x}", self.disp)?;
        } else if self.disp < 0 {
            write!(f, "-{:#x}", self.disp.unsigned_abs())?;
        } else if self.disp != 0 {
            write!(f, "+{:#x}", self.disp)?;
        }
        f.write_str("]")
    }
}

impl fmt::Display for Insn {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.lock {
            f.write_str("lock ")?;
        }
        if let Some(r) = self.rep {
            let conditional = matches!(self.op, Op::Cmps | Op::Scas);
            f.write_str(match (r, conditional) {
                (0xf2, _) => "repne ",
                (_, true) => "repe ",
                _ => "rep ",
            })?;
        }
        if self.op == Op::X87 {
            let memory = self.args().next().and_then(|a| match a {
                Arg::Mem(m) => Some(m),
                _ => None,
            });
            return crate::x87::disassemble(f, self.opcode, memory.map(|m| Operand(m, self.addr_size)));
        }
        f.write_str(&self.mnemonic())?;
        for (n, a) in self.args().enumerate() {
            f.write_str(if n == 0 { " " } else { ", " })?;
            match a {
                Arg::Reg(r) => write!(f, "{r}")?,
                Arg::Mem(m) => m.write(f, self.addr_size)?,
                Arg::Imm(v, _) => {
                    // A push of other than the usual size has to say so.
                    if self.op == Op::Push && self.width == 16 && self.mode != crate::MODE_16 && self.mode != crate::MODE_REAL
                    {
                        f.write_str("word ")?;
                    }
                    write!(f, "{v:#x}")?
                }
                Arg::Rel(t) => write!(f, "{t:#x}")?,
                Arg::Far { sel, off } => write!(f, "{sel:#x}:{off:#x}")?,
            }
        }
        Ok(())
    }
}

/// A memory operand with the address size its registers are named by.
pub(crate) struct Operand(pub Mem, pub u8);

impl fmt::Display for Operand {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.0.write(f, self.1)
    }
}
