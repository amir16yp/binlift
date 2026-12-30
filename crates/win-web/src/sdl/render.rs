//! The renderer. It draws in the program's memory, and the page is given each
//! picture whole.

use super::surface::{self, blend, modulate, rect, Layout, ARGB8888, XRGB8888};
use super::{fail, unsupported, video::video};
use crate::core::{global, *};
use crate::d3d8::{append, command, flush, op};
use crate::host;
use std::collections::BTreeMap;

struct Renderer {
    /// The surface that a software renderer draws into.
    surface: u32,
    color: u32,
    blend: u32,
    /// The texture that is drawn to, if not the screen.
    target: u32,
    logical: Option<(i32, i32)>,
    viewport: Option<[i32; 4]>,
    clip: Option<[i32; 4]>,
    scale: (f32, f32),
}

struct Texture {
    renderer: u32,
    format: u32,
    access: i32,
    width: i32,
    height: i32,
    /// As ARGB, whatever the format.
    pixels: Vec<u32>,
    color: u32,
    blend: u32,
    /// What the program writes into while it has it locked.
    locked: Option<(u32, [i32; 4], i32)>,
}

#[derive(Default)]
struct State {
    renderers: BTreeMap<u32, Renderer>,
    textures: BTreeMap<u32, Texture>,
    /// The screen's picture.
    picture: Vec<u32>,
    /// The size the page's picture was made at.
    made: (i32, i32),
}

fn state() -> &'static mut State {
    global!(RENDERING: State = State::default())
}

/// The size of the canvas, which is what the mouse's places are in.
pub fn size() -> (i32, i32) {
    let window = (video().width, video().height);
    state().renderers.values().filter(|r| r.surface == 0).find_map(|r| r.logical).unwrap_or(window)
}

/// Show a picture of ARGB pixels on the canvas.
pub fn show(pixels: &[u32], width: i32, height: i32) {
    if width <= 0 || height <= 0 || pixels.len() < (width * height) as usize {
        return;
    }
    if state().made != (width, height) {
        state().made = (width, height);
        command(op::DEVICE, &[width as u32, height as u32]);
        command(op::TARGET, &[1, width as u32, height as u32, 0]);
    }
    let pitch = 4 * width as u32;
    let mut words = vec![1, 0, pitch];
    append(&mut words, pixels.as_ptr() as usize as u32, pitch * height as u32);
    command(op::UPLOAD, &words);
    command(op::PRESENT, &[]);
    flush();
    // Other threads run while the page draws.
    leave();
    unsafe { host::blw_present() };
    enter();
}

/// Forget what the page was given, as something else drew over it.
pub fn redraw() {
    state().made = (0, 0);
}

/// Where a renderer draws: the pixels, their size, and the area that may be
/// drawn in.
struct Canvas<'a> {
    pixels: &'a mut [u32],
    width: i32,
    clip: [i32; 4],
    /// Where the viewport is, and how much drawing is scaled.
    origin: (i32, i32),
    scale: (f32, f32),
}

impl Canvas<'_> {
    fn point(&mut self, x: i32, y: i32, color: u32, mode: u32) {
        let c = self.clip;
        if x >= c[0] && y >= c[1] && x < c[0] + c[2] && y < c[1] + c[3] {
            let p = &mut self.pixels[(y * self.width + x) as usize];
            *p = blend(color, *p, mode);
        }
    }

    /// A rectangle in the program's units, in pixels.
    fn placed(&self, r: [i32; 4]) -> [i32; 4] {
        let across = |v: i32, s: f32| (v as f32 * s) as i32;
        [
            self.origin.0 + across(r[0], self.scale.0),
            self.origin.1 + across(r[1], self.scale.1),
            across(r[2], self.scale.0),
            across(r[3], self.scale.1),
        ]
    }

    fn fill(&mut self, r: [i32; 4], color: u32, mode: u32) {
        let [x, y, w, h] = surface::intersect(r, self.clip);
        for row in y..y + h {
            let line = &mut self.pixels[(row * self.width + x) as usize..][..w as usize];
            if mode == 0 {
                line.fill(color);
            } else {
                line.iter_mut().for_each(|p| *p = blend(color, *p, mode));
            }
        }
    }

    fn line(&mut self, from: (i32, i32), to: (i32, i32), color: u32, mode: u32) {
        let (dx, dy) = ((to.0 - from.0).abs(), -(to.1 - from.1).abs());
        let (sx, sy) = ((to.0 - from.0).signum(), (to.1 - from.1).signum());
        let (mut x, mut y, mut error) = (from.0, from.1, dx + dy);
        // Far outside of the picture there is nothing to do.
        for _ in 0..=(dx - dy).min(1 << 16) {
            self.point(x, y, color, mode);
            if (x, y) == to {
                break;
            }
            let twice = 2 * error;
            if twice >= dy {
                error += dy;
                x += sx;
            }
            if twice <= dx {
                error += dx;
                y += sy;
            }
        }
    }
}

/// Draw on what a renderer draws to.
fn draw(renderer: u32, how: impl FnOnce(&mut Canvas, u32, u32)) -> i32 {
    let (window_width, window_height) = size();
    let Some(r) = state().renderers.get(&renderer) else { return fail("that is no renderer") };
    let (color, mode, target, on, viewport, clip, scale) =
        (r.color, r.blend, r.target, r.surface, r.viewport, r.clip, r.scale);
    let mut held = Vec::new();
    let (mut pixels, width, height): (&mut Vec<u32>, i32, i32) = if target != 0 {
        let Some(t) = state().textures.get_mut(&target) else { return fail("the render target is gone") };
        (&mut t.pixels, t.width, t.height)
    } else if on != 0 {
        // A surface may be of any format, and the program's to change.
        let s = surface::shape(on);
        held = (0..s.height).flat_map(|y| (0..s.width).map(move |x| s.get(x, y))).collect();
        (&mut held, s.width, s.height)
    } else {
        let picture = &mut state().picture;
        picture.resize((window_width * window_height) as usize, 0);
        (picture, window_width, window_height)
    };
    let whole = [0, 0, width, height];
    let port = viewport.map_or(whole, |v| v);
    let origin = (port[0], port[1]);
    let mut area = surface::intersect(port, whole);
    if let Some(c) = clip {
        area = surface::intersect(area, [c[0] + origin.0, c[1] + origin.1, c[2], c[3]]);
    }
    let mut canvas = Canvas { pixels: &mut pixels, width, clip: area, origin, scale };
    how(&mut canvas, color, mode);
    if target == 0 && on != 0 {
        let s = surface::shape(on);
        for y in area[1]..area[1] + area[3] {
            for x in area[0]..area[0] + area[2] {
                s.set(x, y, held[(y * s.width + x) as usize]);
            }
        }
    }
    0
}

