//! Pixel formats, palettes, surfaces, rectangles and BMP files. Programs read
//! these structures themselves, so they are laid out as SDL's are.

use super::{fail, rwops};
use crate::core::{global, *};
use std::collections::BTreeMap;

pub const ARGB8888: u32 = 0x1636_2004;
pub const XRGB8888: u32 = 0x1616_1804;
const INDEX8: u32 = 0x1300_0801;

/// Format, bits, and the masks of red, green, blue and alpha.
const FORMATS: [(u32, u32, [u32; 4]); 32] = [
    (0x1110_0100, 1, [0; 4]),
    (0x1120_0100, 1, [0; 4]),
    (0x1210_0400, 4, [0; 4]),
    (0x1220_0400, 4, [0; 4]),
    (INDEX8, 8, [0; 4]),
    (0x1411_0801, 8, [0xe0, 0x1c, 3, 0]),
    (0x1512_0c02, 12, [0xf00, 0xf0, 0xf, 0]),
    (0x1513_0f02, 15, [0x7c00, 0x3e0, 0x1f, 0]),
    (0x1553_0f02, 15, [0x1f, 0x3e0, 0x7c00, 0]),
    (0x1532_1002, 16, [0xf00, 0xf0, 0xf, 0xf000]),
    (0x1542_1002, 16, [0xf000, 0xf00, 0xf0, 0xf]),
    (0x1572_1002, 16, [0xf, 0xf0, 0xf00, 0xf000]),
    (0x1582_1002, 16, [0xf0, 0xf00, 0xf000, 0xf]),
    (0x1533_1002, 16, [0x7c00, 0x3e0, 0x1f, 0x8000]),
    (0x1544_1002, 16, [0xf800, 0x7c0, 0x3e, 1]),
    (0x1573_1002, 16, [0x1f, 0x3e0, 0x7c00, 0x8000]),
    (0x1584_1002, 16, [0x3e, 0x7c0, 0xf800, 1]),
    (0x1515_1002, 16, [0xf800, 0x7e0, 0x1f, 0]),
    (0x1555_1002, 16, [0x1f, 0x7e0, 0xf800, 0]),
    (0x1710_1803, 24, [0xff, 0xff00, 0xff_0000, 0]),
    (0x1740_1803, 24, [0xff_0000, 0xff00, 0xff, 0]),
    (XRGB8888, 24, [0xff_0000, 0xff00, 0xff, 0]),
    (0x1626_1804, 24, [0xff00_0000, 0xff_0000, 0xff00, 0]),
    (0x1656_1804, 24, [0xff, 0xff00, 0xff_0000, 0]),
    (0x1666_1804, 24, [0xff00, 0xff_0000, 0xff00_0000, 0]),
    (ARGB8888, 32, [0xff_0000, 0xff00, 0xff, 0xff00_0000]),
    (0x1646_2004, 32, [0xff00_0000, 0xff_0000, 0xff00, 0xff]),
    (0x1676_2004, 32, [0xff, 0xff00, 0xff_0000, 0xff00_0000]),
    (0x1686_2004, 32, [0xff00, 0xff_0000, 0xff00_0000, 0xff]),
    (0x1637_2004, 32, [0x3ff0_0000, 0x000f_fc00, 0x3ff, 0xc000_0000]),
    (0x1620_1804, 24, [0xff_0000, 0xff00, 0xff, 0]),
    (0x1660_1804, 24, [0xff, 0xff00, 0xff_0000, 0]),
];

#[derive(Clone, Copy)]
pub struct Layout {
    pub format: u32,
    pub bits: u32,
    pub bytes: u32,
    masks: [u32; 4],
}

impl Layout {
    pub fn of(format: u32) -> Option<Layout> {
        let &(format, bits, masks) = FORMATS.iter().find(|f| f.0 == format)?;
        let bytes = if bits <= 8 { 1 } else { format & 0xff };
        Some(Layout { format, bits, bytes, masks })
    }

    /// The pixel as red, green, blue and alpha, each to 255.
    pub fn argb(&self, pixel: u32) -> u32 {
        let part = |mask: u32, none: u32| {
            if mask == 0 {
                return none;
            }
            let shift = mask.trailing_zeros();
            let most = mask >> shift;
            ((pixel & mask) >> shift) * 255 / most
        };
        let [r, g, b, a] = self.masks;
        part(a, 255) << 24 | part(r, 0) << 16 | part(g, 0) << 8 | part(b, 0)
    }

    pub fn pixel(&self, argb: u32) -> u32 {
        let part = |mask: u32, v: u32| {
            if mask == 0 {
                return 0;
            }
            let shift = mask.trailing_zeros();
            let most = (mask >> shift) as u64;
            ((v as u64 * most + 127) / 255) as u32 * (1 << shift)
        };
        let [r, g, b, a] = self.masks;
        part(r, argb >> 16 & 255) | part(g, argb >> 8 & 255) | part(b, argb & 255) | part(a, argb >> 24)
    }
}

pub fn read_pixel(at: u32, size: u32) -> u32 {
    match size {
        1 => read::<u8>(at) as u32,
        2 => read::<u16>(at) as u32,
        3 => read::<u8>(at) as u32 | (read::<u8>(at + 1) as u32) << 8 | (read::<u8>(at + 2) as u32) << 16,
        _ => read(at),
    }
}

pub fn write_pixel(at: u32, size: u32, v: u32) {
    match size {
        1 => write(at, v as u8),
        2 => write(at, v as u16),
        3 => bytes(at, 3).copy_from_slice(&v.to_le_bytes()[..3]),
        _ => write(at, v),
    }
}

pub fn copy_bytes(to: u32, from: u32, length: u32) {
    if length != 0 {
        unsafe { std::ptr::copy(from as usize as *const u8, to as usize as *mut u8, length as usize) };
    }
}

// ---- Drawing over pixels -----------------------------------------------------

/// Put `source` on `under` as a blend mode says.
pub fn blend(source: u32, under: u32, mode: u32) -> u32 {
    if mode == 0 {
        return source;
    }
    if mode > 8 {
        return custom(source, under, mode);
    }
    let a = source >> 24;
    let each = |shift: u32| {
        let (s, d) = (source >> shift & 255, under >> shift & 255);
        match mode {
            1 => (s * a + d * (255 - a)) / 255,
            2 => (s * a / 255 + d).min(255),
            8 => (s * d / 255 + d * (255 - a) / 255).min(255),
            _ => s * d / 255,
        }
    };
    let alpha = if mode == 1 { a + (under >> 24) * (255 - a) / 255 } else { under >> 24 };
    alpha << 24 | each(16) << 16 | each(8) << 8 | each(0)
}

