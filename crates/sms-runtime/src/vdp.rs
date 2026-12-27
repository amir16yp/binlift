//! The video display processor in its mode 4, a line at a time. Times are in
//! CPU cycles.
//!
//! Not implemented: the modes of the TMS9918 it is descended from, and the
//! taller pictures of the Master System II.

mod hardware;

use hardware::Hardware;

pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 192;
/// CPU cycles per line, and lines per picture.
pub const LINE: u64 = 228;
pub const LINES: u64 = 262;

const FRAME_FLAG: u8 = 0x80;
const OVERFLOW: u8 = 0x40;
const COLLISION: u8 = 0x20;

pub struct Vdp {
    vram: Box<[u8; 0x4000]>,
    cram: [u8; 32],
    registers: [u8; 16],
    address: u16,
    /// What the data port is used for, from the top bits of a command.
    code: u8,
    /// The first byte of a command has arrived.
    half: bool,
    buffer: u8,
    status: u8,
    /// The line counter has run out and its interrupt is not yet seen.
    line_pending: bool,
    counter: u8,
    /// Vertical scroll, which only changes between pictures.
    scroll: u8,
    /// Lines started since power-on.
    lines: u64,
    pub pixels: Vec<u32>,
    pub frame_done: bool,
    /// The graphics card, if it draws.
    hardware: Option<Box<Hardware>>,
}

