//! gdi32: device contexts and the objects selected into them. Drawing is done
//! here, on pixels in the program's memory; what is drawn into a window is
//! shown on the page as SDL's surfaces are.

pub mod blit;
pub mod draw;
pub mod paint;
pub mod plus;
pub mod region;
pub mod surface;
pub mod text;

use crate::core::{global, *};
use crate::user;
use region::{Rect, Region};
use std::collections::BTreeMap;
use surface::{default_colors, row_bytes, Surface};

/// The screen's context, as that of no window.
pub const SCREEN_DC: u32 = 0x1_0010;
const STOCK: u32 = 0x100;
const FIRST: u32 = 0x0100_0000;

#[derive(Clone)]
pub struct Bitmap {
    pub surface: Surface,
    /// The memory to free with it.
    owned: u32,
    /// Whether it is a DIB section, and if the rows are bottom up in memory.
    pub section: Option<bool>,
}

#[derive(Clone, Copy)]
pub struct Pen {
    pub style: u32,
    pub width: i32,
    pub color: u32,
}

#[derive(Clone)]
pub struct Brush {
    pub style: u32,
    pub color: u32,
    pub hatch: u32,
    pub pattern: Option<Surface>,
}

#[derive(Clone, Default)]
pub struct Font {
    pub height: i32,
    pub width: i32,
    pub escapement: i32,
    pub weight: i32,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub charset: u8,
    pub quality: u8,
    pub pitch: u8,
    pub face: String,
}

pub enum Object {
    Bitmap(Bitmap),
    Pen(Pen),
    Brush(Brush),
    Font(Font),
    Region(Region),
    /// Each as `PALETTEENTRY`'s four bytes.
    Palette(Vec<u32>),
    Icon { color: u32, mask: u32 },
}

#[derive(Clone)]
pub struct Dc {
    pub bitmap: u32,
    pub window: u32,
    pub pen: u32,
    pub brush: u32,
    pub font: u32,
    pub palette: u32,
    pub text_color: u32,
    pub back_color: u32,
    pub pen_color: u32,
    pub brush_color: u32,
    pub opaque: bool,
    pub rop2: u32,
    pub winding: bool,
    pub align: u32,
    pub extra: i32,
    pub justify: (i32, i32),
    pub at: (i32, i32),
    pub mode: i32,
    pub window_org: (i32, i32),
    pub window_ext: (i32, i32),
    pub view_org: (i32, i32),
    pub view_ext: (i32, i32),
    pub world: [f32; 6],
    pub advanced: bool,
    pub clip: Option<Region>,
    pub stretch: i32,
    pub brush_org: (i32, i32),
    pub clockwise: bool,
    pub miter: f32,
    /// The figures of a path, in device units, and whether it is being made.
    pub path: Vec<(Vec<(f32, f32)>, bool)>,
    pub recording: bool,
    pub layout: u32,
}

impl Dc {
    pub fn new(bitmap: u32, window: u32) -> Dc {
        Dc {
            bitmap,
            window,
            pen: STOCK + 7,
            brush: STOCK,
            font: STOCK + 13,
            palette: STOCK + 15,
            text_color: 0,
            back_color: 0xff_ffff,
            pen_color: 0,
            brush_color: 0xff_ffff,
            opaque: true,
            rop2: 13,
            winding: false,
            align: 0,
            extra: 0,
            justify: (0, 0),
            at: (0, 0),
            mode: 1,
            window_org: (0, 0),
            window_ext: (1, 1),
            view_org: (0, 0),
            view_ext: (1, 1),
            world: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            advanced: false,
            clip: None,
            stretch: 1,
            brush_org: (0, 0),
            clockwise: false,
            miter: 10.0,
            path: Vec::new(),
            recording: false,
            layout: 0,
        }
    }

    /// From logical units to the device's: `x' = a x + c y + e`, and so on.
    pub fn transform(&self) -> [f32; 6] {
        let sx = self.view_ext.0 as f32 / self.window_ext.0.max(1).max(self.window_ext.0) as f32;
        let sy = self.view_ext.1 as f32 / if self.window_ext.1 == 0 { 1 } else { self.window_ext.1 } as f32;
        let sx = if self.window_ext.0 < 0 { self.view_ext.0 as f32 / self.window_ext.0 as f32 } else { sx };
        let ex = self.view_org.0 as f32 - self.window_org.0 as f32 * sx;
        let ey = self.view_org.1 as f32 - self.window_org.1 as f32 * sy;
        let [a, b, c, d, e, f] = self.world;
        [a * sx, b * sy, c * sx, d * sy, e * sx + ex, f * sy + ey]
    }

    pub fn map(&self, x: f32, y: f32) -> (f32, f32) {
        let [a, b, c, d, e, f] = self.transform();
        (a * x + c * y + e, b * x + d * y + f)
    }

    pub fn point(&self, x: i32, y: i32) -> (i32, i32) {
        let p = self.map(x as f32, y as f32);
        (p.0.round() as i32, p.1.round() as i32)
    }

    pub fn unmap(&self, x: f32, y: f32) -> (f32, f32) {
        let [a, b, c, d, e, f] = self.transform();
        let det = a * d - b * c;
        if det == 0.0 {
            return (0.0, 0.0);
        }
        let (x, y) = (x - e, y - f);
        ((d * x - c * y) / det, (a * y - b * x) / det)
    }
}

pub struct Gdi {
    pub objects: BTreeMap<u32, Object>,
    pub dcs: BTreeMap<u32, Dc>,
    saved: BTreeMap<u32, Vec<Dc>>,
    /// The picture of each window, a bitmap's number.
    windows: BTreeMap<u32, u32>,
    next: u32,
    next_dc: u32,
    /// Whether a window's picture changed since it was shown, and when it was.
    pub dirty: bool,
    shown: f64,
    /// Once Direct3D or OpenGL has shown a picture, the page is theirs.
    pub taken: bool,
}

pub fn gdi() -> &'static mut Gdi {
    global!(GDI: Gdi = Gdi {
        objects: stock(),
        dcs: BTreeMap::new(),
        saved: BTreeMap::new(),
        windows: BTreeMap::new(),
        next: FIRST,
        next_dc: FIRST + 0x80_0000,
        dirty: false,
        shown: 0.0,
        taken: false,
    })
}

