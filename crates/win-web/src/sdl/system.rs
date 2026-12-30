//! What SDL says of the system, its log, hints and assertions, libraries and
//! folders, and haptics, which there are none of.

use super::{constant, copy, fail};
use crate::core::{global, *};
use std::collections::BTreeMap;

#[derive(Default)]
struct System {
    hints: BTreeMap<Vec<u8>, u32>,
    watchers: Vec<(Vec<u8>, u32, u32)>,
    priorities: BTreeMap<i32, i32>,
    output: (u32, u32),
    handler: (u32, u32),
}

fn system() -> &'static mut System {
    global!(SYSTEM: System = System::default())
}

// ---- The machine -------------------------------------------------------------

//= ptr SDL_GetPlatform()
#[no_mangle]
pub extern "C" fn x_SDL_GetPlatform() -> u32 {
    constant("Windows")
}
//= void SDL_GetVersion(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetVersion(to: u32) {
    put(to, [2u8, 0, 10]);
}
//= ptr SDL_GetRevision()
#[no_mangle]
pub extern "C" fn x_SDL_GetRevision() -> u32 {
    constant("binlift")
}
//= i32 SDL_GetRevisionNumber() => 0

//= i32 SDL_GetCPUCount() => 1
//= i32 SDL_GetCPUCacheLineSize() => 64
//= i32 SDL_GetSystemRAM() => 2048
//= i32 SDL_HasRDTSC() => 1
//= i32 SDL_HasMMX() => 1
//= i32 SDL_HasSSE() => 1
//= i32 SDL_HasSSE2() => 1
//= i32 SDL_HasSSE3() => 0
//= i32 SDL_HasSSE41() => 0
//= i32 SDL_HasSSE42() => 0
//= i32 SDL_HasAVX() => 0
//= i32 SDL_HasAVX2() => 0
//= i32 SDL_HasAVX512F() => 0
//= i32 SDL_Has3DNow() => 0
//= i32 SDL_HasAltiVec() => 0
//= i32 SDL_HasNEON() => 0

//= i32 SDL_GetPowerInfo(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetPowerInfo(seconds: u32, percent: u32) -> i32 {
    put(seconds, -1i32);
    put(percent, -1i32);
    0
}

// ---- The log -----------------------------------------------------------------

fn say(format: u32, arguments: u32) {
    let text = crate::text::format(cstr(format), arguments);
    crate::host::log(&String::from_utf8_lossy(&text));
}

fn write_log(category: i32, priority: i32, format: u32, arguments: u32) {
    if priority < x_SDL_LogGetPriority(category) {
        return;
    }
    let (function, data) = system().output;
    if function == 0 {
        say(format, arguments);
        return;
    }
    let text = copy(&crate::text::format(cstr(format), arguments));
    call(function, &[data, category as u32, priority as u32, text]);
    free(text);
}

//= void SDL_Log(ptr, va)
#[no_mangle]
pub extern "C" fn x_SDL_Log(format: u32, arguments: u32) {
    write_log(0, 3, format, arguments);
}
//= void SDL_LogMessage(i32, i32, ptr, va)
#[no_mangle]
pub extern "C" fn x_SDL_LogMessage(category: i32, priority: i32, format: u32, arguments: u32) {
    write_log(category, priority, format, arguments);
}
// A `va_list` is where the arguments are.
//= void SDL_LogMessageV(i32, i32, ptr, ptr) = x_SDL_LogMessage

macro_rules! levels {
    ($($host:ident $priority:literal;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $host(category: i32, format: u32, arguments: u32) {
            write_log(category, $priority, format, arguments);
        }
    )*};
}
//= void SDL_LogVerbose(i32, ptr, va)
//= void SDL_LogDebug(i32, ptr, va)
//= void SDL_LogInfo(i32, ptr, va)
//= void SDL_LogWarn(i32, ptr, va)
//= void SDL_LogError(i32, ptr, va)
//= void SDL_LogCritical(i32, ptr, va)
levels! {
    x_SDL_LogVerbose 1;
    x_SDL_LogDebug 2;
    x_SDL_LogInfo 3;
    x_SDL_LogWarn 4;
    x_SDL_LogError 5;
    x_SDL_LogCritical 6;
}

//= void SDL_LogSetPriority(i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_LogSetPriority(category: i32, priority: i32) {
    system().priorities.insert(category, priority);
}
//= void SDL_LogSetAllPriority(i32)
#[no_mangle]
pub extern "C" fn x_SDL_LogSetAllPriority(priority: i32) {
    system().priorities.clear();
    system().priorities.insert(-1, priority);
}
//= i32 SDL_LogGetPriority(i32)
#[no_mangle]
pub extern "C" fn x_SDL_LogGetPriority(category: i32) -> i32 {
    let p = &system().priorities;
    // The application's own says more than the others.
    let usual = if category == 0 { 3 } else { 6 };
    p.get(&category).or_else(|| p.get(&-1)).copied().unwrap_or(usual)
}
//= void SDL_LogResetPriorities()
#[no_mangle]
pub extern "C" fn x_SDL_LogResetPriorities() {
    system().priorities.clear();
}
//= void SDL_LogSetOutputFunction(i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_LogSetOutputFunction(function: u32, data: u32) {
    system().output = (function, data);
}
//= void SDL_LogGetOutputFunction(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_LogGetOutputFunction(function: u32, data: u32) {
    put(function, system().output.0);
    put(data, system().output.1);
}

