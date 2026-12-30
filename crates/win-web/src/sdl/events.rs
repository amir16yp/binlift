//! Events, the keyboard and the mouse, from what the page has seen.

use super::{pad, render};
use crate::core::{global, *};
use crate::host;
use std::collections::VecDeque;

/// An `SDL_Event`, as words.
pub type Event = [u32; 14];

#[derive(Default)]
struct Input {
    queue: VecDeque<Event>,
    /// `SDL_GetKeyboardState`'s array, by scancode, in the program's memory.
    keys: u32,
    buttons: u32,
    modifiers: u32,
    cursor: (i32, i32),
    /// Where the page last saw the mouse.
    seen: Option<(i32, i32)>,
    /// How often the program has put the cursor somewhere, when it last did,
    /// and whether the page holds the mouse for it.
    warps: (u32, u32),
    held: bool,
    hidden: bool,
    /// Whether the program wants only how the mouse moves, and how far it has
    /// since it last asked.
    relative: bool,
    moved: (i32, i32),
    filter: (u32, u32),
    watches: Vec<(u32, u32)>,
    ignored: std::collections::BTreeSet<u32>,
    registered: u32,
    text_off: bool,
}

fn input() -> &'static mut Input {
    global!(INPUT: Input = Input::default())
}

fn ticks() -> u32 {
    (unsafe { host::blw_now() }) as u32
}

pub fn push(kind: u32, words: &[u32]) {
    let mut e = [0; 14];
    e[0] = kind;
    e[1] = ticks();
    // There is one window.
    e[2] = 1;
    e[2..2 + words.len()].copy_from_slice(words);
    deliver(e);
}

/// Queue an event, unless its kind is ignored or the filter refuses it.
fn deliver(e: Event) -> i32 {
    if input().ignored.contains(&e[0]) {
        return 0;
    }
    let filter = input().filter;
    let watches = input().watches.clone();
    if filter.0 != 0 || !watches.is_empty() {
        let copy = alloc(56);
        write(copy, e);
        let kept = filter.0 == 0 || call(filter.0, &[filter.1, copy]) != 0;
        if kept {
            for (function, data) in watches {
                call(function, &[data, copy]);
            }
        }
        let e: Event = read(copy);
        free(copy);
        if !kept {
            return 0;
        }
        return queue(e);
    }
    queue(e)
}

fn queue(e: Event) -> i32 {
    let q = &mut input().queue;
    if q.len() >= 1024 {
        return super::fail("the event queue is full");
    }
    q.push_back(e);
    changed();
    1
}

/// SDL's scancodes of those of the PC, from 0 and from 256.
const SCANCODES: [u16; 89] = [
    0, 41, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 45, 46, 42, 43, 20, 26, 8, 21, 23, 28, 24, 12, 18, 19, 47, 48, 40, 224,
    4, 22, 7, 9, 10, 11, 13, 14, 15, 51, 52, 53, 225, 49, 29, 27, 6, 25, 5, 17, 16, 54, 55, 56, 229, 85, 226, 44, 57, 58,
    59, 60, 61, 62, 63, 64, 65, 66, 67, 72, 71, 95, 96, 97, 86, 92, 93, 94, 87, 89, 90, 91, 98, 99, 0, 0, 100, 68, 69,
];
const EXTENDED: [(u32, u16); 18] = [
    (28, 88), (29, 228), (53, 84), (55, 70), (56, 230), (69, 83), (71, 74), (72, 82), (73, 75), (75, 80), (77, 79),
    (79, 77), (80, 81), (81, 78), (82, 73), (83, 76), (91, 227), (92, 231),
];

fn scancode(scan: u32) -> u32 {
    match scan.checked_sub(256) {
        Some(s) => EXTENDED.iter().find(|e| e.0 == s).map_or(if s == 93 { 101 } else { 0 }, |e| e.1 as u32),
        None => SCANCODES.get(scan as usize).map_or(0, |&s| s as u32),
    }
}

/// The key that a scancode is on a US keyboard.
pub fn keycode(code: u32) -> u32 {
    const DIGITS: &[u8] = b"1234567890";
    const MARKS: &[u8] = b"-=[]\\\\;'`,./";
    match code {
        4..=29 => b'a' as u32 + code - 4,
        30..=39 => DIGITS[code as usize - 30] as u32,
        40 => 13,
        41 => 27,
        42 => 8,
        43 => 9,
        44 => 32,
        45..=56 => MARKS[code as usize - 45] as u32,
        76 => 127,
        0 => 0,
        _ => code | 1 << 30,
    }
}

