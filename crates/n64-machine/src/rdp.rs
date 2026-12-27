//! The graphics processor (RDP), in software: triangles and rectangles with
//! shading, textures from its 4 KB of texture memory, the colour combiner, the
//! blender and the depth buffer.
//!
//! Not modelled: coverage and anti-aliasing, mipmaps, dithering and noise,
//! chroma keys and YUV textures.
//!
//! With a graphics card the pixels are made by [`hardware`], and by the code
//! here without one. Both give the same pictures.

mod hardware;

use hardware::Hardware;
use lift_gpu::Bounds;

/// Red, green, blue and alpha, 0 to 255.
type Colour = [i32; 4];

const ZERO: Colour = [0; 4];
const ONE: Colour = [256; 4];

#[derive(Clone, Copy, Default)]
struct Tile {
    format: u32,
    size: u32,
    /// Both in units of 8 bytes of texture memory.
    line: u32,
    address: u32,
    palette: u32,
    /// Clamp, mirror, mask and shift of each coordinate.
    s: Wrap,
    t: Wrap,
    /// The corners, with two bits of fraction.
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
}

#[derive(Clone, Copy, Default)]
struct Wrap {
    clamp: bool,
    mirror: bool,
    mask: u32,
    shift: u32,
}

impl Wrap {
    fn bits(self) -> u32 {
        (self.mirror as u32) << 8 | (self.clamp as u32) << 9 | self.mask << 4 | self.shift
    }

    fn new(bits: u32) -> Wrap {
        Wrap { mirror: bits >> 8 & 1 != 0, clamp: bits >> 9 & 1 != 0, mask: bits >> 4 & 15, shift: bits & 15 }
    }

    /// The coordinate in the tile, with its 5 bits of fraction. `low` and
    /// `high` are the tile's edges with 2.
    fn apply(self, v: i32, low: u32, high: u32) -> i32 {
        let v = match self.shift {
            0..=10 => v >> self.shift,
            n => v << (16 - n),
        };
        let v = v - ((low as i32) << 3);
        if self.clamp || self.mask == 0 {
            v.clamp(0, (high as i32 - low as i32).max(0) << 3)
        } else {
            v
        }
    }

    /// A whole texel number, repeated or mirrored.
    fn repeat(self, mut n: i32) -> i32 {
        if self.mask != 0 {
            let mask = self.mask.min(10);
            if self.mirror && n >> mask & 1 != 0 {
                n = !n;
            }
            n &= (1 << mask) - 1;
        }
        n
    }
}

#[derive(Clone, Copy, Default)]
struct Image {
    address: u32,
    width: u32,
    size: u32,
}

/// What a pixel is made of before the combiner and blender.
#[derive(Clone, Copy, Default)]
struct Pixel {
    shade: Colour,
    /// Coordinates into the tile and the one after it.
    st: Option<(i32, i32)>,
    z: u32,
}

/// Start, and change for each pixel to the right and each line down, of a
/// value across a triangle.
#[derive(Clone, Copy, Default)]
struct Gradient {
    base: i32,
    dx: i32,
    edge: i32,
}

impl Gradient {
    /// `lines` below the start, `right` of the major edge in 16.16.
    fn at(self, lines: i32, right: i64) -> i32 {
        let v = self.base as i64 + self.edge as i64 * lines as i64 + ((self.dx as i64 * right) >> 16);
        v as i32
    }
}

/// The edges of a triangle and the values that change across it.
struct Triangle {
    major_left: bool,
    tile: usize,
    /// Lines, with two bits of fraction.
    top: i32,
    middle: i32,
    low: i32,
    /// Where each edge starts and how far it goes in a line, in 16.16: the
    /// lower minor one, the major one and the upper minor one.
    edges: [(i32, i32); 3],
    shade: Option<[Gradient; 4]>,
    texture: Option<[Gradient; 3]>,
    depth: Gradient,
    slope: u32,
}

impl Triangle {
    fn new(words: &[u64]) -> Triangle {
        let (a, b) = ((words[0] >> 32) as u32, words[0] as u32);
        let command = a >> 24;
        let line = |v: u32| (v << 18) as i32 >> 18;
        let edge = |n: usize| ((words[n] >> 32) as i32, words[n] as i32);
        // Each set of four values has integer and fraction parts in separate
        // words.
        let mut at = 4;
        let take = |at: usize, n: usize| {
            let part = |offset: usize| (words[at + offset] >> (48 - 16 * n)) as u16 as u32;
            let join = |int: usize, frac: usize| (part(int) << 16 | part(frac)) as i32;
            Gradient { base: join(0, 2), dx: join(1, 3), edge: join(4, 6) }
        };
        let mut shade = None;
        if command & 4 != 0 {
            shade = Some([0, 1, 2, 3].map(|n| take(at, n)));
            at += 8;
        }
        let mut texture = None;
        if command & 2 != 0 {
            texture = Some([0, 1, 2].map(|n| take(at, n)));
            at += 8;
        }
        let (mut depth, mut slope) = (Gradient::default(), 0);
        if command & 1 != 0 {
            let high = |w: u64| (w >> 32) as i32;
            depth = Gradient { base: high(words[at]), dx: words[at] as i32, edge: high(words[at + 1]) };
            let dy = words[at + 1] as i32;
            slope = (depth.dx.unsigned_abs().max(dy.unsigned_abs()) >> 13).min(0x3ffff);
        }
        Triangle {
            major_left: a >> 23 & 1 != 0,
            tile: (a >> 16 & 7) as usize,
            top: line(b),
            middle: line(b >> 16),
            low: line(a),
            edges: [edge(1), edge(2), edge(3)],
            shade,
            texture,
            depth,
            slope,
        }
    }

