//! What a primitive does to one pixel, from a record of words. `gpu.wgsl` does
//! the same on the graphics card, and the two have to agree.

/// Words of the record of a primitive.
pub(crate) const STRIDE: usize = 76;

// The words of a record.
pub(crate) const FLAGS: usize = 0;
/// Four words: the columns and rows that may be drawn, the upper ends not
/// included.
pub(crate) const AREA: usize = 1;
/// A [`RECTANGLE`], which covers its area, a [`TRIANGLE`] or a [`LINE`].
pub(crate) const KIND: usize = 5;
pub(crate) const TEST: usize = 7;
pub(crate) const ALPHA: usize = 8;
pub(crate) const FIX: usize = 9;
pub(crate) const MASK: usize = 10;
pub(crate) const Z_MAX: usize = 11;
/// Where the texture as it is in local memory is in the data, and its size as
/// powers of two.
pub(crate) const TEXTURE: usize = 12;
pub(crate) const SIZE: usize = 13;
pub(crate) const CLAMP: usize = 14;
/// How texel and colour are combined.
pub(crate) const FUNCTION: usize = 15;
/// The pixel that the planes start at.
pub(crate) const ORIGIN: usize = 16;
/// Red, green, blue, alpha, `u`, `v` and `q`: each the value at the origin and
/// what it grows by per column and per row, as floats.
pub(crate) const PLANES: usize = 18;
pub(crate) const Z: usize = 39;
/// What depth grows by per column and per row.
pub(crate) const Z_STEP: usize = 40;

/// The vertices of a triangle or line, `x` and `y` in sixteenths of a pixel.
pub(crate) const VERTICES: usize = 42;
/// The format of the texture and its width in pixels.
pub(crate) const FORMAT: usize = 48;
pub(crate) const WIDTH: usize = 49;
/// Where the memory with the colour table is in the data, and the fields of
/// TEX0 from bit 51 on, which say how it is laid out.
pub(crate) const TABLE: usize = 50;
pub(crate) const TABLE_LAYOUT: usize = 51;
/// The alphas that stand in for those of 16 and 24-bit texels.
pub(crate) const TEXA: usize = 52;
/// Fog as a plane, and the colour that it mixes in.
pub(crate) const FOG_PLANE: usize = 53;
pub(crate) const FOG_COLOR: usize = 56;
/// How the level of detail is chosen and filtered: `K`, then `L`, `MXL`,
/// `MMAG`, `MMIN` and `LCM` of TEX1.
pub(crate) const LOD: usize = 57;
/// Where each smaller level is in the data, and its width: six pairs.
pub(crate) const LEVELS: usize = 58;
/// The two bounds of each direction of a texture that wraps within a region.
pub(crate) const REGION: usize = 70;
/// The matrix that 16-bit colours are dithered with.
pub(crate) const DITHER_MATRIX: usize = 72;

pub(crate) const RECTANGLE: u32 = 0;
pub(crate) const TRIANGLE: u32 = 1;
pub(crate) const LINE: u32 = 2;

/// Words of local memory that a colour table lies in: 32 rows of 64 pixels.
pub(crate) const TABLE_WORDS: u32 = 2048;

// Bits of the flags.
pub(crate) const TEXTURED: u32 = 1;
pub(crate) const BLEND: u32 = 2;
pub(crate) const FIXED_UV: u32 = 4;
pub(crate) const SHORT: u32 = 8;
pub(crate) const NO_ALPHA: u32 = 16;
pub(crate) const DEPTH: u32 = 32;
pub(crate) const DEPTH_WRITE: u32 = 64;
pub(crate) const FOG: u32 = 128;
/// Blend only where alpha has its highest bit set.
pub(crate) const ALPHA_BIT_BLENDS: u32 = 256;
/// Set the highest bit of alpha on writing.
pub(crate) const SET_ALPHA: u32 = 512;
/// Blended colours wrap around instead of stopping at the ends.
pub(crate) const WRAP_COLOUR: u32 = 1024;
pub(crate) const DITHER: u32 = 2048;
/// Pixels that a triangle or line covers in part are blended by how much.
pub(crate) const ANTIALIAS: u32 = 4096;
/// The coverage of a pixel that is wholly covered.
const FULL: i32 = 128;

