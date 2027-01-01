//! DirectDraw 1 to 7, as `lift-winapi/src/macos/win32/ddraw.m` has it for
//! macOS. Surfaces are memory of the program, drawn and copied by the
//! processor. What becomes of the primary surface is drawn into the picture of
//! the program's window when that is next shown.
//!
//! Direct3D 1 to 7 draws on these surfaces in `d3dim.rs`.

use crate::core::{self, global, *};
use crate::{gdi, host, user};
use std::collections::BTreeMap;

const OK: u32 = 0;
const NOINTERFACE: u32 = 0x8000_4002;
const UNSUPPORTED: u32 = 0x8000_4001;
const INVALID: u32 = 0x8007_0057;
const NOMEMORY: u32 = 0x8007_000e;
const ALREADY: u32 = 0x8876_0005;
const INVALIDMODE: u32 = 0x8876_0078;
const NOCOLORKEY: u32 = 0x8876_00d7;
const NOCLIPLIST: u32 = 0x8876_00cd;
const NOTFOUND: u32 = 0x8876_00ff;
const INBLANK: u32 = 0x8876_0219;
const NOCLIPPER: u32 = 0x8876_0238;
const MOREDATA: u32 = 0x8876_0234;
const TOOSMALL: u32 = 0x8876_0236;
const NOPALETTE: u32 = 0x8876_023c;
const NOTOVERLAY: u32 = 0x8876_0244;
const NOTFLIPPABLE: u32 = 0x8876_0246;
const NOTLOCKED: u32 = 0x8876_0248;
const NODC: u32 = 0x8876_024a;
const DCTAKEN: u32 = 0x8876_026c;

// Capabilities of surfaces.
const BACKBUFFER: u32 = 0x4;
const COMPLEX: u32 = 0x8;
const FLIP: u32 = 0x10;
const FRONTBUFFER: u32 = 0x20;
const OFFSCREENPLAIN: u32 = 0x40;
const OVERLAY: u32 = 0x80;
const PRIMARY: u32 = 0x200;
const SYSTEMMEMORY: u32 = 0x800;
const VIDEOMEMORY: u32 = 0x4000;
const VISIBLE: u32 = 0x8000;
const ZBUFFER: u32 = 0x2_0000;
const LOCALVIDMEM: u32 = 0x1000_0000;
const MIPMAP: u32 = 0x40_0000;
// `DDSCAPS2`: a cube map, and which of its faces.
const CUBEMAP: u32 = 0x200;
const CUBE_FACES: u32 = 0xfc00;

const VIDEO_MEMORY: u32 = 256 << 20;

/// The sizes of `DDSURFACEDESC` and `DDSURFACEDESC2`.
const DESC1: u32 = 108;
const DESC2: u32 = 124;

/// `DDPIXELFORMAT`.
#[derive(Clone, Copy, Default)]
struct Format {
    size: u32,
    flags: u32,
    fourcc: u32,
    bits: u32,
    red: u32,
    green: u32,
    blue: u32,
    alpha: u32,
}

fn format_of(bits: u32) -> Format {
    let mut f = Format { size: 32, flags: 0x40, bits, ..Format::default() };
    match bits {
        8 => f.flags |= 0x20,
        15 => (f.bits, f.red, f.green, f.blue) = (16, 0x7c00, 0x3e0, 0x1f),
        16 => (f.red, f.green, f.blue) = (0xf800, 0x7e0, 0x1f),
        _ => (f.red, f.green, f.blue) = (0xff0000, 0xff00, 0xff),
    }
    f
}

const fn code(c: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*c)
}
const YUY2: u32 = code(b"YUY2");
const YVYU: u32 = code(b"YVYU");
const UYVY: u32 = code(b"UYVY");
const YV12: u32 = code(b"YV12");
const I420: u32 = code(b"I420");

impl Format {
    // DXTn.
    fn compressed(&self) -> bool {
        self.flags & 4 != 0 && self.fourcc & 0xff_ffff == 0x54_5844
    }
    fn planar(&self) -> bool {
        self.flags & 4 != 0 && (self.fourcc == YV12 || self.fourcc == I420)
    }
    fn packed(&self) -> bool {
        self.flags & 4 != 0 && (self.fourcc == YUY2 || self.fourcc == YVYU || self.fourcc == UYVY)
    }
    fn video(&self) -> bool {
        self.planar() || self.packed()
    }
    fn pitch(&self, width: u32) -> u32 {
        if self.planar() {
            return (width + 3) & !3;
        }
        if self.packed() {
            return (width * 2 + 3) & !3;
        }
        if self.compressed() {
            return width.div_ceil(4) * if self.fourcc >> 24 == b'1' as u32 { 8 } else { 16 };
        }
        (width * if self.bits != 0 { self.bits } else { 16 }).div_ceil(32) * 4
    }
    fn rows(&self, height: u32) -> u32 {
        if self.planar() {
            return height + height.div_ceil(2); // the brightness, then both colors
        }
        if self.compressed() {
            height.div_ceil(4)
        } else {
            height
        }
    }
    /// The bytes of a pixel, or 0 where pixels are not whole bytes of their own.
    fn bytes(&self) -> u32 {
        if (8..=32).contains(&self.bits) && !self.compressed() && !self.video() {
            self.bits.div_ceil(8)
        } else {
            0
        }
    }
    fn read(at: u32) -> Format {
        let w = |n: u32| read::<u32>(at + 4 * n);
        Format { size: w(0), flags: w(1), fourcc: w(2), bits: w(3), red: w(4), green: w(5), blue: w(6), alpha: w(7) }
    }
    fn write(&self, at: u32) {
        let all = [self.size, self.flags, self.fourcc, self.bits, self.red, self.green, self.blue, self.alpha];
        all.iter().enumerate().for_each(|(i, v)| write(at + 4 * i as u32, *v));
    }
}

#[derive(Clone, Copy, Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Rect {
    fn read(at: u32) -> Rect {
        Rect { left: read(at), top: read(at + 4), right: read(at + 8), bottom: read(at + 12) }
    }
    fn or(at: u32, otherwise: Rect) -> Rect {
        if at == 0 {
            otherwise
        } else {
            Rect::read(at)
        }
    }
    fn width(&self) -> i32 {
        self.right.saturating_sub(self.left)
    }
    fn height(&self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }
}

type Colors = Box<[u32; 256]>;

/// The pixels of a surface and what is needed to tell what they are. It is a
/// copy, so that two can be worked on at once.
#[derive(Clone)]
struct Image {
    bits: u32,
    pitch: u32,
    width: i32,
    height: i32,
    format: Format,
    /// `PALETTEENTRY`s, if it has a palette.
    colors: Option<Colors>,
}

impl Image {
    fn inside(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.width && y < self.height
    }
    fn at(&self, x: i32, y: i32) -> u32 {
        self.bits.wrapping_add((y as u32).wrapping_mul(self.pitch)).wrapping_add(x as u32 * self.format.bytes())
    }
    fn raw(&self, x: i32, y: i32) -> u32 {
        get_pixel(self.at(x, y), self.format.bytes())
    }
    fn set_raw(&self, x: i32, y: i32, v: u32) {
        put_pixel(self.at(x, y), self.format.bytes(), v)
    }
    fn byte(&self, offset: u32) -> u8 {
        read(self.bits + offset)
    }

    /// A pixel of any format as `0xRRGGBB`.
    fn color(&self, x: i32, y: i32) -> u32 {
        let f = &self.format;
        if f.packed() {
            let p = y as u32 * self.pitch + (x as u32 & !1) * 2;
            let odd = x & 1 != 0;
            let b = |n: u32| self.byte(p + n) as i32;
            return match f.fourcc {
                UYVY => from_yuv(b(if odd { 3 } else { 1 }), b(0), b(2)),
                YUY2 => from_yuv(b(if odd { 2 } else { 0 }), b(1), b(3)),
                _ => from_yuv(b(if odd { 2 } else { 0 }), b(3), b(1)),
            };
        }
        if f.planar() {
            let half = self.pitch / 2;
            let first = self.pitch * self.height as u32;
            let second = first + half * (self.height as u32).div_ceil(2);
            let at = (y as u32 / 2) * half + x as u32 / 2;
            let (a, b) = (self.byte(first + at) as i32, self.byte(second + at) as i32);
            let (u, v) = if f.fourcc == YV12 { (b, a) } else { (a, b) };
            return from_yuv(self.byte(y as u32 * self.pitch + x as u32) as i32, u, v);
        }
        if f.bytes() == 0 {
            return 0;
        }
        let v = self.raw(x, y);
        if f.bits == 8 {
            return entry_color(self.colors.as_ref(), v);
        }
        part_of(v, f.red) << 16 | part_of(v, f.green) << 8 | part_of(v, f.blue)
    }

    /// The bits for a color of `0xRRGGBB`, without alpha.
    fn made(&self, c: u32) -> u32 {
        let f = &self.format;
        into(c >> 16, f.red) | into(c >> 8 & 255, f.green) | into(c & 255, f.blue)
    }

    /// The alpha that a pixel has, from 0 to 1; 1 if it has none.
    fn alpha(&self, x: i32, y: i32) -> f32 {
        if !self.inside(x, y) {
            return 1.0;
        }
        let depth = self.format.bits;
        if depth > 0 && depth < 8 {
            let at = x as u32 * depth;
            let max = (1 << depth) - 1;
            let v = self.byte(y as u32 * self.pitch + at / 8) as u32 >> (8 - depth - at % 8) & max;
            return v as f32 / max as f32;
        }
        if depth == 8 && self.colors.is_none() {
            return self.byte(y as u32 * self.pitch + x as u32) as f32 / 255.0;
        }
        let mask = self.format.alpha;
        if self.format.bytes() == 0 || self.format.flags & 1 == 0 || mask == 0 {
            return 1.0;
        }
        let low = mask.trailing_zeros();
        ((self.raw(x, y) & mask) >> low) as f32 / (mask >> low) as f32
    }

    fn whole(&self) -> Rect {
        Rect { left: 0, top: 0, right: self.width, bottom: self.height }
    }
}

fn get_pixel(at: u32, size: u32) -> u32 {
    match size {
        1 => read::<u8>(at) as u32,
        2 => read::<u16>(at) as u32,
        3 => read::<u16>(at) as u32 | (read::<u8>(at + 2) as u32) << 16,
        _ => read::<u32>(at),
    }
}
fn put_pixel(at: u32, size: u32, v: u32) {
    match size {
        1 => write(at, v as u8),
        2 => write(at, v as u16),
        3 => bytes(at, 3).copy_from_slice(&v.to_le_bytes()[..3]),
        _ => write(at, v),
    }
}

fn part_of(v: u32, mask: u32) -> u32 {
    if mask == 0 {
        return 0;
    }
    let low = mask.trailing_zeros();
    (((v & mask) >> low) as u64 * 255 / (mask >> low) as u64) as u32
}
fn into(part: u32, mask: u32) -> u32 {
    if mask == 0 {
        return 0;
    }
    let low = mask.trailing_zeros();
    (((part as u64 * (mask >> low) as u64 + 127) / 255) as u32) << low
}

/// `0x00RRGGBB` of an entry of a palette, which has red lowest; gray without one.
fn entry_color(colors: Option<&Colors>, i: u32) -> u32 {
    let e = colors.map_or((i & 255) * 0x01_0101, |c| c[(i & 255) as usize]);
    (e & 255) << 16 | e & 0xff00 | e >> 16 & 255
}

fn convert(v: u32, from: &Image, to: &Image) -> u32 {
    let (a, b) = (&from.format, &to.format);
    if a.bits == b.bits && a.red == b.red && a.green == b.green {
        return v;
    }
    let (r, g, bl, al) = if a.bits == 8 {
        let c = entry_color(from.colors.as_ref(), v);
        (c >> 16, c >> 8 & 255, c & 255, 255)
    } else {
        let al = if a.flags & 1 != 0 { part_of(v, a.alpha) } else { 255 };
        (part_of(v, a.red), part_of(v, a.green), part_of(v, a.blue), al)
    };
    if b.bits == 8 {
        return v & 255;
    }
    into(r, b.red) | into(g, b.green) | into(bl, b.blue) | if b.flags & 1 != 0 { into(al, b.alpha) } else { 0 }
}

// Video has one brightness for each pixel and colors for two or four (BT.601).
fn from_yuv(y: i32, u: i32, v: i32) -> u32 {
    let clamped = |v: i32| v.clamp(0, 255) as u32;
    let (c, d, e) = (298 * (y - 16), u - 128, v - 128);
    clamped((c + 409 * e + 128) >> 8) << 16 | clamped((c - 100 * d - 208 * e + 128) >> 8) << 8 | clamped((c + 516 * d + 128) >> 8)
}

// ---- Objects -------------------------------------------------------------------

const DRAW1: usize = 0;
const DRAW2: usize = 1;
const DRAW4: usize = 2;
const DRAW7: usize = 3;
const SURFACE1: usize = 4;
const SURFACE2: usize = 5;
const SURFACE3: usize = 6;
const SURFACE4: usize = 7;
const SURFACE7: usize = 8;
const PALETTE_FACE: usize = 9;
const CLIPPER_FACE: usize = 10;
const COLORS_FACE: usize = 11;
const GAMMA_FACE: usize = 12;
const FACES: usize = 13;

macro_rules! surface_methods {
    () => {
        "QueryInterface AddRef Release AddAttachedSurface AddOverlayDirtyRect Blt BltBatch BltFast \
        DeleteAttachedSurface EnumAttachedSurfaces EnumOverlayZOrders Flip GetAttachedSurface GetBltStatus GetCaps GetClipper \
        GetColorKey GetDC GetFlipStatus GetOverlayPosition GetPalette GetPixelFormat GetSurfaceDesc Initialize IsLost Lock \
        ReleaseDC Restore SetClipper SetColorKey SetOverlayPosition SetPalette Unlock UpdateOverlay UpdateOverlayDisplay \
        UpdateOverlayZOrder"
    };
}
macro_rules! surface2_methods {
    () => {
        concat!(surface_methods!(), " GetDDInterface PageLock PageUnlock")
    };
}
macro_rules! surface4_methods {
    () => {
        concat!(surface2_methods!(), " SetSurfaceDesc SetPrivateData GetPrivateData FreePrivateData GetUniquenessValue ChangeUniquenessValue")
    };
}
macro_rules! draw_methods {
    () => {
        "QueryInterface AddRef Release Compact CreateClipper CreatePalette CreateSurface DuplicateSurface \
        EnumDisplayModes EnumSurfaces FlipToGDISurface GetCaps GetDisplayMode GetFourCCCodes GetGDISurface \
        GetMonitorFrequency GetScanLine GetVerticalBlankStatus Initialize RestoreDisplayMode SetCooperativeLevel \
        SetDisplayMode WaitForVerticalBlank"
    };
}
macro_rules! draw4_methods {
    () => {
        concat!(draw_methods!(), " GetAvailableVidMem GetSurfaceFromDC RestoreAllSurfaces TestCooperativeLevel GetDeviceIdentifier")
    };
}

