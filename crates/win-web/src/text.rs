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
    put(used, 0u32);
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
        for (i, c) in source.iter().take(capacity as usize).enumerate() {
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
        for i in 0..len.min(capacity) {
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
