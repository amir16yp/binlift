//! kernel32's and user32's functions for text. The program's code page is
//! Windows-1252, of which only ASCII is treated as letters.

use crate::core::*;

/// The length of a string given with its length, or -1 for up to its zero.
fn narrow_len(a: u32, n: i32) -> u32 {
    if n < 0 {
        cstr(a).len() as u32 + 1
    } else {
        n as u32
    }
}

fn wide_len(a: u32, n: i32) -> u32 {
    if n >= 0 {
        return n as u32;
    }
    (0..).find(|&i| read::<u16>(a + 2 * i) == 0).unwrap_or(0) + 1
}

fn units(a: u32, n: u32) -> Vec<u16> {
    (0..n).map(|i| read::<u16>(a + 2 * i)).collect()
}

//= i32 MultiByteToWideChar(i32, i32, ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_MultiByteToWideChar(page: u32, _flags: u32, from: u32, n: i32, to: u32, capacity: u32) -> i32 {
    let source = bytes(from, narrow_len(from, n));
    let out: Vec<u16> = if page == 65001 {
        String::from_utf8_lossy(source).encode_utf16().collect()
    } else {
        source.iter().map(|&b| b as u16).collect()
    };
    if capacity == 0 {
        return out.len() as i32;
    }
    if out.len() > capacity as usize {
        set_error(122);
        return 0;
    }
    for (i, c) in out.iter().enumerate() {
        write(to + 2 * i as u32, *c);
    }
    out.len() as i32
}

//= i32 WideCharToMultiByte(i32, i32, ptr, i32, ptr, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_WideCharToMultiByte(
    page: u32,
    _f: u32,
    from: u32,
    n: i32,
    to: u32,
    capacity: u32,
    _d: u32,
    used: u32,
) -> i32 {
    let source = units(from, wide_len(from, n));
    let out: Vec<u8> = if page == 65001 {
        String::from_utf16_lossy(&source).into_bytes()
    } else {
        source.iter().map(|&c| if c < 256 { c as u8 } else { b'?' }).collect()
    };
    // Whether something had no character of its own in the code page.
    put(used, (page != 65001 && source.iter().any(|&c| c >= 256)) as u32);
    if capacity == 0 {
        return out.len() as i32;
    }
    if out.len() > capacity as usize {
        set_error(122);
        return 0;
    }
    bytes(to, out.len() as u32).copy_from_slice(&out);
    out.len() as i32
}

/// The types of `GetStringType`: upper, lower, digit, space, punctuation,
/// control, blank, hexadecimal and letter.
fn kind(c: u16) -> u16 {
    let Some(c) = u8::try_from(c).ok().map(char::from) else { return 0x100 };
    let mut k = 0;
    for (test, bit) in [
        (c.is_ascii_uppercase(), 0x101),
        (c.is_ascii_lowercase(), 0x102),
        (c.is_ascii_digit(), 4),
        (c.is_ascii_whitespace(), 8),
        (c.is_ascii_punctuation(), 0x10),
        (c.is_ascii_control(), 0x20),
        (c == ' ' || c == '\t', 0x40),
        (c.is_ascii_hexdigit(), 0x80),
    ] {
        if test {
            k |= bit;
        }
    }
    k
}

//= i32 GetStringTypeW(i32, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetStringTypeW(_what: u32, from: u32, n: i32, to: u32) -> i32 {
    for (i, c) in units(from, wide_len(from, n)).iter().enumerate() {
        write(to + 2 * i as u32, kind(*c));
    }
    1
}

//= i32 GetStringTypeA(i32, i32, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetStringTypeA(_locale: u32, _what: u32, from: u32, n: i32, to: u32) -> i32 {
    for (i, c) in bytes(from, narrow_len(from, n)).iter().enumerate() {
        write(to + 2 * i as u32, kind(*c as u16));
    }
    1
}

fn mapped(flags: u32, c: u16) -> u16 {
    let Ok(b) = u8::try_from(c) else { return c };
    if flags & 0x100 != 0 {
        b.to_ascii_lowercase() as u16
    } else if flags & 0x200 != 0 {
        b.to_ascii_uppercase() as u16
    } else {
        c
    }
}

//= i32 LCMapStringW(i32, i32, ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_LCMapStringW(_locale: u32, flags: u32, from: u32, n: i32, to: u32, capacity: u32) -> i32 {
    let source = units(from, wide_len(from, n));
    if capacity != 0 {
        if source.len() > capacity as usize {
            set_error(122);
            return 0;
        }
        for (i, c) in source.iter().enumerate() {
            write(to + 2 * i as u32, mapped(flags, *c));
        }
    }
    source.len() as i32
}

//= i32 LCMapStringA(i32, i32, ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_LCMapStringA(_locale: u32, flags: u32, from: u32, n: i32, to: u32, capacity: u32) -> i32 {
    let len = narrow_len(from, n);
    if capacity != 0 {
        if len > capacity {
            set_error(122);
            return 0;
        }
        for i in 0..len {
            write(to + i, mapped(flags, read::<u8>(from + i) as u16) as u8);
        }
    }
    len as i32
}

