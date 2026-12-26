//! Expected results are those of the 68000 Programmer's Reference Manual.

use crate::asm::assemble;
use crate::decode::decode;
use crate::{state::State, CPU, TRAP};
use lift_core::eval::{Evaluator, Host, Next};
use lift_core::{Architecture, CodeAddr, CodeSource, RegId, Ty};

const CODE: u32 = 0x200;

struct Memory(Vec<u8>);

impl CodeSource for Memory {
    fn fetch16(&self, a: u64) -> Option<u16> {
        let b = self.0.get(a as usize..a as usize + 2)?;
        Some(u16::from_be_bytes([b[0], b[1]]))
    }
    fn fetch32(&self, a: u64) -> Option<u32> {
        Some((self.fetch16(a)? as u32) << 16 | self.fetch16(a + 2)? as u32)
    }
}

struct Machine {
    cpu: State,
    memory: Memory,
}

impl Host for Machine {
    fn reg(&mut self, r: RegId) -> u64 {
        self.cpu.reg(r)
    }
    fn set_reg(&mut self, r: RegId, v: u64) {
        self.cpu.set_reg(r, v)
    }
    fn load(&mut self, a: u64, ty: Ty) -> u64 {
        (0..ty.bytes() as u64).fold(0, |v, n| v << 8 | self.memory.0[(a + n) as usize & 0xffff] as u64)
    }
    fn store(&mut self, a: u64, ty: Ty, v: u64) {
        let n = ty.bytes() as u64;
        for k in 0..n {
            self.memory.0[(a + k) as usize & 0xffff] = (v >> (8 * (n - 1 - k))) as u8;
        }
    }
    fn intrinsic(&mut self, name: &'static str, a: &[u64]) -> u64 {
        assert_eq!(name, crate::BCD);
        crate::bcd(a[0] as u32, a[1] as u32, a[2] as u32) as u64
    }
}

/// Run until an exception, whose vector is returned; 0 for the end of the source.
fn run(source: &str) -> (Machine, u64) {
    let (at, bytes) = assemble(&format!(".org $200\n{source}\n trap #0")).unwrap();
    assert_eq!(at, CODE);
    let mut memory = vec![0; 0x1_0000];
    memory[at as usize..at as usize + bytes.len()].copy_from_slice(&bytes);
    let mut m = Machine { cpu: State { pc: CODE, s: 1, mask: 7, ..State::default() }, memory: Memory(memory) };
    m.cpu.a[7] = 0x8000;
    let mut eval = Evaluator::default();
    for _ in 0..10_000 {
        let i = CPU.lift(&m.memory, CodeAddr::new(m.cpu.pc as u64, 0)).unwrap();
        match eval.step(&i, &mut m) {
            Next::Goto { addr, .. } => m.cpu.pc = addr as u32,
                        Next::Syscall { name, arg, .. } => {
                assert_eq!(name, TRAP);
                return (m, if arg == 32 { 0 } else { arg });
            }
        }
    }
    panic!("did not stop");
}

/// The flags as `XNZVC`.
fn flags(m: &Machine) -> String {
    let c = &m.cpu;
    [('x', c.x), ('n', c.n), ('z', c.z), ('v', c.v), ('c', c.c)].iter().filter(|f| f.1 != 0).map(|f| f.0).collect()
}

#[test]
fn moves_and_sizes() {
    let (m, _) = run("move.l #$11223344,d0\n move.b #$80,d0\n move.l d0,d1\n move.w #1,d1\n moveq #-2,d2\n\
                      movea.w #$8000,a0\n lea $1000,a1\n move.l d0,(a1)+\n move.w (a1),d3\n move.b -(a1),d4\n\
                      move.l -4(a1),d5\n swap d1\n ext.w d6\n move.b d0,-(sp)");
    assert_eq!(m.cpu.d[0], 0x1122_3380);
    assert_eq!((m.cpu.d[1], m.cpu.d[2]), (0x0001_1122, 0xffff_fffe));
    assert_eq!((m.cpu.a[0], m.cpu.a[1]), (0xffff_8000, 0x1003));
    assert_eq!(m.cpu.d[4], 0x80);
    assert_eq!(m.memory.0[0x1000..0x1004], [0x11, 0x22, 0x33, 0x80]);
    // A byte on the stack keeps it even.
    assert_eq!(m.cpu.a[7], 0x7ffe);
}