// ---- Renderers ---------------------------------------------------------------

fn describe(to: u32, name: &str) {
    bytes(to, 84).fill(0);
    write(to, super::constant(name));
    // Software, accelerated, waits for the screen, draws to textures.
    write(to + 4, 0xeu32);
    write(to + 8, 2u32);
    write(to + 12, ARGB8888);
    write(to + 16, XRGB8888);
    write(to + 76, 8192u32);
    write(to + 80, 8192u32);
}

//= i32 SDL_GetNumRenderDrivers() => 1

//= i32 SDL_GetRenderDriverInfo(i32, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetRenderDriverInfo(index: i32, to: u32) -> i32 {
    if index != 0 {
        return fail("there is one render driver");
    }
    describe(to, "webgpu");
    0
}

//= i32 SDL_GetRendererInfo(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetRendererInfo(renderer: u32, to: u32) -> i32 {
    let Some(r) = state().renderers.get(&renderer) else { return fail("that is no renderer") };
    describe(to, if r.surface != 0 { "software" } else { "webgpu" });
    0
}

fn new_renderer(on: u32) -> u32 {
    let handle = alloc(4);
    let r = Renderer {
        surface: on,
        color: 0xff00_0000,
        blend: 0,
        target: 0,
        logical: None,
        viewport: None,
        clip: None,
        scale: (1.0, 1.0),
    };
    state().renderers.insert(handle, r);
    handle
}

//= ptr SDL_CreateRenderer(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_CreateRenderer(window: u32, _driver: i32, _flags: u32) -> u32 {
    if window == 0 || window != video().window {
        fail("that is no window");
        return 0;
    }
    if x_SDL_GetRenderer(window) != 0 {
        fail("the window has a renderer already");
        return 0;
    }
    state().made = (0, 0);
    new_renderer(0)
}

//= ptr SDL_CreateSoftwareRenderer(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_CreateSoftwareRenderer(on: u32) -> u32 {
    if on == 0 {
        fail("a software renderer needs a surface");
        return 0;
    }
    new_renderer(on)
}

//= ptr SDL_GetRenderer(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetRenderer(window: u32) -> u32 {
    if window == 0 || window != video().window {
        return 0;
    }
    state().renderers.iter().find(|r| r.1.surface == 0).map_or(0, |r| *r.0)
}

//= void SDL_DestroyRenderer(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_DestroyRenderer(renderer: u32) {
    if state().renderers.remove(&renderer).is_none() {
        return;
    }
    state().textures.retain(|&handle, t| {
        let keep = t.renderer != renderer;
        if !keep {
            free(handle);
        }
        keep
    });
    free(renderer);
}

fn change(renderer: u32, how: impl FnOnce(&mut Renderer)) -> i32 {
    let Some(r) = state().renderers.get_mut(&renderer) else { return fail("that is no renderer") };
    how(r);
    0
}

//= i32 SDL_RenderSetLogicalSize(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RenderSetLogicalSize(renderer: u32, width: i32, height: i32) -> i32 {
    change(renderer, |r| r.logical = (width > 0 && height > 0).then_some((width, height)))
}
//= void SDL_RenderGetLogicalSize(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderGetLogicalSize(renderer: u32, width: u32, height: u32) {
    let (w, h) = state().renderers.get(&renderer).and_then(|r| r.logical).unwrap_or((0, 0));
    put(width, w);
    put(height, h);
}
//= i32 SDL_GetRendererOutputSize(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetRendererOutputSize(renderer: u32, width: u32, height: u32) -> i32 {
    let Some(r) = state().renderers.get(&renderer) else { return fail("that is no renderer") };
    let (w, h) = if r.surface != 0 {
        let s = surface::shape(r.surface);
        (s.width, s.height)
    } else {
        size()
    };
    put(width, w);
    put(height, h);
    0
}
//= i32 SDL_RenderSetViewport(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderSetViewport(renderer: u32, area: u32) -> i32 {
    change(renderer, |r| r.viewport = rect(area))
}
//= void SDL_RenderGetViewport(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderGetViewport(renderer: u32, to: u32) {
    let (w, h) = size();
    let port = state().renderers.get(&renderer).and_then(|r| r.viewport);
    put(to, port.unwrap_or([0, 0, w, h]));
}
//= i32 SDL_RenderSetClipRect(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderSetClipRect(renderer: u32, area: u32) -> i32 {
    change(renderer, |r| r.clip = rect(area))
}
//= void SDL_RenderGetClipRect(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderGetClipRect(renderer: u32, to: u32) {
    put(to, state().renderers.get(&renderer).and_then(|r| r.clip).unwrap_or([0; 4]));
}
//= i32 SDL_RenderIsClipEnabled(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderIsClipEnabled(renderer: u32) -> i32 {
    state().renderers.get(&renderer).is_some_and(|r| r.clip.is_some()) as i32
}
//= i32 SDL_RenderSetScale(ptr, float, float)
#[no_mangle]
pub extern "C" fn x_SDL_RenderSetScale(renderer: u32, x: f32, y: f32) -> i32 {
    change(renderer, |r| r.scale = (x, y))
}
//= void SDL_RenderGetScale(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderGetScale(renderer: u32, x: u32, y: u32) {
    let (a, b) = state().renderers.get(&renderer).map_or((1.0, 1.0), |r| r.scale);
    put(x, a);
    put(y, b);
}

