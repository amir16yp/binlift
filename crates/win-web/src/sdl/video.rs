//! The window, which is the page's canvas; the display, cursors, the clipboard
//! and OpenGL, which is that of `gl.rs`.

use super::{events, fail, render, surface, unsupported};
use crate::core::{global, *};
use crate::host;
use crate::user::SCREEN;
use std::collections::BTreeMap;

const FULLSCREEN: u32 = 1;
const OPENGL: u32 = 2;
const SHOWN: u32 = 4;
const HIDDEN: u32 = 8;
const BORDERLESS: u32 = 0x10;
const MINIMIZED: u32 = 0x40;
const MAXIMIZED: u32 = 0x80;
const GRABBED: u32 = 0x100;
const FOCUS: u32 = 0x200 | 0x400;
const FULLSCREEN_DESKTOP: u32 = 0x1001;

#[derive(Default)]
pub struct Video {
    pub window: u32,
    flags: u32,
    pub width: i32,
    pub height: i32,
    position: (i32, i32),
    least: (i32, i32),
    most: (i32, i32),
    title: u32,
    data: BTreeMap<Vec<u8>, u32>,
    mode: Option<[u32; 5]>,
    /// The surface that stands for the window.
    surface: u32,
    brightness: Option<f32>,
    gamma: u32,
    saver_off: bool,
    clipboard: Vec<u8>,
    attributes: BTreeMap<u32, i32>,
    context: u32,
    interval: i32,
    cursor: u32,
    default_cursor: u32,
}

pub fn video() -> &'static mut Video {
    global!(VIDEO: Video = Video { brightness: None, interval: 1, ..Default::default() })
}

/// The size of the window, if `handle` is SDL's, for those who ask Windows.
pub fn size_of(handle: u32) -> Option<(i32, i32)> {
    (handle != 0 && handle == video().window).then(render::size)
}

fn window_event(event: u32, a: i32, b: i32) {
    events::push(0x200, &[1, event, a as u32, b as u32]);
}

// ---- Drivers and displays ----------------------------------------------------

//= i32 SDL_VideoInit(ptr) => 0
//= void SDL_VideoQuit()
#[no_mangle]
pub extern "C" fn x_SDL_VideoQuit() {
    let window = video().window;
    x_SDL_DestroyWindow(window);
}
//= i32 SDL_GetNumVideoDrivers() => 1
//= ptr SDL_GetVideoDriver(i32)
#[no_mangle]
pub extern "C" fn x_SDL_GetVideoDriver(index: i32) -> u32 {
    if index == 0 {
        super::constant("windows")
    } else {
        0
    }
}
//= ptr SDL_GetCurrentVideoDriver()
#[no_mangle]
pub extern "C" fn x_SDL_GetCurrentVideoDriver() -> u32 {
    super::constant("windows")
}

//= i32 SDL_GetNumVideoDisplays() => 1
//= ptr SDL_GetDisplayName(i32)
#[no_mangle]
pub extern "C" fn x_SDL_GetDisplayName(_display: i32) -> u32 {
    super::constant("Browser")
}
//= i32 SDL_GetDisplayBounds(i32, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetDisplayBounds(_display: i32, to: u32) -> i32 {
    put(to, [0, 0, SCREEN.0, SCREEN.1]);
    0
}

const SIZES: [(u32, u32); 3] = [(1024, 768), (800, 600), (640, 480)];
const XRGB: u32 = surface::XRGB8888;

fn put_mode(to: u32, (width, height): (u32, u32)) -> i32 {
    put(to, [XRGB, width, height, 60, 0]);
    0
}

