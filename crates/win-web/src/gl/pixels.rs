//! Pixels in the program's memory: how they lie there, what they are made of,
//! and what `glPixelTransfer` and `glPixelMap` make of them on the way.

use super::*;

/// How a program's pixels lie.
#[derive(Clone, Copy)]
pub struct Store {
    pub align: u32,
    /// Pixels of a row and rows of a slice, if not those of the picture.
    pub length: u32,
    pub height: u32,
    /// What is left out before the picture.
    pub pixels: u32,
    pub rows: u32,
    pub images: u32,
    /// Whether the bytes of numbers are the other way round, and whether the
    /// lowest bit of a bitmap's byte is the first.
    pub swap: bool,
    pub low: bool,
}
pub const STORE: Store = Store { align: 4, length: 0, height: 0, pixels: 0, rows: 0, images: 0, swap: false, low: false };

impl Store {
    /// The bytes of a row.
    fn row(&self, width: u32, format: u32, kind: u32) -> u32 {
        let width = if self.length != 0 { self.length } else { width };
        let bytes = if kind == BITMAP { (width * parts_of(format)).div_ceil(8) } else { width * unit_of(format, kind) };
        bytes.next_multiple_of(self.align)
    }
    /// Those of a slice.
    fn slice(&self, width: u32, height: u32, format: u32, kind: u32) -> u32 {
        self.row(width, format, kind) * if self.height != 0 { self.height } else { height }
    }
    /// Where the row `y` of slice `z` begins, but for the pixels left out.
    fn at(&self, from: u32, size: [u32; 3], format: u32, kind: u32, y: u32, z: u32) -> u32 {
        from + (self.images + z) * self.slice(size[0], size[1], format, kind) + (self.rows + y) * self.row(size[0], format, kind)
    }
    /// What it has by a name, of either direction.
    pub fn get(&self, what: u32) -> u32 {
        match what {
            0xcf0 | 0xd00 => self.swap as u32,
            0xcf1 | 0xd01 => self.low as u32,
            0xcf2 | 0xd02 => self.length,
            0xcf3 | 0xd03 => self.rows,
            0xcf4 | 0xd04 => self.pixels,
            0xcf5 | 0xd05 => self.align,
            0x806d | 0x806b => self.images,
            _ => self.height,
        }
    }
    /// Leave out the border around a picture of `size`.
    pub fn around(&mut self, size: [u32; 3], border: u32, has: [bool; 3]) {
        self.length = if self.length != 0 { self.length } else { size[0] };
        self.height = if self.height != 0 { self.height } else { size[1] };
        self.pixels += border;
        self.rows += if has[1] { border } else { 0 };
        self.images += if has[2] { border } else { 0 };
    }
}

pub const BITMAP: u32 = 0x1a00;

/// What becomes of numbers between the program and the pictures.
#[derive(Clone, Copy, PartialEq)]
pub struct Transfer {
    /// A factor and an addend for red, green, blue, alpha and depth.
    pub scale: [f32; 5],
    pub bias: [f32; 5],
    pub shift: i32,
    pub offset: i32,
    pub colors: bool,
    pub stencils: bool,
    pub zoom: [f32; 2],
}
impl Transfer {
    pub fn get(&self, what: u32) -> Vec<f64> {
        vec![match what {
            0xd10 => self.colors as u8 as f64,
            0xd11 => self.stencils as u8 as f64,
            0xd12 => self.shift as f64,
            0xd13 => self.offset as f64,
            0xd14 => self.scale[0] as f64,
            0xd15 => self.bias[0] as f64,
            0xd16 | 0xd17 => self.zoom[(what - 0xd16) as usize] as f64,
            _ => {
                let n = (what - 0xd18) as usize;
                [&self.scale, &self.bias][n % 2][1 + n / 2] as f64
            }
        }]
    }
}
pub const NOTHING: Transfer =
    Transfer { scale: [1.0; 5], bias: [0.0; 5], shift: 0, offset: 0, colors: false, stencils: false, zoom: [1.0; 2] };

/// The tables of `glPixelMap`: indices to indices, stencils to stencils, indices
/// to the four colors, and each of these to itself.
fn maps() -> &'static mut [Vec<f32>; 10] {
    global!(MAPS: [Vec<f32>; 10] = std::array::from_fn(|_| vec![0.0]))
}
pub fn reset() {
    *maps() = std::array::from_fn(|_| vec![0.0]);
}