//= i32 SDL_SetRenderDrawColor(ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetRenderDrawColor(renderer: u32, r: u32, g: u32, b: u32, a: u32) -> i32 {
    change(renderer, |x| x.color = (a & 255) << 24 | (r & 255) << 16 | (g & 255) << 8 | b & 255)
}
//= i32 SDL_GetRenderDrawColor(ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetRenderDrawColor(renderer: u32, r: u32, g: u32, b: u32, a: u32) -> i32 {
    let c = state().renderers.get(&renderer).map_or(0, |x| x.color);
    put(r, (c >> 16) as u8);
    put(g, (c >> 8) as u8);
    put(b, c as u8);
    put(a, (c >> 24) as u8);
    0
}
//= i32 SDL_SetRenderDrawBlendMode(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetRenderDrawBlendMode(renderer: u32, mode: u32) -> i32 {
    change(renderer, |r| r.blend = mode)
}
//= i32 SDL_GetRenderDrawBlendMode(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetRenderDrawBlendMode(renderer: u32, to: u32) -> i32 {
    put(to, state().renderers.get(&renderer).map_or(0, |r| r.blend));
    0
}

//= i32 SDL_RenderTargetSupported(ptr) => 1
//= i32 SDL_SetRenderTarget(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SetRenderTarget(renderer: u32, texture: u32) -> i32 {
    if texture != 0 && state().textures.get(&texture).is_none_or(|t| t.access != 2) {
        return fail("that texture was not made to be drawn to");
    }
    change(renderer, |r| {
        r.target = texture;
        r.viewport = None;
        r.clip = None;
    })
}
//= ptr SDL_GetRenderTarget(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetRenderTarget(renderer: u32) -> u32 {
    state().renderers.get(&renderer).map_or(0, |r| r.target)
}

// ---- Drawing -----------------------------------------------------------------

//= i32 SDL_RenderClear(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderClear(renderer: u32) -> i32 {
    draw(renderer, |c, color, _| {
        // All of the target, whatever the viewport and the clip.
        c.pixels.fill(color);
        c.clip = [0, 0, c.width, c.pixels.len() as i32 / c.width.max(1)];
    })
}

fn point_at(points: u32, i: i32) -> [i32; 2] {
    read(points + 8 * i as u32)
}

//= i32 SDL_RenderDrawPoints(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RenderDrawPoints(renderer: u32, points: u32, count: i32) -> i32 {
    draw(renderer, |c, color, mode| {
        for i in 0..count {
            let [x, y] = point_at(points, i);
            let [x, y, w, h] = c.placed([x, y, 1, 1]);
            c.fill([x, y, w.max(1), h.max(1)], color, mode);
        }
    })
}
//= i32 SDL_RenderDrawPoint(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RenderDrawPoint(renderer: u32, x: i32, y: i32) -> i32 {
    draw(renderer, |c, color, mode| {
        let [x, y, w, h] = c.placed([x, y, 1, 1]);
        c.fill([x, y, w.max(1), h.max(1)], color, mode);
    })
}
//= i32 SDL_RenderDrawLines(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RenderDrawLines(renderer: u32, points: u32, count: i32) -> i32 {
    draw(renderer, |c, color, mode| {
        for i in 1..count {
            let (a, b) = (point_at(points, i - 1), point_at(points, i));
            let (a, b) = (c.placed([a[0], a[1], 0, 0]), c.placed([b[0], b[1], 0, 0]));
            c.line((a[0], a[1]), (b[0], b[1]), color, mode);
        }
    })
}
//= i32 SDL_RenderDrawLine(ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RenderDrawLine(renderer: u32, x1: i32, y1: i32, x2: i32, y2: i32) -> i32 {
    draw(renderer, |c, color, mode| {
        let (a, b) = (c.placed([x1, y1, 0, 0]), c.placed([x2, y2, 0, 0]));
        c.line((a[0], a[1]), (b[0], b[1]), color, mode);
    })
}

/// A rectangle of the program's, or all of the viewport.
fn whole_or(c: &Canvas, area: u32) -> [i32; 4] {
    match rect(area) {
        Some(r) => c.placed(r),
        None => [c.origin.0, c.origin.1, c.clip[2], c.clip[3]],
    }
}

//= i32 SDL_RenderFillRect(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderFillRect(renderer: u32, area: u32) -> i32 {
    draw(renderer, |c, color, mode| c.fill(whole_or(c, area), color, mode))
}
//= i32 SDL_RenderFillRects(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RenderFillRects(renderer: u32, areas: u32, count: i32) -> i32 {
    (0..count.max(0) as u32).fold(0, |r, i| r | x_SDL_RenderFillRect(renderer, areas + 16 * i))
}
//= i32 SDL_RenderDrawRect(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderDrawRect(renderer: u32, area: u32) -> i32 {
    draw(renderer, |c, color, mode| {
        let [x, y, w, h] = whole_or(c, area);
        if w <= 0 || h <= 0 {
            return;
        }
        c.fill([x, y, w, 1], color, mode);
        if h > 1 {
            c.fill([x, y + h - 1, w, 1], color, mode);
        }
        c.fill([x, y + 1, 1, h - 2], color, mode);
        if w > 1 {
            c.fill([x + w - 1, y + 1, 1, h - 2], color, mode);
        }
    })
}
//= i32 SDL_RenderDrawRects(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RenderDrawRects(renderer: u32, areas: u32, count: i32) -> i32 {
    (0..count.max(0) as u32).fold(0, |r, i| r | x_SDL_RenderDrawRect(renderer, areas + 16 * i))
}