/// Each interface, its methods, and which of an object's faces it is.
const INTERFACES: [(&str, &str, usize); FACES] = [
    ("IDirectDraw", draw_methods!(), 0),
    ("IDirectDraw2", concat!(draw_methods!(), " GetAvailableVidMem"), 1),
    ("IDirectDraw4", draw4_methods!(), 2),
    ("IDirectDraw7", concat!(draw4_methods!(), " StartModeTest EvaluateMode"), 3),
    ("IDirectDrawSurface", surface_methods!(), 0),
    ("IDirectDrawSurface2", surface2_methods!(), 1),
    ("IDirectDrawSurface3", concat!(surface2_methods!(), " SetSurfaceDesc"), 2),
    ("IDirectDrawSurface4", surface4_methods!(), 3),
    ("IDirectDrawSurface7", concat!(surface4_methods!(), " SetPriority GetPriority SetLOD GetLOD"), 4),
    ("IDirectDrawPalette", "QueryInterface AddRef Release GetCaps GetEntries Initialize SetEntries", 0),
    ("IDirectDrawClipper", "QueryInterface AddRef Release GetClipList GetHWnd Initialize IsClipListChanged SetClipList SetHWnd", 0),
    ("IDirectDrawColorControl", "QueryInterface AddRef Release GetColorControls SetColorControls", 5),
    ("IDirectDrawGammaControl", "QueryInterface AddRef Release GetGammaRamp SetGammaRamp", 6),
];

#[derive(Default)]
struct Draw {
    window: u32,
    level: u32,
    primary: u32,
}

#[derive(Clone, Copy, Default)]
struct Blend {
    flags: u32,
    constant: [f32; 2],
    edge: f32,
    alpha: [u32; 2],
}

#[derive(Default)]
struct Surface {
    draw: u32,
    /// Flip chain, mipmaps and depth.
    attached: [u32; 8],
    owned: [bool; 8],
    caps: u32,
    caps2: u32,
    width: u32,
    height: u32,
    pitch: u32,
    size: u32,
    format: Format,
    bits: u32,
    own_bits: bool,
    locked: bool,
    /// Destination overlay and blit, source the same.
    keys: [[u32; 2]; 4],
    keyed: u32,
    palette: u32,
    clipper: u32,
    dc: u32,
    bitmap: u32,
    private: Vec<([u8; 16], Vec<u8>)>,
    priority: u32,
    lod: u32,
    uniqueness: u32,
    // Of an overlay: the surface it lies on, which part of it goes where, the
    // flags and keys it was shown with, and what is over what.
    on: u32,
    from: Rect,
    to: Rect,
    over_flags: u32,
    over_keys: [[u32; 2]; 2],
    over_blend: Blend,
    at: (i32, i32),
    order: i32,
    visible: bool,
}

enum Body {
    Draw(Draw),
    Surface(Box<Surface>),
    Palette { caps: u32, entries: Colors },
    Clipper { window: u32, region: Vec<u8> },
}

struct Object {
    refs: u32,
    faces: [u32; 7],
    body: Body,
}

struct All {
    objects: BTreeMap<u32, Object>,
    next: u32,
    tables: [u32; FACES],
    /// The display as the program has set it: width, height, depth, rate.
    mode: (u32, u32, u32, u32),
    mode_set: bool,
    /// The primary surface, if it has not been drawn into the window since it
    /// changed.
    pending: u32,
    ramp: [[u16; 256]; 3],
    ramp_set: bool,
    ramp_used: bool,
    orders: (i32, i32),
    colors: [u32; 10],
}

fn desktop() -> (u32, u32, u32, u32) {
    (user::SCREEN.0 as u32, user::SCREEN.1 as u32, 32, 60)
}

fn all() -> &'static mut All {
    global!(ALL: All = All {
        objects: BTreeMap::new(),
        next: 0,
        tables: [0; FACES],
        mode: desktop(),
        mode_set: false,
        pending: 0,
        ramp: [[0; 256]; 3],
        ramp_set: false,
        ramp_used: false,
        orders: (1, -1),
        colors: [40, 0x7f, 750, 10000, 0, 10000, 5, 1, 1, 0],
    })
}

fn add(body: Body) -> u32 {
    let a = all();
    a.next += 1;
    a.objects.insert(a.next, Object { refs: 1, faces: [0; 7], body });
    a.next
}
fn surface(id: u32) -> Option<&'static mut Surface> {
    match all().objects.get_mut(&id) {
        Some(Object { body: Body::Surface(s), .. }) => Some(s),
        _ => None,
    }
}
fn draw(id: u32) -> Option<&'static mut Draw> {
    match all().objects.get_mut(&id) {
        Some(Object { body: Body::Draw(d), .. }) => Some(d),
        _ => None,
    }
}
fn entries(id: u32) -> Option<&'static mut Colors> {
    match all().objects.get_mut(&id) {
        Some(Object { body: Body::Palette { entries, .. }, .. }) => Some(entries),
        _ => None,
    }
}
/// The surfaces of a DirectDraw, or of all if 0, the newest first.
fn surfaces(of: u32) -> Vec<u32> {
    all()
        .objects
        .iter()
        .rev()
        .filter_map(|(&id, o)| match &o.body {
            Body::Surface(s) if of == 0 || s.draw == of => Some(id),
            _ => None,
        })
        .collect()
}

/// The object behind what the program holds.
fn behind(face: u32) -> u32 {
    if face == 0 {
        0
    } else {
        read(face + 4)
    }
}
fn table_of(which: usize) -> u32 {
    if all().tables[which] == 0 {
        let (name, methods, _) = INTERFACES[which];
        let t = alloc(4 * methods.split_whitespace().count() as u32);
        for (n, method) in methods.split_whitespace().enumerate() {
            let found = named(&format!("{name}_{method}"));
            if found == 0 {
                host::log(&format!("ddraw: no entry for {name}_{method}"));
            }
            write(t + 4 * n as u32, found);
        }
        all().tables[which] = t;
    }
    all().tables[which]
}
/// The interface `which` of an object, as the program's address.
fn face_of(id: u32, which: usize) -> u32 {
    let table = table_of(which);
    let Some(o) = all().objects.get_mut(&id) else { return 0 };
    let slot = INTERFACES[which].2;
    if o.faces[slot] == 0 {
        o.faces[slot] = alloc(8);
        write(o.faces[slot], table);
        write(o.faces[slot] + 4, id);
    }
    o.faces[slot]
}
/// Which interface of its kind a face is.
fn kind_of(face: u32, among: std::ops::RangeInclusive<usize>) -> usize {
    let table: u32 = read(face);
    let first = *among.start();
    among.into_iter().find(|&i| all().tables[i] == table).unwrap_or(first)
}
fn surface_face(face: u32) -> usize {
    kind_of(face, SURFACE1..=SURFACE7)
}
fn draw_face(face: u32) -> usize {
    kind_of(face, DRAW1..=DRAW7)
}

fn hold(id: u32) {
    if let Some(o) = all().objects.get_mut(&id) {
        o.refs += 1;
    }
}
fn release(id: u32) -> u32 {
    let Some(o) = all().objects.get_mut(&id) else { return 0 };
    o.refs -= 1;
    if o.refs != 0 {
        return o.refs;
    }
    if matches!(o.body, Body::Surface(_)) {
        surface_free(id);
        return 0;
    }
    let Some(o) = all().objects.remove(&id) else { return 0 };
    o.faces.iter().filter(|&&f| f != 0).for_each(|&f| free(f));
    if let Body::Draw(d) = o.body {
        // The surfaces that the program still holds no longer belong to it.
        surfaces(id).into_iter().filter_map(surface).for_each(|s| s.draw = 0);
        if d.level & 0x10 != 0 {
            (all().mode, all().mode_set) = (desktop(), false);
        }
    }
    0
}

/// The palette of a surface of 8 bits, or else the screen's.
fn palette_of(s: &Surface) -> u32 {
    if s.palette != 0 {
        return s.palette;
    }
    draw(s.draw).and_then(|d| surface(d.primary)).map_or(0, |p| p.palette)
}

fn image(id: u32) -> Option<Image> {
    // What Direct3D drew is with the page.
    crate::d3dim::sync(id);
    let s = surface(id)?;
    Some(Image {
        bits: s.bits,
        pitch: s.pitch,
        width: s.width as i32,
        height: s.height as i32,
        format: s.format,
        colors: entries(s.palette).map(|c| c.clone()),
    })
}

// ---- Showing -------------------------------------------------------------------

/// The overlays that lie on a surface, the lowest first.
fn overlays_on(id: u32) -> Vec<u32> {
    let Some(under) = surface(id) else { return Vec::new() };
    let mut found: Vec<(i32, u32)> = surfaces(under.draw)
        .into_iter()
        .filter_map(|o| surface(o).filter(|s| s.caps & OVERLAY != 0 && s.visible && s.on == id).map(|s| (s.order, o)))
        .collect();
    found.sort_by_key(|f| f.0);
    found.into_iter().map(|f| f.1).collect()
}
fn keyed(v: u32, key: [u32; 2]) -> bool {
    v >= key[0] && v <= key[1]
}

// `fx` has, for the edge, the destination and the source, a depth in bits and
// then a value or a surface. `at` has where the depths and then where the values
// are, of the edge, the destination and the source.
fn blend_of(flags: u32, fx: u32, at: [u32; 6]) -> Blend {
    let mut b = Blend { flags: flags & 0x1ff, constant: [1.0, 1.0], edge: 1.0, alpha: [0, 0] };
    if fx == 0 {
        b.flags &= !0x15a; // nothing to take values from
        return b;
    }
    let word = |n: u32| read::<u32>(fx + 4 * n);
    let of = |depth: u32, value: u32| {
        let d = word(depth);
        word(value) as f32 / ((1u32 << if (1..=16).contains(&d) { d } else { 8 }) - 1) as f32
    };
    if flags & 0x10 != 0 {
        b.edge = of(at[0], at[3]);
    }
    if flags & 0x02 != 0 {
        b.constant[1] = of(at[1], at[4]);
    }
    if flags & 0x40 != 0 {
        b.constant[0] = of(at[2], at[5]);
    }
    if flags & 0x08 != 0 {
        b.alpha[1] = behind(word(at[4]));
    }
    if flags & 0x100 != 0 {
        b.alpha[0] = behind(word(at[5]));
    }
    b
}

/// How the first of two colors shows over the second.
struct Blender {
    blend: Blend,
    alpha: [Option<Image>; 2],
}

impl Blender {
    fn new(blend: Blend) -> Blender {
        Blender { alpha: [image(blend.alpha[0]), image(blend.alpha[1])], blend }
    }

    #[allow(clippy::too_many_arguments)]
    fn mix(&self, s: &Image, sx: i32, sy: i32, d: &Image, dx: i32, dy: i32, over: u32, under: u32, key: Option<[u32; 2]>) -> u32 {
        let flags = self.blend.flags;
        let mut a = 1.0;
        if flags & 0x40 != 0 {
            a = self.blend.constant[0];
        } else if flags & 0x100 != 0 {
            a = self.alpha[0].as_ref().map_or(1.0, |i| i.alpha(sx, sy));
        } else if flags & 0x20 != 0 {
            a = s.alpha(sx, sy);
        }
        if flags & 0x80 != 0 {
            a = 1.0 - a;
        }
        if flags & 0x0f != 0 {
            let mut kept = if flags & 0x02 != 0 {
                self.blend.constant[1]
            } else if flags & 0x08 != 0 {
                self.alpha[1].as_ref().map_or(0.0, |i| i.alpha(dx, dy))
            } else if d.format.flags & 1 != 0 {
                d.alpha(dx, dy)
            } else {
                0.0
            };
            if flags & 0x04 != 0 {
                kept = 1.0 - kept;
            }
            a *= 1.0 - kept;
        }
        // Next to what the key leaves out, the edge's value counts too.
        if flags & 0x10 != 0 && s.format.bytes() != 0 {
            if let Some(key) = key {
                let beside = [(sx + 1, sy), (sx - 1, sy), (sx, sy + 1), (sx, sy - 1)];
                if beside.iter().any(|&(x, y)| s.inside(x, y) && keyed(s.raw(x, y), key)) {
                    a *= self.blend.edge;
                }
            }
        }
        (0..24).step_by(8).fold(0, |out, shift| {
            let (o, u) = ((over >> shift & 255) as f32, (under >> shift & 255) as f32);
            out | ((o * a + u * (1.0 - a) + 0.5) as u32) << shift
        })
    }
}

/// `0x00RRGGBB` for each pixel of the screen: the surface, what lies on it, and
/// the gamma ramp over both.
fn composed(id: u32, s: &Image) -> Vec<u32> {
    let (w, h) = (s.width, s.height);
    let mut out: Vec<u32> = Vec::with_capacity((w * h) as usize);
    match s.format.bits {
        // The common depths, without asking of each pixel what it is.
        8 if s.format.bytes() == 1 => {
            let colors: Vec<u32> = (0..256).map(|i| entry_color(s.colors.as_ref(), i)).collect();
            for y in 0..h {
                out.extend(bytes(s.at(0, y), w as u32).iter().map(|&i| colors[i as usize]));
            }
        }
        32 if s.format.red == 0xff_0000 => {
            for y in 0..h {
                out.extend((0..w).map(|x| s.raw(x, y) & 0xff_ffff));
            }
        }
        _ => {
            for y in 0..h {
                out.extend((0..w).map(|x| s.color(x, y)));
            }
        }
    }
    for over in overlays_on(id) {
        let (Some(o), Some(image)) = (surface(over), image(over)) else { continue };
        let Some(under_surface) = surface(id) else { break };
        let (to, from) = (o.to, o.from);
        let (tw, th, fw, fh) = (to.width(), to.height(), from.width(), from.height());
        if tw <= 0 || th <= 0 || fw <= 0 || fh <= 0 {
            continue;
        }
        // Keys given with the call come before those of the surfaces.
        let under = if o.over_flags & 0x800 != 0 {
            Some(o.over_keys[0])
        } else {
            (o.over_flags & 0x400 != 0 && under_surface.keyed & 1 != 0).then_some(under_surface.keys[0])
        };
        let own = if o.over_flags & 0x2000 != 0 {
            Some(o.over_keys[1])
        } else {
            (o.over_flags & 0x1000 != 0 && o.keyed & 4 != 0).then_some(o.keys[2])
        };
        let (mirror_x, mirror_y) = (o.over_flags & 0x4000_0000 != 0, o.over_flags & 0x2000_0000 != 0);
        let blender = (o.over_blend.flags != 0).then(|| Blender::new(o.over_blend));
        for y in 0..th.min(h.saturating_sub(to.top)) {
            let dy = to.top + y;
            let sy = from.top + (if mirror_y { th - 1 - y } else { y } as i64 * fh as i64 / th as i64) as i32;
            if dy < 0 || sy < 0 || sy >= image.height {
                continue;
            }
            for x in 0..tw.min(w.saturating_sub(to.left)) {
                let dx = to.left + x;
                let sx = from.left + (if mirror_x { tw - 1 - x } else { x } as i64 * fw as i64 / tw as i64) as i32;
                if dx < 0 || sx < 0 || sx >= image.width {
                    continue;
                }
                if under.is_some_and(|k| s.format.bytes() != 0 && !keyed(s.raw(dx, dy), k)) {
                    continue;
                }
                if own.is_some_and(|k| image.format.bytes() != 0 && keyed(image.raw(sx, sy), k)) {
                    continue;
                }
                let at = (dy * w + dx) as usize;
                let mut c = image.color(sx, sy);
                if let Some(b) = &blender {
                    c = b.mix(&image, sx, sy, s, dx, dy, c, out[at], own);
                }
                out[at] = c;
            }
        }
    }
    let a = all();
    if a.ramp_used {
        for c in &mut out {
            let part = |n: usize, v: u32| (a.ramp[n][v as usize & 255] >> 8) as u32;
            *c = part(0, *c >> 16) << 16 | part(1, *c >> 8) << 8 | part(2, *c);
        }
    }
    out
}

