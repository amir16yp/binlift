//! The MMX, SSE and AVX families as data: every instruction is an opcode map,
//! an opcode, a mandatory prefix, operands, and a [`Shape`] that says how lanes
//! move. The arithmetic on lanes is in [`crate::helpers::vector`].
//!
//! Most SSE instructions have a VEX form, which [`lookup`] derives: it works on
//! 128 or 256 bits and, where [`Shape`] combines two operands, names the first
//! source separately from the destination (`H` in the operand list).

use crate::helpers::vector::Code::{self, *};
use crate::Level::{self, *};
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// `d = f(a, b)` on each 64-bit part.
    Bin(Code),
    /// `d = f(s)` on each 64-bit part.
    Un(Code),
    /// `f(a, b)` on the low lane of this many bits; the rest comes from `a`.
    Scalar(Code, u8),
    /// Like [`Shape::Scalar`], with `f(b)`.
    ScalarUn(Code, u8),
    /// Shift each part by a count from the low 64 bits of `b`, or an immediate.
    ShiftAll(Code),
    /// Shift each 128-bit lane by an immediate number of bytes.
    ByteShift {
        left: bool,
    },
    /// Interleave elements of this width from the low or high halves of each
    /// 128-bit lane.
    Unpack {
        bits: u8,
        high: bool,
    },
    /// Narrow the elements of `a`, then of `b`.
    Pack(Code),
    /// Combine neighbouring elements of `a`, then of `b`.
    Horizontal(Code),
    /// Copy the whole operand.
    Move,
    /// `movd` / `movq`: copy the low bits and clear the rest.
    MoveZero(u8),
    /// `movss` / `movsd`: between registers merge the low lane, from memory
    /// clear the upper ones, to memory store the low one.
    MoveScalar(u8),
    /// 64 bits from the low or high half of `b` into a half of `a`.
    MoveHalf {
        from_high: bool,
        to_high: bool,
    },
    DupLow,
    DupEven,
    DupOdd,
    /// The top bit of each element, into a general register.
    Mask(u8),
    Insert(u8),
    Extract(u8),
    InsertSingle,
    /// Four elements picked by an immediate: `pshufd`, `pshufw`.
    Shuffle(u8),
    /// `pshuflw` and `pshufhw`.
    ShuffleHalf {
        high: bool,
    },
    /// `shufps` (32) and `shufpd` (64).
    ShuffleTwo(u8),
    /// Set EFLAGS from the comparison of the low lanes.
    Comi(Code),
    /// Compare lanes by the predicate in the immediate.
    Compare(Code),
    CompareScalar(Code, u8),
    /// Each 32-bit element of `s` to one in `d`.
    Convert(Code),
    /// 32-bit elements to 64-bit ones.
    Widen(Code),
    /// 64-bit elements to 32-bit ones.
    Narrow(Code),
    /// A scalar float to a general register.
    ToInt(Code, u8),
    /// A general register or memory to a scalar float.
    FromInt(Code, u8),
    /// Store the bytes of `d` whose mask byte in `s` has its top bit set, at
    /// the address in DI.
    MaskedStore,
    /// Bytes of `a` picked by those of `b`.
    ShuffleBytes,
    /// A window of `a:b`, at an immediate byte offset.
    AlignRight,
    /// Sign- or zero-extend the low elements of `s`.
    Extend {
        signed: bool,
        from: u8,
        to: u8,
    },
    /// `ZF` from `a & b`, `CF` from `!a & b`, over the bits in the mask.
    Test(u64),
    /// Elements of this width from `b` where the immediate has a bit set.
    Blend(u8),
    /// The same, where the top bit of the mask register's element is set.
    BlendBy(u8),
    Round(Code),
    RoundScalar(Code, u8),
    /// Dot product of elements of this width.
    Dot(u8),
    SumDifferences,
    MinPosition,
    /// `pcmpXstrY`: whether the lengths are in EAX and EDX, and whether the
    /// result is an index in ECX rather than a mask in XMM0.
    Strings {
        explicit: bool,
        index: bool,
    },
    /// One AES round: the state in `a`, the round key in `b`.
    Aes(Code),
    AesInverseMix,
    AesKeyAssist,
    CarrylessMultiply,
    /// One element of `s` to all of the destination.
    Broadcast(u8),
    /// `vperm2f128`: each half picked from those of both operands.
    Permute2,
    InsertLane,
    ExtractLane,
    /// Four quadwords picked by an immediate.
    PermuteQuads,
    /// Eight doublewords of `b` picked by those of `a`.
    PermuteDoubles,
    /// Elements of each 128-bit lane picked by an immediate.
    PermuteImmediate(u8),
    /// The same, picked by the elements of `b`.
    PermuteVariable(Code),
    /// Elements whose mask element has its top bit set, to or from memory.
    MaskMove {
        bits: u8,
        store: bool,
    },
    /// Elements at addresses given by a vector of indices.
    Gather {
        index: u8,
        element: u8,
    },
    /// Fused multiply-add. The order says which operands are multiplied:
    /// 132, 213 or 231. The rest is the parameter of the [`Code`].
    Fma {
        code: Code,
        order: u16,
        negate: u8,
        scalar: bool,
    },
    HalfToSingle,
    SingleToHalf,
    ZeroUpper,
}

impl Shape {
    /// Whether the VEX form names a first source besides the destination.
    fn has_first_source(self, memory: bool) -> bool {
        use Shape::*;
        match self {
            Bin(_) | Scalar(..) | ScalarUn(..) | ShiftAll(_) | ByteShift { .. } | Unpack { .. } | Pack(_) => true,
            Horizontal(_) | Insert(_) | InsertSingle | ShuffleTwo(_) | Compare(_) | CompareScalar(..) => true,
            FromInt(..) | ShuffleBytes | AlignRight | Blend(_) | RoundScalar(..) | Dot(_) | SumDifferences => true,
            Aes(_) | CarrylessMultiply => true,
            MoveScalar(_) => !memory,
            _ => false,
        }
    }
}

#[derive(PartialEq, Eq, Debug)]
pub struct Simd {
    pub name: &'static str,
    pub shape: Shape,
    pub level: Level,
}

/// Which mandatory prefix selects the instruction, in the order of VEX.pp.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum P {
    No,
    P66,
    F3,
    F2,
}

