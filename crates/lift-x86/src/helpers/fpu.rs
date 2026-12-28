//! What the x87 instructions do.
//!
//! Lifted code does all memory accesses itself, so these only move values
//! between the arguments, the result and the FPU. Operands of up to 64 bits are
//! in `a`; 80-bit ones have the significand in `a` and the rest in `b`.
//!
//! Approximations: the transcendental instructions work with the precision of
//! the host's `f64`, unmasked exceptions are only recorded in the status word,
//! and the last-instruction and last-operand pointers are not tracked.

use super::soft::{self, Format, Kind, Num, Round, DOUBLE, EXTENDED, SINGLE};
use crate::state::{Fpu, State};
use std::cmp::Ordering;
use std::f64::consts;

const C0: u16 = 1 << 8;
const C1: u16 = 1 << 9;
const C2: u16 = 1 << 10;
const C3: u16 = 1 << 14;
const STACK_FAULT: u16 = 1 << 6;

impl Fpu {
    pub fn top(&self) -> u8 {
        (self.status >> 11) as u8 & 7
    }
    pub fn set_top(&mut self, top: u8) {
        self.status = self.status & !0x3800 | ((top & 7) as u16) << 11;
    }
    fn slot(&self, i: u8) -> usize {
        ((self.top() + i) & 7) as usize
    }
    /// Instructions with two results need room for the second. Without it both
    /// are the default NaN.
    fn require_room(&mut self) {
        if self.empty >> self.slot(7) & 1 == 0 {
            self.status |= C1 | STACK_FAULT;
            self.raise(soft::INVALID);
            self.underflow = true;
        }
    }
    pub fn is_empty(&self, i: u8) -> bool {
        self.empty >> self.slot(i) & 1 != 0
    }

    fn raise(&mut self, flags: u8) {
        self.status |= flags as u16;
        // The summary bit: an exception that is not masked is pending.
        if self.status & !self.control & 0x3f != 0 {
            self.status |= 0x8080;
        }
    }

    /// Read `ST(i)`; an empty register is a stack underflow.
    fn get(&mut self, i: u8) -> Num {
        if self.is_empty(i) {
            self.status = self.status & !C1 | STACK_FAULT;
            self.raise(soft::INVALID);
            self.underflow = true;
            return Num::default_nan();
        }
        let (m, e) = self.regs[self.slot(i)];
        Num::from_f80(m, e)
    }

    fn put(&mut self, i: u8, n: Num) {
        let s = self.slot(i);
        let n = if self.underflow { Num::default_nan() } else { n };
        self.regs[s] = n.to_f80();
        self.empty &= !(1 << s);
    }

    /// Make room on the stack. False if it was full, which leaves a NaN.
    fn push_raw(&mut self, value: (u64, u16)) {
        self.set_top(self.top().wrapping_sub(1));
        let s = self.slot(0);
        if self.empty >> s & 1 == 0 {
            self.status |= C1 | STACK_FAULT;
            self.raise(soft::INVALID);
            self.regs[s] = Num::default_nan().to_f80();
        } else {
            self.status &= !C1;
            self.regs[s] = value;
            self.empty &= !(1 << s);
        }
    }

    fn push(&mut self, n: Num) {
        let n = if self.underflow { Num::default_nan() } else { n };
        self.push_raw(n.to_f80());
    }

    fn pop(&mut self) {
        let s = self.slot(0);
        self.empty |= 1 << s;
        self.set_top(self.top() + 1);
    }

    fn rounding(&self) -> Round {
        Round::from_bits(self.control as u32 >> 10)
    }

    /// The format arithmetic results are rounded to: extended exponents, with
    /// the precision the control word asks for.
    fn format(&self) -> Format {
        let precision = [24, 64, 53, 64][(self.control >> 8 & 3) as usize];
        Format { precision, ..EXTENDED }
    }

    /// Record the flags of an operation; C1 says whether it rounded up.
    fn finish(&mut self, flags: u8, up: bool) {
        self.status &= !C1;
        if up && flags & soft::PRECISION != 0 {
            self.status |= C1;
        }
        self.raise(flags);
    }

    /// Run `f`, and set C1 if its inexact result is larger in magnitude than
    /// truncation would have given.
    fn rounded(&mut self, f: impl Fn(Round, &mut u8) -> Num) -> Num {
        let mut flags = 0;
        let n = f(self.rounding(), &mut flags);
        let truncated = f(Round::Zero, &mut 0);
        let up = (n.exp, n.sig, n.kind == Kind::Infinite) != (truncated.exp, truncated.sig, false);
        self.finish(flags, up);
        n
    }