//= i32 SDL_GetNumDisplayModes(i32) => 3
//= i32 SDL_GetDisplayMode(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetDisplayMode(_display: i32, index: i32, to: u32) -> i32 {
    match SIZES.get(index as usize) {
        Some(&size) => put_mode(to, size),
        None => fail("there is no such display mode"),
    }
}
//= i32 SDL_GetDesktopDisplayMode(i32, ptr)
//= i32 SDL_GetCurrentDisplayMode(i32, ptr) = x_SDL_GetDesktopDisplayMode
#[no_mangle]
pub extern "C" fn x_SDL_GetDesktopDisplayMode(_display: i32, to: u32) -> i32 {
    put_mode(to, (SCREEN.0 as u32, SCREEN.1 as u32))
}
//= ptr SDL_GetClosestDisplayMode(i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetClosestDisplayMode(_display: i32, wanted: u32, to: u32) -> u32 {
    let (width, height): (u32, u32) = (read(wanted + 4), read(wanted + 8));
    // The smallest that is large enough, or the one that was asked for.
    let found = SIZES.iter().rev().find(|s| s.0 >= width && s.1 >= height).copied().unwrap_or((width, height));
    put_mode(to, found);
    to
}

// ---- The window --------------------------------------------------------------

//= ptr SDL_CreateWindow(ptr, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_CreateWindow(title: u32, _x: i32, _y: i32, width: i32, height: i32, flags: u32) -> u32 {
    let v = video();
    if v.window != 0 {
        fail("there is one window");
        return 0;
    }
    v.window = alloc(4);
    v.title = super::copy(cstr(title));
    v.flags = flags & !HIDDEN | SHOWN | FOCUS;
    if flags & HIDDEN != 0 {
        v.flags = flags & !SHOWN | HIDDEN;
    }
    let full = flags & FULLSCREEN_DESKTOP != 0;
    (v.width, v.height) = if full && (width <= 0 || height <= 0) { SCREEN } else { (width.max(1), height.max(1)) };
    let window = v.window;
    render::redraw();
    if flags & HIDDEN == 0 {
        // Shown, and in front of all.
        window_event(1, 0, 0);
        window_event(3, 0, 0);
        window_event(12, 0, 0);
    }
    window
}

//= ptr SDL_CreateWindowFrom(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_CreateWindowFrom(_native: u32) -> u32 {
    let title = super::constant("");
    x_SDL_CreateWindow(title, 0, 0, SCREEN.0, SCREEN.1, 0)
}

//= i32 SDL_CreateWindowAndRenderer(i32, i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_CreateWindowAndRenderer(width: i32, height: i32, flags: u32, window: u32, renderer: u32) -> i32 {
    let (width, height) = if width <= 0 || height <= 0 { SCREEN } else { (width, height) };
    let w = x_SDL_CreateWindow(super::constant(""), 0, 0, width, height, flags);
    if w == 0 {
        return -1;
    }
    put(window, w);
    let r = render::x_SDL_CreateRenderer(w, -1, 0);
    put(renderer, r);
    if r == 0 {
        -1
    } else {
        0
    }
}

//= void SDL_DestroyWindow(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_DestroyWindow(window: u32) {
    let v = video();
    if window == 0 || window != v.window {
        return;
    }
    let renderer = render::x_SDL_GetRenderer(window);
    render::x_SDL_DestroyRenderer(renderer);
    let v = video();
    surface::x_SDL_FreeSurface(v.surface);
    free(v.title);
    v.surface = 0;
    v.data.clear();
    v.window = 0;
    free(window);
}

//= ptr SDL_GetWindowFromID(i32)
#[no_mangle]
pub extern "C" fn x_SDL_GetWindowFromID(id: u32) -> u32 {
    if id == 1 {
        video().window
    } else {
        0
    }
}
//= i32 SDL_GetWindowID(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetWindowID(window: u32) -> i32 {
    (window != 0 && window == video().window) as i32
}
//= i32 SDL_GetWindowDisplayIndex(ptr) => 0
//= i32 SDL_GetWindowPixelFormat(ptr) => 370546692

//= void SDL_SetWindowTitle(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SetWindowTitle(_window: u32, title: u32) {
    let new = super::copy(cstr(title));
    free(video().title);
    video().title = new;
}
//= ptr SDL_GetWindowTitle(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetWindowTitle(_window: u32) -> u32 {
    video().title
}
/// The page has its own icon.
//= void SDL_SetWindowIcon(ptr, ptr) => 0

//= ptr SDL_SetWindowData(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetWindowData(_window: u32, name: u32, value: u32) -> u32 {
    let key = cstr(name).to_vec();
    video().data.insert(key, value).unwrap_or(0)
}
//= ptr SDL_GetWindowData(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetWindowData(_window: u32, name: u32) -> u32 {
    video().data.get(cstr(name)).copied().unwrap_or(0)
}

