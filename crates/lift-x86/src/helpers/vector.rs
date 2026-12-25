//! Functions of values only: the lanes of vector registers, and the arithmetic
//! the IR cannot express.
//!
//! All take four words. `a`, `b` and `c` are operands; `ctl` is MXCSR in its low
//! half and an instruction-specific parameter in its high half.

mod extensions;

use super::soft::{self, Format, Num, Round, DOUBLE, SINGLE};

macro_rules! codes {
    ($($name:ident,)*) => {
        /// Selects the function; the first argument of `x86_pure`.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Code { $($name,)* }
        const CODES: &[Code] = &[$(Code::$name,)*];
    };
}

codes! {
    And, Or, Xor, AndNot,
    AddB, AddW, AddD, AddQ, SubB, SubW, SubD, SubQ,
    AddSB, AddSW, AddUsB, AddUsW, SubSB, SubSW, SubUsB, SubUsW,
    CmpEqB, CmpEqW, CmpEqD, CmpGtB, CmpGtW, CmpGtD,
    MinUb, MaxUb, MinSw, MaxSw, AvgB, AvgW,
    MulLoW, MulHiW, MulHiUw, MulUdq, MaddWd, SadBw,
    SrlW, SrlD, SrlQ, SraW, SraD, SllW, SllD, SllQ,
    PackSsWb, PackSsDw, PackUsWb,
    UnpackLoB, UnpackHiB, UnpackLoW, UnpackHiW, UnpackLoD, UnpackHiD,
    AddPs, AddPd, AddSs, AddSd, SubPs, SubPd, SubSs, SubSd,
    MulPs, MulPd, MulSs, MulSd, DivPs, DivPd, DivSs, DivSd,
    MinPs, MinPd, MinSs, MinSd, MaxPs, MaxPd, MaxSs, MaxSd,
    SqrtPs, SqrtPd, SqrtSs, SqrtSd, RcpPs, RcpSs, RsqrtPs, RsqrtSs,
    AddSubPs, AddSubPd,
    CmpPs, CmpPd, CmpSs, CmpSd,
    ComiSs, ComiSd, UcomiSs, UcomiSd,
    I32ToF32, I32ToF64, F32ToF64, F64ToF32, F32ToI32, F32ToI32Trunc, F64ToI32, F64ToI32Trunc,
    SsToSd, SdToSs, SsToInt, SsToIntTrunc, SdToInt, SdToIntTrunc, IntToSs, IntToSd,
    // Up to here, MXCSR is read.
    RoundPs, RoundPd, RoundSs, FmaPs, FmaPd, FmaSs, FmaSd, SingleToHalf, HalfToSingle,
    HAddW, HAddD, HAddSw, HSubW, HSubD, HSubSw, MaddUbSw, SignB, SignW, SignD, MulHrSw, AbsB, AbsW, AbsD,
    MulDq, CmpEqQ, CmpGtQ, PackUsDw, MinSb, MinSd32, MinUw, MinUd, MaxSb, MaxSd32, MaxUw, MaxUd, MulLoD,
    SrlVd, SrlVq, SraVd, SllVd, SllVq, PermilPs, PermilPd, Shufb, SadBlock, MinPosWord,
    AesEnc, AesEncLast, AesDec, AesDecLast, AesImc, AesKeygen, ClMul,
    Popcnt, Tzcnt, Lzcnt, Pdep, Pext, Bextr, Bzhi, Crc32,
    UMulHi, SMulHi, UDivQ, UDivR, SDivQ, SDivR, SDivFault,
    MoveMask, Bsf, Bsr,
}

impl Code {
    pub fn from_index(n: u64) -> Code {
        CODES[n as usize]
    }

    /// Whether the third argument must carry MXCSR.
    pub fn uses_mxcsr(self) -> bool {
        (Code::AddPs as u32..=Code::SingleToHalf as u32).contains(&(self as u32))
    }
}

