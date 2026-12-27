//! The graphics synthesizer and the interface that unpacks its commands.
//!
//! Local memory is laid out line by line, not in the console's swizzled blocks.
//! That only shows where a program writes in one format and reads in another.
//! Not drawn: antialiasing.

use crate::raster::{self, split, widen, STRIDE};
use crate::{HEIGHT, WIDTH};
use lift_gpu::{Batch, Bounds, Rasterizer, Surface};
use std::collections::VecDeque;

const MEMORY: usize = 4 << 20;

/// Pixel formats.
const CT24: u32 = 0x01;
const CT16: u32 = 0x02;
const CT16S: u32 = 0x0a;
const T8: u32 = 0x13;
const T4: u32 = 0x14;
const Z32: u32 = 0x30;
const Z24: u32 = 0x31;
const Z16: u32 = 0x32;
const Z16S: u32 = 0x3a;

fn bits_per_pixel(psm: u32) -> u32 {
    match psm {
        CT16 | CT16S | Z16 | Z16S => 16,
        CT24 => 24,
        T8 => 8,
        T4 => 4,
        _ => 32,
    }
}

#[derive(Clone, Copy, Default)]
struct Vertex {
    /// In sixteenths of a pixel, relative to the window.
    x: i32,
    y: i32,
    z: u32,
    rgba: [i32; 4],
    /// Texel coordinates in sixteenths, or `s`, `t` and `q`.
    u: f32,
    v: f32,
    q: f32,
    fog: u8,
}

#[derive(Clone, Copy, Default)]
struct Context {
    tex0: u64,
    clamp: u64,
    offset: u64,
    scissor: u64,
    alpha: u64,
    test: u64,
    frame: u64,
    zbuf: u64,
    tex1: u64,
    /// Where the smaller levels of the texture are: 1 to 3, and 4 to 6.
    miptbp: [u64; 2],
    fba: u64,
}

/// A transfer of an image into local memory.
#[derive(Default)]
struct Upload {
    active: bool,
    x: u32,
    y: u32,
    /// Bits that do not make a whole pixel yet.
    rest: u64,
    held: u32,
}

pub(crate) struct Gs {
    memory: Box<[u8]>,
    context: [Context; 2],
    prim: u64,
    prmode: u64,
    prmode_controls: bool,
    rgbaq: u64,
    st: u64,
    uv: u64,
    texa: u64,
    fog: u8,
    fogcol: u64,
    dimx: u64,
    dthe: u64,
    colclamp: u64,
    pabe: u64,
    /// A transfer from local memory: the pixels that are left.
    download: VecDeque<u8>,
    queue: Vec<Vertex>,
    bitbltbuf: u64,
    trxpos: u64,
    trxreg: u64,
    upload: Upload,
    /// Registers of the display, which the CPU writes.
    pmode: u64,
    display: [(u64, u64); 2],
    pub csr: u64,
    picture: Vec<u32>,
    /// Primitives that wait for the card, and the memory they read.
    batch: Batch,
    textures: Vec<((u32, u32), u32)>,
    target: Target,
    depth_used: bool,
    /// The row below the last that is drawn to.
    bottom: u32,
    card: Option<Card>,
}

fn bits(v: u64, from: u32, count: u32) -> u32 {
    (v >> from) as u32 & ((1u64 << count) - 1) as u32
}

impl Vertex {
    /// What the planes of a primitive describe.
    fn values(&self) -> [f32; 8] {
        let [r, g, b, a] = self.rgba.map(|v| v as f32);
        [r, g, b, a, self.u, self.v, self.q, self.fog as f32]
    }
}

/// Where the pixels of a primitive are and what changes across them.
struct Shape {
    kind: u32,
    origin: (f32, f32),
    planes: [[f32; 3]; 8],
    /// Depth at the origin, and its steps per column and row.
    z: (u32, f32, f32),
    /// Those of a triangle or line, for the test of which pixels it covers.
    vertices: [i32; 6],
}

/// The buffers that are drawn to.
#[derive(Clone, Copy, Default, PartialEq)]
struct Target {
    frame: u32,
    width: u32,
    psm: u32,
    depth: u32,
    depth_psm: u32,
}

struct Card {
    raster: Rasterizer,
    color: Vec<u32>,
    depth: Vec<u32>,
}
impl Gs {
    pub fn new() -> Self {
        Gs {
            memory: vec![0; MEMORY].into(),
            context: [Context::default(); 2],
            prim: 0,
            prmode: 0,
            prmode_controls: false,
            rgbaq: 0,
            st: 0,
            uv: 0,
            texa: 0,
            fog: 0,
            fogcol: 0,
            dimx: 0,
            dthe: 0,
            colclamp: 1,
            pabe: 0,
            download: VecDeque::new(),
            queue: vec![],
            bitbltbuf: 0,
            trxpos: 0,
            trxreg: 0,
            upload: Upload::default(),
            pmode: 0,
            display: [(0, 0); 2],
            csr: 0x551b_4000,
            picture: vec![0; WIDTH * HEIGHT],
            batch: Batch::new(STRIDE),
            textures: vec![],
            target: Target::default(),
            depth_used: false,
            bottom: 0,
            card: None,
        }
    }

    pub fn vsync(&mut self) {
        // The vertical blank flag, and the field that is next.
        self.csr = self.csr | 8 ^ 0x2000;
    }

    /// The flags are cleared by writing ones.
    pub fn clear_status(&mut self, v: u32) {
        self.csr &= !(v as u64 & 0x1f);
    }

    /// A word written to a register of the display.
    pub fn privileged(&mut self, at: u32, v: u32) {
        let put = |to: &mut u64| {
            let shift = 8 * (at & 4);
            *to = *to & !(0xffff_ffff << shift) | (v as u64) << shift;
        };
        match at & !7 {
            0x00 => put(&mut self.pmode),
            0x70 => put(&mut self.display[0].0),
            0x80 => put(&mut self.display[0].1),
            0x90 => put(&mut self.display[1].0),
            0xa0 => put(&mut self.display[1].1),
            _ => {}
        }
    }

