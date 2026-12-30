//! Lines, shapes, fills and paths. All of them end as runs of pixels in rows.

use super::*;
use std::f32::consts::{PI, TAU};

/// A row, and from where to before where in it.
pub type Span = (i32, i32, i32);
type Points = Vec<(f32, f32)>;

/// `R2_*` and the codes of blits are tables of what each pair or triple of bits
/// gives.
pub fn rop2(code: u32, pen: u32, under: u32) -> u32 {
    let table = code.wrapping_sub(1);
    let mut out = 0;
    for (i, p, d) in [(0, !pen, !under), (1, !pen, under), (2, pen, !under), (3, pen, under)] {
        if table >> i & 1 != 0 {
            out |= p & d;
        }
    }
    out
}

/// What a fill is painted with.
pub enum Ink {
    None,
    Color(u32),
    Hatch(u32, u32, Option<u32>),
    Pattern(Surface),
}

pub fn brush_ink(d: &Dc, brush: &Brush, stock_dc: bool) -> Ink {
    let color = if stock_dc { d.brush_color } else { brush.color };
    match brush.style {
        1 => Ink::None,
        2 => Ink::Hatch(brush.hatch, color, d.opaque.then_some(d.back_color)),
        3 => brush.pattern.clone().map_or(Ink::None, Ink::Pattern),
        _ => Ink::Color(color),
    }
}

pub fn ink(d: &Dc) -> Ink {
    brush_ink(d, &gdi().brush(d.brush), d.brush == STOCK + 18)
}

impl Ink {
    pub fn at(&self, x: i32, y: i32, origin: (i32, i32)) -> Option<u32> {
        let (x, y) = (x - origin.0, y - origin.1);
        match self {
            Ink::None => None,
            Ink::Color(c) => Some(*c),
            Ink::Hatch(kind, color, back) => {
                let (h, v) = (y & 7 == 3, x & 7 == 4);
                let (f, b) = ((x - y) & 7 == 0, (x + y) & 7 == 7);
                let on = match kind {
                    0 => h,
                    1 => v,
                    2 => f,
                    3 => b,
                    4 => h || v,
                    _ => f || b,
                };
                if on {
                    Some(*color)
                } else {
                    *back
                }
            }
            Ink::Pattern(s) => Some(s.get(x.rem_euclid(s.width.max(1)), y.rem_euclid(s.height.max(1)))),
        }
    }
}

/// Call `f` for each part of the spans that the context may draw on.
pub fn clipped(d: &Dc, s: &Surface, spans: &[Span], mut f: impl FnMut(i32, i32)) {
    let clip = clip_of(d, s);
    for &(y, l, r) in spans {
        for c in clip.iter().filter(|c| y >= c[1] && y < c[3]) {
            for x in l.max(c[0])..r.min(c[2]) {
                f(x, y);
            }
        }
    }
}

/// Paint spans of the device with an ink, as the context's drawing mode says.
pub fn fill_spans(d: &Dc, spans: &[Span], ink: &Ink, mode: u32) {
    if matches!(ink, Ink::None) {
        return;
    }
    let s = target(d);
    // One color over, which is most of what there is, needs no reading.
    let plain = match ink {
        Ink::Color(c) if mode == 13 => Some(s.bits(*c)),
        _ => None,
    };
    clipped(d, &s, spans, |x, y| match plain {
        Some(bits) => s.set_raw(x, y, bits),
        None => {
            if let Some(c) = ink.at(x, y, d.brush_org) {
                let v = if mode == 13 { s.bits(c) } else { rop2(mode, s.bits(c), s.raw(x, y)) };
                s.set_raw(x, y, v);
            }
        }
    });
    touched(d);
}

