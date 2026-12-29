//! The semantics against the CPU this runs on: each instruction of
//! `cpu/instructions.asm` is executed natively and interpreted from its IR,
//! from the same random state, and the results compared.
//!
//! On an Apple Silicon Mac, Rosetta is that CPU:
//! `cargo test -p lift-x86 --test cpu --target x86_64-apple-darwin`
#![cfg(all(any(windows, target_os = "macos"), target_arch = "x86_64"))]

use lift_core::eval::{Evaluator, Host, Next};
use lift_core::{Architecture, CodeAddr, CodeSource, RegId, Ty};
use lift_x86::{State, LONG_MODE, MODE_64};
use std::process::Command;

/// Fresh pages that can be written and run.
#[cfg(windows)]
fn executable(size: usize) -> *mut u8 {
    #[link(name = "kernel32")]
    extern "system" {
        fn VirtualAlloc(address: *mut u8, size: usize, kind: u32, protect: u32) -> *mut u8;
    }
    // SAFETY: a new allocation; reserved, committed, all access.
    unsafe { VirtualAlloc(std::ptr::null_mut(), size, 0x3000, 0x40) }
}

#[cfg(target_os = "macos")]
fn executable(size: usize) -> *mut u8 {
    extern "C" {
        fn mmap(address: *mut u8, size: usize, protect: i32, flags: i32, file: i32, offset: i64) -> *mut u8;
    }
    // SAFETY: a new private anonymous mapping, all access.
    let memory = unsafe { mmap(std::ptr::null_mut(), size, 7, 0x1002, -1, 0) };
    if memory as isize == -1 { std::ptr::null_mut() } else { memory }
}

const CODE_SIZE: usize = 0x1_0000;
const CONTEXT: usize = CODE_SIZE;
const BUFFER: usize = CONTEXT + 0x1000;
const BUFFER_SIZE: usize = 0x1000;
const CONTEXT_SIZE: usize = 768 + 16 * 32;
/// Arithmetic flags and DF.
const FLAGS: u64 = 0xcd5;
const ROUNDS: usize = 600;
const ROSETTA_LACKS: &[&str] = &["adcx", "adox"];

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn integer(&mut self) -> u64 {
        match self.below(8) {
            0 => self.below(4),
            1 => u64::MAX - self.below(4),
            2 => (1 << [7, 15, 31, 63][self.below(4) as usize]) - self.below(2),
            3 => self.below(100),
            _ => self.next(),
        }
    }

    fn float32(&mut self) -> u32 {
        match self.below(8) {
            0 => [0, 0x8000_0000, 0x7f80_0000, 0xff80_0000, 0x7fc0_0001, 0x7f80_0001, 1, 0x3f00_0000]
                [self.below(8) as usize],
            1 => (self.below(200) as f32 - 100.0).to_bits(),
            2 => (self.below(2000) as f32 / 8.0 - 100.0).to_bits(),
            3 => self.next() as u32,
            _ => (f32::from_bits(self.next() as u32 >> 9 | 0x3f80_0000) * (self.below(64) as f32 - 32.0)).to_bits(),
        }
    }

    fn float64(&mut self) -> u64 {
        match self.below(8) {
            0 => [0, 1 << 63, 0x7ff0 << 48, 0xfff0 << 48, 0x7ff8 << 48 | 1, 0x7ff0 << 48 | 1, 1, 0x3fe0 << 48]
                [self.below(8) as usize],
            1 => (self.below(200) as f64 - 100.0).to_bits(),
            2 => (self.below(2000) as f64 / 8.0 - 100.0).to_bits(),
            3 => self.next(),
            _ => (f64::from_bits(self.next() >> 12 | 0x3ff0 << 48) * (self.below(64) as f64 - 32.0)).to_bits(),
        }
    }

    fn vector(&mut self) -> [u64; 2] {
        match self.below(5) {
            0 => [self.next(), self.next()],
            1 => [self.float64(), self.float64()],
            // Short strings over a small alphabet, for the comparisons.
            2 => std::array::from_fn(|_| {
                u64::from_le_bytes(std::array::from_fn(|_| [0, b'a', b'b', b'c', b'd', 0xe1, b'a', b'b'][self.below(8) as usize]))
            }),
            // Small counts and indices.
            3 => std::array::from_fn(|_| self.below(70) | self.below(70) << 32),
            _ => std::array::from_fn(|_| self.float32() as u64 | (self.float32() as u64) << 32),
        }
    }

    fn wide_vector(&mut self) -> [u64; 4] {
        let (low, high) = (self.vector(), self.vector());
        [low[0], low[1], high[0], high[1]]
    }

    /// Significand, sign and exponent of an x87 register.
    fn extended(&mut self) -> (u64, u16) {
        let sign = (self.below(2) as u16) << 15;
        match self.below(8) {
            0 => (0, sign),
            1 => (1 << 63, sign | 0x7fff),
            2 => (0xc000_0000_0000_0000 | self.below(16), sign | 0x7fff),
            3 => (1 << 63, sign | 0x3fff),
            4 => (self.next() | 1 << 63, sign | (0x3ff0 + self.below(32) as u16)),
            5 => ((self.below(1000) + 1) << 54 | 1 << 63, sign | (0x3ffc + self.below(8) as u16)),
            _ => (self.next() | 1 << 63, sign | (0x3f80 + self.below(256) as u16)),
        }
    }
}