    /// The lines it may cover.
    fn lines(&self, r: &Rdp) -> std::ops::Range<i32> {
        let [_, top, _, bottom] = r.scissor;
        (self.top >> 2).max(top as i32)..((self.low + 3) >> 2).min(bottom as i32)
    }

    /// Pixels that no line of the triangle goes outside of. The edges are
    /// straight, so it is enough to look where each starts and ends.
    fn bounds(&self, r: &Rdp) -> Bounds {
        let lines = self.lines(r);
        if lines.is_empty() {
            return lift_gpu::NOTHING;
        }
        let turn = ((self.middle + 3) >> 2).clamp(lines.start, lines.end - 1);
        let spans = [lines.start, (turn - 1).max(lines.start), turn, lines.end - 1]
            .into_iter()
            .filter_map(|y| self.span(r, y));
        let (mut left, mut right) = (i64::MAX, 0);
        for (x0, x1, _) in spans {
            (left, right) = (left.min(x0), right.max(x1));
        }
        let narrow = |x: i64| x.clamp(0, u32::MAX as i64) as u32;
        Bounds { left: narrow(left), right: narrow(right), top: lines.start as u32, bottom: lines.end as u32 }
    }

    /// The pixels of line `y`, and where the major edge is.
    fn span(&self, r: &Rdp, y: i32) -> Option<(i64, i64, i64)> {
        let sub = y * 4;
        if sub + 3 < self.top || sub >= self.low {
            return None;
        }
        let [(xl, dl), (xh, dh), (xm, dm)] = self.edges;
        // The edges are stated for the line that the triangle starts in, and
        // the lower minor one for where it takes over.
        let along = |x: i32, step: i32, quarters: i32| x as i64 + ((step as i64 * quarters as i64) >> 2);
        let sampled = sub.max(self.top).min(self.low - 1);
        let start = (self.top >> 2) << 2;
        let major = along(xh, dh, sampled - start);
        let minor = if sampled < self.middle {
            along(xm, dm, sampled - start)
        } else {
            along(xl, dl, sampled - self.middle)
        };
        let (from, to) = if self.major_left { (major, minor) } else { (minor, major) };
        let [left, _, right, _] = r.scissor;
        let x0 = ((from + 0xffff) >> 16).max(left as i64);
        let x1 = ((to + 0xffff) >> 16).min(right.min(r.colour.width) as i64);
        Some((x0, x1, major))
    }
}

pub struct Rdp {
    hardware: Option<Box<Hardware>>,
    tmem: Box<[u8; 4096]>,
    tiles: [Tile; 8],
    colour: Image,
    texture: Image,
    depth: u32,
    scissor: [u32; 4],
    other: (u32, u32),
    combine: (u32, u32),
    fill: u32,
    fog: Colour,
    blend: Colour,
    primitive: Colour,
    environment: Colour,
    primitive_lod: i32,
    primitive_depth: u32,
}

impl Default for Rdp {
    fn default() -> Self {
        Rdp {
            hardware: None,
            tmem: Box::new([0; 4096]),
            tiles: [Tile::default(); 8],
            colour: Image::default(),
            texture: Image::default(),
            depth: 0,
            scissor: [0; 4],
            other: (0, 0),
            combine: (0, 0),
            fill: 0,
            fog: ZERO,
            blend: ZERO,
            primitive: ZERO,
            environment: ZERO,
            primitive_lod: 0,
            primitive_depth: 0,
        }
    }
}

/// How many 64-bit words a command takes.
pub fn length(first: u32) -> usize {
    match first >> 24 & 0x3f {
        c @ 0x08..=0x0f => 4 + if c & 4 != 0 { 8 } else { 0 } + if c & 2 != 0 { 8 } else { 0 } + if c & 1 != 0 { 2 } else { 0 },
        0x24 | 0x25 => 2,
        _ => 1,
    }
}

fn get(ram: &[u8], at: u32) -> u8 {
    ram.get(at as usize).copied().unwrap_or(0)
}
fn put(ram: &mut [u8], at: u32, v: u8) {
    if let Some(b) = ram.get_mut(at as usize) {
        *b = v;
    }
}
fn get16(ram: &[u8], at: u32) -> u16 {
    (get(ram, at) as u16) << 8 | get(ram, at + 1) as u16
}
fn put16(ram: &mut [u8], at: u32, v: u16) {
    put(ram, at, (v >> 8) as u8);
    put(ram, at + 1, v as u8);
}

fn colour(word: u32) -> Colour {
    word.to_be_bytes().map(i32::from)
}

fn five_bits(v: u16) -> Colour {
    let part = |shift: u32| {
        let v = (v >> shift & 31) as i32;
        v << 3 | v >> 2
    };
    [part(11), part(6), part(1), (v & 1) as i32 * 255]
}

fn intensity(i: i32, a: i32) -> Colour {
    [i, i, i, a]
}

/// Exponent and offset of the eight ranges of a stored depth.
const DEPTH: [(u32, u32); 8] =
    [(6, 0), (5, 0x20000), (4, 0x30000), (3, 0x38000), (2, 0x3c000), (1, 0x3e000), (0, 0x3f000), (0, 0x3f800)];

fn unpack_depth(v: u16) -> u32 {
    let (shift, base) = DEPTH[(v >> 13) as usize];
    base + (((v >> 2 & 0x7ff) as u32) << shift)
}

fn pack_depth(z: u32) -> u16 {
    let exponent = (z << 14).leading_ones().min(7);
    let (shift, _) = DEPTH[exponent as usize];
    (exponent << 13 | (z >> shift & 0x7ff) << 2) as u16
}

