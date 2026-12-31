//! What programs of Windows Vista and 7 ask for: the wide forms of the window
//! functions, streams and strings of COM, and much that does nothing here.

use crate::com;
use crate::core::{global, *};
use crate::host;
use lift_x86::state::State;
use std::collections::BTreeMap;

// Menus, dialogs, hooks, accessibility and the like, which are not there.
//= i32 DestroyMenu(i32) => 1
//= i32 LoadMenuW(i32, ptr) => 1
//= i32 GetSubMenu(i32, i32) => 1
//= i32 LoadAcceleratorsW(i32, ptr) => 1
//= i32 ModifyMenuW(i32, i32, i32, i32, ptr) => 1
//= i32 SetMenuInfo(i32, ptr) => 1
//= i32 SetMenuItemInfoW(i32, i32, i32, ptr) => 1
//= i32 GetMenuItemInfoW(i32, i32, i32, ptr) => 0
//= i32 GetMenuItemCount(i32) => 0
//= i32 TrackPopupMenu(i32, i32, i32, i32, i32, i32, ptr) => 0
//= i32 MapWindowPoints(i32, i32, ptr, i32) => 0
//= i32 MonitorFromWindow(i32, i32) => 1
//= i32 MonitorFromRect(ptr, i32) => 1
//= void NotifyWinEvent(i32, i32, i32, i32) => 0
//= i32 GetDoubleClickTime() => 500
//= i32 SetWindowsHookExW(i32, ptr, ptr, i32) => 1
//= i32 UnhookWindowsHookEx(i32) => 1
//= i32 CallNextHookEx(i32, i32, i32, i32) => 0
//= i32 GetClassInfoExW(ptr, ptr, ptr) => 0
//= i32 SendInput(i32, ptr, i32) => 0
//= i32 SetWindowPlacement(i32, ptr) => 1
//= i32 FindWindowW(ptr, ptr) => 0
//= i32 IsZoomed(i32) => 0
//= i32 TrackMouseEvent(ptr) => 1
//= i32 GetRawInputData(i32, i32, ptr, ptr, i32) => -1
//= i32 RegisterRawInputDevices(ptr, i32, i32) => 1
//= i32 SetPropW(i32, ptr, i32) => 1
//= i32 BringWindowToTop(i32) => 1
//= i32 IsWindowEnabled(i32) => 1
//= i32 EnumChildWindows(i32, ptr, i32) => 1
//= i32 IsDialogMessageW(i32, ptr) => 0
//= i32 CreateDialogParamW(i32, ptr, i32, ptr, i32) => 0
//= i32 CreateDialogIndirectParamW(i32, ptr, i32, ptr, i32) => 0
//= i32 SetClassLongW(i32, i32, i32) => 0
//= i32 TranslateAcceleratorW(i32, i32, ptr) => 0
//= i32 DelayLoadFailureHook(ptr, ptr) => 0
//= i32 HeapSetInformation(i32, i32, ptr, i32) => 1
//= void DebugBreak() => 0
//= i32 FlushInstructionCache(i64, ptr, i32) => 1
//= i32 GlobalDeleteAtom(i32) => 0
//= i32 RegisterApplicationRestart(ptr, i32) => 0
//= i32 GetCharacterPlacementA(i32, ptr, i32, i32, ptr, i32) => 0
//= i32 GetFontLanguageInfo(i32) => 0
//= i32 GetGlyphOutlineA(i32, i32, i32, ptr, i32, ptr, ptr) => -1
//= i32 RemoveFontResourceW(ptr) => 1
//= i32 WinSqmAddToStream(i32, i32, i32, ptr) => 0
//= i32 WinSqmIncrementDWORD(i32, i32, i32) => 0
//= i32 SHSetLocalizedName(ptr, ptr, i32) => 0
//= i32 ShellAboutW(i32, ptr, ptr, i32) => 1
//= i32 AccessibleChildren(ptr, i32, i32, ptr, ptr) => 1
//= i32 CreateStdAccessibleProxyW(i32, ptr, i32, ptr, ptr) => -2147467259
//= i32 LresultFromObject(ptr, i32, ptr) => 0
//= i32 AccessibleObjectFromWindow(i32, i32, ptr, ptr) => -2147467259
//= i32 XInputGetState(i32, ptr) => 1167
//= i32 WTSRegisterSessionNotification(i32, i32) => 1
//= i32 WTSUnRegisterSessionNotification(i32) => 1
//= i32 LoadIconW(ptr, ptr) = x_LoadIconA
//= i32 LoadCursorW(ptr, ptr) = x_LoadIconA
//= i32 SendMessageW(i32, i32, i32, i32) = x_SendMessageA
//= i32 PostMessageW(i32, i32, i32, i32) = x_PostMessageA
//= i32 SetWindowLongW(i32, i32, i32) = x_SetWindowLongA
//= i32 GetWindowLongW(i32, i32) = x_GetWindowLongA
//= i32 DefWindowProcW(i32, i32, i32, i32) = x_DefWindowProcA
//= i32 CallWindowProcW(i32, i32, i32, i32, i32) = x_CallWindowProcA
//= i32 DispatchMessageW(ptr) = x_DispatchMessageA
//= i32 GetMessageW(ptr, i32, i32, i32) = x_GetMessageA
//= i32 PeekMessageW(ptr, i32, i32, i32, i32) = x_PeekMessageA
//= i32 RegisterWindowMessageW(wstr) = x_RegisterWindowMessageA
//= i32 SystemParametersInfoW(i32, i32, ptr, i32) = x_SystemParametersInfoA
//= i32 GlobalAddAtomW(wstr) = x_RegisterWindowMessageA
//= i64 LoadLibraryW(wstr) = x_LoadLibraryA
//= i64 LoadLibraryExA(ptr, i64, i32) = x_LoadLibraryExW
//= i32 SetCurrentDirectoryW(wpath) = x_SetCurrentDirectoryA
//= i64 CreateMutexW(ptr, i32, wstr) = x_CreateMutexA

