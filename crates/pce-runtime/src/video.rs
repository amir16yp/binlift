//! The video chip (VDC, HuC6270) and the colour encoder (VCE, HuC6260).
//!
//! A line is drawn at once when its picture begins, with the registers as they
//! are then. The line counter moves on when the picture part of a line ends,
//! so an interrupt handler has the time until the next one starts to change
//! them, as on the hardware. Known approximations: DMA is instantaneous, and
//! accesses to video memory never have to wait.

/// Output size: half the finest dots horizontally, every line twice.
pub const WIDTH: usize = 512;
pub const HEIGHT: usize = 480;
const ROWS: u32 = HEIGHT as u32 / 2;
/// The line shown at the top.
const FIRST_LINE: u32 = 20;
/// CPU clocks per line. The colour encoder's own clock is three times as fast.
pub const LINE: u64 = 455;

// Registers.
const MAWR: usize = 0;
const MARR: usize = 1;
const VRAM: usize = 2;
const CR: usize = 5;
const RCR: usize = 6;
const BXR: usize = 7;
const BYR: usize = 8;
const MWR: usize = 9;
const HSR: usize = 10;
const HDR: usize = 11;
const VPR: usize = 12;
const VDW: usize = 13;
const DCR: usize = 15;
const SOUR: usize = 16;
const DESR: usize = 17;
const LENR: usize = 18;
const DVSSR: usize = 19;

// Status bits.
const COLLISION: u8 = 1;
const OVERFLOW: u8 = 2;
const RASTER: u8 = 4;
const SPRITES_COPIED: u8 = 8;
const BLOCK_COPIED: u8 = 16;
const BLANK: u8 = 32;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Before the picture part of the line.
    Start,
    Picture,
    End,
}

pub struct Video {
    vram: Vec<u16>,
    /// The sprite table, which is copied from video memory once per frame.
    sprites: [u16; 256],
    regs: [u16; 32],
    select: usize,
    status: u8,
    read_buffer: u16,
    low: u8,
    copy_sprites: bool,
    /// Lines until the end of that copy is reported.
    copy_ends: Option<u8>,
    bg_y: u16,
    line: u32,
    raster: u16,
    phase: Phase,
    line_start: u64,
    /// When the phase ends.
    next: u64,

    palette: [u16; 512],
    colour: usize,
    encoder: u8,

    pub pixels: Vec<u32>,
    pub frame_done: bool,
}

fn rgb(v: u16) -> u32 {
    let level = |n: u16| (v >> n & 7) as u32 * 255 / 7;
    level(3) << 16 | level(6) << 8 | level(0)
}

impl Video {
    pub fn new() -> Video {
        let mut regs = [0; 32];
        // As most programs set it up.
        (regs[HSR], regs[HDR], regs[VPR], regs[VDW]) = (0x0202, 0x031f, 0x0f02, 0xef);
        Video {
            vram: vec![0; 0x8000],
            sprites: [0; 256],
            regs,
            select: 0,
            status: 0,
            read_buffer: 0,
            low: 0,
            copy_sprites: false,
            copy_ends: None,
            bg_y: 0,
            line: 0,
            raster: 0,
            phase: Phase::End,
            line_start: 0,
            next: LINE,
            palette: [0; 512],
            colour: 0,
            encoder: 0,
            pixels: vec![0; WIDTH * HEIGHT],
            frame_done: false,
        }
    }

    /// Encoder clocks per dot.
    fn dot(&self) -> u32 {
        [4, 3, 2, 2][self.encoder as usize & 3]
    }
    fn lines(&self) -> u32 {
        262 + (self.encoder as u32 >> 2 & 1)
    }
    fn picture_width(&self) -> u32 {
        ((self.regs[HDR] as u32 & 0x7f) + 1) * 8
    }
    fn picture_top(&self) -> u32 {
        (self.regs[VPR] as u32 & 31) + 1 + (self.regs[VPR] as u32 >> 8) + 2
    }
    fn picture_height(&self) -> u32 {
        (self.regs[VDW] as u32 & 0x1ff) + 1
    }
    /// Clocks from the start of the line to that of the picture.
    fn picture_start(&self) -> u64 {
        let before = (self.regs[HSR] as u32 & 31) + (self.regs[HSR] as u32 >> 8 & 0x7f) + 2;
        ((before * 8 * self.dot() / 3) as u64).min(200)
    }