/// The pixels whose middles are inside figures given in device units.
pub fn spans_of(figures: &[Points], winding: bool) -> Vec<Span> {
    let edges: Vec<((f32, f32), (f32, f32))> = figures
        .iter()
        .filter(|f| f.len() > 1)
        .flat_map(|f| (0..f.len()).map(|i| (f[i], f[(i + 1) % f.len()])))
        .filter(|e| e.0 .1 != e.1 .1)
        .collect();
    let low = edges.iter().map(|e| e.0 .1.min(e.1 .1)).fold(f32::MAX, f32::min).max(-16384.0);
    let high = edges.iter().map(|e| e.0 .1.max(e.1 .1)).fold(f32::MIN, f32::max).min(16384.0);
    let mut out = Vec::new();
    let mut crossings = Vec::new();
    for y in low.floor() as i32..high.ceil() as i32 {
        let middle = y as f32 + 0.5;
        crossings.clear();
        for &((ax, ay), (bx, by)) in &edges {
            if (ay <= middle) != (by <= middle) {
                crossings.push((ax + (middle - ay) / (by - ay) * (bx - ax), if by > ay { 1 } else { -1 }));
            }
        }
        crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut turns = 0;
        for i in 0..crossings.len() {
            turns += crossings[i].1;
            let inside = if winding { turns != 0 } else { i % 2 == 0 };
            if inside && i + 1 < crossings.len() {
                let (l, r) = ((crossings[i].0 - 0.5).ceil() as i32, (crossings[i + 1].0 - 0.5).ceil() as i32);
                if l < r {
                    out.push((y, l, r));
                }
            }
        }
    }
    out
}

