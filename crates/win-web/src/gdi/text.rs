//! Fonts and text. The page draws the glyphs, each once, and they are blended
//! in here.

use super::draw::{clipped, fill_spans, rect_spans, Ink};
use super::*;
use crate::host;

#[derive(Clone)]
struct Glyph {
    advance: i32,
    left: i32,
    /// Above the line of the letters.
    top: i32,
    width: i32,
    coverage: std::rc::Rc<Vec<u8>>,
}

#[derive(Clone, Copy)]
pub struct Metrics {
    pub ascent: i32,
    pub descent: i32,
    pub average: i32,
    pub widest: i32,
}

struct Loaded {
    css: String,
    metrics: Metrics,
    glyphs: BTreeMap<u32, Glyph>,
}

fn fonts() -> &'static mut BTreeMap<String, Loaded> {
    global!(FONTS: BTreeMap<String, Loaded> = BTreeMap::new())
}

/// The CSS font that stands for one of Windows.
fn css(f: &Font, scale: f32) -> String {
    let height = f.height as f32 * scale;
    // A negative height is the letters', a positive one the line's.
    let size = if height < 0.0 {
        -height
    } else if height > 0.0 {
        height / 1.15
    } else {
        14.0
    };
    let face: String = f.face.chars().filter(|c| !matches!(c, '"' | '\\')).collect();
    let lower = face.to_ascii_lowercase();
    let fallback = if f.pitch & 3 == 1 || lower.contains("courier") || lower.contains("consol") || lower == "terminal" || lower == "fixedsys" {
        "monospace"
    } else if f.pitch >> 4 == 1 || lower.contains("times") || lower.contains("georgia") {
        "serif"
    } else {
        "sans-serif"
    };
    let style = if f.italic { "italic " } else { "" };
    let weight = match f.weight {
        0 => 400,
        w => w.clamp(100, 900),
    };
    format!("{style}{weight} {:.0}px \"{face}\", {fallback}", size.max(1.0))
}

fn loaded(f: &Font, scale: f32) -> &'static mut Loaded {
    let key = css(f, scale);
    fonts().entry(key.clone()).or_insert_with(|| {
        let mut m = [0i32; 4];
        unsafe { host::blw_font(key.as_ptr(), key.len(), m.as_mut_ptr()) };
        let metrics = Metrics { ascent: m[0], descent: m[1], average: m[2], widest: m[3] };
        Loaded { css: key, metrics, glyphs: BTreeMap::new() }
    })
}

fn glyph(font: &mut Loaded, code: u32) -> Glyph {
    let css = &font.css;
    font.glyphs
        .entry(code)
        .or_insert_with(|| {
            // Advance, left, top, width and height, then what is covered.
            let mut head = [0i32; 5];
            let mut pixels = vec![0u8; 256 * 256];
            unsafe { host::blw_glyph(css.as_ptr(), css.len(), code, head.as_mut_ptr(), pixels.as_mut_ptr(), pixels.len()) };
            let [advance, left, top, width, height] = head;
            pixels.truncate((width.max(0) * height.max(0)) as usize);
            Glyph { advance, left, top, width, coverage: std::rc::Rc::new(pixels) }
        })
        .clone()
}

/// Windows-1252, where it is not Latin-1.
const HIGH: [u16; 32] = [
    0x20ac, 0x81, 0x201a, 0x192, 0x201e, 0x2026, 0x2020, 0x2021, 0x2c6, 0x2030, 0x160, 0x2039, 0x152, 0x8d, 0x17d, 0x8f, 0x90,
    0x2018, 0x2019, 0x201c, 0x201d, 0x2022, 0x2013, 0x2014, 0x2dc, 0x2122, 0x161, 0x203a, 0x153, 0x9d, 0x17e, 0x178,
];

pub fn unicode(b: u8) -> u32 {
    if (0x80..0xa0).contains(&b) {
        HIGH[(b - 0x80) as usize] as u32
    } else {
        b as u32
    }
}

/// The characters of text of `count` units, or up to its zero if negative.
pub fn chars(at: u32, count: i32, wide: bool) -> Vec<u32> {
    if at == 0 {
        return Vec::new();
    }
    if wide {
        let n = if count < 0 { (0..1 << 20).take_while(|&i| read::<u16>(at + 2 * i) != 0).count() as u32 } else { count.min(1 << 20) as u32 };
        let units: Vec<u16> = (0..n).map(|i| read(at + 2 * i)).collect();
        char::decode_utf16(units).map(|c| c.map_or(0xfffd, |c| c as u32)).collect()
    } else {
        let all = if count < 0 { cstr(at) } else { bytes(at, count.min(1 << 20) as u32) };
        all.iter().map(|&b| unicode(b)).collect()
    }
}

struct Set {
    font: Font,
    scale: f32,
}

fn set_of(d: &Dc) -> Set {
    Set { font: gdi().font(d.font), scale: d.transform()[3].abs().max(0.01) }
}