/// The encodings an instruction has.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Encoding {
    Legacy,
    /// Legacy, and VEX with 128 or 256 bits.
    Both,
    /// VEX only.
    Vex,
}

struct Row {
    /// 1 for `0F`, 2 for `0F 38`, 3 for `0F 3A`.
    map: u8,
    opcode: u8,
    prefix: P,
    /// Required ModRM.reg, for groups.
    group: Option<u8>,
    /// Required form of the ModRM byte: memory or register.
    memory: Option<bool>,
    /// Required REX.W or VEX.W.
    wide: Option<bool>,
    /// Required VEX.L.
    long: Option<bool>,
    /// Whether the 256-bit form came with AVX2 rather than AVX.
    integer: bool,
    encoding: Encoding,
    args: &'static str,
    simd: Simd,
}

/// Operand lists name MMX registers.
fn is_mmx(args: &str) -> bool {
    args.split(' ').any(|a| matches!(a, "P" | "N" | "Q" | "Qd"))
}

fn row(map: u8, opcode: u8, prefix: P, name: &'static str, args: &'static str, shape: Shape, level: Level) -> Row {
    let encoding = if level >= SandyBridge {
        Encoding::Vex
    } else if is_mmx(args) {
        Encoding::Legacy
    } else {
        Encoding::Both
    };
    let simd = Simd { name, shape, level };
    Row { map, opcode, prefix, group: None, memory: None, wide: None, long: None, integer: false, encoding, args, simd }
}

impl Row {
    fn mem(mut self) -> Row {
        self.memory = Some(true);
        self
    }
    fn reg(mut self) -> Row {
        self.memory = Some(false);
        self
    }
    fn grp(mut self, g: u8) -> Row {
        self.group = Some(g);
        self.memory = Some(false);
        self
    }
    fn w(mut self, w: bool) -> Row {
        self.wide = Some(w);
        self
    }
    /// Has no VEX form.
    fn legacy(mut self) -> Row {
        self.encoding = Encoding::Legacy;
        self
    }
    /// Only with 256 bits.
    fn ymm(mut self) -> Row {
        self.long = Some(true);
        self
    }
    /// Only with 128 bits.
    fn xmm(mut self) -> Row {
        self.long = Some(false);
        self
    }
    fn int(mut self) -> Row {
        self.integer = true;
        self
    }
}

/// An integer operation that exists for MMX and, with `66`, for XMM.
fn both(t: &mut Vec<Row>, map: u8, op: u8, name: &'static str, shape: Shape, mmx: Level) {
    let xmm = mmx.max(if map == 1 { Pentium4 } else { Core2 });
    t.push(row(map, op, P::No, name, "P Q", shape, mmx));
    t.push(row(map, op, P::P66, name, "V W", shape, xmm).int());
}

/// An integer operation on XMM registers, from SSE4 on.
fn xmm_only(t: &mut Vec<Row>, map: u8, op: u8, name: &'static str, args: &'static str, shape: Shape, level: Level) {
    t.push(row(map, op, P::P66, name, args, shape, level).int());
}

