#![allow(clippy::single_range_in_vec_init)]

use crate::transform::Context;
use crate::*;
use lift_arm7tdmi::ARM7TDMI;
use lift_core::*;

const BASE: u32 = 0x0800_0000;

struct Vector;
impl Platform for Vector {
    fn cycles(&self, _: CodeAddr, _: u32) -> u32 {
        1
    }
    fn vectors(&self) -> &'static [u64] {
        &[0x100]
    }
    fn extract_assets(&self, _: &Image, _: &[std::ops::Range<u64>]) -> Vec<Asset> {
        vec![]
    }
}

fn image(bytes: Vec<u8>, mode: u8) -> Image {
    Image {
        format: "test",
        isa: Isa::Arm7tdmi,
        platform: PlatformId::Gba,
        title: String::new(),
        segments: vec![Segment { name: "rom".into(), addr: BASE as u64, bytes, executable: true, read_only: true }],
        volatile: vec![],
        banking: None,
        entry: CodeAddr::new(BASE as u64, mode),
        functions: vec![],
    }
}
fn arm(words: &[u32]) -> Image {
    image(words.iter().flat_map(|w| w.to_le_bytes()).collect(), 0)
}
fn thumb(halves: &[u16]) -> Image {
    image(halves.iter().flat_map(|w| w.to_le_bytes()).collect(), 1)
}
fn at(off: u32, mode: u8) -> CodeAddr {
    CodeAddr::new((BASE + off) as u64, mode)
}
fn find(p: &Program, a: CodeAddr) -> &Lifted {
    p.functions.values().flat_map(|f| f.blocks.values()).flat_map(|b| &b.insns).find(|i| i.at == a).unwrap()
}

#[test]
fn arm_jump_table() {
    let p = discover(
        &ARM7TDMI,
        &Vector,
        &arm(&[
            0xe350_0002, // cmp r0, #2
            0x979f_f100, // ldrls pc, [pc, r0, lsl #2]
            0xea00_0002, // b default
            BASE + 0x18,
            BASE + 0x1c,
            BASE + 0x18,
            0xe12f_ff1e, // bx lr
            0xe12f_ff1e, // bx lr (also the default)
        ]),
        &Options::default(),
    );
    assert_eq!(p.jump_tables.len(), 1);
    assert_eq!(p.jump_tables[0].targets, [at(0x18, 0), at(0x1c, 0)]);
    assert_eq!(p.jump_tables[0].data, [BASE as u64 + 0xc..BASE as u64 + 0x18]);
}

#[test]
fn thumb_jump_table_with_biased_index() {
    let table = BASE + 0x18;
    let case = BASE + 0x20;
    let p = discover(
        &ARM7TDMI,
        &Vector,
        &thumb(&[
            0x3805, // subs r0, #5
            0x2801, // cmp r0, #1
            0xd80d, // bhi default
            0x0080, // lsls r0, r0, #2
            0x4902, // ldr r1, [pc, #8] -> 0x14
            0x1840, // adds r0, r0, r1
            0x6800, // ldr r0, [r0]
            0x4687, // mov pc, r0
            0x46c0,
            0x46c0,
            table as u16,
            (table >> 16) as u16,
            case as u16,
            (case >> 16) as u16,
            (case + 2) as u16,
            (case >> 16) as u16,
            0x4770, // case 5: bx lr
            0x4770, // case 6: bx lr
            0x4770, // default
        ]),
        &Options::default(),
    );
    assert_eq!(p.jump_tables[0].targets, [at(0x20, 1), at(0x22, 1)]);
    assert_eq!(p.literal_pools, [BASE as u64 + 0x14..BASE as u64 + 0x18]);
}

#[test]
fn interworking_start_and_manual_call() {
    let i = arm(&[
        0xe28f_0001, // add r0, pc, #1
        0xe12f_ff10, // bx r0
        0x4770_4770, // thumb: bx lr
    ]);
    let p = discover(&ARM7TDMI, &Vector, &i, &Options::default());
    assert!(p.functions[&at(0, 0)].blocks.contains_key(&at(8, 1)));

    let i = arm(&[
        0xe1a0_e00f, // mov lr, pc
        0xe12f_ff13, // bx r3
        0xe3a0_0000, // mov r0, #0
        0xe12f_ff1c, // bx ip
    ]);
    let p = discover(&ARM7TDMI, &Vector, &i, &Options::default());
    assert!(matches!(find(&p, at(4, 0)).flow, Flow::IndirectCall { ret, .. } if ret == at(8, 0)));
    assert!(p.functions[&at(0, 0)].blocks.contains_key(&at(8, 0)));
}