/// Multiply a pixel by a color and an alpha.
pub fn modulate(pixel: u32, color: u32) -> u32 {
    if color == u32::MAX {
        return pixel;
    }
    let each = |shift: u32| (pixel >> shift & 255) * (color >> shift & 255) / 255;
    each(24) << 24 | each(16) << 16 | each(8) << 8 | each(0)
}

// ---- Palettes and formats ----------------------------------------------------

#[derive(Default)]
struct Formats {
    /// The structures of formats that have no palette.
    shared: BTreeMap<u32, u32>,
    surfaces: BTreeMap<u32, Surface>,
}

/// What a surface has that programs do not read.
#[derive(Clone, Copy)]
pub struct Surface {
    key: Option<u32>,
    /// Color and alpha it is multiplied by.
    pub color: u32,
    pub blend: u32,
}

fn formats() -> &'static mut Formats {
    global!(FORMATS_OF: Formats = Formats::default())
}

//= ptr SDL_AllocPalette(i32)
#[no_mangle]
pub extern "C" fn x_SDL_AllocPalette(count: i32) -> u32 {
    if !(1..=65536).contains(&count) {
        fail("a palette needs colors");
        return 0;
    }
    let colors = alloc(4 * count as u32);
    bytes(colors, 4 * count as u32).fill(255);
    let p = alloc(16);
    write(p, count);
    write(p + 4, colors);
    write(p + 8, 1u32);
    write(p + 12, 1i32);
    p
}

//= void SDL_FreePalette(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_FreePalette(palette: u32) {
    if palette == 0 {
        return;
    }
    let uses = read::<i32>(palette + 12) - 1;
    write(palette + 12, uses);
    if uses <= 0 {
        free(read(palette + 4));
        free(palette);
    }
}

//= i32 SDL_SetPaletteColors(ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetPaletteColors(palette: u32, colors: u32, first: i32, count: i32) -> i32 {
    if palette == 0 {
        return -1;
    }
    let total: i32 = read(palette);
    if first < 0 || first >= total {
        return -1;
    }
    let n = count.min(total - first).max(0);
    copy_bytes(read::<u32>(palette + 4) + 4 * first as u32, colors, 4 * n as u32);
    write(palette + 8, read::<u32>(palette + 8).wrapping_add(1));
    if n < count {
        -1
    } else {
        0
    }
}

/// Fill an `SDL_PixelFormat`.
fn describe(to: u32, layout: Layout) {
    bytes(to, 44).fill(0);
    write(to, layout.format);
    write(to + 8, layout.bits as u8);
    write(to + 9, ((layout.bits + 7) / 8).max(layout.bytes) as u8);
    for (i, mask) in layout.masks.iter().enumerate() {
        let i = i as u32;
        write(to + 12 + 4 * i, *mask);
        let (shift, width) = if *mask == 0 { (0, 0) } else { (mask.trailing_zeros(), mask.count_ones()) };
        write(to + 28 + i, 8u8.saturating_sub(width as u8));
        write(to + 32 + i, shift as u8);
    }
    write(to + 36, 1i32);
}

//= ptr SDL_AllocFormat(i32)
#[no_mangle]
pub extern "C" fn x_SDL_AllocFormat(format: u32) -> u32 {
    let Some(layout) = Layout::of(format) else {
        fail(&format!("there is no pixel format {format:#x}"));
        return 0;
    };
    let at = *formats().shared.entry(format).or_insert_with(|| {
        let at = alloc(44);
        describe(at, layout);
        write(at + 36, 0i32);
        at
    });
    write(at + 36, read::<i32>(at + 36) + 1);
    at
}

//= void SDL_FreeFormat(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_FreeFormat(format: u32) {
    if format == 0 {
        return;
    }
    let uses = read::<i32>(format + 36) - 1;
    write(format + 36, uses);
    if uses <= 0 {
        if formats().shared.get(&read(format)) == Some(&format) {
            formats().shared.remove(&read(format));
        }
        x_SDL_FreePalette(read(format + 4));
        free(format);
    }
}

//= i32 SDL_SetPixelFormatPalette(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SetPixelFormatPalette(format: u32, palette: u32) -> i32 {
    if format == 0 {
        return fail("that is no pixel format");
    }
    let old: u32 = read(format + 4);
    if old != palette {
        x_SDL_FreePalette(old);
        write(format + 4, palette);
        if palette != 0 {
            write(palette + 12, read::<i32>(palette + 12) + 1);
        }
    }
    0
}

//= i32 SDL_MasksToPixelFormatEnum(i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_MasksToPixelFormatEnum(bits: u32, r: u32, g: u32, b: u32, a: u32) -> i32 {
    let masks = [r, g, b, a];
    if bits <= 8 && masks == [0; 4] {
        return match bits {
            1 => 0x1120_0100,
            4 => 0x1220_0400,
            _ => INDEX8 as i32,
        };
    }
    // Without masks, the usual ones of that depth.
    if masks == [0; 4] {
        return match bits {
            12 => 0x1512_0c02,
            15 => 0x1513_0f02,
            16 => 0x1515_1002,
            24 => 0x1740_1803,
            32 => XRGB8888 as i32,
            _ => 0,
        };
    }
    let fits = |f: &&(u32, u32, [u32; 4])| f.2 == masks && (f.1 == bits || bits == 32 && f.1 == 24 && f.0 & 0xff == 4);
    FORMATS.iter().find(fits).map_or(0, |f| f.0 as i32)
}

//= i32 SDL_PixelFormatEnumToMasks(i32, ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_PixelFormatEnumToMasks(format: u32, bits: u32, r: u32, g: u32, b: u32, a: u32) -> i32 {
    let Some(layout) = Layout::of(format) else {
        fail("there is no such pixel format");
        return 0;
    };
    put(bits, if layout.bytes == 4 { 32i32 } else { layout.bits as i32 });
    for (to, mask) in [r, g, b, a].into_iter().zip(layout.masks) {
        put(to, mask);
    }
    1
}

