//! Suzy: sprites, arithmetic, and the cartridge port.
//!
//! Known approximations: arithmetic is instantaneous, sprites are drawn at once
//! and then take a time estimated from the memory they touched, and "super
//! clipping" (which only saves time) is ignored.

use crate::memory::Memory;
use lift_lynx::{Boot, Cartridge};

pub const WIDTH: i32 = 160;
pub const HEIGHT: i32 = 102;

/// The first 48 bytes are 16-bit registers, by half their address.
mod reg {
    pub const TILTACUM: usize = 1;
    pub const HOFF: usize = 2;
    pub const VOFF: usize = 3;
    pub const VIDBAS: usize = 4;
    pub const COLLBAS: usize = 5;
    pub const SCBNEXT: usize = 8;
    pub const SPRDLINE: usize = 9;
    pub const HPOSSTRT: usize = 10;
    pub const VPOSSTRT: usize = 11;
    pub const SPRHSIZ: usize = 12;
    pub const SPRVSIZ: usize = 13;
    pub const STRETCH: usize = 14;
    pub const TILT: usize = 15;
    pub const SPRDOFF: usize = 16;
    pub const COLLOFF: usize = 18;
    pub const VSIZACUM: usize = 19;
    pub const HSIZOFF: usize = 20;
    pub const VSIZOFF: usize = 21;
    pub const SCBADR: usize = 22;
    pub const COUNT: usize = 24;
}
use reg::*;

/// Reads the bits of one line of sprite data.
struct Line {
    at: u16,
    shift: u32,
    bits: u32,
    left: i32,
    repeat: u32,
    kind: Kind,
    pixel: u8,
    depth: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// All pixels are stored one by one.
    Plain,
    Literal,
    Packed,
}

struct Cart {
    banks: [(Vec<u8>, usize); 2],
    page: u8,
    position: usize,
    strobe: bool,
}

impl Cart {
    fn read(&mut self, bank: usize) -> u8 {
        let (bytes, size) = &self.banks[bank];
        let at = self.page as usize * size + (self.position & size.saturating_sub(1));
        let v = bytes.get(at).copied().unwrap_or(0xff);
        if !self.strobe {
            self.position = (self.position + 1) & 0x7ff;
        }
        v
    }
}

pub struct Suzy {
    regs: [u16; COUNT],
    /// $FC52 to $FC6F, by the last digits of the address.
    math: [u8; 0x70],
    negative: [bool; 2],
    math_error: bool,
    /// Pen numbers of the current sprite.
    pens: [u8; 16],
    control: u8,
    everon: bool,
    pub go: bool,
    pub buttons: u8,
    pub pause: bool,
    cart: Cart,
    /// Ticks used by the sprites drawn now.
    time: u32,
    /// The highest number this sprite has hit, and whether it was visible.
    collision: u8,
    visible: bool,
}

impl Suzy {
    pub fn new(cart: Cartridge, boot: &Boot) -> Suzy {
        let banks = match cart {
            Cartridge::Rom { banks, .. } => banks,
            Cartridge::Program { .. } => Default::default(),
        };
        let mut regs = [0; COUNT];
        (regs[HSIZOFF], regs[VSIZOFF]) = (0x7f, 0x7f);
        Suzy {
            regs,
            math: [0; 0x70],
            negative: [false; 2],
            math_error: false,
            pens: std::array::from_fn(|n| n as u8),
            control: 0,
            everon: false,
            go: false,
            buttons: 0,
            pause: false,
            cart: Cart { banks, page: 0, position: boot.consumed, strobe: false },
            time: 0,
            collision: 0,
            visible: false,
        }
    }

    /// The address lines of the cartridge, which Mikey drives. Pages are
    /// selected bit by bit.
    pub fn strobe(&mut self, on: bool, data: bool) {
        if on {
            self.cart.position = 0;
            if !self.cart.strobe {
                self.cart.page = self.cart.page << 1 | data as u8;
            }
        }
        self.cart.strobe = on;
    }

    pub fn select_page(&mut self, page: u8) {
        (self.cart.page, self.cart.position) = (page, 0);
    }

    pub fn read(&mut self, a: u8) -> u8 {
        match a {
            0..=0x2f => self.regs[a as usize / 2].to_le_bytes()[a as usize & 1],
            0x52..=0x6f => self.math[a as usize],
            0x88 => 1,
            0x92 => self.control & 0x18 | if self.math_error { 0x60 } else { 0 },
            0xb0 if self.control & 8 != 0 => {
                // Held the other way round.
                let b = self.buttons;
                b & 15 | (b & 0xa0) >> 1 | (b & 0x50) << 1
            }
            0xb0 => self.buttons,
            0xb1 => self.pause as u8,
            0xb2 => self.cart.read(0),
            0xb3 => self.cart.read(1),
            _ => 0xff,
        }
    }

