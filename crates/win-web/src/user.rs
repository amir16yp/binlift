//! user32, gdi32, shell32 and advapi32: one window that fills the page, its
//! messages, and input.

use crate::core::{global, *};
use crate::gdi::paint;
use crate::host::{self, log};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const SCREEN: (i32, i32) = (1024, 768);

/// How large a window is inside.
pub fn size_of(window: u32) -> (i32, i32) {
    crate::sdl::video::size_of(window).unwrap_or_else(|| user().windows.get(&window).map_or(SCREEN, |w| (w.width, w.height)))
}

struct Window {
    procedure: u32,
    /// `GWL_*` and the extra words of the class.
    words: BTreeMap<i32, i32>,
    width: i32,
    height: i32,
    thread: u32,
    /// The brush of its class, which erases it.
    background: u32,
}

#[derive(Clone, Copy)]
struct Message {
    window: u32,
    message: u32,
    w: u32,
    l: u32,
    time: u32,
    at: (i32, i32),
    /// The thread that it is for if it is for no window.
    thread: u32,
}

#[derive(Default)]
struct User {
    classes: BTreeMap<String, u32>,
    /// The procedures of the classes that hear of double clicks, and the last
    /// press that could be the first of one.
    doubled: BTreeSet<u32>,
    /// The background brush of a class, by its procedure.
    brushes: BTreeMap<u32, u32>,
    clicked: Option<(u32, u32, u32, (i32, i32))>,
    windows: BTreeMap<u32, Window>,
    queue: VecDeque<Message>,
    /// By virtual key: whether it is down, and whether it was since asked.
    keys: Vec<(bool, bool)>,
    /// Which have been pressed an odd number of times.
    toggled: Vec<bool>,
    /// By scan code, those of the second set 128 further: whether it is down.
    scans: Vec<bool>,
    cursor: (i32, i32),
    /// Where the page last saw the mouse, and how far it and its wheel went.
    seen: Option<(i32, i32)>,
    moved: [i32; 3],
    /// How often in a row the program has put the cursor somewhere, when it
    /// last did, and whether the page holds the mouse for it.
    warps: (u32, u32),
    held: bool,
    shown: i32,
    quit: Option<u32>,
    next: u32,
    main: u32,
    registry: BTreeMap<String, (u32, Vec<u8>)>,
    opened: BTreeMap<u32, String>,
    timers: BTreeMap<(u32, u32), (f64, f64, u32)>,
}

fn user() -> &'static mut User {
    global!(USER: User = User { keys: vec![(false, false); 256], scans: vec![false; 256], toggled: vec![false; 256], next: 0x2_0000, registry: folders(), ..Default::default() })
}

fn ticks() -> u32 {
    (unsafe { host::blw_now() }) as u32
}

