//! `msvcrt.dll`'s memory, strings of one and two bytes, characters, numbers in
//! text and sorting.

use super::{set_errno, EINVAL, ERANGE};
use crate::core::{global, *};

pub(crate) fn upper(c: u32) -> u32 {
    if (b'a' as u32..=b'z' as u32).contains(&c) {
        c - 32
    } else {
        c
    }
}
pub(crate) fn lower(c: u32) -> u32 {
    if (b'A' as u32..=b'Z' as u32).contains(&c) {
        c + 32
    } else {
        c
    }
}

// Strings of characters that are `w` bytes, 1 or 2.

pub(crate) fn at(s: u32, i: u32, w: u32) -> u32 {
    if w == 1 {
        read::<u8>(s + i) as u32
    } else {
        read::<u16>(s + 2 * i) as u32
    }
}
pub(crate) fn set(s: u32, i: u32, w: u32, c: u32) {
    if w == 1 {
        write(s + i, c as u8)
    } else {
        write(s + 2 * i, c as u16)
    }
}
pub(crate) fn length(s: u32, w: u32) -> u32 {
    let mut n = 0;
    while at(s, n, w) != 0 {
        n += 1;
    }
    n
}
fn bounded(s: u32, most: u32, w: u32) -> u32 {
    (0..most).find(|&i| at(s, i, w) == 0).unwrap_or(most)
}
pub(crate) fn units(s: u32, w: u32) -> Vec<u32> {
    (0..length(s, w)).map(|i| at(s, i, w)).collect()
}
fn compare(a: u32, b: u32, most: u32, w: u32, fold: bool) -> i32 {
    for i in 0..most {
        let (mut x, mut y) = (at(a, i, w), at(b, i, w));
        if fold {
            (x, y) = (lower(x), lower(y));
        }
        if x != y {
            return if x < y { -1 } else { 1 };
        }
        if x == 0 {
            break;
        }
    }
    0
}
fn duplicate(s: u32, w: u32) -> u32 {
    let size = (length(s, w) + 1) * w;
    let to = alloc(size);
    if to != 0 {
        super::strings::x_memmove(to, s, size);
    }
    to
}
fn each(s: u32, w: u32, f: impl Fn(u32) -> u32) -> u32 {
    for i in 0..length(s, w) {
        set(s, i, w, f(at(s, i, w)));
    }
    s
}
fn reverse(s: u32, w: u32) -> u32 {
    let n = length(s, w);
    for i in 0..n / 2 {
        let (a, b) = (at(s, i, w), at(s, n - 1 - i, w));
        set(s, i, w, b);
        set(s, n - 1 - i, w, a);
    }
    s
}
fn find(s: u32, c: u32, w: u32, last: bool) -> u32 {
    let mut found = 0;
    for i in 0.. {
        let here = at(s, i, w);
        if here == c {
            found = s + i * w;
            if !last {
                break;
            }
        }
        if here == 0 {
            break;
        }
    }
    found
}
fn search(s: u32, what: u32, w: u32) -> u32 {
    let (all, part) = (units(s, w), units(what, w));
    if part.is_empty() {
        return s;
    }
    all.windows(part.len()).position(|x| x == part).map_or(0, |i| s + i as u32 * w)
}
/// How many characters at the start are in the set, or are not.
fn span(s: u32, of: u32, w: u32, inside: bool) -> u32 {
    let set = units(of, w);
    let mut n = 0;
    while at(s, n, w) != 0 && set.contains(&at(s, n, w)) == inside {
        n += 1;
    }
    n
}
fn any(s: u32, of: u32, w: u32) -> u32 {
    let n = span(s, of, w, false);
    if at(s, n, w) == 0 {
        0
    } else {
        s + n * w
    }
}
fn token(mut s: u32, by: u32, context: u32, w: u32) -> u32 {
    if s == 0 {
        s = read(context);
        if s == 0 {
            return 0;
        }
    }
    s += span(s, by, w, true) * w;
    if at(s, 0, w) == 0 {
        write(context, 0u32);
        return 0;
    }
    let end = s + span(s, by, w, false) * w;
    if at(end, 0, w) == 0 {
        write(context, 0u32);
    } else {
        set(end, 0, w, 0);
        write(context, end + w);
    }
    s
}
/// `strncpy`: filled with zeros up to `n`, and not ended if it does not fit.
fn copy_some(to: u32, from: u32, n: u32, w: u32) -> u32 {
    let mut ended = false;
    for i in 0..n {
        let c = if ended { 0 } else { at(from, i, w) };
        ended |= c == 0;
        set(to, i, w, c);
    }
    to
}
fn append(to: u32, from: u32, most: u32, w: u32) -> u32 {
    let start = length(to, w);
    let n = bounded(from, most, w);
    for i in 0..n {
        set(to, start + i, w, at(from, i, w));
    }
    set(to, start + n, w, 0);
    to
}
/// The `_s` forms: copy at most `most` characters after `start` into a buffer
/// of `size`, or empty it and say why not.
fn safe(to: u32, size: u32, from: u32, most: u32, w: u32, after: bool) -> i32 {
    if to == 0 || size == 0 {
        set_errno(EINVAL);
        return EINVAL;
    }
    let start = if after { bounded(to, size, w) } else { 0 };
    if from == 0 || start == size {
        set(to, 0, w, 0);
        set_errno(EINVAL);
        return EINVAL;
    }
    // `_TRUNCATE` asks for what fits.
    let truncate = most == u32::MAX;
    let mut n = bounded(from, most, w);
    if start + n >= size {
        if !truncate {
            set(to, 0, w, 0);
            set_errno(ERANGE);
            return ERANGE;
        }
        n = size - start - 1;
    }
    super::strings::x_memmove(to + start * w, from, n * w);
    set(to, start + n, w, 0);
    0
}

