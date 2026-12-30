//! user32's part of drawing: painting windows, the rectangle functions, fills
//! and the colors of the system.

use super::draw::{brush_ink, clipped, fill_spans, rect_spans, Ink};
use super::*;

/// `COLOR_*`, as `0x00BBGGRR`.
pub fn system_color(n: i32) -> u32 {
    const COLORS: [u32; 31] = [
        0xc8c8c8, 0x000000, 0xd1b499, 0xdbcdbf, 0xf0f0f0, 0xffffff, 0x646464, 0x000000, 0x000000, 0x000000, 0xb4b4b4, 0xfcf7f4,
        0xababab, 0xd77800, 0xffffff, 0xf0f0f0, 0xa0a0a0, 0x6d6d6d, 0x000000, 0x000000, 0xffffff, 0x696969, 0xe3e3e3, 0x000000,
        0xe1ffff, 0x000000, 0xcc6600, 0xead1b9, 0xf2e4d7, 0xd77800, 0xf0f0f0,
    ];
    COLORS.get(n as usize).copied().unwrap_or(0)
}
//= i32 GetSysColor(i32)
#[no_mangle]
pub extern "C" fn x_GetSysColor(n: i32) -> u32 {
    system_color(n)
}
//= i32 GetSysColorBrush(i32)
#[no_mangle]
pub extern "C" fn x_GetSysColorBrush(n: i32) -> u32 {
    let made = global!(BRUSHES: BTreeMap<i32, u32> = BTreeMap::new());
    *made.entry(n).or_insert_with(|| x_CreateSolidBrush(system_color(n)))
}
//= i32 SetSysColors(i32, ptr, ptr) => 1

pub fn get_rect(at: u32) -> [i32; 4] {
    std::array::from_fn(|i| read(at + 4 * i as u32))
}
pub fn put_rect(to: u32, r: [i32; 4]) {
    if to != 0 {
        r.iter().enumerate().for_each(|(i, v)| write(to + 4 * i as u32, *v));
    }
}
fn is_empty(r: [i32; 4]) -> bool {
    r[0] >= r[2] || r[1] >= r[3]
}

//= i32 SetRect(ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SetRect(to: u32, l: i32, t: i32, r: i32, b: i32) -> i32 {
    put_rect(to, [l, t, r, b]);
    1
}
//= i32 SetRectEmpty(ptr)
#[no_mangle]
pub extern "C" fn x_SetRectEmpty(to: u32) -> i32 {
    put_rect(to, [0; 4]);
    1
}
//= i32 CopyRect(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_CopyRect(to: u32, from: u32) -> i32 {
    put_rect(to, get_rect(from));
    1
}
//= i32 IsRectEmpty(ptr)
#[no_mangle]
pub extern "C" fn x_IsRectEmpty(at: u32) -> i32 {
    is_empty(get_rect(at)) as i32
}
//= i32 EqualRect(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_EqualRect(a: u32, b: u32) -> i32 {
    (get_rect(a) == get_rect(b)) as i32
}
//= i32 OffsetRect(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_OffsetRect(at: u32, x: i32, y: i32) -> i32 {
    let r = get_rect(at);
    put_rect(at, [r[0] + x, r[1] + y, r[2] + x, r[3] + y]);
    1
}
//= i32 InflateRect(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_InflateRect(at: u32, x: i32, y: i32) -> i32 {
    let r = get_rect(at);
    put_rect(at, [r[0] - x, r[1] - y, r[2] + x, r[3] + y]);
    1
}
// The point is two words.
//= i32 PtInRect(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_PtInRect(at: u32, x: i32, y: i32) -> i32 {
    let r = get_rect(at);
    (x >= r[0] && x < r[2] && y >= r[1] && y < r[3]) as i32
}
//= i32 IntersectRect(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IntersectRect(to: u32, a: u32, b: u32) -> i32 {
    let (a, b) = (get_rect(a), get_rect(b));
    let r = [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])];
    put_rect(to, if is_empty(r) { [0; 4] } else { r });
    !is_empty(r) as i32
}
//= i32 UnionRect(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_UnionRect(to: u32, a: u32, b: u32) -> i32 {
    let r = union(get_rect(a), get_rect(b));
    put_rect(to, r);
    !is_empty(r) as i32
}
fn union(a: [i32; 4], b: [i32; 4]) -> [i32; 4] {
    match (is_empty(a), is_empty(b)) {
        (true, true) => [0; 4],
        (true, false) => b,
        (false, true) => a,
        _ => [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])],
    }
}
//= i32 SubtractRect(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SubtractRect(to: u32, a: u32, b: u32) -> i32 {
    let a = get_rect(a);
    let left = region::combine(&region::rect(a), &region::rect(get_rect(b)), region::DIFF);
    // Only a rectangle can be said.
    let r = if left.len() > 1 { a } else { left.first().copied().unwrap_or([0; 4]) };
    put_rect(to, r);
    !is_empty(r) as i32
}