fn put_wide(to: u32, capacity: u32, s: &str) -> u32 {
    let units: Vec<u16> = s.encode_utf16().take(capacity.saturating_sub(1) as usize).collect();
    if to != 0 && capacity != 0 {
        for (i, c) in units.iter().chain([&0]).enumerate() {
            write(to + 2 * i as u32, *c);
        }
    }
    units.len() as u32
}

fn wide_length(at: u32) -> u32 {
    if at == 0 {
        return 0;
    }
    (0..).take_while(|i| read::<u16>(at + 2 * i) != 0).count() as u32
}

const HOME: &str = "C:\\Users\\Player";

// ---- Windows -------------------------------------------------------------------

/// `WNDCLASSEXW` is `WNDCLASSW` with its size first.
//= i16 RegisterClassExW(ptr)
#[no_mangle]
pub extern "C" fn x_RegisterClassExW(at: u32) -> i32 {
    x_RegisterClassW(at + 4)
}
//= i16 RegisterClassW(ptr)
#[no_mangle]
pub extern "C" fn x_RegisterClassW(at: u32) -> i32 {
    let narrow = alloc(40);
    for i in 0..9 {
        write(narrow + 4 * i, read::<u32>(at + 4 * i));
    }
    let name = crate::core::narrow(read(at + 36));
    write(narrow + 36, name);
    let atom = crate::user::x_RegisterClassA(narrow);
    atoms().insert(atom as u32 & 0xffff, name);
    free(narrow);
    atom
}

/// The names of the classes by their numbers, which stand for them.
fn atoms() -> &'static mut BTreeMap<u32, u32> {
    global!(ATOMS: BTreeMap<u32, u32> = BTreeMap::new())
}

//= i64 CreateWindowExW(i32, wstr, wstr, i32, i32, i32, i32, i32, i32, i32, ptr, ptr)
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn x_CreateWindowExW(
    ex: u32,
    class: u32,
    title: u32,
    style: u32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    parent: u32,
    menu: u32,
    instance: u32,
    parameter: u32,
) -> i64 {
    let class = atoms().get(&class).copied().unwrap_or(class);
    crate::user::x_CreateWindowExA(ex, class, title, style, x, y, width, height, parent, menu, instance, parameter)
}

//= i32 SetWindowTextW(i32, wstr) = x_SetWindowTextW
#[no_mangle]
pub extern "C" fn x_SetWindowTextW(window: u32, text: u32) -> i32 {
    crate::dialog::set_text(window, text);
    1
}
//= i32 GetWindowTextW(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetWindowTextW(_window: u32, to: u32, capacity: u32) -> i32 {
    put_wide(to, capacity, "") as i32
}
//= i32 GetClassNameW(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetClassNameW(_window: u32, to: u32, capacity: u32) -> i32 {
    put_wide(to, capacity, "") as i32
}
//= i32 GetProcessDefaultLayout(ptr)
#[no_mangle]
pub extern "C" fn x_GetProcessDefaultLayout(to: u32) -> i32 {
    put(to, 0u32);
    1
}
//= i32 GetMonitorInfoW(i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetMonitorInfoW(_monitor: u32, to: u32) -> i32 {
    let (w, h) = crate::user::SCREEN;
    // The whole screen and the part that is free, and that it is the first.
    for (i, v) in [0, 0, w, h, 0, 0, w, h, 1].iter().enumerate() {
        write(to + 4 + 4 * i as u32, *v);
    }
    1
}
//= i32 EnumDisplayMonitors(i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_EnumDisplayMonitors(_dc: u32, _clip: u32, callback: u32, data: u32) -> i32 {
    let rect = alloc(16);
    let (w, h) = crate::user::SCREEN;
    for (i, v) in [0, 0, w, h].iter().enumerate() {
        write(rect + 4 * i as u32, *v);
    }
    call(callback, &[1, 0, rect, data]);
    free(rect);
    1
}