/// What a test starts from and what it ends with.
#[derive(Clone)]
struct Machine {
    gpr: [u64; 16],
    flags: u64,
    ymm: [[u64; 4]; 16],
    /// `ST(i)` order.
    st: [(u64, u16); 8],
    status: u16,
    /// Physical registers that hold a value.
    tags: u8,
    buffer: Vec<u8>,
}

struct Guest<'a> {
    state: State,
    base: u64,
    buffer: &'a mut Vec<u8>,
}

impl Host for Guest<'_> {
    fn reg(&mut self, r: RegId) -> u64 {
        self.state.reg(r)
    }
    fn set_reg(&mut self, r: RegId, v: u64) {
        self.state.set_reg(r, v)
    }
    fn load(&mut self, addr: u64, ty: Ty) -> u64 {
        let at = addr.wrapping_sub(self.base) as usize;
        let bytes = self.buffer.get(at..at + ty.bytes() as usize).unwrap_or_else(|| panic!("load from {addr:#x}"));
        bytes.iter().rev().fold(0, |v, &b| v << 8 | b as u64)
    }
    fn store(&mut self, addr: u64, ty: Ty, v: u64) {
        let at = addr.wrapping_sub(self.base) as usize;
        let n = ty.bytes() as usize;
        let bytes = self.buffer.get_mut(at..at + n).unwrap_or_else(|| panic!("store to {addr:#x}"));
        bytes.copy_from_slice(&v.to_le_bytes()[..n]);
    }
    fn intrinsic(&mut self, name: &'static str, args: &[u64]) -> u64 {
        lift_x86::helpers::intrinsic(&mut self.state, name, args).unwrap_or_else(|| panic!("{name} in user code"))
    }
}

struct Code(u64, Vec<u8>);

impl CodeSource for Code {
    fn fetch8(&self, addr: u64) -> Option<u8> {
        self.1.get(addr.checked_sub(self.0)? as usize).copied()
    }
    fn fetch16(&self, addr: u64) -> Option<u16> {
        Some(u16::from_le_bytes([self.fetch8(addr)?, self.fetch8(addr + 1)?]))
    }
    fn fetch32(&self, addr: u64) -> Option<u32> {
        Some(self.fetch16(addr)? as u32 | (self.fetch16(addr + 2)? as u32) << 16)
    }
}

/// The trampoline and every instruction, each followed by a jump back.
fn assemble(lines: &[&str]) -> Option<(Vec<u8>, Vec<usize>)> {
    if Command::new("nasm").arg("-v").output().is_err() {
        return None;
    }
    let dir = std::env::temp_dir().join(format!("lift-x86-cpu-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut source = include_str!("cpu/trampoline.asm").to_string();
    for (n, line) in lines.iter().enumerate() {
        source.push_str(&format!("t{n}: {line}\njmp near back\n"));
    }
    source.push_str("table:\n");
    for n in 0..lines.len() {
        source.push_str(&format!("dd t{n}\n"));
    }
    let (input, output) = (dir.join("cpu.asm"), dir.join("cpu.bin"));
    std::fs::write(&input, source).unwrap();
    let out = Command::new("nasm").args(["-f", "bin", "-o"]).arg(&output).arg(&input).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let bytes = std::fs::read(&output).unwrap();
    let table = &bytes[bytes.len() - 4 * lines.len()..];
    let starts = table.chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap()) as usize).collect();
    let _ = std::fs::remove_dir_all(&dir);
    Some((bytes, starts))
}