fn legacy_maps(t: &mut Vec<Row>) {
    #[rustfmt::skip]
    let integer: [(u8, &str, Shape, Level); 47] = [
        (0x60, "punpcklbw", Shape::Unpack { bits: 8, high: false }, PentiumMmx),
        (0x61, "punpcklwd", Shape::Unpack { bits: 16, high: false }, PentiumMmx),
        (0x62, "punpckldq", Shape::Unpack { bits: 32, high: false }, PentiumMmx),
        (0x63, "packsswb", Shape::Pack(PackSsWb), PentiumMmx),
        (0x64, "pcmpgtb", Shape::Bin(CmpGtB), PentiumMmx),
        (0x65, "pcmpgtw", Shape::Bin(CmpGtW), PentiumMmx),
        (0x66, "pcmpgtd", Shape::Bin(CmpGtD), PentiumMmx),
        (0x67, "packuswb", Shape::Pack(PackUsWb), PentiumMmx),
        (0x68, "punpckhbw", Shape::Unpack { bits: 8, high: true }, PentiumMmx),
        (0x69, "punpckhwd", Shape::Unpack { bits: 16, high: true }, PentiumMmx),
        (0x6a, "punpckhdq", Shape::Unpack { bits: 32, high: true }, PentiumMmx),
        (0x6b, "packssdw", Shape::Pack(PackSsDw), PentiumMmx),
        (0x74, "pcmpeqb", Shape::Bin(CmpEqB), PentiumMmx),
        (0x75, "pcmpeqw", Shape::Bin(CmpEqW), PentiumMmx),
        (0x76, "pcmpeqd", Shape::Bin(CmpEqD), PentiumMmx),
        (0xd4, "paddq", Shape::Bin(AddQ), Pentium4),
        (0xd5, "pmullw", Shape::Bin(MulLoW), PentiumMmx),
        (0xd8, "psubusb", Shape::Bin(SubUsB), PentiumMmx),
        (0xd9, "psubusw", Shape::Bin(SubUsW), PentiumMmx),
        (0xda, "pminub", Shape::Bin(MinUb), Pentium3),
        (0xdb, "pand", Shape::Bin(And), PentiumMmx),
        (0xdc, "paddusb", Shape::Bin(AddUsB), PentiumMmx),
        (0xdd, "paddusw", Shape::Bin(AddUsW), PentiumMmx),
        (0xde, "pmaxub", Shape::Bin(MaxUb), Pentium3),
        (0xdf, "pandn", Shape::Bin(AndNot), PentiumMmx),
        (0xe0, "pavgb", Shape::Bin(AvgB), Pentium3),
        (0xe3, "pavgw", Shape::Bin(AvgW), Pentium3),
        (0xe4, "pmulhuw", Shape::Bin(MulHiUw), Pentium3),
        (0xe5, "pmulhw", Shape::Bin(MulHiW), PentiumMmx),
        (0xe8, "psubsb", Shape::Bin(SubSB), PentiumMmx),
        (0xe9, "psubsw", Shape::Bin(SubSW), PentiumMmx),
        (0xea, "pminsw", Shape::Bin(MinSw), Pentium3),
        (0xeb, "por", Shape::Bin(Or), PentiumMmx),
        (0xec, "paddsb", Shape::Bin(AddSB), PentiumMmx),
        (0xed, "paddsw", Shape::Bin(AddSW), PentiumMmx),
        (0xee, "pmaxsw", Shape::Bin(MaxSw), Pentium3),
        (0xef, "pxor", Shape::Bin(Xor), PentiumMmx),
        (0xf4, "pmuludq", Shape::Bin(MulUdq), Pentium4),
        (0xf5, "pmaddwd", Shape::Bin(MaddWd), PentiumMmx),
        (0xf6, "psadbw", Shape::Bin(SadBw), Pentium3),
        (0xf8, "psubb", Shape::Bin(SubB), PentiumMmx),
        (0xf9, "psubw", Shape::Bin(SubW), PentiumMmx),
        (0xfa, "psubd", Shape::Bin(SubD), PentiumMmx),
        (0xfb, "psubq", Shape::Bin(SubQ), Pentium4),
        (0xfc, "paddb", Shape::Bin(AddB), PentiumMmx),
        (0xfd, "paddw", Shape::Bin(AddW), PentiumMmx),
        (0xfe, "paddd", Shape::Bin(AddD), PentiumMmx),
    ];
    for (op, name, shape, level) in integer {
        both(t, 1, op, name, shape, level);
    }

    for (op, name, code) in [
        (0xd1, "psrlw", SrlW),
        (0xd2, "psrld", SrlD),
        (0xd3, "psrlq", SrlQ),
        (0xe1, "psraw", SraW),
        (0xe2, "psrad", SraD),
        (0xf1, "psllw", SllW),
        (0xf2, "pslld", SllD),
        (0xf3, "psllq", SllQ),
    ] {
        t.push(row(1, op, P::No, name, "P Q", Shape::ShiftAll(code), PentiumMmx));
        // The count is in an XMM register even for YMM operands.
        t.push(row(1, op, P::P66, name, "V Wx", Shape::ShiftAll(code), Pentium4).int());
    }
    for (op, group, name, code) in [
        (0x71, 2, "psrlw", SrlW),
        (0x71, 4, "psraw", SraW),
        (0x71, 6, "psllw", SllW),
        (0x72, 2, "psrld", SrlD),
        (0x72, 4, "psrad", SraD),
        (0x72, 6, "pslld", SllD),
        (0x73, 2, "psrlq", SrlQ),
        (0x73, 6, "psllq", SllQ),
    ] {
        t.push(row(1, op, P::No, name, "N Ib", Shape::ShiftAll(code), PentiumMmx).grp(group));
        t.push(row(1, op, P::P66, name, "U Ib", Shape::ShiftAll(code), Pentium4).grp(group).int());
    }
    t.push(row(1, 0x73, P::P66, "psrldq", "U Ib", Shape::ByteShift { left: false }, Pentium4).grp(3).int());
    t.push(row(1, 0x73, P::P66, "pslldq", "U Ib", Shape::ByteShift { left: true }, Pentium4).grp(7).int());

    for (op, name, codes) in [
        (0x58, ["addps", "addpd", "addss", "addsd"], [AddPs, AddPd, AddSs, AddSd]),
        (0x59, ["mulps", "mulpd", "mulss", "mulsd"], [MulPs, MulPd, MulSs, MulSd]),
        (0x5c, ["subps", "subpd", "subss", "subsd"], [SubPs, SubPd, SubSs, SubSd]),
        (0x5d, ["minps", "minpd", "minss", "minsd"], [MinPs, MinPd, MinSs, MinSd]),
        (0x5e, ["divps", "divpd", "divss", "divsd"], [DivPs, DivPd, DivSs, DivSd]),
        (0x5f, ["maxps", "maxpd", "maxss", "maxsd"], [MaxPs, MaxPd, MaxSs, MaxSd]),
    ] {
        t.push(row(1, op, P::No, name[0], "V W", Shape::Bin(codes[0]), Pentium3));
        t.push(row(1, op, P::P66, name[1], "V W", Shape::Bin(codes[1]), Pentium4));
        t.push(row(1, op, P::F3, name[2], "V Wd", Shape::Scalar(codes[2], 32), Pentium3));
        t.push(row(1, op, P::F2, name[3], "V Wq", Shape::Scalar(codes[3], 64), Pentium4));
    }

    let low_from_low = Shape::MoveHalf { from_high: false, to_high: false };
    let low_from_high = Shape::MoveHalf { from_high: true, to_high: false };
    let high_from_low = Shape::MoveHalf { from_high: false, to_high: true };
    t.extend([
        // Moves.
        row(1, 0x10, P::No, "movups", "V W", Shape::Move, Pentium3),
        row(1, 0x10, P::P66, "movupd", "V W", Shape::Move, Pentium4),
        row(1, 0x10, P::F3, "movss", "V Wd", Shape::MoveScalar(32), Pentium3),
        row(1, 0x10, P::F2, "movsd", "V Wq", Shape::MoveScalar(64), Pentium4),
        row(1, 0x11, P::No, "movups", "W V", Shape::Move, Pentium3),
        row(1, 0x11, P::P66, "movupd", "W V", Shape::Move, Pentium4),
        row(1, 0x11, P::F3, "movss", "Wd V", Shape::MoveScalar(32), Pentium3),
        row(1, 0x11, P::F2, "movsd", "Wq V", Shape::MoveScalar(64), Pentium4),
        row(1, 0x12, P::No, "movlps", "V H Mq", low_from_low, Pentium3).mem().xmm(),
        row(1, 0x12, P::No, "movhlps", "V H U", low_from_high, Pentium3).reg().xmm(),
        row(1, 0x12, P::P66, "movlpd", "V H Mq", low_from_low, Pentium4).mem().xmm(),
        row(1, 0x12, P::F3, "movsldup", "V W", Shape::DupEven, Prescott),
        row(1, 0x12, P::F2, "movddup", "V Wq", Shape::DupLow, Prescott).xmm(),
        row(1, 0x12, P::F2, "movddup", "V W", Shape::DupLow, Prescott).ymm(),
        row(1, 0x13, P::No, "movlps", "Mq V", low_from_low, Pentium3).mem().xmm(),
        row(1, 0x13, P::P66, "movlpd", "Mq V", low_from_low, Pentium4).mem().xmm(),
        row(1, 0x14, P::No, "unpcklps", "V W", Shape::Unpack { bits: 32, high: false }, Pentium3),
        row(1, 0x14, P::P66, "unpcklpd", "V W", Shape::Unpack { bits: 64, high: false }, Pentium4),
        row(1, 0x15, P::No, "unpckhps", "V W", Shape::Unpack { bits: 32, high: true }, Pentium3),
        row(1, 0x15, P::P66, "unpckhpd", "V W", Shape::Unpack { bits: 64, high: true }, Pentium4),
        row(1, 0x16, P::No, "movhps", "V H Mq", high_from_low, Pentium3).mem().xmm(),
        row(1, 0x16, P::No, "movlhps", "V H U", high_from_low, Pentium3).reg().xmm(),
        row(1, 0x16, P::P66, "movhpd", "V H Mq", high_from_low, Pentium4).mem().xmm(),
        row(1, 0x16, P::F3, "movshdup", "V W", Shape::DupOdd, Prescott),
        row(1, 0x17, P::No, "movhps", "Mq V", low_from_high, Pentium3).mem().xmm(),
        row(1, 0x17, P::P66, "movhpd", "Mq V", low_from_high, Pentium4).mem().xmm(),
        row(1, 0x28, P::No, "movaps", "V W", Shape::Move, Pentium3),
        row(1, 0x28, P::P66, "movapd", "V W", Shape::Move, Pentium4),
        row(1, 0x29, P::No, "movaps", "W V", Shape::Move, Pentium3),
        row(1, 0x29, P::P66, "movapd", "W V", Shape::Move, Pentium4),
        row(1, 0x2b, P::No, "movntps", "Mx V", Shape::Move, Pentium3).mem(),
        row(1, 0x2b, P::P66, "movntpd", "Mx V", Shape::Move, Pentium4).mem(),
        row(1, 0x50, P::No, "movmskps", "Gy U", Shape::Mask(32), Pentium3),
        row(1, 0x50, P::P66, "movmskpd", "Gy U", Shape::Mask(64), Pentium4),
        row(1, 0x6c, P::P66, "punpcklqdq", "V W", Shape::Unpack { bits: 64, high: false }, Pentium4).int(),
        row(1, 0x6d, P::P66, "punpckhqdq", "V W", Shape::Unpack { bits: 64, high: true }, Pentium4).int(),
        row(1, 0x6e, P::No, "movd", "P Ey", Shape::MoveZero(32), PentiumMmx),
        row(1, 0x6e, P::P66, "movd", "V Ey", Shape::MoveZero(32), Pentium4).xmm(),
        row(1, 0x6f, P::No, "movq", "P Q", Shape::Move, PentiumMmx),
        row(1, 0x6f, P::P66, "movdqa", "V W", Shape::Move, Pentium4),
        row(1, 0x6f, P::F3, "movdqu", "V W", Shape::Move, Pentium4),
        row(1, 0x7e, P::No, "movd", "Ey P", Shape::MoveZero(32), PentiumMmx),
        row(1, 0x7e, P::P66, "movd", "Ey V", Shape::MoveZero(32), Pentium4).xmm(),
        row(1, 0x7e, P::F3, "movq", "V Wq", Shape::MoveZero(64), Pentium4).xmm(),
        row(1, 0x7f, P::No, "movq", "Q P", Shape::Move, PentiumMmx),
        row(1, 0x7f, P::P66, "movdqa", "W V", Shape::Move, Pentium4),
        row(1, 0x7f, P::F3, "movdqu", "W V", Shape::Move, Pentium4),
        row(1, 0xd6, P::P66, "movq", "Wq V", Shape::MoveZero(64), Pentium4).xmm(),
        row(1, 0xd6, P::F3, "movq2dq", "V N", Shape::MoveZero(64), Pentium4).reg(),
        row(1, 0xd6, P::F2, "movdq2q", "P U", Shape::Move, Pentium4).reg(),
        row(1, 0xe7, P::No, "movntq", "Q P", Shape::Move, Pentium3).mem(),
        row(1, 0xe7, P::P66, "movntdq", "Mx V", Shape::Move, Pentium4).mem(),
        row(1, 0xf0, P::F2, "lddqu", "V Mx", Shape::Move, Prescott).mem(),
        row(1, 0xf7, P::No, "maskmovq", "P N", Shape::MaskedStore, Pentium3).reg(),
        row(1, 0xf7, P::P66, "maskmovdqu", "V U", Shape::MaskedStore, Pentium4).reg().xmm(),
        // Shuffles and element access.
        row(1, 0x70, P::No, "pshufw", "P Q Ib", Shape::Shuffle(16), Pentium3),
        row(1, 0x70, P::P66, "pshufd", "V W Ib", Shape::Shuffle(32), Pentium4).int(),
        row(1, 0x70, P::F3, "pshufhw", "V W Ib", Shape::ShuffleHalf { high: true }, Pentium4).int(),
        row(1, 0x70, P::F2, "pshuflw", "V W Ib", Shape::ShuffleHalf { high: false }, Pentium4).int(),
        row(1, 0xc6, P::No, "shufps", "V W Ib", Shape::ShuffleTwo(32), Pentium3),
        row(1, 0xc6, P::P66, "shufpd", "V W Ib", Shape::ShuffleTwo(64), Pentium4),
        row(1, 0xc4, P::No, "pinsrw", "P Ew Ib", Shape::Insert(16), Pentium3),
        row(1, 0xc4, P::P66, "pinsrw", "V Ew Ib", Shape::Insert(16), Pentium4).xmm(),
        row(1, 0xc5, P::No, "pextrw", "Gy N Ib", Shape::Extract(16), Pentium3).reg(),
        row(1, 0xc5, P::P66, "pextrw", "Gy U Ib", Shape::Extract(16), Pentium4).reg().xmm(),
        row(1, 0xd7, P::No, "pmovmskb", "Gy N", Shape::Mask(8), Pentium3).reg(),
        row(1, 0xd7, P::P66, "pmovmskb", "Gy U", Shape::Mask(8), Pentium4).reg().int(),
        // Logic.
        row(1, 0x54, P::No, "andps", "V W", Shape::Bin(And), Pentium3),
        row(1, 0x54, P::P66, "andpd", "V W", Shape::Bin(And), Pentium4),
        row(1, 0x55, P::No, "andnps", "V W", Shape::Bin(AndNot), Pentium3),
        row(1, 0x55, P::P66, "andnpd", "V W", Shape::Bin(AndNot), Pentium4),
        row(1, 0x56, P::No, "orps", "V W", Shape::Bin(Or), Pentium3),
        row(1, 0x56, P::P66, "orpd", "V W", Shape::Bin(Or), Pentium4),
        row(1, 0x57, P::No, "xorps", "V W", Shape::Bin(Xor), Pentium3),
        row(1, 0x57, P::P66, "xorpd", "V W", Shape::Bin(Xor), Pentium4),
        // Square roots and reciprocals.
        row(1, 0x51, P::No, "sqrtps", "V W", Shape::Un(SqrtPs), Pentium3),
        row(1, 0x51, P::P66, "sqrtpd", "V W", Shape::Un(SqrtPd), Pentium4),
        row(1, 0x51, P::F3, "sqrtss", "V Wd", Shape::ScalarUn(SqrtSs, 32), Pentium3),
        row(1, 0x51, P::F2, "sqrtsd", "V Wq", Shape::ScalarUn(SqrtSd, 64), Pentium4),
        row(1, 0x52, P::No, "rsqrtps", "V W", Shape::Un(RsqrtPs), Pentium3),
        row(1, 0x52, P::F3, "rsqrtss", "V Wd", Shape::ScalarUn(RsqrtSs, 32), Pentium3),
        row(1, 0x53, P::No, "rcpps", "V W", Shape::Un(RcpPs), Pentium3),
        row(1, 0x53, P::F3, "rcpss", "V Wd", Shape::ScalarUn(RcpSs, 32), Pentium3),
        // Horizontal and alternating.
        row(1, 0x7c, P::P66, "haddpd", "V W", Shape::Horizontal(AddPd), Prescott),
        row(1, 0x7c, P::F2, "haddps", "V W", Shape::Horizontal(AddPs), Prescott),
        row(1, 0x7d, P::P66, "hsubpd", "V W", Shape::Horizontal(SubPd), Prescott),
        row(1, 0x7d, P::F2, "hsubps", "V W", Shape::Horizontal(SubPs), Prescott),
        row(1, 0xd0, P::P66, "addsubpd", "V W", Shape::Bin(AddSubPd), Prescott),
        row(1, 0xd0, P::F2, "addsubps", "V W", Shape::Bin(AddSubPs), Prescott),
        // Comparisons.
        row(1, 0x2e, P::No, "ucomiss", "V Wd", Shape::Comi(UcomiSs), Pentium3),
        row(1, 0x2e, P::P66, "ucomisd", "V Wq", Shape::Comi(UcomiSd), Pentium4),
        row(1, 0x2f, P::No, "comiss", "V Wd", Shape::Comi(ComiSs), Pentium3),
        row(1, 0x2f, P::P66, "comisd", "V Wq", Shape::Comi(ComiSd), Pentium4),
        row(1, 0xc2, P::No, "cmpps", "V W Ib", Shape::Compare(CmpPs), Pentium3),
        row(1, 0xc2, P::P66, "cmppd", "V W Ib", Shape::Compare(CmpPd), Pentium4),
        row(1, 0xc2, P::F3, "cmpss", "V Wd Ib", Shape::CompareScalar(CmpSs, 32), Pentium3),
        row(1, 0xc2, P::F2, "cmpsd", "V Wq Ib", Shape::CompareScalar(CmpSd, 64), Pentium4),
        // Conversions.
        row(1, 0x2a, P::No, "cvtpi2ps", "V Q", Shape::Convert(I32ToF32), Pentium3),
        row(1, 0x2a, P::P66, "cvtpi2pd", "V Q", Shape::Widen(I32ToF64), Pentium4),
        row(1, 0x2a, P::F3, "cvtsi2ss", "V Ey", Shape::FromInt(IntToSs, 32), Pentium3),
        row(1, 0x2a, P::F2, "cvtsi2sd", "V Ey", Shape::FromInt(IntToSd, 64), Pentium4),
        row(1, 0x2c, P::No, "cvttps2pi", "P Wq", Shape::Convert(F32ToI32Trunc), Pentium3),
        row(1, 0x2c, P::P66, "cvttpd2pi", "P W", Shape::Narrow(F64ToI32Trunc), Pentium4),
        row(1, 0x2c, P::F3, "cvttss2si", "Gy Wd", Shape::ToInt(SsToIntTrunc, 32), Pentium3),
        row(1, 0x2c, P::F2, "cvttsd2si", "Gy Wq", Shape::ToInt(SdToIntTrunc, 64), Pentium4),
        row(1, 0x2d, P::No, "cvtps2pi", "P Wq", Shape::Convert(F32ToI32), Pentium3),
        row(1, 0x2d, P::P66, "cvtpd2pi", "P W", Shape::Narrow(F64ToI32), Pentium4),
        row(1, 0x2d, P::F3, "cvtss2si", "Gy Wd", Shape::ToInt(SsToInt, 32), Pentium3),
        row(1, 0x2d, P::F2, "cvtsd2si", "Gy Wq", Shape::ToInt(SdToInt, 64), Pentium4),
        row(1, 0x5a, P::No, "cvtps2pd", "V Wh", Shape::Widen(F32ToF64), Pentium4),
        row(1, 0x5a, P::P66, "cvtpd2ps", "Vx W", Shape::Narrow(F64ToF32), Pentium4),
        row(1, 0x5a, P::F3, "cvtss2sd", "V Wd", Shape::ScalarUn(SsToSd, 64), Pentium4),
        row(1, 0x5a, P::F2, "cvtsd2ss", "V Wq", Shape::ScalarUn(SdToSs, 32), Pentium4),
        row(1, 0x5b, P::No, "cvtdq2ps", "V W", Shape::Convert(I32ToF32), Pentium4),
        row(1, 0x5b, P::P66, "cvtps2dq", "V W", Shape::Convert(F32ToI32), Pentium4),
        row(1, 0x5b, P::F3, "cvttps2dq", "V W", Shape::Convert(F32ToI32Trunc), Pentium4),
        row(1, 0xe6, P::P66, "cvttpd2dq", "Vx W", Shape::Narrow(F64ToI32Trunc), Pentium4),
        row(1, 0xe6, P::F3, "cvtdq2pd", "V Wh", Shape::Widen(I32ToF64), Pentium4),
        row(1, 0xe6, P::F2, "cvtpd2dq", "Vx W", Shape::Narrow(F64ToI32), Pentium4),
        row(1, 0x77, P::No, "vzeroupper", "", Shape::ZeroUpper, SandyBridge).xmm(),
        row(1, 0x77, P::No, "vzeroall", "", Shape::ZeroUpper, SandyBridge).ymm(),
    ]);
}