fn post(window: u32, message: u32, w: u32, l: u32) {
    let u = user();
    let m = Message { window, message, w, l, time: ticks(), at: u.cursor, thread: 0 };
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

/// The virtual keys of the scan codes, those of the second set 128 further.
const KEYS: [(u8, &[u8]); 13] = [
    (0x01, b"\x1b1234567890\xbd\xbb\x08\x09QWERTYUIOP\xdb\xdd\x0d\xa2ASDFGHJKL\xba\xde\xc0\xa0\xdcZXCVBNM\xbc\xbe\xbf\xa1\x6a\xa4\x20\x14"),
    (0x3b, &[0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x90, 0x91]),
    (0x47, &[0x67, 0x68, 0x69, 0x6d, 0x64, 0x65, 0x66, 0x6b, 0x61, 0x62, 0x63, 0x60, 0x6e]),
    (0x56, &[0xe2, 0x7a, 0x7b]),
    (0x9c, &[0x0d, 0xa3]),
    (0xb5, &[0x6f]),
    (0xb8, &[0xa5]),
    (0xc5, &[0x90]),
    (0xc7, &[0x24, 0x26, 0x21]),
    (0xcb, &[0x25]),
    (0xcd, &[0x27]),
    (0xcf, &[0x23, 0x28, 0x22, 0x2d, 0x2e]),
    (0xdb, &[0x5b, 0x5c, 0x5d]),
];

/// The virtual key of a scan code, or 0.
pub fn key_of(scan: u8) -> u8 {
    KEYS.iter().find_map(|(first, keys)| keys.get(scan.checked_sub(*first)? as usize).copied()).unwrap_or(0)
}

/// Whether the key with this scan code is down.
pub fn scan_down(scan: u8) -> bool {
    user().scans[scan as usize]
}

/// Whether the key or button of this number is down.
pub fn key_down(key: u8) -> bool {
    user().keys[key as usize].0
}

/// How far the mouse and its wheel have gone since the start.
pub fn moved() -> [i32; 3] {
    pump();
    user().moved
}

/// Games without DirectInput put the cursor back where it was, over and over,
/// and see how far it has strayed. Those move it from where they put it.
fn warping(u: &User) -> bool {
    u.warps.0 >= 3 && ticks().wrapping_sub(u.warps.1) < 500
}

/// The mouse is at (`x`, `y`), or if that is not known, where it was.
fn place(x: u32, y: u32) -> u32 {
    let u = user();
    let to = (x as i32, y as i32);
    if to != (-1, -1) {
        let from = u.seen.replace(to).unwrap_or(to);
        u.moved[0] += to.0 - from.0;
        u.moved[1] += to.1 - from.1;
        u.cursor = if warping(u) { (u.cursor.0 + to.0 - from.0, u.cursor.1 + to.1 - from.1) } else { to };
    }
    (u.cursor.1 as u32) << 16 | (u.cursor.0 as u32 & 0xffff)
}

/// The message of a button going down: that of a double click if the same one
/// went down there a moment ago and the window's class hears of those.
fn pressed(window: u32, message: u32) -> u32 {
    let (now, u) = (ticks(), user());
    let at = u.cursor;
    let second = u.clicked.take().is_some_and(|(w, m, time, from)| {
        w == window && m == message && now.wrapping_sub(time) <= 500 && (at.0 - from.0).abs() <= 2 && (at.1 - from.1).abs() <= 2
    });
    if second && u.windows.get(&window).is_some_and(|w| u.doubled.contains(&w.procedure)) {
        return message + 2;
    }
    u.clicked = Some((window, message, now, at));
    message
}

/// What a message of the mouse says is held: its buttons, shift and control.
fn mouse_keys() -> u32 {
    let keys = &user().keys;
    [(1, 1), (2, 2), (0x10, 4), (0x11, 8), (4, 0x10), (5, 0x20), (6, 0x40)]
        .into_iter()
        .filter(|&(vk, _)| keys[vk].0)
        .fold(0, |all, (_, flag)| all | flag)
}

/// Take what the page has seen of the keyboard and the mouse.
pub fn pump() {
    if user().held && !warping(user()) {
        user().held = false;
        unsafe { host::blw_mouse(0) };
    }
    let mut e = [0u32; 4];
    let mut any = false;
    while unsafe { host::blw_event(e.as_mut_ptr()) } != 0 {
        any = true;
        let window = user().main;
        match e[0] {
            1 | 2 => {
                let down = e[0] == 1;
                let vk = e[1] as usize & 255;
                let key = &mut user().keys[vk];
                let was = key.0;
                *key = (down, key.1 || down);
                if down && !was {
                    user().toggled[vk] ^= true;
                }
                let (scan, second) = (e[3] & 0x7f, e[3] >> 8 & 1);
                if scan != 0 {
                    let code = (scan | second << 7) as u8;
                    user().scans[code as usize] = down;
                    // Shift, control and alt are keys of their own on each side too.
                    let side = key_of(code) as usize;
                    if (0xa0..=0xa5).contains(&side) {
                        let key = &mut user().keys[side];
                        *key = (down, key.1 || down);
                    }
                }
                // Alt and F10 are the system's keys.
                let system = matches!(vk, 0x12 | 0x79) || user().keys[0x12].0;
                let repeat = if down { (was as u32) << 30 | 1 } else { 0xc000_0001 };
                let more = repeat | scan << 16 | second << 24 | (user().keys[0x12].0 as u32) << 29;
                post(window, if down { 0x100 } else { 0x101 } + 4 * system as u32, vk as u32, more);
                if down && e[2] != 0 {
                    post(window, 0x102, e[2], 1);
                }
            }
            3 => {
                let at = place(e[1], e[2]);
                post(window, 0x200, e[3] | mouse_keys() & 0xc, at);
            }
            // How far it moved, while the page holds it.
            8 => {
                let (x, y) = (e[1] as i32, e[2] as i32);
                let u = user();
                let (w, h) = u.windows.get(&window).map_or(SCREEN, |w| (w.width, w.height));
                u.moved[0] += x;
                u.moved[1] += y;
                u.seen = None;
                u.cursor = ((u.cursor.0 + x).clamp(0, w - 1), (u.cursor.1 + y).clamp(0, h - 1));
                let at = place(u32::MAX, u32::MAX);
                post(window, 0x200, e[3] | mouse_keys() & 0xc, at);
            }
            4 | 5 => {
                let down = e[0] == 4;
                let at = place(e[1], e[2]);
                // The page counts the buttons as left, middle, right and the two
                // at the side, which share a message and are told apart in it.
                let (message, vk, side) = match e[3] {
                    1 => (0x207, 4, 0),
                    2 => (0x204, 2, 0),
                    3 => (0x20b, 5, 1),
                    4 => (0x20b, 6, 2),
                    _ => (0x201, 1, 0),
                };
                let key = &mut user().keys[vk];
                *key = (down, key.1 || down);
                let message = if down { pressed(window, message) } else { message + 1 };
                post(window, message, side << 16 | mouse_keys(), at);
            }
            6 => {
                user().moved[2] += e[1] as u16 as i16 as i32;
                let at = place(e[2], e[3]);
                post(window, 0x20a, e[1] << 16 | mouse_keys(), at);
            }
            7 => {
                if e[1] == 0 {
                    user().keys.fill((false, false));
                    user().scans.fill(false);
                }
                post(window, 0x1c, e[1], 0);
                post(window, 6, e[1], 0);
            }
            9 => crate::joystick::seen(e[1], e[2], e[3]),
            10 => crate::dialog::clicked(e[1]),
            _ => {}
        }
    }
    if any {
        crate::dinput::happened();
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

/// A window that is not shown on its own: a dialog, or a control of one.
pub fn make(procedure: u32, parent: u32, size: [i32; 2]) -> u32 {
    let u = user();
    u.next += 4;
    let window = u.next;
    let words = BTreeMap::from([(-4, procedure as i32), (-8, parent as i32), (-16, 0), (-20, 0), (-21, 0)]);
    let [width, height] = size;
    u.windows.insert(window, Window { procedure, words, width, height, thread: current().id, background: 0 });
    window
}

pub fn forget(window: u32) {
    paint::forget(window);
    user().windows.remove(&window);
}

pub fn send(window: u32, message: u32, w: u32, l: u32) -> u32 {
    match user().windows.get(&window).map(|x| x.procedure) {
        Some(f) if f != 0 => call(f, &[window, message, w, l]),
        Some(_) if crate::dialog::owns(window) => crate::dialog::message(window, message, w, l),
        // A window of a class that is not the program's, as the controls of
        // Windows are: what to paint of it is taken as painted.
        Some(_) if message == 0xf => x_DefWindowProcA(window, message, w, l) as u32,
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
    u.brushes.insert(read(at + 4), read(at + 28));
    if read::<u32>(at) & 8 != 0 {
        u.doubled.insert(read(at + 4));
    }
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
        (-8, parent as i32),
    ]);
    let background = u.brushes.get(&procedure).copied().unwrap_or(0);
    u.windows.insert(window, Window { procedure, words, width, height, thread: current().id, background });
    // The page shows the last top-level window that was shown; until one is,
    // the first that was made. Hidden ones, as sound libraries make, are not it.
    if parent == 0 && !u.windows.contains_key(&u.main) {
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
    if w.words.get(&-8) == Some(&0) {
        user().main = window;
        crate::gdi::gdi().dirty = true;
    }
    send(window, 0x18, 1, 0);
    send(window, 5, 0, size);
    send(window, 0x1c, 1, 0);
    send(window, 6, 1, 0);
    send(window, 7, 0, 0);
    paint::invalidate(window, None, true);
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
    if paint::waiting(|w| w == window).is_some() {
        send(window, 0xf, 0, 0);
    }
    1
}
//= i32 DestroyWindow(i32)
#[no_mangle]
pub extern "C" fn x_DestroyWindow(window: u32) -> i32 {
    send(window, 2, 0, 0);
    send(window, 0x82, 0, 0);
    paint::forget(window);
    user().windows.remove(&window).is_some() as i32
}
//= i32 EnableWindow(i32, i32)
#[no_mangle]
pub extern "C" fn x_EnableWindow(_window: u32, _enable: i32) -> i32 {
    0
}
//= i32 SetWindowTextA(i32, ptr)
#[no_mangle]
pub extern "C" fn x_SetWindowTextA(window: u32, text: u32) -> i32 {
    crate::dialog::set_text(window, text);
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
            paint::invalidate(window, None, true);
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
    let (w, h) = size_of(window);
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
pub extern "C" fn x_LoadIconA(module: u32, name: u32) -> i32 {
    // Those of the system are not there to be drawn.
    if module == 0 {
        1
    } else {
        crate::gdi::blit::load_icon(module, name, false, 0, 0) as i32
    }
}
//= i32 SetCursor(i32)
#[no_mangle]
pub extern "C" fn x_SetCursor(_cursor: u32) -> i32 {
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
        let owner = if m.thread != 0 { m.thread } else { u.windows.get(&m.window).map_or(thread, |w| w.thread) };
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
        give(to, Message { window: 0, message: 0x12, w: code, l: 0, time: ticks(), at: u.cursor, thread });
        return true;
    }
    // With nothing else to do, what was drawn is shown and `WM_PAINT` comes.
    crate::gdi::flush(16.0);
    let u = user();
    if first == 0 && last == 0 || (first..=last).contains(&0xf) {
        let mine = |w: u32| (window == 0 || w == window) && u.windows.get(&w).is_some_and(|x| x.thread == thread);
        if let Some(w) = paint::waiting(mine) {
            give(to, Message { window: w, message: 0xf, w: 0, l: 0, time: ticks(), at: u.cursor, thread });
            return true;
        }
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
//= i32 PostThreadMessageA|PostThreadMessageW(i32, i32, i32, i32) = x_PostThreadMessageA
#[no_mangle]
pub extern "C" fn x_PostThreadMessageA(thread: u32, message: u32, w: u32, l: u32) -> i32 {
    if !crate::core::core().threads.iter().any(|t| t.id == thread && !t.done) {
        set_error(1444);
        return 0;
    }
    let u = user();
    u.queue.push_back(Message { window: 0, message, w, l, time: ticks(), at: u.cursor, thread });
    changed();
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
        0xf => {
            let paint = alloc(64);
            paint::x_BeginPaint(window, paint);
            paint::x_EndPaint(window, paint);
            free(paint);
        }
        0x14 => {
            let brush = user().windows.get(&window).map_or(0, |w| w.background);
            if brush != 0 {
                let area = alloc(16);
                x_GetClientRect(window, area);
                paint::x_FillRect(w, area, brush);
                free(area);
                return 1;
            }
        }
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
#[no_mangle]
pub extern "C" fn x_GetAsyncKeyState(key: i32) -> i32 {
    pump();
    let k = &mut user().keys[key as usize & 255];
    let was = std::mem::replace(&mut k.1, false);
    (if k.0 { -32768 } else { 0 }) | was as i32
}
//= i16 GetKeyState(i32)
#[no_mangle]
pub extern "C" fn x_GetKeyState(key: i32) -> i32 {
    pump();
    // Whether it is down, and whether it has been pressed an odd number of
    // times, as the lock keys show. Nothing is taken from GetAsyncKeyState.
    let vk = key as usize & 255;
    (if user().keys[vk].0 { -32768 } else { 0 }) | user().toggled[vk] as i32
}
//= i32 GetCursorPos(ptr)
#[no_mangle]
pub extern "C" fn x_GetCursorPos(to: u32) -> i32 {
    pump();
    write(to, user().cursor.0);
    write(to + 4, user().cursor.1);
    1
}

//= i32 SetCursorPos(i32, i32)
#[no_mangle]
pub extern "C" fn x_SetCursorPos(x: i32, y: i32) -> i32 {
    let now = ticks();
    let u = user();
    u.cursor = (x, y);
    let before = if now.wrapping_sub(u.warps.1) < 500 { u.warps.0 } else { 0 };
    u.warps = (before.saturating_add(1), now);
    if warping(u) && !u.held {
        u.held = true;
        unsafe { host::blw_mouse(1) };
    }
    1
}
//= i32 ShowCursor(i32)
#[no_mangle]
pub extern "C" fn x_ShowCursor(show: i32) -> i32 {
    let u = user();
    u.shown += if show != 0 { 1 } else { -1 };
    u.shown
}
//= i32 ClipCursor(ptr) => 1
//= i32 SetCapture(i32) => 0
//= i32 ReleaseCapture() => 1
//= i32 GetKeyboardLayout(i32) => 67699721
//= i32 MapVirtualKeyA(i32, i32)
#[no_mangle]
pub extern "C" fn x_MapVirtualKeyA(code: u32, how: u32) -> i32 {
    match how {
        // The scan code of a key.
        0 => {
            let wanted = match code {
                0x10 => 0xa0,
                0x11 => 0xa2,
                0x12 => 0xa4,
                c => c,
            };
            (1..=255u8).find(|&s| key_of(s) as u32 == wanted).map_or(0, |s| (s & 0x7f) as i32)
        }
        // The key of a scan code, and with 3 which side it is on.
        1 | 3 => match key_of(code as u8 & 0x7f) as i32 {
            k @ 0xa0..=0xa5 if how == 1 => 0x10 + (k - 0xa0) / 2,
            k => k,
        },
        // Its character.
        2 => match code {
            0x30..=0x39 | 0x41..=0x5a | 0x20 | 0x0d | 0x08 | 0x09 | 0x1b => code as i32,
            _ => b";=,-./`".iter().zip(0xba..=0xc0).chain(b"[\\]'".iter().zip(0xdb..=0xde)).find(|k| k.1 == code).map_or(0, |k| *k.0 as i32),
        },
        _ => 0,
    }
}

// ---- More of the window ---------------------------------------------------------

//= i32 IsIconic(i32) => 0
//= i32 GetMenu(i32) => 0
//= i32 AdjustWindowRectEx(ptr, i32, i32, i32) => 1
//= i32 ClientToScreen(i32, ptr) => 1
//= i32 SetForegroundWindow(i32) => 1
//= i32 GetDesktopWindow() => 65552
// No other program has a window.
//= i32 FindWindowA(ptr, ptr) => 0
//= i32 SetFocus(i32)
#[no_mangle]
pub extern "C" fn x_SetFocus(_window: u32) -> i32 {
    user().main as i32
}
//= i32 GetWindowPlacement(i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetWindowPlacement(window: u32, to: u32) -> i32 {
    bytes(to + 4, 40).fill(0);
    write(to + 8, 1u32);
    x_GetClientRect(window, to + 28);
    1
}
//= i32 SystemParametersInfoA(i32, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SystemParametersInfoA(what: u32, _w: u32, to: u32, _flags: u32) -> i32 {
    match what {
        // The part of the screen that is free, and how long others stay in front.
        0x30 => rect(to, [0, 0, SCREEN.0, SCREEN.1]),
        0x2000 => put(to, 0u32),
        _ => {}
    }
    1
}

// ---- Dialogs -------------------------------------------------------------------

fn message_box(text: String, caption: String) -> i32 {
    let all = format!("{caption}: {text}");
    log(&all);
    unsafe { host::blw_alert(all.as_ptr(), all.len()) };
    1
}
//= i32 GetForegroundWindow|GetActiveWindow|GetFocus() = x_GetForegroundWindow
#[no_mangle]
pub extern "C" fn x_GetForegroundWindow() -> i32 {
    main_window() as i32
}
//= i32 GetTopWindow(i32) => 0
//= i32 GetWindow(i32, i32) => 0
//= i32 IsWindow(i32)
#[no_mangle]
pub extern "C" fn x_IsWindow(window: u32) -> i32 {
    user().windows.contains_key(&window) as i32
}
//= i32 GetWindowThreadProcessId(i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetWindowThreadProcessId(window: u32, process: u32) -> i32 {
    put(process, crate::kernel::x_GetCurrentProcessId());
    user().windows.get(&window).map_or(0, |w| w.thread as i32)
}
//= i32 GetWindowTextA(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetWindowTextA(_window: u32, to: u32, capacity: u32) -> i32 {
    put_str(to, capacity, b"");
    0
}
//= i32 CallWindowProcA(i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_CallWindowProcA(procedure: u32, window: u32, message: u32, w: u32, l: u32) -> i32 {
    if procedure == 0 {
        return x_DefWindowProcA(window, message, w, l);
    }
    call(procedure, &[window, message, w, l]) as i32
}
//= i32 CloseWindow(i32) => 1
//= i32 RegisterHotKey(i32, i32, i32, i32) => 1
//= i32 UnregisterHotKey(i32, i32) => 1
// The clipboard is empty.
/// The number of a name that programs make up for a message or a format: the
/// same for the same name, whatever its letters' case.
fn registered(name: u32) -> i32 {
    let names = global!(NAMES: Vec<String> = Vec::new());
    let name = String::from_utf8_lossy(cstr(name)).to_ascii_lowercase();
    let n = names.iter().position(|n| *n == name).unwrap_or_else(|| {
        names.push(name);
        names.len() - 1
    });
    0xc000 + n as i32
}
//= i32 RegisterWindowMessageA(ptr)
//= i32 RegisterClipboardFormatA(ptr) = x_RegisterWindowMessageA
#[no_mangle]
pub extern "C" fn x_RegisterWindowMessageA(name: u32) -> i32 {
    registered(name)
}
// No window has popups of its own, so that the last is itself.
//= i32 GetLastActivePopup(i32)
#[no_mangle]
pub extern "C" fn x_GetLastActivePopup(window: u32) -> i32 {
    window as i32
}
//= i32 GetProcessWindowStation() => 65024
/// Of a window station, only whether it is seen: it is.
//= i32 GetUserObjectInformationA(i32, i32, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetUserObjectInformationA(_object: u32, what: u32, to: u32, room: u32, needed: u32) -> i32 {
    // `UOI_FLAGS`, of a `USEROBJECTFLAGS`.
    if what != 1 {
        return 0;
    }
    put(needed, 12u32);
    if room < 12 {
        return 0;
    }
    for (at, v) in [0u32, 0, 1].iter().enumerate() {
        write(to + 4 * at as u32, *v);
    }
    1
}
//= i32 OpenClipboard(i32) => 0
//= i32 CloseClipboard() => 1
//= i32 GetClipboardData(i32) => 0