fn random(rng: &mut Rng, line: &str, buffer_at: u64) -> Machine {
    let mut gpr: [u64; 16] = std::array::from_fn(|_| rng.integer());
    for (register, at) in [(3, 0x800), (4, 0xe00), (5, 0xa00), (6, 0x100), (7, 0x400)] {
        gpr[register] = buffer_at + at + 32 * rng.below(4);
    }
    let strings = ["movs", "stos", "lods", "scas", "cmps"].iter().any(|p| line.contains(p)) && !line.contains(',');
    if strings || line.starts_with("loop") {
        gpr[1] = rng.below(12) + line.starts_with("loop") as u64;
    }
    // Bit offsets that stay in the buffer.
    if line.starts_with("bt") && line.contains('[') {
        gpr[1] = (rng.below(2048) as i64 - 1024) as u64;
    }
    // Make some comparisons equal and some divisions possible.
    if line.starts_with("div") || line.starts_with("idiv") {
        if rng.below(4) != 0 {
            gpr[2] = if rng.below(2) == 0 { 0 } else { u64::MAX };
            if line.ends_with("bl") {
                gpr[0] = rng.below(200);
            }
        }
    }
    let mut buffer: Vec<u8> = (0..BUFFER_SIZE).map(|_| rng.next() as u8).collect();
    for at in [0x100, 0x400, 0x800] {
        for slot in 0..10 {
            let v = rng.vector();
            buffer[at + 16 * slot..][..8].copy_from_slice(&v[0].to_le_bytes());
            buffer[at + 16 * slot + 8..][..8].copy_from_slice(&v[1].to_le_bytes());
        }
    }
    if line.contains("tword [rsi]") {
        let (m, e) = rng.extended();
        let at = (gpr[6] - buffer_at) as usize;
        buffer[at..at + 8].copy_from_slice(&m.to_le_bytes());
        buffer[at + 8..at + 10].copy_from_slice(&e.to_le_bytes());
    }
    if line.starts_with("fbld") {
        let at = (gpr[6] - buffer_at) as usize;
        for b in &mut buffer[at..at + 9] {
            *b = (rng.below(10) * 16 + rng.below(10)) as u8;
        }
        buffer[at + 9] &= 0x80;
    }
    if line.starts_with("cmpxchg") && rng.below(2) == 0 {
        let at = (gpr[6] - buffer_at) as usize;
        let expected = [gpr[0], gpr[2]];
        if line.contains("8b") {
            buffer[at..at + 4].copy_from_slice(&(expected[0] as u32).to_le_bytes());
            buffer[at + 4..at + 8].copy_from_slice(&(expected[1] as u32).to_le_bytes());
        } else if line.contains("16b") {
            buffer[at..at + 8].copy_from_slice(&expected[0].to_le_bytes());
            buffer[at + 8..at + 16].copy_from_slice(&expected[1].to_le_bytes());
        } else if line.contains('[') {
            buffer[at..at + 4].copy_from_slice(&(expected[0] as u32).to_le_bytes());
        } else {
            gpr[3] = gpr[0];
        }
    }
    // Popping a random TF would trap.
    if line.starts_with("popf") {
        let at = (gpr[4] - buffer_at) as usize;
        let value = rng.next() & FLAGS | 0x202;
        buffer[at..at + 8].copy_from_slice(&value.to_le_bytes());
    }
    let mut flags = rng.next() & FLAGS;
    if !strings && !line.contains("std") {
        flags &= !0x400;
    }
    let top = rng.below(8) as u16;
    // Mostly full stacks, so that arithmetic has operands.
    let tags = if rng.below(4) == 0 { rng.next() as u8 } else { 0xff };
    let tags = if line.starts_with("fld") || line.starts_with("fild") || line.starts_with("fbld") {
        tags & rng.next() as u8
    } else {
        tags
    };
    let condition = (rng.next() as u16) & 0x4700;
    let mut st: [(u64, u16); 8] = std::array::from_fn(|_| rng.extended());
    // These are only defined near zero.
    if line.starts_with("f2xm1") || line.starts_with("fyl2xp1") {
        st[0] = (rng.next() | 1 << 63, (rng.below(2) as u16) << 15 | (0x3ff0 + rng.below(13) as u16));
    }
    // Reducing large angles needs more bits than the host's functions have.
    if ["fsin", "fcos", "fptan"].iter().any(|p| line.starts_with(p)) && st[0].1 & 0x7fff > 0x4010 {
        st[0].1 = st[0].1 & 0x8000 | 0x4000;
    }
    let mut ymm: [[u64; 4]; 16] = std::array::from_fn(|_| rng.wide_vector());
    // Gather indices that stay in the buffer.
    if line.contains("gather") {
        let quad_indices = line.contains("gatherq");
        ymm[1] = std::array::from_fn(|_| {
            let mut index = || rng.below(64) as i64 - 32;
            if quad_indices {
                index() as u64
            } else {
                index() as u32 as u64 | (index() as u64) << 32
            }
        });
    }
    Machine {
        gpr,
        flags,
        ymm,
        st,
        status: top << 11 | condition,
        tags,
        buffer,
    }
}