fn stock() -> BTreeMap<u32, Object> {
    let brush = |style, color| Object::Brush(Brush { style, color, hatch: 0, pattern: None });
    let font = |height, pitch, face: &str| Object::Font(Font { height, weight: 400, pitch, face: face.into(), ..Font::default() });
    let mut all = BTreeMap::new();
    // White to black, the hollow one, the pens, fonts and the palette.
    for (i, color) in [0xff_ffff, 0xc0_c0c0, 0x80_8080, 0x40_4040, 0].into_iter().enumerate() {
        all.insert(STOCK + i as u32, brush(0, color));
    }
    all.insert(STOCK + 5, brush(1, 0));
    for (i, (style, color)) in [(0, 0xff_ffff), (0, 0), (5, 0)].into_iter().enumerate() {
        all.insert(STOCK + 6 + i as u32, Object::Pen(Pen { style, width: 0, color }));
    }
    for i in [10, 11, 16] {
        all.insert(STOCK + i, font(12, 1, "Courier New"));
    }
    for i in [12, 13, 14, 17] {
        all.insert(STOCK + i, font(16, 0, "Arial"));
    }
    all.insert(STOCK + 15, Object::Palette(default_colors(4).iter().map(|&c| swap(c)).collect()));
    all.insert(STOCK + 18, brush(0, 0xff_ffff));
    all.insert(STOCK + 19, Object::Pen(Pen { style: 0, width: 0, color: 0 }));
    all.insert(STOCK + 20, Object::Bitmap(Bitmap { surface: empty(), owned: 0, section: None }));
    all
}

fn empty() -> Surface {
    Surface { top: 0, stride: 0, width: 0, height: 0, bpp: 1, masks: [0; 3], colors: vec![0, 0xff_ffff] }
}

/// Between `0x00BBGGRR`, as Windows says colors, and `0x00RRGGBB`.
pub fn swap(c: u32) -> u32 {
    (c & 0xff) << 16 | c & 0xff00 | c >> 16 & 0xff
}

impl Gdi {
    pub fn add(&mut self, object: Object) -> u32 {
        self.next += 4;
        self.objects.insert(self.next, object);
        self.next
    }

    pub fn bitmap(&self, handle: u32) -> Option<&Bitmap> {
        match self.objects.get(&handle) {
            Some(Object::Bitmap(b)) => Some(b),
            _ => None,
        }
    }
    pub fn pen(&self, handle: u32) -> Pen {
        match self.objects.get(&handle) {
            Some(Object::Pen(p)) => *p,
            _ => Pen { style: 0, width: 0, color: 0 },
        }
    }
    pub fn brush(&self, handle: u32) -> Brush {
        match self.objects.get(&handle) {
            Some(Object::Brush(b)) => b.clone(),
            // A color of the system's plus one says a brush too.
            _ if (1..=31).contains(&handle) => Brush { style: 0, color: swap(paint::system_color(handle as i32 - 1)), hatch: 0, pattern: None },
            _ => Brush { style: 1, color: 0, hatch: 0, pattern: None },
        }
    }
    pub fn font(&self, handle: u32) -> Font {
        match self.objects.get(&handle) {
            Some(Object::Font(f)) => f.clone(),
            _ => Font { height: 16, weight: 400, face: "Arial".into(), ..Font::default() },
        }
    }
    pub fn region(&self, handle: u32) -> Option<&Region> {
        match self.objects.get(&handle) {
            Some(Object::Region(r)) => Some(r),
            _ => None,
        }
    }
}

/// A bitmap of its own memory, top down.
pub fn new_bitmap(width: i32, height: i32, bpp: u32) -> u32 {
    let (width, height) = (width.clamp(1, 16384), height.clamp(1, 16384));
    let bpp = match bpp {
        0 | 1 => 1,
        2..=4 => 4,
        5..=8 => 8,
        15 | 16 => 16,
        24 => 24,
        _ => 32,
    };
    let stride = row_bytes(width, bpp);
    let memory = alloc(stride as u32 * height as u32);
    let masks = if bpp == 16 { [0xf800, 0x07e0, 0x001f] } else { [0xff_0000, 0xff00, 0xff] };
    let surface = Surface { top: memory, stride, width, height, bpp, masks, colors: default_colors(bpp) };
    gdi().add(Object::Bitmap(Bitmap { surface, owned: memory, section: None }))
}

/// A bitmap over pixels that are another's, which deleting it leaves.
pub fn borrow(surface: Surface) -> u32 {
    gdi().add(Object::Bitmap(Bitmap { surface, owned: 0, section: None }))
}

pub fn delete(handle: u32) -> i32 {
    if handle < FIRST {
        return 1;
    }
    let g = gdi();
    match g.objects.remove(&handle) {
        Some(Object::Bitmap(b)) if b.owned != 0 => free(b.owned),
        Some(Object::Icon { color, mask }) => {
            delete(color);
            delete(mask);
        }
        Some(_) => {}
        None => return 0,
    }
    1
}

/// The context of a handle: one that was made, or that of a window.
pub fn dc(handle: u32) -> Option<&'static mut Dc> {
    let window = match handle {
        0 => return None,
        SCREEN_DC => user::main_window(),
        h if h >= FIRST => return gdi().dcs.get_mut(&h),
        h => h,
    };
    let picture = picture_of(window);
    let dc = gdi().dcs.entry(handle).or_insert_with(|| Dc::new(picture, window));
    dc.bitmap = picture;
    Some(dc)
}

/// What a window's contexts draw into, as large as the window is.
pub fn picture_of(window: u32) -> u32 {
    let (width, height) = user::size_of(window);
    if let Some(&b) = gdi().windows.get(&window) {
        if gdi().bitmap(b).is_some_and(|b| (b.surface.width, b.surface.height) == (width, height)) {
            return b;
        }
    }
    let new = new_bitmap(width, height, 32);
    if let Some(old) = gdi().windows.insert(window, new) {
        // What was drawn stays.
        let (from, to) = (gdi().bitmap(old).map(|b| b.surface.clone()), gdi().bitmap(new).map(|b| b.surface.clone()));
        if let (Some(from), Some(to)) = (from, to) {
            for y in 0..from.height.min(to.height) {
                for x in 0..from.width.min(to.width) {
                    to.set_raw(x, y, from.raw(x, y));
                }
            }
        }
        delete(old);
    }
    new
}

/// Where a context draws.
pub fn target(dc: &Dc) -> Surface {
    gdi().bitmap(dc.bitmap).map_or_else(empty, |b| b.surface.clone())
}

/// A context's picture was drawn into.
pub fn touched(dc: &Dc) {
    if dc.window != 0 {
        gdi().dirty = true;
    }
}

