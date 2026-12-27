//! The graphics processor: draws flat, shaded and textured triangles,
//! rectangles and lines into 1 MB of video memory, and shows a part of it.

mod hardware;

use hardware::{Hardware, State};
use lift_gpu::Bounds;

const W: usize = 1024;
const H: usize = 512;
const DITHER: [[i32; 4]; 4] = [[-4, 0, -3, 1], [2, -2, 3, -1], [-3, 1, -4, 0], [3, -1, 2, -2]];

#[derive(Clone, Copy, Default)]
struct Vertex {
    x: i32,
    y: i32,
    r: i32,
    g: i32,
    b: i32,
    u: i32,
    v: i32,
}

/// How the pixels of a primitive are made.
#[derive(Clone, Copy)]
struct Paint {
    textured: bool,
    /// Texture colours are used as they are.
    raw: bool,
    semi: bool,
    dither: bool,
    clut: u32,
}

/// An image being copied to or from video memory.
#[derive(Clone, Copy)]
struct Transfer {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    at: u32,
}

impl Transfer {
    fn new(position: u32, size: u32) -> Transfer {
        let (w, h) = (((size & 0xffff).wrapping_sub(1) & 0x3ff) + 1, ((size >> 16).wrapping_sub(1) & 0x1ff) + 1);
        Transfer { x: position & 0x3ff, y: position >> 16 & 0x1ff, w, h, at: 0 }
    }
    fn next(&mut self) -> Option<usize> {
        if self.at >= self.w * self.h {
            return None;
        }
        let (x, y) = ((self.x + self.at % self.w) as usize % W, (self.y + self.at / self.w) as usize % H);
        self.at += 1;
        Some(y * W + x)
    }
}

pub struct Gpu {
    /// Draws instead of the code here, if there is a graphics card.
    hardware: Option<Box<Hardware>>,
    vram: Box<[u16]>,
    command: Vec<u32>,
    write: Option<Transfer>,
    read: Option<Transfer>,
    /// The answer to the last request for information.
    info: u32,
    /// Texture page, blending and dithering, as set by `GP0(E1)`.
    mode: u32,
    window: [u32; 4],
    area: [i32; 4],
    offset: [i32; 2],
    set_mask: bool,
    check_mask: bool,
    display_off: bool,
    dma: u32,
    start: (u32, u32),
    lines: (u32, u32),
    /// The display mode of `GP1(08)`.
    display: u32,
}

/// Commands that end at a marker rather than after a number of words.
fn polyline(op: u32) -> bool {
    matches!(op >> 3, 9 | 11)
}

fn length(op: u32) -> usize {
    match op >> 5 {
        1 => {
            let corners = if op & 8 != 0 { 4 } else { 3 };
            let textured = (op >> 2 & 1) as usize;
            let shaded = (op >> 4 & 1) as usize;
            1 + corners * (1 + textured) + shaded * (corners - 1)
        }
        2 if op & 16 != 0 => 4,
        2 => 3,
        3 => 2 + (op >> 2 & 1) as usize + (op >> 3 & 3 == 0) as usize,
        4 => 4,
        5 | 6 => 3,
        _ if op == 2 => 3,
        _ => 1,
    }
}

fn signed11(v: u32) -> i32 {
    (v as i32) << 21 >> 21
}

fn to15(r: i32, g: i32, b: i32) -> u16 {
    (r.clamp(0, 255) >> 3 | (g.clamp(0, 255) >> 3) << 5 | (b.clamp(0, 255) >> 3) << 10) as u16
}

impl Gpu {
    pub fn new() -> Gpu {
        Gpu {
            hardware: None,
            vram: vec![0; W * H].into(),
            command: vec![],
            write: None,
            read: None,
            info: 0,
            mode: 0,
            window: [0; 4],
            area: [0; 4],
            offset: [0; 2],
            set_mask: false,
            check_mask: false,
            display_off: true,
            dma: 0,
            start: (0, 0),
            lines: (16, 256),
            display: 0,
        }
    }

