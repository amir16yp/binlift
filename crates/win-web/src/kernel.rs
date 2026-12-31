//! kernel32: memory, the process and its surroundings, time and threads.

use crate::core::{self as rt, global, *};
use crate::files::{self, FOLDER};
use crate::host::{self, log};
use std::collections::BTreeMap;

#[derive(Default)]
struct Kernel {
    /// Events, mutexes, semaphores and threads, by handle.
    objects: BTreeMap<i64, Object>,
    /// How many more times than once a handle has to be closed, and what the
    /// objects with names are found by.
    copies: BTreeMap<i64, u32>,
    names: BTreeMap<(u8, String), i64>,
    next: i64,
    tls: Vec<bool>,
    command_line: u32,
    environment: u32,
    wide_environment: u32,
    unhandled: u32,
}

enum Object {
    Event { set: bool, manual: bool },
    Mutex { owner: u32, count: u32 },
    Semaphore { count: i32, most: i32 },
    Thread(u32),
    /// A file as memory, or if there is no file, memory that all views share.
    Mapping { file: Option<files::File>, memory: u32, size: u32 },
}

fn kernel() -> &'static mut Kernel {
    global!(KERNEL: Kernel = Kernel { next: 0x1_0000, ..Default::default() })
}

fn add(o: Object) -> i64 {
    let k = kernel();
    k.next += 4;
    k.objects.insert(k.next, o);
    k.next
}

/// A new object, or if one of this kind has the name already, that one.
fn object_named(kind: u8, name: String, o: Object) -> i64 {
    let k = kernel();
    if let Some(&handle) = k.names.get(&(kind, name.clone())) {
        *k.copies.entry(handle).or_default() += 1;
        set_error(183);
        return handle;
    }
    set_error(0);
    let handle = add(o);
    if !name.is_empty() {
        kernel().names.insert((kind, name), handle);
    }
    handle
}

fn name_at(at: u32) -> String {
    if at == 0 {
        return String::new();
    }
    String::from_utf8_lossy(cstr(at)).into_owned()
}

fn text(at: &mut u32, s: &[u8]) -> u32 {
    if *at == 0 {
        *at = alloc(s.len() as u32 + 2);
        bytes(*at, s.len() as u32).copy_from_slice(s);
    }
    *at
}

// ---- Memory ------------------------------------------------------------------

//= i64 GetProcessHeap()
#[no_mangle]
pub extern "C" fn x_GetProcessHeap() -> i64 {
    0x1000
}
//= i64 HeapCreate(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_HeapCreate(_flags: u32, _initial: u32, _most: u32) -> i64 {
    0x1000
}
//= i32 HeapDestroy(i64)
#[no_mangle]
pub extern "C" fn x_HeapDestroy(_heap: i64) -> i32 {
    1
}
//= ptr HeapAlloc(i64, i32, i32)
#[no_mangle]
pub extern "C" fn x_HeapAlloc(_heap: i64, flags: u32, size: u32) -> u32 {
    let p = memory().malloc(size);
    if p != 0 && flags & 8 != 0 {
        bytes(p, size).fill(0);
    }
    p
}
//= i32 HeapFree(i64, i32, ptr)
#[no_mangle]
pub extern "C" fn x_HeapFree(_heap: i64, _flags: u32, p: u32) -> i32 {
    memory().free(p);
    1
}
//= ptr HeapReAlloc(i64, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_HeapReAlloc(_heap: i64, flags: u32, p: u32, size: u32) -> u32 {
    let old = if p == 0 { 0 } else { memory().size(p) };
    // HEAP_REALLOC_IN_PLACE_ONLY: the caller goes on with the address it has.
    if flags & 0x10 != 0 && (p == 0 || !memory().resize(p, size)) {
        set_error(8);
        return 0;
    }
    let new = memory().realloc(p, size);
    if new != 0 && flags & 8 != 0 && size > old {
        bytes(new + old, size - old).fill(0);
    }
    new
}
//= i32 HeapSize(i64, i32, ptr)
#[no_mangle]
pub extern "C" fn x_HeapSize(_heap: i64, _flags: u32, p: u32) -> i32 {
    memory().size(p) as i32
}
//= ptr VirtualAlloc(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_VirtualAlloc(at: u32, size: u32, kind: u32, _protection: u32) -> u32 {
    // Committing what was reserved gives the same address back, but it cannot
    // be reserved a second time.
    if at != 0
        && kind & 0x2000 == 0
        && memory().region(at).is_some_and(|(base, length)| at as u64 + size as u64 <= base as u64 + length as u64)
    {
        return at & !0xfff;
    }
    let p = memory().pages(at, size);
    if p == 0 {
        set_error(8);
    }
    p
}
//= i32 VirtualFree(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_VirtualFree(at: u32, size: u32, kind: u32) -> i32 {
    if kind & 0x8000 != 0 {
        return memory().release(at) as i32;
    }
    // Decommitting keeps the region, but what is committed again is zero.
    let Some((base, length)) = memory().region(at) else { return 0 };
    let (from, to) = if size == 0 {
        (base, base + length)
    } else {
        (at & !0xfff, (at.saturating_add(size).saturating_add(0xfff) & !0xfff).min(base + length))
    };
    bytes(from, to - from).fill(0);
    1
}
//= i32 VirtualProtect(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_VirtualProtect(_at: u32, _size: u32, _new: u32, old: u32) -> i32 {
    put(old, 4u32);
    1
}
/// Where the part of an image around `offset` ends, and how it is protected.
fn section_of(image: u32, image_size: u32, offset: u32) -> (u32, u32) {
    let headers = image + read::<u32>(image + 0x3c);
    let first = headers + 24 + read::<u16>(headers + 20) as u32;
    for i in 0..read::<u16>(headers + 6) as u32 {
        let section = first + 40 * i;
        let (size, start): (u32, u32) = (read(section + 8), read(section + 12));
        let end = (start + size + 0xfff) & !0xfff;
        if (start..end).contains(&offset) {
            let flags: u32 = read(section + 36);
            let protect = match (flags & 0x2000_0000 != 0, flags & 0x8000_0000 != 0) {
                (false, false) => 2,
                (false, true) => 4,
                (true, false) => 0x20,
                (true, true) => 0x40,
            };
            return (end, protect);
        }
    }
    // The headers, or between sections.
    (if offset < 0x1000 { 0x1000 } else { image_size }, 2)
}

//= i32 VirtualQuery(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_VirtualQuery(at: u32, to: u32, length: u32) -> i32 {
    let page = at & !0xfff;
    let (base, size, state) = match memory().region(at) {
        Some((base, size)) => (base, base + size - page, 0x1000u32),
        None => (0, 0x10000, 0x10000),
    };
    // The C library checks that the tables of `__try` are in an image.
    let info = match rt::image_of(at) {
        Some((image, image_size)) => {
            let (end, protect) = section_of(image, image_size, page - image);
            // PAGE_EXECUTE_WRITECOPY, as images are mapped, and MEM_IMAGE.
            [page, image, 0x80, image + end - page, 0x1000, protect, 0x100_0000]
        }
        None => [page, base, 4, size, state, 4, 0x20000],
    };
    for (i, v) in info.iter().enumerate().take(length as usize / 4) {
        write(to + 4 * i as u32, *v);
    }
    28
}
//= i32 IsBadReadPtr|IsBadWritePtr(ptr, i32) = x_IsBadReadPtr
#[no_mangle]
pub extern "C" fn x_IsBadReadPtr(at: u32, size: u32) -> i32 {
    (size != 0 && (at < 0x10000 || at as u64 + size as u64 > GUEST_END as u64)) as i32
}
//= i32 IsBadCodePtr(ptr)
#[no_mangle]
pub extern "C" fn x_IsBadCodePtr(at: u32) -> i32 {
    (at < 0x10000) as i32
}
//= void GlobalMemoryStatus(ptr)
#[no_mangle]
pub extern "C" fn x_GlobalMemoryStatus(to: u32) {
    for (i, v) in [32, 50, 1 << 29, 1 << 28, 1 << 30, 1 << 29, 1 << 30, 1 << 29u32].iter().enumerate() {
        write(to + 4 * i as u32, *v);
    }
}

