//! Instructions run through the evaluator, against what the CPU documents.

use crate::asm::assemble;
use crate::state::*;
use crate::{CPU, STP};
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

struct Machine {
    cpu: State,
    mem: Memory,
}

impl Host for Machine {
    fn reg(&mut self, r: RegId) -> u64 {
        self.cpu.reg(r)
    }
    fn set_reg(&mut self, r: RegId, v: u64) {
        self.cpu.set_reg(r, v)
    }
    fn spend(&mut self, clocks: u64) {
        self.cpu.budget -= clocks as i32;
    }
    fn load(&mut self, a: u64, _: Ty) -> u64 {
        self.cpu.budget -= DATA;
        self.mem.0[a as usize] as u64
    }
    fn store(&mut self, a: u64, _: Ty, v: u64) {
        self.cpu.budget -= DATA;
        self.mem.0[a as usize] = v as u8;
    }
    fn intrinsic(&mut self, _: &'static str, a: &[u64]) -> u64 {
        crate::decimal(a[0] as u32, a[1] as u32, a[2] as u32) as u64
    }
}

/// Clocks of an access to memory, of fetching a byte and of an idle cycle, as
/// far apart as it takes to tell them apart.
const DATA: i32 = 1_0000;
const FETCH: u32 = 100;

/// Run from `$8000` in native mode until `stp`.
fn run(source: &str) -> Machine {
    let (origin, code) = assemble(&format!(".org $8000\n{source}\n stp\n")).unwrap();
    let mut mem = vec![0; 0x3_0000];
    mem[origin as usize..][..code.len()].copy_from_slice(&code);
    let cpu = State { s: 0x1ff, mode: MODE_M | MODE_X, pc: origin, slow: FETCH, idle: 1, ..State::default() };
    let mut m = Machine { cpu, mem: Memory(mem) };
    let mut eval = Evaluator::default();
    for _ in 0..10_000 {
        let at = CodeAddr::new(m.cpu.pc as u64, m.cpu.mode);
        let insn = CPU.lift(&m.mem, at).unwrap();
        match eval.step(&insn, &mut m) {
            Next::Goto { addr, mode } => (m.cpu.pc, m.cpu.mode) = (addr as u32, mode),
            Next::Syscall { name: STP, .. } => return m,
            Next::Syscall { name, .. } => panic!("unexpected {name}"),
        }
        // A jump to another mode says so itself.
        if let Flow::Jump(t) = insn.flow {
            if insn.cond.is_none() {
                assert_eq!(t.mode, m.cpu.mode);
            }
        }
    }
    panic!("does not stop");
}

#[test]
fn widths_change_what_instructions_are() {
    let m = run("rep #$30\n .a16\n .i16\n lda #$1234\n ldx #$5678\n sep #$30\n .a8\n .i8\n lda #$ff");
    assert_eq!((m.cpu.a, m.cpu.x, m.cpu.mode), (0x12ff, 0x78, MODE_M | MODE_X));
    // PLP restores them.
    let m = run("rep #$30\n php\n sep #$20\n plp\n .a16\n lda #$abcd");
    assert_eq!((m.cpu.a, m.cpu.mode), (0xabcd, 0));
}

#[test]
fn emulation_mode() {
    let m = run("rep #$30\n .i16\n ldx #$1234\n sec\n xce");
    assert_eq!((m.cpu.mode, m.cpu.x, m.cpu.s & 0xff00, m.cpu.c), (MODE_RESET, 0x34, 0x100, 0));
    let m = run("sec\n xce\n clc\n xce");
    assert_eq!((m.cpu.mode, m.cpu.c), (MODE_M | MODE_X, 1));
}

#[test]
fn arithmetic() {
    let m = run("rep #$20\n .a16\n lda #$7fff\n clc\n adc #$0001");
    assert_eq!((m.cpu.a, m.cpu.n, m.cpu.v, m.cpu.c, m.cpu.z), (0x8000, 1, 1, 0, 0));
    let m = run("lda #$10\n sec\n sbc #$11");
    assert_eq!((m.cpu.a, m.cpu.n, m.cpu.c), (0xff, 1, 0));
    let m = run("sed\n rep #$20\n .a16\n lda #$1999\n clc\n adc #$0003");
    assert_eq!((m.cpu.a, m.cpu.c), (0x2002, 0));
    let m = run("sed\n lda #$00\n sec\n sbc #$01");
    assert_eq!((m.cpu.a, m.cpu.c), (0x99, 0));
}

#[test]
fn addressing_and_stack() {
    let m = run("
        rep #$30
        .a16
        .i16
        lda #$0200
        tcd
        lda #$9000
        sta $10          ; a pointer in the direct page at $0210
        ldy #$0002
        lda #$beef
        sta ($10),y      ; $9002
        ldx $9002
        pea $1234
        lda $01,s
        sta $021000      ; beyond the data bank, long
        lda >$021000
    ");
    assert_eq!((m.cpu.x, m.cpu.a, m.cpu.s), (0xbeef, 0x1234, 0x1fd));
    assert_eq!(m.mem.0[0x210..0x212], [0, 0x90]);
}

#[test]
fn calls_and_block_moves() {
    let m = run("
        rep #$10
        .i16
        jsr sub
        jsl $008040
        ldx #$8000
        ldy #$0000
        lda #3
        mvn $00,$02
        bra end
    sub:
        inc $20
        rts
    .org $8040
        inc $20
        rtl
    end:
    ");
    assert_eq!(m.mem.0[0x20], 2);
    assert_eq!(m.mem.0[0x2_0000..0x2_0004], m.mem.0[0x8000..0x8004]);
    assert_eq!((m.cpu.a & 0xff, m.cpu.x, m.cpu.db), (0xff, 0x8004, 2));
}

#[test]
fn assembler_sizes() {
    let (_, b) = assemble(".org $8000\n lda $12\n lda $1234\n lda $123456\n lda <$1234,x\n jmp ($1234,x)\n").unwrap();
    assert_eq!(b, [0xa5, 0x12, 0xad, 0x34, 0x12, 0xaf, 0x56, 0x34, 0x12, 0xb5, 0x34, 0x7c, 0x34, 0x12]);
}

#[test]
fn time() {
    // Accesses, bytes and idle cycles, without the `stp` that ends each.
    let time = |source: &str| {
        let t = -run(source).cpu.budget - 102;
        (t / DATA, t % DATA / 100, t % 100)
    };
    assert_eq!(time("nop"), (0, 1, 1));
    assert_eq!(time("lda $12"), (1, 2, 0));
    assert_eq!(time("lda $1234"), (1, 3, 0));
    assert_eq!(time("lda $12,x"), (1, 2, 1));
    assert_eq!(time("inc $1234,x"), (2, 3, 2));
    assert_eq!(time("pha\n pla"), (2, 2, 3));
    // Crossing a page, storing, and a long index take a cycle more.
    assert_eq!(time("ldx #$10\n lda $12ef,x"), (1, 5, 0));
    assert_eq!(time("ldx #$11\n lda $12ef,x"), (1, 5, 1));
    assert_eq!(time("ldx #$10\n sta $12ef,x"), (1, 5, 1));
    assert_eq!(time("rep #$10\n lda $1200,x"), (1, 5, 2));
    // Wide accesses reach memory twice.
    assert_eq!(time("rep #$20\n lda ($12)"), (4, 4, 1));
    assert_eq!(time("bra next\nnext:"), (0, 2, 1));
}
