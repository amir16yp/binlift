//! The video decoder (MDEC), which turns run length coded frequency blocks
//! into the pixels of a movie, 16 by 16 at a time.

use std::collections::VecDeque;

/// The order coefficients come in: along the diagonals of a block.
const ZIGZAG: [u8; 64] = {
    let mut order = [0; 64];
    let (mut n, mut sum) = (0, 0);
    while sum < 15 {
        let mut k = 0;
        while k <= sum {
            // Every other diagonal runs upwards.
            let x = if sum % 2 == 0 { k } else { sum - k };
            let y = sum - x;
            if x < 8 && y < 8 {
                order[n] = (y * 8 + x) as u8;
                n += 1;
            }
            k += 1;
        }
        sum += 1;
    }
    order
};

#[derive(Clone, Copy, PartialEq)]
enum Receiving {
    Command,
    Data,
    Quantisation { colour: bool },
    Scale,
}

pub struct Mdec {
    receiving: Receiving,
    /// Words still to come for the command.
    expected: u32,
    words: Vec<u32>,
    /// Bits 25 to 28 of the decode command: output depth, sign and bit 15.
    format: u32,
    input: VecDeque<u16>,
    output: VecDeque<u8>,
    /// Quantisation tables for luminance and colour.
    tables: [[u8; 64]; 2],
    scale: [i16; 64],
}

impl Default for Mdec {
    fn default() -> Mdec {
        Mdec {
            receiving: Receiving::Command,
            expected: 0,
            words: vec![],
            format: 0,
            input: VecDeque::new(),
            output: VecDeque::new(),
            tables: [[0; 64]; 2],
            scale: [0; 64],
        }
    }
}

fn signed10(v: u16) -> i32 {
    ((v as i32) << 22) >> 22
}

impl Mdec {
    pub fn reset(&mut self) {
        let (tables, scale) = (self.tables, self.scale);
        *self = Mdec { tables, scale, ..Mdec::default() };
    }

    pub fn write(&mut self, v: u32) {
        if self.receiving == Receiving::Command {
            let (receiving, expected) = match v >> 29 {
                1 => (Receiving::Data, v & 0xffff),
                2 => (Receiving::Quantisation { colour: v & 1 != 0 }, if v & 1 != 0 { 32 } else { 16 }),
                3 => (Receiving::Scale, 32),
                _ => return,
            };
            self.format = v >> 25 & 0xf;
            if receiving == Receiving::Data {
                self.input.clear();
                self.output.clear();
            }
            self.words.clear();
            (self.receiving, self.expected) = (receiving, expected);
            if expected == 0 {
                self.receiving = Receiving::Command;
            }
            return;
        }
        self.expected -= 1;
        if self.receiving == Receiving::Data {
            self.input.extend([v as u16, (v >> 16) as u16]);
        } else {
            self.words.push(v);
        }
        if self.expected > 0 {
            return;
        }
        let bytes: Vec<u8> = self.words.iter().flat_map(|w| w.to_le_bytes()).collect();
        match self.receiving {
            Receiving::Quantisation { colour } => {
                for (table, from) in self.tables.iter_mut().zip(bytes.chunks_exact(64)).take(1 + colour as usize) {
                    table.copy_from_slice(from);
                }
            }
            Receiving::Scale => {
                for (s, b) in self.scale.iter_mut().zip(bytes.chunks_exact(2)) {
                    *s = i16::from_le_bytes([b[0], b[1]]);
                }
            }
            _ => {}
        }
        self.receiving = Receiving::Command;
    }

    /// The next word of pixels, decoding as far as needed.
    pub fn read(&mut self) -> u32 {
        if self.output.len() < 4 {
            self.decode_macroblock();
        }
        u32::from_le_bytes(std::array::from_fn(|_| self.output.pop_front().unwrap_or(0)))
    }

    /// Whether `words` of pixels can be had from what has arrived.
    pub fn has(&mut self, words: usize) -> bool {
        while self.output.len() < 4 * words && self.decode_macroblock() {}
        !self.output.is_empty()
    }

    pub fn status(&mut self) -> u32 {
        self.skip_padding();
        let busy = self.expected > 0 || !self.input.is_empty();
        let empty = self.output.is_empty() && self.input.is_empty();
        (empty as u32) << 31
            | (busy as u32) << 29
            | ((self.expected > 0) as u32) << 28
            | ((!empty) as u32) << 27
            | self.format << 23
            | (self.expected.wrapping_sub(1) & 0xffff)
    }