/// Show the window's picture if it has changed. `least` is how long ago, in
/// milliseconds, it must have been shown last.
pub fn flush(least: f64) {
    if !gdi().dirty || gdi().taken || unsafe { crate::host::blw_now() } - gdi().shown < least {
        return;
    }
    crate::ddraw::compose();
    let now = unsafe { crate::host::blw_now() };
    let g = gdi();
    if !g.dirty || g.taken || now - g.shown < least {
        return;
    }
    let main = user::main_window();
    let Some(s) = g.windows.get(&main).and_then(|&b| g.bitmap(b)).map(|b| b.surface.clone()) else { return };
    g.dirty = false;
    g.shown = now;
    let pixels: Vec<u32> =
        bytes(s.top, (s.stride * s.height) as u32).chunks_exact(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], 255])).collect();
    crate::sdl::render::show(&pixels, s.width, s.height);
}

// ---- Contexts -----------------------------------------------------------------

fn add_dc(mut dc: Dc) -> u32 {
    let g = gdi();
    g.next_dc += 4;
    dc.window = 0;
    g.dcs.insert(g.next_dc, dc);
    g.next_dc
}

//= i32 CreateCompatibleDC(i32)
#[no_mangle]
pub extern "C" fn x_CreateCompatibleDC(_like: u32) -> u32 {
    add_dc(Dc::new(STOCK + 20, 0))
}
// Of the screen, or of a printer, of which there is none.
//= i32 CreateDCA(ptr, ptr, ptr, ptr)
//= i32 CreateDCW(ptr, ptr, ptr, ptr) = x_CreateDCA
//= i32 CreateICA(ptr, ptr, ptr, ptr) = x_CreateDCA
//= i32 CreateICW(ptr, ptr, ptr, ptr) = x_CreateDCA
#[no_mangle]
pub extern "C" fn x_CreateDCA(_driver: u32, _device: u32, _port: u32, _mode: u32) -> u32 {
    SCREEN_DC
}
//= i32 DeleteDC(i32)
#[no_mangle]
pub extern "C" fn x_DeleteDC(handle: u32) -> i32 {
    gdi().saved.remove(&handle);
    gdi().dcs.remove(&handle);
    1
}
//= i32 GetDC(i32)
//= i32 GetDCEx(i32, i32, i32) = x_GetDCEx
//= i32 GetWindowDC(i32) = x_GetDC
#[no_mangle]
pub extern "C" fn x_GetDC(window: u32) -> u32 {
    if window == 0 {
        SCREEN_DC
    } else {
        window
    }
}
#[no_mangle]
pub extern "C" fn x_GetDCEx(window: u32, _region: u32, _flags: u32) -> u32 {
    x_GetDC(window)
}
//= i32 ReleaseDC(i32, i32)
#[no_mangle]
pub extern "C" fn x_ReleaseDC(_window: u32, _dc: u32) -> i32 {
    flush(16.0);
    1
}
//= i32 WindowFromDC(i32)
#[no_mangle]
pub extern "C" fn x_WindowFromDC(handle: u32) -> u32 {
    dc(handle).map_or(0, |d| d.window)
}
//= i32 SaveDC(i32)
#[no_mangle]
pub extern "C" fn x_SaveDC(handle: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let stack = gdi().saved.entry(handle).or_default();
    stack.push(d.clone());
    stack.len() as i32
}
//= i32 RestoreDC(i32, i32)
#[no_mangle]
pub extern "C" fn x_RestoreDC(handle: u32, level: i32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let stack = gdi().saved.entry(handle).or_default();
    let at = if level < 0 { stack.len() as i32 + level } else { level - 1 };
    if at < 0 || at as usize >= stack.len() {
        return 0;
    }
    stack.truncate(at as usize + 1);
    if let Some(old) = stack.pop() {
        *d = old;
    }
    1
}

// ---- Objects ------------------------------------------------------------------

//= i32 SelectObject(i32, i32)
#[no_mangle]
pub extern "C" fn x_SelectObject(handle: u32, object: u32) -> u32 {
    let Some(d) = dc(handle) else { return 0 };
    match gdi().objects.get(&object) {
        Some(Object::Pen(p)) => {
            d.pen_color = p.color;
            std::mem::replace(&mut d.pen, object)
        }
        Some(Object::Brush(b)) => {
            d.brush_color = b.color;
            std::mem::replace(&mut d.brush, object)
        }
        Some(Object::Font(_)) => std::mem::replace(&mut d.font, object),
        Some(Object::Bitmap(_)) if d.window == 0 => std::mem::replace(&mut d.bitmap, object),
        Some(Object::Region(r)) => {
            let kind = region::kind(r);
            d.clip = Some(r.clone());
            kind as u32
        }
        _ => 0,
    }
}
//= i32 DeleteObject(i32)
#[no_mangle]
pub extern "C" fn x_DeleteObject(object: u32) -> i32 {
    delete(object)
}
//= i32 UnrealizeObject(i32) => 1
//= i32 GetStockObject(i32)
#[no_mangle]
pub extern "C" fn x_GetStockObject(what: u32) -> u32 {
    STOCK + what.min(19)
}
/// `OBJ_*`.
fn type_of(handle: u32) -> u32 {
    if let Some(d) = gdi().dcs.get(&handle) {
        return if d.window != 0 { 3 } else { 10 };
    }
    match gdi().objects.get(&handle) {
        Some(Object::Pen(_)) => 1,
        Some(Object::Brush(_)) => 2,
        Some(Object::Palette(_)) => 5,
        Some(Object::Font(_)) => 6,
        Some(Object::Bitmap(_)) => 7,
        Some(Object::Region(_)) => 8,
        _ => 0,
    }
}
//= i32 GetObjectType(i32)
#[no_mangle]
pub extern "C" fn x_GetObjectType(handle: u32) -> u32 {
    type_of(handle)
}
//= i32 GetCurrentObject(i32, i32)
#[no_mangle]
pub extern "C" fn x_GetCurrentObject(handle: u32, what: u32) -> u32 {
    let Some(d) = dc(handle) else { return 0 };
    match what {
        1 => d.pen,
        2 => d.brush,
        5 => d.palette,
        6 => d.font,
        7 => d.bitmap,
        _ => 0,
    }
}