fn compare(a: impl Iterator<Item = u16>, b: impl Iterator<Item = u16>, flags: u32) -> i32 {
    let fold = |c: u16| if flags & 1 != 0 { mapped(0x100, c) } else { c };
    match a.map(fold).cmp(b.map(fold)) {
        std::cmp::Ordering::Less => 1,
        std::cmp::Ordering::Equal => 2,
        std::cmp::Ordering::Greater => 3,
    }
}

//= i32 CompareStringA(i32, i32, ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_CompareStringA(_l: u32, flags: u32, a: u32, an: i32, b: u32, bn: i32) -> i32 {
    let text = |p: u32, n: i32| {
        let len = if n < 0 { cstr(p).len() as u32 } else { n as u32 };
        bytes(p, len).iter().map(|&c| c as u16)
    };
    compare(text(a, an), text(b, bn), flags)
}

//= i32 CompareStringW(i32, i32, ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_CompareStringW(_l: u32, flags: u32, a: u32, an: i32, b: u32, bn: i32) -> i32 {
    let text = |p: u32, n: i32| {
        let len = if n < 0 { wide_len(p, n) - 1 } else { n as u32 };
        units(p, len).into_iter()
    };
    compare(text(a, an), text(b, bn), flags)
}

/// Change a string, or one character given as a number, in place.
fn change(a: u32, f: fn(&u8) -> u8) -> i32 {
    if a < 0x10000 {
        return f(&(a as u8)) as i32;
    }
    let len = cstr(a).len() as u32;
    for c in bytes(a, len) {
        *c = f(c);
    }
    a as i32
}

//= i32 CharUpperA(ptr)
#[no_mangle]
pub extern "C" fn x_CharUpperA(a: u32) -> i32 {
    change(a, u8::to_ascii_uppercase)
}

//= i32 CharLowerA(ptr)
#[no_mangle]
pub extern "C" fn x_CharLowerA(a: u32) -> i32 {
    change(a, u8::to_ascii_lowercase)
}

//= i32 CharToOemA|OemToCharA(ptr, ptr) = x_CharToOemA
#[no_mangle]
pub extern "C" fn x_CharToOemA(from: u32, to: u32) -> i32 {
    let s = cstr(from).to_vec();
    put_str(to, s.len() as u32 + 1, &s);
    1
}

//= i32 CharToOemBuffA(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_CharToOemBuffA(from: u32, to: u32, n: u32) -> i32 {
    let s = bytes(from, n).to_vec();
    bytes(to, n).copy_from_slice(&s);
    1
}

//= i32 IsDBCSLeadByte(i8)
#[no_mangle]
pub extern "C" fn x_IsDBCSLeadByte(_c: u32) -> i32 {
    0
}

//= i32 lstrlenA(ptr)
#[no_mangle]
pub extern "C" fn x_lstrlenA(a: u32) -> i32 {
    if a == 0 {
        return 0;
    }
    cstr(a).len() as i32
}
//= ptr lstrcpyA(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_lstrcpyA(to: u32, from: u32) -> u32 {
    if to == 0 || from == 0 {
        return 0;
    }
    let s = cstr(from).to_vec();
    put_str(to, s.len() as u32 + 1, &s);
    to
}
//= ptr lstrcatA(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_lstrcatA(to: u32, from: u32) -> u32 {
    if to == 0 || from == 0 {
        return 0;
    }
    x_lstrcpyA(to + cstr(to).len() as u32, from);
    to
}
//= i32 lstrcmpiA(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_lstrcmpiA(a: u32, b: u32) -> i32 {
    x_CompareStringA(0, 1, a, -1, b, -1) - 2
}

/// `printf`'s formats, with the arguments at `slot`; SDL's share them.
/// A number without a sign as `%f`, `%e` and `%g` of C write it.
fn float(v: f64, kind: u8, precision: Option<usize>, sharp: bool, exponent: usize) -> String {
    let precision = precision.unwrap_or(6).min(64);
    let upper = |s: String| if kind.is_ascii_uppercase() { s.to_ascii_uppercase() } else { s };
    if !v.is_finite() {
        return upper(if v.is_nan() { "nan" } else { "inf" }.into());
    }
    // The digits and the power of ten of `%e`.
    let parts = |places: usize| {
        let s = format!("{v:.places$e}");
        let (digits, power) = s.split_once('e').unwrap_or((s.as_str(), "0"));
        (digits.to_string(), power.parse::<i32>().unwrap_or(0))
    };
    let joined = |digits: &str, power: i32| {
        format!("{digits}e{}{:0exponent$}", if power < 0 { '-' } else { '+' }, power.abs())
    };
    upper(match kind.to_ascii_lowercase() {
        b'f' => format!("{v:.precision$}"),
        b'e' => {
            let (digits, power) = parts(precision);
            joined(&digits, power)
        }
        _ => {
            let shown = precision.max(1) as i32;
            let (digits, power) = parts(shown as usize - 1);
            let scientific = power < -4 || power >= shown;
            let mut s = if scientific { digits } else { format!("{v:.*}", (shown - 1 - power) as usize) };
            // Zeros at the end say nothing.
            if !sharp && s.contains('.') {
                s.truncate(s.trim_end_matches('0').trim_end_matches('.').len());
            }
            if scientific {
                joined(&s, power)
            } else {
                s
            }
        }
    })
}

