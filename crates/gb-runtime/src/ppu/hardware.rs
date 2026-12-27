//! Handing the picture processor to the graphics card.

use super::{Ppu, WIDTH};
use lift_gpu::Lines;

pub struct Hardware {
    lines: Lines,
    /// Video memory, sprites and palettes, as the shader reads them.
    memory: Vec<u32>,
}

impl Hardware {
    pub fn new() -> Result<Hardware, String> {
        Ok(Hardware { lines: Lines::new(include_str!("ppu.wgsl"), WIDTH)?, memory: vec![] })
    }

    /// Record the line being drawn; `window` if the window shows on it.
    pub fn line(&mut self, p: &Ppu, window: bool) {
        // Little enough to look through at every line.
        self.memory.clear();
        let four = |b: &[u8]| u32::from_le_bytes(b.try_into().expect("four"));
        for m in [&p.vram[..], &p.oam, p.palettes.as_flattened()] {
            self.memory.extend(m.chunks_exact(4).map(four));
        }
        self.lines.memory(&self.memory);
        let registers = [p.lcdc, p.scy, p.scx, p.bgp, p.obp[0], p.obp[1], p.wx, window as u8, p.window_line];
        let mut words = [0; 11];
        for (to, from) in words.iter_mut().zip(registers) {
            *to = from as u32;
        }
        words[9] = p.colour as u32;
        words[10] = p.by_position as u32;
        self.lines.line(p.ly as usize, &words);
    }

    pub fn draw(&mut self, pixels: &mut [u32]) {
        self.lines.draw(pixels);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ppu::HEIGHT;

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
        for picture in 0..96u32 {
            let colour = picture % 2 == 0;
            let by_position = !colour || picture % 3 == 0;
            let vram: Vec<u8> = (0..0x4000).map(|_| (random() & random()) as u8).collect();
            // Sprites mostly on the screen.
            let oam: Vec<u8> = (0..0xa0).map(|_| (random() % 176) as u8 ^ (random() as u8 & 0x80)).collect();
            for p in [&mut software, &mut hardware] {
                p.colour = colour;
                p.by_position = by_position;
                p.vram.copy_from_slice(&vram);
                p.oam.copy_from_slice(&oam);
                (p.window_line, p.window_reached) = (0, false);
            }
            for y in 0..HEIGHT {
                if y % 16 == 0 {
                    let r: [u8; 9] = std::array::from_fn(|_| random() as u8);
                    for p in [&mut software, &mut hardware] {
                        [p.lcdc, p.scy, p.scx, p.bgp] = [r[0], r[1], r[2], r[3]];
                        p.obp = [r[4], r[5]];
                        (p.wx, p.wy) = (r[6] % 180, y as u8 + r[7] % 24);
                    }
                }
                // Palettes written in the middle of a picture.
                let (which, at, v) = (random() as usize % 2, random() as usize % 64, random() as u8);
                for p in [&mut software, &mut hardware] {
                    p.palettes[which][at] = v;
                    p.ly = y as u8;
                    p.draw();
                }
            }
            hardware.complete();
            let (a, b) = (&software.pixels, &hardware.pixels);
            let wrong: Vec<usize> = (0..a.len()).filter(|&n| a[n] != b[n]).collect();
            assert!(
                wrong.is_empty(),
                "picture {picture}: {} dots differ, first at {:?}",
                wrong.len(),
                wrong.first().map(|n| (n % WIDTH, n / WIDTH, a[*n], b[*n]))
            );
        }
    }
}