    pub fn sync(&mut self, now: u64) {
        while self.next <= now {
            match self.phase {
                Phase::Start => {
                    self.draw_line();
                    self.phase = Phase::Picture;
                    let width = (self.picture_width() * self.dot() / 3) as u64;
                    self.next = self.line_start + (self.picture_start() + width).clamp(201, 440);
                }
                Phase::Picture => {
                    self.end_of_picture();
                    self.phase = Phase::End;
                    self.next = self.line_start + LINE;
                }
                Phase::End => {
                    self.line_start += LINE;
                    self.line += 1;
                    if self.line >= self.lines() {
                        self.line = 0;
                        self.frame_done = true;
                    }
                    self.phase = Phase::Start;
                    self.next = self.line_start + self.picture_start();
                }
            }
        }
    }

    pub fn next_event(&self) -> u64 {
        if self.frame_done {
            0
        } else {
            self.next
        }
    }

    pub fn irq(&self) -> bool {
        self.status != 0
    }

    /// Request an interrupt if the bit of the control register enables it.
    fn request(&mut self, status: u8, register: usize, enable: u16) {
        if self.regs[register] & enable != 0 {
            self.status |= status;
        }
    }

    fn end_of_picture(&mut self) {
        let (next, top) = (self.line + 1, self.picture_top());
        self.raster = if next == top { 0x40 } else { self.raster.wrapping_add(1) };
        if self.raster == self.regs[RCR] & 0x3ff {
            self.request(RASTER, CR, 4);
        }
        if let Some(n) = &mut self.copy_ends {
            *n -= 1;
            if *n == 0 {
                self.copy_ends = None;
                self.request(SPRITES_COPIED, DCR, 1);
            }
        }
        if next == (top + self.picture_height()).min(self.lines()) {
            self.request(BLANK, CR, 8);
            if self.copy_sprites || self.regs[DCR] & 0x10 != 0 {
                self.copy_sprites = false;
                let from = self.regs[DVSSR] as usize;
                self.sprites = std::array::from_fn(|n| self.vram[(from + n) & 0x7fff]);
                self.copy_ends = Some(4);
            }
        }
    }

    fn draw_line(&mut self) {
        let row = self.line.checked_sub(self.picture_top()).filter(|r| *r < self.picture_height());
        let mut dots = [0x100u16; 1024];
        let width = self.picture_width() as usize;
        if let Some(row) = row {
            self.bg_y = if row == 0 { self.regs[BYR] } else { self.bg_y.wrapping_add(1) };
            if self.regs[CR] & 0xc0 != 0 {
                dots[..width].fill(0);
            }
            if self.regs[CR] & 0x80 != 0 {
                self.draw_background(&mut dots[..width]);
            }
            if self.regs[CR] & 0x40 != 0 {
                self.draw_sprites(row as i32, &mut dots[..width]);
            }
        }
        let Some(y) = self.line.checked_sub(FIRST_LINE).filter(|y| *y < ROWS) else { return };
        // The picture is in the middle, whatever its width.
        let (dot, border) = (self.dot() as i32, (2 * WIDTH as i32 - width as i32 * self.dot() as i32) / 2);
        let at = y as usize * 2 * WIDTH;
        for x in 0..WIDTH {
            let n = (2 * x as i32 - border).div_euclid(dot);
            let inside = row.is_some() && (0..width as i32).contains(&n);
            let c = if inside { dots[n as usize] } else { 0x100 };
            self.pixels[at + x] = rgb(self.palette[c as usize]);
        }
        self.pixels.copy_within(at..at + WIDTH, at + WIDTH);
    }

    fn draw_background(&self, dots: &mut [u16]) {
        let mode = self.regs[MWR];
        let columns = [32, 64, 128, 128][mode as usize >> 4 & 3];
        let rows = if mode & 0x40 != 0 { 64 } else { 32 };
        let y = self.bg_y as usize;
        let map = (y / 8 % rows) * columns;
        for (n, d) in dots.iter_mut().enumerate() {
            let x = n + self.regs[BXR] as usize;
            let entry = self.vram[map + x / 8 % columns];
            let tile = (entry as usize & 0xfff) * 16 + y % 8;
            let bit = 7 - x % 8;
            let plane = |a: usize| {
                let w = self.vram[a & 0x7fff];
                w >> bit & 1 | (w >> (8 + bit) & 1) << 1
            };
            let c = plane(tile) | plane(tile + 8) << 2;
            if c != 0 {
                *d = entry >> 12 << 4 | c;
            }
        }
    }