/// A 16-bit pixel as 32 bits.
pub(crate) fn widen(c: u32, low: i32, high: i32) -> [i32; 4] {
    let part = |shift: u32| ((c >> shift & 31) << 3) as i32;
    [part(0), part(5), part(10), if c & 0x8000 != 0 { high } else { low }]
}

pub(crate) fn split(c: u32) -> [i32; 4] {
    c.to_le_bytes().map(i32::from)
}

/// Whether the triangle covers the pixel. A pixel on an edge belongs to the
/// triangle below or to its right.
fn inside(v: &[u32], x: i32, y: i32) -> bool {
    let p = |n: usize| (v[2 * n] as i32 as i64, v[2 * n + 1] as i32 as i64);
    let (x, y) = (x as i64 * 16, y as i64 * 16);
    [(1, 2), (2, 0), (0, 1)].into_iter().all(|(a, b)| {
        let ((ax, ay), (bx, by)) = (p(a), p(b));
        let (dx, dy) = (bx - ax, by - ay);
        let e = dx * (y - ay) - dy * (x - ax);
        e > 0 || e == 0 && (dy < 0 || dy == 0 && dx > 0)
    })
}

/// Whether the line passes through the pixel: one pixel in each column, or in
/// each row if it is steep.
fn on_line(v: &[u32], x: i32, y: i32) -> bool {
    let [ax, ay, bx, by] = [v[0], v[1], v[2], v[3]].map(|v| v as i32);
    let steep = (by - ay).abs() > (bx - ax).abs();
    let (from, to, other, end, at, across) = if steep { (ay, by, ax, bx, y, x) } else { (ax, bx, ay, by, x, y) };
    let length = to - from;
    let gone = (at * 16 - from).clamp(length.min(0), length.max(0));
    let inside = at >= from.min(to) >> 4 && at <= from.max(to) >> 4;
    inside && across == (other + if length == 0 { 0 } else { (end - other) * gone / length }) >> 4
}

/// How much of a pixel next to the triangle it reaches into, by the distance
/// from the edge along the shorter direction.
fn reach(v: &[u32], x: i32, y: i32) -> i32 {
    let p = |n: usize| (v[2 * n] as i32 as i64, v[2 * n + 1] as i32 as i64);
    let (x, y) = (x as i64 * 16, y as i64 * 16);
    let mut covered = FULL as i64;
    for (a, b) in [(1, 2), (2, 0), (0, 1)] {
        let ((ax, ay), (bx, by)) = (p(a), p(b));
        let (dx, dy) = (bx - ax, by - ay);
        let e = dx * (y - ay) - dy * (x - ax);
        let longer = dx.abs().max(dy.abs());
        if e < 0 && longer != 0 {
            covered = covered.min((2048 * longer + 128 * e.max(-16 * longer)) / (16 * longer));
        }
    }
    covered as i32
}

/// How much of the pixel the line covers: each column, or row if it is steep,
/// shares it between two.
fn line_coverage(v: &[u32], x: i32, y: i32) -> i32 {
    let [ax, ay, bx, by] = [v[0], v[1], v[2], v[3]].map(|v| v as i32);
    let steep = (by - ay).abs() > (bx - ax).abs();
    let (from, to, other, end, at, across) = if steep { (ay, by, ax, bx, y, x) } else { (ax, bx, ay, by, x, y) };
    let length = to - from;
    if at < from.min(to) >> 4 || at > from.max(to) >> 4 {
        return 0;
    }
    let gone = (at * 16 - from).clamp(length.min(0), length.max(0));
    let position = other + if length == 0 { 0 } else { (end - other) * gone / length };
    match across - (position >> 4) {
        0 => FULL - 8 * (position & 15),
        1 => 8 * (position & 15),
        _ => 0,
    }
}