/// The bit of `SDL_Keymod` that the key of a scancode holds.
fn modifier(code: u32) -> u32 {
    match code {
        225 => 1,
        229 => 2,
        224 => 0x40,
        228 => 0x80,
        226 => 0x100,
        230 => 0x200,
        _ => 0,
    }
}

pub fn keyboard() -> u32 {
    if input().keys == 0 {
        input().keys = alloc(512);
    }
    input().keys
}

fn key(down: bool, character: u32, scan: u32) {
    let code = scancode(scan);
    if code == 0 {
        return;
    }
    let state = keyboard() + code;
    let was = read::<u8>(state) != 0;
    write(state, down as u8);
    let i = input();
    if down {
        i.modifiers |= modifier(code);
        // Caps Lock and Num Lock stay until pressed again.
        if !was && code == 57 {
            i.modifiers ^= 0x2000;
        }
        if !was && code == 83 {
            i.modifiers ^= 0x1000;
        }
    } else {
        i.modifiers &= !modifier(code);
    }
    let modifiers = i.modifiers;
    let repeated = (down && was) as u32;
    push(if down { 0x300 } else { 0x301 }, &[1, down as u32 | repeated << 8, code, keycode(code), modifiers]);
    // Text, unless a shortcut is being pressed.
    if down && !input().text_off && character >= 32 && character != 127 && modifiers & 0x3c0 == 0 {
        if let Some(c) = char::from_u32(character) {
            let mut utf8 = [0u8; 4];
            c.encode_utf8(&mut utf8);
            push(0x303, &[1, u32::from_le_bytes(utf8)]);
        }
    }
}

/// Games put the cursor back where it was, over and over, and see how far it
/// has strayed. The page holds the mouse for those.
fn warping() -> bool {
    let i = input();
    i.warps.0 >= 3 && ticks().wrapping_sub(i.warps.1) < 500
}

fn moved(to: (i32, i32), relative: Option<(i32, i32)>) {
    let (width, height) = render::size();
    let i = input();
    let (dx, dy) = relative.unwrap_or_else(|| {
        let from = i.seen.unwrap_or(to);
        (to.0 - from.0, to.1 - from.1)
    });
    i.seen = relative.is_none().then_some(to);
    i.moved = (i.moved.0 + dx, i.moved.1 + dy);
    let next = if relative.is_some() || warping() { (i.cursor.0 + dx, i.cursor.1 + dy) } else { to };
    i.cursor = (next.0.clamp(0, (width - 1).max(0)), next.1.clamp(0, (height - 1).max(0)));
    let (x, y, buttons) = (i.cursor.0, i.cursor.1, i.buttons);
    if (dx, dy) != (0, 0) {
        push(0x400, &[1, 0, buttons, x as u32, y as u32, dx as u32, dy as u32]);
    }
}

/// Take what the page has seen.
pub fn pump() {
    if input().held && !warping() && !input().relative {
        input().held = false;
        unsafe { host::blw_mouse(0) };
    }
    let mut e = [0u32; 4];
    while unsafe { host::blw_event(e.as_mut_ptr()) } != 0 {
        match e[0] {
            1 | 2 => key(e[0] == 1, e[2], e[3]),
            // While the page holds the mouse it cannot say where it is.
            3 if e[1] as i32 != -1 => moved((e[1] as i32, e[2] as i32), None),
            8 => moved((0, 0), Some((e[1] as i32, e[2] as i32))),
            4 | 5 => {
                let down = e[0] == 4;
                if e[1] as i32 != -1 {
                    moved((e[1] as i32, e[2] as i32), None);
                }
                // The page counts from the left, SDL from 1.
                let button = e[3] + 1;
                let i = input();
                let bit = 1 << (button - 1);
                i.buttons = if down { i.buttons | bit } else { i.buttons & !bit };
                let (x, y) = i.cursor;
                let detail = button | (down as u32) << 8 | 1 << 16;
                push(if down { 0x401 } else { 0x402 }, &[1, 0, detail, x as u32, y as u32]);
            }
            6 => {
                let turned = (e[1] as u16 as i16).signum() as i32;
                push(0x403, &[1, 0, 0, turned as u32, 0]);
            }
            7 => {
                if e[1] == 0 {
                    bytes(keyboard(), 512).fill(0);
                    input().modifiers &= 0x3000;
                    input().buttons = 0;
                }
                // Focus gained or lost.
                push(0x200, &[1, if e[1] != 0 { 12 } else { 13 }, 0, 0]);
            }
            9 => pad::seen(e[1], e[2], e[3]),
            _ => {}
        }
    }
}

