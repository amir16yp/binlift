//! SDL's own copy of the C library.

use crate::core::*;

//= ptr SDL_malloc(i32)
#[no_mangle]
pub extern "C" fn x_SDL_malloc(size: u32) -> u32 {
    memory().malloc(size.max(1))
}

//= void SDL_free(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_free(p: u32) {
    free(p);
}

//= ptr SDL_memcpy(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_memcpy(to: u32, from: u32, length: u32) -> u32 {
    if length != 0 {
        unsafe { std::ptr::copy(from as usize as *const u8, to as usize as *mut u8, length as usize) };
    }
    to
}

//= ptr SDL_memset(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_memset(to: u32, value: i32, length: u32) -> u32 {
    bytes(to, length).fill(value as u8);
    to
}

//= i32 SDL_strcmp(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_strcmp(a: u32, b: u32) -> i32 {
    cstr(a).cmp(cstr(b)) as i32
}

//= ptr SDL_strdup(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_strdup(from: u32) -> u32 {
    let length = cstr(from).len() as u32;
    let to = alloc(length + 1);
    bytes(to, length).copy_from_slice(cstr(from));
    to
}

//= i32 SDL_isspace(i32)
#[no_mangle]
pub extern "C" fn x_SDL_isspace(c: i32) -> i32 {
    matches!(c, 9..=13 | 32) as i32
}

//= i32 SDL_wcslen(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_wcslen(s: u32) -> i32 {
    (0..).take_while(|i| read::<u16>(s + 2 * i) != 0).count() as i32
}

fn formatted(to: u32, capacity: u32, f: u32, arguments: u32) -> i32 {
    let s = crate::text::format(cstr(f), arguments);
    put_str(to, capacity, &s);
    s.len() as i32
}

//= i32 SDL_snprintf(ptr, i32, ptr, va)
#[no_mangle]
pub extern "C" fn x_SDL_snprintf(to: u32, capacity: u32, f: u32, arguments: u32) -> i32 {
    formatted(to, capacity, f, arguments)
}

//= i32 SDL_vsnprintf(ptr, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_vsnprintf(to: u32, capacity: u32, f: u32, arguments: u32) -> i32 {
    formatted(to, capacity, f, arguments)
}

/// The number at the start of `s`, in `radix` (0 to tell by its prefix), and
/// how many bytes it took.
fn integer(s: &[u8], mut radix: u32) -> Option<(i64, usize)> {
    let mut i = 0;
    let negative = s.first() == Some(&b'-');
    if matches!(s.first(), Some(b'-' | b'+')) {
        i += 1;
    }
    let hex = s[i..].starts_with(b"0x") || s[i..].starts_with(b"0X");
    if hex && (radix == 0 || radix == 16) {
        (radix, i) = (16, i + 2);
    } else if radix == 0 {
        radix = if s[i..].starts_with(b"0") { 8 } else { 10 };
    }
    let from = i;
    let mut value = 0i64;
    while let Some(d) = s.get(i).and_then(|&c| (c as char).to_digit(radix)) {
        value = value.wrapping_mul(radix as i64).wrapping_add(d as i64);
        i += 1;
    }
    (i > from).then(|| (if negative { -value } else { value }, i))
}

fn float(s: &[u8]) -> Option<(f64, usize)> {
    let length = s.iter().take_while(|c| c.is_ascii_digit() || b"+-.eE".contains(c)).count();
    (1..=length).rev().find_map(|n| Some((std::str::from_utf8(&s[..n]).ok()?.parse().ok()?, n)))
}

