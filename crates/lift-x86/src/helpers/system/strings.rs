//! `PCMPESTRI` and relatives.

use crate::state::State;

/// Run the comparison of `strings[0..2]` with `strings[2..4]`. Leaves the mask
/// form of the result in `strings[0..2]`.
pub(super) fn compare(s: &mut State, control: u32, a_length: u64, b_length: u64) -> u64 {
    let imm = control as u8;
    let (explicit, wide_length) = (control & 0x100 != 0, control & 0x200 != 0);
    let words = imm & 1 != 0;
    let signed = imm & 2 != 0;
    let count: usize = if words { 8 } else { 16 };
    let element = |low: u64, high: u64, i: usize| -> i32 {
        let bits = if words { 16 } else { 8 };
        let v = ([low, high][i * bits / 64] >> (i * bits % 64)) as u16;
        match (words, signed) {
            (false, false) => v as u8 as i32,
            (false, true) => v as i8 as i32,
            (true, false) => v as i32,
            (true, true) => v as i16 as i32,
        }
    };
    let [a0, a1, b0, b1] = s.system.strings;
    let a: Vec<i32> = (0..count).map(|i| element(a0, a1, i)).collect();
    let b: Vec<i32> = (0..count).map(|i| element(b0, b1, i)).collect();
    // Explicit lengths are absolute values, saturated; implicit ones end at the
    // first zero.
    let length = |given: u64, v: &[i32]| {
        if explicit {
            let n = if wide_length { given as i64 } else { given as u32 as i32 as i64 };
            (n.unsigned_abs() as usize).min(count)
        } else {
            v.iter().position(|&c| c == 0).unwrap_or(count)
        }
    };
    let (la, lb) = (length(a_length, &a), length(b_length, &b));
    let mut result = 0u32;
    for j in 0..count {
        let valid_b = j < lb;
        let hit = match imm >> 2 & 3 {
            // Any of the characters of `a`.
            0 => valid_b && (0..la).any(|i| a[i] == b[j]),
            // Within any of the ranges of `a`.
            1 => valid_b && (0..la / 2).any(|i| a[2 * i] <= b[j] && b[j] <= a[2 * i + 1]),
            // Each equal to its counterpart; both ended counts as equal.
            2 => match (j < la, valid_b) {
                (true, true) => a[j] == b[j],
                (false, false) => true,
                _ => false,
            },
            // `a` occurs in `b` starting here.
            _ => (0..count - j).all(|i| i >= la || j + i < lb && a[i] == b[j + i]),
        };
        result |= (hit as u32) << j;
    }
    let all = (1u64 << count) as u32 - 1;
    result ^= match imm >> 4 & 3 {
        1 => all,
        // Negate only the elements of `b` that are there.
        3 => (1u64 << lb) as u32 - 1,
        _ => 0,
    };
    let index = match result {
        0 => count as u32,
        r if imm & 0x40 != 0 => 31 - r.leading_zeros(),
        r => r.trailing_zeros(),
    };
    let mask = if imm & 0x40 == 0 {
        [result as u64, 0]
    } else {
        // Expanded to whole elements.
        let bits = if words { 16 } else { 8 };
        let mut out = [0u64; 2];
        for i in 0..count {
            if result >> i & 1 != 0 {
                out[i * bits / 64] |= (u64::MAX >> (64 - bits)) << (i * bits % 64);
            }
        }
        out
    };
    s.system.strings[..2].copy_from_slice(&mask);
    let flags = (result != 0) as u64
        | ((lb < count) as u64) << 1
        | ((la < count) as u64) << 2
        | (result as u64 & 1) << 3;
    index as u64 | flags << 32
}
