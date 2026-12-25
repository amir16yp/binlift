//! The 2600's television interface, one colour clock at a time.
//!
//! There is no frame buffer in the hardware: the program changes registers
//! while the line is drawn. Known approximations: a motion strobe in the middle
//! of the visible line does nothing, and paddles are not connected.

use crate::palette::rgb;

pub const LINE: u64 = 228;
const BLANK: u64 = 68;
/// A program that stops synchronising still gets a picture after this.
const MAX_LINES: usize = 320;

/// Objects: two players, two missiles, the ball.
const P0: usize = 0;
const P1: usize = 1;
const M0: usize = 2;
const BL: usize = 4;

/// Distances of the copies for each number-size code, and the pixel width.
const COPIES: [(&[u32], u32); 8] = [
    (&[0], 1),
    (&[0, 16], 1),
    (&[0, 32], 1),
    (&[0, 16, 32], 1),
    (&[0, 64], 1),
    (&[0], 2),
    (&[0, 32, 64], 1),
    (&[0], 4),
];

pub struct Tia {
    /// Colour clocks completed.
    pub clock: u64,
    line: usize,
    pub lines_in_frame: usize,
    pixels: Vec<u8>,
    pub frame_done: bool,
    vsync: bool,
    vblank: u8,
    nusiz: [u8; 2],
    colour: [u8; 4],
    ctrlpf: u8,
    reflect: [bool; 2],
    /// 20 bits, leftmost first.
    playfield: u32,
    pf: [u8; 3],
    /// Current and previous graphics; delayed objects show the latter.
    graphics: [[u8; 2]; 2],
    enabled: [bool; 2],
    ball: [bool; 2],
    delay: [bool; 3],
    locked: [bool; 2],
    position: [u32; 5],
    motion: [i32; 5],
    /// Visible pixels since the position was set. The first copy only appears
    /// once the object's counter has gone around.
    age: [u32; 5],
    comb: bool,
    collisions: u16,
}

impl Tia {
    pub fn new() -> Tia {
        Tia {
            clock: 0,
            line: 0,
            lines_in_frame: 0,
            pixels: vec![0; 160 * MAX_LINES],
            frame_done: false,
            vsync: false,
            vblank: 0,
            nusiz: [0; 2],
            colour: [0; 4],
            ctrlpf: 0,
            reflect: [false; 2],
            playfield: 0,
            pf: [0; 3],
            graphics: [[0; 2]; 2],
            enabled: [false; 2],
            ball: [false; 2],
            delay: [false; 3],
            locked: [false; 2],
            position: [0; 5],
            motion: [0; 5],
            age: [1000; 5],
            comb: false,
            collisions: 0,
        }
    }

    /// Clocks until a picture is forced.
    pub fn until_timeout(&self) -> u64 {
        (MAX_LINES - self.line) as u64 * LINE - self.clock % LINE
    }

    /// The picture, with pixels doubled in width.
    pub fn picture(&self, first: usize, height: usize) -> Vec<u32> {
        let rows = self.pixels[first * 160..][..height * 160].iter();
        rows.flat_map(|&c| [rgb(c); 2]).collect()
    }

    pub fn sync(&mut self, clock: u64) {
        while self.clock < clock {
            self.step();
        }
    }

    /// Whether the object covers a pixel.
    fn covers(&self, object: usize, x: u32) -> bool {
        let offset = (x + 160 - self.position[object]) % 160;
        if object == BL {
            let width = 1 << (self.ctrlpf >> 4 & 3);
            return self.ball[self.delay[2] as usize] && offset < width;
        }
        let n = object & 1;
        let (copies, scale) = COPIES[(self.nusiz[n] & 7) as usize];
        let shown = |c: &&u32| **c != 0 || self.age[object] >= 155;
        if object >= M0 {
            let width = 1 << (self.nusiz[n] >> 4 & 3);
            return self.enabled[n]
                && !self.locked[n]
                && copies.iter().filter(shown).any(|c| offset.wrapping_sub(*c) < width);
        }
        let bits = self.graphics[n][self.delay[n] as usize];
        if bits == 0 {
            return false;
        }
        // Wide players start one pixel later.
        let start = (scale > 1) as u32;
        copies.iter().filter(shown).any(|c| {
            let at = offset.wrapping_sub(c + start) / scale;
            at < 8 && bits >> (if self.reflect[n] { at } else { 7 - at }) & 1 != 0
        })
    }

