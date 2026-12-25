//! IEEE 754 arithmetic in the three formats of x86, with all rounding modes.
//! Results are exact and then rounded once.

/// Exception flags, at their positions in MXCSR and the x87 status word.
pub const INVALID: u8 = 1;
pub const DENORMAL: u8 = 2;
pub const ZERO_DIVIDE: u8 = 4;
pub const OVERFLOW: u8 = 8;
pub const UNDERFLOW: u8 = 16;
pub const PRECISION: u8 = 32;

/// Rounding control, as encoded by the hardware.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Round {
    Nearest,
    Down,
    Up,
    Zero,
}

impl Round {
    pub fn from_bits(b: u32) -> Round {
        [Round::Nearest, Round::Down, Round::Up, Round::Zero][(b & 3) as usize]
    }
}

#[derive(Clone, Copy)]
pub struct Format {
    /// Significand bits, including the leading one.
    pub precision: u32,
    pub exponent_bits: u32,
}

pub const SINGLE: Format = Format { precision: 24, exponent_bits: 8 };
pub const DOUBLE: Format = Format { precision: 53, exponent_bits: 11 };
pub const EXTENDED: Format = Format { precision: 64, exponent_bits: 15 };
pub const HALF: Format = Format { precision: 11, exponent_bits: 5 };

impl Format {
    pub const fn max_exp(self) -> i32 {
        (1 << (self.exponent_bits - 1)) - 1
    }
    pub const fn min_exp(self) -> i32 {
        1 - self.max_exp()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Zero,
    /// `sig * 2^(exp - 63)`, with the top bit of `sig` set.
    Finite,
    Infinite,
    /// `sig` holds the bits below the exponent, left aligned.
    Nan,
}

#[derive(Clone, Copy, Debug)]
pub struct Num {
    pub kind: Kind,
    pub sign: bool,
    pub exp: i32,
    pub sig: u64,
    pub denormal: bool,
}

const QUIET: u64 = 1 << 62;

impl Num {
    pub const fn zero(sign: bool) -> Num {
        Num { kind: Kind::Zero, sign, exp: 0, sig: 0, denormal: false }
    }
    pub const fn infinity(sign: bool) -> Num {
        Num { kind: Kind::Infinite, sign, exp: 0, sig: 1 << 63, denormal: false }
    }
    /// The NaN that invalid operations produce.
    pub const fn default_nan() -> Num {
        Num { kind: Kind::Nan, sign: true, exp: 0, sig: 1 << 63 | QUIET, denormal: false }
    }
    pub fn is_nan(self) -> bool {
        self.kind == Kind::Nan
    }
    pub fn is_signaling(self) -> bool {
        self.is_nan() && self.sig & QUIET == 0
    }
    pub fn quiet(mut self) -> Num {
        if self.is_nan() {
            self.sig |= QUIET | 1 << 63;
        }
        self
    }

    fn finite(sign: bool, exp: i32, sig: u64, denormal: bool) -> Num {
        if sig == 0 {
            return Num::zero(sign);
        }
        let shift = sig.leading_zeros();
        Num { kind: Kind::Finite, sign, exp: exp - shift as i32, sig: sig << shift, denormal }
    }

    pub fn from_f32(v: u32) -> Num {
        let (sign, e, m) = (v >> 31 != 0, (v >> 23 & 0xff) as i32, (v as u64) & 0x7f_ffff);
        match e {
            0xff if m == 0 => Num::infinity(sign),
            0xff => Num { kind: Kind::Nan, sign, exp: 0, sig: 1 << 63 | m << 40, denormal: false },
            0 => Num::finite(sign, -126, m << 40, m != 0),
            _ => Num::finite(sign, e - 127, 1 << 63 | m << 40, false),
        }
    }

    pub fn from_f64(v: u64) -> Num {
        let (sign, e, m) = (v >> 63 != 0, (v >> 52 & 0x7ff) as i32, v & 0x000f_ffff_ffff_ffff);
        match e {
            0x7ff if m == 0 => Num::infinity(sign),
            0x7ff => Num { kind: Kind::Nan, sign, exp: 0, sig: 1 << 63 | m << 11, denormal: false },
            0 => Num::finite(sign, -1022, m << 11, m != 0),
            _ => Num::finite(sign, e - 1023, 1 << 63 | m << 11, false),
        }
    }

    pub fn from_f80(mant: u64, sexp: u16) -> Num {
        let (sign, e) = (sexp >> 15 != 0, (sexp & 0x7fff) as i32);
        match e {
            0x7fff if mant << 1 == 0 => Num::infinity(sign),
            0x7fff => Num { kind: Kind::Nan, sign, exp: 0, sig: mant | 1 << 63, denormal: false },
            0 => Num::finite(sign, -16382, mant, mant != 0),
            _ => Num::finite(sign, e - 16383, mant, false),
        }
    }