/// Copy a texture into a rectangle, turned around `center` by `angle` degrees
/// and mirrored as `flip` says.
fn copy(renderer: u32, texture: u32, from: u32, to: u32, angle: f64, center: u32, flip: u32) -> i32 {
    if state().renderers.get(&renderer).is_none_or(|r| r.target == texture) {
        return fail("a texture cannot be drawn to itself");
    }
    // Taken out while it is drawn, so that the target can be borrowed.
    let Some(t) = state().textures.remove(&texture) else { return fail("that is no texture") };
    let [sx, sy, sw, sh] = rect(from).unwrap_or([0, 0, t.width, t.height]);
    let around = (center != 0).then(|| read::<[i32; 2]>(center));
    let result = draw(renderer, |c, _, _| {
        let [dx, dy, dw, dh] = whole_or(c, to);
        if dw <= 0 || dh <= 0 || sw <= 0 || sh <= 0 {
            return;
        }
        let pivot = around.map_or((dw as f64 / 2.0, dh as f64 / 2.0), |p| {
            (p[0] as f64 * c.scale.0 as f64, p[1] as f64 * c.scale.1 as f64)
        });
        let (sin, cos) = angle.to_radians().sin_cos();
        let turned = angle % 360.0 != 0.0;
        // The part of the picture that the turned rectangle can reach.
        let reach = if turned {
            let far = (dw as f64).hypot(dh as f64) as i32 + 1;
            [dx - far, dy - far, dw + 2 * far, dh + 2 * far]
        } else {
            [dx, dy, dw, dh]
        };
        let [ax, ay, aw, ah] = surface::intersect(reach, c.clip);
        let plain = !turned && flip == 0 && t.blend == 0 && t.color == u32::MAX;
        for y in ay..ay + ah {
            for x in ax..ax + aw {
                let (mut u, mut v) = (x - dx, y - dy);
                if turned {
                    let (rx, ry) = ((x - dx) as f64 + 0.5 - pivot.0, (y - dy) as f64 + 0.5 - pivot.1);
                    u = (rx * cos + ry * sin + pivot.0).floor() as i32;
                    v = (ry * cos - rx * sin + pivot.1).floor() as i32;
                }
                if u < 0 || v < 0 || u >= dw || v >= dh {
                    continue;
                }
                if flip & 1 != 0 {
                    u = dw - 1 - u;
                }
                if flip & 2 != 0 {
                    v = dh - 1 - v;
                }
                let u = sx + (u as i64 * sw as i64 / dw as i64) as i32;
                let v = sy + (v as i64 * sh as i64 / dh as i64) as i32;
                if u < 0 || v < 0 || u >= t.width || v >= t.height {
                    continue;
                }
                let pixel = t.pixels[(v * t.width + u) as usize];
                let p = &mut c.pixels[(y * c.width + x) as usize];
                *p = if plain { pixel } else { blend(modulate(pixel, t.color), *p, t.blend) };
            }
        }
    });
    state().textures.insert(texture, t);
    result
}

//= i32 SDL_RenderCopy(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderCopy(renderer: u32, texture: u32, from: u32, to: u32) -> i32 {
    copy(renderer, texture, from, to, 0.0, 0, 0)
}
//= i32 SDL_RenderCopyEx(ptr, ptr, ptr, ptr, double, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RenderCopyEx(
    renderer: u32,
    texture: u32,
    from: u32,
    to: u32,
    angle: f64,
    center: u32,
    flip: u32,
) -> i32 {
    copy(renderer, texture, from, to, angle, center, flip)
}

//= void SDL_RenderPresent(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderPresent(renderer: u32) {
    // A software renderer has drawn into its surface already.
    if state().renderers.get(&renderer).is_none_or(|r| r.surface != 0) {
        return;
    }
    let (width, height) = size();
    let picture = &mut state().picture;
    picture.resize((width * height) as usize, 0);
    show(picture, width, height);
}

//= i32 SDL_RenderReadPixels(ptr, ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RenderReadPixels(renderer: u32, area: u32, format: u32, to: u32, pitch: i32) -> i32 {
    let layout = if format == 0 { Layout::of(ARGB8888) } else { Layout::of(format) };
    let Some(layout) = layout else { return fail("there is no such pixel format") };
    let area = rect(area);
    draw(renderer, |c, _, _| {
        let height = c.pixels.len() as i32 / c.width.max(1);
        let [x, y, w, h] = area.map_or(c.clip, |r| [r[0] + c.origin.0, r[1] + c.origin.1, r[2], r[3]]);
        let [ax, ay, aw, ah] = surface::intersect([x, y, w, h], [0, 0, c.width, height]);
        for row in ay..ay + ah {
            for column in ax..ax + aw {
                let at = (row - y) * pitch + (column - x) * layout.bytes as i32;
                let pixel = layout.pixel(c.pixels[(row * c.width + column) as usize]);
                surface::write_pixel(to.wrapping_add(at as u32), layout.bytes, pixel);
            }
        }
    })
}

/// There is no Direct3D under it.
//= ptr SDL_RenderGetD3D9Device(ptr) => 0

// ---- Textures ----------------------------------------------------------------

const YV12: u32 = 0x3231_5659;
const IYUV: u32 = 0x5655_5949;
const NV12: u32 = 0x3231_564e;
const NV21: u32 = 0x3132_564e;
const YUY2: u32 = 0x3259_5559;
const UYVY: u32 = 0x5956_5955;
const YVYU: u32 = 0x5559_5659;

fn yuv(format: u32) -> bool {
    matches!(format, YV12 | IYUV | NV12 | NV21 | YUY2 | UYVY | YVYU)
}

fn from_yuv(y: u8, u: u8, v: u8) -> u32 {
    let (d, e) = (u as i32 - 128, v as i32 - 128);
    // JPEG's full range, BT.601 and BT.709, in 256ths.
    let (luma, red, green_u, green_v, blue) = match *yuv_mode() {
        0 => (y as i32 * 256, 359, 88, 183, 454),
        2 => ((y as i32 - 16) * 298, 459, 55, 136, 541),
        _ => ((y as i32 - 16) * 298, 409, 100, 208, 516),
    };
    let part = |v: i32| ((v + 128) >> 8).clamp(0, 255) as u32;
    0xff00_0000 | part(luma + red * e) << 16 | part(luma - green_u * d - green_v * e) << 8 | part(luma + blue * d)
}

//= ptr SDL_CreateTexture(ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_CreateTexture(renderer: u32, format: u32, access: i32, width: i32, height: i32) -> u32 {
    if !state().renderers.contains_key(&renderer) {
        fail("that is no renderer");
        return 0;
    }
    let format = if format == 0 { ARGB8888 } else { format };
    if !yuv(format) && Layout::of(format).is_none_or(|l| l.bits <= 8) {
        fail(&format!("textures of format {format:#x} cannot be made"));
        return 0;
    }
    if !(1..=8192).contains(&width) || !(1..=8192).contains(&height) {
        fail("a texture of that size cannot be made");
        return 0;
    }
    let handle = alloc(4);
    let t = Texture {
        renderer,
        format,
        access,
        width,
        height,
        pixels: vec![0; (width * height) as usize],
        color: u32::MAX,
        blend: 0,
        locked: None,
    };
    state().textures.insert(handle, t);
    handle
}