/// The sizes of the screen that programs may ask for, with 16 and 32 bits.
const SIZES: [(u32, u32); 8] =
    [(640, 480), (800, 600), (1024, 768), (1152, 864), (1280, 720), (1280, 960), (1280, 1024), (1600, 1200)];
//= i32 EnumDisplaySettingsA(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_EnumDisplaySettingsA(_device: u32, n: u32, to: u32) -> i32 {
    // The last two are the mode that is set and the one that is kept.
    let ((width, height), bits) = match n {
        0xffff_fffe.. => ((SCREEN.0 as u32, SCREEN.1 as u32), 32),
        n => match SIZES.get(n as usize / 2) {
            Some(size) => (*size, if n % 2 == 0 { 16 } else { 32 }),
            None => return 0,
        },
    };
    bytes(to, 124).fill(0);
    put_str(to, 32, b"WebGPU");
    write(to + 32, 0x401u16);
    write(to + 36, 156u16);
    write(to + 40, 0x5c_0000u32);
    for (at, v) in [(104, bits), (108, width), (112, height), (120, 60)] {
        write(to + at, v);
    }
    1
}
//= i32 ChangeDisplaySettingsA(ptr, i32) => 0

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

// ---- The registry --------------------------------------------------------------

/// Where Windows keeps the user's folders, which programs also look up here.
fn folders() -> BTreeMap<String, (u32, Vec<u8>)> {
    let list = [
        ("personal", "Documents"),
        ("desktop", "Desktop"),
        ("appdata", "AppData\\Roaming"),
        ("local appdata", "AppData\\Local"),
        ("my pictures", "Pictures"),
        ("my music", "Music"),
        ("my video", "Videos"),
    ];
    let mut all = BTreeMap::new();
    for key in ["shell folders", "user shell folders"] {
        for (name, folder) in list {
            let name = format!("80000001\\software\\microsoft\\windows\\currentversion\\explorer\\{key}\\{name}");
            all.insert(name, (1, format!("C:\\Users\\Player\\{folder}\0").into_bytes()));
        }
    }
    all
}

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
// One that nothing was put into is not there.
//= i32 RegOpenKeyExA(i32, ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_RegOpenKeyExA(key: u32, sub: u32, _options: u32, _access: u32, to: u32) -> i32 {
    let name = key_name(key, sub);
    let u = user();
    if !u.registry.keys().chain(u.opened.values()).any(|k| k.starts_with(&name)) {
        put(to, 0u32);
        return 2;
    }
    open(name, to)
}
//= i32 RegCreateKeyA(i32, ptr, ptr) = x_RegOpenKeyA
//= i32 RegEnumKeyExA(i32, i32, ptr, ptr, ptr, ptr, ptr, ptr) => 259
//= i32 RegDeleteKeyA(i32, ptr)
#[no_mangle]
pub extern "C" fn x_RegDeleteKeyA(key: u32, sub: u32) -> i32 {
    let name = key_name(key, sub);
    let inside = format!("{name}\\");
    let registry = &mut user().registry;
    let before = registry.len();
    registry.retain(|k, _| !k.starts_with(&inside));
    // `ERROR_FILE_NOT_FOUND`.
    if registry.len() == before {
        2
    } else {
        0
    }
}
//= i32 RegSetValueA(i32, ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_RegSetValueA(key: u32, sub: u32, kind: u32, data: u32, _size: u32) -> i32 {
    let name = format!("{}\\", key_name(key, sub));
    user().registry.insert(name, (kind, [cstr(data), &[0]].concat()));
    0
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
//= i32 GetUserNameA(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GetUserNameA(to: u32, size: u32) -> i32 {
    put_str(to, read(size), b"Player");
    write(size, 7u32);
    1
}
//= i32 ShellExecuteA(i32, ptr, ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_ShellExecuteA(_window: u32, _how: u32, file: u32, _with: u32, _folder: u32, _show: i32) -> i32 {
    log(&format!("binlift: the program wanted to open {}", String::from_utf8_lossy(cstr(file))));
    // No program is there for it.
    31
}

