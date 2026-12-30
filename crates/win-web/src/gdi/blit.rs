//! Blits, bitmaps and DIBs, and the bitmaps and icons that are resources or
//! files.

use super::draw::{clipped, ink, rect_spans, Ink, Span};
use super::*;
use crate::{files, kernel};

/// The source of a blit, and the colors that turn one bit into two.
struct Source {
    surface: Surface,
    /// The colors of the context it comes from.
    back: u32,
}

/// What each triple of bits of brush, source and destination gives.
fn rop3(table: u32, p: u32, s: u32, d: u32) -> u32 {
    match table {
        0xcc => return s,
        0xf0 => return p,
        0x88 => return s & d,
        0xee => return s | d,
        0x66 => return s ^ d,
        _ => {}
    }
    let mut out = 0;
    for i in 0..8 {
        if table >> i & 1 != 0 {
            out |= (if i & 4 != 0 { p } else { !p }) & (if i & 2 != 0 { s } else { !s }) & (if i & 1 != 0 { d } else { !d });
        }
    }
    out
}

/// The corners of a destination, with a negative size turning it round.
fn area(d: &Dc, x: i32, y: i32, w: i32, h: i32) -> ([i32; 4], bool, bool) {
    let (p, q) = (d.point(x, y), d.point(x + w, y + h));
    ([p.0.min(q.0), p.1.min(q.1), p.0.max(q.0), p.1.max(q.1)], q.0 < p.0, q.1 < p.1)
}

/// Where in the source the pixel that is `i` of `n` comes from.
fn pick(from: i32, size: i32, i: i32, n: i32) -> i32 {
    let size_abs = size.abs().max(1);
    let k = ((2 * i + 1) as i64 * size_abs as i64 / (2 * n.max(1)) as i64) as i32;
    if size < 0 {
        from - 1 - k
    } else {
        from + k
    }
}

/// Each pixel of the destination with the source's one, as `f` combines them.
fn each(
    handle: u32,
    to: [i32; 4],
    source: Option<(&Source, [i32; 4])>,
    flip: (bool, bool),
    mut f: impl FnMut(&Dc, &Surface, i32, i32, Option<u32>),
) {
    let Some(d) = dc(handle) else { return };
    let s = target(d);
    let (w, h) = (to[2] - to[0], to[3] - to[1]);
    // The source is read before anything is written, as the two may be one.
    let picked: Option<Vec<u32>> = source.map(|(from, rect)| {
        let mut all = Vec::with_capacity((w.clamp(0, 8192) * h.clamp(0, 8192)) as usize);
        let mono = from.surface.bpp == 1;
        for y in 0..h.min(8192) {
            let sy = pick(rect[1], rect[3], if flip.1 { h - 1 - y } else { y }, h);
            for x in 0..w.min(8192) {
                let sx = pick(rect[0], rect[2], if flip.0 { w - 1 - x } else { x }, w);
                all.push(if !from.surface.inside(sx, sy) {
                    0
                } else if mono && s.bpp != 1 {
                    // A bit of zero is the text's color, one the background's.
                    if from.surface.raw(sx, sy) == 0 {
                        d.text_color
                    } else {
                        d.back_color
                    }
                } else if s.bpp == 1 && !mono {
                    if from.surface.get(sx, sy) == from.back {
                        0xff_ffff
                    } else {
                        0
                    }
                } else {
                    from.surface.get(sx, sy)
                });
            }
        }
        all
    });
    let spans: Vec<Span> = (to[1].max(0)..to[3].min(s.height)).map(|y| (y, to[0].max(0), to[2].min(s.width))).collect();
    clipped(d, &s, &spans, |x, y| {
        let color = picked.as_ref().map(|p| p[((y - to[1]) * w.min(8192) + x - to[0]) as usize]);
        f(d, &s, x, y, color);
    });
    touched(d);
}

/// Combine a source with a destination as a code of `BitBlt` says.
fn combine(handle: u32, to: [i32; 4], source: Option<(&Source, [i32; 4])>, flip: (bool, bool), code: u32) {
    let table = code >> 16 & 0xff;
    // Whether the source, the brush and the destination matter.
    let needs_source = (table ^ table >> 2) & 0x33 != 0;
    let brush = dc(handle).map_or(Ink::None, |d| ink(d));
    let source = source.filter(|_| needs_source);
    if needs_source && source.is_none() {
        return;
    }
    each(handle, to, source, flip, |d, s, x, y, color| {
        let p = brush.at(x, y, d.brush_org).map_or(0, |c| s.bits(c));
        let from = color.map_or(0, |c| s.bits(c));
        let under = if table == 0xcc || table == 0xf0 { 0 } else { s.raw(x, y) };
        s.set_raw(x, y, rop3(table, p, from, under));
    });
}