//= void SDL_SetWindowPosition(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetWindowPosition(_window: u32, x: i32, y: i32) {
    video().position = (x, y);
}
//= void SDL_GetWindowPosition(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetWindowPosition(_window: u32, x: u32, y: u32) {
    put(x, 0i32);
    put(y, 0i32);
}
//= void SDL_SetWindowSize(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetWindowSize(_window: u32, width: i32, height: i32) {
    let v = video();
    if width > 0 && height > 0 && (width, height) != (v.width, v.height) {
        (v.width, v.height) = (width, height);
        surface::x_SDL_FreeSurface(v.surface);
        v.surface = 0;
        window_event(6, width, height);
        window_event(5, width, height);
    }
}
//= void SDL_GetWindowSize(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetWindowSize(_window: u32, width: u32, height: u32) {
    let (w, h) = render::size();
    put(width, w);
    put(height, h);
}
//= void SDL_SetWindowMinimumSize(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetWindowMinimumSize(_window: u32, width: i32, height: i32) {
    video().least = (width, height);
}
//= void SDL_SetWindowMaximumSize(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetWindowMaximumSize(_window: u32, width: i32, height: i32) {
    video().most = (width, height);
}
//= void SDL_GetWindowMinimumSize(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetWindowMinimumSize(_window: u32, width: u32, height: u32) {
    put(width, video().least.0);
    put(height, video().least.1);
}
//= void SDL_GetWindowMaximumSize(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetWindowMaximumSize(_window: u32, width: u32, height: u32) {
    put(width, video().most.0);
    put(height, video().most.1);
}

//= i32 SDL_GetWindowFlags(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetWindowFlags(_window: u32) -> i32 {
    video().flags as i32
}
fn flag(set: u32, clear: u32) {
    let v = video();
    v.flags = v.flags & !clear | set;
}
//= void SDL_ShowWindow(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_ShowWindow(_window: u32) {
    flag(SHOWN, HIDDEN);
    window_event(1, 0, 0);
    window_event(3, 0, 0);
}
//= void SDL_HideWindow(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_HideWindow(_window: u32) {
    flag(HIDDEN, SHOWN);
    window_event(2, 0, 0);
}
//= void SDL_RaiseWindow(ptr) => 0
//= void SDL_MaximizeWindow(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_MaximizeWindow(_window: u32) {
    flag(MAXIMIZED, MINIMIZED);
    window_event(8, 0, 0);
}
//= void SDL_MinimizeWindow(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_MinimizeWindow(_window: u32) {
    flag(MINIMIZED, MAXIMIZED);
    window_event(7, 0, 0);
}
//= void SDL_RestoreWindow(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RestoreWindow(_window: u32) {
    flag(0, MINIMIZED | MAXIMIZED);
    window_event(9, 0, 0);
}
//= void SDL_SetWindowBordered(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetWindowBordered(_window: u32, bordered: i32) {
    flag(if bordered == 0 { BORDERLESS } else { 0 }, BORDERLESS);
}
//= i32 SDL_SetWindowFullscreen(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetWindowFullscreen(_window: u32, flags: u32) -> i32 {
    flag(flags & FULLSCREEN_DESKTOP, FULLSCREEN_DESKTOP | FULLSCREEN);
    0
}
//= i32 SDL_SetWindowDisplayMode(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SetWindowDisplayMode(_window: u32, mode: u32) -> i32 {
    video().mode = (mode != 0).then(|| read(mode));
    0
}
//= i32 SDL_GetWindowDisplayMode(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetWindowDisplayMode(_window: u32, to: u32) -> i32 {
    let v = video();
    put(to, v.mode.unwrap_or([XRGB, v.width as u32, v.height as u32, 60, 0]));
    0
}