// ---- Memory ------------------------------------------------------------------

//= ptr memmove|memcpy(ptr, ptr, i32) = x_memmove
#[no_mangle]
pub extern "C" fn x_memmove(to: u32, from: u32, n: u32) -> u32 {
    if n != 0 {
        unsafe { std::ptr::copy(from as *const u8, to as *mut u8, n as usize) };
    }
    to
}
//= ptr memset(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_memset(to: u32, c: i32, n: u32) -> u32 {
    bytes(to, n).fill(c as u8);
    to
}
//= i32 memcmp(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_memcmp(a: u32, b: u32, n: u32) -> i32 {
    bytes(a, n).cmp(&bytes(b, n)) as i32
}
//= ptr memchr(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_memchr(s: u32, c: i32, n: u32) -> u32 {
    bytes(s, n).iter().position(|&x| x == c as u8).map_or(0, |i| s + i as u32)
}
//= i32 memcpy_s|memmove_s(ptr, i32, ptr, i32) = x_memcpy_s
#[no_mangle]
pub extern "C" fn x_memcpy_s(to: u32, size: u32, from: u32, n: u32) -> i32 {
    if n == 0 {
        return 0;
    }
    let code = if to == 0 || from == 0 {
        EINVAL
    } else if n > size {
        ERANGE
    } else {
        x_memmove(to, from, n);
        return 0;
    };
    if to != 0 {
        bytes(to, size).fill(0);
    }
    set_errno(code);
    code
}

// ---- Strings ------------------------------------------------------------------