fn object(handle: u32, size: u32, to: u32, wide: bool) -> i32 {
    let mut out = Vec::new();
    let word = |out: &mut Vec<u8>, v: u32| out.extend_from_slice(&v.to_le_bytes());
    match gdi().objects.get(&handle) {
        Some(Object::Bitmap(b)) => {
            let s = &b.surface;
            let stride = if b.section.is_some() { row_bytes(s.width, s.bpp) } else { (s.width * s.bpp as i32 + 15) / 16 * 2 };
            // The address of the bits is the lowest one.
            let low = if b.section == Some(true) { s.top.wrapping_add((s.stride * (s.height - 1)) as u32) } else { s.top };
            for v in [0, s.width as u32, s.height as u32, stride as u32, 1 | s.bpp << 16, if b.section.is_some() { low } else { 0 }] {
                word(&mut out, v);
            }
            if b.section.is_some() {
                // `DIBSECTION`: the header, the masks and no mapping.
                let height = if b.section == Some(true) { s.height } else { -s.height };
                let compression = if s.bpp == 16 || s.masks != [0xff_0000, 0xff00, 0xff] { 3 } else { 0 };
                for v in [40, s.width as u32, height as u32, 1 | s.bpp << 16, compression, (row_bytes(s.width, s.bpp) * s.height) as u32, 0, 0, s.colors.len() as u32, 0] {
                    word(&mut out, v);
                }
                for v in [s.masks[0], s.masks[1], s.masks[2], 0, 0] {
                    word(&mut out, v);
                }
            }
        }
        Some(Object::Pen(p)) => {
            for v in [p.style, p.width as u32, 0, swap(p.color)] {
                word(&mut out, v);
            }
        }
        Some(Object::Brush(b)) => {
            for v in [b.style, swap(b.color), b.hatch] {
                word(&mut out, v);
            }
        }
        Some(Object::Font(f)) => {
            for v in [f.height, f.width, f.escapement, f.escapement, f.weight] {
                word(&mut out, v as u32);
            }
            out.extend([f.italic as u8, f.underline as u8, f.strike as u8, f.charset, 0, 0, f.quality, f.pitch]);
            for i in 0..32 {
                let c = f.face.chars().nth(i).filter(|_| i < 31).map_or(0, |c| c as u32);
                if wide {
                    out.extend((c as u16).to_le_bytes());
                } else {
                    out.push(c as u8);
                }
            }
        }
        Some(Object::Palette(p)) => out.extend((p.len() as u16).to_le_bytes()),
        _ => return 0,
    }
    if to == 0 {
        return out.len() as i32;
    }
    let n = out.len().min(size as usize);
    bytes(to, n as u32).copy_from_slice(&out[..n]);
    n as i32
}
//= i32 GetObjectA(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetObjectA(handle: u32, size: u32, to: u32) -> i32 {
    object(handle, size, to, false)
}
//= i32 GetObjectW(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetObjectW(handle: u32, size: u32, to: u32) -> i32 {
    object(handle, size, to, true)
}

//= i32 CreatePen(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_CreatePen(style: u32, width: i32, color: u32) -> u32 {
    gdi().add(Object::Pen(Pen { style, width, color: swap(color) }))
}
//= i32 CreatePenIndirect(ptr)
#[no_mangle]
pub extern "C" fn x_CreatePenIndirect(at: u32) -> u32 {
    x_CreatePen(read(at), read(at + 4), read(at + 12))
}
//= i32 ExtCreatePen(i32, i32, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_ExtCreatePen(style: u32, width: i32, brush: u32, _count: u32, _dashes: u32) -> u32 {
    x_CreatePen(style & 15, width.max(1), read(brush + 4))
}
fn add_brush(style: u32, color: u32, hatch: u32, pattern: Option<Surface>) -> u32 {
    gdi().add(Object::Brush(Brush { style, color, hatch, pattern }))
}
//= i32 CreateSolidBrush(i32)
#[no_mangle]
pub extern "C" fn x_CreateSolidBrush(color: u32) -> u32 {
    add_brush(0, swap(color), 0, None)
}
//= i32 CreateHatchBrush(i32, i32)
#[no_mangle]
pub extern "C" fn x_CreateHatchBrush(hatch: u32, color: u32) -> u32 {
    add_brush(2, swap(color), hatch, None)
}
/// A brush of the pixels of a bitmap, which it keeps a copy of.
fn pattern_brush(source: &Surface) -> u32 {
    let copy = new_bitmap(source.width, source.height, 32);
    let to = gdi().bitmap(copy).map(|b| b.surface.clone()).unwrap_or_else(empty);
    for y in 0..source.height {
        for x in 0..source.width {
            to.set(x, y, source.get(x, y));
        }
    }
    add_brush(3, 0, 0, Some(to))
}
//= i32 CreatePatternBrush(i32)
#[no_mangle]
pub extern "C" fn x_CreatePatternBrush(bitmap: u32) -> u32 {
    match gdi().bitmap(bitmap).map(|b| b.surface.clone()) {
        Some(s) => pattern_brush(&s),
        None => 0,
    }
}
//= i32 CreateDIBPatternBrushPt(ptr, i32)
#[no_mangle]
pub extern "C" fn x_CreateDIBPatternBrushPt(info: u32, usage: u32) -> u32 {
    blit::from_info(info, 0, usage, 0).map_or(0, |d| pattern_brush(&d.surface))
}
//= i32 CreateBrushIndirect(ptr)
#[no_mangle]
pub extern "C" fn x_CreateBrushIndirect(at: u32) -> u32 {
    let (style, color, hatch) = (read::<u32>(at), read::<u32>(at + 4), read::<u32>(at + 8));
    match style {
        1 => add_brush(1, 0, 0, None),
        2 => x_CreateHatchBrush(hatch, color),
        3 => x_CreatePatternBrush(hatch),
        _ => x_CreateSolidBrush(color),
    }
}
//= i32 SetDCPenColor(i32, i32)
#[no_mangle]
pub extern "C" fn x_SetDCPenColor(handle: u32, color: u32) -> u32 {
    dc(handle).map_or(u32::MAX, |d| swap(std::mem::replace(&mut d.pen_color, swap(color))))
}
//= i32 SetDCBrushColor(i32, i32)
#[no_mangle]
pub extern "C" fn x_SetDCBrushColor(handle: u32, color: u32) -> u32 {
    dc(handle).map_or(u32::MAX, |d| swap(std::mem::replace(&mut d.brush_color, swap(color))))
}

// ---- Palettes -----------------------------------------------------------------