//= void SDL_SetWindowGrab(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetWindowGrab(_window: u32, grab: i32) {
    flag(if grab != 0 { GRABBED } else { 0 }, GRABBED);
}
//= i32 SDL_GetWindowGrab(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetWindowGrab(_window: u32) -> i32 {
    (video().flags & GRABBED != 0) as i32
}
//= ptr SDL_GetGrabbedWindow()
#[no_mangle]
pub extern "C" fn x_SDL_GetGrabbedWindow() -> u32 {
    let v = video();
    if v.flags & GRABBED != 0 {
        v.window
    } else {
        0
    }
}
//= ptr SDL_GetKeyboardFocus()
//= ptr SDL_GetMouseFocus() = x_SDL_GetKeyboardFocus
#[no_mangle]
pub extern "C" fn x_SDL_GetKeyboardFocus() -> u32 {
    video().window
}

//= i32 SDL_SetWindowHitTest(ptr, i32, i32) => -1
/// There is no window of the system's to tell of.
//= i32 SDL_GetWindowWMInfo(ptr, ptr) => 0

//= ptr SDL_CreateShapedWindow(ptr, i32, i32, i32, i32, i32) => 0
//= i32 SDL_SetWindowShape(ptr, ptr, ptr) => -1
//= i32 SDL_GetShapedWindowMode(ptr, ptr) => -1
//= i32 SDL_IsShapedWindow(ptr) => 0

// ---- The window's own surface ------------------------------------------------

//= ptr SDL_GetWindowSurface(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetWindowSurface(window: u32) -> u32 {
    if window == 0 || window != video().window {
        fail("that is no window");
        return 0;
    }
    if video().surface == 0 {
        video().surface = surface::make(video().width, video().height, XRGB);
    }
    video().surface
}
//= i32 SDL_UpdateWindowSurface(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_UpdateWindowSurface(_window: u32) -> i32 {
    let at = video().surface;
    if at == 0 {
        return fail("the window has no surface");
    }
    let s = surface::shape(at);
    let pixels = unsafe { std::slice::from_raw_parts(s.pixels as usize as *const u32, (s.width * s.height) as usize) };
    render::show(pixels, s.width, s.height);
    0
}
//= i32 SDL_UpdateWindowSurfaceRects(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_UpdateWindowSurfaceRects(window: u32, _areas: u32, _count: i32) -> i32 {
    x_SDL_UpdateWindowSurface(window)
}

// ---- Brightness --------------------------------------------------------------

fn gamma_ramps() -> u32 {
    if video().gamma == 0 {
        video().gamma = alloc(1536);
        for i in 0..768 {
            write(video().gamma + 2 * i, (i % 256) as u16 * 257);
        }
    }
    video().gamma
}

//= i32 SDL_SetWindowGammaRamp(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SetWindowGammaRamp(_window: u32, red: u32, green: u32, blue: u32) -> i32 {
    let all = gamma_ramps();
    for (i, from) in [red, green, blue].into_iter().enumerate() {
        if from != 0 {
            surface::copy_bytes(all + 512 * i as u32, from, 512);
        }
    }
    unsafe { host::blw_gamma(all as usize as *const u16) };
    0
}
//= i32 SDL_GetWindowGammaRamp(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetWindowGammaRamp(_window: u32, red: u32, green: u32, blue: u32) -> i32 {
    let all = gamma_ramps();
    for (i, to) in [red, green, blue].into_iter().enumerate() {
        if to != 0 {
            surface::copy_bytes(to, all + 512 * i as u32, 512);
        }
    }
    0
}
//= i32 SDL_SetWindowBrightness(ptr, float)
#[no_mangle]
pub extern "C" fn x_SDL_SetWindowBrightness(window: u32, brightness: f32) -> i32 {
    video().brightness = Some(brightness);
    let ramp = alloc(512);
    surface::x_SDL_CalculateGammaRamp(1.0, ramp);
    for i in 0..256 {
        let v = read::<u16>(ramp + 2 * i) as f32 * brightness.max(0.0);
        write(ramp + 2 * i, v.min(65535.0) as u16);
    }
    x_SDL_SetWindowGammaRamp(window, ramp, ramp, ramp);
    free(ramp);
    0
}
//= float SDL_GetWindowBrightness(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetWindowBrightness(_window: u32) -> f32 {
    video().brightness.unwrap_or(1.0)
}

// ---- The screen saver --------------------------------------------------------