    fn set_conditions(&mut self, c: u16) {
        self.status = self.status & !(C0 | C1 | C2 | C3) | c;
    }
}

#[derive(Clone, Copy)]
enum Arith {
    Add,
    Mul,
    Sub,
    SubReverse,
    Div,
    DivReverse,
}

const ARITH: [Option<Arith>; 8] = [
    Some(Arith::Add),
    Some(Arith::Mul),
    None,
    None,
    Some(Arith::Sub),
    Some(Arith::SubReverse),
    Some(Arith::Div),
    Some(Arith::DivReverse),
];

/// A zero or a normal number as a `double`, if it holds it in `bits` bits and
/// its exponent is small enough that no operation on two such can leave the
/// range of a `double`.
fn host(n: Num, bits: u32) -> Option<f64> {
    match n.kind {
        Kind::Zero => Some(if n.sign { -0.0 } else { 0.0 }),
        Kind::Finite if !n.denormal && n.sig << bits == 0 && (-450..=450).contains(&n.exp) => {
            Some(f64::from_bits(n.to_f64()))
        }
        _ => None,
    }
}

/// The same result and flags as the software arithmetic, from the host's, for
/// the usual case: single or double precision, which is what Windows programs
/// run with, on operands of that precision. It is many times faster.
fn host_arith(x: Num, y: Num, op: Arith, f: Format, rc: Round) -> Option<(Num, u8, bool)> {
    if f.precision == 64 {
        return None;
    }
    let (x, y) = (host(x, f.precision)?, host(y, f.precision)?);
    // The result in `double`, and which way the exact one is from it.
    let (r, rest) = match op {
        Arith::Add => two_sum(x, y),
        Arith::Sub | Arith::SubReverse => two_sum(x, -y),
        Arith::Mul => {
            let r = x * y;
            (r, x.mul_add(y, -r))
        }
        Arith::Div | Arith::DivReverse => {
            if y == 0.0 {
                return None;
            }
            let r = x / y;
            (r, (-r).mul_add(y, x) * y.signum())
        }
    };
    // Which way from zero the exact result is: the neighbours of `r` in the
    // precision wanted, one unit of which is `unit` in the bits of a `double`.
    let unit = 1u64 << (53 - f.precision);
    let bits = r.to_bits();
    let tail = bits & (unit - 1);
    let beyond = rest != 0.0 && (rest < 0.0) == r.is_sign_negative();
    let v = if r == 0.0 {
        // Opposite numbers add to a negative zero when rounding down.
        let opposite = match op {
            Arith::Add => x.is_sign_negative() != y.is_sign_negative(),
            Arith::Sub | Arith::SubReverse => x.is_sign_negative() == y.is_sign_negative(),
            _ => false,
        };
        if opposite && rc == Round::Down { -0.0 } else { r }
    } else if tail == 0 && rest == 0.0 {
        r
    } else {
        // The magnitudes on either side of the exact result. Rounding twice is
        // harmless: `double` has more than twice the bits of `float`.
        // The bits of magnitudes count on across powers of two, so a unit is
        // a unit in either direction.
        let below = if tail != 0 {
            bits - tail
        } else if beyond {
            bits
        } else {
            bits - unit
        };
        let above = below + unit;
        let away = match rc {
            Round::Nearest => {
                // With a tail, its half decides; without one `r` is nearest.
                if tail != 0 {
                    let half = unit / 2;
                    tail > half || tail == half && (beyond || rest == 0.0 && below & unit != 0)
                } else {
                    above == bits
                }
            }
            Round::Down => r < 0.0,
            Round::Up => r > 0.0,
            Round::Zero => false,
        };
        f64::from_bits(if away { above } else { below })
    };
    let inexact = v != r || rest != 0.0;
    let larger = if v != r { v.abs() > r.abs() } else { rest != 0.0 && !beyond };
    let flags = if inexact { soft::PRECISION } else { 0 };
    Some((Num::from_f64(v.to_bits()), flags, inexact && larger))
}

/// A sum and what rounding it lost.
fn two_sum(x: f64, y: f64) -> (f64, f64) {
    let sum = x + y;
    let back = sum - x;
    (sum, (x - (sum - back)) + (y - back))
}