    pub fn from_int(v: i64) -> Num {
        Num::finite(v < 0, 63, v.unsigned_abs(), false)
    }

    pub fn to_f32(self) -> u32 {
        let sign = (self.sign as u32) << 31;
        sign | match self.kind {
            Kind::Zero => 0,
            Kind::Infinite => 0x7f80_0000,
            Kind::Nan => 0x7f80_0000 | (self.sig >> 40) as u32 & 0x7f_ffff,
            Kind::Finite if self.exp < -126 => (self.sig >> (40 + (-126 - self.exp).min(23))) as u32,
            Kind::Finite => ((self.exp + 127) as u32) << 23 | (self.sig >> 40) as u32 & 0x7f_ffff,
        }
    }

    pub fn to_f64(self) -> u64 {
        let sign = (self.sign as u64) << 63;
        let fraction = 0x000f_ffff_ffff_ffff;
        sign | match self.kind {
            Kind::Zero => 0,
            Kind::Infinite => 0x7ff << 52,
            Kind::Nan => 0x7ff << 52 | self.sig >> 11 & fraction,
            Kind::Finite if self.exp < -1022 => self.sig >> (11 + (-1022 - self.exp).min(52)),
            Kind::Finite => ((self.exp + 1023) as u64) << 52 | self.sig >> 11 & fraction,
        }
    }

