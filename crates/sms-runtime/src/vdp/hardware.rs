//! Handing the video display processor to the graphics card.

use super::{Vdp, WIDTH};
use lift_gpu::Lines;

pub struct Hardware {
    lines: Lines,
    /// Video and colour memory, as the shader reads them.
    memory: Vec<u32>,
}

impl Hardware {
    pub fn new() -> Result<Hardware, String> {
        Ok(Hardware { lines: Lines::new(include_str!("vdp.wgsl"), WIDTH)?, memory: vec![] })
    }

    pub fn line(&mut self, vdp: &Vdp, y: usize) {
        // Little enough to look through at every line.
        self.memory.clear();
        let four = |b: &[u8]| u32::from_le_bytes(b.try_into().expect("four"));
        self.memory.extend(vdp.vram.chunks_exact(4).map(four));
        self.memory.extend(vdp.cram.chunks_exact(4).map(four));
        self.lines.memory(&self.memory);
        let mut registers = [0; 17];
        for (to, &from) in registers.iter_mut().zip(&vdp.registers) {
            *to = from as u32;
        }
        registers[16] = vdp.scroll as u32;
        self.lines.line(y, &registers);
    }

    pub fn draw(&mut self, pixels: &mut [u32]) {
        self.lines.draw(pixels);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vdp::HEIGHT;

    /// Random memory and registers, changing between lines, drawn by both.
    #[test]
    fn hardware_draws_the_same() {
        let (mut software, mut hardware) = (Vdp::new(), Vdp::new());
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
        for picture in 0..64u32 {
            for i in 0..0x4000 {
                // Sparse enough that the background shows through sprites.
                let v = (random() & random()) as u8;
                (software.vram[i], hardware.vram[i]) = (v, v);
            }
            for y in 0..HEIGHT {
                if y % 16 == 0 {
                    for r in 0..16 {
                        software.registers[r] = random() as u8;
                    }
                    software.registers[1] |= if random() % 8 == 0 { 0 } else { 0x40 };
                    hardware.registers = software.registers;
                    software.scroll = random() as u8;
                    hardware.scroll = software.scroll;
                }
                // Memory written in the middle of a picture.
                let (at, v) = (random() as usize % 32, random() as u8);
                (software.cram[at], hardware.cram[at]) = (v, v);
                software.render(y);
                hardware.render(y);
                assert_eq!(software.status, hardware.status);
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