pub fn metrics(d: &Dc) -> Metrics {
    let s = set_of(d);
    loaded(&s.font, s.scale).metrics
}

/// How far each character moves on, in the device's units.
fn advances(d: &Dc, text: &[u32]) -> Vec<i32> {
    let s = set_of(d);
    let font = loaded(&s.font, s.scale);
    let breaks = text.iter().filter(|&&c| c == 32).count() as i32;
    let (mut extra, mut count) = d.justify;
    if count == 0 {
        count = breaks;
    }
    text.iter()
        .map(|&c| {
            let mut a = glyph(font, c).advance + d.extra;
            if c == 32 && count > 0 && extra != 0 {
                let share = extra / count;
                a += share;
                extra -= share;
                count -= 1;
            }
            a
        })
        .collect()
}

/// The size of a line of text, in logical units.
pub fn extent(d: &Dc, text: &[u32]) -> (i32, i32) {
    let m = metrics(d);
    let width: i32 = advances(d, text).iter().sum();
    let [a, _, _, e, ..] = d.transform();
    ((width as f32 / a.abs().max(0.01)).round() as i32, ((m.ascent + m.descent) as f32 / e.abs().max(0.01)).round() as i32)
}

/// Draw characters with the first at (`x`, `y`) on the device, which is the
/// left end of the line their letters stand on, turned about it by the font's
/// angle.
#[allow(clippy::too_many_arguments)]
fn glyphs(d: &Dc, x: f32, y: f32, text: &[u32], steps: &[i32], limit: Option<[i32; 4]>) {
    let set = set_of(d);
    let angle = set.font.escapement as f32 / 10.0;
    let (sin, cos) = angle.to_radians().sin_cos();
    let s = target(d);
    let color = d.text_color;
    let smooth = set.font.quality != 3 && s.bpp > 8;
    let font = loaded(&set.font, set.scale);
    let mut along = 0.0;
    let blend = |px: i32, py: i32, a: u32| {
        if a == 0 || limit.is_some_and(|r| px < r[0] || px >= r[2] || py < r[1] || py >= r[3]) {
            return;
        }
        clipped(d, &s, &[(py, px, px + 1)], |px, py| {
            if smooth {
                if a == 255 {
                    s.set(px, py, color);
                } else {
                    let under = s.get(px, py);
                    let mix = |n: u32| (((color >> n & 255) * a + (under >> n & 255) * (255 - a)) / 255) << n;
                    s.set(px, py, mix(0) | mix(8) | mix(16));
                }
            } else if a >= 128 {
                s.set(px, py, color);
            }
        });
    };
    for (i, &code) in text.iter().enumerate() {
        let g = glyph(font, code);
        let height = if g.width > 0 { g.coverage.len() as i32 / g.width } else { 0 };
        if angle == 0.0 {
            for row in 0..height {
                for col in 0..g.width {
                    blend((x + along).round() as i32 + g.left + col, y.round() as i32 - g.top + row, g.coverage[(row * g.width + col) as usize] as u32);
                }
            }
        } else {
            // Each pixel of the turned box looks up where it came from.
            let origin = (x + along * cos, y - along * sin);
            let corner = |u: f32, v: f32| (origin.0 + u * cos + v * sin, origin.1 - u * sin + v * cos);
            let (l, t) = (g.left as f32, -g.top as f32);
            let all = [corner(l, t), corner(l + g.width as f32, t), corner(l, t + height as f32), corner(l + g.width as f32, t + height as f32)];
            let low = all.iter().fold((f32::MAX, f32::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
            let high = all.iter().fold((f32::MIN, f32::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
            for py in low.1.floor() as i32..high.1.ceil() as i32 {
                for px in low.0.floor() as i32..high.0.ceil() as i32 {
                    let (dx, dy) = (px as f32 + 0.5 - origin.0, py as f32 + 0.5 - origin.1);
                    let (col, row) = ((dx * cos - dy * sin - l).floor() as i32, (dx * sin + dy * cos - t).floor() as i32);
                    if col >= 0 && col < g.width && row >= 0 && row < height {
                        blend(px, py, g.coverage[(row * g.width + col) as usize] as u32);
                    }
                }
            }
        }
        along += steps.get(i).copied().unwrap_or(g.advance) as f32;
    }
    // Lines under and through.
    let m = font.metrics;
    for (wanted, down) in [(set.font.underline, 1), (set.font.strike, -m.ascent / 3)] {
        if wanted {
            let top = y.round() as i32 + down;
            let spans: Vec<_> = (top..top + (m.ascent / 14).max(1)).map(|py| (py, x.round() as i32, (x + along).round() as i32)).collect();
            fill_spans(d, &spans, &Ink::Color(color), 13);
        }
    }
    touched(d);
}

/// A line with its top left at a logical point, for GDI+.
pub fn place(d: &mut Dc, x: i32, y: i32, text: &[u32]) {
    out(d, x, y, text, 0, None, 0);
}

/// Text placed as the context's alignment says, at a logical point.
fn out(d: &mut Dc, x: i32, y: i32, text: &[u32], options: u32, area: Option<[i32; 4]>, dx: u32) -> i32 {
    let update = d.align & 1 != 0;
    let (x, y) = if update { d.at } else { (x, y) };
    let m = metrics(d);
    let mut steps = advances(d, text);
    if dx != 0 {
        let scale = d.transform()[0].abs();
        // `ETO_PDY` gives pairs.
        let stride = if options & 0x2000 != 0 { 8 } else { 4 };
        steps = (0..text.len() as u32).map(|i| (read::<i32>(dx + stride * i) as f32 * scale).round() as i32).collect();
    }
    let width: i32 = steps.iter().sum();
    let mut at = d.map(x as f32, y as f32);
    match d.align & 6 {
        2 => at.0 -= width as f32,
        6 => at.0 -= width as f32 / 2.0,
        _ => {}
    }
    match d.align & 24 {
        // The line of the letters, the bottom, or the top.
        24 => {}
        8 => at.1 -= m.descent as f32,
        _ => at.1 += m.ascent as f32,
    }
    let device = area.map(|r| {
        let (p, q) = (d.point(r[0], r[1]), d.point(r[2], r[3]));
        [p.0.min(q.0), p.1.min(q.1), p.0.max(q.0), p.1.max(q.1)]
    });
    // `ETO_OPAQUE` fills the rectangle; with none, the background mode says.
    if let Some(r) = area.filter(|_| options & 2 != 0) {
        fill_spans(d, &rect_spans(d, r[0], r[1], r[2], r[3]), &Ink::Color(d.back_color), 13);
    } else if d.opaque && !text.is_empty() {
        let top = at.1.round() as i32 - m.ascent;
        let l = at.0.round() as i32;
        let spans: Vec<_> = (top..top + m.ascent + m.descent).map(|py| (py, l, l + width)).collect();
        fill_spans(d, &spans, &Ink::Color(d.back_color), 13);
    }
    glyphs(d, at.0, at.1, text, &steps, device.filter(|_| options & 4 != 0));
    if update {
        let moved = (width as f32 / d.transform()[0].abs().max(0.01)) as i32;
        d.at.0 += if d.align & 6 == 2 { -moved } else { moved };
    }
    1
}

//= i32 TextOutA(i32, i32, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_TextOutA(handle: u32, x: i32, y: i32, text: u32, count: i32) -> i32 {
    dc(handle).map_or(0, |d| out(d, x, y, &chars(text, count, false), 0, None, 0))
}
//= i32 TextOutW(i32, i32, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_TextOutW(handle: u32, x: i32, y: i32, text: u32, count: i32) -> i32 {
    dc(handle).map_or(0, |d| out(d, x, y, &chars(text, count, true), 0, None, 0))
}
fn ext(handle: u32, x: i32, y: i32, options: u32, area: u32, text: u32, count: u32, dx: u32, wide: bool) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let area = (area != 0).then(|| std::array::from_fn(|i| read::<i32>(area + 4 * i as u32)));
    // Glyph numbers, which are not the page's, are left out.
    // With `ETO_GLYPH_INDEX` they are glyphs, whose numbers here are the characters.
    let text = chars(text, count as i32, wide || options & 0x10 != 0);
    out(d, x, y, &text, options, area, dx)
}
//= i32 ExtTextOutA(i32, i32, i32, i32, ptr, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_ExtTextOutA(handle: u32, x: i32, y: i32, options: u32, area: u32, text: u32, count: u32, dx: u32) -> i32 {
    ext(handle, x, y, options, area, text, count, dx, false)
}
//= i32 ExtTextOutW(i32, i32, i32, i32, ptr, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_ExtTextOutW(handle: u32, x: i32, y: i32, options: u32, area: u32, text: u32, count: u32, dx: u32) -> i32 {
    ext(handle, x, y, options, area, text, count, dx, true)
}