//= i32 CreatePalette(ptr)
#[no_mangle]
pub extern "C" fn x_CreatePalette(at: u32) -> u32 {
    let n = read::<u16>(at + 2) as u32;
    gdi().add(Object::Palette((0..n).map(|i| read(at + 4 + 4 * i)).collect()))
}
//= i32 CreateHalftonePalette(i32)
#[no_mangle]
pub extern "C" fn x_CreateHalftonePalette(_dc: u32) -> u32 {
    gdi().add(Object::Palette(default_colors(8).iter().map(|&c| swap(c)).collect()))
}
//= i32 SelectPalette(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SelectPalette(handle: u32, palette: u32, _background: i32) -> u32 {
    dc(handle).map_or(0, |d| std::mem::replace(&mut d.palette, palette))
}
//= i32 RealizePalette(i32) => 0
//= i32 ResizePalette(i32, i32)
#[no_mangle]
pub extern "C" fn x_ResizePalette(palette: u32, count: u32) -> i32 {
    let Some(Object::Palette(p)) = gdi().objects.get_mut(&palette) else { return 0 };
    p.resize(count.min(1024) as usize, 0);
    1
}
fn entries(palette: u32, first: u32, count: u32, at: u32, write_them: bool) -> u32 {
    let Some(Object::Palette(p)) = gdi().objects.get_mut(&palette) else { return 0 };
    if at == 0 {
        return p.len() as u32;
    }
    let n = count.min((p.len() as u32).saturating_sub(first));
    for i in 0..n {
        if write_them {
            p[(first + i) as usize] = read(at + 4 * i);
        } else {
            write(at + 4 * i, p[(first + i) as usize]);
        }
    }
    n
}
//= i32 GetPaletteEntries(i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetPaletteEntries(palette: u32, first: u32, count: u32, to: u32) -> u32 {
    entries(palette, first, count, to, false)
}
//= i32 SetPaletteEntries(i32, i32, i32, ptr)
//= i32 AnimatePalette(i32, i32, i32, ptr) = x_SetPaletteEntries
#[no_mangle]
pub extern "C" fn x_SetPaletteEntries(palette: u32, first: u32, count: u32, from: u32) -> u32 {
    entries(palette, first, count, from, true)
}
//= i32 GetSystemPaletteEntries(i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetSystemPaletteEntries(_dc: u32, first: u32, count: u32, to: u32) -> u32 {
    let colors = default_colors(8);
    let n = count.min(256u32.saturating_sub(first));
    for i in 0..n {
        put(if to == 0 { 0 } else { to + 4 * i }, swap(colors[(first + i) as usize]));
    }
    if to == 0 {
        256
    } else {
        n
    }
}
//= i32 GetNearestPaletteIndex(i32, i32)
#[no_mangle]
pub extern "C" fn x_GetNearestPaletteIndex(palette: u32, color: u32) -> u32 {
    let Some(Object::Palette(p)) = gdi().objects.get(&palette) else { return u32::MAX };
    (0..p.len()).min_by_key(|&i| surface::distance(p[i], color)).unwrap_or(0) as u32
}
//= i32 GetNearestColor(i32, i32)
#[no_mangle]
pub extern "C" fn x_GetNearestColor(_dc: u32, color: u32) -> u32 {
    color & 0xff_ffff
}

// ---- The attributes of a context ----------------------------------------------

macro_rules! color {
    ($set:ident, $get:ident, $field:ident) => {
        #[no_mangle]
        pub extern "C" fn $set(handle: u32, color: u32) -> u32 {
            let palette = dc(handle).map_or(0, |d| d.palette);
            let color = resolve(palette, color);
            dc(handle).map_or(u32::MAX, |d| swap(std::mem::replace(&mut d.$field, color)))
        }
        #[no_mangle]
        pub extern "C" fn $get(handle: u32) -> u32 {
            dc(handle).map_or(u32::MAX, |d| swap(d.$field))
        }
    };
}
//= i32 SetTextColor(i32, i32)
//= i32 GetTextColor(i32)
color!(x_SetTextColor, x_GetTextColor, text_color);
//= i32 SetBkColor(i32, i32)
//= i32 GetBkColor(i32)
color!(x_SetBkColor, x_GetBkColor, back_color);

/// A `COLORREF`, which may name an entry of a palette, as `0x00RRGGBB`.
pub fn resolve(palette: u32, color: u32) -> u32 {
    if color >> 24 == 1 {
        if let Some(Object::Palette(p)) = gdi().objects.get(&palette) {
            return swap(p.get(color as u16 as usize).copied().unwrap_or(0) & 0xff_ffff);
        }
    }
    swap(color)
}

macro_rules! value {
    ($set:ident, $get:ident, $value:ident, $new:expr, $old:expr) => {
        #[no_mangle]
        pub extern "C" fn $set(handle: u32, $value: i32) -> i32 {
            dc(handle).map_or(0, |d| {
                let old = $old(d);
                $new(d, $value);
                old
            })
        }
        #[no_mangle]
        pub extern "C" fn $get(handle: u32) -> i32 {
            dc(handle).map_or(0, |d| $old(d))
        }
    };
}
//= i32 SetBkMode(i32, i32)
//= i32 GetBkMode(i32)
value!(x_SetBkMode, x_GetBkMode, v, |d: &mut Dc, v| d.opaque = v != 1, |d: &mut Dc| 1 + d.opaque as i32);
//= i32 SetROP2(i32, i32)
//= i32 GetROP2(i32)
value!(x_SetROP2, x_GetROP2, v, |d: &mut Dc, v: i32| d.rop2 = v as u32, |d: &mut Dc| d.rop2 as i32);
//= i32 SetPolyFillMode(i32, i32)
//= i32 GetPolyFillMode(i32)
value!(x_SetPolyFillMode, x_GetPolyFillMode, v, |d: &mut Dc, v| d.winding = v == 2, |d: &mut Dc| 1 + d.winding as i32);
//= i32 SetStretchBltMode(i32, i32)
//= i32 GetStretchBltMode(i32)
value!(x_SetStretchBltMode, x_GetStretchBltMode, v, |d: &mut Dc, v| d.stretch = v, |d: &mut Dc| d.stretch);
//= i32 SetTextAlign(i32, i32)
//= i32 GetTextAlign(i32)
value!(x_SetTextAlign, x_GetTextAlign, v, |d: &mut Dc, v: i32| d.align = v as u32, |d: &mut Dc| d.align as i32);
//= i32 SetTextCharacterExtra(i32, i32)
//= i32 GetTextCharacterExtra(i32)
value!(x_SetTextCharacterExtra, x_GetTextCharacterExtra, v, |d: &mut Dc, v| d.extra = v, |d: &mut Dc| d.extra);
//= i32 SetArcDirection(i32, i32)
//= i32 GetArcDirection(i32)
value!(x_SetArcDirection, x_GetArcDirection, v, |d: &mut Dc, v| d.clockwise = v == 2, |d: &mut Dc| 1 + d.clockwise as i32);
//= i32 SetLayout(i32, i32)
//= i32 GetLayout(i32)
value!(x_SetLayout, x_GetLayout, v, |d: &mut Dc, v: i32| d.layout = v as u32, |d: &mut Dc| d.layout as i32);
//= i32 SetGraphicsMode(i32, i32)
//= i32 GetGraphicsMode(i32)
value!(x_SetGraphicsMode, x_GetGraphicsMode, v, |d: &mut Dc, v| d.advanced = v == 2, |d: &mut Dc| 1 + d.advanced as i32);
//= i32 SetMapperFlags(i32, i32) => 0
//= i32 SetICMMode(i32, i32) => 1
//= i32 SetColorAdjustment(i32, ptr) => 1
//= i32 GdiSetBatchLimit(i32) => 20
//= i32 GdiFlush()
#[no_mangle]
pub extern "C" fn x_GdiFlush() -> i32 {
    flush(0.0);
    1
}
//= i32 SetTextJustification(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SetTextJustification(handle: u32, extra: i32, breaks: i32) -> i32 {
    dc(handle).map_or(0, |d| {
        d.justify = (extra, breaks);
        1
    })
}
//= i32 SetMiterLimit(i32, float, ptr)
#[no_mangle]
pub extern "C" fn x_SetMiterLimit(handle: u32, limit: f32, old: u32) -> i32 {
    dc(handle).map_or(0, |d| {
        put(old, d.miter);
        d.miter = limit;
        1
    })
}