/// Draw the primary surface into its window's picture, if it has changed since.
/// Called before a window's picture is shown.
pub fn compose() {
    let id = std::mem::take(&mut all().pending);
    let Some(s) = surface(id) else { return };
    let window = match all().objects.get(&s.clipper) {
        Some(Object { body: Body::Clipper { window, .. }, .. }) if *window != 0 => *window,
        _ => draw(s.draw).map_or(0, |d| d.window),
    };
    let full = draw(s.draw).is_some_and(|d| d.level & 0x10 != 0);
    let window = if window != 0 { window } else { user::main_window() };
    let Some(from) = image(id) else { return };
    if window == 0 || from.format.bytes() == 0 {
        return;
    }
    let picture = gdi::picture_of(window);
    let Some(to) = gdi::gdi().bitmap(picture).map(|b| b.surface.clone()) else { return };
    let pixels = composed(id, &from);
    // Full screen, the surface is the window's whole picture; windowed, it is
    // the screen, and the window, which is at its corner, shows its part.
    let (w, h) = if full { (to.width, to.height) } else { (to.width.min(from.width), to.height.min(from.height)) };
    for y in 0..h {
        let sy = if full { (y as i64 * from.height as i64 / h as i64) as i32 } else { y };
        let row = &pixels[(sy * from.width) as usize..][..from.width as usize];
        let out = bytes(to.top.wrapping_add((y * to.stride) as u32), 4 * w as u32);
        for (x, p) in out.chunks_exact_mut(4).enumerate() {
            let sx = if full { (x as i64 * from.width as i64 / w as i64) as usize } else { x };
            p.copy_from_slice(&row[sx].to_le_bytes());
        }
    }
}

/// The primary surface has something new to show.
fn show(id: u32) {
    if surface(id).is_none_or(|s| s.caps & PRIMARY == 0) {
        return;
    }
    all().pending = id;
    gdi::gdi().dirty = true;
    gdi::flush(16.0);
}
fn changed(id: u32) {
    let Some(s) = surface(id) else { return };
    s.uniqueness = s.uniqueness.wrapping_add(1);
    if s.caps & PRIMARY != 0 {
        show(id);
    } else if s.caps & OVERLAY != 0 && s.visible && s.on != 0 {
        show(s.on);
    }
}

// ---- Surfaces ------------------------------------------------------------------

fn surface_new(d: u32, width: u32, height: u32, format: Format, caps: u32) -> Option<u32> {
    let pitch = format.pitch(width);
    let size = pitch.checked_mul(format.rows(height))?;
    let bits = memory().malloc(size.max(1));
    if bits == 0 {
        return None;
    }
    bytes(bits, size).fill(0);
    let s = Surface { draw: d, width, height, format, caps, pitch, size, bits, own_bits: true, ..Surface::default() };
    Some(add(Body::Surface(Box::new(s))))
}
fn attach(to: u32, other: u32, owned: bool) {
    if let Some(s) = surface(to) {
        if let Some(i) = s.attached.iter().position(|&a| a == 0) {
            (s.attached[i], s.owned[i]) = (other, owned);
        }
    }
}
fn close_dc(id: u32) {
    let Some(s) = surface(id) else { return };
    if s.dc == 0 {
        return;
    }
    gdi::x_DeleteDC(s.dc);
    gdi::delete(s.bitmap);
    (s.dc, s.bitmap) = (0, 0);
}
fn surface_free(id: u32) {
    let Some(s) = surface(id) else { return };
    let under = if s.visible { s.on } else { 0 };
    s.visible = false;
    // What is to be shown is drawn while it is there to draw.
    if all().pending == id {
        compose();
    }
    if let Some(d) = draw(s.draw) {
        if d.primary == id {
            d.primary = 0;
        }
    }
    // Nothing may go on pointing at it.
    for o in surfaces(0).into_iter().filter_map(surface) {
        o.over_blend.alpha.iter_mut().filter(|a| **a == id).for_each(|a| *a = 0);
        if o.on == id {
            (o.on, o.visible) = (0, false);
        }
        o.attached.iter_mut().filter(|a| **a == id).for_each(|a| *a = 0);
    }
    crate::d3dim::gone(id);
    close_dc(id);
    for i in 0..8 {
        if s.attached[i] != 0 && s.owned[i] {
            release(std::mem::take(&mut s.attached[i]));
        }
    }
    release(s.palette);
    release(s.clipper);
    if s.own_bits {
        free(s.bits);
    }
    if let Some(o) = all().objects.remove(&id) {
        o.faces.iter().filter(|&&f| f != 0).for_each(|&f| free(f));
    }
    show(under);
}

/// Fill in a `DDSURFACEDESC` or `DDSURFACEDESC2` of a surface.
fn describe(id: u32, to: u32) {
    let size = if read::<u32>(to) == DESC2 { DESC2 } else { DESC1 };
    bytes(to, size).fill(0);
    let Some(s) = surface(id) else { return };
    let set = |at: u32, v: u32| write(to + at, v);
    let mut flags = 1 | 2 | 4 | 0x1000 | if s.format.compressed() { 0x8_0000 } else { 8 };
    set(0, size);
    set(8, s.height);
    set(12, s.width);
    set(16, if s.format.compressed() { s.size } else { s.pitch });
    for i in 0..4 {
        set(40 + 8 * i, s.keys[i as usize][0]);
        set(44 + 8 * i, s.keys[i as usize][1]);
        if s.keyed & 1 << i != 0 {
            flags |= 0x2000 << i;
        }
    }
    s.format.write(to + 72);
    set(104, s.caps);
    if size == DESC2 {
        set(108, s.caps2);
    }
    let next = |of: &Surface, which: &dyn Fn(u32, &Surface) -> bool| {
        of.attached.iter().rev().copied().find(|&a| surface(a).is_some_and(|x| which(a, x)))
    };
    let flips = |a: u32, x: &Surface| x.caps & FLIP != 0 && a != id;
    if s.attached.iter().any(|&a| surface(a).is_some_and(|a| a.caps & FLIP != 0)) && s.caps & (FRONTBUFFER | PRIMARY) != 0 {
        flags |= 0x20;
        let (mut at, mut count) = (id, 0);
        while count <= 6 {
            let Some(n) = surface(at).and_then(|a| next(a, &flips)) else { break };
            (at, count) = (n, count + 1);
        }
        set(20, count);
    }
    if s.caps & MIPMAP != 0 {
        flags |= 0x2_0000;
        let (mut at, mut count) = (id, 1);
        while count < 16 {
            let Some(a) = surface(at) else { break };
            let smaller = |_: u32, x: &Surface| x.caps & MIPMAP != 0 && (x.caps2 ^ a.caps2) & CUBE_FACES == 0;
            let Some(n) = next(a, &smaller) else { break };
            (at, count) = (n, count + 1);
        }
        set(24, count);
    }
    set(4, flags);
}

/// The smaller surfaces that follow a texture, each half the one before.
fn add_mipmaps(id: u32, flags: u32, count: u32, caps: u32) {
    if !(caps & MIPMAP != 0 && (caps & COMPLEX != 0 || flags & 0x2_0000 != 0)) {
        return;
    }
    let levels = if flags & 0x2_0000 != 0 { count } else { 16 };
    let Some(s) = surface(id) else { return };
    let (mut w, mut h, d, format, caps2) = (s.width, s.height, s.draw, s.format, s.caps2);
    let mut last = id;
    let mut n = 1;
    while n < levels && (w > 1 || h > 1) {
        (w, h, n) = ((w / 2).max(1), (h / 2).max(1), n + 1);
        let Some(m) = surface_new(d, w, h, format, caps) else { break };
        if let Some(m) = surface(m) {
            m.caps2 = caps2;
        }
        attach(last, m, true);
        last = m;
    }
}

fn create_surface(d: u32, what: u32) -> Result<u32, u32> {
    let w = |at: u32| read::<u32>(what + at);
    let (size, flags) = (w(0), w(4));
    if size != DESC1 && size != DESC2 {
        return Err(INVALID);
    }
    let mut caps = if flags & 1 != 0 { w(104) } else { OFFSCREENPLAIN };
    let caps2 = if size == DESC2 { w(108) } else { 0 };
    let mode = all().mode;
    let mut format = format_of(mode.2);
    if flags & 0x1000 != 0 {
        format = Format::read(what + 72);
    } else if caps & ZBUFFER != 0 {
        let bits = if flags & 0x40 != 0 { w(24) } else { 16 };
        let green = if bits >= 32 { !0 } else { (1 << bits) - 1 };
        format = Format { size: 32, flags: 0x400, bits, green, ..Format::default() };
    }
    let mut width = if flags & 4 != 0 { w(12) } else { mode.0 };
    let mut height = if flags & 2 != 0 { w(8) } else { mode.1 };
    if caps & PRIMARY != 0 {
        (width, height, format) = (mode.0, mode.1, format_of(mode.2));
        caps |= VISIBLE | FRONTBUFFER;
    }
    if width == 0 || height == 0 || width > 16384 || height > 16384 {
        return Err(INVALID);
    }
    if caps & SYSTEMMEMORY == 0 {
        caps |= VIDEOMEMORY | LOCALVIDMEM;
    }
    let id = surface_new(d, width, height, format, caps).ok_or(NOMEMORY)?;
    let s = surface(id).ok_or(NOMEMORY)?;
    s.caps2 = caps2;
    // Memory that the program already has.
    if flags & 0x800 != 0 && w(36) != 0 {
        free(s.bits);
        (s.bits, s.own_bits) = (w(36), false);
        if flags & 8 != 0 {
            s.pitch = w(16);
            s.size = s.pitch.saturating_mul(format.rows(height));
        }
    }
    for i in 0..4 {
        if flags & 0x2000 << i != 0 {
            s.keys[i] = [w(40 + 8 * i as u32), w(44 + 8 * i as u32)];
            s.keyed |= 1 << i;
        }
    }
    let backs = w(20);
    if flags & 0x20 != 0 && backs != 0 {
        let mut last = id;
        s.caps |= FLIP;
        let base = s.caps & !(PRIMARY | VISIBLE | FRONTBUFFER);
        for n in 0..backs.min(6) {
            let Some(b) = surface_new(d, width, height, format, base | if n == 0 { BACKBUFFER } else { 0 }) else { break };
            attach(last, b, true);
            last = b;
        }
    }
    if caps2 & CUBEMAP != 0 && caps2 & CUBE_FACES != 0 {
        // The first face is the surface; the others hang from it, and each has
        // smaller ones of its own.
        let (keys, keyed, all_caps) = (s.keys, s.keyed, s.caps);
        let mut top = true;
        for face in (10..16).map(|b| 1 << b).filter(|f| caps2 & f != 0) {
            let Some(one) = (if top { Some(id) } else { surface_new(d, width, height, format, all_caps) }) else { break };
            if let Some(o) = surface(one) {
                (o.caps2, o.keys, o.keyed) = ((caps2 & !CUBE_FACES) | face, keys, keyed);
            }
            add_mipmaps(one, flags, w(24), caps);
            if !top {
                attach(id, one, true);
            }
            top = false;
        }
    } else {
        add_mipmaps(id, flags, w(24), caps);
    }
    if caps & PRIMARY != 0 {
        if let Some(d) = draw(d) {
            d.primary = id;
        }
    }
    Ok(id)
}

// ---- Blits ---------------------------------------------------------------------

fn fill(s: &Image, r: Rect, value: u32) {
    let size = s.format.bytes();
    let (left, top, right, bottom) = (r.left.max(0), r.top.max(0), r.right.min(s.width), r.bottom.min(s.height));
    if size == 0 || right <= left || bottom <= top {
        return;
    }
    // One row, and then copies of it.
    (left..right).for_each(|x| s.set_raw(x, top, value));
    let length = (right - left) as u32 * size;
    for y in top + 1..bottom {
        copy_bytes(s.at(left, y), s.at(left, top), length);
    }
}
fn copy_bytes(to: u32, from: u32, length: u32) {
    // SAFETY: both are in the program's memory, and may overlap.
    unsafe { std::ptr::copy(from as usize as *const u8, to as usize as *mut u8, length as usize) }
}

/// Where each pixel of `to` that is inside of both comes from, along one side.
fn pairs(to: (i32, i32), from: (i32, i32), mirror: bool, to_end: i32, from_end: i32) -> impl Iterator<Item = (i32, i32)> + Clone {
    let (t, f) = (to.1.saturating_sub(to.0), from.1.saturating_sub(from.0));
    (0.max(-(to.0 as i64)) as i32..t.min(to_end.saturating_sub(to.0))).filter_map(move |n| {
        let part = if mirror { t - 1 - n } else { n };
        let s = from.0 as i64 + part as i64 * f as i64 / t as i64;
        (s >= 0 && s < from_end as i64).then_some((to.0 + n, s as i32))
    })
}

struct Blit {
    to: Rect,
    from: Rect,
    source_key: Option<[u32; 2]>,
    dest_key: Option<[u32; 2]>,
    mirror: (bool, bool),
}

impl Blit {
    fn columns(&self, d: &Image, s: &Image) -> impl Iterator<Item = (i32, i32)> + Clone {
        pairs((self.to.left, self.to.right), (self.from.left, self.from.right), self.mirror.0, d.width, s.width)
    }
    fn rows(&self, d: &Image, s: &Image) -> impl Iterator<Item = (i32, i32)> + Clone {
        pairs((self.to.top, self.to.bottom), (self.from.top, self.from.bottom), self.mirror.1, d.height, s.height)
    }
    fn empty(&self) -> bool {
        self.to.width() <= 0 || self.to.height() <= 0 || self.from.width() <= 0 || self.from.height() <= 0
    }