//= i32 SDL_sscanf(ptr, ptr, va)
#[no_mangle]
pub extern "C" fn x_SDL_sscanf(from: u32, f: u32, mut arguments: u32) -> i32 {
    let (s, f) = (cstr(from), cstr(f));
    let (mut at, mut i, mut count) = (0, 0, 0);
    let spaces = |s: &[u8], at: &mut usize| {
        while s.get(*at).is_some_and(u8::is_ascii_whitespace) {
            *at += 1;
        }
    };
    let mut next = || {
        arguments += 4;
        read::<u32>(arguments - 4)
    };
    while i < f.len() {
        if f[i].is_ascii_whitespace() {
            spaces(s, &mut at);
            i += 1;
            continue;
        }
        if f[i] != b'%' || f.get(i + 1) == Some(&b'%') {
            i += (f[i] == b'%') as usize;
            if s.get(at) != Some(&f[i]) {
                break;
            }
            (at, i) = (at + 1, i + 1);
            continue;
        }
        i += 1;
        let skip = f.get(i) == Some(&b'*');
        i += skip as usize;
        let mut width = 0;
        while f.get(i).is_some_and(u8::is_ascii_digit) {
            width = width * 10 + (f[i] - b'0') as usize;
            i += 1;
        }
        let (mut long, mut short) = (0, 0);
        while matches!(f.get(i), Some(b'l' | b'h')) {
            long += (f[i] == b'l') as u32;
            short += (f[i] == b'h') as u32;
            i += 1;
        }
        let Some(&kind) = f.get(i) else { break };
        i += 1;
        if kind == b'n' {
            if !skip {
                write(next(), at as i32);
            }
            continue;
        }
        if kind != b'c' {
            spaces(s, &mut at);
        }
        let rest = &s[at.min(s.len())..];
        let limit = |n: usize| if width == 0 { n } else { width.min(n) };
        let rest = &rest[..limit(rest.len())];
        match kind {
            b'd' | b'i' | b'u' | b'x' | b'X' | b'o' => {
                let radix = match kind {
                    b'i' => 0,
                    b'x' | b'X' => 16,
                    b'o' => 8,
                    _ => 10,
                };
                let Some((v, n)) = integer(rest, radix) else { break };
                at += n;
                if !skip {
                    match (long, short) {
                        (2.., _) => write(next(), v),
                        (_, 1) => write(next(), v as u16),
                        (_, 2..) => write(next(), v as u8),
                        _ => write(next(), v as u32),
                    }
                }
            }
            b'f' | b'e' | b'g' => {
                let Some((v, n)) = float(rest) else { break };
                at += n;
                if !skip {
                    if long > 0 {
                        write(next(), v);
                    } else {
                        write(next(), v as f32);
                    }
                }
            }
            b's' | b'c' => {
                let n = if kind == b'c' {
                    limit(width.max(1)).min(rest.len())
                } else {
                    rest.iter().take_while(|c| !c.is_ascii_whitespace()).count()
                };
                if n == 0 {
                    break;
                }
                at += n;
                if !skip {
                    let to = next();
                    bytes(to, n as u32).copy_from_slice(&rest[..n]);
                    if kind == b's' {
                        write(to + n as u32, 0u8);
                    }
                }
            }
            _ => break,
        }
        count += !skip as i32;
    }
    count
}

/// Text in one of the encodings that SDL names, as characters.
fn decode(name: &str, s: &[u8]) -> Option<Vec<char>> {
    let units = |n: usize| s.chunks_exact(n).map(|c| c.iter().rev().fold(0u32, |v, &b| v << 8 | b as u32));
    Some(match name {
        "UTF-8" | "UTF8" => String::from_utf8_lossy(s).chars().collect(),
        "UTF-16LE" | "UTF-16" | "UCS-2" | "UCS-2LE" | "UCS-2-INTERNAL" => {
            char::decode_utf16(units(2).map(|u| u as u16)).map(|c| c.unwrap_or('\u{fffd}')).collect()
        }
        "UTF-32LE" | "UTF-32" | "UCS-4" | "UCS-4LE" | "WCHAR_T" => {
            units(4).map(|u| char::from_u32(u).unwrap_or('\u{fffd}')).collect()
        }
        "ASCII" | "US-ASCII" | "ISO-8859-1" | "LATIN1" => s.iter().map(|&b| b as char).collect(),
        _ => return None,
    })
}

fn encode(name: &str, s: &[char]) -> Option<Vec<u8>> {
    Some(match name {
        "UTF-8" | "UTF8" => s.iter().collect::<String>().into_bytes(),
        "UTF-16LE" | "UTF-16" | "UCS-2" | "UCS-2LE" | "UCS-2-INTERNAL" => {
            s.iter().collect::<String>().encode_utf16().flat_map(u16::to_le_bytes).collect()
        }
        "UTF-32LE" | "UTF-32" | "UCS-4" | "UCS-4LE" | "WCHAR_T" => s.iter().flat_map(|&c| (c as u32).to_le_bytes()).collect(),
        "ASCII" | "US-ASCII" | "ISO-8859-1" | "LATIN1" => {
            s.iter().map(|&c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect()
        }
        _ => return None,
    })
}

//= ptr SDL_iconv_string(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_iconv_string(to_name: u32, from_name: u32, from: u32, length: u32) -> u32 {
    let name = |at: u32| String::from_utf8_lossy(cstr(at)).to_ascii_uppercase();
    let Some(out) = decode(&name(from_name), bytes(from, length)).and_then(|s| encode(&name(to_name), &s)) else {
        return 0;
    };
    let to = alloc(out.len() as u32 + 4);
    bytes(to, out.len() as u32).copy_from_slice(&out);
    to
}