    /// Draw with the graphics card from now on. Returns its name.
    pub fn use_hardware(&mut self) -> Result<&'static str, String> {
        self.hardware = Some(Box::new(Hardware::new()?));
        Ok(lift_gpu::Rasterizer::adapter().unwrap_or("the graphics card"))
    }

    /// Make what has been commanded visible in video memory.
    pub fn flush(&mut self) {
        if let Some(h) = &mut self.hardware {
            h.flush(&mut self.vram);
        }
    }

    /// The processor is about to write these rows of video memory.
    fn write_rows(&mut self, top: u32, height: u32) {
        self.flush();
        if let Some(h) = &mut self.hardware {
            h.changed(top, height);
        }
    }

    fn state(&self) -> State {
        State { mode: self.mode, window: self.window, set_mask: self.set_mask, check_mask: self.check_mask }
    }

    /// The part of this rectangle that may be drawn to.
    fn clip(&self, left: i32, top: i32, right: i32, bottom: i32) -> Bounds {
        let [x0, y0, x1, y1] = self.area;
        let low = |a: i32, b: i32| a.max(b).max(0) as u32;
        let high = |a: i32, b: i32| a.min(b + 1).max(0) as u32;
        Bounds { left: low(left, x0), top: low(top, y0), right: high(right, x1), bottom: high(bottom, y1) }
    }

    /// Whether the graphics card takes a primitive that writes `area`.
    fn hand_over(&mut self, paint: &Paint, area: Bounds) -> Option<Box<Hardware>> {
        let mut h = self.hardware.take()?;
        if h.begin(paint, self.mode, area, &mut self.vram) {
            return Some(h);
        }
        self.hardware = Some(h);
        None
    }

    pub fn pal(&self) -> bool {
        self.display & 8 != 0
    }

    pub fn interlaced(&self) -> bool {
        self.display & 0x24 == 0x24
    }

    /// `GPUSTAT`; `odd` is the line or field being sent to the screen.
    pub fn status(&self, odd: bool) -> u32 {
        let d = self.display;
        let request = match self.dma {
            0 => 0,
            3 => 1 << 27 >> 2,
            _ => 1 << 25,
        };
        self.mode & 0x7ff
            | (self.set_mask as u32) << 11
            | (self.check_mask as u32) << 12
            | (d >> 6 & 1) << 16
            | (d & 0x3f) << 17
            | (self.display_off as u32) << 23
            | request
            // Always ready: commands run at once.
            | 7 << 26
            | self.dma << 29
            | (odd as u32) << 31
    }

    /// `GPUREAD`
    pub fn read(&mut self) -> u32 {
        let Some(t) = &mut self.read else { return self.info };
        let mut v = 0;
        for half in 0..2 {
            if let Some(at) = t.next() {
                v |= (self.vram[at] as u32) << (16 * half);
            }
        }
        if t.at >= t.w * t.h {
            self.read = None;
        }
        v
    }

    pub fn gp0(&mut self, word: u32) {
        if let Some(mut t) = self.write {
            for half in 0..2 {
                if let Some(at) = t.next() {
                    self.put(at, (word >> (16 * half)) as u16);
                }
            }
            self.write = (t.at < t.w * t.h).then_some(t);
            return;
        }
        self.command.push(word);
        let op = self.command[0] >> 24;
        let done = if polyline(op) {
            let step = if op & 16 != 0 { 2 } else { 1 };
            let n = self.command.len();
            // A marker stands where the next vertex or colour would.
            n > 2 + step && word & 0xf000_f000 == 0x5000_5000 && (n - 1 - (2 + step - 1)).is_multiple_of(step)
        } else {
            self.command.len() >= length(op)
        };
        if done {
            let c = std::mem::take(&mut self.command);
            self.run(&c);
            self.command = c;
            self.command.clear();
        }
    }

    pub fn gp1(&mut self, word: u32) {
        match word >> 24 & 0x3f {
            0 => {
                self.flush();
                let vram = std::mem::take(&mut self.vram);
                let hardware = self.hardware.take();
                *self = Gpu { vram, hardware, ..Gpu::new() };
            }
            1 => {
                self.command.clear();
                self.write = None;
            }
            3 => self.display_off = word & 1 != 0,
            4 => self.dma = word & 3,
            5 => self.start = (word & 0x3ff, word >> 10 & 0x1ff),
            7 => self.lines = (word & 0x3ff, word >> 10 & 0x3ff),
            8 => self.display = word & 0xff,
            0x10..=0x1f => {
                self.info = match word & 7 {
                    2 => self.window[0] | self.window[1] << 5 | self.window[2] << 10 | self.window[3] << 15,
                    3 => (self.area[0] | self.area[1] << 10) as u32,
                    4 => (self.area[2] | self.area[3] << 10) as u32,
                    5 => (self.offset[0] & 0x7ff | (self.offset[1] & 0x7ff) << 11) as u32,
                    7 => 2,
                    _ => self.info,
                }
            }
            _ => {}
        }
    }

    fn put(&mut self, at: usize, value: u16) {
        if !self.check_mask || self.vram[at] & 0x8000 == 0 {
            self.vram[at] = value | (self.set_mask as u16) << 15;
        }
    }

    fn run(&mut self, c: &[u32]) {
        let op = c[0] >> 24;
        match op >> 5 {
            0 if op == 2 => self.fill(c[0], c[1], c[2]),
            1 => self.polygon(c),
            2 => self.line_strip(c),
            3 => self.rectangle(c),
            4 => {
                let (mut from, mut to) = (Transfer::new(c[1], c[3]), Transfer::new(c[2], c[3]));
                if self.card_copies(&from, &to) {
                    return;
                }
                self.write_rows(to.y, to.h);
                while let (Some(a), Some(b)) = (from.next(), to.next()) {
                    let v = self.vram[a];
                    self.put(b, v);
                }
            }
            5 => {
                let t = Transfer::new(c[1], c[2]);
                self.write_rows(t.y, t.h);
                self.write = Some(t);
            }
            6 => {
                self.flush();
                self.read = Some(Transfer::new(c[1], c[2]));
            }
            7 => {
                let v = c[0] & 0xff_ffff;
                let pair = |v: u32| [(v & 0x3ff) as i32, (v >> 10 & 0x1ff) as i32];
                match op {
                    0xe1 => self.mode = v & 0x3fff,
                    0xe2 => self.window = [v & 31, v >> 5 & 31, v >> 10 & 31, v >> 15 & 31],
                    0xe3 => self.area[..2].copy_from_slice(&pair(v)),
                    0xe4 => self.area[2..].copy_from_slice(&pair(v)),
                    0xe5 => self.offset = [signed11(v), signed11(v >> 11)],
                    0xe6 => (self.set_mask, self.check_mask) = (v & 1 != 0, v & 2 != 0),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// Fills ignore the drawing area, offset and mask.
    fn fill(&mut self, colour: u32, position: u32, size: u32) {
        let [r, g, b] = [0, 8, 16].map(|s| (colour >> s & 0xff) as i32);
        let (x, y) = (position & 0x3f0, position >> 16 & 0x1ff);
        let (w, h) = (((size & 0x3ff) + 15) & !15, size >> 16 & 0x1ff);
        if self.hardware.is_some() {
            // What runs over an edge continues at the other one.
            let parts = |from: u32, length: u32, whole: u32| {
                [(from, (from + length).min(whole)), (0, (from + length).saturating_sub(whole))]
            };
            let paint = Paint { textured: false, raw: false, semi: false, dither: false, clut: 0 };
            for (top, bottom) in parts(y, h, H as u32) {
                for (left, right) in parts(x, w, W as u32) {
                    let area = Bounds { left, top, right, bottom };
                    if area.is_empty() {
                        continue;
                    }
                    if let Some(mut hardware) = self.hand_over(&paint, area) {
                        let corner = Vertex { r, g, b, ..Vertex::default() };
                        let state = State { set_mask: false, check_mask: false, ..self.state() };
                        hardware.rectangle(corner, (false, false), &paint, state, area);
                        self.hardware = Some(hardware);
                    }
                }
            }
            return;
        }
        let c = to15(r, g, b);
        for row in 0..h {
            for column in 0..w {
                self.vram[(y + row) as usize % H * W + (x + column) as usize % W] = c;
            }
        }
    }

    /// Have the graphics card copy within video memory, if it can: not across
    /// an edge of it, nor onto what is being copied, where the order matters.
    fn card_copies(&mut self, from: &Transfer, to: &Transfer) -> bool {
        let inside = |t: &Transfer| t.x + t.w <= W as u32 && t.y + t.h <= H as u32;
        let area = |t: &Transfer| Bounds { left: t.x, top: t.y, right: t.x + t.w, bottom: t.y + t.h };
        if !inside(from) || !inside(to) || area(from).overlaps(area(to)) {
            return false;
        }
        let Some(mut h) = self.hardware.take() else { return false };
        h.begin_reading(vec![area(from)], area(to), &mut self.vram);
        let offset = (to.x as i32 - from.x as i32, to.y as i32 - from.y as i32);
        h.copy(offset, self.state(), area(to));
        self.hardware = Some(h);
        true
    }
    fn vertex(&self, xy: u32, colour: u32, uv: u32) -> Vertex {
        Vertex {
            x: signed11(xy) + self.offset[0],
            y: signed11(xy >> 16) + self.offset[1],
            r: (colour & 0xff) as i32,
            g: (colour >> 8 & 0xff) as i32,
            b: (colour >> 16 & 0xff) as i32,
            u: (uv & 0xff) as i32,
            v: (uv >> 8 & 0xff) as i32,
        }
    }

    fn polygon(&mut self, c: &[u32]) {
        let op = c[0] >> 24;
        let (corners, textured, shaded) = (if op & 8 != 0 { 4 } else { 3 }, op & 4 != 0, op & 16 != 0);
        let mut v = [Vertex::default(); 4];
        let (mut at, mut colour, mut clut) = (0, c[0], 0);
        for (n, vertex) in v.iter_mut().take(corners).enumerate() {
            if n == 0 || shaded {
                colour = c[at];
                at += 1;
            }
            let xy = c[at];
            at += 1;
            let mut uv = 0;
            if textured {
                uv = c[at];
                at += 1;
                match n {
                    0 => clut = uv >> 16,
                    1 => self.mode = self.mode & !0x9ff | uv >> 16 & 0x9ff,
                    _ => {}
                }
            }
            *vertex = self.vertex(xy, colour, uv);
        }
        let raw = textured && op & 1 != 0;
        let dither = self.mode & 0x200 != 0 && !raw && (shaded || textured);
        let paint = Paint { textured, raw, semi: op & 2 != 0, dither, clut };
        self.triangle([v[0], v[1], v[2]], paint);
        if corners == 4 {
            self.triangle([v[1], v[2], v[3]], paint);
        }
    }

    fn triangle(&mut self, mut v: [Vertex; 3], paint: Paint) {
        let edge = |a: Vertex, b: Vertex, x: i32, y: i32| {
            (b.x - a.x) as i64 * (y - a.y) as i64 - (b.y - a.y) as i64 * (x - a.x) as i64
        };
        let mut area = edge(v[0], v[1], v[2].x, v[2].y);
        if area < 0 {
            v.swap(1, 2);
            area = -area;
        }
        let xs = v.map(|p| p.x);
        let ys = v.map(|p| p.y);
        let span = |a: [i32; 3]| (a.into_iter().min().unwrap_or(0), a.into_iter().max().unwrap_or(0));
        let ((left, right), (top, bottom)) = (span(xs), span(ys));
        if area == 0 || right - left >= 1024 || bottom - top >= 512 {
            return;
        }
        let covered = self.clip(left, top, right + 1, bottom + 1);
        if covered.is_empty() {
            return;
        }
        if let Some(mut h) = self.hand_over(&paint, covered) {
            h.triangle(&v, &paint, self.state(), covered);
            self.hardware = Some(h);
            return;
        }
        // Pixels on the top and left edges belong to the triangle.
        let edges = [(v[1], v[2]), (v[2], v[0]), (v[0], v[1])];
        let bias = edges.map(|(a, b)| i64::from(!(b.y < a.y || b.y == a.y && b.x > a.x)));
        for y in top.max(self.area[1])..=bottom.min(self.area[3]) {
            for x in left.max(self.area[0])..=right.min(self.area[2]) {
                let w: [i64; 3] = std::array::from_fn(|i| edge(edges[i].0, edges[i].1, x, y));
                if (0..3).any(|i| w[i] < bias[i]) {
                    continue;
                }
                let mix = |f: fn(&Vertex) -> i32| {
                    ((0..3).map(|i| w[i] * f(&v[i]) as i64).sum::<i64>() + area / 2).div_euclid(area) as i32
                };
                let colour = [mix(|p| p.r), mix(|p| p.g), mix(|p| p.b)];
                self.pixel(x, y, colour, (mix(|p| p.u), mix(|p| p.v)), paint);
            }
        }
    }

    fn texel(&self, u: i32, v: i32, clut: u32) -> u16 {
        let [mx, my, ox, oy] = self.window;
        let u = (u as u32 & 0xff & !(mx * 8)) | (ox & mx) * 8;
        let v = (v as u32 & 0xff & !(my * 8)) | (oy & my) * 8;
        let (bx, by) = ((self.mode & 15) * 64, (self.mode >> 4 & 1) * 256);
        let word = |x: u32, y: u32| self.vram[y as usize % H * W + x as usize % W];
        let (cx, cy) = ((clut & 0x3f) * 16, clut >> 6 & 0x1ff);
        match self.mode >> 7 & 3 {
            0 => word(cx + (word(bx + u / 4, by + v) >> (4 * (u & 3)) & 15) as u32, cy),
            1 => word(cx + (word(bx + u / 2, by + v) >> (8 * (u & 1)) & 255) as u32, cy),
            _ => word(bx + u, by + v),
        }
    }

    fn pixel(&mut self, x: i32, y: i32, mut colour: [i32; 3], uv: (i32, i32), paint: Paint) {
        let at = y as usize % H * W + x as usize % W;
        let old = self.vram[at];
        if self.check_mask && old & 0x8000 != 0 {
            return;
        }
        let mut texel = 0x8000;
        if paint.textured {
            texel = self.texel(uv.0, uv.1, paint.clut);
            if texel == 0 {
                return;
            }
            let t = [0, 5, 10].map(|s| (texel >> s & 31) as i32);
            colour = std::array::from_fn(|i| if paint.raw { t[i] << 3 } else { (t[i] * colour[i]) >> 4 });
        }
        if paint.dither {
            let d = DITHER[y as usize & 3][x as usize & 3];
            colour = colour.map(|c| c + d);
        }
        let mut new = to15(colour[0], colour[1], colour[2]);
        if paint.semi && texel & 0x8000 != 0 {
            let mode = self.mode >> 5 & 3;
            new = [0, 5, 10].into_iter().fold(0, |out, s| {
                let (b, f) = ((old >> s & 31) as i32, (new >> s & 31) as i32);
                let v = match mode {
                    0 => (b + f) / 2,
                    1 => b + f,
                    2 => b - f,
                    _ => b + f / 4,
                };
                out | (v.clamp(0, 31) as u16) << s
            });
        }
        if paint.textured {
            new |= texel & 0x8000;
        }
        self.vram[at] = new | (self.set_mask as u16) << 15;
    }

    fn rectangle(&mut self, c: &[u32]) {
        let op = c[0] >> 24;
        let textured = op & 4 != 0;
        let uv = if textured { c[2] } else { 0 };
        let corner = self.vertex(c[1], c[0], uv);
        let (w, h) = match op >> 3 & 3 {
            0 => {
                let size = c[c.len() - 1];
                ((size & 0x3ff) as i32, (size >> 16 & 0x1ff) as i32)
            }
            1 => (1, 1),
            2 => (8, 8),
            _ => (16, 16),
        };
        let paint = Paint { textured, raw: op & 1 != 0, semi: op & 2 != 0, dither: false, clut: uv >> 16 };
        let (flip_x, flip_y) = (self.mode & 0x1000 != 0, self.mode & 0x2000 != 0);
        let covered = self.clip(corner.x, corner.y, corner.x + w, corner.y + h);
        if covered.is_empty() {
            return;
        }
        if let Some(mut hardware) = self.hand_over(&paint, covered) {
            hardware.rectangle(corner, (flip_x, flip_y), &paint, self.state(), covered);
            self.hardware = Some(hardware);
            return;
        }        for row in 0..h {
            let y = corner.y + row;
            if y < self.area[1] || y > self.area[3] {
                continue;
            }
            for column in 0..w {
                let x = corner.x + column;
                if x >= self.area[0] && x <= self.area[2] {
                    let u = corner.u + if flip_x { -column } else { column };
                    let v = corner.v + if flip_y { -row } else { row };
                    self.pixel(x, y, [corner.r, corner.g, corner.b], (u, v), paint);
                }
            }
        }
    }

    fn line_strip(&mut self, c: &[u32]) {
        let op = c[0] >> 24;
        let shaded = op & 16 != 0;
        // Without the end marker of a polyline.
        let end = if polyline(op) { c.len() - 1 } else { c.len() };
        let paint = Paint { textured: false, raw: false, semi: op & 2 != 0, dither: self.mode & 0x200 != 0, clut: 0 };
        let mut previous = self.vertex(c[1], c[0], 0);
        let mut at = 2;
        while at < end {
            let colour = if shaded { c[at] } else { c[0] };
            at += shaded as usize;
            if at >= end {
                break;
            }
            let next = self.vertex(c[at], colour, 0);
            at += 1;
            self.line(previous, next, paint);
            previous = next;
        }
    }

    fn line(&mut self, a: Vertex, b: Vertex, paint: Paint) {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        if dx.abs() >= 1024 || dy.abs() >= 512 {
            return;
        }
        let steps = dx.abs().max(dy.abs());
        if self.hardware.is_some() {
            let covered = self.clip(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x) + 1, a.y.max(b.y) + 1);
            if covered.is_empty() {
                return;
            }
            if let Some(mut h) = self.hand_over(&paint, covered) {
                h.line(a, b, &paint, self.state(), covered);
                self.hardware = Some(h);
                return;
            }
        }
        for n in 0..=steps {
            let at = |from: i32, to: i32| from + ((to - from) * n + steps / 2).div_euclid(steps.max(1));
            let (x, y) = (at(a.x, b.x), at(a.y, b.y));
            if x >= self.area[0] && x <= self.area[2] && y >= self.area[1] && y <= self.area[3] {
                let colour = [at(a.r, b.r), at(a.g, b.g), at(a.b, b.b)];
                self.pixel(x, y, colour, (0, 0), paint);
            }
        }
    }

    /// Scale the visible part of video memory into a picture.
    pub fn show(&mut self, out: &mut [u32], width: usize, height: usize) {
        self.flush();
        if self.display_off {
            out.fill(0);
            return;
        }
        let d = self.display;
        let w = if d & 0x40 != 0 { 368 } else { [256, 320, 512, 640][(d & 3) as usize] };
        let mut h = (self.lines.1.saturating_sub(self.lines.0) as usize).clamp(1, if self.pal() { 288 } else { 240 });
        if self.interlaced() {
            h *= 2;
        }
        let deep = d & 16 != 0;
        let (sx, sy) = (self.start.0 as usize, self.start.1 as usize);
        for y in 0..height {
            let row = (sy + y * h / height) % H * W;
            for x in 0..width {
                let column = x * w / width;
                out[y * width + x] = if deep {
                    let byte = |n: usize| {
                        let at = sx * 2 + column * 3 + n;
                        (self.vram[row + at / 2 % W] >> (8 * (at & 1)) & 0xff) as u32
                    };
                    byte(0) << 16 | byte(1) << 8 | byte(2)
                } else {
                    let c = self.vram[row + (sx + column) % W] as u32;
                    let wide = |v: u32| (v & 31) << 3 | (v & 31) >> 2;
                    wide(c) << 16 | wide(c >> 5) << 8 | wide(c >> 10)
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pseudo-random number.
    fn random(seed: &mut u64) -> u32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        (*seed >> 8) as u32
    }

    /// Random commands of every kind, drawn in software and by the graphics
    /// card, must leave the same video memory.
    #[test]
    fn hardware_draws_the_same() {
        let (mut software, mut hardware) = (Gpu::new(), Gpu::new());
        if let Err(e) = hardware.use_hardware() {
            assert!(lift_gpu::Rasterizer::adapter().is_none(), "the shader does not load: {e}");
            eprintln!("skipped: {e}");
            return;
        }
        let seed = &mut 0x1234_5678_9abc_def1u64;
        let mut both = |words: &[u32]| {
            for &w in words {
                software.gp0(w);
                hardware.gp0(w);
            }
        };
        // Noise for textures and colour tables, right of where drawing goes.
        for y in 0..2 {
            both(&[0xa000_0000, (y * 256) << 16 | 512, 256 << 16 | 512]);
            let noise: Vec<u32> = (0..256 * 256).map(|_| random(seed)).collect();
            both(&noise);
        }
        for round in 0..600 {
            let point = |r: &mut u64| (random(r) % 300) | (random(r) % 260) << 16;
            // Mostly the whole left half, sometimes into the textures.
            let right = if round % 17 == 0 { 767 } else { 319 };
            both(&[0xe300_0000, 0xe400_0000 | right | 255 << 10, 0xe500_0000]);
            // A texture page among the noise, any depth and blending.
            let page = 8 + random(seed) % 8;
            both(&[0xe100_0000 | page | random(seed) & 0x3ff0]);
            let window = if random(seed) % 4 == 0 { random(seed) & 0xf_ffff } else { 0 };
            both(&[0xe200_0000 | window, 0xe600_0000 | if random(seed) % 4 == 0 { random(seed) & 3 } else { 0 }]);
            let clut = (32 + random(seed) % 16 | (random(seed) % 512) << 6) << 16;
            let texture = page | (random(seed) & 0x1e0);
            let colour = random(seed) & 0x00ff_ffff;
            match random(seed) % 6 {
                0..=2 => {
                    let op = 0x20 | random(seed) & 0x1f;
                    let mut words = vec![op << 24 | colour];
                    for n in 0..if op & 8 != 0 { 4 } else { 3 } {
                        if n > 0 && op & 16 != 0 {
                            words.push(random(seed) & 0x00ff_ffff);
                        }
                        words.push(point(seed));
                        if op & 4 != 0 {
                            let extra = match n {
                                0 => clut,
                                1 => texture << 16,
                                _ => 0,
                            };
                            words.push(extra | random(seed) & 0xffff);
                        }
                    }
                    both(&words);
                }
                3 => {
                    let op = 0x60 | random(seed) & 0x1f;
                    let mut words = vec![op << 24 | colour, point(seed)];
                    if op & 4 != 0 {
                        words.push(clut | random(seed) & 0xffff);
                    }
                    if op >> 3 & 3 == 0 {
                        words.push((random(seed) % 100) | (random(seed) % 100) << 16);
                    }
                    both(&words);
                }
                4 => {
                    let op = 0x40 | random(seed) & 0x12;
                    let mut words = vec![op << 24 | colour, point(seed)];
                    if op & 16 != 0 {
                        words.push(random(seed) & 0x00ff_ffff);
                    }
                    words.push(point(seed));
                    both(&words);
                }
                _ => match random(seed) % 3 {
                    0 => both(&[0x0200_0000 | colour, point(seed), 40 << 16 | 40]),
                    1 => both(&[0x8000_0000, point(seed), point(seed), 30 << 16 | 30]),
                    _ => both(&[0xa000_0000, point(seed), 1 << 16 | 2, random(seed)]),
                },
            }
        }
        // A fill that runs over the right and lower edges of video memory.
        for w in [0x0212_3456, 500 << 16 | 1008, 40 << 16 | 64] {
            software.gp0(w);
            hardware.gp0(w);
        }
        hardware.flush();
        let differences: Vec<usize> = (0..W * H).filter(|&n| software.vram[n] != hardware.vram[n]).collect();
        assert!(
            differences.is_empty(),
            "{} pixels differ, first at {},{}",
            differences.len(),
            differences[0] % W,
            differences[0] / W
        );
        let drawn = software.vram[..256 * W].chunks(W).flat_map(|row| &row[..320]).filter(|&&p| p != 0).count();
        assert!(drawn > 40_000, "only {drawn} pixels drawn");
    }
}