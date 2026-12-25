//! Idioms of hand-written 6502 code, and banks.

use crate::*;
use lift_6502::asm::assemble;
use lift_6502::MOS6502;
use lift_core::*;

struct Handlers;
impl Platform for Handlers {
    fn cycles(&self, _: CodeAddr, _: u32) -> u32 {
        0
    }
    fn vectors(&self) -> &'static [u64] {
        &[0x202, 0x204]
    }
    fn extract_assets(&self, _: &Image, _: &[std::ops::Range<u64>]) -> Vec<Asset> {
        vec![]
    }
}

fn window(range: std::ops::Range<u64>, fixed: Option<u64>) -> Window {
    Window { range, fixed, usual: None }
}

/// Each source is one bank. The program starts at the first byte of the last.
fn run(banks: &[&str], windows: Vec<Window>) -> (Program, Vec<std::collections::HashMap<String, i64>>) {
    let mut segments = vec![];
    let mut symbols = vec![];
    let mut entry = 0;
    for (n, source) in banks.iter().enumerate() {
        let (at, bytes, s) = assemble(source).unwrap();
        entry = (n as u64) << 16 | at as u64;
        segments.push(Segment { name: format!("bank{n}"), addr: entry, bytes, executable: true, read_only: true });
        symbols.push(s);
    }
    let image = Image {
        format: "test",
        isa: Isa::Mos6502,
        platform: PlatformId::Generic,
        title: String::new(),
        segments,
        volatile: vec![],
        banking: Some(Banking {
            windows,
            canonical: |a| a,
            switch: Some(Switch { mask: 0xffff, first: 0x8000, last: 0xffff, on_read: false }),
        }),
        entry: CodeAddr::new(entry, 0),
        functions: vec![],
    };
    (discover(&MOS6502, &Handlers, &image, &Options::default()), symbols)
}

fn targets(p: &Program) -> Vec<u64> {
    p.jump_tables.iter().flat_map(|t| t.targets.iter().map(|a| a.addr)).collect()
}

fn check_table(source: &str, names: &[&str]) {
    let (p, s) = run(&[source], vec![window(0x8000..0x1_0000, Some(0))]);
    let want: Vec<u64> = names.iter().map(|n| s[0][*n] as u64).collect();
    assert_eq!(targets(&p), want);
}

#[test]
fn split_tables_and_return() {
    check_table(
        ".org $8000
            lda $10
            tax
            lda hi,x
            pha
            lda lo,x
            pha
            rts
         lo: .byte <one-1, <two-1, <three-1
         hi: .byte >one-1, >two-1, >three-1
         one: inx
         two: iny
         three: jmp $8000",
        &["one", "two", "three"],
    );
}

#[test]
fn interleaved_table_and_pointer_in_memory() {
    check_table(
        ".org $8000
            asl
            tay
            lda table,y
            sta $12
            lda table+1,y
            sta $13
            jmp ($0012)
         table: .word one, two, three
         one: inx
         two: iny
         three: jmp $8000",
        &["one", "two", "three"],
    );
}

/// The table follows the call; the callee finds it through its return address.
#[test]
fn inline_table_after_call() {
    check_table(
        ".org $8000
            lda $10
            jsr engine
            .word one, two, three
         one: inx
         two: iny
         three: jmp $8000
         engine: asl
            tay
            pla
            sta $04
            pla
            sta $05
            iny
            lda ($04),y
            sta $06
            iny
            lda ($04),y
            sta $07
            jmp ($0006)",
        &["one", "two", "three"],
    );
}

#[test]
fn plain_subroutines_are_not_tables() {
    let (p, s) = run(
        &[".org $8000\n jsr sub\n jmp $8000\nsub: lda $10,x\n sta $11\n rts"],
        vec![window(0x8000..0x1_0000, Some(0))],
    );
    assert!(p.jump_tables.is_empty());
    let calls = |b: &Block| matches!(b.last().flow, Flow::Call { target, .. } if target.addr == s[0]["sub"] as u64);
    assert!(p.functions.values().flat_map(|f| f.blocks.values()).any(calls));
}

/// A dispatcher that returns to its caller through the routine it picks.
#[test]
fn called_dispatchers_return() {
    let source = ".org $8000
            lda $10
            jsr pick
         after: jmp $8000
         pick: asl
            tax
            lda table+1,x
            pha
            lda table,x
            pha
            rts
         table: .word one-1, two-1
         one: rts
         two: inx
            rts";
    let (p, s) = run(&[source], vec![window(0x8000..0x1_0000, Some(0))]);
    let main = &p.functions[&p.entry];
    assert!(main.blocks.contains_key(&CodeAddr::new(s[0]["after"] as u64, 0)));
    assert_eq!(targets(&p), [s[0]["one"] as u64, s[0]["two"] as u64]);
}

#[test]
fn installed_handlers_are_found() {
    let (p, s) = run(
        &[".org $8000
            lda #<vbi
            ldx #>vbi
            sta $204
            stx $205
            jmp *
           vbi: inc $10
            rti"],
        vec![window(0x8000..0x1_0000, Some(0))],
    );
    assert!(p.functions.contains_key(&CodeAddr::new(s[0]["vbi"] as u64, 0)));
}

#[test]
fn calls_into_switched_banks() {
    let windows = || vec![window(0x8000..0xc000, None), window(0xc000..0x1_0000, Some(2))];
    let (p, _) = run(
        &[
            ".org $8000\n lda #1\n jsr $8010\n jmp $c000\n .res 8\n rts",
            ".org $8000\n .byte 0, 0, 0",
            ".org $c000\n lda #0\n sta $8000\n jsr $8000\n jmp $c000",
        ],
        windows(),
    );
    let at = |a| CodeAddr::new(a, 0);
    assert!(p.functions.contains_key(&at(0x8000)), "plausible code in bank 0");
    assert!(!p.functions.contains_key(&at(0x1_8000)), "but data in bank 1");
    let main = &p.functions[&at(0x2_c000)];
    let flows: Vec<_> = main.blocks.values().map(|b| b.last().flow.clone()).collect();
    assert!(matches!(flows[0], Flow::Syscall { name: lift_6502::SYNC, .. }), "{:?}", flows[0]);
    assert!(matches!(flows[1], Flow::IndirectCall { .. }), "which bank is up to the runtime");
    // Within a bank, and into the fixed one, everything is known.
    let bank0 = &p.functions[&at(0x8000)];
    let calls = |b: &Block| matches!(b.last().flow, Flow::Call { target, .. } if target == at(0x8010));
    assert!(bank0.blocks.values().any(calls));
    assert!(bank0.blocks.values().any(|b| b.last().flow == Flow::Jump(at(0x2_c000))));
}