// ---- Memory ------------------------------------------------------------------

//= ptr SDL_calloc(i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_calloc(count: u32, size: u32) -> u32 {
    let Some(n) = count.checked_mul(size) else { return 0 };
    let p = memory().malloc(n.max(1));
    if p != 0 {
        bytes(p, n).fill(0);
    }
    p
}

//= ptr SDL_realloc(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_realloc(p: u32, size: u32) -> u32 {
    memory().realloc(p, size.max(1))
}

//= ptr SDL_memmove(ptr, ptr, i32) = x_SDL_memcpy

//= i32 SDL_memcmp(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_memcmp(a: u32, b: u32, length: u32) -> i32 {
    bytes(a, length).cmp(&bytes(b, length)) as i32
}

/// Sort by merging, as a comparison of the program's need not be a fair one.
fn sort(all: &mut Vec<u32>, less: &impl Fn(u32, u32) -> bool) {
    if all.len() < 2 {
        return;
    }
    let mut right = all.split_off(all.len() / 2);
    sort(all, less);
    sort(&mut right, less);
    let left = std::mem::take(all);
    let (mut i, mut j) = (0, 0);
    while i < left.len() || j < right.len() {
        if i == left.len() || j < right.len() && less(right[j], left[i]) {
            all.push(right[j]);
            j += 1;
        } else {
            all.push(left[i]);
            i += 1;
        }
    }
}

//= void SDL_qsort(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_qsort(at: u32, count: u32, size: u32, compare: u32) {
    let Some(length) = count.checked_mul(size).filter(|&n| n != 0) else { return };
    let copy = alloc(length);
    bytes(copy, length).copy_from_slice(bytes(at, length));
    let mut order: Vec<u32> = (0..count).map(|i| copy + i * size).collect();
    sort(&mut order, &|a, b| (call(compare, &[a, b]) as i32) < 0);
    for (i, from) in order.iter().enumerate() {
        bytes(at + i as u32 * size, size).copy_from_slice(bytes(*from, size));
    }
    free(copy);
}

// ---- Characters and strings --------------------------------------------------

//= i32 SDL_abs(i32)
#[no_mangle]
pub extern "C" fn x_SDL_abs(v: i32) -> i32 {
    v.wrapping_abs()
}
//= i32 SDL_isdigit(i32)
#[no_mangle]
pub extern "C" fn x_SDL_isdigit(c: i32) -> i32 {
    (48..=57).contains(&c) as i32
}
//= i32 SDL_toupper(i32)
#[no_mangle]
pub extern "C" fn x_SDL_toupper(c: i32) -> i32 {
    u8::try_from(c).map_or(c, |b| b.to_ascii_uppercase() as i32)
}
//= i32 SDL_tolower(i32)
#[no_mangle]
pub extern "C" fn x_SDL_tolower(c: i32) -> i32 {
    u8::try_from(c).map_or(c, |b| b.to_ascii_lowercase() as i32)
}

//= i32 SDL_strlen(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_strlen(s: u32) -> i32 {
    cstr(s).len() as i32
}

//= i32 SDL_strlcpy(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_strlcpy(to: u32, from: u32, room: u32) -> i32 {
    let s = cstr(from).to_vec();
    put_str(to, room, &s);
    s.len() as i32
}

//= i32 SDL_utf8strlcpy(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_utf8strlcpy(to: u32, from: u32, room: u32) -> i32 {
    let s = cstr(from).to_vec();
    let mut n = s.len().min((room as usize).saturating_sub(1));
    // No character is cut in two.
    while n > 0 && n < s.len() && s[n] & 0xc0 == 0x80 {
        n -= 1;
    }
    put_str(to, room, &s[..n]);
    n as i32
}

//= i32 SDL_strlcat(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_strlcat(to: u32, from: u32, room: u32) -> i32 {
    let have = cstr(to).len() as u32;
    let s = cstr(from).to_vec();
    if have < room {
        put_str(to + have, room - have, &s);
    }
    (have + s.len() as u32) as i32
}

fn wide_length(s: u32) -> u32 {
    x_SDL_wcslen(s) as u32
}