// ---- The kernel, the shell and others ------------------------------------------

//= q64 GetTickCount64()
#[no_mangle]
pub extern "C" fn x_GetTickCount64() -> i64 {
    (unsafe { host::blw_now() }) as i64
}
//= i32 SleepEx(i32, i32)
#[no_mangle]
pub extern "C" fn x_SleepEx(milliseconds: u32, _alertable: i32) -> i32 {
    crate::kernel::x_Sleep(milliseconds);
    0
}
//= i32 MoveFileExW(wpath, wpath, i32)
#[no_mangle]
pub extern "C" fn x_MoveFileExW(from: u32, to: u32, _flags: u32) -> i32 {
    if to == 0 {
        return 1;
    }
    crate::files::x_MoveFileA(from, to)
}
//= i32 ExpandEnvironmentStringsW(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_ExpandEnvironmentStringsW(from: u32, to: u32, capacity: u32) -> i32 {
    let n = wide_length(from);
    let units: Vec<u16> = (0..n).map(|i| read::<u16>(from + 2 * i)).collect();
    put_wide(to, capacity, &String::from_utf16_lossy(&units));
    n as i32 + 1
}
//= ptr FindResourceExW(ptr, ptr, ptr, i16)
#[no_mangle]
pub extern "C" fn x_FindResourceExW(module: u32, kind: u32, name: u32, _language: u32) -> u32 {
    crate::kernel::x_FindResourceW(module, name, kind)
}
//= i32 SHGetFolderPathW(i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_SHGetFolderPathW(_window: u32, _which: u32, _token: u32, _flags: u32, to: u32) -> i32 {
    put_wide(to, 260, HOME);
    0
}
//= i32 SHGetFolderPathEx(ptr, i32, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SHGetFolderPathEx(_which: u32, _flags: u32, _token: u32, to: u32, capacity: u32) -> i32 {
    put_wide(to, capacity, HOME);
    0
}
//= ptr CommandLineToArgvW(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_CommandLineToArgvW(line: u32, count: u32) -> u32 {
    // The one argument is the program.
    let length = wide_length(line);
    let block = alloc(8 + 2 * length + 2);
    write(block, block + 8);
    write(block + 4, 0u32);
    for i in 0..=length {
        write(block + 8 + 2 * i, if i < length { read::<u16>(line + 2 * i) } else { 0 });
    }
    write(count, 1u32);
    block
}
//= i32 GetUserNameW(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GetUserNameW(to: u32, size: u32) -> i32 {
    put_wide(to, read(size), "Player");
    write(size, 7u32);
    1
}
//= i32 GetUserNameExW(i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GetUserNameExW(_format: u32, to: u32, size: u32) -> i32 {
    let n = put_wide(to, read(size), "Player");
    write(size, n);
    1
}
//= ptr PathCombineW(ptr, wstr, wstr)
#[no_mangle]
pub extern "C" fn x_PathCombineW(to: u32, folder: u32, file: u32) -> u32 {
    let text = |at: u32| if at == 0 { String::new() } else { String::from_utf8_lossy(cstr(at)).into_owned() };
    let (folder, file) = (text(folder), text(file));
    let whole = if folder.is_empty() || file.contains(':') {
        file
    } else {
        format!("{}\\{file}", folder.trim_end_matches('\\'))
    };
    put_wide(to, 260, &whole);
    to
}
//= i32 PathFileExistsW(wpath)
#[no_mangle]
pub extern "C" fn x_PathFileExistsW(path: u32) -> i32 {
    (crate::files::size(&crate::files::key(cstr(path))).is_some()) as i32
}

// ---- COM -----------------------------------------------------------------------