#[test]
fn arithmetic_flags() {
    for (code, d0, expected) in [
        ("move.b #$7f,d0\n add.b #1,d0", 0x80, "nv"),
        ("move.b #$ff,d0\n add.b #1,d0", 0, "xzc"),
        ("move.b #0,d0\n sub.b #1,d0", 0xff, "xnc"),
        ("move.w #$8000,d0\n subq.w #1,d0", 0x7fff, "v"),
        ("move.l #5,d0\n cmp.l #6,d0", 5, "nc"),
        ("move.l #1,d0\n neg.l d0", 0xffff_ffff, "xnc"),
        ("move.w #$f0f,d0\n and.w #$f0,d0", 0, "z"),
        ("move.w #$f0f,d0\n eori.w #$ffff,d0", 0xf0f0, "n"),
        ("moveq #0,d0\n not.b d0", 0xff, "n"),
    ] {
        let (m, _) = run(code);
        assert_eq!((m.cpu.d[0], flags(&m).as_str()), (d0, expected), "{code}");
    }
}

#[test]
fn extended_and_decimal() {
    // A 64-bit addition: Z only stays set if both halves are zero.
    let (m, _) = run("move.l #$ffffffff,d0\n moveq #0,d1\n moveq #1,d2\n moveq #0,d3\n add.l d2,d0\n addx.l d3,d1");
    assert_eq!((m.cpu.d[1], m.cpu.d[0], m.cpu.z), (1, 0, 0));
    let (m, _) = run("move.b #$49,d0\n move.b #$58,d1\n andi #0,ccr\n abcd d1,d0");
    assert_eq!((m.cpu.d[0], flags(&m).contains('c')), (0x07, true));
    let (m, _) = run("move.b #$42,d0\n move.b #$13,d1\n andi #0,ccr\n sbcd d1,d0");
    assert_eq!(m.cpu.d[0], 0x29);
}

#[test]
fn shifts_and_rotates() {
    for (code, d0, expected) in [
        ("move.b #$81,d0\n lsl.b #1,d0", 0x02, "xc"),
        ("move.b #$81,d0\n asl.b #1,d0", 0x02, "xvc"),
        ("move.b #$c0,d0\n asl.b #1,d0", 0x80, "xnc"),
        ("move.b #$81,d0\n asr.b #1,d0", 0xc0, "xnc"),
        ("move.w #1,d0\n lsr.w #1,d0", 0, "xzc"),
        ("move.l #$80000001,d0\n moveq #32,d1\n lsl.l d1,d0", 0, "xzc"),
        ("move.l #$80000000,d0\n moveq #63,d1\n asr.l d1,d0", 0xffff_ffff, "xnc"),
        ("move.b #$81,d0\n rol.b #1,d0", 0x03, "c"),
        ("move.b #1,d0\n ror.b #1,d0", 0x80, "nc"),
        ("move.w #$8000,d0\n andi #0,ccr\n roxl.w #1,d0", 0, "xzc"),
        ("move.w #0,d0\n ori #$10,ccr\n roxr.w #1,d0", 0x8000, "n"),
        ("move.w #5,d0\n ori #$10,ccr\n moveq #0,d1\n lsl.w d1,d0", 5, "x"),
        ("move.l #3,d0\n andi #0,ccr\n moveq #33,d1\n roxl.l d1,d0", 3, ""),
    ] {
        let (m, _) = run(code);
        assert_eq!((m.cpu.d[0], flags(&m).as_str()), (d0, expected), "{code}");
    }
}

