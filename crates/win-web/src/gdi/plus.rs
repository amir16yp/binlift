//! GDI+'s flat interface, drawing on the same surfaces as GDI: with alpha,
//! smoothed edges, gradients, paths, images and text.

use super::draw::{clipped, ellipse_points, spans_of};
use super::text::chars;
use super::*;
use crate::host;
use std::f32::consts::PI;

type Points = Vec<(f32, f32)>;
const OK: i32 = 0;
const INVALID: i32 = 2;
const UNKNOWN_IMAGE: i32 = 3;
const NOT_FOUND: i32 = 10;
const NOT_DONE: i32 = 6;
const NO_FONT: i32 = 14;
const IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

#[derive(Clone)]
struct Graphics {
    /// The device context drawn through, and whether it was made for this.
    dc: u32,
    own: bool,
    transform: [f32; 6],
    clip: Option<region::Region>,
    smooth: bool,
    /// Whether colors replace what is there, alpha and all.
    copy: bool,
}

#[derive(Clone)]
enum Paint {
    Solid(u32),
    /// From a point and a color to another, over and over.
    Linear((f32, f32), (f32, f32), u32, u32),
}

#[derive(Clone)]
enum Thing {
    Graphics(Graphics, Vec<Graphics>),
    Brush(Paint),
    Pen(Paint, f32),
    Path { figures: Vec<(Points, bool)>, open: bool, winding: bool },
    /// A bitmap of 32 bits with alpha, and the format the program knows it by.
    Image { bitmap: u32, format: u32 },
    Family(String),
    Font { family: String, size: f32, style: u32 },
    Format { align: u32, line: u32, flags: u32 },
    Matrix([f32; 6]),
}

fn things() -> &'static mut BTreeMap<u32, Thing> {
    global!(THINGS: BTreeMap<u32, Thing> = BTreeMap::new())
}

/// Keep a thing and say its handle to the program.
fn give(to: u32, thing: Thing) -> i32 {
    if to == 0 {
        return INVALID;
    }
    let next = global!(NEXT: u32 = 0x0200_0000);
    *next += 4;
    things().insert(*next, thing);
    write(to, *next);
    OK
}

fn graphics(handle: u32) -> Option<&'static mut Graphics> {
    match things().get_mut(&handle) {
        Some(Thing::Graphics(g, _)) => Some(g),
        _ => None,
    }
}
fn brush(handle: u32) -> Option<Paint> {
    match things().get(&handle) {
        Some(Thing::Brush(p)) => Some(p.clone()),
        _ => None,
    }
}
fn pen(handle: u32) -> Option<(Paint, f32)> {
    match things().get(&handle) {
        Some(Thing::Pen(p, w)) => Some((p.clone(), *w)),
        _ => None,
    }
}
fn image(handle: u32) -> Option<(Surface, u32)> {
    match things().get(&handle) {
        Some(Thing::Image { bitmap, format }) => Some((gdi().bitmap(*bitmap)?.surface.clone(), *format)),
        _ => None,
    }
}

fn floats<const N: usize>(at: u32) -> [f32; N] {
    std::array::from_fn(|i| read(at + 4 * i as u32))
}
fn point_array(at: u32, count: u32, whole: bool) -> Points {
    (0..count.min(1 << 16))
        .map(|i| {
            let at = at + 8 * i;
            if whole {
                (read::<i32>(at) as f32, read::<i32>(at + 4) as f32)
            } else {
                (read(at), read(at + 4))
            }
        })
        .collect()
}
fn apply(m: [f32; 6], p: (f32, f32)) -> (f32, f32) {
    (m[0] * p.0 + m[2] * p.1 + m[4], m[1] * p.0 + m[3] * p.1 + m[5])
}

fn over(s: &Surface, x: i32, y: i32, argb: u32, cover: u32, copy: bool) {
    let a = (argb >> 24) * cover / 255;
    if copy && cover == 255 && s.bpp == 32 {
        s.set_raw(x, y, argb);
        return;
    }
    if a == 0 {
        return;
    }
    let under = if s.bpp == 32 { s.raw(x, y) } else { s.get(x, y) };
    let mix = |n: u32| (((argb >> n & 255) * a + (under >> n & 255) * (255 - a)) / 255) << n;
    let color = mix(0) | mix(8) | mix(16);
    if s.bpp == 32 {
        let alpha = a + (under >> 24) * (255 - a) / 255;
        s.set_raw(x, y, alpha << 24 | color);
    } else {
        s.set(x, y, color);
    }
}

/// The color of a paint at a point of the program's own units.
fn color_at(p: &Paint, x: f32, y: f32) -> u32 {
    match p {
        Paint::Solid(c) => *c,
        Paint::Linear(from, to, a, b) => {
            let d = (to.0 - from.0, to.1 - from.1);
            let length = d.0 * d.0 + d.1 * d.1;
            let f = if length == 0.0 { 0.0 } else { ((x - from.0) * d.0 + (y - from.1) * d.1) / length };
            let f = if (0.0..=1.0).contains(&f) { f } else { f.rem_euclid(1.0) };
            let mix = |n: u32| (((a >> n & 255) as f32 * (1.0 - f) + (b >> n & 255) as f32 * f) as u32) << n;
            mix(0) | mix(8) | mix(16) | mix(24)
        }
    }
}

/// Fill figures given in the graphics's units.
fn fill(handle: u32, figures: &[Points], winding: bool, paint: &Paint) -> i32 {
    let Some(g) = graphics(handle) else { return INVALID };
    let Some(d) = dc(g.dc) else { return INVALID };
    // The world's transform, then the context's.
    let m = then(g.transform, d.transform());
    let device: Vec<Points> = figures.iter().map(|f| f.iter().map(|&p| apply(m, p)).collect()).collect();
    let s = target(d);
    let mut clip = clip_of(d, &s);
    if let Some(c) = &g.clip {
        clip = region::combine(&clip, c, region::AND);
    }
    let mut through = d.clone();
    through.clip = Some(clip);
    let back = |x: i32, y: i32| {
        let det = m[0] * m[3] - m[1] * m[2];
        let (u, v) = (x as f32 + 0.5 - m[4], y as f32 + 0.5 - m[5]);
        if det == 0.0 {
            (0.0, 0.0)
        } else {
            ((m[3] * u - m[2] * v) / det, (m[0] * v - m[1] * u) / det)
        }
    };
    let color = |x: i32, y: i32| {
        let p = if matches!(paint, Paint::Solid(_)) { (0.0, 0.0) } else { back(x, y) };
        color_at(paint, p.0, p.1)
    };
    let copy = g.copy;
    if !g.smooth {
        clipped(&through, &s, &spans_of(&device, winding), |x, y| over(&s, x, y, color(x, y), 255, copy));
    } else {
        // Four by four looks at each pixel.
        let finer: Vec<Points> = device.iter().map(|f| f.iter().map(|p| (p.0 * 4.0, p.1 * 4.0)).collect()).collect();
        let mut cover: BTreeMap<(i32, i32), u32> = BTreeMap::new();
        for (y, l, r) in spans_of(&finer, winding) {
            let (l, r) = (l.clamp(-4, 4 * s.width + 4), r.clamp(-4, 4 * s.width + 4));
            for x in l.div_euclid(4)..=(r - 1).div_euclid(4) {
                let inside = (r.min(4 * x + 4) - l.max(4 * x)).max(0) as u32;
                *cover.entry((y.div_euclid(4), x)).or_insert(0) += inside;
            }
        }
        for ((y, x), n) in cover {
            clipped(&through, &s, &[(y, x, x + 1)], |x, y| over(&s, x, y, color(x, y), (n * 255 / 16).min(255), copy));
        }
    }
    touched(d);
    OK
}

/// The outline of a wide line along points, as figures that are filled with the
/// winding rule.
fn widen(figures: &[(Points, bool)], width: f32) -> Vec<Points> {
    let half = width.max(1.0) / 2.0;
    let mut out = Vec::new();
    for (points, closed) in figures {
        let count = points.len().saturating_sub(if *closed { 0 } else { 1 });
        for i in 0..count {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let length = (dx * dx + dy * dy).sqrt();
            if length > 0.0 {
                let (nx, ny) = (-dy / length * half, dx / length * half);
                out.push(vec![(a.0 - nx, a.1 - ny), (b.0 - nx, b.1 - ny), (b.0 + nx, b.1 + ny), (a.0 + nx, a.1 + ny)]);
            }
        }
        // Round joints.
        let inner = if *closed { 0..points.len() } else { 1..points.len().saturating_sub(1) };
        for p in points.get(inner).unwrap_or(&[]) {
            out.push(ellipse_points(p.0 - half, p.1 - half, p.0 + half, p.1 + half));
        }
    }
    out
}

fn stroke(handle: u32, pen_handle: u32, figures: &[(Points, bool)]) -> i32 {
    let Some((paint, width)) = pen(pen_handle) else { return INVALID };
    // GDI+ draws through the middles of pixels.
    let moved: Vec<(Points, bool)> = figures.iter().map(|(f, c)| (f.iter().map(|p| (p.0 + 0.5, p.1 + 0.5)).collect(), *c)).collect();
    fill(handle, &widen(&moved, width), true, &paint)
}