//= void SDL_PumpEvents()
#[no_mangle]
pub extern "C" fn x_SDL_PumpEvents() {
    pump();
}

fn take(to: u32) -> bool {
    pump();
    if to == 0 {
        return !input().queue.is_empty();
    }
    let Some(e) = input().queue.pop_front() else { return false };
    write(to, e);
    true
}

//= i32 SDL_PollEvent(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_PollEvent(to: u32) -> i32 {
    let got = take(to);
    if !got {
        yield_now();
    }
    got as i32
}

//= i32 SDL_WaitEventTimeout(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_WaitEventTimeout(to: u32, milliseconds: i32) -> i32 {
    let end = unsafe { host::blw_now() } + milliseconds as f64;
    loop {
        if take(to) {
            return 1;
        }
        let left = end - unsafe { host::blw_now() };
        if milliseconds >= 0 && left <= 0.0 {
            return 0;
        }
        // The page's events do not wake a thread, so look again soon.
        wait(if milliseconds < 0 { 4.0 } else { left.min(4.0) });
    }
}

//= i32 SDL_WaitEvent(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_WaitEvent(to: u32) -> i32 {
    x_SDL_WaitEventTimeout(to, -1)
}

//= i32 SDL_PushEvent(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_PushEvent(from: u32) -> i32 {
    let mut e: Event = read(from);
    e[1] = ticks();
    deliver(e)
}

//= i32 SDL_PeepEvents(ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_PeepEvents(events: u32, count: i32, action: i32, first: u32, last: u32) -> i32 {
    let fits = |e: &Event| e[0] >= first && e[0] <= last;
    match action {
        // Add.
        0 => (0..count.max(0) as u32).map(|i| queue(read(events + 56 * i)).max(0)).sum(),
        // Look, or take.
        1 | 2 => {
            let room = if events == 0 { i32::MAX } else { count.max(0) };
            let (mut n, mut i) = (0, 0);
            while n < room && i < input().queue.len() {
                let e = input().queue[i];
                if !fits(&e) {
                    i += 1;
                    continue;
                }
                if events != 0 {
                    write(events + 56 * n as u32, e);
                }
                n += 1;
                if action == 2 && events != 0 {
                    input().queue.remove(i);
                } else {
                    i += 1;
                }
            }
            n
        }
        _ => super::fail("there is no such thing to do with events"),
    }
}

//= i32 SDL_HasEvents(i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_HasEvents(first: u32, last: u32) -> i32 {
    input().queue.iter().any(|e| e[0] >= first && e[0] <= last) as i32
}
//= i32 SDL_HasEvent(i32)
#[no_mangle]
pub extern "C" fn x_SDL_HasEvent(kind: u32) -> i32 {
    x_SDL_HasEvents(kind, kind)
}
//= void SDL_FlushEvents(i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_FlushEvents(first: u32, last: u32) {
    pump();
    input().queue.retain(|e| e[0] < first || e[0] > last);
}
//= void SDL_FlushEvent(i32)
#[no_mangle]
pub extern "C" fn x_SDL_FlushEvent(kind: u32) {
    x_SDL_FlushEvents(kind, kind);
}

//= i32 SDL_EventState(i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_EventState(kind: u32, state: i32) -> i32 {
    let was = !input().ignored.contains(&kind) as i32;
    match state {
        0 => {
            input().ignored.insert(kind);
            input().queue.retain(|e| e[0] != kind);
        }
        1 => {
            input().ignored.remove(&kind);
        }
        _ => {}
    }
    was
}