/// A line that `DrawText` shows, with where `&` puts a line under a character.
struct Line {
    text: Vec<u32>,
    mark: Option<usize>,
}

fn draw_text(handle: u32, text: &[u32], area: u32, format: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let r: [i32; 4] = std::array::from_fn(|i| read(area + 4 * i as u32));
    let single = format & 0x20 != 0;
    let m = metrics(d);
    let tall = extent(d, &[]).1.max(1);
    let mut lines: Vec<Line> = Vec::new();
    let paragraphs: Vec<&[u32]> = if single { vec![text] } else { text.split(|&c| c == 10).collect() };
    for p in paragraphs {
        let mut line = Line { text: Vec::new(), mark: None };
        let mut i = 0;
        while i < p.len() {
            let c = p[i];
            if c == '&' as u32 && format & 0x800 == 0 && i + 1 < p.len() {
                if p[i + 1] != '&' as u32 {
                    line.mark = Some(line.text.len());
                }
                line.text.push(p[i + 1]);
                i += 2;
                continue;
            }
            if c == 9 && format & 0x40 != 0 {
                let n = 8 - line.text.len() % 8;
                line.text.extend(std::iter::repeat_n(32, n));
            } else if c != 13 && c != 10 {
                line.text.push(c);
            }
            i += 1;
        }
        // Words that do not fit go on the next line.
        if format & 0x10 != 0 && !single {
            while extent(d, &line.text).0 > r[2] - r[0] {
                let fits = (0..line.text.len()).rev().find(|&i| line.text[i] == 32 && extent(d, &line.text[..i]).0 <= r[2] - r[0]);
                let Some(cut) = fits.or_else(|| line.text.iter().position(|&c| c == 32)) else { break };
                let rest = line.text.split_off(cut + 1);
                line.text.pop();
                lines.push(Line { text: std::mem::take(&mut line.text), mark: None });
                line.text = rest;
            }
        }
        lines.push(line);
    }
    let height = tall * lines.len() as i32;
    let widest = lines.iter().map(|l| extent(d, &l.text).0).max().unwrap_or(0);
    let mut top = r[1];
    if single && format & 4 != 0 {
        top += (r[3] - r[1] - height) / 2;
    } else if single && format & 8 != 0 {
        top = r[3] - height;
    }
    // `DT_CALCRECT`.
    if format & 0x400 != 0 {
        let right = if format & 0x10 != 0 && !single { r[2].min(r[0] + widest) } else { r[0] + widest };
        write(area + 8, right);
        write(area + 12, r[1] + height);
        return height;
    }
    let align = std::mem::replace(&mut d.align, 0);
    let clip = (format & 0x100 == 0).then_some(r);
    for (i, line) in lines.iter().enumerate() {
        let width = extent(d, &line.text).0;
        let mut shown = line.text.clone();
        // Cut with dots what is too long.
        if format & 0x40000 != 0 && width > r[2] - r[0] {
            while !shown.is_empty() {
                shown.pop();
                let mut with = shown.clone();
                with.extend([46; 3]);
                if extent(d, &with).0 <= r[2] - r[0] {
                    shown = with;
                    break;
                }
            }
        }
        let width = extent(d, &shown).0;
        let x = match format & 3 {
            1 => r[0] + (r[2] - r[0] - width) / 2,
            2 => r[2] - width,
            _ => r[0],
        };
        let y = top + tall * i as i32;
        out(d, x, y, &shown, 4 * clip.is_some() as u32, clip, 0);
        if let Some(mark) = line.mark.filter(|&mark| mark < shown.len() && format & 0x100000 == 0) {
            let from = x + extent(d, &shown[..mark]).0;
            let to = x + extent(d, &shown[..mark + 1]).0;
            fill_spans(d, &rect_spans(d, from, y + m.ascent + 1, to, y + m.ascent + 2), &Ink::Color(d.text_color), 13);
        }
    }
    d.align = align;
    if single && format & 4 != 0 {
        top - r[1] + height
    } else {
        height
    }
}
//= i32 DrawTextA(i32, ptr, i32, ptr, i32)
//= i32 DrawTextExA(i32, ptr, i32, ptr, i32, ptr) = x_DrawTextExA
#[no_mangle]
pub extern "C" fn x_DrawTextA(handle: u32, text: u32, count: i32, area: u32, format: u32) -> i32 {
    draw_text(handle, &chars(text, count, false), area, format)
}
#[no_mangle]
pub extern "C" fn x_DrawTextExA(handle: u32, text: u32, count: i32, area: u32, format: u32, _params: u32) -> i32 {
    x_DrawTextA(handle, text, count, area, format)
}
//= i32 DrawTextW(i32, ptr, i32, ptr, i32)
//= i32 DrawTextExW(i32, ptr, i32, ptr, i32, ptr) = x_DrawTextExW
#[no_mangle]
pub extern "C" fn x_DrawTextW(handle: u32, text: u32, count: i32, area: u32, format: u32) -> i32 {
    draw_text(handle, &chars(text, count, true), area, format)
}
#[no_mangle]
pub extern "C" fn x_DrawTextExW(handle: u32, text: u32, count: i32, area: u32, format: u32, _params: u32) -> i32 {
    x_DrawTextW(handle, text, count, area, format)
}