fn set_map(which: u32, values: Vec<f32>) {
    let n = which.wrapping_sub(0xc70) as usize;
    if n >= 10 {
        return wrong(INVALID_ENUM);
    }
    // Those for indices are asked with a mask, so there are as many as it has.
    if values.is_empty() || values.len() > 65536 || (n < 6 && !values.len().is_power_of_two()) {
        return wrong(INVALID_VALUE);
    }
    maps()[n] = values;
}
/// Its values as whole numbers are parts of 1 but for those of indices.
fn whole(which: u32) -> f64 {
    if which < 0xc72 {
        1.0
    } else {
        4294967295.0
    }
}
//= void glPixelMapfv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glPixelMapfv(which: u32, count: u32, at: u32) {
    let values: Vec<f32> = (0..count).map(|i| read(at + 4 * i)).collect();
    put_map(which, values);
}
//= void glPixelMapuiv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glPixelMapuiv(which: u32, count: u32, at: u32) {
    put_map(which, (0..count).map(|i| (read::<u32>(at + 4 * i) as f64 / whole(which)) as f32).collect());
}
//= void glPixelMapusv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glPixelMapusv(which: u32, count: u32, at: u32) {
    let most = if which < 0xc72 { 1.0 } else { 65535.0 };
    put_map(which, (0..count).map(|i| read::<u16>(at + 2 * i) as f32 / most).collect());
}
fn put_map(which: u32, values: Vec<f32>) {
    let copy = values.clone();
    if !later(move || set_map(which, copy.clone())) {
        set_map(which, values);
    }
}
fn asked(which: u32) -> &'static [f32] {
    match maps().get(which.wrapping_sub(0xc70) as usize) {
        Some(m) => m,
        None => {
            wrong(INVALID_ENUM);
            &[]
        }
    }
}
/// How many values each table has.
pub fn map_size(n: usize) -> usize {
    maps()[n].len()
}
//= void glGetPixelMapfv(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetPixelMapfv(which: u32, to: u32) {
    asked(which).iter().enumerate().for_each(|(i, v)| write(to + 4 * i as u32, *v));
}
//= void glGetPixelMapuiv(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetPixelMapuiv(which: u32, to: u32) {
    asked(which).iter().enumerate().for_each(|(i, v)| write(to + 4 * i as u32, (*v as f64 * whole(which)) as u32));
}
//= void glGetPixelMapusv(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetPixelMapusv(which: u32, to: u32) {
    let most = if which < 0xc72 { 1.0 } else { 65535.0 };
    asked(which).iter().enumerate().for_each(|(i, v)| write(to + 2 * i as u32, (*v * most).round() as u16));
}

//= void glPixelTransferf(i32, float)
#[no_mangle]
pub extern "C" fn x_glPixelTransferf(what: u32, v: f32) {
    if later(move || x_glPixelTransferf(what, v)) {
        return;
    }
    let t = &mut set().transfer;
    match what {
        0xd10 => t.colors = v != 0.0,
        0xd11 => t.stencils = v != 0.0,
        0xd12 => t.shift = v as i32,
        0xd13 => t.offset = v as i32,
        0xd14 | 0xd15 => [&mut t.scale[0], &mut t.bias[0]][(what - 0xd14) as usize].clone_from(&v),
        0xd18..=0xd1f => {
            let n = (what - 0xd18) as usize;
            [&mut t.scale, &mut t.bias][n % 2][1 + n / 2] = v;
        }
        _ => wrong(INVALID_ENUM),
    }
}
//= void glPixelTransferi(i32, i32)
#[no_mangle]
pub extern "C" fn x_glPixelTransferi(what: u32, v: i32) {
    x_glPixelTransferf(what, v as f32);
}
//= void glPixelZoom(float, float)
#[no_mangle]
pub extern "C" fn x_glPixelZoom(x: f32, y: f32) {
    if later(move || x_glPixelZoom(x, y)) {
        return;
    }
    set().transfer.zoom = [x, y];
}

//= void glPixelStorei(i32, i32)
#[no_mangle]
pub extern "C" fn x_glPixelStorei(what: u32, v: i32) {
    let g = gl();
    if v < 0 {
        return wrong(INVALID_VALUE);
    }
    let store = if matches!(what, 0xcf0..=0xcf5 | 0x806d | 0x806e) { &mut g.unpack } else { &mut g.pack };
    let v = v as u32;
    match what {
        0xcf0 | 0xd00 => store.swap = v != 0,
        0xcf1 | 0xd01 => store.low = v != 0,
        0xcf2 | 0xd02 => store.length = v,
        0xcf3 | 0xd03 => store.rows = v,
        0xcf4 | 0xd04 => store.pixels = v,
        0xcf5 | 0xd05 if matches!(v, 1 | 2 | 4 | 8) => store.align = v,
        0xcf5 | 0xd05 => wrong(INVALID_VALUE),
        0x806d | 0x806b => store.images = v,
        0x806e | 0x806c => store.height = v,
        _ => wrong(INVALID_ENUM),
    }
}
//= void glPixelStoref(i32, float)
#[no_mangle]
pub extern "C" fn x_glPixelStoref(what: u32, v: f32) {
    x_glPixelStorei(what, v.round() as i32);
}