//= void SDL_EnableScreenSaver()
#[no_mangle]
pub extern "C" fn x_SDL_EnableScreenSaver() {
    video().saver_off = false;
}
//= void SDL_DisableScreenSaver()
#[no_mangle]
pub extern "C" fn x_SDL_DisableScreenSaver() {
    video().saver_off = true;
}
//= i32 SDL_IsScreenSaverEnabled()
#[no_mangle]
pub extern "C" fn x_SDL_IsScreenSaverEnabled() -> i32 {
    !video().saver_off as i32
}

// ---- Cursors -----------------------------------------------------------------

// The browser's arrow is shown, whatever the cursor's picture.
//= ptr SDL_CreateCursor(ptr, ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_CreateCursor(_data: u32, _mask: u32, _w: i32, _h: i32, _x: i32, _y: i32) -> u32 {
    alloc(4)
}
//= ptr SDL_CreateColorCursor(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_CreateColorCursor(_surface: u32, _x: i32, _y: i32) -> u32 {
    alloc(4)
}
//= ptr SDL_CreateSystemCursor(i32)
#[no_mangle]
pub extern "C" fn x_SDL_CreateSystemCursor(_id: i32) -> u32 {
    alloc(4)
}
//= ptr SDL_GetDefaultCursor()
#[no_mangle]
pub extern "C" fn x_SDL_GetDefaultCursor() -> u32 {
    if video().default_cursor == 0 {
        video().default_cursor = alloc(4);
    }
    video().default_cursor
}
//= ptr SDL_GetCursor()
#[no_mangle]
pub extern "C" fn x_SDL_GetCursor() -> u32 {
    if video().cursor == 0 {
        video().cursor = x_SDL_GetDefaultCursor();
    }
    video().cursor
}
//= void SDL_SetCursor(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SetCursor(cursor: u32) {
    if cursor != 0 {
        video().cursor = cursor;
    }
}
//= void SDL_FreeCursor(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_FreeCursor(cursor: u32) {
    let v = video();
    if cursor != 0 && cursor != v.default_cursor {
        if v.cursor == cursor {
            v.cursor = 0;
        }
        free(cursor);
    }
}

// ---- The clipboard -----------------------------------------------------------

// A page may read the system's only when asked by the player, so the program
// has one of its own.
//= i32 SDL_SetClipboardText(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SetClipboardText(text: u32) -> i32 {
    video().clipboard = cstr(text).to_vec();
    events::push(0x900, &[]);
    0
}
//= ptr SDL_GetClipboardText()
#[no_mangle]
pub extern "C" fn x_SDL_GetClipboardText() -> u32 {
    super::copy(&video().clipboard)
}
//= i32 SDL_HasClipboardText()
#[no_mangle]
pub extern "C" fn x_SDL_HasClipboardText() -> i32 {
    !video().clipboard.is_empty() as i32
}

// ---- OpenGL ------------------------------------------------------------------

//= i32 SDL_GL_LoadLibrary(ptr) => 0
//= void SDL_GL_UnloadLibrary() => 0

//= ptr SDL_GL_GetProcAddress(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GL_GetProcAddress(name: u32) -> u32 {
    named(std::str::from_utf8(cstr(name)).unwrap_or(""))
}

//= i32 SDL_GL_ExtensionSupported(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GL_ExtensionSupported(name: u32) -> i32 {
    let all = crate::gl::x_glGetString(0x1f03) as u32;
    let wanted = cstr(name);
    (!wanted.is_empty() && cstr(all).split(|&c| c == b' ').any(|e| e == wanted)) as i32
}

//= i32 SDL_GL_SetAttribute(i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_GL_SetAttribute(which: u32, value: i32) -> i32 {
    video().attributes.insert(which, value);
    0
}
//= i32 SDL_GL_GetAttribute(i32, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GL_GetAttribute(which: u32, to: u32) -> i32 {
    // What there is, not what was asked for: red to alpha, buffers, two of
    // them, depth, stencil, no multisampling, and OpenGL 1.3.
    let value = match which {
        0..=3 => 8,
        4 => 32,
        5 => 1,
        6 => 24,
        7 => 8,
        15 => 1,
        17 => 1,
        18 => 3,
        _ => video().attributes.get(&which).copied().unwrap_or(0),
    };
    put(to, value);
    0
}
//= void SDL_GL_ResetAttributes()
#[no_mangle]
pub extern "C" fn x_SDL_GL_ResetAttributes() {
    video().attributes.clear();
}