    fn pixel(&mut self, x: u32) -> u8 {
        let column = x / 4;
        let bit = match column {
            0..=19 => column,
            _ if self.ctrlpf & 1 != 0 => 39 - column,
            _ => column - 20,
        };
        let pf = self.playfield >> (19 - bit) & 1 != 0;
        let [p0, p1, m0, m1, bl] = std::array::from_fn(|o| self.covers(o, x));
        for a in &mut self.age {
            *a += 1;
        }

        let pairs = [
            (m0, p1),
            (m0, p0),
            (m1, p0),
            (m1, p1),
            (p0, pf),
            (p0, bl),
            (p1, pf),
            (p1, bl),
            (m0, pf),
            (m0, bl),
            (m1, pf),
            (m1, bl),
            (bl, pf),
            (false, false),
            (p0, p1),
            (m0, m1),
        ];
        // In each pair of bits, the first is the higher one.
        for (n, (a, b)) in pairs.into_iter().enumerate() {
            self.collisions |= ((a && b) as u16) << (n ^ 1);
        }

        let score = self.ctrlpf & 6 == 2;
        let field =
            if pf && score { Some(self.colour[(x >= 80) as usize]) } else { (pf || bl).then_some(self.colour[2]) };
        let object = if p0 || m0 { Some(self.colour[0]) } else { (p1 || m1).then_some(self.colour[1]) };
        let front = if self.ctrlpf & 4 != 0 { field.or(object) } else { object.or(field) };
        front.unwrap_or(self.colour[3])
    }

    fn step(&mut self) {
        let h = self.clock % LINE;
        if h >= BLANK {
            let x = (h - BLANK) as u32;
            let c = self.pixel(x);
            let dark = self.vblank & 2 != 0 || self.vsync || self.comb && x < 8;
            if self.line < MAX_LINES {
                self.pixels[self.line * 160 + x as usize] = if dark { 0 } else { c };
            }
        }
        self.clock += 1;
        if h == LINE - 1 {
            self.comb = false;
            self.line += 1;
            if self.line == MAX_LINES {
                self.end_frame();
            }
        }
    }

    fn end_frame(&mut self) {
        self.lines_in_frame = self.line;
        self.line = 0;
        self.frame_done = true;
    }

    /// `address` is 0-15.
    pub fn read(&self, address: u16) -> u8 {
        if address < 8 {
            ((self.collisions >> (address * 2) & 3) as u8) << 6
        } else {
            0
        }
    }

    /// Clocks between a write and its effect.
    fn delay(address: u16, clock: u64) -> u64 {
        match address {
            0x0d..=0x0f => [4, 5, 2, 3][(clock / 3 & 3) as usize],
            0x0b | 0x0c | 0x1b..=0x1f => 1,
            _ => 0,
        }
    }

    fn reposition(&mut self, object: usize) {
        let h = self.clock % LINE;
        let player = object < M0;
        self.position[object] =
            if h < BLANK { 2 + player as u32 } else { ((h - BLANK) as u32 + 4 + player as u32) % 160 };
        self.age[object] = 0;
    }