/// `ST(dest) = ST(dest) op source`.
fn arith(f: &mut Fpu, op: Arith, dest: u8, source: Num) {
    let d = f.get(dest);
    let format = f.format();
    let mut flags = 0;
    let (x, y) = match op {
        Arith::SubReverse | Arith::DivReverse => (source, d),
        _ => (d, source),
    };
    if let Some((result, flags, up)) = host_arith(x, y, op, format, f.rounding()) {
        f.finish(flags, up);
        f.put(dest, result);
        return;
    }
    let result = match soft::propagate(x, y, true, &mut flags) {
        Some(nan) => {
            f.finish(flags, false);
            nan
        }
        None => f.rounded(|rc, flags| match op {
            Arith::Add => soft::add(x, y, format, rc, flags),
            Arith::Mul => soft::mul(x, y, format, rc, flags),
            Arith::Sub | Arith::SubReverse => soft::sub(x, y, format, rc, flags),
            Arith::Div | Arith::DivReverse => soft::div(x, y, format, rc, flags),
        }),
    };
    f.put(dest, result);
}

/// The C3, C2 and C0 bits of a comparison. `quiet` comparisons only object to
/// signalling NaNs.
fn comparison(f: &mut Fpu, a: Num, b: Num, quiet: bool) -> Option<Ordering> {
    let o = soft::compare(a, b);
    if o.is_none() && (!quiet || a.is_signaling() || b.is_signaling()) {
        f.raise(soft::INVALID);
    } else if a.denormal || b.denormal {
        f.raise(soft::DENORMAL);
    }
    o
}

fn compare(f: &mut Fpu, b: Num, quiet: bool) {
    let a = f.get(0);
    let c = match comparison(f, a, b, quiet) {
        None => C0 | C2 | C3,
        Some(Ordering::Equal) => C3,
        Some(Ordering::Less) => C0,
        Some(Ordering::Greater) => 0,
    };
    f.set_conditions(c);
}

/// `FCOMI` and relatives set EFLAGS instead.
fn compare_flags(s: &mut State, i: u8, quiet: bool) {
    let (a, b) = (s.fpu.get(0), s.fpu.get(i));
    let (zf, pf, cf) = match comparison(&mut s.fpu, a, b, quiet) {
        None => (1, 1, 1),
        Some(Ordering::Equal) => (1, 0, 0),
        Some(Ordering::Less) => (0, 0, 1),
        Some(Ordering::Greater) => (0, 0, 0),
    };
    (s.zf, s.pf, s.cf, s.of, s.sf, s.af) = (zf, pf, cf, 0, 0, 0);
    s.fpu.status &= !C1;
}

fn to_f64(n: Num) -> f64 {
    let mut flags = 0;
    let r = match n.kind {
        Kind::Finite => soft::round(n.sign, n.exp, (n.sig as u128) << 64, DOUBLE, Round::Nearest, &mut flags),
        _ => n,
    };
    f64::from_bits(r.to_f64())
}

fn from_f64(v: f64) -> Num {
    Num::from_f64(v.to_bits())
}

/// A result computed by the host.
fn approximate(f: &mut Fpu, dest: u8, inputs: &[Num], v: impl FnOnce() -> f64) {
    let mut flags = 0;
    let nan = match *inputs {
        [a] => soft::propagate(a, a, true, &mut flags),
        [a, b] => soft::propagate(a, b, true, &mut flags),
        _ => None,
    };
    let result = nan.unwrap_or_else(|| {
        let v = v();
        if v.is_nan() {
            flags |= soft::INVALID;
            Num::default_nan()
        } else {
            flags |= soft::PRECISION;
            from_f64(v)
        }
    });
    f.raise(flags);
    f.put(dest, result);
}

