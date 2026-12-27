//! The 2C02 picture processor, one dot at a time.

use crate::cart::Cart;

pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 240;
pub const DOTS: u64 = 341;
pub const LINES: u64 = 262;
const VBLANK: u16 = 241;
const PRE_RENDER: u16 = 261;

/// Colours of a typical NTSC television.
#[rustfmt::skip]
const COLOURS: [u32; 64] = [
    0x666666,0x002a88,0x1412a7,0x3b00a4,0x5c007e,0x6e0040,0x6c0600,0x561d00,
    0x333500,0x0b4800,0x005200,0x004f08,0x00404d,0x000000,0x000000,0x000000,
    0xadadad,0x155fd9,0x4240ff,0x7527fe,0xa01acc,0xb71e7b,0xb53120,0x994e00,
    0x6b6d00,0x388700,0x0c9300,0x008f32,0x007c8d,0x000000,0x000000,0x000000,
    0xfffeff,0x64b0ff,0x9290ff,0xc676ff,0xf36aff,0xfe6ecc,0xfe8170,0xea9e22,
    0xbcbe00,0x88d800,0x5ce430,0x45e082,0x48cdde,0x4f4f4f,0x000000,0x000000,
    0xfffeff,0xc0dfff,0xd3d2ff,0xe8c8ff,0xfbc2ff,0xfec4ea,0xfeccc5,0xf7d8a5,
    0xe4e594,0xcfef96,0xbdf4ab,0xb3f3cc,0xb5ebf2,0xb8b8b8,0x000000,0x000000,
];

#[derive(Clone, Copy, Default)]
struct Sprite {
    x: u8,
    lo: u8,
    hi: u8,
    attr: u8,
    zero: bool,
}

pub struct Ppu {
    pub pixels: Vec<u32>,
    pub oam: [u8; 256],
    vram: [u8; 0x1000],
    palette: [u8; 32],
    ctrl: u8,
    mask: u8,
    status: u8,
    oam_addr: u8,
    /// Address registers and write toggle, in the names of the NESdev wiki.
    v: u16,
    t: u16,
    fine_x: u8,
    w: bool,
    buffer: u8,
    latch: u8,
    pub line: u16,
    pub dot: u16,
    odd: bool,
    shift: [u16; 4],
    sprites: [Sprite; 8],
    sprite_count: usize,
    pub nmi: bool,
    pub frame_done: bool,
}

impl Ppu {
    pub fn new() -> Ppu {
        Ppu {
            pixels: vec![0; WIDTH * HEIGHT],
            oam: [0; 256],
            vram: [0; 0x1000],
            palette: [0; 32],
            ctrl: 0,
            mask: 0,
            status: 0,
            oam_addr: 0,
            v: 0,
            t: 0,
            fine_x: 0,
            w: false,
            buffer: 0,
            latch: 0,
            line: 0,
            dot: 0,
            odd: false,
            shift: [0; 4],
            sprites: [Sprite::default(); 8],
            sprite_count: 0,
            nmi: false,
            frame_done: false,
        }
    }

    pub fn rendering(&self) -> bool {
        self.mask & 0x18 != 0
    }

    /// Dots until vertical blanking starts.
    pub fn until_vblank(&self) -> u64 {
        let at = self.line as u64 * DOTS + self.dot as u64;
        let target = VBLANK as u64 * DOTS + 2;
        if at < target {
            target - at
        } else {
            LINES * DOTS - at + target
        }
    }

    fn load(&mut self, cart: &mut Cart, a: u16) -> u8 {
        match a & 0x3fff {
            a @ 0..=0x1fff => {
                let v = cart.chr(a);
                cart.fetched(a);
                v
            }
            a @ 0x2000..=0x3eff => cart.table_rom(a).unwrap_or_else(|| self.vram[cart.nametable(a)]),
            a => self.palette[palette_index(a)],
        }
    }

    pub fn read(&mut self, cart: &mut Cart, r: u16) -> u8 {
        match r & 7 {
            2 => {
                self.latch = self.status | self.latch & 0x1f;
                self.status &= 0x7f;
                self.w = false;
            }
            4 => self.latch = self.oam[self.oam_addr as usize],
            7 => {
                let a = self.v & 0x3fff;
                let v = self.load(cart, a);
                if a >= 0x3f00 {
                    self.latch = v;
                    self.buffer = cart.table_rom(a).unwrap_or_else(|| self.vram[cart.nametable(a)]);
                } else {
                    self.latch = std::mem::replace(&mut self.buffer, v);
                }
                self.advance();
            }
            _ => {}
        }
        self.latch
    }