/// Do something with pixels that lie otherwise than the program's do now.
pub fn with(unpack: Store, f: impl FnOnce()) {
    let old = std::mem::replace(&mut gl().unpack, unpack);
    f();
    gl().unpack = old;
}
/// For a list that is being made, a copy of a picture. The way it lies stays.
pub fn keep_image(from: u32, size: [u32; 3], format: u32, kind: u32) -> (u32, Store) {
    let from = buffers::unpacked(from);
    let unpack = gl().unpack;
    let length = (unpack.images + size[2]) * unpack.slice(size[0], size[1], format, kind)
        + unpack.rows * unpack.row(size[0], format, kind)
        + unpack.pixels * unit_of(format, kind);
    (keep(from, length), unpack)
}

/// Of a format of pixels: how many parts a pixel has.
pub fn parts_of(format: u32) -> u32 {
    match format {
        0x1907 | 0x80e0 => 3,
        // `GL_RG` too.
        0x190a | 0x8227 | 0x8228 => 2,
        0x8d98 | 0x8d9a => 3,
        0x8d99 | 0x8d9b => 4,
        0x1908 | 0x80e1 | 0x8000 => 4,
        _ => 1,
    }
}
/// The bytes of a pixel.
fn unit_of(format: u32, kind: u32) -> u32 {
    match kind {
        0x8032 | 0x8362 => 1,
        0x8033 | 0x8034 | 0x8363..=0x8366 => 2,
        0x8035 | 0x8036 | 0x8367 | 0x8368 | 0x8c3b | 0x8c3e => 4,
        _ => width(kind) * parts_of(format),
    }
}
/// The bits of the parts of a packed pixel, from the lowest, and whether the
/// first part of the format is the lowest.
fn split(kind: u32) -> Option<([u32; 4], bool)> {
    Some(match kind {
        0x8032 => ([2, 3, 3, 0], false),
        0x8362 => ([3, 3, 2, 0], true),
        0x8363 => ([5, 6, 5, 0], false),
        0x8364 => ([5, 6, 5, 0], true),
        0x8033 => ([4; 4], false),
        0x8365 => ([4; 4], true),
        0x8034 => ([1, 5, 5, 5], false),
        0x8366 => ([5, 5, 5, 1], true),
        0x8035 => ([8; 4], false),
        0x8367 => ([8; 4], true),
        0x8036 => ([2, 10, 10, 10], false),
        0x8368 => ([10, 10, 10, 2], true),
        _ => return None,
    })
}

/// One number of a type; whole ones are parts of 1 if `part`.
fn number(at: u32, kind: u32, swap: bool, part: bool) -> f64 {
    let n = width(kind);
    let mut raw = [0u8; 8];
    raw[..n as usize].copy_from_slice(bytes(at, n));
    if swap {
        raw[..n as usize].reverse();
    }
    let v = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
    let (v, most) = match kind {
        0x1400 => (v as i8 as f64, 127.0),
        0x1401 => (v as f64, 255.0),
        0x1402 => (v as i16 as f64, 32767.0),
        0x1403 => (v as f64, 65535.0),
        0x1404 => (v as i32 as f64, 2147483647.0),
        0x1405 => (v as f64, 4294967295.0),
        0x140b => return half(v as u16) as f64,
        _ => return f32::from_bits(v) as f64,
    };
    if part {
        v / most
    } else {
        v
    }
}
fn put_number(at: u32, kind: u32, swap: bool, part: bool, v: f64) {
    let (most, least) = match kind {
        0x1400 => (127.0, -127.0),
        0x1401 => (255.0, 0.0),
        0x1402 => (32767.0, -32767.0),
        0x1403 => (65535.0, 0.0),
        0x1404 => (2147483647.0, -2147483647.0),
        _ => (4294967295.0, 0.0),
    };
    let real = matches!(kind, 0x1406 | 0x140b);
    let v = if part && !real { (v * most).round() } else { v };
    let mut raw = match kind {
        0x1406 => (v as f32).to_bits().to_le_bytes(),
        0x140b => (to_half(v as f32) as u32).to_le_bytes(),
        _ => (v.clamp(least, most) as i64 as u32).to_le_bytes(),
    };
    let n = width(kind) as usize;
    if swap {
        raw[..n].reverse();
    }
    bytes(at, n as u32).copy_from_slice(&raw[..n]);
}