fn pair(at: u32, v: (i32, i32)) {
    if at != 0 {
        write(at, v.0);
        write(at + 4, v.1);
    }
}

//= i32 SetBrushOrgEx(i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_SetBrushOrgEx(handle: u32, x: i32, y: i32, old: u32) -> i32 {
    dc(handle).map_or(0, |d| {
        pair(old, d.brush_org);
        d.brush_org = (x, y);
        1
    })
}
//= i32 SetMapMode(i32, i32)
#[no_mangle]
pub extern "C" fn x_SetMapMode(handle: u32, mode: i32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let old = std::mem::replace(&mut d.mode, mode);
    // Window units for so many pixels, at 96 to the inch; y goes up.
    let (window, view) = match mode {
        2 => (254, 96),
        3 => (2540, 96),
        4 => (100, 96),
        5 => (1000, 96),
        6 => (1440, 96),
        _ => (1, 1),
    };
    if mode != 8 {
        d.window_ext = (window, window);
        d.view_ext = (view, if (2..=6).contains(&mode) { -view } else { view });
    }
    old
}
//= i32 GetMapMode(i32)
#[no_mangle]
pub extern "C" fn x_GetMapMode(handle: u32) -> i32 {
    dc(handle).map_or(0, |d| d.mode)
}

macro_rules! mapping {
    ($set:ident, $offset:ident, $scale:ident, $get:ident, $field:ident) => {
        #[no_mangle]
        pub extern "C" fn $set(handle: u32, x: i32, y: i32, old: u32) -> i32 {
            dc(handle).map_or(0, |d| {
                pair(old, d.$field);
                d.$field = (x, y);
                1
            })
        }
        #[no_mangle]
        pub extern "C" fn $offset(handle: u32, x: i32, y: i32, old: u32) -> i32 {
            dc(handle).map_or(0, |d| {
                pair(old, d.$field);
                d.$field = (d.$field.0 + x, d.$field.1 + y);
                1
            })
        }
        #[no_mangle]
        pub extern "C" fn $scale(handle: u32, a: i32, b: i32, c: i32, e: i32, old: u32) -> i32 {
            dc(handle).map_or(0, |d| {
                pair(old, d.$field);
                d.$field = (d.$field.0 * a / b.max(1), d.$field.1 * c / e.max(1));
                1
            })
        }
        #[no_mangle]
        pub extern "C" fn $get(handle: u32, to: u32) -> i32 {
            dc(handle).map_or(0, |d| {
                pair(to, d.$field);
                1
            })
        }
    };
}
//= i32 SetWindowOrgEx(i32, i32, i32, ptr)
//= i32 OffsetWindowOrgEx(i32, i32, i32, ptr)
//= i32 ScaleWindowOrgEx(i32, i32, i32, i32, i32, ptr)
//= i32 GetWindowOrgEx(i32, ptr)
mapping!(x_SetWindowOrgEx, x_OffsetWindowOrgEx, x_ScaleWindowOrgEx, x_GetWindowOrgEx, window_org);
//= i32 SetViewportOrgEx(i32, i32, i32, ptr)
//= i32 OffsetViewportOrgEx(i32, i32, i32, ptr)
//= i32 ScaleViewportOrgEx(i32, i32, i32, i32, i32, ptr)
//= i32 GetViewportOrgEx(i32, ptr)
mapping!(x_SetViewportOrgEx, x_OffsetViewportOrgEx, x_ScaleViewportOrgEx, x_GetViewportOrgEx, view_org);
//= i32 SetWindowExtEx(i32, i32, i32, ptr)
//= i32 OffsetWindowExtEx(i32, i32, i32, ptr)
//= i32 ScaleWindowExtEx(i32, i32, i32, i32, i32, ptr)
//= i32 GetWindowExtEx(i32, ptr)
mapping!(x_SetWindowExtEx, x_OffsetWindowExtEx, x_ScaleWindowExtEx, x_GetWindowExtEx, window_ext);
//= i32 SetViewportExtEx(i32, i32, i32, ptr)
//= i32 OffsetViewportExtEx(i32, i32, i32, ptr)
//= i32 ScaleViewportExtEx(i32, i32, i32, i32, i32, ptr)
//= i32 GetViewportExtEx(i32, ptr)
mapping!(x_SetViewportExtEx, x_OffsetViewportExtEx, x_ScaleViewportExtEx, x_GetViewportExtEx, view_ext);