fn source_of(handle: u32) -> Option<Source> {
    let d = dc(handle)?;
    Some(Source { surface: target(d), back: d.back_color })
}

//= i32 BitBlt(i32, i32, i32, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_BitBlt(to: u32, x: i32, y: i32, w: i32, h: i32, from: u32, sx: i32, sy: i32, code: u32) -> i32 {
    x_StretchBlt(to, x, y, w, h, from, sx, sy, w, h, code)
}
//= i32 StretchBlt(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_StretchBlt(to: u32, x: i32, y: i32, w: i32, h: i32, from: u32, sx: i32, sy: i32, sw: i32, sh: i32, code: u32) -> i32 {
    let Some(d) = dc(to) else { return 0 };
    let (rect, fx, fy) = area(d, x, y, w, h);
    let source = source_of(from);
    let from_rect = dc(from).map(|f| {
        let (p, q) = (f.point(sx, sy), f.point(sx + sw, sy + sh));
        [p.0, p.1, q.0 - p.0, q.1 - p.1]
    });
    combine(to, rect, source.as_ref().zip(from_rect), (fx, fy), code);
    1
}
//= i32 PatBlt(i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_PatBlt(to: u32, x: i32, y: i32, w: i32, h: i32, code: u32) -> i32 {
    let Some(d) = dc(to) else { return 0 };
    let (rect, ..) = area(d, x, y, w, h);
    combine(to, rect, None, (false, false), code);
    1
}
//= i32 MaskBlt(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_MaskBlt(to: u32, x: i32, y: i32, w: i32, h: i32, from: u32, sx: i32, sy: i32, mask: u32, mx: i32, my: i32, codes: u32) -> i32 {
    let Some(mask) = gdi().bitmap(mask).map(|b| b.surface.clone()) else {
        return x_BitBlt(to, x, y, w, h, from, sx, sy, codes);
    };
    let Some(source) = source_of(from) else { return 0 };
    let Some(d) = dc(to) else { return 0 };
    let (rect, ..) = area(d, x, y, w, h);
    let brush = ink(d);
    let (front, back) = (codes >> 16 & 0xff, codes >> 24);
    each(to, rect, Some((&source, [sx, sy, w, h])), (false, false), |d, s, x, y, color| {
        let (u, v) = (mx + x - rect[0], my + y - rect[1]);
        let table = if mask.inside(u, v) && mask.raw(u, v) != 0 { front } else { back };
        let p = brush.at(x, y, d.brush_org).map_or(0, |c| s.bits(c));
        s.set_raw(x, y, rop3(table, p, color.map_or(0, |c| s.bits(c)), s.raw(x, y)));
    });
    1
}
//= i32 PlgBlt(i32, ptr, i32, i32, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_PlgBlt(to: u32, corners: u32, from: u32, sx: i32, sy: i32, w: i32, h: i32, mask: u32, mx: i32, my: i32) -> i32 {
    let Some(source) = source_of(from) else { return 0 };
    let Some(d) = dc(to) else { return 0 };
    let mask = gdi().bitmap(mask).map(|b| b.surface.clone());
    let [a, b, c]: [(f32, f32); 3] =
        std::array::from_fn(|i| d.map(read::<i32>(corners + 8 * i as u32) as f32, read::<i32>(corners + 8 * i as u32 + 4) as f32));
    let (u, v) = ((b.0 - a.0, b.1 - a.1), (c.0 - a.0, c.1 - a.1));
    let det = u.0 * v.1 - u.1 * v.0;
    if det == 0.0 {
        return 0;
    }
    let s = target(d);
    let fourth = (b.0 + v.0, b.1 + v.1);
    clipped(d, &s, &super::draw::spans_of(&[vec![a, b, fourth, c]], true), |x, y| {
        let p = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
        let i = ((p.0 * v.1 - p.1 * v.0) / det * w as f32) as i32;
        let j = ((u.0 * p.1 - u.1 * p.0) / det * h as f32) as i32;
        let masked = mask.as_ref().is_some_and(|m| m.inside(mx + i, my + j) && m.raw(mx + i, my + j) == 0);
        if !masked && i < w && j < h && source.surface.inside(sx + i, sy + j) {
            s.set(x, y, source.surface.get(sx + i, sy + j));
        }
    });
    touched(d);
    1
}