//= i32 SDL_wcslcpy(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_wcslcpy(to: u32, from: u32, room: u32) -> i32 {
    let length = wide_length(from);
    if room > 0 {
        let n = length.min(room - 1);
        x_SDL_memcpy(to, from, 2 * n);
        write(to + 2 * n, 0u16);
    }
    length as i32
}

//= i32 SDL_wcslcat(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_wcslcat(to: u32, from: u32, room: u32) -> i32 {
    let have = wide_length(to);
    if have < room {
        x_SDL_wcslcpy(to + 2 * have, from, room - have);
    }
    (have + wide_length(from)) as i32
}

//= ptr SDL_strrev(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_strrev(s: u32) -> u32 {
    bytes(s, cstr(s).len() as u32).reverse();
    s
}
//= ptr SDL_strupr(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_strupr(s: u32) -> u32 {
    bytes(s, cstr(s).len() as u32).make_ascii_uppercase();
    s
}
//= ptr SDL_strlwr(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_strlwr(s: u32) -> u32 {
    bytes(s, cstr(s).len() as u32).make_ascii_lowercase();
    s
}

//= ptr SDL_strchr(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_strchr(s: u32, c: i32) -> u32 {
    let all = cstr(s);
    let found = if c as u8 == 0 { Some(all.len()) } else { all.iter().position(|&b| b == c as u8) };
    found.map_or(0, |i| s + i as u32)
}
//= ptr SDL_strrchr(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_strrchr(s: u32, c: i32) -> u32 {
    let all = cstr(s);
    let found = if c as u8 == 0 { Some(all.len()) } else { all.iter().rposition(|&b| b == c as u8) };
    found.map_or(0, |i| s + i as u32)
}
//= ptr SDL_strstr(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_strstr(s: u32, part: u32) -> u32 {
    let (all, part) = (cstr(s), cstr(part));
    let found = if part.is_empty() { Some(0) } else { all.windows(part.len()).position(|w| w == part) };
    found.map_or(0, |i| s + i as u32)
}

fn compare(a: &[u8], b: &[u8], length: usize, fold: bool) -> i32 {
    let cut = |s: &[u8]| s.iter().take(length).map(|c| if fold { c.to_ascii_lowercase() } else { *c }).collect::<Vec<_>>();
    cut(a).cmp(&cut(b)) as i32
}
//= i32 SDL_strncmp(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_strncmp(a: u32, b: u32, n: u32) -> i32 {
    compare(cstr(a), cstr(b), n as usize, false)
}
//= i32 SDL_strcasecmp(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_strcasecmp(a: u32, b: u32) -> i32 {
    compare(cstr(a), cstr(b), usize::MAX, true)
}
//= i32 SDL_strncasecmp(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_strncasecmp(a: u32, b: u32, n: u32) -> i32 {
    compare(cstr(a), cstr(b), n as usize, true)
}

// ---- Numbers and text --------------------------------------------------------

fn written(mut value: u64, negative: bool, to: u32, radix: u32) -> u32 {
    let radix = radix.clamp(2, 36) as u64;
    let mut out = Vec::new();
    loop {
        out.push(std::char::from_digit((value % radix) as u32, radix as u32).unwrap_or('0').to_ascii_uppercase() as u8);
        value /= radix;
        if value == 0 {
            break;
        }
    }
    if negative {
        out.push(b'-');
    }
    out.reverse();
    put_str(to, out.len() as u32 + 1, &out);
    to
}
//= ptr SDL_itoa(i32, ptr, i32)
//= ptr SDL_ltoa(i32, ptr, i32) = x_SDL_itoa
#[no_mangle]
pub extern "C" fn x_SDL_itoa(v: i32, to: u32, radix: u32) -> u32 {
    let negative = v < 0 && radix == 10;
    written(if negative { v.unsigned_abs() as u64 } else { v as u32 as u64 }, negative, to, radix)
}
//= ptr SDL_uitoa(i32, ptr, i32)
//= ptr SDL_ultoa(i32, ptr, i32) = x_SDL_uitoa
#[no_mangle]
pub extern "C" fn x_SDL_uitoa(v: u32, to: u32, radix: u32) -> u32 {
    written(v as u64, false, to, radix)
}
//= ptr SDL_lltoa(q64, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_lltoa(v: i64, to: u32, radix: u32) -> u32 {
    let negative = v < 0 && radix == 10;
    written(if negative { v.unsigned_abs() } else { v as u64 }, negative, to, radix)
}
//= ptr SDL_ulltoa(q64, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_ulltoa(v: u64, to: u32, radix: u32) -> u32 {
    written(v, false, to, radix)
}

