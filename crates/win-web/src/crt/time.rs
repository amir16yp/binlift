//! `msvcrt.dll`'s time. Local time is the page's, without summer time of its
//! own.

use super::strings::set;
use crate::core::{global, *};
use crate::host;

fn now() -> i64 {
    unsafe { host::blw_time() as i64 }
}
/// How far local time is ahead, in seconds.
fn zone() -> i64 {
    unsafe { host::blw_zone() as i64 * 60 }
}

/// The days since 1970 of a date, by Howard Hinnant's way.
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = year - (month <= 2) as i64;
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    era * 146097 + day_of_era - 719468
}
fn date(days: i64) -> (i64, i64, i64) {
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (month <= 2) as i64, month, doy - (153 * mp + 2) / 5 + 1)
}
/// The nine numbers of `struct tm`.
fn parts(seconds: i64) -> [i32; 9] {
    let (day, second) = (seconds.div_euclid(86400), seconds.rem_euclid(86400));
    let (year, month, of_month) = date(day);
    let numbers = [
        second % 60,
        second / 60 % 60,
        second / 3600,
        of_month,
        month - 1,
        year - 1900,
        (day + 4).rem_euclid(7),
        day - days(year, 1, 1),
        0,
    ];
    numbers.map(|v| v as i32)
}
/// The seconds that `struct tm` names, which is also made right.
fn seconds(tm: u32) -> Option<i64> {
    let [s, m, h, day, month, year]: [i32; 6] = read(tm);
    let year = year as i64 + 1900 + (month as i64).div_euclid(12);
    if !(1969..=3001).contains(&year) {
        return None;
    }
    let all = (days(year, (month as i64).rem_euclid(12) + 1, 1) + day as i64 - 1) * 86400
        + h as i64 * 3600
        + m as i64 * 60
        + s as i64;
    Some(all)
}
fn fill(tm: u32, values: [i32; 9]) {
    for (i, v) in values.iter().enumerate() {
        write(tm + 4 * i as u32, *v);
    }
}
fn normalize(tm: u32, local: bool) -> i64 {
    let Some(all) = seconds(tm) else { return -1 };
    let result = all - if local { zone() } else { 0 };
    if result < 0 {
        return -1;
    }
    fill(tm, parts(all));
    result
}

/// The one `struct tm` that these give.
fn shared() -> u32 {
    global!(TM: [i32; 9] = [0; 9]).as_mut_ptr() as u32
}

//= i32 time|_time32(ptr) = x_time
#[no_mangle]
pub extern "C" fn x_time(to: u32) -> i32 {
    let t = now() as i32;
    put(to, t);
    t
}
//= q64 _time64(ptr)
#[no_mangle]
pub extern "C" fn x__time64(to: u32) -> i64 {
    let t = now();
    put(to, t);
    t
}
//= i32 clock()
#[no_mangle]
pub extern "C" fn x_clock() -> i32 {
    let start = global!(START: f64 = host::blw_now());
    (unsafe { host::blw_now() } - *start) as i32
}
//= double difftime|_difftime32(i32, i32) = x_difftime
#[no_mangle]
pub extern "C" fn x_difftime(a: i32, b: i32) -> f64 {
    a as f64 - b as f64
}
//= double _difftime64(q64, q64)
#[no_mangle]
pub extern "C" fn x__difftime64(a: i64, b: i64) -> f64 {
    (a - b) as f64
}
//= void _tzset() => 0

