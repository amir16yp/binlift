//! The functions that came after SSE3.

use super::{lanes, pack, saturate, saturate_unsigned, signed, Code, Control};
use crate::helpers::soft::{self, Format, Kind, Round, DOUBLE, HALF, SINGLE};

/// Combine neighbouring lanes of `a`, then of `b`.
fn pairs(a: u64, b: u64, bits: u32, f: impl Fn(i64, i64) -> u64) -> u64 {
    let mask = u64::MAX >> (64 - bits);
    let half = |v: u64| {
        (0..32 / bits).fold(0, |r, i| {
            let (x, y) = (v >> (2 * i * bits), v >> ((2 * i + 1) * bits));
            r | (f(signed(x, bits), signed(y, bits)) & mask) << (i * bits)
        })
    };
    half(a) | half(b) << 32
}

fn byte(low: u64, high: u64, i: usize) -> u8 {
    ([low, high][i / 8] >> (8 * (i % 8))) as u8
}

/// Multiplication in the field of AES.
const fn gf_mul(a: u8, b: u8) -> u8 {
    let (mut a, mut b, mut r) = (a, b, 0);
    while b != 0 {
        if b & 1 != 0 {
            r ^= a;
        }
        a = a << 1 ^ if a & 0x80 != 0 { 0x1b } else { 0 };
        b >>= 1;
    }
    r
}

/// The substitution box and its inverse.
const SBOXES: ([u8; 256], [u8; 256]) = {
    let mut forward = [0u8; 256];
    let mut backward = [0u8; 256];
    let mut x = 0;
    while x < 256 {
        // The inverse in the field, zero being its own.
        let mut inverse = 0;
        let mut y = 1;
        while y < 256 {
            if gf_mul(x as u8, y as u8) == 1 {
                inverse = y as u8;
            }
            y += 1;
        }
        let mut s = inverse ^ 0x63;
        let mut r = 1;
        while r < 5 {
            s ^= inverse.rotate_left(r);
            r += 1;
        }
        forward[x] = s;
        backward[s as usize] = x as u8;
        x += 1;
    }
    (forward, backward)
};

fn mix_columns(s: [u8; 16], matrix: [u8; 4]) -> [u8; 16] {
    std::array::from_fn(|i| {
        let (column, row) = (i / 4 * 4, i % 4);
        (0..4).fold(0, |r, k| r ^ gf_mul(s[column + k], matrix[(k + 4 - row) % 4]))
    })
}

fn aes_state(low: u64, high: u64) -> [u8; 16] {
    std::array::from_fn(|i| byte(low, high, i))
}

fn quad(s: [u8; 16], half: u64) -> u64 {
    let at = 8 * (half & 1) as usize;
    u64::from_le_bytes(std::array::from_fn(|i| s[at + i]))
}

fn aes_round(code: Code, low: u64, high: u64) -> [u8; 16] {
    let decrypt = matches!(code, Code::AesDec | Code::AesDecLast);
    let s = aes_state(low, high);
    let table = if decrypt { &SBOXES.1 } else { &SBOXES.0 };
    // ShiftRows, or its inverse, and SubBytes.
    let shifted: [u8; 16] = std::array::from_fn(|i| {
        let (column, row) = (i / 4, i % 4);
        let from = if decrypt { column + 4 - row } else { column + row };
        table[s[row + 4 * (from % 4)] as usize]
    });
    match code {
        Code::AesEnc => mix_columns(shifted, [2, 3, 1, 1]),
        Code::AesDec => mix_columns(shifted, [14, 11, 13, 9]),
        _ => shifted,
    }
}

fn sub_word(v: u32) -> u32 {
    u32::from_le_bytes(v.to_le_bytes().map(|b| SBOXES.0[b as usize]))
}

fn half_to_single(h: u16) -> u32 {
    let (sign, exp, fraction) = ((h as u32 >> 15) << 31, (h >> 10 & 31) as u32, (h & 0x3ff) as u32);
    sign | match exp {
        0 => (fraction as f32 * f32::from_bits(0x3380_0000)).to_bits(),
        31 if fraction == 0 => 0x7f80_0000,
        31 => 0x7fc0_0000 | fraction << 13,
        _ => (exp + 112) << 23 | fraction << 13,
    }
}

fn single_to_half(v: u32, rc: Round, ctl: Control) -> u16 {
    let n = ctl.read(v as u64, SINGLE);
    let mut flags = 0;
    let n = match n.kind {
        Kind::Finite => soft::round(n.sign, n.exp, (n.sig as u128) << 64, HALF, rc, &mut flags),
        _ => n,
    };
    let sign = (n.sign as u16) << 15;
    let fraction = (n.sig >> 53) as u16 & 0x3ff;
    sign | match n.kind {
        Kind::Zero => 0,
        Kind::Infinite => 0x7c00,
        Kind::Nan => 0x7e00 | fraction,
        // Denormals count units of 2^-24.
        Kind::Finite if n.exp < -14 => (n.sig >> (39 - n.exp).min(63)) as u16,
        Kind::Finite => ((n.exp + 15) as u16) << 10 | fraction,
    }
}