// ---- The process -------------------------------------------------------------

//= void ExitProcess(i32)
#[no_mangle]
pub extern "C" fn x_ExitProcess(code: i32) {
    files::flush_all();
    unsafe { host::blw_exit(code) }
}
//= i32 TerminateProcess(i64, i32)
#[no_mangle]
pub extern "C" fn x_TerminateProcess(_process: i64, code: i32) -> i32 {
    x_ExitProcess(code);
    1
}
//= i64 GetCurrentProcess()
#[no_mangle]
pub extern "C" fn x_GetCurrentProcess() -> i64 {
    -1
}
//= i32 GetCurrentProcessId()
#[no_mangle]
pub extern "C" fn x_GetCurrentProcessId() -> i32 {
    1000
}
//= i32 GetLastError()
#[no_mangle]
pub extern "C" fn x_GetLastError() -> i32 {
    last_error() as i32
}
//= void SetLastError(i32)
#[no_mangle]
pub extern "C" fn x_SetLastError(code: u32) {
    set_error(code);
}
//= i32 SetUnhandledExceptionFilter(i32)
#[no_mangle]
pub extern "C" fn x_SetUnhandledExceptionFilter(f: u32) -> i32 {
    std::mem::replace(&mut kernel().unhandled, f) as i32
}
//= i32 UnhandledExceptionFilter(ptr)
#[no_mangle]
pub extern "C" fn x_UnhandledExceptionFilter(_info: u32) -> i32 {
    1
}
//= i32 IsProcessorFeaturePresent(i32)
#[no_mangle]
pub extern "C" fn x_IsProcessorFeaturePresent(feature: u32) -> i32 {
    // MMX, SSE, the time stamp and SSE2.
    matches!(feature, 3 | 6 | 8 | 10) as i32
}
//= ptr GetCommandLineA()
#[no_mangle]
pub extern "C" fn x_GetCommandLineA() -> u32 {
    text(&mut kernel().command_line, format!("\"{FOLDER}\\game.exe\"").as_bytes())
}
//= void GetStartupInfoA(ptr)
#[no_mangle]
pub extern "C" fn x_GetStartupInfoA(to: u32) {
    bytes(to, 68).fill(0);
    write(to, 68u32);
}
//= ptr GetEnvironmentStrings|GetEnvironmentStringsA() = x_GetEnvironmentStrings
#[no_mangle]
pub extern "C" fn x_GetEnvironmentStrings() -> u32 {
    text(&mut kernel().environment, b"")
}
//= ptr GetEnvironmentStringsW()
#[no_mangle]
pub extern "C" fn x_GetEnvironmentStringsW() -> u32 {
    text(&mut kernel().wide_environment, &[0, 0, 0])
}
//= i32 FreeEnvironmentStringsA|FreeEnvironmentStringsW(ptr) = x_FreeEnvironmentStringsA
#[no_mangle]
pub extern "C" fn x_FreeEnvironmentStringsA(_p: u32) -> i32 {
    1
}
//= i32 SetEnvironmentVariableA(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SetEnvironmentVariableA(_name: u32, _value: u32) -> i32 {
    1
}
//= i32 SetStdHandle(i32, i64)
#[no_mangle]
pub extern "C" fn x_SetStdHandle(_which: i32, _to: i64) -> i32 {
    1
}
//= i64 GetStdHandle(i32)
#[no_mangle]
pub extern "C" fn x_GetStdHandle(which: i32) -> i64 {
    which as i64
}
//= i32 SetHandleCount(i32)
#[no_mangle]
pub extern "C" fn x_SetHandleCount(n: i32) -> i32 {
    n
}
//= i32 GetVersionExA(ptr)
#[no_mangle]
pub extern "C" fn x_GetVersionExA(to: u32) -> i32 {
    let size = read::<u32>(to);
    bytes(to + 4, size.saturating_sub(4)).fill(0);
    // Windows XP.
    for (i, v) in [5u32, 1, 2600, 2].iter().enumerate() {
        write(to + 4 + 4 * i as u32, *v);
    }
    1
}
//= void GetSystemInfo(ptr)
#[no_mangle]
pub extern "C" fn x_GetSystemInfo(to: u32) {
    for (i, v) in [0u32, 0x1000, 0x10000, GUEST_END - 1, 1, 1, 586, 0x10000, 6].iter().enumerate() {
        write(to + 4 * i as u32, *v);
    }
}
//= i32 GetComputerNameA(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GetComputerNameA(to: u32, size: u32) -> i32 {
    put_str(to, read(size), b"BROWSER");
    write(size, 7u32);
    1
}
//= i32 GetWindowsDirectoryA(ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetWindowsDirectoryA(to: u32, capacity: u32) -> i32 {
    put_str(to, capacity, b"C:\\Windows");
    10
}
//= i32 GetSystemDirectoryA(ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetSystemDirectoryA(to: u32, capacity: u32) -> i32 {
    put_str(to, capacity, b"C:\\Windows\\System32");
    19
}
//= i32 GetModuleFileNameA(i64, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetModuleFileNameA(module: i64, to: u32, capacity: u32) -> i32 {
    let file = rt::module_file(module as u32).unwrap_or_else(|| "game.exe".into());
    let name = format!("{FOLDER}\\{file}");
    put_str(to, capacity, name.as_bytes());
    cut(name.len() as u32, capacity) as i32
}

/// What a call that copies a name answers when it did not fit.
fn cut(length: u32, capacity: u32) -> u32 {
    if length < capacity {
        return length;
    }
    set_error(122);
    capacity
}

// ---- Modules -----------------------------------------------------------------

/// The libraries of Windows that a program may load: their handles are numbers
/// that are never memory.
/// `dpnhpast` is DirectPlay's, by which programs know a complete DirectX.
const LIBRARIES: [&str; 19] = [
    "kernel32", "user32", "gdi32", "advapi32", "d3d8", "dsound", "dinput8", "winmm", "d3d9", "shell32", "ole32", "ws2_32",
    "ddraw", "dpnhpast", "opengl32", "msacm32", "usp10", "cabinet", "wmvcore",
];
const LIBRARY: u32 = 0x7fff_0000;