//= ptr SDL_GetPixelFormatName(i32)
#[no_mangle]
pub extern "C" fn x_SDL_GetPixelFormatName(format: u32) -> u32 {
    const NAMES: [&str; 32] = [
        "INDEX1LSB", "INDEX1MSB", "INDEX4LSB", "INDEX4MSB", "INDEX8", "RGB332", "RGB444", "RGB555", "BGR555", "ARGB4444",
        "RGBA4444", "ABGR4444", "BGRA4444", "ARGB1555", "RGBA5551", "ABGR1555", "BGRA5551", "RGB565", "BGR565", "RGB24",
        "BGR24", "RGB888", "RGBX8888", "BGR888", "BGRX8888", "ARGB8888", "RGBA8888", "ABGR8888", "BGRA8888", "ARGB2101010",
        "RGB24", "BGR24",
    ];
    let name = FORMATS.iter().position(|f| f.0 == format).map_or("UNKNOWN", |i| NAMES[i]);
    super::constant(&format!("SDL_PIXELFORMAT_{name}"))
}

// ---- Colors ------------------------------------------------------------------

/// A color as a pixel of an `SDL_PixelFormat`.
fn map(format: u32, argb: u32) -> u32 {
    let palette: u32 = read(format + 4);
    if palette != 0 {
        let (count, colors): (u32, u32) = (read(palette), read(palette + 4));
        let part = |v: u32, shift: u32| (v >> shift & 255) as i32;
        let far = |i: u32| {
            let c = color(colors, i);
            [0, 8, 16, 24].iter().map(|&s| (part(c, s) - part(argb, s)).pow(2)).sum::<i32>()
        };
        return (0..count).min_by_key(|&i| far(i)).unwrap_or(0);
    }
    Layout::of(read(format)).map_or(0, |l| l.pixel(argb))
}

/// An `SDL_Color` of a palette, as ARGB.
fn color(colors: u32, i: u32) -> u32 {
    let [r, g, b, a]: [u8; 4] = read(colors + 4 * i);
    u32::from_le_bytes([b, g, r, a])
}

fn unmap(format: u32, pixel: u32) -> u32 {
    let palette: u32 = read(format + 4);
    if palette != 0 {
        return if pixel < read(palette) { color(read(palette + 4), pixel) } else { 0 };
    }
    Layout::of(read(format)).map_or(0, |l| l.argb(pixel))
}

//= i32 SDL_MapRGBA(ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_MapRGBA(format: u32, r: u32, g: u32, b: u32, a: u32) -> i32 {
    map(format, (a & 255) << 24 | (r & 255) << 16 | (g & 255) << 8 | b & 255) as i32
}
//= i32 SDL_MapRGB(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_MapRGB(format: u32, r: u32, g: u32, b: u32) -> i32 {
    x_SDL_MapRGBA(format, r, g, b, 255)
}
//= void SDL_GetRGBA(i32, ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetRGBA(pixel: u32, format: u32, r: u32, g: u32, b: u32, a: u32) {
    let c = unmap(format, pixel);
    put(r, (c >> 16) as u8);
    put(g, (c >> 8) as u8);
    put(b, c as u8);
    put(a, (c >> 24) as u8);
}
//= void SDL_GetRGB(i32, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetRGB(pixel: u32, format: u32, r: u32, g: u32, b: u32) {
    x_SDL_GetRGBA(pixel, format, r, g, b, 0);
}

// ---- Surfaces ----------------------------------------------------------------

/// What an `SDL_Surface` says.
#[derive(Clone, Copy)]
pub struct Shape {
    pub format: u32,
    pub width: i32,
    pub height: i32,
    pub pitch: i32,
    pub pixels: u32,
    pub clip: [i32; 4],
}

pub fn shape(surface: u32) -> Shape {
    Shape {
        format: read(surface + 4),
        width: read(surface + 8),
        height: read(surface + 12),
        pitch: read(surface + 16),
        pixels: read(surface + 20),
        clip: read(surface + 36),
    }
}

impl Shape {
    fn at(&self, x: i32, y: i32) -> u32 {
        let bits: u8 = read(self.format + 8);
        let across = if bits < 8 { x * bits as i32 / 8 } else { x * read::<u8>(self.format + 9) as i32 };
        self.pixels.wrapping_add((y * self.pitch + across) as u32)
    }

    /// The pixel as it is stored.
    fn raw(&self, x: i32, y: i32) -> u32 {
        let bits = read::<u8>(self.format + 8) as i32;
        if bits < 8 {
            // The first pixel is in the high bits, except in the LSB formats.
            let high = read::<u32>(self.format) >> 20 & 0xf == 2;
            let place = x % (8 / bits) * bits;
            let shift = if high { 8 - bits - place } else { place };
            return (read::<u8>(self.at(x, y)) as u32 >> shift) & ((1 << bits) - 1);
        }
        read_pixel(self.at(x, y), read::<u8>(self.format + 9) as u32)
    }

    pub fn get(&self, x: i32, y: i32) -> u32 {
        unmap(self.format, self.raw(x, y))
    }

    pub fn set(&self, x: i32, y: i32, argb: u32) {
        if read::<u8>(self.format + 8) >= 8 {
            write_pixel(self.at(x, y), read::<u8>(self.format + 9) as u32, map(self.format, argb));
        }
    }
}

fn extra(surface: u32) -> Surface {
    formats().surfaces.get(&surface).copied().unwrap_or(Surface { key: None, color: u32::MAX, blend: 0 })
}
fn set_extra(surface: u32, change: impl FnOnce(&mut Surface)) -> i32 {
    let Some(s) = formats().surfaces.get_mut(&surface) else { return fail("that is no surface") };
    change(s);
    0
}

fn create(width: i32, height: i32, layout: Layout, pixels: Option<(u32, i32)>) -> u32 {
    if width < 0 || height < 0 || width > 16384 || height > 16384 {
        fail("a surface of that size cannot be made");
        return 0;
    }
    let format = if layout.bits <= 8 && layout.masks == [0; 4] {
        // A palette is the surface's own.
        let format = alloc(44);
        describe(format, layout);
        let palette = x_SDL_AllocPalette(1 << layout.bits);
        if layout.bits == 1 {
            write(read::<u32>(palette + 4) + 4, 0xff00_0000u32);
        }
        write(format + 4, palette);
        format
    } else {
        x_SDL_AllocFormat(layout.format)
    };
    let size = read::<u8>(format + 9) as i32;
    let row = if layout.bits < 8 { (width * layout.bits as i32 + 7) / 8 } else { width * size };
    let (at, pitch, flags) = match pixels {
        Some((at, pitch)) => (at, pitch, 1u32),
        None => {
            let pitch = (row + 3) & !3;
            let length = (pitch as u64 * height as u64).min(u32::MAX as u64) as u32;
            let at = if length == 0 { 0 } else { memory().malloc(length) };
            if at == 0 && length != 0 {
                fail("out of memory");
                return 0;
            }
            bytes(at, length).fill(0);
            (at, pitch, 0)
        }
    };
    let surface = alloc(60);
    write(surface, flags);
    write(surface + 4, format);
    write(surface + 8, width);
    write(surface + 12, height);
    write(surface + 16, pitch);
    write(surface + 20, at);
    write(surface + 36, [0, 0, width, height]);
    write(surface + 56, 1i32);
    let blend = (layout.masks[3] != 0) as u32;
    formats().surfaces.insert(surface, Surface { key: None, color: u32::MAX, blend });
    surface
}