//= ptr SDL_CreateTextureFromSurface(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_CreateTextureFromSurface(renderer: u32, from: u32) -> u32 {
    if from == 0 {
        fail("that is no surface");
        return 0;
    }
    let s = surface::shape(from);
    let (key, color, mode) = surface::mods(from);
    let format: u32 = read(s.format);
    let alpha = read::<u32>(s.format + 24) != 0 || key.is_some();
    let new = if alpha { ARGB8888 } else { XRGB8888 };
    let texture = x_SDL_CreateTexture(renderer, new, 0, s.width, s.height);
    if texture == 0 {
        return 0;
    }
    let size: u8 = read(s.format + 9);
    let Some(t) = state().textures.get_mut(&texture) else { return 0 };
    for y in 0..s.height {
        for x in 0..s.width {
            let mut pixel = s.get(x, y);
            let raw = if read::<u8>(s.format + 8) >= 8 {
                surface::read_pixel(s.pixels.wrapping_add((y * s.pitch + x * size as i32) as u32), size as u32)
            } else {
                u32::MAX
            };
            if key == Some(raw) {
                pixel &= 0xff_ffff;
            }
            t.pixels[(y * s.width + x) as usize] = pixel;
        }
    }
    t.color = color;
    t.blend = if key.is_some() || format != 0 && alpha && mode == 1 { 1 } else { mode };
    texture
}

fn texture(handle: u32) -> Option<&'static mut Texture> {
    state().textures.get_mut(&handle)
}
fn set(handle: u32, how: impl FnOnce(&mut Texture)) -> i32 {
    let Some(t) = texture(handle) else { return fail("that is no texture") };
    how(t);
    0
}

//= void SDL_DestroyTexture(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_DestroyTexture(handle: u32) {
    if let Some(t) = state().textures.remove(&handle) {
        if let Some((at, ..)) = t.locked {
            free(at);
        }
        for r in state().renderers.values_mut().filter(|r| r.target == handle) {
            r.target = 0;
        }
        free(handle);
    }
}

//= i32 SDL_QueryTexture(ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_QueryTexture(handle: u32, format: u32, access: u32, width: u32, height: u32) -> i32 {
    let Some(t) = texture(handle) else { return fail("that is no texture") };
    put(format, t.format);
    put(access, t.access);
    put(width, t.width);
    put(height, t.height);
    0
}

//= i32 SDL_SetTextureColorMod(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetTextureColorMod(handle: u32, r: u32, g: u32, b: u32) -> i32 {
    set(handle, |t| t.color = t.color & 0xff00_0000 | (r & 255) << 16 | (g & 255) << 8 | b & 255)
}
//= i32 SDL_GetTextureColorMod(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetTextureColorMod(handle: u32, r: u32, g: u32, b: u32) -> i32 {
    let Some(t) = texture(handle) else { return fail("that is no texture") };
    put(r, (t.color >> 16) as u8);
    put(g, (t.color >> 8) as u8);
    put(b, t.color as u8);
    0
}
//= i32 SDL_SetTextureAlphaMod(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetTextureAlphaMod(handle: u32, a: u32) -> i32 {
    set(handle, |t| t.color = t.color & 0xff_ffff | (a & 255) << 24)
}
//= i32 SDL_GetTextureAlphaMod(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetTextureAlphaMod(handle: u32, a: u32) -> i32 {
    let Some(t) = texture(handle) else { return fail("that is no texture") };
    put(a, (t.color >> 24) as u8);
    0
}
//= i32 SDL_SetTextureBlendMode(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetTextureBlendMode(handle: u32, mode: u32) -> i32 {
    set(handle, |t| t.blend = mode)
}
//= i32 SDL_GetTextureBlendMode(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetTextureBlendMode(handle: u32, to: u32) -> i32 {
    let Some(t) = texture(handle) else { return fail("that is no texture") };
    put(to, t.blend);
    0
}

/// Take pixels of a texture's format into `area` of it.
fn update(t: &mut Texture, area: [i32; 4], from: u32, pitch: i32) {
    let [x, y, _, h] = area;
    let [ax, ay, aw, ah] = surface::intersect(area, [0, 0, t.width, t.height]);
    if aw <= 0 || ah <= 0 {
        return;
    }
    if yuv(t.format) {
        // Planes one after another, or pairs of pixels.
        let at = |base: u32, offset: i32| read::<u8>(base.wrapping_add(offset as u32));
        let half = (pitch + 1) / 2;
        let after = from.wrapping_add((h * pitch) as u32);
        let second = after.wrapping_add(((h + 1) / 2 * half) as u32);
        for row in ay..ay + ah {
            for column in ax..ax + aw {
                let (i, j) = (column - x, row - y);
                let (luma, u, v) = match t.format {
                    YV12 | IYUV => {
                        let c = j / 2 * half + i / 2;
                        let (a, b) = (at(after, c), at(second, c));
                        let (u, v) = if t.format == IYUV { (a, b) } else { (b, a) };
                        (at(from, j * pitch + i), u, v)
                    }
                    NV12 | NV21 => {
                        let c = j / 2 * pitch + i / 2 * 2;
                        let (a, b) = (at(after, c), at(after, c + 1));
                        let (u, v) = if t.format == NV12 { (a, b) } else { (b, a) };
                        (at(from, j * pitch + i), u, v)
                    }
                    _ => {
                        let pair = j * pitch + i / 2 * 4;
                        let b: [u8; 4] = std::array::from_fn(|n| at(from, pair + n as i32));
                        let second = (i & 1) as usize * 2;
                        match t.format {
                            YUY2 => (b[second], b[1], b[3]),
                            UYVY => (b[1 + second], b[0], b[2]),
                            _ => (b[second], b[3], b[1]),
                        }
                    }
                };
                t.pixels[(row * t.width + column) as usize] = from_yuv(luma, u, v);
            }
        }
        return;
    }
    let Some(layout) = Layout::of(t.format) else { return };
    for row in ay..ay + ah {
        for column in ax..ax + aw {
            let at = (row - y) * pitch + (column - x) * layout.bytes as i32;
            let raw = surface::read_pixel(from.wrapping_add(at as u32), layout.bytes);
            let pixel = if t.format == ARGB8888 { raw } else { layout.argb(raw) };
            t.pixels[(row * t.width + column) as usize] = pixel;
        }
    }
}

