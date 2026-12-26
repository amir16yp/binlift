use crate::{decode, lift::lift, MipsState};
use lift_core::eval::{Evaluator, Host, Next};
use lift_core::*;

struct Cpu {
    s: MipsState,
    mem: [u8; 16],
}

impl Host for Cpu {
    fn reg(&mut self, r: RegId) -> u64 {
        self.s.reg(r)
    }
    fn set_reg(&mut self, r: RegId, v: u64) {
        self.s.set_reg(r, v)
    }
    fn load(&mut self, a: u64, ty: Ty) -> u64 {
        let a = a as usize;
        self.mem[a..a + ty.bytes() as usize].iter().rev().fold(0, |v, &b| v << 8 | b as u64)
    }
    fn store(&mut self, a: u64, ty: Ty, v: u64) {
        for n in 0..ty.bytes() as usize {
            self.mem[a as usize + n] = (v >> (8 * n)) as u8;
        }
    }
    fn intrinsic(&mut self, name: &'static str, _: &[u64]) -> u64 {
        panic!("{name}")
    }
}

/// `$t0` = 8, `$t1` = 9, `$t2` = 10.
fn run(word: u32, slot: u32, set: &[(usize, u32)]) -> (Cpu, Next) {
    let mut cpu = Cpu { s: MipsState::default(), mem: std::array::from_fn(|n| n as u8 + 0x10) };
    for &(r, v) in set {
        cpu.s.r[r] = v;
    }
    let l = lift(CodeAddr::new(0x1000, 0), decode(word), Some(decode(slot)));
    let next = Evaluator::default().step(&l, &mut cpu);
    (cpu, next)
}

const fn r_type(rs: u32, rt: u32, rd: u32, funct: u32) -> u32 {
    rs << 21 | rt << 16 | rd << 11 | funct
}
const fn i_type(op: u32, rs: u32, rt: u32, imm: u16) -> u32 {
    op << 26 | rs << 21 | rt << 16 | imm as u32
}
fn goto(addr: u64) -> Next {
    Next::Goto { addr, mode: 0 }
}

#[test]
fn the_delay_slot_runs_after_the_branch_reads() {
    // beq $t0, $zero, +4 ; addiu $t0, $t0, 1
    let (beq, add) = (i_type(4, 8, 0, 4), i_type(9, 8, 8, 1));
    let (cpu, next) = run(beq, add, &[]);
    assert_eq!((cpu.s.r[8], next), (1, goto(0x1014)));
    let (cpu, next) = run(beq, add, &[(8, 5)]);
    assert_eq!((cpu.s.r[8], next), (6, goto(0x1008)));
    // jr $t0 ; addiu $t0, $t0, 1
    let (cpu, next) = run(r_type(8, 0, 0, 8), add, &[(8, 0x2000)]);
    assert_eq!((cpu.s.r[8], next), (0x2001, goto(0x2000)));
    // jal 0x40 ; addu $t1, $ra, $zero
    let (cpu, next) = run(3 << 26 | 0x10, r_type(31, 0, 9, 33), &[]);
    assert_eq!((cpu.s.r[31], cpu.s.r[9], next), (0x1008, 0x1008, goto(0x40)));
}

#[test]
fn unaligned_words() {
    // lwr $t0, 1($zero) ; lwl $t0, 4($zero) reads the word at 1.
    let lwr = i_type(38, 0, 8, 1);
    let lwl = i_type(34, 0, 8, 4);
    let (cpu, _) = run(lwr, 0, &[(8, 0xaabb_ccdd)]);
    assert_eq!(cpu.s.r[8], 0xaa13_1211);
    let (cpu, _) = run(lwl, 0, &[(8, cpu.s.r[8])]);
    assert_eq!(cpu.s.r[8], 0x1413_1211);
    // swr $t0, 1($zero) and swl $t0, 4($zero) write it.
    let value = [(8, 0x0403_0201)];
    assert_eq!(run(i_type(46, 0, 8, 1), 0, &value).0.mem[..5], [0x10, 1, 2, 3, 0x14]);
    assert_eq!(run(i_type(42, 0, 8, 4), 0, &value).0.mem[3..8], [0x13, 4, 0x15, 0x16, 0x17]);
}

#[test]
fn multiplication_and_division() {
    let hi_lo = |funct, a, b| {
        let cpu = run(r_type(8, 9, 0, funct), 0, &[(8, a), (9, b)]).0;
        (cpu.s.hi, cpu.s.lo)
    };
    assert_eq!(hi_lo(24, -3i32 as u32, 5), (u32::MAX, -15i32 as u32));
    assert_eq!(hi_lo(25, u32::MAX, 2), (1, u32::MAX - 1));
    assert_eq!(hi_lo(26, -7i32 as u32, 2), (-1i32 as u32, -3i32 as u32));
    assert_eq!(hi_lo(26, 7, 0), (7, u32::MAX));
    assert_eq!(hi_lo(26, -7i32 as u32, 0), (-7i32 as u32, 1));
    assert_eq!(hi_lo(26, 0x8000_0000, u32::MAX), (0, 0x8000_0000));
    assert_eq!(hi_lo(27, 7, 0), (7, u32::MAX));
}