    /// Copy, stretched to fit, with the pixels of one key left out or of the
    /// other alone written. `whole` is the bytes of each surface.
    fn copy(&self, d: &Image, s: &mut Image, whole: (u32, u32)) -> u32 {
        if self.empty() {
            return OK;
        }
        let (to, from) = (self.to, self.from);
        let (tw, th) = (to.width(), to.height());
        let same_size = tw == from.width() && th == from.height();
        let same_format = d.format.fourcc == s.format.fourcc;
        if d.format.compressed() || s.format.compressed() {
            if whole.0 == whole.1 && same_format {
                copy_bytes(d.bits, s.bits, whole.0);
            }
            return OK;
        }
        let (db, sb) = (d.format.bytes(), s.format.bytes());
        if s.format.video() || d.format.video() {
            // The same format at the same size is bytes; video to colors is
            // decoded.
            if same_format && same_size {
                if whole.0 == whole.1 && tw == d.width && th == d.height {
                    copy_bytes(d.bits, s.bits, whole.0);
                } else if d.format.packed() && to.left >= 0 && to.top >= 0 && to.right <= d.width && to.bottom <= d.height
                    && from.left >= 0 && from.top >= 0 && from.right <= s.width && from.bottom <= s.height
                {
                    for y in 0..th {
                        let at = |i: &Image, r: Rect| i.bits + (r.top + y) as u32 * i.pitch + (r.left as u32 & !1) * 2;
                        copy_bytes(at(d, to), at(s, from), (tw as u32 & !1) * 2);
                    }
                } else {
                    return UNSUPPORTED;
                }
                return OK;
            }
            if db == 0 || d.format.bits == 8 {
                return UNSUPPORTED;
            }
            let alpha = if d.format.flags & 1 != 0 { d.format.alpha } else { 0 };
            for (dy, sy) in self.rows(d, s) {
                for (dx, sx) in self.columns(d, s) {
                    d.set_raw(dx, dy, d.made(s.color(sx, sy)) | alpha);
                }
            }
            return OK;
        }
        if db == 0 || sb == 0 {
            return UNSUPPORTED;
        }
        // A copy of the source, in case the two overlap.
        let taken = (d.bits == s.bits).then(|| bytes(s.bits, whole.1).to_vec());
        if let Some(t) = &taken {
            s.bits = t.as_ptr() as usize as u32;
        }
        let same = d.format.bits == s.format.bits && d.format.red == s.format.red && d.format.green == s.format.green;
        // Rows as they are, which most copies are.
        if same && same_size && self.source_key.is_none() && self.dest_key.is_none() && !self.mirror.0 {
            if let Some(x) = self.columns(d, s).next() {
                let n = self.columns(d, s).count() as u32;
                for (dy, sy) in self.rows(d, s) {
                    copy_bytes(d.at(x.0, dy), s.at(x.1, sy), n * db);
                }
            }
            return OK;
        }
        for (dy, sy) in self.rows(d, s) {
            for (dx, sx) in self.columns(d, s) {
                let v = s.raw(sx, sy);
                if self.source_key.is_some_and(|k| keyed(v, k)) || self.dest_key.is_some_and(|k| !keyed(d.raw(dx, dy), k)) {
                    continue;
                }
                d.set_raw(dx, dy, if same { v } else { convert(v, s, d) });
            }
        }
        OK
    }

    /// `copy`, with the source showing only as far as its alpha says.
    fn copy_blended(&self, d: &Image, s: &mut Image, whole: (u32, u32), blender: &Blender) -> u32 {
        if self.empty() {
            return OK;
        }
        let (db, sb) = (d.format.bytes(), s.format.bytes());
        if db == 0 || d.format.bits == 8 || d.format.compressed() || s.format.compressed() || d.format.video() {
            return UNSUPPORTED;
        }
        let taken = (d.bits == s.bits).then(|| bytes(s.bits, whole.1).to_vec());
        if let Some(t) = &taken {
            s.bits = t.as_ptr() as usize as u32;
        }
        for (dy, sy) in self.rows(d, s) {
            for (dx, sx) in self.columns(d, s) {
                if sb != 0 && self.source_key.is_some_and(|k| keyed(s.raw(sx, sy), k)) {
                    continue;
                }
                let was = d.raw(dx, dy);
                if self.dest_key.is_some_and(|k| !keyed(was, k)) {
                    continue;
                }
                let c = blender.mix(s, sx, sy, d, dx, dy, s.color(sx, sy), d.color(dx, dy), self.source_key);
                d.set_raw(dx, dy, d.made(c) | if d.format.flags & 1 != 0 { was & d.format.alpha } else { 0 });
            }
        }
        OK
    }
}

//= i32 IDirectDrawSurface_Blt|IDirectDrawSurface2_Blt|IDirectDrawSurface3_Blt|IDirectDrawSurface4_Blt|IDirectDrawSurface7_Blt(ptr, ptr, ptr, ptr, i32, ptr) = x_surface_Blt
#[no_mangle]
pub extern "C" fn x_surface_Blt(this: u32, to: u32, from: u32, area: u32, flags: u32, fx: u32) -> u32 {
    let (d, s) = (behind(this), behind(from));
    let Some(dest) = image(d) else { return INVALID };
    let r = Rect::or(to, dest.whole());
    let word = |n: u32| read::<u32>(fx + 4 * n);
    if flags & 0x400 != 0 || flags & 0x200_0000 != 0 {
        // Fill with a color, or a depth.
        if fx == 0 {
            return INVALID;
        }
        fill(&dest, r, word(20));
        if flags & 0x200_0000 != 0 {
            crate::d3dim::fill_depth(d, word(20));
        }
    } else if let Some(mut source) = image(s) {
        let (Some(a), Some(b)) = (surface(d), surface(s)) else { return INVALID };
        let pair = |n: u32| [word(n), word(n + 1)];
        let source_key = if flags & 0x1_0000 != 0 && fx != 0 {
            Some(pair(23))
        } else {
            (flags & 0x8000 != 0).then_some(b.keys[3])
        };
        let dest_key = if flags & 0x4000 != 0 && fx != 0 { Some(pair(21)) } else { (flags & 0x2000 != 0).then_some(a.keys[1]) };
        let effects = if flags & 0x800 != 0 && fx != 0 { word(1) } else { 0 };
        let from = Rect::or(area, source.whole());
        let blit = Blit { to: r, from, source_key, dest_key, mirror: (effects & 2 != 0, effects & 4 != 0) };
        let whole = (a.size, b.size);
        let result = if flags & 0x1ff != 0 {
            let blender = Blender::new(blend_of(flags, fx, [13, 16, 18, 14, 17, 19]));
            blit.copy_blended(&dest, &mut source, whole, &blender)
        } else {
            blit.copy(&dest, &mut source, whole)
        };
        if result != OK {
            return result;
        }
    } else if flags & 0x2_0000 != 0 {
        // A raster operation that needs no source.
        if fx == 0 {
            return INVALID;
        }
        match word(2) {
            0x42 => fill(&dest, r, 0),
            0xff_0062 => fill(&dest, r, !0),
            _ => {}
        }
    }
    changed(d);
    OK
}
//= i32 IDirectDrawSurface_BltFast|IDirectDrawSurface2_BltFast|IDirectDrawSurface3_BltFast|IDirectDrawSurface4_BltFast|IDirectDrawSurface7_BltFast(ptr, i32, i32, ptr, ptr, i32) = x_surface_BltFast
#[no_mangle]
pub extern "C" fn x_surface_BltFast(this: u32, x: i32, y: i32, from: u32, area: u32, flags: u32) -> u32 {
    let (d, s) = (behind(this), behind(from));
    let (Some(dest), Some(mut source)) = (image(d), image(s)) else { return INVALID };
    let (Some(a), Some(b)) = (surface(d), surface(s)) else { return INVALID };
    let from = Rect::or(area, source.whole());
    let to = Rect { left: x, top: y, right: x.saturating_add(from.width()), bottom: y.saturating_add(from.height()) };
    let source_key = (flags & 1 != 0).then_some(b.keys[3]);
    let dest_key = (flags & 2 != 0).then_some(a.keys[1]);
    let result = Blit { to, from, source_key, dest_key, mirror: (false, false) }.copy(&dest, &mut source, (a.size, b.size));
    changed(d);
    result
}
// `DDBLTBATCH`: destination area, source, source area, flags, effects.
//= i32 IDirectDrawSurface_BltBatch|IDirectDrawSurface2_BltBatch|IDirectDrawSurface3_BltBatch|IDirectDrawSurface4_BltBatch|IDirectDrawSurface7_BltBatch(ptr, ptr, i32, i32) = x_surface_BltBatch
#[no_mangle]
pub extern "C" fn x_surface_BltBatch(this: u32, batch: u32, count: u32, _flags: u32) -> u32 {
    for i in 0..count {
        let w = |n: u32| read::<u32>(batch + 20 * i + 4 * n);
        let result = x_surface_Blt(this, w(0), w(1), w(2), w(3), w(4));
        if result != OK {
            return result;
        }
    }
    OK
}

// ---- Surface methods -----------------------------------------------------------

/// Every object answers to its interfaces.
fn query(id: u32, iid: u32, to: u32) -> u32 {
    write(to, 0u32);
    let Some(o) = all().objects.get(&id) else { return INVALID };
    let first: u32 = read(iid);
    let (kind, plain) = match o.body {
        Body::Draw(_) => (0, DRAW1),
        Body::Surface(_) => (1, SURFACE1),
        Body::Palette { .. } => (2, PALETTE_FACE),
        Body::Clipper { .. } => (3, CLIPPER_FACE),
    };
    let face = match (first, kind) {
        (0x6c14_db80, 0) => DRAW1,
        (0xb3a6_f3e0, 0) => DRAW2,
        // `IDirectDraw3` is `IDirectDraw2` with one more method that nothing uses.
        (0x9c59_509a | 0x618f_8ad4, 0) => DRAW4,
        (0x15e6_5ec0, 0) => DRAW7,
        (0x6c14_db81, 1) => SURFACE1,
        (0x5780_5885, 1) => SURFACE2,
        (0xda04_4e00, 1) => SURFACE3,
        (0x0b2b_8630, 1) => SURFACE4,
        (0x0667_5a80, 1) => SURFACE7,
        (0x6c14_db84, 2) => PALETTE_FACE,
        (0x6c14_db85, 3) => CLIPPER_FACE,
        (0x4b9f_0ee0, 1) => COLORS_FACE,
        (0x69c1_1c3e, 1) => GAMMA_FACE,
        // `IUnknown`.
        (0, _) if read::<u32>(iid + 12) == 0x4600_0000 => plain,
        _ => {
            if let Some(result) = crate::d3dim::query(id, kind == 1, first, to) {
                return result;
            }
            host::log(&format!("ddraw: interface {first:08x} is not implemented"));
            return NOINTERFACE;
        }
    };
    hold(id);
    write(to, face_of(id, face));
    OK
}

//= i32 IDirectDrawSurface_QueryInterface|IDirectDrawSurface2_QueryInterface|IDirectDrawSurface3_QueryInterface|IDirectDrawSurface4_QueryInterface|IDirectDrawSurface7_QueryInterface(ptr, ptr, ptr) = x_ddraw_QueryInterface
//= i32 IDirectDraw_QueryInterface|IDirectDraw2_QueryInterface|IDirectDraw4_QueryInterface|IDirectDraw7_QueryInterface(ptr, ptr, ptr) = x_ddraw_QueryInterface
//= i32 IDirectDrawPalette_QueryInterface|IDirectDrawClipper_QueryInterface|IDirectDrawColorControl_QueryInterface|IDirectDrawGammaControl_QueryInterface(ptr, ptr, ptr) = x_ddraw_QueryInterface
#[no_mangle]
pub extern "C" fn x_ddraw_QueryInterface(this: u32, iid: u32, to: u32) -> u32 {
    query(behind(this), iid, to)
}
//= i32 IDirectDrawSurface_AddRef|IDirectDrawSurface2_AddRef|IDirectDrawSurface3_AddRef|IDirectDrawSurface4_AddRef|IDirectDrawSurface7_AddRef(ptr) = x_ddraw_AddRef
//= i32 IDirectDraw_AddRef|IDirectDraw2_AddRef|IDirectDraw4_AddRef|IDirectDraw7_AddRef(ptr) = x_ddraw_AddRef
//= i32 IDirectDrawPalette_AddRef|IDirectDrawClipper_AddRef|IDirectDrawColorControl_AddRef|IDirectDrawGammaControl_AddRef(ptr) = x_ddraw_AddRef
#[no_mangle]
pub extern "C" fn x_ddraw_AddRef(this: u32) -> u32 {
    let id = behind(this);
    hold(id);
    all().objects.get(&id).map_or(0, |o| o.refs)
}
//= i32 IDirectDrawSurface_Release|IDirectDrawSurface2_Release|IDirectDrawSurface3_Release|IDirectDrawSurface4_Release|IDirectDrawSurface7_Release(ptr) = x_ddraw_Release
//= i32 IDirectDraw_Release|IDirectDraw2_Release|IDirectDraw4_Release|IDirectDraw7_Release(ptr) = x_ddraw_Release
//= i32 IDirectDrawPalette_Release|IDirectDrawClipper_Release|IDirectDrawColorControl_Release|IDirectDrawGammaControl_Release(ptr) = x_ddraw_Release
#[no_mangle]
pub extern "C" fn x_ddraw_Release(this: u32) -> u32 {
    release(behind(this))
}