//= i32 TransparentBlt(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32)
//= i32 GdiTransparentBlt(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32) = x_TransparentBlt
#[no_mangle]
pub extern "C" fn x_TransparentBlt(to: u32, x: i32, y: i32, w: i32, h: i32, from: u32, sx: i32, sy: i32, sw: i32, sh: i32, color: u32) -> i32 {
    let Some(source) = source_of(from) else { return 0 };
    let Some(d) = dc(to) else { return 0 };
    let (rect, ..) = area(d, x, y, w, h);
    let clear = swap(color & 0xff_ffff);
    each(to, rect, Some((&source, [sx, sy, sw, sh])), (false, false), |_, s, x, y, c| {
        if let Some(c) = c.filter(|c| *c != clear) {
            s.set(x, y, c);
        }
    });
    1
}

//= i32 AlphaBlend(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32)
//= i32 GdiAlphaBlend(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32) = x_AlphaBlend
#[no_mangle]
pub extern "C" fn x_AlphaBlend(to: u32, x: i32, y: i32, w: i32, h: i32, from: u32, sx: i32, sy: i32, sw: i32, sh: i32, blend: u32) -> i32 {
    let Some(source) = source_of(from) else { return 0 };
    let Some(d) = dc(to) else { return 0 };
    let (rect, ..) = area(d, x, y, w, h);
    let (rw, rh) = (rect[2] - rect[0], rect[3] - rect[1]);
    let constant = blend >> 16 & 255;
    let per_pixel = blend >> 24 & 1 != 0 && source.surface.bpp == 32;
    let from = source.surface.clone();
    let s = target(d);
    let spans: Vec<Span> = (rect[1].max(0)..rect[3].min(s.height)).map(|y| (y, rect[0].max(0), rect[2].min(s.width))).collect();
    clipped(d, &s, &spans, |x, y| {
        let (u, v) = (pick(sx, sw, x - rect[0], rw), pick(sy, sh, y - rect[1], rh));
        if !from.inside(u, v) {
            return;
        }
        let top = from.get(u, v);
        // The colors of a bitmap with alpha are multiplied by it already.
        let alpha = if per_pixel { (from.raw(u, v) >> 24) * constant / 255 } else { constant };
        let under = s.get(x, y);
        let mix = |shift: u32| {
            let (a, b) = (top >> shift & 255, under >> shift & 255);
            let a = a * if per_pixel { constant } else { alpha } / 255;
            (a + b * (255 - alpha) / 255).min(255) << shift
        };
        let low = mix(0) | mix(8) | mix(16);
        if s.bpp == 32 {
            let a = alpha + (s.raw(x, y) >> 24) * (255 - alpha) / 255;
            s.set_raw(x, y, a.min(255) << 24 | low);
        } else {
            s.set(x, y, low);
        }
    });
    touched(d);
    1
}

// ---- DIBs ---------------------------------------------------------------------

/// What a `BITMAPINFO` describes, over the given bits.
pub struct Dib {
    pub surface: Surface,
    pub bottom_up: bool,
    pub compression: u32,
    /// How long the header and the colors are.
    pub header: u32,
    pub size: u32,
}

/// `bits` of zero means that they follow the header. With a `usage` of 1 the
/// colors are numbers of entries of the context's palette.
pub fn from_info(info: u32, bits: u32, usage: u32, handle: u32) -> Option<Dib> {
    if info == 0 {
        return None;
    }
    let size = read::<u32>(info);
    let core = size == 12;
    let (width, height, bpp) = if core {
        (read::<u16>(info + 4) as i32, read::<u16>(info + 6) as i32, read::<u16>(info + 10) as u32)
    } else {
        (read::<i32>(info + 4), read::<i32>(info + 8), read::<u16>(info + 14) as u32)
    };
    if width <= 0 || width > 32768 || height == 0 || height.unsigned_abs() > 32768 || !matches!(bpp, 1 | 4 | 8 | 16 | 24 | 32) {
        return None;
    }
    let compression = if core { 0 } else { read::<u32>(info + 16) };
    let used = if core { 0 } else { read::<u32>(info + 32) };
    let mut masks = if bpp == 16 { [0x7c00, 0x03e0, 0x001f] } else { [0xff_0000, 0xff00, 0xff] };
    let mut header = size;
    if compression == 3 || compression == 6 {
        masks = std::array::from_fn(|i| read(info + 40 + 4 * i as u32));
        if size == 40 {
            header += if compression == 6 { 16 } else { 12 };
        }
    }
    let count = if bpp <= 8 { if used != 0 { used.min(256) } else { 1 << bpp } } else { used.min(256) };
    let entry = if core { 3 } else if usage == 1 { 2 } else { 4 };
    let palette: Vec<u32> = if usage == 1 {
        let palette = dc(handle).map_or(0, |d| d.palette);
        let all = match gdi().objects.get(&palette) {
            Some(Object::Palette(p)) => p.clone(),
            _ => Vec::new(),
        };
        (0..count).map(|i| swap(all.get(read::<u16>(info + header + 2 * i) as usize).copied().unwrap_or(0) & 0xff_ffff)).collect()
    } else {
        (0..count).map(|i| read::<u32>(info + header + entry * i) & 0xff_ffff).collect()
    };
    let colors = if bpp <= 8 { palette } else { Vec::new() };
    header += entry * count;
    let bits = if bits != 0 { bits } else { info + header };
    let stride = row_bytes(width, bpp);
    let bottom_up = height > 0;
    let height = height.abs();
    let top = if bottom_up { bits.wrapping_add((stride * (height - 1)) as u32) } else { bits };
    let stride = if bottom_up { -stride } else { stride };
    let image = if core || size < 40 { 0 } else { read::<u32>(info + 20) };
    Some(Dib { surface: Surface { top, stride, width, height, bpp, masks, colors }, bottom_up, compression, header, size: image })
}