//= i32 RegOpenKeyExW(i32, wstr, i32, i32, ptr) = x_RegOpenKeyExA
//= i32 ShellExecuteW(i32, wstr, wstr, wstr, wstr, i32) = x_ShellExecuteA

//= i32 RegQueryValueExW(i32, wstr, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_RegQueryValueExW(key: u32, name: u32, _r: u32, kind_to: u32, data: u32, size: u32) -> i32 {
    let name = key_name(key, name);
    let Some((kind, value)) = user().registry.get(&name) else { return 2 };
    // Text is kept narrow.
    let value: Vec<u8> = if matches!(*kind, 1 | 2) {
        value.iter().flat_map(|&b| [b, 0]).collect()
    } else {
        value.clone()
    };
    put(kind_to, *kind);
    let room = if size != 0 { read::<u32>(size) } else { 0 };
    put(size, value.len() as u32);
    if data == 0 {
        return 0;
    }
    if (room as usize) < value.len() {
        return 234;
    }
    bytes(data, value.len() as u32).copy_from_slice(&value);
    0
}

// ---- Menus, dialogs and other things there is nothing to show for ----------------

//= i32 UnregisterClassA(ptr, ptr) => 1
//= i32 DeleteMenu(i32, i32, i32) => 1
//= i32 DrawMenuBar(i32) => 1
//= i32 SetMenu(i32, i32) => 1
//= i32 CheckMenuItem(i32, i32, i32) => 0
//= i32 EnableMenuItem(i32, i32, i32) => 0
//= i32 SendDlgItemMessageA(i32, i32, i32, i32, i32) => 0
//= i32 GetDlgItemTextA(i32, i32, ptr, i32) => 0
//= i32 DialogBoxIndirectParamA(ptr, ptr, i32, i32, i32) => 0
//= i32 GetParent(i32) => 0
//= i32 IsWindowVisible(i32) => 1
//= i32 WinHelpA(i32, ptr, i32, i32) => 1
//= i32 MessageBeep(i32) => 1
//= i32 ShellAboutA(i32, ptr, ptr, i32) => 1
//= i32 InitCommonControlsEx(ptr) => 1
//= i32 SetSystemPaletteUse(i32, i32) => 1
//= i32 sndPlaySoundA(ptr, i32) => 1
//= i32 RegQueryValueA(i32, ptr, ptr, ptr) => 2
//= i32 WinExec(ptr, i32) => 31
//= i32 FreeResource(ptr) => 0
//= i32 WritePrivateProfileStringA(ptr, ptr, ptr, ptr) => 1