/// First `a`, then `b`.
pub fn then(a: [f32; 6], b: [f32; 6]) -> [f32; 6] {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}
fn matrix(at: u32) -> [f32; 6] {
    std::array::from_fn(|i| read(at + 4 * i as u32))
}
//= i32 SetWorldTransform(i32, ptr)
#[no_mangle]
pub extern "C" fn x_SetWorldTransform(handle: u32, at: u32) -> i32 {
    dc(handle).map_or(0, |d| {
        d.world = matrix(at);
        1
    })
}
//= i32 GetWorldTransform(i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetWorldTransform(handle: u32, to: u32) -> i32 {
    dc(handle).map_or(0, |d| {
        d.world.iter().enumerate().for_each(|(i, v)| write(to + 4 * i as u32, *v));
        1
    })
}
//= i32 ModifyWorldTransform(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_ModifyWorldTransform(handle: u32, at: u32, how: u32) -> i32 {
    dc(handle).map_or(0, |d| {
        d.world = match how {
            1 => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            2 => then(matrix(at), d.world),
            3 => then(d.world, matrix(at)),
            _ => matrix(at),
        };
        1
    })
}
//= i32 LPtoDP(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_LPtoDP(handle: u32, at: u32, count: u32) -> i32 {
    dc(handle).map_or(0, |d| {
        for i in 0..count {
            pair(at + 8 * i, d.point(read(at + 8 * i), read(at + 8 * i + 4)));
        }
        1
    })
}
//= i32 DPtoLP(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_DPtoLP(handle: u32, at: u32, count: u32) -> i32 {
    dc(handle).map_or(0, |d| {
        for i in 0..count {
            let p = d.unmap(read::<i32>(at + 8 * i) as f32, read::<i32>(at + 8 * i + 4) as f32);
            pair(at + 8 * i, (p.0.round() as i32, p.1.round() as i32));
        }
        1
    })
}

//= i32 GetDeviceCaps(i32, i32)
#[no_mangle]
pub extern "C" fn x_GetDeviceCaps(handle: u32, what: u32) -> i32 {
    let (width, height) = user::SCREEN;
    let size = gdi().dcs.get(&handle).filter(|d| d.window == 0).map(target);
    match what {
        0 => 0x4000,
        2 => 1,
        4 => width * 254 / 960,
        6 => height * 254 / 960,
        8 => width,
        10 => height,
        12 => size.map_or(32, |s| s.bpp.max(1) as i32),
        14 => 1,
        24 => -1,
        // Curves, lines, polygons and text.
        28 => 0x1ff,
        30 => 0xfe,
        32 => 0xff,
        34 => 0x7807,
        // Blits, stretched ones, DIBs, palettes and fills.
        38 => 0x7e99,
        40 | 42 => 36,
        44 => 51,
        88 | 90 => 96,
        110 => 0,
        111 => 0,
        112 => width,
        113 => height,
        116 => 60,
        117 => height,
        118 => width,
        121 => 0,
        _ => 0,
    }
}

// ---- Clipping and regions ------------------------------------------------------

/// The parts of the surface that a context may draw on.
pub fn clip_of(d: &Dc, s: &Surface) -> Region {
    let all = region::rect([0, 0, s.width, s.height]);
    match &d.clip {
        Some(c) => region::combine(&all, c, region::AND),
        None => all,
    }
}

fn corners(d: &Dc, l: i32, t: i32, r: i32, b: i32) -> Rect {
    let (p, q) = (d.point(l, t), d.point(r, b));
    [p.0.min(q.0), p.1.min(q.1), p.0.max(q.0), p.1.max(q.1)]
}

fn narrow(handle: u32, what: Region, how: i32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let now = clip_of(d, &target(d));
    let new = region::combine(&now, &what, how);
    let kind = region::kind(&new);
    d.clip = Some(new);
    kind
}
//= i32 IntersectClipRect(i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IntersectClipRect(handle: u32, l: i32, t: i32, r: i32, b: i32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let area = region::rect(corners(d, l, t, r, b));
    narrow(handle, area, region::AND)
}
//= i32 ExcludeClipRect(i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_ExcludeClipRect(handle: u32, l: i32, t: i32, r: i32, b: i32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let area = region::rect(corners(d, l, t, r, b));
    narrow(handle, area, region::DIFF)
}
//= i32 OffsetClipRgn(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_OffsetClipRgn(handle: u32, x: i32, y: i32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let Some(c) = d.clip.as_mut() else { return 2 };
    c.iter_mut().for_each(|r| *r = [r[0] + x, r[1] + y, r[2] + x, r[3] + y]);
    region::kind(c)
}
// A region given to a context is in the device's units.
//= i32 SelectClipRgn(i32, i32)
#[no_mangle]
pub extern "C" fn x_SelectClipRgn(handle: u32, source: u32) -> i32 {
    x_ExtSelectClipRgn(handle, source, 5)
}
//= i32 ExtSelectClipRgn(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_ExtSelectClipRgn(handle: u32, source: u32, how: i32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let Some(r) = gdi().region(source).cloned() else {
        d.clip = None;
        return 2;
    };
    if how == 5 {
        let kind = region::kind(&r);
        d.clip = Some(r);
        kind
    } else {
        narrow(handle, r, how)
    }
}
//= i32 GetClipRgn(i32, i32)
#[no_mangle]
pub extern "C" fn x_GetClipRgn(handle: u32, to: u32) -> i32 {
    let Some(clip) = dc(handle).and_then(|d| d.clip.clone()) else { return 0 };
    match gdi().objects.get_mut(&to) {
        Some(Object::Region(r)) => {
            *r = clip;
            1
        }
        _ => -1,
    }
}
//= i32 GetClipBox(i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetClipBox(handle: u32, to: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let clip = clip_of(d, &target(d));
    let b = region::bounds(&clip);
    let (p, q) = (d.unmap(b[0] as f32, b[1] as f32), d.unmap(b[2] as f32, b[3] as f32));
    paint::put_rect(to, [p.0.min(q.0) as i32, p.1.min(q.1) as i32, p.0.max(q.0) as i32, p.1.max(q.1) as i32]);
    region::kind(&clip)
}
//= i32 PtVisible(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_PtVisible(handle: u32, x: i32, y: i32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let p = d.point(x, y);
    clip_of(d, &target(d)).iter().any(|r| p.0 >= r[0] && p.0 < r[2] && p.1 >= r[1] && p.1 < r[3]) as i32
}
//= i32 RectVisible(i32, ptr)
#[no_mangle]
pub extern "C" fn x_RectVisible(handle: u32, at: u32) -> i32 {
    let Some(d) = dc(handle) else { return 0 };
    let area = region::rect(corners(d, read(at), read(at + 4), read(at + 8), read(at + 12)));
    !region::combine(&clip_of(d, &target(d)), &area, region::AND).is_empty() as i32
}

