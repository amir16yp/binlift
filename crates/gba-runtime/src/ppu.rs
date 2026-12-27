//! Scanline renderer.

mod hardware;

use crate::{HEIGHT, WIDTH};
use hardware::Hardware;

/// Marks a transparent layer pixel; real colours have 15 bits.
const CLEAR: u16 = 0x8000;
/// Where sprite tiles begin.
const OBJ_TILES: usize = 0x1_0000;

pub struct Picture(pub Box<[u32]>);

pub struct Ppu {
    pub palette: Box<[u8]>,
    pub vram: Box<[u8]>,
    pub oam: Box<[u8]>,
    pub picture: Picture,
    /// Internal reference points of BG2 and BG3, advanced every line.
    affine: [[i32; 2]; 2],
    mode: u8,
    /// Video memory was written since a line was recorded for the card.
    pub changed: bool,
    /// The graphics card, if it draws.
    hardware: Option<Box<Hardware>>,
}

/// VRAM is 96 KiB in a 128 KiB window; the upper 32 KiB repeat.
pub fn vram_index(a: u32) -> usize {
    let x = a as usize & 0x1_ffff;
    if x >= 0x1_8000 {
        x - 0x8000
    } else {
        x
    }
}

#[derive(Clone, Copy)]
struct ObjPixel {
    color: u16,
    priority: u8,
    blend: bool,
}

const NO_OBJ: ObjPixel = ObjPixel { color: CLEAR, priority: 4, blend: false };

type Regs = [u16; 0x200];

/// Width and height by shape and size.
const OBJ_SIZES: [[(i32, i32); 4]; 3] = [
    [(8, 8), (16, 16), (32, 32), (64, 64)],
    [(16, 8), (32, 8), (32, 16), (64, 32)],
    [(8, 16), (8, 32), (16, 32), (32, 64)],
];