/// `FPREM` and `FPREM1`: an exact partial remainder.
fn remainder(f: &mut Fpu, nearest: bool) {
    let (a, b) = (f.get(0), f.get(1));
    let mut flags = 0;
    // Without operands the condition codes are left alone.
    if f.underflow {
        f.status &= !(C1 | C2);
        f.put(0, a);
        return;
    }
    // NaNs and invalid operands leave C0 and C3 alone.
    if let Some(n) = soft::propagate(a, b, true, &mut flags) {
        f.status &= !(C1 | C2);
        f.raise(flags);
        f.put(0, n);
        return;
    }
    match (a.kind, b.kind) {
        (Kind::Infinite, _) | (_, Kind::Zero) => {
            f.status &= !(C1 | C2);
            f.raise(soft::INVALID);
            f.put(0, Num::default_nan());
        }
        (Kind::Zero, _) | (_, Kind::Infinite) => f.set_conditions(0),
        _ => {
            f.set_conditions(0);
            let distance = a.exp - b.exp;
            if distance < 0 && !(nearest && distance == -1) {
                return;
            }
            // Far apart operands are reduced in steps; C2 asks for another.
            let complete = distance < 64;
            let steps = if complete { distance } else { 32 + (distance - 32) % 32 };
            let base = if complete { b.exp } else { a.exp - steps };
            let divisor = b.sig as u128;
            // All in units of 2^(base - 63).
            let (mut r, mut q) = if steps >= 0 {
                let n = a.sig as u128;
                let mut r = n % divisor;
                let mut q = (n / divisor) as u64;
                for _ in 0..steps {
                    r <<= 1;
                    q <<= 1;
                    if r >= divisor {
                        r -= divisor;
                        q |= 1;
                    }
                }
                (r, q)
            } else {
                (a.sig as u128, 0)
            };
            // One step below the divisor, compare in half units.
            let (unit, divisor) = if steps < 0 { (base - 64, divisor << 1) } else { (base - 63, divisor) };
            let mut sign = a.sign;
            if complete && nearest && (2 * r > divisor || 2 * r == divisor && q & 1 != 0) {
                r = divisor - r;
                q = q.wrapping_add(1);
                sign = !sign;
            }
            let n = if r == 0 {
                Num::zero(a.sign)
            } else {
                soft::round(sign, unit + 127, r, EXTENDED, Round::Nearest, &mut flags)
            };
            f.put(0, n);
            if complete {
                let bit = |n: u64, c: u16| if q >> n & 1 != 0 { c } else { 0 };
                f.status |= bit(2, C0) | bit(1, C3) | bit(0, C1);
            } else {
                f.status |= C2;
            }
            f.raise(flags);
        }
    }
}

fn load_bcd(low: u64, high: u16) -> Num {
    let mut v = 0i64;
    for i in (0..18).rev() {
        let digit = if i < 16 { low >> (4 * i) & 15 } else { (high as u64) >> (4 * (i - 16)) & 15 };
        v = v * 10 + digit as i64;
    }
    if v == 0 {
        Num::zero(high & 0x8000 != 0)
    } else if high & 0x8000 != 0 {
        Num::from_int(-v)
    } else {
        Num::from_int(v)
    }
}

fn store_bcd(f: &mut Fpu, n: Num) -> (u64, u16) {
    let mut flags = 0;
    let rc = f.rounding();
    let v = soft::to_int(n, 64, rc, &mut flags);
    if flags & soft::INVALID != 0 || v.unsigned_abs() >= 1_000_000_000_000_000_000 {
        f.raise(soft::INVALID);
        return (0xc000_0000_0000_0000, 0xffff);
    }
    f.raise(flags);
    let mut m = v.unsigned_abs();
    let (mut low, mut high) = (0u64, (n.sign as u16) << 15);
    for i in 0..18 {
        let digit = m % 10;
        m /= 10;
        if i < 16 {
            low |= digit << (4 * i);
        } else {
            high |= (digit << (4 * (i - 16))) as u16;
        }
    }
    (low, high)
}

/// `FLD1` and the other constants, rounded to extended precision.
fn constant(n: u8, rc: Round) -> Num {
    // Significand, exponent, and whether the discarded bits exceed a half.
    let (sig, exp, above_half) = match n {
        0 => return Num::from_int(1),
        1 => (0xd49a_784b_cd1b_8afe, 1, false),
        2 => (0xb8aa_3b29_5c17_f0bb, 0, true),
        3 => (0xc90f_daa2_2168_c234, 1, true),
        4 => (0x9a20_9a84_fbcf_f798, -2, true),
        5 => (0xb172_17f7_d1cf_79ab, -1, true),
        _ => return Num::zero(false),
    };
    // The stored significands are truncated.
    let up = match rc {
        Round::Nearest => above_half,
        Round::Up => true,
        _ => false,
    };
    let mut c = Num::from_f80(sig, (16383 + exp) as u16);
    c.sig += up as u64;
    c
}

fn examine(f: &mut Fpu) {
    let s = f.slot(0);
    let (m, e) = f.regs[s];
    let exponent = e & 0x7fff;
    let class = if f.empty >> s & 1 != 0 {
        C3 | C0
    } else if exponent == 0x7fff {
        if m << 1 == 0 {
            C2 | C0
        } else {
            C0
        }
    } else if exponent == 0 {
        if m == 0 {
            C3
        } else {
            C3 | C2
        }
    } else if m >> 63 == 0 {
        0
    } else {
        C2
    };
    f.set_conditions(class | if e >> 15 != 0 { C1 } else { 0 });
}