fn module(name: u32) -> u32 {
    if name == 0 {
        return rt::core().image_base;
    }
    let name = String::from_utf8_lossy(cstr(name)).to_ascii_lowercase();
    let name = name.rsplit(['\\', '/']).next().unwrap_or("").trim_end_matches(".dll");
    match LIBRARIES.iter().position(|l| *l == name) {
        Some(n) => LIBRARY + n as u32 * 0x100,
        None if rt::module_named(name).is_some() => rt::module_named(name).map_or(0, rt::module_base),
        None => {
            log(&format!("binlift: the program looked for {name}, which there is none of"));
            set_error(126);
            0
        }
    }
}
//= i64 GetModuleHandleA(ptr)
#[no_mangle]
pub extern "C" fn x_GetModuleHandleA(name: u32) -> i64 {
    module(name) as i64
}
//= i64 LoadLibraryA(ptr)
#[no_mangle]
pub extern "C" fn x_LoadLibraryA(name: u32) -> i64 {
    if let Some(i) = rt::module_named(&String::from_utf8_lossy(cstr(name))) {
        return rt::open_module(i) as i64;
    }
    module(name) as i64
}
//= i32 FreeLibrary(i64)
#[no_mangle]
pub extern "C" fn x_FreeLibrary(module: i64) -> i32 {
    rt::close_module(module as u32);
    1
}
//= i32 GetProcAddress(i64, ptr)
#[no_mangle]
pub extern "C" fn x_GetProcAddress(module: i64, name: u32) -> i32 {
    let own = rt::export(module as u32, name);
    let found = if own != 0 { own } else if name < 0x10000 { 0 } else { named(std::str::from_utf8(cstr(name)).unwrap_or("")) };
    if found == 0 {
        set_error(127);
    }
    found as i32
}

// ---- Time --------------------------------------------------------------------

fn now() -> f64 {
    unsafe { host::blw_now() }
}

//= i32 GetTickCount()
//= i32 timeGetTime() = x_GetTickCount
#[no_mangle]
pub extern "C" fn x_GetTickCount() -> i32 {
    now() as u32 as i32
}
//= i32 QueryPerformanceCounter(ptr)
#[no_mangle]
pub extern "C" fn x_QueryPerformanceCounter(to: u32) -> i32 {
    write(to, (now() * 1000.0) as u64);
    1
}
//= i32 QueryPerformanceFrequency(ptr)
#[no_mangle]
pub extern "C" fn x_QueryPerformanceFrequency(to: u32) -> i32 {
    write(to, 1_000_000u64);
    1
}
/// 100 ns since 1601.
fn file_time(seconds: f64) -> u64 {
    ((seconds + 11_644_473_600.0) * 1e7) as u64
}
//= void GetSystemTimeAsFileTime(ptr)
#[no_mangle]
pub extern "C" fn x_GetSystemTimeAsFileTime(to: u32) {
    write(to, file_time(unsafe { host::blw_time() }));
}
/// `SYSTEMTIME` for seconds since 1970.
fn system_time(to: u32, seconds: f64) {
    let (day, second) = ((seconds as i64).div_euclid(86400), (seconds as i64).rem_euclid(86400));
    // Howard Hinnant's days to civil dates.
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + (m <= 2) as i64;
    let milliseconds = (seconds.fract() * 1000.0) as i64;
    let parts = [y, m, (day + 4).rem_euclid(7), d, second / 3600, second / 60 % 60, second % 60, milliseconds];
    for (i, v) in parts.iter().enumerate() {
        write(to + 2 * i as u32, *v as u16);
    }
}
//= i32 FileTimeToSystemTime(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_FileTimeToSystemTime(from: u32, to: u32) -> i32 {
    system_time(to, read::<u64>(from) as f64 / 1e7 - 11_644_473_600.0);
    1
}
//= i32 FileTimeToLocalFileTime(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_FileTimeToLocalFileTime(from: u32, to: u32) -> i32 {
    write(to, read::<i64>(from) + unsafe { host::blw_zone() } as i64 * 600_000_000);
    1
}
//= void GetSystemTime(ptr)
#[no_mangle]
pub extern "C" fn x_GetSystemTime(to: u32) {
    system_time(to, unsafe { host::blw_time() });
}
//= void GetLocalTime(ptr)
#[no_mangle]
pub extern "C" fn x_GetLocalTime(to: u32) {
    system_time(to, unsafe { host::blw_time() + host::blw_zone() as f64 * 60.0 });
}
//= i32 GetTimeZoneInformation(ptr)
#[no_mangle]
pub extern "C" fn x_GetTimeZoneInformation(to: u32) -> i32 {
    bytes(to, 172).fill(0);
    write(to, -unsafe { host::blw_zone() });
    0
}
//= i32 GetTimeFormatA(i32, i32, ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetTimeFormatA(_l: u32, _f: u32, _t: u32, _format: u32, to: u32, capacity: u32) -> i32 {
    put_str(to, capacity, b"00:00:00");
    9
}
//= i32 GetDateFormatA(i32, i32, ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetDateFormatA(_l: u32, _f: u32, _t: u32, _format: u32, to: u32, capacity: u32) -> i32 {
    put_str(to, capacity, b"01/01/2004");
    11
}

// ---- Locale ------------------------------------------------------------------

//= i32 GetACP()
#[no_mangle]
pub extern "C" fn x_GetACP() -> i32 {
    1252
}
//= i32 GetOEMCP()
#[no_mangle]
pub extern "C" fn x_GetOEMCP() -> i32 {
    437
}
//= i32 GetCPInfo(i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetCPInfo(_page: u32, to: u32) -> i32 {
    bytes(to, 20).fill(0);
    write(to, 1u32);
    write(to + 4, b'?');
    1
}
//= i32 GetLocaleInfoA(i32, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetLocaleInfoA(_locale: u32, what: u32, to: u32, capacity: u32) -> i32 {
    let value: &[u8] = match what & 0xffff {
        0x1004 => b"1252",
        0xb => b"437",
        0xe => b".",
        _ => b"",
    };
    put_str(to, capacity, value);
    value.len() as i32 + 1
}
//= i32 GetLocaleInfoW(i32, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetLocaleInfoW(locale: u32, what: u32, to: u32, capacity: u32) -> i32 {
    let narrow = alloc(80);
    let n = x_GetLocaleInfoA(locale, what, narrow, 80);
    if capacity != 0 {
        for i in 0..(n as u32).min(capacity) {
            write(to + 2 * i, read::<u8>(narrow + i) as u16);
        }
    }
    free(narrow);
    n
}
//= i32 GetUserDefaultLCID|GetSystemDefaultLCID() => 1033
//= i32 IsValidLocale(i32, i32)
#[no_mangle]
pub extern "C" fn x_IsValidLocale(locale: u32, _flags: u32) -> i32 {
    (locale == 1033) as i32
}
//= i32 IsValidCodePage(i32)
#[no_mangle]
pub extern "C" fn x_IsValidCodePage(page: u32) -> i32 {
    matches!(page, 437 | 1252 | 65001) as i32
}
//= i32 EnumSystemLocalesA(i32, i32)
#[no_mangle]
pub extern "C" fn x_EnumSystemLocalesA(callback: u32, _flags: u32) -> i32 {
    let name = alloc(16);
    put_str(name, 16, b"00000409");
    call(callback, &[name]);
    free(name);
    1
}

// ---- Thread-local storage ----------------------------------------------------

/// The slots are in the thread block, where compiled code may read them.
fn slot(index: u32) -> u32 {
    current().teb() + 0xe10 + 4 * index
}