#[test]
fn multiply_and_divide() {
    let (m, _) = run("move.l #$1234fffe,d0\n muls.w #3,d0");
    assert_eq!(m.cpu.d[0], 0xffff_fffa);
    let (m, _) = run("move.l #$fffe,d0\n mulu.w #3,d0");
    assert_eq!(m.cpu.d[0], 0x2_fffa);
    let (m, _) = run("move.l #100007,d0\n divu.w #10,d0");
    assert_eq!(m.cpu.d[0], 0x0007_2710);
    let (m, _) = run("move.l #-7,d0\n divs.w #2,d0");
    assert_eq!(m.cpu.d[0], 0xffff_fffd);
    // Too large a quotient leaves the register.
    let (m, _) = run("move.l #$100000,d0\n divu.w #1,d0");
    assert_eq!((m.cpu.d[0], m.cpu.v), (0x10_0000, 1));
    let (m, _) = run("move.l #$80000000,d0\n divs.w #-1,d0");
    assert_eq!((m.cpu.d[0], m.cpu.v), (0x8000_0000, 1));
    let (m, vector) = run("moveq #9,d0\n divu.w #0,d0");
    assert_eq!((m.cpu.d[0], vector), (9, 5));
}

#[test]
fn branches_calls_and_stacks() {
    let (m, _) = run("moveq #0,d0\n moveq #4,d1\nloop: addq.w #2,d0\n dbra d1,loop\n bsr sub\n jsr sub(pc)\n\
                      bra.w over\nsub: addq.l #1,d2\n rts\nover: link a6,#-8\n move.l a6,a3\n unlk a6\n\
                      cmp.w #10,d0\n seq d3\n sne d4");
    assert_eq!((m.cpu.d[0], m.cpu.d[1], m.cpu.d[2]), (10, 0xffff, 2));
    assert_eq!((m.cpu.d[3], m.cpu.d[4]), (0xff, 0));
    assert_eq!((m.cpu.a[7], m.cpu.a[3]), (0x8000, 0x7ffc));
    let (m, _) = run("moveq #2,d0\n add.w d0,d0\n jmp table(pc,d0.w)\ntable: bra.w no\n bra.w yes\n\
                      no: moveq #1,d1\n bra.w end\nyes: moveq #2,d1\nend:");
    assert_eq!(m.cpu.d[1], 2);
}

#[test]
fn register_lists() {
    let (m, _) = run("moveq #1,d0\n moveq #2,d1\n movea.l #3,a0\n movem.l d0-d1/a0,-(sp)\n moveq #0,d0\n\
                      moveq #0,d1\n movem.l (sp)+,d2-d3/a1\n movem.w d0-d3,$1000\n movem.w $1004,d5/d6");
    assert_eq!((m.cpu.d[2], m.cpu.d[3], m.cpu.a[1], m.cpu.a[7]), (1, 2, 3, 0x8000));
    assert_eq!((m.cpu.d[5], m.cpu.d[6]), (1, 2));
}

#[test]
fn bits_and_peripheral_bytes() {
    let (m, _) = run("move.l #$80000000,d0\n btst #31,d0\n sne d1\n bclr #31,d0\n move.b #1,$1000\n\
                      moveq #9,d2\n bset d2,$1000\n bchg #0,$1000\n move.l #$11223344,d3\n lea $1100,a0\n\
                      movep.l d3,0(a0)\n movep.w 2(a0),d4");
    assert_eq!((m.cpu.d[0], m.cpu.d[1]), (0, 0xff));
    assert_eq!(m.memory.0[0x1000], 2);
    assert_eq!(m.memory.0[0x1100..0x1108], [0x11, 0, 0x22, 0, 0x33, 0, 0x44, 0]);
    assert_eq!(m.cpu.d[4], 0x2233);
}

#[test]
fn status_and_exceptions() {
    // Leaving supervisor mode swaps the stacks.
    let (m, vector) = run("movea.l #$7000,a0\n move a0,usp\n move #0,sr\n trap #3");
    assert_eq!((m.cpu.a[7], m.cpu.other_sp, m.cpu.s, vector), (0x7000, 0x8000, 0, 35));
    let (m, _) = run("pea done(pc)\n move.w #$2015,-(sp)\n rte\ndone:");
    assert_eq!((m.cpu.sr(), m.cpu.a[7]), (0x2015, 0x8000));
    assert_eq!(run("moveq #-1,d0\n chk.w #5,d0").1, 6);
    assert_eq!(run("dc.w $a123").1, 10);
    assert_eq!(run("dc.w $4afc").1, 4);
}