//= i32 IDirectDrawSurface_AddAttachedSurface|IDirectDrawSurface2_AddAttachedSurface|IDirectDrawSurface3_AddAttachedSurface|IDirectDrawSurface4_AddAttachedSurface|IDirectDrawSurface7_AddAttachedSurface(ptr, ptr) = x_surface_AddAttachedSurface
#[no_mangle]
pub extern "C" fn x_surface_AddAttachedSurface(this: u32, other: u32) -> u32 {
    let a = behind(other);
    if surface(a).is_none() {
        return INVALID;
    }
    hold(a);
    attach(behind(this), a, true);
    OK
}
//= i32 IDirectDrawSurface_DeleteAttachedSurface|IDirectDrawSurface2_DeleteAttachedSurface|IDirectDrawSurface3_DeleteAttachedSurface|IDirectDrawSurface4_DeleteAttachedSurface|IDirectDrawSurface7_DeleteAttachedSurface(ptr, i32, ptr) = x_surface_DeleteAttachedSurface
#[no_mangle]
pub extern "C" fn x_surface_DeleteAttachedSurface(this: u32, _flags: u32, other: u32) -> u32 {
    let a = behind(other);
    let Some(s) = surface(behind(this)) else { return INVALID };
    let mut result = NOTFOUND;
    for i in 0..8 {
        if s.attached[i] != 0 && (a == 0 || s.attached[i] == a) {
            let gone = std::mem::take(&mut s.attached[i]);
            if s.owned[i] {
                release(gone);
            }
            result = OK;
        }
    }
    result
}
//= i32 IDirectDrawSurface_GetAttachedSurface|IDirectDrawSurface2_GetAttachedSurface|IDirectDrawSurface3_GetAttachedSurface|IDirectDrawSurface4_GetAttachedSurface|IDirectDrawSurface7_GetAttachedSurface(ptr, ptr, ptr) = x_surface_GetAttachedSurface
#[no_mangle]
pub extern "C" fn x_surface_GetAttachedSurface(this: u32, caps: u32, to: u32) -> u32 {
    write(to, 0u32);
    let Some(s) = surface(behind(this)) else { return INVALID };
    let which = surface_face(this);
    // Where the program asks for memory, or for what every one of a chain has,
    // any surface with the rest will do. A face of a cube map is asked for by
    // name; without one, what is asked for is of the same face.
    let want = read::<u32>(caps) & !(VIDEOMEMORY | LOCALVIDMEM);
    let face = if which >= SURFACE4 { read::<u32>(caps + 4) & CUBE_FACES } else { 0 };
    for id in s.attached {
        let Some(a) = surface(id) else { continue };
        let of_face = if face != 0 { a.caps2 & face != 0 } else { (a.caps2 ^ s.caps2) & CUBE_FACES == 0 || a.caps2 == 0 };
        if a.caps & want == want && of_face {
            hold(id);
            write(to, face_of(id, which));
            return OK;
        }
    }
    NOTFOUND
}
/// Call a program's function with a surface and what it is. `false` if the
/// program wants no more.
fn enumerate_one(id: u32, which: usize, callback: u32, context: u32) -> bool {
    if surface(id).is_none() {
        return true;
    }
    let d = alloc(DESC2);
    write(d, if which >= SURFACE4 { DESC2 } else { DESC1 });
    describe(id, d);
    hold(id);
    let more = core::call(callback, &[face_of(id, which), d, context]);
    free(d);
    more != 0
}
//= i32 IDirectDrawSurface_EnumAttachedSurfaces|IDirectDrawSurface2_EnumAttachedSurfaces|IDirectDrawSurface3_EnumAttachedSurfaces|IDirectDrawSurface4_EnumAttachedSurfaces|IDirectDrawSurface7_EnumAttachedSurfaces(ptr, i32, i32) = x_surface_EnumAttachedSurfaces
#[no_mangle]
pub extern "C" fn x_surface_EnumAttachedSurfaces(this: u32, context: u32, callback: u32) -> u32 {
    let which = surface_face(this);
    let Some(attached) = surface(behind(this)).map(|s| s.attached) else { return INVALID };
    for id in attached {
        if id != 0 && !enumerate_one(id, which, callback, context) {
            break;
        }
    }
    OK
}
// `DDENUMOVERLAYZ`: from the back 0, or from the front 1.
//= i32 IDirectDrawSurface_EnumOverlayZOrders|IDirectDrawSurface2_EnumOverlayZOrders|IDirectDrawSurface3_EnumOverlayZOrders|IDirectDrawSurface4_EnumOverlayZOrders|IDirectDrawSurface7_EnumOverlayZOrders(ptr, i32, i32, i32) = x_surface_EnumOverlayZOrders
#[no_mangle]
pub extern "C" fn x_surface_EnumOverlayZOrders(this: u32, flags: u32, context: u32, callback: u32) -> u32 {
    let which = surface_face(this);
    let mut found = overlays_on(behind(this));
    if flags & 1 != 0 {
        found.reverse();
    }
    for id in found {
        if !enumerate_one(id, which, callback, context) {
            break;
        }
    }
    OK
}

/// Wait for the start of the next frame of a display of 60 a second.
fn vertical_blank() {
    let now = || unsafe { host::blw_now() };
    let frame = 1000.0 / 60.0;
    let until = ((now() / frame).floor() + 1.0) * frame;
    while now() < until {
        wait(until - now());
    }
}

// The pixels go round the chain: what was behind is now in front.
//= i32 IDirectDrawSurface_Flip|IDirectDrawSurface2_Flip|IDirectDrawSurface3_Flip|IDirectDrawSurface4_Flip|IDirectDrawSurface7_Flip(ptr, ptr, i32) = x_surface_Flip
#[no_mangle]
pub extern "C" fn x_surface_Flip(this: u32, target: u32, flags: u32) -> u32 {
    let (id, over) = (behind(this), behind(target));
    let mut chain = vec![id];
    while chain.len() < 8 {
        let last = surface(chain[chain.len() - 1]);
        let next = last.and_then(|s| {
            s.attached.iter().rev().copied().find(|&a| a != id && surface(a).is_some_and(|x| x.caps & FLIP != 0))
        });
        let Some(next) = next else { break };
        chain.push(next);
    }
    if chain.len() < 2 {
        return NOTFLIPPABLE;
    }
    // A frame that has not been shown is shown before it is replaced.
    chain.iter().chain([&over]).for_each(|&c| crate::d3dim::sync(c));
    gdi::flush(0.0);
    chain.iter().filter_map(|&c| surface(c)).for_each(|s| s.uniqueness = s.uniqueness.wrapping_add(1));
    let memory = |id: u32| surface(id).map_or((0, false), |s| (s.bits, s.own_bits));
    let set = |id: u32, m: (u32, bool)| {
        if let Some(s) = surface(id) {
            (s.bits, s.own_bits) = m;
        }
    };
    if surface(over).is_some() {
        let (a, b) = (memory(id), memory(over));
        set(id, b);
        set(over, a);
    } else {
        let all: Vec<_> = chain.iter().map(|&c| memory(c)).collect();
        chain.iter().enumerate().for_each(|(i, &c)| set(c, all[(i + 1) % all.len()]));
    }
    changed(id);
    // `DDFLIP_NOVSYNC` does not wait, as others do for the screen.
    if flags & 8 == 0 {
        gdi::flush(0.0);
        vertical_blank();
    }
    OK
}
//= i32 IDirectDrawSurface_GetBltStatus|IDirectDrawSurface2_GetBltStatus|IDirectDrawSurface3_GetBltStatus|IDirectDrawSurface4_GetBltStatus|IDirectDrawSurface7_GetBltStatus(ptr, i32) = x_surface_Status
//= i32 IDirectDrawSurface_GetFlipStatus|IDirectDrawSurface2_GetFlipStatus|IDirectDrawSurface3_GetFlipStatus|IDirectDrawSurface4_GetFlipStatus|IDirectDrawSurface7_GetFlipStatus(ptr, i32) = x_surface_Status
//= i32 IDirectDrawSurface2_PageLock|IDirectDrawSurface3_PageLock|IDirectDrawSurface4_PageLock|IDirectDrawSurface7_PageLock(ptr, i32) = x_surface_Status
//= i32 IDirectDrawSurface2_PageUnlock|IDirectDrawSurface3_PageUnlock|IDirectDrawSurface4_PageUnlock|IDirectDrawSurface7_PageUnlock(ptr, i32) = x_surface_Status
#[no_mangle]
pub extern "C" fn x_surface_Status(_this: u32, _flags: u32) -> u32 {
    OK
}
//= i32 IDirectDrawSurface_GetCaps|IDirectDrawSurface2_GetCaps|IDirectDrawSurface3_GetCaps|IDirectDrawSurface4_GetCaps|IDirectDrawSurface7_GetCaps(ptr, ptr) = x_surface_GetCaps
#[no_mangle]
pub extern "C" fn x_surface_GetCaps(this: u32, to: u32) -> u32 {
    let Some(s) = surface(behind(this)) else { return INVALID };
    write(to, s.caps);
    if surface_face(this) >= SURFACE4 {
        write(to + 4, s.caps2);
        write(to + 8, 0u64);
    }
    OK
}
//= i32 IDirectDrawSurface_GetClipper|IDirectDrawSurface2_GetClipper|IDirectDrawSurface3_GetClipper|IDirectDrawSurface4_GetClipper|IDirectDrawSurface7_GetClipper(ptr, ptr) = x_surface_GetClipper
#[no_mangle]
pub extern "C" fn x_surface_GetClipper(this: u32, to: u32) -> u32 {
    write(to, 0u32);
    let clipper = surface(behind(this)).map_or(0, |s| s.clipper);
    if clipper == 0 {
        return NOCLIPPER;
    }
    hold(clipper);
    write(to, face_of(clipper, CLIPPER_FACE));
    OK
}
//= i32 IDirectDrawSurface_SetClipper|IDirectDrawSurface2_SetClipper|IDirectDrawSurface3_SetClipper|IDirectDrawSurface4_SetClipper|IDirectDrawSurface7_SetClipper(ptr, ptr) = x_surface_SetClipper
#[no_mangle]
pub extern "C" fn x_surface_SetClipper(this: u32, clipper: u32) -> u32 {
    let clipper = behind(clipper);
    let Some(s) = surface(behind(this)) else { return INVALID };
    hold(clipper);
    release(std::mem::replace(&mut s.clipper, clipper));
    OK
}
// `DDCKEY_DESTBLT` 2, `DESTOVERLAY` 4, `SRCBLT` 8, `SRCOVERLAY` 0x10.
fn key_of(flags: u32) -> Option<usize> {
    [4, 2, 0x10, 8].iter().position(|&f| flags & f != 0)
}
//= i32 IDirectDrawSurface_GetColorKey|IDirectDrawSurface2_GetColorKey|IDirectDrawSurface3_GetColorKey|IDirectDrawSurface4_GetColorKey|IDirectDrawSurface7_GetColorKey(ptr, i32, ptr) = x_surface_GetColorKey
#[no_mangle]
pub extern "C" fn x_surface_GetColorKey(this: u32, flags: u32, to: u32) -> u32 {
    let (Some(s), Some(k)) = (surface(behind(this)), key_of(flags)) else { return INVALID };
    if to == 0 {
        return INVALID;
    }
    if s.keyed & 1 << k == 0 {
        return NOCOLORKEY;
    }
    write(to, s.keys[k]);
    OK
}
//= i32 IDirectDrawSurface_SetColorKey|IDirectDrawSurface2_SetColorKey|IDirectDrawSurface3_SetColorKey|IDirectDrawSurface4_SetColorKey|IDirectDrawSurface7_SetColorKey(ptr, i32, ptr) = x_surface_SetColorKey
#[no_mangle]
pub extern "C" fn x_surface_SetColorKey(this: u32, flags: u32, key: u32) -> u32 {
    let (Some(s), Some(k)) = (surface(behind(this)), key_of(flags)) else { return INVALID };
    if key == 0 {
        s.keyed &= !(1 << k);
        return OK;
    }
    let low: u32 = read(key);
    s.keys[k] = [low, if flags & 1 != 0 { read(key + 4) } else { low }];
    s.keyed |= 1 << k;
    OK
}
// GDI draws straight on the surface's own memory.
//= i32 IDirectDrawSurface_GetDC|IDirectDrawSurface2_GetDC|IDirectDrawSurface3_GetDC|IDirectDrawSurface4_GetDC|IDirectDrawSurface7_GetDC(ptr, ptr) = x_surface_GetDC
#[no_mangle]
pub extern "C" fn x_surface_GetDC(this: u32, to: u32) -> u32 {
    write(to, 0u32);
    let Some(s) = surface(behind(this)) else { return INVALID };
    if s.dc != 0 {
        return DCTAKEN;
    }
    if s.format.bytes() == 0 {
        return UNSUPPORTED;
    }
    crate::d3dim::sync(behind(this));
    let colors = if s.format.bits == 8 {
        let palette = entries(palette_of(s)).map(|c| &*c);
        (0..256).map(|i| entry_color(palette, i)).collect()
    } else {
        Vec::new()
    };
    let f = s.format;
    s.bitmap = gdi::borrow(gdi::surface::Surface {
        top: s.bits,
        stride: s.pitch as i32,
        width: s.width as i32,
        height: s.height as i32,
        bpp: f.bytes() * 8,
        masks: [f.red, f.green, f.blue],
        colors,
    });
    s.dc = gdi::x_CreateCompatibleDC(0);
    gdi::x_SelectObject(s.dc, s.bitmap);
    write(to, s.dc);
    OK
}
//= i32 IDirectDrawSurface_ReleaseDC|IDirectDrawSurface2_ReleaseDC|IDirectDrawSurface3_ReleaseDC|IDirectDrawSurface4_ReleaseDC|IDirectDrawSurface7_ReleaseDC(ptr, i32) = x_surface_ReleaseDC
#[no_mangle]
pub extern "C" fn x_surface_ReleaseDC(this: u32, dc: u32) -> u32 {
    let id = behind(this);
    if surface(id).is_none_or(|s| s.dc == 0 || s.dc != dc) {
        return NODC;
    }
    close_dc(id);
    changed(id);
    OK
}
//= i32 IDirectDrawSurface_GetOverlayPosition|IDirectDrawSurface2_GetOverlayPosition|IDirectDrawSurface3_GetOverlayPosition|IDirectDrawSurface4_GetOverlayPosition|IDirectDrawSurface7_GetOverlayPosition(ptr, ptr, ptr) = x_surface_GetOverlayPosition
#[no_mangle]
pub extern "C" fn x_surface_GetOverlayPosition(this: u32, x: u32, y: u32) -> u32 {
    let Some(s) = surface(behind(this)).filter(|s| s.caps & OVERLAY != 0) else { return NOTOVERLAY };
    write(x, s.at.0);
    write(y, s.at.1);
    OK
}
//= i32 IDirectDrawSurface_SetOverlayPosition|IDirectDrawSurface2_SetOverlayPosition|IDirectDrawSurface3_SetOverlayPosition|IDirectDrawSurface4_SetOverlayPosition|IDirectDrawSurface7_SetOverlayPosition(ptr, i32, i32) = x_surface_SetOverlayPosition
#[no_mangle]
pub extern "C" fn x_surface_SetOverlayPosition(this: u32, x: i32, y: i32) -> u32 {
    let Some(s) = surface(behind(this)).filter(|s| s.caps & OVERLAY != 0) else { return NOTOVERLAY };
    s.to = Rect { left: x, top: y, right: x.saturating_add(s.to.width()), bottom: y.saturating_add(s.to.height()) };
    s.at = (x, y);
    if s.visible {
        show(s.on);
    }
    OK
}
//= i32 IDirectDrawSurface_UpdateOverlay|IDirectDrawSurface2_UpdateOverlay|IDirectDrawSurface3_UpdateOverlay|IDirectDrawSurface4_UpdateOverlay|IDirectDrawSurface7_UpdateOverlay(ptr, ptr, ptr, ptr, i32, ptr) = x_surface_UpdateOverlay
#[no_mangle]
pub extern "C" fn x_surface_UpdateOverlay(this: u32, from: u32, on: u32, to: u32, flags: u32, fx: u32) -> u32 {
    let Some(s) = surface(behind(this)).filter(|s| s.caps & OVERLAY != 0) else { return NOTOVERLAY };
    let (was, under) = (s.on, behind(on));
    if flags & 0x200 != 0 {
        // Hide.
        s.visible = false;
        show(was);
        return OK;
    }
    if surface(under).is_some() {
        s.on = under;
    }
    let (Some(source), Some(on)) = (image(behind(this)), image(s.on)) else { return INVALID };
    s.from = Rect::or(from, source.whole());
    s.to = Rect::or(to, on.whole());
    s.at = (s.to.left, s.to.top);
    // Keys: `DDOVERLAYFX` has that of what is under at 8, its own at 10, and the
    // effects at 12, of which the two mirrorings are kept in the flags.
    s.over_flags = flags & !0x6000_0000;
    s.over_blend = blend_of(flags, fx, [1, 4, 6, 2, 5, 7]);
    if fx != 0 {
        if flags & 0x800 != 0 {
            s.over_keys[0] = read(fx + 32);
        }
        if flags & 0x2000 != 0 {
            s.over_keys[1] = read(fx + 40);
        }
        if flags & 0x8_0000 != 0 {
            let effects: u32 = read(fx + 48);
            s.over_flags |= if effects & 2 != 0 { 0x4000_0000 } else { 0 } | if effects & 4 != 0 { 0x2000_0000 } else { 0 };
        }
    }
    if flags & 0x4000 != 0 {
        // Show.
        if !s.visible {
            s.order = all().orders.0;
            all().orders.0 += 1;
        }
        s.visible = true;
    }
    if was != s.on {
        show(was);
    }
    if s.visible {
        show(s.on);
    }
    OK
}
//= i32 IDirectDrawSurface_UpdateOverlayDisplay|IDirectDrawSurface2_UpdateOverlayDisplay|IDirectDrawSurface3_UpdateOverlayDisplay|IDirectDrawSurface4_UpdateOverlayDisplay|IDirectDrawSurface7_UpdateOverlayDisplay(ptr, i32) = x_surface_UpdateOverlayDisplay
#[no_mangle]
pub extern "C" fn x_surface_UpdateOverlayDisplay(this: u32, _flags: u32) -> u32 {
    let Some(s) = surface(behind(this)).filter(|s| s.caps & OVERLAY != 0) else { return NOTOVERLAY };
    if s.visible {
        show(s.on);
    }
    OK
}
// `DDOVERZ`: to the front 0, to the back 1, one forward 2, one back 3, before 4
// or behind 5 another.
//= i32 IDirectDrawSurface_UpdateOverlayZOrder|IDirectDrawSurface2_UpdateOverlayZOrder|IDirectDrawSurface3_UpdateOverlayZOrder|IDirectDrawSurface4_UpdateOverlayZOrder|IDirectDrawSurface7_UpdateOverlayZOrder(ptr, i32, ptr) = x_surface_UpdateOverlayZOrder
#[no_mangle]
pub extern "C" fn x_surface_UpdateOverlayZOrder(this: u32, flags: u32, other: u32) -> u32 {
    let (id, other) = (behind(this), behind(other));
    let Some(s) = surface(id).filter(|s| s.caps & OVERLAY != 0) else { return NOTOVERLAY };
    let orders = &mut all().orders;
    match flags {
        0 => (s.order, orders.0) = (orders.0, orders.0 + 1),
        1 => (s.order, orders.1) = (orders.1, orders.1 - 1),
        4 | 5 => s.order = surface(other).map_or(s.order, |o| o.order),
        _ => {}
    }
    if s.on == 0 {
        return OK;
    }
    let mut found = overlays_on(s.on);
    let n = found.len();
    if let Some(at) = found.iter().position(|&o| o == id) {
        let with = match flags {
            2 => (at + 1 < n).then_some(at + 1),
            3 => at.checked_sub(1),
            4 => found.iter().position(|&o| o == other).filter(|&i| i > at),
            5 => found.iter().position(|&o| o == other).filter(|&i| i < at),
            _ => None,
        };
        if let Some(with) = with {
            let moved = found.remove(at);
            found.insert(with, moved);
            for (i, &o) in found.iter().enumerate() {
                if let Some(o) = surface(o) {
                    o.order = i as i32 + 1;
                }
            }
            all().orders.0 = all().orders.0.max(n as i32 + 1);
        }
    }
    show(s.on);
    OK
}
//= i32 IDirectDrawSurface_AddOverlayDirtyRect|IDirectDrawSurface2_AddOverlayDirtyRect|IDirectDrawSurface3_AddOverlayDirtyRect|IDirectDrawSurface4_AddOverlayDirtyRect|IDirectDrawSurface7_AddOverlayDirtyRect(ptr, ptr) = x_surface_AddOverlayDirtyRect
#[no_mangle]
pub extern "C" fn x_surface_AddOverlayDirtyRect(_this: u32, _rect: u32) -> u32 {
    OK
}