impl Vdp {
    pub fn new() -> Vdp {
        let mut registers = [0; 16];
        // As the firmware leaves them.
        registers[..11].copy_from_slice(&[0x36, 0x80, 0xff, 0xff, 0xff, 0xff, 0xfb, 0, 0, 0, 0xff]);
        Vdp {
            vram: Box::new([0; 0x4000]),
            cram: [0; 32],
            registers,
            address: 0,
            code: 0,
            half: false,
            buffer: 0,
            status: 0,
            line_pending: false,
            counter: 0xff,
            scroll: 0,
            lines: 0,
            pixels: vec![0; WIDTH * HEIGHT],
            frame_done: false,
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

    /// Whether the interrupt line is active.
    pub fn interrupt(&self) -> bool {
        (self.status & FRAME_FLAG != 0 && self.registers[1] & 0x20 != 0)
            || (self.line_pending && self.registers[0] & 0x10 != 0)
    }

    /// When the next line starts.
    pub fn next_event(&self) -> u64 {
        self.lines * LINE
    }

    pub fn sync(&mut self, now: u64) {
        while self.next_event() <= now {
            let line = (self.lines % LINES) as usize;
            self.lines += 1;
            self.start_line(line);
        }
    }

    fn start_line(&mut self, line: usize) {
        if line == 0 {
            self.scroll = self.registers[9];
        }
        if line < HEIGHT {
            self.render(line);
        }
        if line <= HEIGHT {
            if self.counter == 0 {
                self.counter = self.registers[10];
                self.line_pending = true;
            } else {
                self.counter -= 1;
            }
        } else {
            self.counter = self.registers[10];
        }
        if line == HEIGHT {
            self.frame_done = true;
        }
        if line == HEIGHT + 1 {
            self.status |= FRAME_FLAG;
        }
    }

    pub fn read_data(&mut self) -> u8 {
        self.half = false;
        let v = self.buffer;
        self.fill();
        v
    }

    fn fill(&mut self) {
        self.buffer = self.vram[self.address as usize];
        self.advance();
    }

    fn advance(&mut self) {
        self.address = (self.address + 1) & 0x3fff;
    }

    pub fn write_data(&mut self, v: u8) {
        self.half = false;
        self.buffer = v;
        if self.code == 3 {
            self.cram[self.address as usize & 31] = v;
        } else {
            self.vram[self.address as usize] = v;
        }
        self.advance();
    }

    pub fn read_status(&mut self) -> u8 {
        let v = self.status | 0x1f;
        self.status = 0;
        self.line_pending = false;
        self.half = false;
        v
    }

    pub fn write_control(&mut self, v: u8) {
        if !self.half {
            self.half = true;
            self.address = self.address & 0x3f00 | v as u16;
            return;
        }
        self.half = false;
        self.address = self.address & 0xff | (v as u16 & 0x3f) << 8;
        self.code = v >> 6;
        match self.code {
            0 => self.fill(),
            2 => self.registers[(v & 15) as usize] = self.address as u8,
            _ => {}
        }
    }

    /// The V counter skips back, so that it fits a byte.
    pub fn v_counter(&self) -> u8 {
        let line = self.lines.saturating_sub(1) % LINES;
        (if line <= 0xda { line } else { line - 6 }) as u8
    }

    fn colour(&self, n: usize) -> u32 {
        let c = self.cram[n] as u32;
        (c & 3) * 85 << 16 | (c >> 2 & 3) * 85 << 8 | (c >> 4 & 3) * 85
    }

    /// The colour number of a pixel of the pattern row at `at`.
    fn pattern(&self, at: usize, x: usize) -> usize {
        let bit = 7 - x;
        (0..4).fold(0, |v, plane| v | ((self.vram[(at + plane) & 0x3fff] >> bit & 1) as usize) << plane)
    }

    /// The colour of the sprite in each column of line `y`, or 0, noting what the
    /// program can read about them.
    fn sprites(&mut self, y: usize) -> [usize; WIDTH] {
        let [r0, r1, _, _, _, r5, r6, ..] = self.registers;
        let mut sprites = [0usize; WIDTH];
        let table = (r5 as usize & 0x7e) << 7;
        let zoom = (r1 & 1) as usize;
        let tall = r1 & 2 != 0;
        let height = (if tall { 16 } else { 8 }) << zoom;
        let mut found = 0;
        for n in 0..64 {
            let top = self.vram[table + n] as usize;
            if top == 0xd0 {
                break;
            }
            // A sprite starts on the line after its position, and may hang in
            // from above.
            let row = (y + 256 - top - 1) & 0xff;
            if row >= height {
                continue;
            }
            found += 1;
            if found > 8 {
                self.status |= OVERFLOW;
                break;
            }
            let entry = table + 0x80 + 2 * n;
            let left = self.vram[entry] as isize - if r0 & 8 != 0 { 8 } else { 0 };
            let mut tile = self.vram[entry + 1] as usize | if r6 & 4 != 0 { 256 } else { 0 };
            if tall {
                tile &= !1;
            }
            let at = tile * 32 + (row >> zoom) * 4;
            for x in 0..(8 << zoom) {
                let screen = left + x as isize;
                let colour = self.pattern(at, x >> zoom);
                if colour == 0 || !(0..WIDTH as isize).contains(&screen) {
                    continue;
                }
                let slot = &mut sprites[screen as usize];
                if *slot != 0 {
                    self.status |= COLLISION;
                } else {
                    *slot = 16 + colour;
                }
            }
        }
        sprites
    }

    fn render(&mut self, y: usize) {
        if let Some(mut h) = self.hardware.take() {
            h.line(self, y);
            self.hardware = Some(h);
            // The program can read what the sprites did.
            if self.registers[1] & 0x40 != 0 {
                self.sprites(y);
            }
            return;
        }
        let [r0, r1, r2, _, _, _, _, r7, r8, ..] = self.registers;
        let backdrop = 16 + (r7 & 15) as usize;
        if r1 & 0x40 == 0 {
            let c = self.colour(backdrop);
            self.pixels[y * WIDTH..][..WIDTH].fill(c);
            return;
        }
        // Sprite pixels first, earlier sprites in front.
        let sprites = self.sprites(y);

        let names = (r2 as usize & 0x0e) << 10;
        for x in 0..WIDTH {
            // The top two rows and the right eight columns can stand still.
            let across = if r0 & 0x40 != 0 && y < 16 { 0 } else { r8 as usize };
            let down = if r0 & 0x80 != 0 && x >= 192 { 0 } else { self.scroll as usize };
            let (bx, by) = ((x + 256 - across) & 0xff, (y + down) % 224);
            let entry = names + (by / 8 * 32 + bx / 8) * 2;
            let tile = self.vram[entry] as usize | (self.vram[entry + 1] as usize) << 8;
            let row = if tile & 0x400 != 0 { 7 - by % 8 } else { by % 8 };
            let column = if tile & 0x200 != 0 { 7 - bx % 8 } else { bx % 8 };
            let colour = self.pattern((tile & 0x1ff) * 32 + row * 4, column);
            let palette = if tile & 0x800 != 0 { 16 } else { 0 };
            let in_front = tile & 0x1000 != 0 && colour != 0;
            let shown = if r0 & 0x20 != 0 && x < 8 {
                backdrop
            } else if sprites[x] != 0 && !in_front {
                sprites[x]
            } else {
                palette + colour
            };
            self.pixels[y * WIDTH + x] = self.colour(shown);
        }
    }
}