#[test]
fn function_pointers_need_a_valid_target() {
    let i = arm(&[
        0xe12f_ff1e,     // bx lr
        BASE + 0x10 | 1, // pointer to a function
        BASE + 0x14 | 1, // pointer to a prologue followed by garbage
        0,
        0xbd00_b500, // push {lr}; pop {pc}
        0xde00_b500, // push {lr}; undefined
    ]);
    let p = discover(&ARM7TDMI, &Vector, &i, &Options::default());
    assert_eq!(p.functions.keys().copied().collect::<Vec<_>>(), [at(0, 0), at(0x10, 1)]);
    let p = discover(&ARM7TDMI, &Vector, &i, &Options { scan_pointers: false, ..Default::default() });
    assert_eq!(p.functions.len(), 1);
}

fn run(t: &str, p: &mut Program, image: &Image) -> usize {
    let t = TRANSFORMS.iter().find(|x| x.name() == t).unwrap();
    t.run(p, &Context { arch: &ARM7TDMI, image, facts: &Default::default() })
}

#[test]
fn transforms() {
    let i = thumb(&[
        0xb500, // push {lr}
        0x4b03, // ldr r3, [pc, #12] -> 0x10
        0xf000, 0xf802, // bl veneer (0xc)
        0xbd00, // pop {pc}
        0x46c0, 0x4718, // veneer: bx r3
        0x46c0, 0x0101, 0x0800, // = 0x08000101
    ]);
    let mut p = discover(&ARM7TDMI, &Vector, &i, &Options::default());
    assert_eq!(run("literal-pools", &mut p, &i), 1);
    assert_eq!(run("call-veneers", &mut p, &i), 1);
    assert!(matches!(find(&p, at(4, 1)).flow, Flow::IndirectCall { .. }));
    assert!(run("constants", &mut p, &i) > 0);
    assert!(matches!(find(&p, at(4, 1)).flow, Flow::Call { target, .. } if target == at(0x100, 1)));
}

#[test]
fn dead_flags_keep_what_is_read() {
    let i = arm(&[
        0xe290_0001, // adds r0, r0, #1   (all dead)
        0xe250_0001, // subs r0, r0, #1   (Z read below, C live at exit)
        0x03a0_1000, // moveq r1, #0
        0xe331_0000, // teq r1, #0        (N, Z only)
        0xe12f_ff1e, // bx lr
    ]);
    let mut p = discover(&ARM7TDMI, &Vector, &i, &Options::default());
    assert_eq!(run("dead-flags", &mut p, &i), 4 + 1);
    let sets = |a| find(&p, a).body.iter().filter(|s| matches!(s, Stmt::SetReg(r, _) if r.0 >= 16)).count();
    assert_eq!([sets(at(0, 0)), sets(at(4, 0)), sets(at(12, 0))], [0, 3, 2]);
}

#[test]
fn installed_interrupt_handler() {
    let i = arm(&[
        0xe59f_000c, // ldr r0, [pc, #12] -> 0x14
        0xe3a0_1c01, // mov r1, #0x100
        0xe581_0000, // str r0, [r1]
        0xe12f_ff1e, // bx lr
        0xe12f_ff1e, // handler: bx lr
        BASE + 0x10,
    ]);
    let p = discover(&ARM7TDMI, &Vector, &i, &Options::default());
    assert!(p.functions.contains_key(&at(0x10, 0)));
}
#[test]
fn computed_branch_without_table() {
    let i = arm(&[
        0xe350_0001, // cmp r0, #1
        0x908f_f100, // addls pc, pc, r0, lsl #2
        0xea00_0002, // b default
        0xea00_0002, // b case 0
        0xea00_0002, // b case 1
        0xe12f_ff1e,
        0xe12f_ff1e,
        0xe12f_ff1e,
    ]);
    let p = discover(&ARM7TDMI, &Vector, &i, &Options::default());
    assert_eq!(p.jump_tables[0].targets, [at(0xc, 0), at(0x10, 0)]);
}

#[test]
fn switch_helper_call() {
    let i = thumb(&[
        0x2802, // cmp r0, #2
        0xd80a, // bhi default (0x1a)
        0xf000, 0xf80a, // bl helper (0x1c)
        0x0402, 0x0003, // offsets 2, 4, 3 in halfwords
        // The call clobbers lr, so real code returns through another register.
        0x4738, // 0xc: case 0: bx r7
        0x4738, // case 2
        0x4738, // case 1
        0x46c0, 0x46c0, 0x46c0, 0x46c0, 0x4770, // 0x1a: default
        0xb402, // helper: push {r1}
        0x4671, // mov r1, lr
        0x0849, // lsrs r1, r1, #1
        0x0049, // lsls r1, r1, #1
        0x5c09, // ldrb r1, [r1, r0]
        0x0049, // lsls r1, r1, #1
        0x448e, // add lr, r1
        0xbc02, // pop {r1}
        0x4770, // bx lr
    ]);
    let p = discover(&ARM7TDMI, &Vector, &i, &Options::default());
    assert_eq!(p.jump_tables.len(), 1);
    assert_eq!(p.jump_tables[0].targets, [at(0xc, 1), at(0x10, 1), at(0xe, 1)]);
    assert_eq!(p.functions.len(), 1);
}