/// Apply `f` to lanes of `bits` bits.
fn lanes(a: u64, b: u64, bits: u32, f: impl Fn(u64, u64) -> u64) -> u64 {
    let mask = u64::MAX >> (64 - bits);
    (0..64 / bits).fold(0, |r, i| {
        let s = i * bits;
        r | (f(a >> s & mask, b >> s & mask) & mask) << s
    })
}

fn signed(v: u64, bits: u32) -> i64 {
    ((v << (64 - bits)) as i64) >> (64 - bits)
}

fn saturate(v: i64, bits: u32) -> u64 {
    v.clamp(-(1 << (bits - 1)), (1 << (bits - 1)) - 1) as u64
}

fn saturate_unsigned(v: i64, bits: u32) -> u64 {
    v.clamp(0, (1 << bits) - 1) as u64
}

fn interleave(a: u64, b: u64, bits: u32, high: bool) -> u64 {
    let mask = u64::MAX >> (64 - bits);
    let n = 32 / bits;
    let base = if high { 32 } else { 0 };
    (0..n).fold(0, |r, i| {
        let from = base + i * bits;
        r | (a >> from & mask) << (2 * i * bits) | (b >> from & mask) << ((2 * i + 1) * bits)
    })
}

fn pack(a: u64, b: u64, from: u32, f: impl Fn(i64) -> u64) -> u64 {
    let to = from / 2;
    let half = |v: u64| (0..64 / from).fold(0, |r, i| r | (f(signed(v >> (i * from), from)) & ((1 << to) - 1)) << (i * to));
    half(a) | half(b) << 32
}

/// Controls read from MXCSR.
#[derive(Clone, Copy)]
struct Control {
    rc: Round,
    daz: bool,
    ftz: bool,
}

impl Control {
    fn new(mxcsr: u64) -> Control {
        let m = mxcsr as u32;
        Control { rc: Round::from_bits(m >> 13), daz: m & 0x40 != 0, ftz: m & 0x8000 != 0 }
    }
    /// Whether the host's own arithmetic gives the same result.
    fn host(self) -> bool {
        self.rc == Round::Nearest && !self.daz && !self.ftz
    }
    fn read(self, v: u64, f: Format) -> Num {
        let n = if f.precision == 24 { Num::from_f32(v as u32) } else { Num::from_f64(v) };
        if self.daz && n.denormal {
            Num::zero(n.sign)
        } else {
            n
        }
    }
    fn write(self, mut n: Num, f: Format) -> u64 {
        if self.ftz && n.kind == soft::Kind::Finite && n.exp < f.min_exp() {
            n = Num::zero(n.sign);
        }
        if f.precision == 24 {
            n.to_f32() as u64
        } else {
            n.to_f64()
        }
    }
}

#[derive(Clone, Copy)]
enum Arith {
    Add,
    Sub,
    Mul,
    Div,
    Min,
    Max,
    Sqrt,
    Rcp,
    Rsqrt,
}

