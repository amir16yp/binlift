use crate::asm::assemble;
use crate::*;
use lift_core::eval::{Evaluator, Host, Next};

struct Rig {
    cpu: State,
    mem: Vec<u8>,
    cycles: u64,
    eval: Evaluator,
}

struct Code<'a>(&'a [u8]);
impl CodeSource for Code<'_> {
    fn fetch8(&self, a: u64) -> Option<u8> {
        Some(self.0[a as u16 as usize])
    }
    fn fetch16(&self, _: u64) -> Option<u16> {
        None
    }
    fn fetch32(&self, _: u64) -> Option<u32> {
        None
    }
}

impl Host for Rig {
    fn reg(&mut self, r: RegId) -> u64 {
        self.cpu.reg(r)
    }
    fn set_reg(&mut self, r: RegId, v: u64) {
        self.cpu.set_reg(r, v)
    }
    fn load(&mut self, a: u64, _: Ty) -> u64 {
        self.mem[a as usize] as u64
    }
    fn store(&mut self, a: u64, _: Ty, v: u64) {
        self.mem[a as usize] = v as u8;
    }
    fn intrinsic(&mut self, _: &'static str, _: &[u64]) -> u64 {
        unreachable!()
    }
    fn spend(&mut self, n: u64) {
        self.cycles += n;
    }
}

impl Rig {
    fn new(source: &str) -> Rig {
        let (at, code, _) = assemble(source).unwrap();
        let mut mem = vec![0; 0x1_0000];
        mem[at as usize..at as usize + code.len()].copy_from_slice(&code);
        Rig { cpu: State { pc: at as u32, s: 0xff, ..State::default() }, mem, cycles: 0, eval: Evaluator::default() }
    }

    /// Execute one instruction. `false` if the CPU jammed.
    fn step(&mut self, cpu: &Mos6502) -> bool {
        let i = cpu.lift(&Code(&self.mem), CodeAddr::new(self.cpu.pc as u64, 0)).unwrap();
        let mut eval = std::mem::take(&mut self.eval);
        let next = eval.step(&i, self);
        self.eval = eval;
        match next {
            Next::Goto { addr, .. } => self.cpu.pc = addr as u16 as u32,
            Next::Syscall { .. } => return false,
        }
        true
    }

    fn run(source: &str) -> Rig {
        let mut r = Rig::new(source);
        for _ in 0..100_000 {
            if !r.step(&MOS6502) {
                return r;
            }
        }
        panic!("does not end");
    }

    /// Cycles of the first instruction of a program.
    fn time(source: &str, x: u8, y: u8) -> u64 {
        let mut r = Rig::new(source);
        (r.cpu.x, r.cpu.y) = (x, y);
        r.mem[0x20..0x22].copy_from_slice(&[0xf0, 0x30]);
        r.step(&MOS6502);
        r.cycles
    }
}

/// ADC and SBC against definitions written independently of the lifter.
#[test]
fn arithmetic_is_exhaustively_correct() {
    for (cpu, d) in [(&MOS6502, 0), (&MOS6502, 1), (&RP2A03, 1)] {
        let mut adc = Rig::new("adc $10");
        let mut sbc = Rig::new("sbc $10");
        for n in 0..0x2_0000u32 {
            let (a, m, c) = (n as u8, (n >> 8) as u8, (n >> 16) as u8);
            for r in [&mut adc, &mut sbc] {
                r.cpu = State { a, c, d, pc: 0, ..State::default() };
                r.mem[0x10] = m;
                r.step(cpu);
            }
            let flags = |r: &Rig| (r.cpu.a, r.cpu.n, r.cpu.z, r.cpu.c, r.cpu.v);
            let (ia, im, ic) = (a as i32, m as i32, c as i32);
            let signed = |v: i32| !(-128..128).contains(&v) as u8;
            let sum = ia + im + ic;
            let diff = ia - im - 1 + ic;
            let binary_v = signed(a as i8 as i32 + m as i8 as i32 + ic);
            let mut want_adc = (sum as u8, (sum >> 7 & 1) as u8, (sum & 255 == 0) as u8, (sum > 255) as u8, binary_v);
            let mut want_sbc = (
                diff as u8,
                (diff >> 7 & 1) as u8,
                (diff & 255 == 0) as u8,
                (diff >= 0) as u8,
                signed(a as i8 as i32 - m as i8 as i32 - 1 + ic),
            );
            if d == 1 && cpu.decimal {
                // Digit by digit, as in Bruce Clark's description of the NMOS part.
                let mut lo = (ia & 15) + (im & 15) + ic;
                let mut half = 0;
                if lo > 9 {
                    lo = (lo + 6) & 15;
                    half = 1;
                }
                let mut hi = (ia >> 4) + (im >> 4) + half;
                want_adc.1 = (hi >> 3 & 1) as u8;
                let sign = |v: i32| if v & 8 != 0 { (v & 15) - 16 } else { v & 15 };
                want_adc.4 = !(-8..8).contains(&(sign(ia >> 4) + sign(im >> 4) + half)) as u8;
                if hi > 9 {
                    hi += 6;
                }
                want_adc.3 = (hi > 15) as u8;
                want_adc.0 = ((hi << 4 | lo) & 255) as u8;

                let mut lo = (ia & 15) - (im & 15) - 1 + ic;
                let mut hi = (ia >> 4) - (im >> 4);
                if lo < 0 {
                    lo = (lo - 6) & 15;
                    hi -= 1;
                }
                if hi < 0 {
                    hi -= 6;
                }
                want_sbc.0 = ((hi & 15) << 4 | lo) as u8;
            }
            assert_eq!(flags(&adc), want_adc, "adc {a:02x} {m:02x} {c} decimal {d}");
            assert_eq!(flags(&sbc), want_sbc, "sbc {a:02x} {m:02x} {c} decimal {d}");
        }
    }
}