//= void SDL_SetEventFilter(i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetEventFilter(function: u32, data: u32) {
    input().filter = (function, data);
}
//= i32 SDL_GetEventFilter(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetEventFilter(function: u32, data: u32) -> i32 {
    let f = input().filter;
    put(function, f.0);
    put(data, f.1);
    (f.0 != 0) as i32
}
//= void SDL_FilterEvents(i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_FilterEvents(function: u32, data: u32) {
    let all: Vec<Event> = input().queue.drain(..).collect();
    let copy = alloc(56);
    for e in all {
        write(copy, e);
        if call(function, &[data, copy]) != 0 {
            input().queue.push_back(read(copy));
        }
    }
    free(copy);
}
//= void SDL_AddEventWatch(i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_AddEventWatch(function: u32, data: u32) {
    input().watches.push((function, data));
}
//= void SDL_DelEventWatch(i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_DelEventWatch(function: u32, data: u32) {
    if let Some(i) = input().watches.iter().position(|&w| w == (function, data)) {
        input().watches.remove(i);
    }
}
//= i32 SDL_RegisterEvents(i32)
#[no_mangle]
pub extern "C" fn x_SDL_RegisterEvents(count: i32) -> i32 {
    let first = 0x8000 + input().registered;
    if count <= 0 || first + count as u32 > 0xffff {
        return -1;
    }
    input().registered += count as u32;
    first as i32
}

//= void SDL_StartTextInput()
#[no_mangle]
pub extern "C" fn x_SDL_StartTextInput() {
    input().text_off = false;
}
//= void SDL_StopTextInput()
#[no_mangle]
pub extern "C" fn x_SDL_StopTextInput() {
    input().text_off = true;
}
//= i32 SDL_IsTextInputActive()
#[no_mangle]
pub extern "C" fn x_SDL_IsTextInputActive() -> i32 {
    !input().text_off as i32
}
//= void SDL_SetTextInputRect(ptr) => 0
//= i32 SDL_HasScreenKeyboardSupport() => 0
//= i32 SDL_IsScreenKeyboardShown(ptr) => 0

// ---- Keys and their names ----------------------------------------------------

/// The names of the scancodes, in runs from a first one.
const NAMES: [(u32, &[&str]); 5] = [
    (4, &[
        "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V",
        "W", "X", "Y", "Z", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "Return", "Escape", "Backspace", "Tab",
        "Space", "-", "=", "[", "]", "\\", "#", ";", "'", "`", ",", ".", "/", "CapsLock", "F1", "F2", "F3", "F4", "F5",
        "F6", "F7", "F8", "F9", "F10", "F11", "F12", "PrintScreen", "ScrollLock", "Pause", "Insert", "Home", "PageUp",
        "Delete", "End", "PageDown", "Right", "Left", "Down", "Up", "Numlock", "Keypad /", "Keypad *", "Keypad -",
        "Keypad +", "Keypad Enter", "Keypad 1", "Keypad 2", "Keypad 3", "Keypad 4", "Keypad 5", "Keypad 6", "Keypad 7",
        "Keypad 8", "Keypad 9", "Keypad 0", "Keypad .",
    ]),
    (101, &["Application"]),
    (224, &["Left Ctrl", "Left Shift", "Left Alt", "Left GUI", "Right Ctrl", "Right Shift", "Right Alt", "Right GUI"]),
    (100, &[""]),
    (103, &["Keypad ="]),
];

fn name_of(code: u32) -> &'static str {
    NAMES.iter().find_map(|(first, all)| all.get(code.checked_sub(*first)? as usize)).copied().unwrap_or("")
}

fn scancode_of(key: u32) -> u32 {
    if key & 1 << 30 != 0 {
        key & !(1 << 30)
    } else {
        (1..232).find(|&c| keycode(c) == key).unwrap_or(0)
    }
}

//= i32 SDL_GetKeyFromScancode(i32)
#[no_mangle]
pub extern "C" fn x_SDL_GetKeyFromScancode(code: u32) -> i32 {
    keycode(code) as i32
}
//= i32 SDL_GetScancodeFromKey(i32)
#[no_mangle]
pub extern "C" fn x_SDL_GetScancodeFromKey(key: u32) -> i32 {
    scancode_of(key) as i32
}
//= ptr SDL_GetScancodeName(i32)
#[no_mangle]
pub extern "C" fn x_SDL_GetScancodeName(code: u32) -> u32 {
    super::constant(name_of(code))
}
//= ptr SDL_GetKeyName(i32)
#[no_mangle]
pub extern "C" fn x_SDL_GetKeyName(key: u32) -> u32 {
    super::constant(name_of(scancode_of(key)))
}
//= i32 SDL_GetScancodeFromName(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetScancodeFromName(name: u32) -> i32 {
    let name = String::from_utf8_lossy(cstr(name)).into_owned();
    let found = (1..232).find(|&c| !name.is_empty() && name_of(c).eq_ignore_ascii_case(&name));
    found.map_or_else(|| super::fail("there is no key of that name") * 0, |c| c as i32)
}
//= i32 SDL_GetKeyFromName(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetKeyFromName(name: u32) -> i32 {
    keycode(x_SDL_GetScancodeFromName(name) as u32) as i32
}