fn size(handle: u32, text: &[u32], to: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let (w, h) = extent(d, text);
    write(to, w);
    write(to + 4, h);
    1
}
//= i32 GetTextExtentPoint32A(i32, ptr, i32, ptr)
//= i32 GetTextExtentPointA(i32, ptr, i32, ptr) = x_GetTextExtentPoint32A
#[no_mangle]
pub extern "C" fn x_GetTextExtentPoint32A(handle: u32, text: u32, count: i32, to: u32) -> i32 {
    size(handle, &chars(text, count, false), to)
}
//= i32 GetTextExtentPoint32W(i32, ptr, i32, ptr)
//= i32 GetTextExtentPointW(i32, ptr, i32, ptr) = x_GetTextExtentPoint32W
#[no_mangle]
pub extern "C" fn x_GetTextExtentPoint32W(handle: u32, text: u32, count: i32, to: u32) -> i32 {
    size(handle, &chars(text, count, true), to)
}
fn extent_ex(handle: u32, text: &[u32], most: i32, fit: u32, each: u32, to: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let mut sum = 0;
    let mut n = 0;
    for (i, a) in advances(d, text).iter().enumerate() {
        sum += a;
        put(if each == 0 { 0 } else { each + 4 * i as u32 }, sum);
        if sum <= most {
            n = i as i32 + 1;
        }
    }
    put(fit, n);
    size(handle, text, to)
}
//= i32 GetTextExtentExPointA(i32, ptr, i32, i32, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GetTextExtentExPointA(handle: u32, text: u32, count: i32, most: i32, fit: u32, each: u32, to: u32) -> i32 {
    extent_ex(handle, &chars(text, count, false), most, fit, each, to)
}
//= i32 GetTextExtentExPointW(i32, ptr, i32, i32, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GetTextExtentExPointW(handle: u32, text: u32, count: i32, most: i32, fit: u32, each: u32, to: u32) -> i32 {
    extent_ex(handle, &chars(text, count, true), most, fit, each, to)
}

