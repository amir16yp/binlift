//! The video display processor, drawing a line at a time.
//!
//! Not modelled: the write queue and its slots, interlaced modes and the
//! Master System mode.

mod hardware;

use hardware::Hardware;

pub const WIDTH: usize = 320;

/// Master clocks per line.
pub const LINE: u64 = 3420;
/// Where in a line its picture ends and the horizontal blank begins.
pub const ACTIVE: u64 = 2560;

/// What a write to the control port asked for.
pub enum Dma {
    /// Words from the CPU's address space, from a byte address.
    Memory { from: u32, words: u32 },
}

pub struct Vdp {
    pub vram: Box<[u8; 0x1_0000]>,
    cram: [u16; 64],
    vsram: [u16; 40],
    pub regs: [u8; 24],
    /// The first half of a command has been written.
    half: bool,
    code: u8,
    addr: u16,
    /// A fill waits for its data.
    fill: bool,
    pub line: u32,
    pub lines: u32,
    /// When the current line began.
    pub line_start: u64,
    /// Whether the line's picture has been drawn.
    pub drawn: bool,
    hcount: i32,
    pub vint: bool,
    pub hint: bool,
    collision: bool,
    overflow: bool,
    pub frame_ready: bool,
    pub pixels: Vec<u32>,
    pub height: usize,
    /// Video memory was written since a line was recorded for the card.
    changed: bool,
    /// The graphics card, if it draws.
    hardware: Option<Box<Hardware>>,
}

/// The eight levels of a colour, as the output stage makes them.
const LEVELS: [u32; 8] = [0, 52, 87, 116, 144, 172, 206, 255];

#[derive(Clone, Copy, Default)]
struct Pixel {
    /// Palette and colour; colour 0 is transparent.
    color: u8,
    high: bool,
}

impl Pixel {
    fn opaque(self) -> bool {
        self.color & 15 != 0
    }
}

impl Vdp {
    pub fn new(pal: bool) -> Vdp {
        let height = if pal { 240 } else { 224 };
        Vdp {
            vram: vec![0; 0x1_0000].into_boxed_slice().try_into().expect("size"),
            cram: [0; 64],
            vsram: [0; 40],
            regs: [0; 24],
            half: false,
            code: 0,
            addr: 0,
            fill: false,
            line: 0,
            lines: if pal { 313 } else { 262 },
            line_start: 0,
            drawn: false,
            hcount: 0,
            vint: false,
            hint: false,
            collision: false,
            overflow: false,
            frame_ready: false,
            pixels: vec![0; WIDTH * height],
            height,
            changed: true,
            hardware: None,
        }
    }