    /// Mantissa and sign-and-exponent.
    pub fn to_f80(self) -> (u64, u16) {
        let sign = (self.sign as u16) << 15;
        match self.kind {
            Kind::Zero => (0, sign),
            Kind::Infinite => (1 << 63, sign | 0x7fff),
            Kind::Nan => (self.sig, sign | 0x7fff),
            Kind::Finite if self.exp < -16382 => (self.sig >> (-16382 - self.exp).min(63), sign),
            Kind::Finite => (self.sig, sign | (self.exp + 16383) as u16),
        }
    }
}

/// Shift right, keeping in the lowest bit whether anything was lost.
fn shift_sticky(v: u128, n: u32) -> u128 {
    match n {
        0 => v,
        1..=127 => v >> n | (v << (128 - n) != 0) as u128,
        _ => (v != 0) as u128,
    }
}

/// Round `sig * 2^(exp - 127)`; the lowest bit of `sig` may be a sticky bit.
/// `top_exp` bounds the exponent independently of the precision.
pub fn round(sign: bool, exp: i32, sig: u128, f: Format, rc: Round, flags: &mut u8) -> Num {
    if sig == 0 {
        return Num::zero(sign);
    }
    let shift = sig.leading_zeros();
    let (mut exp, sig) = (exp - shift as i32, sig << shift);
    // Below the smallest exponent, precision is lost instead.
    let tiny = exp < f.min_exp();
    let drop = 128 - f.precision + if tiny { (f.min_exp() - exp).min(130) as u32 } else { 0 };
    let (mut kept, rest, half) = if drop < 128 {
        (sig >> drop, sig & ((1u128 << drop) - 1), 1u128 << (drop - 1))
    } else {
        // Everything is below the last place; only its relation to half counts.
        let at = if drop == 128 { sig } else { shift_sticky(sig, drop - 128) };
        (0, at, 1u128 << 127)
    };
    let up = match rc {
        Round::Nearest => rest > half || rest == half && kept & 1 != 0,
        Round::Down => sign && rest != 0,
        Round::Up => !sign && rest != 0,
        Round::Zero => false,
    };
    if rest != 0 {
        *flags |= PRECISION;
        if tiny {
            *flags |= UNDERFLOW;
        }
    }
    kept += up as u128;
    let precision = f.precision;
    if tiny {
        // `kept` counts units of 2^(min_exp - precision + 1).
        let out = Num::finite(sign, f.min_exp() + 63 - precision as i32 + 1, kept as u64, false);
        return out;
    }
    if kept >> precision != 0 {
        kept >>= 1;
        exp += 1;
    }
    if exp > f.max_exp() {
        *flags |= OVERFLOW | PRECISION;
        let to_infinity = match rc {
            Round::Nearest => true,
            Round::Down => sign,
            Round::Up => !sign,
            Round::Zero => false,
        };
        return if to_infinity {
            Num::infinity(sign)
        } else {
            Num { kind: Kind::Finite, sign, exp: f.max_exp(), sig: u64::MAX << (64 - precision), denormal: false }
        };
    }
    Num { kind: Kind::Finite, sign, exp, sig: (kept << (64 - precision)) as u64, denormal: false }
}

/// The NaN an operation on `a` and `b` returns, if either is one. The SSE rule
/// prefers the first operand; the x87 the one with the larger significand.
pub fn propagate(a: Num, b: Num, x87: bool, flags: &mut u8) -> Option<Num> {
    if a.is_signaling() || b.is_signaling() {
        *flags |= INVALID;
    }
    Some(
        match (a.is_nan(), b.is_nan()) {
            (true, true) if x87 => {
                let (qa, qb) = (a.quiet(), b.quiet());
                if a.is_signaling() != b.is_signaling() {
                    // A quiet NaN wins over a signalling one.
                    if a.is_signaling() { qb } else { qa }
                } else if qa.sig > qb.sig || qa.sig == qb.sig && !qa.sign {
                    qa
                } else {
                    qb
                }
            }
            (true, _) => a,
            (false, true) => b,
            _ => return None,
        }
        .quiet(),
    )
}

fn invalid(flags: &mut u8) -> Num {
    *flags |= INVALID;
    Num::default_nan()
}

fn wide(n: Num) -> u128 {
    (n.sig as u128) << 64
}

fn note_denormal(a: Num, b: Num, flags: &mut u8) {
    if a.denormal || b.denormal {
        *flags |= DENORMAL;
    }
}

pub fn add(a: Num, b: Num, f: Format, rc: Round, flags: &mut u8) -> Num {
    note_denormal(a, b, flags);
    match (a.kind, b.kind) {
        (Kind::Infinite, Kind::Infinite) if a.sign != b.sign => invalid(flags),
        (Kind::Infinite, _) => a,
        (_, Kind::Infinite) => b,
        (Kind::Zero, Kind::Zero) => {
            Num::zero(if a.sign == b.sign { a.sign } else { rc == Round::Down })
        }
        (Kind::Zero, _) => round(b.sign, b.exp, wide(b), f, rc, flags),
        (_, Kind::Zero) => round(a.sign, a.exp, wide(a), f, rc, flags),
        _ => {
            let (big, small) = if (a.exp, a.sig) >= (b.exp, b.sig) { (a, b) } else { (b, a) };
            // One bit of headroom for the carry.
            let x = wide(big) >> 1;
            let y = shift_sticky(wide(small) >> 1, (big.exp - small.exp).min(200) as u32);
            let sum = if big.sign == small.sign { x + y } else { x - y };
            if sum == 0 {
                return Num::zero(rc == Round::Down);
            }
            round(big.sign, big.exp + 1, sum, f, rc, flags)
        }
    }
}

pub fn sub(a: Num, b: Num, f: Format, rc: Round, flags: &mut u8) -> Num {
    add(a, Num { sign: !b.sign, ..b }, f, rc, flags)
}

pub fn mul(a: Num, b: Num, f: Format, rc: Round, flags: &mut u8) -> Num {
    note_denormal(a, b, flags);
    let sign = a.sign != b.sign;
    match (a.kind, b.kind) {
        (Kind::Infinite, Kind::Zero) | (Kind::Zero, Kind::Infinite) => invalid(flags),
        (Kind::Infinite, _) | (_, Kind::Infinite) => Num::infinity(sign),
        (Kind::Zero, _) | (_, Kind::Zero) => Num::zero(sign),
        _ => round(sign, a.exp + b.exp + 1, a.sig as u128 * b.sig as u128, f, rc, flags),
    }
}

/// `x * y + z`, rounded once. The operands must not be NaNs and have at most 53
/// significant bits.
pub fn mul_add(x: Num, y: Num, z: Num, f: Format, rc: Round, flags: &mut u8) -> Num {
    note_denormal(x, y, flags);
    note_denormal(z, z, flags);
    let sign = x.sign != y.sign;
    match (x.kind, y.kind) {
        (Kind::Infinite, Kind::Zero) | (Kind::Zero, Kind::Infinite) => return invalid(flags),
        (Kind::Infinite, _) | (_, Kind::Infinite) => {
            let opposed = z.kind == Kind::Infinite && z.sign != sign;
            return if opposed { invalid(flags) } else { Num::infinity(sign) };
        }
        _ => {}
    }
    if z.kind == Kind::Infinite {
        return z;
    }
    if x.kind == Kind::Zero || y.kind == Kind::Zero {
        return match z.kind {
            Kind::Zero => Num::zero(if sign == z.sign { sign } else { rc == Round::Down }),
            _ => round(z.sign, z.exp, wide(z), f, rc, flags),
        };
    }
    let product = x.sig as u128 * y.sig as u128;
    let exp = x.exp + y.exp + 1;
    if z.kind == Kind::Zero {
        return round(sign, exp, product, f, rc, flags);
    }
    // Both normalized, with one bit of headroom for the carry.
    let shift = product.leading_zeros();
    let p = (sign, exp - shift as i32, (product << shift) >> 1);
    let q = (z.sign, z.exp, wide(z) >> 1);
    let (big, small) = if (p.1, p.2) >= (q.1, q.2) { (p, q) } else { (q, p) };
    let aligned = shift_sticky(small.2, (big.1 - small.1).min(200) as u32);
    let sum = if big.0 == small.0 { big.2 + aligned } else { big.2 - aligned };
    if sum == 0 {
        return Num::zero(rc == Round::Down);
    }
    round(big.0, big.1 + 1, sum, f, rc, flags)
}

pub fn div(a: Num, b: Num, f: Format, rc: Round, flags: &mut u8) -> Num {
    note_denormal(a, b, flags);
    let sign = a.sign != b.sign;
    match (a.kind, b.kind) {
        (Kind::Infinite, Kind::Infinite) | (Kind::Zero, Kind::Zero) => invalid(flags),
        (Kind::Infinite, _) => Num::infinity(sign),
        (_, Kind::Infinite) | (Kind::Zero, _) => Num::zero(sign),
        (_, Kind::Zero) => {
            *flags |= ZERO_DIVIDE;
            Num::infinity(sign)
        }
        _ => {
            let n = (a.sig as u128) << 64;
            let d = b.sig as u128;
            let (q, r) = (n / d, n % d);
            // The quotient has 64 or 65 bits; two more decide the rounding.
            let guard = (r << 2) / d;
            let sticky = (r << 2) % d != 0;
            let q = q << 2 | guard;
            round(sign, a.exp - b.exp + 127 - 66, q | sticky as u128, f, rc, flags)
        }
    }
}

pub fn sqrt(a: Num, f: Format, rc: Round, flags: &mut u8) -> Num {
    note_denormal(a, a, flags);
    match a.kind {
        Kind::Zero => a,
        Kind::Infinite if !a.sign => a,
        _ if a.sign => invalid(flags),
        _ => {
            // Make the exponent of the radicand even.
            let odd = a.exp & 1;
            let n = (a.sig as u128) << (63 + odd);
            let r = n.isqrt();
            let rest = n - r * r;
            let guard = rest > r;
            let sig = r << 2 | (guard as u128) << 1 | (rest != 0) as u128;
            // n = a * 2^(126 + odd - exp), and sig is 4 * sqrt(n).
            round(false, (a.exp - odd) / 2 + 127 - 65, sig, f, rc, flags)
        }
    }
}

/// Round to an integer value, keeping the floating-point form.
pub fn round_to_integer(a: Num, rc: Round, flags: &mut u8) -> Num {
    if a.kind != Kind::Finite || a.exp >= 63 {
        return a;
    }
    let (kept, lost) = integer_parts(a, rc);
    if lost {
        *flags |= PRECISION;
    }
    Num::finite(a.sign, 63, kept, false)
}

/// Magnitude rounded to an integer; `exp` must be below 64.
fn integer_parts(a: Num, rc: Round) -> (u64, bool) {
    let wide = shift_sticky((a.sig as u128) << 64, (63 - a.exp) as u32);
    let (kept, rest) = ((wide >> 64) as u64, wide as u64);
    let half = 1u64 << 63;
    let up = match rc {
        Round::Nearest => rest > half || rest == half && kept & 1 != 0,
        Round::Down => a.sign && rest != 0,
        Round::Up => !a.sign && rest != 0,
        Round::Zero => false,
    };
    (kept.wrapping_add(up as u64), rest != 0)
}

/// Convert to a signed integer of `bits` bits. Out of range gives the
/// "integer indefinite" value, the most negative one.
pub fn to_int(a: Num, bits: u32, rc: Round, flags: &mut u8) -> i64 {
    let indefinite = (i64::MIN) >> (64 - bits);
    let bad = |flags: &mut u8| {
        *flags |= INVALID;
        indefinite
    };
    match a.kind {
        Kind::Zero => 0,
        Kind::Finite if a.exp < 64 => {
            let (v, lost) = integer_parts(a, rc);
            let limit = 1u64 << (bits - 1);
            if v > limit || v == limit && !a.sign {
                return bad(flags);
            }
            if lost {
                *flags |= PRECISION;
            }
            if a.sign {
                (v as i64).wrapping_neg()
            } else {
                v as i64
            }
        }
        _ => bad(flags),
    }
}

/// `None` if unordered.
pub fn compare(a: Num, b: Num) -> Option<std::cmp::Ordering> {
    use std::cmp::Ordering::*;
    if a.is_nan() || b.is_nan() {
        return None;
    }
    let rank = |n: Num| {
        let magnitude = match n.kind {
            Kind::Zero => (0, 0, 0),
            Kind::Finite => (1, n.exp, n.sig),
            _ => (2, 0, 0),
        };
        (if n.kind == Kind::Zero { false } else { n.sign }, magnitude)
    };
    let ((sa, ma), (sb, mb)) = (rank(a), rank(b));
    Some(match (sa, sb) {
        (false, true) => Greater,
        (true, false) => Less,
        (false, false) => ma.cmp(&mb),
        (true, true) => mb.cmp(&ma),
    })
}