/// A number of 16 bits with a sign, 5 bits of exponent and 10 of the rest.
pub fn half(v: u16) -> f32 {
    let sign = if v & 0x8000 != 0 { -1.0 } else { 1.0 };
    let (power, rest) = ((v >> 10 & 31) as i32, (v & 1023) as f32);
    sign * match power {
        0 => rest * 2f32.powi(-24),
        31 if rest == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        _ => (1.0 + rest / 1024.0) * 2f32.powi(power - 15),
    }
}
pub fn to_half(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = (bits >> 16 & 0x8000) as u16;
    let (power, rest) = ((bits >> 23 & 255) as i32 - 112, bits & 0x7f_ffff);
    sign | match power {
        143 if rest != 0 => 0x7e00,
        31.. => 0x7c00,
        1..=30 => ((power as u32) << 10 | rest >> 13) as u16 + (rest >> 12 & 1) as u16,
        -10..=0 => ((rest | 0x80_0000) >> (14 - power)) as u16,
        _ => 0,
    }
}

/// The format that one of whole numbers has its parts in.
fn base(format: u32) -> Option<u32> {
    Some(match format {
        0x8d94..=0x8d96 => 0x1903 + format - 0x8d94,
        0x8228 => 0x8227,
        0x8d98 => 0x1907,
        0x8d99 => 0x1908,
        0x8d9a => 0x80e0,
        0x8d9b => 0x80e1,
        _ => return None,
    })
}

/// Three numbers in 32 bits: of 11, 11 and 10 bits without signs, or of 9 bits
/// each with one exponent for all.
fn packed_float(v: u32, kind: u32) -> [f32; 4] {
    if kind == 0x8c3e {
        let scale = 2f32.powi((v >> 27) as i32 - 24);
        return [(v & 511) as f32 * scale, (v >> 9 & 511) as f32 * scale, (v >> 18 & 511) as f32 * scale, 1.0];
    }
    // As 16 bits have them, less the sign and the lowest of the rest.
    [half((v << 4 & 0x7ff0) as u16), half((v >> 7 & 0x7ff0) as u16), half((v >> 17 & 0x7fe0) as u16), 1.0]
}

/// A picture of the program for a texture of floating numbers, which keeps what
/// is outside of 0 to 1.
pub fn floats(from: u32, size: [u32; 3], format: u32, kind: u32, store: &Store) -> Vec<[f32; 4]> {
    let [width, height, depth] = size;
    let unit = unit_of(format, kind);
    let mut out = Vec::with_capacity((width * height * depth) as usize);
    for z in 0..depth {
        for y in 0..height {
            let line = store.at(from, size, format, kind, y, z) + store.pixels * unit;
            out.extend((0..width).map(|x| {
                if matches!(kind, 0x8c3b | 0x8c3e) {
                    return packed_float(read::<u32>(line + x * unit), kind);
                }
                let mut p = [0.0, 0.0, 0.0, 1.0];
                // Whole numbers are as they are, not parts of 1.
                let (format, part) = base(format).map_or((format, true), |f| (f, false));
                for i in 0..parts_of(format).min(4) {
                    p[i as usize] = number(line + x * unit + i * self::width(kind), kind, store.swap, part) as f32;
                }
                match format {
                    0x8227 => [p[0], p[1], 0.0, 1.0],
                    0x1907 | 0x1908 => p,
                    _ => ordered(format, p),
                }
            }));
        }
    }
    out
}
/// Pixels of whole numbers, as their bits: what is not given is 0, and 1 for
/// alpha.
pub fn integers(from: u32, size: [u32; 3], format: u32, kind: u32, store: &Store) -> Vec<[u32; 4]> {
    let [width, height, depth] = size;
    let unit = unit_of(format, kind);
    let format_of = base(format).unwrap_or(format);
    let mut out = Vec::with_capacity((width * height * depth) as usize);
    for z in 0..depth {
        for y in 0..height {
            let line = store.at(from, size, format, kind, y, z) + store.pixels * unit;
            out.extend((0..width).map(|x| {
                let mut p = [0, 0, 0, 1];
                for i in 0..parts_of(format_of).min(4) {
                    p[i as usize] = integer(line + x * unit + i * self::width(kind), kind, store.swap);
                }
                if matches!(format_of, 0x80e0 | 0x80e1) {
                    p.swap(0, 2);
                }
                p
            }));
        }
    }
    out
}
fn integers_of(format: u32) -> bool {
    super::integers(format)
}
fn integer(at: u32, kind: u32, swap: bool) -> u32 {
    match kind {
        0x1400 => read::<i8>(at) as u32,
        0x1401 => read::<u8>(at) as u32,
        0x1402 if swap => (read::<u16>(at).swap_bytes() as i16) as u32,
        0x1402 => read::<i16>(at) as u32,
        0x1403 if swap => read::<u16>(at).swap_bytes() as u32,
        0x1403 => read::<u16>(at) as u32,
        _ if swap => read::<u32>(at).swap_bytes(),
        _ => read::<u32>(at),
    }
}
/// `give` of whole numbers.
fn give_integers(all: &[[u32; 4]], size: [u32; 3], format: u32, kind: u32, to: u32) {
    let store = gl().pack;
    let unit = unit_of(format, kind);
    let format_of = base(format).unwrap_or(format);
    for (n, &p) in all.iter().enumerate() {
        let n = n as u32;
        let (x, y, z) = (n % size[0], n / size[0] % size[1], n / (size[0] * size[1]));
        let at = store.at(to, size, format, kind, y, z) + (store.pixels + x) * unit;
        for i in 0..parts_of(format_of).min(4) {
            let from = if matches!(format_of, 0x80e0 | 0x80e1) { [2, 1, 0, 3][i as usize] } else { i as usize };
            let place = at + i * width(kind);
            match kind {
                0x1400 | 0x1401 => write(place, p[from] as u8),
                0x1402 | 0x1403 => write(place, p[from] as u16),
                _ => write(place, p[from]),
            }
        }
    }
}
/// `give` of floating numbers.
fn give_floats(all: &[[f32; 4]], size: [u32; 3], format: u32, kind: u32, to: u32) {
    let store = gl().pack;
    let unit = unit_of(format, kind);
    for (n, &[r, g, b, a]) in all.iter().enumerate() {
        let n = n as u32;
        let (x, y, z) = (n % size[0], n / size[0] % size[1], n / (size[0] * size[1]));
        let at = store.at(to, size, format, kind, y, z) + (store.pixels + x) * unit;
        let format = base(format).unwrap_or(format);
        let p = match format {
            0x80e0 | 0x80e1 => [b, g, r, a],
            0x1904 => [g; 4],
            0x1905 => [b; 4],
            0x1906 => [a; 4],
            0x190a => [r, a, 0.0, 0.0],
            _ => [r, g, b, a],
        };
        for i in 0..parts_of(format).min(4) {
            put_number(at + i * width(kind), kind, store.swap, false, p[i as usize] as f64);
        }
    }
}
/// What is drawn, as it is.
fn drawn_floats(x: i32, y: i32, width: u32, height: u32) -> Vec<[f32; 4]> {
    let (id, part) = framebuffers::reading().color;
    fetch(id, part, RGBA32F, x, y, width, height, [0.0, 0.0, 0.0, 1.0])
}