/// A texel as 32 bits, from the memory that the texture is in.
fn texel(r: &[u32], data: &[u32], level: u32, u: i32, v: i32) -> [i32; 4] {
    let (base, width) = match level {
        0 => (r[TEXTURE], r[WIDTH]),
        n => (r[LEVELS + 2 * n as usize - 2], r[LEVELS + 2 * n as usize - 1]),
    };
    let n = v as u32 * width + u as u32;
    let word = |at: u32| data[(base + at) as usize];
    let (low, high) = ((r[TEXA] & 255) as i32, (r[TEXA] >> 8 & 255) as i32);
    let index = match r[FORMAT] {
        0x00 | 0x30 => return split(word(n)),
        0x01 | 0x31 => {
            let [red, green, blue, _] = split(word(n));
            let clear = r[TEXA] >> 16 & 1 != 0 && red | green | blue == 0;
            return [red, green, blue, if clear { 0 } else { low }];
        }
        0x02 | 0x0a | 0x32 | 0x3a => {
            let c = word(n / 2) >> (16 * (n & 1)) & 0xffff;
            let clear = r[TEXA] >> 16 & 1 != 0 && c == 0;
            return widen(c, if clear { 0 } else { low }, high);
        }
        0x13 => word(n / 4) >> (8 * (n & 3)) & 255,
        0x14 => word(n / 8) >> (4 * (n & 7)) & 15,
        // In the unused byte of a 32-bit buffer.
        0x1b => word(n) >> 24,
        0x24 => word(n) >> 24 & 15,
        0x2c => word(n) >> 28,
        _ => return [255, 0, 255, 128],
    };
    // The colour table is an image of 16 by 16 or 8 by 2 entries.
    let layout = r[TABLE_LAYOUT];
    let (format, linear, start) = (layout & 15, layout >> 4 & 1 != 0, layout >> 5 & 31);
    let (x, y) = if linear {
        (index + 16 * start, 0)
    } else if matches!(r[FORMAT], 0x14 | 0x24 | 0x2c) {
        (index % 8 + 8 * (start % 2), index / 8 + 2 * (start / 2))
    } else {
        // Bits 3 and 4 of the index are exchanged.
        let i = index & !0x18 | (index & 8) << 1 | (index & 16) >> 1;
        (i % 16, i / 16)
    };
    let n = (y * 64 + x) % (2 * TABLE_WORDS);
    let word = |at: u32| data[(r[TABLE] + at % TABLE_WORDS) as usize];
    match format {
        2 | 10 => widen(word(n / 2) >> (16 * (n & 1)) & 0xffff, low, high),
        _ => split(word(n)),
    }
}

/// The coordinate `v` of a level of `size` texels, wrapped as `mode` says.
fn wrap(v: i32, size: i32, mode: u32, region: u32, level: u32) -> i32 {
    let (low, high) = ((region & 0xffff) as i32, (region >> 16) as i32);
    match mode {
        0 => v & (size - 1),
        1 => v.clamp(0, size - 1),
        2 => v.max(low >> level).min(high >> level),
        _ => v & (low >> level) | high >> level,
    }
}

/// A level of a texture at a point given in sixteenths of its texels.
fn sample(r: &[u32], data: &[u32], level: u32, u: i32, v: i32, linear: bool) -> [i32; 4] {
    let w = (1i32 << (r[SIZE] & 15) >> level).max(1);
    let h = (1i32 << (r[SIZE] >> 4) >> level).max(1);
    let at = |u: i32, v: i32| {
        let u = wrap(u, w, r[CLAMP] & 3, r[REGION], level);
        let v = wrap(v, h, r[CLAMP] >> 2 & 3, r[REGION + 1], level);
        texel(r, data, level, u, v)
    };
    if !linear {
        return at(u >> 4, v >> 4);
    }
    // Between the centres of four texels.
    let (u, v) = (u - 8, v - 8);
    let (fu, fv) = (u & 15, v & 15);
    let (u, v) = (u >> 4, v >> 4);
    let [a, b, c, d] = [at(u, v), at(u + 1, v), at(u, v + 1), at(u + 1, v + 1)];
    std::array::from_fn(|n| ((a[n] * (16 - fu) + b[n] * fu) * (16 - fv) + (c[n] * (16 - fu) + d[n] * fu) * fv) >> 8)
}