fn paint_rect(handle: u32, r: [i32; 4], brush: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let ink = brush_ink(d, &gdi().brush(brush), false);
    fill_spans(d, &rect_spans(d, r[0], r[1], r[2], r[3]), &ink, 13);
    1
}
//= i32 FillRect(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_FillRect(handle: u32, at: u32, brush: u32) -> i32 {
    paint_rect(handle, get_rect(at), brush)
}
//= i32 FrameRect(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_FrameRect(handle: u32, at: u32, brush: u32) -> i32 {
    let [l, t, r, b] = get_rect(at);
    if l >= r || t >= b {
        return 1;
    }
    for side in [[l, t, r, t + 1], [l, b - 1, r, b], [l, t, l + 1, b], [r - 1, t, r, b]] {
        paint_rect(handle, side, brush);
    }
    1
}
fn invert(handle: u32, r: [i32; 4], dotted: bool) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let s = target(d);
    clipped(d, &s, &rect_spans(d, r[0], r[1], r[2], r[3]), |x, y| {
        if !dotted || (x + y) & 1 == 0 {
            s.set(x, y, !s.get(x, y) & 0xff_ffff);
        }
    });
    touched(d);
    1
}
//= i32 InvertRect(i32, ptr)
#[no_mangle]
pub extern "C" fn x_InvertRect(handle: u32, at: u32) -> i32 {
    invert(handle, get_rect(at), false)
}
//= i32 DrawFocusRect(i32, ptr)
#[no_mangle]
pub extern "C" fn x_DrawFocusRect(handle: u32, at: u32) -> i32 {
    let [l, t, r, b] = get_rect(at);
    for side in [[l, t, r, t + 1], [l, b - 1, r, b], [l, t + 1, l + 1, b - 1], [r - 1, t + 1, r, b - 1]] {
        invert(handle, side, true);
    }
    1
}

/// One ring of a raised or sunken edge, which leaves `r` inside it.
fn ring(handle: u32, r: &mut [i32; 4], flags: u32, light: u32, dark: u32) {
    let Some(d) = dc(handle) else { return };
    let [l, t, rr, b] = *r;
    let sides = [(1, [l, t, l + 1, b], light), (2, [l, t, rr, t + 1], light), (4, [rr - 1, t, rr, b], dark), (8, [l, b - 1, rr, b], dark)];
    for (flag, side, color) in sides {
        if flags & flag != 0 {
            fill_spans(d, &rect_spans(d, side[0], side[1], side[2], side[3]), &Ink::Color(swap(system_color(color as i32))), 13);
        }
    }
    *r = [l + (flags & 1) as i32, t + (flags >> 1 & 1) as i32, rr - (flags >> 2 & 1) as i32, b - (flags >> 3 & 1) as i32];
}
//= i32 DrawEdge(i32, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_DrawEdge(handle: u32, at: u32, edge: u32, flags: u32) -> i32 {
    let mut r = get_rect(at);
    // Outer and inner, raised or sunken.
    if edge & 3 != 0 {
        let raised = edge & 1 != 0;
        ring(handle, &mut r, flags, if raised { 22 } else { 16 }, if raised { 21 } else { 20 });
    }
    if edge & 12 != 0 {
        let raised = edge & 4 != 0;
        ring(handle, &mut r, flags, if raised { 20 } else { 21 }, if raised { 16 } else { 22 });
    }
    // `BF_MIDDLE` and `BF_ADJUST`.
    if flags & 0x800 != 0 {
        paint_rect(handle, r, 16);
    }
    if flags & 0x2000 != 0 {
        put_rect(at, r);
    }
    1
}
//= i32 DrawFrameControl(i32, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_DrawFrameControl(handle: u32, at: u32, _kind: u32, state: u32) -> i32 {
    let r = get_rect(at);
    let copy = alloc(16);
    put_rect(copy, r);
    paint_rect(handle, r, 16);
    x_DrawEdge(handle, copy, if state & 0x200 != 0 { 10 } else { 5 }, 15);
    free(copy);
    1
}

// ---- Painting windows -----------------------------------------------------------

