use super::ARM7TDMI;
use lift_arm::insn::{Cond, CustomOp, Insn, Op};
use lift_arm::{lift, ArmCpu, ArmState, ArmV4, Encoding, Extension, ThumbV1};
use lift_core::eval::{Evaluator, Host, Next};
use lift_core::*;

const BASE: u32 = 0x1000;

/// CPU state plus 64 KiB of memory at address 0.
struct Rig {
    cpu: ArmState,
    mem: Vec<u8>,
}

struct Code<'a>(&'a [u8]);
impl CodeSource for Code<'_> {
    fn fetch16(&self, a: u64) -> Option<u16> {
        Some(u16::from_le_bytes(self.0.get(a as usize..)?.get(..2)?.try_into().ok()?))
    }
    fn fetch32(&self, a: u64) -> Option<u32> {
        Some(u32::from_le_bytes(self.0.get(a as usize..)?.get(..4)?.try_into().ok()?))
    }
}

impl Host for Rig {
    fn reg(&mut self, r: RegId) -> u64 {
        self.cpu.reg(r)
    }
    fn set_reg(&mut self, r: RegId, v: u64) {
        self.cpu.set_reg(r, v)
    }
    fn load(&mut self, a: u64, ty: Ty) -> u64 {
        let n = ty.bytes() as usize;
        let a = a as usize & !(n - 1);
        self.mem[a..a + n].iter().rev().fold(0, |v, &b| v << 8 | b as u64)
    }
    fn store(&mut self, a: u64, ty: Ty, v: u64) {
        let n = ty.bytes() as usize;
        let a = a as usize & !(n - 1);
        self.mem[a..a + n].copy_from_slice(&v.to_le_bytes()[..n]);
    }
    fn intrinsic(&mut self, name: &'static str, a: &[u64]) -> u64 {
        match name {
            lift::MRS => self.cpu.mrs(a[0] != 0) as u64,
            lift::MSR => {
                self.cpu.msr(a[0] != 0, a[1] as u32, a[2] as u32);
                0
            }
            lift::RESTORE_CPSR => {
                self.cpu.restore_cpsr();
                self.cpu.t as u64
            }
            lift::READ_USER => *self.cpu.user_reg(a[0] as usize) as u64,
            lift::WRITE_USER => {
                *self.cpu.user_reg(a[0] as usize) = a[1] as u32;
                0
            }
            _ => panic!("unexpected intrinsic {name}"),
        }
    }
}

