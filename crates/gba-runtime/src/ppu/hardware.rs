//! Handing the picture processor to the graphics card.

use super::{Ppu, Regs};
use crate::WIDTH;
use lift_gpu::Lines;

/// Halfwords of I/O a picture depends on.
const REGISTERS: usize = 43;

pub struct Hardware {
    lines: Lines,
    /// Palette, video and sprite memory, as the shader reads them.
    memory: Vec<u32>,
}

impl Hardware {
    pub fn new() -> Result<Hardware, String> {
        Ok(Hardware { lines: Lines::new(include_str!("ppu.wgsl"), WIDTH)?, memory: vec![] })
    }

    pub fn line(&mut self, ppu: &Ppu, y: usize, regs: &Regs) {
        if ppu.changed || self.memory.is_empty() {
            self.memory.clear();
            for m in [&ppu.palette, &ppu.vram, &ppu.oam] {
                self.memory.extend(m.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().expect("four"))));
            }
            self.lines.memory(&self.memory);
        }
        let mut registers = [0; REGISTERS + 4];
        for (to, &from) in registers.iter_mut().zip(&regs[..REGISTERS]) {
            *to = from as u32;
        }
        for (to, &from) in registers[REGISTERS..].iter_mut().zip(ppu.affine.as_flattened()) {
            *to = from as u32;
        }
        self.lines.line(y, &registers);
    }

    pub fn draw(&mut self, picture: &mut [u32]) {
        self.lines.draw(picture);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::HEIGHT;

    /// Random memory and registers, changing between lines, drawn by both.
    #[test]
    fn hardware_draws_the_same() {
        let mut software = Ppu::new();
        let mut hardware = Ppu::new();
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
        let mut regs = [0u16; 0x200];
        for picture in 0..96u32 {
            // Sparse enough that the layers behind show through.
            for i in 0..0x400 {
                let v = random() as u8;
                (software.palette[i], hardware.palette[i]) = (v, v);
                let v = if random() % 4 == 0 { random() as u8 } else { v };
                (software.oam[i], hardware.oam[i]) = (v, v);
            }
            for i in 0..0x1_8000 {
                let v = (random() & random()) as u8;
                (software.vram[i], hardware.vram[i]) = (v, v);
            }
            for y in 0..HEIGHT {
                if y % 16 == 0 {
                    for r in regs.iter_mut().take(REGISTERS) {
                        *r = random() as u16;
                    }
                    // Every mode in turn, rarely blank; windows only sometimes.
                    regs[0] = regs[0] & !0x87 | (picture % 6) as u16;
                    if random() % 2 == 0 {
                        regs[0] &= 0x1fff;
                    }
                    if y % 64 == 0 && random() % 8 == 0 {
                        regs[0] |= 0x80;
                    }
                    // Half the pictures without mosaic, and with small steps,
                    // so that rotated layers stay in sight.
                    for n in [16, 19, 24, 27] {
                        regs[n] = 0x100 + (random() % 64) as u16;
                    }
                    for n in [17, 18, 25, 26] {
                        regs[n] = (random() % 64) as u16;
                    }
                    for n in [21, 23, 29, 31] {
                        regs[n] = if random() % 4 == 0 { 0x0fff } else { 0 };
                    }
                    software.latch_affine(&regs, None);
                    hardware.latch_affine(&regs, None);
                }
                // Memory written in the middle of a picture.
                let (at, v) = (random() as usize % 0x400, random() as u8);
                (software.palette[at], hardware.palette[at]) = (v, v);
                hardware.changed = true;
                software.render_line(y, &regs);
                hardware.render_line(y, &regs);
            }
            hardware.finish();
            let (a, b) = (&software.picture.0, &hardware.picture.0);
            let wrong: Vec<usize> = (0..a.len()).filter(|&n| a[n] != b[n]).collect();
            assert!(
                wrong.is_empty(),
                "picture {picture}, mode {}: {} dots differ, first at {:?}",
                picture % 6,
                wrong.len(),
                wrong.first().map(|n| (n % WIDTH, n / WIDTH, a[*n], b[*n]))
            );
        }
    }
}
