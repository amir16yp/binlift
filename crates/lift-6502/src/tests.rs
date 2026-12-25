use crate::asm::{assemble, assemble_for};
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
        Rig::new_for(&MOS6502, source)
    }

    fn new_for(cpu: &Mos6502, source: &str) -> Rig {
        let (at, code, _) = assemble_for(cpu, source).unwrap();
        // With room for the ports.
        let mut mem = vec![0; 0x1_0200];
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
            Next::Syscall { name: SYNC, next, .. } => self.cpu.pc = next.addr as u32,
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

    /// Run until a jump to itself.
    fn run_for(cpu: &Mos6502, source: &str) -> Rig {
        let mut r = Rig::new_for(cpu, source);
        for _ in 0..100_000 {
            let pc = r.cpu.pc;
            r.step(cpu);
            if r.cpu.pc == pc {
                return r;
            }
        }
        panic!("does not end");
    }

    /// Cycles of the first instruction of a program.
    fn time(source: &str, x: u8, y: u8) -> u64 {
        Rig::time_for(&MOS6502, source, x, y)
    }

    fn time_for(cpu: &Mos6502, source: &str, x: u8, y: u8) -> u64 {
        let mut r = Rig::new_for(cpu, source);
        (r.cpu.x, r.cpu.y) = (x, y);
        r.mem[0x20..0x22].copy_from_slice(&[0xf0, 0x30]);
        r.step(cpu);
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
    assert_eq!((0..=255).filter(|&o| MOS6502.is_official(o)).count(), 151);
}

/// On valid decimal numbers, flags included. The binary mode is the same as on
/// the NMOS part.
#[test]
fn cmos_decimal_arithmetic() {
    for cpu in [&WDC65SC02, &HUC6280] {
        let mut adc = Rig::new_for(cpu, ".org $400\n adc $10");
        let mut sbc = Rig::new_for(cpu, ".org $400\n sbc $10");
        let bcd = |v: i32| (v / 10 * 16 + v % 10) as u8;
        for n in 0..20_000 {
            let (a, m, c) = (n % 100, n / 100 % 100, n / 10_000);
            for (r, v, carry) in [
                (&mut adc, (a + m + c) % 100, a + m + c > 99),
                (&mut sbc, (a - m - 1 + c + 100) % 100, a - m - 1 + c >= 0),
            ] {
                r.cpu = State { a: bcd(a), c: c as u8, d: 1, pc: 0x400, ..State::default() };
                r.mem[cpu.zero_page() as usize + 0x10] = bcd(m);
                r.cycles = 0;
                r.step(cpu);
                let want = (bcd(v), bcd(v) >> 7, (v == 0) as u8, carry as u8);
                assert_eq!((r.cpu.a, r.cpu.n, r.cpu.z, r.cpu.c), want, "{a} {m} {c}");
                assert_eq!(r.cycles, if cpu.family == Family::Cmos { 4 } else { 5 });
            }
        }
    }
}

#[test]
fn cmos_timing() {
    for (code, x, y, cycles) in [
        ("lda ($20)", 0, 0, 5),
        ("sta ($20)", 0, 0, 5),
        ("lda ($20),y", 0, 0x10, 6),
        ("asl $12f0,x", 0, 0, 6),
        ("asl $12f0,x", 0x10, 0, 7),
        ("inc $12f0,x", 0, 0, 7),
        ("inc", 0, 0, 2),
        ("jmp ($1234)", 0, 0, 6),
        ("jmp ($1234,x)", 0, 0, 6),
        ("bra *+8", 0, 0, 3),
        (".org $10f8\n bra *+8", 0, 0, 4),
        ("stz $10", 0, 0, 3),
        ("stz $1234,x", 0, 0, 5),
        ("tsb $10", 0, 0, 5),
        ("trb $1234", 0, 0, 6),
        ("phx", 0, 0, 3),
        ("ply", 0, 0, 4),
        ("bit #1", 0, 0, 2),
        (".byte $5c", 0, 0, 8),
        (".byte $03", 0, 0, 1),
        (".byte $44", 0, 0, 3),
    ] {
        assert_eq!(Rig::time_for(&WDC65SC02, code, x, y), cycles, "{code}");
    }
}

#[test]
fn huc6280_timing() {
    for (code, x, y, cycles) in [
        ("lda #1", 0, 0, 2),
        ("lda $10", 0, 0, 4),
        ("lda $10,x", 0, 0, 4),
        ("lda $12f0,x", 0x10, 0, 5),
        ("sta $12f0,x", 0, 0, 5),
        ("lda ($20)", 0, 0, 7),
        ("lda ($20),y", 0, 0x10, 7),
        ("asl", 0, 0, 2),
        ("asl $10", 0, 0, 6),
        ("inc $1234,x", 0, 0, 7),
        ("tsb $10", 0, 0, 6),
        ("tst #1,$10", 0, 0, 7),
        ("tst #1,$1234,x", 0, 0, 8),
        ("rmb3 $10", 0, 0, 7),
        ("bbs0 $10,*", 0, 0, 6),
        ("bbr0 $10,*", 0, 0, 8),
        ("bne *", 0, 0, 4),
        (".org $10f8\n bra *+8", 0, 0, 4),
        ("bsr *", 0, 0, 8),
        ("jsr $1234", 0, 0, 7),
        ("rts", 0, 0, 7),
        ("rti", 0, 0, 7),
        ("brk", 0, 0, 8),
        ("jmp $1234", 0, 0, 4),
        ("jmp ($1234)", 0, 0, 7),
        ("pha", 0, 0, 3),
        ("plx", 0, 0, 4),
        ("tam #1", 0, 0, 5),
        ("tma #1", 0, 0, 4),
        ("sax", 0, 0, 3),
        ("cla", 0, 0, 2),
        ("set", 0, 0, 2),
        ("set\n ora #1", 0, 0, 7),
        ("tii 1,2,3", 0, 0, 17),
    ] {
        assert_eq!(Rig::time_for(&HUC6280, code, x, y), cycles, "{code}");
    }
}

#[test]
fn cmos_instructions() {
    let r = Rig::run_for(
        &WDC65SC02,
        ".org $8000
         ldx #$ff
         txs
         lda #$f0
         sta $10
         lda #$33
         tsb $10        ; $f3, and some bits were set
         beq bad
         trb $10        ; $c0
         stz $11
         inc
         sta $12        ; $34
         lda #$c0
         sec
         clv
         bit #$c0       ; only Z
         bvs bad
         php
         pla
         sta $13        ; $b1: N of the LDA, C
         ldy #<vec
         sty $20
         ldy #>vec
         sty $21
         lda ($20)
         sta $14
         ldx #2
         jmp (vec-2,x)  ; the high byte is in the next page
        bad: jmp bad
         .org $80fd
        table: .word bad
        vec: .word there
        there: sed
         brk
         .byte 0
         php
         pla
         sta $15        ; restored
         phy
         plx
         stx $16
        end: jmp end
        irq: php
         pla
         sta $17        ; not decimal any more
         rti
         .org $fffe
         .word irq",
    );
    assert_eq!(r.mem[0x10..0x15], [0xc0, 0, 0x34, 0xb1, 0x01]);
    assert_eq!((r.mem[0x15] & 8, r.mem[0x16], r.mem[0x17] & 0xc), (8, 0x80, 4));
}

#[test]
fn huc6280_instructions() {
    let r = Rig::run_for(
        &HUC6280,
        ".org $8000
         ldx #$ff
         txs
         csh
         st0 #5
         st1 #$34
         st2 #$12
         lda #$f8
         tam #2
         nop
         cla
         tma #2
         sta $10
         ldy #3
         say
         sta $11        ; 3
         sty $12        ; $f8
         ldx #$20
         lda #$0f
         sta $20
         lda #$55
         set
         eor #$ff       ; on $20
         sta $13        ; still $55
         smb7 $14
         rmb4 $20       ; $e0
         tst #$1f,$20
         bne bad
         bpl bad
         bvc bad
         bbs7 $14,on
        bad: bra bad
        on: bbs0 $14,bad
         bsr sub
         sta $15
         set
        end: bra end
        sub: tsx
         lda $2101,x
         rts",
    );
    assert_eq!(r.mem[0x1_0000..0x1_0004], [5, 0x34, 0x12, 1]);
    assert_eq!(r.mem[0x1_0102], 0xf8);
    assert_eq!(r.mem[0x2010..0x2015], [0xf8, 3, 0xf8, 0x55, 0x80]);
    assert_eq!(r.mem[0x2020], 0xe0);
    assert_eq!(r.cpu.s, 0xff);
    assert_ne!(r.mem[0x21ff], 0, "the return address");
}

#[test]
fn block_transfers_and_disassembly() {
    let source = "tii $1234,$5678,$9abc\nset\nadc ($12)\ntst #1,$2345,x\nbbr3 $12,*\njmp ($1234,x)\nset\ncla";
    let (_, code, _) = assemble_for(&HUC6280, source).unwrap();
    let mut mem = vec![0; 0x1_0000];
    mem[..code.len()].copy_from_slice(&code);
    let mut at = CodeAddr::new(0, 0);
    let mut text = vec![];
    for _ in 0..7 {
        let i = HUC6280.lift(&Code(&mem), at).unwrap();
        if let Flow::Syscall { name, args, .. } = &i.flow {
            assert_eq!((*name, args[0].as_const()), (BLOCK, Some(0x73_1234_5678_9abc)));
        }
        text.push(HUC6280.disassemble(&Code(&mem), at));
        at = i.next();
    }
    let want = [
        "tii $1234,$5678,$9abc",
        "set / adc ($12)",
        "tst #$01,$2345,x",
        "bbr3 $12,$000e",
        "jmp ($1234,x)",
        "set",
        "cla",
    ];
    assert_eq!(text, want);
}