fn condition(s: &State, n: u8, negate: bool) -> bool {
    let c = match n {
        0 => s.cf != 0,
        1 => s.zf != 0,
        2 => s.cf != 0 || s.zf != 0,
        _ => s.pf != 0,
    };
    c != negate
}

/// The mask of valid bits of a result, by store width.
fn store(f: &mut Fpu, n: Num, bits: u32) -> u64 {
    // A value that already fits is stored as it is.
    let (width, range) = if bits == 32 { (24, -126..=127) } else { (53, -1022..=1023) };
    if n.kind == Kind::Finite && !n.denormal && n.sig << width == 0 && range.contains(&n.exp) {
        f.finish(0, false);
        return if bits == 32 { n.to_f32() as u64 } else { n.to_f64() };
    }
    let mut flags = 0;
    let mut nan = soft::propagate(n, n, true, &mut flags);
    let format = if bits == 32 { SINGLE } else { DOUBLE };
    let r = match nan.take() {
        Some(n) => {
            f.finish(flags, false);
            n
        }
        None if n.kind == Kind::Finite => {
            f.rounded(|rc, flags| soft::round(n.sign, n.exp, (n.sig as u128) << 64, format, rc, flags))
        }
        None => n,
    };
    if bits == 32 {
        r.to_f32() as u64
    } else {
        r.to_f64()
    }
}

fn store_int(f: &mut Fpu, bits: u32, truncate: bool) -> u64 {
    let n = f.get(0);
    let rc = if truncate { Round::Zero } else { f.rounding() };
    let mut flags = 0;
    let v = soft::to_int(n, bits, rc, &mut flags);
    let up = flags & soft::PRECISION != 0 && v.unsigned_abs() != soft::to_int(n, bits, Round::Zero, &mut 0).unsigned_abs();
    f.finish(flags, up);
    v as u64
}

/// A memory operand of an arithmetic instruction, by escape byte.
fn operand(f: &mut Fpu, escape: u16, a: u64) -> Num {
    match escape {
        0xd8 => unquieted(f, Num::from_f32(a as u32)),
        0xda => Num::from_int(a as u32 as i32 as i64),
        0xdc => unquieted(f, Num::from_f64(a)),
        _ => Num::from_int(a as u16 as i16 as i64),
    }
}

/// Loading a shorter format quiets NaNs and notes denormals.
/// An arithmetic operand from memory. A signalling NaN stays one: which NaN
/// the result is depends on it.
fn unquieted(f: &mut Fpu, n: Num) -> Num {
    if n.denormal {
        f.raise(soft::DENORMAL);
    }
    Num { denormal: false, ..n }
}

fn widen(f: &mut Fpu, n: Num) -> Num {
    if n.is_signaling() {
        f.raise(soft::INVALID);
    } else if n.denormal {
        f.raise(soft::DENORMAL);
    }
    Num { denormal: false, ..n.quiet() }
}

/// The significand and exponent an instruction stores, for the second half of
/// an 80-bit result.
pub fn high(s: &mut State, opcode: u16) -> u64 {
    match opcode & 0xff38 {
        // FBSTP
        0xdf30 => {
            let n = s.fpu.get(0);
            let v = store_bcd(&mut s.fpu, n).1;
            s.fpu.pop();
            v as u64
        }
        // FSTP m80
        _ => {
            let e = if s.fpu.is_empty(0) { 0xffff } else { s.fpu.regs[s.fpu.slot(0)].1 };
            s.fpu.pop();
            e as u64
        }
    }
}