fn layout_of(depth: i32, masks: [u32; 4]) -> Option<Layout> {
    let format = x_SDL_MasksToPixelFormatEnum(depth as u32, masks[0], masks[1], masks[2], masks[3]) as u32;
    let found = Layout::of(format);
    if found.is_none() {
        fail("there is no pixel format of those masks");
    }
    found
}

//= ptr SDL_CreateRGBSurface(i32, i32, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_CreateRGBSurface(
    _flags: u32,
    width: i32,
    height: i32,
    depth: i32,
    r: u32,
    g: u32,
    b: u32,
    a: u32,
) -> u32 {
    layout_of(depth, [r, g, b, a]).map_or(0, |l| create(width, height, l, None))
}

//= ptr SDL_CreateRGBSurfaceFrom(ptr, i32, i32, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_CreateRGBSurfaceFrom(
    pixels: u32,
    width: i32,
    height: i32,
    depth: i32,
    pitch: i32,
    r: u32,
    g: u32,
    b: u32,
    a: u32,
) -> u32 {
    layout_of(depth, [r, g, b, a]).map_or(0, |l| create(width, height, l, Some((pixels, pitch))))
}

/// A surface of a known format.
pub fn make(width: i32, height: i32, format: u32) -> u32 {
    Layout::of(format).map_or(0, |l| create(width, height, l, None))
}

//= void SDL_FreeSurface(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_FreeSurface(surface: u32) {
    if surface == 0 {
        return;
    }
    let uses = read::<i32>(surface + 56) - 1;
    write(surface + 56, uses);
    if uses > 0 {
        return;
    }
    let flags: u32 = read(surface);
    let pixels: u32 = read(surface + 20);
    if flags & 1 == 0 && pixels != 0 {
        free(pixels);
    }
    x_SDL_FreeFormat(read(surface + 4));
    formats().surfaces.remove(&surface);
    free(surface);
}

//= i32 SDL_LockSurface(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_LockSurface(surface: u32) -> i32 {
    write(surface + 28, read::<i32>(surface + 28) + 1);
    0
}
//= void SDL_UnlockSurface(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_UnlockSurface(surface: u32) {
    write(surface + 28, (read::<i32>(surface + 28) - 1).max(0));
}
/// Surfaces are not run-length encoded here, which only saves time.
//= i32 SDL_SetSurfaceRLE(ptr, i32) => 0

//= i32 SDL_SetSurfacePalette(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SetSurfacePalette(surface: u32, palette: u32) -> i32 {
    if surface == 0 {
        return fail("that is no surface");
    }
    x_SDL_SetPixelFormatPalette(read(surface + 4), palette)
}

//= i32 SDL_SetColorKey(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetColorKey(surface: u32, on: i32, key: u32) -> i32 {
    set_extra(surface, |s| s.key = (on != 0).then_some(key))
}
//= i32 SDL_GetColorKey(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetColorKey(surface: u32, to: u32) -> i32 {
    match extra(surface).key {
        Some(key) => {
            put(to, key);
            0
        }
        None => -1,
    }
}
//= i32 SDL_SetSurfaceColorMod(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetSurfaceColorMod(surface: u32, r: u32, g: u32, b: u32) -> i32 {
    set_extra(surface, |s| s.color = s.color & 0xff00_0000 | (r & 255) << 16 | (g & 255) << 8 | b & 255)
}
//= i32 SDL_GetSurfaceColorMod(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetSurfaceColorMod(surface: u32, r: u32, g: u32, b: u32) -> i32 {
    let c = extra(surface).color;
    put(r, (c >> 16) as u8);
    put(g, (c >> 8) as u8);
    put(b, c as u8);
    0
}
//= i32 SDL_SetSurfaceAlphaMod(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetSurfaceAlphaMod(surface: u32, a: u32) -> i32 {
    set_extra(surface, |s| s.color = s.color & 0xff_ffff | (a & 255) << 24)
}
//= i32 SDL_GetSurfaceAlphaMod(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetSurfaceAlphaMod(surface: u32, a: u32) -> i32 {
    put(a, (extra(surface).color >> 24) as u8);
    0
}
//= i32 SDL_SetSurfaceBlendMode(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SetSurfaceBlendMode(surface: u32, mode: u32) -> i32 {
    set_extra(surface, |s| s.blend = mode)
}
//= i32 SDL_GetSurfaceBlendMode(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetSurfaceBlendMode(surface: u32, to: u32) -> i32 {
    put(to, extra(surface).blend);
    0
}
/// The surface's mods and blend mode, for the textures made of it.
pub fn mods(surface: u32) -> (Option<u32>, u32, u32) {
    let s = extra(surface);
    (s.key, s.color, s.blend)
}

// ---- Rectangles --------------------------------------------------------------

pub fn rect(at: u32) -> Option<[i32; 4]> {
    (at != 0).then(|| read(at))
}

pub fn intersect(a: [i32; 4], b: [i32; 4]) -> [i32; 4] {
    let (x, y) = (a[0].max(b[0]), a[1].max(b[1]));
    let w = (a[0].saturating_add(a[2])).min(b[0].saturating_add(b[2])) - x;
    let h = (a[1].saturating_add(a[3])).min(b[1].saturating_add(b[3])) - y;
    [x, y, w.max(0), h.max(0)]
}

fn empty(r: [i32; 4]) -> bool {
    r[2] <= 0 || r[3] <= 0
}