/// The pixels of a line, without its last.
fn line(from: (i32, i32), to: (i32, i32), mut f: impl FnMut(i32, i32)) {
    let (mut x, mut y) = from;
    let (dx, dy) = ((to.0 - x).abs(), -(to.1 - y).abs());
    let (sx, sy) = ((to.0 - x).signum(), (to.1 - y).signum());
    let mut error = dx + dy;
    for _ in 0..dx.max(-dy).min(65536) {
        f(x, y);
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

/// Draw along points of the device with the context's pen.
pub fn stroke(d: &Dc, figures: &[(Points, bool)]) {
    let pen = gdi().pen(d.pen);
    let color = if d.pen == STOCK + 19 { d.pen_color } else { pen.color };
    let style = pen.style & 15;
    if style == 5 {
        return;
    }
    let scale = d.transform()[0].abs().max(0.01);
    let width = (pen.width as f32 * scale).round() as i32;
    let ink = Ink::Color(color);
    if width <= 1 {
        let dashes: &[u32] = match style {
            1 => &[18, 6],
            2 => &[3, 3],
            3 => &[9, 6, 3, 6],
            4 => &[9, 3, 3, 3, 3, 3],
            8 => &[1, 1],
            _ => &[],
        };
        let around: u32 = dashes.iter().sum();
        let mut spans = Vec::new();
        let mut gaps = Vec::new();
        let mut n = 0u32;
        for (points, closed) in figures {
            let round: Vec<(i32, i32)> = points.iter().map(|p| (p.0.floor() as i32, p.1.floor() as i32)).collect();
            let count = round.len().saturating_sub(if *closed { 0 } else { 1 });
            for i in 0..count {
                line(round[i], round[(i + 1) % round.len()], |x, y| {
                    let mut left = n % around.max(1);
                    let mut on = true;
                    for &length in dashes {
                        if left < length {
                            break;
                        }
                        left -= length;
                        on = !on;
                    }
                    if on { &mut spans } else { &mut gaps }.push((y, x, x + 1));
                    n += 1;
                });
            }
        }
        fill_spans(d, &spans, &ink, d.rop2);
        if d.opaque && !gaps.is_empty() {
            fill_spans(d, &gaps, &Ink::Color(d.back_color), d.rop2);
        }
        return;
    }
    // A wide pen: each piece and each joint are shapes, painted once together.
    let half = width as f32 / 2.0;
    let mut spans = Vec::new();
    for (points, closed) in figures {
        let count = points.len().saturating_sub(if *closed { 0 } else { 1 });
        for i in 0..count {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let length = (dx * dx + dy * dy).sqrt();
            if length > 0.0 {
                let (nx, ny) = (-dy / length * half, dx / length * half);
                spans.extend(spans_of(&[vec![(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)]], true));
            }
        }
        for p in points {
            spans.extend(spans_of(&[ellipse_points(p.0 - half, p.1 - half, p.0 + half, p.1 + half)], true));
        }
    }
    let union: Vec<region::Rect> = spans.iter().map(|&(y, l, r)| [l, y, r, y + 1]).collect();
    let spans: Vec<Span> = region::combine(&union, &[], region::OR)
        .iter()
        .flat_map(|r| (r[1]..r[3]).map(move |y| (y, r[0], r[2])))
        .collect();
    fill_spans(d, &spans, &ink, d.rop2);
}

/// Fill figures with the brush and draw their edges with the pen.
pub fn shape(d: &Dc, figures: &[Points], fill: bool, edge: bool) {
    if fill {
        fill_spans(d, &spans_of(figures, d.winding), &ink(d), d.rop2);
    }
    if edge {
        let closed: Vec<(Points, bool)> = figures.iter().map(|f| (f.clone(), true)).collect();
        stroke(d, &closed);
    }
}

/// Points around part of an ellipse, from one angle over so much, y downwards.
fn around(cx: f32, cy: f32, rx: f32, ry: f32, from: f32, sweep: f32) -> Points {
    let steps = ((rx.abs().max(ry.abs()).sqrt() * 6.0 * sweep.abs() / TAU) as usize).clamp(4, 512);
    (0..=steps)
        .map(|i| {
            let a = from + sweep * i as f32 / steps as f32;
            (cx + rx * a.cos(), cy + ry * a.sin())
        })
        .collect()
}

pub fn ellipse_points(l: f32, t: f32, r: f32, b: f32) -> Points {
    let mut p = around((l + r) / 2.0, (t + b) / 2.0, (r - l) / 2.0, (b - t) / 2.0, 0.0, TAU);
    p.pop();
    p
}

pub fn round_points(l: f32, t: f32, r: f32, b: f32, w: f32, h: f32) -> Points {
    let (l, r) = (l.min(r), l.max(r));
    let (t, b) = (t.min(b), t.max(b));
    let (rx, ry) = ((w.abs() / 2.0).min((r - l) / 2.0), (h.abs() / 2.0).min((b - t) / 2.0));
    let mut out = Points::new();
    for (cx, cy, from) in [(r - rx, b - ry, 0.0), (l + rx, b - ry, PI / 2.0), (l + rx, t + ry, PI), (r - rx, t + ry, 1.5 * PI)] {
        out.extend(around(cx, cy, rx, ry, from, PI / 2.0));
    }
    out
}

/// Where a shape's right and bottom pixels are: one inside what was asked,
/// and drawn through the middles of pixels.
fn box_of(d: &Dc, l: i32, t: i32, r: i32, b: i32) -> (f32, f32, f32, f32) {
    let (p, q) = (d.point(l, t), d.point(r, b));
    let (l, r) = (p.0.min(q.0), p.0.max(q.0));
    let (t, b) = (p.1.min(q.1), p.1.max(q.1));
    (l as f32, t as f32, r as f32, b as f32)
}

/// Keep a figure for the path that is being made, or draw it.
fn emit(d: &mut Dc, points: Points, closed: bool, fill: bool) {
    if d.recording {
        d.path.push((points, closed));
    } else if closed {
        shape(d, &[points], fill, true);
    } else {
        stroke(d, &[(points, false)]);
    }
}

/// A shape inside a box: filled to the box's edge, outlined within it.
fn boxed(d: &mut Dc, l: f32, t: f32, r: f32, b: f32, outline: impl Fn(f32, f32, f32, f32) -> Points) {
    if r <= l || b <= t {
        return;
    }
    if d.recording {
        d.path.push((outline(l, t, r - 1.0, b - 1.0), true));
        return;
    }
    fill_spans(d, &spans_of(&[outline(l, t, r, b)], true), &ink(d), d.rop2);
    stroke(d, &[(outline(l + 0.5, t + 0.5, r - 0.5, b - 0.5), true)]);
}

//= i32 Rectangle(i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_Rectangle(handle: u32, l: i32, t: i32, r: i32, b: i32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let [a, bb, c, ..] = d.transform();
    if bb != 0.0 || c != 0.0 || a == 0.0 {
        let corners = [(l, t), (r, t), (r, b), (l, b)].map(|p| d.map(p.0 as f32, p.1 as f32));
        emit(d, corners.to_vec(), true, true);
        return 1;
    }
    let (l, t, r, b) = box_of(d, l, t, r, b);
    boxed(d, l, t, r, b, |l, t, r, b| vec![(l, t), (r, t), (r, b), (l, b)]);
    1
}
//= i32 Ellipse(i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_Ellipse(handle: u32, l: i32, t: i32, r: i32, b: i32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let (l, t, r, b) = box_of(d, l, t, r, b);
    boxed(d, l, t, r, b, ellipse_points);
    1
}
//= i32 RoundRect(i32, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_RoundRect(handle: u32, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let scale = d.transform()[0].abs();
    let (l, t, r, b) = box_of(d, l, t, r, b);
    boxed(d, l, t, r, b, |l, t, r, b| round_points(l, t, r, b, w as f32 * scale, h as f32 * scale));
    1
}

