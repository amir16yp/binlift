use crate::{asm::assemble, State, HALT, Z80};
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
    /// What was written to ports.
    out: Vec<(u8, u8)>,
}

impl Host for Cpu {
    fn reg(&mut self, r: RegId) -> u64 {
        self.state.reg(r)
    }
    fn set_reg(&mut self, r: RegId, v: u64) {
        self.state.set_reg(r, v)
    }
    fn load(&mut self, a: u64, _: Ty) -> u64 {
        match a >> 16 {
            0 => self.memory.0[a as usize] as u64,
            // A port reads as its number.
            _ => a & 0xff,
        }
    }
    fn store(&mut self, a: u64, _: Ty, v: u64) {
        match a >> 16 {
            0 => self.memory.0[a as usize] = v as u8,
            _ => self.out.push((a as u8, v as u8)),
        }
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
    let state = State { sp: 0xfff0, ..State::default() };
    let mut cpu = Cpu { state, memory: Memory(rom), cycles: 0, out: vec![] };
    setup(&mut cpu.state);
    let mut eval = Evaluator::default();
    let mut pc = 0;
    for _ in 0..10_000 {
        let insn = Z80.lift(&cpu.memory, CodeAddr::new(pc, 0)).unwrap();
        match eval.step(&insn, &mut cpu) {
            Next::Goto { addr, .. } => pc = addr,
            Next::Syscall { name: HALT, .. } => return cpu,
            Next::Syscall { name, .. } => panic!("{name}"),
        }
    }
    panic!("does not halt");
}

/// What the hardware does with the documented flags, worked out the long way.
fn reference(op: &str, a: u8, b: u8, carry: u8) -> (u8, u8) {
    let c = if matches!(op, "adc a," | "sbc a,") { carry as i32 } else { 0 };
    let (ua, ub) = (a as i32, b as i32);
    let (sa, sb) = (a as i8 as i32, b as i8 as i32);
    let even = |r: u8| r.count_ones() % 2 == 0;
    let (r, h, p, n, full) = match op {
        "add a," | "adc a," => {
            (ua + ub + c, (ua & 15) + (ub & 15) + c > 15, !(-128..128).contains(&(sa + sb + c)), 0, ua + ub + c > 255)
        }
        "sub " | "sbc a," | "cp " => {
            (ua - ub - c, (ua & 15) - (ub & 15) - c < 0, !(-128..128).contains(&(sa - sb - c)), 1, ua - ub - c < 0)
        }
        "and " => (ua & ub, true, even(a & b), 0, false),
        "xor " => (ua ^ ub, false, even(a ^ b), 0, false),
        _ => (ua | ub, false, even(a | b), 0, false),
    };
    let r = r as u8;
    let f = (r & 0x80) | ((r == 0) as u8) << 6 | (h as u8) << 4 | (p as u8) << 2 | n << 1 | full as u8;
    (if op == "cp " { a } else { r }, f)
}

#[test]
fn arithmetic_matches_the_reference() {
    let values = [0, 1, 0x0f, 0x10, 0x55, 0x7f, 0x80, 0x81, 0xaa, 0xf0, 0xff];
    for op in ["add a,", "adc a,", "sub ", "sbc a,", "and ", "xor ", "or ", "cp "] {
        let program = format!("{op}b\nhalt");
        for a in values {
            for b in values {
                for carry in [0, 1] {
                    let s = run(&program, |s| (s.a, s.b, s.cf) = (a, b, carry)).state;
                    assert_eq!((s.a, s.f() & !0x28), reference(op, a, b, carry), "{op} {a} {b} {carry}");
                }
            }
        }
    }
}

#[test]
fn decimal_arithmetic() {
    let bcd = |n: u32| ((n / 10) << 4 | n % 10) as u8;
    for a in 0..100 {
        for b in 0..100 {
            let s = run("add a,b\ndaa\nhalt", |s| (s.a, s.b) = (bcd(a), bcd(b))).state;
            assert_eq!((s.a, s.cf), (bcd((a + b) % 100), (a + b > 99) as u8), "{a} + {b}");
            let s = run("sub b\ndaa\nhalt", |s| (s.a, s.b) = (bcd(a), bcd(b))).state;
            assert_eq!((s.a, s.cf), (bcd((100 + a - b) % 100), (a < b) as u8), "{a} - {b}");
        }
    }
}

#[test]
fn words_stack_and_exchanges() {
    let c = run(
        "ld hl,$7fff
         ld bc,1
         or a
         adc hl,bc
         push af
         ld de,$1234
         ex de,hl
         push de
         ex (sp),hl
         pop de
         exx
         ld hl,$abcd
         exx
         halt",
        |_| {},
    );
    let s = &c.state;
    assert_eq!((s.d, s.e, s.h, s.l), (0x12, 0x34, 0x80, 0x00), "after the exchanges");
    assert_eq!((s.h2, s.l2), (0xab, 0xcd));
    // Sign, half carry and overflow.
    assert_eq!(c.memory.0[0xffee] & !0x28, 0x80 | 0x10 | 0x04);
}

#[test]
fn index_registers() {
    let c = run(
        "ld ix,$c000
         ld (ix+2),$40
         inc (ix+2)
         ld h,(ix+2)
         sll (ix+2)
         ld a,h
         ld ixl,a
         ld iy,$c010
         ld (iy-1),h
         set 0,(iy-1),b
         halt",
        |_| {},
    );
    let s = &c.state;
    assert_eq!((s.h, s.ixh, s.ixl, s.b), (0x41, 0xc0, 0x41, 0x41));
    assert_eq!((c.memory.0[0xc002], c.memory.0[0xc00f]), (0x83, 0x41));
}

#[test]
fn block_instructions_and_ports() {
    let c = run(
        "ld hl,data
         ld de,$c000
         ld bc,4
         ldir
         ld hl,$c000
         ld bc,$04be
         otir
         ld hl,$c000
         ld bc,4
         ld a,3
         cpir
         in a,($dc)
         halt
         data: db 1,2,3,4",
        |_| {},
    );
    assert_eq!(c.memory.0[0xc000..0xc004], [1, 2, 3, 4]);
    assert_eq!(c.out, [(0xbe, 1), (0xbe, 2), (0xbe, 3), (0xbe, 4)]);
    let s = &c.state;
    assert_eq!((s.h, s.l, s.b, s.c, s.zf, s.pf, s.a), (0xc0, 3, 0, 1, 1, 1, 0xdc));
}

#[test]
fn timing_and_jumps() {
    // 7, then three times 4 and 13 or 8, then 10, 17, 11, 4.
    let c = run("ld b,3\nagain: nop\ndjnz again\nld hl,0\ncall there\nhalt\nthere: ret z\nret", |_| {});
    assert_eq!(c.cycles, 7 + 3 * 4 + 2 * 13 + 8 + 10 + 17 + 5 + 10 + 4);
    let c = run("ld ix,$c000\nld a,(ix+1)\nld (ix+1),a\nhalt", |_| {});
    assert_eq!(c.cycles, 14 + 19 + 19 + 4);
}

#[test]
fn disassembly_reassembles() {
    let code = assemble("ld (ix-3),$12\nset 1,(iy+4),c\njr 0\nld a,($c000)\nout ($bf),a\nhalt").unwrap().0;
    let mut at = 0;
    let memory = Memory(code);
    for want in ["ld (ix-3),$12", "set 1,(iy+4),c", "jr $0000", "ld a,($c000)", "out ($bf),a", "halt"] {
        assert_eq!(Z80.disassemble(&memory, CodeAddr::new(at, 0)), want);
        at += Z80.lift(&memory, CodeAddr::new(at, 0)).unwrap().size as u64;
    }
}
