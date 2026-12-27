//! Handing the video display processor to the graphics card.

use super::{Vdp, WIDTH};
use lift_gpu::Lines;

pub struct Hardware {
    lines: Lines,
    /// Video, colour and scroll memory, as the shader reads them.
    memory: Vec<u32>,
}

impl Hardware {
    pub fn new() -> Result<Hardware, String> {
        Ok(Hardware { lines: Lines::new(include_str!("vdp.wgsl"), WIDTH)?, memory: vec![] })
    }

    pub fn line(&mut self, vdp: &Vdp, line: usize, shown: bool) {
        if vdp.changed || self.memory.is_empty() {
            self.memory.clear();
            self.memory.extend(vdp.vram.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().expect("four"))));
            let pair = |w: &[u16]| w[0] as u32 | (w[1] as u32) << 16;
            self.memory.extend(vdp.cram.chunks_exact(2).map(pair));
            self.memory.extend(vdp.vsram.chunks_exact(2).map(pair));
            self.lines.memory(&self.memory);
        }
        let mut registers = [0; 25];
        for (to, &from) in registers.iter_mut().zip(&vdp.regs) {
            *to = from as u32;
        }
        registers[24] = shown as u32;
        self.lines.line(line, &registers);
    }

    pub fn draw(&mut self, pixels: &mut [u32]) {
        self.lines.draw(pixels);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Random memory and registers, changing between lines, drawn by both.
    #[test]
    fn hardware_draws_the_same() {
        let mut software = Vdp::new(false);
        let mut hardware = Vdp::new(false);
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
            for i in 0..0x1_0000 {
                // Sparse enough that the layers behind show through.
                let v = (random() & random()) as u8;
                (software.vram[i], hardware.vram[i]) = (v, v);
            }
            for i in 0..64 {
                let v = random() as u16;
                (software.cram[i], hardware.cram[i]) = (v, v);
            }
            for i in 0..40 {
                let v = random() as u16 & 0x7ff;
                (software.vsram[i], hardware.vsram[i]) = (v, v);
            }
            for line in 0..software.height {
                if line % 16 == 0 {
                    for r in 0..24 {
                        software.regs[r] = random() as u8;
                    }
                    software.regs[1] |= if random() % 8 == 0 { 0 } else { 0x40 };
                    // A sprite table of links that lead somewhere.
                    let table = (software.regs[5] as usize & 0x7e) << 9;
                    for n in 0..80 {
                        let at = (table + n * 8) & 0xffff;
                        // Mostly near the lines being drawn.
                        let y = 128 + line + random() as usize % 32;
                        let y = y.saturating_sub(16) as u16;
                        for v in [&mut software, &mut hardware] {
                            v.vram[at..at + 2].copy_from_slice(&y.to_be_bytes());
                            v.vram[at + 3] = n as u8 + 1;
                        }
                    }
                    hardware.regs = software.regs;
                }
                // Memory written in the middle of a picture.
                let (at, v) = (random() as usize % 64, random() as u16);
                (software.cram[at], hardware.cram[at]) = (v, v);
                hardware.changed = true;
                software.draw(line);
                hardware.draw(line);
                assert_eq!((software.collision, software.overflow), (hardware.collision, hardware.overflow));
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
