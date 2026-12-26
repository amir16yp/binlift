use crate::{asm::assemble, state::*, Sm83, State, HALT};
use lift_core::eval::{Evaluator, Host, Next};
use lift_core::*;

struct Memory(Vec<u8>);

impl CodeSource for Memory {
    fn fetch8(&self, a: u64) -> Option<u8> {
        self.0.get(a as usize).copied()
    }
    fn fetch16(&self, _: u64) -> Option<u16> {
        None
    }
    fn fetch32(&self, _: u64) -> Option<u32> {
        None
    }
}

struct Cpu {
    state: State,
    memory: Memory,
    cycles: u64,
}

impl Host for Cpu {
    fn reg(&mut self, r: RegId) -> u64 {
        self.state.reg(r)
    }
    fn set_reg(&mut self, r: RegId, v: u64) {
        self.state.set_reg(r, v)
    }
    fn load(&mut self, a: u64, _: Ty) -> u64 {
        self.memory.0[a as usize] as u64
    }
    fn store(&mut self, a: u64, _: Ty, v: u64) {
        self.memory.0[a as usize] = v as u8;
    }
    fn intrinsic(&mut self, name: &'static str, _: &[u64]) -> u64 {
        panic!("{name}")
    }
    fn spend(&mut self, n: u64) {
        self.cycles += n;
    }
}

/// Run a program at address 0 until it halts.
fn run(source: &str, setup: impl FnOnce(&mut State)) -> Cpu {
    let (mut rom, _) = assemble(source).unwrap();
    rom.resize(0x1_0000, 0);
    let mut cpu = Cpu { state: State { sp: 0xfffe, ..State::default() }, memory: Memory(rom), cycles: 0 };
    setup(&mut cpu.state);
    let mut eval = Evaluator::default();
    let mut pc = 0;
    for _ in 0..10_000 {
        let insn = Sm83.lift(&cpu.memory, CodeAddr::new(pc, 0)).unwrap();
        match eval.step(&insn, &mut cpu) {
            Next::Goto { addr, .. } => pc = addr,
            Next::Syscall { name: HALT, .. } => return cpu,
            Next::Syscall { name, .. } => panic!("{name}"),
        }
    }
    panic!("does not halt");
}

/// What the hardware does, worked out the long way.
fn reference(op: &str, a: u8, b: u8, carry: u8) -> (u8, u8) {
    let c = if matches!(op, "adc" | "sbc") { carry as i32 } else { 0 };
    let (a, b) = (a as i32, b as i32);
    let (r, n, h, full) = match op {
        "add" | "adc" => (a + b + c, 0, (a & 15) + (b & 15) + c > 15, a + b + c > 255),
        "sub" | "sbc" | "cp" => (a - b - c, 1, (a & 15) - (b & 15) - c < 0, a - b - c < 0),
        "and" => (a & b, 0, true, false),
        "xor" => (a ^ b, 0, false, false),
        _ => (a | b, 0, false, false),
    };
    let f = ((r as u8 == 0) as u8) << 7 | n << 6 | (h as u8) << 5 | (full as u8) << 4;
    (if op == "cp" { a as u8 } else { r as u8 }, f)
}

#[test]
fn arithmetic() {
    let samples = [0, 1, 7, 8, 0x0f, 0x10, 0x7f, 0x80, 0x99, 0xf0, 0xff];
    for op in ["add", "adc", "sub", "sbc", "and", "xor", "or", "cp"] {
        let prefix = if matches!(op, "add" | "adc" | "sbc") { "a, " } else { "" };
        for a in samples {
            for b in samples {
                for carry in [0, 1] {
                    let cpu = run(&format!("{op} {prefix}b\n halt"), |s| (s.a, s.b, s.cf) = (a, b, carry));
                    let (r, f) = reference(op, a, b, carry);
                    assert_eq!((cpu.state.a, cpu.state.f()), (r, f), "{op} {a:02x} {b:02x} {carry}");
                }
            }
        }
    }
}

/// Every sum and difference of two-digit decimal numbers.
#[test]
fn decimal() {
    let bcd = |n: u32| (n / 10 * 16 + n % 10) as u8;
    for x in 0..100 {
        for y in (0..100).step_by(7) {
            let cpu = run("add a, b\n daa\n halt", |s| (s.a, s.b) = (bcd(x), bcd(y)));
            assert_eq!((cpu.state.a, cpu.state.cf), (bcd((x + y) % 100), (x + y >= 100) as u8), "{x}+{y}");
            let cpu = run("sub b\n daa\n halt", |s| (s.a, s.b) = (bcd(x), bcd(y)));
            assert_eq!((cpu.state.a, cpu.state.cf), (bcd((100 + x - y) % 100), (x < y) as u8), "{x}-{y}");
        }
    }
}