#[test]
fn timing() {
    for (code, x, y, cycles) in [
        ("nop", 0, 0, 2),
        ("lda #1", 0, 0, 2),
        ("lda $10", 0, 0, 3),
        ("lda $10,x", 0, 0, 4),
        ("lda $1234", 0, 0, 4),
        ("lda $12f0,x", 0x0f, 0, 4),
        ("lda $12f0,x", 0x10, 0, 5),
        ("lda $1200,y", 0, 0xff, 4),
        ("sta $12f0,x", 0, 0, 5),
        ("lda ($20,x)", 0, 0, 6),
        ("lda ($20),y", 0, 0x0f, 5),
        ("lda ($20),y", 0, 0x10, 6),
        ("sta ($20),y", 0, 0, 6),
        ("lax ($20),y", 0, 0x10, 6),
        ("dcp ($20),y", 0, 0, 8),
        ("dcp ($20,x)", 0, 0, 8),
        ("inc $10", 0, 0, 5),
        ("inc $10,x", 0, 0, 6),
        ("inc $1234", 0, 0, 6),
        ("inc $1234,x", 0, 0, 7),
        ("asl", 0, 0, 2),
        ("pha", 0, 0, 3),
        ("pla", 0, 0, 4),
        ("jsr $1234", 0, 0, 6),
        ("rts", 0, 0, 6),
        ("rti", 0, 0, 6),
        ("brk", 0, 0, 7),
        ("jmp $1234", 0, 0, 3),
        ("jmp ($1234)", 0, 0, 5),
        ("beq *", 0, 0, 2),
        ("bne *+8", 0, 0, 3),
        (".org $10f8\n bne *+8", 0, 0, 4),
    ] {
        assert_eq!(Rig::time(code, x, y), cycles, "{code}");
    }
}

#[test]
fn control_flow_and_stack() {
    let r = Rig::run(
        "       .org $8000
                ldx #0
        loop:   txa
                pha
                inx
                cpx #5
                bne loop
                jsr sub
                sta $10         ; 4 from the subroutine
                sec
                lda #$80
                php
                clc
                lda #0
                plp
                bcc bad
                bpl bad
                lda #>there-1   ; jump by returning
                pha
                lda #<there-1
                pha
                rts
        bad:    lda #$ff
                sta $11
                jam
        sub:    tsx
                lda $0103,x
                rts
        there:  brk
                .byte 0
                sta $12
                lda vec         ; the pointer wraps within its page
                sta $30ff
                lda vec+1
                sta $3000
                jmp ($30ff)
        end:    inc $13
                jam
        irq:    pla
                pha
                and #$10
                rti
        vec:    .word end
                .org $fffe
                .word irq",
    );
    assert_eq!(r.mem[0x10..0x14], [4, 0, 0x10, 1]);
    assert_eq!(r.cpu.s, 0xfa);
}

#[test]
fn addressing_wraps() {
    let r = Rig::run(
        ".org $8000
         ldx #$ff
         lda #$12
         sta $00
         lda #$42
         sta $0f
         lda $10,x      ; zero page: $0f, not $10f
         sta $20
         lda #$0f
         sta $ff        ; pointer at $ff/$00
         lda $00
         sta $21
         ldy #0
         sty $120f
         dec $120f
         lda ($00,x)
         sta $22
         jam",
    );
    assert_eq!(r.mem[0x20..0x23], [0x42, 0x12, 0xff]);
}

#[test]
fn undocumented_instructions() {
    let r = Rig::run(
        ".org $8000
         lda #$0f
         ldx #$3c
         sax $10        ; $0c
         lda #$ff
         sta $11
         lda #$0c
         dcp $10        ; $0b, carry set
         lda #0
         rol
         sta $12
         lax $11
         stx $13
         sec
         lda #5
         isc $10        ; $0c; 5-12
         sta $14
         lda #$f0
         ldx #$3f
         sbx #$10       ; $30-$10
         stx $15
         lda #1
         slo $10        ; $18; 1|$18
         sta $16
         jam",
    );
    assert_eq!(r.mem[0x10..0x17], [0x18, 0xff, 1, 0xff, 0xf9, 0x20, 0x19]);
}

#[test]
fn disassembly_and_opcode_counts() {
    let (_, code, _) = assemble("lda ($12),y\nbne *\nror\njsr $c000").unwrap();
    let mut mem = vec![0; 0x1_0000];
    mem[..code.len()].copy_from_slice(&code);
    let text: Vec<_> = [0, 2, 4, 5].map(|a| MOS6502.disassemble(&Code(&mem), CodeAddr::new(a, 0))).into();
    assert_eq!(text, ["lda ($12),y", "bne $0002", "ror a", "jsr $c000"]);
    assert_eq!((0..=255).filter(|&o| opcode::is_official(o)).count(), 151);
}