//= i32 TlsAlloc()
//= i32 FlsAlloc(i32) = x_FlsAlloc
#[no_mangle]
pub extern "C" fn x_TlsAlloc() -> i32 {
    let tls = &mut kernel().tls;
    let n = tls.iter().position(|used| !used).unwrap_or_else(|| {
        tls.push(false);
        tls.len() - 1
    });
    tls[n] = true;
    n as i32
}
#[no_mangle]
pub extern "C" fn x_FlsAlloc(_callback: u32) -> i32 {
    x_TlsAlloc()
}
//= i32 TlsFree(i32)
//= i32 FlsFree(i32) = x_TlsFree
#[no_mangle]
pub extern "C" fn x_TlsFree(n: u32) -> i32 {
    match kernel().tls.get_mut(n as usize) {
        Some(used) => std::mem::replace(used, false) as i32,
        None => 0,
    }
}
//= i32 TlsGetValue(i32)
//= i32 FlsGetValue(i32) = x_TlsGetValue
#[no_mangle]
pub extern "C" fn x_TlsGetValue(n: u32) -> i32 {
    set_error(0);
    read(slot(n))
}
//= i32 TlsSetValue(i32, i32)
//= i32 FlsSetValue(i32, i32) = x_TlsSetValue
#[no_mangle]
pub extern "C" fn x_TlsSetValue(n: u32, value: u32) -> i32 {
    write(slot(n), value);
    1
}

// ---- Threads and what they wait for --------------------------------------------

//= i32 GetCurrentThreadId()
#[no_mangle]
pub extern "C" fn x_GetCurrentThreadId() -> i32 {
    current().id as i32
}
//= i64 CreateThread(ptr, i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_CreateThread(_sa: u32, stack: u32, start: u32, parameter: u32, flags: u32, id_to: u32) -> i64 {
    let id = spawn(start, parameter, flags & 4 != 0, stack);
    put(id_to, id);
    add(Object::Thread(id))
}
//= void ExitThread(i32)
#[no_mangle]
pub extern "C" fn x_ExitThread(code: u32) {
    exit_thread(code);
}
fn thread_of(handle: i64) -> Option<&'static mut Thread> {
    let id = match kernel().objects.get(&handle) {
        Some(Object::Thread(id)) => *id,
        _ if handle == -2 => current().id,
        _ => return None,
    };
    rt::core().threads.iter_mut().find(|t| t.id == id)
}
//= i32 GetExitCodeThread(i64, ptr)
#[no_mangle]
pub extern "C" fn x_GetExitCodeThread(handle: i64, to: u32) -> i32 {
    let Some(t) = thread_of(handle) else { return 0 };
    write(to, t.code);
    1
}
//= i32 ResumeThread(i64)
#[no_mangle]
pub extern "C" fn x_ResumeThread(handle: i64) -> i32 {
    let Some(t) = thread_of(handle) else { return -1 };
    let was = t.suspended;
    t.suspended = (was - 1).max(0);
    changed();
    was
}
// A thread is only held before it starts.
//= i32 SuspendThread(i64)
#[no_mangle]
pub extern "C" fn x_SuspendThread(_handle: i64) -> i32 {
    log("binlift: SuspendThread of a running thread is not supported");
    -1
}
//= i32 TerminateThread(i64, i32)
#[no_mangle]
pub extern "C" fn x_TerminateThread(handle: i64, code: u32) -> i32 {
    let Some(t) = thread_of(handle) else { return 0 };
    if !t.done {
        t.done = true;
        t.code = code;
        changed();
    }
    1
}
//= i32 SetThreadPriority(i64, i32)
#[no_mangle]
pub extern "C" fn x_SetThreadPriority(_handle: i64, _priority: i32) -> i32 {
    1
}
//= i64 CreateEventA(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_CreateEventA(_sa: u32, manual: i32, set: i32, name: u32) -> i64 {
    object_named(0, name_at(name), Object::Event { set: set != 0, manual: manual != 0 })
}
//= i32 SetEvent(i64)
#[no_mangle]
pub extern "C" fn x_SetEvent(handle: i64) -> i32 {
    set_event(handle, true)
}
//= i32 ResetEvent(i64)
#[no_mangle]
pub extern "C" fn x_ResetEvent(handle: i64) -> i32 {
    set_event(handle, false)
}
pub fn set_event(handle: i64, to: bool) -> i32 {
    match kernel().objects.get_mut(&handle) {
        Some(Object::Event { set, .. }) => {
            *set = to;
            changed();
            1
        }
        _ => 0,
    }
}
//= i64 CreateMutexA(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_CreateMutexA(_sa: u32, owned: i32, name: u32) -> i64 {
    let owner = if owned != 0 { current().id } else { 0 };
    object_named(1, name_at(name), Object::Mutex { owner, count: (owned != 0) as u32 })
}
//= i32 ReleaseMutex(i64)
#[no_mangle]
pub extern "C" fn x_ReleaseMutex(handle: i64) -> i32 {
    let id = current().id;
    match kernel().objects.get_mut(&handle) {
        Some(Object::Mutex { owner, count }) if *owner == id => {
            *count -= 1;
            if *count == 0 {
                *owner = 0;
                changed();
            }
            1
        }
        Some(Object::Mutex { .. }) => {
            set_error(288);
            0
        }
        _ => {
            set_error(6);
            0
        }
    }
}
//= i64 CreateSemaphoreA(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_CreateSemaphoreA(_sa: u32, count: i32, most: i32, name: u32) -> i64 {
    object_named(2, name_at(name), Object::Semaphore { count, most })
}
//= i32 ReleaseSemaphore(i64, i32, ptr)
#[no_mangle]
pub extern "C" fn x_ReleaseSemaphore(handle: i64, by: i32, previous: u32) -> i32 {
    match kernel().objects.get_mut(&handle) {
        Some(Object::Semaphore { count, most }) if by > 0 && *count <= *most - by => {
            put(previous, *count);
            *count += by;
            changed();
            1
        }
        Some(Object::Semaphore { .. }) => {
            set_error(if by > 0 { 298 } else { 87 });
            0
        }
        _ => {
            set_error(6);
            0
        }
    }
}
//= i32 CloseHandle(i64)
#[no_mangle]
pub extern "C" fn x_CloseHandle(handle: i64) -> i32 {
    let k = kernel();
    if let Some(more) = k.copies.get_mut(&handle) {
        *more -= 1;
        if *more == 0 {
            k.copies.remove(&handle);
        }
        return 1;
    }
    k.names.retain(|_, named| *named != handle);
    (files::close(handle) || k.objects.remove(&handle).is_some()) as i32
}

/// Whether a wait for `handle` is over, and if `take`, take what it gives.
fn ready(handle: i64, take: bool) -> bool {
    let id = current().id;
    match kernel().objects.get_mut(&handle) {
        Some(Object::Event { set, manual }) => {
            let was = *set;
            if take && !*manual {
                *set = false;
            }
            was
        }
        Some(Object::Mutex { owner, count }) => {
            let free = *owner == 0 || *owner == id;
            if free && take {
                *owner = id;
                *count += 1;
            }
            free
        }
        Some(Object::Semaphore { count, .. }) => {
            let free = *count > 0;
            if free && take {
                *count -= 1;
            }
            free
        }
        Some(Object::Thread(t)) => {
            let t = *t;
            rt::core().threads.iter().all(|x| x.id != t || x.done)
        }
        Some(Object::Mapping { .. }) | None => true,
    }
}

