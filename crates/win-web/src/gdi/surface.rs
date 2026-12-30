//! Pixels in the program's memory, in the formats of bitmaps.

use crate::core::*;

#[derive(Clone)]
pub struct Surface {
    /// The first byte of the top row, and how far the next row is.
    pub top: u32,
    pub stride: i32,
    pub width: i32,
    pub height: i32,
    pub bpp: u32,
    /// Of 16 and 32 bits: where red, green and blue are.
    pub masks: [u32; 3],
    /// Of 8 bits and fewer, as `0x00RRGGBB`.
    pub colors: Vec<u32>,
}

/// The bytes of a row, which end on four.
pub fn row_bytes(width: i32, bpp: u32) -> i32 {
    ((width as i64 * bpp as i64 + 31) / 32 * 4) as i32
}

/// The colors a bitmap without any of its own has.
pub fn default_colors(bpp: u32) -> Vec<u32> {
    match bpp {
        1 => vec![0, 0xff_ffff],
        4 => vec![
            0, 0x80_0000, 0x00_8000, 0x80_8000, 0x00_0080, 0x80_0080, 0x00_8080, 0xc0_c0c0, 0x80_8080, 0xff_0000, 0x00_ff00,
            0xff_ff00, 0x00_00ff, 0xff_00ff, 0x00_ffff, 0xff_ffff,
        ],
        8 => (0..256u32)
            .map(|i| (i >> 5) * 255 / 7 << 16 | (i >> 2 & 7) * 255 / 7 << 8 | (i & 3) * 85)
            .collect(),
        _ => Vec::new(),
    }
}

fn channel(v: u32, mask: u32) -> u32 {
    if mask == 0 {
        return 0;
    }
    let max = mask >> mask.trailing_zeros();
    ((v & mask) >> mask.trailing_zeros()) * 255 / max
}

fn place(v: u32, mask: u32) -> u32 {
    if mask == 0 {
        return 0;
    }
    let max = mask >> mask.trailing_zeros();
    ((v * max + 127) / 255) << mask.trailing_zeros()
}

pub fn distance(a: u32, b: u32) -> u32 {
    [0, 8, 16].iter().map(|s| (a >> s & 255).abs_diff(b >> s & 255).pow(2)).sum()
}

impl Surface {
    fn row(&self, y: i32) -> u32 {
        self.top.wrapping_add((y as i64 * self.stride as i64) as u32)
    }

    pub fn inside(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.width && y < self.height
    }

    /// The pixel as it is in memory: an index, or the bits of a color.
    pub fn raw(&self, x: i32, y: i32) -> u32 {
        let row = self.row(y);
        let x = x as u32;
        match self.bpp {
            1 => (read::<u8>(row + x / 8) >> (7 - x % 8) & 1) as u32,
            4 => (read::<u8>(row + x / 2) >> (4 - 4 * (x % 2)) & 15) as u32,
            8 => read::<u8>(row + x) as u32,
            16 => read::<u16>(row + 2 * x) as u32,
            24 => {
                let p = bytes(row + 3 * x, 3);
                p[0] as u32 | (p[1] as u32) << 8 | (p[2] as u32) << 16
            }
            _ => read::<u32>(row + 4 * x),
        }
    }

    pub fn set_raw(&self, x: i32, y: i32, v: u32) {
        let row = self.row(y);
        let x = x as u32;
        match self.bpp {
            1 => {
                let (at, bit) = (row + x / 8, 7 - x % 8);
                write(at, read::<u8>(at) & !(1 << bit) | ((v as u8 & 1) << bit));
            }
            4 => {
                let (at, shift) = (row + x / 2, 4 - 4 * (x % 2));
                write(at, read::<u8>(at) & !(15 << shift) | ((v as u8 & 15) << shift));
            }
            8 => write(row + x, v as u8),
            16 => write(row + 2 * x, v as u16),
            24 => bytes(row + 3 * x, 3).copy_from_slice(&v.to_le_bytes()[..3]),
            _ => write(row + 4 * x, v),
        }
    }

    /// What color a pixel's bits are, as `0x00RRGGBB`.
    pub fn color(&self, raw: u32) -> u32 {
        match self.bpp {
            1 | 4 | 8 => self.colors.get(raw as usize).copied().unwrap_or(0),
            24 => raw,
            _ if self.masks == [0xff_0000, 0xff00, 0xff] => raw & 0xff_ffff,
            _ => channel(raw, self.masks[0]) << 16 | channel(raw, self.masks[1]) << 8 | channel(raw, self.masks[2]),
        }
    }

    /// The bits for a color, the nearest there is.
    pub fn bits(&self, color: u32) -> u32 {
        let color = color & 0xff_ffff;
        match self.bpp {
            1 | 4 | 8 => (0..self.colors.len()).min_by_key(|&i| distance(self.colors[i], color)).unwrap_or(0) as u32,
            24 => color,
            _ if self.masks == [0xff_0000, 0xff00, 0xff] => color,
            _ => place(color >> 16, self.masks[0]) | place(color >> 8 & 255, self.masks[1]) | place(color & 255, self.masks[2]),
        }
    }

    pub fn get(&self, x: i32, y: i32) -> u32 {
        self.color(self.raw(x, y))
    }

    pub fn set(&self, x: i32, y: i32, color: u32) {
        self.set_raw(x, y, self.bits(color));
    }
}