/// Part of an ellipse in a box, from an angle over so many degrees, clockwise.
fn arc(x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> Points {
    let sweep = sweep.clamp(-360.0, 360.0);
    let steps = ((w.abs().max(h.abs()).sqrt() * 4.0 * sweep.abs() / 360.0) as usize).clamp(4, 256);
    (0..=steps)
        .map(|i| {
            let a = (start + sweep * i as f32 / steps as f32) * PI / 180.0;
            (x + w / 2.0 + w / 2.0 * a.cos(), y + h / 2.0 + h / 2.0 * a.sin())
        })
        .collect()
}
fn bezier(p: &Points) -> Points {
    let mut out = vec![p[0]];
    let mut i = 0;
    while i + 3 < p.len() {
        for k in 1..=24 {
            let t = k as f32 / 24.0;
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            out.push((0..4).fold((0.0, 0.0), |a, j| (a.0 + w[j] * p[i + j].0, a.1 + w[j] * p[i + j].1)));
        }
        i += 3;
    }
    out
}
fn corners(x: f32, y: f32, w: f32, h: f32) -> Points {
    vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
}
fn oval(x: f32, y: f32, w: f32, h: f32) -> Points {
    ellipse_points(x, y, x + w, y + h)
}

// ---- Start, memory and graphics ------------------------------------------------

//= i32 GdiplusStartup(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdiplusStartup(token: u32, input: u32, output: u32) -> i32 {
    put(token, 1u32);
    if output != 0 {
        bytes(output, 8).fill(0);
        // A program that asks for no thread of GDI+'s own is given what to
        // call before and after its messages instead.
        if input != 0 && read::<u32>(input + 8) != 0 {
            write(output, crate::core::named("GdiplusNotificationHook"));
            write(output + 4, crate::core::named("GdiplusNotificationUnhook"));
        }
    }
    OK
}
//= i32 GdiplusNotificationHook(ptr)
#[no_mangle]
pub extern "C" fn x_GdiplusNotificationHook(token: u32) -> i32 {
    put(token, 1u32);
    OK
}
//= void GdiplusNotificationUnhook(ptr) => 0
//= void GdiplusShutdown(ptr)
#[no_mangle]
pub extern "C" fn x_GdiplusShutdown(_token: u32) {}
//= ptr GdipAlloc(i32)
#[no_mangle]
pub extern "C" fn x_GdipAlloc(size: u32) -> u32 {
    alloc(size)
}
//= void GdipFree(ptr)
#[no_mangle]
pub extern "C" fn x_GdipFree(at: u32) {
    if at != 0 {
        free(at);
    }
}

fn add_graphics(dc_handle: u32, own: bool, to: u32) -> i32 {
    let g = Graphics { dc: dc_handle, own, transform: IDENTITY, clip: None, smooth: false, copy: false };
    give(to, Thing::Graphics(g, Vec::new()))
}
//= i32 GdipCreateFromHDC(ptr, ptr)
//= i32 GdipCreateFromHDC2(ptr, ptr, ptr) = x_GdipCreateFromHDC2
#[no_mangle]
pub extern "C" fn x_GdipCreateFromHDC(handle: u32, to: u32) -> i32 {
    add_graphics(handle, false, to)
}
#[no_mangle]
pub extern "C" fn x_GdipCreateFromHDC2(handle: u32, _device: u32, to: u32) -> i32 {
    add_graphics(handle, false, to)
}
//= i32 GdipCreateFromHWND(ptr, ptr)
//= i32 GdipCreateFromHWNDICM(ptr, ptr) = x_GdipCreateFromHWND
#[no_mangle]
pub extern "C" fn x_GdipCreateFromHWND(window: u32, to: u32) -> i32 {
    add_graphics(x_GetDC(window), false, to)
}
//= i32 GdipGetImageGraphicsContext(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipGetImageGraphicsContext(picture: u32, to: u32) -> i32 {
    let Some(Thing::Image { bitmap, .. }) = things().get(&picture) else { return INVALID };
    let bitmap = *bitmap;
    let handle = x_CreateCompatibleDC(0);
    x_SelectObject(handle, bitmap);
    add_graphics(handle, true, to)
}
//= i32 GdipDeleteGraphics(ptr)
#[no_mangle]
pub extern "C" fn x_GdipDeleteGraphics(handle: u32) -> i32 {
    match things().remove(&handle) {
        Some(Thing::Graphics(g, _)) => {
            if g.own {
                x_DeleteDC(g.dc);
            }
            flush(16.0);
            OK
        }
        _ => INVALID,
    }
}
//= i32 GdipFlush(ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipFlush(_graphics: u32, _how: u32) -> i32 {
    flush(0.0);
    OK
}
//= i32 GdipGetDC(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipGetDC(handle: u32, to: u32) -> i32 {
    let Some(g) = graphics(handle) else { return INVALID };
    write(to, g.dc);
    OK
}
//= i32 GdipReleaseDC(ptr, ptr) => 0
//= i32 GdipSetSmoothingMode(ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipSetSmoothingMode(handle: u32, mode: u32) -> i32 {
    graphics(handle).map_or(INVALID, |g| {
        g.smooth = mode == 2 || mode >= 4;
        OK
    })
}
//= i32 GdipSetCompositingMode(ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipSetCompositingMode(handle: u32, mode: u32) -> i32 {
    graphics(handle).map_or(INVALID, |g| {
        g.copy = mode == 1;
        OK
    })
}
//= i32 GdipSetPixelOffsetMode|GdipSetInterpolationMode|GdipSetCompositingQuality|GdipSetTextRenderingHint|GdipSetPageUnit(ptr, i32) => 0
//= i32 GdipSetPageScale(ptr, float) => 0
//= i32 GdipSetTextContrast(ptr, i32) => 0
//= i32 GdipGetDpiX(ptr, ptr) = x_GdipGetDpiX
//= i32 GdipGetDpiY(ptr, ptr) = x_GdipGetDpiX
#[no_mangle]
pub extern "C" fn x_GdipGetDpiX(_graphics: u32, to: u32) -> i32 {
    write(to, 96.0f32);
    OK
}
//= i32 GdipGraphicsClear(ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipGraphicsClear(handle: u32, color: u32) -> i32 {
    let Some(g) = graphics(handle) else { return INVALID };
    let Some(d) = dc(g.dc) else { return INVALID };
    let s = target(d);
    let mut clip = clip_of(d, &s);
    if let Some(c) = &g.clip {
        clip = region::combine(&clip, c, region::AND);
    }
    for r in clip {
        for y in r[1]..r[3] {
            for x in r[0]..r[2] {
                if s.bpp == 32 {
                    s.set_raw(x, y, color);
                } else {
                    s.set(x, y, color);
                }
            }
        }
    }
    touched(d);
    OK
}
//= i32 GdipSaveGraphics(ptr, ptr)
//= i32 GdipBeginContainer2(ptr, ptr) = x_GdipSaveGraphics
#[no_mangle]
pub extern "C" fn x_GdipSaveGraphics(handle: u32, to: u32) -> i32 {
    let Some(Thing::Graphics(g, stack)) = things().get_mut(&handle) else { return INVALID };
    stack.push(g.clone());
    write(to, stack.len() as u32);
    OK
}
//= i32 GdipRestoreGraphics(ptr, i32)
//= i32 GdipEndContainer(ptr, i32) = x_GdipRestoreGraphics
#[no_mangle]
pub extern "C" fn x_GdipRestoreGraphics(handle: u32, state: u32) -> i32 {
    let Some(Thing::Graphics(g, stack)) = things().get_mut(&handle) else { return INVALID };
    if state == 0 || state as usize > stack.len() {
        return INVALID;
    }
    stack.truncate(state as usize);
    if let Some(old) = stack.pop() {
        *g = old;
    }
    OK
}