/// SSSE3, SSE4, AES and PCLMULQDQ, with their VEX forms.
fn extension_maps(t: &mut Vec<Row>) {
    for (op, name, shape) in [
        (0x00, "pshufb", Shape::ShuffleBytes),
        (0x01, "phaddw", Shape::Horizontal(HAddW)),
        (0x02, "phaddd", Shape::Horizontal(HAddD)),
        (0x03, "phaddsw", Shape::Horizontal(HAddSw)),
        (0x04, "pmaddubsw", Shape::Bin(MaddUbSw)),
        (0x05, "phsubw", Shape::Horizontal(HSubW)),
        (0x06, "phsubd", Shape::Horizontal(HSubD)),
        (0x07, "phsubsw", Shape::Horizontal(HSubSw)),
        (0x08, "psignb", Shape::Bin(SignB)),
        (0x09, "psignw", Shape::Bin(SignW)),
        (0x0a, "psignd", Shape::Bin(SignD)),
        (0x0b, "pmulhrsw", Shape::Bin(MulHrSw)),
    ] {
        both(t, 2, op, name, shape, Core2);
    }
    for (op, name, code) in [(0x1c, "pabsb", AbsB), (0x1d, "pabsw", AbsW), (0x1e, "pabsd", AbsD)] {
        both(t, 2, op, name, Shape::Un(code), Core2);
    }
    t.push(row(3, 0x0f, P::No, "palignr", "P Q Ib", Shape::AlignRight, Core2));
    t.push(row(3, 0x0f, P::P66, "palignr", "V W Ib", Shape::AlignRight, Core2).int());

    // SSE4.1.
    for (op, name, shape) in [
        (0x28, "pmuldq", Shape::Bin(MulDq)),
        (0x29, "pcmpeqq", Shape::Bin(CmpEqQ)),
        (0x2b, "packusdw", Shape::Pack(PackUsDw)),
        (0x38, "pminsb", Shape::Bin(MinSb)),
        (0x39, "pminsd", Shape::Bin(MinSd32)),
        (0x3a, "pminuw", Shape::Bin(MinUw)),
        (0x3b, "pminud", Shape::Bin(MinUd)),
        (0x3c, "pmaxsb", Shape::Bin(MaxSb)),
        (0x3d, "pmaxsd", Shape::Bin(MaxSd32)),
        (0x3e, "pmaxuw", Shape::Bin(MaxUw)),
        (0x3f, "pmaxud", Shape::Bin(MaxUd)),
        (0x40, "pmulld", Shape::Bin(MulLoD)),
    ] {
        xmm_only(t, 2, op, name, "V W", shape, Penryn);
    }
    #[rustfmt::skip]
    let extensions: [(u8, &str, &str, &str, u8, u8); 6] = [
        (0x0, "pmovsxbw", "pmovzxbw", "V Wh", 8, 16),
        (0x1, "pmovsxbd", "pmovzxbd", "V Wf", 8, 32),
        (0x2, "pmovsxbq", "pmovzxbq", "V We", 8, 64),
        (0x3, "pmovsxwd", "pmovzxwd", "V Wh", 16, 32),
        (0x4, "pmovsxwq", "pmovzxwq", "V Wf", 16, 64),
        (0x5, "pmovsxdq", "pmovzxdq", "V Wh", 32, 64),
    ];
    for (op, signed, unsigned, args, from, to) in extensions {
        xmm_only(t, 2, 0x20 + op, signed, args, Shape::Extend { signed: true, from, to }, Penryn);
        xmm_only(t, 2, 0x30 + op, unsigned, args, Shape::Extend { signed: false, from, to }, Penryn);
    }
    t.extend([
        row(2, 0x10, P::P66, "pblendvb", "V W XMM0", Shape::BlendBy(8), Penryn).legacy(),
        row(2, 0x14, P::P66, "blendvps", "V W XMM0", Shape::BlendBy(32), Penryn).legacy(),
        row(2, 0x15, P::P66, "blendvpd", "V W XMM0", Shape::BlendBy(64), Penryn).legacy(),
        row(2, 0x17, P::P66, "ptest", "V W", Shape::Test(u64::MAX), Penryn),
        row(2, 0x2a, P::P66, "movntdqa", "V Mx", Shape::Move, Penryn).mem().int(),
        row(2, 0x41, P::P66, "phminposuw", "V W", Shape::MinPosition, Penryn).xmm(),
        row(3, 0x08, P::P66, "roundps", "V W Ib", Shape::Round(RoundPs), Penryn),
        row(3, 0x09, P::P66, "roundpd", "V W Ib", Shape::Round(RoundPd), Penryn),
        row(3, 0x0a, P::P66, "roundss", "V Wd Ib", Shape::RoundScalar(RoundSs, 32), Penryn),
        row(3, 0x0b, P::P66, "roundsd", "V Wq Ib", Shape::RoundScalar(RoundPd, 64), Penryn),
        row(3, 0x0c, P::P66, "blendps", "V W Ib", Shape::Blend(32), Penryn),
        row(3, 0x0d, P::P66, "blendpd", "V W Ib", Shape::Blend(64), Penryn),
        row(3, 0x0e, P::P66, "pblendw", "V W Ib", Shape::Blend(16), Penryn).int(),
        row(3, 0x14, P::P66, "pextrb", "Rb V Ib", Shape::Extract(8), Penryn).xmm(),
        row(3, 0x15, P::P66, "pextrw", "Rw V Ib", Shape::Extract(16), Penryn).xmm(),
        row(3, 0x16, P::P66, "pextrd", "Ey V Ib", Shape::Extract(32), Penryn).xmm().w(false),
        row(3, 0x16, P::P66, "pextrq", "Ey V Ib", Shape::Extract(64), Penryn).xmm().w(true),
        row(3, 0x17, P::P66, "extractps", "Ed V Ib", Shape::Extract(32), Penryn).xmm(),
        row(3, 0x20, P::P66, "pinsrb", "V Eb32 Ib", Shape::Insert(8), Penryn).xmm(),
        row(3, 0x21, P::P66, "insertps", "V Wd Ib", Shape::InsertSingle, Penryn).xmm(),
        row(3, 0x22, P::P66, "pinsrd", "V Ey Ib", Shape::Insert(32), Penryn).xmm().w(false),
        row(3, 0x22, P::P66, "pinsrq", "V Ey Ib", Shape::Insert(64), Penryn).xmm().w(true),
        row(3, 0x40, P::P66, "dpps", "V W Ib", Shape::Dot(32), Penryn),
        row(3, 0x41, P::P66, "dppd", "V W Ib", Shape::Dot(64), Penryn).xmm(),
        row(3, 0x42, P::P66, "mpsadbw", "V W Ib", Shape::SumDifferences, Penryn).int(),
        // SSE4.2.
        row(2, 0x37, P::P66, "pcmpgtq", "V W", Shape::Bin(CmpGtQ), Nehalem).int(),
        row(3, 0x60, P::P66, "pcmpestrm", "V W Ib", Shape::Strings { explicit: true, index: false }, Nehalem).xmm(),
        row(3, 0x61, P::P66, "pcmpestri", "V W Ib", Shape::Strings { explicit: true, index: true }, Nehalem).xmm(),
        row(3, 0x62, P::P66, "pcmpistrm", "V W Ib", Shape::Strings { explicit: false, index: false }, Nehalem).xmm(),
        row(3, 0x63, P::P66, "pcmpistri", "V W Ib", Shape::Strings { explicit: false, index: true }, Nehalem).xmm(),
        // AES and carry-less multiplication.
        row(2, 0xdb, P::P66, "aesimc", "V W", Shape::AesInverseMix, Westmere).xmm(),
        row(2, 0xdc, P::P66, "aesenc", "V W", Shape::Aes(AesEnc), Westmere).xmm(),
        row(2, 0xdd, P::P66, "aesenclast", "V W", Shape::Aes(AesEncLast), Westmere).xmm(),
        row(2, 0xde, P::P66, "aesdec", "V W", Shape::Aes(AesDec), Westmere).xmm(),
        row(2, 0xdf, P::P66, "aesdeclast", "V W", Shape::Aes(AesDecLast), Westmere).xmm(),
        row(3, 0xdf, P::P66, "aeskeygenassist", "V W Ib", Shape::AesKeyAssist, Westmere).xmm(),
        row(3, 0x44, P::P66, "pclmulqdq", "V W Ib", Shape::CarrylessMultiply, Westmere).xmm(),
    ]);
}