    fn draw_sprites(&mut self, row: i32, dots: &mut [u16]) {
        // Which sprite each dot belongs to. The first one wins, even if it is
        // then hidden behind the background.
        let mut owner = [0xffu8; 1024];
        let mut cells = 0;
        for n in 0..64 {
            let [y, x, pattern, flags]: [u16; 4] = self.sprites[n * 4..][..4].try_into().unwrap();
            let height = [16, 32, 64, 64][flags as usize >> 12 & 3];
            let mut dy = row - ((y as i32 & 0x3ff) - 64);
            if !(0..height).contains(&dy) {
                continue;
            }
            if flags & 0x8000 != 0 {
                dy = height - 1 - dy;
            }
            let columns = 1 + (flags as i32 >> 8 & 1);
            let ignored = (columns - 1) | [0, 2, 6, 6][flags as usize >> 12 & 3];
            let pattern = (pattern as i32 >> 1 & 0x3ff) & !ignored;
            let left = (x as i32 & 0x3ff) - 32;
            for column in 0..columns {
                cells += 1;
                if cells > 16 {
                    self.request(OVERFLOW, CR, 2);
                    return;
                }
                let flip = flags & 0x800 != 0;
                let source = if flip { columns - 1 - column } else { column };
                let cell = (pattern + source + dy / 16 * 2) as usize * 64 + dy as usize % 16;
                let planes: [u16; 4] = std::array::from_fn(|p| self.vram[(cell + p * 16) & 0x7fff]);
                for px in 0..16 {
                    let bit = if flip { px } else { 15 - px };
                    let c = (0..4).fold(0, |c, p| c | (planes[p] >> bit & 1) << p);
                    let at = left + column * 16 + px;
                    if c == 0 || !(0..dots.len() as i32).contains(&at) {
                        continue;
                    }
                    let at = at as usize;
                    if owner[at] != 0xff {
                        if owner[at] == 0 {
                            self.request(COLLISION, CR, 1);
                        }
                        continue;
                    }
                    owner[at] = n as u8;
                    if flags & 0x80 != 0 || dots[at] == 0 {
                        dots[at] = 0x100 | (flags & 15) << 4 | c;
                    }
                }
            }
        }
    }

    fn step(&self) -> u16 {
        [1, 32, 64, 128][self.regs[CR] as usize >> 11 & 3]
    }

    fn fill_read_buffer(&mut self) {
        self.read_buffer = self.vram[self.regs[MARR] as usize & 0x7fff];
    }

    /// Ports: 0 selects a register or gives the status, 2 and 3 are the halves
    /// of the register's value.
    pub fn read(&mut self, port: u16) -> u8 {
        match port & 3 {
            0 => std::mem::take(&mut self.status),
            2 => self.read_buffer as u8,
            3 => {
                let v = (self.read_buffer >> 8) as u8;
                if self.select == VRAM {
                    self.regs[MARR] = self.regs[MARR].wrapping_add(self.step());
                    self.fill_read_buffer();
                }
                v
            }
            _ => 0,
        }
    }