//= i32 IDirectDrawSurface_GetPalette|IDirectDrawSurface2_GetPalette|IDirectDrawSurface3_GetPalette|IDirectDrawSurface4_GetPalette|IDirectDrawSurface7_GetPalette(ptr, ptr) = x_surface_GetPalette
#[no_mangle]
pub extern "C" fn x_surface_GetPalette(this: u32, to: u32) -> u32 {
    write(to, 0u32);
    let palette = surface(behind(this)).map_or(0, |s| s.palette);
    if palette == 0 {
        return NOPALETTE;
    }
    hold(palette);
    write(to, face_of(palette, PALETTE_FACE));
    OK
}
//= i32 IDirectDrawSurface_SetPalette|IDirectDrawSurface2_SetPalette|IDirectDrawSurface3_SetPalette|IDirectDrawSurface4_SetPalette|IDirectDrawSurface7_SetPalette(ptr, ptr) = x_surface_SetPalette
#[no_mangle]
pub extern "C" fn x_surface_SetPalette(this: u32, palette: u32) -> u32 {
    let (id, palette) = (behind(this), behind(palette));
    let Some(s) = surface(id) else { return INVALID };
    hold(palette);
    release(std::mem::replace(&mut s.palette, palette));
    changed(id);
    OK
}
//= i32 IDirectDrawSurface_GetPixelFormat|IDirectDrawSurface2_GetPixelFormat|IDirectDrawSurface3_GetPixelFormat|IDirectDrawSurface4_GetPixelFormat|IDirectDrawSurface7_GetPixelFormat(ptr, ptr) = x_surface_GetPixelFormat
#[no_mangle]
pub extern "C" fn x_surface_GetPixelFormat(this: u32, to: u32) -> u32 {
    let Some(s) = surface(behind(this)) else { return INVALID };
    s.format.write(to);
    OK
}
//= i32 IDirectDrawSurface_GetSurfaceDesc|IDirectDrawSurface2_GetSurfaceDesc|IDirectDrawSurface3_GetSurfaceDesc|IDirectDrawSurface4_GetSurfaceDesc|IDirectDrawSurface7_GetSurfaceDesc(ptr, ptr) = x_surface_GetSurfaceDesc
#[no_mangle]
pub extern "C" fn x_surface_GetSurfaceDesc(this: u32, to: u32) -> u32 {
    if to == 0 {
        return INVALID;
    }
    describe(behind(this), to);
    OK
}
//= i32 IDirectDrawSurface_Initialize|IDirectDrawSurface2_Initialize|IDirectDrawSurface3_Initialize|IDirectDrawSurface4_Initialize|IDirectDrawSurface7_Initialize(ptr, ptr, ptr) = x_surface_Initialize
#[no_mangle]
pub extern "C" fn x_surface_Initialize(_this: u32, _draw: u32, _what: u32) -> u32 {
    ALREADY
}
//= i32 IDirectDrawSurface_IsLost|IDirectDrawSurface2_IsLost|IDirectDrawSurface3_IsLost|IDirectDrawSurface4_IsLost|IDirectDrawSurface7_IsLost(ptr) = x_surface_Restore
//= i32 IDirectDrawSurface_Restore|IDirectDrawSurface2_Restore|IDirectDrawSurface3_Restore|IDirectDrawSurface4_Restore|IDirectDrawSurface7_Restore(ptr) = x_surface_Restore
#[no_mangle]
pub extern "C" fn x_surface_Restore(_this: u32) -> u32 {
    OK
}
//= i32 IDirectDrawSurface_Lock|IDirectDrawSurface2_Lock|IDirectDrawSurface3_Lock|IDirectDrawSurface4_Lock|IDirectDrawSurface7_Lock(ptr, ptr, ptr, i32, i32) = x_surface_Lock
#[no_mangle]
pub extern "C" fn x_surface_Lock(this: u32, rect: u32, to: u32, _flags: u32, _event: u32) -> u32 {
    let id = behind(this);
    let Some(s) = surface(id).filter(|_| to != 0) else { return INVALID };
    crate::d3dim::sync(id);
    describe(id, to);
    let mut at = s.bits;
    if rect != 0 {
        let r = Rect::read(rect);
        let size = if s.format.packed() { 2 } else if s.format.planar() { 1 } else { s.format.bytes() };
        at = at.wrapping_add((r.top as u32).wrapping_mul(s.pitch)).wrapping_add((r.left as u32).wrapping_mul(size));
    }
    write(to + 4, read::<u32>(to + 4) | 0x800);
    write(to + 36, at);
    s.locked = true;
    OK
}
//= i32 IDirectDrawSurface_Unlock|IDirectDrawSurface2_Unlock|IDirectDrawSurface3_Unlock|IDirectDrawSurface4_Unlock|IDirectDrawSurface7_Unlock(ptr, ptr) = x_surface_Unlock
#[no_mangle]
pub extern "C" fn x_surface_Unlock(this: u32, _what: u32) -> u32 {
    let id = behind(this);
    let Some(s) = surface(id).filter(|s| s.locked) else { return NOTLOCKED };
    s.locked = false;
    changed(id);
    OK
}
//= i32 IDirectDrawSurface2_GetDDInterface|IDirectDrawSurface3_GetDDInterface|IDirectDrawSurface4_GetDDInterface|IDirectDrawSurface7_GetDDInterface(ptr, ptr) = x_surface_GetDDInterface
#[no_mangle]
pub extern "C" fn x_surface_GetDDInterface(this: u32, to: u32) -> u32 {
    write(to, 0u32);
    let d = surface(behind(this)).map_or(0, |s| s.draw);
    if draw(d).is_none() {
        return INVALID;
    }
    hold(d);
    let which = match surface_face(this) {
        SURFACE7 => DRAW7,
        SURFACE4 => DRAW4,
        _ => DRAW1,
    };
    write(to, face_of(d, which));
    OK
}
//= i32 IDirectDrawSurface3_SetSurfaceDesc|IDirectDrawSurface4_SetSurfaceDesc|IDirectDrawSurface7_SetSurfaceDesc(ptr, ptr, i32) = x_surface_SetSurfaceDesc
#[no_mangle]
pub extern "C" fn x_surface_SetSurfaceDesc(this: u32, what: u32, _flags: u32) -> u32 {
    let Some(s) = surface(behind(this)) else { return INVALID };
    let w = |at: u32| read::<u32>(what + at);
    let flags = w(4);
    if flags & 4 != 0 {
        s.width = w(12);
    }
    if flags & 2 != 0 {
        s.height = w(8);
    }
    if flags & 0x1000 != 0 {
        s.format = Format::read(what + 72);
    }
    if flags & 8 != 0 {
        s.pitch = w(16);
    }
    s.size = s.pitch.saturating_mul(s.format.rows(s.height));
    if flags & 0x800 != 0 {
        if s.own_bits {
            free(s.bits);
        }
        (s.bits, s.own_bits) = (w(36), false);
    }
    OK
}
fn private(s: &Surface, tag: u32) -> Option<usize> {
    let tag = bytes(tag, 16);
    s.private.iter().position(|p| p.0 == *tag)
}
//= i32 IDirectDrawSurface4_FreePrivateData|IDirectDrawSurface7_FreePrivateData(ptr, ptr) = x_surface_FreePrivateData
#[no_mangle]
pub extern "C" fn x_surface_FreePrivateData(this: u32, tag: u32) -> u32 {
    let Some(s) = surface(behind(this)) else { return INVALID };
    let Some(at) = private(s, tag) else { return NOTFOUND };
    s.private.remove(at);
    OK
}
//= i32 IDirectDrawSurface4_SetPrivateData|IDirectDrawSurface7_SetPrivateData(ptr, ptr, ptr, i32, i32) = x_surface_SetPrivateData
#[no_mangle]
pub extern "C" fn x_surface_SetPrivateData(this: u32, tag: u32, data: u32, size: u32, flags: u32) -> u32 {
    x_surface_FreePrivateData(this, tag);
    let Some(s) = surface(behind(this)) else { return INVALID };
    // A pointer to an object is kept as the pointer.
    let value = if flags & 1 != 0 { data.to_le_bytes().to_vec() } else { bytes(data, size).to_vec() };
    let mut name = [0; 16];
    name.copy_from_slice(bytes(tag, 16));
    s.private.push((name, value));
    OK
}
//= i32 IDirectDrawSurface4_GetPrivateData|IDirectDrawSurface7_GetPrivateData(ptr, ptr, ptr, ptr) = x_surface_GetPrivateData
#[no_mangle]
pub extern "C" fn x_surface_GetPrivateData(this: u32, tag: u32, to: u32, room: u32) -> u32 {
    let Some(s) = surface(behind(this)) else { return INVALID };
    let Some(at) = private(s, tag) else { return NOTFOUND };
    let value = &s.private[at].1;
    let have: u32 = read(room);
    write(room, value.len() as u32);
    if have < value.len() as u32 {
        return MOREDATA;
    }
    bytes(to, value.len() as u32).copy_from_slice(value);
    OK
}
//= i32 IDirectDrawSurface4_GetUniquenessValue|IDirectDrawSurface7_GetUniquenessValue(ptr, ptr) = x_surface_GetUniquenessValue
#[no_mangle]
pub extern "C" fn x_surface_GetUniquenessValue(this: u32, to: u32) -> u32 {
    let Some(s) = surface(behind(this)) else { return INVALID };
    write(to, s.uniqueness);
    OK
}
//= i32 IDirectDrawSurface4_ChangeUniquenessValue|IDirectDrawSurface7_ChangeUniquenessValue(ptr) = x_surface_ChangeUniquenessValue
#[no_mangle]
pub extern "C" fn x_surface_ChangeUniquenessValue(this: u32) -> u32 {
    let Some(s) = surface(behind(this)) else { return INVALID };
    s.uniqueness = s.uniqueness.wrapping_add(1);
    OK
}
//= i32 IDirectDrawSurface7_SetPriority(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirectDrawSurface7_SetPriority(this: u32, v: u32) -> u32 {
    let Some(s) = surface(behind(this)) else { return INVALID };
    s.priority = v;
    OK
}
//= i32 IDirectDrawSurface7_GetPriority(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectDrawSurface7_GetPriority(this: u32, to: u32) -> u32 {
    let Some(s) = surface(behind(this)) else { return INVALID };
    write(to, s.priority);
    OK
}
//= i32 IDirectDrawSurface7_SetLOD(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirectDrawSurface7_SetLOD(this: u32, v: u32) -> u32 {
    let Some(s) = surface(behind(this)) else { return INVALID };
    s.lod = v;
    OK
}
//= i32 IDirectDrawSurface7_GetLOD(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectDrawSurface7_GetLOD(this: u32, to: u32) -> u32 {
    let Some(s) = surface(behind(this)) else { return INVALID };
    write(to, s.lod);
    OK
}