//= ptr SDL_GetKeyboardState(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetKeyboardState(count: u32) -> u32 {
    put(count, 512i32);
    keyboard()
}
//= i32 SDL_GetModState()
#[no_mangle]
pub extern "C" fn x_SDL_GetModState() -> i32 {
    input().modifiers as i32
}
//= void SDL_SetModState(i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetModState(modifiers: u32) {
    input().modifiers = modifiers;
}

// ---- The mouse ---------------------------------------------------------------

//= i32 SDL_GetMouseState(ptr, ptr)
//= i32 SDL_GetGlobalMouseState(ptr, ptr) = x_SDL_GetMouseState
#[no_mangle]
pub extern "C" fn x_SDL_GetMouseState(x: u32, y: u32) -> i32 {
    pump();
    let i = input();
    put(x, i.cursor.0);
    put(y, i.cursor.1);
    i.buttons as i32
}
//= i32 SDL_GetRelativeMouseState(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetRelativeMouseState(x: u32, y: u32) -> i32 {
    pump();
    let i = input();
    put(x, i.moved.0);
    put(y, i.moved.1);
    i.moved = (0, 0);
    i.buttons as i32
}
//= i32 SDL_SetRelativeMouseMode(i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetRelativeMouseMode(on: i32) -> i32 {
    let i = input();
    i.relative = on != 0;
    i.held = on != 0;
    i.moved = (0, 0);
    unsafe { host::blw_mouse((on != 0) as u32) };
    0
}
//= i32 SDL_GetRelativeMouseMode()
#[no_mangle]
pub extern "C" fn x_SDL_GetRelativeMouseMode() -> i32 {
    input().relative as i32
}
//= i32 SDL_CaptureMouse(i32) => 0

//= void SDL_WarpMouseInWindow(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_WarpMouseInWindow(_window: u32, x: i32, y: i32) {
    pump();
    let now = ticks();
    let i = input();
    i.warps = (if now.wrapping_sub(i.warps.1) < 500 { i.warps.0.saturating_add(1) } else { 1 }, now);
    i.cursor = (x, y);
    if warping() && !i.held {
        i.held = true;
        unsafe { host::blw_mouse(1) };
    }
}
//= i32 SDL_WarpMouseGlobal(i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_WarpMouseGlobal(x: i32, y: i32) -> i32 {
    x_SDL_WarpMouseInWindow(0, x, y);
    0
}

//= i32 SDL_ShowCursor(i32)
#[no_mangle]
pub extern "C" fn x_SDL_ShowCursor(toggle: i32) -> i32 {
    let i = input();
    if toggle >= 0 && i.hidden != (toggle == 0) {
        i.hidden = toggle == 0;
        unsafe { host::blw_cursor(!i.hidden as u32) };
    }
    !i.hidden as i32
}

// ---- Touch and gestures, of which there are none -----------------------------

//= i32 SDL_GetNumTouchDevices() => 0
//= q64 SDL_GetTouchDevice(i32) => 0
//= i32 SDL_GetNumTouchFingers(q64) => 0
//= ptr SDL_GetTouchFinger(q64, i32) => 0
//= i32 SDL_RecordGesture(q64) => 0
//= i32 SDL_LoadDollarTemplates(q64, ptr) => -1
//= i32 SDL_SaveAllDollarTemplates(ptr) => 0
//= i32 SDL_SaveDollarTemplate(q64, ptr) => 0
// ---- Later additions ---------------------------------------------------------

//= void SDL_ResetKeyboard()
#[no_mangle]
pub extern "C" fn x_SDL_ResetKeyboard() {
    bytes(keyboard(), 512).fill(0);
    input().modifiers = 0;
}
//= void SDL_ClearComposition() => 0
//= i32 SDL_IsTextInputShown() => 0
//= i32 SDL_GetTouchDeviceType(q64) => -1
//= ptr SDL_GetTouchName(i32) => 0