//= i32 SDL_HasIntersection(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_HasIntersection(a: u32, b: u32) -> i32 {
    match (rect(a), rect(b)) {
        (Some(a), Some(b)) => !empty(intersect(a, b)) as i32,
        _ => 0,
    }
}
//= i32 SDL_IntersectRect(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_IntersectRect(a: u32, b: u32, to: u32) -> i32 {
    let (Some(a), Some(b)) = (rect(a), rect(b)) else { return 0 };
    let both = intersect(a, b);
    put(to, both);
    !empty(both) as i32
}
//= void SDL_UnionRect(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_UnionRect(a: u32, b: u32, to: u32) {
    let (Some(a), Some(b)) = (rect(a), rect(b)) else { return };
    let all = if empty(a) {
        b
    } else if empty(b) {
        a
    } else {
        let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
        [x, y, (a[0] + a[2]).max(b[0] + b[2]) - x, (a[1] + a[3]).max(b[1] + b[3]) - y]
    };
    put(to, all);
}
//= i32 SDL_EnclosePoints(ptr, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_EnclosePoints(points: u32, count: i32, clip: u32, to: u32) -> i32 {
    let clip = rect(clip);
    let mut all = (0..count.max(0) as u32)
        .map(|i| read::<[i32; 2]>(points + 8 * i))
        .filter(|p| clip.is_none_or(|c| p[0] >= c[0] && p[0] < c[0] + c[2] && p[1] >= c[1] && p[1] < c[1] + c[3]));
    let Some(first) = all.next() else { return 0 };
    let (mut low, mut high) = (first, first);
    for p in all {
        for i in 0..2 {
            low[i] = low[i].min(p[i]);
            high[i] = high[i].max(p[i]);
        }
    }
    put(to, [low[0], low[1], high[0] - low[0] + 1, high[1] - low[1] + 1]);
    1
}
//= i32 SDL_IntersectRectAndLine(ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_IntersectRectAndLine(area: u32, x1: u32, y1: u32, x2: u32, y2: u32) -> i32 {
    let Some(r) = rect(area).filter(|&r| !empty(r)) else { return 0 };
    let (ax, ay, bx, by): (i32, i32, i32, i32) = (read(x1), read(y1), read(x2), read(y2));
    // The parts of the line, from 0 to 1, that are inside of each edge.
    let (dx, dy) = ((bx - ax) as f64, (by - ay) as f64);
    let (mut from, mut to) = (0.0f64, 1.0f64);
    for (p, q) in [
        (-dx, (ax - r[0]) as f64),
        (dx, (r[0] + r[2] - 1 - ax) as f64),
        (-dy, (ay - r[1]) as f64),
        (dy, (r[1] + r[3] - 1 - ay) as f64),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return 0;
            }
        } else if p < 0.0 {
            from = from.max(q / p);
        } else {
            to = to.min(q / p);
        }
    }
    if from > to {
        return 0;
    }
    let point = |t: f64| ((ax as f64 + t * dx).round() as i32, (ay as f64 + t * dy).round() as i32);
    let (a, b) = (point(from), point(to));
    write(x1, a.0);
    write(y1, a.1);
    write(x2, b.0);
    write(y2, b.1);
    1
}

// ---- Filling and copying -----------------------------------------------------

//= i32 SDL_SetClipRect(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SetClipRect(surface: u32, area: u32) -> i32 {
    if surface == 0 {
        return 0;
    }
    let s = shape(surface);
    let whole = [0, 0, s.width, s.height];
    let clip = rect(area).map_or(whole, |r| intersect(r, whole));
    write(surface + 36, clip);
    !empty(clip) as i32
}
//= void SDL_GetClipRect(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetClipRect(surface: u32, to: u32) {
    if surface != 0 {
        put(to, shape(surface).clip);
    }
}

//= i32 SDL_FillRect(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_FillRect(surface: u32, area: u32, pixel: u32) -> i32 {
    if surface == 0 {
        return fail("that is no surface");
    }
    let s = shape(surface);
    if read::<u8>(s.format + 8) < 8 {
        return fail("surfaces of less than 8 bits cannot be filled");
    }
    let [x, y, w, h] = rect(area).map_or(s.clip, |r| intersect(r, s.clip));
    let size = read::<u8>(s.format + 9) as u32;
    if w <= 0 || h <= 0 || s.pixels == 0 {
        return 0;
    }
    for i in 0..w {
        write_pixel(s.at(x + i, y), size, pixel);
    }
    for j in 1..h {
        copy_bytes(s.at(x, y + j), s.at(x, y), w as u32 * size);
    }
    0
}
//= i32 SDL_FillRects(ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_FillRects(surface: u32, areas: u32, count: i32, pixel: u32) -> i32 {
    (0..count.max(0) as u32).fold(0, |r, i| r | x_SDL_FillRect(surface, areas + 16 * i, pixel))
}

/// Copy `from` of one surface into `to` of another, stretched to its size, as
/// the source's key, mods and blend mode say.
fn stretch(source: u32, from: [i32; 4], target: u32, to: [i32; 4], blending: bool) {
    let (s, d) = (shape(source), shape(target));
    let extra = extra(source);
    let [dx, dy, dw, dh] = to;
    let [sx, sy, sw, sh] = from;
    if dw <= 0 || dh <= 0 || sw <= 0 || sh <= 0 || s.pixels == 0 || d.pixels == 0 {
        return;
    }
    let mode = if blending { extra.blend } else { 0 };
    let color = if blending { extra.color } else { u32::MAX };
    let key = extra.key.filter(|_| blending);
    // The same pixels, row by row.
    let same = key.is_none() && mode == 0 && color == u32::MAX && dw == sw && dh == sh && s.format == d.format;
    let area = intersect(to, d.clip);
    for y in area[1]..area[1] + area[3] {
        let v = sy + ((y - dy) as i64 * sh as i64 / dh as i64) as i32;
        if v < 0 || v >= s.height {
            continue;
        }
        if same && read::<u8>(s.format + 8) >= 8 {
            let left = sx + area[0] - dx;
            let start = left.max(0);
            let width = (left + area[2]).min(s.width) - start;
            if width > 0 {
                let size = read::<u8>(s.format + 9) as u32;
                copy_bytes(d.at(area[0] + start - left, y), s.at(start, v), width as u32 * size);
            }
            continue;
        }
        for x in area[0]..area[0] + area[2] {
            let u = sx + ((x - dx) as i64 * sw as i64 / dw as i64) as i32;
            if u < 0 || u >= s.width || key == Some(s.raw(u, v)) {
                continue;
            }
            let pixel = modulate(s.get(u, v), color);
            d.set(x, y, if mode == 0 { pixel } else { blend(pixel, d.get(x, y), mode) });
        }
    }
}

