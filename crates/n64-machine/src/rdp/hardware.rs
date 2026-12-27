//! Drawing with the graphics card: primitives are collected and drawn together
//! by `rdp.wgsl` when their pixels are wanted, which is at the end of a list,
//! or before the processor reads what they draw.

use super::{get, put, Gradient, Rdp, Tile, Triangle};
use lift_gpu::{Batch, Bounds, Rasterizer, Surface};

/// Words of the record of a primitive.
const STRIDE: usize = 32;
/// Words of the state that records share.
const STATE: usize = 36;

const TRIANGLE: u32 = 0;
pub(super) const RECTANGLE: u32 = 1;
pub(super) const TEXTURED: u32 = 2;
pub(super) const COPY: u32 = 3;

pub struct Hardware {
    raster: Rasterizer,
    batch: Batch,
    color: Vec<u32>,
    depth: Vec<u32>,
    /// The last state added to the batch, and where.
    state: Option<([u32; STATE], u32)>,
    /// Where texture memory as it now is was added to the batch.
    tmem: Option<u32>,
    reads_depth: bool,
    writes_depth: bool,
}

impl Hardware {
    pub(super) fn new() -> Result<Hardware, String> {
        Ok(Hardware {
            raster: Rasterizer::new(include_str!("rdp.wgsl"))?,
            batch: Batch::new(STRIDE),
            color: vec![],
            depth: vec![],
            state: None,
            tmem: None,
            reads_depth: false,
            writes_depth: false,
        })
    }

    /// Texture memory is about to change.
    pub(super) fn texture_changed(&mut self) {
        self.tmem = None;
    }

    pub(super) fn is_full(&self) -> bool {
        self.batch.is_full()
    }

    pub(super) fn area(&self) -> Bounds {
        self.batch.area()
    }

    pub(super) fn uses_depth(&self) -> bool {
        self.reads_depth || self.writes_depth
    }

    /// Where the state that the next primitive draws with is in the batch.
    fn state(&mut self, r: &Rdp, tile: usize) -> u32 {
        let data = &mut self.batch.data;
        let tmem = *self.tmem.get_or_insert_with(|| {
            let at = data.len() as u32;
            data.extend(r.tmem.chunks_exact(4).map(|w| u32::from_be_bytes(w.try_into().expect("four bytes"))));
            at
        });
        let pack = |c: [i32; 4]| u32::from_be_bytes(c.map(|v| v as u8));
        let mut state = [0; STATE];
        state[..13].copy_from_slice(&[
            r.other.0,
            r.other.1,
            r.combine.0,
            r.combine.1,
            r.fill,
            pack(r.fog),
            pack(r.blend),
            pack(r.primitive),
            pack(r.environment),
            r.primitive_lod as u32,
            r.primitive_depth,
            r.colour.size,
            tmem,
        ]);
        // Which half of a word the first pixel is at.
        state[13] = r.colour.address;
        for n in 0..2 {
            let t: &Tile = &r.tiles[(tile + n) & 7];
            state[14 + 11 * n..25 + 11 * n].copy_from_slice(&[
                t.format,
                t.size,
                t.line,
                t.address,
                t.palette,
                t.s.bits(),
                t.t.bits(),
                t.left,
                t.top,
                t.right,
                t.bottom,
            ]);
        }
        match self.state {
            Some((last, at)) if last == state && (at as usize) < data.len() => at,
            _ => {
                let at = data.len() as u32;
                data.extend_from_slice(&state);
                self.state = Some((state, at));
                at
            }
        }
    }

    fn note_depth(&mut self, r: &Rdp) {
        // Filling and copying do not touch depth.
        if r.cycle() < 2 {
            self.reads_depth |= r.other.1 >> 4 & 1 != 0;
            self.writes_depth |= r.other.1 >> 5 & 1 != 0;
        }
    }