/// Put `by` before or after a transform, as `MatrixOrder` says.
fn chain(m: &mut [f32; 6], by: [f32; 6], order: u32) {
    *m = if order == 0 { then(by, *m) } else { then(*m, by) };
}
fn rotation(degrees: f32) -> [f32; 6] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [cos, sin, -sin, cos, 0.0, 0.0]
}
/// The transform of a graphics or of a matrix.
fn transform_of(handle: u32) -> Option<&'static mut [f32; 6]> {
    match things().get_mut(&handle) {
        Some(Thing::Graphics(g, _)) => Some(&mut g.transform),
        Some(Thing::Matrix(m)) => Some(m),
        _ => None,
    }
}
fn change(handle: u32, by: [f32; 6], order: u32) -> i32 {
    transform_of(handle).map_or(INVALID, |m| {
        chain(m, by, order);
        OK
    })
}
//= i32 GdipTranslateWorldTransform(ptr, float, float, i32)
//= i32 GdipTranslateMatrix(ptr, float, float, i32) = x_GdipTranslateWorldTransform
#[no_mangle]
pub extern "C" fn x_GdipTranslateWorldTransform(handle: u32, x: f32, y: f32, order: u32) -> i32 {
    change(handle, [1.0, 0.0, 0.0, 1.0, x, y], order)
}
//= i32 GdipScaleWorldTransform(ptr, float, float, i32)
//= i32 GdipScaleMatrix(ptr, float, float, i32) = x_GdipScaleWorldTransform
#[no_mangle]
pub extern "C" fn x_GdipScaleWorldTransform(handle: u32, x: f32, y: f32, order: u32) -> i32 {
    change(handle, [x, 0.0, 0.0, y, 0.0, 0.0], order)
}
//= i32 GdipRotateWorldTransform(ptr, float, i32)
//= i32 GdipRotateMatrix(ptr, float, i32) = x_GdipRotateWorldTransform
#[no_mangle]
pub extern "C" fn x_GdipRotateWorldTransform(handle: u32, degrees: f32, order: u32) -> i32 {
    change(handle, rotation(degrees), order)
}
//= i32 GdipResetWorldTransform(ptr)
#[no_mangle]
pub extern "C" fn x_GdipResetWorldTransform(handle: u32) -> i32 {
    transform_of(handle).map_or(INVALID, |m| {
        *m = IDENTITY;
        OK
    })
}
//= i32 GdipSetWorldTransform(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipSetWorldTransform(handle: u32, matrix: u32) -> i32 {
    let Some(Thing::Matrix(by)) = things().get(&matrix) else { return INVALID };
    let by = *by;
    transform_of(handle).map_or(INVALID, |m| {
        *m = by;
        OK
    })
}
//= i32 GdipCreateMatrix(ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreateMatrix(to: u32) -> i32 {
    give(to, Thing::Matrix(IDENTITY))
}
//= i32 GdipCreateMatrix2(float, float, float, float, float, float, ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreateMatrix2(a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, to: u32) -> i32 {
    give(to, Thing::Matrix([a, b, c, d, e, f]))
}
//= i32 GdipDeleteMatrix(ptr)
#[no_mangle]
pub extern "C" fn x_GdipDeleteMatrix(handle: u32) -> i32 {
    drop_thing(handle)
}
fn drop_thing(handle: u32) -> i32 {
    if things().remove(&handle).is_some() {
        OK
    } else {
        INVALID
    }
}

fn set_clip(handle: u32, x: f32, y: f32, w: f32, h: f32, how: u32) -> i32 {
    let Some(g) = graphics(handle) else { return INVALID };
    let Some(d) = dc(g.dc) else { return INVALID };
    let m = then(g.transform, d.transform());
    let device: Points = corners(x, y, w, h).iter().map(|&p| apply(m, p)).collect();
    let new = region::from_spans(&spans_of(&[device], true));
    let old = g.clip.clone().unwrap_or_else(|| region::rect([-32768, -32768, 32768, 32768]));
    // `CombineMode`: replace, intersect, union, xor, exclude.
    g.clip = Some(match how {
        1 => region::combine(&old, &new, region::AND),
        2 => region::combine(&old, &new, region::OR),
        3 => region::combine(&old, &new, region::XOR),
        4 => region::combine(&old, &new, region::DIFF),
        _ => new,
    });
    OK
}
//= i32 GdipSetClipRect(ptr, float, float, float, float, i32)
#[no_mangle]
pub extern "C" fn x_GdipSetClipRect(handle: u32, x: f32, y: f32, w: f32, h: f32, how: u32) -> i32 {
    set_clip(handle, x, y, w, h, how)
}
//= i32 GdipSetClipRectI(ptr, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_GdipSetClipRectI(handle: u32, x: i32, y: i32, w: i32, h: i32, how: u32) -> i32 {
    set_clip(handle, x as f32, y as f32, w as f32, h as f32, how)
}
//= i32 GdipResetClip(ptr)
#[no_mangle]
pub extern "C" fn x_GdipResetClip(handle: u32) -> i32 {
    graphics(handle).map_or(INVALID, |g| {
        g.clip = None;
        OK
    })
}

// ---- Brushes and pens ------------------------------------------------------------

//= i32 GdipCreateSolidFill(i32, ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreateSolidFill(color: u32, to: u32) -> i32 {
    give(to, Thing::Brush(Paint::Solid(color)))
}
//= i32 GdipSetSolidFillColor(ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipSetSolidFillColor(handle: u32, color: u32) -> i32 {
    match things().get_mut(&handle) {
        Some(Thing::Brush(p)) => {
            *p = Paint::Solid(color);
            OK
        }
        _ => INVALID,
    }
}
//= i32 GdipCreateLineBrush(ptr, ptr, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreateLineBrush(from: u32, to: u32, a: u32, b: u32, _wrap: u32, out: u32) -> i32 {
    let [x0, y0] = floats(from);
    let [x1, y1] = floats(to);
    give(out, Thing::Brush(Paint::Linear((x0, y0), (x1, y1), a, b)))
}
//= i32 GdipCreateLineBrushI(ptr, ptr, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreateLineBrushI(from: u32, to: u32, a: u32, b: u32, _wrap: u32, out: u32) -> i32 {
    let p = |at: u32| (read::<i32>(at) as f32, read::<i32>(at + 4) as f32);
    give(out, Thing::Brush(Paint::Linear(p(from), p(to), a, b)))
}
/// Across, down, or from corner to corner of a box.
fn line_in(r: [f32; 4], a: u32, b: u32, mode: u32, out: u32) -> i32 {
    let [x, y, w, h] = r;
    let (from, to) = match mode {
        1 => ((x, y), (x, y + h)),
        2 => ((x, y), (x + w, y + h)),
        3 => ((x + w, y), (x, y + h)),
        _ => ((x, y), (x + w, y)),
    };
    give(out, Thing::Brush(Paint::Linear(from, to, a, b)))
}
//= i32 GdipCreateLineBrushFromRect(ptr, i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreateLineBrushFromRect(r: u32, a: u32, b: u32, mode: u32, _wrap: u32, out: u32) -> i32 {
    line_in(floats(r), a, b, mode, out)
}
//= i32 GdipCreateLineBrushFromRectI(ptr, i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreateLineBrushFromRectI(r: u32, a: u32, b: u32, mode: u32, _wrap: u32, out: u32) -> i32 {
    line_in(std::array::from_fn(|i| read::<i32>(r + 4 * i as u32) as f32), a, b, mode, out)
}
//= i32 GdipCloneBrush(ptr, ptr)
//= i32 GdipClonePen(ptr, ptr) = x_GdipCloneBrush
//= i32 GdipClonePath(ptr, ptr) = x_GdipCloneBrush
#[no_mangle]
pub extern "C" fn x_GdipCloneBrush(handle: u32, to: u32) -> i32 {
    match things().get(&handle).cloned() {
        Some(t) => give(to, t),
        None => INVALID,
    }
}
//= i32 GdipDeleteBrush(ptr)
//= i32 GdipDeletePen(ptr) = x_GdipDeleteBrush
//= i32 GdipDeletePath(ptr) = x_GdipDeleteBrush
//= i32 GdipDeleteFont(ptr) = x_GdipDeleteBrush
//= i32 GdipDeleteFontFamily(ptr) = x_GdipDeleteBrush
//= i32 GdipDeleteStringFormat(ptr) = x_GdipDeleteBrush
#[no_mangle]
pub extern "C" fn x_GdipDeleteBrush(handle: u32) -> i32 {
    drop_thing(handle)
}
//= i32 GdipCreatePen1(i32, float, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreatePen1(color: u32, width: f32, _unit: u32, to: u32) -> i32 {
    give(to, Thing::Pen(Paint::Solid(color), width))
}
//= i32 GdipCreatePen2(ptr, float, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreatePen2(from: u32, width: f32, _unit: u32, to: u32) -> i32 {
    match brush(from) {
        Some(p) => give(to, Thing::Pen(p, width)),
        None => INVALID,
    }
}
//= i32 GdipSetPenWidth(ptr, float)
#[no_mangle]
pub extern "C" fn x_GdipSetPenWidth(handle: u32, width: f32) -> i32 {
    match things().get_mut(&handle) {
        Some(Thing::Pen(_, w)) => {
            *w = width;
            OK
        }
        _ => INVALID,
    }
}
//= i32 GdipSetPenColor(ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipSetPenColor(handle: u32, color: u32) -> i32 {
    match things().get_mut(&handle) {
        Some(Thing::Pen(p, _)) => {
            *p = Paint::Solid(color);
            OK
        }
        _ => INVALID,
    }
}
// Ends and joints are round or cut square, and lines are whole.
//= i32 GdipSetPenStartCap|GdipSetPenEndCap|GdipSetPenLineJoin|GdipSetPenDashStyle|GdipSetPenMode(ptr, i32) => 0
//= i32 GdipSetPenDashArray(ptr, ptr, i32) => 0
//= i32 GdipSetPenMiterLimit(ptr, float) => 0

// ---- Shapes -----------------------------------------------------------------------

fn fill_one(g: u32, b: u32, figure: Points) -> i32 {
    brush(b).map_or(INVALID, |p| fill(g, &[figure], false, &p))
}