fn text_metrics(handle: u32, to: u32, wide: bool) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let m = metrics(d);
    let f = gdi().font(d.font);
    let height = m.ascent + m.descent;
    let numbers = [height, m.ascent, m.descent, height - (height as f32 / 1.15) as i32, 0, m.average, m.widest, f.weight, 0, 96, 96];
    numbers.iter().enumerate().for_each(|(i, v)| write(to + 4 * i as u32, *v));
    // First, last, default and break characters.
    let after = if wide {
        for (i, c) in [32u16, 0xfffc, 31, 32].into_iter().enumerate() {
            write(to + 44 + 2 * i as u32, c);
        }
        to + 52
    } else {
        bytes(to + 44, 4).copy_from_slice(&[32, 255, 31, 32]);
        to + 48
    };
    // Of fixed pitch, the lowest bit is clear.
    bytes(after, 5).copy_from_slice(&[
        f.italic as u8,
        f.underline as u8,
        f.strike as u8,
        (f.pitch & 3 != 1) as u8 | 0x26,
        f.charset,
    ]);
    1
}
//= i32 GetTextMetricsA(i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetTextMetricsA(handle: u32, to: u32) -> i32 {
    text_metrics(handle, to, false)
}
//= i32 GetTextMetricsW(i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetTextMetricsW(handle: u32, to: u32) -> i32 {
    text_metrics(handle, to, true)
}
fn widths(handle: u32, first: u32, last: u32, to: u32, wide: bool) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let set = set_of(d);
    let font = loaded(&set.font, set.scale);
    for (i, c) in (first..=last.min(first + 0xffff)).enumerate() {
        let c = if wide { c } else { unicode(c as u8) };
        write(to + 4 * i as u32, glyph(font, c).advance);
    }
    1
}
//= i32 GetCharWidth32A(i32, i32, i32, ptr)
//= i32 GetCharWidthA(i32, i32, i32, ptr) = x_GetCharWidth32A
#[no_mangle]
pub extern "C" fn x_GetCharWidth32A(handle: u32, first: u32, last: u32, to: u32) -> i32 {
    widths(handle, first, last, to, false)
}
//= i32 GetCharWidth32W(i32, i32, i32, ptr)
//= i32 GetCharWidthW(i32, i32, i32, ptr) = x_GetCharWidth32W
#[no_mangle]
pub extern "C" fn x_GetCharWidth32W(handle: u32, first: u32, last: u32, to: u32) -> i32 {
    widths(handle, first, last, to, true)
}
fn abc(handle: u32, first: u32, last: u32, to: u32, wide: bool) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let set = set_of(d);
    let font = loaded(&set.font, set.scale);
    for (i, c) in (first..=last.min(first + 0xffff)).enumerate() {
        let g = glyph(font, if wide { c } else { unicode(c as u8) });
        let at = to + 12 * i as u32;
        write(at, g.left);
        write(at + 4, g.width);
        write(at + 8, g.advance - g.left - g.width);
    }
    1
}
//= i32 GetCharABCWidthsA(i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetCharABCWidthsA(handle: u32, first: u32, last: u32, to: u32) -> i32 {
    abc(handle, first, last, to, false)
}
//= i32 GetCharABCWidthsW(i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetCharABCWidthsW(handle: u32, first: u32, last: u32, to: u32) -> i32 {
    abc(handle, first, last, to, true)
}
// The number of a character's glyph is the character's own, so that what asks
// by numbers, as D3DX's fonts do, gets the same.
//= i32 GetCharABCWidthsI(i32, i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GetCharABCWidthsI(handle: u32, first: u32, count: u32, which: u32, to: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let set = set_of(d);
    let font = loaded(&set.font, set.scale);
    for i in 0..count.min(0x1_0000) {
        let code = if which == 0 { first + i } else { read::<u16>(which + 2 * i) as u32 };
        let g = glyph(font, code);
        let at = to + 12 * i;
        write(at, g.left);
        write(at + 4, g.width);
        write(at + 8, g.advance - g.left - g.width);
    }
    1
}
//= i32 GetCharacterPlacementW(i32, ptr, i32, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetCharacterPlacementW(handle: u32, text: u32, count: i32, _extent: i32, to: u32, _flags: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let set = set_of(d);
    let tall = metrics(d);
    let font = loaded(&set.font, set.scale);
    // `GCP_RESULTSW`: the string, its order, how far each moves, the caret,
    // the classes and the glyphs, then how many there are room for.
    let [out, order, dx, caret, glyphs]: [u32; 5] =
        std::array::from_fn(|i| if to == 0 { 0 } else { read(to + [4, 8, 12, 16, 24][i]) });
    let room = if to == 0 { u32::MAX } else { read::<u32>(to + 28) };
    let n = (count.max(0) as u32).min(room).min(0x1_0000);
    let mut along = 0;
    for i in 0..n {
        let code: u16 = read(text + 2 * i);
        let advance = glyph(font, code as u32).advance;
        if out != 0 {
            write(out + 2 * i, code);
        }
        if order != 0 {
            write(order + 4 * i, i);
        }
        if dx != 0 {
            write(dx + 4 * i, advance);
        }
        if caret != 0 {
            write(caret + 4 * i, along);
        }
        if glyphs != 0 {
            write(glyphs + 2 * i, code);
        }
        along += advance;
    }
    if to != 0 {
        write(to + 28, n);
        write(to + 32, n);
    }
    (tall.ascent + tall.descent) << 16 | (along & 0xffff)
}
//= i32 GetCharWidthI(i32, i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GetCharWidthI(handle: u32, first: u32, count: u32, which: u32, to: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let set = set_of(d);
    let font = loaded(&set.font, set.scale);
    for i in 0..count.min(0x1_0000) {
        let code = if which == 0 { first + i } else { read::<u16>(which + 2 * i) as u32 };
        write(to + 4 * i, glyph(font, code).advance);
    }
    1
}
//= i32 GetTextExtentPointI(i32, ptr, i32, ptr) = x_GetTextExtentPoint32W
//= i32 GetTextExtentExPointI(i32, ptr, i32, i32, ptr, ptr, ptr) = x_GetTextExtentExPointW
//= i32 GetFontUnicodeRanges(i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetFontUnicodeRanges(_handle: u32, to: u32) -> i32 {
    // Latin: of a `GLYPHSET`, its size, flags, count, and where each run
    // starts and how long it is.
    const RUNS: [(u16, u16); 3] = [(0x20, 95), (0xa0, 96), (0x100, 0x180)];
    if to != 0 {
        let all: u32 = RUNS.iter().map(|r| r.1 as u32).sum();
        for (i, v) in [28, 0, all, RUNS.len() as u32].iter().enumerate() {
            write(to + 4 * i as u32, *v);
        }
        for (i, (first, count)) in RUNS.iter().enumerate() {
            write(to + 16 + 4 * i as u32, *first);
            write(to + 18 + 4 * i as u32, *count);
        }
    }
    28
}