/// The functions that are one for both widths.
macro_rules! both {
    ($w:literal: $len:ident $copy:ident $some:ident $cat:ident $ncat:ident $cmp:ident $ncmp:ident
     $icmp:ident $nicmp:ident $chr:ident $rchr:ident $str:ident $pbrk:ident $spn:ident $cspn:ident
     $dup:ident $low:ident $up:ident $rev:ident $nset:ident $nlen:ident $cpys:ident $cats:ident
     $ncpys:ident $ncats:ident $toks:ident) => {
        #[no_mangle]
        pub extern "C" fn $len(s: u32) -> u32 {
            length(s, $w)
        }
        #[no_mangle]
        pub extern "C" fn $copy(to: u32, from: u32) -> u32 {
            x_memmove(to, from, (length(from, $w) + 1) * $w);
            to
        }
        #[no_mangle]
        pub extern "C" fn $some(to: u32, from: u32, n: u32) -> u32 {
            copy_some(to, from, n, $w)
        }
        #[no_mangle]
        pub extern "C" fn $cat(to: u32, from: u32) -> u32 {
            append(to, from, u32::MAX, $w)
        }
        #[no_mangle]
        pub extern "C" fn $ncat(to: u32, from: u32, n: u32) -> u32 {
            append(to, from, n, $w)
        }
        #[no_mangle]
        pub extern "C" fn $cmp(a: u32, b: u32) -> i32 {
            compare(a, b, u32::MAX, $w, false)
        }
        #[no_mangle]
        pub extern "C" fn $ncmp(a: u32, b: u32, n: u32) -> i32 {
            compare(a, b, n, $w, false)
        }
        #[no_mangle]
        pub extern "C" fn $icmp(a: u32, b: u32) -> i32 {
            compare(a, b, u32::MAX, $w, true)
        }
        #[no_mangle]
        pub extern "C" fn $nicmp(a: u32, b: u32, n: u32) -> i32 {
            compare(a, b, n, $w, true)
        }
        #[no_mangle]
        pub extern "C" fn $chr(s: u32, c: u32) -> u32 {
            find(s, c & (u32::MAX >> (32 - 8 * $w)), $w, false)
        }
        #[no_mangle]
        pub extern "C" fn $rchr(s: u32, c: u32) -> u32 {
            find(s, c & (u32::MAX >> (32 - 8 * $w)), $w, true)
        }
        #[no_mangle]
        pub extern "C" fn $str(s: u32, what: u32) -> u32 {
            search(s, what, $w)
        }
        #[no_mangle]
        pub extern "C" fn $pbrk(s: u32, of: u32) -> u32 {
            any(s, of, $w)
        }
        #[no_mangle]
        pub extern "C" fn $spn(s: u32, of: u32) -> u32 {
            span(s, of, $w, true)
        }
        #[no_mangle]
        pub extern "C" fn $cspn(s: u32, of: u32) -> u32 {
            span(s, of, $w, false)
        }
        #[no_mangle]
        pub extern "C" fn $dup(s: u32) -> u32 {
            duplicate(s, $w)
        }
        #[no_mangle]
        pub extern "C" fn $low(s: u32) -> u32 {
            each(s, $w, lower)
        }
        #[no_mangle]
        pub extern "C" fn $up(s: u32) -> u32 {
            each(s, $w, upper)
        }
        #[no_mangle]
        pub extern "C" fn $rev(s: u32) -> u32 {
            reverse(s, $w)
        }
        #[no_mangle]
        pub extern "C" fn $nset(s: u32, c: u32) -> u32 {
            each(s, $w, |_| c)
        }
        #[no_mangle]
        pub extern "C" fn $nlen(s: u32, most: u32) -> u32 {
            if s == 0 {
                0
            } else {
                bounded(s, most, $w)
            }
        }
        #[no_mangle]
        pub extern "C" fn $cpys(to: u32, size: u32, from: u32) -> i32 {
            safe(to, size, from, u32::MAX - 1, $w, false)
        }
        #[no_mangle]
        pub extern "C" fn $cats(to: u32, size: u32, from: u32) -> i32 {
            safe(to, size, from, u32::MAX - 1, $w, true)
        }
        #[no_mangle]
        pub extern "C" fn $ncpys(to: u32, size: u32, from: u32, n: u32) -> i32 {
            safe(to, size, from, n, $w, false)
        }
        #[no_mangle]
        pub extern "C" fn $ncats(to: u32, size: u32, from: u32, n: u32) -> i32 {
            safe(to, size, from, n, $w, true)
        }
        #[no_mangle]
        pub extern "C" fn $toks(s: u32, by: u32, context: u32) -> u32 {
            token(s, by, context, $w)
        }
    };
}

//= i32 strlen(ptr)
//= ptr strcpy(ptr, ptr)
//= ptr strncpy(ptr, ptr, i32)
//= ptr strcat(ptr, ptr)
//= ptr strncat(ptr, ptr, i32)
//= i32 strcmp|strcoll(ptr, ptr) = x_strcmp
//= i32 strncmp(ptr, ptr, i32)
//= i32 _stricmp|_strcmpi|stricmp|strcmpi|_stricoll(ptr, ptr) = x__stricmp
//= i32 _strnicmp|strnicmp(ptr, ptr, i32) = x__strnicmp
//= ptr strchr(ptr, i32)
//= ptr strrchr(ptr, i32)
//= ptr strstr(ptr, ptr)
//= ptr strpbrk(ptr, ptr)
//= i32 strspn(ptr, ptr)
//= i32 strcspn(ptr, ptr)
//= ptr _strdup|strdup(ptr) = x__strdup
//= ptr _strlwr(ptr)
//= ptr _strupr(ptr)
//= ptr _strrev(ptr)
//= ptr _strset(ptr, i32)
//= i32 strnlen(ptr, i32)
//= i32 strcpy_s(ptr, i32, ptr)
//= i32 strcat_s(ptr, i32, ptr)
//= i32 strncpy_s(ptr, i32, ptr, i32)
//= i32 strncat_s(ptr, i32, ptr, i32)
//= ptr strtok_s(ptr, ptr, ptr)
both!(1: x_strlen x_strcpy x_strncpy x_strcat x_strncat x_strcmp x_strncmp x__stricmp x__strnicmp
    x_strchr x_strrchr x_strstr x_strpbrk x_strspn x_strcspn x__strdup x__strlwr x__strupr
    x__strrev x__strset x_strnlen x_strcpy_s x_strcat_s x_strncpy_s x_strncat_s x_strtok_s);