/// The part of each window that is to be painted again, and whether its
/// background is to be erased first.
fn invalid() -> &'static mut BTreeMap<u32, ([i32; 4], bool)> {
    global!(INVALID: BTreeMap<u32, ([i32; 4], bool)> = BTreeMap::new())
}

pub fn invalidate(window: u32, area: Option<[i32; 4]>, erase: bool) {
    let (w, h) = user::size_of(window);
    let area = area.unwrap_or([0, 0, w, h]);
    let entry = invalid().entry(window).or_insert(([0; 4], false));
    *entry = (union(entry.0, area), entry.1 || erase);
    crate::core::changed();
}

/// A window that waits to be painted, of those that `wanted` takes.
pub fn waiting(wanted: impl Fn(u32) -> bool) -> Option<u32> {
    invalid().keys().copied().find(|&w| wanted(w))
}

pub fn forget(window: u32) {
    invalid().remove(&window);
}

//= i32 InvalidateRect(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_InvalidateRect(window: u32, at: u32, erase: i32) -> i32 {
    let window = if window == 0 { user::main_window() } else { window };
    invalidate(window, (at != 0).then(|| get_rect(at)), erase != 0);
    1
}
//= i32 InvalidateRgn(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_InvalidateRgn(window: u32, source: u32, erase: i32) -> i32 {
    invalidate(window, gdi().region(source).map(|r| region::bounds(r)), erase != 0);
    1
}
//= i32 ValidateRect(i32, ptr)
//= i32 ValidateRgn(i32, i32) = x_ValidateRect
#[no_mangle]
pub extern "C" fn x_ValidateRect(window: u32, _area: u32) -> i32 {
    forget(window);
    1
}
//= i32 GetUpdateRect(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetUpdateRect(window: u32, to: u32, _erase: i32) -> i32 {
    let area = invalid().get(&window).map(|a| a.0);
    put_rect(to, area.unwrap_or([0; 4]));
    area.is_some() as i32
}
//= i32 RedrawWindow(i32, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_RedrawWindow(window: u32, at: u32, _region: u32, flags: u32) -> i32 {
    let window = if window == 0 { user::main_window() } else { window };
    // `RDW_INVALIDATE`, `RDW_VALIDATE` and `RDW_UPDATENOW`.
    if flags & 1 != 0 {
        invalidate(window, (at != 0).then(|| get_rect(at)), flags & 4 != 0);
    }
    if flags & 8 != 0 {
        forget(window);
    }
    if flags & 0x100 != 0 {
        user::x_UpdateWindow(window);
    }
    1
}
//= i32 BeginPaint(i32, ptr)
#[no_mangle]
pub extern "C" fn x_BeginPaint(window: u32, to: u32) -> u32 {
    let (w, h) = user::size_of(window);
    let (area, erase) = invalid().remove(&window).unwrap_or(([0, 0, w, h], false));
    let handle = x_GetDC(window);
    if let Some(d) = dc(handle) {
        d.clip = Some(region::rect(area));
    }
    // `WM_ERASEBKGND`.
    let erased = erase && user::send(window, 0x14, handle, 0) != 0;
    bytes(to, 64).fill(0);
    write(to, handle);
    write(to + 4, (erase && !erased) as u32);
    put_rect(to + 8, area);
    handle
}
//= i32 EndPaint(i32, ptr)
#[no_mangle]
pub extern "C" fn x_EndPaint(window: u32, _paint: u32) -> i32 {
    if let Some(d) = dc(x_GetDC(window)) {
        d.clip = None;
    }
    flush(16.0);
    1
}
//= i32 ScrollDC(i32, i32, i32, ptr, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_ScrollDC(handle: u32, x: i32, y: i32, scroll: u32, _clip: u32, _region: u32, update: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let s = target(d);
    let [l, t, r, b] = if scroll != 0 { get_rect(scroll) } else { [0, 0, s.width, s.height] };
    super::blit::x_BitBlt(handle, l + x.max(0), t + y.max(0), r - l - x.abs(), b - t - y.abs(), handle, l - x.min(0), t - y.min(0), 0x00cc_0020);
    put_rect(update, [l, t, r, b]);
    1
}
//= i32 ScrollWindow(i32, i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_ScrollWindow(window: u32, x: i32, y: i32, scroll: u32, clip: u32) -> i32 {
    x_ScrollDC(x_GetDC(window), x, y, scroll, clip, 0, 0);
    invalidate(window, None, false);
    1
}
//= i32 SetWindowRgn(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SetWindowRgn(_window: u32, region: u32, _redraw: i32) -> i32 {
    delete(region);
    1
}
