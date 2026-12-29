//! Handing the picture chips to the graphics card.

use super::{Ppu, ROW, TILES};
use lift_gpu::Lines;
use std::ops::Range;

/// Words recorded for a line.
const RECORD: usize = 45 + TILES;

pub struct Hardware {
    lines: Lines,
    /// The video memories, as the shader reads them.
    memory: Vec<u32>,
}

impl Hardware {
    pub fn new() -> Result<Hardware, String> {
        Ok(Hardware { lines: Lines::new(include_str!("ppu.wgsl"), ROW)?, memory: vec![] })
    }

    /// Record some columns of a line, counted from 1.
    pub fn line(&mut self, ppu: &Ppu, line: usize, columns: Range<usize>) {
        if ppu.changed || self.memory.is_empty() {
            self.memory.clear();
            let pair = |w: &[u16]| w[0] as u32 | (w[1] as u32) << 16;
            self.memory.extend(ppu.vram.chunks_exact(2).map(pair));
            self.memory.extend(ppu.cgram.chunks_exact(2).map(pair));
            self.lines.memory(&self.memory);
        }
        self.lines.part(line - 1, 2 * columns.start..2 * columns.end, &registers(ppu));
    }

    pub fn draw(&mut self, picture: &mut [u32]) {
        self.lines.draw(picture);
    }
}

/// In the order `ppu.wgsl` names them.
fn registers(p: &Ppu) -> [u32; RECORD] {
    let mut r = [0; RECORD];
    let words = [p.inidisp, p.obsel, p.bgmode, p.mosaic]
        .into_iter()
        .chain(p.bg_map)
        .chain(p.bg_tiles)
        .map(u32::from)
        .chain(p.hofs.into_iter().chain(p.vofs).map(u32::from))
        .chain([p.m7sel as u32])
        .chain(p.m7.into_iter().chain([p.m7x, p.m7y, p.m7hofs, p.m7vofs]).map(u32::from))
        .chain(p.window_select.into_iter().chain(p.window).map(u32::from))
        .chain([p.window_logic as u32])
        .chain([p.main_layers, p.sub_layers, p.main_windows, p.sub_windows, p.cgwsel, p.cgadsub].map(u32::from))
        .chain([p.fixed as u32, p.setini as u32, p.field as u32, p.tile_count as u32])
        .chain(p.tiles);
    let mut n = 0;
    for (to, from) in r.iter_mut().zip(words) {
        *to = from;
        n += 1;
    }
    debug_assert_eq!(n, r.len());
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ppu::{OVERSCAN, WIDTH};

    /// Random memory and registers, changing between lines, drawn by both.
    #[test]
    fn hardware_draws_the_same() {
        let mut software = Ppu::new(false);
        let mut hardware = Ppu::new(false);
        if let Err(e) = hardware.use_hardware() {
            assert!(lift_gpu::Rasterizer::adapter().is_none(), "the shader does not load: {e}");
            return;
        }
        let mut seed = 0x1234_5678u32;
        let mut random = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        let (mut a, mut b) = (vec![0; ROW * OVERSCAN], vec![0; ROW * OVERSCAN]);
        for picture in 0..64u32 {
            for p in [&mut software, &mut hardware] {
                p.changed = true;
                p.start();
            }
            for i in 0..0x8000 {
                // Sparse enough that the layers behind show through.
                let v = (random() & random()) as u16;
                (software.vram[i], hardware.vram[i]) = (v, v);
            }
            for i in 0..256 {
                let v = random() as u16 & 0x7fff;
                (software.cgram[i], hardware.cgram[i]) = (v, v);
            }
            for i in 0..544 {
                let v = random() as u8;
                (software.oam[i], hardware.oam[i]) = (v, v);
            }
            for line in 1..=OVERSCAN {
                let middle = random() as usize % WIDTH;
                for (p, to) in [(&mut software, &mut a), (&mut hardware, &mut b)] {
                    p.scanline(line, 0..middle, to);
                }
                if line == 1 || line % 16 == 0 {
                    for r in 0..=0x33u8 {
                        // Twice, for the registers that take two bytes.
                        for _ in 0..2 {
                            let mut v = random() as u8;
                            match r {
                                0x00 => v &= if random() % 8 == 0 { 0x8f } else { 0x0f },
                                0x05 => v = v & 0xf8 | (picture % 8) as u8,
                                0x04 | 0x18 | 0x19 | 0x22 => continue,
                                _ => {}
                            }
                            software.write(r, v);
                            hardware.write(r, v);
                        }
                    }
                }
                // Memory written in the middle of a picture.
                let (r, v) = ([0x04, 0x18, 0x19, 0x22][random() as usize % 4], random() as u8);
                software.write(r, v);
                hardware.write(r, v);
                software.scanline(line, middle..WIDTH, &mut a);
                hardware.scanline(line, middle..WIDTH, &mut b);
            }
            hardware.finish(&mut b);
            let wrong: Vec<usize> = (0..a.len()).filter(|&n| a[n] != b[n]).collect();
            assert!(
                wrong.is_empty(),
                "picture {picture}, mode {}: {} dots differ, first at {:?}",
                picture % 8,
                wrong.len(),
                wrong.first().map(|n| (n % ROW, n / ROW, a[*n], b[*n]))
            );
        }
    }
}