/// What only exists with a VEX prefix: AVX, F16C, AVX2 and FMA.
fn vex_only(t: &mut Vec<Row>) {
    use Shape::*;
    let v = |map, op, name, args, shape| row(map, op, P::P66, name, args, shape, SandyBridge).w(false);
    let v2 = |map, op, name, args, shape| row(map, op, P::P66, name, args, shape, Haswell).int();
    let mask = |bits, store| MaskMove { bits, store };
    let gather = |index, element| Gather { index, element };
    t.extend([
        v(2, 0x0c, "vpermilps", "V H W", PermuteVariable(PermilPs)),
        v(2, 0x0d, "vpermilpd", "V H W", PermuteVariable(PermilPd)),
        v(2, 0x0e, "vtestps", "V W", Test(0x8000_0000_8000_0000)),
        v(2, 0x0f, "vtestpd", "V W", Test(1 << 63)),
        row(2, 0x13, P::P66, "vcvtph2ps", "V Wh", HalfToSingle, IvyBridge).w(false),
        v2(2, 0x16, "vpermps", "V H W", PermuteDoubles).ymm().w(false),
        v(2, 0x18, "vbroadcastss", "V Md", Broadcast(32)).mem(),
        v2(2, 0x18, "vbroadcastss", "V Wx", Broadcast(32)).reg().w(false),
        v(2, 0x19, "vbroadcastsd", "V Mq", Broadcast(64)).mem().ymm(),
        v2(2, 0x19, "vbroadcastsd", "V Wx", Broadcast(64)).reg().ymm().w(false),
        v(2, 0x1a, "vbroadcastf128", "V Mdq", Broadcast(128)).mem().ymm(),
        v(2, 0x2c, "vmaskmovps", "V H Mx", mask(32, false)).mem(),
        v(2, 0x2d, "vmaskmovpd", "V H Mx", mask(64, false)).mem(),
        v(2, 0x2e, "vmaskmovps", "Mx H V", mask(32, true)).mem(),
        v(2, 0x2f, "vmaskmovpd", "Mx H V", mask(64, true)).mem(),
        v2(2, 0x36, "vpermd", "V H W", PermuteDoubles).ymm().w(false),
        v2(2, 0x45, "vpsrlvd", "V H W", Bin(SrlVd)).w(false),
        v2(2, 0x45, "vpsrlvq", "V H W", Bin(SrlVq)).w(true),
        v2(2, 0x46, "vpsravd", "V H W", Bin(SraVd)).w(false),
        v2(2, 0x47, "vpsllvd", "V H W", Bin(SllVd)).w(false),
        v2(2, 0x47, "vpsllvq", "V H W", Bin(SllVq)).w(true),
        v2(2, 0x58, "vpbroadcastd", "V Wd", Broadcast(32)).w(false),
        v2(2, 0x59, "vpbroadcastq", "V Wq", Broadcast(64)).w(false),
        v2(2, 0x5a, "vbroadcasti128", "V Mdq", Broadcast(128)).mem().ymm().w(false),
        v2(2, 0x78, "vpbroadcastb", "V Wb", Broadcast(8)).w(false),
        v2(2, 0x79, "vpbroadcastw", "V Ww", Broadcast(16)).w(false),
        v2(2, 0x8c, "vpmaskmovd", "V H Mx", mask(32, false)).mem().w(false),
        v2(2, 0x8c, "vpmaskmovq", "V H Mx", mask(64, false)).mem().w(true),
        v2(2, 0x8e, "vpmaskmovd", "Mx H V", mask(32, true)).mem().w(false),
        v2(2, 0x8e, "vpmaskmovq", "Mx H V", mask(64, true)).mem().w(true),
        // Gathers: destination, vector of indices in memory, mask.
        v2(2, 0x90, "vpgatherdd", "V Vsib H", gather(32, 32)).mem().w(false),
        v2(2, 0x90, "vpgatherdq", "V VsibX H", gather(32, 64)).mem().w(true),
        v2(2, 0x91, "vpgatherqd", "Vx Vsib Hx", gather(64, 32)).mem().w(false),
        v2(2, 0x91, "vpgatherqq", "V Vsib H", gather(64, 64)).mem().w(true),
        v2(2, 0x92, "vgatherdps", "V Vsib H", gather(32, 32)).mem().w(false),
        v2(2, 0x92, "vgatherdpd", "V VsibX H", gather(32, 64)).mem().w(true),
        v2(2, 0x93, "vgatherqps", "Vx Vsib Hx", gather(64, 32)).mem().w(false),
        v2(2, 0x93, "vgatherqpd", "V Vsib H", gather(64, 64)).mem().w(true),
        v2(3, 0x00, "vpermq", "V W Ib", PermuteQuads).ymm().w(true),
        v2(3, 0x01, "vpermpd", "V W Ib", PermuteQuads).ymm().w(true),
        v2(3, 0x02, "vpblendd", "V H W Ib", Blend(32)).w(false),
        v(3, 0x04, "vpermilps", "V W Ib", PermuteImmediate(32)),
        v(3, 0x05, "vpermilpd", "V W Ib", PermuteImmediate(64)),
        v(3, 0x06, "vperm2f128", "V H W Ib", Permute2).ymm(),
        v(3, 0x18, "vinsertf128", "V H Wx Ib", InsertLane).ymm(),
        v(3, 0x19, "vextractf128", "Wx V Ib", ExtractLane).ymm(),
        row(3, 0x1d, P::P66, "vcvtps2ph", "Wh V Ib", SingleToHalf, IvyBridge).w(false),
        v2(3, 0x38, "vinserti128", "V H Wx Ib", InsertLane).ymm().w(false),
        v2(3, 0x39, "vextracti128", "Wx V Ib", ExtractLane).ymm().w(false),
        v2(3, 0x46, "vperm2i128", "V H W Ib", Permute2).ymm().w(false),
        v(3, 0x4a, "vblendvps", "V H W L", BlendBy(32)),
        v(3, 0x4b, "vblendvpd", "V H W L", BlendBy(64)),
        v(3, 0x4c, "vpblendvb", "V H W L", BlendBy(8)).int(),
    ]);
}