/// The texture at a pixel: choose the level of detail and the filter.
fn filtered(r: &[u32], data: &[u32], flags: u32, plane: &dyn Fn(usize) -> f32) -> [i32; 4] {
    let fixed = flags & FIXED_UV != 0;
    let q = if fixed { 1.0 } else { plane(6) };
    let q = if q == 0.0 { 1.0 } else { q };
    let at = |level: u32, linear: bool| {
        let (u, v) = if fixed {
            (((plane(4) + 0.01).floor() as i32) >> level, ((plane(5) + 0.01).floor() as i32) >> level)
        } else {
            let w = (1i32 << (r[SIZE] & 15) >> level).max(1) as f32 * 16.0;
            let h = (1i32 << (r[SIZE] >> 4) >> level).max(1) as f32 * 16.0;
            ((plane(4) / q * w).floor() as i32, (plane(5) / q * h).floor() as i32)
        };
        sample(r, data, level, u, v, linear)
    };
    let lod = r[LOD];
    let k = ((lod << 20) as i32) >> 20;
    // The logarithm in sixteenths, as the bits of a float nearly are it.
    let log = ((q.to_bits() & 0x7fff_ffff) >> 19) as i32 - (127 << 4);
    let detail = if lod >> 21 & 1 != 0 { k } else { (-log << (lod >> 12 & 3)) + k };
    if detail <= 0 {
        return at(0, lod >> 17 & 1 != 0);
    }
    let (max, mode) = (lod >> 14 & 7, lod >> 18 & 7);
    let linear = matches!(mode, 1 | 4 | 5);
    match mode {
        0 | 1 => at(0, linear),
        2 | 4 => at((((detail + 8) >> 4) as u32).min(max), linear),
        _ => {
            let level = ((detail >> 4) as u32).min(max);
            let (a, b, f) = (at(level, linear), at((level + 1).min(max), linear), detail & 15);
            std::array::from_fn(|n| (a[n] * (16 - f) + b[n] * f) >> 4)
        }
    }
}