/// Run natively. `memory` is the allocation; the buffer lives in it.
///
/// # Safety
/// `memory` must be the allocation holding the trampoline and `target`.
unsafe fn native(memory: *mut u8, target: usize, m: &Machine) -> Machine {
    let context = std::slice::from_raw_parts_mut(memory.add(CONTEXT), CONTEXT_SIZE);
    let buffer = std::slice::from_raw_parts_mut(memory.add(BUFFER), BUFFER_SIZE);
    buffer.copy_from_slice(&m.buffer);
    context.fill(0);
    for (i, v) in m.gpr.iter().enumerate() {
        context[8 * i..][..8].copy_from_slice(&v.to_le_bytes());
    }
    context[128..136].copy_from_slice(&(m.flags | 0x202).to_le_bytes());
    let image = &mut context[256..];
    image[0..2].copy_from_slice(&0x037fu16.to_le_bytes());
    image[2..4].copy_from_slice(&m.status.to_le_bytes());
    image[4] = m.tags;
    image[24..28].copy_from_slice(&0x1f80u32.to_le_bytes());
    for (i, (sig, exp)) in m.st.iter().enumerate() {
        image[32 + 16 * i..][..8].copy_from_slice(&sig.to_le_bytes());
        image[40 + 16 * i..][..2].copy_from_slice(&exp.to_le_bytes());
    }
    for (i, q) in m.ymm.iter().flatten().enumerate() {
        context[768 + 8 * i..][..8].copy_from_slice(&q.to_le_bytes());
    }
    let run: extern "win64" fn(*mut u8, *const u8) = std::mem::transmute(memory);
    run(memory.add(CONTEXT), memory.add(target));
    let context = std::slice::from_raw_parts(memory.add(CONTEXT), CONTEXT_SIZE);
    let word = |at: usize| u64::from_le_bytes(context[at..at + 8].try_into().unwrap());
    let image = 256;
    Machine {
        gpr: std::array::from_fn(|i| word(8 * i)),
        flags: word(128) & FLAGS,
        ymm: std::array::from_fn(|i| std::array::from_fn(|q| word(768 + 32 * i + 8 * q))),
        st: std::array::from_fn(|i| (word(image + 32 + 16 * i), word(image + 40 + 16 * i) as u16)),
        status: word(image + 2) as u16,
        tags: context[image + 4],
        buffer: buffer.to_vec(),
    }
}