//= i32 wcslen(ptr)
//= ptr wcscpy(ptr, ptr)
//= ptr wcsncpy(ptr, ptr, i32)
//= ptr wcscat(ptr, ptr)
//= ptr wcsncat(ptr, ptr, i32)
//= i32 wcscmp|wcscoll(ptr, ptr) = x_wcscmp
//= i32 wcsncmp(ptr, ptr, i32)
//= i32 _wcsicmp|_wcsicoll(ptr, ptr) = x__wcsicmp
//= i32 _wcsnicmp(ptr, ptr, i32)
//= ptr wcschr(ptr, i32)
//= ptr wcsrchr(ptr, i32)
//= ptr wcsstr(ptr, ptr)
//= ptr wcspbrk(ptr, ptr)
//= i32 wcsspn(ptr, ptr)
//= i32 wcscspn(ptr, ptr)
//= ptr _wcsdup(ptr)
//= ptr _wcslwr(ptr)
//= ptr _wcsupr(ptr)
//= ptr _wcsrev(ptr)
//= ptr _wcsset(ptr, i32)
//= i32 wcsnlen(ptr, i32)
//= i32 wcscpy_s(ptr, i32, ptr)
//= i32 wcscat_s(ptr, i32, ptr)
//= i32 wcsncpy_s(ptr, i32, ptr, i32)
//= i32 wcsncat_s(ptr, i32, ptr, i32)
//= ptr wcstok_s(ptr, ptr, ptr)
both!(2: x_wcslen x_wcscpy x_wcsncpy x_wcscat x_wcsncat x_wcscmp x_wcsncmp x__wcsicmp x__wcsnicmp
    x_wcschr x_wcsrchr x_wcsstr x_wcspbrk x_wcsspn x_wcscspn x__wcsdup x__wcslwr x__wcsupr
    x__wcsrev x__wcsset x_wcsnlen x_wcscpy_s x_wcscat_s x_wcsncpy_s x_wcsncat_s x_wcstok_s);

// `strtok` and the old `wcstok` keep where they were.
static mut LEFT: [u32; 2] = [0; 2];
//= ptr strtok(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_strtok(s: u32, by: u32) -> u32 {
    token(s, by, std::ptr::addr_of!(LEFT) as u32, 1)
}
//= ptr wcstok(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_wcstok(s: u32, by: u32) -> u32 {
    token(s, by, std::ptr::addr_of!(LEFT) as u32 + 4, 2)
}

pub(crate) fn error_text(code: i32) -> &'static str {
    match code {
        0 => "No error",
        1 => "Operation not permitted",
        2 => "No such file or directory",
        5 => "Input/output error",
        9 => "Bad file descriptor",
        12 => "Not enough space",
        13 => "Permission denied",
        17 => "File exists",
        22 => "Invalid argument",
        28 => "No space left on device",
        33 => "Domain error",
        34 => "Result too large",
        _ => "Unknown error",
    }
}
//= ptr strerror(i32)
#[no_mangle]
pub extern "C" fn x_strerror(code: i32) -> u32 {
    let text = global!(TEXT: [u8; 40] = [0; 40]);
    let at = text.as_mut_ptr() as u32;
    put_str(at, 40, error_text(code).as_bytes());
    at
}

// ---- Characters --------------------------------------------------------------

// The bits of `_pctype`.
const UPPER: u16 = 1;
const LOWER: u16 = 2;
const DIGIT: u16 = 4;
const SPACE: u16 = 8;
const PUNCT: u16 = 0x10;
const CONTROL: u16 = 0x20;
const BLANK: u16 = 0x40;
const HEX: u16 = 0x80;
const ALPHA: u16 = 0x100;

const fn class(c: u8) -> u16 {
    let mut m = 0;
    if c.is_ascii_uppercase() {
        m |= UPPER | ALPHA;
    }
    if c.is_ascii_lowercase() {
        m |= LOWER | ALPHA;
    }
    if c.is_ascii_digit() {
        m |= DIGIT;
    }
    if c.is_ascii_hexdigit() {
        m |= HEX;
    }
    if c.is_ascii_whitespace() || c == 11 {
        m |= SPACE;
    }
    if c.is_ascii_punctuation() {
        m |= PUNCT;
    }
    if c.is_ascii_control() {
        m |= CONTROL;
    }
    if c == b' ' {
        m |= BLANK;
    }
    m
}
const fn table() -> [u16; 257] {
    // The first is for `EOF`.
    let mut t = [0; 257];
    let mut i = 0;
    while i < 128 {
        t[i + 1] = class(i as u8);
        i += 1;
    }
    t
}
static TABLE: [u16; 257] = table();
struct Table(*const u16);
unsafe impl Sync for Table {}
#[no_mangle]
static crt_pctype: Table = Table(unsafe { TABLE.as_ptr().add(1) });
//= data _pctype = crt_pctype
//= ptr __pctype_func()
#[no_mangle]
pub extern "C" fn x___pctype_func() -> u32 {
    crt_pctype.0 as u32
}