    fn skip_padding(&mut self) {
        while self.input.front() == Some(&0xfe00) {
            self.input.pop_front();
        }
    }

    /// One block of coefficients, transformed. `None` without enough input.
    fn block(&mut self, table: usize) -> Option<[i32; 64]> {
        self.skip_padding();
        let first = self.input.pop_front()?;
        let q = (first >> 10) as i32;
        let table = self.tables[table];
        let mut block = [0; 64];
        let mut k = 0;
        let mut value = signed10(first) * table[0] as i32;
        loop {
            if q == 0 {
                value = signed10(if k == 0 { first } else { value as u16 }) * 2;
            }
            // Without quantisation the coefficients are in plain order.
            let at = if q == 0 { k } else { ZIGZAG[k] as usize };
            block[at] = value.clamp(-0x400, 0x3ff);
            let next = self.input.pop_front()?;
            k += (next >> 10) as usize + 1;
            if k > 63 {
                break;
            }
            value = if q == 0 { next as i32 } else { (signed10(next) * table[k] as i32 * q + 4) / 8 };
        }
        for _ in 0..2 {
            let from = block;
            for x in 0..8 {
                for y in 0..8 {
                    let sum: i32 = (0..8).map(|z| from[y + z * 8] * (self.scale[x + z * 8] as i32 / 8)).sum();
                    block[x + y * 8] = (sum + 0xfff) / 0x2000;
                }
            }
        }
        Some(block)
    }

    fn decode_macroblock(&mut self) -> bool {
        let depth = self.format >> 2;
        let flip = if self.format & 2 != 0 { 0 } else { 0x80 };
        let byte = |v: i32| (v.clamp(-128, 127) as u8) ^ flip;
        // 4 and 8 bits are grey, from a single block.
        if depth < 2 {
            let Some(y) = self.block(0) else { return false };
            if depth == 1 {
                self.output.extend(y.iter().map(|&v| byte(v)));
            } else {
                self.output.extend(y.chunks_exact(2).map(|p| byte(p[0]) >> 4 | byte(p[1]) & 0xf0));
            }
            return true;
        }
        let (Some(cr), Some(cb)) = (self.block(1), self.block(1)) else { return false };
        let mut luminance = [[0; 64]; 4];
        for l in &mut luminance {
            let Some(b) = self.block(0) else { return false };
            *l = b;
        }
        for py in 0..16 {
            for px in 0..16 {
                let y = luminance[py / 8 * 2 + px / 8][py % 8 * 8 + px % 8];
                let (r, b) = (cr[py / 2 * 8 + px / 2], cb[py / 2 * 8 + px / 2]);
                // In 1/1024.
                let red = byte(y + (1436 * r >> 10));
                let green = byte(y - (352 * b + 731 * r >> 10));
                let blue = byte(y + (1815 * b >> 10));
                if depth == 2 {
                    self.output.extend([red, green, blue]);
                } else {
                    let five = |c: u8| ((c as u16 + 4) >> 3).min(31);
                    let mask = (self.format as u16 & 1) << 15;
                    let pixel = five(red) | five(green) << 5 | five(blue) << 10 | mask;
                    self.output.extend(pixel.to_le_bytes());
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zigzag_order() {
        assert_eq!(&ZIGZAG[..8], &[0, 1, 8, 16, 9, 2, 3, 10]);
        assert_eq!(ZIGZAG[63], 63);
    }

    #[test]
    fn a_flat_block_is_one_grey() {
        let mut m = Mdec::default();
        // The first row of the transform, which alone matters for a flat block.
        for z in 0..8 {
            m.scale[z] = 0x5a82;
        }
        m.tables[0] = [2; 64];
        // Decode one word into 8 bit grey: a coefficient of 200, then the end.
        m.write(1 << 29 | 1 << 27 | 1);
        m.write(0xfe00 << 16 | 1 << 10 | 100);
        let pixels: Vec<u8> = (0..16).flat_map(|_| m.read().to_le_bytes()).collect();
        assert!(pixels.iter().all(|&p| p == pixels[0]), "{pixels:?}");
        assert_eq!(pixels[0], 128 + 25);
        assert_eq!(m.status() & 1 << 31, 1 << 31, "all used up");
    }
}