//= i32 SDL_UpdateTexture(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_UpdateTexture(handle: u32, area: u32, from: u32, pitch: i32) -> i32 {
    let area = rect(area);
    let Some(t) = texture(handle) else { return fail("that is no texture") };
    let whole = area.unwrap_or([0, 0, t.width, t.height]);
    update(t, whole, from, pitch);
    0
}

//= i32 SDL_UpdateYUVTexture(ptr, ptr, ptr, i32, ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_UpdateYUVTexture(
    handle: u32,
    area: u32,
    y_plane: u32,
    y_pitch: i32,
    u_plane: u32,
    u_pitch: i32,
    v_plane: u32,
    v_pitch: i32,
) -> i32 {
    let area = rect(area);
    let Some(t) = texture(handle) else { return fail("that is no texture") };
    if !matches!(t.format, YV12 | IYUV) {
        return fail("that texture has no planes");
    }
    let [x, y, w, h] = area.unwrap_or([0, 0, t.width, t.height]);
    let at = |base: u32, offset: i32| read::<u8>(base.wrapping_add(offset as u32));
    let [ax, ay, aw, ah] = surface::intersect([x, y, w, h], [0, 0, t.width, t.height]);
    for row in ay..ay + ah {
        for column in ax..ax + aw {
            let (i, j) = (column - x, row - y);
            let pixel = from_yuv(at(y_plane, j * y_pitch + i), at(u_plane, j / 2 * u_pitch + i / 2), at(v_plane, j / 2 * v_pitch + i / 2));
            t.pixels[(row * t.width + column) as usize] = pixel;
        }
    }
    0
}

//= i32 SDL_LockTexture(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_LockTexture(handle: u32, area: u32, pixels: u32, pitch_to: u32) -> i32 {
    let area = rect(area);
    let Some(t) = texture(handle) else { return fail("that is no texture") };
    if t.access != 1 || t.locked.is_some() {
        return fail("that texture cannot be locked");
    }
    let [x, y, w, h] = area.unwrap_or([0, 0, t.width, t.height]);
    let pitch = if yuv(t.format) {
        if matches!(t.format, YUY2 | UYVY | YVYU) {
            (t.width + 1) / 2 * 4
        } else {
            t.width
        }
    } else {
        w * Layout::of(t.format).map_or(4, |l| l.bytes as i32)
    };
    let length = (pitch * if yuv(t.format) { 2 * h } else { h }).max(4) as u32;
    let at = alloc(length);
    // What is there is given, as programs may only change a part.
    if let Some(layout) = Layout::of(t.format) {
        let [ax, ay, aw, ah] = surface::intersect([x, y, w, h], [0, 0, t.width, t.height]);
        for row in ay..ay + ah {
            for column in ax..ax + aw {
                let offset = (row - y) * pitch + (column - x) * layout.bytes as i32;
                let pixel = layout.pixel(t.pixels[(row * t.width + column) as usize]);
                surface::write_pixel(at.wrapping_add(offset as u32), layout.bytes, pixel);
            }
        }
    }
    t.locked = Some((at, [x, y, w, h], pitch));
    put(pixels, at);
    put(pitch_to, pitch);
    0
}

//= void SDL_UnlockTexture(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_UnlockTexture(handle: u32) {
    let Some(t) = texture(handle) else { return };
    if let Some((at, area, pitch)) = t.locked.take() {
        update(t, area, at, pitch);
        free(at);
    }
    if let Some(s) = kept().remove(&(handle, LOCKED_SURFACE)) {
        surface::x_SDL_FreeSurface(s);
    }
}

/// The renderer's textures are not OpenGL's.
//= i32 SDL_GL_BindTexture(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GL_BindTexture(_texture: u32, _width: u32, _height: u32) -> i32 {
    unsupported("binding a renderer's texture in OpenGL")
}
//= i32 SDL_GL_UnbindTexture(ptr) => -1

// ---- Later additions ---------------------------------------------------------

/// What renderers and textures keep for the program, by handle and kind.
fn kept() -> &'static mut BTreeMap<(u32, u8), u32> {
    global!(KEPT: BTreeMap<(u32, u8), u32> = BTreeMap::new())
}
const LOCKED_SURFACE: u8 = 0;
const USER_DATA: u8 = 1;
const SCALE_MODE: u8 = 2;
const INTEGER_SCALE: u8 = 3;

fn yuv_mode() -> &'static mut u32 {
    global!(YUV_MODE: u32 = 1)
}
//= void SDL_SetYUVConversionMode(i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetYUVConversionMode(mode: u32) {
    *yuv_mode() = mode;
}
//= i32 SDL_GetYUVConversionMode()
#[no_mangle]
pub extern "C" fn x_SDL_GetYUVConversionMode() -> i32 {
    *yuv_mode() as i32
}
//= i32 SDL_GetYUVConversionModeForResolution(i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_GetYUVConversionModeForResolution(_width: i32, height: i32) -> i32 {
    match *yuv_mode() {
        3 => 1 + (height > 576) as i32,
        mode => mode as i32,
    }
}
//= i32 SDL_UpdateNVTexture(ptr, ptr, ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_UpdateNVTexture(handle: u32, area: u32, y_plane: u32, y_pitch: i32, uv_plane: u32, uv_pitch: i32) -> i32 {
    let area = rect(area);
    let Some(t) = texture(handle) else { return fail("that is no texture") };
    if !matches!(t.format, NV12 | NV21) {
        return fail("that texture has no such planes");
    }
    let [x, y, w, h] = area.unwrap_or([0, 0, t.width, t.height]);
    let at = |base: u32, offset: i32| read::<u8>(base.wrapping_add(offset as u32));
    let [ax, ay, aw, ah] = surface::intersect([x, y, w, h], [0, 0, t.width, t.height]);
    for row in ay..ay + ah {
        for column in ax..ax + aw {
            let (i, j) = (column - x, row - y);
            let pair = j / 2 * uv_pitch + i / 2 * 2;
            let (a, b) = (at(uv_plane, pair), at(uv_plane, pair + 1));
            let (u, v) = if t.format == NV12 { (a, b) } else { (b, a) };
            t.pixels[(row * t.width + column) as usize] = from_yuv(at(y_plane, j * y_pitch + i), u, v);
        }
    }
    0
}