//= void VariantInit#8(ptr) = x_VariantInit
#[no_mangle]
pub extern "C" fn x_VariantInit(at: u32) {
    bytes(at, 16).fill(0);
}
//= i32 VariantClear#9(ptr)
#[no_mangle]
pub extern "C" fn x_VariantClear(at: u32) -> i32 {
    // Only a `BSTR` holds anything here.
    if read::<u16>(at) == 8 {
        crate::kernel::x_SysFreeString(read(at + 8));
    }
    x_VariantInit(at);
    0
}
//= ptr SysAllocString#2(ptr)
#[no_mangle]
pub extern "C" fn x_SysAllocString(from: u32) -> u32 {
    if from == 0 {
        return 0;
    }
    crate::kernel::x_SysAllocStringLen(from, wide_length(from))
}
//= i32 SysStringLen#7(ptr)
#[no_mangle]
pub extern "C" fn x_SysStringLen(at: u32) -> i32 {
    if at == 0 {
        0
    } else {
        (read::<u32>(at - 4) / 2) as i32
    }
}

#[derive(Clone, Default)]
struct Stream {
    data: Vec<u8>,
    at: usize,
}

fn streams() -> &'static mut BTreeMap<u32, Stream> {
    global!(STREAMS: BTreeMap<u32, Stream> = BTreeMap::new())
}

/// A stream over a copy of what is in the block, which is written while the
/// block is filled before it.
//= i32 CreateStreamOnHGlobal(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_CreateStreamOnHGlobal(block: u32, _delete: i32, to: u32) -> i32 {
    let data = if block == 0 { Vec::new() } else { bytes(block, memory().size(block)).to_vec() };
    let object = com::create("IStream");
    streams().insert(object, Stream { data, at: 0 });
    write(to, object);
    0
}
//= i32 IStream_Read(ptr, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IStream_Read(this: u32, to: u32, len: u32, done: u32) -> i32 {
    let Some(s) = streams().get_mut(&this) else { return -2147467259 };
    let n = (len as usize).min(s.data.len().saturating_sub(s.at));
    if n != 0 {
        bytes(to, n as u32).copy_from_slice(&s.data[s.at..s.at + n]);
    }
    s.at += n;
    put(done, n as u32);
    (n < len as usize) as i32
}
//= i32 IStream_Write(ptr, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IStream_Write(this: u32, from: u32, len: u32, done: u32) -> i32 {
    let Some(s) = streams().get_mut(&this) else { return -2147467259 };
    if len != 0 {
        let end = s.at + len as usize;
        s.data.resize(s.data.len().max(end), 0);
        s.data[s.at..end].copy_from_slice(bytes(from, len));
        s.at = end;
    }
    put(done, len);
    0
}
//= i32 IStream_Seek(ptr, q64, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IStream_Seek(this: u32, by: i64, from: u32, to: u32) -> i32 {
    let Some(s) = streams().get_mut(&this) else { return -2147467259 };
    let start = match from {
        1 => s.at,
        2 => s.data.len(),
        _ => 0,
    };
    s.at = (start as i64).saturating_add(by).clamp(0, 1 << 30) as usize;
    if to != 0 {
        write(to, s.at as u64);
    }
    0
}
//= i32 IStream_SetSize(ptr, q64)
#[no_mangle]
pub extern "C" fn x_IStream_SetSize(this: u32, size: i64) -> i32 {
    let Some(s) = streams().get_mut(&this) else { return -2147467259 };
    s.data.resize(size.clamp(0, 1 << 28) as usize, 0);
    0
}
//= i32 IStream_Commit(ptr, i32) => 0
//= i32 IStream_Stat(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IStream_Stat(this: u32, to: u32, _flags: u32) -> i32 {
    let Some(s) = streams().get(&this) else { return -2147467259 };
    bytes(to, 72).fill(0);
    // `STGTY_STREAM`, and the size.
    write(to + 4, 2u32);
    write(to + 8, s.data.len() as u64);
    0
}

// ---- The C++ of msvcrt ----------------------------------------------------------

// These take the object in ECX, and whatever else from the stack as other
// functions of Windows do.
fn this(cpu: *mut State) -> u32 {
    unsafe { (&*cpu).gpr[1] as u32 }
}
//= ptr ??0exception@@QAE@XZ(cpu) = x_exception_new
#[no_mangle]
pub extern "C" fn x_exception_new(cpu: *mut State) -> u32 {
    let at = this(cpu);
    write(at + 4, 0u32);
    write(at + 8, 0u32);
    at
}
//= ptr ??0exception@@QAE@ABV0@@Z(cpu, ptr) = x_exception_copy
#[no_mangle]
pub extern "C" fn x_exception_copy(cpu: *mut State, from: u32) -> u32 {
    let at = this(cpu);
    write(at + 4, read::<u32>(from + 4));
    write(at + 8, 0u32);
    at
}
//= void ??1exception@@UAE@XZ(cpu) = x_exception_drop
//= void ??1type_info@@UAE@XZ(cpu) = x_exception_drop
#[no_mangle]
pub extern "C" fn x_exception_drop(_cpu: *mut State) {}
//= ptr ?what@exception@@UBEPBDXZ(cpu) = x_exception_what
#[no_mangle]
pub extern "C" fn x_exception_what(cpu: *mut State) -> u32 {
    read(this(cpu) + 4)
}

