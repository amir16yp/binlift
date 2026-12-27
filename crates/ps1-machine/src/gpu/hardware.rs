//! Drawing with the graphics card: primitives are collected and drawn together
//! by `gpu.wgsl` when video memory is wanted. The card keeps a copy of video
//! memory, of which only the rows that the processor changed are sent again.

use super::{Paint, Vertex, H, W};
use lift_gpu::{Batch, Bounds, Rasterizer, Surface};

/// Words of the record of a primitive.
const STRIDE: usize = 30;
const TRIANGLE: u32 = 0;
const RECTANGLE: u32 = 1;
const LINE: u32 = 2;
const COPY: u32 = 3;

/// The state of the processor that a primitive is drawn with.
#[derive(Clone, Copy)]
pub(super) struct State {
    pub mode: u32,
    pub window: [u32; 4],
    pub set_mask: bool,
    pub check_mask: bool,
}

pub(super) struct Hardware {
    raster: Rasterizer,
    batch: Batch,
    /// Video memory, a word to a pixel.
    mirror: Vec<u32>,
    /// The rows that the card does not have, from the first to past the last.
    stale: (usize, usize),
    /// The textures and colour tables that the batch reads.
    read: Vec<Bounds>,
}

/// A part of video memory, which wraps at its right edge.
fn region(x: u32, y: u32, width: u32, height: u32) -> Bounds {
    let (left, right) = if x + width > W as u32 { (0, W as u32) } else { (x, x + width) };
    Bounds { left, top: y, right, bottom: (y + height).min(H as u32) }
}

/// The texture page and colour table of a primitive.
fn sources(paint: &Paint, mode: u32) -> Vec<Bounds> {
    if !paint.textured {
        return vec![];
    }
    let depth = mode >> 7 & 3;
    let page = region((mode & 15) * 64, (mode >> 4 & 1) * 256, [64, 128, 256, 256][depth as usize], 256);
    let mut all = vec![page];
    if depth < 2 {
        let clut = region((paint.clut & 0x3f) * 16, paint.clut >> 6 & 0x1ff, if depth == 0 { 16 } else { 256 }, 1);
        all.push(clut);
    }
    all
}

impl Hardware {
    pub(super) fn new() -> Result<Hardware, String> {
        Ok(Hardware {
            raster: Rasterizer::new(include_str!("gpu.wgsl"))?,
            batch: Batch::new(STRIDE),
            mirror: vec![0; W * H],
            stale: (0, H),
            read: vec![],
        })
    }

    /// The processor changed these rows.
    pub(super) fn changed(&mut self, top: u32, height: u32) {
        let (top, bottom) = if top + height > H as u32 { (0, H) } else { (top as usize, (top + height) as usize) };
        self.stale = if self.stale.0 >= self.stale.1 {
            (top, bottom)
        } else {
            (self.stale.0.min(top), self.stale.1.max(bottom))
        };
    }

    /// Make room for a primitive that writes `area`, and say whether the card
    /// can draw it: not if it reads what it writes itself.
    pub(super) fn begin(&mut self, paint: &Paint, mode: u32, area: Bounds, vram: &mut [u16]) -> bool {
        self.begin_reading(sources(paint, mode), area, vram)
    }

    /// [`begin`](Self::begin) for what reads these parts of video memory.
    pub(super) fn begin_reading(&mut self, sources: Vec<Bounds>, area: Bounds, vram: &mut [u16]) -> bool {
        if sources.iter().any(|s| s.overlaps(area)) {
            self.flush(vram);
            self.changed(area.top, area.bottom - area.top);
            return false;
        }
        // What is read must not be drawn to in the same batch, either way.
        let reads_drawn = sources.iter().any(|s| s.overlaps(self.batch.area()));
        let draws_read = self.read.iter().any(|r| r.overlaps(area));
        if reads_drawn || draws_read || self.batch.is_full() {
            self.flush(vram);
        }
        for s in sources {
            if !self.read.contains(&s) {
                self.read.push(s);
            }
        }
        true
    }

    fn record(kind: u32, paint: &Paint, state: State, area: Bounds) -> [u32; STRIDE] {
        let flags = paint.textured as u32
            | (paint.raw as u32) << 1
            | (paint.semi as u32) << 2
            | (paint.dither as u32) << 3
            | (state.set_mask as u32) << 4
            | (state.check_mask as u32) << 5;
        let window = state.window.iter().rev().fold(0, |all, &v| all << 5 | v);
        let mut record = [0; STRIDE];
        record[..9].copy_from_slice(&[
            kind,
            flags,
            state.mode,
            window,
            paint.clut,
            area.left,
            area.right,
            area.top,
            area.bottom,
        ]);
        record
    }

    pub(super) fn triangle(&mut self, v: &[Vertex; 3], paint: &Paint, state: State, area: Bounds) {
        let mut record = Self::record(TRIANGLE, paint, state, area);
        for (to, p) in record[9..].chunks_exact_mut(7).zip(v) {
            to.copy_from_slice(&[p.x, p.y, p.r, p.g, p.b, p.u, p.v].map(|v| v as u32));
        }
        self.batch.push(&record, area);
    }

    /// The pixels of `area`, textured from `corner` onwards.
    pub(super) fn rectangle(&mut self, corner: Vertex, flip: (bool, bool), paint: &Paint, state: State, area: Bounds) {
        let mut record = Self::record(RECTANGLE, paint, state, area);
        let c = corner;
        record[9..16].copy_from_slice(&[c.x, c.y, c.r, c.g, c.b, c.u, c.v].map(|v| v as u32));
        record[16..18].copy_from_slice(&[flip.0 as u32, flip.1 as u32]);
        self.batch.push(&record, area);
    }

    pub(super) fn line(&mut self, a: Vertex, b: Vertex, paint: &Paint, state: State, area: Bounds) {
        let mut record = Self::record(LINE, paint, state, area);
        for (to, p) in record[9..23].chunks_exact_mut(7).zip([a, b]) {
            to.copy_from_slice(&[p.x, p.y, p.r, p.g, p.b, p.u, p.v].map(|v| v as u32));
        }
        self.batch.push(&record, area);
    }

    /// Copy to `area` the pixels that are `offset` before it.
    pub(super) fn copy(&mut self, offset: (i32, i32), state: State, area: Bounds) {
        let paint = Paint { textured: false, raw: false, semi: false, dither: false, clut: 0 };
        let mut record = Self::record(COPY, &paint, state, area);
        record[9..11].copy_from_slice(&[offset.0 as u32, offset.1 as u32]);
        self.batch.push(&record, area);
    }

    /// Draw what has been collected.
    pub(super) fn flush(&mut self, vram: &mut [u16]) {
        self.read.clear();
        let area = self.batch.area();
        if area.is_empty() {
            return;
        }
        let stale = self.stale.0..self.stale.1.max(self.stale.0);
        for n in stale.start * W..stale.end * W {
            self.mirror[n] = vram[n] as u32;
        }
        self.raster.draw(
            &mut self.batch,
            Surface {
                width: W as u32,
                height: H as u32,
                color: &mut self.mirror,
                depth: &mut [],
                changed: stale.start as u32..stale.end as u32,
            },
        );
        self.stale = (0, 0);
        for n in area.top as usize * W..area.bottom as usize * W {
            vram[n] = self.mirror[n] as u16;
        }
    }
}
