//! The two picture chips, drawn a line at a time, or in parts where a program
//! changes something within a line.
//!
//! Rows are 512 dots wide: the half dots of modes 5 and 6 and of pseudo-hires,
//! or every dot twice. The sprites of a line are looked up when it begins. What
//! is written to video or sprite memory while the picture is drawn is lost; a
//! colour goes where the picture chip is reading, as on the hardware.

mod hardware;

use hardware::Hardware;
use std::ops::Range;

pub const WIDTH: usize = 256;
/// Dots of a row as it is drawn.
pub const ROW: usize = 2 * WIDTH;
/// Lines of a picture, and of one with overscan.
pub const HEIGHT: usize = 224;
pub const OVERSCAN: usize = 239;

const OBJ: usize = 4;
/// The colour window, among the layers that windows can hide.
const COLOUR: usize = 5;
const BACKDROP: u8 = 5;
/// The most sprites, and tiles of them, on a line.
const SPRITES: usize = 32;
const TILES: usize = 34;

/// What a layer shows in a dot.
#[derive(Clone, Copy, Default)]
struct Dot {
    /// The 15-bit colour, and where it is from.
    colour: u16,
    index: u8,
    /// Higher is in front; 0 is transparent.
    z: u8,
    layer: u8,
    /// Colour math applies.
    math: bool,
}

pub struct Ppu {
    pub vram: Box<[u16; 0x8000]>,
    pub cgram: [u16; 256],
    pub oam: [u8; 544],

    inidisp: u8,
    obsel: u8,
    oam_address: u16,
    oam_cursor: u16,
    oam_latch: u8,
    bgmode: u8,
    mosaic: u8,
    bg_map: [u8; 4],
    bg_tiles: [u8; 2],
    hofs: [u16; 4],
    vofs: [u16; 4],
    scroll_latch: u8,
    vmain: u8,
    vmadd: u16,
    vram_latch: u16,
    m7sel: u8,
    /// A, B, C, D, centre and scroll of mode 7.
    m7: [u16; 4],
    m7x: u16,
    m7y: u16,
    m7hofs: u16,
    m7vofs: u16,
    m7_latch: u8,
    cgadd: u8,
    cg_high: bool,
    cg_latch: u8,
    /// Window selection for BG1 to BG4, sprites and colour.
    window_select: [u8; 3],
    window: [u8; 4],
    window_logic: u16,
    main_layers: u8,
    sub_layers: u8,
    main_windows: u8,
    sub_windows: u8,
    cgwsel: u8,
    cgadsub: u8,
    fixed: u16,
    setini: u8,
    /// The dot and line that were latched, and which byte is read next.
    latched: [u16; 2],
    latch_high: [bool; 2],
    pub latch_flag: bool,
    pub pal: bool,
    /// Video memory was written since a line was recorded for the card.
    changed: bool,
    /// The graphics card, if it draws.
    hardware: Option<Box<Hardware>>,
    /// Sprites begin with the one that the address names.
    rotate: bool,
    /// Which half of an interlaced picture this one is.
    pub field: bool,
    /// Too many sprites, and tiles of them, were on a line.
    over: [bool; 2],
    /// What each of the two chips last put on the bus.
    last: [u8; 2],
    /// The sprite tiles of the line that is drawn, the front last. See
    /// [`Ppu::evaluate`].
    tiles: [u32; TILES],
    tile_count: usize,
    /// Whether video memory is in use for the picture, and the dot for which a
    /// colour is being read.
    pub busy: bool,
    pub at: Option<(usize, usize)>,
    /// This picture has half dots somewhere.
    pub wide: bool,
}