/// Execute one x87 instruction. `opcode` is the escape byte and ModRM. Returns
/// the value a memory form stores.
///
/// Instructions with 80-bit stores leave the stack alone; [`high`] pops it.
pub fn execute(s: &mut State, opcode: u16, a: u64, b: u64) -> u64 {
    let (escape, modrm) = (opcode >> 8, opcode as u8);
    let (reg, i) = (modrm >> 3 & 7, modrm & 7);
    s.fpu.underflow = false;
    let control_only = matches!((escape, modrm), (0xdb, 0xe0..=0xe4) | (0xdf, 0xe0))
        || modrm < 0xc0 && matches!((escape, reg), (0xd9, 4..=7) | (0xdd, 4 | 6 | 7));
    if !control_only {
        s.fpu.opcode = opcode & 0x7ff;
    }
    if modrm < 0xc0 {
        return memory(s, escape, reg, a, b);
    }
    let f = &mut s.fpu;
    match (escape, reg) {
        (0xd8, 2 | 3) => {
            let v = f.get(i);
            compare(f, v, false);
            if reg == 3 {
                f.pop();
            }
        }
        (0xd8, r) => {
            let v = f.get(i);
            arith(f, ARITH[r as usize].expect("checked by the decoder"), 0, v);
        }
        (0xdc | 0xde, r) if r != 2 && r != 3 => {
            // In these forms the reversed operations are encoded the other
            // way round.
            let op = match r {
                4 => Arith::SubReverse,
                5 => Arith::Sub,
                6 => Arith::DivReverse,
                7 => Arith::Div,
                r => ARITH[r as usize].expect("add or multiply"),
            };
            let v = f.get(0);
            arith(f, op, i, v);
            if escape == 0xde {
                f.pop();
            }
        }
        (0xde, _) => {
            // FCOMPP
            let v = f.get(1);
            compare(f, v, false);
            f.pop();
            f.pop();
        }
        (0xd9, 0) => {
            let v = if f.is_empty(i) {
                f.status |= STACK_FAULT;
                f.raise(soft::INVALID);
                Num::default_nan().to_f80()
            } else {
                f.regs[f.slot(i)]
            };
            f.push_raw(v);
        }
        (0xd9, 1) => {
            let (x, y) = (f.get(0), f.get(i));
            // Each register gets what the other had, or the NaN for nothing.
            f.underflow = false;
            f.put(0, y);
            f.put(i, x);
            f.status &= !C1;
        }
        (0xd9, _) => unary(s, modrm),
        (0xda, 0..=3) => fcmov(s, reg, i, false),
        (0xdb, 0..=3) => fcmov(s, reg, i, true),
        (0xda, _) => {
            let v = f.get(1);
            compare(f, v, true);
            f.pop();
            f.pop();
        }
        (0xdb, 4) => match i {
            2 => f.status &= !0x80ff,
            3 => *f = Fpu { regs: f.regs, opcode: 0, ..Fpu::default() },
            _ => {}
        },
        (0xdb, 5) => compare_flags(s, i, true),
        (0xdb, 6) => compare_flags(s, i, false),
        (0xdd, 0) => f.empty |= 1 << f.slot(i),
        (0xdd, 2 | 3) => {
            let v = f.get(0);
            f.put(i, v);
            if reg == 3 {
                f.pop();
            }
        }
        (0xdd, 4 | 5) => {
            let v = f.get(i);
            compare(f, v, true);
            if reg == 5 {
                f.pop();
            }
        }
        (0xdf, 0) => {
            f.empty |= 1 << f.slot(i);
            f.pop();
        }
        (0xdf, 4) => return f.status as u64,
        (0xdf, 5 | 6) => {
            compare_flags(s, i, reg == 5);
            s.fpu.pop();
        }
        _ => {}
    }
    0
}

fn fcmov(s: &mut State, n: u8, i: u8, negate: bool) {
    if s.fpu.is_empty(i) || s.fpu.is_empty(0) {
        s.fpu.status |= STACK_FAULT;
        s.fpu.raise(soft::INVALID);
        s.fpu.put(0, Num::default_nan());
    } else if condition(s, n, negate) {
        let v = s.fpu.regs[s.fpu.slot(i)];
        let top = s.fpu.slot(0);
        s.fpu.regs[top] = v;
    }
}