pub(crate) fn format(f: &[u8], slot: u32) -> Vec<u8> {
    format_for(f, slot, false, 2)
}

/// As `format`, where `wide_strings` says that `%s` takes `WCHAR`s, as it does
/// in the wide forms of `printf`.
/// `msvcrt.dll` writes exponents with at least three digits, others two.
pub(crate) fn format_for(f: &[u8], mut slot: u32, wide_strings: bool, exponent: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut next = || {
        slot += 4;
        read::<u32>(slot - 4)
    };
    let mut i = 0;
    let at = |i: usize| f.get(i).copied().unwrap_or(0);
    while i < f.len() {
        if f[i] != b'%' {
            out.push(f[i]);
            i += 1;
            continue;
        }
        i += 1;
        let (mut left, mut zero, mut sharp) = (false, false, false);
        let mut plus: &[u8] = b"";
        loop {
            match at(i) {
                b'-' => left = true,
                b'0' => zero = true,
                b'#' => sharp = true,
                b'+' => plus = b"+",
                b' ' if plus.is_empty() => plus = b" ",
                _ => break,
            }
            i += 1;
        }
        let mut number = |i: &mut usize| {
            if at(*i) == b'*' {
                *i += 1;
                return next() as usize;
            }
            let mut n = 0;
            while at(*i).is_ascii_digit() {
                n = n * 10 + (at(*i) - b'0') as usize;
                *i += 1;
            }
            n
        };
        let width = number(&mut i);
        let precision = (at(i) == b'.').then(|| {
            i += 1;
            number(&mut i)
        });
        let (mut wide, mut short, mut long) = (false, false, false);
        loop {
            match at(i) {
                b'l' | b'w' => {
                    long |= at(i) == b'l' && at(i + 1) == b'l';
                    wide = true;
                }
                b'h' => short = true,
                b'I' if f[i..].starts_with(b"I64") => {
                    long = true;
                    i += 2;
                }
                _ => break,
            }
            i += 1;
        }
        let kind = at(i);
        i += 1;
        let mut sign: &[u8] = b"";
        let mut value = || next() as u64 | if long { (next() as u64) << 32 } else { 0 };
        let digits = match kind {
            b'd' | b'i' => {
                let v = value();
                let v = if long { v as i64 } else { v as u32 as i32 as i64 };
                sign = if v < 0 { b"-" } else { plus };
                Some(v.unsigned_abs().to_string())
            }
            b'u' => Some(value().to_string()),
            b'x' | b'X' | b'p' => {
                let v = value();
                if sharp {
                    sign = if kind == b'X' { b"0X" } else { b"0x" };
                }
                Some(match kind {
                    b'x' => format!("{v:x}"),
                    b'X' => format!("{v:X}"),
                    _ => format!("{v:08X}"),
                })
            }
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' => {
                let low = value() as u32 as u64;
                let v = f64::from_bits(low | (value() as u32 as u64) << 32);
                sign = if v.is_sign_negative() { b"-" } else { plus };
                Some(float(v.abs(), kind, precision, sharp, exponent))
            }
            _ => None,
        };
        let is_number = digits.is_some();
        let mut body = match (digits, kind) {
            (Some(d), b'f' | b'F' | b'e' | b'E' | b'g' | b'G') => d.into_bytes(),
            (Some(d), _) => format!("{d:0>0$}", precision.unwrap_or(1), d = d).into_bytes(),
            (_, b'c' | b'C') => vec![next() as u8],
            (_, b's' | b'S') => {
                let p = next();
                let is_wide = !short && (wide || (kind == b'S') != wide_strings);
                let mut s = if is_wide {
                    (0..).map(|n| read::<u16>(p + 2 * n)).take_while(|c| *c != 0).map(|c| c as u8).collect()
                } else {
                    cstr(p).to_vec()
                };
                s.truncate(precision.unwrap_or(usize::MAX));
                s
            }
            _ => vec![kind],
        };
        let pad = width.saturating_sub(sign.len() + body.len());
        if left {
            body.splice(0..0, sign.iter().copied());
            body.resize(body.len() + pad, b' ');
        } else if zero && is_number {
            body.splice(0..0, sign.iter().copied().chain(vec![b'0'; pad]));
        } else {
            body.splice(0..0, vec![b' '; pad].into_iter().chain(sign.iter().copied()));
        }
        out.extend(body);
    }
    out
}

//= i32 wsprintfA(ptr, ptr, va)
#[no_mangle]
pub extern "C" fn x_wsprintfA(to: u32, f: u32, arguments: u32) -> i32 {
    let s = format(cstr(f), arguments);
    let n = s.len().min(1023);
    put_str(to, 1024, &s);
    n as i32
}