impl Rig {
    fn new(regs: &[(usize, u32)]) -> Rig {
        let mut r = Rig { cpu: ArmState::default(), mem: vec![0; 0x10000] };
        for &(n, v) in regs {
            r.cpu.r[n] = v;
        }
        r
    }
    fn put(&mut self, a: usize, v: u32) {
        self.mem[a..a + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn word(&self, a: usize) -> u32 {
        u32::from_le_bytes(self.mem[a..a + 4].try_into().unwrap())
    }
    fn exec(&mut self, cpu: &ArmCpu, mode: u8) -> Next {
        let i = cpu.lift(&Code(&self.mem), CodeAddr::new(BASE as u64, mode)).unwrap();
        Evaluator::default().step(&i, self)
    }
    fn arm(&mut self, w: u32) -> Next {
        self.put(BASE as usize, w);
        self.exec(&ARM7TDMI, 0)
    }
    fn thumb(&mut self, h: u16) -> Next {
        self.put(BASE as usize, h as u32);
        self.exec(&ARM7TDMI, 1)
    }
    fn nzcv(&self) -> u32 {
        self.cpu.cpsr() >> 28
    }
}

const N: u32 = 8;
const Z: u32 = 4;
const C: u32 = 2;
const V: u32 = 1;

fn goto(addr: u32, mode: u8) -> Next {
    Next::Goto { addr: addr as u64, mode }
}

#[test]
fn arithmetic_flags() {
    // (instruction on r0 = r1 op r2, r1, r2, carry in, result, NZCV)
    let cases = [
        (0xe091_0002, 0x7fff_ffff, 1, 0, 0x8000_0000, N | V), // adds
        (0xe091_0002, 0xffff_ffff, 1, 0, 0, Z | C),
        (0xe0b1_0002, 0xffff_ffff, 0, 1, 0, Z | C), // adcs
        (0xe0b1_0002, 0x7fff_ffff, 0xffff_ffff, 1, 0x7fff_ffff, C),
        (0xe051_0002, 5, 5, 0, 0, Z | C), // subs
        (0xe051_0002, 0, 1, 0, 0xffff_ffff, N),
        (0xe051_0002, 0x8000_0000, 1, 0, 0x7fff_ffff, C | V),
        (0xe0d1_0002, 5, 5, 0, 0xffff_ffff, N), // sbcs with borrow
        (0xe0d1_0002, 5, 5, 1, 0, Z | C),
        (0xe071_0002, 1, 0x8000_0000, 0, 0x7fff_ffff, C | V), // rsbs
        (0xe0f1_0002, 5, 6, 0, 0, Z | C),                     // rscs
    ];
    for (op, a, b, c, want, flags) in cases {
        let mut r = Rig::new(&[(1, a), (2, b)]);
        r.cpu.c = c;
        r.arm(op);
        assert_eq!((r.cpu.r[0], r.nzcv()), (want, flags), "{op:08x} {a:x} {b:x} c={c}");
    }
}

#[test]
fn register_shift_amounts() {
    // movs r0, r1, <shift> r2 with carry initially set.
    let (lsl, lsr, asr, ror) = (0u32, 1, 2, 3);
    let x = 0x8000_0001;
    let cases = [
        (lsl, 0, x, 1),
        (lsl, 1, 2, 1),
        (lsl, 31, 0x8000_0000, 0),
        (lsl, 32, 0, 1),
        (lsl, 33, 0, 0),
        (lsr, 1, 0x4000_0000, 1),
        (lsr, 32, 0, 1),
        (lsr, 33, 0, 0),
        (lsr, 255, 0, 0),
        (asr, 1, 0xc000_0000, 1),
        (asr, 32, 0xffff_ffff, 1),
        (asr, 200, 0xffff_ffff, 1),
        (ror, 1, 0xc000_0000, 1),
        (ror, 32, x, 1),
        (ror, 33, 0xc000_0000, 1),
        (ror, 4, 0x1800_0000, 0),
        // Only the low byte of the amount counts.
        (lsl, 0x100, x, 1),
    ];
    for (kind, amount, want, carry) in cases {
        let mut r = Rig::new(&[(1, x), (2, amount)]);
        r.cpu.c = 1;
        r.arm(0xe1b0_0211 | kind << 5);
        assert_eq!((r.cpu.r[0], r.cpu.c), (want, carry), "shift {kind} by {amount}");
    }
}

#[test]
fn immediate_shift_special_cases() {
    // movs r0, r1, lsr #32 / asr #32 / rrx encode amount 0.
    for (kind, want, carry) in [(1, 0, 1), (2, 0xffff_ffff, 1), (3, 0x4000_0002, 0)] {
        let mut r = Rig::new(&[(1, 0x8000_0004)]);
        r.arm(0xe1b0_0001 | kind << 5);
        assert_eq!((r.cpu.r[0], r.cpu.c), (want, carry), "kind {kind}");
    }
    let mut r = Rig::new(&[(1, 2)]);
    r.cpu.c = 1;
    r.arm(0xe1b0_0061); // rrx
    assert_eq!((r.cpu.r[0], r.cpu.c), (0x8000_0001, 0));
}

#[test]
fn conditions() {
    // moveq..movle r0, #1 against all flag combinations.
    for flags in 0..16u32 {
        let (n, z, c, v) = (flags & N != 0, flags & Z != 0, flags & C != 0, flags & V != 0);
        let want =
            [z, !z, c, !c, n, !n, v, !v, c && !z, !c || z, n == v, n != v, !z && n == v, z || n != v, true, false];
        for (cond, taken) in want.into_iter().enumerate() {
            let mut r = Rig::new(&[]);
            r.cpu.set_cpsr(flags << 28 | 0x1f);
            r.arm((cond as u32) << 28 | 0x03a0_0001);
            assert_eq!(r.cpu.r[0], taken as u32, "cond {cond} flags {flags:04b}");
        }
    }
}

#[test]
fn pc_reads_and_writes() {
    let mut r = Rig::new(&[(1, 0), (2, 0x2003)]);
    r.arm(0xe1a0_000f); // mov r0, pc
    assert_eq!(r.cpu.r[0], BASE + 8);
    r.arm(0xe1a0_011f); // mov r0, pc, lsl r1
    assert_eq!(r.cpu.r[0], BASE + 12);
    r.thumb(0x4678); // mov r0, pc
    assert_eq!(r.cpu.r[0], BASE + 4);
    assert_eq!(r.arm(0xe1a0_f002), goto(0x2000, 0)); // mov pc, r2: no interworking
    assert_eq!(r.arm(0xe12f_ff12), goto(0x2002, 1)); // bx r2
    assert_eq!(r.thumb(0x4778), goto(BASE + 4, 0)); // bx pc
}

#[test]
fn misaligned_loads() {
    let mut r = Rig::new(&[(1, 0x2001)]);
    r.put(0x2000, 0x1234_80f0);
    r.arm(0xe591_0000); // ldr
    assert_eq!(r.cpu.r[0], 0xf012_3480);
    r.arm(0xe1d1_00b0); // ldrh
    assert_eq!(r.cpu.r[0], 0xf000_0080);
    r.arm(0xe1d1_00f0); // ldrsh acts as ldrsb
    assert_eq!(r.cpu.r[0], 0xffff_ff80);
    r.arm(0xe1d1_00d0); // ldrsb
    assert_eq!(r.cpu.r[0], 0xffff_ff80);
}

#[test]
fn addressing_and_writeback() {
    let mut r = Rig::new(&[(0, 7), (1, 0x2000), (2, 4)]);
    r.arm(0xe7a1_0102); // str r0, [r1, r2, lsl #2]!
    assert_eq!((r.word(0x2010), r.cpu.r[1]), (7, 0x2010));
    r.arm(0xe411_3004); // ldr r3, [r1], #-4
    assert_eq!((r.cpu.r[3], r.cpu.r[1]), (7, 0x200c));
    r.cpu.r[1] = 0x2010;
    r.arm(0xe491_1004); // ldr r1, [r1], #4: the load wins
    assert_eq!(r.cpu.r[1], 7);
}

#[test]
fn block_transfers() {
    let regs = [(0, 10), (1, 0x2000), (2, 12)];
    // All four addressing modes store ascending registers upwards.
    for (op, first, end) in [
        (0xe8a1_0005u32, 0x2000, 0x2008), // stmia
        (0xe9a1_0005, 0x2004, 0x2008),    // stmib
        (0xe821_0005, 0x1ffc, 0x1ff8),    // stmda
        (0xe921_0005, 0x1ff8, 0x1ff8),    // stmdb
    ] {
        let mut r = Rig::new(&regs);
        r.arm(op);
        assert_eq!((r.word(first), r.word(first + 4), r.cpu.r[1]), (10, 12, end), "{op:08x}");
    }
    // Base in the list: old value if first, otherwise the updated one.
    let mut r = Rig::new(&regs);
    r.arm(0xe8a1_0006); // stmia r1!, {r1, r2}
    assert_eq!(r.word(0x2000), 0x2000);
    let mut r = Rig::new(&regs);
    r.arm(0xe8a1_0003); // stmia r1!, {r0, r1}
    assert_eq!(r.word(0x2004), 0x2008);
    r.cpu.r[1] = 0x2000;
    r.arm(0xe8b1_0003); // ldmia r1!, {r0, r1}: loaded base wins
    assert_eq!(r.cpu.r[1], 0x2008);
    // Empty list stores PC and moves the base by 0x40.
    let mut r = Rig::new(&regs);
    r.arm(0xe8a1_0000);
    assert_eq!((r.word(0x2000), r.cpu.r[1]), (BASE + 12, 0x2040));
}

#[test]
fn multiplies() {
    let mut r = Rig::new(&[(1, 0xffff_fffe), (2, 3), (3, 10), (4, 1)]);
    r.arm(0xe000_0291); // mul r0, r1, r2
    assert_eq!(r.cpu.r[0], -6i32 as u32);
    r.arm(0xe020_3291); // mla r0, r1, r2, r3
    assert_eq!(r.cpu.r[0], 4);
    r.arm(0xe086_5291); // umull r5, r6, r1, r2
    assert_eq!((r.cpu.r[5], r.cpu.r[6]), (0xffff_fffa, 2));
    r.arm(0xe0d6_5291); // smulls
    assert_eq!((r.cpu.r[5], r.cpu.r[6], r.nzcv()), (0xffff_fffa, 0xffff_ffff, N));
    r.arm(0xe0f6_5291); // smlals: -6 + -6
    assert_eq!((r.cpu.r[5], r.cpu.r[6]), (0xffff_fff4, 0xffff_ffff));
}

#[test]
fn swap() {
    let mut r = Rig::new(&[(1, 0x55), (2, 0x2000)]);
    r.put(0x2000, 0xaabb_ccdd);
    r.arm(0xe102_0091); // swp r0, r1, [r2]
    assert_eq!((r.cpu.r[0], r.word(0x2000)), (0xaabb_ccdd, 0x55));
    r.arm(0xe142_1092); // swpb r1, r2, [r2]
    assert_eq!((r.cpu.r[1], r.word(0x2000)), (0x55, 0));
}

#[test]
fn modes_and_banks() {
    let mut r = Rig::new(&[(0, 0x12), (8, 88), (13, 0x100), (14, 0x200)]);
    r.arm(0xe121_f000); // msr cpsr_c, r0: IRQ mode
    assert_eq!((r.cpu.mode(), r.cpu.r[13], r.cpu.r[8]), (0x12, 0, 88));
    r.cpu.r[1] = 0x2000;
    r.arm(0xe8c1_6000); // stmia r1, {sp, lr}^ stores the user bank
    assert_eq!((r.word(0x2000), r.word(0x2004)), (0x100, 0x200));

    // Exception entry and SUBS pc, lr, #4 round-trip.
    let mut r = Rig::new(&[(14, 0x99)]);
    r.cpu.set_cpsr(0x6000_003f);
    let before = r.cpu.cpsr();
    r.cpu.enter_exception(0x12, 0x3006);
    assert_eq!((r.cpu.cpsr() & 0xff, r.cpu.mrs(true)), (0x92, before));
    assert_eq!(r.arm(0xe25e_f004), goto(0x3002, 1));
    assert_eq!((r.cpu.cpsr(), r.cpu.r[14]), (before, 0x99));

    // FIQ also banks r8-r12.
    let mut r = Rig::new(&[(8, 88)]);
    r.arm(0xe321_f011);
    assert_eq!(r.cpu.r[8], 0);
    r.arm(0xe321_f01f);
    assert_eq!(r.cpu.r[8], 88);
}

#[test]
fn thumb_specifics() {
    let mut r = Rig::new(&[(0, 5), (13, 0x3000), (14, 0x1235)]);
    r.thumb(0x4240); // negs r0, r0
    assert_eq!((r.cpu.r[0], r.nzcv()), (-5i32 as u32, N));
    r.thumb(0xb501); // push {r0, lr}
    assert_eq!((r.cpu.r[13], r.word(0x2ffc)), (0x2ff8, 0x1235));
    assert_eq!(r.thumb(0xbd01), goto(0x1234, 1)); // pop {r0, pc}
                                                  // The PC base of literal loads and ADR is word aligned.
    r.put(BASE as usize, 0xa001_0000);
    let i = ARM7TDMI.lift(&Code(&r.mem), CodeAddr::new(BASE as u64 + 2, 1)).unwrap();
    Evaluator::default().step(&i, &mut r);
    assert_eq!(r.cpu.r[0], BASE + 8);
}

#[test]
fn thumb_bl_pair_equals_halves() {
    let mut r = Rig::new(&[]);
    r.put(BASE as usize, 0xf802_f7ff); // bl
    let at = CodeAddr::new(BASE as u64, 1);
    let joined = ARM7TDMI.lift(&Code(&r.mem), at).unwrap();
    assert_eq!(joined.size, 4);
    let want = Evaluator::default().step(&joined, &mut r);
    let lr = r.cpu.r[14];
    assert_eq!(lr, BASE + 4 | 1);

    r.put(BASE as usize, 0x0000_f7ff);
    r.exec(&ARM7TDMI, 1);
    r.put(BASE as usize, 0xf802_0000);
    let low = ARM7TDMI.lift(&Code(&r.mem), at.offset(2)).unwrap();
    assert_eq!(Evaluator::default().step(&low, &mut r), want);
    assert_eq!(r.cpu.r[14], lr);
}

#[test]
fn traps() {
    let mut r = Rig::new(&[]);
    assert!(matches!(r.arm(0xef06_0000), Next::Syscall { name: lift::SWI, arg: 0x60000, .. }));
    assert!(matches!(r.thumb(0xdf06), Next::Syscall { name: lift::SWI, arg: 6, .. }));
    assert!(matches!(r.arm(0xe7f0_00f0), Next::Syscall { name: lift::UNDEFINED, .. }));
    assert!(matches!(r.arm(0xee01_0f10), Next::Syscall { name: lift::UNDEFINED, .. }));
    // mcr
}

/// A newer core adds a layer in front and inherits everything else.
#[test]
fn extension_layers_only_define_what_they_add() {
    static CLZ: CustomOp = CustomOp {
        name: "clz",
        lift: |c, raw| {
            let mut v = c.read((raw & 15) as u8);
            // Binary search for the leading one.
            let mut n = Val::i32(0);
            for s in [16u32, 8, 4, 2, 1] {
                let small = c.b.cmp(CmpOp::Ult, v, Val::i32(1 << (32 - s)));
                let shifted = c.b.bin(BinOp::Shl, v, Val::i32(s));
                let more = c.b.add(n, Val::i32(s));
                v = c.b.select(small, shifted, v);
                n = c.b.select(small, more, n);
            }
            let zero = c.b.is_zero(v);
            let n = c.b.select(zero, Val::i32(32), n);
            c.write((raw >> 12 & 15) as u8, n);
            Flow::Next
        },
        operands: |raw| format!("r{}, r{}", raw >> 12 & 15, raw & 15),
    };
    struct Clz;
    impl Extension for Clz {
        fn name(&self) -> &'static str {
            "CLZ"
        }
        fn decode(&self, bits: Encoding, addr: u32) -> Option<Insn> {
            match bits {
                Encoding::Arm(raw) if raw & 0x0fff_0ff0 == 0x016f_0f10 => {
                    let cond = Cond::from_bits(raw >> 28);
                    Some(Insn { addr, size: 4, thumb: false, cond, op: Op::Custom { def: &CLZ, raw } })
                }
                _ => None,
            }
        }
    }
    static NEWER: ArmCpu = ArmCpu { isa: Isa::Arm, layers: &[&Clz, &ThumbV1, &ArmV4] };

    let clz = 0xe16f_0f11; // clz r0, r1
    for (x, want) in [(0u32, 32), (1, 31), (0x8000_0000, 0), (0x00ff_0000, 8)] {
        let mut r = Rig::new(&[(1, x)]);
        r.put(BASE as usize, clz);
        r.exec(&NEWER, 0);
        assert_eq!(r.cpu.r[0], want, "clz {x:#x}");
    }
    let mut r = Rig::new(&[(1, 2), (2, 3)]);
    assert!(matches!(r.arm(clz), Next::Syscall { name: lift::UNDEFINED, .. }));
    r.put(BASE as usize, 0xe081_0002); // inherited: add r0, r1, r2
    r.exec(&NEWER, 0);
    assert_eq!(r.cpu.r[0], 5);
}