/// A shape of a box, filled and drawn, in floats and in whole numbers.
macro_rules! boxed {
    ($fill:ident, $filled:ident, $draw:ident, $drawn:ident, $shape:ident) => {
        #[no_mangle]
        pub extern "C" fn $fill(g: u32, b: u32, x: f32, y: f32, w: f32, h: f32) -> i32 {
            fill_one(g, b, $shape(x, y, w, h))
        }
        #[no_mangle]
        pub extern "C" fn $filled(g: u32, b: u32, x: i32, y: i32, w: i32, h: i32) -> i32 {
            fill_one(g, b, $shape(x as f32, y as f32, w as f32, h as f32))
        }
        #[no_mangle]
        pub extern "C" fn $draw(g: u32, p: u32, x: f32, y: f32, w: f32, h: f32) -> i32 {
            stroke(g, p, &[($shape(x, y, w, h), true)])
        }
        #[no_mangle]
        pub extern "C" fn $drawn(g: u32, p: u32, x: i32, y: i32, w: i32, h: i32) -> i32 {
            stroke(g, p, &[($shape(x as f32, y as f32, w as f32, h as f32), true)])
        }
    };
}
//= i32 GdipFillRectangle(ptr, ptr, float, float, float, float)
//= i32 GdipFillRectangleI(ptr, ptr, i32, i32, i32, i32)
//= i32 GdipDrawRectangle(ptr, ptr, float, float, float, float)
//= i32 GdipDrawRectangleI(ptr, ptr, i32, i32, i32, i32)
boxed!(x_GdipFillRectangle, x_GdipFillRectangleI, x_GdipDrawRectangle, x_GdipDrawRectangleI, corners);
//= i32 GdipFillEllipse(ptr, ptr, float, float, float, float)
//= i32 GdipFillEllipseI(ptr, ptr, i32, i32, i32, i32)
//= i32 GdipDrawEllipse(ptr, ptr, float, float, float, float)
//= i32 GdipDrawEllipseI(ptr, ptr, i32, i32, i32, i32)
boxed!(x_GdipFillEllipse, x_GdipFillEllipseI, x_GdipDrawEllipse, x_GdipDrawEllipseI, oval);

fn many_rects(g: u32, with: u32, at: u32, count: u32, whole: bool, filled: bool) -> i32 {
    for i in 0..count {
        let at = at + 16 * i;
        let [x, y, w, h]: [f32; 4] = if whole { std::array::from_fn(|k| read::<i32>(at + 4 * k as u32) as f32) } else { floats(at) };
        if filled {
            fill_one(g, with, corners(x, y, w, h));
        } else {
            stroke(g, with, &[(corners(x, y, w, h), true)]);
        }
    }
    OK
}
//= i32 GdipFillRectangles(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipFillRectangles(g: u32, b: u32, at: u32, n: u32) -> i32 {
    many_rects(g, b, at, n, false, true)
}
//= i32 GdipFillRectanglesI(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipFillRectanglesI(g: u32, b: u32, at: u32, n: u32) -> i32 {
    many_rects(g, b, at, n, true, true)
}
//= i32 GdipDrawRectangles(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipDrawRectangles(g: u32, p: u32, at: u32, n: u32) -> i32 {
    many_rects(g, p, at, n, false, false)
}
//= i32 GdipDrawRectanglesI(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipDrawRectanglesI(g: u32, p: u32, at: u32, n: u32) -> i32 {
    many_rects(g, p, at, n, true, false)
}

//= i32 GdipDrawLine(ptr, ptr, float, float, float, float)
#[no_mangle]
pub extern "C" fn x_GdipDrawLine(g: u32, p: u32, x0: f32, y0: f32, x1: f32, y1: f32) -> i32 {
    stroke(g, p, &[(vec![(x0, y0), (x1, y1)], false)])
}
//= i32 GdipDrawLineI(ptr, ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_GdipDrawLineI(g: u32, p: u32, x0: i32, y0: i32, x1: i32, y1: i32) -> i32 {
    x_GdipDrawLine(g, p, x0 as f32, y0 as f32, x1 as f32, y1 as f32)
}
fn lines(g: u32, p: u32, at: u32, n: u32, whole: bool, closed: bool) -> i32 {
    stroke(g, p, &[(point_array(at, n, whole), closed)])
}
//= i32 GdipDrawLines(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipDrawLines(g: u32, p: u32, at: u32, n: u32) -> i32 {
    lines(g, p, at, n, false, false)
}
//= i32 GdipDrawLinesI(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipDrawLinesI(g: u32, p: u32, at: u32, n: u32) -> i32 {
    lines(g, p, at, n, true, false)
}
//= i32 GdipDrawPolygon(ptr, ptr, ptr, i32)
//= i32 GdipDrawClosedCurve(ptr, ptr, ptr, i32) = x_GdipDrawPolygon
#[no_mangle]
pub extern "C" fn x_GdipDrawPolygon(g: u32, p: u32, at: u32, n: u32) -> i32 {
    lines(g, p, at, n, false, true)
}
//= i32 GdipDrawPolygonI(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipDrawPolygonI(g: u32, p: u32, at: u32, n: u32) -> i32 {
    lines(g, p, at, n, true, true)
}
fn polygon(g: u32, b: u32, at: u32, n: u32, winding: bool, whole: bool) -> i32 {
    brush(b).map_or(INVALID, |p| fill(g, &[point_array(at, n, whole)], winding, &p))
}
//= i32 GdipFillPolygon(ptr, ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_GdipFillPolygon(g: u32, b: u32, at: u32, n: u32, mode: u32) -> i32 {
    polygon(g, b, at, n, mode == 1, false)
}
//= i32 GdipFillPolygonI(ptr, ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_GdipFillPolygonI(g: u32, b: u32, at: u32, n: u32, mode: u32) -> i32 {
    polygon(g, b, at, n, mode == 1, true)
}
//= i32 GdipFillPolygon2(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipFillPolygon2(g: u32, b: u32, at: u32, n: u32) -> i32 {
    polygon(g, b, at, n, false, false)
}
//= i32 GdipFillPolygon2I(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipFillPolygon2I(g: u32, b: u32, at: u32, n: u32) -> i32 {
    polygon(g, b, at, n, false, true)
}
//= i32 GdipDrawArc(ptr, ptr, float, float, float, float, float, float)
#[no_mangle]
pub extern "C" fn x_GdipDrawArc(g: u32, p: u32, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32 {
    stroke(g, p, &[(arc(x, y, w, h, start, sweep), false)])
}
//= i32 GdipDrawArcI(ptr, ptr, i32, i32, i32, i32, float, float)
#[no_mangle]
pub extern "C" fn x_GdipDrawArcI(g: u32, p: u32, x: i32, y: i32, w: i32, h: i32, start: f32, sweep: f32) -> i32 {
    x_GdipDrawArc(g, p, x as f32, y as f32, w as f32, h as f32, start, sweep)
}
fn pie(x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> Points {
    let mut points = arc(x, y, w, h, start, sweep);
    points.push((x + w / 2.0, y + h / 2.0));
    points
}
//= i32 GdipFillPie(ptr, ptr, float, float, float, float, float, float)
#[no_mangle]
pub extern "C" fn x_GdipFillPie(g: u32, b: u32, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32 {
    fill_one(g, b, pie(x, y, w, h, start, sweep))
}
//= i32 GdipFillPieI(ptr, ptr, i32, i32, i32, i32, float, float)
#[no_mangle]
pub extern "C" fn x_GdipFillPieI(g: u32, b: u32, x: i32, y: i32, w: i32, h: i32, start: f32, sweep: f32) -> i32 {
    x_GdipFillPie(g, b, x as f32, y as f32, w as f32, h as f32, start, sweep)
}
//= i32 GdipDrawPie(ptr, ptr, float, float, float, float, float, float)
#[no_mangle]
pub extern "C" fn x_GdipDrawPie(g: u32, p: u32, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32 {
    stroke(g, p, &[(pie(x, y, w, h, start, sweep), true)])
}
//= i32 GdipDrawBeziers(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipDrawBeziers(g: u32, p: u32, at: u32, n: u32) -> i32 {
    let points = point_array(at, n, false);
    if points.is_empty() {
        return INVALID;
    }
    stroke(g, p, &[(bezier(&points), false)])
}
//= i32 GdipDrawBezier(ptr, ptr, float, float, float, float, float, float, float, float)
#[no_mangle]
pub extern "C" fn x_GdipDrawBezier(g: u32, p: u32, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, h: f32, i: f32) -> i32 {
    stroke(g, p, &[(bezier(&vec![(a, b), (c, d), (e, f), (h, i)]), false)])
}

// ---- Paths ----------------------------------------------------------------------

//= i32 GdipCreatePath(i32, ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreatePath(mode: u32, to: u32) -> i32 {
    give(to, Thing::Path { figures: Vec::new(), open: false, winding: mode == 1 })
}
/// Add points to a path, going on from its figure if it has one open.
fn add(handle: u32, points: Points, closed: bool) -> i32 {
    let Some(Thing::Path { figures, open, .. }) = things().get_mut(&handle) else { return INVALID };
    match figures.last_mut() {
        Some(last) if *open && !closed => last.0.extend(points),
        _ => figures.push((points, closed)),
    }
    *open = !closed;
    OK
}
//= i32 GdipResetPath(ptr)
#[no_mangle]
pub extern "C" fn x_GdipResetPath(handle: u32) -> i32 {
    let Some(Thing::Path { figures, open, .. }) = things().get_mut(&handle) else { return INVALID };
    figures.clear();
    *open = false;
    OK
}
//= i32 GdipStartPathFigure(ptr)
#[no_mangle]
pub extern "C" fn x_GdipStartPathFigure(handle: u32) -> i32 {
    let Some(Thing::Path { open, .. }) = things().get_mut(&handle) else { return INVALID };
    *open = false;
    OK
}
//= i32 GdipClosePathFigure(ptr)
//= i32 GdipClosePathFigures(ptr) = x_GdipClosePathFigure
#[no_mangle]
pub extern "C" fn x_GdipClosePathFigure(handle: u32) -> i32 {
    let Some(Thing::Path { figures, open, .. }) = things().get_mut(&handle) else { return INVALID };
    if let Some(f) = figures.last_mut() {
        f.1 = true;
    }
    *open = false;
    OK
}
//= i32 GdipAddPathLine(ptr, float, float, float, float)
#[no_mangle]
pub extern "C" fn x_GdipAddPathLine(path: u32, x0: f32, y0: f32, x1: f32, y1: f32) -> i32 {
    add(path, vec![(x0, y0), (x1, y1)], false)
}
//= i32 GdipAddPathLineI(ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_GdipAddPathLineI(path: u32, x0: i32, y0: i32, x1: i32, y1: i32) -> i32 {
    x_GdipAddPathLine(path, x0 as f32, y0 as f32, x1 as f32, y1 as f32)
}
//= i32 GdipAddPathArc(ptr, float, float, float, float, float, float)
#[no_mangle]
pub extern "C" fn x_GdipAddPathArc(path: u32, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32 {
    add(path, arc(x, y, w, h, start, sweep), false)
}
//= i32 GdipAddPathArcI(ptr, i32, i32, i32, i32, float, float)
#[no_mangle]
pub extern "C" fn x_GdipAddPathArcI(path: u32, x: i32, y: i32, w: i32, h: i32, start: f32, sweep: f32) -> i32 {
    x_GdipAddPathArc(path, x as f32, y as f32, w as f32, h as f32, start, sweep)
}
//= i32 GdipAddPathBezier(ptr, float, float, float, float, float, float, float, float)
#[no_mangle]
pub extern "C" fn x_GdipAddPathBezier(path: u32, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32) -> i32 {
    add(path, bezier(&vec![(a, b), (c, d), (e, f), (g, h)]), false)
}
//= i32 GdipAddPathRectangle(ptr, float, float, float, float)
#[no_mangle]
pub extern "C" fn x_GdipAddPathRectangle(path: u32, x: f32, y: f32, w: f32, h: f32) -> i32 {
    add(path, corners(x, y, w, h), true)
}
//= i32 GdipAddPathRectangleI(ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_GdipAddPathRectangleI(path: u32, x: i32, y: i32, w: i32, h: i32) -> i32 {
    add(path, corners(x as f32, y as f32, w as f32, h as f32), true)
}
//= i32 GdipAddPathEllipse(ptr, float, float, float, float)
#[no_mangle]
pub extern "C" fn x_GdipAddPathEllipse(path: u32, x: f32, y: f32, w: f32, h: f32) -> i32 {
    add(path, oval(x, y, w, h), true)
}
//= i32 GdipAddPathEllipseI(ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_GdipAddPathEllipseI(path: u32, x: i32, y: i32, w: i32, h: i32) -> i32 {
    add(path, oval(x as f32, y as f32, w as f32, h as f32), true)
}
//= i32 GdipAddPathPolygon(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipAddPathPolygon(path: u32, at: u32, n: u32) -> i32 {
    add(path, point_array(at, n, false), true)
}
//= i32 GdipAddPathPolygonI(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipAddPathPolygonI(path: u32, at: u32, n: u32) -> i32 {
    add(path, point_array(at, n, true), true)
}
//= i32 GdipFillPath(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipFillPath(g: u32, b: u32, path: u32) -> i32 {
    let (Some(p), Some(Thing::Path { figures, winding, .. })) = (brush(b), things().get(&path)) else { return INVALID };
    let all: Vec<Points> = figures.iter().map(|f| f.0.clone()).collect();
    fill(g, &all, *winding, &p)
}
//= i32 GdipDrawPath(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipDrawPath(g: u32, p: u32, path: u32) -> i32 {
    let Some(Thing::Path { figures, .. }) = things().get(&path) else { return INVALID };
    let figures = figures.clone();
    stroke(g, p, &figures)
}

