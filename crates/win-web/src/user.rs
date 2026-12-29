//! user32, gdi32, shell32 and advapi32: one window that fills the page, its
//! messages, and input.

use crate::core::{global, *};
use crate::host::{self, log};
use std::collections::{BTreeMap, VecDeque};

pub const SCREEN: (i32, i32) = (1024, 768);

struct Window {
    procedure: u32,
    /// `GWL_*` and the extra words of the class.
    words: BTreeMap<i32, i32>,
    width: i32,
    height: i32,
    thread: u32,
}

#[derive(Clone, Copy)]
struct Message {
    window: u32,
    message: u32,
    w: u32,
    l: u32,
    time: u32,
    at: (i32, i32),
}

#[derive(Default)]
struct User {
    classes: BTreeMap<String, u32>,
    windows: BTreeMap<u32, Window>,
    queue: VecDeque<Message>,
    /// By virtual key: whether it is down, and whether it was since asked.
    keys: Vec<(bool, bool)>,
    cursor: (i32, i32),
    quit: Option<u32>,
    next: u32,
    main: u32,
    registry: BTreeMap<String, (u32, Vec<u8>)>,
    opened: BTreeMap<u32, String>,
    timers: BTreeMap<(u32, u32), (f64, f64, u32)>,
}

fn user() -> &'static mut User {
    global!(USER: User = User { keys: vec![(false, false); 256], next: 0x2_0000, ..Default::default() })
}

fn ticks() -> u32 {
    (unsafe { host::blw_now() }) as u32
}

fn post(window: u32, message: u32, w: u32, l: u32) {
    let u = user();
    let m = Message { window, message, w, l, time: ticks(), at: u.cursor };
    // Only the newest movement of the mouse matters.
    if message == 0x200 {
        if let Some(last) = u.queue.back_mut().filter(|x| x.message == 0x200) {
            *last = m;
            return;
        }
    }
    u.queue.push_back(m);
    changed();
}

/// Take what the page has seen of the keyboard and the mouse.
fn pump() {
    let mut e = [0u32; 4];
    while unsafe { host::blw_event(e.as_mut_ptr()) } != 0 {
        let window = user().main;
        let position = |x: u32, y: u32| (y << 16) | (x & 0xffff);
        match e[0] {
            1 | 2 => {
                let down = e[0] == 1;
                let vk = e[1] as usize & 255;
                let key = &mut user().keys[vk];
                let was = key.0;
                *key = (down, key.1 || down);
                let repeat = if down { (was as u32) << 30 | 1 } else { 0xc000_0001 };
                post(window, if down { 0x100 } else { 0x101 }, vk as u32, repeat | (e[3] & 0xff) << 16);
                if down && e[2] != 0 {
                    post(window, 0x102, e[2], 1);
                }
            }
            3 => {
                user().cursor = (e[1] as i32, e[2] as i32);
                post(window, 0x200, e[3], position(e[1], e[2]));
            }
            4 | 5 => {
                let down = e[0] == 4;
                user().cursor = (e[1] as i32, e[2] as i32);
                let (message, vk) = match e[3] {
                    1 => (0x207, 4),
                    2 => (0x204, 2),
                    _ => (0x201, 1),
                };
                let key = &mut user().keys[vk];
                *key = (down, key.1 || down);
                post(window, message + !down as u32, down as u32, position(e[1], e[2]));
            }
            6 => post(window, 0x20a, e[1] << 16, position(e[2], e[3])),
            7 => {
                if e[1] == 0 {
                    user().keys.fill((false, false));
                }
                post(window, 0x1c, e[1], 0);
                post(window, 6, e[1], 0);
            }
            _ => {}
        }
    }
    let now = unsafe { host::blw_now() };
    let due: Vec<_> = user().timers.iter().filter(|t| t.1 .0 <= now).map(|(k, v)| (*k, v.2)).collect();
    for ((window, id), procedure) in due {
        if let Some(t) = user().timers.get_mut(&(window, id)) {
            t.0 = now + t.1;
        }
        post(window, 0x113, id, procedure);
    }
}

fn send(window: u32, message: u32, w: u32, l: u32) -> u32 {
    match user().windows.get(&window).map(|x| x.procedure) {
        Some(f) if f != 0 => call(f, &[window, message, w, l]),
        _ => 0,
    }
}