/// A pixel's parts as red, green, blue and alpha, from the order of its format.
fn ordered(format: u32, p: [f32; 4]) -> [f32; 4] {
    match format {
        0x80e0 | 0x80e1 => [p[2], p[1], p[0], p[3]],
        0x8000 => [p[3], p[2], p[1], p[0]],
        0x1903 => [p[0], 0.0, 0.0, 1.0],
        0x1904 => [0.0, p[0], 0.0, 1.0],
        0x1905 => [0.0, 0.0, p[0], 1.0],
        0x1906 => [0.0, 0.0, 0.0, p[0]],
        0x1909 => [p[0], p[0], p[0], 1.0],
        0x190a => [p[0], p[0], p[0], p[1]],
        _ => p,
    }
}
fn pixel(at: u32, format: u32, kind: u32, swap: bool) -> [f32; 4] {
    let p = match split(kind) {
        Some((bits, first)) => {
            let n = unit_of(format, kind);
            let mut raw = [0u8; 4];
            raw[..n as usize].copy_from_slice(bytes(at, n));
            if swap {
                raw[..n as usize].reverse();
            }
            let v = u32::from_le_bytes(raw);
            let mut shift = 0;
            let mut p = bits.map(|b| {
                let most = (1u32 << b) - 1;
                let part = v >> shift & most;
                shift += b;
                if b == 0 { 1.0 } else { part as f32 / most as f32 }
            });
            if !first {
                p[..if bits[3] == 0 { 3 } else { 4 }].reverse();
            }
            p
        }
        None => {
            let n = parts_of(format);
            std::array::from_fn(|i| if (i as u32) < n { number(at + i as u32 * width(kind), kind, swap, true) as f32 } else { 1.0 })
        }
    };
    ordered(format, p)
}