/// The part of the box's ellipse from the ray through one point to that through
/// another, in device units.
fn arc(d: &Dc, v: [i32; 8]) -> (Points, (f32, f32)) {
    let (l, t, r, b) = box_of(d, v[0], v[1], v[2], v[3]);
    let (cx, cy) = ((l + r) / 2.0, (t + b) / 2.0);
    let (rx, ry) = (((r - l) / 2.0 - 0.5).max(0.5), ((b - t) / 2.0 - 0.5).max(0.5));
    let angle = |x: i32, y: i32| {
        let p = d.map(x as f32, y as f32);
        ((p.1 - cy) / ry).atan2((p.0 - cx) / rx)
    };
    let (from, to) = (angle(v[4], v[5]), angle(v[6], v[7]));
    // Counterclockwise on the screen is towards smaller angles.
    let mut sweep = if d.clockwise { (to - from).rem_euclid(TAU) } else { -(from - to).rem_euclid(TAU) };
    if sweep == 0.0 {
        sweep = if d.clockwise { TAU } else { -TAU };
    }
    (around(cx, cy, rx, ry, from, sweep), (cx, cy))
}
//= i32 Arc(i32, i32, i32, i32, i32, i32, i32, i32, i32)
//= i32 ArcTo(i32, i32, i32, i32, i32, i32, i32, i32, i32) = x_ArcTo
//= i32 Chord(i32, i32, i32, i32, i32, i32, i32, i32, i32) = x_Chord
//= i32 Pie(i32, i32, i32, i32, i32, i32, i32, i32, i32) = x_Pie
#[no_mangle]
pub extern "C" fn x_Arc(handle: u32, l: i32, t: i32, r: i32, b: i32, x0: i32, y0: i32, x1: i32, y1: i32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let (points, _) = arc(d, [l, t, r, b, x0, y0, x1, y1]);
    emit(d, points, false, false);
    1
}
#[no_mangle]
pub extern "C" fn x_ArcTo(handle: u32, l: i32, t: i32, r: i32, b: i32, x0: i32, y0: i32, x1: i32, y1: i32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let (mut points, _) = arc(d, [l, t, r, b, x0, y0, x1, y1]);
    if let Some(&end) = points.last() {
        let p = d.unmap(end.0, end.1);
        points.insert(0, d.map(d.at.0 as f32, d.at.1 as f32));
        d.at = (p.0.round() as i32, p.1.round() as i32);
    }
    emit(d, points, false, false);
    1
}
#[no_mangle]
pub extern "C" fn x_Chord(handle: u32, l: i32, t: i32, r: i32, b: i32, x0: i32, y0: i32, x1: i32, y1: i32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let (points, _) = arc(d, [l, t, r, b, x0, y0, x1, y1]);
    emit(d, points, true, true);
    1
}
#[no_mangle]
pub extern "C" fn x_Pie(handle: u32, l: i32, t: i32, r: i32, b: i32, x0: i32, y0: i32, x1: i32, y1: i32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let (mut points, center) = arc(d, [l, t, r, b, x0, y0, x1, y1]);
    points.push(center);
    emit(d, points, true, true);
    1
}
//= i32 AngleArc(i32, i32, i32, i32, float, float)
#[no_mangle]
pub extern "C" fn x_AngleArc(handle: u32, x: i32, y: i32, radius: u32, start: f32, sweep: f32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let turned = around(x as f32, y as f32, radius as f32, radius as f32, -start.to_radians(), -sweep.to_radians());
    let mut points: Points = turned.iter().map(|p| d.map(p.0, p.1)).collect();
    points.insert(0, d.map(d.at.0 as f32, d.at.1 as f32));
    if let Some(end) = turned.last() {
        d.at = (end.0.round() as i32, end.1.round() as i32);
    }
    emit(d, points, false, false);
    1
}