/// The pixels of a run-length packed DIB, into a bitmap of their own.
fn unpack(d: &Dib, bits: u32) -> u32 {
    let s = &d.surface;
    let new = new_bitmap(s.width, s.height, s.bpp);
    let Some(Object::Bitmap(b)) = gdi().objects.get_mut(&new) else { return new };
    b.surface.colors = s.colors.clone();
    let to = b.surface.clone();
    let four = d.compression == 2;
    let (mut at, mut x, mut y) = (bits, 0i32, s.height - 1);
    let end = bits + if d.size != 0 { d.size } else { (s.width * s.height * 2) as u32 };
    let put = |x: i32, y: i32, v: u32| {
        if to.inside(x, y) {
            to.set_raw(x, y, v);
        }
    };
    while at + 1 < end {
        let (n, v) = (read::<u8>(at) as i32, read::<u8>(at + 1));
        at += 2;
        if n > 0 {
            for i in 0..n {
                put(x, y, if four { (v >> (4 - 4 * (i & 1)) & 15) as u32 } else { v as u32 });
                x += 1;
            }
            continue;
        }
        match v {
            0 => (x, y) = (0, y - 1),
            1 => break,
            2 => {
                x += read::<u8>(at) as i32;
                y -= read::<u8>(at + 1) as i32;
                at += 2;
            }
            _ => {
                let n = v as u32;
                for i in 0..n {
                    let v = if four { read::<u8>(at + i / 2) >> (4 - 4 * (i & 1)) & 15 } else { read::<u8>(at + i) };
                    put(x, y, v as u32);
                    x += 1;
                }
                let length = if four { n.div_ceil(2) } else { n };
                at += length + (length & 1);
            }
        }
    }
    new
}