    /// Byte address of a pixel, in a buffer at `base` bytes and `width` pixels
    /// wide.
    fn at(base: u32, width: u32, x: u32, y: u32, psm: u32) -> usize {
        let index = y as usize * width as usize + x as usize;
        let bytes = match bits_per_pixel(psm) {
            16 => 2 * index,
            8 => index,
            4 => index / 2,
            _ => 4 * index,
        };
        (base as usize + bytes) % MEMORY
    }

    fn get(&self, at: usize, size: usize) -> u32 {
        (0..size).fold(0, |v, n| v | (self.memory[(at + n) % MEMORY] as u32) << (8 * n))
    }
    fn put(&mut self, at: usize, size: usize, v: u32) {
        for n in 0..size {
            self.memory[(at + n) % MEMORY] = (v >> (8 * n)) as u8;
        }
    }

    /// The picture the display circuit that is on shows.
    pub fn picture(&mut self) -> &[u32] {
        self.flush();
        self.picture.fill(0);
        let circuit = if self.pmode & 2 != 0 { 1 } else { 0 };
        if self.pmode & 3 == 0 {
            return &self.picture;
        }
        let (buffer, window) = self.display[circuit];
        let (base, width, psm) = (bits(buffer, 0, 9) * 8192, bits(buffer, 9, 6) * 64, bits(buffer, 15, 5));
        let (x0, y0) = (bits(buffer, 32, 11), bits(buffer, 43, 11));
        let w = ((bits(window, 32, 12) + 1) / (bits(window, 23, 4) + 1)).min(720);
        let h = ((bits(window, 44, 11) + 1) / (bits(window, 27, 2) + 1)).min(576);
        if width == 0 {
            return &self.picture;
        }
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let (sx, sy) = (x0 + (x * w as usize / WIDTH) as u32, y0 + (y * h as usize / HEIGHT) as u32);
                let at = Self::at(base, width, sx, sy, psm);
                let [r, g, b, _] = match psm {
                    CT16 | CT16S => widen(self.get(at, 2), 0, 0),
                    _ => split(self.get(at, 4)),
                };
                self.picture[y * WIDTH + x] = (r as u32) << 16 | (g as u32) << 8 | b as u32;
            }
        }
        &self.picture
    }

    pub fn write(&mut self, register: u32, v: u64) {
        let n = (register & 1) as usize;
        match register {
            0x00 => {
                self.prim = v;
                self.queue.clear();
            }
            0x01 => self.rgbaq = v,
            0x02 => self.st = v,
            0x03 => self.uv = v,
            // The variants with fog have a shorter depth.
            0x04 | 0x0c => {
                self.fog = (v >> 56) as u8;
                self.vertex(v & 0x00ff_ffff_ffff_ffff, register == 0x04);
            }
            0x05 => self.vertex(v, true),
            0x0a => self.fog = (v >> 56) as u8,
            0x14 | 0x15 => self.context[n].tex1 = v,
            0x34 | 0x35 => self.context[n].miptbp[0] = v,
            0x36 | 0x37 => self.context[n].miptbp[1] = v,
            0x3d => self.fogcol = v,
            0x44 => self.dimx = v,
            0x45 => self.dthe = v,
            0x46 => self.colclamp = v,
            0x49 => self.pabe = v,
            0x4a | 0x4b => self.context[n].fba = v,
            0x0d => self.vertex(v, false),
            0x06 | 0x07 => self.context[n].tex0 = v,
            0x08 | 0x09 => self.context[n].clamp = v,
            // Changes only the colour table of TEX0.
            0x16 | 0x17 => {
                let keep = 0x3f << 20 | u64::MAX << 37;
                self.context[n].tex0 = self.context[n].tex0 & !keep | v & keep;
            }
            0x18 | 0x19 => self.context[n].offset = v,
            0x1a => self.prmode_controls = v & 1 == 0,
            0x1b => self.prmode = v,
            0x3b => self.texa = v,
            0x40 | 0x41 => self.context[n].scissor = v,
            0x42 | 0x43 => self.context[n].alpha = v,
            0x47 => self.context[0].test = v,
            0x48 => self.context[1].test = v,
            0x4c | 0x4d => self.context[n].frame = v,
            0x4e | 0x4f => self.context[n].zbuf = v,
            0x50 => self.bitbltbuf = v,
            0x51 => self.trxpos = v,
            0x52 => self.trxreg = v,
            0x53 => {
                self.upload = Upload { active: v & 3 == 0, ..Upload::default() };
                if v & 3 == 2 {
                    self.flush();
                    self.copy();
                }
                if v & 3 == 1 {
                    self.flush();
                    self.start_download();
                }
            }
            0x54 => self.upload(v),
            // FINISH: everything is drawn at once.
            0x61 => self.csr |= 2,
            _ => {}
        }
    }

    fn vertex(&mut self, v: u64, draw: bool) {
        let attributes = if self.prmode_controls { self.prim & 7 | self.prmode & !7 } else { self.prim };
        let context = self.context[(attributes >> 9 & 1) as usize];
        let fixed = attributes & 0x100 != 0;
        let (u, t, q) = if fixed {
            (bits(self.uv, 0, 14) as f32, bits(self.uv, 16, 14) as f32, 1.0)
        } else {
            (
                f32::from_bits(self.st as u32),
                f32::from_bits((self.st >> 32) as u32),
                f32::from_bits((self.rgbaq >> 32) as u32),
            )
        };
        self.queue.push(Vertex {
            x: bits(v, 0, 16) as i32 - bits(context.offset, 0, 16) as i32,
            y: bits(v, 16, 16) as i32 - bits(context.offset, 32, 16) as i32,
            z: (v >> 32) as u32,
            rgba: split(self.rgbaq as u32),
            u,
            v: t,
            q,
            fog: self.fog,
        });
        let kind = self.prim & 7;
        let needed = [1, 2, 2, 3, 3, 3, 2, usize::MAX][kind as usize];
        if self.queue.len() < needed {
            return;
        }
        let q = self.queue.clone();
        if draw {
            let c = &context;
            match kind {
                0 => self.line(c, attributes, q[0], q[0]),
                1 | 2 => self.line(c, attributes, q[0], q[1]),
                3..=5 => self.triangle(c, attributes, [q[0], q[1], q[2]]),
                _ => self.sprite(c, attributes, q[0], q[1]),
            }
        }
        // What a strip or fan keeps for the next one.
        match kind {
            2 | 4 => drop(self.queue.remove(0)),
            5 => drop(self.queue.remove(1)),
            _ => self.queue.clear(),
        }
    }

    fn line(&mut self, c: &Context, attributes: u64, a: Vertex, b: Vertex) {
        // An antialiased line also reaches into the pixels after it.
        let more = if attributes & 0x80 != 0 { 16 } else { 0 };
        let area = Self::covered(
            c,
            ((a.x.min(b.x) >> 4) * 16, (a.x.max(b.x) >> 4) * 16 + 16 + more),
            ((a.y.min(b.y) >> 4) * 16, (a.y.max(b.y) >> 4) * 16 + 16 + more),
        );
        // What changes, changes along the longer of the two directions.
        let (dx, dy) = ((b.x - a.x) as f32 / 16.0, (b.y - a.y) as f32 / 16.0);
        let squared = dx * dx + dy * dy;
        let slope = |from: f32, to: f32| {
            let along = if squared == 0.0 { 0.0 } else { (to - from) / squared };
            [along * dx, along * dy]
        };
        let (from, to) = (a.values(), b.values());
        let planes = std::array::from_fn(|i| {
            if i < 4 && attributes & 8 == 0 {
                [to[i], 0.0, 0.0]
            } else {
                let [x, y] = slope(from[i], to[i]);
                [from[i], x, y]
            }
        });
        let [x, y] = slope(a.z as f32, b.z as f32);
        let origin = (a.x as f32 / 16.0, a.y as f32 / 16.0);
        let vertices = [a.x, a.y, b.x, b.y, 0, 0];
        self.emit(c, attributes, area, Shape { kind: raster::LINE, origin, planes, z: (a.z, x, y), vertices });
    }
    /// The pixels that a rectangle of window coordinates covers and the scissor
    /// lets through.
    fn covered(c: &Context, x: (i32, i32), y: (i32, i32)) -> Bounds {
        let s = c.scissor;
        let up = |v: i32| (v + 15) >> 4;
        let clip = |v: i32| v.clamp(0, 2048) as u32;
        Bounds {
            left: clip(up(x.0).max(bits(s, 0, 11) as i32)),
            top: clip(up(y.0).max(bits(s, 32, 11) as i32)),
            right: clip(up(x.1).min(bits(s, 16, 11) as i32 + 1)),
            bottom: clip(up(y.1).min(bits(s, 48, 11) as i32 + 1)),
        }
    }

    fn sprite(&mut self, c: &Context, attributes: u64, a: Vertex, b: Vertex) {
        let area = Self::covered(c, (a.x.min(b.x), a.x.max(b.x)), (a.y.min(b.y), a.y.max(b.y)));
        let values = b.values();
        let mut planes: [[f32; 3]; 8] = std::array::from_fn(|i| [values[i], 0.0, 0.0]);
        // Texture coordinates run from one corner to the other.
        let origin = (a.x as f32 / 16.0, a.y as f32 / 16.0);
        let slope =
            |from: f32, to: f32, length: i32| if length == 0 { 0.0 } else { (to - from) * 16.0 / length as f32 };
        planes[4] = [a.u, slope(a.u, b.u, b.x - a.x), 0.0];
        planes[5] = [a.v, 0.0, slope(a.v, b.v, b.y - a.y)];
        self.emit(
            c,
            attributes,
            area,
            Shape { kind: raster::RECTANGLE, origin, planes, z: (b.z, 0.0, 0.0), vertices: [0; 6] },
        );
    }

    fn triangle(&mut self, c: &Context, attributes: u64, mut v: [Vertex; 3]) {
        let edge = |a: &Vertex, b: &Vertex, x: i64, y: i64| {
            (b.x - a.x) as i64 * (y - a.y as i64) - (b.y - a.y) as i64 * (x - a.x as i64)
        };
        let last = v[2];
        let area = edge(&v[0], &v[1], v[2].x as i64, v[2].y as i64);
        if area == 0 {
            return;
        }
        // Coverage is tested for one way round.
        if area < 0 {
            v.swap(0, 1);
        }
        let span = |f: fn(&Vertex) -> i32| {
            let all = v.iter().map(f);
            (all.clone().min().unwrap_or(0), all.max().unwrap_or(0))
        };
        let bounds = Self::covered(c, span(|v| v.x), span(|v| v.y));
        if bounds.is_empty() {
            return;
        }
        // Each attribute as a plane through the three vertices.
        let (x1, y1) = ((v[1].x - v[0].x) as f64 / 16.0, (v[1].y - v[0].y) as f64 / 16.0);
        let (x2, y2) = ((v[2].x - v[0].x) as f64 / 16.0, (v[2].y - v[0].y) as f64 / 16.0);
        let det = x1 * y2 - x2 * y1;
        let plane = |a: f64, b: f64, c: f64| {
            let (d1, d2) = (b - a, c - a);
            [a, (d1 * y2 - d2 * y1) / det, (d2 * x1 - d1 * x2) / det]
        };
        let values = v.map(|v| v.values());
        let mut planes: [[f32; 3]; 8] = std::array::from_fn(|i| {
            plane(values[0][i] as f64, values[1][i] as f64, values[2][i] as f64).map(|v| v as f32)
        });
        if attributes & 8 == 0 {
            for (i, p) in planes.iter_mut().take(4).enumerate() {
                *p = [last.rgba[i] as f32, 0.0, 0.0];
            }
        }
        let z = plane(v[0].z as f64, v[1].z as f64, v[2].z as f64);
        let origin = (v[0].x as f32 / 16.0, v[0].y as f32 / 16.0);
        let vertices = [v[0].x, v[0].y, v[1].x, v[1].y, v[2].x, v[2].y];
        let shape = Shape { kind: raster::TRIANGLE, origin, planes, z: (v[0].z, z[1] as f32, z[2] as f32), vertices };
        self.emit(c, attributes, bounds, shape);
    }

    /// Put a primitive into a record, and draw it or leave that to the card.
    fn emit(&mut self, c: &Context, attributes: u64, area: Bounds, shape: Shape) {
        if area.is_empty() {
            return;
        }
        let (fbp, width, psm) = (bits(c.frame, 0, 9) * 8192, bits(c.frame, 16, 6) * 64, bits(c.frame, 24, 6));
        let (zbp, zpsm) = (bits(c.zbuf, 0, 9) * 8192, 0x30 | bits(c.zbuf, 24, 4));
        if width == 0 {
            return;
        }
        let area = Bounds { right: area.right.min(width), ..area };
        let target = Target { frame: fbp, width, psm, depth: zbp, depth_psm: zpsm };
        if target != self.target || self.batch.is_full() || self.batch.data.len() >= 1 << 22 {
            self.flush();
            self.target = target;
        }

        let mut r = [0; STRIDE];
        let test = c.test as u32;
        let testing = test >> 16 & 1 != 0;
        let write = testing && c.zbuf >> 32 & 1 == 0;
        // A test that always passes and writes nothing needs no depth buffer.
        let depth = testing && (write || test >> 17 & 3 != 1);
        let mut flags = 0;
        if attributes & 0x10 != 0 {
            flags |= raster::TEXTURED;
            let (levels, table) = self.texture(c);
            r[raster::TEXTURE] = levels[0].0;
            r[raster::TABLE] = table;
            for (to, &(at, width)) in r[raster::LEVELS..].chunks_exact_mut(2).zip(&levels[1..]) {
                to.copy_from_slice(&[at, width]);
            }
            let t = c.tex1;
            r[raster::LOD] = bits(t, 32, 12)
                | bits(t, 19, 2) << 12
                | bits(t, 2, 3).min(levels.len() as u32 - 1) << 14
                | bits(t, 5, 1) << 17
                | bits(t, 6, 3) << 18
                | bits(t, 0, 1) << 21;
            r[raster::REGION] = bits(c.clamp, 4, 10) | bits(c.clamp, 14, 10) << 16;
            r[raster::REGION + 1] = bits(c.clamp, 24, 10) | bits(c.clamp, 34, 10) << 16;
            r[raster::FORMAT] = bits(c.tex0, 20, 6);
            r[raster::WIDTH] = bits(c.tex0, 14, 6).max(1) * 64;
            r[raster::TABLE_LAYOUT] = bits(c.tex0, 51, 10);
            r[raster::TEXA] = bits(self.texa, 0, 8) | bits(self.texa, 32, 8) << 8 | bits(self.texa, 15, 1) << 16;
            r[raster::SIZE] = bits(c.tex0, 26, 4).min(10) | bits(c.tex0, 30, 4).min(10) << 4;
            r[raster::CLAMP] = c.clamp as u32 & 15;
            r[raster::FUNCTION] = bits(c.tex0, 34, 3);
        }
        let short = matches!(psm, CT16 | CT16S);
        flags |= (attributes & 0x40 != 0) as u32 * raster::BLEND
            | (attributes & 0x100 != 0) as u32 * raster::FIXED_UV
            | short as u32 * raster::SHORT
            | (psm == CT24) as u32 * raster::NO_ALPHA
            | depth as u32 * raster::DEPTH
            | write as u32 * raster::DEPTH_WRITE
            | (attributes & 0x20 != 0) as u32 * raster::FOG
            | (attributes & 0x80 != 0 && shape.kind != raster::RECTANGLE) as u32 * raster::ANTIALIAS
            | (self.pabe & 1) as u32 * raster::ALPHA_BIT_BLENDS
            | (c.fba & 1) as u32 * raster::SET_ALPHA
            | (self.colclamp & 1 == 0) as u32 * raster::WRAP_COLOUR
            | (short && self.dthe & 1 != 0) as u32 * raster::DITHER;
        r[raster::FOG_COLOR] = self.fogcol as u32 & 0xff_ffff;
        r[raster::DITHER_MATRIX] = self.dimx as u32;
        r[raster::DITHER_MATRIX + 1] = (self.dimx >> 32) as u32;
        r[raster::FLAGS] = flags;
        r[raster::AREA..raster::AREA + 4].copy_from_slice(&[area.left, area.right, area.top, area.bottom]);
        r[raster::KIND] = shape.kind;
        for (to, from) in r[raster::VERTICES..].iter_mut().zip(shape.vertices) {
            *to = from as u32;
        }
        r[raster::TEST] = test;
        r[raster::ALPHA] = c.alpha as u32;
        r[raster::FIX] = bits(c.alpha, 32, 8);
        r[raster::MASK] = (c.frame >> 32) as u32;
        r[raster::Z_MAX] = match zpsm {
            Z32 => !0,
            Z24 => 0xff_ffff,
            _ => 0xffff,
        };
        r[raster::ORIGIN] = shape.origin.0.to_bits();
        r[raster::ORIGIN + 1] = shape.origin.1.to_bits();
        for (to, from) in r[raster::PLANES..raster::Z].iter_mut().zip(shape.planes.iter().flatten()) {
            *to = from.to_bits();
        }
        for (to, from) in r[raster::FOG_PLANE..raster::FOG_COLOR].iter_mut().zip(shape.planes[7]) {
            *to = from.to_bits();
        }
        r[raster::Z] = shape.z.0.min(r[raster::Z_MAX]);
        r[raster::Z_STEP] = shape.z.1.to_bits();
        r[raster::Z_STEP + 1] = shape.z.2.to_bits();
        self.depth_used |= depth;
        self.bottom = self.bottom.max(area.bottom);

        if self.card.is_some() {
            self.batch.push(&r, area);
            return;
        }
        let size = if short { 2 } else { 4 };
        let z_size = if matches!(zpsm, Z16 | Z16S) { 2 } else { 4 };
        for y in area.top..area.bottom {
            for x in area.left..area.right {
                let at = Self::at(fbp, width, x, y, psm);
                let z_at = Self::at(zbp, width, x, y, zpsm);
                let mut colour = self.get(at, size);
                let mut z = if depth { self.get(z_at, z_size) } else { 0 };
                let was = (colour, z);
                raster::shade(&r, &self.batch.data, x as i32, y as i32, &mut colour, &mut z);
                if colour != was.0 {
                    self.put(at, size, colour);
                }
                if z != was.1 {
                    self.put(z_at, z_size, z);
                }
            }
        }
    }

    /// Copy local memory that a texture or colour table is in to the data of the
    /// batch, where both ways of drawing read it, and say where it is. What it
    /// means is worked out for each pixel.
    fn copy_to_batch(&mut self, base: u32, words: u32) -> u32 {
        if let Some(&(_, at)) = self.textures.iter().find(|(k, _)| *k == (base, words)) {
            return at;
        }
        // What is being drawn has to be there before it is read.
        if self.draws_into(base as usize, 4 * words as usize) {
            self.flush();
        }
        let at = self.batch.data.len() as u32;
        let memory = &self.memory;
        self.batch.data.extend((0..words as usize).map(|n| {
            let from = (base as usize + 4 * n) % MEMORY;
            u32::from_le_bytes(memory[from..from + 4].try_into().expect("four bytes"))
        }));
        self.textures.push(((base, words), at));
        at
    }

    /// Where each level of the texture of a context, and its colour table, are
    /// in the data of the batch: the start and the width of each level.
    fn texture(&mut self, c: &Context) -> (Vec<(u32, u32)>, u32) {
        let tex0 = c.tex0;
        let psm = bits(tex0, 20, 6);
        let (w, h) = (bits(tex0, 26, 4).min(10), bits(tex0, 30, 4).min(10));
        let size = if psm >= 0x1b && psm < 0x30 { 32 } else { bits_per_pixel(psm).max(4) };
        // Smaller levels matter only if the filter for small textures uses them.
        let count = if bits(c.tex1, 6, 3) >= 2 { bits(c.tex1, 2, 3).min(6) } else { 0 };
        let (mut base, mut width) = (bits(tex0, 0, 14) * 256, bits(tex0, 14, 6).max(1) * 64);
        let mut regions = vec![];
        for level in 0..=count {
            if level > 0 {
                if bits(c.tex1, 9, 1) != 0 && level <= 3 {
                    // One after the other.
                    base += (width << h.saturating_sub(level - 1)) * size / 8;
                    width = (width / 2).max(64);
                } else {
                    let table = c.miptbp[(level as usize - 1) / 3];
                    let at = 20 * ((level - 1) % 3);
                    base = bits(table, at, 14) * 256;
                    width = bits(table, at + 14, 6).max(1) * 64;
                }
            }
            // Rows are `width` apart, and the last one is as long as the level.
            let (w, h) = ((1u32 << w >> level).max(1), (1u32 << h >> level).max(1));
            let pixels = (h - 1) * width + w;
            regions.push((base, (pixels * size).div_ceil(32).min(MEMORY as u32 / 4), width));
        }
        let palette = matches!(psm, T8 | T4 | 0x1b | 0x24 | 0x2c);
        let table = bits(tex0, 37, 14) * 256;
        // What is being drawn has to be there before it is read. Drawing it
        // forgets the copies, so that is done before any is made.
        let drawn = |gs: &Gs, base: u32, words: u32| gs.draws_into(base as usize, 4 * words as usize);
        if regions.iter().any(|&(base, words, _)| drawn(self, base, words))
            || palette && drawn(self, table, raster::TABLE_WORDS)
        {
            self.flush();
        }
        let levels = regions.iter().map(|&(base, words, width)| (self.copy_to_batch(base, words), width)).collect();
        let table = if palette { self.copy_to_batch(table, raster::TABLE_WORDS) } else { 0 };
        (levels, table)
    }

    /// Whether drawing that waits for the card changes any of these bytes.
    fn draws_into(&self, at: usize, length: usize) -> bool {
        if self.batch.is_empty() {
            return false;
        }
        let t = self.target;
        let touched = |base: u32, psm: u32| {
            let size = (t.width * self.bottom * if bits_per_pixel(psm) == 16 { 2 } else { 4 }) as usize;
            at < base as usize + size && (base as usize) < at + length
        };
        touched(t.frame, t.psm) || self.depth_used && touched(t.depth, t.depth_psm)
    }

    /// Draw what waits for the card. Copies of memory are forgotten.
    fn flush(&mut self) {
        let area = self.batch.area();
        let t = self.target;
        if let Some(mut card) = self.card.take() {
            if !area.is_empty() {
                let (width, height) = (t.width, area.bottom);
                let pixels = (width * height) as usize;
                let size = if matches!(t.psm, CT16 | CT16S) { 2 } else { 4 };
                let z_size = if matches!(t.depth_psm, Z16 | Z16S) { 2 } else { 4 };
                card.color.clear();
                card.color.resize(pixels, 0);
                card.depth.clear();
                card.depth.resize(if self.depth_used { pixels } else { 0 }, 0);
                let rows = (area.top * width) as usize..pixels;
                let place = |n: usize| (n as u32 % width, n as u32 / width);
                for n in rows.clone() {
                    let (x, y) = place(n);
                    card.color[n] = self.get(Self::at(t.frame, width, x, y, t.psm), size);
                    if self.depth_used {
                        card.depth[n] = self.get(Self::at(t.depth, width, x, y, t.depth_psm), z_size);
                    }
                }
                let before = (card.color[rows.clone()].to_vec(), card.depth.get(rows.clone()).map(<[u32]>::to_vec));
                let surface = Surface {
                    width,
                    height,
                    color: &mut card.color,
                    depth: &mut card.depth,
                    changed: area.top..area.bottom,
                };
                card.raster.draw(&mut self.batch, surface);
                for (n, old) in rows.clone().zip(before.0) {
                    if card.color[n] != old {
                        let (x, y) = place(n);
                        self.put(Self::at(t.frame, width, x, y, t.psm), size, card.color[n]);
                    }
                }
                for (n, old) in rows.zip(before.1.unwrap_or_default()) {
                    if card.depth[n] != old {
                        let (x, y) = place(n);
                        self.put(Self::at(t.depth, width, x, y, t.depth_psm), z_size, card.depth[n]);
                    }
                }
            }
            self.card = Some(card);
        }
        self.batch.clear();
        self.textures.clear();
        (self.depth_used, self.bottom) = (false, 0);
    }

    /// Draw on the graphics card from now on. Gives the card's name.
    pub fn use_hardware(&mut self) -> Result<String, String> {
        let raster = Rasterizer::new(include_str!("gpu.wgsl"))?;
        self.card = Some(Card { raster, color: vec![], depth: vec![] });
        Ok(Rasterizer::adapter().unwrap_or("the graphics card").to_string())
    }
    /// The source or destination of a transfer.
    fn buffer(&self, from: u32) -> (u32, u32, u32) {
        let v = self.bitbltbuf;
        (bits(v, from, 14) * 256, bits(v, from + 16, 6).max(1) * 64, bits(v, from + 24, 6))
    }

    fn set_pixel(&mut self, base: u32, width: u32, x: u32, y: u32, psm: u32, v: u32) {
        let at = Self::at(base, width, x, y, psm);
        match bits_per_pixel(psm) {
            4 => {
                let shift = 4 * ((x + y * width) & 1);
                let old = self.get(at, 1);
                self.put(at, 1, old & !(15 << shift) | (v & 15) << shift);
            }
            8 => self.put(at, 1, v),
            16 => self.put(at, 2, v),
            24 => self.put(at, 3, v),
            _ => self.put(at, 4, v),
        }
    }

    fn upload(&mut self, data: u64) {
        let (base, width, psm) = self.buffer(32);
        let size = bits_per_pixel(psm);
        let (w, h) = (bits(self.trxreg, 0, 12), bits(self.trxreg, 32, 12));
        let (x0, y0) = (bits(self.trxpos, 32, 11), bits(self.trxpos, 48, 11));
        // Copies of textures may be stale now, and drawing that waits must not
        // overwrite what arrives.
        if self.upload.active {
            self.textures.clear();
            if self.draws_into(base as usize, ((y0 + h) * width * size / 8) as usize) {
                self.flush();
            }
        }
        let mut pending = (data as u128) << self.upload.held | self.upload.rest as u128;
        let mut held = self.upload.held + 64;
        while self.upload.active && held >= size {
            let v = (pending & ((1u128 << size) - 1)) as u32;
            (pending, held) = (pending >> size, held - size);
            let (x, y) = ((x0 + self.upload.x) % 2048, (y0 + self.upload.y) % 2048);
            self.set_pixel(base, width, x, y, psm, v);
            self.upload.x += 1;
            if self.upload.x >= w {
                (self.upload.x, self.upload.y) = (0, self.upload.y + 1);
                self.upload.active = self.upload.y < h;
            }
        }
        (self.upload.rest, self.upload.held) = (pending as u64, held);
    }

    /// Set aside the pixels of a transfer to the program.
    fn start_download(&mut self) {
        let (base, width, psm) = self.buffer(0);
        let (w, h) = (bits(self.trxreg, 0, 12), bits(self.trxreg, 32, 12));
        let (x0, y0) = (bits(self.trxpos, 0, 11), bits(self.trxpos, 16, 11));
        let size = bits_per_pixel(psm);
        let (mut pending, mut held) = (0u64, 0);
        self.download.clear();
        for y in 0..h {
            for x in 0..w {
                let at = Self::at(base, width, x0 + x, y0 + y, psm);
                let v = match size {
                    4 => self.get(at, 1) >> (4 * ((x0 + x + (y0 + y) * width) & 1)) & 15,
                    _ => self.get(at, size as usize / 8),
                };
                pending |= (v as u64) << held;
                held += size;
                while held >= 8 {
                    self.download.push_back(pending as u8);
                    (pending, held) = (pending >> 8, held - 8);
                }
            }
        }
    }

    /// The next quadword of a transfer to the program.
    pub fn download(&mut self) -> [u64; 2] {
        let mut next = || (0..8).fold(0u64, |v, n| v | (self.download.pop_front().unwrap_or(0) as u64) << (8 * n));
        [next(), next()]
    }

    /// From one part of local memory to another.
    fn copy(&mut self) {
        let (from, from_width, psm) = self.buffer(0);
        let (to, to_width, to_psm) = self.buffer(32);
        let (w, h) = (bits(self.trxreg, 0, 12), bits(self.trxreg, 32, 12));
        let p = self.trxpos;
        let size = (bits_per_pixel(psm) / 8).max(1) as usize;
        for y in 0..h {
            for x in 0..w {
                let at = Self::at(from, from_width, bits(p, 0, 11) + x, bits(p, 16, 11) + y, psm);
                let v = self.get(at, size);
                self.set_pixel(to, to_width, bits(p, 32, 11) + x, bits(p, 48, 11) + y, to_psm, v);
            }
        }
    }
}