//= i32 SDL_UpperBlit(ptr, ptr, ptr, ptr)
//= i32 SDL_LowerBlit(ptr, ptr, ptr, ptr) = x_SDL_UpperBlit
#[no_mangle]
pub extern "C" fn x_SDL_UpperBlit(source: u32, from: u32, target: u32, to: u32) -> i32 {
    if source == 0 || target == 0 {
        return fail("a blit needs two surfaces");
    }
    let (s, d) = (shape(source), shape(target));
    let whole = [0, 0, s.width, s.height];
    let wanted = rect(from).unwrap_or(whole);
    let mut part = intersect(wanted, whole);
    let place = rect(to).unwrap_or([0; 4]);
    let (x, y) = (place[0] + part[0] - wanted[0], place[1] + part[1] - wanted[1]);
    let landing = intersect([x, y, part[2], part[3]], d.clip);
    part = [part[0] + landing[0] - x, part[1] + landing[1] - y, landing[2], landing[3]];
    put(to, landing);
    stretch(source, part, target, landing, true);
    0
}

//= i32 SDL_UpperBlitScaled(ptr, ptr, ptr, ptr)
//= i32 SDL_LowerBlitScaled(ptr, ptr, ptr, ptr) = x_SDL_UpperBlitScaled
#[no_mangle]
pub extern "C" fn x_SDL_UpperBlitScaled(source: u32, from: u32, target: u32, to: u32) -> i32 {
    if source == 0 || target == 0 {
        return fail("a blit needs two surfaces");
    }
    let (s, d) = (shape(source), shape(target));
    let part = rect(from).unwrap_or([0, 0, s.width, s.height]);
    let place = rect(to).unwrap_or([0, 0, d.width, d.height]);
    put(to, intersect(place, d.clip));
    stretch(source, part, target, place, true);
    0
}

//= i32 SDL_SoftStretch(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SoftStretch(source: u32, from: u32, target: u32, to: u32) -> i32 {
    let (s, d) = (shape(source), shape(target));
    let part = rect(from).unwrap_or([0, 0, s.width, s.height]);
    let place = rect(to).unwrap_or([0, 0, d.width, d.height]);
    stretch(source, part, target, place, false);
    0
}

//= ptr SDL_ConvertSurface(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_ConvertSurface(surface: u32, format: u32, _flags: u32) -> u32 {
    if surface == 0 || format == 0 {
        fail("a conversion needs a surface and a format");
        return 0;
    }
    let s = shape(surface);
    let Some(layout) = Layout::of(read(format)) else { return 0 };
    let new = create(s.width, s.height, layout, None);
    if new == 0 {
        return 0;
    }
    if read::<u32>(format + 4) != 0 {
        x_SDL_SetPixelFormatPalette(shape(new).format, read(format + 4));
    }
    let d = shape(new);
    let old = extra(surface);
    for y in 0..s.height {
        for x in 0..s.width {
            let mut c = s.get(x, y);
            // A color key becomes alpha, where there is some.
            if old.key == Some(s.raw(x, y)) && layout.masks[3] != 0 {
                c &= 0xff_ffff;
            }
            d.set(x, y, c);
        }
    }
    let keyed = old.key.filter(|_| layout.masks[3] == 0).map(|k| map(d.format, unmap(s.format, k)));
    let blend = if layout.masks[3] != 0 && (old.blend == 1 || old.key.is_some()) { 1 } else { old.blend };
    set_extra(new, |e| *e = Surface { key: keyed, color: old.color, blend });
    write(new + 36, s.clip);
    new
}

//= ptr SDL_ConvertSurfaceFormat(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_ConvertSurfaceFormat(surface: u32, format: u32, flags: u32) -> u32 {
    let f = x_SDL_AllocFormat(format);
    if f == 0 {
        return 0;
    }
    let new = x_SDL_ConvertSurface(surface, f, flags);
    x_SDL_FreeFormat(f);
    new
}

//= i32 SDL_ConvertPixels(i32, i32, i32, ptr, i32, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_ConvertPixels(
    width: i32,
    height: i32,
    from_format: u32,
    from: u32,
    from_pitch: i32,
    to_format: u32,
    to: u32,
    to_pitch: i32,
) -> i32 {
    let (Some(a), Some(b)) = (Layout::of(from_format), Layout::of(to_format)) else {
        return fail("those pixel formats cannot be converted");
    };
    if a.bits < 8 || b.bits < 8 || a.format == INDEX8 || b.format == INDEX8 {
        return fail("pixels with a palette cannot be converted alone");
    }
    for y in 0..height {
        for x in 0..width {
            let p = read_pixel(from.wrapping_add((y * from_pitch + x * a.bytes as i32) as u32), a.bytes);
            let at = to.wrapping_add((y * to_pitch + x * b.bytes as i32) as u32);
            write_pixel(at, b.bytes, if a.format == b.format { p } else { b.pixel(a.argb(p)) });
        }
    }
    0
}

//= void SDL_CalculateGammaRamp(float, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_CalculateGammaRamp(gamma: f32, to: u32) {
    for i in 0..256u32 {
        let v = if gamma <= 0.0 {
            0.0
        } else {
            (i as f32 / 256.0).powf(1.0 / gamma) * 65535.0 + 0.5
        };
        write(to + 2 * i, v.min(65535.0) as u16);
    }
}

// ---- BMP files ---------------------------------------------------------------

fn load_bmp(data: &[u8]) -> Option<u32> {
    let u16_at = |at: usize| Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?) as u32);
    let u32_at = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
    if data.get(..2)? != b"BM" {
        return None;
    }
    let (start, header) = (u32_at(10)? as usize, u32_at(14)? as usize);
    let old = header == 12;
    let width = if old { u16_at(18)? as i32 } else { u32_at(18)? as i32 };
    let height = if old { u16_at(20)? as i32 } else { u32_at(22)? as i32 };
    let depth = u16_at(if old { 24 } else { 28 })?;
    let compression = if old { 0 } else { u32_at(30)? };
    let (bottom_up, height) = (height > 0, height.unsigned_abs() as i32);
    if !matches!(compression, 0 | 3) || !matches!(depth, 1 | 4 | 8 | 16 | 24 | 32) || width <= 0 {
        return None;
    }
    let masks = match (depth, compression) {
        (16 | 32, 3) => [u32_at(54)?, u32_at(58)?, u32_at(62)?, if header >= 56 { u32_at(66)? } else { 0 }],
        (16, _) => [0x7c00, 0x3e0, 0x1f, 0],
        (24 | 32, _) => [0xff_0000, 0xff00, 0xff, 0],
        _ => [0; 4],
    };
    let format = x_SDL_MasksToPixelFormatEnum(depth, masks[0], masks[1], masks[2], masks[3]) as u32;
    // Sixteen colors and two are kept a byte each.
    let format = if depth <= 8 { INDEX8 } else { format };
    let surface = create(width, height, Layout::of(format)?, None);
    if surface == 0 {
        return None;
    }
    let s = shape(surface);
    if depth <= 8 {
        let used = if old { 0 } else { u32_at(46)? };
        let count = if used == 0 { 1 << depth } else { used.min(256) };
        let entry = if old { 3 } else { 4 };
        let palette: u32 = read(s.format + 4);
        let colors: u32 = read(palette + 4);
        for i in 0..count {
            let c = data.get(14 + header + (i * entry) as usize..)?.get(..3)?;
            write(colors + 4 * i, [c[2], c[1], c[0], 255]);
        }
    }
    let row = (width as usize * depth as usize).div_ceil(32) * 4;
    for y in 0..height {
        let line = if bottom_up { height - 1 - y } else { y };
        let from = data.get(start + line as usize * row..)?;
        let from = &from[..from.len().min(row)];
        if depth >= 8 {
            let n = (width as usize * depth.div_ceil(8) as usize).min(from.len());
            bytes(s.at(0, y), n as u32).copy_from_slice(&from[..n]);
        } else {
            for x in 0..width {
                let byte = *from.get(x as usize * depth as usize / 8)?;
                let shift = 8 - depth - (x as u32 * depth) % 8;
                write(s.at(x, y), (byte >> shift) & ((1u16 << depth) - 1) as u8);
            }
        }
    }
    Some(surface)
}