/// One lane of floating-point arithmetic.
fn arith(op: Arith, a: u64, b: u64, f: Format, c: Control) -> u64 {
    let mut flags = 0;
    let (x, y) = (c.read(a, f), c.read(b, f));
    if matches!(op, Arith::Min | Arith::Max) {
        // The second operand if either is a NaN or both are zero.
        let better = match soft::compare(x, y) {
            Some(o) => o == if matches!(op, Arith::Min) { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater },
            None => false,
        };
        let raw = if better { a } else { b };
        let n = if better { x } else { y };
        return if c.daz && n.kind == soft::Kind::Zero { n.to_bits(f) } else { raw };
    }
    let unary = matches!(op, Arith::Sqrt | Arith::Rcp | Arith::Rsqrt);
    let nan = if unary { soft::propagate(y, y, false, &mut flags) } else { soft::propagate(x, y, false, &mut flags) };
    if let Some(n) = nan {
        return n.to_bits(f);
    }
    if c.host() && !matches!(op, Arith::Rcp | Arith::Rsqrt) {
        let finish = |nan: bool, bits: u64| if nan { Num::default_nan().to_bits(f) } else { bits };
        return if f.precision == 24 {
            let (x, y) = (f32::from_bits(a as u32), f32::from_bits(b as u32));
            let r = match op {
                Arith::Add => x + y,
                Arith::Sub => x - y,
                Arith::Mul => x * y,
                Arith::Div => x / y,
                _ => y.sqrt(),
            };
            finish(r.is_nan(), r.to_bits() as u64)
        } else {
            let (x, y) = (f64::from_bits(a), f64::from_bits(b));
            let r = match op {
                Arith::Add => x + y,
                Arith::Sub => x - y,
                Arith::Mul => x * y,
                Arith::Div => x / y,
                _ => y.sqrt(),
            };
            finish(r.is_nan(), r.to_bits())
        };
    }
    let rc = c.rc;
    let n = match op {
        Arith::Add => soft::add(x, y, f, rc, &mut flags),
        Arith::Sub => soft::sub(x, y, f, rc, &mut flags),
        Arith::Mul => soft::mul(x, y, f, rc, &mut flags),
        Arith::Div => soft::div(x, y, f, rc, &mut flags),
        Arith::Sqrt => soft::sqrt(y, f, rc, &mut flags),
        // The hardware looks these up in a table, to 11 bits or so.
        Arith::Rcp => soft::div(Num::from_int(1), y, f, Round::Nearest, &mut flags),
        Arith::Rsqrt => {
            let root = soft::sqrt(y, soft::EXTENDED, Round::Nearest, &mut flags);
            if root.is_nan() {
                root
            } else {
                soft::div(Num::from_int(1), root, f, Round::Nearest, &mut flags)
            }
        }
        _ => unreachable!(),
    };
    c.write(n, f)
}

impl Num {
    fn to_bits(self, f: Format) -> u64 {
        if f.precision == 24 {
            self.to_f32() as u64
        } else {
            self.to_f64()
        }
    }
}

/// The predicates of `CMPPS` (the first eight) and `VCMPPS` (all 32; the upper
/// half differs only in which NaNs signal).
fn predicate(a: Num, b: Num, p: u64) -> bool {
    use std::cmp::Ordering::*;
    let o = soft::compare(a, b);
    let mut holds = match p & 3 {
        0 => o == Some(Equal),
        1 => o == Some(Less),
        2 => matches!(o, Some(Less | Equal)),
        _ => o.is_none(),
    };
    // From 8 on, unordered operands flip from false to true, and the fourth is
    // the constant.
    if p & 8 != 0 {
        holds = p & 3 != 3 && (holds || o.is_none());
    }
    holds != (p & 4 != 0)
}

/// ZF, PF and CF after `COMISS` and relatives, in bits 0 to 2.
fn comi(a: Num, b: Num) -> u64 {
    match soft::compare(a, b) {
        None => 7,
        Some(std::cmp::Ordering::Equal) => 1,
        Some(std::cmp::Ordering::Less) => 4,
        Some(std::cmp::Ordering::Greater) => 0,
    }
}

fn convert(n: Num, to: Format, c: Control) -> u64 {
    let mut flags = 0;
    if let Some(n) = soft::propagate(n, n, false, &mut flags) {
        return n.to_bits(to);
    }
    if n.kind != soft::Kind::Finite {
        return n.to_bits(to);
    }
    c.write(soft::round(n.sign, n.exp, (n.sig as u128) << 64, to, c.rc, &mut flags), to)
}

fn from_int(v: i64, to: Format, c: Control) -> u64 {
    let n = Num::from_int(v);
    if n.kind == soft::Kind::Zero {
        return 0;
    }
    let mut flags = 0;
    c.write(soft::round(n.sign, n.exp, (n.sig as u128) << 64, to, c.rc, &mut flags), to)
}