// ---- Images --------------------------------------------------------------------

/// `PixelFormat32bppARGB`, and the one with alpha multiplied in.
const ARGB: u32 = 0x26200a;
const PARGB: u32 = 0xe200b;
const RGB24: u32 = 0x21808;
const RGB32: u32 = 0x22009;

fn new_image(width: i32, height: i32, format: u32) -> u32 {
    let bitmap = new_bitmap(width, height, 32);
    let next = global!(NEXT: u32 = 0x0300_0000);
    *next += 4;
    things().insert(*next, Thing::Image { bitmap, format });
    *next
}

/// Read rows of a pixel format into an image.
fn load(to: &Surface, from: u32, stride: i32, format: u32, colors: &[u32]) {
    let bpp = (format >> 8 & 255).max(1);
    let row = from;
    let source = Surface {
        top: row,
        stride,
        width: to.width,
        height: to.height,
        bpp,
        masks: if format == 0x21005 { [0x7c00, 0x3e0, 0x1f] } else if format == 0x21006 { [0xf800, 0x7e0, 0x1f] } else { [0xff_0000, 0xff00, 0xff] },
        colors: colors.to_vec(),
    };
    for y in 0..to.height {
        for x in 0..to.width {
            let v = match format {
                ARGB | PARGB => source.raw(x, y),
                _ => 0xff00_0000 | source.get(x, y),
            };
            to.set_raw(x, y, v);
        }
    }
}

//= i32 GdipCreateBitmapFromScan0(i32, i32, i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreateBitmapFromScan0(width: i32, height: i32, stride: i32, format: u32, scan: u32, to: u32) -> i32 {
    if width <= 0 || height <= 0 {
        return INVALID;
    }
    let new = new_image(width, height, format);
    if scan != 0 {
        if let Some((s, _)) = image(new) {
            load(&s, scan, stride, format, &default_colors(format >> 8 & 255));
        }
    }
    write(to, new);
    OK
}
//= i32 GdipCreateBitmapFromHBITMAP(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreateBitmapFromHBITMAP(bitmap: u32, _palette: u32, to: u32) -> i32 {
    let Some(from) = gdi().bitmap(bitmap).map(|b| b.surface.clone()) else { return INVALID };
    let new = new_image(from.width, from.height, RGB32);
    if let Some((s, _)) = image(new) {
        for y in 0..from.height {
            for x in 0..from.width {
                s.set_raw(x, y, 0xff00_0000 | from.get(x, y));
            }
        }
    }
    write(to, new);
    OK
}
//= i32 GdipCreateHBITMAPFromBitmap(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipCreateHBITMAPFromBitmap(picture: u32, to: u32, _background: u32) -> i32 {
    let Some((from, _)) = image(picture) else { return INVALID };
    let new = new_bitmap(from.width, from.height, 32);
    if let Some(s) = gdi().bitmap(new).map(|b| b.surface.clone()) {
        for y in 0..from.height {
            for x in 0..from.width {
                s.set_raw(x, y, from.raw(x, y));
            }
        }
    }
    write(to, new);
    OK
}

/// The width and height that a picture's first bytes tell.
fn measure(data: &[u8]) -> Option<(i32, i32)> {
    let be16 = |i: usize| data.get(i..i + 2).map(|b| u16::from_be_bytes([b[0], b[1]]) as i32);
    if data.starts_with(b"\x89PNG") {
        return Some((be16(18)?, be16(22)?));
    }
    if data.starts_with(b"GIF8") {
        let le = |i: usize| data.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as i32);
        return Some((le(6)?, le(8)?));
    }
    if data.starts_with(&[0xff, 0xd8]) {
        let mut at = 2;
        while at + 9 < data.len() {
            let (mark, length) = (data[at + 1], be16(at + 2)? as usize);
            // A start of frame.
            if (0xc0..=0xcf).contains(&mark) && !matches!(mark, 0xc4 | 0xc8 | 0xcc) {
                return Some((be16(at + 7)?, be16(at + 5)?));
            }
            at += 2 + length;
        }
    }
    None
}