// ---- Classes and windows ------------------------------------------------------

//= i16 RegisterClassA(ptr)
#[no_mangle]
pub extern "C" fn x_RegisterClassA(at: u32) -> i32 {
    let name = String::from_utf8_lossy(cstr(read(at + 36))).to_ascii_lowercase();
    let u = user();
    u.classes.insert(name, read(at + 4));
    0xc000 + u.classes.len() as i32
}

//= i64 CreateWindowExA(i32, ptr, ptr, i32, i32, i32, i32, i32, i32, i32, ptr, ptr)
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn x_CreateWindowExA(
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
    let name = if class < 0x10000 { String::new() } else { String::from_utf8_lossy(cstr(class)).to_ascii_lowercase() };
    let procedure = user().classes.get(&name).copied().unwrap_or(0);
    let size = |v: i32, screen: i32| if v <= 0 || v == i32::MIN { screen } else { v };
    let (width, height) = (size(width, SCREEN.0), size(height, SCREEN.1));
    let u = user();
    u.next += 4;
    let window = u.next;
    let words = BTreeMap::from([
        (-4, procedure as i32),
        (-16, style as i32),
        (-20, ex as i32),
        (-21, 0),
        (-6, instance as i32),
    ]);
    u.windows.insert(window, Window { procedure, words, width, height, thread: current().id });
    if parent == 0 {
        u.main = window;
    }
    // `CREATESTRUCTA`.
    let create = alloc(48);
    let fields =
        [parameter, instance, menu, parent, height as u32, width as u32, y as u32, x as u32, style, title, class, ex];
    for (i, v) in fields.iter().enumerate() {
        write(create + 4 * i as u32, *v);
    }
    let made = send(window, 0x81, 0, create) != 0 || procedure == 0;
    let made = made && send(window, 1, 0, create) != u32::MAX;
    free(create);
    if !made {
        user().windows.remove(&window);
        return 0;
    }
    if style & 0x1000_0000 != 0 {
        shown(window);
    }
    window as i64
}

fn shown(window: u32) {
    let Some(w) = user().windows.get(&window) else { return };
    let size = (w.height as u32) << 16 | w.width as u32;
    send(window, 0x18, 1, 0);
    send(window, 5, 0, size);
    send(window, 0x1c, 1, 0);
    send(window, 6, 1, 0);
    send(window, 7, 0, 0);
}

//= i32 ShowWindow(i32, i32)
#[no_mangle]
pub extern "C" fn x_ShowWindow(window: u32, how: i32) -> i32 {
    let Some(w) = user().windows.get_mut(&window) else { return 0 };
    let style = w.words.entry(-16).or_insert(0);
    let was = *style & 0x1000_0000 != 0;
    *style = if how == 0 { *style & !0x1000_0000 } else { *style | 0x1000_0000 };
    if !was && how != 0 {
        shown(window);
    }
    was as i32
}
//= i32 UpdateWindow(i32)
#[no_mangle]
pub extern "C" fn x_UpdateWindow(window: u32) -> i32 {
    send(window, 0xf, 0, 0);
    1
}
//= i32 DestroyWindow(i32)
#[no_mangle]
pub extern "C" fn x_DestroyWindow(window: u32) -> i32 {
    send(window, 2, 0, 0);
    send(window, 0x82, 0, 0);
    user().windows.remove(&window).is_some() as i32
}
//= i32 EnableWindow(i32, i32)
#[no_mangle]
pub extern "C" fn x_EnableWindow(_window: u32, _enable: i32) -> i32 {
    0
}
//= i32 SetWindowTextA(i32, ptr)
#[no_mangle]
pub extern "C" fn x_SetWindowTextA(_window: u32, _text: u32) -> i32 {
    1
}
//= i32 SetWindowLongA(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SetWindowLongA(window: u32, at: i32, value: i32) -> i32 {
    let Some(w) = user().windows.get_mut(&window) else { return 0 };
    if at == -4 {
        w.procedure = value as u32;
    }
    w.words.insert(at, value).unwrap_or(0)
}
//= i32 GetWindowLongA(i32, i32)
#[no_mangle]
pub extern "C" fn x_GetWindowLongA(window: u32, at: i32) -> i32 {
    user().windows.get(&window).and_then(|w| w.words.get(&at).copied()).unwrap_or(0)
}
//= i32 SetPropA(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SetPropA(_window: u32, _name: u32, _value: u32) -> i32 {
    1
}