fn kind(c: u32) -> u16 {
    if c < 128 {
        TABLE[c as usize + 1]
    } else {
        0
    }
}
fn wide_kind(c: u32) -> u16 {
    if c < 128 {
        return kind(c);
    }
    let Some(c) = char::from_u32(c) else { return 0 };
    let mut m = 0;
    if c.is_alphabetic() {
        m |= ALPHA;
    }
    if c.is_uppercase() {
        m |= UPPER;
    }
    if c.is_lowercase() {
        m |= LOWER;
    }
    if c.is_whitespace() {
        m |= SPACE;
    }
    if c.is_control() {
        m |= CONTROL;
    }
    if m == 0 {
        m = PUNCT;
    }
    m
}
macro_rules! classes {
    ($($narrow:ident $wide:ident $mask:expr;)*) => { $(
        #[no_mangle]
        pub extern "C" fn $narrow(c: i32) -> i32 {
            (kind(c as u32) & ($mask) != 0) as i32
        }
        #[no_mangle]
        pub extern "C" fn $wide(c: u16) -> i32 {
            (wide_kind(c as u32) & ($mask) != 0) as i32
        }
    )* };
}
//= i32 isalpha(i32)
//= i32 iswalpha(i16)
//= i32 isdigit(i32)
//= i32 iswdigit(i16)
//= i32 isalnum(i32)
//= i32 iswalnum(i16)
//= i32 isspace(i32)
//= i32 iswspace(i16)
//= i32 isupper(i32)
//= i32 iswupper(i16)
//= i32 islower(i32)
//= i32 iswlower(i16)
//= i32 ispunct(i32)
//= i32 iswpunct(i16)
//= i32 iscntrl(i32)
//= i32 iswcntrl(i16)
//= i32 isxdigit(i32)
//= i32 iswxdigit(i16)
//= i32 isgraph(i32)
//= i32 iswgraph(i16)
classes! {
    x_isalpha x_iswalpha ALPHA;
    x_isdigit x_iswdigit DIGIT;
    x_isalnum x_iswalnum ALPHA | DIGIT;
    x_isspace x_iswspace SPACE;
    x_isupper x_iswupper UPPER;
    x_islower x_iswlower LOWER;
    x_ispunct x_iswpunct PUNCT;
    x_iscntrl x_iswcntrl CONTROL;
    x_isxdigit x_iswxdigit HEX;
    x_isgraph x_iswgraph ALPHA | DIGIT | PUNCT;
}
//= i32 isprint(i32)
#[no_mangle]
pub extern "C" fn x_isprint(c: i32) -> i32 {
    (kind(c as u32) & (ALPHA | DIGIT | PUNCT | BLANK) != 0) as i32
}
//= i32 iswprint(i16)
#[no_mangle]
pub extern "C" fn x_iswprint(c: u16) -> i32 {
    (wide_kind(c as u32) & (ALPHA | DIGIT | PUNCT | BLANK) != 0) as i32
}
//= i32 _isctype(i32, i32)
#[no_mangle]
pub extern "C" fn x__isctype(c: i32, mask: i32) -> i32 {
    (kind(c as u32) & mask as u16) as i32
}
//= i32 iswctype(i16, i16)
#[no_mangle]
pub extern "C" fn x_iswctype(c: u16, mask: u16) -> i32 {
    (wide_kind(c as u32) & mask) as i32
}
//= i32 __isascii(i32)
#[no_mangle]
pub extern "C" fn x___isascii(c: i32) -> i32 {
    (c as u32 <= 127) as i32
}
//= i32 toupper|_toupper(i32) = x_toupper
#[no_mangle]
pub extern "C" fn x_toupper(c: i32) -> i32 {
    upper(c as u32) as i32
}
//= i32 tolower|_tolower(i32) = x_tolower
#[no_mangle]
pub extern "C" fn x_tolower(c: i32) -> i32 {
    lower(c as u32) as i32
}
fn other_case(c: u16, up: bool) -> u16 {
    let Some(x) = char::from_u32(c as u32) else { return c };
    let y = if up { x.to_uppercase().next() } else { x.to_lowercase().next() };
    y.and_then(|y| u16::try_from(y as u32).ok()).unwrap_or(c)
}
//= i16 towupper(i16)
#[no_mangle]
pub extern "C" fn x_towupper(c: u16) -> u16 {
    other_case(c, true)
}
//= i16 towlower(i16)
#[no_mangle]
pub extern "C" fn x_towlower(c: u16) -> u16 {
    other_case(c, false)
}