/// The colors that the program wants of these.
fn moved(mut p: [f32; 4]) -> [f32; 4] {
    let t = &set().transfer;
    for i in 0..4 {
        p[i] = (p[i] * t.scale[i] + t.bias[i]).clamp(0.0, 1.0);
        if t.colors {
            let m = &maps()[6 + i];
            p[i] = m[(p[i] * (m.len() - 1) as f32).round() as usize];
        }
    }
    p
}
/// The same for pixels that were read.
pub fn transfer(all: &mut [[u8; 4]]) {
    if !untouched() {
        all.iter_mut().for_each(|p| *p = to_bytes(moved(p.map(|v| v as f32 / 255.0))));
    }
}
fn shifted(v: i32) -> i32 {
    let t = &set().transfer;
    (if t.shift >= 0 { v << t.shift.min(31) } else { v >> (-t.shift).min(31) }) + t.offset
}
/// The color that an index stands for.
fn indexed(v: i32) -> [f32; 4] {
    let v = shifted(v) as usize;
    std::array::from_fn(|i| maps()[2 + i][v & (maps()[2 + i].len() - 1)])
}
pub fn stencil(v: i32) -> u32 {
    let v = shifted(v);
    if set().transfer.stencils {
        maps()[1][v as usize & (maps()[1].len() - 1)] as u32
    } else {
        v as u32
    }
}
pub fn depth(v: f32) -> f32 {
    let t = &set().transfer;
    (v * t.scale[4] + t.bias[4]).clamp(0.0, 1.0)
}
/// Whether colors pass as they are.
fn untouched() -> bool {
    let t = &set().transfer;
    t.scale[..4] == [1.0; 4] && t.bias[..4] == [0.0; 4] && !t.colors
}

/// The bits of a bitmap, a row after another.
pub fn bits(from: u32, width: u32, height: u32, store: &Store) -> Vec<bool> {
    let mut out = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        let line = store.at(from, [width, height, 1], 0x1900, BITMAP, y, 0);
        out.extend((store.pixels..store.pixels + width).map(|x| {
            let b: u8 = read(line + x / 8);
            (if store.low { b >> (x % 8) } else { b >> (7 - x % 8) }) & 1 != 0
        }));
    }
    out
}
/// The numbers of a picture that has one a pixel, which is no color.
pub fn plain(from: u32, width: u32, height: u32, format: u32, kind: u32, store: &Store, part: bool) -> Vec<f64> {
    if kind == BITMAP {
        return bits(from, width, height, store).into_iter().map(|b| b as u32 as f64).collect();
    }
    let unit = unit_of(format, kind);
    (0..height)
        .flat_map(|y| {
            let line = store.at(from, [width, height, 1], format, kind, y, 0) + store.pixels * unit;
            (0..width).map(move |x| number(line + x * unit, kind, store.swap, part))
        })
        .collect()
}
pub fn to_bytes(p: [f32; 4]) -> [u8; 4] {
    p.map(|v| byte(v) as u8)
}

/// A picture of the program as red, green, blue and alpha.
pub fn image(from: u32, size: [u32; 3], format: u32, kind: u32, store: &Store) -> Vec<[u8; 4]> {
    let [width, height, depth] = size;
    if matches!(format, 0x1900) {
        return plain(from, width, height, format, kind, store, false).into_iter().map(|v| to_bytes(indexed(v as i32))).collect();
    }
    let (unit, as_is) = (unit_of(format, kind), untouched());
    let mut out = Vec::with_capacity((width * height * depth) as usize);
    for z in 0..depth {
        for y in 0..height {
            let line = store.at(from, size, format, kind, y, z) + store.pixels * unit;
            let each = (0..width).map(|x| line + x * unit);
            // The common ones at once.
            match (format, kind) {
                (0x1908, 0x1401) if as_is => out.extend(each.map(read::<[u8; 4]>)),
                (0x80e1, 0x1401) if as_is => out.extend(each.map(|a| {
                    let [b, g, r, a]: [u8; 4] = read(a);
                    [r, g, b, a]
                })),
                (0x1907, 0x1401) if as_is => out.extend(each.map(|a| {
                    let [r, g, b]: [u8; 3] = read(a);
                    [r, g, b, 255]
                })),
                _ if as_is => out.extend(each.map(|a| to_bytes(pixel(a, format, kind, store.swap)))),
                _ => out.extend(each.map(|a| to_bytes(moved(pixel(a, format, kind, store.swap))))),
            }
        }
    }
    out
}

