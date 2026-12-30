//! SDL 2 in a browser, in place of the `SDL2.dll` that a program brings. Its
//! functions are `cdecl`.

pub mod audio;
pub mod events;
pub mod pad;
pub mod render;
pub mod rwops;
mod stdlib;
pub mod surface;
pub mod system;
pub mod thread;
pub mod video;

use crate::core::{global, *};
use crate::host::{self, log};

#[derive(Default)]
struct Sdl {
    /// The subsystems that were initialised.
    inited: u32,
    /// `SDL_GetError`'s text.
    error: u32,
}

fn sdl() -> &'static mut Sdl {
    global!(SDL: Sdl = Sdl::default())
}

/// Keep what went wrong for `SDL_GetError`, and return SDL's failure.
pub fn fail(what: &str) -> i32 {
    put_str(error_text(), 1024, what.as_bytes());
    log(&format!("binlift: SDL: {what}"));
    -1
}

/// What the browser has nothing for.
pub fn unsupported(what: &str) -> i32 {
    fail(&format!("{what} is not supported in a browser"))
}

fn error_text() -> u32 {
    if sdl().error == 0 {
        sdl().error = alloc(1024);
    }
    sdl().error
}

/// A string that stays for as long as the program, the same each time.
pub fn constant(text: &str) -> u32 {
    let all = global!(TEXTS: std::collections::BTreeMap<String, u32> = Default::default());
    *all.entry(text.to_string()).or_insert_with(|| copy(text.as_bytes()))
}

/// A string of the program's own, which it frees with `SDL_free`.
pub fn copy(text: &[u8]) -> u32 {
    let to = alloc(text.len() as u32 + 1);
    bytes(to, text.len() as u32).copy_from_slice(text);
    to
}

//= i32 SDL_Init(i32)
//= i32 SDL_InitSubSystem(i32) = x_SDL_Init
#[no_mangle]
pub extern "C" fn x_SDL_Init(flags: u32) -> i32 {
    sdl().inited |= flags;
    // Video brings events, and a game controller joysticks.
    if flags & 0x20 != 0 {
        sdl().inited |= 0x4000;
    }
    if flags & 0x2000 != 0 {
        sdl().inited |= 0x4200;
    }
    0
}

//= i32 SDL_WasInit(i32)
#[no_mangle]
pub extern "C" fn x_SDL_WasInit(flags: u32) -> i32 {
    (sdl().inited & if flags == 0 { u32::MAX } else { flags }) as i32
}

//= void SDL_QuitSubSystem(i32)
#[no_mangle]
pub extern "C" fn x_SDL_QuitSubSystem(flags: u32) {
    sdl().inited &= !flags;
    if flags & 0x10 != 0 {
        audio::x_SDL_AudioQuit();
    }
}

//= void SDL_Quit()
#[no_mangle]
pub extern "C" fn x_SDL_Quit() {
    audio::x_SDL_AudioQuit();
    sdl().inited = 0;
}

//= void SDL_SetMainReady()
#[no_mangle]
pub extern "C" fn x_SDL_SetMainReady() {}

//= ptr SDL_GetError()
#[no_mangle]
pub extern "C" fn x_SDL_GetError() -> u32 {
    error_text()
}

//= void SDL_ClearError()
#[no_mangle]
pub extern "C" fn x_SDL_ClearError() {
    write(error_text(), 0u8);
}

//= i32 SDL_SetError(ptr, va)
#[no_mangle]
pub extern "C" fn x_SDL_SetError(format: u32, arguments: u32) -> i32 {
    let s = crate::text::format(cstr(format), arguments);
    put_str(error_text(), 1024, &s);
    -1
}

//= i32 SDL_Error(i32)
#[no_mangle]
pub extern "C" fn x_SDL_Error(code: i32) -> i32 {
    let what = match code {
        0 => "Out of memory",
        1 => "Error reading from datastream",
        2 => "Error writing to datastream",
        3 => "Error seeking in datastream",
        _ => "That operation is not supported",
    };
    put_str(error_text(), 1024, what.as_bytes());
    -1
}

//= i32 SDL_GetTicks()
#[no_mangle]
pub extern "C" fn x_SDL_GetTicks() -> i32 {
    unsafe { host::blw_now() as u32 as i32 }
}

//= q64 SDL_GetPerformanceCounter()
#[no_mangle]
pub extern "C" fn x_SDL_GetPerformanceCounter() -> i64 {
    unsafe { (host::blw_now() * 1000.0) as i64 }
}

//= q64 SDL_GetPerformanceFrequency()
#[no_mangle]
pub extern "C" fn x_SDL_GetPerformanceFrequency() -> i64 {
    1_000_000
}

//= void SDL_Delay(i32)
#[no_mangle]
pub extern "C" fn x_SDL_Delay(milliseconds: u32) {
    crate::kernel::x_Sleep(milliseconds);
}

//= i32 SDL_ShowSimpleMessageBox(i32, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_ShowSimpleMessageBox(_flags: u32, title: u32, message: u32, _window: u32) -> i32 {
    crate::user::x_MessageBoxA(0, message, title, 0);
    0
}

/// The page cannot ask: the answer is the button that Return would press.
//= i32 SDL_ShowMessageBox(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_ShowMessageBox(data: u32, chosen: u32) -> i32 {
    crate::user::x_MessageBoxA(0, read(data + 12), read(data + 8), 0);
    let (count, buttons): (u32, u32) = (read(data + 16), read(data + 20));
    let button = (0..count).map(|i| buttons + 12 * i).find(|&b| read::<u32>(b) & 1 != 0);
    put(chosen, button.or((count > 0).then_some(buttons)).map_or(-1, |b| read::<i32>(b + 4)));
    0
}