/// A DIB to read from: its own bits, or unpacked. The second is to delete.
fn readable(info: u32, bits: u32, usage: u32, handle: u32) -> Option<(Surface, u32)> {
    let d = from_info(info, bits, usage, handle)?;
    let bits = if bits != 0 { bits } else { info + d.header };
    match d.compression {
        1 | 2 => {
            let new = unpack(&d, bits);
            Some((gdi().bitmap(new)?.surface.clone(), new))
        }
        0 | 3 | 6 => Some((d.surface, 0)),
        // JPEG and PNG.
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_dib(handle: u32, to: [i32; 4], info: u32, bits: u32, usage: u32, from: [i32; 4], code: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let (rect, fx, fy) = area(d, to[0], to[1], to[2], to[3]);
    let Some((surface, temporary)) = readable(info, bits, usage, handle) else { return 0 };
    // The source's rows are counted from the bottom of a DIB that is bottom up.
    let bottom_up = read::<i32>(info + 8) > 0 || read::<u32>(info) == 12;
    let y = if bottom_up { surface.height - from[1] - from[3] } else { from[1] };
    let lines = surface.height;
    let source = Source { surface, back: 0xff_ffff };
    combine(handle, rect, Some((&source, [from[0], y, from[2], from[3]])), (fx, fy), code);
    delete(temporary);
    lines
}
//= i32 StretchDIBits(i32, i32, i32, i32, i32, i32, i32, i32, i32, ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_StretchDIBits(handle: u32, x: i32, y: i32, w: i32, h: i32, sx: i32, sy: i32, sw: i32, sh: i32, bits: u32, info: u32, usage: u32, code: u32) -> i32 {
    draw_dib(handle, [x, y, w, h], info, bits, usage, [sx, sy, sw, sh], code)
}
//= i32 SetDIBitsToDevice(i32, i32, i32, i32, i32, i32, i32, i32, i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SetDIBitsToDevice(handle: u32, x: i32, y: i32, w: u32, h: u32, sx: i32, sy: i32, start: u32, count: u32, bits: u32, info: u32, usage: u32) -> i32 {
    let Some(dib) = from_info(info, bits, usage, handle) else { return 0 };
    // `bits` holds `count` rows from `start` on.
    let height = dib.surface.height;
    let mut header = vec![0u8; 40 + 1024 + 12];
    header[..dib.header as usize].copy_from_slice(bytes(info, dib.header));
    let held = count.min(height as u32) as i32;
    let at = header.as_ptr() as usize as u32;
    write(at + 8, if dib.bottom_up { held } else { -held });
    let y_in = if dib.bottom_up { sy - start as i32 } else { sy };
    let shown = draw_dib(handle, [x, y, w as i32, h as i32], at, bits, usage, [sx, y_in, w as i32, h as i32], 0x00cc_0020);
    shown.min(count as i32)
}
//= i32 SetDIBits(i32, i32, i32, i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SetDIBits(handle: u32, bitmap: u32, start: u32, count: u32, bits: u32, info: u32, usage: u32) -> i32 {
    let Some(to) = gdi().bitmap(bitmap).map(|b| b.surface.clone()) else { return 0 };
    let Some(dib) = from_info(info, bits, usage, handle) else { return 0 };
    let Some((from, temporary)) = readable(info, bits, usage, handle) else { return 0 };
    let height = dib.surface.height;
    let n = count.min((height as u32).saturating_sub(start)) as i32;
    for i in 0..n {
        // The first row of the bits is the lowest of those given.
        let (y_from, y_to) = if dib.bottom_up {
            (height - 1 - i, to.height - 1 - (start as i32 + i))
        } else {
            (i, start as i32 + i)
        };
        for x in 0..to.width.min(from.width) {
            if y_to >= 0 && y_to < to.height && from.inside(x, y_from) {
                to.set(x, y_to, from.get(x, y_from));
            }
        }
    }
    delete(temporary);
    n
}
//= i32 GetDIBits(i32, i32, i32, i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetDIBits(_dc: u32, bitmap: u32, start: u32, count: u32, bits: u32, info: u32, usage: u32) -> i32 {
    let Some(from) = gdi().bitmap(bitmap).map(|b| b.surface.clone()) else { return 0 };
    let core = read::<u32>(info) == 12;
    let bpp = read::<u16>(info + if core { 10 } else { 14 }) as u32;
    let colors = if from.colors.is_empty() { default_colors(bpp) } else { from.colors.clone() };
    if bpp == 0 {
        // What the bitmap is.
        write(info + 4, from.width);
        write(info + 8, from.height);
        write(info + 12, 1u16);
        write(info + 14, from.bpp as u16);
        write(info + 16, 0u32);
        write(info + 20, (row_bytes(from.width, from.bpp) * from.height) as u32);
        bytes(info + 24, 16).fill(0);
        return 1;
    }
    if !core {
        if read::<u32>(info + 16) == 3 {
            let masks = if bpp == 16 { [0x7c00, 0x03e0, 0x001f] } else { [0xff_0000, 0xff00, 0xff] };
            (0..3).for_each(|i| write(info + 40 + 4 * i as u32, masks[i]));
        }
        write(info + 20, (row_bytes(from.width, bpp) * from.height) as u32);
    }
    if bpp <= 8 && usage == 0 {
        let at = info + read::<u32>(info);
        for i in 0..1u32 << bpp {
            let c = colors.get(i as usize).copied().unwrap_or(0);
            if core {
                bytes(at + 3 * i, 3).copy_from_slice(&c.to_le_bytes()[..3]);
            } else {
                write(at + 4 * i, c);
            }
        }
    }
    if bits == 0 {
        return from.height;
    }
    let Some(mut dib) = from_info(info, bits, 0, 0) else { return 0 };
    if bpp <= 8 {
        dib.surface.colors = colors;
    }
    let to = dib.surface;
    let n = count.min((to.height as u32).saturating_sub(start)) as i32;
    for i in 0..n {
        let y = if dib.bottom_up { from.height - 1 - (start as i32 + i) } else { start as i32 + i };
        let into = if dib.bottom_up { to.height - 1 - i } else { i };
        for x in 0..to.width.min(from.width) {
            if y >= 0 && y < from.height {
                if from.bpp == 32 && bpp == 32 {
                    to.set_raw(x, into, from.raw(x, y));
                } else {
                    to.set(x, into, from.get(x, y));
                }
            }
        }
    }
    n
}
//= i32 GetDIBColorTable(i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetDIBColorTable(handle: u32, first: u32, count: u32, to: u32) -> u32 {
    let Some(d) = dc(handle) else { return 0 };
    let colors = target(d).colors;
    let n = count.min((colors.len() as u32).saturating_sub(first));
    (0..n).for_each(|i| write(to + 4 * i, colors[(first + i) as usize]));
    n
}
//= i32 SetDIBColorTable(i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_SetDIBColorTable(handle: u32, first: u32, count: u32, from: u32) -> u32 {
    let Some(d) = dc(handle) else { return 0 };
    let Some(Object::Bitmap(b)) = gdi().objects.get_mut(&d.bitmap) else { return 0 };
    let n = count.min((b.surface.colors.len() as u32).saturating_sub(first));
    (0..n).for_each(|i| b.surface.colors[(first + i) as usize] = read::<u32>(from + 4 * i) & 0xff_ffff);
    n
}