// ---- Color and gamma controls --------------------------------------------------

//= i32 IDirectDrawColorControl_GetColorControls(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectDrawColorControl_GetColorControls(_this: u32, to: u32) -> u32 {
    write(to, all().colors);
    OK
}
//= i32 IDirectDrawColorControl_SetColorControls(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectDrawColorControl_SetColorControls(_this: u32, from: u32) -> u32 {
    (1..10).for_each(|i| all().colors[i] = read(from + 4 * i as u32));
    OK
}
//= i32 IDirectDrawGammaControl_GetGammaRamp(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectDrawGammaControl_GetGammaRamp(_this: u32, _flags: u32, to: u32) -> u32 {
    let a = all();
    if !a.ramp_set {
        a.ramp = [std::array::from_fn(|i| i as u16 * 257); 3];
        a.ramp_set = true;
    }
    write(to, a.ramp);
    OK
}
//= i32 IDirectDrawGammaControl_SetGammaRamp(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectDrawGammaControl_SetGammaRamp(this: u32, _flags: u32, from: u32) -> u32 {
    let a = all();
    a.ramp = read(from);
    a.ramp_set = true;
    a.ramp_used = a.ramp.iter().any(|c| c.iter().enumerate().any(|(i, &v)| (v >> 8) as usize != i));
    // It is of the screen: what is there now changes at once.
    let d = surface(behind(this)).map_or(0, |s| s.draw);
    if let Some(d) = draw(d) {
        show(d.primary);
    }
    OK
}

// ---- Palettes ------------------------------------------------------------------

fn new_palette(caps: u32, from: u32) -> u32 {
    let mut colors: Colors = Box::new([0; 256]);
    if from != 0 {
        let n = if caps & 1 != 0 { 16 } else if caps & 2 != 0 { 4 } else if caps & 0x100 != 0 { 2 } else { 256 };
        colors.iter_mut().take(n).enumerate().for_each(|(i, c)| *c = read(from + 4 * i as u32));
    }
    add(Body::Palette { caps, entries: colors })
}
//= i32 IDirectDrawPalette_GetCaps(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectDrawPalette_GetCaps(this: u32, to: u32) -> u32 {
    let Some(Object { body: Body::Palette { caps, .. }, .. }) = all().objects.get(&behind(this)) else { return INVALID };
    write(to, *caps);
    OK
}
//= i32 IDirectDrawPalette_GetEntries(ptr, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectDrawPalette_GetEntries(this: u32, _flags: u32, from: u32, count: u32, to: u32) -> u32 {
    let Some(colors) = entries(behind(this)) else { return INVALID };
    if from > 256 || count > 256 - from {
        return INVALID;
    }
    (0..count).for_each(|i| write(to + 4 * i, colors[(from + i) as usize]));
    OK
}
//= i32 IDirectDrawPalette_SetEntries(ptr, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectDrawPalette_SetEntries(this: u32, _flags: u32, from: u32, count: u32, new: u32) -> u32 {
    let id = behind(this);
    let Some(colors) = entries(id) else { return INVALID };
    if from > 256 || count > 256 - from {
        return INVALID;
    }
    (0..count).for_each(|i| colors[(from + i) as usize] = read(new + 4 * i));
    if let Some(s) = surfaces(0).into_iter().find(|&s| surface(s).is_some_and(|s| s.caps & PRIMARY != 0 && s.palette == id)) {
        show(s);
    }
    OK
}
//= i32 IDirectDrawPalette_Initialize(ptr, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectDrawPalette_Initialize(_this: u32, _draw: u32, _flags: u32, _entries: u32) -> u32 {
    ALREADY
}

// ---- Clippers ------------------------------------------------------------------

fn new_clipper(to: u32) -> u32 {
    let id = add(Body::Clipper { window: 0, region: Vec::new() });
    write(to, face_of(id, CLIPPER_FACE));
    OK
}
fn clipper(face: u32) -> Option<(&'static mut u32, &'static mut Vec<u8>)> {
    match all().objects.get_mut(&behind(face)) {
        Some(Object { body: Body::Clipper { window, region }, .. }) => Some((window, region)),
        _ => None,
    }
}
//= i32 DirectDrawCreateClipper(i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_DirectDrawCreateClipper(_flags: u32, to: u32, _outer: u32) -> u32 {
    new_clipper(to)
}
//= i32 IDirectDrawClipper_GetClipList(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectDrawClipper_GetClipList(this: u32, _within: u32, to: u32, size: u32) -> u32 {
    let Some((&mut window, region)) = clipper(this) else { return INVALID };
    if size == 0 {
        return INVALID;
    }
    if window == 0 {
        if region.is_empty() {
            return NOCLIPLIST;
        }
        if to != 0 && read::<u32>(size) >= region.len() as u32 {
            bytes(to, region.len() as u32).copy_from_slice(region);
        }
        write(size, region.len() as u32);
        return OK;
    }
    if to == 0 {
        write(size, 48u32);
        return OK;
    }
    if read::<u32>(size) < 48 {
        return TOOSMALL;
    }
    // `RGNDATA` of one rectangle, the window's, which is at the screen's corner.
    let (w, h) = user::size_of(window);
    let r = [0, 0, w, h];
    write(to, [32u32, 1, 1, 16]);
    write(to + 16, r);
    write(to + 32, r);
    write(size, 48u32);
    OK
}
//= i32 IDirectDrawClipper_GetHWnd(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectDrawClipper_GetHWnd(this: u32, to: u32) -> u32 {
    let Some((&mut window, _)) = clipper(this) else { return INVALID };
    write(to, window);
    OK
}
//= i32 IDirectDrawClipper_Initialize(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirectDrawClipper_Initialize(_this: u32, _draw: u32, _flags: u32) -> u32 {
    ALREADY
}
//= i32 IDirectDrawClipper_IsClipListChanged(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectDrawClipper_IsClipListChanged(_this: u32, to: u32) -> u32 {
    write(to, 0u32);
    OK
}
//= i32 IDirectDrawClipper_SetClipList(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirectDrawClipper_SetClipList(this: u32, from: u32, _flags: u32) -> u32 {
    let Some((_, region)) = clipper(this) else { return INVALID };
    region.clear();
    if from != 0 {
        let length = 32 + 16 * read::<u32>(from + 8).min(0x1_0000);
        region.extend_from_slice(bytes(from, length));
    }
    OK
}
//= i32 IDirectDrawClipper_SetHWnd(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirectDrawClipper_SetHWnd(this: u32, _flags: u32, to: u32) -> u32 {
    let Some((window, _)) = clipper(this) else { return INVALID };
    *window = to;
    OK
}

// ---- DirectDraw ----------------------------------------------------------------

fn create(which: usize, to: u32) -> u32 {
    let id = add(Body::Draw(Draw::default()));
    write(to, face_of(id, which));
    OK
}
//= i32 DirectDrawCreate(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_DirectDrawCreate(_which: u32, to: u32, _outer: u32) -> u32 {
    create(DRAW1, to)
}
//= i32 DirectDrawCreateEx(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_DirectDrawCreateEx(_which: u32, to: u32, _iid: u32, _outer: u32) -> u32 {
    create(DRAW7, to)
}
/// For `CoCreateInstance`: of DirectDraw, or else of a clipper. `None` if the
/// class is neither.
pub fn instance(class: u32, iid: u32, to: u32) -> Option<u32> {
    let id = match class {
        0xd7b7_0ee0 | 0x3c30_5196 => add(Body::Draw(Draw::default())),
        0x5938_17a0 => add(Body::Clipper { window: 0, region: Vec::new() }),
        _ => return None,
    };
    let result = query(id, iid, to);
    release(id);
    Some(result)
}

// The one display: its GUID is none, its names these.
fn enumerate_driver(callback: u32, context: u32, wide: bool) -> u32 {
    let text = ["Primary Display Driver", "display"].map(|t| {
        let units: Vec<u8> = if wide {
            t.bytes().chain([0]).flat_map(|c| [c, 0]).collect()
        } else {
            t.bytes().chain([0]).collect()
        };
        let p = alloc(units.len() as u32);
        bytes(p, units.len() as u32).copy_from_slice(&units);
        p
    });
    // The `Ex` callbacks have a fifth argument, the monitor, which is 0 for this
    // one.
    core::call(callback, &[0, text[0], text[1], context, 0]);
    text.into_iter().for_each(free);
    OK
}
//= i32 DirectDrawEnumerateA(i32, i32)
#[no_mangle]
pub extern "C" fn x_DirectDrawEnumerateA(callback: u32, context: u32) -> u32 {
    enumerate_driver(callback, context, false)
}
//= i32 DirectDrawEnumerateW(i32, i32)
#[no_mangle]
pub extern "C" fn x_DirectDrawEnumerateW(callback: u32, context: u32) -> u32 {
    enumerate_driver(callback, context, true)
}
//= i32 DirectDrawEnumerateExA(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_DirectDrawEnumerateExA(callback: u32, context: u32, _flags: u32) -> u32 {
    enumerate_driver(callback, context, false)
}
//= i32 DirectDrawEnumerateExW(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_DirectDrawEnumerateExW(callback: u32, context: u32, _flags: u32) -> u32 {
    enumerate_driver(callback, context, true)
}

//= i32 IDirectDraw_Compact|IDirectDraw2_Compact|IDirectDraw4_Compact|IDirectDraw7_Compact(ptr) = x_draw_Nothing
//= i32 IDirectDraw_FlipToGDISurface|IDirectDraw2_FlipToGDISurface|IDirectDraw4_FlipToGDISurface|IDirectDraw7_FlipToGDISurface(ptr) = x_draw_Nothing
//= i32 IDirectDraw4_RestoreAllSurfaces|IDirectDraw7_RestoreAllSurfaces(ptr) = x_draw_Nothing
//= i32 IDirectDraw4_TestCooperativeLevel|IDirectDraw7_TestCooperativeLevel(ptr) = x_draw_Nothing
#[no_mangle]
pub extern "C" fn x_draw_Nothing(_this: u32) -> u32 {
    OK
}
//= i32 IDirectDraw_CreateClipper|IDirectDraw2_CreateClipper|IDirectDraw4_CreateClipper|IDirectDraw7_CreateClipper(ptr, i32, ptr, ptr) = x_draw_CreateClipper
#[no_mangle]
pub extern "C" fn x_draw_CreateClipper(_this: u32, _flags: u32, to: u32, _outer: u32) -> u32 {
    new_clipper(to)
}
//= i32 IDirectDraw_CreatePalette|IDirectDraw2_CreatePalette|IDirectDraw4_CreatePalette|IDirectDraw7_CreatePalette(ptr, i32, ptr, ptr, ptr) = x_draw_CreatePalette
#[no_mangle]
pub extern "C" fn x_draw_CreatePalette(_this: u32, flags: u32, colors: u32, to: u32, _outer: u32) -> u32 {
    let id = new_palette(flags, colors);
    write(to, face_of(id, PALETTE_FACE));
    OK
}
fn surface_for(which: usize) -> usize {
    match which {
        DRAW7 => SURFACE7,
        DRAW4 => SURFACE4,
        _ => SURFACE1,
    }
}
//= i32 IDirectDraw_CreateSurface|IDirectDraw2_CreateSurface|IDirectDraw4_CreateSurface|IDirectDraw7_CreateSurface(ptr, ptr, ptr, ptr) = x_draw_CreateSurface
#[no_mangle]
pub extern "C" fn x_draw_CreateSurface(this: u32, what: u32, to: u32, _outer: u32) -> u32 {
    write(to, 0u32);
    match create_surface(behind(this), what) {
        Ok(id) => {
            write(to, face_of(id, surface_for(draw_face(this))));
            OK
        }
        Err(e) => e,
    }
}
// The copy has the same memory.
//= i32 IDirectDraw_DuplicateSurface|IDirectDraw2_DuplicateSurface|IDirectDraw4_DuplicateSurface|IDirectDraw7_DuplicateSurface(ptr, ptr, ptr) = x_draw_DuplicateSurface
#[no_mangle]
pub extern "C" fn x_draw_DuplicateSurface(this: u32, from: u32, to: u32) -> u32 {
    let Some(s) = surface(behind(from)) else { return INVALID };
    let Some(id) = surface_new(behind(this), s.width, s.height, s.format, s.caps) else { return NOMEMORY };
    let Some(c) = surface(id) else { return NOMEMORY };
    free(c.bits);
    (c.bits, c.own_bits, c.pitch, c.keys, c.keyed) = (s.bits, false, s.pitch, s.keys, s.keyed);
    write(to, face_of(id, surface_face(from)));
    OK
}

// ---- The display ---------------------------------------------------------------

const SIZES: [(u32, u32); 9] =
    [(640, 480), (800, 600), (1024, 768), (1152, 864), (1280, 720), (1280, 960), (1280, 1024), (1600, 1200), (1920, 1080)];