pub fn add_region(r: Region) -> u32 {
    gdi().add(Object::Region(r))
}
//= i32 CreateRectRgn(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_CreateRectRgn(l: i32, t: i32, r: i32, b: i32) -> u32 {
    add_region(region::rect([l, t, r, b]))
}
//= i32 CreateRectRgnIndirect(ptr)
#[no_mangle]
pub extern "C" fn x_CreateRectRgnIndirect(at: u32) -> u32 {
    x_CreateRectRgn(read(at), read(at + 4), read(at + 8), read(at + 12))
}
//= i32 CreateEllipticRgn(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_CreateEllipticRgn(l: i32, t: i32, r: i32, b: i32) -> u32 {
    let points = draw::ellipse_points(l as f32, t as f32, r as f32, b as f32);
    add_region(region::from_spans(&draw::spans_of(&[points], true)))
}
//= i32 CreateEllipticRgnIndirect(ptr)
#[no_mangle]
pub extern "C" fn x_CreateEllipticRgnIndirect(at: u32) -> u32 {
    x_CreateEllipticRgn(read(at), read(at + 4), read(at + 8), read(at + 12))
}
//= i32 CreateRoundRectRgn(i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_CreateRoundRectRgn(l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> u32 {
    let points = draw::round_points(l as f32, t as f32, r as f32, b as f32, w as f32, h as f32);
    add_region(region::from_spans(&draw::spans_of(&[points], true)))
}
fn figures(points: u32, counts: u32, figures: u32) -> Vec<Vec<(f32, f32)>> {
    let mut at = points;
    (0..figures)
        .map(|i| {
            (0..read::<u32>(counts + 4 * i))
                .map(|_| {
                    let p = (read::<i32>(at) as f32, read::<i32>(at + 4) as f32);
                    at += 8;
                    p
                })
                .collect()
        })
        .collect()
}
//= i32 CreatePolygonRgn(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_CreatePolygonRgn(points: u32, count: u32, mode: u32) -> u32 {
    let mut n = count;
    let all = figures(points, &mut n as *mut u32 as u32, 1);
    add_region(region::from_spans(&draw::spans_of(&all, mode == 2)))
}
//= i32 CreatePolyPolygonRgn(ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_CreatePolyPolygonRgn(points: u32, counts: u32, count: u32, mode: u32) -> u32 {
    add_region(region::from_spans(&draw::spans_of(&figures(points, counts, count), mode == 2)))
}
//= i32 SetRectRgn(i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SetRectRgn(handle: u32, l: i32, t: i32, r: i32, b: i32) -> i32 {
    let Some(Object::Region(it)) = gdi().objects.get_mut(&handle) else { return 0 };
    *it = region::rect([l, t, r, b]);
    1
}
//= i32 CombineRgn(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_CombineRgn(to: u32, a: u32, b: u32, how: i32) -> i32 {
    let Some(a) = gdi().region(a).cloned() else { return 0 };
    let new = if how == 5 {
        a
    } else {
        let Some(b) = gdi().region(b) else { return 0 };
        region::combine(&a, b, how)
    };
    let kind = region::kind(&new);
    let Some(Object::Region(it)) = gdi().objects.get_mut(&to) else { return 0 };
    *it = new;
    kind
}
//= i32 OffsetRgn(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_OffsetRgn(handle: u32, x: i32, y: i32) -> i32 {
    let Some(Object::Region(it)) = gdi().objects.get_mut(&handle) else { return 0 };
    it.iter_mut().for_each(|r| *r = [r[0] + x, r[1] + y, r[2] + x, r[3] + y]);
    region::kind(it)
}
//= i32 GetRgnBox(i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetRgnBox(handle: u32, to: u32) -> i32 {
    let Some(it) = gdi().region(handle) else { return 0 };
    paint::put_rect(to, region::bounds(it));
    region::kind(it)
}
//= i32 EqualRgn(i32, i32)
#[no_mangle]
pub extern "C" fn x_EqualRgn(a: u32, b: u32) -> i32 {
    (gdi().region(a).is_some() && gdi().region(a) == gdi().region(b)) as i32
}
//= i32 PtInRegion(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_PtInRegion(handle: u32, x: i32, y: i32) -> i32 {
    gdi().region(handle).is_some_and(|r| r.iter().any(|r| x >= r[0] && x < r[2] && y >= r[1] && y < r[3])) as i32
}
//= i32 RectInRegion(i32, ptr)
#[no_mangle]
pub extern "C" fn x_RectInRegion(handle: u32, at: u32) -> i32 {
    let area = region::rect([read(at), read(at + 4), read(at + 8), read(at + 12)]);
    gdi().region(handle).is_some_and(|r| !region::combine(r, &area, region::AND).is_empty()) as i32
}
//= i32 GetRegionData(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetRegionData(handle: u32, size: u32, to: u32) -> u32 {
    let Some(it) = gdi().region(handle) else { return 0 };
    let needed = 32 + 16 * it.len() as u32;
    if to == 0 {
        return needed;
    }
    if size < needed {
        return 0;
    }
    for (i, v) in [32, 1, it.len() as u32, 16 * it.len() as u32].iter().enumerate() {
        write(to + 4 * i as u32, *v);
    }
    paint::put_rect(to + 16, region::bounds(it));
    it.iter().enumerate().for_each(|(i, r)| paint::put_rect(to + 32 + 16 * i as u32, *r));
    needed
}
//= i32 ExtCreateRegion(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_ExtCreateRegion(transform: u32, _size: u32, data: u32) -> u32 {
    let n = read::<u32>(data + 8);
    let mut all = Region::new();
    for i in 0..n {
        let at = data + 32 + 16 * i;
        let mut r = [read::<i32>(at), read(at + 4), read(at + 8), read(at + 12)];
        if transform != 0 {
            let m = matrix(transform);
            let map = |x: i32, y: i32| (m[0] * x as f32 + m[2] * y as f32 + m[4], m[1] * x as f32 + m[3] * y as f32 + m[5]);
            let (p, q) = (map(r[0], r[1]), map(r[2], r[3]));
            r = [p.0 as i32, p.1 as i32, q.0 as i32, q.1 as i32];
        }
        all.push(r);
    }
    add_region(region::combine(&all, &[], region::OR))
}