// ---- Bitmaps --------------------------------------------------------------------

//= i32 CreateDIBSection(i32, ptr, i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_CreateDIBSection(handle: u32, info: u32, usage: u32, out: u32, _section: u32, _offset: u32) -> u32 {
    let Some(probe) = from_info(info, 1, usage, handle) else {
        put(out, 0u32);
        return 0;
    };
    let length = (probe.surface.stride.unsigned_abs() * probe.surface.height as u32).max(4);
    let memory = alloc(length);
    let surface = from_info(info, memory, usage, handle).map_or(probe.surface, |d| d.surface);
    put(out, memory);
    gdi().add(Object::Bitmap(Bitmap { surface, owned: memory, section: Some(probe.bottom_up) }))
}
//= i32 CreateCompatibleBitmap(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_CreateCompatibleBitmap(handle: u32, width: i32, height: i32) -> u32 {
    let like = dc(handle).map(|d| target(d));
    let new = new_bitmap(width, height, like.as_ref().map_or(32, |s| if s.width == 0 { 1 } else { s.bpp }));
    if let (Some(like), Some(Object::Bitmap(b))) = (like, gdi().objects.get_mut(&new)) {
        if !like.colors.is_empty() && like.bpp == b.surface.bpp {
            b.surface.colors = like.colors;
        }
    }
    new
}
//= i32 CreateDiscardableBitmap(i32, i32, i32) = x_CreateCompatibleBitmap
/// Set a bitmap's rows from the words that `CreateBitmap` takes.
fn set_bits(s: &Surface, from: u32, length: u32) -> u32 {
    let row = ((s.width * s.bpp as i32 + 15) / 16 * 2) as u32;
    let mut done = 0;
    for y in 0..s.height {
        if done + row > length {
            break;
        }
        let used = row.min(s.stride.unsigned_abs());
        let at = s.top.wrapping_add((y * s.stride) as u32);
        bytes(at, used).copy_from_slice(bytes(from + done, used));
        done += row;
    }
    done
}
//= i32 CreateBitmap(i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_CreateBitmap(width: i32, height: i32, planes: u32, bits: u32, from: u32) -> u32 {
    let new = new_bitmap(width, height, planes.max(1) * bits.max(1));
    if from != 0 {
        if let Some(s) = gdi().bitmap(new).map(|b| b.surface.clone()) {
            set_bits(&s, from, u32::MAX);
        }
    }
    new
}
//= i32 CreateBitmapIndirect(ptr)
#[no_mangle]
pub extern "C" fn x_CreateBitmapIndirect(at: u32) -> u32 {
    x_CreateBitmap(read(at + 4), read(at + 8), read::<u16>(at + 16) as u32, read::<u16>(at + 18) as u32, read(at + 20))
}
//= i32 SetBitmapBits(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_SetBitmapBits(bitmap: u32, length: u32, from: u32) -> u32 {
    gdi().bitmap(bitmap).map(|b| b.surface.clone()).map_or(0, |s| set_bits(&s, from, length))
}
//= i32 GetBitmapBits(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetBitmapBits(bitmap: u32, length: u32, to: u32) -> u32 {
    let Some(s) = gdi().bitmap(bitmap).map(|b| b.surface.clone()) else { return 0 };
    let row = ((s.width * s.bpp as i32 + 15) / 16 * 2) as u32;
    if to == 0 {
        return row * s.height as u32;
    }
    let mut done = 0;
    for y in 0..s.height {
        if done + row > length {
            break;
        }
        let used = row.min(s.stride.unsigned_abs());
        bytes(to + done, used).copy_from_slice(bytes(s.top.wrapping_add((y * s.stride) as u32), used));
        done += row;
    }
    done
}
//= i32 GetBitmapDimensionEx(i32, ptr) => 1
//= i32 SetBitmapDimensionEx(i32, i32, i32, ptr) => 1
//= i32 CreateDIBitmap(i32, ptr, i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_CreateDIBitmap(handle: u32, header: u32, how: u32, bits: u32, info: u32, usage: u32) -> u32 {
    let (width, height) = (read::<i32>(header + 4), read::<i32>(header + 8));
    let new = new_bitmap(width, height.abs(), 32);
    // `CBM_INIT`.
    if how & 4 != 0 {
        x_SetDIBits(handle, new, 0, height.unsigned_abs(), bits, info, usage);
    }
    new
}