    pub fn write(&mut self, cart: &mut Cart, r: u16, v: u8) {
        self.latch = v;
        match r & 7 {
            0 => {
                if v & !self.ctrl & self.status & 0x80 != 0 {
                    self.nmi = true;
                }
                self.ctrl = v;
                cart.sprite_size(v & 0x20 != 0);
                self.t = self.t & !0x0c00 | (v as u16 & 3) << 10;
            }
            1 => self.mask = v,
            3 => self.oam_addr = v,
            4 => self.write_oam(v),
            5 if !self.w => {
                self.t = self.t & !0x1f | v as u16 >> 3;
                self.fine_x = v & 7;
                self.w = true;
            }
            5 => {
                self.t = self.t & !0x73e0 | (v as u16 & 7) << 12 | (v as u16 & 0xf8) << 2;
                self.w = false;
            }
            6 if !self.w => {
                self.t = self.t & 0xff | (v as u16 & 0x3f) << 8;
                self.w = true;
            }
            6 => {
                self.t = self.t & 0xff00 | v as u16;
                self.v = self.t;
                self.w = false;
            }
            7 => {
                match self.v & 0x3fff {
                    a @ 0..=0x1fff => cart.write_chr(a, v),
                    a @ 0x2000..=0x3eff => {
                        if !cart.write_table(a, v) {
                            self.vram[cart.nametable(a)] = v;
                        }
                    }
                    a => self.palette[palette_index(a)] = v & 0x3f,
                }
                self.advance();
            }
            _ => {}
        }
    }

    pub fn write_oam(&mut self, v: u8) {
        self.oam[self.oam_addr as usize] = v;
        self.oam_addr = self.oam_addr.wrapping_add(1);
    }

    fn advance(&mut self) {
        self.v = self.v.wrapping_add(if self.ctrl & 4 != 0 { 32 } else { 1 }) & 0x7fff;
    }

    fn next_column(&mut self) {
        if self.v & 0x1f == 31 {
            self.v = self.v & !0x1f ^ 0x400;
        } else {
            self.v += 1;
        }
    }

    fn next_row(&mut self) {
        if self.v & 0x7000 != 0x7000 {
            self.v += 0x1000;
            return;
        }
        self.v &= !0x7000;
        let row = self.v >> 5 & 31;
        let next = match row {
            29 => {
                self.v ^= 0x800;
                0
            }
            31 => 0,
            r => r + 1,
        };
        self.v = self.v & !0x3e0 | next << 5;
    }

    fn fetch_tile(&mut self, cart: &mut Cart) {
        let v = self.v;
        let tile = self.load(cart, 0x2000 | v & 0xfff) as u16;
        let attr = self.load(cart, 0x23c0 | v & 0xc00 | v >> 4 & 0x38 | v >> 2 & 7);
        let bits = attr >> (v >> 4 & 4 | v & 2) & 3;
        let a = (self.ctrl as u16 & 0x10) << 8 | tile << 4 | v >> 12;
        // Where on screen the tile will be.
        let (column, row) = match self.dot {
            d @ 321.. => ((d - 321) / 8, if self.line == PRE_RENDER { 0 } else { self.line + 1 }),
            d => (d / 8 + 1, self.line),
        };
        let own = cart.has_background().then(|| cart.background(v, tile as u8, column, row)).flatten();
        // Banks of its own come with the usual half of pattern memory.
        let (low, high, bits) = match own {
            Some((low, high, Some(palette))) => (low, high, palette),
            Some((low, high, None)) if self.ctrl & 0x10 == 0 => (low, high, bits),
            _ => (self.load(cart, a), self.load(cart, a | 8), bits),
        };
        let planes = [
            low,
            high,
            if bits & 1 != 0 { 0xff } else { 0 },
            if bits & 2 != 0 { 0xff } else { 0 },
        ];
        for (s, p) in self.shift.iter_mut().zip(planes) {
            *s = *s & 0xff00 | p as u16;
        }
        self.next_column();
    }