//= i32 GetPrivateProfileIntA(ptr, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetPrivateProfileIntA(_section: u32, _key: u32, fallback: i32, _file: u32) -> i32 {
    fallback
}

//= i32 LoadStringA(ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_LoadStringA(module: u32, id: u32, to: u32, capacity: u32) -> i32 {
    if capacity == 0 {
        return 0;
    }
    write(to, 0u8);
    // Strings are in tables of sixteen, each with its length first.
    let entry = crate::kernel::x_FindResourceA(module, (id >> 4) + 1, 6);
    if entry == 0 {
        return 0;
    }
    let mut at = crate::kernel::x_LoadResource(module, entry);
    for _ in 0..id & 15 {
        at += 2 + 2 * read::<u16>(at) as u32;
    }
    let length = (read::<u16>(at) as u32).min(capacity - 1);
    for i in 0..length {
        write(to + i, read::<u16>(at + 2 + 2 * i) as u8);
    }
    write(to + length, 0u8);
    length as i32
}

//= i32 GetKeyNameTextA(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetKeyNameTextA(how: u32, to: u32, capacity: u32) -> i32 {
    let name = format!("Key {}", how >> 16 & 0xff);
    put_str(to, capacity, name.as_bytes());
    name.len().min(capacity.saturating_sub(1) as usize) as i32
}

//= i32 lstrcmpA(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_lstrcmpA(a: u32, b: u32) -> i32 {
    cstr(a).cmp(cstr(b)) as i32
}
//= ptr lstrcpynA(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_lstrcpynA(to: u32, from: u32, capacity: u32) -> u32 {
    put_str(to, capacity, cstr(from));
    to
}