/// An image of a file's bytes: a bitmap file is read here, the others by the
/// page.
fn decode(data: u32, length: u32, to: u32) -> i32 {
    let all = bytes(data, length);
    if all.starts_with(b"BM") && length > 54 {
        let Some(dib) = blit::from_info(data + 14, data + read::<u32>(data + 10), 0, 0) else { return UNKNOWN_IMAGE };
        let from = dib.surface;
        let new = new_image(from.width, from.height, if from.bpp == 32 { RGB32 } else { RGB24 });
        // The numbers of an 8-bit image are kept, which a lock may ask for.
        if from.bpp == 8 {
            let all = (0..from.height).flat_map(|y| (0..from.width).map(move |x| (x, y)));
            indices().insert(new, all.map(|(x, y)| from.raw(x, y) as u8).collect());
        }
        if let Some((s, _)) = image(new) {
            for y in 0..from.height {
                for x in 0..from.width {
                    s.set_raw(x, y, 0xff00_0000 | from.get(x, y));
                }
            }
        }
        write(to, new);
        return OK;
    }
    let Some((width, height)) = measure(all).filter(|&(w, h)| w > 0 && h > 0 && w <= 16384 && h <= 16384) else {
        return UNKNOWN_IMAGE;
    };
    let new = new_image(width, height, ARGB);
    if let Some((s, _)) = image(new) {
        unsafe { host::blw_decode(data, length, s.top, width as u32, height as u32) };
    }
    write(to, new);
    OK
}
fn from_file(name: u32, to: u32) -> i32 {
    let mut path: Vec<u8> = chars(name, -1, true).iter().map(|&c| c as u8).collect();
    path.push(0);
    let at = alloc(path.len() as u32);
    bytes(at, path.len() as u32).copy_from_slice(&path);
    let handle = crate::files::x_CreateFileA(at, 0x8000_0000, 1, 0, 3, 0x80, 0);
    free(at);
    if handle == -1 {
        return NOT_FOUND;
    }
    let size = crate::files::x_GetFileSize(handle, 0) as u32;
    let (data, done) = (alloc(size), alloc(4));
    crate::files::x_ReadFile(handle, data, size, done, 0);
    crate::kernel::x_CloseHandle(handle);
    let answer = decode(data, size, to);
    free(data);
    free(done);
    answer
}
/// Read all of an `IStream`, by its `Read`.
fn from_stream(stream: u32, to: u32) -> i32 {
    if stream == 0 {
        return INVALID;
    }
    let method = read::<u32>(read::<u32>(stream) + 12);
    let (piece, done) = (alloc(65536), alloc(4));
    let mut all = Vec::new();
    loop {
        write(done, 0u32);
        call(method, &[stream, piece, 65536, done]);
        let n = read::<u32>(done).min(65536);
        if n == 0 || all.len() > 64 << 20 {
            break;
        }
        all.extend_from_slice(bytes(piece, n));
    }
    free(piece);
    free(done);
    if all.is_empty() {
        return UNKNOWN_IMAGE;
    }
    let data = alloc(all.len() as u32);
    bytes(data, all.len() as u32).copy_from_slice(&all);
    let answer = decode(data, all.len() as u32, to);
    free(data);
    answer
}
//= i32 GdipCreateBitmapFromFile(ptr, ptr)
//= i32 GdipCreateBitmapFromFileICM(ptr, ptr) = x_GdipCreateBitmapFromFile
//= i32 GdipLoadImageFromFile(ptr, ptr) = x_GdipCreateBitmapFromFile
//= i32 GdipLoadImageFromFileICM(ptr, ptr) = x_GdipCreateBitmapFromFile
#[no_mangle]
pub extern "C" fn x_GdipCreateBitmapFromFile(name: u32, to: u32) -> i32 {
    from_file(name, to)
}
//= i32 GdipCreateBitmapFromStream(ptr, ptr)
//= i32 GdipCreateBitmapFromStreamICM(ptr, ptr) = x_GdipCreateBitmapFromStream
//= i32 GdipLoadImageFromStream(ptr, ptr) = x_GdipCreateBitmapFromStream
//= i32 GdipLoadImageFromStreamICM(ptr, ptr) = x_GdipCreateBitmapFromStream
#[no_mangle]
pub extern "C" fn x_GdipCreateBitmapFromStream(stream: u32, to: u32) -> i32 {
    from_stream(stream, to)
}
//= i32 GdipCreateBitmapFromResource(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreateBitmapFromResource(module: u32, name: u32, to: u32) -> i32 {
    let bitmap = blit::x_LoadBitmapW(module, name);
    if bitmap == 0 {
        return NOT_FOUND;
    }
    let answer = x_GdipCreateBitmapFromHBITMAP(bitmap, 0, to);
    delete(bitmap);
    answer
}
// Nothing is saved.
//= i32 GdipSaveImageToFile(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipSaveImageToFile(_image: u32, _name: u32, _codec: u32, _params: u32) -> i32 {
    NOT_DONE
}
//= i32 GdipCloneImage(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipCloneImage(picture: u32, to: u32) -> i32 {
    let Some((from, format)) = image(picture) else { return INVALID };
    x_GdipCreateBitmapFromScan0(from.width, from.height, from.stride, format, from.top, to)
}
//= i32 GdipDisposeImage(ptr)
#[no_mangle]
pub extern "C" fn x_GdipDisposeImage(picture: u32) -> i32 {
    indices().remove(&picture);
    match things().remove(&picture) {
        Some(Thing::Image { bitmap, .. }) => {
            delete(bitmap);
            OK
        }
        _ => INVALID,
    }
}
fn about(picture: u32, to: u32, what: fn(&Surface, u32) -> u32) -> i32 {
    image(picture).map_or(INVALID, |(s, format)| {
        write(to, what(&s, format));
        OK
    })
}
//= i32 GdipGetImageWidth(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipGetImageWidth(picture: u32, to: u32) -> i32 {
    about(picture, to, |s, _| s.width as u32)
}
//= i32 GdipGetImageHeight(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipGetImageHeight(picture: u32, to: u32) -> i32 {
    about(picture, to, |s, _| s.height as u32)
}
//= i32 GdipGetImagePixelFormat(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipGetImagePixelFormat(picture: u32, to: u32) -> i32 {
    about(picture, to, |_, format| format)
}
//= i32 GdipGetImageDimension(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipGetImageDimension(picture: u32, width: u32, height: u32) -> i32 {
    image(picture).map_or(INVALID, |(s, _)| {
        write(width, s.width as f32);
        write(height, s.height as f32);
        OK
    })
}
//= i32 GdipBitmapGetPixel(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GdipBitmapGetPixel(picture: u32, x: i32, y: i32, to: u32) -> i32 {
    match image(picture) {
        Some((s, _)) if s.inside(x, y) => {
            write(to, s.raw(x, y));
            OK
        }
        _ => INVALID,
    }
}
//= i32 GdipBitmapSetPixel(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_GdipBitmapSetPixel(picture: u32, x: i32, y: i32, color: u32) -> i32 {
    match image(picture) {
        Some((s, _)) if s.inside(x, y) => {
            s.set_raw(x, y, color);
            OK
        }
        _ => INVALID,
    }
}
/// The rows that a locked bitmap gave out, until they are given back.
fn locks() -> &'static mut BTreeMap<u32, (u32, [i32; 4])> {
    global!(LOCKS: BTreeMap<u32, (u32, [i32; 4])> = BTreeMap::new())
}
/// The palette numbers of the pixels of 8-bit images, row by row.
fn indices() -> &'static mut BTreeMap<u32, Vec<u8>> {
    global!(INDICES: BTreeMap<u32, Vec<u8>> = BTreeMap::new())
}
/// The copies of those that are locked, to be freed.
fn index_locks() -> &'static mut BTreeMap<u32, u32> {
    global!(LOCKS: BTreeMap<u32, u32> = BTreeMap::new())
}
/// Locks that are to be written back from the program's own buffer: where it
/// is, how far apart its rows are, the bytes of a pixel and what part.
fn user_locks() -> &'static mut std::collections::BTreeMap<u32, (u32, i32, u32, [i32; 4])> {
    crate::core::global!(LOCKS: std::collections::BTreeMap<u32, (u32, i32, u32, [i32; 4])> = std::collections::BTreeMap::new())
}
//= i32 GdipBitmapLockBits(ptr, ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GdipBitmapLockBits(picture: u32, area: u32, flags: u32, format: u32, data: u32) -> i32 {
    let Some((s, own)) = image(picture) else { return INVALID };
    let [x, y, w, h]: [i32; 4] = if area == 0 { [0, 0, s.width, s.height] } else { std::array::from_fn(|i| read(area + 4 * i as u32)) };
    if x < 0 || y < 0 || w <= 0 || h <= 0 || x + w > s.width || y + h > s.height {
        return INVALID;
    }
    let format = if format == 0 { own } else { format };
    // `ImageLockModeUserInputBuf`: the pixels go where the program says.
    if flags & 4 != 0 {
        let (stride, to): (i32, u32) = (read(data + 8), read(data + 16));
        let size = (format >> 8 & 255) / 8;
        if size != 3 && size != 4 {
            return NOT_DONE;
        }
        for row in 0..h {
            for col in 0..w {
                let mut c = s.raw(x + col, y + row);
                if size == 4 && s.bpp != 32 {
                    c |= 0xff00_0000;
                }
                // `PixelFormat32bppPARGB` has the colours times the alpha.
                if format == 0x000e_200b {
                    let a = c >> 24;
                    let part = |at: u32| ((c >> at & 255) * a / 255) << at;
                    c = a << 24 | part(16) | part(8) | part(0);
                }
                let at = to.wrapping_add((row * stride + size as i32 * col) as u32);
                bytes(at, size).copy_from_slice(&c.to_le_bytes()[..size as usize]);
            }
        }
        // To be read back when it is unlocked, if it is to be written.
        if flags & 2 != 0 {
            user_locks().insert(data, (to, stride, size, [x, y, w, h]));
        }
        for (i, v) in [w as u32, h as u32, stride as u32, format].iter().enumerate() {
            write(data + 4 * i as u32, *v);
        }
        return OK;
    }
    // `PixelFormat8bppIndexed`, to read.
    if format == 0x0003_0803 {
        let Some(all) = indices().get(&picture) else { return NOT_DONE };
        let stride = (w + 3) & !3;
        let copy = alloc((stride * h) as u32);
        for row in 0..h {
            let from = ((y + row) * s.width + x) as usize;
            bytes(copy + (row * stride) as u32, w as u32).copy_from_slice(&all[from..from + w as usize]);
        }
        index_locks().insert(data, copy);
        for (i, v) in [w as u32, h as u32, stride as u32, format, copy, 0].iter().enumerate() {
            write(data + 4 * i as u32, *v);
        }
        return OK;
    }
    // 32 bits are the image's own; 24 are a copy.
    let scan = match format >> 8 & 255 {
        32 => s.top + (y * s.stride + 4 * x) as u32,
        24 => {
            let stride = row_bytes(w, 24);
            let copy = alloc((stride * h) as u32);
            for row in 0..h {
                for col in 0..w {
                    let c = s.raw(x + col, y + row);
                    bytes(copy + (row * stride + 3 * col) as u32, 3).copy_from_slice(&c.to_le_bytes()[..3]);
                }
            }
            locks().insert(data, (copy, [x, y, w, h]));
            copy
        }
        _ => return NOT_DONE,
    };
    let stride = if format >> 8 & 255 == 24 { row_bytes(w, 24) } else { s.stride };
    for (i, v) in [w as u32, h as u32, stride as u32, format, scan, 0].iter().enumerate() {
        write(data + 4 * i as u32, *v);
    }
    OK
}
//= i32 GdipBitmapUnlockBits(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipBitmapUnlockBits(picture: u32, data: u32) -> i32 {
    let Some((s, _)) = image(picture) else { return INVALID };
    if let Some((from, stride, size, [x, y, w, h])) = user_locks().remove(&data) {
        for row in 0..h {
            for col in 0..w {
                let mut c = [0, 0, 0, 0xff];
                let at = from.wrapping_add((row * stride + size as i32 * col) as u32);
                c[..size as usize].copy_from_slice(bytes(at, size));
                s.set_raw(x + col, y + row, u32::from_le_bytes(c));
            }
        }
    }
    if let Some(copy) = index_locks().remove(&data) {
        free(copy);
    }
    if let Some((copy, [x, y, w, h])) = locks().remove(&data) {
        let stride = row_bytes(w, 24);
        for row in 0..h {
            for col in 0..w {
                let p = bytes(copy + (row * stride + 3 * col) as u32, 3);
                s.set_raw(x + col, y + row, 0xff00_0000 | u32::from_le_bytes([p[0], p[1], p[2], 0]));
            }
        }
        free(copy);
    }
    OK
}