fn half(m: &[u8], a: usize) -> u16 {
    m.get(a..a + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
}

fn rgb(c: u16) -> u32 {
    let up = |v: u16| (v as u32 & 31) * 255 / 31;
    up(c) << 16 | up(c >> 5) << 8 | up(c >> 10)
}

fn mix(a: u16, ea: u16, b: u16, eb: u16) -> u16 {
    let ch = |s: u16| ((a >> s & 31) * ea.min(16) + (b >> s & 31) * eb.min(16)) >> 4;
    ch(0).min(31) | ch(5).min(31) << 5 | ch(10).min(31) << 10
}

impl Ppu {
    pub fn new() -> Ppu {
        Ppu {
            palette: vec![0; 0x400].into(),
            vram: vec![0; 0x1_8000].into(),
            oam: vec![0; 0x400].into(),
            picture: Picture(vec![0; WIDTH * HEIGHT].into()),
            affine: [[0; 2]; 2],
            mode: 0,
            changed: true,
            hardware: None,
        }
    }

    /// Draw with the graphics card from now on. Returns its name.
    pub fn use_hardware(&mut self) -> Result<&'static str, String> {
        self.hardware = Some(Box::new(Hardware::new()?));
        Ok(lift_gpu::Rasterizer::adapter().unwrap_or("the graphics card"))
    }

    /// Complete the lines that the graphics card has yet to draw.
    pub fn finish(&mut self) {
        if let Some(h) = &mut self.hardware {
            h.draw(&mut self.picture.0);
        }
    }

    /// First VRAM offset that belongs to sprites in the current mode.
    pub fn sprite_vram(&self) -> usize {
        if self.mode >= 3 {
            0x1_4000
        } else {
            OBJ_TILES
        }
    }

    /// Reload the internal affine reference points: all of them at vertical
    /// blank, or just the one behind a register that was written.
    pub fn latch_affine(&mut self, regs: &Regs, written: Option<u32>) {
        for bg in 0..2 {
            for axis in 0..2 {
                let r = 0x28 + 0x10 * bg + 4 * axis;
                if written.is_none_or(|w| w as usize & !3 == r) {
                    let v = regs[r / 2] as u32 | (regs[r / 2 + 1] as u32) << 16;
                    self.affine[bg][axis] = (v << 4) as i32 >> 4;
                }
            }
        }
    }

    fn color(&self, index: usize) -> u16 {
        half(&self.palette, 2 * index) & 0x7fff
    }

    pub fn render_line(&mut self, y: usize, regs: &Regs) {
        let control = regs[0];
        self.mode = (control & 7) as u8;
        match self.hardware.take() {
            // With the graphics card the line is drawn later, by `finish`.
            Some(mut h) => {
                h.line(self, y, regs);
                self.changed = false;
                self.hardware = Some(h);
            }
            None => {
                let mut line = [0u16; WIDTH];
                if control & 0x80 != 0 {
                    line.fill(0x7fff);
                } else {
                    self.compose(y, regs, &mut line);
                }
                for (p, c) in self.picture.0[y * WIDTH..][..WIDTH].iter_mut().zip(line) {
                    *p = rgb(c);
                }
            }
        }
        for bg in 0..2 {
            // PB and PD step the reference point to the next line.
            for axis in 0..2 {
                let step = regs[(0x22 + 0x10 * bg + 4 * axis) / 2] as i16 as i32;
                self.affine[bg][axis] = self.affine[bg][axis].wrapping_add(step);
            }
        }
    }

    fn compose(&self, y: usize, regs: &Regs, out: &mut [u16; WIDTH]) {
        let control = regs[0];
        let on = |bit: u32| control >> bit & 1 != 0;
        let mut bgs = [[CLEAR; WIDTH]; 4];
        for (n, line) in bgs.iter_mut().enumerate() {
            if !on(8 + n as u32) {
                continue;
            }
            match (self.mode, n) {
                (0, _) | (1, 0 | 1) => self.text_bg(n, y, regs, line),
                (1, 2) | (2, 2 | 3) => self.affine_bg(n, regs, line),
                (3..=5, 2) => self.bitmap_bg(regs, line),
                _ => {}
            }
        }
        let mut objs = [NO_OBJ; WIDTH];
        let mut obj_window = [false; WIDTH];
        if on(12) {
            self.sprites(y, regs, &mut objs, &mut obj_window);
        }

        let mut order: Vec<usize> = (0..4).filter(|&n| on(8 + n as u32)).collect();
        order.sort_by_key(|&n| regs[4 + n] & 3);
        let windows = [0, 1].map(|n| on(13 + n as u32) && in_range(y as u16, regs[0x44 / 2 + n]));
        let any_window = control >> 13 != 0;
        let (inside, outside) = (regs[0x48 / 2], regs[0x4a / 2]);
        let (blend, alpha, fade) = (regs[0x50 / 2], regs[0x52 / 2], regs[0x54 / 2] & 31);
        let backdrop = self.color(0);

        for (x, out) in out.iter_mut().enumerate() {
            let in_window = |n: usize| windows[n] && in_range(x as u16, regs[0x40 / 2 + n]);
            // Which layers (bits 0-4) and effects (bit 5) show here.
            let enabled = if !any_window {
                0x3f
            } else if in_window(0) {
                inside
            } else if in_window(1) {
                inside >> 8
            } else if on(15) && obj_window[x] {
                outside >> 8
            } else {
                outside
            };

            // The two topmost opaque pixels, as (layer, colour).
            let mut top = [(5, backdrop); 2];
            let mut found = 0;
            let mut add = |layer: usize, color: u16| {
                if found < 2 {
                    top[found] = (layer, color);
                    found += 1;
                }
            };
            let obj = objs[x];
            let mut obj_left = obj.color != CLEAR && enabled & 0x10 != 0;
            for &n in &order {
                if obj_left && obj.priority as u16 <= regs[4 + n] & 3 {
                    add(4, obj.color);
                    obj_left = false;
                }
                if enabled >> n & 1 != 0 && bgs[n][x] != CLEAR {
                    add(n, bgs[n][x]);
                }
            }
            if obj_left {
                add(4, obj.color);
            }

            let [(first, a), (second, b)] = top;
            let has_second = found > 0;
            let is_target = |layer: usize, shift: u32| blend >> (shift + layer as u32) & 1 != 0;
            let can_mix = has_second && is_target(second, 8);
            let effect = if first == 4 && obj.blend && can_mix {
                1
            } else if enabled & 0x20 != 0 && is_target(first, 0) {
                blend >> 6 & 3
            } else {
                0
            };
            *out = match effect {
                1 if can_mix => mix(a, alpha & 31, b, alpha >> 8 & 31),
                2 => mix(a, 16 - fade.min(16), 0x7fff, fade),
                3 => mix(a, 16 - fade.min(16), 0, 0),
                _ => a,
            };
        }
    }

    fn text_bg(&self, n: usize, y: usize, regs: &Regs, line: &mut [u16; WIDTH]) {
        let c = regs[4 + n] as usize;
        let (tiles, map) = ((c >> 2 & 3) * 0x4000, (c >> 8 & 31) * 0x800);
        let (wide, tall) = (c >> 14 & 1 != 0, c >> 15 & 1 != 0);
        let (scroll_x, scroll_y) = (regs[8 + 2 * n] as usize, regs[9 + 2 * n] as usize);
        let (mx, my) = bg_mosaic(c, regs);
        let ty = y - y % my + scroll_y;
        for (x, out) in line.iter_mut().enumerate() {
            let tx = x - x % mx + scroll_x;
            let mut block = 0;
            if wide {
                block += tx >> 8 & 1;
            }
            if tall {
                block += (ty >> 8 & 1) << wide as usize;
            }
            let entry = half(&self.vram, map + block * 0x800 + ((ty >> 3 & 31) * 32 + (tx >> 3 & 31)) * 2) as usize;
            let px = if entry & 0x400 != 0 { 7 - (tx & 7) } else { tx & 7 };
            let py = if entry & 0x800 != 0 { 7 - (ty & 7) } else { ty & 7 };
            let tile = entry & 0x3ff;
            let index = if c & 0x80 != 0 {
                self.bg_byte(tiles + tile * 64 + py * 8 + px) as usize
            } else {
                match self.bg_byte(tiles + tile * 32 + py * 4 + px / 2) >> (4 * (px & 1)) & 15 {
                    0 => 0,
                    p => (entry >> 12) * 16 + p as usize,
                }
            };
            if index != 0 {
                *out = self.color(index);
            }
        }
    }

    /// Backgrounds cannot read tiles from sprite memory.
    fn bg_byte(&self, a: usize) -> u8 {
        if a < OBJ_TILES {
            self.vram[a]
        } else {
            0
        }
    }

    /// Texture coordinates along the line for BG2 or BG3.
    fn affine_line(&self, n: usize, regs: &Regs) -> impl Iterator<Item = (i32, i32)> {
        let [x, y] = self.affine[n - 2];
        let param = |r: usize| regs[(0x10 * n + r) / 2] as i16 as i32;
        let (pa, pc) = (param(0), param(4));
        let (mx, _) = bg_mosaic(regs[4 + n] as usize, regs);
        (0..WIDTH as i32).map(move |i| {
            let i = i - i % mx as i32;
            (x.wrapping_add(pa * i) >> 8, y.wrapping_add(pc * i) >> 8)
        })
    }

    fn affine_bg(&self, n: usize, regs: &Regs, line: &mut [u16; WIDTH]) {
        let c = regs[4 + n] as usize;
        let (tiles, map) = ((c >> 2 & 3) * 0x4000, (c >> 8 & 31) * 0x800);
        let size = 128i32 << (c >> 14);
        for (out, (x, y)) in line.iter_mut().zip(self.affine_line(n, regs)) {
            let inside = (0..size).contains(&x) && (0..size).contains(&y);
            if !inside && c & 0x2000 == 0 {
                continue;
            }
            let (x, y) = ((x & (size - 1)) as usize, (y & (size - 1)) as usize);
            let tile = self.bg_byte(map + (y >> 3) * (size as usize >> 3) + (x >> 3)) as usize;
            let index = self.bg_byte(tiles + tile * 64 + (y & 7) * 8 + (x & 7)) as usize;
            if index != 0 {
                *out = self.color(index);
            }
        }
    }

    fn bitmap_bg(&self, regs: &Regs, line: &mut [u16; WIDTH]) {
        let page = if regs[0] & 0x10 != 0 { 0xa000 } else { 0 };
        let (w, h) = if self.mode == 5 { (160, 128) } else { (WIDTH as i32, HEIGHT as i32) };
        for (out, (x, y)) in line.iter_mut().zip(self.affine_line(2, regs)) {
            if !(0..w).contains(&x) || !(0..h).contains(&y) {
                continue;
            }
            let at = (y * w + x) as usize;
            match self.mode {
                3 => *out = half(&self.vram, at * 2) & 0x7fff,
                5 => *out = half(&self.vram, page + at * 2) & 0x7fff,
                _ => {
                    let index = self.vram[page + at] as usize;
                    if index != 0 {
                        *out = self.color(index);
                    }
                }
            }
        }
    }

    fn sprites(&self, y: usize, regs: &Regs, line: &mut [ObjPixel; WIDTH], window: &mut [bool; WIDTH]) {
        let linear = regs[0] & 0x40 != 0;
        let mosaic = regs[0x4c / 2] as i32;
        let (mx, my) = ((mosaic >> 8 & 15) + 1, (mosaic >> 12 & 15) + 1);
        for n in 0..128 {
            let [a0, a1, a2] = [0, 2, 4].map(|o| half(&self.oam, 8 * n + o) as usize);
            let affine = a0 & 0x100 != 0;
            let double = a0 & 0x200 != 0;
            // Without scaling, the double-size bit hides the sprite.
            if (!affine && double) || a0 >> 14 == 3 || a0 >> 10 & 3 == 3 {
                continue;
            }
            let (w, h) = OBJ_SIZES[a0 >> 14][a1 >> 14];
            let (bw, bh) = if affine && double { (2 * w, 2 * h) } else { (w, h) };
            let mut row = (y as i32 - (a0 & 0xff) as i32) & 0xff;
            if row >= bh {
                continue;
            }
            let (mx, my) = if a0 & 0x1000 != 0 { (mx, my) } else { (1, 1) };
            row = (row - y as i32 % my).max(0);
            let left = ((a1 & 0x1ff) as i32) << 23 >> 23;
            let m = if affine {
                let group = a1 >> 9 & 31;
                [0, 1, 2, 3].map(|k| half(&self.oam, 32 * group + 8 * k + 6) as i16 as i32)
            } else {
                [0x100, 0, 0, 0x100]
            };
            let wide_color = a0 & 0x2000 != 0;
            let first = a2 & 0x3ff;
            let bank = a2 >> 12;

            for col in 0..bw {
                let x = left + col;
                if !(0..WIDTH as i32).contains(&x) {
                    continue;
                }
                let col = (col - x % mx).max(0);
                let (mut tx, mut ty) = (col, row);
                if affine {
                    let (dx, dy) = (col - bw / 2, row - bh / 2);
                    tx = (m[0] * dx + m[1] * dy >> 8) + w / 2;
                    ty = (m[2] * dx + m[3] * dy >> 8) + h / 2;
                    if !(0..w).contains(&tx) || !(0..h).contains(&ty) {
                        continue;
                    }
                } else {
                    if a1 & 0x1000 != 0 {
                        tx = w - 1 - tx;
                    }
                    if a1 & 0x2000 != 0 {
                        ty = h - 1 - ty;
                    }
                }
                let (tx, ty) = (tx as usize, ty as usize);
                // Tile numbers always count 32-byte units.
                let units = 1 + wide_color as usize;
                let stride = if linear { w as usize / 8 * units } else { 32 };
                let tile = (first + ty / 8 * stride + tx / 8 * units) & 0x3ff;
                if self.mode >= 3 && tile < 512 {
                    continue;
                }
                let base = OBJ_TILES + tile * 32;
                let byte = |a: usize| self.vram.get(a).copied().unwrap_or(0) as usize;
                let index = if wide_color {
                    byte(base + ty % 8 * 8 + tx % 8)
                } else {
                    match byte(base + ty % 8 * 4 + tx % 8 / 2) >> (4 * (tx & 1)) & 15 {
                        0 => 0,
                        p => bank * 16 + p,
                    }
                };
                if index == 0 {
                    continue;
                }
                let x = x as usize;
                if a0 >> 10 & 3 == 2 {
                    window[x] = true;
                    continue;
                }
                let priority = (a2 >> 10 & 3) as u8;
                // Earlier sprites win ties.
                if priority < line[x].priority {
                    line[x] = ObjPixel { color: self.color(256 + index), priority, blend: a0 >> 10 & 3 == 1 };
                }
            }
        }
    }
}