/// `vfmadd132ps` and its 59 relatives.
fn fused(t: &mut Vec<Row>) {
    // Name, which of product and addend are negated (the parameter bits).
    const KINDS: [(&str, u8); 6] =
        [("fmaddsub", 4), ("fmsubadd", 6), ("fmadd", 0), ("fmsub", 2), ("fnmadd", 1), ("fnmsub", 3)];
    for (row_start, order) in [(0x96u8, 132u16), (0xa6, 213), (0xb6, 231)] {
        for (n, (kind, negate)) in KINDS.into_iter().enumerate() {
            // Opcodes x6 and x7 are packed; from x8 on, pairs of packed and scalar.
            let (packed, scalar) = match n {
                0 | 1 => (row_start + n as u8, None),
                _ => {
                    let op = row_start + 2 + 2 * (n as u8 - 2);
                    (op, Some(op + 1))
                }
            };
            for (wide, size) in [(false, "s"), (true, "d")] {
                let name = |form: &str| -> &'static str { format!("v{kind}{order}{form}{size}").leak() };
                let code = if wide { FmaPd } else { FmaPs };
                let shape = Shape::Fma { code, order, negate, scalar: false };
                t.push(row(2, packed, P::P66, name("p"), "V H W", shape, Haswell).w(wide));
                if let Some(op) = scalar {
                    let code = if wide { FmaSd } else { FmaSs };
                    let shape = Shape::Fma { code, order, negate, scalar: true };
                    let args = if wide { "V H Wq" } else { "V H Wd" };
                    t.push(row(2, op, P::P66, name("s"), args, shape, Haswell).w(wide));
                }
            }
        }
    }
}