/// Draw a part of an image over three corners of where it goes.
fn draw_image(g_handle: u32, picture: u32, to: [(f32, f32); 3], from: [f32; 4]) -> i32 {
    let (Some(g), Some((source, format))) = (graphics(g_handle), image(picture)) else { return INVALID };
    let Some(d) = dc(g.dc) else { return INVALID };
    let m = then(g.transform, d.transform());
    let [a, b, c] = to.map(|p| apply(m, p));
    let (u, v) = ((b.0 - a.0, b.1 - a.1), (c.0 - a.0, c.1 - a.1));
    let det = u.0 * v.1 - u.1 * v.0;
    if det == 0.0 {
        return OK;
    }
    let s = target(d);
    let mut clip = clip_of(d, &s);
    if let Some(c) = &g.clip {
        clip = region::combine(&clip, c, region::AND);
    }
    let mut through = d.clone();
    through.clip = Some(clip);
    let fourth = (b.0 + v.0, b.1 + v.1);
    let copy = g.copy;
    clipped(&through, &s, &spans_of(&[vec![a, b, fourth, c]], true), |x, y| {
        let p = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
        let i = (from[0] + (p.0 * v.1 - p.1 * v.0) / det * from[2]).floor() as i32;
        let j = (from[1] + (u.0 * p.1 - u.1 * p.0) / det * from[3]).floor() as i32;
        if source.inside(i, j) {
            let mut color = source.raw(i, j);
            if format == PARGB && color >> 24 != 0 {
                let alpha = color >> 24;
                let plain = |n: u32| ((color >> n & 255) * 255 / alpha).min(255) << n;
                color = alpha << 24 | plain(0) | plain(8) | plain(16);
            }
            over(&s, x, y, color, 255, copy);
        }
    });
    touched(d);
    OK
}
fn image_in(g: u32, picture: u32, x: f32, y: f32, w: f32, h: f32, from: Option<[f32; 4]>) -> i32 {
    let Some((s, _)) = image(picture) else { return INVALID };
    let from = from.unwrap_or([0.0, 0.0, s.width as f32, s.height as f32]);
    draw_image(g, picture, [(x, y), (x + w, y), (x, y + h)], from)
}
fn image_at(g: u32, picture: u32, x: f32, y: f32) -> i32 {
    let Some((s, _)) = image(picture) else { return INVALID };
    image_in(g, picture, x, y, s.width as f32, s.height as f32, None)
}
//= i32 GdipDrawImage(ptr, ptr, float, float)
#[no_mangle]
pub extern "C" fn x_GdipDrawImage(g: u32, picture: u32, x: f32, y: f32) -> i32 {
    image_at(g, picture, x, y)
}
//= i32 GdipDrawImageI(ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_GdipDrawImageI(g: u32, picture: u32, x: i32, y: i32) -> i32 {
    image_at(g, picture, x as f32, y as f32)
}
//= i32 GdipDrawImageRect(ptr, ptr, float, float, float, float)
#[no_mangle]
pub extern "C" fn x_GdipDrawImageRect(g: u32, picture: u32, x: f32, y: f32, w: f32, h: f32) -> i32 {
    image_in(g, picture, x, y, w, h, None)
}
//= i32 GdipDrawImageRectI(ptr, ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_GdipDrawImageRectI(g: u32, picture: u32, x: i32, y: i32, w: i32, h: i32) -> i32 {
    image_in(g, picture, x as f32, y as f32, w as f32, h as f32, None)
}
//= i32 GdipDrawImagePointRect(ptr, ptr, float, float, float, float, float, float, i32)
#[no_mangle]
pub extern "C" fn x_GdipDrawImagePointRect(g: u32, picture: u32, x: f32, y: f32, sx: f32, sy: f32, sw: f32, sh: f32, _unit: u32) -> i32 {
    image_in(g, picture, x, y, sw, sh, Some([sx, sy, sw, sh]))
}
//= i32 GdipDrawImagePointRectI(ptr, ptr, i32, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_GdipDrawImagePointRectI(g: u32, picture: u32, x: i32, y: i32, sx: i32, sy: i32, sw: i32, sh: i32, unit: u32) -> i32 {
    x_GdipDrawImagePointRect(g, picture, x as f32, y as f32, sx as f32, sy as f32, sw as f32, sh as f32, unit)
}
//= i32 GdipDrawImageRectRect(ptr, ptr, float, float, float, float, float, float, float, float, i32, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipDrawImageRectRect(g: u32, picture: u32, x: f32, y: f32, w: f32, h: f32, sx: f32, sy: f32, sw: f32, sh: f32, _unit: u32, _attributes: u32, _abort: u32, _data: u32) -> i32 {
    image_in(g, picture, x, y, w, h, Some([sx, sy, sw, sh]))
}
//= i32 GdipDrawImageRectRectI(ptr, ptr, i32, i32, i32, i32, i32, i32, i32, i32, i32, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipDrawImageRectRectI(g: u32, picture: u32, x: i32, y: i32, w: i32, h: i32, sx: i32, sy: i32, sw: i32, sh: i32, _unit: u32, _attributes: u32, _abort: u32, _data: u32) -> i32 {
    image_in(g, picture, x as f32, y as f32, w as f32, h as f32, Some([sx as f32, sy as f32, sw as f32, sh as f32]))
}
//= i32 GdipDrawImagePoints(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipDrawImagePoints(g: u32, picture: u32, at: u32, n: u32) -> i32 {
    let (Some((s, _)), true) = (image(picture), n == 3) else { return INVALID };
    let p = point_array(at, 3, false);
    draw_image(g, picture, [p[0], p[1], p[2]], [0.0, 0.0, s.width as f32, s.height as f32])
}
// How an image's colors are changed as it is drawn is not followed.
//= i32 GdipCreateImageAttributes(ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreateImageAttributes(to: u32) -> i32 {
    give(to, Thing::Matrix(IDENTITY))
}
//= i32 GdipDisposeImageAttributes(ptr) = x_GdipDeleteBrush
//= i32 GdipSetImageAttributesWrapMode(ptr, i32, i32, i32) => 0
//= i32 GdipSetImageAttributesColorMatrix(ptr, i32, i32, ptr, ptr, i32) => 0

// ---- Text ----------------------------------------------------------------------