fn bg_mosaic(control: usize, regs: &Regs) -> (usize, usize) {
    if control & 0x40 == 0 {
        return (1, 1);
    }
    let m = regs[0x4c / 2] as usize;
    ((m & 15) + 1, (m >> 4 & 15) + 1)
}

/// Window bounds hold the start in the high byte and the end, exclusive, in
/// the low byte. A start past the end wraps around.
fn in_range(v: u16, bounds: u16) -> bool {
    let (from, to) = (bounds >> 8, bounds & 0xff);
    if from <= to {
        (from..to).contains(&v)
    } else {
        v >= from || v < to
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(setup: impl FnOnce(&mut Ppu, &mut Regs)) -> Vec<u32> {
        let (mut p, mut regs) = (Ppu::new(), [0u16; 0x200]);
        for r in [0x20, 0x26, 0x30, 0x36] {
            regs[r / 2] = 0x100;
        }
        setup(&mut p, &mut regs);
        p.latch_affine(&regs, None);
        p.render_line(0, &regs);
        p.picture.0[..WIDTH].to_vec()
    }
    fn put(m: &mut [u8], a: usize, v: u16) {
        m[a..a + 2].copy_from_slice(&v.to_le_bytes());
    }
    const RED: u16 = 31;
    const BLUE: u16 = 31 << 10;

    fn tile_and_sprite(p: &mut Ppu, r: &mut Regs) {
        // BG0 shows tile 1 (blue) in column 0 only; an 8x8 sprite (red) sits at x = 4.
        r[0] = 0x1140;
        r[4] = 1 << 8 | 1;
        put(&mut p.vram, 0x800, 1);
        p.vram[32..64].fill(0x11);
        put(&mut p.palette, 2, BLUE);
        p.vram[OBJ_TILES..OBJ_TILES + 32].fill(0x22);
        put(&mut p.palette, 0x204, RED);
        for n in 1..128 {
            put(&mut p.oam, 8 * n, 0x200);
        }
        put(&mut p.oam, 2, 4);
    }

    #[test]
    fn layers_and_priority() {
        let l = draw(tile_and_sprite);
        assert_eq!((l[0], l[3], l[4], l[11], l[12]), (0xff, 0xff, 0xff0000, 0xff0000, 0));
        // Sprite behind the background.
        let l = draw(|p, r| {
            tile_and_sprite(p, r);
            put(&mut p.oam, 4, 2 << 10);
        });
        assert_eq!((l[4], l[7], l[8]), (0xff, 0xff, 0xff0000));
    }

    #[test]
    fn windows_and_blending() {
        let l = draw(|p, r| {
            tile_and_sprite(p, r);
            r[0] |= 1 << 13;
            r[0x40 / 2] = 0x0206; // columns 2..6
            r[0x44 / 2] = 0x00a0;
            r[0x48 / 2] = 0x3f;
        });
        assert_eq!((l[1], l[2], l[5], l[6]), (0, 0xff, 0xff0000, 0));
        let l = draw(|p, r| {
            tile_and_sprite(p, r);
            r[0x50 / 2] = 1 << 4 | 1 << 6 | 1 << 8; // sprite over BG0
            r[0x52 / 2] = 0x0808;
        });
        assert_eq!((l[4], l[8]), (rgb(15 | 15 << 10), 0xff0000));
    }

    #[test]
    fn bitmap_mode() {
        let l = draw(|p, r| {
            r[0] = 0x0403;
            put(&mut p.vram, 2 * 239, RED);
        });
        assert_eq!((l[238], l[239]), (0, 0xff0000));
    }
}