fn describe_mode(to: u32, size: u32, mode: (u32, u32, u32, u32)) {
    bytes(to, size).fill(0);
    let format = format_of(mode.2);
    for (at, v) in [(0, size), (4, 2 | 4 | 8 | 0x1000 | 0x4_0000), (8, mode.1), (12, mode.0), (16, format.pitch(mode.0)), (24, mode.3)] {
        write(to + at, v);
    }
    format.write(to + 72);
}
//= i32 IDirectDraw_EnumDisplayModes|IDirectDraw2_EnumDisplayModes|IDirectDraw4_EnumDisplayModes|IDirectDraw7_EnumDisplayModes(ptr, i32, ptr, i32, i32) = x_draw_EnumDisplayModes
#[no_mangle]
pub extern "C" fn x_draw_EnumDisplayModes(this: u32, _flags: u32, like: u32, context: u32, callback: u32) -> u32 {
    let size = if draw_face(this) >= DRAW4 { DESC2 } else { DESC1 };
    let d = alloc(DESC2);
    'sizes: for (width, height) in SIZES {
        for bits in [8, 16, 32] {
            if like != 0 {
                let w = |at: u32| read::<u32>(like + at);
                let flags = w(4);
                if flags & 4 != 0 && w(12) != width || flags & 2 != 0 && w(8) != height || flags & 0x1000 != 0 && w(84) != bits {
                    continue;
                }
            }
            describe_mode(d, size, (width, height, bits, 60));
            if core::call(callback, &[d, context]) == 0 {
                break 'sizes;
            }
        }
    }
    free(d);
    OK
}
//= i32 IDirectDraw_EnumSurfaces|IDirectDraw2_EnumSurfaces|IDirectDraw4_EnumSurfaces|IDirectDraw7_EnumSurfaces(ptr, i32, ptr, i32, i32) = x_draw_EnumSurfaces
#[no_mangle]
pub extern "C" fn x_draw_EnumSurfaces(this: u32, flags: u32, _like: u32, context: u32, callback: u32) -> u32 {
    // Those that exist; what could be made is not listed.
    if flags & 8 != 0 || flags & 2 == 0 {
        let which = surface_for(draw_face(this));
        for id in surfaces(behind(this)) {
            if !enumerate_one(id, which, callback, context) {
                break;
            }
        }
    }
    OK
}
// `DDCAPS`.
fn capabilities(to: u32) {
    let size: u32 = read(to);
    if !(8..=512).contains(&size) {
        return;
    }
    let mut c = [0u32; 128];
    c[0] = size;
    // Blit, stretch, video formats, color fill, color key, depth fill; overlays,
    // stretched and of video formats; alpha.
    c[1] = 0x40 | 0x200 | 0x100 | 0x0400_0000 | 0x0040_0000 | 0x8000_0000 | 0x800 | 0x2000 | 0x4000 | 0x0080_0000;
    c[2] = 0x0008_0000; // works in a window
    c[3] = 0x1 | 0x200 | 0x10 | 0x2000; // color keys for blits and overlays
    c[4] = 0x0000_ff00; // stretching and mirroring
    c[5] = 0x3ff; // alpha, of every kind, at any depth
    c[6] = 4 | 0x40; // 8-bit palettes
    c[8..14].fill(0x7800);
    c[14] = 0x400 | 0x200 | 0x100; // depth of 16, 24 and 32 bits
    (c[15], c[16]) = (VIDEO_MEMORY, VIDEO_MEMORY);
    // Overlays: how many, and how far stretched.
    (c[17], c[19], c[34], c[35]) = (32, 7, 1, 20000);
    (0..size / 4).for_each(|i| write(to + 4 * i, c[i as usize]));
}
//= i32 IDirectDraw_GetCaps|IDirectDraw2_GetCaps|IDirectDraw4_GetCaps|IDirectDraw7_GetCaps(ptr, ptr, ptr) = x_draw_GetCaps
#[no_mangle]
pub extern "C" fn x_draw_GetCaps(_this: u32, driver: u32, emulated: u32) -> u32 {
    [driver, emulated].into_iter().filter(|&to| to != 0).for_each(capabilities);
    OK
}
//= i32 IDirectDraw_GetDisplayMode|IDirectDraw2_GetDisplayMode|IDirectDraw4_GetDisplayMode|IDirectDraw7_GetDisplayMode(ptr, ptr) = x_draw_GetDisplayMode
#[no_mangle]
pub extern "C" fn x_draw_GetDisplayMode(this: u32, to: u32) -> u32 {
    describe_mode(to, if draw_face(this) >= DRAW4 { DESC2 } else { DESC1 }, all().mode);
    OK
}
//= i32 IDirectDraw_GetFourCCCodes|IDirectDraw2_GetFourCCCodes|IDirectDraw4_GetFourCCCodes|IDirectDraw7_GetFourCCCodes(ptr, ptr, ptr) = x_draw_GetFourCCCodes
#[no_mangle]
pub extern "C" fn x_draw_GetFourCCCodes(_this: u32, count: u32, to: u32) -> u32 {
    let codes = [code(b"DXT1"), code(b"DXT3"), code(b"DXT5"), YUY2, UYVY, YVYU, YV12];
    if to != 0 {
        codes.iter().take(read::<u32>(count) as usize).enumerate().for_each(|(i, c)| write(to + 4 * i as u32, *c));
    }
    write(count, codes.len() as u32);
    OK
}
//= i32 IDirectDraw_GetGDISurface|IDirectDraw2_GetGDISurface|IDirectDraw4_GetGDISurface|IDirectDraw7_GetGDISurface(ptr, ptr) = x_draw_GetGDISurface
#[no_mangle]
pub extern "C" fn x_draw_GetGDISurface(this: u32, to: u32) -> u32 {
    write(to, 0u32);
    let primary = draw(behind(this)).map_or(0, |d| d.primary);
    if primary == 0 {
        return NOTFOUND;
    }
    hold(primary);
    write(to, face_of(primary, surface_for(draw_face(this))));
    OK
}
//= i32 IDirectDraw_GetMonitorFrequency|IDirectDraw2_GetMonitorFrequency|IDirectDraw4_GetMonitorFrequency|IDirectDraw7_GetMonitorFrequency(ptr, ptr) = x_draw_GetMonitorFrequency
#[no_mangle]
pub extern "C" fn x_draw_GetMonitorFrequency(_this: u32, to: u32) -> u32 {
    write(to, all().mode.3);
    OK
}
/// Where the beam would be, going by the clock.
fn line() -> u32 {
    let frame = 1000.0 / 60.0;
    let into = unsafe { host::blw_now() } % frame / frame;
    (into * (all().mode.1 + 45) as f64) as u32
}
//= i32 IDirectDraw_GetScanLine|IDirectDraw2_GetScanLine|IDirectDraw4_GetScanLine|IDirectDraw7_GetScanLine(ptr, ptr) = x_draw_GetScanLine
#[no_mangle]
pub extern "C" fn x_draw_GetScanLine(_this: u32, to: u32) -> u32 {
    // Programs ask over and over; others have to run meanwhile.
    yield_now();
    let at = line();
    write(to, at);
    if at < all().mode.1 {
        OK
    } else {
        INBLANK
    }
}
//= i32 IDirectDraw_GetVerticalBlankStatus|IDirectDraw2_GetVerticalBlankStatus|IDirectDraw4_GetVerticalBlankStatus|IDirectDraw7_GetVerticalBlankStatus(ptr, ptr) = x_draw_GetVerticalBlankStatus
#[no_mangle]
pub extern "C" fn x_draw_GetVerticalBlankStatus(_this: u32, to: u32) -> u32 {
    yield_now();
    write(to, (line() >= all().mode.1) as u32);
    OK
}
//= i32 IDirectDraw_Initialize|IDirectDraw2_Initialize|IDirectDraw4_Initialize|IDirectDraw7_Initialize(ptr, ptr) = x_draw_Initialize
#[no_mangle]
pub extern "C" fn x_draw_Initialize(_this: u32, _which: u32) -> u32 {
    ALREADY
}
//= i32 IDirectDraw_RestoreDisplayMode|IDirectDraw2_RestoreDisplayMode|IDirectDraw4_RestoreDisplayMode|IDirectDraw7_RestoreDisplayMode(ptr) = x_draw_RestoreDisplayMode
#[no_mangle]
pub extern "C" fn x_draw_RestoreDisplayMode(_this: u32) -> u32 {
    (all().mode, all().mode_set) = (desktop(), false);
    OK
}
/// A full screen is a window of the mode's size, which the page scales.
fn fit(d: u32) {
    let Some(d) = draw(d) else { return };
    if d.window == 0 || d.level & 0x10 == 0 || !all().mode_set {
        return;
    }
    user::resize(d.window, all().mode.0 as i32, all().mode.1 as i32);
}
//= i32 IDirectDraw_SetCooperativeLevel|IDirectDraw2_SetCooperativeLevel|IDirectDraw4_SetCooperativeLevel|IDirectDraw7_SetCooperativeLevel(ptr, i32, i32) = x_draw_SetCooperativeLevel
#[no_mangle]
pub extern "C" fn x_draw_SetCooperativeLevel(this: u32, window: u32, level: u32) -> u32 {
    let id = behind(this);
    let Some(d) = draw(id) else { return INVALID };
    (d.window, d.level) = (window, level);
    fit(id);
    OK
}
fn set_mode(this: u32, width: u32, height: u32, bits: u32, rate: u32) -> u32 {
    if width == 0 || height == 0 || width > 16384 || height > 16384 || ![8, 15, 16, 24, 32].contains(&bits) {
        return INVALIDMODE;
    }
    (all().mode, all().mode_set) = ((width, height, bits, if rate != 0 { rate } else { 60 }), true);
    fit(behind(this));
    OK
}
//= i32 IDirectDraw_SetDisplayMode(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirectDraw_SetDisplayMode(this: u32, width: u32, height: u32, bits: u32) -> u32 {
    set_mode(this, width, height, bits, 0)
}
//= i32 IDirectDraw2_SetDisplayMode|IDirectDraw4_SetDisplayMode|IDirectDraw7_SetDisplayMode(ptr, i32, i32, i32, i32, i32) = x_draw_SetDisplayMode
#[no_mangle]
pub extern "C" fn x_draw_SetDisplayMode(this: u32, width: u32, height: u32, bits: u32, rate: u32, _flags: u32) -> u32 {
    set_mode(this, width, height, bits, rate)
}
//= i32 IDirectDraw_WaitForVerticalBlank|IDirectDraw2_WaitForVerticalBlank|IDirectDraw4_WaitForVerticalBlank|IDirectDraw7_WaitForVerticalBlank(ptr, i32, i32) = x_draw_WaitForVerticalBlank
#[no_mangle]
pub extern "C" fn x_draw_WaitForVerticalBlank(_this: u32, _flags: u32, _event: u32) -> u32 {
    gdi::flush(0.0);
    vertical_blank();
    OK
}
//= i32 IDirectDraw2_GetAvailableVidMem|IDirectDraw4_GetAvailableVidMem|IDirectDraw7_GetAvailableVidMem(ptr, ptr, ptr, ptr) = x_draw_GetAvailableVidMem
#[no_mangle]
pub extern "C" fn x_draw_GetAvailableVidMem(this: u32, _caps: u32, total: u32, free_memory: u32) -> u32 {
    let used = surfaces(behind(this))
        .into_iter()
        .filter_map(surface)
        .filter(|s| s.caps & VIDEOMEMORY != 0)
        .fold(0u32, |n, s| n.saturating_add(s.size));
    put(total, VIDEO_MEMORY);
    put(free_memory, VIDEO_MEMORY.saturating_sub(used));
    OK
}
//= i32 IDirectDraw4_GetSurfaceFromDC|IDirectDraw7_GetSurfaceFromDC(ptr, i32, ptr) = x_draw_GetSurfaceFromDC
#[no_mangle]
pub extern "C" fn x_draw_GetSurfaceFromDC(this: u32, dc: u32, to: u32) -> u32 {
    write(to, 0u32);
    let found = surfaces(behind(this)).into_iter().find(|&s| surface(s).is_some_and(|s| dc != 0 && s.dc == dc));
    let Some(id) = found else { return NOTFOUND };
    hold(id);
    write(to, face_of(id, surface_for(draw_face(this))));
    OK
}
// `DDDEVICEIDENTIFIER2` without its last field, which only the version of 7 has.
fn identify(to: u32, size: u32) -> u32 {
    bytes(to, size).fill(0);
    put_str(to, 512, b"display");
    put_str(to + 512, 512, b"Primary Display Driver");
    OK
}
//= i32 IDirectDraw4_GetDeviceIdentifier(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirectDraw4_GetDeviceIdentifier(_this: u32, to: u32, _flags: u32) -> u32 {
    identify(to, 1064)
}
//= i32 IDirectDraw7_GetDeviceIdentifier(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirectDraw7_GetDeviceIdentifier(_this: u32, to: u32, _flags: u32) -> u32 {
    identify(to, 1068)
}
//= i32 IDirectDraw7_StartModeTest(ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirectDraw7_StartModeTest(_this: u32, _modes: u32, _count: u32, _flags: u32) -> u32 {
    UNSUPPORTED
}
//= i32 IDirectDraw7_EvaluateMode(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectDraw7_EvaluateMode(_this: u32, _flags: u32, _timeout: u32) -> u32 {
    UNSUPPORTED
}

// ---- For Direct3D, in `d3dim.rs` -----------------------------------------------

/// What Direct3D needs to know of a surface.
pub(crate) struct Facts {
    /// Where the pixels are in the program's memory, and the bytes of a row.
    pub bits: u32,
    pub pitch: u32,
    pub width: u32,
    pub height: u32,
    pub caps: u32,
    /// `DDPIXELFORMAT`: its flags, FourCC, bits and masks.
    pub flags: u32,
    pub fourcc: u32,
    pub depth: u32,
    pub masks: [u32; 4],
    /// The color of it that is not drawn, as a texture.
    pub key: Option<[u32; 2]>,
    /// Of 8 bits, the color of each value as 0xRRGGBB.
    pub colors: Option<Vec<u32>>,
    /// It changes whenever the program writes.
    pub uniqueness: u32,
}

pub(crate) fn facts(id: u32) -> Option<Facts> {
    let s = surface(id)?;
    let f = s.format;
    let colors = (f.bits == 8).then(|| {
        let palette = entries(palette_of(s)).map(|c| &*c);
        (0..256).map(|i| entry_color(palette, i)).collect()
    });
    Some(Facts {
        bits: s.bits,
        pitch: s.pitch,
        width: s.width,
        height: s.height,
        caps: s.caps,
        flags: f.flags,
        fourcc: f.fourcc,
        depth: f.bits,
        masks: [f.red, f.green, f.blue, f.alpha],
        key: (s.keyed & 8 != 0).then_some(s.keys[3]),
        colors,
        uniqueness: s.uniqueness,
    })
}
/// The surface behind what the program holds, or 0.
pub(crate) fn surface_of(face: u32) -> u32 {
    let id = behind(face);
    if surface(id).is_some() {
        id
    } else {
        0
    }
}
/// The attached surface of a depth buffer.
pub(crate) fn depth_of(id: u32) -> u32 {
    let Some(s) = surface(id) else { return 0 };
    s.attached.into_iter().find(|&a| surface(a).is_some_and(|a| a.caps & ZBUFFER != 0)).unwrap_or(0)
}
/// The next smaller surface of a texture, or 0.
pub(crate) fn smaller(id: u32) -> u32 {
    let Some((attached, caps2)) = surface(id).map(|s| (s.attached, s.caps2)) else { return 0 };
    attached
        .into_iter()
        .find(|&a| surface(a).is_some_and(|x| x.caps & MIPMAP != 0 && (x.caps2 ^ caps2) & CUBE_FACES == 0))
        .unwrap_or(0)
}
/// A face of a cube map, or 0.
pub(crate) fn cube_face(id: u32, number: u32) -> u32 {
    let face = 0x400 << number;
    let Some((attached, caps2, width)) = surface(id).map(|s| (s.attached, s.caps2, s.width)) else { return 0 };
    if caps2 & CUBEMAP == 0 {
        return 0;
    }
    if caps2 & face != 0 {
        return id;
    }
    attached.into_iter().find(|&a| surface(a).is_some_and(|x| x.caps2 & face != 0 && x.width == width)).unwrap_or(0)
}
pub(crate) fn keep(id: u32) {
    hold(id);
}
pub(crate) fn drop_kept(id: u32) {
    release(id);
}
/// The surface's memory has been written.
pub(crate) fn wrote(id: u32) {
    changed(id);
}
/// An interface of an object, as `QueryInterface` gives it.
pub(crate) fn ask(id: u32, iid: u32, to: u32) -> u32 {
    query(id, iid, to)
}