//= ptr SDL_LoadBMP_RW(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_LoadBMP_RW(rw: u32, close: i32) -> u32 {
    if rw == 0 {
        return 0;
    }
    let data = rwops::rest(rw);
    if close != 0 {
        rwops::rw_close(rw);
    }
    load_bmp(&data).unwrap_or_else(|| {
        fail("that is no BMP file that can be read");
        0
    })
}

//= i32 SDL_SaveBMP_RW(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SaveBMP_RW(surface: u32, rw: u32, close: i32) -> i32 {
    if surface == 0 || rw == 0 {
        return fail("saving needs a surface and a stream");
    }
    let s = shape(surface);
    let alpha = read::<u32>(s.format + 24) != 0;
    let depth: u32 = if alpha { 32 } else { 24 };
    let row = (s.width as u32 * depth).div_ceil(32) * 4;
    let length = 54 + row * s.height as u32;
    let mut out = Vec::with_capacity(length as usize);
    out.extend(b"BM");
    for v in [length, 0, 54, 40, s.width as u32, s.height as u32] {
        out.extend(v.to_le_bytes());
    }
    out.extend(1u16.to_le_bytes());
    out.extend((depth as u16).to_le_bytes());
    for v in [0, row * s.height as u32, 0, 0, 0, 0] {
        out.extend(v.to_le_bytes());
    }
    for y in (0..s.height).rev() {
        let end = out.len() + row as usize;
        for x in 0..s.width {
            out.extend(&s.get(x, y).to_le_bytes()[..depth as usize / 8]);
        }
        out.resize(end, 0);
    }
    let at = alloc(length);
    bytes(at, length).copy_from_slice(&out);
    let ok = rwops::rw_write(rw, at, length);
    free(at);
    if close != 0 {
        rwops::rw_close(rw);
    }
    if ok {
        0
    } else {
        fail("the file could not be written")
    }
}

/// A blend mode that `SDL_ComposeCustomBlendMode` made: an operation and two
/// factors for the color, and the same for alpha.
fn custom(source: u32, under: u32, mode: u32) -> u32 {
    let (sa, da) = (source >> 24, under >> 24);
    let each = |shift: u32| {
        let (s, d) = (source >> shift & 255, under >> shift & 255);
        let at = if shift == 24 { 16 } else { 0 };
        let factor = |n: u32| match n {
            2 => 255,
            3 => s,
            4 => 255 - s,
            5 => sa,
            6 => 255 - sa,
            7 => d,
            8 => 255 - d,
            9 => da,
            10 => 255 - da,
            _ => 0,
        };
        let part = mode >> at;
        let a = (s * factor(part >> 4 & 15) / 255) as i32;
        let b = (d * factor(part >> 8 & 15) / 255) as i32;
        let v = match part & 15 {
            2 => a - b,
            3 => b - a,
            4 => s.min(d) as i32,
            5 => s.max(d) as i32,
            _ => a + b,
        };
        v.clamp(0, 255) as u32
    };
    each(24) << 24 | each(16) << 16 | each(8) << 8 | each(0)
}

//= i32 SDL_ComposeCustomBlendMode(i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_ComposeCustomBlendMode(
    source: u32,
    under: u32,
    operation: u32,
    source_alpha: u32,
    under_alpha: u32,
    alpha_operation: u32,
) -> u32 {
    operation | source << 4 | under << 8 | alpha_operation << 16 | source_alpha << 20 | under_alpha << 24
}

// ---- Later additions ---------------------------------------------------------

//= ptr SDL_CreateRGBSurfaceWithFormat(i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_CreateRGBSurfaceWithFormat(_flags: u32, width: i32, height: i32, _depth: i32, format: u32) -> u32 {
    make(width, height, format)
}
//= ptr SDL_CreateRGBSurfaceWithFormatFrom(ptr, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_CreateRGBSurfaceWithFormatFrom(
    pixels: u32,
    width: i32,
    height: i32,
    _depth: i32,
    pitch: i32,
    format: u32,
) -> u32 {
    Layout::of(format).map_or(0, |l| create(width, height, l, Some((pixels, pitch))))
}

//= ptr SDL_DuplicateSurface(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_DuplicateSurface(from: u32) -> u32 {
    if from == 0 {
        fail("that is no surface");
        return 0;
    }
    let s = shape(from);
    let Some(layout) = Layout::of(read(s.format)) else { return 0 };
    let new = create(s.width, s.height, layout, None);
    if new == 0 {
        return 0;
    }
    let d = shape(new);
    for y in 0..s.height {
        copy_bytes(d.pixels + (y * d.pitch) as u32, s.pixels.wrapping_add((y * s.pitch) as u32), d.pitch.min(s.pitch) as u32);
    }
    let (palette, own): (u32, u32) = (read(s.format + 4), read(d.format + 4));
    if palette != 0 && own != 0 {
        x_SDL_SetPaletteColors(own, read(palette + 4), 0, read(palette));
    }
    let old = extra(from);
    set_extra(new, |e| *e = old);
    write(new + 36, s.clip);
    new
}