fn breakdown(t: i64, local: bool, to: u32) -> i32 {
    if t < 0 || t > 32_535_215_999 {
        bytes(to, 36).fill(0xff);
        return super::EINVAL;
    }
    fill(to, parts(t + if local { zone() } else { 0 }));
    0
}
fn pointed(t: i64, local: bool) -> u32 {
    let to = shared();
    if breakdown(t, local, to) == 0 {
        to
    } else {
        0
    }
}
//= ptr gmtime|_gmtime32(ptr) = x_gmtime
#[no_mangle]
pub extern "C" fn x_gmtime(t: u32) -> u32 {
    pointed(read::<i32>(t) as i64, false)
}
//= ptr localtime|_localtime32(ptr) = x_localtime
#[no_mangle]
pub extern "C" fn x_localtime(t: u32) -> u32 {
    pointed(read::<i32>(t) as i64, true)
}
//= ptr _gmtime64(ptr)
#[no_mangle]
pub extern "C" fn x__gmtime64(t: u32) -> u32 {
    pointed(read(t), false)
}
//= ptr _localtime64(ptr)
#[no_mangle]
pub extern "C" fn x__localtime64(t: u32) -> u32 {
    pointed(read(t), true)
}
//= i32 _gmtime32_s(ptr, ptr)
#[no_mangle]
pub extern "C" fn x__gmtime32_s(to: u32, t: u32) -> i32 {
    breakdown(read::<i32>(t) as i64, false, to)
}
//= i32 _localtime32_s(ptr, ptr)
#[no_mangle]
pub extern "C" fn x__localtime32_s(to: u32, t: u32) -> i32 {
    breakdown(read::<i32>(t) as i64, true, to)
}
//= i32 _gmtime64_s(ptr, ptr)
#[no_mangle]
pub extern "C" fn x__gmtime64_s(to: u32, t: u32) -> i32 {
    breakdown(read(t), false, to)
}
//= i32 _localtime64_s(ptr, ptr)
#[no_mangle]
pub extern "C" fn x__localtime64_s(to: u32, t: u32) -> i32 {
    breakdown(read(t), true, to)
}
//= i32 mktime|_mktime32(ptr) = x_mktime
#[no_mangle]
pub extern "C" fn x_mktime(tm: u32) -> i32 {
    i32::try_from(normalize(tm, true)).unwrap_or(-1)
}
//= q64 _mktime64(ptr)
#[no_mangle]
pub extern "C" fn x__mktime64(tm: u32) -> i64 {
    normalize(tm, true)
}
//= i32 _mkgmtime|_mkgmtime32(ptr) = x__mkgmtime
#[no_mangle]
pub extern "C" fn x__mkgmtime(tm: u32) -> i32 {
    i32::try_from(normalize(tm, false)).unwrap_or(-1)
}
//= q64 _mkgmtime64(ptr)
#[no_mangle]
pub extern "C" fn x__mkgmtime64(tm: u32) -> i64 {
    normalize(tm, false)
}

//= void _ftime|_ftime32(ptr) = x__ftime
#[no_mangle]
pub extern "C" fn x__ftime(to: u32) {
    let t = unsafe { host::blw_time() };
    write(to, t as i32);
    write(to + 4, (t.fract() * 1000.0) as u16);
    write(to + 6, (-zone() / 60) as i16);
    write(to + 8, 0u16);
}
//= void _ftime64(ptr)
#[no_mangle]
pub extern "C" fn x__ftime64(to: u32) {
    let t = unsafe { host::blw_time() };
    write(to, t as i64);
    write(to + 8, (t.fract() * 1000.0) as u16);
    write(to + 10, (-zone() / 60) as i16);
    write(to + 12, 0u16);
}