// ---- Numbers in text ---------------------------------------------------------

/// A whole number at the start of a string, after spaces: its size, whether it
/// has a minus, whether it is more than 64 bits, and where it ends.
fn whole(s: u32, w: u32, mut radix: u32) -> (u64, bool, bool, u32) {
    let mut i = 0;
    while wide_kind(at(s, i, w)) & SPACE != 0 {
        i += 1;
    }
    let negative = at(s, i, w) == '-' as u32;
    if negative || at(s, i, w) == '+' as u32 {
        i += 1;
    }
    let digit = |c: u32, radix: u32| char::from_u32(c).and_then(|c| c.to_digit(radix));
    let hex = at(s, i, w) == '0' as u32 && at(s, i + 1, w) | 32 == 'x' as u32 && digit(at(s, i + 2, w), 16).is_some();
    if hex && (radix == 0 || radix == 16) {
        (radix, i) = (16, i + 2);
    } else if radix == 0 {
        radix = if at(s, i, w) == '0' as u32 { 8 } else { 10 };
    }
    if !(2..=36).contains(&radix) {
        return (0, false, false, 0);
    }
    let (from, mut value, mut over) = (i, 0u64, false);
    while let Some(d) = digit(at(s, i, w), radix) {
        let (v, a) = value.overflowing_mul(radix as u64);
        let (v, b) = v.overflowing_add(d as u64);
        (value, over, i) = (v, over || a || b, i + 1);
    }
    (value, negative, over, if i > from { i } else { 0 })
}
fn signed(s: u32, w: u32, end: u32, radix: u32, low: i64, high: i64) -> i64 {
    let (value, negative, over, used) = whole(s, w, radix);
    put(end, s + used * w);
    let limit = if negative { low.unsigned_abs() } else { high as u64 };
    if over || value > limit {
        set_errno(ERANGE);
        return if negative { low } else { high };
    }
    if negative {
        (value as i64).wrapping_neg()
    } else {
        value as i64
    }
}
fn unsigned(s: u32, w: u32, end: u32, radix: u32, high: u64) -> u64 {
    let (value, negative, over, used) = whole(s, w, radix);
    put(end, s + used * w);
    if over || value > high {
        set_errno(ERANGE);
        return high;
    }
    if negative {
        value.wrapping_neg() & high
    } else {
        value
    }
}
/// A decimal fraction at the start of a string, and how many characters it
/// took.
pub(crate) fn fraction(text: &[u32]) -> (f64, usize) {
    let start = text.iter().position(|&c| wide_kind(c) & SPACE == 0).unwrap_or(text.len());
    let plain: Vec<u8> = text[start..].iter().take_while(|&&c| c < 128).map(|&c| c as u8).collect();
    let negative = plain.first() == Some(&b'-');
    let mut i = matches!(plain.first(), Some(b'-' | b'+')) as usize;
    for (word, value) in [("infinity", f64::INFINITY), ("inf", f64::INFINITY), ("nan", f64::NAN)] {
        if plain.get(i..i + word.len()).is_some_and(|p| p.eq_ignore_ascii_case(word.as_bytes())) {
            return (if negative { -value } else { value }, start + i + word.len());
        }
    }
    let digits = |i: &mut usize| {
        let from = *i;
        while plain.get(*i).is_some_and(u8::is_ascii_digit) {
            *i += 1;
        }
        *i - from
    };
    let mut count = digits(&mut i);
    if plain.get(i) == Some(&b'.') {
        i += 1;
        count += digits(&mut i);
    }
    if count == 0 {
        return (0.0, 0);
    }
    if plain.get(i).is_some_and(|c| b"eEdD".contains(c)) {
        let mut j = i + 1;
        j += matches!(plain.get(j), Some(b'-' | b'+')) as usize;
        if digits(&mut j) > 0 {
            i = j;
        }
    }
    let number = String::from_utf8_lossy(&plain[..i]).replace(['d', 'D'], "e");
    (number.parse().unwrap_or(0.0), start + i)
}
fn real(s: u32, w: u32, end: u32) -> f64 {
    let (value, used) = fraction(&units(s, w));
    put(end, s + used as u32 * w);
    value
}