/// The number at the start of the string at `s`, and where it ends.
fn parsed(s: u32, end: u32, radix: u32) -> i64 {
    let all = cstr(s);
    let skipped = all.iter().take_while(|c| c.is_ascii_whitespace()).count();
    let found = integer(&all[skipped..], radix);
    put(end, s + found.map_or(0, |f| (skipped + f.1) as u32));
    found.map_or(0, |f| f.0)
}
//= i32 SDL_strtol(ptr, ptr, i32)
//= i32 SDL_strtoul(ptr, ptr, i32) = x_SDL_strtol
#[no_mangle]
pub extern "C" fn x_SDL_strtol(s: u32, end: u32, radix: u32) -> i32 {
    parsed(s, end, radix) as i32
}
//= q64 SDL_strtoll(ptr, ptr, i32)
//= q64 SDL_strtoull(ptr, ptr, i32) = x_SDL_strtoll
#[no_mangle]
pub extern "C" fn x_SDL_strtoll(s: u32, end: u32, radix: u32) -> i64 {
    parsed(s, end, radix)
}
//= i32 SDL_atoi(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_atoi(s: u32) -> i32 {
    parsed(s, 0, 10) as i32
}
//= double SDL_strtod(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_strtod(s: u32, end: u32) -> f64 {
    let all = cstr(s);
    let skipped = all.iter().take_while(|c| c.is_ascii_whitespace()).count();
    let found = float(&all[skipped..]);
    put(end, s + found.map_or(0, |f| (skipped + f.1) as u32));
    found.map_or(0.0, |f| f.0)
}
//= double SDL_atof(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_atof(s: u32) -> f64 {
    x_SDL_strtod(s, 0)
}

//= i32 SDL_vsscanf(ptr, ptr, ptr) = x_SDL_sscanf

// ---- Mathematics -------------------------------------------------------------

macro_rules! unary {
    ($($name:ident $host:ident $kind:ty => $method:ident;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $host(v: $kind) -> $kind {
            v.$method()
        }
    )*};
}
//= double SDL_acos(double)
//= double SDL_asin(double)
//= double SDL_atan(double)
//= double SDL_ceil(double)
//= double SDL_cos(double)
//= float SDL_cosf(float)
//= double SDL_fabs(double)
//= double SDL_floor(double)
//= double SDL_log(double)
//= double SDL_sin(double)
//= float SDL_sinf(float)
//= double SDL_sqrt(double)
//= float SDL_sqrtf(float)
//= double SDL_tan(double)
//= float SDL_tanf(float)
unary! {
    SDL_acos x_SDL_acos f64 => acos;
    SDL_asin x_SDL_asin f64 => asin;
    SDL_atan x_SDL_atan f64 => atan;
    SDL_ceil x_SDL_ceil f64 => ceil;
    SDL_cos x_SDL_cos f64 => cos;
    SDL_cosf x_SDL_cosf f32 => cos;
    SDL_fabs x_SDL_fabs f64 => abs;
    SDL_floor x_SDL_floor f64 => floor;
    SDL_log x_SDL_log f64 => ln;
    SDL_sin x_SDL_sin f64 => sin;
    SDL_sinf x_SDL_sinf f32 => sin;
    SDL_sqrt x_SDL_sqrt f64 => sqrt;
    SDL_sqrtf x_SDL_sqrtf f32 => sqrt;
    SDL_tan x_SDL_tan f64 => tan;
    SDL_tanf x_SDL_tanf f32 => tan;
}
//= double SDL_atan2(double, double)
#[no_mangle]
pub extern "C" fn x_SDL_atan2(y: f64, x: f64) -> f64 {
    y.atan2(x)
}
//= double SDL_pow(double, double)
#[no_mangle]
pub extern "C" fn x_SDL_pow(a: f64, b: f64) -> f64 {
    a.powf(b)
}
//= double SDL_copysign(double, double)
#[no_mangle]
pub extern "C" fn x_SDL_copysign(a: f64, b: f64) -> f64 {
    a.copysign(b)
}
//= double SDL_scalbn(double, i32)
#[no_mangle]
pub extern "C" fn x_SDL_scalbn(a: f64, n: i32) -> f64 {
    a * 2f64.powi(n)
}

// ---- The environment ---------------------------------------------------------