    pub fn write(&mut self, a: u8, v: u8) {
        match a {
            0..=0x2f => {
                let r = &mut self.regs[a as usize / 2];
                // Writing the low half clears the other.
                *r = if a & 1 == 0 { v as u16 } else { *r & 0xff | (v as u16) << 8 };
            }
            0x52..=0x6f => self.write_math(a as usize, v),
            0x91 => (self.go, self.everon) = (v & 1 != 0, v & 4 != 0),
            0x92 => self.control = v,
            _ => {}
        }
    }

    fn number<const N: usize>(&self, at: usize) -> u32 {
        self.math[at..at + N].iter().rev().fold(0, |v, b| v << 8 | *b as u32)
    }
    fn set_number(&mut self, at: usize, v: u32) {
        self.math[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// Letters name the bytes: AB times CD is EFGH, EFGH divided by NP is
    /// ABCD, and JKLM collects products or the remainder. The last letter of
    /// each is the lowest byte, at an even address.
    fn write_math(&mut self, a: usize, v: u8) {
        const D: usize = 0x52;
        const B: usize = 0x54;
        const P: usize = 0x56;
        const H: usize = 0x60;
        const M: usize = 0x6c;
        self.math[a] = v;
        if a & 1 == 0 {
            self.math[a + 1] = 0;
        }
        if a == M {
            self.math_error = false;
        }
        let signed = self.control & 0x80 != 0;
        if a == 0x53 || a == 0x55 {
            // Operands are made positive as they arrive. $8000 stays.
            let n = self.number::<2>(a - 1) as u16;
            let negative = signed && n.wrapping_sub(1) & 0x8000 != 0;
            self.negative[(a - D) / 2] = negative;
            if negative {
                self.math[a - 1..=a].copy_from_slice(&n.wrapping_neg().to_le_bytes());
            }
        }
        if a == D {
            self.negative[0] = false;
        }
        if a == B + 1 {
            let mut product = self.number::<2>(B) * self.number::<2>(D);
            if signed && self.negative[0] != self.negative[1] {
                product = product.wrapping_neg();
            }
            self.set_number(H, product);
            if self.control & 0x40 != 0 {
                let (sum, carry) = self.number::<4>(M).overflowing_add(product);
                self.math_error |= carry;
                self.set_number(M, sum);
            }
        }
        if a == H + 3 {
            let (n, d) = (self.number::<4>(H), self.number::<2>(P));
            self.math_error = d == 0;
            self.set_number(D, n.checked_div(d).unwrap_or(u32::MAX));
            self.set_number(M, n.checked_rem(d).unwrap_or(0));
        }
    }

    fn fetch(&mut self, m: &Memory, a: u16) -> u8 {
        self.time += 4;
        m.bytes[a as usize]
    }

    fn fetch_word(&mut self, m: &Memory, a: &mut u16) -> u16 {
        let v = [self.fetch(m, *a), self.fetch(m, a.wrapping_add(1))];
        *a = a.wrapping_add(2);
        u16::from_le_bytes(v)
    }

    /// Draw the whole list of sprites. Returns the ticks it takes.
    pub fn draw(&mut self, m: &mut Memory) -> u32 {
        self.go = false;
        self.time = 0;
        // A list that ends in itself would never end.
        for _ in 0..4096 {
            if self.regs[SCBNEXT] >> 8 == 0 {
                break;
            }
            self.draw_sprite(m);
        }
        self.time
    }

    fn draw_sprite(&mut self, m: &mut Memory) {
        let mut at = self.regs[SCBNEXT];
        self.regs[SCBADR] = at;
        let c = std::array::from_fn(|n| self.fetch(m, at.wrapping_add(n as u16)));
        let [control0, control1, collide]: [u8; 3] = c;
        at = at.wrapping_add(3);
        self.regs[SCBNEXT] = self.fetch_word(m, &mut at);
        if control1 & 4 != 0 {
            return;
        }
        for r in [SPRDLINE, HPOSSTRT, VPOSSTRT] {
            self.regs[r] = self.fetch_word(m, &mut at);
        }
        // How many more of the registers for size and shape are given.
        let depth = control1 >> 4 & 3;
        for (r, from) in [(SPRHSIZ, 1), (SPRVSIZ, 1), (STRETCH, 2), (TILT, 3)] {
            if depth >= from {
                self.regs[r] = self.fetch_word(m, &mut at);
            }
        }
        if control1 & 8 == 0 {
            for n in 0..8 {
                let v = self.fetch(m, at.wrapping_add(n));
                self.pens[n as usize * 2] = v >> 4;
                self.pens[n as usize * 2 + 1] = v & 15;
            }
        }
        (self.collision, self.visible) = (0, false);
        let number = (collide & 0x20 == 0 && self.control & 0x20 == 0).then_some(collide & 15);

        // The four quadrants, going round from the one the sprite starts in.
        let mut quadrant = [0, 1, 3, 2][(control1 & 1) as usize * 2 + (control1 >> 1 & 1) as usize];
        let mut first = None;
        for _ in 0..4 {
            let sign = |positive: bool, flip: u8| if positive != (control0 & flip != 0) { 1 } else { -1 };
            let h = sign(quadrant < 2, 0x20);
            let v = sign(quadrant == 0 || quadrant == 3, 0x10);
            let start = *first.get_or_insert((h, v));
            if !self.draw_quadrant(m, control0, control1 & 0x80 != 0, (h, v), start, (depth >= 2, depth >= 3), number) {
                break;
            }
            quadrant = (quadrant + 1) & 3;
        }

        // The depository tells what was hit.
        let kind = control0 & 7;
        let to = self.regs[SCBADR].wrapping_add(self.regs[COLLOFF]);
        if number.is_some() && !matches!(kind, 0 | 1 | 5) {
            m.write(to, self.collision);
        }
        if self.everon {
            let old = m.bytes[to as usize];
            m.write(to, if self.visible { old & 0x7f } else { old | 0x80 });
        }
    }

    /// Returns whether another one follows.
    #[allow(clippy::too_many_arguments)]
    fn draw_quadrant(
        &mut self,
        m: &mut Memory,
        control: u8,
        plain: bool,
        (h, v): (i32, i32),
        start: (i32, i32),
        (stretch, tilt): (bool, bool),
        number: Option<u8>,
    ) -> bool {
        let depth = (control as u32 >> 6) + 1;
        let mut y = self.regs[VPOSSTRT].wrapping_sub(self.regs[VOFF]) as i16 as i32;
        // Quadrants do not share their first row and column.
        if v != start.1 {
            y += v;
        }
        self.regs[TILTACUM] = 0;
        self.regs[VSIZACUM] = if v == 1 { self.regs[VSIZOFF] } else { 0 };
        loop {
            let tall = (self.regs[VSIZACUM] & 0xff).wrapping_add(self.regs[SPRVSIZ]);
            self.regs[VSIZACUM] = tall & 0xff;
            let rows = tall >> 8;
            let offset = self.fetch(m, self.regs[SPRDLINE]) as u16;
            self.regs[SPRDOFF] = offset;
            match offset {
                0 => return false,
                1 => {
                    self.regs[SPRDLINE] = self.regs[SPRDLINE].wrapping_add(1);
                    return true;
                }
                _ => {}
            }
            for _ in 0..rows {
                if v == 1 && y >= HEIGHT || v == -1 && y < 0 {
                    break;
                }
                if (0..HEIGHT).contains(&y) {
                    let lean = self.regs[TILTACUM] as i16 >> 8;
                    self.regs[HPOSSTRT] = self.regs[HPOSSTRT].wrapping_add(lean as u16);
                    self.regs[TILTACUM] &= 0xff;
                    let mut x = self.regs[HPOSSTRT].wrapping_sub(self.regs[HOFF]) as i16 as i32;
                    if h != start.0 {
                        x += h;
                    }
                    self.draw_row(m, control & 7, (depth, plain), (x, y, h), number);
                }
                y += v;
                if stretch {
                    self.regs[SPRHSIZ] = self.regs[SPRHSIZ].wrapping_add(self.regs[STRETCH]);
                }
                if tilt {
                    self.regs[TILTACUM] = self.regs[TILTACUM].wrapping_add(self.regs[TILT]);
                }
            }
            if stretch && self.control & 0x10 != 0 {
                let by = self.regs[STRETCH].wrapping_mul(rows);
                self.regs[SPRVSIZ] = self.regs[SPRVSIZ].wrapping_add(by);
            }
            self.regs[SPRDLINE] = self.regs[SPRDLINE].wrapping_add(offset);
        }
    }

    fn draw_row(
        &mut self,
        m: &mut Memory,
        kind: u8,
        (depth, plain): (u32, bool),
        (mut x, y, h): (i32, i32, i32),
        number: Option<u8>,
    ) {
        let bits = (self.regs[SPRDOFF] as i32 - 1) * 8;
        let mut line = Line {
            at: self.regs[SPRDLINE].wrapping_add(1),
            shift: 0,
            bits: 0,
            left: bits,
            repeat: if plain { bits as u32 / depth } else { 0 },
            kind: if plain { Kind::Plain } else { Kind::Packed },
            pixel: 0,
            depth,
        };
        let mut width = if h == 1 { self.regs[HSIZOFF] & 0xff } else { 0 };
        let mut entered = false;
        while let Some(pixel) = self.next_pixel(m, &mut line) {
            width = (width & 0xff).wrapping_add(self.regs[SPRHSIZ]);
            for _ in 0..width >> 8 {
                if (0..WIDTH).contains(&x) {
                    self.plot(m, kind, x as u16, y as u16, pixel, number);
                    self.visible = true;
                    entered = true;
                } else if entered {
                    break;
                }
                x += h;
            }
        }
    }

    fn bits(&mut self, m: &Memory, l: &mut Line, n: u32) -> u32 {
        // The hardware does not get to the very last bit.
        if l.left <= n as i32 {
            return 0;
        }
        while l.bits < n {
            l.shift = l.shift << 8 | self.fetch(m, l.at) as u32;
            l.at = l.at.wrapping_add(1);
            l.bits += 8;
        }
        l.bits -= n;
        l.left -= n as i32;
        l.shift >> l.bits & ((1 << n) - 1)
    }

    fn next_pixel(&mut self, m: &Memory, l: &mut Line) -> Option<u8> {
        if l.repeat == 0 {
            if l.kind == Kind::Plain {
                return None;
            }
            l.kind = if self.bits(m, l, 1) != 0 { Kind::Literal } else { Kind::Packed };
            let count = self.bits(m, l, 4);
            if l.kind == Kind::Packed {
                if count == 0 {
                    return None;
                }
                let depth = l.depth;
                l.pixel = self.pens[self.bits(m, l, depth) as usize];
            }
            l.repeat = count + 1;
        }
        l.repeat -= 1;
        if l.kind != Kind::Packed {
            let depth = l.depth;
            let v = self.bits(m, l, depth);
            if l.kind == Kind::Plain && l.repeat == 0 && v == 0 {
                return None;
            }
            l.pixel = self.pens[v as usize];
        }
        Some(l.pixel)
    }

    fn plot(&mut self, m: &mut Memory, kind: u8, x: u16, y: u16, pixel: u8, number: Option<u8>) {
        let shadow = pixel == 0xe;
        // Whether the pixel is drawn, and whether it takes part in collisions.
        let (draw, touch) = match kind {
            0 => (true, !shadow),
            1 => (true, false),
            2 => (!matches!(pixel, 0 | 0xe | 0xf), pixel != 0 && !shadow),
            3 => (!matches!(pixel, 0 | 0xf), pixel != 0),
            4 => (pixel != 0, pixel != 0),
            5 => (pixel != 0, false),
            _ => (pixel != 0, pixel != 0 && !shadow),
        };
        let at = y.wrapping_mul(80).wrapping_add(x / 2);
        let shift = if x & 1 == 0 { 4 } else { 0 };
        let mut change = |base: u16, v: u8, combine: bool| {
            let a = base.wrapping_add(at);
            let old = m.bytes[a as usize];
            let kept = if combine { old } else { old & !(15 << shift) };
            m.write(a, kept ^ v << shift);
            old >> shift & 15
        };
        if draw {
            self.time += 3;
            change(self.regs[VIDBAS], pixel, kind == 6);
        }
        if let (true, Some(n)) = (touch, number) {
            self.time += 5;
            let hit = change(self.regs[COLLBAS], n, false);
            // The background only leaves its number.
            if kind != 0 {
                self.collision = self.collision.max(hit);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn suzy() -> Suzy {
        let cart = Cartridge::Program { address: 0, bytes: vec![] };
        let boot = cart.boot().unwrap();
        Suzy::new(cart, &boot)
    }

    fn put(s: &mut Suzy, at: u8, v: &[u8]) {
        v.iter().enumerate().for_each(|(n, v)| s.write(at + n as u8, *v));
    }

    #[test]
    fn arithmetic() {
        let mut s = suzy();
        let result = |s: &mut Suzy, at: u8| u32::from_le_bytes(std::array::from_fn(|n| s.read(at + n as u8)));
        put(&mut s, 0x52, &[0x34, 0x12, 0x78, 0x56]);
        assert_eq!(result(&mut s, 0x60), 0x1234 * 0x5678);
        // Signed, and collecting the results.
        s.write(0x92, 0xc0);
        put(&mut s, 0x6c, &[10, 0, 0, 0]);
        put(&mut s, 0x52, &[0xfd, 0xff, 7, 0]);
        assert_eq!((result(&mut s, 0x60) as i32, result(&mut s, 0x6c) as i32), (-21, -11));
        put(&mut s, 0x52, &[0xfd, 0xff, 0xff, 0xff]);
        assert_eq!(result(&mut s, 0x60), 3);
        s.write(0x92, 0);
        put(&mut s, 0x56, &[7, 0]);
        put(&mut s, 0x60, &[100, 0, 1, 0]);
        assert_eq!((result(&mut s, 0x52), result(&mut s, 0x6c)), (65636 / 7, 65636 % 7));
        assert_eq!(s.read(0x92), 0);
        put(&mut s, 0x56, &[0, 0]);
        put(&mut s, 0x60, &[1, 0, 0, 0]);
        assert_eq!((result(&mut s, 0x52), s.read(0x92)), (u32::MAX, 0x60));
    }

    /// Draws one sprite at (10, 5) and returns the pixels around it.
    fn draw(control: [u8; 3], data: &[u8], size: [u16; 2]) -> (Memory, Suzy, Vec<Vec<u8>>) {
        let mut s = suzy();
        let mut m = Memory::new(&[]);
        let mut scb = control.to_vec();
        for w in [0, 0x500, 10, 5, size[0], size[1]] {
            scb.extend(w.to_le_bytes());
        }
        scb.extend([0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef]);
        m.bytes[0x400..0x400 + scb.len()].copy_from_slice(&scb);
        m.bytes[0x500..0x500 + data.len()].copy_from_slice(data);
        // Already there: number 3 in the collision buffer.
        m.bytes[0x6000..0x8000].fill(0x33);
        for (r, v) in [(VIDBAS, 0x2000), (COLLBAS, 0x6000), (SCBNEXT, 0x400), (COLLOFF, 0x20)] {
            s.regs[r] = v;
        }
        assert!(s.draw(&mut m) > 0);
        let pixel = |x: usize, y: usize| m.bytes[0x2000 + y * 80 + x / 2] >> (4 - x % 2 * 4) & 15;
        let rows = (3..8).map(|y| (6..16).map(|x| pixel(x, y)).collect()).collect();
        (m, s, rows)
    }

    #[test]
    fn packed_sprite_with_collision() {
        // Normal, 4 bits: three of 5; then 2, 0, 7 one by one.
        let line = [6, 0b0001_0010, 0b1100_1000, 0b1000_0001, 0b1100_0000, 0, 0];
        let (m, _, rows) = draw([0xc4, 0x10, 1], &line, [0x100, 0x100]);
        assert_eq!(rows[2], [0, 0, 0, 0, 5, 5, 5, 2, 0, 7]);
        assert!([0, 1, 3, 4].iter().all(|&r| rows[r].iter().all(|p| *p == 0)));
        assert_eq!(m.bytes[0x420], 3, "what it hit");
        assert_eq!(m.bytes[0x6000 + 5 * 80 + 5], 0x11, "and what it left");
        assert_eq!(m.bytes[0x6000 + 5 * 80 + 7], 0x31, "not where it is transparent");
    }

    #[test]
    fn plain_sprite_in_two_quadrants_and_scaled() {
        // Two pixels of one bit, and one in the quadrant above.
        let line = [2, 0b1100_0000, 1, 2, 0b1000_0000, 0];
        let (_, _, rows) = draw([0x05, 0x90, 0], &line, [0x100, 0x100]);
        assert_eq!(rows[2], [0, 0, 0, 0, 1, 1, 0, 0, 0, 0]);
        assert_eq!(rows[1], [0, 0, 0, 0, 1, 0, 0, 0, 0, 0]);
        let (_, _, rows) = draw([0x25, 0x90, 0], &line, [0x200, 0x100]);
        assert_eq!(rows[2], [0, 1, 1, 1, 1, 0, 0, 0, 0, 0], "flipped, of double width");
    }
}