/// `count` points of a `POINT` array, on the device.
fn points(d: &Dc, at: u32, count: u32) -> Points {
    (0..count.min(1 << 20)).map(|i| d.map(read::<i32>(at + 8 * i) as f32, read::<i32>(at + 8 * i + 4) as f32)).collect()
}
//= i32 Polygon(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_Polygon(handle: u32, at: u32, count: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let p = points(d, at, count);
    emit(d, p, true, true);
    1
}
//= i32 PolyPolygon(i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_PolyPolygon(handle: u32, at: u32, counts: u32, figures: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let mut at = at;
    let all: Vec<Points> = (0..figures)
        .map(|i| {
            let n = read::<u32>(counts + 4 * i);
            let p = points(d, at, n);
            at += 8 * n;
            p
        })
        .collect();
    if d.recording {
        d.path.extend(all.into_iter().map(|f| (f, true)));
    } else {
        shape(d, &all, true, true);
    }
    1
}
//= i32 Polyline(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_Polyline(handle: u32, at: u32, count: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let p = points(d, at, count);
    emit(d, p, false, false);
    1
}
//= i32 PolyPolyline(i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_PolyPolyline(handle: u32, at: u32, counts: u32, figures: u32) -> i32 {
    let mut at = at;
    for i in 0..figures {
        let n = read::<u32>(counts + 4 * i);
        x_Polyline(handle, at, n);
        at += 8 * n;
    }
    1
}
//= i32 PolylineTo(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_PolylineTo(handle: u32, at: u32, count: u32) -> i32 {
    for i in 0..count {
        x_LineTo(handle, read(at + 8 * i), read(at + 8 * i + 4));
    }
    1
}

fn curve(out: &mut Points, p: [(f32, f32); 4]) {
    for i in 1..=32 {
        let t = i as f32 / 32.0;
        let u = 1.0 - t;
        let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        out.push((0..4).fold((0.0, 0.0), |a, i| (a.0 + w[i] * p[i].0, a.1 + w[i] * p[i].1)));
    }
}
fn curves(p: &Points) -> Points {
    let mut out = vec![p[0]];
    let mut i = 0;
    while i + 3 < p.len() {
        curve(&mut out, [p[i], p[i + 1], p[i + 2], p[i + 3]]);
        i += 3;
    }
    out
}
//= i32 PolyBezier(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_PolyBezier(handle: u32, at: u32, count: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let p = points(d, at, count);
    if p.is_empty() {
        return 0;
    }
    let p = curves(&p);
    emit(d, p, false, false);
    1
}
//= i32 PolyBezierTo(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_PolyBezierTo(handle: u32, at: u32, count: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    if count == 0 {
        return 0;
    }
    let mut p = points(d, at, count);
    p.insert(0, d.map(d.at.0 as f32, d.at.1 as f32));
    let p = curves(&p);
    d.at = (read(at + 8 * (count - 1)), read(at + 8 * (count - 1) + 4));
    emit(d, p, false, false);
    1
}
//= i32 PolyDraw(i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_PolyDraw(handle: u32, at: u32, types: u32, count: u32) -> i32 {
    let mut i = 0;
    let mut start = (0, 0);
    while i < count {
        let kind = read::<u8>(types + i);
        let (x, y) = (read::<i32>(at + 8 * i), read::<i32>(at + 8 * i + 4));
        let last = match kind & 6 {
            6 => {
                x_MoveToEx(handle, x, y, 0);
                start = (x, y);
                i
            }
            4 => {
                x_PolyBezierTo(handle, at + 8 * i, 3);
                i + 2
            }
            _ => {
                x_LineTo(handle, x, y);
                i
            }
        };
        if read::<u8>(types + last) & 1 != 0 {
            x_LineTo(handle, start.0, start.1);
        }
        i = last + 1;
    }
    1
}