// ---- Resources and files -------------------------------------------------------

/// A bitmap from a DIB in memory, which keeps nothing of it.
fn bitmap_of(info: u32, bits: u32, section: bool) -> u32 {
    let Some((from, temporary)) = readable(info, bits, 0, 0) else { return 0 };
    let bpp = if section { from.bpp } else if from.bpp == 1 && from.colors == [0, 0xff_ffff] { 1 } else { 32 };
    let new = new_bitmap(from.width, from.height, bpp);
    if let Some(Object::Bitmap(b)) = gdi().objects.get_mut(&new) {
        if bpp <= 8 && !from.colors.is_empty() {
            b.surface.colors = from.colors.clone();
        }
        if section {
            b.section = Some(false);
        }
        let to = b.surface.clone();
        for y in 0..from.height {
            for x in 0..from.width {
                if bpp == from.bpp && bpp != 24 {
                    to.set_raw(x, y, from.raw(x, y));
                } else {
                    to.set(x, y, from.get(x, y));
                }
            }
        }
    }
    delete(temporary);
    new
}

/// The bytes of a resource of a module.
fn resource(module: u32, name: u32, kind: u32, wide: bool) -> Option<u32> {
    let kind_at = kind;
    let found = if wide { kernel::x_FindResourceW(module, name, kind_at) } else { kernel::x_FindResourceA(module, name, kind_at) };
    (found != 0).then(|| kernel::x_LoadResource(module, found))
}

/// The bytes of a file of the program.
fn file(name: u32) -> Option<u32> {
    let handle = files::x_CreateFileA(name, 0x8000_0000, 1, 0, 3, 0x80, 0);
    if handle == -1 {
        return None;
    }
    let size = files::x_GetFileSize(handle, 0);
    let memory = alloc(size as u32);
    let done = alloc(4);
    files::x_ReadFile(handle, memory, size as u32, done, 0);
    free(done);
    kernel::x_CloseHandle(handle);
    Some(memory)
}

fn load_bitmap(module: u32, name: u32, wide: bool, from_file: bool, section: bool) -> u32 {
    if from_file {
        let narrow;
        let path = if wide {
            let mut all: Vec<u8> = (0..260).map(|i| read::<u16>(name + 2 * i)).take_while(|&c| c != 0).map(|c| c as u8).collect();
            all.push(0);
            narrow = all;
            let at = alloc(narrow.len() as u32);
            bytes(at, narrow.len() as u32).copy_from_slice(&narrow);
            at
        } else {
            name
        };
        let found = file(path);
        if wide {
            free(path);
        }
        let Some(memory) = found else { return 0 };
        let new = if read::<u16>(memory) == 0x4d42 {
            bitmap_of(memory + 14, memory + read::<u32>(memory + 10), section)
        } else {
            0
        };
        free(memory);
        new
    } else {
        resource(module, name, 2, wide).map_or(0, |at| bitmap_of(at, 0, section))
    }
}
//= i32 LoadBitmapA(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_LoadBitmapA(module: u32, name: u32) -> u32 {
    load_bitmap(module, name, false, false, false)
}
//= i32 LoadBitmapW(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_LoadBitmapW(module: u32, name: u32) -> u32 {
    load_bitmap(module, name, true, false, false)
}

fn load_image(module: u32, name: u32, kind: u32, width: i32, height: i32, flags: u32, wide: bool) -> u32 {
    let from_file = flags & 0x10 != 0;
    match kind {
        0 => load_bitmap(module, name, wide, from_file, flags & 0x2000 != 0),
        1 if !from_file => load_icon(module, name, wide, width, height),
        2 => 1,
        _ => 0,
    }
}
//= i32 LoadImageA(ptr, ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_LoadImageA(module: u32, name: u32, kind: u32, width: i32, height: i32, flags: u32) -> u32 {
    load_image(module, name, kind, width, height, flags, false)
}
//= i32 LoadImageW(ptr, ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_LoadImageW(module: u32, name: u32, kind: u32, width: i32, height: i32, flags: u32) -> u32 {
    load_image(module, name, kind, width, height, flags, true)
}
//= i32 CopyImage(i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_CopyImage(handle: u32, kind: u32, width: i32, height: i32, _flags: u32) -> u32 {
    let Some(from) = gdi().bitmap(handle).map(|b| b.surface.clone()).filter(|_| kind == 0) else { return handle };
    let (w, h) = (if width > 0 { width } else { from.width }, if height > 0 { height } else { from.height });
    let new = new_bitmap(w, h, from.bpp);
    if let Some(Object::Bitmap(b)) = gdi().objects.get_mut(&new) {
        b.surface.colors = from.colors.clone();
        let to = b.surface.clone();
        for y in 0..h {
            for x in 0..w {
                to.set_raw(x, y, from.raw(x * from.width / w, y * from.height / h));
            }
        }
    }
    new
}