pub fn resize(window: u32, width: i32, height: i32) {
    if let Some(w) = user().windows.get_mut(&window) {
        if (w.width, w.height) != (width, height) {
            (w.width, w.height) = (width, height);
            send(window, 5, 0, (height as u32) << 16 | width as u32);
        }
    }
}

pub fn main_window() -> u32 {
    user().main
}

//= i32 SetWindowPos(i32, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SetWindowPos(
    window: u32,
    _after: u32,
    _x: i32,
    _y: i32,
    width: i32,
    height: i32,
    flags: u32,
) -> i32 {
    if flags & 1 == 0 {
        resize(window, width, height);
    }
    1
}
//= i32 MoveWindow(i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_MoveWindow(window: u32, _x: i32, _y: i32, width: i32, height: i32, _repaint: i32) -> i32 {
    resize(window, width, height);
    1
}

fn rect(to: u32, values: [i32; 4]) {
    for (i, v) in values.iter().enumerate() {
        write(to + 4 * i as u32, *v);
    }
}

//= i32 GetClientRect(i32, ptr)
//= i32 GetWindowRect(i32, ptr) = x_GetClientRect
#[no_mangle]
pub extern "C" fn x_GetClientRect(window: u32, to: u32) -> i32 {
    let (w, h) = user().windows.get(&window).map_or(SCREEN, |w| (w.width, w.height));
    rect(to, [0, 0, w, h]);
    1
}
// The window has no frame.
//= i32 AdjustWindowRect(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_AdjustWindowRect(_rect: u32, _style: u32, _menu: i32) -> i32 {
    1
}
//= i32 ScreenToClient(i32, ptr)
#[no_mangle]
pub extern "C" fn x_ScreenToClient(_window: u32, _point: u32) -> i32 {
    1
}
//= i32 GetSystemMetrics(i32)
#[no_mangle]
pub extern "C" fn x_GetSystemMetrics(what: i32) -> i32 {
    match what {
        0 | 16 | 78 => SCREEN.0,
        1 | 17 | 79 => SCREEN.1,
        19 => 1,
        43 => 3,
        _ => 0,
    }
}
//= i32 LoadIconA(ptr, ptr)
//= i32 LoadCursorA(ptr, ptr) = x_LoadIconA
#[no_mangle]
pub extern "C" fn x_LoadIconA(_module: u32, _name: u32) -> i32 {
    1
}
//= i32 SetCursor(i32)
#[no_mangle]
pub extern "C" fn x_SetCursor(_cursor: u32) -> i32 {
    1
}
//= i32 GetStockObject(i32)
#[no_mangle]
pub extern "C" fn x_GetStockObject(what: i32) -> i32 {
    0x100 + what
}
//= i32 BeginPaint(i32, ptr)
#[no_mangle]
pub extern "C" fn x_BeginPaint(window: u32, to: u32) -> i32 {
    bytes(to, 64).fill(0);
    write(to, 0x200u32);
    x_GetClientRect(window, to + 8);
    0x200
}
//= i32 EndPaint(i32, ptr)
#[no_mangle]
pub extern "C" fn x_EndPaint(_window: u32, _paint: u32) -> i32 {
    1
}

// ---- Messages ------------------------------------------------------------------

fn give(to: u32, m: Message) {
    for (i, v) in [m.window, m.message, m.w, m.l, m.time, m.at.0 as u32, m.at.1 as u32].iter().enumerate() {
        write(to + 4 * i as u32, *v);
    }
}

fn take(to: u32, window: u32, first: u32, last: u32, remove: bool) -> bool {
    pump();
    let thread = current().id;
    let u = user();
    let wanted = |m: &Message| {
        let owner = u.windows.get(&m.window).map_or(thread, |w| w.thread);
        owner == thread
            && (window == 0 || m.window == window)
            && (first == 0 && last == 0 || (first..=last).contains(&m.message))
    };
    if let Some(i) = u.queue.iter().position(wanted) {
        let m = u.queue[i];
        if remove {
            u.queue.remove(i);
        }
        give(to, m);
        return true;
    }
    if let Some(code) = u.quit {
        if remove {
            u.quit = None;
        }
        give(to, Message { window: 0, message: 0x12, w: code, l: 0, time: ticks(), at: u.cursor });
        return true;
    }
    false
}