// ---- Hints -------------------------------------------------------------------

//= i32 SDL_SetHint(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SetHint(name: u32, value: u32) -> i32 {
    if name == 0 || value == 0 {
        return 0;
    }
    let key = cstr(name).to_vec();
    let new = copy(cstr(value));
    let old = system().hints.insert(key.clone(), new).unwrap_or(0);
    let watchers: Vec<_> = system().watchers.iter().filter(|w| w.0 == key).map(|w| (w.1, w.2)).collect();
    for (function, data) in watchers {
        call(function, &[data, name, old, new]);
    }
    if old != 0 {
        free(old);
    }
    1
}
//= i32 SDL_SetHintWithPriority(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetHintWithPriority(name: u32, value: u32, _priority: i32) -> i32 {
    x_SDL_SetHint(name, value)
}
//= ptr SDL_GetHint(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetHint(name: u32) -> u32 {
    system().hints.get(cstr(name)).copied().unwrap_or(0)
}
//= i32 SDL_GetHintBoolean(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_GetHintBoolean(name: u32, otherwise: i32) -> i32 {
    let value = x_SDL_GetHint(name);
    if value == 0 || cstr(value).is_empty() {
        return otherwise;
    }
    let v = cstr(value);
    (v != b"0" && !v.eq_ignore_ascii_case(b"false")) as i32
}
//= void SDL_ClearHints()
#[no_mangle]
pub extern "C" fn x_SDL_ClearHints() {
    for (_, value) in std::mem::take(&mut system().hints) {
        free(value);
    }
    system().watchers.clear();
}
//= void SDL_AddHintCallback(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_AddHintCallback(name: u32, function: u32, data: u32) {
    system().watchers.push((cstr(name).to_vec(), function, data));
    let value = x_SDL_GetHint(name);
    call(function, &[data, name, value, value]);
}
//= void SDL_DelHintCallback(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_DelHintCallback(name: u32, function: u32, data: u32) {
    let key = cstr(name);
    system().watchers.retain(|w| !(w.0 == key && w.1 == function && w.2 == data));
}

// ---- Assertions --------------------------------------------------------------

/// Say where it was, and go on.
//= i32 SDL_ReportAssertion(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_ReportAssertion(data: u32, function: u32, file: u32, line: i32) -> i32 {
    let (handler, own) = system().handler;
    if handler != 0 {
        return call(handler, &[data, own]) as i32;
    }
    let text = |at: u32| String::from_utf8_lossy(cstr(at)).into_owned();
    fail(&format!("assertion failed in {} at {}:{line}", text(function), text(file)));
    // Ignore it.
    3
}
//= void SDL_SetAssertionHandler(i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetAssertionHandler(function: u32, data: u32) {
    system().handler = (function, data);
}
//= i32 SDL_GetAssertionHandler(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetAssertionHandler(data: u32) -> i32 {
    put(data, system().handler.1);
    system().handler.0 as i32
}
//= i32 SDL_GetDefaultAssertionHandler() => 0
//= ptr SDL_GetAssertionReport() => 0
//= void SDL_ResetAssertionReport() => 0

// ---- Libraries and folders ---------------------------------------------------

//= ptr SDL_LoadObject(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_LoadObject(name: u32) -> u32 {
    let module = crate::kernel::x_LoadLibraryA(name) as u32;
    if module == 0 {
        fail(&format!("couldn't load {}", String::from_utf8_lossy(cstr(name))));
    }
    module
}
//= ptr SDL_LoadFunction(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_LoadFunction(module: u32, name: u32) -> u32 {
    let found = crate::kernel::x_GetProcAddress(module as i64, name) as u32;
    if found == 0 {
        fail(&format!("there is no function {}", String::from_utf8_lossy(cstr(name))));
    }
    found
}
//= void SDL_UnloadObject(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_UnloadObject(module: u32) {
    if module != 0 {
        crate::kernel::x_FreeLibrary(module as i64);
    }
}

/// The program's folder.
fn base() -> String {
    format!("{}\\", crate::files::FOLDER)
}
//= ptr SDL_GetBasePath()
#[no_mangle]
pub extern "C" fn x_SDL_GetBasePath() -> u32 {
    copy(base().as_bytes())
}
/// A folder of its own under the program's, made if it is not there.
//= ptr SDL_GetPrefPath(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetPrefPath(organisation: u32, application: u32) -> u32 {
    let mut path = base();
    for part in [organisation, application] {
        let part = String::from_utf8_lossy(cstr(part)).into_owned();
        if part.is_empty() {
            continue;
        }
        path.push_str(&part);
        let at = copy(path.as_bytes());
        crate::files::x_CreateDirectoryA(at, 0);
        free(at);
        path.push('\\');
    }
    copy(path.as_bytes())
}