/// Give the program pixels in the format that it wants. Grey is the sum of the
/// colors if they were drawn, and red if they are a texture's.
fn give(all: &[[u8; 4]], size: [u32; 3], format: u32, kind: u32, to: u32, sum: bool) {
    let store = gl().pack;
    let (unit, as_is) = (unit_of(format, kind), untouched());
    for (n, p) in all.iter().enumerate() {
        let n = n as u32;
        let (x, y, z) = (n % size[0], n / size[0] % size[1], n / (size[0] * size[1]));
        let at = store.at(to, size, format, kind, y, z) + (store.pixels + x) * unit;
        if (format, kind) == (0x1908, 0x1401) && as_is {
            write(at, *p);
            continue;
        }
        let p = p.map(|v| v as f32 / 255.0);
        let [r, g, b, a] = if as_is { p } else { moved(p) };
        let grey = if sum { (r + g + b).min(1.0) } else { r };
        let mut p = match format {
            0x80e0 | 0x80e1 => [b, g, r, a],
            0x8000 => [a, b, g, r],
            0x1904 => [g; 4],
            0x1905 => [b; 4],
            0x1906 => [a; 4],
            0x1909 => [grey; 4],
            0x190a => [grey, a, 0.0, 0.0],
            _ => [r, g, b, a],
        };
        match split(kind) {
            Some((bits, first)) => {
                if !first {
                    p[..if bits[3] == 0 { 3 } else { 4 }].reverse();
                }
                let (mut v, mut shift) = (0, 0);
                for (p, b) in p.iter().zip(bits) {
                    v |= ((p.clamp(0.0, 1.0) * ((1u32 << b) - 1) as f32).round() as u32) << shift;
                    shift += b;
                }
                let mut raw = v.to_le_bytes();
                if store.swap {
                    raw[..unit as usize].reverse();
                }
                bytes(at, unit).copy_from_slice(&raw[..unit as usize]);
            }
            None => {
                for i in 0..parts_of(format) {
                    put_number(at + i * width(kind), kind, store.swap, true, p[i as usize] as f64);
                }
            }
        }
    }
}
pub fn give_plain(all: &[f64], size: [u32; 3], format: u32, kind: u32, to: u32, part: bool) {
    let store = gl().pack;
    let unit = unit_of(format, kind);
    for (n, v) in all.iter().enumerate() {
        let (x, y) = (n as u32 % size[0], n as u32 / size[0]);
        let line = store.at(to, size, format, kind, y, 0);
        if kind == BITMAP {
            let x = store.pixels + x;
            let bit = if store.low { 1 << (x % 8) } else { 128 >> (x % 8) };
            let old: u8 = read(line + x / 8);
            write(line + x / 8, if *v as i64 & 1 != 0 { old | bit } else { old & !bit });
        } else {
            put_number(line + (store.pixels + x) * unit, kind, store.swap, part, *v);
        }
    }
}

/// The part of the picture that a rectangle covers, from the top: where it is
/// in the rectangle, where in the picture, and its size.
fn covered(x: i32, y: i32, width: u32, height: u32) -> Option<[u32; 6]> {
    let read = framebuffers::reading();
    let (wide, high) = (read.size.0 as i32, read.size.1 as i32);
    let (left, right) = (x.max(0), (x + width as i32).min(wide));
    let (low, up) = (y.max(0), (y + height as i32).min(high));
    (left < right && low < up)
        .then(|| [left - x, low - y, left, if read.flipped { low } else { high - up }, right - left, up - low].map(|v| v as u32))
}
/// What the page has in a rectangle, by rows from the lowest.
fn fetch<T: Copy + Default>(id: u32, part: u32, format: u32, x: i32, y: i32, width: u32, height: u32, other: T) -> Vec<T> {
    let mut out = vec![other; (width * height) as usize];
    let Some([at_x, at_y, left, top, w, h]) = covered(x, y, width, height) else { return out };
    let mut all = vec![T::default(); (w * h) as usize];
    let pitch = w * std::mem::size_of::<T>() as u32;
    flush();
    unsafe { host::blw_gpu_read(id, part, left, top, w, h, format, all.as_mut_ptr() as u32, pitch) };
    let flipped = framebuffers::reading().flipped;
    for (row, line) in all.chunks_exact(w as usize).enumerate() {
        let row = if flipped { row } else { h as usize - 1 - row };
        let at = ((at_y + row as u32) * width + at_x) as usize;
        out[at..at + w as usize].copy_from_slice(line);
    }
    out
}
pub fn drawn(x: i32, y: i32, width: u32, height: u32) -> Vec<[u8; 4]> {
    let (id, part) = framebuffers::reading().color;
    fetch(id, part, PLAIN, x, y, width, height, [0, 0, 0, 255])
}
pub fn depths(x: i32, y: i32, width: u32, height: u32) -> Vec<f32> {
    fetch(framebuffers::reading().depth.0, 0, 114, x, y, width, height, 1.0)
}
pub fn stencils(x: i32, y: i32, width: u32, height: u32) -> Vec<u8> {
    fetch(framebuffers::reading().depth.0, 1, 50, x, y, width, height, 0)
}