//= i32 PeekMessageA(ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_PeekMessageA(to: u32, window: u32, first: u32, last: u32, flags: u32) -> i32 {
    let found = take(to, window, first, last, flags & 1 != 0);
    if !found {
        yield_now();
    }
    found as i32
}
//= i32 GetMessageA(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_GetMessageA(to: u32, window: u32, first: u32, last: u32) -> i32 {
    while !take(to, window, first, last, true) {
        wait(10.0);
    }
    (read::<u32>(to + 4) != 0x12) as i32
}
//= i32 TranslateMessage(ptr)
#[no_mangle]
pub extern "C" fn x_TranslateMessage(_message: u32) -> i32 {
    1
}
//= i32 DispatchMessageA(ptr)
#[no_mangle]
pub extern "C" fn x_DispatchMessageA(at: u32) -> i32 {
    let (window, message, w, l) = (read::<u32>(at), read::<u32>(at + 4), read(at + 8), read::<u32>(at + 12));
    if message == 0x113 && l != 0 {
        return call(l, &[window, message, w, ticks()]) as i32;
    }
    send(window, message, w, l) as i32
}
//= i32 SendMessageA(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SendMessageA(window: u32, message: u32, w: u32, l: u32) -> i32 {
    send(window, message, w, l) as i32
}
//= i32 PostMessageA(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_PostMessageA(window: u32, message: u32, w: u32, l: u32) -> i32 {
    post(window, message, w, l);
    1
}
//= void PostQuitMessage(i32)
#[no_mangle]
pub extern "C" fn x_PostQuitMessage(code: u32) {
    user().quit = Some(code);
    changed();
}
//= i32 DefWindowProcA(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_DefWindowProcA(window: u32, message: u32, w: u32, _l: u32) -> i32 {
    match message {
        0x10 => {
            x_DestroyWindow(window);
        }
        0x81 => return 1,
        0x112 if w & 0xfff0 == 0xf060 => post(window, 0x10, 0, 0),
        _ => {}
    }
    0
}
//= i32 SetTimer(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SetTimer(window: u32, id: u32, milliseconds: u32, procedure: u32) -> i32 {
    let every = milliseconds.max(10) as f64;
    user().timers.insert((window, id), (unsafe { host::blw_now() } + every, every, procedure));
    id.max(1) as i32
}
//= i32 KillTimer(i32, i32)
#[no_mangle]
pub extern "C" fn x_KillTimer(window: u32, id: u32) -> i32 {
    user().timers.remove(&(window, id)).is_some() as i32
}

// ---- Input ---------------------------------------------------------------------

//= i16 GetAsyncKeyState(i32) = x_GetAsyncKeyState
//= i16 GetKeyState(i32) = x_GetAsyncKeyState
#[no_mangle]
pub extern "C" fn x_GetAsyncKeyState(key: i32) -> i32 {
    pump();
    let k = &mut user().keys[key as usize & 255];
    let was = std::mem::replace(&mut k.1, false);
    (if k.0 { -32768 } else { 0 }) | was as i32
}
//= i32 GetCursorPos(ptr)
#[no_mangle]
pub extern "C" fn x_GetCursorPos(to: u32) -> i32 {
    pump();
    write(to, user().cursor.0);
    write(to + 4, user().cursor.1);
    1
}

// ---- Dialogs -------------------------------------------------------------------

