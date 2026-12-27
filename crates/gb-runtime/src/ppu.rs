//! The picture processor. Each line is drawn in one piece when its pixels
//! have been sent out, with the registers as they are then.

mod hardware;

use hardware::Hardware;

pub const WIDTH: usize = 160;
pub const HEIGHT: usize = 144;
/// Ticks per line and lines per picture.
pub const LINE: u64 = 456;
pub const LINES: u8 = 154;
/// When the search for sprites ends, and drawing.
const SEARCHED: u64 = 80;
const DRAWN: u64 = 252;

/// The interrupts it raises, as bits of `IF`.
pub const VBLANK: u8 = 1;
pub const STAT: u8 = 2;

/// Shades of the original, lightest first.
const GREY: [u32; 4] = [0xffffff, 0xaaaaaa, 0x555555, 0x000000];

pub struct Ppu {
    /// Two banks on the Game Boy Color.
    pub vram: [u8; 0x4000],
    pub oam: [u8; 0xa0],
    /// Whether the colour features are in use.
    pub colour: bool,
    pub lcdc: u8,
    /// The writable bits of `STAT`.
    stat: u8,
    pub scy: u8,
    pub scx: u8,
    pub ly: u8,
    pub lyc: u8,
    pub bgp: u8,
    pub obp: [u8; 2],
    pub wy: u8,
    pub wx: u8,
    /// Colour palettes of background and sprites, and their index registers.
    palettes: [[u8; 64]; 2],
    indices: [u8; 2],
    /// Sprites have the priority of the original: further left is on top.
    pub by_position: bool,
    mode: u8,
    /// When the current line began.
    line_start: u64,
    /// The next time something happens.
    next: u64,
    /// The line of the window that is drawn next.
    window_line: u8,
    /// The window has been reached in this picture.
    window_reached: bool,
    /// Level of the `STAT` interrupt line.
    line: bool,
    /// Requested interrupts, to be collected.
    pub interrupts: u8,
    /// A line ended its drawing, which HDMA waits for.
    pub hblanks: u32,
    pub frame_done: bool,
    pub pixels: Vec<u32>,
    /// The graphics card, if it draws.
    hardware: Option<Box<Hardware>>,
}

impl Ppu {
    pub fn new(colour: bool) -> Ppu {
        Ppu {
            vram: [0; 0x4000],
            oam: [0; 0xa0],
            colour,
            lcdc: 0x91,
            stat: 0,
            scy: 0,
            scx: 0,
            ly: 0,
            lyc: 0,
            bgp: 0xfc,
            obp: [0xff; 2],
            wy: 0,
            wx: 0,
            // White, as the firmware leaves it.
            palettes: [[0xff; 64]; 2],
            indices: [0; 2],
            by_position: !colour,
            mode: 2,
            line_start: 0,
            next: SEARCHED,
            window_line: 0,
            window_reached: false,
            line: false,
            interrupts: 0,
            hblanks: 0,
            frame_done: false,
            pixels: vec![0xffffff; WIDTH * HEIGHT],
            hardware: None,
        }
    }