fn wait_for(handles: &[i64], all: bool, milliseconds: u32) -> i32 {
    let until = (milliseconds != u32::MAX).then(|| now() + milliseconds as f64);
    loop {
        crate::dinput::watch();
        if all {
            if handles.iter().all(|&h| ready(h, false)) {
                handles.iter().for_each(|&h| {
                    ready(h, true);
                });
                return 0;
            }
        } else if let Some(i) = handles.iter().position(|&h| ready(h, true)) {
            return i as i32;
        }
        match until {
            Some(until) if now() >= until => {
                yield_now();
                return 258;
            }
            Some(until) => wait(until - now()),
            None => wait(-1.0),
        }
    }
}
//= i32 WaitForSingleObject(i64, i32)
#[no_mangle]
pub extern "C" fn x_WaitForSingleObject(handle: i64, milliseconds: u32) -> i32 {
    wait_for(&[handle], false, milliseconds)
}
//= i32 WaitForMultipleObjects(i32, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_WaitForMultipleObjects(n: u32, at: u32, all: i32, milliseconds: u32) -> i32 {
    let handles: Vec<i64> = (0..n).map(|i| read::<i32>(at + 4 * i) as i64).collect();
    wait_for(&handles, all != 0, milliseconds)
}
//= void Sleep(i32)
#[no_mangle]
pub extern "C" fn x_Sleep(milliseconds: u32) {
    if milliseconds == 0 {
        return yield_now();
    }
    let until = now() + milliseconds as f64;
    while now() < until {
        wait(until - now());
    }
}

// A critical section keeps its count of entries at 8 and its owner at 12.
//= void InitializeCriticalSection|DeleteCriticalSection(ptr) = x_InitializeCriticalSection
#[no_mangle]
pub extern "C" fn x_InitializeCriticalSection(at: u32) {
    bytes(at, 24).fill(0);
}
//= i32 InitializeCriticalSectionAndSpinCount(ptr, i32)
#[no_mangle]
pub extern "C" fn x_InitializeCriticalSectionAndSpinCount(at: u32, _spins: u32) -> i32 {
    x_InitializeCriticalSection(at);
    1
}
//= void EnterCriticalSection(ptr)
#[no_mangle]
pub extern "C" fn x_EnterCriticalSection(at: u32) {
    let id = current().id;
    while read::<u32>(at + 12) != 0 && read::<u32>(at + 12) != id {
        wait(-1.0);
    }
    write(at + 12, id);
    write(at + 8, read::<u32>(at + 8) + 1);
}
//= void LeaveCriticalSection(ptr)
#[no_mangle]
pub extern "C" fn x_LeaveCriticalSection(at: u32) {
    let count = read::<u32>(at + 8).saturating_sub(1);
    write(at + 8, count);
    if count == 0 {
        write(at + 12, 0u32);
        if rt::core().threads.len() > 1 {
            changed();
        }
    }
}

// Only one thread runs, so these are atomic.
//= i32 InterlockedIncrement(ptr)
#[no_mangle]
pub extern "C" fn x_InterlockedIncrement(at: u32) -> i32 {
    let v = read::<i32>(at).wrapping_add(1);
    write(at, v);
    v
}
//= i32 InterlockedDecrement(ptr)
#[no_mangle]
pub extern "C" fn x_InterlockedDecrement(at: u32) -> i32 {
    let v = read::<i32>(at).wrapping_sub(1);
    write(at, v);
    v
}
//= i32 InterlockedExchange(ptr, i32)
#[no_mangle]
pub extern "C" fn x_InterlockedExchange(at: u32, to: i32) -> i32 {
    let old = read(at);
    write(at, to);
    old
}

// ---- More of the process ------------------------------------------------------

//= i64 GetCurrentThread() => -2
//= i32 GetThreadPriority(i64) => 0
//= i32 SetErrorMode(i32) => 0
//= i32 SetConsoleCtrlHandler(i32, i32) => 1
//= i32 timeBeginPeriod|timeEndPeriod(i32) => 0
//= i32 timeGetDevCaps(ptr, i32)
#[no_mangle]
pub extern "C" fn x_timeGetDevCaps(to: u32, _size: u32) -> i32 {
    write(to, 1u32);
    write(to + 4, 1_000_000u32);
    0
}
// Windows XP.
//= i32 GetVersion() => 170393861
//= i32 GetEnvironmentVariableA(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetEnvironmentVariableA(_name: u32, _to: u32, _capacity: u32) -> i32 {
    set_error(203);
    0
}
//= i32 WaitForSingleObjectEx(i64, i32, i32)
#[no_mangle]
pub extern "C" fn x_WaitForSingleObjectEx(handle: i64, milliseconds: u32, _alertable: i32) -> i32 {
    x_WaitForSingleObject(handle, milliseconds)
}
//= void OutputDebugStringA(ptr)
#[no_mangle]
pub extern "C" fn x_OutputDebugStringA(text: u32) {
    log(String::from_utf8_lossy(cstr(text)).trim_end());
}
//= void FatalAppExitA(i32, ptr)
#[no_mangle]
pub extern "C" fn x_FatalAppExitA(_action: u32, text: u32) {
    die(&String::from_utf8_lossy(cstr(text)));
}
// The memory of these never moves, so that a handle is the address.
//= ptr LocalAlloc|GlobalAlloc(i32, i32) = x_LocalAlloc
#[no_mangle]
pub extern "C" fn x_LocalAlloc(flags: u32, size: u32) -> u32 {
    x_HeapAlloc(0, if flags & 0x40 != 0 { 8 } else { 0 }, size)
}
//= ptr LocalReAlloc|GlobalReAlloc(ptr, i32, i32) = x_LocalReAlloc
#[no_mangle]
pub extern "C" fn x_LocalReAlloc(p: u32, size: u32, flags: u32) -> u32 {
    x_HeapReAlloc(0, if flags & 0x40 != 0 { 8 } else { 0 }, p, size)
}
// Handles of memory are the memory.
//= ptr LocalLock|GlobalLock|GlobalHandle(ptr) = x_GlobalLock
#[no_mangle]
pub extern "C" fn x_GlobalLock(p: u32) -> u32 {
    p
}
//= i32 LocalUnlock|GlobalUnlock(ptr) => 1
//= i32 GlobalSize(ptr)
#[no_mangle]
pub extern "C" fn x_GlobalSize(p: u32) -> i32 {
    memory().size(p) as i32
}
//= ptr LocalFree|GlobalFree(ptr) = x_LocalFree
#[no_mangle]
pub extern "C" fn x_LocalFree(p: u32) -> u32 {
    memory().free(p);
    0
}

// ---- Files as memory ----------------------------------------------------------

//= i64 CreateFileMappingA(i64, ptr, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_CreateFileMappingA(file: i64, _sa: u32, _protection: u32, _high: u32, low: u32, _name: u32) -> i64 {
    if file == -1 {
        let memory = rt::memory().pages(0, low);
        if memory == 0 {
            set_error(8);
            return 0;
        }
        return add(Object::Mapping { file: None, memory, size: low });
    }
    let Some(file) = files::of(file) else {
        set_error(6);
        return 0;
    };
    let size = if low == 0 { file.length() as u32 } else { low };
    if size == 0 {
        set_error(1006);
        return 0;
    }
    add(Object::Mapping { file: Some(file), memory: 0, size })
}
// What is written to a view of a file is not written to the file.
//= ptr MapViewOfFile(i64, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_MapViewOfFile(handle: i64, access: u32, _high: u32, low: u32, length: u32) -> u32 {
    let Some(Object::Mapping { file, memory, size }) = kernel().objects.get(&handle) else {
        set_error(6);
        return 0;
    };
    if low > *size {
        set_error(87);
        return 0;
    }
    let Some(file) = file else { return memory + low };
    if access & 2 != 0 && access != 0xf_001f {
        log("binlift: what the program writes to a file through memory is not kept");
    }
    let length = if length == 0 { size - low } else { length };
    let at = rt::memory().pages(0, length);
    if at == 0 {
        set_error(8);
        return 0;
    }
    file.read_at(low as u64, bytes(at, length));
    at
}
//= i32 UnmapViewOfFile(ptr)
#[no_mangle]
pub extern "C" fn x_UnmapViewOfFile(at: u32) -> i32 {
    let shared = kernel().objects.values().any(|o| match o {
        Object::Mapping { memory, size, .. } => *memory != 0 && at.wrapping_sub(*memory) < *size,
        _ => false,
    });
    if !shared {
        memory().release(at);
    }
    1
}