//= i32 MoveToEx(i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_MoveToEx(handle: u32, x: i32, y: i32, old: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    if old != 0 {
        write(old, d.at.0);
        write(old + 4, d.at.1);
    }
    d.at = (x, y);
    if d.recording {
        let p = d.map(x as f32, y as f32);
        d.path.push((vec![p], false));
    }
    1
}
//= i32 GetCurrentPositionEx(i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetCurrentPositionEx(handle: u32, to: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    write(to, d.at.0);
    write(to + 4, d.at.1);
    1
}
//= i32 LineTo(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_LineTo(handle: u32, x: i32, y: i32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let (from, to) = (d.map(d.at.0 as f32, d.at.1 as f32), d.map(x as f32, y as f32));
    d.at = (x, y);
    if d.recording {
        match d.path.last_mut() {
            Some((f, false)) => f.push(to),
            _ => d.path.push((vec![from, to], false)),
        }
    } else {
        stroke(d, &[(vec![from, to], false)]);
    }
    1
}

// ---- Paths --------------------------------------------------------------------

//= i32 BeginPath(i32)
#[no_mangle]
pub extern "C" fn x_BeginPath(handle: u32) -> i32 {
    dc(handle).map_or(0, |d| {
        d.path.clear();
        d.recording = true;
        1
    })
}
//= i32 EndPath(i32)
#[no_mangle]
pub extern "C" fn x_EndPath(handle: u32) -> i32 {
    dc(handle).map_or(0, |d| {
        d.recording = false;
        d.path.retain(|f| f.0.len() > 1);
        1
    })
}
//= i32 AbortPath(i32)
#[no_mangle]
pub extern "C" fn x_AbortPath(handle: u32) -> i32 {
    dc(handle).map_or(0, |d| {
        d.recording = false;
        d.path.clear();
        1
    })
}
//= i32 CloseFigure(i32)
#[no_mangle]
pub extern "C" fn x_CloseFigure(handle: u32) -> i32 {
    dc(handle).map_or(0, |d| {
        if let Some(f) = d.path.last_mut() {
            f.1 = true;
        }
        1
    })
}
fn path(handle: u32, fill: bool, edge: bool) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let path = std::mem::take(&mut d.path);
    if fill {
        let figures: Vec<Points> = path.iter().map(|f| f.0.clone()).collect();
        fill_spans(d, &spans_of(&figures, d.winding), &ink(d), d.rop2);
    }
    if edge {
        stroke(d, &path);
    }
    1
}
//= i32 StrokePath(i32)
#[no_mangle]
pub extern "C" fn x_StrokePath(handle: u32) -> i32 {
    path(handle, false, true)
}
//= i32 FillPath(i32)
#[no_mangle]
pub extern "C" fn x_FillPath(handle: u32) -> i32 {
    path(handle, true, false)
}
//= i32 StrokeAndFillPath(i32)
#[no_mangle]
pub extern "C" fn x_StrokeAndFillPath(handle: u32) -> i32 {
    path(handle, true, true)
}
// Both are fine as they are: curves are lines already, and a wide pen is filled.
//= i32 FlattenPath(i32) => 1
//= i32 WidenPath(i32) => 1
fn path_region(d: &mut Dc) -> region::Region {
    let figures: Vec<Points> = std::mem::take(&mut d.path).into_iter().map(|f| f.0).collect();
    region::from_spans(&spans_of(&figures, d.winding))
}
//= i32 PathToRegion(i32)
#[no_mangle]
pub extern "C" fn x_PathToRegion(handle: u32) -> u32 {
    let Some(d) = dc(handle) else { return 0 };
    let r = path_region(d);
    add_region(r)
}
//= i32 SelectClipPath(i32, i32)
#[no_mangle]
pub extern "C" fn x_SelectClipPath(handle: u32, how: i32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let r = path_region(d);
    d.clip = Some(if how == 5 { r } else { region::combine(&clip_of(d, &target(d)), &r, how) });
    1
}
//= i32 GetPath(i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetPath(handle: u32, to: u32, types: u32, room: u32) -> i32 {
    let Some(d) = dc(handle) else { return -1 };
    let n: usize = d.path.iter().map(|f| f.0.len()).sum();
    if room == 0 {
        return n as i32;
    }
    if (room as usize) < n {
        return -1;
    }
    let mut at = 0;
    for (points, closed) in &d.path {
        for (i, p) in points.iter().enumerate() {
            let p = d.unmap(p.0, p.1);
            write(to + 8 * at, p.0.round() as i32);
            write(to + 8 * at + 4, p.1.round() as i32);
            let kind = if i == 0 { 6u8 } else { 2 + (*closed && i + 1 == points.len()) as u8 };
            write(types + at, kind);
            at += 1;
        }
    }
    n as i32
}