//= i32 SDL_HasColorKey(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_HasColorKey(surface: u32) -> i32 {
    extra(surface).key.is_some() as i32
}
//= i32 SDL_HasSurfaceRLE(ptr) => 0

//= i32 SDL_SoftStretchLinear(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SoftStretchLinear(source: u32, from: u32, target: u32, to: u32) -> i32 {
    let (s, d) = (shape(source), shape(target));
    let [sx, sy, sw, sh] = rect(from).unwrap_or([0, 0, s.width, s.height]);
    let [dx, dy, dw, dh] = rect(to).unwrap_or([0, 0, d.width, d.height]);
    if sw <= 0 || sh <= 0 || dw <= 0 || dh <= 0 {
        return 0;
    }
    let area = intersect([dx, dy, dw, dh], d.clip);
    for y in area[1]..area[1] + area[3] {
        let v = ((y - dy) as f32 + 0.5) * sh as f32 / dh as f32 - 0.5;
        for x in area[0]..area[0] + area[2] {
            let u = ((x - dx) as f32 + 0.5) * sw as f32 / dw as f32 - 0.5;
            let (i, j, fx, fy) = (u.floor() as i32, v.floor() as i32, u - u.floor(), v - v.floor());
            let at = |i: i32, j: i32| s.get(sx + i.clamp(0, sw - 1), sy + j.clamp(0, sh - 1));
            let four = [at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1)];
            let weights = [(1.0 - fx) * (1.0 - fy), fx * (1.0 - fy), (1.0 - fx) * fy, fx * fy];
            let mix = |shift: u32| {
                let sum: f32 = four.iter().zip(weights).map(|(p, w)| (p >> shift & 255) as f32 * w).sum();
                (sum + 0.5).min(255.0) as u32
            };
            d.set(x, y, mix(24) << 24 | mix(16) << 16 | mix(8) << 8 | mix(0));
        }
    }
    0
}

//= i32 SDL_PremultiplyAlpha(i32, i32, i32, ptr, i32, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_PremultiplyAlpha(
    width: i32,
    height: i32,
    from_format: u32,
    from: u32,
    from_pitch: i32,
    to_format: u32,
    to: u32,
    to_pitch: i32,
) -> i32 {
    let (Some(a), Some(b)) = (Layout::of(from_format), Layout::of(to_format)) else {
        return fail("those pixel formats cannot be converted");
    };
    for y in 0..height {
        for x in 0..width {
            let p = a.argb(read_pixel(from.wrapping_add((y * from_pitch + x * a.bytes as i32) as u32), a.bytes));
            let alpha = p >> 24;
            let part = |shift: u32| (p >> shift & 255) * alpha / 255;
            let new = alpha << 24 | part(16) << 16 | part(8) << 8 | part(0);
            write_pixel(to.wrapping_add((y * to_pitch + x * b.bytes as i32) as u32), b.bytes, b.pixel(new));
        }
    }
    0
}

// ---- Rectangles and points of fractions --------------------------------------

fn frect(at: u32) -> Option<[f32; 4]> {
    (at != 0).then(|| read(at))
}
fn overlap(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let (x, y) = (a[0].max(b[0]), a[1].max(b[1]));
    [x, y, ((a[0] + a[2]).min(b[0] + b[2]) - x).max(0.0), ((a[1] + a[3]).min(b[1] + b[3]) - y).max(0.0)]
}
//= i32 SDL_HasIntersectionF(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_HasIntersectionF(a: u32, b: u32) -> i32 {
    match (frect(a), frect(b)) {
        (Some(a), Some(b)) => {
            let o = overlap(a, b);
            (o[2] > 0.0 && o[3] > 0.0) as i32
        }
        _ => 0,
    }
}
//= i32 SDL_IntersectFRect(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_IntersectFRect(a: u32, b: u32, to: u32) -> i32 {
    let (Some(a), Some(b)) = (frect(a), frect(b)) else { return 0 };
    let o = overlap(a, b);
    put(to, o);
    (o[2] > 0.0 && o[3] > 0.0) as i32
}
//= void SDL_UnionFRect(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_UnionFRect(a: u32, b: u32, to: u32) {
    let (Some(a), Some(b)) = (frect(a), frect(b)) else { return };
    let none = |r: [f32; 4]| r[2] <= 0.0 || r[3] <= 0.0;
    let all = if none(a) {
        b
    } else if none(b) {
        a
    } else {
        let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
        [x, y, (a[0] + a[2]).max(b[0] + b[2]) - x, (a[1] + a[3]).max(b[1] + b[3]) - y]
    };
    put(to, all);
}
//= i32 SDL_EncloseFPoints(ptr, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_EncloseFPoints(points: u32, count: i32, clip: u32, to: u32) -> i32 {
    let clip = frect(clip);
    let mut all = (0..count.max(0) as u32)
        .map(|i| read::<[f32; 2]>(points + 8 * i))
        .filter(|p| clip.is_none_or(|c| p[0] >= c[0] && p[0] < c[0] + c[2] && p[1] >= c[1] && p[1] < c[1] + c[3]));
    let Some(first) = all.next() else { return 0 };
    let (mut low, mut high) = (first, first);
    for p in all {
        for i in 0..2 {
            low[i] = low[i].min(p[i]);
            high[i] = high[i].max(p[i]);
        }
    }
    put(to, [low[0], low[1], high[0] - low[0] + 1.0, high[1] - low[1] + 1.0]);
    1
}
//= i32 SDL_IntersectFRectAndLine(ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_IntersectFRectAndLine(area: u32, x1: u32, y1: u32, x2: u32, y2: u32) -> i32 {
    let Some(r) = frect(area).filter(|r| r[2] > 0.0 && r[3] > 0.0) else { return 0 };
    let (ax, ay, bx, by): (f32, f32, f32, f32) = (read(x1), read(y1), read(x2), read(y2));
    let (dx, dy) = (bx - ax, by - ay);
    let (mut from, mut to) = (0.0f32, 1.0f32);
    for (p, q) in [(-dx, ax - r[0]), (dx, r[0] + r[2] - ax), (-dy, ay - r[1]), (dy, r[1] + r[3] - ay)] {
        if p == 0.0 {
            if q < 0.0 {
                return 0;
            }
        } else if p < 0.0 {
            from = from.max(q / p);
        } else {
            to = to.min(q / p);
        }
    }
    if from > to {
        return 0;
    }
    write(x1, ax + from * dx);
    write(y1, ay + from * dy);
    write(x2, ax + to * dx);
    write(y2, ay + to * dy);
    1
}