//= ptr SDL_GL_CreateContext(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GL_CreateContext(window: u32) -> u32 {
    if window == 0 || window != video().window {
        fail("that is no window");
        return 0;
    }
    flag(OPENGL, 0);
    let context = alloc(4);
    x_SDL_GL_MakeCurrent(window, context);
    context
}
//= i32 SDL_GL_MakeCurrent(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GL_MakeCurrent(window: u32, context: u32) -> i32 {
    video().context = context;
    crate::gl::x_wglMakeCurrent(window, (context != 0) as u32);
    0
}
//= void SDL_GL_DeleteContext(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GL_DeleteContext(context: u32) {
    if context == 0 {
        return;
    }
    crate::gl::x_wglDeleteContext(1);
    if video().context == context {
        video().context = 0;
    }
    free(context);
}
//= ptr SDL_GL_GetCurrentContext()
#[no_mangle]
pub extern "C" fn x_SDL_GL_GetCurrentContext() -> u32 {
    video().context
}
//= ptr SDL_GL_GetCurrentWindow()
#[no_mangle]
pub extern "C" fn x_SDL_GL_GetCurrentWindow() -> u32 {
    let v = video();
    if v.context != 0 {
        v.window
    } else {
        0
    }
}
//= void SDL_GL_GetDrawableSize(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GL_GetDrawableSize(window: u32, width: u32, height: u32) {
    x_SDL_GetWindowSize(window, width, height);
}
//= i32 SDL_GL_SetSwapInterval(i32)
#[no_mangle]
pub extern "C" fn x_SDL_GL_SetSwapInterval(interval: i32) -> i32 {
    video().interval = interval;
    0
}
//= i32 SDL_GL_GetSwapInterval()
#[no_mangle]
pub extern "C" fn x_SDL_GL_GetSwapInterval() -> i32 {
    video().interval
}
//= void SDL_GL_SwapWindow(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GL_SwapWindow(window: u32) {
    render::redraw();
    crate::gl::x_SwapBuffers(window);
}

// ---- What is of Windows alone ------------------------------------------------

//= i32 SDL_Direct3D9GetAdapterIndex(i32) => 0
//= i32 SDL_DXGIGetOutputInfo(i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_DXGIGetOutputInfo(_display: i32, _adapter: u32, _output: u32) -> i32 {
    unsupported("DXGI");
    0
}
//= i32 SDL_RegisterApp(ptr, i32, ptr) => 0
//= void SDL_UnregisterApp() => 0

// ---- Later additions ---------------------------------------------------------

fn opacity() -> &'static mut Option<f32> {
    global!(OPACITY: Option<f32> = None)
}
fn mouse_area() -> &'static mut u32 {
    global!(MOUSE_AREA: u32 = 0)
}

//= i32 SDL_GetDisplayDPI(i32, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetDisplayDPI(_display: i32, diagonal: u32, across: u32, down: u32) -> i32 {
    for to in [diagonal, across, down] {
        put(to, 96.0f32);
    }
    0
}
//= i32 SDL_GetDisplayUsableBounds(i32, ptr) = x_SDL_GetDisplayBounds
// Landscape.
//= i32 SDL_GetDisplayOrientation(i32) => 1
//= i32 SDL_GetPointDisplayIndex(ptr) => 0
//= i32 SDL_GetRectDisplayIndex(ptr) => 0
//= i32 SDL_IsTablet() => 0

//= i32 SDL_GetWindowBordersSize(ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetWindowBordersSize(_window: u32, top: u32, left: u32, bottom: u32, right: u32) -> i32 {
    for to in [top, left, bottom, right] {
        put(to, 0i32);
    }
    0
}
//= i32 SDL_SetWindowOpacity(ptr, float)
#[no_mangle]
pub extern "C" fn x_SDL_SetWindowOpacity(_window: u32, value: f32) -> i32 {
    *opacity() = Some(value.clamp(0.0, 1.0));
    0
}
//= i32 SDL_GetWindowOpacity(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetWindowOpacity(_window: u32, to: u32) -> i32 {
    put(to, opacity().unwrap_or(1.0));
    0
}
//= i32 SDL_SetWindowInputFocus(ptr) => 0
//= i32 SDL_SetWindowModalFor(ptr, ptr) => 0
//= i32 SDL_FlashWindow(ptr, i32) => 0
//= ptr SDL_GetWindowICCProfile(ptr, ptr) => 0