// ---- Resources ----------------------------------------------------------------

/// A resource's name: a number, or text in capitals.
enum Name {
    Number(u32),
    Text(Vec<u16>),
}

fn name_of(at: u32, wide: bool) -> Name {
    if at < 0x10000 {
        return Name::Number(at);
    }
    let text: Vec<u16> = if wide {
        (0..).map(|i| read::<u16>(at + 2 * i)).take_while(|c| *c != 0).collect()
    } else {
        cstr(at).iter().map(|c| *c as u16).collect()
    };
    let text = String::from_utf16_lossy(&text).to_ascii_uppercase();
    match text.strip_prefix('#').and_then(|n| n.parse().ok()) {
        Some(n) => Name::Number(n),
        None => Name::Text(text.encode_utf16().collect()),
    }
}

fn base_of(module: u32) -> u32 {
    if module == 0 {
        rt::core().image_base
    } else {
        module
    }
}

/// The entry of a resource: where it is and its size.
fn resource(module: u32, name: Name, kind: Name) -> Option<u32> {
    let base = base_of(module);
    let own = resource_in(base, &name, &kind);
    if own.is_none() && base == rt::core().image_base && mui() != 0 {
        return resource_in(mui(), &name, &kind);
    }
    own
}

/// The program's resources of its language, which Windows keeps in a file of
/// their own: `<program>.exe.mui`, laid out in memory, or 0. What its entries
/// say of where the data is counts from the program's start, as `LoadResource`
/// expects.
fn mui() -> u32 {
    let at = global!(MUI: Option<u32> = None);
    *at.get_or_insert_with(|| load_mui().unwrap_or(0))
}

fn load_mui() -> Option<u32> {
    let name = crate::files::names().into_iter().find(|n| n.ends_with(".exe.mui"))?;
    let path = alloc(name.len() as u32 + 1);
    put_str(path, name.len() as u32 + 1, name.as_bytes());
    let file = crate::files::x_CreateFileA(path, 0x8000_0000, 1, 0, 3, 0, 0);
    free(path);
    let length = u32::try_from(crate::files::x_GetFileSize(file, 0)).ok()?;
    let (all, done) = (alloc(length), alloc(4));
    crate::files::x_ReadFile(file, all, length, done, 0);
    free(done);
    x_CloseHandle(file);
    let header = all + read::<u32>(all + 0x3c);
    let (sections, optional) = (read::<u16>(header + 6) as u32, read::<u16>(header + 20) as u32);
    let image = alloc(read(header + 24 + 56));
    let headers: u32 = read(header + 24 + 60);
    bytes(image, headers).copy_from_slice(bytes(all, headers));
    for i in 0..sections {
        let s = header + 24 + optional + 40 * i;
        let (rva, raw, from): (u32, u32, u32) = (read(s + 12), read(s + 16), read(s + 20));
        bytes(image + rva, raw).copy_from_slice(bytes(all + from, raw));
    }
    free(all);
    let root = image + read::<u32>(image + read::<u32>(image + 0x3c) + 24 + 96 + 16);
    let by = image.wrapping_sub(rt::core().image_base);
    // Types, names and languages; an entry without the top bit is data.
    let mut folders = vec![root];
    while let Some(folder) = folders.pop() {
        let count = read::<u16>(folder + 12) as u32 + read::<u16>(folder + 14) as u32;
        for i in 0..count {
            let to: u32 = read(folder + 16 + 8 * i + 4);
            if to >> 31 != 0 {
                folders.push(root + (to & 0x7fff_ffff));
            } else {
                write(root + to, read::<u32>(root + to).wrapping_add(by));
            }
        }
    }
    Some(image)
}

fn resource_in(base: u32, name: &Name, kind: &Name) -> Option<u32> {
    let directory = read::<u32>(base + read::<u32>(base + 0x3c) + 24 + 96 + 16);
    if directory == 0 {
        return None;
    }
    let root = base + directory;
    let inside = |at: u32, wanted: Option<&Name>| {
        let count = read::<u16>(at + 12) as u32 + read::<u16>(at + 14) as u32;
        (0..count).map(|i| at + 16 + 8 * i).find_map(|entry| {
            let (id, to) = (read::<u32>(entry), read::<u32>(entry + 4));
            let is = match wanted {
                None => true,
                Some(Name::Number(n)) => id == *n,
                Some(Name::Text(text)) => {
                    let own = root + (id & 0x7fff_ffff);
                    id >> 31 != 0
                        && read::<u16>(own) as usize == text.len()
                        && text.iter().enumerate().all(|(i, c)| read::<u16>(own + 2 + 2 * i as u32) == *c)
                }
            };
            is.then_some(root + (to & 0x7fff_ffff))
        })
    };
    // Of its languages, the first.
    inside(inside(inside(root, Some(kind))?, Some(name))?, None)
}
fn find_resource(module: u32, name: u32, kind: u32, wide: bool) -> u32 {
    resource(module, name_of(name, wide), name_of(kind, wide)).unwrap_or_else(|| {
        set_error(1814);
        0
    })
}
//= ptr FindResourceA(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_FindResourceA(module: u32, name: u32, kind: u32) -> u32 {
    find_resource(module, name, kind, false)
}
//= ptr FindResourceW(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_FindResourceW(module: u32, name: u32, kind: u32) -> u32 {
    find_resource(module, name, kind, true)
}
//= ptr LoadResource(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_LoadResource(module: u32, entry: u32) -> u32 {
    if entry == 0 {
        return 0;
    }
    base_of(module).wrapping_add(read::<u32>(entry))
}
//= ptr LockResource(ptr)
#[no_mangle]
pub extern "C" fn x_LockResource(at: u32) -> u32 {
    at
}
//= i32 SizeofResource(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SizeofResource(_module: u32, entry: u32) -> i32 {
    if entry == 0 {
        0
    } else {
        read(entry + 4)
    }
}

// ---- What is asked for but not there ---------------------------------------------

//= i32 DisableThreadLibraryCalls(i64) => 1
//= i32 SetThreadExecutionState(i32) => -2147483648
//= i32 SetEnvironmentVariableW(ptr, ptr) => 1
// There are no other processes, and no lists of them.
/// There is no process but this one.
//= i64 OpenProcess(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_OpenProcess(_access: u32, _inherit: u32, process: u32) -> i64 {
    if process as i32 == x_GetCurrentProcessId() {
        return x_GetCurrentProcess();
    }
    set_error(87);
    0
}