// ---- Icons ----------------------------------------------------------------------

/// The best picture of a group of icons, as a color bitmap and its mask.
pub fn load_icon(module: u32, name: u32, wide: bool, width: i32, height: i32) -> u32 {
    let Some(group) = resource(module, name, 14, wide) else { return 1 };
    let count = read::<u16>(group + 4) as u32;
    let wanted = if width > 0 { width } else { 32 };
    let best = (0..count).map(|i| group + 6 + 14 * i).min_by_key(|&e| {
        let w = if read::<u8>(e) == 0 { 256 } else { read::<u8>(e) as i32 };
        ((w - wanted).abs(), -(read::<u16>(e + 6) as i32))
    });
    let Some(entry) = best else { return 1 };
    let Some(image) = resource(module, read::<u16>(entry + 12) as u32, 3, false) else { return 1 };
    // PNG inside.
    if read::<u32>(image) != 40 {
        return 1;
    }
    // Its header says twice the height: the colors, then the mask.
    let (w, h) = (read::<i32>(image + 4), read::<i32>(image + 8) / 2);
    let mut header = vec![0u8; 40 + 1024];
    let at = header.as_ptr() as usize as u32;
    let used = match (read::<u16>(image + 14), read::<u32>(image + 32)) {
        (bpp @ 1..=8, 0) => 1u32 << bpp,
        (_, n) => n.min(256),
    };
    let length = 40 + 4 * used;
    header[..length as usize].copy_from_slice(bytes(image, length));
    write(at + 8, h);
    let color = bitmap_of(at, image + length, true);
    let color_row = row_bytes(w, read::<u16>(image + 14) as u32);
    write(at + 8, h);
    write(at + 14, 1u16);
    write(at + 32, 2u32);
    write(at + 40, 0u32);
    write(at + 44, 0xff_ffffu32);
    let mask = bitmap_of(at, image + length + (color_row * h) as u32, false);
    let _ = height;
    gdi().add(Object::Icon { color, mask })
}

fn draw_icon(handle: u32, x: i32, y: i32, icon: u32, width: i32, height: i32) -> i32 {
    let Some(&Object::Icon { color, mask }) = gdi().objects.get(&icon) else { return 0 };
    let (Some(color), Some(mask)) = (gdi().bitmap(color).map(|b| b.surface.clone()), gdi().bitmap(mask).map(|b| b.surface.clone())) else {
        return 0;
    };
    let Some(d) = dc(handle) else { return 0 };
    let (w, h) = (if width > 0 { width } else { color.width }, if height > 0 { height } else { color.height });
    let (rect, ..) = area(d, x, y, w, h);
    let alpha = color.bpp == 32 && (0..color.height).any(|y| (0..color.width).any(|x| color.raw(x, y) >> 24 != 0));
    let s = target(d);
    let (rw, rh) = (rect[2] - rect[0], rect[3] - rect[1]);
    clipped(d, &s, &rect_spans(d, x, y, x + w, y + h), |px, py| {
        let (u, v) = (pick(0, color.width, px - rect[0], rw), pick(0, color.height, py - rect[1], rh));
        if !color.inside(u, v) {
            return;
        }
        if alpha {
            let a = color.raw(u, v) >> 24;
            let (top, under) = (color.get(u, v), s.get(px, py));
            let mix = |n: u32| (((top >> n & 255) * a + (under >> n & 255) * (255 - a)) / 255) << n;
            s.set(px, py, mix(0) | mix(8) | mix(16));
        } else if mask.inside(u, v) && mask.raw(u, v) == 0 {
            s.set(px, py, color.get(u, v));
        }
    });
    touched(d);
    1
}
//= i32 DrawIcon(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_DrawIcon(handle: u32, x: i32, y: i32, icon: u32) -> i32 {
    draw_icon(handle, x, y, icon, 32, 32)
}
//= i32 DrawIconEx(i32, i32, i32, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_DrawIconEx(handle: u32, x: i32, y: i32, icon: u32, width: i32, height: i32, _step: u32, _brush: u32, _flags: u32) -> i32 {
    draw_icon(handle, x, y, icon, width, height)
}
//= i32 DestroyIcon(i32)
#[no_mangle]
pub extern "C" fn x_DestroyIcon(icon: u32) -> i32 {
    delete(icon)
}