    pub fn write(&mut self, address: u16, v: u8, clock: u64) {
        self.sync(clock + Self::delay(address, clock));
        let nibble = (v as i8 >> 4) as i32;
        match address {
            0x00 => {
                let on = v & 2 != 0;
                if on && !self.vsync && self.line > 0 {
                    self.end_frame();
                }
                self.vsync = on;
            }
            0x01 => self.vblank = v,
            0x04 | 0x05 => self.nusiz[(address - 4) as usize] = v,
            0x06..=0x09 => self.colour[(address - 6) as usize] = v & 0xfe,
            0x0a => self.ctrlpf = v,
            0x0b | 0x0c => self.reflect[(address - 0x0b) as usize] = v & 8 != 0,
            0x0d..=0x0f => {
                self.pf[(address - 0x0d) as usize] = v;
                let [a, b, c] = self.pf;
                self.playfield = ((a.reverse_bits() & 15) as u32) << 16 | (b as u32) << 8 | c.reverse_bits() as u32;
            }
            0x10..=0x14 => self.reposition((address - 0x10) as usize),
            0x1b => {
                self.graphics[P0][0] = v;
                self.graphics[P1][1] = self.graphics[P1][0];
            }
            0x1c => {
                self.graphics[P1][0] = v;
                self.graphics[P0][1] = self.graphics[P0][0];
                self.ball[1] = self.ball[0];
            }
            0x1d | 0x1e => self.enabled[(address - 0x1d) as usize] = v & 2 != 0,
            0x1f => self.ball[0] = v & 2 != 0,
            0x20..=0x24 => self.motion[(address - 0x20) as usize] = nibble,
            0x25..=0x27 => self.delay[(address - 0x25) as usize] = v & 1 != 0,
            0x28 | 0x29 => {
                let n = (address - 0x28) as usize;
                let on = v & 2 != 0;
                if self.locked[n] && !on {
                    let centre = [3, 6, 10][match COPIES[(self.nusiz[n] & 7) as usize].1 {
                        1 => 0,
                        2 => 1,
                        _ => 2,
                    }];
                    self.position[M0 + n] = (self.position[n] + centre) % 160;
                }
                self.locked[n] = on;
            }
            0x2a => {
                // Objects receive extra clocks while the line is blank, eight
                // more than needed. Extending the blank by eight compensates,
                // unless the strobe comes too late to do so.
                let h = self.clock % LINE;
                let extra = match h {
                    0..=63 => {
                        self.comb = true;
                        0
                    }
                    216.. => 8,
                    _ => return,
                };
                for (p, m) in self.position.iter_mut().zip(self.motion) {
                    *p = (*p as i32 - m - extra).rem_euclid(160) as u32;
                }
            }
            0x2b => self.motion = [0; 5],
            0x2c => self.collisions = 0,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draw one line after some writes at colour clock 0, and return it.
    fn line(writes: &[(u16, u8)]) -> Vec<u8> {
        let mut t = Tia::new();
        for &(a, v) in writes {
            t.write(a, v, 0);
        }
        t.sync(2 * LINE);
        t.pixels[160..320].to_vec()
    }
    fn lit(row: &[u8], colour: u8) -> Vec<usize> {
        (0..160).filter(|&x| row[x] == colour).collect()
    }

    #[test]
    fn playfield() {
        let row = line(&[(8, 0x1e), (0x0d, 0x10), (0x0e, 0x01), (0x0f, 0x80)]);
        let want: Vec<usize> = [0, 44, 76, 80, 124, 156].iter().flat_map(|&x| x..x + 4).collect();
        assert_eq!(lit(&row, 0x1e), want, "repeated");
        let row = line(&[(8, 0x1e), (0x0d, 0x10), (0x0a, 1)]);
        assert_eq!(lit(&row, 0x1e), [0, 1, 2, 3, 156, 157, 158, 159], "reflected");
    }

    #[test]
    fn players() {
        let p = &[(6, 0x40), (0x1b, 0x81), (0x10, 0)];
        assert_eq!(lit(&line(p), 0x40), [3, 10]);
        let with = |more: &[(u16, u8)]| lit(&line(&[p as &[_], more].concat()), 0x40);
        assert_eq!(with(&[(4, 1)]), [3, 10, 19, 26], "two copies");
        assert_eq!(with(&[(4, 5)]), [4, 5, 18, 19], "double width");
        assert_eq!(with(&[(0x20, 0x20), (0x2a, 0)]), [1, 8], "moved left");
        assert_eq!(with(&[(0x20, 0xf0), (0x2a, 0)]), [4, 11], "moved right");
        assert_eq!(with(&[(0x25, 1)]), [] as [usize; 0], "delayed until player 1 changes");
        assert_eq!(with(&[(0x25, 1), (0x1c, 0)]), [3, 10]);
    }

    #[test]
    fn collisions() {
        let mut t = Tia::new();
        for (a, v) in [(0x1b, 0xff), (0x1d, 2), (0x0d, 0xf0)] {
            t.write(a, v, 0);
        }
        t.sync(LINE);
        // Everything is at position 0: M0-P0, P0-PF and M0-PF.
        assert_eq!([0, 1, 2, 3, 4, 7].map(|a| t.read(a)), [0x40, 0, 0x80, 0, 0x80, 0]);
        t.write(0x2c, 0, LINE);
        assert_eq!(t.read(0), 0);
    }
}