/// What is left of a snapshot: the modules, and whether the process was told.
struct Snapshot {
    modules: std::collections::VecDeque<(String, u32, u32)>,
    process: bool,
}
const SNAPSHOT: u32 = 0x7ffe_0000;
fn snapshots() -> &'static mut std::collections::BTreeMap<u32, Snapshot> {
    global!(SNAPSHOTS: std::collections::BTreeMap<u32, Snapshot> = Default::default())
}
//= i64 CreateToolhelp32Snapshot(i32, i32)
#[no_mangle]
pub extern "C" fn x_CreateToolhelp32Snapshot(_what: u32, _process: u32) -> i64 {
    let id = SNAPSHOT + 4 * (1 + snapshots().keys().last().map_or(0, |k| (k - SNAPSHOT) / 4));
    snapshots().insert(id, Snapshot { modules: rt::module_list().into(), process: true });
    id as i64
}
fn next_module(snapshot: i64, to: u32) -> i32 {
    let next = snapshots().get_mut(&(snapshot as u32)).and_then(|s| s.modules.pop_front());
    let Some((name, base, size)) = next else {
        // `ERROR_NO_MORE_FILES`.
        set_error(18);
        return 0;
    };
    // `MODULEENTRY32`.
    bytes(to + 4, 544).fill(0);
    for (at, v) in [(4, 1), (8, x_GetCurrentProcessId() as u32), (12, 1), (16, 1), (20, base), (24, size), (28, base)] {
        write(to + at, v);
    }
    put_str(to + 32, 256, name.as_bytes());
    put_str(to + 288, 260, format!("{FOLDER}\\{name}").as_bytes());
    1
}
//= i32 Module32First(i64, ptr)
//= i32 Module32Next(i64, ptr) = x_Module32First
#[no_mangle]
pub extern "C" fn x_Module32First(snapshot: i64, to: u32) -> i32 {
    next_module(snapshot, to)
}
//= i32 Process32First(i64, ptr)
//= i32 Process32Next(i64, ptr) = x_Process32First
#[no_mangle]
pub extern "C" fn x_Process32First(snapshot: i64, to: u32) -> i32 {
    let Some(s) = snapshots().get_mut(&(snapshot as u32)).filter(|s| s.process) else {
        set_error(18);
        return 0;
    };
    s.process = false;
    let name = s.modules.front().map_or_else(|| "game.exe".into(), |m| m.0.clone());
    // `PROCESSENTRY32`.
    bytes(to + 4, 292).fill(0);
    write(to + 8, x_GetCurrentProcessId() as u32);
    write(to + 20, 1u32);
    put_str(to + 36, 260, name.as_bytes());
    1
}
//= i32 CreateProcessA(ptr, ptr, ptr, ptr, i32, i32, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_CreateProcessA(
    file: u32,
    line: u32,
    _pa: u32,
    _ta: u32,
    _inherit: i32,
    _flags: u32,
    _environment: u32,
    _folder: u32,
    _startup: u32,
    _information: u32,
) -> i32 {
    let what = if line != 0 { line } else { file };
    log(&format!("binlift: the program wanted to start {}", String::from_utf8_lossy(cstr(what))));
    set_error(2);
    0
}
//= i32 DuplicateHandle(i64, i64, i64, ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_DuplicateHandle(
    _from: i64,
    handle: i64,
    _to: i64,
    out: u32,
    _access: u32,
    _inherit: i32,
    options: u32,
) -> i32 {
    // This thread's own handle becomes one that others can use.
    let copy = match handle {
        -2 => add(Object::Thread(current().id)),
        h => {
            // The same handle, which has to be closed once more, unless the
            // source is to be closed with this.
            if options & 1 == 0 && h > 0 {
                *kernel().copies.entry(h).or_default() += 1;
            }
            h
        }
    };
    put(out, copy as u32);
    1
}
//= i32 MulDiv(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_MulDiv(a: i32, b: i32, c: i32) -> i32 {
    if c == 0 {
        return -1;
    }
    let (n, d) = (a as i64 * b as i64, c as i64);
    let half = if (n < 0) == (d < 0) { d / 2 } else { -d / 2 };
    i32::try_from((n + half) / d).unwrap_or(-1)
}
//= i32 GetProfileStringA(ptr, ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetProfileStringA(_section: u32, _key: u32, default: u32, to: u32, capacity: u32) -> i32 {
    let text = if default == 0 { &[][..] } else { cstr(default) };
    put_str(to, capacity, text);
    text.len().min(capacity.saturating_sub(1) as usize) as i32
}
//= i32 FormatMessageA(i32, ptr, i32, i32, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_FormatMessageA(
    flags: u32,
    source: u32,
    code: u32,
    _language: u32,
    to: u32,
    capacity: u32,
    _arguments: u32,
) -> i32 {
    let text = if flags & 0x400 != 0 { cstr(source).to_vec() } else { format!("Error {code}.\r\n").into_bytes() };
    if flags & 0x100 != 0 {
        let at = alloc(text.len() as u32 + 1);
        put_str(at, text.len() as u32 + 1, &text);
        write(to, at);
    } else {
        put_str(to, capacity, &text);
    }
    text.len() as i32
}

// ---- What the C library of Visual C++ starts with ----------------------------

//= i32 IsDebuggerPresent() => 0
//= i32 GetConsoleMode(i64, ptr) => 0
//= i32 GetConsoleOutputCP() => 65001
//= ptr EncodePointer|DecodePointer(ptr) = x_same_pointer
#[no_mangle]
pub extern "C" fn x_same_pointer(p: u32) -> u32 {
    p
}

//= void InitializeSListHead(ptr)
#[no_mangle]
pub extern "C" fn x_InitializeSListHead(at: u32) {
    bytes(at, 8).fill(0);
}

//= i32 InitializeCriticalSectionEx(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_InitializeCriticalSectionEx(at: u32, spins: u32, _flags: u32) -> i32 {
    x_InitializeCriticalSectionAndSpinCount(at, spins)
}

//= void GetStartupInfoW(ptr) = x_GetStartupInfoA
//= i64 GetModuleHandleW(wstr) = x_GetModuleHandleA
//= i64 LoadLibraryExW(wstr, i64, i32)
#[no_mangle]
pub extern "C" fn x_LoadLibraryExW(name: u32, _file: i64, _flags: u32) -> i64 {
    x_LoadLibraryA(name)
}

//= i32 GetModuleHandleExW(i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GetModuleHandleExW(flags: u32, name: u32, to: u32) -> i32 {
    // 4 asks for the module that an address is in: only the program's own is known.
    let found = if flags & 4 != 0 {
        rt::core().image_base
    } else {
        module(crate::core::narrow(name))
    };
    write(to, found);
    (found != 0) as i32
}

/// Write `text` as UTF-16, with its end, if `capacity` characters take it.
fn put_wide(to: u32, capacity: u32, text: &str) -> u32 {
    let wide: Vec<u16> = text.encode_utf16().collect();
    if capacity > 0 {
        let n = wide.len().min(capacity as usize - 1);
        for (i, c) in wide[..n].iter().chain(&[0]).enumerate() {
            write(to + 2 * i as u32, *c);
        }
    }
    wide.len() as u32
}

//= i32 GetModuleFileNameW(i64, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetModuleFileNameW(module: i64, to: u32, capacity: u32) -> i32 {
    let file = rt::module_file(module as u32).unwrap_or_else(|| "game.exe".into());
    let length = put_wide(to, capacity, &format!("{FOLDER}\\{file}"));
    cut(length, capacity) as i32
}