impl Rdp {
    /// Draw with the graphics card from now on.
    /// Returns the card's name.
    pub fn use_hardware(&mut self) -> Result<&'static str, String> {
        self.hardware = Some(Box::new(Hardware::new()?));
        Ok(lift_gpu::Rasterizer::adapter().unwrap_or("the graphics card"))
    }

    /// Make what has been commanded visible in `ram`.
    pub fn flush(&mut self, ram: &mut [u8]) {
        if let Some(mut h) = self.hardware.take() {
            h.flush(self, ram);
            self.hardware = Some(h);
        }
    }

    /// Before the processor's memory from `start` to `end` is read, draw what
    /// is still waiting to be drawn there.
    fn flush_over(&mut self, start: u32, end: u32, ram: &mut [u8]) {
        let Some(h) = &self.hardware else { return };
        let area = h.area();
        let over = |base: u32, size: u32| {
            let row = |y: u32| base + ((y * self.colour.width) << size >> 1);
            !area.is_empty() && start < row(area.bottom) && row(area.top) < end
        };
        if over(self.colour.address, self.colour.size) || h.uses_depth() && over(self.depth, 2) {
            self.flush(ram);
        }
    }

    /// Carry out one command, of [`length`] words. True if it asks for the
    /// interrupt that ends a list.
    pub fn command(&mut self, words: &[u64], ram: &mut [u8]) -> bool {
        let (a, b) = ((words[0] >> 32) as u32, words[0] as u32);
        let tile = (b >> 24 & 7) as usize;
        let corners = [a >> 12 & 0xfff, a & 0xfff, b >> 12 & 0xfff, b & 0xfff];
        match a >> 24 & 0x3f {
            0x08..=0x0f => self.triangle(words, ram),
            c @ (0x24 | 0x25) => self.textured_rectangle(words, c == 0x25, ram),
            0x29 => {
                self.flush(ram);
                return true;
            }
            0x2d => self.scissor = [corners[0] >> 2, corners[1] >> 2, corners[2] >> 2, corners[3] >> 2],
            0x2e => self.primitive_depth = (b >> 16 & 0x7fff) << 3,
            0x2f => self.other = (a & 0x00ff_ffff, b),
            0x30 => self.load_palette(tile, corners, ram),
            0x32 => {
                let t = &mut self.tiles[tile];
                [t.left, t.top, t.right, t.bottom] = corners;
            }
            0x33 => self.load_block(tile, corners, ram),
            0x34 => self.load_tile(tile, corners, ram),
            0x35 => {
                let t = &mut self.tiles[tile];
                (t.format, t.size) = (a >> 21 & 7, a >> 19 & 3);
                (t.line, t.address, t.palette) = (a >> 9 & 0x1ff, a & 0x1ff, b >> 20 & 15);
                (t.s, t.t) = (Wrap::new(b), Wrap::new(b >> 10));
            }
            0x36 => self.rectangle(corners, ram),
            0x37 => self.fill = b,
            0x38 => self.fog = colour(b),
            0x39 => self.blend = colour(b),
            0x3a => (self.primitive, self.primitive_lod) = (colour(b), (a & 0xff) as i32),
            0x3b => self.environment = colour(b),
            0x3c => self.combine = (a & 0x00ff_ffff, b),
            0x3d => self.texture = Image { address: b & 0x00ff_ffff, width: (a & 0x3ff) + 1, size: a >> 19 & 3 },
            0x3e => {
                if self.depth != b & 0x00ff_ffff {
                    self.flush(ram);
                    self.depth = b & 0x00ff_ffff;
                }
            }
            0x3f => {
                let image = Image { address: b & 0x00ff_ffff, width: (a & 0x3ff) + 1, size: a >> 19 & 3 };
                if (image.address, image.width, image.size) != (self.colour.address, self.colour.width, self.colour.size) {
                    self.flush(ram);
                    self.colour = image;
                }
            }            // Synchronisation, chroma keys and colour conversion.
            _ => {}
        }
        if self.hardware.as_ref().is_some_and(|h| h.is_full()) {
            self.flush(ram);
        }
        false
    }

    /// 0 and 1 are one and two cycles a pixel, 2 copies and 3 fills.
    fn cycle(&self) -> u32 {
        self.other.0 >> 20 & 3
    }

    // Loading texture memory.

    fn load_block(&mut self, tile: usize, [left, top, right, dxt]: [u32; 4], ram: &mut [u8]) {
        let t = self.tiles[tile];
        let image = self.texture;
        // Here the corners are whole texels.
        let texels = (right + 1).saturating_sub(left);
        let source = image.address + (((top * image.width + left) << image.size) >> 1);
        let bytes = ((texels << image.size) >> 1).min(4096);
        self.loading(source, source + bytes + 8, ram);
        for n in 0..bytes.div_ceil(8) {
            // Odd lines are stored with their halves swapped.
            let swap = if n * dxt >> 11 & 1 != 0 { 4 } else { 0 };
            for k in 0..8 {
                let v = get(ram, source + n * 8 + k);
                if t.size == 3 {
                    // Red and green in the lower half, blue and alpha above.
                    let texel = n * 2 + k / 4;
                    let at = (t.address * 8 + texel * 2 + k % 2) ^ swap;
                    let high = if k % 4 >= 2 { 0x800 } else { 0 };
                    self.tmem[(at & 0x7ff | high) as usize] = v;
                } else {
                    self.tmem[(((t.address + n) * 8 + (k ^ swap)) & 0xfff) as usize] = v;
                }
            }
        }
    }

    fn load_tile(&mut self, tile: usize, corners: [u32; 4], ram: &mut [u8]) {
        let t = &mut self.tiles[tile];
        [t.left, t.top, t.right, t.bottom] = corners;
        let t = *t;
        let image = self.texture;
        let [left, top, right, bottom] = corners.map(|c| c >> 2);
        let texel_at = |x: u32, y: u32| image.address + (((y * image.width + x) << image.size) >> 1);
        self.loading(texel_at(left, top), texel_at(right, bottom) + 8, ram);
        for (row, y) in (top..=bottom).enumerate() {
            let row = row as u32;
            let swap = if row & 1 != 0 { 4 } else { 0 };
            let line = (t.address + t.line * row) * 8;
            let source = image.address + (((y * image.width + left) << image.size) >> 1);
            let bytes = (((right + 1).saturating_sub(left) << image.size) + 1) >> 1;
            for k in 0..bytes.min(4096) {
                let v = get(ram, source + k);
                if t.size == 3 {
                    let high = if k % 4 >= 2 { 0x800 } else { 0 };
                    let at = (line + k / 4 * 2 + k % 2) ^ swap;
                    self.tmem[(at & 0x7ff | high) as usize] = v;
                } else {
                    self.tmem[((line + (k ^ swap)) & 0xfff) as usize] = v;
                }
            }
        }
    }

    fn load_palette(&mut self, tile: usize, [left, top, right, _]: [u32; 4], ram: &mut [u8]) {
        let t = self.tiles[tile];
        let count = ((right >> 2).saturating_sub(left >> 2) + 1).min(256);
        // The first colour can lie rows further on, in an image of any width.
        let source = self.texture.address + ((top >> 2) * self.texture.width + (left >> 2)) * 2;
        self.loading(source, source + 2 * count, ram);
        for n in 0..count {
            // Each colour fills 8 bytes, one copy for each of four texels.
            for k in 0..8 {
                self.tmem[((t.address * 8 + n * 8 + k) & 0xfff) as usize] = get(ram, source + n * 2 + k % 2);
            }
        }
    }

    /// Texture memory is about to be filled from memory between these.
    fn loading(&mut self, start: u32, end: u32, ram: &mut [u8]) {
        self.flush_over(start, end, ram);
        if let Some(h) = &mut self.hardware {
            h.texture_changed();
        }
    }

    // Sampling.
    fn texel(&self, t: &Tile, s: i32, u: i32) -> Colour {
        let (s, u) = (t.s.repeat(s) as u32, t.t.repeat(u) as u32);
        let swap = if u & 1 != 0 { 4 } else { 0 };
        let line = (t.address + t.line * u) * 8;
        let at = |offset: u32| (((line + offset) ^ swap) & 0xfff) as usize;
        let palette = self.other.0 >> 15 & 1 != 0;
        let look_up = |index: u32| {
            let e = 0x800 + index as usize * 8;
            let v = (self.tmem[e] as u16) << 8 | self.tmem[e + 1] as u16;
            if self.other.0 >> 14 & 1 != 0 {
                intensity((v >> 8) as i32, (v & 0xff) as i32)
            } else {
                five_bits(v)
            }
        };
        match t.size {
            0 => {
                let b = self.tmem[at(s / 2)] as u32;
                let v = if s & 1 == 0 { b >> 4 } else { b & 15 };
                match t.format {
                    _ if palette => look_up(t.palette * 16 + v),
                    3 => {
                        let i = v >> 1;
                        intensity((i << 5 | i << 2 | i >> 1) as i32, (v & 1) as i32 * 255)
                    }
                    _ => intensity(v as i32 * 17, v as i32 * 17),
                }
            }
            1 => {
                let v = self.tmem[at(s)] as u32;
                match t.format {
                    _ if palette => look_up(v),
                    3 => intensity((v >> 4) as i32 * 17, (v & 15) as i32 * 17),
                    _ => intensity(v as i32, v as i32),
                }
            }
            2 => {
                let v = (self.tmem[at(s * 2)] as u16) << 8 | self.tmem[at(s * 2 + 1)] as u16;
                match t.format {
                    3 => intensity((v >> 8) as i32, (v & 0xff) as i32),
                    _ => five_bits(v),
                }
            }
            _ => {
                let first = at(s * 2) & 0x7ff;
                let t = &self.tmem;
                [t[first], t[first + 1], t[first + 0x800], t[first + 0x801]].map(i32::from)
            }
        }
    }

    /// The colour at coordinates with 5 bits of fraction.
    fn sample(&self, tile: usize, s: i32, t: i32) -> Colour {
        let tile = &self.tiles[tile & 7];
        let s = tile.s.apply(s, tile.left, tile.right);
        let t = tile.t.apply(t, tile.top, tile.bottom);
        let (n, m) = (s >> 5, t >> 5);
        // Point sampling, or the filter of three texels of this console.
        if self.other.0 >> 13 & 1 == 0 {
            return self.texel(tile, n, m);
        }
        let (fs, ft) = (s & 31, t & 31);
        let (b, c) = (self.texel(tile, n + 1, m), self.texel(tile, n, m + 1));
        let (from, fs, ft, b, c) = if fs + ft < 32 {
            (self.texel(tile, n, m), fs, ft, b, c)
        } else {
            (self.texel(tile, n + 1, m + 1), 32 - fs, 32 - ft, c, b)
        };
        std::array::from_fn(|i| (from[i] + (((b[i] - from[i]) * fs + (c[i] - from[i]) * ft + 16) >> 5)).clamp(0, 255))
    }

    // Colour.

    /// The two stages of the combiner: `(a - b) * c + d` for colour and alpha.
    fn combine(&self, cycle: usize, combined: Colour, t0: Colour, t1: Colour, shade: Colour) -> Colour {
        let (a, b) = self.combine;
        let [ra, rb, rc, rd, aa, ab, ac, ad] = if cycle == 0 {
            [a >> 20 & 15, b >> 28 & 15, a >> 15 & 31, b >> 15 & 7, a >> 12 & 7, b >> 12 & 7, a >> 9 & 7, b >> 9 & 7]
        } else {
            [a >> 5 & 15, b >> 24 & 15, a & 31, b >> 6 & 7, b >> 21 & 7, b >> 3 & 7, b >> 18 & 7, b & 7]
        };
        let common = |n: u32| match n {
            0 => combined,
            1 => t0,
            2 => t1,
            3 => self.primitive,
            4 => shade,
            5 => self.environment,
            _ => ZERO,
        };
        let lod = [self.primitive_lod; 4];
        let pa = if ra == 6 { ONE } else { common(ra) };
        let pb = common(rb);
        let pc = match rc {
            0..=5 => common(rc),
            7 => [combined[3]; 4],
            8 => [t0[3]; 4],
            9 => [t1[3]; 4],
            10 => [self.primitive[3]; 4],
            11 => [shade[3]; 4],
            12 => [self.environment[3]; 4],
            14 => lod,
            _ => ZERO,
        };
        let pd = if rd == 6 { ONE } else { common(rd) };
        let alpha = |n: u32| if n == 6 { ONE } else { common(n) }[3];
        let factor = match ac {
            1..=5 => common(ac)[3],
            6 => self.primitive_lod,
            _ => 0,
        };
        let mix = |a: i32, b: i32, c: i32, d: i32| ((((a - b) * c + 128) >> 8) + d).clamp(0, 255);
        [
            mix(pa[0], pb[0], pc[0], pd[0]),
            mix(pa[1], pb[1], pc[1], pd[1]),
            mix(pa[2], pb[2], pc[2], pd[2]),
            mix(alpha(aa), alpha(ab), factor, alpha(ad)),
        ]
    }

    /// One stage of the blender: `(p * a + m * b) / (a + b)`.
    fn mix(&self, stage: u32, pixel: Colour, alpha: i32, shade_alpha: i32, memory: Colour) -> Colour {
        let low = self.other.1;
        let field = |shift: u32| low >> (shift - 2 * stage) & 3;
        let pick = |n: u32| match n {
            0 => pixel,
            1 => memory,
            2 => self.blend,
            _ => self.fog,
        };
        let (p, m) = (pick(field(30)), pick(field(22)));
        let a = match field(26) {
            0 => alpha,
            1 => self.fog[3],
            2 => shade_alpha,
            _ => 0,
        };
        let b = match field(18) {
            0 => 255 - a,
            1 => memory[3],
            2 => 255,
            _ => 0,
        };
        let sum = (a + b).max(1);
        let mut v: Colour = std::array::from_fn(|i| ((p[i] * a + m[i] * b + sum / 2) / sum).clamp(0, 255));
        v[3] = alpha;
        v
    }

    fn pixel_address(&self, x: u32, y: u32) -> u32 {
        self.colour.address + (((y * self.colour.width + x) << self.colour.size) >> 1)
    }

    fn read_pixel(&self, x: u32, y: u32, ram: &[u8]) -> Colour {
        let at = self.pixel_address(x, y);
        match self.colour.size {
            2 => five_bits(get16(ram, at)),
            3 => std::array::from_fn(|n| get(ram, at + n as u32) as i32),
            _ => intensity(get(ram, at) as i32, 255),
        }
    }

    fn write_pixel(&self, x: u32, y: u32, c: Colour, ram: &mut [u8]) {
        let at = self.pixel_address(x, y);
        match self.colour.size {
            2 => {
                let v = (c[0] >> 3) << 11 | (c[1] >> 3) << 6 | (c[2] >> 3) << 1 | 1;
                put16(ram, at, v as u16);
            }
            3 => (0..4).for_each(|n| put(ram, at + n, if n == 3 { 0xe0 } else { c[n as usize] as u8 })),
            _ => put(ram, at, c[0] as u8),
        }
    }

    /// Everything that happens to a pixel in the modes of one and two cycles.
    fn draw(&self, x: u32, y: u32, tile: usize, p: Pixel, slope: u32, ram: &mut [u8]) {
        let (high, low) = self.other;
        // The depth test comes first, as it saves the most.
        let z = if low >> 2 & 1 != 0 { self.primitive_depth } else { p.z };
        let depth_at = self.depth + (y * self.colour.width + x) * 2;
        if low >> 4 & 1 != 0 {
            let stored = unpack_depth(get16(ram, depth_at));
            let decal = low >> 10 & 3 == 3;
            let passes = if decal { z.abs_diff(stored) <= slope + 16 } else { z < stored };
            if !passes {
                return;
            }
        }
        let (t0, t1) = match p.st {
            Some((s, t)) => {
                let second = if high >> 20 & 3 == 1 { self.sample(tile + 1, s, t) } else { ZERO };
                (self.sample(tile, s, t), second)
            }
            None => (ZERO, ZERO),
        };
        let out = if high >> 20 & 3 == 1 {
            let first = self.combine(0, ZERO, t0, t1, p.shade);
            // The second stage sees the textures the other way round.
            self.combine(1, first, t1, t0, p.shade)
        } else {
            self.combine(1, ZERO, t0, t1, p.shade)
        };
        let mut alpha = out[3];
        // Compare with the blend colour, or cut out by coverage.
        if low & 1 != 0 && alpha < self.blend[3].max(1) {
            return;
        }
        if low >> 12 & 1 != 0 {
            if alpha < 128 {
                return;
            }
            alpha = 255;
        }
        let memory = if low >> 6 & 1 != 0 { self.read_pixel(x, y, ram) } else { ZERO };
        let forced = low >> 14 & 1 != 0;
        let (mut colour, mut stage) = (out, 0);
        if high >> 20 & 3 == 1 {
            colour = self.mix(0, colour, alpha, p.shade[3], memory);
            stage = 1;
        }
        if forced {
            colour = self.mix(stage, colour, alpha, p.shade[3], memory);
        } else {
            // Without blending only the first input passes.
            match low >> (30 - 2 * stage) & 3 {
                1 => colour = memory,
                2 => colour = self.blend,
                3 => colour = self.fog,
                _ => {}
            }
        }
        self.write_pixel(x, y, colour, ram);
        if low >> 5 & 1 != 0 {
            put16(ram, depth_at, pack_depth(z));
        }
    }

    // Primitives.

    fn fill_span(&self, x0: u32, x1: u32, y: u32, ram: &mut [u8]) {
        let bytes = (1u32 << self.colour.size) >> 1;
        for x in x0..x1 {
            let at = self.pixel_address(x, y);
            // The colour is a word, and each pixel takes the part of it that
            // falls on its address.
            for n in 0..bytes.max(1) {
                put(ram, at + n, self.fill.to_be_bytes()[((at + n) & 3) as usize]);
            }
        }
    }

    fn rectangle(&mut self, [x1, y1, x0, y0]: [u32; 4], ram: &mut [u8]) {
        // Filling and copying include the lower and right edges.
        let edge = if self.cycle() >= 2 { 4 } else { 0 };
        let [left, top, right, bottom] = self.scissor;
        let (x0, x1) = ((x0 >> 2).max(left), ((x1 + edge) >> 2).min(right).min(self.colour.width));
        let (y0, y1) = ((y0 >> 2).max(top), ((y1 + edge) >> 2).min(bottom));
        if let Some(mut h) = self.hardware.take() {
            let area = Bounds { left: x0, top: y0, right: x1, bottom: y1 };
            h.rectangle(self, hardware::RECTANGLE, 0, area, [0; 7]);
            self.hardware = Some(h);
            return;
        }
        for y in y0..y1 {
            if self.cycle() == 3 {
                self.fill_span(x0, x1, y, ram);
            } else {
                for x in x0..x1 {
                    self.draw(x, y, 0, Pixel::default(), 0, ram);
                }
            }
        }
    }

    fn textured_rectangle(&mut self, words: &[u64], flip: bool, ram: &mut [u8]) {
        let (a, b) = ((words[0] >> 32) as u32, words[0] as u32);
        let (c, d) = ((words[1] >> 32) as u32, words[1] as u32);
        let tile = (b >> 24 & 7) as usize;
        let (x1, y1, x0, y0) = (a >> 12 & 0xfff, a & 0xfff, b >> 12 & 0xfff, b & 0xfff);
        let (s, t) = ((c >> 16) as i16 as i32, c as i16 as i32);
        let (mut ds, dt) = ((d >> 16) as i16 as i32, d as i16 as i32);
        let copy = self.cycle() == 2;
        if copy {
            // Four pixels at a time.
            ds /= 4;
        }
        let edge = if self.cycle() >= 2 { 4 } else { 0 };
        let [left, top, right, bottom] = self.scissor;
        let (fx, fy) = (x0 >> 2, y0 >> 2);
        let (end_x, end_y) = (((x1 + edge) >> 2).min(right).min(self.colour.width), ((y1 + edge) >> 2).min(bottom));
        if let Some(mut h) = self.hardware.take() {
            let area = Bounds { left: fx.max(left), top: fy.max(top), right: end_x, bottom: end_y };
            let kind = if copy { hardware::COPY } else { hardware::TEXTURED };
            h.rectangle(self, kind, tile, area, [fx as i32, fy as i32, s, t, ds, dt, flip as i32]);
            self.hardware = Some(h);
            return;
        }
        for y in fy.max(top)..end_y {
            for x in fx.max(left)..end_x {
                let (mut across, mut down) = ((x - fx) as i32, (y - fy) as i32);
                if flip {
                    (across, down) = (down, across);
                }
                let st = (s + ((ds * across) >> 5), t + ((dt * down) >> 5));
                if copy {
                    let tile = &self.tiles[tile];
                    let (s, t) = (tile.s.apply(st.0, tile.left, tile.right), tile.t.apply(st.1, tile.top, tile.bottom));
                    let c = self.texel(tile, s >> 5, t >> 5);
                    if self.other.1 & 1 == 0 || c[3] != 0 {
                        self.write_pixel(x, y, c, ram);
                    }
                } else {
                    self.draw(x, y, tile, Pixel { st: Some(st), ..Pixel::default() }, 0, ram);
                }
            }
        }
    }

    fn triangle(&mut self, words: &[u64], ram: &mut [u8]) {
        let t = Triangle::new(words);
        if let Some(mut h) = self.hardware.take() {
            h.triangle(self, &t);
            self.hardware = Some(h);
            return;
        }
        let perspective = self.other.0 >> 19 & 1 != 0;
        for y in t.lines(self) {
            let Some((x0, x1, major)) = t.span(self, y) else { continue };
            let lines = y - (t.top >> 2);
            for x in x0..x1 {
                if self.cycle() == 3 {
                    self.fill_span(x as u32, x as u32 + 1, y as u32, ram);
                    continue;
                }
                let across = (x << 16) - major;
                let value = |g: Gradient| g.at(lines, across);
                let pixel = Pixel {
                    shade: t.shade.map_or(ZERO, |s| s.map(|g| (value(g) >> 16).clamp(0, 255))),
                    st: t.texture.map(|[s, v, w]| {
                        let (s, v, w) = (value(s), value(v), value(w));
                        if perspective {
                            let w = w.max(1) as i64;
                            let divide = |v: i32| ((v as i64 * 32768) / w).clamp(-32768, 32767) as i32;
                            (divide(s), divide(v))
                        } else {
                            (s >> 16, v >> 16)
                        }
                    }),
                    z: (value(t.depth) >> 13).clamp(0, 0x3ffff) as u32,
                };
                self.draw(x as u32, y as u32, t.tile, pixel, t.slope, ram);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: u32 = 0x1000;

    fn word(a: u32, b: u32) -> u64 {
        (a as u64) << 32 | b as u64
    }

    /// A processor drawing on a screen of 16 by 16 pixels of 16 bits.
    fn setup() -> (Rdp, Vec<u8>) {
        let mut r = Rdp::default();
        let mut ram = vec![0; 0x4000];
        for c in [word(0x3f10_000f, SCREEN), word(0x2d00_0000, 0x0004_0040)] {
            r.command(&[c], &mut ram);
        }
        (r, ram)
    }

    fn pixel(ram: &[u8], x: u32, y: u32) -> u16 {
        get16(ram, SCREEN + (y * 16 + x) * 2)
    }

    /// Both cycles of the combiner give `d`.
    fn combine_to(d: u32, alpha: u32) -> u64 {
        word(0x3c00_0000 | 15 << 20 | 31 << 15 | 7 << 12 | 7 << 9 | 15 << 5 | 31, 15 << 28 | 15 << 24 | 7 << 21 | 7 << 18 | d << 15 | 7 << 12 | alpha << 9 | d << 6 | 7 << 3 | alpha)
    }

    #[test]
    fn fill_and_shaded_triangle() {
        let (mut r, mut ram) = setup();
        r.command(&[word(0x2f30_0000, 0)], &mut ram);
        r.command(&[word(0x3700_0000, 0x07c1_07c1)], &mut ram);
        r.command(&[word(0x3600_0000 | 7 << 14 | 3 << 2, 4 << 14 | 2 << 2)], &mut ram);
        assert_eq!((pixel(&ram, 4, 2), pixel(&ram, 7, 3), pixel(&ram, 8, 3)), (0x07c1, 0x07c1, 0));
        // One cycle: the colour of the shade.
        r.command(&[word(0x2f00_0000, 0)], &mut ram);
        r.command(&[combine_to(4, 4)], &mut ram);
        // A right triangle with corners (2, 4), (10, 4) and (2, 12), red.
        let mut t = vec![
            word(0x0c80_0000 | 48, 48 << 16 | 16),
            word(10 << 16, -(1i32 << 16) as u32),
            word(2 << 16, 0),
            word(10 << 16, -(1i32 << 16) as u32),
        ];
        t.extend([word(0x00ff_0000, 0x0000_00ff), 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(t.len(), length((t[0] >> 32) as u32));
        r.command(&t, &mut ram);
        assert_eq!(pixel(&ram, 2, 4), 0xf801);
        assert_eq!((pixel(&ram, 9, 4), pixel(&ram, 10, 4)), (0xf801, 0));
        assert_eq!((pixel(&ram, 2, 11), pixel(&ram, 3, 11), pixel(&ram, 2, 12)), (0xf801, 0, 0));
    }

    #[test]
    fn textures() {
        let (mut r, mut ram) = setup();
        // An image of 4 by 2 texels at 0x2000, each its own colour.
        let texels: [u16; 8] = [0xf801, 0x07c1, 0x003f, 0xffff, 0x0001, 0x8001, 0x0401, 0x0021];
        for (n, t) in texels.into_iter().enumerate() {
            put16(&mut ram, 0x2000 + 2 * n as u32, t);
        }
        r.command(&[word(0x3d10_0003, 0x2000)], &mut ram);
        r.command(&[word(0x3510_0200, 7 << 24)], &mut ram);
        r.command(&[word(0x3400_0000, 7 << 24 | 12 << 12 | 4)], &mut ram);
        r.command(&[word(0x3510_0200, 0)], &mut ram);
        r.command(&[word(0x3200_0000, 12 << 12 | 4)], &mut ram);
        // Copy mode: the texels as they are.
        r.command(&[word(0x2f20_0000, 0)], &mut ram);
        r.command(&[word(0x2400_0000 | 3 << 14 | 1 << 2, 0), word(0, 0x1000 << 16 | 0x400)], &mut ram);
        let drawn: Vec<u16> = (0..2).flat_map(|y| (0..4).map(move |x| (x, y))).map(|(x, y)| pixel(&ram, x, y)).collect();
        assert_eq!(drawn, texels);
        // One cycle, twice as wide, taking the texel.
        r.command(&[word(0x2f00_0000, 0)], &mut ram);
        r.command(&[combine_to(1, 1)], &mut ram);
        r.command(&[word(0x2400_0000 | 8 << 14 | 9 << 2, 8 << 2), word(0, 0x200 << 16 | 0x400)], &mut ram);
        assert_eq!((pixel(&ram, 0, 8), pixel(&ram, 1, 8), pixel(&ram, 2, 8)), (0xf801, 0xf801, 0x07c1));
    }

    /// Commands drawn in software and by the graphics card must give the same
    /// memory.
    fn same(commands: &[&[u64]], ram: &[u8]) -> usize {
        let mut hardware = Rdp::default();
        if let Err(e) = hardware.use_hardware() {
            assert!(lift_gpu::Rasterizer::adapter().is_none(), "the shader does not load: {e}");
            eprintln!("skipped: {e}");
            return usize::MAX;
        }
        let mut software = Rdp::default();
        let (mut a, mut b) = (ram.to_vec(), ram.to_vec());
        for c in commands {
            software.command(c, &mut a);
            hardware.command(c, &mut b);
        }
        hardware.flush(&mut b);
        let differences: Vec<usize> = (0..a.len()).filter(|&n| a[n] != b[n]).collect();
        assert!(differences.is_empty(), "{} bytes differ, first at {:#x}", differences.len(), differences[0]);
        a.iter().zip(ram).filter(|(x, y)| x != y).count()
    }

    /// A pseudo-random number.
    fn random(seed: &mut u64) -> u32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed as u32
    }

    #[test]
    fn hardware_draws_the_same() {
        let mut drawn = 0usize;
        for round in 0..300u64 {
            let mut seed = round * 0x9e37_79b9 + 1;
            let r = &mut seed;
            let mut ram = vec![0; 0x20000];
            ram.iter_mut().for_each(|b| *b = random(r) as u8);
            let size = 2 + (random(r) % 4 == 0) as u32;
            let mut list: Vec<Vec<u64>> = vec![
                vec![word(0x3f00_003f | size << 19, SCREEN)],
                vec![word(0x3e00_0000, 0x8000)],
                vec![word(0x2d00_0000, (64 << 2) << 12 | 48 << 2)],
                vec![word(0x3d10_001f, 0x10000)],
            ];
            // Two tiles of texture memory, of any format.
            for tile in 0..2 {
                let (format, bits) = (random(r) % 5, random(r) % 4);
                let line = 8 << 9;
                let wrap = random(r) & 0x000f_ffff;
                list.push(vec![word(0x3510_0000 | line | tile * 256, 7 << 24)]);
                list.push(vec![word(0x3400_0000, 7 << 24 | (31 << 2) << 12 | 31 << 2)]);
                let shifts = wrap & 0x3c0f;
                let set = 0x3500_0000 | format << 21 | bits << 19 | line | tile * 256;
                list.push(vec![word(set, tile << 24 | wrap & !0x3c0f | shifts & 0x0401)]);
                list.push(vec![word(0x3200_0000, tile << 24 | (31 << 2) << 12 | 31 << 2)]);
            }
            for command in [0x37, 0x38, 0x39, 0x3a, 0x3b] {
                list.push(vec![word(command << 24 | random(r) & 0xff, random(r))]);
            }
            list.push(vec![word(0x2e00_0000, random(r))]);
            for _ in 0..8 {
                let cycle = [0, 0, 0, 1, 1, 3][random(r) as usize % 6];
                let other = random(r) & 0x000f_ffff | cycle << 20;
                let mut low = random(r);
                // Often without the tests that reject pixels.
                if random(r) % 3 != 0 {
                    low &= !0x1011;
                }
                if cycle == 3 {
                    low = 0;
                }
                list.push(vec![word(0x2f00_0000 | other, low)]);
                list.push(vec![word(0x3c00_0000 | random(r) & 0x00ff_ffff, random(r))]);
                let kind = random(r) % 8;
                if kind < 6 {
                    // A triangle with everything.
                    let top = random(r) % 80;
                    let middle = top + random(r) % 60;
                    let low = middle + random(r) % 60;
                    let left = random(r) & 1 << 23;
                    let edge = |r: &mut u64, from: u32| {
                        let x = (from << 16) + random(r) % (32 << 16);
                        // Now and then so flat that following an edge needs more
                        // than 32 bits to follow.
                        let step = (random(r) % (1 << 16)).wrapping_sub(1 << 15);
                        word(x, if random(r) % 8 == 0 { step << 8 } else { step })
                    };
                    // The major edge on its own side of the other two.
                    let (major, minor) = if left != 0 { (0, 32) } else { (32, 0) };
                    let mut t = vec![
                        word(0x0f00_0000 | left | low, middle << 16 | top),
                        edge(r, minor),
                        edge(r, major),
                        edge(r, minor),
                    ];
                    for _ in 0..18 {
                        let value = (random(r) as u64) << 32 | random(r) as u64;
                        t.push(value & 0x00ff_03ff_00ff_03ff);
                    }
                    assert_eq!(t.len(), length((t[0] >> 32) as u32));
                    list.push(t);
                } else {
                    let (x, y) = (random(r) % 200, random(r) % 150);
                    let corner = ((x + random(r) % 80) << 12) | (y + random(r) % 80);
                    if kind == 6 {
                        list.push(vec![word(0x3600_0000 | corner, x << 12 | y)]);
                    } else {
                        let flip = (random(r) & 1) << 24;
                        let tile = (random(r) & 1) << 24;
                        list.push(vec![
                            word(0x2400_0000 | flip | corner, tile | x << 12 | y),
                            (random(r) as u64) << 32 | (random(r) & 0x0fff_0fff) as u64,
                        ]);
                    }
                }
            }
            let commands: Vec<&[u64]> = list.iter().map(Vec::as_slice).collect();
            let bytes = same(&commands, &ram);
            if bytes == usize::MAX {
                return;
            }
            drawn += bytes;
        }
        assert!(drawn > 1_000_000, "only {drawn} bytes drawn");
    }

    #[test]
    fn depth() {        for z in [0, 1 << 6, 0x1ffc0, 0x20000, 0x3f000, 0x3ffff] {
            assert_eq!(unpack_depth(pack_depth(z)), z, "{z:#x}");
        }
        assert_eq!(unpack_depth(0xfffc), 0x3ffff, "what programs clear with");
    }
}