/// What the edition of Windows has turned on, which the games of Windows 7 ask
/// of before they start: here everything.
//= i32 SLGetWindowsInformationDWORD(wstr, ptr)
#[no_mangle]
pub extern "C" fn x_SLGetWindowsInformationDWORD(_name: u32, to: u32) -> i32 {
    put(to, 1u32);
    0
}

// No parental controls are set, so every game may be played.
//= i32 IGameExplorer_VerifyAccess(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IGameExplorer_VerifyAccess(_this: u32, _game: u32, to: u32) -> i32 {
    put(to, 1u32);
    0
}

/// `FormatMessageW` of a string that the program gives, with its inserts, or of
/// an error's number. Message tables are not read.
//= i32 FormatMessageW(i32, ptr, i32, i32, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_FormatMessageW(
    flags: u32,
    source: u32,
    code: u32,
    _language: u32,
    to: u32,
    capacity: u32,
    arguments: u32,
) -> i32 {
    let text: Vec<u16> = if flags & 0x400 != 0 {
        (0..wide_length(source)).map(|i| read(source + 2 * i)).collect()
    } else if flags & 0x1000 != 0 {
        format!("Error {code}.\r\n").encode_utf16().collect()
    } else {
        return 0;
    };
    // `FORMAT_MESSAGE_ARGUMENT_ARRAY` is the array; else a `va_list` is pointed to.
    let arguments = if arguments == 0 || flags & 0x2000 != 0 { arguments } else { read(arguments) };
    let out = if flags & 0x200 != 0 { text } else { insert(&text, arguments) };
    let length = out.len() as u32;
    let put = |at: u32, most: u32| {
        for (i, c) in out.iter().take(most as usize - 1).chain([&0]).enumerate() {
            write(at + 2 * i as u32, *c);
        }
    };
    if flags & 0x100 != 0 {
        let size = (length + 1).max(capacity);
        let at = alloc(2 * size);
        put(at, size);
        write(to, at);
    } else if capacity > length {
        put(to, capacity);
    } else {
        return 0;
    }
    length as i32
}

/// Put the arguments where `%1` to `%99` stand, each as the format between `!`
/// after it says, or as a string.
fn insert(text: &[u16], arguments: u32) -> Vec<u16> {
    let mut out = Vec::new();
    let mut i = 0;
    let digit = |i: usize| text.get(i).and_then(|&c| (c as u8 as char).to_digit(10).filter(|_| c < 128));
    while i < text.len() {
        let c = text[i];
        i += 1;
        if c != u16::from(b'%') || i == text.len() {
            out.push(c);
            continue;
        }
        let Some(first) = digit(i) else {
            let c = text[i];
            i += 1;
            match u8::try_from(c).unwrap_or(0) {
                // `%0` ends it without a new line.
                b'0' => break,
                b'n' => out.extend([13, 10]),
                b'r' => out.push(13),
                b't' => out.push(9),
                _ => out.push(c),
            }
            continue;
        };
        let mut n = first;
        i += 1;
        if let Some(second) = digit(i) {
            n = 10 * n + second;
            i += 1;
        }
        let mut spec: Vec<u16> = vec![u16::from(b'%')];
        match text[i..].iter().skip(1).position(|&c| c == u16::from(b'!')) {
            Some(end) if text[i] == u16::from(b'!') => {
                spec.extend(&text[i + 1..i + 1 + end]);
                i += end + 2;
            }
            _ => spec.push(u16::from(b's')),
        }
        spec.push(0);
        if arguments == 0 || n == 0 {
            continue;
        }
        let (format, buffer) = (alloc(2 * spec.len() as u32), alloc(2 * 1024));
        for (k, c) in spec.iter().enumerate() {
            write(format + 2 * k as u32, *c);
        }
        let made = crate::crt::stdio::x__snwprintf(buffer, 1023, format, arguments + 4 * (n - 1));
        out.extend((0..made.max(0) as u32).map(|k| read::<u16>(buffer + 2 * k)));
        free(format);
        free(buffer);
    }
    out
}
