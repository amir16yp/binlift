//! Reverberation: each core filters what is sent to its effects through delay
//! lines in a part of the chip's memory, at half the output's rate, one side
//! each sample.

use super::{Spu2, RAM};

// The registers that hold places in the work area, in their order.
const APF1_SIZE: usize = 0;
const APF2_SIZE: usize = 1;
const SAME_DST: usize = 2;
const COMB1: usize = 4;
const COMB2: usize = 6;
const SAME_SRC: usize = 8;
const DIFF_DST: usize = 10;
const COMB3: usize = 12;
const COMB4: usize = 14;
const DIFF_SRC: usize = 16;
const APF1_DST: usize = 18;
const APF2_DST: usize = 20;

// The volumes.
const IIR: usize = 0;
const COMB: usize = 1;
const WALL: usize = 5;
const APF1: usize = 6;
const APF2: usize = 7;
const IN: usize = 8;

fn multiply(a: i32, b: i16) -> i32 {
    (a * i32::from(b)) >> 15
}

fn clamp(v: i32) -> i32 {
    v.clamp(-0x8000, 0x7fff)
}

impl Spu2 {
    /// One sample of one side: `input` is what is sent to the effects.
    pub(super) fn reverberate(&mut self, core: usize, input: [i32; 2]) -> [i32; 2] {
        let side = (self.ticks & 1) as usize;
        let c = &self.cores[core];
        let (registers, volume) = (c.reverb, c.coefficients);
        let start = (c.effect_start / 2) & 0xf_ffff;
        let end = (c.effect_end / 2) | 0xffff;
        if start >= end || end >= RAM as u32 / 2 {
            return [0; 2];
        }
        let enabled = c.attribute & 0x80 != 0;
        let size = end - start + 1;
        let position = (self.ticks >> 1) % size;
        // The byte of a place in the area, which turns around in it.
        let place = |offset: u32| 2 * (start + (position + offset % size) % size) as usize;
        let back = |offset: u32, by: u32| place((offset % size + size - by % size) % size);
        let get = |ram: &[u8], at: usize| i32::from(i16::from_le_bytes([ram[at], ram[at + 1]]));

        let ram = &self.ram;
        let at = |register: usize| place(registers[register + side]);
        let input = multiply(input[side], volume[IN + side]);
        let reflect = |source: usize, target: usize| {
            let previous = get(ram, back(registers[target + side], 1));
            let new = input + multiply(get(ram, at(source)), volume[WALL]) - previous;
            clamp(multiply(new, volume[IIR]) + previous)
        };
        let same = reflect(SAME_SRC, SAME_DST);
        // The other reflection comes from the other side.
        let diff = reflect(DIFF_SRC, DIFF_DST);
        let mut out = clamp(
            [COMB1, COMB2, COMB3, COMB4]
                .iter()
                .enumerate()
                .map(|(n, &comb)| multiply(get(ram, at(comb)), volume[COMB + n]))
                .sum(),
        );
        let mut all_pass = |target: usize, size_of: usize, v: i16| {
            let delayed = get(ram, back(registers[target + side], registers[size_of]));
            let kept = clamp(out - multiply(delayed, v));
            out = clamp(delayed + multiply(kept, v));
            kept
        };
        let first = all_pass(APF1_DST, APF1_SIZE, volume[APF1]);
        let second = all_pass(APF2_DST, APF2_SIZE, volume[APF2]);
        if enabled {
            let writes = [(at(SAME_DST), same), (at(DIFF_DST), diff), (at(APF1_DST), first), (at(APF2_DST), second)];
            for (at, v) in writes {
                self.ram[at..at + 2].copy_from_slice(&(v as i16).to_le_bytes());
                self.touch(at as u32, 2);
            }
        }
        // Each side holds its value for the other's sample.
        self.cores[core].reverberated[side] = out;
        self.cores[core].reverberated
    }
}