macro_rules! numbers {
    ($w:literal: $atoi:ident $atoll:ident $atof:ident $tol:ident $toul:ident $toll:ident $toull:ident
     $tod:ident $tof:ident) => {
        #[no_mangle]
        pub extern "C" fn $atoi(s: u32) -> i32 {
            signed(s, $w, 0, 10, i32::MIN as i64, i32::MAX as i64) as i32
        }
        #[no_mangle]
        pub extern "C" fn $atoll(s: u32) -> i64 {
            signed(s, $w, 0, 10, i64::MIN, i64::MAX)
        }
        #[no_mangle]
        pub extern "C" fn $atof(s: u32) -> f64 {
            real(s, $w, 0)
        }
        #[no_mangle]
        pub extern "C" fn $tol(s: u32, end: u32, radix: u32) -> i32 {
            signed(s, $w, end, radix, i32::MIN as i64, i32::MAX as i64) as i32
        }
        #[no_mangle]
        pub extern "C" fn $toul(s: u32, end: u32, radix: u32) -> u32 {
            unsigned(s, $w, end, radix, u32::MAX as u64) as u32
        }
        #[no_mangle]
        pub extern "C" fn $toll(s: u32, end: u32, radix: u32) -> i64 {
            signed(s, $w, end, radix, i64::MIN, i64::MAX)
        }
        #[no_mangle]
        pub extern "C" fn $toull(s: u32, end: u32, radix: u32) -> u64 {
            unsigned(s, $w, end, radix, u64::MAX)
        }
        #[no_mangle]
        pub extern "C" fn $tod(s: u32, end: u32) -> f64 {
            real(s, $w, end)
        }
        #[no_mangle]
        pub extern "C" fn $tof(s: u32, end: u32) -> f32 {
            real(s, $w, end) as f32
        }
    };
}
//= i32 atoi|atol(ptr) = x_atoi
//= q64 atoll|_atoi64(ptr) = x_atoll
//= double atof(ptr)
//= i32 strtol(ptr, ptr, i32)
//= i32 strtoul(ptr, ptr, i32)
//= q64 strtoll|_strtoi64(ptr, ptr, i32) = x_strtoll
//= q64 strtoull|_strtoui64(ptr, ptr, i32) = x_strtoull
//= double strtod(ptr, ptr)
//= float strtof(ptr, ptr)
numbers!(1: x_atoi x_atoll x_atof x_strtol x_strtoul x_strtoll x_strtoull x_strtod x_strtof);
//= i32 _wtoi|_wtol(ptr) = x__wtoi
//= q64 _wtoi64|_wtoll(ptr) = x__wtoi64
//= double _wtof(ptr)
//= i32 wcstol(ptr, ptr, i32)
//= i32 wcstoul(ptr, ptr, i32)
//= q64 wcstoll|_wcstoi64(ptr, ptr, i32) = x_wcstoll
//= q64 wcstoull|_wcstoui64(ptr, ptr, i32) = x_wcstoull
//= double wcstod(ptr, ptr)
//= float wcstof(ptr, ptr)
numbers!(2: x__wtoi x__wtoi64 x__wtof x_wcstol x_wcstoul x_wcstoll x_wcstoull x_wcstod x_wcstof);

fn write_number(mut value: u64, negative: bool, to: u32, w: u32, radix: u32) -> u32 {
    let radix = radix.clamp(2, 36) as u64;
    let mut out = Vec::new();
    loop {
        out.push(std::char::from_digit((value % radix) as u32, radix as u32).unwrap_or('0') as u32);
        value /= radix;
        if value == 0 {
            break;
        }
    }
    if negative {
        out.push('-' as u32);
    }
    out.reverse();
    for (i, c) in out.iter().chain(&[0]).enumerate() {
        set(to, i as u32, w, *c);
    }
    to
}
/// Only decimals have a sign.
fn with_sign(v: i64, unsigned: u64, to: u32, w: u32, radix: u32) -> u32 {
    if radix == 10 && v < 0 {
        write_number(v.unsigned_abs(), true, to, w, radix)
    } else {
        write_number(unsigned, false, to, w, radix)
    }
}
//= ptr _itoa|_ltoa|itoa|ltoa(i32, ptr, i32) = x__itoa
#[no_mangle]
pub extern "C" fn x__itoa(v: i32, to: u32, radix: u32) -> u32 {
    with_sign(v as i64, v as u32 as u64, to, 1, radix)
}
//= ptr _itow|_ltow(i32, ptr, i32) = x__itow
#[no_mangle]
pub extern "C" fn x__itow(v: i32, to: u32, radix: u32) -> u32 {
    with_sign(v as i64, v as u32 as u64, to, 2, radix)
}
//= ptr _ultoa(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x__ultoa(v: u32, to: u32, radix: u32) -> u32 {
    write_number(v as u64, false, to, 1, radix)
}
//= ptr _ultow(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x__ultow(v: u32, to: u32, radix: u32) -> u32 {
    write_number(v as u64, false, to, 2, radix)
}
//= ptr _i64toa(q64, ptr, i32)
#[no_mangle]
pub extern "C" fn x__i64toa(v: i64, to: u32, radix: u32) -> u32 {
    with_sign(v, v as u64, to, 1, radix)
}
//= ptr _i64tow(q64, ptr, i32)
#[no_mangle]
pub extern "C" fn x__i64tow(v: i64, to: u32, radix: u32) -> u32 {
    with_sign(v, v as u64, to, 2, radix)
}
//= ptr _ui64toa(q64, ptr, i32)
#[no_mangle]
pub extern "C" fn x__ui64toa(v: u64, to: u32, radix: u32) -> u32 {
    write_number(v, false, to, 1, radix)
}
//= ptr _ui64tow(q64, ptr, i32)
#[no_mangle]
pub extern "C" fn x__ui64tow(v: u64, to: u32, radix: u32) -> u32 {
    write_number(v, false, to, 2, radix)
}