// ---- Pixels and fills -----------------------------------------------------------

fn set_pixel(handle: u32, x: i32, y: i32, color: u32) -> u32 {
    let Some(d) = dc(handle) else { return u32::MAX };
    let color = resolve(d.palette, color);
    let (px, py) = d.point(x, y);
    let s = target(d);
    let mut now = u32::MAX;
    clipped(d, &s, &[(py, px, px + 1)], |x, y| {
        s.set(x, y, color);
        now = swap(s.get(x, y));
    });
    touched(d);
    now
}
//= i32 SetPixel(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SetPixel(handle: u32, x: i32, y: i32, color: u32) -> u32 {
    set_pixel(handle, x, y, color)
}
//= i32 SetPixelV(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SetPixelV(handle: u32, x: i32, y: i32, color: u32) -> i32 {
    (set_pixel(handle, x, y, color) != u32::MAX) as i32
}
//= i32 GetPixel(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_GetPixel(handle: u32, x: i32, y: i32) -> u32 {
    let Some(d) = dc(handle) else { return u32::MAX };
    let (x, y) = d.point(x, y);
    let s = target(d);
    if s.inside(x, y) {
        swap(s.get(x, y))
    } else {
        u32::MAX
    }
}

//= i32 ExtFloodFill(i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_ExtFloodFill(handle: u32, x: i32, y: i32, color: u32, how: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let color = resolve(d.palette, color);
    let (x, y) = d.point(x, y);
    let s = target(d);
    if !s.inside(x, y) {
        return 0;
    }
    // Up to the color, or over it.
    let color = s.color(s.bits(color));
    let wanted = |x: i32, y: i32| (s.get(x, y) == color) == (how == 1);
    let mut seen = vec![false; (s.width * s.height) as usize];
    let mut left = vec![(x, y)];
    let mut spans = Vec::new();
    while let Some((x, y)) = left.pop() {
        if !s.inside(x, y) || seen[(y * s.width + x) as usize] || !wanted(x, y) {
            continue;
        }
        seen[(y * s.width + x) as usize] = true;
        spans.push((y, x, x + 1));
        left.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
    }
    fill_spans(d, &spans, &ink(d), 13);
    !spans.is_empty() as i32
}
//= i32 FloodFill(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_FloodFill(handle: u32, x: i32, y: i32, color: u32) -> i32 {
    x_ExtFloodFill(handle, x, y, color, 0)
}

/// The spans of a rectangle of logical units.
pub fn rect_spans(d: &Dc, l: i32, t: i32, r: i32, b: i32) -> Vec<Span> {
    let (p, q) = (d.point(l, t), d.point(r, b));
    (p.1.min(q.1).max(-16384)..p.1.max(q.1).min(16384)).map(|y| (y, p.0.min(q.0), p.0.max(q.0))).collect()
}