/// Whatever the assembler produces decodes to what was written.
#[test]
fn assembles_what_it_disassembles() {
    let lines = [
        "or.b d1,d2", "and.w (a0),d3", "sub.l d4,(a5)+", "add.w #$12,d0", "eor.b d0,-(a1)", "cmp.l $10(a2),d1",
        "move.w $4(a0,d1.w),$ff0000", "movea.l ($8000).w,a3", "adda.w d0,sp", "suba.l #$8,a1", "cmpa.w a0,a1",
        "addx.b d0,d1", "subx.l -(a0),-(a1)", "abcd d0,d1", "nbcd d0", "btst #$3,d0", "bset d1,(a0)",
        "movep.w d0,$2(a1)", "negx.b d0", "clr.l -(sp)", "neg.w d5", "not.l d6", "tst.b (a0)", "tas d0",
        "move sr,d0", "move d0,ccr", "move #$2700,sr", "ori #$1,ccr", "andi #$f8ff,sr", "swap d3", "ext.l d2",
        "exg d0,a1", "pea (a0)", "lea $2(a0),a1", "movem.l d0/d1/a6,-(sp)", "movem.w (sp)+,d2/a0",
        "mulu.w d0,d1", "divs.w #$a,d2", "chk.w d0,d1", "lsl.w #$8,d0", "asr.l d1,d2", "roxl.w (a0)",
        "st d0", "sle (a0)", "rts", "rtr", "rte", "link a6,#-$4", "unlk a6", "move a0,usp", "move usp,a1",
        "trap #15", "trapv", "reset", "nop",
    ];
    for line in lines {
        let (_, bytes) = assemble(&format!(".org $200\n {line}")).unwrap_or_else(|e| panic!("{line}: {e}"));
        let memory = Memory([vec![0; 0x200], bytes.clone()].concat());
        let i = decode(&memory, CODE).unwrap();
        assert_eq!((i.text(), i.len as usize), (line.to_string(), bytes.len()), "{line}");
    }
}

/// Every word decodes to something that can be lifted, and what is no
/// instruction is said to be so.
#[test]
fn all_words_lift() {
    for op in 0..=0xffffu16 {
        let mut memory = vec![0; 16];
        memory[..2].copy_from_slice(&op.to_be_bytes());
        let memory = Memory(memory);
        let i = CPU.lift(&memory, CodeAddr::new(0, 0)).unwrap();
        assert!(i.size >= 2 && i.size <= 10, "{op:04x}");
    }
}

#[test]
fn finds_unchecked_jump_tables() {
    let (at, bytes) = assemble(
        ".org $200
         offsets:  move.w t(pc,d0.w),d1
         j1:       jmp t(pc,d1.w)
         t:        dc.w a-t, b-t
         a:        rts
         b:        rts
         j2:       jmp u(pc,d0.w)
         u:        bra c
                   bra d
         c:        rts
         d:        rts
         j3:       movea.l v(pc,d0.w),a1
                   jsr (a1)
         v:        dc.l e, f
         e:        rts
         f:        rts",
    )
    .unwrap();
    let mut memory = vec![0; at as usize];
    memory.extend(bytes);
    memory.extend([0x4e, 0x75, 0, 0, 0, 0]);
    let memory = Memory(memory);
    let found: Vec<Vec<u64>> = (at..memory.0.len() as u32)
        .step_by(2)
        .map(|a| CPU.table_targets(&memory, CodeAddr::new(a as u64, 0)))
        .filter(|t| !t.is_empty())
        .collect();
    assert_eq!(found.iter().map(Vec::len).collect::<Vec<_>>(), [2, 2, 2], "{found:x?}");
}