//= void glReadPixels(i32, i32, i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glReadPixels(x: i32, y: i32, width: u32, height: u32, format: u32, kind: u32, to: u32) {
    let to = buffers::packed(to);
    let size = [width, height, 1];
    match format {
        0x1901 => {
            let all: Vec<f64> = stencils(x, y, width, height).iter().map(|v| stencil(*v as i32) as f64).collect();
            give_plain(&all, size, format, kind, to, false);
        }
        0x1902 => {
            let all: Vec<f64> = depths(x, y, width, height).iter().map(|v| depth(*v) as f64).collect();
            give_plain(&all, size, format, kind, to, true);
        }
        _ if integers_of(framebuffers::read_format()) => {
            let (id, part) = framebuffers::reading().color;
            let all = fetch(id, part, framebuffers::read_format(), x, y, width, height, [0, 0, 0, 1]);
            give_integers(&all, size, format, kind, to);
        }
        // The picture has no indices.
        0x1900 => wrong(INVALID_OPERATION),
        0x8228 | 0x8d94..=0x8d96 | 0x8d98..=0x8d9b => give_floats(&drawn_floats(x, y, width, height), size, format, kind, to),
        0x1903..=0x190a | 0x80e0 | 0x80e1 | 0x8000 | 0x8227 if matches!(kind, 0x1406 | 0x140b) => {
            give_floats(&drawn_floats(x, y, width, height), size, format, kind, to)
        }
        0x1903..=0x190a | 0x80e0 | 0x80e1 | 0x8000 => give(&drawn(x, y, width, height), size, format, kind, to, true),
        _ => wrong(INVALID_ENUM),
    }
}

/// A level of the texture that is bound, and its size.
fn level(name: u32, level: u32) -> Option<(&'static mut Texture, u32, [u32; 3])> {
    let Some((shape, face)) = target(name) else {
        wrong(INVALID_ENUM);
        return None;
    };
    let t = bound(shape);
    if t.id == 0 || level >= t.levels || t.there >> level & 1 == 0 {
        return None;
    }
    let size = [t.size.0 >> level, t.size.1 >> level, match shape {
        3 => t.depth >> level,
        4 | 5 => t.depth,
        _ => 1,
    }].map(|v| v.max(1));
    Some((t, face, size))
}
//= void glGetTexImage(i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetTexImage(name: u32, n: u32, format: u32, kind: u32, to: u32) {
    let to = buffers::packed(to);
    let Some((t, face, size)) = level(name, n) else { return };
    let [width, height, depth] = size;
    flush();
    if format == 0x1902 {
        let mut all = vec![0f32; (width * height) as usize];
        unsafe { host::blw_gpu_read(t.id, n | face << 8, 0, 0, width, height, 114, all.as_mut_ptr() as u32, 4 * width) };
        let all: Vec<f64> = all.into_iter().map(f64::from).collect();
        return give_plain(&all, size, format, kind, to, true);
    }
    if integers_of(t.format) {
        let mut all = vec![[0u32; 4]; (width * height * depth) as usize];
        for z in 0..depth {
            let at = all[(z * width * height) as usize..].as_mut_ptr() as u32;
            unsafe { host::blw_gpu_read(t.id, n | (face + z) << 8, 0, 0, width, height, t.format, at, 16 * width) };
        }
        return give_integers(&all, size, format, kind, to);
    }
    if matches!(kind, 0x1406 | 0x140b) || base(format).is_some() {
        let mut all = vec![[0f32; 4]; (width * height * depth) as usize];
        for z in 0..depth {
            let at = all[(z * width * height) as usize..].as_mut_ptr() as u32;
            unsafe { host::blw_gpu_read(t.id, n | (face + z) << 8, 0, 0, width, height, RGBA32F, at, 16 * width) };
        }
        return give_floats(&all, size, format, kind, to);
    }
    let mut all = vec![[0u8; 4]; (width * height * depth) as usize];
    for z in 0..depth {
        let at = all[(z * width * height) as usize..].as_mut_ptr() as u32;
        unsafe { host::blw_gpu_read(t.id, n | (face + z) << 8, 0, 0, width, height, PLAIN, at, 4 * width) };
    }
    // Grey is red alone, and what only has alpha has no color.
    let grey = matches!(t.asked, 1 | 2 | 0x1909 | 0x190a | 0x803f..=0x8048 | 0x84ea | 0x84eb);
    for p in &mut all {
        if !t.color {
            *p = [0, 0, 0, p[3]];
        } else if grey {
            *p = [p[0], 0, 0, p[3]];
        }
    }
    give(&all, size, format, kind, to, false);
}
//= void glGetCompressedTexImage|glGetCompressedTexImageARB(i32, i32, ptr) = x_glGetCompressedTexImage
#[no_mangle]
pub extern "C" fn x_glGetCompressedTexImage(name: u32, n: u32, to: u32) {
    let to = buffers::packed(to);
    let Some((t, face, [width, height, _])) = level(name, n) else { return };
    let Some((format, block)) = blocks(t.asked) else { return wrong(INVALID_OPERATION) };
    if let Some(kept) = t.kept.get(&(n, face)) {
        bytes(to, kept.len() as u32).copy_from_slice(kept);
        return;
    }
    flush();
    unsafe { host::blw_gpu_read(t.id, n | face << 8, 0, 0, width, height, format, to, width.div_ceil(4) * block) };
}