/// Unpacks the packets of the graphics interface, a quadword at a time.
#[derive(Default)]
pub(crate) struct Gif {
    /// Repetitions of the register list still to come.
    loops: u32,
    registers: u64,
    count: u32,
    next: u32,
    format: u32,
    /// The `q` that the last packed `st` gave.
    q: u32,
    /// Whether the last tag said that it ends the packet.
    eop: bool,
}

impl Gif {
    /// Whether the data of a packet's last tag has all arrived.
    pub fn ended(&self) -> bool {
        self.loops == 0 && self.eop
    }

    pub fn quad(&mut self, q: [u64; 2], gs: &mut Gs) {
        if self.loops == 0 {
            self.loops = q[0] as u32 & 0x7fff;
            self.eop = q[0] >> 15 & 1 != 0;
            self.format = bits(q[0], 58, 2);
            self.count = match bits(q[0], 60, 4) {
                0 => 16,
                n => n,
            };
            self.registers = q[1];
            self.next = 0;
            self.q = 1.0f32.to_bits();
            if self.format == 0 && q[0] >> 46 & 1 != 0 && self.loops > 0 {
                gs.write(0, q[0] >> 47 & 0x7ff);
            }
            return;
        }
        match self.format {
            0 => {
                let register = self.take();
                self.packed(register, q, gs);
            }
            1 => {
                for v in q {
                    if self.loops > 0 {
                        let register = self.take();
                        if register != 0xe {
                            gs.write(register, v);
                        }
                    }
                }
            }
            _ => {
                gs.upload(q[0]);
                gs.upload(q[1]);
                self.loops -= 1;
            }
        }
    }