// ---- Uniscribe ----------------------------------------------------------------
// Text from left to right only: one run, a glyph for each character, which has
// the character's number. D3DX's fonts are drawn through this.

//= i32 ScriptItemize(ptr, i32, i32, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_ScriptItemize(_text: u32, count: u32, _most: u32, _control: u32, _state: u32, items: u32, n: u32) -> i32 {
    // The run, and where it ends.
    for (i, v) in [0, 0, count, 0].iter().enumerate() {
        write(items + 4 * i as u32, *v);
    }
    put(n, 1u32);
    0
}
//= i32 ScriptShape(i32, ptr, ptr, i32, i32, ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn x_ScriptShape(
    handle: u32,
    cache: u32,
    text: u32,
    count: u32,
    most: u32,
    _analysis: u32,
    glyphs: u32,
    clusters: u32,
    attributes: u32,
    n: u32,
) -> i32 {
    if count > most {
        return 0x8007_000eu32 as i32;
    }
    if handle != 0 {
        put(cache, handle);
    }
    for i in 0..count {
        write(glyphs + 2 * i, read::<u16>(text + 2 * i));
        write(clusters + 2 * i, i as u16);
        // Each begins a cluster.
        write(attributes + 2 * i, 0x10u16);
    }
    write(n, count);
    0
}
//= i32 ScriptPlace(i32, ptr, ptr, i32, ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn x_ScriptPlace(
    handle: u32,
    cache: u32,
    glyphs: u32,
    count: u32,
    _attributes: u32,
    _analysis: u32,
    advances_to: u32,
    offsets: u32,
    abc: u32,
) -> i32 {
    let handle = if handle != 0 || cache == 0 { handle } else { read(cache) };
    // `E_PENDING`: it asks again with a device.
    let Some(d) = dc(handle) else { return 0x8000_000au32 as i32 };
    put(cache, handle);
    let text: Vec<u32> = (0..count).map(|i| read::<u16>(glyphs + 2 * i) as u32).collect();
    let mut sum = 0;
    for (i, a) in advances(d, &text).into_iter().enumerate() {
        write(advances_to + 4 * i as u32, a);
        write(offsets + 8 * i as u32, 0u64);
        sum += a;
    }
    if abc != 0 {
        for (i, v) in [0, sum, 0].iter().enumerate() {
            write(abc + 4 * i as u32, *v);
        }
    }
    0
}
//= i32 ScriptTextOut(i32, ptr, i32, i32, i32, ptr, ptr, ptr, i32, ptr, i32, ptr, ptr, ptr)
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn x_ScriptTextOut(
    handle: u32,
    _cache: u32,
    x: i32,
    y: i32,
    options: u32,
    area: u32,
    _analysis: u32,
    _reserved: u32,
    _length: i32,
    glyphs: u32,
    count: u32,
    advances: u32,
    justified: u32,
    _offsets: u32,
) -> i32 {
    let steps = if justified != 0 { justified } else { advances };
    x_ExtTextOutW(handle, x, y, options, area, glyphs, count, steps);
    0
}
//= i32 ScriptBreak(ptr, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_ScriptBreak(text: u32, count: u32, _analysis: u32, to: u32) -> i32 {
    let mut spaced = false;
    for i in 0..count {
        let space = read::<u16>(text + 2 * i) == 32;
        // May break before, is white space, and may stop at the character and
        // at the word.
        let word = spaced && !space;
        write(to + i, (word as u8) | (space as u8) << 1 | 4 | (word as u8) << 3);
        spaced = space;
    }
    0
}
//= i32 ScriptGetProperties(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_ScriptGetProperties(to: u32, count: u32) -> i32 {
    // One script, with nothing to say of it.
    let at = global!(PROPERTIES: u32 = 0);
    if *at == 0 {
        *at = alloc(12);
        bytes(*at, 12).fill(0);
        write(*at, *at + 4);
    }
    put(to, *at);
    put(count, 1u32);
    0
}
//= i32 ScriptGetFontProperties(i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_ScriptGetFontProperties(_handle: u32, _cache: u32, to: u32) -> i32 {
    // The glyphs that are blank, missing, wrong and a stretcher, and its width.
    for (i, v) in [32u16, 0, 0, 32].iter().enumerate() {
        write(to + 4 + 2 * i as u32, *v);
    }
    write(to + 12, 0u32);
    0
}
//= i32 ScriptFreeCache(ptr)
#[no_mangle]
pub extern "C" fn x_ScriptFreeCache(cache: u32) -> i32 {
    put(cache, 0u32);
    0
}
//= i32 ScriptApplyDigitSubstitution(ptr, ptr, ptr) => 0
//= i32 ScriptRecordDigitSubstitution(i32, ptr) => 0
//= i32 ScriptJustify(ptr, ptr, i32, i32, i32, ptr) => 0
//= i32 ScriptStringAnalyse(i32, ptr, i32, i32, i32, i32, i32, ptr, ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 ScriptStringOut(ptr, i32, i32, i32, ptr, i32, i32, i32) => -2147467263
//= i32 ScriptStringFree(ptr) => 0
//= i32 ScriptStringCPtoX(ptr, i32, i32, ptr) => -2147467263
//= ptr ScriptString_pSize(ptr) => 0
fn face_name(handle: u32, room: u32, to: u32, wide: bool) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let face = gdi().font(d.font).face;
    let n = face.len() as u32;
    if to == 0 {
        return n as i32 + 1;
    }
    if wide {
        for (i, c) in face.encode_utf16().chain([0]).take(room as usize).enumerate() {
            write(to + 2 * i as u32, c);
        }
    } else {
        put_str(to, room, face.as_bytes());
    }
    n.min(room) as i32
}
//= i32 GetTextFaceA(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetTextFaceA(handle: u32, room: u32, to: u32) -> i32 {
    face_name(handle, room, to, false)
}
//= i32 GetTextFaceW(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetTextFaceW(handle: u32, room: u32, to: u32) -> i32 {
    face_name(handle, room, to, true)
}
//= i32 GetTextCharset(i32) => 0
//= i32 GetTextCharsetInfo(i32, ptr, i32) => 0
// The page has fonts of its own, and takes none of the program's.
//= i32 AddFontResourceA(ptr) => 1
//= i32 AddFontResourceW(ptr) => 1
//= i32 AddFontResourceExA(ptr, i32, ptr) => 1
//= i32 AddFontResourceExW(ptr, i32, ptr) => 1
//= i32 RemoveFontResourceA(ptr) => 1
//= i32 RemoveFontResourceExA(ptr, i32, ptr) => 1
//= ptr AddFontMemResourceEx(ptr, i32, ptr, ptr) => 1
//= i32 RemoveFontMemResourceEx(ptr) => 1
//= i32 CreateScalableFontResourceA(i32, ptr, ptr, ptr) => 0