    /// Find the sprites of the next line.
    fn evaluate_sprites(&mut self, cart: &mut Cart) {
        self.sprite_count = 0;
        if self.line >= HEIGHT as u16 {
            return;
        }
        let height = if self.ctrl & 0x20 != 0 { 16 } else { 8 };
        for n in 0..64 {
            let [y, tile, attr, x] = std::array::from_fn(|i| self.oam[n * 4 + i]);
            let Some(mut row) = self.line.checked_sub(y as u16).filter(|r| *r < height) else { continue };
            if self.sprite_count == 8 {
                self.status |= 0x20;
                break;
            }
            if attr & 0x80 != 0 {
                row = height - 1 - row;
            }
            let a = if height == 16 {
                (tile as u16 & 1) << 12 | (tile as u16 & 0xfe) << 4 | (row & 8) << 1 | row & 7
            } else {
                (self.ctrl as u16 & 8) << 9 | (tile as u16) << 4 | row
            };
            let (mut lo, mut hi) = (cart.chr(a), cart.chr(a | 8));
            cart.fetched(a | 8);
            if attr & 0x40 != 0 {
                (lo, hi) = (lo.reverse_bits(), hi.reverse_bits());
            }
            self.sprites[self.sprite_count] = Sprite { x, lo, hi, attr, zero: n == 0 };
            self.sprite_count += 1;
        }
    }

    fn pixel(&mut self) {
        let x = self.dot as usize - 1;
        let left = x < 8;
        let mut colour = 0;
        if self.mask & 8 != 0 && !(left && self.mask & 2 == 0) {
            let bit = |s: u16| (s >> (15 - self.fine_x) & 1) as usize;
            let [a, b, c, d] = self.shift.map(bit);
            if a | b != 0 {
                colour = d << 3 | c << 2 | b << 1 | a;
            }
        }
        if self.mask & 0x10 != 0 && !(left && self.mask & 4 == 0) {
            for s in &self.sprites[..self.sprite_count] {
                let Some(column) = x.checked_sub(s.x as usize).filter(|c| *c < 8) else { continue };
                let p = (s.lo >> (7 - column) & 1) | (s.hi >> (7 - column) & 1) << 1;
                if p == 0 {
                    continue;
                }
                if s.zero && colour != 0 && x != 255 {
                    self.status |= 0x40;
                }
                if colour == 0 || s.attr & 0x20 == 0 {
                    colour = 0x10 | (s.attr as usize & 3) << 2 | p as usize;
                }
                break;
            }
        }
        // With rendering off, the address register selects the backdrop.
        if !self.rendering() && self.v & 0x3f00 == 0x3f00 {
            colour = palette_index(self.v);
        }
        let grey = if self.mask & 1 != 0 { 0x30 } else { 0x3f };
        self.pixels[self.line as usize * WIDTH + x] = COLOURS[(self.palette[colour] & grey) as usize];
    }

    pub fn step(&mut self, cart: &mut Cart) {
        let (line, dot) = (self.line, self.dot);
        let visible = line < HEIGHT as u16;
        if dot == 4 {
            if visible && self.rendering() {
                cart.scanline(Some(line));
            } else if line == HEIGHT as u16 || !self.rendering() {
                cart.scanline(None);
            }
        }
        if visible && (1..=256).contains(&dot) {
            self.pixel();
        }
        if (visible || line == PRE_RENDER) && self.rendering() {
            if matches!(dot, 1..=256 | 321..=336) {
                for s in &mut self.shift {
                    *s <<= 1;
                }
                if dot % 8 == 0 {
                    self.fetch_tile(cart);
                }
            }
            match dot {
                256 => self.next_row(),
                257 => {
                    self.v = self.v & !0x41f | self.t & 0x41f;
                    self.oam_addr = 0;
                    self.evaluate_sprites(cart);
                }
                // The MMC3 counts rises of address line 12, which happen once
                // per line, where the fetches move to the upper pattern table.
                260 if self.ctrl & 0x18 != 0x10 => cart.clock_line(),
                324 if self.ctrl & 0x18 == 0x10 => cart.clock_line(),
                280..=304 if line == PRE_RENDER => self.v = self.v & !0x7be0 | self.t & 0x7be0,
                _ => {}
            }
        } else if dot == 257 {
            self.sprite_count = 0;
        }
        if dot == 1 {
            if line == VBLANK {
                self.status |= 0x80;
                self.nmi |= self.ctrl & 0x80 != 0;
                self.frame_done = true;
            } else if line == PRE_RENDER {
                self.status &= 0x1f;
            }
        }
        self.dot += 1;
        // Odd frames are one dot shorter.
        if self.dot as u64 == DOTS || line == PRE_RENDER && dot == 339 && self.odd && self.rendering() {
            self.dot = 0;
            self.line += 1;
            if self.line as u64 == LINES {
                self.line = 0;
                self.odd = !self.odd;
            }
        }
    }
}

fn palette_index(a: u16) -> usize {
    let a = a as usize & 0x1f;
    // Entry 0 of the sprite palettes is that of the background.
    if a & 0x13 == 0x10 {
        a & 0xf
    } else {
        a
    }
}