// Calls for the C library's way to start a thread, and Windows's messages,
// which there are none of to see.
//= void SDL_SetWindowsMessageHook(i32, i32) => 0

// ---- Haptics -----------------------------------------------------------------

// A page can shake a gamepad, but that is not passed on yet.
//= i32 SDL_NumHaptics() => 0
//= ptr SDL_HapticName(i32) => 0
//= ptr SDL_HapticOpen(i32) => 0
//= i32 SDL_HapticOpened(i32) => 0
//= i32 SDL_HapticIndex(ptr) => -1
//= i32 SDL_MouseIsHaptic() => 0
//= ptr SDL_HapticOpenFromMouse() => 0
//= ptr SDL_HapticOpenFromJoystick(ptr) => 0
//= void SDL_HapticClose(ptr) => 0
//= i32 SDL_HapticNumEffects(ptr) => 0
//= i32 SDL_HapticNumEffectsPlaying(ptr) => 0
//= i32 SDL_HapticQuery(ptr) => 0
//= i32 SDL_HapticNumAxes(ptr) => 0
//= i32 SDL_HapticEffectSupported(ptr, ptr) => 0
//= i32 SDL_HapticNewEffect(ptr, ptr) => -1
//= i32 SDL_HapticUpdateEffect(ptr, i32, ptr) => -1
//= i32 SDL_HapticRunEffect(ptr, i32, i32) => -1
//= i32 SDL_HapticStopEffect(ptr, i32) => -1
//= void SDL_HapticDestroyEffect(ptr, i32) => 0
//= i32 SDL_HapticGetEffectStatus(ptr, i32) => -1
//= i32 SDL_HapticSetGain(ptr, i32) => -1
//= i32 SDL_HapticSetAutocenter(ptr, i32) => -1
//= i32 SDL_HapticPause(ptr) => -1
//= i32 SDL_HapticUnpause(ptr) => -1
//= i32 SDL_HapticStopAll(ptr) => -1
//= i32 SDL_HapticRumbleSupported(ptr) => 0
//= i32 SDL_HapticRumbleInit(ptr) => -1
//= i32 SDL_HapticRumblePlay(ptr, float, i32) => -1
//= i32 SDL_HapticRumbleStop(ptr) => -1

// ---- Later additions ---------------------------------------------------------

//= q64 SDL_GetTicks64()
#[no_mangle]
pub extern "C" fn x_SDL_GetTicks64() -> i64 {
    unsafe { crate::host::blw_now() as i64 }
}

//= i32 SDL_HasARMSIMD() => 0
//= i32 SDL_HasLSX() => 0
//= i32 SDL_HasLASX() => 0

// Memory that vector instructions can use: aligned to 16 bytes, with what was
// allocated and how much of it before it.
//= i32 SDL_SIMDGetAlignment() => 16
//= ptr SDL_SIMDAlloc(i32)
#[no_mangle]
pub extern "C" fn x_SDL_SIMDAlloc(length: u32) -> u32 {
    let from = alloc(length.saturating_add(32));
    let to = (from + 8 + 15) & !15;
    write(to - 4, from);
    write(to - 8, length);
    to
}
//= void SDL_SIMDFree(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SIMDFree(at: u32) {
    if at != 0 {
        free(read(at - 4));
    }
}
//= ptr SDL_SIMDRealloc(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SIMDRealloc(at: u32, length: u32) -> u32 {
    let new = x_SDL_SIMDAlloc(length);
    if at != 0 {
        let n = read::<u32>(at - 8).min(length);
        bytes(new, n).copy_from_slice(bytes(at, n));
        x_SDL_SIMDFree(at);
    }
    new
}

//= ptr SDL_GetPreferredLocales()
#[no_mangle]
pub extern "C" fn x_SDL_GetPreferredLocales() -> u32 {
    // Pairs of language and country, ended by an empty one.
    let all = alloc(16);
    write(all, constant("en"));
    write(all + 4, constant("US"));
    all
}
//= i32 SDL_OpenURL(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_OpenURL(_url: u32) -> i32 {
    super::unsupported("opening a page from a program")
}
//= ptr SDL_GetErrorMsg(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_GetErrorMsg(to: u32, room: u32) -> u32 {
    put_str(to, room, cstr(super::x_SDL_GetError()));
    to
}
//= i32 SDL_ResetHint(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_ResetHint(name: u32) -> i32 {
    match system().hints.remove(cstr(name)) {
        Some(value) => {
            free(value);
            1
        }
        None => 0,
    }
}
//= void SDL_ResetHints()
#[no_mangle]
pub extern "C" fn x_SDL_ResetHints() {
    for (_, value) in std::mem::take(&mut system().hints) {
        free(value);
    }
}