    fn take(&mut self) -> u32 {
        let register = bits(self.registers, 4 * self.next, 4);
        self.next += 1;
        if self.next == self.count {
            self.next = 0;
            self.loops -= 1;
        }
        register
    }

    fn packed(&mut self, register: u32, q: [u64; 2], gs: &mut Gs) {
        let [a, b] = q;
        match register {
            1 => {
                let colour = a & 0xff | (a >> 32 & 0xff) << 8 | (b & 0xff) << 16 | (b >> 32 & 0xff) << 24;
                gs.write(1, colour | (self.q as u64) << 32);
            }
            2 => {
                self.q = b as u32;
                gs.write(2, a);
            }
            3 => gs.write(3, a & 0x3fff | (a >> 32 & 0x3fff) << 16),
            // With bit 111 set, the vertex does not draw.
            4 | 5 => {
                let z = if register == 4 { b >> 4 & 0xff_ffff } else { b & 0xffff_ffff };
                let draw = b >> 47 & 1 == 0;
                let fog = if register == 4 { (b >> 36 & 0xff) << 56 } else { 0 };
                let register = if draw { register } else { register + 8 };
                gs.write(register, a & 0xffff | (a >> 32 & 0xffff) << 16 | z << 32 | fog);
            }
            0xa => gs.write(0xa, (b >> 36 & 0xff) << 56),
            0xe => gs.write(b as u32 & 0xff, a),
            0xf => {}
            _ => gs.write(register, a),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A texture upload, a textured sprite over it, and shaded triangles with
    /// depth, blending and an alpha test.
    fn scene(gs: &mut Gs) {
        let xy = |x: u64, y: u64, z: u64| x * 16 | (y * 16) << 16 | z << 32;
        gs.write(0x4c, 1 << 16);
        gs.write(0x40, 63 << 16 | 63 << 48);
        gs.write(0x4e, 8);
        gs.write(0x50, 1 << 16 << 32 | 0x400 << 32);
        gs.write(0x52, 8 | 8 << 32);
        gs.write(0x53, 0);
        for n in 0..32u64 {
            gs.write(0x54, 0x8000_00ff | 0x8000_ff00 << 32 | n << 16);
        }
        gs.write(0x47, 1 << 16 | 2 << 17);
        gs.write(0x06, 0x400 | 1 << 14 | 3 << 26 | 3 << 30 | 1 << 34);
        gs.write(0x00, 6 | 0x10 | 0x100);
        gs.write(0x01, 0x8080_8080);
        gs.write(0x03, 0);
        gs.write(0x05, xy(2, 2, 5));
        gs.write(0x03, 128 | 128 << 16);
        gs.write(0x05, xy(34, 34, 5));
        gs.write(0x42, 1 << 2 | 1 << 6);
        gs.write(0x47, 1 | 6 << 1 | 16 << 4 | 1 << 16 | 2 << 17);
        gs.write(0x00, 4 | 8 | 0x40);
        for (colour, x, y, z) in
            [(0x8000_00ff, 1, 1, 1), (0x4000_ff00, 60, 9, 9), (0x80ff_0000, 13, 55, 9), (0x2000_ffff, 63, 63, 30)]
        {
            gs.write(0x01, colour);
            gs.write(0x05, xy(x, y, z));
        }
    }

    /// Indexed textures of 8 and 4 bits, a slanted textured triangle and lines.
    fn indexed(gs: &mut Gs) {
        scene(gs);
        let xy = |x: u64, y: u64| x * 16 | (y * 16) << 16;
        for (address, words) in [(0x600u64, 512), (0x700, 512)] {
            gs.write(0x50, 1 << 48 | address << 32);
            gs.write(0x52, 64 | 16 << 32);
            gs.write(0x53, 0);
            for n in 0..words {
                gs.write(0x54, (u64::wrapping_mul(n, 0x0123_4567_89ab_cdef)) | 0x8080_8080_0000_0000);
            }
        }
        gs.write(0x47, 0);
        for (psm, table) in [(0x13u64, 0x700u64), (0x14, 0x600)] {
            gs.write(0x06, 0x600 | 1 << 14 | psm << 20 | 4 << 26 | 4 << 30 | 1 << 34 | table << 37);
            gs.write(0x00, 3 | 0x10 | 0x100);
            for (u, v, x, y) in [(0, 0, 3, psm), (16, 0, 50, 20), (0, 16, 9, 61)] {
                gs.write(0x03, u * 16 | (v * 16) << 16);
                gs.write(0x05, xy(x, y));
            }
        }
        gs.write(0x00, 1 | 8);
        for (colour, x, y) in
            [(0x8000_00ffu64, 0, 0), (0x8000_ff00, 63, 17), (0x80ff_0000, 40, 2), (0x80ff_ffff, 33, 63)]
        {
            gs.write(0x01, colour);
            gs.write(0x05, xy(x, y));
        }
    }

    /// Perspective textures of several levels filtered between texels and
    /// levels, within a region, with fog, the destination alpha test,
    /// wrapping blends and dithering on 16-bit pixels.
    fn features(gs: &mut Gs) {
        indexed(gs);
        let xy = |x: u64, y: u64| x * 16 | (y * 16) << 16;
        for (level, address) in [0x800u64, 0x900, 0x940].into_iter().enumerate() {
            let side = 32 >> level;
            gs.write(0x50, 1 << 48 | address << 32);
            gs.write(0x52, side | side << 32);
            gs.write(0x53, 0);
            for n in 0..side * side / 2 {
                gs.write(0x54, u64::wrapping_mul(n + level as u64, 0x9e37_79b9_7f4a_7c15) | 0x8080_8080 << 32);
            }
        }
        gs.write(0x34, 0x900 | 1 << 14 | 0x940 << 20 | 1 << 34);
        gs.write(0x3d, 0x40_8020);
        gs.write(0x44, 0x1234_5670_3217_6540);
        let floats = |a: f32, b: f32| a.to_bits() as u64 | (b.to_bits() as u64) << 32;
        // Magnified with a filter, then ever smaller between levels, then
        // within a region that repeats.
        for (tex1, clamp, far) in [
            (1 << 5 | 5 << 6 | 2 << 2, 0, 0.2f32),
            (3 << 6 | 2 << 2, 0, 0.13),
            (1 << 5, 3 | 3 << 2 | 7 << 4 | 8 << 14 | 7 << 24 | 8 << 34, 1.0),
        ] {
            gs.write(0x14, tex1);
            gs.write(0x08, clamp);
            gs.write(0x06, 0x800 | 1 << 14 | 5 << 26 | 5 << 30 | 1 << 34);
            gs.write(0x00, 3 | 0x10 | 0x20);
            for (s, t, q, x, y, fog) in
                [(0.0, 0.0, 1.0, 1, 3, 255u64), (2.0, 0.0, far, 62, 8, 80), (0.0, 2.0, 1.0, 5, 60, 160)]
            {
                gs.write(0x02, floats(s * q, t * q));
                gs.write(0x01, 0x8080_8080 | (q.to_bits() as u64) << 32);
                gs.write(0x04, xy(x, y) | 7 << 32 | fog << 56);
            }
        }
        // Only over pixels whose alpha is set, adding with wrap around.
        gs.write(0x46, 0);
        gs.write(0x47, 1 << 14 | 1 << 15);
        gs.write(0x42, 2 << 2 | 1 << 6);
        gs.write(0x00, 6 | 0x40);
        gs.write(0x01, 0x80c0_c0c0);
        gs.write(0x05, xy(4, 4));
        gs.write(0x05, xy(44, 30));
    }

    /// An antialiased triangle and line over what is there.
    fn smooth(gs: &mut Gs) {
        let xy = |x: u64, y: u64| x | y << 16;
        gs.write(0x00, 3 | 0x80);
        gs.write(0x01, 0x80ff_ffff);
        for (x, y) in [(20, 100), (700, 200), (150, 800)] {
            gs.write(0x05, xy(x, y));
        }
        gs.write(0x00, 1 | 0x80);
        for (x, y) in [(10, 40), (900, 333)] {
            gs.write(0x05, xy(x, y));
        }
    }

    /// The same buffer as 16-bit pixels, dithered.
    fn short(gs: &mut Gs) {
        gs.write(0x44, 0x1234_5670_3217_6540);
        gs.write(0x45, 1);
        gs.write(0x46, 1);
        gs.write(0x47, 0);
        gs.write(0x4c, 1 << 16 | 2 << 24);
        gs.write(0x00, 3 | 8);
        for (colour, x, y) in [(0x8000_0040u64, 0, 0), (0x8000_8000, 63, 0), (0x8090_9090, 30, 63)] {
            gs.write(0x01, colour);
            gs.write(0x05, x * 16 | (y * 16) << 16);
        }
    }

    #[test]
    fn card_draws_what_the_processor_does() {
        let mut software = Gs::new();
        features(&mut software);
        let before = (0..64 * 64).map(|n| software.get(4 * n, 4)).collect::<Vec<_>>();
        let mut plain = Gs::new();
        features(&mut plain);
        smooth(&mut plain);
        assert!((0..64 * 64).any(|n| plain.get(4 * n, 4) != before[n as usize]), "nothing was drawn smoothly");
        let mut card = Gs::new();
        if let Err(e) = card.use_hardware() {
            // Only a machine without a card may skip this.
            assert!(Rasterizer::adapter().is_none(), "the shader does not load: {e}");
            eprintln!("skipped: {e}");
            return;
        }
        features(&mut card);
        smooth(&mut software);
        smooth(&mut card);
        card.flush();
        let pixels = |gs: &Gs| (0..64 * 64).map(|n| gs.get(4 * n, 4)).collect::<Vec<_>>();
        let (a, b) = (pixels(&software), pixels(&card));
        assert!(a.iter().any(|&c| c != 0));
        // Gradients may round the other way; nothing else may differ.
        for (n, (&a, &b)) in a.iter().zip(&b).enumerate() {
            let close = split(a).iter().zip(split(b)).all(|(&a, b)| (a - b).abs() <= 1);
            assert!(close, "at {},{}: {a:08x} and {b:08x}", n % 64, n / 64);
        }
        short(&mut software);
        short(&mut card);
        card.flush();
        for n in 0..64 * 64 {
            let (a, b) = (widen(software.get(2 * n, 2), 0, 1), widen(card.get(2 * n, 2), 0, 1));
            let close = a.iter().zip(b).all(|(&a, b)| (a - b).abs() <= 8);
            assert!(close, "16 bits at {},{}: {a:?} and {b:?}", n % 64, n / 64);
        }
    }
}