//= i32 SDL_LockTextureToSurface(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_LockTextureToSurface(handle: u32, area: u32, to: u32) -> i32 {
    let area_of = rect(area);
    let Some(t) = texture(handle) else { return fail("that is no texture") };
    let (format, [_, _, w, h]) = (t.format, area_of.unwrap_or([0, 0, t.width, t.height]));
    if yuv(format) {
        return fail("that texture has no surface");
    }
    let out = alloc(8);
    let result = x_SDL_LockTexture(handle, area, out, out + 4);
    if result == 0 {
        let made = surface::x_SDL_CreateRGBSurfaceWithFormatFrom(read(out), w, h, 0, read(out + 4), format);
        kept().insert((handle, LOCKED_SURFACE), made);
        put(to, made);
    }
    free(out);
    result
}

//= i32 SDL_SetTextureUserData(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetTextureUserData(handle: u32, data: u32) -> i32 {
    set(handle, |_| {
        kept().insert((handle, USER_DATA), data);
    })
}
//= i32 SDL_GetTextureUserData(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetTextureUserData(handle: u32) -> i32 {
    kept().get(&(handle, USER_DATA)).copied().unwrap_or(0) as i32
}
// Pictures are scaled by the nearest pixel, whatever is asked.
//= i32 SDL_SetTextureScaleMode(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetTextureScaleMode(handle: u32, mode: u32) -> i32 {
    set(handle, |_| {
        kept().insert((handle, SCALE_MODE), mode);
    })
}
//= i32 SDL_GetTextureScaleMode(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetTextureScaleMode(handle: u32, to: u32) -> i32 {
    put(to, kept().get(&(handle, SCALE_MODE)).copied().unwrap_or(0));
    0
}
//= i32 SDL_RenderSetIntegerScale(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RenderSetIntegerScale(renderer: u32, on: u32) -> i32 {
    change(renderer, |_| {
        kept().insert((renderer, INTEGER_SCALE), on);
    })
}
//= i32 SDL_RenderGetIntegerScale(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderGetIntegerScale(renderer: u32) -> i32 {
    kept().get(&(renderer, INTEGER_SCALE)).copied().unwrap_or(0) as i32
}

// Everything is drawn as it is asked for, and the page sets the pace.
//= i32 SDL_RenderFlush(ptr) => 0
//= i32 SDL_RenderSetVSync(ptr, i32) => 0
//= i32 SDL_RenderGetD3D11Device(ptr) => 0
//= i32 SDL_RenderGetD3D12Device(ptr) => 0
//= ptr SDL_RenderGetMetalLayer(ptr) => 0
//= ptr SDL_RenderGetMetalCommandEncoder(ptr) => 0

//= ptr SDL_RenderGetWindow(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderGetWindow(renderer: u32) -> u32 {
    let on_screen = state().renderers.get(&renderer).is_some_and(|r| r.surface == 0);
    if on_screen {
        video().window
    } else {
        0
    }
}
//= void SDL_RenderWindowToLogical(ptr, i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderWindowToLogical(renderer: u32, x: i32, y: i32, to_x: u32, to_y: u32) {
    let (a, b) = state().renderers.get(&renderer).map_or((1.0, 1.0), |r| r.scale);
    put(to_x, x as f32 / a);
    put(to_y, y as f32 / b);
}
//= void SDL_RenderLogicalToWindow(ptr, float, float, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderLogicalToWindow(renderer: u32, x: f32, y: f32, to_x: u32, to_y: u32) {
    let (a, b) = state().renderers.get(&renderer).map_or((1.0, 1.0), |r| r.scale);
    put(to_x, (x * a) as i32);
    put(to_y, (y * b) as i32);
}

// ---- In fractions of pixels, which are rounded -------------------------------

/// `count` groups of `size` floats as integers, for as long as `how` runs.
fn rounded(from: u32, count: i32, size: u32, how: impl FnOnce(u32) -> i32) -> i32 {
    if from == 0 {
        return how(0);
    }
    let n = count.max(0) as u32 * size;
    let to = alloc(4 * n.max(1));
    for i in 0..n {
        write(to + 4 * i, read::<f32>(from + 4 * i).round() as i32);
    }
    let result = how(to);
    free(to);
    result
}
//= i32 SDL_RenderDrawPointF(ptr, float, float)
#[no_mangle]
pub extern "C" fn x_SDL_RenderDrawPointF(renderer: u32, x: f32, y: f32) -> i32 {
    x_SDL_RenderDrawPoint(renderer, x.round() as i32, y.round() as i32)
}
//= i32 SDL_RenderDrawPointsF(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RenderDrawPointsF(renderer: u32, points: u32, count: i32) -> i32 {
    rounded(points, count, 2, |p| x_SDL_RenderDrawPoints(renderer, p, count))
}
//= i32 SDL_RenderDrawLineF(ptr, float, float, float, float)
#[no_mangle]
pub extern "C" fn x_SDL_RenderDrawLineF(renderer: u32, x1: f32, y1: f32, x2: f32, y2: f32) -> i32 {
    let r = |v: f32| v.round() as i32;
    x_SDL_RenderDrawLine(renderer, r(x1), r(y1), r(x2), r(y2))
}
//= i32 SDL_RenderDrawLinesF(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RenderDrawLinesF(renderer: u32, points: u32, count: i32) -> i32 {
    rounded(points, count, 2, |p| x_SDL_RenderDrawLines(renderer, p, count))
}
//= i32 SDL_RenderDrawRectF(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderDrawRectF(renderer: u32, area: u32) -> i32 {
    rounded(area, 1, 4, |a| x_SDL_RenderDrawRect(renderer, a))
}
//= i32 SDL_RenderDrawRectsF(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RenderDrawRectsF(renderer: u32, areas: u32, count: i32) -> i32 {
    rounded(areas, count, 4, |a| x_SDL_RenderDrawRects(renderer, a, count))
}
//= i32 SDL_RenderFillRectF(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderFillRectF(renderer: u32, area: u32) -> i32 {
    rounded(area, 1, 4, |a| x_SDL_RenderFillRect(renderer, a))
}
//= i32 SDL_RenderFillRectsF(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RenderFillRectsF(renderer: u32, areas: u32, count: i32) -> i32 {
    rounded(areas, count, 4, |a| x_SDL_RenderFillRects(renderer, a, count))
}
//= i32 SDL_RenderCopyF(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RenderCopyF(renderer: u32, texture: u32, from: u32, to: u32) -> i32 {
    rounded(to, 1, 4, |to| copy(renderer, texture, from, to, 0.0, 0, 0))
}
//= i32 SDL_RenderCopyExF(ptr, ptr, ptr, ptr, double, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RenderCopyExF(
    renderer: u32,
    texture: u32,
    from: u32,
    to: u32,
    angle: f64,
    center: u32,
    flip: u32,
) -> i32 {
    rounded(to, 1, 4, |to| rounded(center, 1, 2, |center| copy(renderer, texture, from, to, angle, center, flip)))
}