/// A font of a `LOGFONT`, whose first five numbers, bytes and name these are.
fn add_font(at: u32, wide: bool) -> u32 {
    let n: [i32; 5] = std::array::from_fn(|i| read(at + 4 * i as u32));
    let b = bytes(at + 20, 8);
    let face = chars(at + 28, -1, wide).into_iter().filter_map(char::from_u32).take(31).collect();
    gdi().add(Object::Font(Font {
        height: n[0],
        width: n[1],
        escapement: n[2],
        weight: n[4],
        italic: b[0] != 0,
        underline: b[1] != 0,
        strike: b[2] != 0,
        charset: b[3],
        quality: b[6],
        pitch: b[7],
        face,
    }))
}
//= i32 CreateFontIndirectA(ptr)
//= i32 CreateFontIndirectExA(ptr) = x_CreateFontIndirectA
#[no_mangle]
pub extern "C" fn x_CreateFontIndirectA(at: u32) -> u32 {
    add_font(at, false)
}
//= i32 CreateFontIndirectW(ptr)
//= i32 CreateFontIndirectExW(ptr) = x_CreateFontIndirectW
#[no_mangle]
pub extern "C" fn x_CreateFontIndirectW(at: u32) -> u32 {
    add_font(at, true)
}
#[allow(clippy::too_many_arguments)]
fn new_font(n: [i32; 5], b: [u32; 8], face: u32, wide: bool) -> u32 {
    let face = chars(face, -1, wide).into_iter().filter_map(char::from_u32).take(31).collect();
    gdi().add(Object::Font(Font {
        height: n[0],
        width: n[1],
        escapement: n[2],
        weight: n[4],
        italic: b[0] != 0,
        underline: b[1] != 0,
        strike: b[2] != 0,
        charset: b[3] as u8,
        quality: b[6] as u8,
        pitch: b[7] as u8,
        face,
    }))
}
//= i32 CreateFontA(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_CreateFontA(h: i32, w: i32, e: i32, o: i32, weight: i32, italic: u32, underline: u32, strike: u32, charset: u32, out: u32, clip: u32, quality: u32, pitch: u32, face: u32) -> u32 {
    new_font([h, w, e, o, weight], [italic, underline, strike, charset, out, clip, quality, pitch], face, false)
}
//= i32 CreateFontW(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_CreateFontW(h: i32, w: i32, e: i32, o: i32, weight: i32, italic: u32, underline: u32, strike: u32, charset: u32, out: u32, clip: u32, quality: u32, pitch: u32, face: u32) -> u32 {
    new_font([h, w, e, o, weight], [italic, underline, strike, charset, out, clip, quality, pitch], face, true)
}