/// Interpret the instruction at `at`. `None` if it traps.
fn interpret(code: &Code, at: u64, buffer_at: u64, m: &Machine) -> Option<Machine> {
    let mut state = State { gpr: m.gpr, mode: MODE_64, rip: at, ..State::default() };
    // User code runs with interrupts enabled.
    state.set_eflags(m.flags as u32 | 0x202);
    state.ymm = m.ymm;
    state.fpu.status = m.status;
    state.fpu.empty = !m.tags;
    let top = (m.status >> 11 & 7) as usize;
    for i in 0..8 {
        state.fpu.regs[(top + i) % 8] = m.st[i];
    }
    let mut buffer = m.buffer.clone();
    let lifted = LONG_MODE.lift(code, CodeAddr::new(at, MODE_64)).expect("mapped");
    let mut guest = Guest { state, base: buffer_at, buffer: &mut buffer };
    let mut evaluator = Evaluator::default();
    for _ in 0..1000 {
        match evaluator.step(&lifted, &mut guest) {
            Next::Goto { addr, .. } if addr == at => continue,
            Next::Goto { .. } => break,
            Next::Syscall { .. } => return None,
        }
    }
    let state = guest.state;
    let top = state.fpu.top() as usize;
    Some(Machine {
        gpr: state.gpr,
        flags: state.eflags() as u64 & FLAGS,
        ymm: state.ymm,
        st: std::array::from_fn(|i| state.fpu.regs[(top + i) % 8]),
        status: state.fpu.status,
        tags: !state.fpu.empty,
        buffer,
    })
}

/// The flags the manual leaves undefined.
fn undefined_flags(line: &str, before: &Machine) -> u64 {
    const CF: u64 = 1;
    const PF: u64 = 4;
    const AF: u64 = 0x10;
    const ZF: u64 = 0x40;
    const SF: u64 = 0x80;
    const OF: u64 = 0x800;
    let mnemonic = line.split(' ').next().unwrap();
    let operand = line.rsplit(',').next().unwrap().trim();
    let count = match operand {
        "cl" => before.gpr[1] as u8,
        n => n.parse().unwrap_or(1),
    };
    let wide = line.contains("rax") || line.contains("rdx") || line.contains("r9");
    let count = count & if wide { 63 } else { 31 };
    let narrow = [" al", " bl", " ax", " bx"].iter().any(|r| line.contains(r));
    match mnemonic {
        "and" | "or" | "xor" | "test" => AF,
        "mul" | "imul" => SF | ZF | AF | PF,
        "div" | "idiv" => CF | OF | SF | ZF | AF | PF,
        "bsf" | "bsr" => CF | OF | SF | AF | PF,
        "bt" | "bts" | "btr" | "btc" => OF | SF | AF | PF,
        "tzcnt" | "lzcnt" => OF | SF | AF | PF,
        "andn" | "blsr" | "blsi" | "blsmsk" | "bzhi" => AF | PF,
        "bextr" => SF | AF | PF,
        "rol" | "ror" | "rcl" | "rcr" if count != 1 => OF,
        "shl" | "shr" | "sar" | "shld" | "shrd" if count != 0 => {
            let mut mask = AF;
            if count != 1 {
                mask |= OF;
            }
            if narrow {
                mask |= CF;
            }
            mask
        }
        _ => 0,
    }
}

fn close(a: (u64, u16), b: (u64, u16)) -> bool {
    // Exponent and fraction as one number, so that neighbours in different
    // binades are near too.
    let linear = |v: (u64, u16)| (v.1 as u128) << 63 | (v.0 & (u64::MAX >> 1)) as u128;
    linear(a).abs_diff(linear(b)) <= 1 << 34
}