/// The rounding mode an immediate of `ROUNDPS` and relatives asks for.
fn immediate_rounding(imm: u64, ctl: Control) -> Round {
    if imm & 4 != 0 {
        ctl.rc
    } else {
        Round::from_bits(imm as u32)
    }
}

fn round_lane(v: u64, f: Format, rc: Round, ctl: Control) -> u64 {
    let n = ctl.read(v, f);
    let mut flags = 0;
    let r = if n.is_nan() { n.quiet() } else { soft::round_to_integer(n, rc, &mut flags) };
    r.to_bits(f)
}

/// `x * y + z` in one lane. Parameter bits: negate the product, negate the
/// addend, and alternate the addend's sign between lanes.
fn fused(x: u64, y: u64, z: u64, f: Format, param: u64, odd: bool, ctl: Control) -> u64 {
    let (mut x, y, mut z) = (ctl.read(x, f), ctl.read(y, f), ctl.read(z, f));
    // The first NaN in the order of the formula, unchanged by any negation.
    if let Some(n) = [x, y, z].into_iter().find(|n| n.is_nan()) {
        return n.quiet().to_bits(f);
    }
    x.sign ^= param & 1 != 0;
    z.sign ^= (param & 2 != 0) ^ (param & 4 != 0 && !odd);
    let mut flags = 0;
    ctl.write(soft::mul_add(x, y, z, f, ctl.rc, &mut flags), f)
}