fn fill_region(handle: u32, source: u32, ink: Option<Brush>, mode: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let Some(r) = gdi().region(source) else { return 0 };
    let spans: Vec<Span> = r.iter().flat_map(|r| (r[1]..r[3]).map(move |y| (y, r[0], r[2]))).collect();
    let ink = ink.map_or(Ink::Color(0), |b| brush_ink(d, &b, false));
    fill_spans(d, &spans, &ink, mode);
    1
}
//= i32 FillRgn(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_FillRgn(handle: u32, region: u32, brush: u32) -> i32 {
    let mode = dc(handle).map_or(13, |d| d.rop2);
    fill_region(handle, region, Some(gdi().brush(brush)), mode)
}
//= i32 PaintRgn(i32, i32)
#[no_mangle]
pub extern "C" fn x_PaintRgn(handle: u32, region: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let brush = d.brush;
    x_FillRgn(handle, region, brush)
}
//= i32 InvertRgn(i32, i32)
#[no_mangle]
pub extern "C" fn x_InvertRgn(handle: u32, region: u32) -> i32 {
    fill_region(handle, region, None, 6)
}
//= i32 FrameRgn(i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_FrameRgn(handle: u32, source: u32, brush: u32, width: i32, height: i32) -> i32 {
    let Some(r) = gdi().region(source).cloned() else { return 0 };
    let moved = |x: i32, y: i32| -> region::Region { r.iter().map(|r| [r[0] + x, r[1] + y, r[2] + x, r[3] + y]).collect() };
    let mut inner = r.clone();
    for (x, y) in [(width, 0), (-width, 0), (0, height), (0, -height)] {
        inner = region::combine(&inner, &moved(x, y), region::AND);
    }
    let edge = add_region(region::combine(&r, &inner, region::DIFF));
    let done = x_FillRgn(handle, edge, brush);
    delete(edge);
    done
}

/// The two corners and the colors of `TRIVERTEX`es.
fn vertex(d: &Dc, at: u32, i: u32) -> ((f32, f32), [f32; 3]) {
    let at = at + 16 * i;
    let color = std::array::from_fn(|c| read::<u16>(at + 8 + 2 * c as u32) as f32 / 256.0);
    (d.map(read::<i32>(at) as f32, read::<i32>(at + 4) as f32), color)
}
fn rgb(c: [f32; 3]) -> u32 {
    (c[0] as u32).min(255) << 16 | (c[1] as u32).min(255) << 8 | (c[2] as u32).min(255)
}
//= i32 GradientFill(i32, ptr, i32, ptr, i32, i32)
//= i32 GdiGradientFill(i32, ptr, i32, ptr, i32, i32) = x_GradientFill
#[no_mangle]
pub extern "C" fn x_GradientFill(handle: u32, vertices: u32, _count: u32, meshes: u32, count: u32, mode: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let s = target(d);
    for i in 0..count {
        if mode == 2 {
            let v: [_; 3] = std::array::from_fn(|k| vertex(d, vertices, read(meshes + 12 * i + 4 * k as u32)));
            let [a, b, c] = v.map(|v| v.0);
            let area = (b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1);
            if area == 0.0 {
                continue;
            }
            clipped(d, &s, &spans_of(&[vec![a, b, c]], true), |x, y| {
                let p = (x as f32 + 0.5, y as f32 + 0.5);
                let wb = ((p.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (p.1 - a.1)) / area;
                let wc = ((b.0 - a.0) * (p.1 - a.1) - (p.0 - a.0) * (b.1 - a.1)) / area;
                let w = [1.0 - wb - wc, wb, wc];
                s.set(x, y, rgb(std::array::from_fn(|k| (0..3).map(|j| w[j] * v[j].1[k]).sum::<f32>().max(0.0))));
            });
        } else {
            let v: [_; 2] = std::array::from_fn(|k| vertex(d, vertices, read(meshes + 8 * i + 4 * k as u32)));
            let [a, b] = v.map(|v| v.0);
            let (l, r, t, u) = (a.0.min(b.0), a.0.max(b.0), a.1.min(b.1), a.1.max(b.1));
            let spans = spans_of(&[vec![(l, t), (r, t), (r, u), (l, u)]], true);
            clipped(d, &s, &spans, |x, y| {
                let (p, from, to) = if mode == 1 { (y as f32, a.1, b.1) } else { (x as f32, a.0, b.0) };
                let f = if to == from { 0.0 } else { ((p - from) / (to - from)).clamp(0.0, 1.0) };
                s.set(x, y, rgb(std::array::from_fn(|k| v[0].1[k] + (v[1].1[k] - v[0].1[k]) * f)));
            });
        }
    }
    touched(d);
    1
}