/// The differences that matter, described.
fn compare(line: &str, before: &Machine, real: &Machine, ours: &Machine) -> Vec<String> {
    const NAMES: [&str; 16] =
        ["rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15"];
    let mut out = Vec::new();
    for i in 0..16 {
        if real.gpr[i] != ours.gpr[i] {
            out.push(format!("{} {:#x} != {:#x} (was {:#x})", NAMES[i], ours.gpr[i], real.gpr[i], before.gpr[i]));
        }
    }
    let mask = !undefined_flags(line, before);
    if real.flags & mask != ours.flags & mask {
        out.push(format!("flags {:#x} != {:#x} (was {:#x})", ours.flags & mask, real.flags & mask, before.flags));
    }
    for i in 0..16 {
        if real.ymm[i] != ours.ymm[i] {
            out.push(format!("ymm{i} {:x?} != {:x?} (was {:x?})", ours.ymm[i], real.ymm[i], before.ymm[i]));
        }
    }
    // Transcendental functions are only approximately those of the CPU.
    let approximate =
        ["f2xm1", "fyl2x", "fptan", "fpatan", "fsin", "fcos"].iter().any(|p| line.starts_with(p));
    for i in 0..8 {
        let same = real.st[i] == ours.st[i] || approximate && close(real.st[i], ours.st[i]);
        // Rosetta has one NaN of its own, and forgets what an emptied
        // register held.
        let nan = |v: (u64, u16)| v.1 & 0x7fff == 0x7fff && v.0 << 1 != 0;
        let empty = real.tags & ours.tags & 1 << ((real.status >> 11) as usize + i) % 8 == 0;
        let same = same || cfg!(target_os = "macos") && (empty || nan(real.st[i]) && nan(ours.st[i]));
        // Empty registers hold nothing anyone can see, but MMX does.
        if !same {
            out.push(format!("st{i} {:x?} != {:x?} (was {:x?})", ours.st[i], real.st[i], before.st[i]));
        }
    }
    // TOP and the condition codes; C1 only reports rounding and overflow.
    let status = if approximate { 0x7800 } else { 0x7d00 };
    let compares = line.starts_with('f');
    if compares && real.status & status != ours.status & status {
        out.push(format!("status {:#x} != {:#x} (was {:#x})", ours.status, real.status, before.status));
    }
    if real.tags != ours.tags {
        out.push(format!("tags {:#x} != {:#x} (was {:#x})", ours.tags, real.tags, before.tags));
    }
    // Saved images include state that is not modeled.
    if !line.starts_with("fn") && !line.starts_with("fxsave") && !line.starts_with("xsave") || line.starts_with("fnstsw") {
        if let Some(at) = (0..BUFFER_SIZE).find(|&i| real.buffer[i] != ours.buffer[i]) {
            let end = (at + 10).min(BUFFER_SIZE);
            out.push(format!("memory at {at:#x}: {:02x?} != {:02x?}", &ours.buffer[at..end], &real.buffer[at..end]));
        }
    }
    out
}

#[test]
fn instructions_match_the_cpu() {
    let lines: Vec<&str> =
        include_str!("cpu/instructions.asm").lines().filter(|l| !l.is_empty() && !l.starts_with(';')).collect();
    let Some((bytes, starts)) = assemble(&lines) else {
        eprintln!("nasm not found, skipping");
        return;
    };
    assert!(bytes.len() <= CODE_SIZE);
    let memory = executable(BUFFER + BUFFER_SIZE);
    assert!(!memory.is_null());
    // SAFETY: the allocation is larger than the code.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), memory, bytes.len()) };
    let buffer_at = memory as u64 + BUFFER as u64;
    let code = Code(memory as u64, bytes);
    let only = std::env::var("LIFT_X86_ONLY").ok();
    let mut failures = Vec::new();
    for (n, line) in lines.iter().enumerate() {
        if only.as_ref().is_some_and(|o| !line.starts_with(o.as_str())) {
            continue;
        }
        // What Rosetta does not have traps there.
        // Nor does it keep MMX registers where the x87 ones are saved.
        let mmx = *line == "emms" || line.split([' ', ',', '[']).any(|w| w.len() == 3 && w.starts_with("mm"));
        if cfg!(target_os = "macos") && (mmx || ROSETTA_LACKS.contains(&line.split(' ').next().unwrap())) {
            continue;
        }
        if std::env::var_os("LIFT_X86_TRACE").is_some() {
            eprintln!("{line}");
        }
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15 ^ (n as u64 + 1) << 20);
        let mut compared = 0;
        for _ in 0..ROUNDS {
            let before = random(&mut rng, line, buffer_at);
            let at = memory as u64 + starts[n] as u64;
            let Some(ours) = interpret(&code, at, buffer_at, &before) else { continue };
            // SAFETY: the interpreter ran the instruction without a trap, and
            // its memory operands stayed within the buffer.
            let real = unsafe { native(memory, starts[n], &before) };
            compared += 1;
            let differences = compare(line, &before, &real, &ours);
            if !differences.is_empty() {
                failures.push(format!("{line}: {}", differences.join("; ")));
                break;
            }
        }
        // An instruction that always traps was probably not decoded.
        if compared == 0 {
            failures.push(format!("{line}: never ran"));
        }
    }
    assert!(failures.is_empty(), "{} instructions differ:\n{}", failures.len(), failures.join("\n"));
}