//= ptr GetCommandLineW()
#[no_mangle]
pub extern "C" fn x_GetCommandLineW() -> u32 {
    let line = format!("\"{FOLDER}\\game.exe\"");
    let at = alloc(2 * (line.len() as u32 + 1));
    put_wide(at, line.len() as u32 + 1, &line);
    at
}

//= i32 WriteConsoleW(i64, ptr, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_WriteConsoleW(_handle: i64, from: u32, count: u32, done: u32, _reserved: u32) -> i32 {
    let text: Vec<u16> = (0..count).map(|i| read(from + 2 * i)).collect();
    log(String::from_utf16_lossy(&text).trim_end());
    put(done, count);
    1
}

// ---- Wide text and COM's strings, as Delphi programs use them ----------------

//= i32 GetSystemDefaultUILanguage|GetUserDefaultUILanguage() => 1033
//= i32 GetThreadLocale() => 1033
//= i32 EnumCalendarInfoW(i32, i32, i32, i32) => 1
//= i64 CreateEventW(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_CreateEventW(_sa: u32, manual: i32, set: i32, name: u32) -> i64 {
    let units: Vec<u16> = (0..).map_while(|i| (name != 0).then(|| read::<u16>(name + 2 * i)).filter(|&c| c != 0)).collect();
    object_named(0, String::from_utf16_lossy(&units), Object::Event { set: set != 0, manual: manual != 0 })
}
//= i32 GetVersionExW(ptr) = x_GetVersionExA
//= i32 GetDiskFreeSpaceW(ptr, ptr, ptr, ptr, ptr) = x_GetDiskFreeSpaceA

//= i32 lstrlenW(ptr)
#[no_mangle]
pub extern "C" fn x_lstrlenW(s: u32) -> i32 {
    if s == 0 {
        return 0;
    }
    (0..).take_while(|i| read::<u16>(s + 2 * i) != 0).count() as i32
}

//= ptr lstrcpynW(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_lstrcpynW(to: u32, from: u32, room: i32) -> u32 {
    if room > 0 {
        let n = (x_lstrlenW(from) as u32).min(room as u32 - 1);
        for i in 0..n {
            write(to + 2 * i, read::<u16>(from + 2 * i));
        }
        write(to + 2 * n, 0u16);
    }
    to
}

//= ptr CharNextW(ptr)
#[no_mangle]
pub extern "C" fn x_CharNextW(s: u32) -> u32 {
    if read::<u16>(s) == 0 {
        s
    } else {
        s + 2
    }
}

//= i32 CharUpperBuffW(ptr, i32)
#[no_mangle]
pub extern "C" fn x_CharUpperBuffW(s: u32, count: u32) -> i32 {
    for i in 0..count {
        let c = read::<u16>(s + 2 * i);
        if let Some(upper) = char::from_u32(c as u32).and_then(|c| c.to_uppercase().next()) {
            if let Ok(upper) = u16::try_from(upper as u32) {
                write(s + 2 * i, upper);
            }
        }
    }
    count as i32
}

//= i32 InterlockedCompareExchange(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_InterlockedCompareExchange(at: u32, to: i32, expected: i32) -> i32 {
    let old: i32 = read(at);
    if old == expected {
        write(at, to);
    }
    old
}

//= i32 SignalObjectAndWait(i64, i64, i32, i32)
#[no_mangle]
pub extern "C" fn x_SignalObjectAndWait(signal: i64, wait: i64, milliseconds: u32, _alertable: i32) -> i32 {
    if x_SetEvent(signal) == 0 {
        x_ReleaseMutex(signal);
    }
    x_WaitForSingleObject(wait, milliseconds)
}

//= i32 CreateProcessW(ptr, ptr, ptr, ptr, i32, i32, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_CreateProcessW(
    file: u32, line: u32, pa: u32, ta: u32, inherit: i32, flags: u32, environment: u32, folder: u32, startup: u32, information: u32,
) -> i32 {
    let narrow = crate::core::narrow(if line != 0 { line } else { file });
    let done = x_CreateProcessA(narrow, 0, pa, ta, inherit, flags, environment, folder, startup, information);
    free(narrow);
    done
}

//= i32 LoadStringW(i64, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_LoadStringW(module: i64, id: u32, to: u32, room: i32) -> i32 {
    // Strings are kept in sixteens, each after its length.
    let entry = find_resource(module as u32, (id >> 4) + 1, 6, true);
    let (mut at, mut length) = (0, 0);
    if entry != 0 {
        at = x_LoadResource(module as u32, entry);
        for _ in 0..id & 15 {
            at += 2 + 2 * read::<u16>(at) as u32;
        }
        length = read::<u16>(at) as u32;
        at += 2;
    }
    if room > 0 {
        let n = length.min(room as u32 - 1);
        for i in 0..n {
            write(to + 2 * i, read::<u16>(at + 2 * i));
        }
        write(to + 2 * n, 0u16);
        n as i32
    } else {
        0
    }
}

// A `BSTR` has its length in bytes before it, and an end after it.
fn bstr(from: u32, length: u32) -> u32 {
    let at = alloc(4 + 2 * length + 2);
    write(at, 2 * length);
    if from != 0 {
        for i in 0..length {
            write(at + 4 + 2 * i, read::<u16>(from + 2 * i));
        }
    }
    at + 4
}

//= ptr SysAllocStringLen#4(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SysAllocStringLen(from: u32, length: u32) -> u32 {
    bstr(from, length)
}

//= i32 SysReAllocStringLen#5(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SysReAllocStringLen(string: u32, from: u32, length: u32) -> i32 {
    let new = bstr(from, length);
    x_SysFreeString(read(string));
    write(string, new);
    1
}

//= void SysFreeString#6(ptr)
#[no_mangle]
pub extern "C" fn x_SysFreeString(string: u32) {
    if string != 0 {
        free(string - 4);
    }
}

//= void OutputDebugStringW(wstr) = x_OutputDebugStringA
//= i32 GetConsoleCP() => 65001
//= i32 ReadConsoleW(i64, ptr, i32, ptr, ptr) => 0

//= i32 SystemTimeToTzSpecificLocalTime(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SystemTimeToTzSpecificLocalTime(_zone: u32, from: u32, to: u32) -> i32 {
    let part = |i: u32| read::<u16>(from + 2 * i) as i64;
    let (mut y, m, d) = (part(0), part(1), part(3));
    // Howard Hinnant's civil dates to days.
    y -= (m <= 2) as i64;
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    let seconds = days * 86400 + part(4) * 3600 + part(5) * 60 + part(6);
    let zone = unsafe { host::blw_zone() } as i64 * 60;
    system_time(to, (seconds + zone) as f64 + part(7) as f64 / 1000.0);
    1
}

//= i32 GetTimeFormatW(i32, i32, ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetTimeFormatW(_l: u32, _f: u32, _t: u32, _format: u32, to: u32, capacity: u32) -> i32 {
    put_wide(to, capacity, "00:00:00") as i32 + 1
}

//= i32 GetDateFormatW(i32, i32, ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetDateFormatW(_l: u32, _f: u32, _t: u32, _format: u32, to: u32, capacity: u32) -> i32 {
    put_wide(to, capacity, "01/01/2004") as i32 + 1
}

//= i32 EnumSystemLocalesW(i32, i32)
#[no_mangle]
pub extern "C" fn x_EnumSystemLocalesW(callback: u32, _flags: u32) -> i32 {
    let name = alloc(32);
    put_wide(name, 16, "00000409");
    call(callback, &[name]);
    free(name);
    1
}