    /// Draw with the graphics card from now on. Returns its name.
    pub fn use_hardware(&mut self) -> Result<&'static str, String> {
        self.hardware = Some(Box::new(Hardware::new()?));
        Ok(lift_gpu::Rasterizer::adapter().unwrap_or("the graphics card"))
    }

    /// Complete the lines that the graphics card has yet to draw.
    pub fn complete(&mut self) {
        if let Some(h) = &mut self.hardware {
            h.draw(&mut self.pixels);
        }
    }

    fn on(&self) -> bool {
        self.lcdc & 0x80 != 0
    }

    pub fn next_event(&self) -> u64 {
        self.next
    }

    /// Whether the CPU could reach video memory without waiting for a line.
    pub fn resting(&self) -> bool {
        !self.on() || self.mode <= 1
    }

    pub fn sync(&mut self, now: u64) {
        while self.next <= now {
            self.step();
        }
    }

    fn step(&mut self) {
        let at = self.next;
        if !self.on() {
            // Pictures go on, white, so that the host keeps being served.
            // Lines from before must not be drawn over the white.
            self.complete();
            self.pixels.fill(0xffffff);
            self.frame_done = true;
            self.next = at + LINE * LINES as u64;
            return;
        }
        match self.mode {
            2 => {
                self.mode = 3;
                self.next = self.line_start + DRAWN;
            }
            3 => {
                self.draw();
                self.mode = 0;
                self.hblanks += 1;
                self.next = self.line_start + LINE;
            }
            _ => {
                self.line_start = at;
                self.ly = (self.ly + 1) % LINES;
                if self.ly == HEIGHT as u8 {
                    self.mode = 1;
                    self.interrupts |= VBLANK;
                    self.frame_done = true;
                } else if self.ly == 0 {
                    self.mode = 2;
                    self.window_line = 0;
                    self.window_reached = false;
                } else if self.ly < HEIGHT as u8 {
                    self.mode = 2;
                }
                self.next = at + if self.mode == 1 { LINE } else { SEARCHED };
            }
        }
        self.update_line();
    }

    /// `STAT` interrupts happen when any enabled condition starts to hold.
    fn update_line(&mut self) {
        let condition = match self.mode {
            0 => 0x08,
            1 => 0x10,
            2 => 0x20,
            _ => 0,
        };
        let line = self.on() && (self.stat & condition != 0 || self.stat & 0x40 != 0 && self.ly == self.lyc);
        if line && !self.line {
            self.interrupts |= STAT;
        }
        self.line = line;
    }

    pub fn status(&self) -> u8 {
        let mode = if self.on() { self.mode } else { 0 };
        0x80 | self.stat | ((self.ly == self.lyc) as u8) << 2 | mode
    }

    pub fn set_status(&mut self, v: u8) {
        self.stat = v & 0x78;
        self.update_line();
    }

    pub fn set_lyc(&mut self, v: u8) {
        self.lyc = v;
        self.update_line();
    }

    pub fn set_control(&mut self, v: u8, now: u64) {
        let was = self.on();
        self.lcdc = v;
        if was && !self.on() {
            (self.ly, self.mode, self.line) = (0, 0, false);
            self.next = now + LINE * LINES as u64;
        } else if !was && self.on() {
            (self.ly, self.mode, self.line_start) = (0, 2, now);
            (self.window_line, self.window_reached) = (0, false);
            self.next = now + SEARCHED;
            self.update_line();
        }
    }

    pub fn palette_index(&self, sprites: usize) -> u8 {
        self.indices[sprites] | 0x40
    }
    pub fn set_palette_index(&mut self, sprites: usize, v: u8) {
        self.indices[sprites] = v & 0xbf;
    }
    pub fn palette(&self, sprites: usize) -> u8 {
        self.palettes[sprites][self.indices[sprites] as usize & 63]
    }
    pub fn set_palette(&mut self, sprites: usize, v: u8) {
        let i = self.indices[sprites];
        self.palettes[sprites][i as usize & 63] = v;
        if i & 0x80 != 0 {
            self.indices[sprites] = 0x80 | (i + 1) & 63;
        }
    }

    /// A colour of a colour palette.
    fn rgb(&self, sprites: usize, palette: usize, n: usize) -> u32 {
        let at = palette * 8 + n * 2;
        let c = u16::from_le_bytes([self.palettes[sprites][at], self.palettes[sprites][at + 1]]) as u32;
        let widen = |v: u32| (v & 31) << 3 | (v & 31) >> 2;
        widen(c) << 16 | widen(c >> 5) << 8 | widen(c >> 10)
    }

    /// The colour number of a pixel of a tile.
    fn tile_pixel(&self, bank: usize, at: usize, x: usize) -> usize {
        let (lo, hi) = (self.vram[bank * 0x2000 + at], self.vram[bank * 0x2000 + at + 1]);
        (lo >> (7 - x) & 1) as usize | ((hi >> (7 - x) & 1) as usize) << 1
    }

    /// Colour number and attributes of the background at a place in a map.
    fn map_pixel(&self, map: usize, x: usize, y: usize) -> (usize, u8) {
        let entry = map + y / 8 * 32 + x / 8;
        let tile = self.vram[entry];
        let attributes = if self.colour { self.vram[0x2000 + entry] } else { 0 };
        let data =
            if self.lcdc & 0x10 != 0 { tile as usize * 16 } else { (0x1000 + (tile as i8 as isize) * 16) as usize };
        let row = if attributes & 0x40 != 0 { 7 - y % 8 } else { y % 8 };
        let column = if attributes & 0x20 != 0 { 7 - x % 8 } else { x % 8 };
        (self.tile_pixel((attributes >> 3 & 1) as usize, data + row * 2, column), attributes)
    }

    fn draw(&mut self) {
        let y = self.ly as usize;
        let map = |bit: u8| if self.lcdc & bit != 0 { 0x1c00 } else { 0x1800 };
        let (background_map, window_map) = (map(0x08), map(0x40));
        self.window_reached |= self.ly == self.wy;
        // Turning off the background of the original leaves it white.
        let background = self.colour || self.lcdc & 1 != 0;
        let window = background && self.lcdc & 0x20 != 0 && self.window_reached && self.wx < 167;

        if let Some(mut h) = self.hardware.take() {
            h.line(self, window);
            self.hardware = Some(h);
            self.window_line = self.window_line.wrapping_add(window as u8);
            return;
        }

        let mut line = [(0usize, 0u8); WIDTH];
        if background {
            for (x, pixel) in line.iter_mut().enumerate() {
                *pixel = if window && x + 7 >= self.wx as usize {
                    self.map_pixel(window_map, x + 7 - self.wx as usize, self.window_line as usize)
                } else {
                    let (x, y) = ((x + self.scx as usize) & 255, (y + self.scy as usize) & 255);
                    self.map_pixel(background_map, x, y)
                };
            }
        }
        if window {
            self.window_line = self.window_line.wrapping_add(1);
        }

        let mut out = [0u32; WIDTH];
        for (to, &(n, attributes)) in out.iter_mut().zip(&line) {
            *to = if self.colour {
                self.rgb(0, (attributes & 7) as usize, n)
            } else if background {
                GREY[(self.bgp >> (n * 2) & 3) as usize]
            } else {
                GREY[0]
            };
        }

        if self.lcdc & 0x02 != 0 {
            self.draw_sprites(y, &line, &mut out);
        }
        self.pixels[y * WIDTH..][..WIDTH].copy_from_slice(&out);
    }

    fn draw_sprites(&self, y: usize, line: &[(usize, u8); WIDTH], out: &mut [u32; WIDTH]) {
        let tall = self.lcdc & 0x04 != 0;
        let height = if tall { 16 } else { 8 };
        // The first ten that cover the line, in memory order.
        let mut found: Vec<usize> = (0..40)
            .filter(|n| {
                let top = self.oam[n * 4] as isize - 16;
                (top..top + height as isize).contains(&(y as isize))
            })
            .take(10)
            .collect();
        if self.by_position {
            // A stable sort keeps memory order for equal positions.
            found.sort_by_key(|n| self.oam[n * 4 + 1]);
        }
        let mut taken = [false; WIDTH];
        for n in found {
            let [top, left, mut tile, attributes] = [0, 1, 2, 3].map(|k| self.oam[n * 4 + k]);
            let mut row = y + 16 - top as usize;
            if attributes & 0x40 != 0 {
                row = height - 1 - row;
            }
            if tall {
                tile &= 0xfe;
            }
            let bank = if self.colour { (attributes >> 3 & 1) as usize } else { 0 };
            for column in 0..8 {
                let x = left as isize - 8 + column;
                if !(0..WIDTH as isize).contains(&x) || taken[x as usize] {
                    continue;
                }
                let x = x as usize;
                let flipped = if attributes & 0x20 != 0 { 7 - column } else { column };
                let pixel = self.tile_pixel(bank, tile as usize * 16 + row * 2, flipped as usize);
                if pixel == 0 {
                    continue;
                }
                // The sprite in front hides the others, also where it is itself
                // behind the background.
                taken[x] = true;
                let (under, background) = line[x];
                let behind = (attributes & 0x80 != 0 || background & 0x80 != 0) && under != 0;
                // There, the colour console can put all sprites on top.
                if behind && (!self.colour || self.lcdc & 1 != 0) {
                    continue;
                }
                out[x] = if self.colour {
                    self.rgb(1, (attributes & 7) as usize, pixel)
                } else {
                    GREY[(self.obp[(attributes >> 4 & 1) as usize] >> (pixel * 2) & 3) as usize]
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tile 1 is solid colour 1.
    fn ppu() -> Ppu {
        let mut p = Ppu::new(false);
        for row in 0..8 {
            p.vram[16 + row * 2] = 0xff;
        }
        p.bgp = 0xe4;
        p.obp = [0xe4, 0x1b];
        p.lcdc = 0x93;
        p
    }

    #[test]
    fn timing_of_a_picture() {
        let mut p = ppu();
        p.lyc = 2;
        p.set_status(0x40);
        p.sync(2 * LINE - 1);
        assert_eq!((p.ly, p.status() & 3, p.interrupts), (1, 0, 0));
        p.sync(2 * LINE);
        assert_eq!((p.ly, p.status() & 7, p.interrupts), (2, 6, STAT));
        p.interrupts = 0;
        p.sync(144 * LINE);
        assert_eq!((p.ly, p.status() & 3, p.interrupts, p.frame_done), (144, 1, VBLANK, true));
        p.sync(154 * LINE);
        assert_eq!((p.ly, p.status() & 3), (0, 2));
    }

    #[test]
    fn layers() {
        let mut p = ppu();
        p.vram[0x1800] = 1;
        // A sprite behind the background, and one in front.
        p.oam[..8].copy_from_slice(&[16, 12, 1, 0x80, 16, 40, 1, 0x10]);
        p.sync(LINE);
        assert_eq!(p.pixels[0], GREY[1], "background tile");
        assert_eq!(p.pixels[5], GREY[1], "the sprite is behind it");
        assert_eq!(p.pixels[9], GREY[1], "but shows over colour 0");
        assert_eq!(p.pixels[33], GREY[2], "second palette");
        assert_eq!(p.pixels[50], GREY[0]);
    }
}