//= i32 GdipCreateFontFamilyFromName(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreateFontFamilyFromName(name: u32, _collection: u32, to: u32) -> i32 {
    let name: String = chars(name, -1, true).into_iter().filter_map(char::from_u32).collect();
    give(to, Thing::Family(name))
}
fn family(name: &str, to: u32) -> i32 {
    give(to, Thing::Family(name.into()))
}
//= i32 GdipGetGenericFontFamilySansSerif(ptr)
#[no_mangle]
pub extern "C" fn x_GdipGetGenericFontFamilySansSerif(to: u32) -> i32 {
    family("Arial", to)
}
//= i32 GdipGetGenericFontFamilySerif(ptr)
#[no_mangle]
pub extern "C" fn x_GdipGetGenericFontFamilySerif(to: u32) -> i32 {
    family("Times New Roman", to)
}
//= i32 GdipGetGenericFontFamilyMonospace(ptr)
#[no_mangle]
pub extern "C" fn x_GdipGetGenericFontFamilyMonospace(to: u32) -> i32 {
    family("Courier New", to)
}
//= i32 GdipCreateFont(ptr, float, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreateFont(of: u32, size: f32, style: u32, unit: u32, to: u32) -> i32 {
    let Some(Thing::Family(name)) = things().get(&of) else { return NO_FONT };
    // Points are 96/72 of a pixel; a pixel and the world's unit are one.
    let size = if unit == 3 { size * 96.0 / 72.0 } else { size };
    give(to, Thing::Font { family: name.clone(), size, style })
}
//= i32 GdipCreateFontFromDC(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreateFontFromDC(handle: u32, to: u32) -> i32 {
    let Some(d) = dc(handle) else { return INVALID };
    let f = gdi().font(d.font);
    let style = (f.weight >= 600) as u32 | (f.italic as u32) << 1 | (f.underline as u32) << 2 | (f.strike as u32) << 3;
    give(to, Thing::Font { family: f.face, size: if f.height < 0 { -f.height as f32 } else { f.height as f32 / 1.15 }, style })
}
//= i32 GdipCreateStringFormat(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreateStringFormat(flags: u32, _language: u32, to: u32) -> i32 {
    give(to, Thing::Format { align: 0, line: 0, flags })
}
//= i32 GdipStringFormatGetGenericDefault(ptr)
//= i32 GdipStringFormatGetGenericTypographic(ptr) = x_GdipStringFormatGetGenericDefault
#[no_mangle]
pub extern "C" fn x_GdipStringFormatGetGenericDefault(to: u32) -> i32 {
    give(to, Thing::Format { align: 0, line: 0, flags: 0 })
}
//= i32 GdipSetStringFormatAlign(ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipSetStringFormatAlign(handle: u32, how: u32) -> i32 {
    match things().get_mut(&handle) {
        Some(Thing::Format { align, .. }) => {
            *align = how;
            OK
        }
        _ => INVALID,
    }
}
//= i32 GdipSetStringFormatLineAlign(ptr, i32)
#[no_mangle]
pub extern "C" fn x_GdipSetStringFormatLineAlign(handle: u32, how: u32) -> i32 {
    match things().get_mut(&handle) {
        Some(Thing::Format { line, .. }) => {
            *line = how;
            OK
        }
        _ => INVALID,
    }
}
//= i32 GdipSetStringFormatFlags|GdipSetStringFormatTrimming|GdipSetStringFormatHotkeyPrefix(ptr, i32) => 0

/// A context of its own for text, with a font selected and the graphics's
/// transform and clip.
fn text_dc(g: &Graphics, font_handle: u32) -> Option<(Dc, u32)> {
    let Some(Thing::Font { family, size, style }) = things().get(&font_handle) else { return None };
    let font = gdi().add(Object::Font(Font {
        height: -(size.round() as i32).max(1),
        weight: if style & 1 != 0 { 700 } else { 400 },
        italic: style & 2 != 0,
        underline: style & 4 != 0,
        strike: style & 8 != 0,
        face: family.clone(),
        ..Font::default()
    }));
    let d = dc(g.dc)?;
    let mut own = d.clone();
    own.world = then(g.transform, own.world);
    own.font = font;
    own.opaque = false;
    own.align = 0;
    own.extra = 0;
    own.justify = (0, 0);
    if let Some(c) = &g.clip {
        own.clip = Some(region::combine(&clip_of(d, &target(d)), c, region::AND));
    }
    Some((own, font))
}

/// Where the program's `WCHAR`s fit in a width: its lines.
fn wrap(d: &Dc, all: &[u32], width: f32, wrapping: bool) -> Vec<Vec<u32>> {
    let mut lines = Vec::new();
    for paragraph in all.split(|&c| c == 10) {
        let mut line: Vec<u32> = paragraph.iter().copied().filter(|&c| c != 13).collect();
        while wrapping && width > 0.0 && text::extent(d, &line).0 as f32 > width {
            let fits = (0..line.len()).rev().find(|&i| line[i] == 32 && text::extent(d, &line[..i]).0 as f32 <= width);
            let Some(cut) = fits.or_else(|| line.iter().position(|&c| c == 32)) else { break };
            let rest = line.split_off(cut + 1);
            line.pop();
            lines.push(std::mem::replace(&mut line, rest));
        }
        lines.push(line);
    }
    lines
}

//= i32 GdipDrawString(ptr, wstr, i32, ptr, ptr, ptr, ptr) = x_GdipDrawString
#[no_mangle]
pub extern "C" fn x_GdipDrawString(g_handle: u32, narrow: u32, count: i32, font_handle: u32, area: u32, format: u32, with: u32) -> i32 {
    let Some(g) = graphics(g_handle) else { return INVALID };
    let g = g.clone();
    let Some((mut d, temporary)) = text_dc(&g, font_handle) else { return INVALID };
    // The marshalling has made the text narrow, up to its zero.
    let mut all: Vec<u32> = String::from_utf8_lossy(cstr(narrow)).chars().map(|c| c as u32).collect();
    if count >= 0 {
        all.truncate(count as usize);
    }
    let [x, y, w, h]: [f32; 4] = floats(area);
    let (align, line_align, flags) = match things().get(&format) {
        Some(Thing::Format { align, line, flags }) => (*align, *line, *flags),
        _ => (0, 0, 0),
    };
    let paint = brush(with).unwrap_or(Paint::Solid(0xff00_0000));
    d.text_color = color_at(&paint, x, y) & 0xff_ffff;
    let tall = text::extent(&d, &[]).1.max(1) as f32;
    let lines = wrap(&d, &all, w, flags & 0x1000 == 0);
    let block = tall * lines.len() as f32;
    let top = match line_align {
        1 => y + (h - block) / 2.0,
        2 => y + h - block,
        _ => y,
    };
    for (i, line) in lines.iter().enumerate() {
        let width = text::extent(&d, line).0 as f32;
        // With no width, the point is what it is aligned to.
        let left = match align {
            1 => x + (w - width) / 2.0,
            2 => x + w - width,
            _ => x,
        };
        text::place(&mut d, left.round() as i32, (top + tall * i as f32).round() as i32, line);
    }
    delete(temporary);
    OK
}
//= i32 GdipMeasureString(ptr, wstr, i32, ptr, ptr, ptr, ptr, ptr, ptr) = x_GdipMeasureString
#[no_mangle]
pub extern "C" fn x_GdipMeasureString(g_handle: u32, narrow: u32, count: i32, font_handle: u32, area: u32, format: u32, bounds: u32, fitted: u32, filled: u32) -> i32 {
    let Some(g) = graphics(g_handle) else { return INVALID };
    let g = g.clone();
    let Some((d, temporary)) = text_dc(&g, font_handle) else { return INVALID };
    let mut all: Vec<u32> = String::from_utf8_lossy(cstr(narrow)).chars().map(|c| c as u32).collect();
    if count >= 0 {
        all.truncate(count as usize);
    }
    let [x, y, w, _]: [f32; 4] = floats(area);
    let flags = match things().get(&format) {
        Some(Thing::Format { flags, .. }) => *flags,
        _ => 0,
    };
    let lines = wrap(&d, &all, w, flags & 0x1000 == 0);
    let widest = lines.iter().map(|l| text::extent(&d, l).0).max().unwrap_or(0);
    let height = text::extent(&d, &[]).1 * lines.len() as i32;
    for (i, v) in [x, y, widest as f32, height as f32].iter().enumerate() {
        write(bounds + 4 * i as u32, *v);
    }
    put(fitted, all.len() as u32);
    put(filled, lines.len() as u32);
    delete(temporary);
    OK
}

// Regions of GDI are not made into GDI+'s: what is drawn is not clipped by one.
//= i32 GdipCreateRegionHrgn(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GdipCreateRegionHrgn(_region: u32, to: u32) -> i32 {
    write(to, 1u32);
    0
}
//= i32 GdipSetClipRegion(ptr, ptr, i32) => 0
//= i32 GdipFillRegion(ptr, ptr, ptr) => 0
//= i32 GdipDeleteRegion(ptr) => 0
//= i32 GdipCreateFontFromLogfontA(ptr, ptr, ptr) => 3
//= i32 GdipImageRotateFlip(ptr, i32) => 0