/// Rows by map and opcode.
fn table() -> &'static [Vec<Row>] {
    static TABLE: OnceLock<Vec<Vec<Row>>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut all = Vec::new();
        legacy_maps(&mut all);
        extension_maps(&mut all);
        vex_only(&mut all);
        fused(&mut all);
        let mut slots: Vec<Vec<Row>> = (0..3 * 256).map(|_| Vec::new()).collect();
        for r in all {
            slots[(r.map as usize - 1) * 256 + r.opcode as usize].push(r);
        }
        slots
    })
}

/// What the decoder knows before the operands.
pub(crate) struct Key {
    pub map: u8,
    pub opcode: u8,
    pub modrm: Option<u8>,
    pub prefix: P,
    /// REX.W or VEX.W.
    pub wide: bool,
    /// VEX.L, if there is a VEX prefix.
    pub vex: Option<bool>,
}

pub(crate) struct Found {
    pub simd: &'static Simd,
    pub args: &'static str,
    /// The CPU that introduced this form.
    pub level: Level,
    pub has_modrm: bool,
    /// Whether the operand list needs the VEX.vvvv source inserted after the
    /// destination.
    pub first_source: bool,
}

/// The instruction at `opcode`, if it belongs to these families.
pub(crate) fn lookup(k: &Key) -> Option<Found> {
    let rows = &table()[(k.map as usize - 1) * 256 + k.opcode as usize];
    let modrm = k.modrm.unwrap_or(0);
    let found = rows.iter().find(|r| {
        r.prefix == k.prefix
            && r.group.is_none_or(|g| g == modrm >> 3 & 7)
            && r.memory.is_none_or(|m| m == (modrm < 0xc0))
            // W only selects among legacy forms where it is a 64-bit size.
            && r.wide.is_none_or(|w| w == k.wide)
            && match k.vex {
                Some(long) => r.encoding != Encoding::Legacy && r.long.is_none_or(|l| l == long),
                None => r.encoding != Encoding::Vex && r.long != Some(true),
            }
    })?;
    let shape = found.simd.shape;
    // Operand lists that spell out `H` need nothing inserted.
    let first_source = k.vex.is_some()
        && found.encoding == Encoding::Both
        && shape.has_first_source(modrm < 0xc0)
        && !found.args.contains('H');
    let level = match k.vex {
        None => found.simd.level,
        Some(long) => {
            let avx = found.simd.level.max(SandyBridge);
            if long && found.integer {
                avx.max(Haswell)
            } else {
                avx
            }
        }
    };
    Some(Found { simd: &found.simd, args: found.args, level, has_modrm: !found.args.is_empty(), first_source })
}