/// Say to the program's function that there is the font it asks about.
fn enumerate(handle: u32, wanted: u32, procedure: u32, param: u32, wide: bool) -> i32 {
    let face: Vec<u32> = if wanted == 0 { Vec::new() } else { chars(wanted, -1, wide) };
    let face: String = face.into_iter().filter_map(char::from_u32).collect();
    let face = if face.is_empty() { "Arial".to_string() } else { face };
    // An `ENUMLOGFONTEX` and a `NEWTEXTMETRIC`.
    let font = alloc(512);
    let measure = alloc(128);
    write(font, -16i32);
    write(font + 16, 400u32);
    for (i, c) in face.chars().take(31).enumerate() {
        if wide {
            write(font + 28 + 2 * i as u32, c as u16);
            write(font + 92 + 2 * i as u32, c as u16);
        } else {
            write(font + 28 + i as u32, c as u8);
            write(font + 60 + i as u32, c as u8);
        }
    }
    text_metrics(handle, measure, wide);
    let answer = call(procedure, &[font, measure, 4, param]);
    free(font);
    free(measure);
    answer as i32
}
//= i32 EnumFontFamiliesA(i32, ptr, ptr, i32)
//= i32 EnumFontsA(i32, ptr, ptr, i32) = x_EnumFontFamiliesA
#[no_mangle]
pub extern "C" fn x_EnumFontFamiliesA(handle: u32, face: u32, procedure: u32, param: u32) -> i32 {
    enumerate(handle, face, procedure, param, false)
}
//= i32 EnumFontFamiliesW(i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_EnumFontFamiliesW(handle: u32, face: u32, procedure: u32, param: u32) -> i32 {
    enumerate(handle, face, procedure, param, true)
}
//= i32 EnumFontFamiliesExA(i32, ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_EnumFontFamiliesExA(handle: u32, font: u32, procedure: u32, param: u32, _flags: u32) -> i32 {
    enumerate(handle, if font == 0 { 0 } else { font + 28 }, procedure, param, false)
}
//= i32 EnumFontFamiliesExW(i32, ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_EnumFontFamiliesExW(handle: u32, font: u32, procedure: u32, param: u32, _flags: u32) -> i32 {
    enumerate(handle, if font == 0 { 0 } else { font + 28 }, procedure, param, true)
}