fn message_box(text: String, caption: String) -> i32 {
    let all = format!("{caption}: {text}");
    log(&all);
    unsafe { host::blw_alert(all.as_ptr(), all.len()) };
    1
}
//= i32 MessageBoxA(i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_MessageBoxA(_window: u32, text: u32, caption: u32, _kind: u32) -> i32 {
    message_box(String::from_utf8_lossy(cstr(text)).into(), String::from_utf8_lossy(cstr(caption)).into())
}
//= i32 MessageBoxW(i32, wstr, wstr, i32)
#[no_mangle]
pub extern "C" fn x_MessageBoxW(window: u32, text: u32, caption: u32, kind: u32) -> i32 {
    x_MessageBoxA(window, text, caption, kind)
}
//= i32 DialogBoxParamA(ptr, ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_DialogBoxParamA(_module: u32, _name: u32, _parent: u32, _procedure: u32, _parameter: u32) -> i32 {
    log("binlift: a dialog of the program was not shown");
    1
}
//= i32 EndDialog(i32, i32)
#[no_mangle]
pub extern "C" fn x_EndDialog(_dialog: u32, _result: u32) -> i32 {
    1
}
//= i32 GetDlgItem(i32, i32)
#[no_mangle]
pub extern "C" fn x_GetDlgItem(_dialog: u32, _id: i32) -> i32 {
    0
}

// ---- The registry --------------------------------------------------------------

fn key_name(key: u32, sub: u32) -> String {
    let base = user().opened.get(&key).cloned().unwrap_or_else(|| format!("{key:x}"));
    format!("{base}\\{}", String::from_utf8_lossy(cstr(sub)).to_ascii_lowercase())
}
fn open(name: String, to: u32) -> i32 {
    let u = user();
    u.next += 4;
    u.opened.insert(u.next, name);
    write(to, u.next);
    0
}
//= i32 RegOpenKeyA(i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_RegOpenKeyA(key: u32, sub: u32, to: u32) -> i32 {
    open(key_name(key, sub), to)
}
//= i32 RegCreateKeyExA(i32, ptr, i32, ptr, i32, i32, ptr, ptr, ptr)
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn x_RegCreateKeyExA(
    key: u32,
    sub: u32,
    _r: u32,
    _class: u32,
    _options: u32,
    _access: u32,
    _sa: u32,
    to: u32,
    disposition: u32,
) -> i32 {
    put(disposition, 1u32);
    open(key_name(key, sub), to)
}
//= i32 RegCloseKey(i32)
#[no_mangle]
pub extern "C" fn x_RegCloseKey(key: u32) -> i32 {
    user().opened.remove(&key);
    0
}
//= i32 RegSetValueExA(i32, ptr, i32, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_RegSetValueExA(key: u32, name: u32, _r: u32, kind: u32, data: u32, size: u32) -> i32 {
    let name = key_name(key, name);
    user().registry.insert(name, (kind, bytes(data, size).to_vec()));
    0
}
//= i32 RegQueryValueExA(i32, ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_RegQueryValueExA(key: u32, name: u32, _r: u32, kind_to: u32, data: u32, size: u32) -> i32 {
    let name = key_name(key, name);
    let Some((kind, value)) = user().registry.get(&name) else { return 2 };
    put(kind_to, *kind);
    let room = if size != 0 { read::<u32>(size) } else { 0 };
    put(size, value.len() as u32);
    if data == 0 {
        return 0;
    }
    if (room as usize) < value.len() {
        return 234;
    }
    bytes(data, value.len() as u32).copy_from_slice(value);
    0
}

// ---- Folders -------------------------------------------------------------------

//= i32 SHGetSpecialFolderLocation(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_SHGetSpecialFolderLocation(_window: u32, which: u32, to: u32) -> i32 {
    let path: &[u8] = match which {
        0x1a => b"C:\\Users\\Player\\AppData\\Roaming",
        0x1c => b"C:\\Users\\Player\\AppData\\Local",
        0x23 => b"C:\\Users\\Public\\AppData",
        5 => b"C:\\Users\\Player\\Documents",
        _ => b"C:\\Users\\Player",
    };
    // The list of identifiers is just the path.
    let list = alloc(260);
    put_str(list, 260, path);
    write(to, list);
    0
}
//= i32 SHGetPathFromIDListA(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SHGetPathFromIDListA(list: u32, to: u32) -> i32 {
    put_str(to, 260, cstr(list));
    1
}
//= i32 SHGetPathFromIDListW(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SHGetPathFromIDListW(list: u32, to: u32) -> i32 {
    for (i, c) in cstr(list).iter().chain([&0]).enumerate() {
        write(to + 2 * i as u32, *c as u16);
    }
    1
}