fn memory(s: &mut State, escape: u16, reg: u8, a: u64, b: u64) -> u64 {
    let f = &mut s.fpu;
    match (escape, reg) {
        (0xd8 | 0xda | 0xdc | 0xde, 2 | 3) => {
            let v = operand(f, escape, a);
            compare(f, v, false);
            if reg == 3 {
                f.pop();
            }
        }
        (0xd8 | 0xda | 0xdc | 0xde, r) => {
            let v = operand(f, escape, a);
            arith(f, ARITH[r as usize].expect("checked by the decoder"), 0, v);
        }
        (0xd9, 0) => {
            let v = widen(f, Num::from_f32(a as u32));
            f.push(v);
        }
        (0xd9, 2 | 3) | (0xdd, 2 | 3) => {
            let n = f.get(0);
            let v = store(f, n, if escape == 0xd9 { 32 } else { 64 });
            if reg == 3 {
                f.pop();
            }
            return v;
        }
        (0xd9, 5) => f.control = a as u16 | 0x40,
        (0xd9, 7) => return f.control as u64,
        (0xdb, 0) => f.push(Num::from_int(a as u32 as i32 as i64)),
        (0xdd, 0) => {
            let v = widen(f, Num::from_f64(a));
            f.push(v);
        }
        (0xdf, 0) => f.push(Num::from_int(a as u16 as i16 as i64)),
        (0xdf, 5) => f.push(Num::from_int(a as i64)),
        (0xdb | 0xdd | 0xdf, 1..=3) => {
            let bits = match escape {
                0xdb => 32,
                0xdd => 64,
                _ => 16,
            };
            let v = store_int(f, bits, reg == 1);
            if reg != 2 {
                f.pop();
            }
            return v;
        }
        (0xdf, 7) => {
            let v = store_int(f, 64, false);
            f.pop();
            return v;
        }
        (0xdb, 5) => f.push_raw((a, b as u16)),
        (0xdb, 7) => {
            return if f.is_empty(0) {
                f.status |= STACK_FAULT;
                f.raise(soft::INVALID);
                Num::default_nan().to_f80().0
            } else {
                f.regs[f.slot(0)].0
            };
        }
        (0xdf, 4) => f.push(load_bcd(a, b as u16)),
        (0xdf, 6) => {
            let n = f.get(0);
            return store_bcd(f, n).0;
        }
        (0xdd, 7) => return f.status as u64,
        _ => {}
    }
    0
}

/// The instructions of `D9 E0` to `D9 FF`, and `FNOP`.
fn unary(s: &mut State, modrm: u8) {
    let f = &mut s.fpu;
    match modrm {
        0xd0 => {}
        0xe0 | 0xe1 => {
            let mut v = f.get(0);
            v.sign = modrm == 0xe0 && !v.sign;
            f.put(0, v);
            f.status &= !C1;
        }
        0xe4 => compare(f, Num::zero(false), false),
        0xe5 => examine(f),
        0xe8..=0xee => {
            let v = constant(modrm - 0xe8, f.rounding());
            f.push(v);
        }
        0xf0 => {
            let x = f.get(0);
            approximate(f, 0, &[x], || (to_f64(x) * consts::LN_2).exp_m1());
        }
        0xf1 | 0xf9 => {
            let (x, y) = (f.get(0), f.get(1));
            approximate(f, 1, &[x, y], || {
                let x = to_f64(x);
                let log = if modrm == 0xf1 { x.log2() } else { x.ln_1p() * consts::LOG2_E };
                to_f64(y) * log
            });
            f.pop();
        }
        0xf2 | 0xfb | 0xfe | 0xff => {
            let x = f.get(0);
            let v = to_f64(x);
            f.status &= !C2;
            // Arguments this large are refused.
            if x.kind == Kind::Finite && x.exp >= 63 {
                f.status |= C2;
                return;
            }
            if matches!(modrm, 0xf2 | 0xfb) {
                f.require_room();
            }
            match modrm {
                0xf2 => {
                    approximate(f, 0, &[x], || v.tan());
                    f.push(Num::from_int(1));
                }
                0xfb => {
                    approximate(f, 0, &[x], || v.sin());
                    f.push(Num::zero(false));
                    approximate(f, 0, &[x], || v.cos());
                }
                0xfe => approximate(f, 0, &[x], || v.sin()),
                _ => approximate(f, 0, &[x], || v.cos()),
            }
        }
        0xf3 => {
            let (x, y) = (f.get(0), f.get(1));
            approximate(f, 1, &[x, y], || to_f64(y).atan2(to_f64(x)));
            f.pop();
        }
        0xf4 => {
            let x = f.get(0);
            f.require_room();
            match x.kind {
                Kind::Finite => {
                    f.put(0, Num::from_int(x.exp as i64));
                    f.push(Num { exp: 0, denormal: false, ..x });
                }
                Kind::Zero => {
                    f.raise(soft::ZERO_DIVIDE);
                    f.put(0, Num::infinity(true));
                    f.push(x);
                }
                Kind::Infinite => {
                    f.put(0, Num::infinity(false));
                    f.push(x);
                }
                Kind::Nan => {
                    f.put(0, x.quiet());
                    f.push(x.quiet());
                }
            }
        }
        0xf5 => remainder(f, true),
        0xf8 => remainder(f, false),
        0xf6 | 0xf7 => {
            f.set_top(if modrm == 0xf6 { f.top().wrapping_sub(1) } else { f.top() + 1 });
            f.status &= !C1;
        }
        0xfa => {
            let x = f.get(0);
            let format = f.format();
            let mut flags = 0;
            let r = match soft::propagate(x, x, true, &mut flags) {
                Some(n) => {
                    f.finish(flags, false);
                    n
                }
                None => f.rounded(|rc, flags| soft::sqrt(x, format, rc, flags)),
            };
            f.put(0, r);
        }
        0xfc => {
            let x = f.get(0);
            let mut flags = 0;
            let r = match soft::propagate(x, x, true, &mut flags) {
                Some(n) => {
                    f.finish(flags, false);
                    n
                }
                None => f.rounded(|rc, flags| soft::round_to_integer(x, rc, flags)),
            };
            f.put(0, r);
        }
        0xfd => scale(f),
        _ => {}
    }
}