fn to_int(n: Num, bits: u32, rc: Round) -> u64 {
    soft::to_int(n, bits, rc, &mut 0) as u64 & (u64::MAX >> (64 - bits))
}

/// Evaluate one function.
pub fn pure(code: Code, a: u64, b: u64, c: u64, control: u64) -> u64 {
    use Code::*;
    let ctl = Control::new(control & 0xffff_ffff);
    let param = control >> 32;
    // Packed single: both lanes. Scalar: the low lane only.
    let ps = |op| arith(op, a & 0xffff_ffff, b & 0xffff_ffff, SINGLE, ctl) | arith(op, a >> 32, b >> 32, SINGLE, ctl) << 32;
    let ss = |op| arith(op, a & 0xffff_ffff, b & 0xffff_ffff, SINGLE, ctl);
    let pd = |op| arith(op, a, b, DOUBLE, ctl);
    let count = b;
    let shift = |bits: u32, f: &dyn Fn(u64, u32) -> u64| {
        if count >= bits as u64 {
            0
        } else {
            lanes(a, a, bits, |x, _| f(x, count as u32))
        }
    };
    let arithmetic_shift = |bits: u32| {
        let n = count.min(bits as u64 - 1);
        lanes(a, a, bits, |x, _| (signed(x, bits) >> n) as u64)
    };
    let low32 = |v: u64| v & 0xffff_ffff;
    match code {
        And => a & b,
        Or => a | b,
        Xor => a ^ b,
        AndNot => !a & b,
        AddB => lanes(a, b, 8, u64::wrapping_add),
        AddW => lanes(a, b, 16, u64::wrapping_add),
        AddD => lanes(a, b, 32, u64::wrapping_add),
        AddQ => a.wrapping_add(b),
        SubB => lanes(a, b, 8, u64::wrapping_sub),
        SubW => lanes(a, b, 16, u64::wrapping_sub),
        SubD => lanes(a, b, 32, u64::wrapping_sub),
        SubQ => a.wrapping_sub(b),
        AddSB => lanes(a, b, 8, |x, y| saturate(signed(x, 8) + signed(y, 8), 8)),
        AddSW => lanes(a, b, 16, |x, y| saturate(signed(x, 16) + signed(y, 16), 16)),
        AddUsB => lanes(a, b, 8, |x, y| saturate_unsigned((x + y) as i64, 8)),
        AddUsW => lanes(a, b, 16, |x, y| saturate_unsigned((x + y) as i64, 16)),
        SubSB => lanes(a, b, 8, |x, y| saturate(signed(x, 8) - signed(y, 8), 8)),
        SubSW => lanes(a, b, 16, |x, y| saturate(signed(x, 16) - signed(y, 16), 16)),
        SubUsB => lanes(a, b, 8, |x, y| saturate_unsigned(x as i64 - y as i64, 8)),
        SubUsW => lanes(a, b, 16, |x, y| saturate_unsigned(x as i64 - y as i64, 16)),
        CmpEqB => lanes(a, b, 8, |x, y| if x == y { u64::MAX } else { 0 }),
        CmpEqW => lanes(a, b, 16, |x, y| if x == y { u64::MAX } else { 0 }),
        CmpEqD => lanes(a, b, 32, |x, y| if x == y { u64::MAX } else { 0 }),
        CmpGtB => lanes(a, b, 8, |x, y| if signed(x, 8) > signed(y, 8) { u64::MAX } else { 0 }),
        CmpGtW => lanes(a, b, 16, |x, y| if signed(x, 16) > signed(y, 16) { u64::MAX } else { 0 }),
        CmpGtD => lanes(a, b, 32, |x, y| if signed(x, 32) > signed(y, 32) { u64::MAX } else { 0 }),
        MinUb => lanes(a, b, 8, |x, y| x.min(y)),
        MaxUb => lanes(a, b, 8, |x, y| x.max(y)),
        MinSw => lanes(a, b, 16, |x, y| signed(x, 16).min(signed(y, 16)) as u64),
        MaxSw => lanes(a, b, 16, |x, y| signed(x, 16).max(signed(y, 16)) as u64),
        AvgB => lanes(a, b, 8, |x, y| (x + y + 1) >> 1),
        AvgW => lanes(a, b, 16, |x, y| (x + y + 1) >> 1),
        MulLoW => lanes(a, b, 16, |x, y| x * y),
        MulHiW => lanes(a, b, 16, |x, y| ((signed(x, 16) * signed(y, 16)) >> 16) as u64),
        MulHiUw => lanes(a, b, 16, |x, y| (x * y) >> 16),
        MulUdq => low32(a) * low32(b),
        MaddWd => lanes(a, b, 32, |x, y| {
            let low = signed(x, 16) * signed(y, 16);
            let high = signed(x >> 16, 16) * signed(y >> 16, 16);
            (low + high) as u64
        }),
        SadBw => (0..8).map(|i| ((a >> (8 * i)) as u8).abs_diff((b >> (8 * i)) as u8) as u64).sum(),
        SrlW => shift(16, &|x, n| x >> n),
        SrlD => shift(32, &|x, n| x >> n),
        SrlQ => shift(64, &|x, n| x >> n),
        SraW => arithmetic_shift(16),
        SraD => arithmetic_shift(32),
        SllW => shift(16, &|x, n| x << n),
        SllD => shift(32, &|x, n| x << n),
        SllQ => shift(64, &|x, n| x << n),
        PackSsWb => pack(a, b, 16, |v| saturate(v, 8)),
        PackSsDw => pack(a, b, 32, |v| saturate(v, 16)),
        PackUsWb => pack(a, b, 16, |v| saturate_unsigned(v, 8)),
        UnpackLoB => interleave(a, b, 8, false),
        UnpackHiB => interleave(a, b, 8, true),
        UnpackLoW => interleave(a, b, 16, false),
        UnpackHiW => interleave(a, b, 16, true),
        UnpackLoD => interleave(a, b, 32, false),
        UnpackHiD => interleave(a, b, 32, true),
        AddPs => ps(Arith::Add),
        SubPs => ps(Arith::Sub),
        MulPs => ps(Arith::Mul),
        DivPs => ps(Arith::Div),
        MinPs => ps(Arith::Min),
        MaxPs => ps(Arith::Max),
        SqrtPs => ps(Arith::Sqrt),
        RcpPs => ps(Arith::Rcp),
        RsqrtPs => ps(Arith::Rsqrt),
        AddSs => ss(Arith::Add),
        SubSs => ss(Arith::Sub),
        MulSs => ss(Arith::Mul),
        DivSs => ss(Arith::Div),
        MinSs => ss(Arith::Min),
        MaxSs => ss(Arith::Max),
        SqrtSs => ss(Arith::Sqrt),
        RcpSs => ss(Arith::Rcp),
        RsqrtSs => ss(Arith::Rsqrt),
        AddPd | AddSd => pd(Arith::Add),
        SubPd | SubSd => pd(Arith::Sub),
        MulPd | MulSd => pd(Arith::Mul),
        DivPd | DivSd => pd(Arith::Div),
        MinPd | MinSd => pd(Arith::Min),
        MaxPd | MaxSd => pd(Arith::Max),
        SqrtPd | SqrtSd => pd(Arith::Sqrt),
        // Subtract in the even lane, add in the odd one. The IR passes each
        // half of a 128-bit register separately; `param` says which one.
        AddSubPd => pd(if param == 0 { Arith::Sub } else { Arith::Add }),
        AddSubPs => {
            arith(Arith::Sub, low32(a), low32(b), SINGLE, ctl) | arith(Arith::Add, a >> 32, b >> 32, SINGLE, ctl) << 32
        }
        CmpPs | CmpSs => {
            let lane = |x: u64, y: u64| {
                if predicate(ctl.read(x, SINGLE), ctl.read(y, SINGLE), param) {
                    0xffff_ffff
                } else {
                    0
                }
            };
            let low = lane(low32(a), low32(b));
            if code == CmpSs {
                low
            } else {
                low | lane(a >> 32, b >> 32) << 32
            }
        }
        CmpPd | CmpSd => {
            if predicate(ctl.read(a, DOUBLE), ctl.read(b, DOUBLE), param) {
                u64::MAX
            } else {
                0
            }
        }
        ComiSs | UcomiSs => comi(ctl.read(low32(a), SINGLE), ctl.read(low32(b), SINGLE)),
        ComiSd | UcomiSd => comi(ctl.read(a, DOUBLE), ctl.read(b, DOUBLE)),
        I32ToF32 => from_int(signed(a, 32), SINGLE, ctl) | from_int(signed(a >> 32, 32), SINGLE, ctl) << 32,
        I32ToF64 => from_int(signed(a, 32), DOUBLE, ctl),
        F32ToF64 | SsToSd => convert(ctl.read(low32(a), SINGLE), DOUBLE, ctl),
        F64ToF32 | SdToSs => convert(ctl.read(a, DOUBLE), SINGLE, ctl),
        F32ToI32 | F32ToI32Trunc => {
            let rc = if code == F32ToI32 { ctl.rc } else { Round::Zero };
            to_int(ctl.read(low32(a), SINGLE), 32, rc) | to_int(ctl.read(a >> 32, SINGLE), 32, rc) << 32
        }
        F64ToI32 => to_int(ctl.read(a, DOUBLE), 32, ctl.rc),
        F64ToI32Trunc => to_int(ctl.read(a, DOUBLE), 32, Round::Zero),
        // `param` is the width of the integer.
        SsToInt => to_int(ctl.read(low32(a), SINGLE), param as u32, ctl.rc),
        SsToIntTrunc => to_int(ctl.read(low32(a), SINGLE), param as u32, Round::Zero),
        SdToInt => to_int(ctl.read(a, DOUBLE), param as u32, ctl.rc),
        SdToIntTrunc => to_int(ctl.read(a, DOUBLE), param as u32, Round::Zero),
        IntToSs => from_int(signed(a, param as u32), SINGLE, ctl),
        IntToSd => from_int(signed(a, param as u32), DOUBLE, ctl),
        UMulHi => ((a as u128 * b as u128) >> 64) as u64,
        SMulHi => ((a as i64 as i128 * b as i64 as i128) >> 64) as u64,
        // Dividend `c:a`, divisor `b`. The caller has ruled out faults.
        UDivQ | UDivR => {
            let n = (c as u128) << 64 | a as u128;
            let d = (b as u128).max(1);
            (if code == UDivQ { n / d } else { n % d }) as u64
        }
        SDivQ | SDivR => {
            let n = ((c as u128) << 64 | a as u128) as i128;
            let d = if b == 0 { 1 } else { b as i64 as i128 };
            (if code == SDivQ { n.wrapping_div(d) } else { n.wrapping_rem(d) }) as u64
        }
        // Whether IDIV faults: a zero divisor, or a quotient that does not
        // fit.
        SDivFault => {
            let n = ((c as u128) << 64 | a as u128) as i128;
            let q = if b == 0 { None } else { n.checked_div(b as i64 as i128) };
            q.is_none_or(|q| q != q as i64 as i128) as u64
        }
        // The top bit of each lane of `param` bits of `b:a`.
        MoveMask => {
            let n = 64 / param;
            let half = |v: u64| (0..n).fold(0, |r, i| r | (v >> (param * (i + 1) - 1) & 1) << i);
            half(a) | half(b) << n
        }
        Bsf => a.trailing_zeros() as u64,
        Bsr => 63u64.wrapping_sub(a.leading_zeros() as u64),
        _ => extensions::pure(code, a, b, c, ctl, param),
    }
}