    /// Draw with the graphics card from now on. Returns its name.
    pub fn use_hardware(&mut self) -> Result<&'static str, String> {
        self.hardware = Some(Box::new(Hardware::new()?));
        Ok(lift_gpu::Rasterizer::adapter().unwrap_or("the graphics card"))
    }

    /// Complete the lines of `pixels` that the graphics card has yet to draw.
    pub fn complete(&mut self) {
        if let Some(h) = &mut self.hardware {
            h.draw(&mut self.pixels);
        }
    }

    fn visible(&self) -> u32 {
        if self.regs[1] & 8 != 0 {
            240
        } else {
            224
        }
    }

    fn h40(&self) -> bool {
        self.regs[12] & 1 != 0
    }

    pub fn vblank(&self) -> bool {
        self.line >= self.visible() || self.regs[1] & 0x40 == 0
    }

    /// The level of the interrupt requested, if one is.
    pub fn interrupt(&self) -> u8 {
        if self.vint && self.regs[1] & 0x20 != 0 {
            6
        } else if self.hint && self.regs[0] & 0x10 != 0 {
            4
        } else {
            0
        }
    }

    pub fn acknowledge(&mut self, level: u8) {
        match level {
            6 => self.vint = false,
            4 => self.hint = false,
            _ => {}
        }
    }

    pub fn next_event(&self) -> u64 {
        self.line_start + if self.drawn { LINE } else { ACTIVE }
    }

    /// Do everything due by `now`. True if a vertical blank began.
    pub fn sync(&mut self, now: u64) -> bool {
        let mut blanked = false;
        while self.next_event() <= now {
            if self.drawn {
                self.line_start += LINE;
                self.drawn = false;
                self.line = (self.line + 1) % self.lines;
                if self.line == self.visible() {
                    self.vint = true;
                    self.frame_ready = true;
                    blanked = true;
                }
            } else {
                self.drawn = true;
                if (self.line as usize) < self.height {
                    self.draw(self.line as usize);
                }
                if self.line <= self.visible() {
                    self.hcount -= 1;
                    if self.hcount < 0 {
                        self.hcount = self.regs[10] as i32;
                        self.hint = true;
                    }
                } else {
                    self.hcount = self.regs[10] as i32;
                }
            }
        }
        blanked
    }

    pub fn status(&mut self, now: u64, pal: bool) -> u16 {
        self.half = false;
        let hblank = now.saturating_sub(self.line_start) >= ACTIVE;
        let v = 0x3400
            | 0x0200
            | (self.vint as u16) << 7
            | (self.overflow as u16) << 6
            | (self.collision as u16) << 5
            | (self.vblank() as u16) << 3
            | (hblank as u16) << 2
            | pal as u16;
        (self.collision, self.overflow) = (false, false);
        v
    }

    /// The line and place in it that the beam is at.
    pub fn counter(&self, now: u64) -> u16 {
        // The counters skip over the blanks to end at $ff.
        let (last, total) = match (self.lines, self.visible()) {
            (262, _) => (0xea, 262),
            (_, 240) => (0x10a, 313),
            _ => (0x102, 313),
        };
        let v = if self.line <= last { self.line } else { self.line.wrapping_sub(total - 256) };
        let dot = now.saturating_sub(self.line_start).min(LINE - 1);
        let (count, jump, skip) = if self.h40() { (210, 0xb6, 0xe4 - 0xb7) } else { (171, 0x93, 0xe9 - 0x94) };
        let h = (dot * count / LINE) as u32;
        let h = if h > jump { h + skip } else { h };
        ((v & 0xff) << 8 | h & 0xff) as u16
    }

    /// A write to the control port. Returns a transfer that needs the CPU's
    /// memory.
    pub fn control(&mut self, v: u16) -> Option<Dma> {
        // It may start a copy within video memory.
        self.changed |= self.half;
        if !self.half {
            if v & 0xc000 == 0x8000 {
                let n = (v >> 8 & 0x1f) as usize;
                if let Some(r) = self.regs.get_mut(n) {
                    *r = v as u8;
                }
                self.code = 0;
                return None;
            }
            self.half = true;
            self.code = self.code & 0x3c | (v >> 14) as u8;
            self.addr = self.addr & 0xc000 | v & 0x3fff;
            return None;
        }
        self.half = false;
        self.code = self.code & 3 | (v >> 2 & 0x3c) as u8;
        self.addr = self.addr & 0x3fff | v << 14;
        if self.code & 0x20 == 0 || self.regs[1] & 0x10 == 0 {
            return None;
        }
        match self.regs[23] >> 6 {
            0 | 1 => {
                let from = (self.source() | (self.regs[23] as u32 & 0x7f) << 16) << 1;
                Some(Dma::Memory { from, words: self.length() })
            }
            2 => {
                self.fill = true;
                None
            }
            _ => {
                let mut from = self.source() as u16;
                for _ in 0..self.length() {
                    self.vram[self.addr as usize ^ 1] = self.vram[from as usize ^ 1];
                    from = from.wrapping_add(1);
                    self.step();
                }
                self.finish(from as u32);
                None
            }
        }
    }

    fn length(&self) -> u32 {
        match u16::from_le_bytes([self.regs[19], self.regs[20]]) {
            0 => 0x1_0000,
            n => n as u32,
        }
    }

    fn source(&self) -> u32 {
        u16::from_le_bytes([self.regs[21], self.regs[22]]) as u32
    }

    /// Leave the registers of a transfer as the hardware does.
    pub fn finish(&mut self, source: u32) {
        [self.regs[21], self.regs[22]] = (source as u16).to_le_bytes();
        [self.regs[19], self.regs[20]] = [0, 0];
    }

    fn step(&mut self) {
        self.addr = self.addr.wrapping_add(self.regs[15] as u16);
    }

    fn put(&mut self, v: u16) {
        match self.code & 0xf {
            1 => {
                // At an odd address the bytes arrive swapped.
                let v = if self.addr & 1 != 0 { v.swap_bytes() } else { v };
                let a = self.addr as usize & 0xfffe;
                self.vram[a..a + 2].copy_from_slice(&v.to_be_bytes());
            }
            3 => self.cram[self.addr as usize >> 1 & 63] = v,
            5 => {
                if let Some(s) = self.vsram.get_mut(self.addr as usize >> 1 & 63) {
                    *s = v & 0x7ff;
                }
            }
            _ => {}
        }
        self.step();
    }

    pub fn write_data(&mut self, v: u16) {
        self.changed = true;
        self.half = false;
        self.put(v);
        if std::mem::take(&mut self.fill) {
            let byte = (v >> 8) as u8;
            for _ in 0..self.length() {
                if self.code & 0xf == 1 {
                    self.vram[self.addr as usize ^ 1] = byte;
                    self.step();
                } else {
                    self.put(v);
                }
            }
            self.finish(self.source().wrapping_add(self.length()));
        }
    }

    pub fn read_data(&mut self) -> u16 {
        self.half = false;
        let v = match self.code & 0xf {
            0 => {
                let a = self.addr as usize & 0xfffe;
                u16::from_be_bytes([self.vram[a], self.vram[a + 1]])
            }
            8 => self.cram[self.addr as usize >> 1 & 63],
            4 => self.vsram.get(self.addr as usize >> 1 & 63).copied().unwrap_or(0),
            _ => 0,
        };
        self.step();
        v
    }

    fn word(&self, at: usize) -> u16 {
        u16::from_be_bytes([self.vram[at & 0xffff], self.vram[(at + 1) & 0xffff]])
    }

    /// Colour `x` of row `y` of a tile.
    fn dot(&self, tile: usize, x: usize, y: usize) -> u8 {
        let byte = self.vram[(tile * 32 + y * 4 + x / 2) & 0xffff];
        if x & 1 == 0 {
            byte >> 4
        } else {
            byte & 15
        }
    }

    /// The pixel of a name table entry, at `x`, `y` within its cell.
    fn cell(&self, entry: u16, x: usize, y: usize) -> Pixel {
        let x = if entry & 0x0800 != 0 { 7 - x } else { x };
        let y = if entry & 0x1000 != 0 { 7 - y } else { y };
        let color = self.dot((entry & 0x7ff) as usize, x, y);
        Pixel { color: color | ((entry >> 13 & 3) as u8) << 4, high: entry & 0x8000 != 0 }
    }

    /// One scrolled line of plane A (`which` 0) or B (1).
    fn plane(&self, which: usize, line: usize, width: usize, out: &mut [Pixel; WIDTH]) {
        let base = match which {
            0 => (self.regs[2] as usize & 0x38) << 10,
            _ => (self.regs[4] as usize & 7) << 13,
        };
        let size = |bits: u8| match bits & 3 {
            0 => 32,
            1 => 64,
            3 => 128,
            _ => 32,
        };
        let (across, down) = (size(self.regs[16]), size(self.regs[16] >> 4));
        let table = (self.regs[13] as usize & 0x3f) << 10;
        let entry = match self.regs[11] & 3 {
            0 => 0,
            1 => line & 7,
            2 => line & !7,
            _ => line,
        };
        let scroll = self.word(table + entry * 4 + which * 2) as usize & 0x3ff;
        for (x, pixel) in out.iter_mut().enumerate().take(width) {
            let vscroll =
                if self.regs[11] & 4 != 0 { self.vsram[(x / 16 * 2 + which).min(39)] } else { self.vsram[which] };
            let px = (x + across * 8 * 4 - scroll) % (across * 8);
            let py = (line + vscroll as usize) % (down * 8);
            let at = base + ((py / 8) * across + px / 8) * 2;
            *pixel = self.cell(self.word(at), px % 8, py % 8);
        }
    }

    /// The columns of the line that show the window instead of plane A.
    fn window(&self, line: usize, width: usize) -> std::ops::Range<usize> {
        let (h, v) = (self.regs[17], self.regs[18]);
        let row = (v as usize & 0x1f) * 8;
        let below = v & 0x80 != 0;
        if (below && line >= row) || (!below && line < row) {
            return 0..width;
        }
        let column = ((h as usize & 0x1f) * 16).min(width);
        if h & 0x80 != 0 {
            column..width
        } else {
            0..column
        }
    }

    fn sprites(&mut self, line: usize, width: usize, out: &mut [Pixel; WIDTH]) {
        let h40 = self.h40();
        let table = (self.regs[5] as usize & if h40 { 0x7e } else { 0x7f }) << 9;
        let (total, per_line) = if h40 { (80, 20) } else { (64, 16) };
        let (mut index, mut found, mut dots, mut seen) = (0, 0, 0, false);
        for _ in 0..total {
            let at = table + index * 8;
            let y = (self.word(at) & 0x3ff) as i32 - 128;
            let shape = self.vram[(at + 2) & 0xffff];
            let link = (self.vram[(at + 3) & 0xffff] & 0x7f) as usize;
            let (cells_x, cells_y) = ((shape >> 2 & 3) as usize + 1, (shape & 3) as usize + 1);
            let row = line as i32 - y;
            if (0..cells_y as i32 * 8).contains(&row) {
                found += 1;
                if found > per_line {
                    self.overflow = true;
                    break;
                }
                let attr = self.word(at + 4);
                let raw_x = self.word(at + 6) & 0x1ff;
                // A sprite at the left edge of the plane hides those after it.
                if raw_x == 0 && seen {
                    break;
                }
                seen |= raw_x != 0;
                let x = raw_x as i32 - 128;
                let row = if attr & 0x1000 != 0 { cells_y * 8 - 1 - row as usize } else { row as usize };
                for column in 0..cells_x * 8 {
                    if dots >= width {
                        self.overflow = true;
                        break;
                    }
                    dots += 1;
                    let sx = x + column as i32;
                    if !(0..width as i32).contains(&sx) {
                        continue;
                    }
                    let column = if attr & 0x0800 != 0 { cells_x * 8 - 1 - column } else { column };
                    // Tiles run down the columns.
                    let tile = (attr & 0x7ff) as usize + column / 8 * cells_y + row / 8;
                    let color = self.dot(tile, column % 8, row % 8);
                    if color == 0 {
                        continue;
                    }
                    let slot = &mut out[sx as usize];
                    if slot.opaque() {
                        self.collision = true;
                    } else {
                        *slot = Pixel { color: color | ((attr >> 13 & 3) as u8) << 4, high: attr & 0x8000 != 0 };
                    }
                }
            }
            index = link;
            if index == 0 || index >= total {
                break;
            }
        }
    }

    /// A colour at normal (1), half (0) or raised (2) brightness.
    fn rgb(&self, color: u8, light: u8) -> u32 {
        let c = self.cram[color as usize & 63];
        let channel = |shift: u16| {
            let v = LEVELS[(c >> shift & 7) as usize];
            match light {
                0 => v / 2,
                1 => v,
                _ => v / 2 + 128,
            }
        };
        channel(1) << 16 | channel(5) << 8 | channel(9)
    }

    fn draw(&mut self, line: usize) {
        let width = if self.h40() { 320 } else { 256 };
        let background = self.regs[7] & 63;
        let shown = self.regs[1] & 0x40 != 0 && line < self.visible() as usize;
        if let Some(mut h) = self.hardware.take() {
            h.line(self, line, shown);
            self.changed = false;
            self.hardware = Some(h);
            // The program can read what the sprites did.
            if shown {
                self.sprites(line, width, &mut [Pixel::default(); WIDTH]);
            }
            return;
        }
        let mut row = [0; WIDTH];
        if shown {
            let mut a = [Pixel::default(); WIDTH];
            let mut b = [Pixel::default(); WIDTH];
            let mut s = [Pixel::default(); WIDTH];
            self.plane(0, line, width, &mut a);
            self.plane(1, line, width, &mut b);
            let base = (self.regs[3] as usize & if width == 320 { 0x3c } else { 0x3e }) << 10;
            let across = if width == 320 { 64 } else { 32 };
            for x in self.window(line, width) {
                let at = base + (line / 8 * across + x / 8) * 2;
                a[x] = self.cell(self.word(at), x % 8, line % 8);
            }
            self.sprites(line, width, &mut s);
            let effects = self.regs[12] & 8 != 0;
            for x in 0..width {
                let (a, b, mut s) = (a[x], b[x], s[x]);
                let mut light = if effects && !(a.high || b.high) { 0 } else { 1 };
                // Colours 62 and 63 of sprites change what is below instead.
                if effects && (s.color == 0x3e || s.color == 0x3f) {
                    let under = if s.color == 0x3e { light + 1 } else { 0 };
                    light = under;
                    s = Pixel::default();
                } else if effects && (s.high && s.opaque() || s.color & 15 == 14) {
                    light = 1;
                }
                let order = [(s, true), (a, true), (b, true), (s, false), (a, false), (b, false)];
                let top = order.into_iter().find(|(p, high)| p.opaque() && p.high == *high);
                row[x] = self.rgb(top.map_or(background, |t| t.0.color), light);
            }
        } else {
            row[..width].fill(self.rgb(background, 1));
        }
        // The narrow mode fills the same width of a television.
        let out = &mut self.pixels[line * WIDTH..(line + 1) * WIDTH];
        for (x, p) in out.iter_mut().enumerate() {
            *p = row[x * width / WIDTH];
        }
    }
}