    pub fn write(&mut self, port: u16, v: u8) {
        let r = self.select;
        match port & 3 {
            0 => self.select = v as usize & 31,
            2 if r == VRAM => self.low = v,
            3 if r == VRAM => {
                let at = self.regs[MAWR];
                if let Some(w) = self.vram.get_mut(at as usize) {
                    *w = u16::from_le_bytes([self.low, v]);
                }
                self.regs[MAWR] = at.wrapping_add(self.step());
            }
            half @ (2 | 3) => {
                let mut b = self.regs[r].to_le_bytes();
                b[half as usize - 2] = v;
                self.regs[r] = u16::from_le_bytes(b);
                match (r, half) {
                    (MARR, 3) => self.fill_read_buffer(),
                    // The next line shows the one after this.
                    (BYR, _) => self.bg_y = self.regs[BYR],
                    (LENR, 3) => self.copy_block(),
                    (DVSSR, 3) => self.copy_sprites = true,
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn copy_block(&mut self) {
        let direction = |down| if down { u16::MAX } else { 1 };
        let from = direction(self.regs[DCR] & 4 != 0);
        let to = direction(self.regs[DCR] & 8 != 0);
        for _ in 0..=self.regs[LENR] {
            let v = self.vram[self.regs[SOUR] as usize & 0x7fff];
            if let Some(w) = self.vram.get_mut(self.regs[DESR] as usize) {
                *w = v;
            }
            self.regs[SOUR] = self.regs[SOUR].wrapping_add(from);
            self.regs[DESR] = self.regs[DESR].wrapping_add(to);
        }
        self.regs[LENR] = 0xffff;
        self.request(BLOCK_COPIED, DCR, 2);
    }

    pub fn read_encoder(&mut self, port: u16) -> u8 {
        let v = self.palette[self.colour];
        match port & 7 {
            4 => v as u8,
            5 => {
                self.colour = (self.colour + 1) & 0x1ff;
                0xfe | (v >> 8) as u8
            }
            _ => 0xff,
        }
    }

    pub fn write_encoder(&mut self, port: u16, v: u8) {
        match port & 7 {
            0 => self.encoder = v,
            2 => self.colour = self.colour & 0x100 | v as usize,
            3 => self.colour = self.colour & 0xff | (v as usize & 1) << 8,
            4 => self.palette[self.colour] = self.palette[self.colour] & 0x100 | v as u16,
            5 => {
                self.palette[self.colour] = self.palette[self.colour] & 0xff | (v as u16 & 1) << 8;
                self.colour = (self.colour + 1) & 0x1ff;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(v: &mut Video, r: usize, value: u16) {
        v.write(0, r as u8);
        v.write(2, value as u8);
        v.write(3, (value >> 8) as u8);
    }

    #[test]
    fn memory_access_and_copies() {
        let mut v = Video::new();
        set(&mut v, MAWR, 0x100);
        for n in 0..4 {
            set(&mut v, VRAM, 0x1110 + n);
        }
        set(&mut v, CR, 1 << 11);
        set(&mut v, MARR, 0x101);
        v.write(0, VRAM as u8);
        assert_eq!([v.read(2), v.read(3)], [0x11, 0x11]);
        assert_eq!(v.regs[MARR], 0x121, "steps of 32");
        // Backwards onto itself, with an interrupt.
        set(&mut v, DCR, 2 | 4 | 8);
        set(&mut v, SOUR, 0x103);
        set(&mut v, DESR, 0x104);
        assert!(!v.irq());
        set(&mut v, LENR, 3);
        assert_eq!(v.vram[0x100..0x105], [0x1110, 0x1110, 0x1111, 0x1112, 0x1113]);
        assert_eq!((v.read(0), v.irq()), (BLOCK_COPIED, false));
        set(&mut v, MAWR, 0x8000);
        set(&mut v, VRAM, 1);
        assert_eq!(v.vram[0], 0, "there is no memory");
    }

    #[test]
    fn interrupts_come_at_the_end_of_the_picture() {
        let mut v = Video::new();
        set(&mut v, CR, 4 | 8);
        set(&mut v, RCR, 0x40 + 10);
        // Line 10 of the picture is line 30; its predecessor's picture ends
        // 6 + 32 characters of 8 dots of 4/3 clocks into the line.
        let end = 29 * LINE + (6 + 32) * 32 / 3;
        v.sync(end - 1);
        assert_eq!(v.status, 0);
        v.sync(end);
        assert_eq!(v.read(0), RASTER);
        let end = 259 * LINE + (6 + 32) * 32 / 3;
        v.sync(end - 1);
        assert_eq!(v.status, 0);
        v.sync(end);
        assert_eq!(v.read(0), BLANK);
        assert!(!v.frame_done);
        v.sync(262 * LINE);
        assert!(v.frame_done);
    }

    #[test]
    fn sprites_overlap_and_run_out() {
        let mut v = Video::new();
        set(&mut v, CR, 1 | 2 | 0x40);
        // Pattern 1 is solid in plane 0.
        v.vram[64..80].fill(0xffff);
        for n in 0..17 {
            v.sprites[n * 4..][..4].copy_from_slice(&[64, 32 + 8 * n as u16, 2, n as u16 & 15]);
        }
        let mut dots = [0; 256];
        v.draw_sprites(0, &mut dots);
        assert_eq!(v.status, COLLISION | OVERFLOW);
        assert_eq!(dots[..17], [[0x101; 16].as_slice(), &[0x111]].concat());
        assert_eq!((dots[8 * 15 + 15], dots[8 * 16 + 15]), (0x1f1, 0));
        v.status = 0;
        v.sprites[4..].fill(0);
        v.sprites[3] = 0;
        let mut dots = [5; 256];
        v.draw_sprites(3, &mut dots);
        assert_eq!((dots, v.status), ([5; 256], 0), "behind the background");
    }
}