impl Ppu {
    pub fn new(pal: bool) -> Ppu {
        Ppu {
            vram: Box::new([0; 0x8000]),
            cgram: [0; 256],
            oam: [0; 544],
            inidisp: 0x80,
            obsel: 0,
            oam_address: 0,
            oam_cursor: 0,
            oam_latch: 0,
            bgmode: 0,
            mosaic: 0,
            bg_map: [0; 4],
            bg_tiles: [0; 2],
            hofs: [0; 4],
            vofs: [0; 4],
            scroll_latch: 0,
            vmain: 0,
            vmadd: 0,
            vram_latch: 0,
            m7sel: 0,
            m7: [0; 4],
            m7x: 0,
            m7y: 0,
            m7hofs: 0,
            m7vofs: 0,
            m7_latch: 0,
            cgadd: 0,
            cg_high: false,
            cg_latch: 0,
            window_select: [0; 3],
            window: [0; 4],
            window_logic: 0,
            main_layers: 0,
            sub_layers: 0,
            main_windows: 0,
            sub_windows: 0,
            cgwsel: 0,
            cgadsub: 0,
            fixed: 0,
            setini: 0,
            latched: [0; 2],
            latch_high: [false; 2],
            latch_flag: false,
            pal,
            changed: true,
            hardware: None,
            rotate: false,
            field: false,
            over: [false; 2],
            last: [0; 2],
            tiles: [0; TILES],
            tile_count: 0,
            busy: false,
            at: None,
            wide: false,
        }
    }