pub(super) fn pure(code: Code, a: u64, b: u64, c: u64, ctl: Control, param: u64) -> u64 {
    use Code::*;
    let low32 = |v: u64| v & 0xffff_ffff;
    let both = |f: &dyn Fn(u64) -> u64| f(low32(a)) | f(a >> 32) << 32;
    match code {
        RoundPs => both(&|v| round_lane(v, SINGLE, immediate_rounding(param, ctl), ctl)),
        RoundSs => round_lane(low32(a), SINGLE, immediate_rounding(param, ctl), ctl),
        RoundPd => round_lane(a, DOUBLE, immediate_rounding(param, ctl), ctl),
        FmaPs => {
            let lane = |shift: u32, odd| fused(low32(a >> shift), low32(b >> shift), low32(c >> shift), SINGLE, param, odd, ctl);
            lane(0, false) | lane(32, true) << 32
        }
        FmaSs => fused(low32(a), low32(b), low32(c), SINGLE, param, false, ctl),
        // Bit 3 says which half of a 128-bit register this is.
        FmaPd | FmaSd => fused(a, b, c, DOUBLE, param, param & 8 != 0, ctl),
        SingleToHalf => {
            let rc = immediate_rounding(param, ctl);
            single_to_half(a as u32, rc, ctl) as u64 | (single_to_half((a >> 32) as u32, rc, ctl) as u64) << 16
        }
        HalfToSingle => half_to_single(a as u16) as u64 | (half_to_single((a >> 16) as u16) as u64) << 32,
        HAddW => pairs(a, b, 16, |x, y| (x + y) as u64),
        HAddD => pairs(a, b, 32, |x, y| (x + y) as u64),
        HAddSw => pairs(a, b, 16, |x, y| saturate(x + y, 16)),
        HSubW => pairs(a, b, 16, |x, y| (x - y) as u64),
        HSubD => pairs(a, b, 32, |x, y| (x - y) as u64),
        HSubSw => pairs(a, b, 16, |x, y| saturate(x - y, 16)),
        MaddUbSw => lanes(a, b, 16, |x, y| {
            let product = |shift: u32| (x >> shift & 0xff) as i64 * signed(y >> shift, 8);
            saturate(product(0) + product(8), 16)
        }),
        SignB | SignW | SignD => {
            let bits = match code {
                SignB => 8,
                SignW => 16,
                _ => 32,
            };
            lanes(a, b, bits, |x, y| match signed(y, bits) {
                0 => 0,
                s if s < 0 => x.wrapping_neg(),
                _ => x,
            })
        }
        MulHrSw => lanes(a, b, 16, |x, y| (((signed(x, 16) * signed(y, 16)) >> 14) + 1 >> 1) as u64),
        AbsB => lanes(a, a, 8, |x, _| signed(x, 8).unsigned_abs()),
        AbsW => lanes(a, a, 16, |x, _| signed(x, 16).unsigned_abs()),
        AbsD => lanes(a, a, 32, |x, _| signed(x, 32).unsigned_abs()),
        MulDq => (signed(a, 32) * signed(b, 32)) as u64,
        CmpEqQ => (a == b) as u64 * u64::MAX,
        CmpGtQ => (a as i64 > b as i64) as u64 * u64::MAX,
        PackUsDw => pack(a, b, 32, |v| saturate_unsigned(v, 16)),
        MinSb => lanes(a, b, 8, |x, y| signed(x, 8).min(signed(y, 8)) as u64),
        MaxSb => lanes(a, b, 8, |x, y| signed(x, 8).max(signed(y, 8)) as u64),
        MinSd32 => lanes(a, b, 32, |x, y| signed(x, 32).min(signed(y, 32)) as u64),
        MaxSd32 => lanes(a, b, 32, |x, y| signed(x, 32).max(signed(y, 32)) as u64),
        MinUw => lanes(a, b, 16, |x, y| x.min(y)),
        MaxUw => lanes(a, b, 16, |x, y| x.max(y)),
        MinUd => lanes(a, b, 32, |x, y| x.min(y)),
        MaxUd => lanes(a, b, 32, |x, y| x.max(y)),
        MulLoD => lanes(a, b, 32, u64::wrapping_mul),
        SrlVd => lanes(a, b, 32, |x, n| if n < 32 { x >> n } else { 0 }),
        SllVd => lanes(a, b, 32, |x, n| if n < 32 { x << n } else { 0 }),
        SraVd => lanes(a, b, 32, |x, n| (signed(x, 32) >> n.min(31)) as u64),
        SrlVq => a.checked_shr(b.min(64) as u32).unwrap_or(0),
        SllVq => a.checked_shl(b.min(64) as u32).unwrap_or(0),
        // Elements of the 128 bits `b:a` picked by those of `c`.
        PermilPs => lanes(c, c, 32, |i, _| [a, b][(i >> 1 & 1) as usize] >> (32 * (i & 1))),
        PermilPd => [a, b][(c >> 1 & 1) as usize],
        Shufb => u64::from_le_bytes(std::array::from_fn(|i| {
            let pick = byte(c, 0, i);
            if pick & 0x80 != 0 {
                0
            } else {
                byte(a, b, (pick & 15) as usize)
            }
        })),
        // Four sums of absolute differences between `c` and the bytes of `b:a`
        // from the parameter on.
        SadBlock => (0..4).fold(0, |r, i| {
            let sum: u64 =
                (0..4).map(|k| byte(a, b, param as usize + i + k).abs_diff(byte(c, 0, k)) as u64).sum();
            r | sum << (16 * i)
        }),
        MinPosWord => {
            let word = |i: u64| [a, b][(i / 4) as usize] >> (16 * (i % 4)) & 0xffff;
            let at = (0..8).min_by_key(|&i| word(i)).expect("eight words");
            word(at) | at << 16
        }
        AesEnc | AesEncLast | AesDec | AesDecLast => quad(aes_round(code, a, b), param) ^ c,
        AesImc => quad(mix_columns(aes_state(a, b), [14, 11, 13, 9]), param),
        // The parameter is the round constant, and in bit 8 the half.
        AesKeygen => {
            let word = sub_word(([a, b][(param >> 8 & 1) as usize] >> 32) as u32);
            word as u64 | ((word.rotate_right(8) ^ (param & 0xff) as u32) as u64) << 32
        }
        ClMul => {
            let product = (0..64).filter(|i| b >> i & 1 != 0).fold(0u128, |r, i| r ^ (a as u128) << i);
            (product >> (64 * (param & 1))) as u64
        }
        Popcnt => a.count_ones() as u64,
        // The parameter is the operand size.
        Tzcnt => (a.trailing_zeros() as u64).min(param),
        Lzcnt => a.leading_zeros() as u64 - (64 - param),
        Pdep => {
            let (mut mask, mut from, mut r) = (b, a, 0);
            while mask != 0 {
                if from & 1 != 0 {
                    r |= mask & mask.wrapping_neg();
                }
                from >>= 1;
                mask &= mask - 1;
            }
            r
        }
        Pext => {
            let (mut mask, mut r, mut n) = (b, 0, 0);
            while mask != 0 {
                if a & mask & mask.wrapping_neg() != 0 {
                    r |= 1 << n;
                }
                n += 1;
                mask &= mask - 1;
            }
            r
        }
        Bextr => {
            let (start, length) = (b & 0xff, b >> 8 & 0xff);
            let v = if start < param { a >> start } else { 0 };
            if length < 64 {
                v & !(u64::MAX << length)
            } else {
                v
            }
        }
        Bzhi => {
            let n = b & 0xff;
            if n < param {
                a & !(u64::MAX << n)
            } else {
                a
            }
        }
        // CRC-32C of the low `param` bytes of `b`.
        Crc32 => (0..8 * param).fold(low32(a), |crc, i| {
            let crc = crc ^ (b >> i & 1);
            crc >> 1 ^ if crc & 1 != 0 { 0x82f6_3b78 } else { 0 }
        }),
        _ => unreachable!("{code:?} is not an extension"),
    }
}