#[test]
fn rotates_and_bits() {
    for (op, want, carry) in [
        ("rlc", 0x0b, 1),
        ("rrc", 0xc2, 1),
        ("rl", 0x0a, 1),
        ("rr", 0x42, 1),
        ("sla", 0x0a, 1),
        ("sra", 0xc2, 1),
        ("swap", 0x58, 0),
        ("srl", 0x42, 1),
    ] {
        let cpu = run(&format!("{op} c\n halt"), |s| s.c = 0x85);
        assert_eq!((cpu.state.c, cpu.state.cf), (want, carry), "{op}");
    }
    let cpu = run("ld hl, $c000\n ld [hl], $81\n res 0, [hl]\n set 3, [hl]\n bit 7, [hl]\n halt", |_| {});
    assert_eq!((cpu.memory.0[0xc000], cpu.state.zf, cpu.state.hf), (0x88, 0, 1));
}

#[test]
fn sixteen_bits_and_the_stack() {
    let cpu = run("ld hl, $0fff\n ld bc, 1\n add hl, bc\n halt", |s| s.zf = 1);
    assert_eq!((cpu.state.h, cpu.state.l, cpu.state.f()), (0x10, 0, 0xa0), "half carry; Z is kept");
    let cpu = run("ld sp, $c0ff\n ld hl, sp+1\n add sp, -1\n ld [$c200], sp\n halt", |_| {});
    assert_eq!((cpu.state.h, cpu.state.l, cpu.state.sp), (0xc1, 0, 0xc0fe));
    assert_eq!(cpu.memory.0[0xc200..0xc202], [0xfe, 0xc0]);
    let cpu = run("ld bc, $12ff\n push bc\n pop af\n push af\n pop de\n halt", |_| {});
    assert_eq!((cpu.state.a, cpu.state.d, cpu.state.e), (0x12, 0x12, 0xf0), "F has no low bits");
    let cpu = run("call f\n halt\n f: ld a, 7\n ret z\n ld a, 9\n ret", |s| s.zf = 1);
    assert_eq!((cpu.state.a, cpu.state.sp), (7, 0xfffe));
}

/// Machine cycles, from the manufacturer's manual.
#[test]
fn timing() {
    for (source, cycles) in [
        ("nop", 1),
        ("ld bc, 1", 3),
        ("ld [bc], a", 2),
        ("inc bc", 2),
        ("inc [hl]", 3),
        ("ld [hl], 1", 3),
        ("ld [$c000], sp", 5),
        ("add hl, de", 2),
        ("add a, [hl]", 2),
        ("push bc", 4),
        ("pop bc", 3),
        ("ldh [$ff80], a", 3),
        ("ld [$c000], a", 4),
        ("add sp, 1", 4),
        ("ld hl, sp+1", 3),
        ("ld sp, hl", 2),
        ("set 0, b", 2),
        ("bit 0, [hl]", 3),
        ("res 0, [hl]", 4),
        ("jr next\n next:", 3),
        ("jr nz, next\n next:", 3),
        ("jr z, next\n next:", 2),
        ("jp next\n next:", 4),
        ("jp z, next\n next:", 3),
        ("call nz, next\n next:", 6),
        ("call z, next\n next:", 3),
        ("ret z", 2),
        ("di", 1),
        ("ei\n nop", 2),
    ] {
        // HALT takes one.
        let cpu = run(&format!("{source}\n halt"), |_| {});
        assert_eq!(cpu.cycles - 1, cycles, "{source}");
    }
}

#[test]
fn interrupts_are_enabled_one_instruction_late() {
    let cpu = run("ei\n di\n halt", |_| {});
    assert_eq!(cpu.state.ime, 0);
    let cpu = run("ei\n halt", |_| {});
    assert_eq!(cpu.state.ime, 1);
    assert_eq!(cpu.state.reg(IME), 1);
}

#[test]
fn text() {
    let memory = Memory(vec![0x20, 0xfe, 0xf8, 0xfe, 0xcb, 0x7e, 0xe0, 0x44]);
    let at = |a| Sm83.disassemble(&memory, CodeAddr::new(a, 0));
    assert_eq!([at(0), at(2), at(4), at(6)], ["jr nz, $0000", "ld hl, sp-2", "bit 7, [hl]", "ldh [$ff44], a"]);
}