    /// A rectangle of one of the three kinds, with its texture coordinates and
    /// their steps.
    pub(super) fn rectangle(&mut self, r: &Rdp, kind: u32, tile: usize, area: Bounds, texture: [i32; 7]) {
        if area.is_empty() {
            return;
        }
        let state = self.state(r, tile);
        let mut record = [0; STRIDE];
        record[..6].copy_from_slice(&[kind, state, area.left, area.right, area.top, area.bottom]);
        for (to, from) in record[6..].iter_mut().zip(texture) {
            *to = from as u32;
        }
        self.note_depth(r);
        self.batch.push(&record, area);
    }

    /// The card steps the edges itself; here only the pixels that the triangle
    /// cannot leave are found.
    pub(super) fn triangle(&mut self, r: &Rdp, t: &Triangle) {
        let area = t.bounds(r);
        if area.is_empty() {
            return;
        }
        let state = self.state(r, t.tile);
        let gradients = self.batch.data.len() as u32;
        let flat = |g: &Gradient| [g.base as u32, g.dx as u32, g.edge as u32];
        let shade = t.shade.unwrap_or_default();
        let texture = t.texture.unwrap_or_default();
        self.batch.data.extend(shade.iter().chain(&texture).chain([&t.depth]).flat_map(flat));
        let flags = t.shade.is_some() as u32 | (t.texture.is_some() as u32) << 1;
        let [left, _, right, _] = r.scissor;
        let [(xl, dl), (xh, dh), (xm, dm)] = t.edges;
        let mut record = [0; STRIDE];
        record[..22].copy_from_slice(&[
            TRIANGLE,
            state,
            area.left,
            area.right,
            area.top,
            area.bottom,
            flags,
            t.top as u32,
            gradients,
            t.middle as u32,
            t.slope,
            t.low as u32,
            xl as u32,
            dl as u32,
            xh as u32,
            dh as u32,
            xm as u32,
            dm as u32,
            t.major_left as u32,
            left,
            right.min(r.colour.width),
            0,
        ]);
        self.note_depth(r);
        self.batch.push(&record, area);
    }
    /// Draw what has been collected.
    pub(super) fn flush(&mut self, r: &Rdp, ram: &mut [u8]) {
        let area = self.batch.area();
        if area.is_empty() {
            self.batch.clear();
            (self.state, self.tmem) = (None, None);
            return;
        }
        let width = r.colour.width;
        let pixels = (width * area.bottom) as usize;
        let size = (1u32 << r.colour.size >> 1).max(1);
        let rows = (width * area.top) as usize..pixels;
        self.color.resize(pixels, 0);
        for n in rows.clone() {
            let at = r.colour.address + n as u32 * size;
            self.color[n] = (0..size).fold(0, |v, k| v << 8 | get(ram, at + k) as u32);
        }
        let depth = self.uses_depth();
        self.depth.resize(if depth { pixels } else { 0 }, 0);
        if depth {
            for n in rows.clone() {
                let at = r.depth + n as u32 * 2;
                self.depth[n] = (get(ram, at) as u32) << 8 | get(ram, at + 1) as u32;
            }
        }
        let before = (self.color[rows.clone()].to_vec(), self.depth.get(rows.clone()).map(<[u32]>::to_vec));
        self.raster.draw(
            &mut self.batch,
            Surface {
                width,
                height: area.bottom,
                color: &mut self.color,
                depth: &mut self.depth,
                changed: area.top..area.bottom,
            },
        );
        for (n, old) in rows.clone().zip(before.0) {
            let new = self.color[n];
            if new != old {
                let at = r.colour.address + n as u32 * size;
                for k in 0..size {
                    put(ram, at + k, (new >> (8 * (size - 1 - k))) as u8);
                }
            }
        }
        if let (true, Some(old)) = (self.writes_depth, before.1) {
            for (n, old) in rows.zip(old) {
                let new = self.depth[n];
                if new != old {
                    let at = r.depth + n as u32 * 2;
                    put(ram, at, (new >> 8) as u8);
                    put(ram, at + 1, new as u8);
                }
            }
        }
        (self.state, self.tmem) = (None, None);
        (self.reads_depth, self.writes_depth) = (false, false);
    }
}