fn environment() -> &'static mut std::collections::BTreeMap<Vec<u8>, u32> {
    crate::core::global!(ENVIRONMENT: std::collections::BTreeMap<Vec<u8>, u32> = Default::default())
}
//= ptr SDL_getenv(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_getenv(name: u32) -> u32 {
    environment().get(cstr(name)).copied().unwrap_or(0)
}
//= i32 SDL_setenv(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_setenv(name: u32, value: u32, overwrite: i32) -> i32 {
    if name == 0 || value == 0 {
        return -1;
    }
    let key = cstr(name).to_vec();
    if overwrite != 0 || !environment().contains_key(&key) {
        let value = super::copy(cstr(value));
        if let Some(old) = environment().insert(key, value) {
            free(old);
        }
    }
    0
}

// ---- Encodings, one character at a time --------------------------------------

fn conversions() -> &'static mut std::collections::BTreeMap<u32, (String, String)> {
    crate::core::global!(CONVERSIONS: std::collections::BTreeMap<u32, (String, String)> = Default::default())
}
//= ptr SDL_iconv_open(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_iconv_open(to: u32, from: u32) -> u32 {
    let name = |at: u32| String::from_utf8_lossy(cstr(at)).to_ascii_uppercase();
    let (to, from) = (name(to), name(from));
    if encode(&to, &[]).is_none() || decode(&from, &[]).is_none() {
        return u32::MAX;
    }
    let handle = alloc(4);
    conversions().insert(handle, (to, from));
    handle
}
//= i32 SDL_iconv_close(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_iconv_close(handle: u32) -> i32 {
    match conversions().remove(&handle) {
        Some(_) => {
            free(handle);
            0
        }
        None => -1,
    }
}
//= i32 SDL_iconv(ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_iconv(handle: u32, from: u32, left: u32, to: u32, room: u32) -> i32 {
    const BIG: i32 = -2;
    const INCOMPLETE: i32 = -4;
    let Some((to_name, from_name)) = conversions().get(&handle).cloned() else { return -1 };
    if from == 0 || read::<u32>(from) == 0 {
        return 0;
    }
    let mut converted = 0;
    while read::<u32>(left) > 0 {
        let (at, have): (u32, u32) = (read(from), read(left));
        // The fewest bytes that make a character.
        let width = if from_name.contains("32") || from_name.contains("UCS-4") || from_name == "WCHAR_T" {
            4
        } else if from_name.contains("16") || from_name.contains("UCS-2") {
            let high = have >= 2 && (0xd800..0xdc00).contains(&read::<u16>(at));
            if high { 4 } else { 2 }
        } else if from_name.starts_with("UTF") {
            match read::<u8>(at) {
                0xf0.. => 4,
                0xe0.. => 3,
                0xc0.. => 2,
                _ => 1,
            }
        } else {
            1
        };
        if width > have {
            return INCOMPLETE;
        }
        let Some(out) = decode(&from_name, bytes(at, width)).and_then(|c| encode(&to_name, &c)) else { return -1 };
        let (at_to, space): (u32, u32) = (read(to), read(room));
        if out.len() as u32 > space {
            return BIG;
        }
        bytes(at_to, out.len() as u32).copy_from_slice(&out);
        write(from, at + width);
        write(left, have - width);
        write(to, at_to + out.len() as u32);
        write(room, space - out.len() as u32);
        converted += 1;
    }
    converted
}
// ---- Later additions ---------------------------------------------------------