//= void SDL_SetWindowResizable(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetWindowResizable(_window: u32, on: i32) {
    flag(if on != 0 { 0x20 } else { 0 }, 0x20);
}
//= void SDL_SetWindowAlwaysOnTop(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetWindowAlwaysOnTop(_window: u32, on: i32) {
    flag(if on != 0 { 0x8000 } else { 0 }, 0x8000);
}
//= void SDL_SetWindowKeyboardGrab(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetWindowKeyboardGrab(_window: u32, on: i32) {
    flag(if on != 0 { 0x10_0000 } else { 0 }, 0x10_0000);
}
//= i32 SDL_GetWindowKeyboardGrab(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetWindowKeyboardGrab(_window: u32) -> i32 {
    (video().flags & 0x10_0000 != 0) as i32
}
//= void SDL_SetWindowMouseGrab(ptr, i32) = x_SDL_SetWindowGrab
//= i32 SDL_GetWindowMouseGrab(ptr) = x_SDL_GetWindowGrab

//= i32 SDL_SetWindowMouseRect(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SetWindowMouseRect(_window: u32, area: u32) -> i32 {
    if area == 0 {
        free(std::mem::take(mouse_area()));
        return 0;
    }
    if *mouse_area() == 0 {
        *mouse_area() = alloc(16);
    }
    surface::copy_bytes(*mouse_area(), area, 16);
    0
}
//= ptr SDL_GetWindowMouseRect(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetWindowMouseRect(_window: u32) -> u32 {
    *mouse_area()
}
//= void SDL_GetWindowSizeInPixels(ptr, ptr, ptr) = x_SDL_GetWindowSize
//= i32 SDL_HasWindowSurface(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_HasWindowSurface(_window: u32) -> i32 {
    (video().surface != 0) as i32
}
//= i32 SDL_DestroyWindowSurface(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_DestroyWindowSurface(_window: u32) -> i32 {
    surface::x_SDL_FreeSurface(std::mem::take(&mut video().surface));
    0
}

// ---- Vulkan and Metal, of which there are none -------------------------------

//= i32 SDL_Vulkan_LoadLibrary(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_Vulkan_LoadLibrary(_path: u32) -> i32 {
    unsupported("Vulkan")
}
//= void SDL_Vulkan_UnloadLibrary() => 0
//= ptr SDL_Vulkan_GetVkGetInstanceProcAddr() => 0
//= i32 SDL_Vulkan_GetInstanceExtensions(ptr, ptr, ptr) => 0
//= i32 SDL_Vulkan_CreateSurface(ptr, ptr, ptr) => 0
//= void SDL_Vulkan_GetDrawableSize(ptr, ptr, ptr) = x_SDL_GetWindowSize
//= ptr SDL_Metal_CreateView(ptr) => 0
//= void SDL_Metal_DestroyView(ptr) => 0
//= ptr SDL_Metal_GetLayer(ptr) => 0
//= void SDL_Metal_GetDrawableSize(ptr, ptr, ptr) = x_SDL_GetWindowSize

// The primary selection is the program's own, like the clipboard.
fn selection() -> &'static mut Vec<u8> {
    global!(SELECTION: Vec<u8> = Vec::new())
}
//= i32 SDL_SetPrimarySelectionText(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SetPrimarySelectionText(text: u32) -> i32 {
    *selection() = cstr(text).to_vec();
    0
}
//= ptr SDL_GetPrimarySelectionText()
#[no_mangle]
pub extern "C" fn x_SDL_GetPrimarySelectionText() -> u32 {
    super::copy(selection())
}
//= i32 SDL_HasPrimarySelectionText()
#[no_mangle]
pub extern "C" fn x_SDL_HasPrimarySelectionText() -> i32 {
    !selection().is_empty() as i32
}