const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
    "December",
];
fn named(all: &[&'static str], i: i32) -> &'static str {
    all.get(i as usize).copied().unwrap_or("?")
}

fn written(f: &[u8], tm: u32) -> String {
    let [sec, min, hour, mday, mon, year, wday, yday, _]: [i32; 9] = read(tm);
    let (mut out, mut i) = (String::new(), 0);
    while i < f.len() {
        if f[i] != b'%' {
            out.push(f[i] as char);
            i += 1;
            continue;
        }
        i += 1;
        // `#` leaves out the zeros in front.
        let short = f.get(i) == Some(&b'#');
        i += short as usize;
        let Some(&kind) = f.get(i) else { break };
        i += 1;
        let two = |v: i32| if short { v.to_string() } else { format!("{v:02}") };
        let day = named(&DAYS, wday);
        let month = named(&MONTHS, mon);
        out += &match kind {
            b'a' => day.chars().take(3).collect(),
            b'A' => day.into(),
            b'b' | b'h' => month.chars().take(3).collect(),
            b'B' => month.into(),
            b'c' => written(b"%m/%d/%y %H:%M:%S", tm),
            b'x' => written(b"%m/%d/%y", tm),
            b'X' => written(b"%H:%M:%S", tm),
            b'd' => two(mday),
            b'H' => two(hour),
            b'I' => two((hour + 11) % 12 + 1),
            b'j' => {
                if short {
                    (yday + 1).to_string()
                } else {
                    format!("{:03}", yday + 1)
                }
            }
            b'm' => two(mon + 1),
            b'M' => two(min),
            b'p' => if hour < 12 { "AM" } else { "PM" }.into(),
            b'S' => two(sec),
            b'U' => two((yday + 7 - wday) / 7),
            b'W' => two((yday + 7 - (wday + 6) % 7) / 7),
            b'w' => wday.to_string(),
            b'y' => two((year + 1900) % 100),
            b'Y' => (year + 1900).to_string(),
            b'z' | b'Z' => {
                let minutes = zone() / 60;
                format!("{}{:02}{:02}", if minutes < 0 { '-' } else { '+' }, minutes.abs() / 60, minutes.abs() % 60)
            }
            other => (other as char).to_string(),
        };
    }
    out
}
fn formatted(to: u32, size: u32, f: &[u8], tm: u32, w: u32) -> u32 {
    let out = written(f, tm);
    let out: Vec<u32> = out.chars().map(|c| c as u32).collect();
    if out.len() >= size as usize {
        if size != 0 {
            set(to, 0, w, 0);
        }
        return 0;
    }
    for (i, c) in out.iter().chain(&[0]).enumerate() {
        set(to, i as u32, w, *c);
    }
    out.len() as u32
}
//= i32 strftime(ptr, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_strftime(to: u32, size: u32, f: u32, tm: u32) -> u32 {
    formatted(to, size, cstr(f), tm, 1)
}
//= i32 wcsftime(ptr, i32, wstr, ptr)
#[no_mangle]
pub extern "C" fn x_wcsftime(to: u32, size: u32, f: u32, tm: u32) -> u32 {
    formatted(to, size, cstr(f), tm, 2)
}

/// `Thu Jan  1 00:00:00 1970\n`, in the one buffer for it.
fn line(tm: u32) -> u32 {
    let [sec, min, hour, mday, mon, year, wday]: [i32; 7] = read(tm);
    let text = format!(
        "{} {} {mday:2} {hour:02}:{min:02}:{sec:02} {}\n",
        &named(&DAYS, wday)[..1.max(3.min(named(&DAYS, wday).len()))],
        &named(&MONTHS, mon)[..1.max(3.min(named(&MONTHS, mon).len()))],
        year + 1900
    );
    let to = global!(LINE: [u8; 32] = [0; 32]).as_mut_ptr() as u32;
    put_str(to, 32, text.as_bytes());
    to
}
//= ptr asctime(ptr)
#[no_mangle]
pub extern "C" fn x_asctime(tm: u32) -> u32 {
    line(tm)
}
//= ptr ctime|_ctime32(ptr) = x_ctime
#[no_mangle]
pub extern "C" fn x_ctime(t: u32) -> u32 {
    let tm = x_localtime(t);
    if tm == 0 {
        0
    } else {
        line(tm)
    }
}
//= ptr _ctime64(ptr)
#[no_mangle]
pub extern "C" fn x__ctime64(t: u32) -> u32 {
    let tm = x__localtime64(t);
    if tm == 0 {
        0
    } else {
        line(tm)
    }
}
//= ptr _strdate(ptr)
#[no_mangle]
pub extern "C" fn x__strdate(to: u32) -> u32 {
    let tm = pointed(now(), true);
    formatted(to, 9, b"%m/%d/%y", tm, 1);
    to
}
//= ptr _strtime(ptr)
#[no_mangle]
pub extern "C" fn x__strtime(to: u32) -> u32 {
    let tm = pointed(now(), true);
    formatted(to, 9, b"%H:%M:%S", tm, 1);
    to
}