fn scale(f: &mut Fpu) {
    let (x, y) = (f.get(0), f.get(1));
    let mut flags = 0;
    if let Some(n) = soft::propagate(x, y, true, &mut flags) {
        f.raise(flags);
        f.put(0, n);
        return;
    }
    let result = match (x.kind, y.kind) {
        (Kind::Zero, Kind::Infinite) if !y.sign => None,
        (Kind::Infinite, Kind::Infinite) if y.sign => None,
        (_, Kind::Infinite) => Some(match (y.sign, x.kind) {
            (false, _) => Num::infinity(x.sign),
            (true, _) => Num::zero(x.sign),
        }),
        (Kind::Finite, _) => {
            let by = soft::to_int(y, 32, Round::Zero, &mut 0) as i32;
            // Out of range saturates, which the rounding turns into the limit.
            let by = if y.kind == Kind::Finite && y.exp >= 16 { if y.sign { -65536 } else { 65536 } } else { by };
            Some(soft::round(x.sign, x.exp + by, (x.sig as u128) << 64, EXTENDED, f.rounding(), &mut flags))
        }
        _ => Some(x),
    };
    let result = result.unwrap_or_else(|| {
        flags |= soft::INVALID;
        Num::default_nan()
    });
    f.raise(flags);
    f.put(0, result);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The host's arithmetic gives the bits and flags of the software one.
    #[test]
    fn host_matches_software() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let mut checked = 0;
        for precision in [24, 53] {
            let format = Format { precision, ..EXTENDED };
            for n in 0..1_000_000 {
                let mut number = || {
                    let r = next();
                    // Mostly near each other, where rounding is hardest.
                    let spread = if n & 1 == 0 { 3 } else { 80 };
                    let exp = (next() % (2 * spread)) as i32 - spread as i32;
                    let mut sig = r | 1 << 63;
                    sig &= !0 << (64 - precision);
                    if r % 7 == 0 {
                        sig &= !0 << 60;
                    }
                    let kind = if r % 29 == 0 { Kind::Zero } else { Kind::Finite };
                    let sig = if kind == Kind::Zero { 0 } else { sig };
                    Num { kind, sign: r >> 1 & 1 != 0, exp: if sig == 0 { 0 } else { exp }, sig, denormal: false }
                };
                let (x, y) = (number(), number());
                for op in [Arith::Add, Arith::Sub, Arith::Mul, Arith::Div] {
                    let rc = Round::from_bits(n as u32 >> 1);
                    let Some((got, flags, up)) = host_arith(x, y, op, format, rc) else { continue };
                    let soft = |rc, flags: &mut u8| match op {
                        Arith::Add => soft::add(x, y, format, rc, flags),
                        Arith::Mul => soft::mul(x, y, format, rc, flags),
                        Arith::Sub | Arith::SubReverse => soft::sub(x, y, format, rc, flags),
                        Arith::Div | Arith::DivReverse => soft::div(x, y, format, rc, flags),
                    };
                    let mut want = 0;
                    let exact = soft(rc, &mut want);
                    let truncated = soft(Round::Zero, &mut 0);
                    let larger = (exact.exp, exact.sig) != (truncated.exp, truncated.sig);
                    assert_eq!(got.to_f80(), exact.to_f80(), "{x:?} {y:?} {precision} {rc:?}");
                    assert_eq!(flags, want, "{x:?} {y:?} {precision}");
                    assert_eq!(up, larger && want & soft::PRECISION != 0, "{x:?} {y:?} {precision}");
                    checked += 1;
                }
            }
        }
        assert!(checked > 7_000_000, "{checked}");
    }
}
