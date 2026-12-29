//! kernel32: memory, the process and its surroundings, time and threads.

use crate::core::{self as rt, global, *};
use crate::files::{self, FOLDER};
use crate::host::{self, log};
use std::collections::BTreeMap;

#[derive(Default)]
struct Kernel {
    /// Events, mutexes, semaphores and threads, by handle.
    objects: BTreeMap<i64, Object>,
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
pub extern "C" fn x_VirtualAlloc(at: u32, size: u32, _kind: u32, _protection: u32) -> u32 {
    // Committing what was reserved gives the same address back.
    if at != 0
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
pub extern "C" fn x_VirtualFree(at: u32, _size: u32, kind: u32) -> i32 {
    // Decommitting keeps the region.
    (kind & 0x8000 == 0 || memory().release(at)) as i32
}
//= i32 VirtualProtect(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_VirtualProtect(_at: u32, _size: u32, _new: u32, old: u32) -> i32 {
    put(old, 4u32);
    1
}
//= i32 VirtualQuery(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_VirtualQuery(at: u32, to: u32, length: u32) -> i32 {
    let page = at & !0xfff;
    let (base, size, state) = match memory().region(at) {
        Some((base, size)) => (base, base + size - page, 0x1000u32),
        None => (0, 0x10000, 0x10000),
    };
    let info = [page, base, 4, size, state, 4, 0x20000];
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
// Exceptions are not thrown through lifted code.
//= void RaiseException(i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_RaiseException(code: u32, _flags: u32, _n: u32, _arguments: u32) {
    die(&format!("binlift: the program raised the exception {code:#x}, which is not supported"));
}
//= void RtlUnwind(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_RtlUnwind(_frame: u32, _to: u32, _record: u32, _value: u32) {
    die("binlift: the program unwound its stack for an exception, which is not supported");
}
//= i32 IsProcessorFeaturePresent(i32)
#[no_mangle]
pub extern "C" fn x_IsProcessorFeaturePresent(_feature: u32) -> i32 {
    0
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
pub extern "C" fn x_GetModuleFileNameA(_module: i64, to: u32, capacity: u32) -> i32 {
    let name = format!("{FOLDER}\\game.exe");
    put_str(to, capacity, name.as_bytes());
    name.len() as i32
}

// ---- Modules -----------------------------------------------------------------

/// The libraries of Windows that a program may load: their handles are numbers
/// that are never memory.
const LIBRARIES: [&str; 8] = ["kernel32", "user32", "gdi32", "advapi32", "d3d8", "dsound", "dinput8", "winmm"];
const LIBRARY: u32 = 0x7fff_0000;

fn module(name: u32) -> u32 {
    if name == 0 {
        return rt::core().image_base;
    }
    let name = String::from_utf8_lossy(cstr(name)).to_ascii_lowercase();
    let name = name.rsplit(['\\', '/']).next().unwrap_or("").trim_end_matches(".dll");
    match LIBRARIES.iter().position(|l| *l == name) {
        Some(n) => LIBRARY + n as u32 * 0x100,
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
    module(name) as i64
}
//= i32 FreeLibrary(i64)
#[no_mangle]
pub extern "C" fn x_FreeLibrary(_module: i64) -> i32 {
    1
}
//= i32 GetProcAddress(i64, ptr)
#[no_mangle]
pub extern "C" fn x_GetProcAddress(_module: i64, name: u32) -> i32 {
    let found = if name < 0x10000 { 0 } else { named(std::str::from_utf8(cstr(name)).unwrap_or("")) };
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
pub extern "C" fn x_CreateThread(_sa: u32, _stack: u32, start: u32, parameter: u32, flags: u32, id_to: u32) -> i64 {
    let id = spawn(start, parameter, flags & 4 != 0);
    put(id_to, id);
    add(Object::Thread(id))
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
pub extern "C" fn x_CreateEventA(_sa: u32, manual: i32, set: i32, _name: u32) -> i64 {
    add(Object::Event { set: set != 0, manual: manual != 0 })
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
pub extern "C" fn x_CreateMutexA(_sa: u32, owned: i32, _name: u32) -> i64 {
    let owner = if owned != 0 { current().id } else { 0 };
    add(Object::Mutex { owner, count: (owned != 0) as u32 })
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
        _ => 0,
    }
}
//= i64 CreateSemaphoreA(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_CreateSemaphoreA(_sa: u32, count: i32, most: i32, _name: u32) -> i64 {
    add(Object::Semaphore { count, most })
}
//= i32 ReleaseSemaphore(i64, i32, ptr)
#[no_mangle]
pub extern "C" fn x_ReleaseSemaphore(handle: i64, by: i32, previous: u32) -> i32 {
    match kernel().objects.get_mut(&handle) {
        Some(Object::Semaphore { count, most }) if *count + by <= *most => {
            put(previous, *count);
            *count += by;
            changed();
            1
        }
        _ => 0,
    }
}
//= i32 CloseHandle(i64)
#[no_mangle]
pub extern "C" fn x_CloseHandle(handle: i64) -> i32 {
    (files::close(handle) || kernel().objects.remove(&handle).is_some()) as i32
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
        None => true,
    }
}

fn wait_for(handles: &[i64], all: bool, milliseconds: u32) -> i32 {
    let until = (milliseconds != u32::MAX).then(|| now() + milliseconds as f64);
    loop {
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