/// Draw the pixel at `x`, `y`: `color` and `depth` are what is in the buffers.
pub(crate) fn shade(r: &[u32], data: &[u32], x: i32, y: i32, color: &mut u32, depth: &mut u32) {
    let flags = r[FLAGS];
    if x < r[AREA] as i32 || x >= r[AREA + 1] as i32 || y < r[AREA + 2] as i32 || y >= r[AREA + 3] as i32 {
        return;
    }
    let vertices = &r[VERTICES..VERTICES + 6];
    let smooth = flags & ANTIALIAS != 0;
    let coverage = match r[KIND] {
        TRIANGLE if inside(vertices, x, y) => FULL,
        TRIANGLE if smooth => reach(vertices, x, y),
        LINE if smooth => line_coverage(vertices, x, y),
        LINE if on_line(vertices, x, y) => FULL,
        RECTANGLE => FULL,
        _ => 0,
    };
    if coverage <= 0 {
        return;
    }
    let dx = (x as f32) - f32::from_bits(r[ORIGIN]);
    let dy = (y as f32) - f32::from_bits(r[ORIGIN + 1]);
    let at_words = |at: usize| f32::from_bits(r[at]) + f32::from_bits(r[at + 1]) * dx + f32::from_bits(r[at + 2]) * dy;
    let plane = |n: usize| at_words(PLANES + 3 * n);
    let channel = |n: usize| (plane(n) + 0.5).floor().clamp(0.0, 255.0) as i32;
    let mut rgba = [channel(0), channel(1), channel(2), channel(3)];

    if flags & TEXTURED != 0 {
        let t = filtered(r, data, flags, &plane);
        // Bit 34 of TEX0 says whether the texture has alpha, 35 and 36 how.
        let alpha = r[FUNCTION] & 1 != 0;
        let modulate = |n: usize| (t[n] * rgba[n] >> 7).min(255);
        rgba = match r[FUNCTION] >> 1 & 3 {
            0 => [modulate(0), modulate(1), modulate(2), if alpha { modulate(3) } else { rgba[3] }],
            1 => [t[0], t[1], t[2], if alpha { t[3] } else { rgba[3] }],
            mode => {
                let lit = |n: usize| (modulate(n) + rgba[3]).min(255);
                let a = match (alpha, mode) {
                    (false, _) => rgba[3],
                    (true, 2) => (t[3] + rgba[3]).min(255),
                    _ => t[3],
                };
                [lit(0), lit(1), lit(2), a]
            }
        };
    }

    if flags & FOG != 0 {
        let f = (at_words(FOG_PLANE) + 0.5).floor().clamp(0.0, 255.0) as i32;
        let fog = split(r[FOG_COLOR]);
        for n in 0..3 {
            rgba[n] = (rgba[n] * f + fog[n] * (255 - f)) >> 8;
        }
    }

    let test = r[TEST];
    let (mut write_colour, mut write_depth, mut keep_alpha) = (true, true, false);
    if test & 1 != 0 {
        let reference = (test >> 4 & 255) as i32;
        let a = rgba[3];
        let passes = match test >> 1 & 7 {
            0 => false,
            1 => true,
            2 => a < reference,
            3 => a <= reference,
            4 => a == reference,
            5 => a >= reference,
            6 => a > reference,
            _ => a != reference,
        };
        if !passes {
            match test >> 12 & 3 {
                0 => return,
                1 => write_depth = false,
                2 => write_colour = false,
                _ => (write_depth, keep_alpha) = (false, true),
            }
        }
    }
    // What is covered in part leaves the depth as it is.
    write_depth &= coverage == FULL;
    let short = flags & SHORT != 0;
    // Only pixels whose alpha has the asked highest bit are drawn on.
    if test >> 14 & 1 != 0 && flags & NO_ALPHA == 0 {
        let bit = if short { *color >> 15 & 1 } else { *color >> 31 };
        if bit != test >> 15 & 1 {
            return;
        }
    }

    if flags & DEPTH != 0 {
        let base = r[Z];
        let step = f32::from_bits(r[Z_STEP]) * dx + f32::from_bits(r[Z_STEP + 1]) * dy;
        let away = (step.abs() + 0.5) as u32;
        let z = if step < 0.0 { base.saturating_sub(away) } else { base.saturating_add(away) };
        let z = z.min(r[Z_MAX]);
        let old = *depth & r[Z_MAX];
        let passes = match test >> 17 & 3 {
            0 => false,
            1 => true,
            2 => z >= old,
            _ => z > old,
        };
        if !passes {
            return;
        }
        if write_depth && flags & DEPTH_WRITE != 0 {
            *depth = *depth & !r[Z_MAX] | z;
        }
    }
    if !write_colour {
        return;
    }

    let old = *color;
    let under = if short { widen(old, 0, 128) } else { split(old) };
    if flags & BLEND != 0 && (flags & ALPHA_BIT_BLENDS == 0 || rgba[3] & 128 != 0) {
        let a = r[ALPHA];
        let pick = |which: u32, n: usize| [rgba[n], under[n], 0, 0][which as usize];
        let factor = match a >> 4 & 3 {
            0 => rgba[3],
            1 => under[3],
            _ => r[FIX] as i32,
        };
        let blend = |n: usize| {
            let v = ((pick(a & 3, n) - pick(a >> 2 & 3, n)) * factor >> 7) + pick(a >> 6 & 3, n);
            if flags & WRAP_COLOUR != 0 {
                v & 255
            } else {
                v.clamp(0, 255)
            }
        };
        rgba = [blend(0), blend(1), blend(2), rgba[3]];
    }
    if coverage < FULL {
        for n in 0..3 {
            rgba[n] = under[n] + ((rgba[n] - under[n]) * coverage >> 7);
        }
    }
    if flags & DITHER != 0 {
        let n = (y & 3) * 4 + (x & 3);
        let entry = r[DITHER_MATRIX + n as usize / 8] >> (4 * (n & 7)) & 7;
        let add = (entry as i32) << 29 >> 29;
        for c in rgba.iter_mut().take(3) {
            *c = (*c + add).clamp(0, 255);
        }
    }
    if keep_alpha || flags & NO_ALPHA != 0 {
        rgba[3] = under[3];
    } else if flags & SET_ALPHA != 0 {
        rgba[3] |= 128;
    }
    let [red, green, blue, alpha] = rgba.map(|v| v as u32);
    let mask = r[MASK];
    *color = if short {
        let v = red >> 3 | (green >> 3) << 5 | (blue >> 3) << 10 | (alpha >> 7) << 15;
        let m = mask >> 3 & 0x1f | mask >> 6 & 0x3e0 | mask >> 9 & 0x7c00 | mask >> 16 & 0x8000;
        v & !m | old & m
    } else {
        let v = red | green << 8 | blue << 16 | alpha << 24;
        v & !mask | old & mask
    };
}