macro_rules! floats {
    ($($host:ident $kind:ty => $method:ident;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $host(v: $kind) -> $kind {
            v.$method()
        }
    )*};
}
//= float SDL_acosf(float)
//= float SDL_asinf(float)
//= float SDL_atanf(float)
//= float SDL_ceilf(float)
//= float SDL_fabsf(float)
//= float SDL_floorf(float)
//= float SDL_logf(float)
//= double SDL_log10(double)
//= float SDL_log10f(float)
//= double SDL_exp(double)
//= float SDL_expf(float)
//= double SDL_trunc(double)
//= float SDL_truncf(float)
//= double SDL_round(double)
//= float SDL_roundf(float)
floats! {
    x_SDL_acosf f32 => acos;
    x_SDL_asinf f32 => asin;
    x_SDL_atanf f32 => atan;
    x_SDL_ceilf f32 => ceil;
    x_SDL_fabsf f32 => abs;
    x_SDL_floorf f32 => floor;
    x_SDL_logf f32 => ln;
    x_SDL_log10 f64 => log10;
    x_SDL_log10f f32 => log10;
    x_SDL_exp f64 => exp;
    x_SDL_expf f32 => exp;
    x_SDL_trunc f64 => trunc;
    x_SDL_truncf f32 => trunc;
    x_SDL_round f64 => round;
    x_SDL_roundf f32 => round;
}
//= i32 SDL_lround(double)
#[no_mangle]
pub extern "C" fn x_SDL_lround(v: f64) -> i32 {
    v.round() as i32
}
//= i32 SDL_lroundf(float)
#[no_mangle]
pub extern "C" fn x_SDL_lroundf(v: f32) -> i32 {
    v.round() as i32
}
//= float SDL_atan2f(float, float)
#[no_mangle]
pub extern "C" fn x_SDL_atan2f(y: f32, x: f32) -> f32 {
    y.atan2(x)
}
//= float SDL_powf(float, float)
#[no_mangle]
pub extern "C" fn x_SDL_powf(a: f32, b: f32) -> f32 {
    a.powf(b)
}
//= float SDL_copysignf(float, float)
#[no_mangle]
pub extern "C" fn x_SDL_copysignf(a: f32, b: f32) -> f32 {
    a.copysign(b)
}
//= double SDL_fmod(double, double)
#[no_mangle]
pub extern "C" fn x_SDL_fmod(a: f64, b: f64) -> f64 {
    a % b
}
//= float SDL_fmodf(float, float)
#[no_mangle]
pub extern "C" fn x_SDL_fmodf(a: f32, b: f32) -> f32 {
    a % b
}
//= float SDL_scalbnf(float, i32)
#[no_mangle]
pub extern "C" fn x_SDL_scalbnf(a: f32, n: i32) -> f32 {
    a * 2f32.powi(n)
}

macro_rules! classes {
    ($($host:ident $test:expr;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $host(c: i32) -> i32 {
            let test: fn(u8) -> bool = $test;
            u8::try_from(c).is_ok_and(test) as i32
        }
    )*};
}
//= i32 SDL_isalpha(i32)
//= i32 SDL_isalnum(i32)
//= i32 SDL_isblank(i32)
//= i32 SDL_iscntrl(i32)
//= i32 SDL_isxdigit(i32)
//= i32 SDL_ispunct(i32)
//= i32 SDL_isprint(i32)
//= i32 SDL_isgraph(i32)
//= i32 SDL_isupper(i32)
//= i32 SDL_islower(i32)
classes! {
    x_SDL_isalpha |c| c.is_ascii_alphabetic();
    x_SDL_isalnum |c| c.is_ascii_alphanumeric();
    x_SDL_isblank |c| c == b' ' || c == b'\t';
    x_SDL_iscntrl |c| c.is_ascii_control();
    x_SDL_isxdigit |c| c.is_ascii_hexdigit();
    x_SDL_ispunct |c| c.is_ascii_punctuation();
    x_SDL_isprint |c| (32..127).contains(&c);
    x_SDL_isgraph |c| c.is_ascii_graphic();
    x_SDL_isupper |c| c.is_ascii_uppercase();
    x_SDL_islower |c| c.is_ascii_lowercase();
}

/// The characters that begin in the first `length` bytes.
fn characters(s: &[u8], length: usize) -> i32 {
    s.iter().take(length).filter(|&&b| b & 0xc0 != 0x80).count() as i32
}
//= i32 SDL_utf8strlen(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_utf8strlen(s: u32) -> i32 {
    characters(cstr(s), usize::MAX)
}
//= i32 SDL_utf8strnlen(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_utf8strnlen(s: u32, length: u32) -> i32 {
    characters(cstr(s), length as usize)
}

//= ptr SDL_strtokr(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_strtokr(s: u32, delimiters: u32, saved: u32) -> u32 {
    let mut at = if s != 0 { s } else { read(saved) };
    if at == 0 {
        return 0;
    }
    let delimiters = cstr(delimiters);
    while read::<u8>(at) != 0 && delimiters.contains(&read::<u8>(at)) {
        at += 1;
    }
    if read::<u8>(at) == 0 {
        write(saved, at);
        return 0;
    }
    let mut end = at;
    while read::<u8>(end) != 0 && !delimiters.contains(&read::<u8>(end)) {
        end += 1;
    }
    if read::<u8>(end) != 0 {
        write(end, 0u8);
        end += 1;
    }
    write(saved, end);
    at
}
//= ptr SDL_strcasestr(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_strcasestr(s: u32, part: u32) -> u32 {
    let (all, part) = (cstr(s), cstr(part));
    let found = if part.is_empty() {
        Some(0)
    } else {
        all.windows(part.len()).position(|w| w.eq_ignore_ascii_case(part))
    };
    found.map_or(0, |i| s + i as u32)
}