// ---- Triangles ---------------------------------------------------------------

#[derive(Clone, Copy)]
struct Vertex {
    at: [f32; 2],
    color: [u8; 4],
    texture: [f32; 2],
}

/// Fill the pixels whose centers are in the triangle. An edge that two share
/// belongs to one of them.
fn triangle(c: &mut Canvas, mut v: [Vertex; 3], t: Option<&Texture>, mode: u32) {
    for p in &mut v {
        p.at = [c.origin.0 as f32 + p.at[0] * c.scale.0, c.origin.1 as f32 + p.at[1] * c.scale.1];
    }
    let edge = |a: [f32; 2], b: [f32; 2], p: [f32; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    let mut area = edge(v[0].at, v[1].at, v[2].at);
    if area < 0.0 {
        v.swap(1, 2);
        area = -area;
    }
    if !area.is_finite() || area == 0.0 {
        return;
    }
    let low = |i: usize| v.iter().map(|p| p.at[i]).fold(f32::INFINITY, f32::min).floor() as i32;
    let high = |i: usize| v.iter().map(|p| p.at[i]).fold(f32::NEG_INFINITY, f32::max).ceil() as i32;
    let [ax, ay, aw, ah] = surface::intersect([low(0), low(1), high(0) - low(0), high(1) - low(1)], c.clip);
    for y in ay..ay + ah {
        for x in ax..ax + aw {
            let p = [x as f32 + 0.5, y as f32 + 0.5];
            let mut weights = [0.0f32; 3];
            let inside = (0..3).all(|i| {
                let (a, b) = (v[(i + 1) % 3].at, v[(i + 2) % 3].at);
                let w = edge(a, b, p);
                weights[i] = w / area;
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                w > 0.0 || w == 0.0 && (dy < 0.0 || dy == 0.0 && dx > 0.0)
            });
            if !inside {
                continue;
            }
            let mix = |part: &dyn Fn(&Vertex) -> f32| (0..3).map(|i| weights[i] * part(&v[i])).sum::<f32>();
            let channel = |n: usize| (mix(&|p| p.color[n] as f32) + 0.5).clamp(0.0, 255.0) as u32;
            let color = channel(3) << 24 | channel(0) << 16 | channel(1) << 8 | channel(2);
            let source = match t {
                Some(t) => {
                    let along = |n: usize, size: i32| (mix(&|p| p.texture[n]) * size as f32).floor() as i32;
                    let u = along(0, t.width).clamp(0, t.width - 1);
                    let w = along(1, t.height).clamp(0, t.height - 1);
                    modulate(t.pixels[(w * t.width + u) as usize], color)
                }
                None => color,
            };
            let to = &mut c.pixels[(y * c.width + x) as usize];
            *to = blend(source, *to, t.map_or(mode, |t| t.blend));
        }
    }
}

/// Draw `count` corners, three to a triangle, in the order that the indices
/// give if there are some.
fn geometry(renderer: u32, handle: u32, corner: impl Fn(u32) -> Vertex, count: i32, indices: u32, listed: i32, size: u32) -> i32 {
    if handle != 0 && (!state().textures.contains_key(&handle) || x_SDL_GetRenderTarget(renderer) == handle) {
        return fail("that texture cannot be drawn");
    }
    let t = state().textures.remove(&handle);
    let total = if indices != 0 { listed } else { count }.max(0) as u32;
    let result = draw(renderer, |c, _, mode| {
        for first in (0..total / 3).map(|n| 3 * n) {
            let number = |i: u32| {
                if indices == 0 {
                    return i;
                }
                surface::read_pixel(indices + i * size, size)
            };
            let numbers = [number(first), number(first + 1), number(first + 2)];
            if numbers.iter().all(|&n| n < count.max(0) as u32) {
                triangle(c, numbers.map(&corner), t.as_ref(), mode);
            }
        }
    });
    if let Some(t) = t {
        state().textures.insert(handle, t);
    }
    result
}

//= i32 SDL_RenderGeometry(ptr, ptr, ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RenderGeometry(renderer: u32, texture: u32, vertices: u32, count: i32, indices: u32, listed: i32) -> i32 {
    let corner = |i: u32| {
        let at = vertices + 20 * i;
        Vertex { at: read(at), color: read(at + 8), texture: read(at + 12) }
    };
    geometry(renderer, texture, corner, count, indices, listed, 4)
}
//= i32 SDL_RenderGeometryRaw(ptr, ptr, ptr, i32, ptr, i32, ptr, i32, i32, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RenderGeometryRaw(
    renderer: u32,
    texture: u32,
    places: u32,
    place_stride: u32,
    colors: u32,
    color_stride: u32,
    coordinates: u32,
    coordinate_stride: u32,
    count: i32,
    indices: u32,
    listed: i32,
    size: u32,
) -> i32 {
    if places == 0 || colors == 0 || indices != 0 && !matches!(size, 1 | 2 | 4) {
        return fail("those corners cannot be read");
    }
    let corner = |i: u32| Vertex {
        at: read(places + place_stride * i),
        color: read(colors + color_stride * i),
        texture: if coordinates == 0 { [0.0; 2] } else { read(coordinates + coordinate_stride * i) },
    };
    geometry(renderer, texture, corner, count, indices, listed, size)
}