/// Widen or narrow a string, byte for character.
fn convert(to: u32, from: u32, most: u32, from_width: u32, to_width: u32) -> u32 {
    let n = length(from, from_width);
    if to == 0 {
        return n;
    }
    let n = n.min(most);
    for i in 0..n {
        let c = at(from, i, from_width);
        set(to, i, to_width, if to_width == 1 && c > 255 { '?' as u32 } else { c });
    }
    if n < most {
        set(to, n, to_width, 0);
    }
    n
}
//= i32 mbstowcs(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_mbstowcs(to: u32, from: u32, most: u32) -> u32 {
    convert(to, from, most, 1, 2)
}
//= i32 wcstombs(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_wcstombs(to: u32, from: u32, most: u32) -> u32 {
    convert(to, from, most, 2, 1)
}
//= i32 mbtowc(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_mbtowc(to: u32, from: u32, most: u32) -> i32 {
    if from == 0 || most == 0 {
        return 0;
    }
    let c = read::<u8>(from);
    put(to, c as u16);
    (c != 0) as i32
}
//= i32 wctomb(ptr, i16)
#[no_mangle]
pub extern "C" fn x_wctomb(to: u32, c: u16) -> i32 {
    if to == 0 {
        return 0;
    }
    if c > 255 {
        return -1;
    }
    write(to, c as u8);
    1
}
//= i32 mblen(ptr, i32)
#[no_mangle]
pub extern "C" fn x_mblen(from: u32, most: u32) -> i32 {
    x_mbtowc(0, from, most)
}

// ---- Sorting -----------------------------------------------------------------

/// Merge sort, which no comparison of the program's can upset.
fn sort(items: &mut Vec<u32>, less: &mut impl FnMut(u32, u32) -> bool) {
    let n = items.len();
    let mut other = items.clone();
    let mut run = 1;
    while run < n {
        for start in (0..n).step_by(2 * run) {
            let (middle, end) = ((start + run).min(n), (start + 2 * run).min(n));
            let (mut i, mut j) = (start, middle);
            for k in start..end {
                if i < middle && (j >= end || !less(items[j], items[i])) {
                    other[k] = items[i];
                    i += 1;
                } else {
                    other[k] = items[j];
                    j += 1;
                }
            }
        }
        std::mem::swap(items, &mut other);
        run *= 2;
    }
}
//= void qsort(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_qsort(base: u32, count: u32, size: u32, by: u32) {
    let Some(all) = count.checked_mul(size) else { return };
    if count < 2 || size == 0 {
        return;
    }
    let copy = alloc(all);
    x_memmove(copy, base, all);
    let mut order: Vec<u32> = (0..count).map(|i| copy + i * size).collect();
    sort(&mut order, &mut |a, b| (call(by, &[a, b]) as i32) < 0);
    for (i, from) in order.iter().enumerate() {
        x_memmove(base + i as u32 * size, *from, size);
    }
    free(copy);
}
//= ptr bsearch(ptr, ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_bsearch(key: u32, base: u32, count: u32, size: u32, by: u32) -> u32 {
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = low + (high - low) / 2;
        let here = base + middle * size;
        match (call(by, &[key, here]) as i32).cmp(&0) {
            std::cmp::Ordering::Less => high = middle,
            std::cmp::Ordering::Greater => low = middle + 1,
            std::cmp::Ordering::Equal => return here,
        }
    }
    0
}
//= ptr _lfind(ptr, ptr, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x__lfind(key: u32, base: u32, count: u32, size: u32, by: u32) -> u32 {
    (0..read::<u32>(count)).map(|i| base + i * size).find(|&at| call(by, &[key, at]) == 0).unwrap_or(0)
}