    /// Draw with the graphics card from now on. Returns its name.
    pub fn use_hardware(&mut self) -> Result<&'static str, String> {
        self.hardware = Some(Box::new(Hardware::new()?));
        Ok(lift_gpu::Rasterizer::adapter().unwrap_or("the graphics card"))
    }

    /// Draw some columns of scanline `line`, counted from 1, into its row of
    /// `picture`. With the graphics card they are only there after
    /// [`Ppu::finish`].
    pub fn scanline(&mut self, line: usize, columns: Range<usize>, picture: &mut [u32]) {
        if columns.is_empty() {
            return;
        }
        if columns.start == 0 {
            self.evaluate(line);
        }
        self.wide |= !self.blank() && self.half_dots();
        match self.hardware.take() {
            Some(mut h) => {
                h.line(self, line, columns);
                self.changed = false;
                self.hardware = Some(h);
            }
            None => self.render(line, columns, &mut picture[(line - 1) * ROW..][..ROW]),
        }
    }

    /// Complete the lines of `picture` that the graphics card has yet to draw.
    pub fn finish(&mut self, picture: &mut [u32]) {
        if let Some(h) = &mut self.hardware {
            h.draw(picture);
        }
    }

    pub fn height(&self) -> usize {
        if self.setini & 4 != 0 {
            OVERSCAN
        } else {
            HEIGHT
        }
    }

    pub fn blank(&self) -> bool {
        self.inidisp & 0x80 != 0
    }

    pub fn interlaced(&self) -> bool {
        self.setini & 1 != 0
    }

    fn hires(&self) -> bool {
        matches!(self.bgmode & 7, 5 | 6)
    }

    fn half_dots(&self) -> bool {
        self.hires() || self.setini & 8 != 0
    }

    /// A new picture begins.
    pub fn start(&mut self) {
        self.field = !self.field;
        self.wide = false;
        if !self.blank() {
            self.over = [false; 2];
        }
    }

    /// Whether writing a register changes how the picture goes on.
    pub fn shows(&self, r: u8) -> bool {
        r == 0 || !self.blank() && matches!(r, 0x05..=0x14 | 0x1a..=0x20 | 0x22..=0x33)
    }

    /// The colour in memory that a program reaches now.
    fn colour_place(&self) -> usize {
        match self.at {
            Some((line, x)) if !self.blank() => self.colour_shown(line, x) as usize,
            _ => self.cgadd as usize,
        }
    }

    /// The beam reaches the vertical blank.
    pub fn vblank(&mut self) {
        if self.inidisp & 0x80 == 0 {
            self.oam_cursor = self.oam_address << 1;
        }
    }

    pub fn latch(&mut self, dot: u16, line: u16) {
        self.latched = [dot, line];
        self.latch_flag = true;
    }

    fn vram_address(&self) -> usize {
        let a = self.vmadd;
        let turned = |bits: u16| {
            let low = (1 << bits) - 1;
            a & !((1 << (bits + 3)) - 1) | (a & low) << 3 | a >> bits & 7
        };
        (match self.vmain >> 2 & 3 {
            0 => a,
            1 => turned(5),
            2 => turned(6),
            _ => turned(7),
        }) as usize
            & 0x7fff
    }
    fn vram_read(&self) -> u16 {
        if self.busy {
            0
        } else {
            self.vram[self.vram_address()]
        }
    }
    fn vram_step(&mut self, high: bool) {
        if high == (self.vmain & 0x80 != 0) {
            let by = match self.vmain & 3 {
                0 => 1,
                1 => 32,
                _ => 128,
            };
            self.vmadd = self.vmadd.wrapping_add(by);
        }
    }

    fn mode7_product(&self) -> u32 {
        (self.m7[0] as i16 as i32 * (self.m7[1] >> 8) as i8 as i32) as u32
    }

    /// Registers `$2100` to `$213F`.
    pub fn read(&mut self, r: u8, open: u8) -> u8 {
        let chip = match r {
            0x34..=0x36 | 0x38..=0x3a | 0x3e => 0,
            0x3b..=0x3d | 0x3f => 1,
            // Some that can only be written show what the first chip read last.
            0x04..=0x06 | 0x08..=0x0a | 0x14..=0x16 | 0x18..=0x1a | 0x24..=0x26 | 0x28..=0x2a => return self.last[0],
            _ => return open,
        };
        self.last[chip] = self.read_chip(r, self.last[chip]);
        self.last[chip]
    }

    /// `open` is what the chip that answers read last.
    fn read_chip(&mut self, r: u8, open: u8) -> u8 {
        match r {
            0x34..=0x36 => (self.mode7_product() >> (8 * (r - 0x34))) as u8,
            0x38 => {
                let a = self.oam_cursor as usize;
                self.oam_cursor = self.oam_cursor.wrapping_add(1) & 0x3ff;
                if self.busy {
                    return open;
                }
                self.oam[if a < 0x200 { a } else { 0x200 + (a & 31) }]
            }
            0x39 | 0x3a => {
                let high = r == 0x3a;
                let v = (self.vram_latch >> (8 * high as u16)) as u8;
                if high == (self.vmain & 0x80 != 0) {
                    self.vram_latch = self.vram_read();
                }
                self.vram_step(high);
                v
            }
            0x3b => {
                let mut v = (self.cgram[self.colour_place()] >> (8 * self.cg_high as u16)) as u8;
                if self.cg_high {
                    self.cgadd = self.cgadd.wrapping_add(1);
                    v = v & 0x7f | open & 0x80;
                }
                self.cg_high = !self.cg_high;
                v
            }
            0x3c | 0x3d => {
                let n = (r - 0x3c) as usize;
                let high = self.latch_high[n];
                self.latch_high[n] = !high;
                let v = (self.latched[n] >> (8 * high as u16)) as u8;
                if high {
                    v & 1 | open & 0xfe
                } else {
                    v
                }
            }
            0x3e => (self.over[1] as u8) << 7 | (self.over[0] as u8) << 6 | open & 0x10 | 1,
            0x3f => {
                let v = (self.field as u8) << 7 | (self.latch_flag as u8) << 6 | open & 0x20 | (self.pal as u8) << 4 | 3;
                self.latch_flag = false;
                self.latch_high = [false; 2];
                v
            }
            _ => open,
        }
    }

    pub fn write(&mut self, r: u8, v: u8) {
        self.changed |= matches!(r, 0x04 | 0x18 | 0x19 | 0x22);
        match r {
            0x00 => self.inidisp = v,
            0x01 => self.obsel = v,
            0x02 => {
                self.oam_address = self.oam_address & 0x100 | v as u16;
                self.oam_cursor = self.oam_address << 1;
            }
            0x03 => {
                self.oam_address = self.oam_address & 0xff | (v as u16 & 1) << 8;
                self.rotate = v & 0x80 != 0;
                self.oam_cursor = self.oam_address << 1;
            }
            0x04 => {
                let a = self.oam_cursor as usize;
                if self.busy {
                    // Lost.
                } else if a >= 0x200 {
                    self.oam[0x200 + (a & 31)] = v;
                } else if a & 1 == 0 {
                    self.oam_latch = v;
                } else {
                    self.oam[a - 1] = self.oam_latch;
                    self.oam[a] = v;
                }
                self.oam_cursor = self.oam_cursor.wrapping_add(1) & 0x3ff;
            }
            0x05 => self.bgmode = v,
            0x06 => self.mosaic = v,
            0x07..=0x0a => self.bg_map[(r - 7) as usize] = v,
            0x0b | 0x0c => self.bg_tiles[(r - 0x0b) as usize] = v,
            0x0d..=0x14 => {
                if r <= 0x0e {
                    let value = (v as u16) << 8 | self.m7_latch as u16;
                    if r == 0x0d {
                        self.m7hofs = value;
                    } else {
                        self.m7vofs = value;
                    }
                    self.m7_latch = v;
                }
                let n = ((r - 0x0d) / 2) as usize;
                let latch = self.scroll_latch as u16;
                if r & 1 == 1 {
                    self.hofs[n] = (v as u16) << 8 | latch & !7 | self.hofs[n] >> 8 & 7;
                } else {
                    self.vofs[n] = (v as u16) << 8 | latch;
                }
                self.scroll_latch = v;
            }
            0x15 => self.vmain = v,
            0x16 | 0x17 => {
                self.vmadd =
                    if r == 0x16 { self.vmadd & 0xff00 | v as u16 } else { self.vmadd & 0xff | (v as u16) << 8 };
                self.vram_latch = self.vram_read();
            }
            0x18 | 0x19 => {
                let high = r == 0x19;
                let a = self.vram_address();
                if !self.busy {
                    let w = &mut self.vram[a];
                    *w = if high { *w & 0xff | (v as u16) << 8 } else { *w & 0xff00 | v as u16 };
                }
                self.vram_step(high);
            }
            0x1a => self.m7sel = v,
            0x1b..=0x20 => {
                let value = (v as u16) << 8 | self.m7_latch as u16;
                self.m7_latch = v;
                match r {
                    0x1f => self.m7x = value,
                    0x20 => self.m7y = value,
                    _ => self.m7[(r - 0x1b) as usize] = value,
                }
            }
            0x21 => {
                self.cgadd = v;
                self.cg_high = false;
            }
            0x22 => {
                if self.cg_high {
                    let at = self.colour_place();
                    self.cgram[at] = ((v as u16) << 8 | self.cg_latch as u16) & 0x7fff;
                    self.cgadd = self.cgadd.wrapping_add(1);
                } else {
                    self.cg_latch = v;
                }
                self.cg_high = !self.cg_high;
            }
            0x23..=0x25 => self.window_select[(r - 0x23) as usize] = v,
            0x26..=0x29 => self.window[(r - 0x26) as usize] = v,
            0x2a => self.window_logic = self.window_logic & 0xff00 | v as u16,
            0x2b => self.window_logic = self.window_logic & 0xff | (v as u16) << 8,
            0x2c => self.main_layers = v,
            0x2d => self.sub_layers = v,
            0x2e => self.main_windows = v,
            0x2f => self.sub_windows = v,
            0x30 => self.cgwsel = v,
            0x31 => self.cgadsub = v,
            0x32 => {
                for (bit, shift) in [(0x20, 0), (0x40, 5), (0x80, 10)] {
                    if v & bit != 0 {
                        self.fixed = self.fixed & !(31 << shift) | (v as u16 & 31) << shift;
                    }
                }
            }
            0x33 => self.setini = v,
            _ => {}
        }
    }

    /// Where a layer is inside its windows.
    fn window(&self, layer: usize) -> [bool; WIDTH] {
        let select = self.window_select[layer / 2] >> (4 * (layer & 1));
        let logic = self.window_logic >> (2 * layer) & 3;
        let inside = |n: usize, x: usize| {
            let [left, right] = [self.window[2 * n] as usize, self.window[2 * n + 1] as usize];
            (left..=right).contains(&x) != (select >> (2 * n) & 1 != 0)
        };
        let [first, second] = [select & 2 != 0, select & 8 != 0];
        std::array::from_fn(|x| match (first, second) {
            (false, false) => false,
            (true, false) => inside(0, x),
            (false, true) => inside(1, x),
            (true, true) => {
                let (a, b) = (inside(0, x), inside(1, x));
                match logic {
                    0 => a || b,
                    1 => a && b,
                    2 => a != b,
                    _ => a == b,
                }
            }
        })
    }

    /// The tile map entry of a background for a dot of its plane.
    fn map_entry(&self, bg: usize, x: usize, y: usize, wide: bool, tall: bool) -> u16 {
        let sc = self.bg_map[bg];
        let (tx, ty) = (x >> (3 + wide as usize), y >> (3 + tall as usize));
        let mut a = ((sc as usize & 0xfc) << 8) + (ty & 31) * 32 + (tx & 31);
        if sc & 1 != 0 && tx & 32 != 0 {
            a += 0x400;
        }
        if sc & 2 != 0 && ty & 32 != 0 {
            a += if sc & 1 != 0 { 0x800 } else { 0x400 };
        }
        self.vram[a & 0x7fff]
    }

    /// Colour number of a dot of the tile at word `at`.
    fn pixel(&self, at: usize, x: usize, y: usize, bpp: usize) -> u8 {
        let mut c = 0;
        for plane in 0..bpp / 2 {
            let w = self.vram[(at + plane * 8 + y) & 0x7fff];
            let bit = 7 - x;
            c |= ((w >> bit & 1) as u8 | (w >> (bit + 8) & 1) as u8 * 2) << (2 * plane);
        }
        c
    }

    fn direct_colour(c: u8, palette: u16) -> u16 {
        let c = c as u16;
        let r = (c & 7) << 2 | (palette & 1) << 1;
        let g = (c >> 3 & 7) << 2 | (palette & 2);
        let b = (c >> 6) << 3 | (palette & 4);
        r | g << 5 | b << 10
    }

    /// One line of a tiled background. `z` holds the depth of each priority.
    fn background(&self, bg: usize, line: usize, bpp: usize, z: [u8; 2], columns: Range<usize>, out: &mut [Dot]) {
        let mode = self.bgmode & 7;
        let hires = self.hires();
        let big = self.bgmode >> (4 + bg) & 1 != 0;
        let tiles = (self.bg_tiles[bg / 2] >> (4 * (bg & 1)) & 15) as usize * 0x1000;
        let mosaic = self.mosaic >> bg & 1 != 0;
        let size = if mosaic { (self.mosaic >> 4) as usize + 1 } else { 1 };
        let mut y = line - (line - 1) % size;
        if hires && self.interlaced() {
            y = 2 * y + (self.field && !mosaic) as usize;
        }
        let offsets = matches!(mode, 2 | 4 | 6) && bg < 2;
        for n in columns {
            let n_used = n - n % if mosaic { size << hires as usize } else { 1 };
            let screen = n_used >> hires as usize;
            let mut hofs = (self.hofs[bg] as usize) & 0x3ff;
            let mut vofs = (self.vofs[bg] as usize) & 0x3ff;
            // Some modes take new scroll positions for each column of tiles
            // from the map of BG3. The first column keeps its own.
            let column = screen + (hofs & 7);
            if offsets && column >= 8 {
                let x = (column & !7) - 8 + (self.hofs[2] as usize & !7);
                let at = |y: usize| self.map_entry(2, x, y, self.bgmode & 0x40 != 0, self.bgmode & 0x40 != 0);
                let first = at(self.vofs[2] as usize);
                let (h, v) = if mode != 4 {
                    (first, at(self.vofs[2] as usize + 8))
                } else if first & 0x8000 == 0 {
                    (first, 0)
                } else {
                    (0, first)
                };
                let valid = 0x2000u16 << bg;
                if h & valid != 0 {
                    hofs = (h as usize & 0x3f8) | hofs & 7;
                }
                if v & valid != 0 {
                    vofs = v as usize & 0x3ff;
                }
            }
            let x = n_used + (hofs << hires as usize);
            let y = y + vofs;
            let entry = self.map_entry(bg, x >> hires as usize, y, big, big);
            let (width, height) = (if big || hires { 16 } else { 8 }, if big { 16 } else { 8 });
            let (mut tx, mut ty) = (x % width, y % height);
            if entry & 0x4000 != 0 {
                tx = width - 1 - tx;
            }
            if entry & 0x8000 != 0 {
                ty = height - 1 - ty;
            }
            let tile = ((entry & 0x3ff) as usize + tx / 8 + ty / 8 * 16) & 0x3ff;
            let c = self.pixel(tiles + tile * 4 * bpp, tx % 8, ty % 8, bpp);
            if c == 0 {
                continue;
            }
            let palette = entry >> 10 & 7;
            let base = if mode == 0 { bg * 32 } else { 0 };
            let index = if bpp == 8 { c } else { (base + (palette as usize) * (1 << bpp) + c as usize) as u8 };
            let direct = bpp == 8 && self.cgwsel & 1 != 0;
            let colour = if direct { Self::direct_colour(c, palette) } else { self.cgram[index as usize] };
            out[n] = Dot { colour, index, z: z[(entry >> 13 & 1) as usize], layer: bg as u8, math: true };
        }
    }

    /// One line of the rotated background of mode 7.
    fn mode7(&self, bg: usize, line: usize, z: [u8; 2], columns: Range<usize>, out: &mut [Dot]) {
        let extended = bg == 1;
        let signed13 = |v: u16| ((v << 3) as i16 >> 3) as i32;
        let [a, b, c, d] = self.m7.map(|v| v as i16 as i32);
        let (cx, cy) = (signed13(self.m7x), signed13(self.m7y));
        let clip = |v: i32| if v & 0x2000 != 0 { v | !1023 } else { v & 1023 };
        let h = clip(signed13(self.m7hofs) - cx);
        let v = clip(signed13(self.m7vofs) - cy);
        let size = if self.mosaic >> bg & 1 != 0 { (self.mosaic >> 4) as usize + 1 } else { 1 };
        let y = line - (line - 1) % size;
        let y = if self.m7sel & 2 != 0 { 255 - y as i32 } else { y as i32 };
        let x0 = ((a * h) & !63) + ((b * v) & !63) + ((b * y) & !63) + (cx << 8);
        let y0 = ((c * h) & !63) + ((d * v) & !63) + ((d * y) & !63) + (cy << 8);
        for n in columns {
            let x = n - n % size;
            let x = if self.m7sel & 1 != 0 { 255 - x as i32 } else { x as i32 };
            let (mut px, mut py) = ((x0 + a * x) >> 8, (y0 + c * x) >> 8);
            let mut tile = None;
            if (px | py) & !1023 != 0 {
                match self.m7sel >> 6 {
                    2 => continue,
                    3 => tile = Some(0),
                    _ => {}
                }
                px &= 1023;
                py &= 1023;
            }
            let tile = tile.unwrap_or_else(|| self.vram[(py as usize / 8 * 128 + px as usize / 8) & 0x3fff] as u8);
            let colour = (self.vram[tile as usize * 64 + (py & 7) as usize * 8 + (px & 7) as usize] >> 8) as u8;
            let (colour, high) = if extended { (colour & 0x7f, colour >> 7) } else { (colour, 0) };
            if colour == 0 {
                continue;
            }
            let value = if self.cgwsel & 1 != 0 && !extended {
                Self::direct_colour(colour, 0)
            } else {
                self.cgram[colour as usize]
            };
            out[n] = Dot { colour: value, index: colour, z: z[high as usize], layer: bg as u8, math: true };
        }
    }

    /// Find the sprite tiles of a line, for as many as the hardware has time
    /// for. Each is a word: the column plus 8, then from bit 9 on whether it is
    /// mirrored, the palette, the priority and the place of its row.
    fn evaluate(&mut self, line: usize) {
        self.tile_count = 0;
        if self.blank() {
            return;
        }
        const SIZES: [[(usize, usize); 2]; 8] = [
            [(8, 8), (16, 16)],
            [(8, 8), (32, 32)],
            [(8, 8), (64, 64)],
            [(16, 16), (32, 32)],
            [(16, 16), (64, 64)],
            [(32, 32), (64, 64)],
            [(16, 32), (32, 64)],
            [(16, 32), (32, 32)],
        ];
        let row = line - 1;
        // Interlaced sprites have half the height.
        let halved = self.setini & 2 != 0;
        let base = (self.obsel as usize & 7) << 13;
        let second = base + (((self.obsel as usize >> 3 & 3) + 1) << 12);
        let first = if self.rotate { self.oam_address as usize >> 1 & 127 } else { 0 };
        let mut found = [(0, 0, 0, 0, 0); SPRITES];
        let mut count = 0;
        for n in (0..128).map(|n| (first + n) & 127) {
            let high = self.oam[0x200 + n / 4] >> (2 * (n % 4));
            let large = high >> 1 & 1;
            let (width, height) = match SIZES[self.obsel as usize >> 5][large as usize] {
                (16, 32) if halved && large == 0 => (16, 16),
                size => size,
            };
            let x = self.oam[4 * n] as i32 - ((high as i32 & 1) << 8);
            let y = (row.wrapping_sub(self.oam[4 * n + 1] as usize)) & 255;
            if y < height >> halved as usize && (x + width as i32 > 0 || x == -256) {
                if count == SPRITES {
                    self.over[0] = true;
                    break;
                }
                found[count] = (n, x, y, width, height);
                count += 1;
            }
        }
        // The last tiles are fetched first, so what there is no time for is of
        // the sprites in front.
        let mut fetched = 0;
        for &(n, x, mut y, width, height) in found[..count].iter().rev() {
            let (tile, attr) = (self.oam[4 * n + 2] as usize, self.oam[4 * n + 3] as usize);
            let flipped = attr & 0x80 != 0;
            if halved {
                y *= 2;
            }
            if flipped {
                // Tall sprites are flipped as two squares.
                y = if height == width {
                    height - 1 - y
                } else if y < width {
                    width - 1 - y
                } else {
                    width + (width - 1) - (y - width)
                };
            }
            if halved && self.field {
                y = if flipped { y - 1 } else { y + 1 };
            }
            let table = if attr & 1 != 0 { second } else { base };
            let mirrored = attr >> 6 & 1;
            for tx in 0..width / 8 {
                let sx = x + 8 * tx as i32;
                let visible = sx > -8 && sx < 256;
                // One at -256 takes its time though nothing of it shows.
                if !visible && x != -256 {
                    continue;
                }
                if fetched == TILES {
                    self.over[1] = true;
                    return;
                }
                fetched += 1;
                if !visible {
                    continue;
                }
                let tx = if mirrored != 0 { width / 8 - 1 - tx } else { tx };
                let cell = ((tile >> 4) + y / 8 & 15) << 4 | (tile + tx) & 15;
                let place = (table + cell * 16 + y % 8) & 0x7fff;
                let look = mirrored | (attr >> 1 & 7) << 1 | (attr >> 4 & 3) << 4;
                self.tiles[self.tile_count] = ((sx + 8) as usize | look << 9 | place << 15) as u32;
                self.tile_count += 1;
            }
        }
    }

    /// Put the sprites of the line into some of its columns. `z` holds the
    /// depth of each priority.
    fn sprites(&self, z: [u8; 4], columns: Range<usize>, out: &mut [Dot]) {
        for &t in &self.tiles[..self.tile_count] {
            let left = (t & 511) as i32 - 8;
            let [low, high] = [0, 8].map(|n| self.vram[(t >> 15) as usize + n & 0x7fff]);
            let palette = (t >> 10 & 7) as u8;
            for dx in 0..8 {
                let x = left + dx;
                if x < columns.start as i32 || x >= columns.end as i32 {
                    continue;
                }
                let bit = if t & 0x200 != 0 { dx } else { 7 - dx };
                let two = |w: u16| (w >> bit & 1 | (w >> (bit + 8) & 1) << 1) as u8;
                let c = two(low) | two(high) << 2;
                if c != 0 {
                    let index = 128 + palette * 16 + c;
                    let z = z[(t >> 13 & 3) as usize];
                    out[x as usize] =
                        Dot { colour: self.cgram[index as usize], index, z, layer: OBJ as u8, math: palette >= 4 };
                }
            }
        }
    }

    /// Hand on what the main and the sub screen show in each of some columns.
    fn compose(&self, line: usize, columns: Range<usize>, mut each: impl FnMut(usize, Dot, Dot)) {
        let mode = self.bgmode & 7;
        let hires = self.hires();
        let dots = columns.start << hires as usize..columns.end << hires as usize;

        // Depths of sprites by priority, and of each background's two.
        let (sprite_z, bg_z): ([u8; 4], [[u8; 2]; 4]) = match mode {
            0 => ([3, 6, 9, 12], [[8, 11], [7, 10], [2, 5], [1, 4]]),
            1 => {
                let third = if self.bgmode & 8 != 0 { 13 } else { 5 };
                ([4, 6, 9, 12], [[8, 11], [7, 10], [3, third], [0, 0]])
            }
            2..=5 => ([2, 4, 6, 8], [[3, 7], [1, 5], [0, 0], [0, 0]]),
            6 => ([1, 3, 4, 6], [[2, 5], [0, 0], [0, 0], [0, 0]]),
            _ => ([2, 4, 6, 7], [[3, 3], [1, 5], [0, 0], [0, 0]]),
        };
        let depths: &[usize] = match mode {
            0 => &[2, 2, 2, 2],
            1 => &[4, 4, 2],
            2 => &[4, 4],
            3 => &[8, 4],
            4 => &[8, 2],
            5 => &[4, 2],
            6 => &[4],
            _ if self.setini & 0x40 != 0 => &[8, 8],
            _ => &[8],
        };

        let used = self.main_layers | self.sub_layers;
        let mut layers = [[Dot::default(); ROW]; 5];
        for (bg, &bpp) in depths.iter().enumerate() {
            if used >> bg & 1 == 0 {
                continue;
            }
            if mode == 7 {
                self.mode7(bg, line, bg_z[bg], dots.clone(), &mut layers[bg]);
            } else {
                self.background(bg, line, bpp, bg_z[bg], dots.clone(), &mut layers[bg]);
            }
        }
        if used >> OBJ & 1 != 0 {
            self.sprites(sprite_z, columns.clone(), &mut layers[OBJ]);
        }

        let hidden: [[bool; WIDTH]; 5] = std::array::from_fn(|n| self.window(n));
        let front = |enabled: u8, windows: u8, column: usize, x: usize| {
            let mut best = Dot { colour: self.cgram[0], index: 0, z: 0, layer: BACKDROP, math: true };
            for n in 0..5 {
                let dot = layers[n][if n == OBJ { x } else { column }];
                if dot.z > best.z && enabled >> n & 1 != 0 && !(windows >> n & 1 != 0 && hidden[n][x]) {
                    best = dot;
                }
            }
            best
        };
        for x in columns {
            let (main_column, sub_column) = if hires { (2 * x + 1, 2 * x) } else { (x, x) };
            let main = front(self.main_layers, self.main_windows, main_column, x);
            each(x, main, front(self.sub_layers, self.sub_windows, sub_column, x));
        }
    }

    /// Which colour the main screen has at a dot.
    fn colour_shown(&self, line: usize, x: usize) -> u8 {
        let mut index = 0;
        self.compose(line, x..x + 1, |_, main, _| index = main.index);
        index
    }

    /// Draw some columns of scanline `line`, counted from 1, into its row of
    /// [`ROW`] pixels `0x00RRGGBB`.
    fn render(&self, line: usize, columns: Range<usize>, out: &mut [u32]) {
        if self.blank() {
            out[2 * columns.start..2 * columns.end].fill(0);
            return;
        }
        let colour_window = self.window(COLOUR);
        let region = |how: u8, x: usize| match how {
            0 => false,
            1 => !colour_window[x],
            2 => colour_window[x],
            _ => true,
        };
        let half_dots = self.half_dots();
        let brightness = (self.inidisp & 15) as u32;
        let (subtract, half) = (self.cgadsub & 0x80 != 0, self.cgadsub & 0x40 != 0);
        self.compose(line, columns, |x, main, sub| {
            let empty = sub.layer == BACKDROP;
            let clipped = region(self.cgwsel >> 6, x);
            let [colour, below] = [main.colour, sub.colour].map(|c| if clipped { 0 } else { c });
            let applies = main.math && self.cgadsub >> main.layer & 1 != 0 && !region(self.cgwsel >> 4 & 3, x);
            let from_sub = self.cgwsel & 2 != 0 && !empty;
            let half = half && !clipped && (from_sub || self.cgwsel & 2 == 0);
            let blend = |c: u16, other: u16| {
                if applies {
                    mix(c, if from_sub { other } else { self.fixed }, subtract, half)
                } else {
                    c
                }
            };
            let right = expand(blend(colour, sub.colour), brightness);
            // The half dot of the sub screen, to which the same applies.
            let left = if half_dots { expand(blend(below, main.colour), brightness) } else { right };
            (out[2 * x], out[2 * x + 1]) = (left, right);
        });
    }
}

fn mix(a: u16, b: u16, subtract: bool, half: bool) -> u16 {
    let mut out = 0;
    for shift in [0, 5, 10] {
        let (x, y) = ((a >> shift & 31) as i32, (b >> shift & 31) as i32);
        let mut v = if subtract { (x - y).max(0) } else { x + y };
        if half {
            v /= 2;
        }
        out |= (v.min(31) as u16) << shift;
    }
    out
}

fn expand(colour: u16, brightness: u32) -> u32 {
    let channel = |shift: u16| {
        let v = (colour >> shift & 31) as u32 * brightness / 15;
        v << 3 | v >> 2
    };
    channel(0) << 16 | channel(5) << 8 | channel(10)
}