fn wide(s: u32) -> Vec<u16> {
    (0..wide_length(s)).map(|i| read(s + 2 * i)).collect()
}
fn compare_wide(a: u32, b: u32, length: usize, fold: bool) -> i32 {
    let cut = |s: u32| {
        let low = |c: u16| if fold && (65..=90).contains(&c) { c + 32 } else { c };
        wide(s).into_iter().take(length).map(low).collect::<Vec<_>>()
    };
    cut(a).cmp(&cut(b)) as i32
}
//= i32 SDL_wcscmp(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_wcscmp(a: u32, b: u32) -> i32 {
    compare_wide(a, b, usize::MAX, false)
}
//= i32 SDL_wcsncmp(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_wcsncmp(a: u32, b: u32, n: u32) -> i32 {
    compare_wide(a, b, n as usize, false)
}
//= i32 SDL_wcscasecmp(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_wcscasecmp(a: u32, b: u32) -> i32 {
    compare_wide(a, b, usize::MAX, true)
}
//= i32 SDL_wcsncasecmp(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_wcsncasecmp(a: u32, b: u32, n: u32) -> i32 {
    compare_wide(a, b, n as usize, true)
}
//= ptr SDL_wcsdup(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_wcsdup(s: u32) -> u32 {
    let length = 2 * wide_length(s) + 2;
    let copy = alloc(length);
    bytes(copy, length).copy_from_slice(bytes(s, length));
    copy
}
//= ptr SDL_wcsstr(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_wcsstr(s: u32, part: u32) -> u32 {
    let (all, part) = (wide(s), wide(part));
    let found = if part.is_empty() { Some(0) } else { all.windows(part.len()).position(|w| w == part) };
    found.map_or(0, |i| s + 2 * i as u32)
}

//= i32 SDL_crc32(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_crc32(start: u32, data: u32, length: u32) -> u32 {
    !bytes(data, length).iter().fold(!start, |crc, &b| {
        (0..8).fold(crc ^ b as u32, |c, _| c >> 1 ^ 0xedb8_8320 & 0u32.wrapping_sub(c & 1))
    })
}
//= i32 SDL_crc16(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_crc16(start: u32, data: u32, length: u32) -> u32 {
    bytes(data, length).iter().fold(start as u16, |crc, &b| {
        (0..8).fold(crc ^ b as u16, |c, _| c >> 1 ^ 0xa001 & 0u16.wrapping_sub(c & 1))
    }) as u32
}

//= ptr SDL_bsearch(ptr, ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_bsearch(key: u32, at: u32, count: u32, size: u32, compare: u32) -> u32 {
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = low + (high - low) / 2;
        let element = at + middle * size;
        match (call(compare, &[key, element]) as i32).signum() {
            0 => return element,
            1 => low = middle + 1,
            _ => high = middle,
        }
    }
    0
}

//= i32 SDL_asprintf(ptr, ptr, va)
//= i32 SDL_vasprintf(ptr, ptr, ptr) = x_SDL_asprintf
#[no_mangle]
pub extern "C" fn x_SDL_asprintf(to: u32, format: u32, arguments: u32) -> i32 {
    let text = crate::text::format(cstr(format), arguments);
    write(to, super::copy(&text));
    text.len() as i32
}

// ---- Who allocates -----------------------------------------------------------

//= void SDL_GetMemoryFunctions(ptr, ptr, ptr, ptr)
//= void SDL_GetOriginalMemoryFunctions(ptr, ptr, ptr, ptr) = x_SDL_GetMemoryFunctions
#[no_mangle]
pub extern "C" fn x_SDL_GetMemoryFunctions(a: u32, b: u32, c: u32, d: u32) {
    for (to, name) in [a, b, c, d].into_iter().zip(["SDL_malloc", "SDL_calloc", "SDL_realloc", "SDL_free"]) {
        put(to, named(name));
    }
}
// SDL allocates with its own, whatever the program's are.
//= i32 SDL_SetMemoryFunctions(i32, i32, i32, i32) => -1
//= i32 SDL_GetNumAllocations() => -1
