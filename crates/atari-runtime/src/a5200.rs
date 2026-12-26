//! The Atari 5200: ANTIC, GTIA and POKEY.
//!
//! ANTIC builds the playfield of a line when it starts; GTIA turns it into
//! colours as far as the CPU has got, so colour changes within a line work.

use crate::palette::rgb;
use crate::pokey::Pokey;
use lift_atari::a5200::{Cart, FIRMWARE};
use lift_atari::HEADER;
use lift_runtime::sound::Sample;
use lift_runtime::{Button, Controller, Frame, Inputs, MAX_PLAYERS};
use mos6502_machine::{collect, Bus, Console, Data, MOS6502};

/// 176 colour clocks, two pixels each.
const WIDTH: usize = 352;
const HEIGHT: usize = 240;
const FIRST_LINE: u32 = 8;
const VBLANK: u32 = 248;
const LINES: u32 = 262;
const CYCLES: u64 = 114;
/// The colour clock at the left edge of the picture.
const LEFT: i32 = 40;

pub static CONSOLE: Console = Console {
    controller: Controller {
        id: "atari5200",
        name: "Atari 5200",
        players: {
            use Button::*;
            // Select is Pause, R is Reset, X and Y are * and #, L is 1.
            const EACH: &[Button] = &[Up, Down, Left, Right, A, B, X, Y, L, R, Start, Select];
            &[EACH; MAX_PLAYERS]
        },
    },
    width: WIDTH,
    height: HEIGHT,
    fps: 59.92,
    insert: |data, _| Ok(Box::new(Atari5200::new(data)?)),
    extras: &[],
    cpu: &MOS6502,
};

/// Keypad codes as the keyboard scanner reports them.
const KEYS: [(Button, u8); 6] = [
    (Button::Start, 0x39),
    (Button::Select, 0x31),
    (Button::R, 0x29),
    (Button::X, 0x27),
    (Button::Y, 0x23),
    (Button::L, 0x3f),
];

/// Playfield pixels: background, colours 0-3, and the two of high resolution.
const HIRES: u8 = 5;

/// Lines per row, bytes per line at normal width, for display modes 2-15.
const MODES: [(u8, u16); 16] = [
    (1, 0),
    (1, 0),
    (8, 40),
    (10, 40),
    (8, 40),
    (16, 40),
    (8, 20),
    (16, 20),
    (8, 10),
    (4, 10),
    (4, 20),
    (2, 20),
    (1, 20),
    (2, 40),
    (1, 40),
    (1, 40),
];

struct Antic {
    dmactl: u8,
    chactl: u8,
    dlist: u16,
    hscrol: u8,
    vscrol: u8,
    pmbase: u8,
    chbase: u8,
    nmien: u8,
    nmist: u8,
    /// Current instruction, and lines of it: this one, and the last one.
    ir: u8,
    row: u8,
    end: u8,
    new_row: bool,
    /// Waiting for the vertical blank after a jump.
    waiting: bool,
    scrolled: bool,
    scan: u16,
    bytes: [u8; 48],
}

struct Gtia {
    hposp: [u8; 4],
    hposm: [u8; 4],
    sizep: [u8; 4],
    sizem: u8,
    grafp: [u8; 4],
    grafm: u8,
    /// Players 0-3, playfields 0-3, background.
    colours: [u8; 9],
    prior: u8,
    gractl: u8,
    /// MxPF, PxPF, MxPL, PxPL.
    collisions: [u8; 16],
}

struct Atari5200 {
    ram: Vec<u8>,
    /// $4000-$BFFF with all mirrors, and the firmware.
    rom: Vec<u8>,
    firmware: Vec<u8>,
    canonical: fn(u64) -> u64,
    antic: Antic,
    gtia: Gtia,
    pokey: Pokey,
    inputs: Inputs,
    /// The controller whose keypad and second button POKEY sees.
    selected: usize,
    line: u32,
    /// Start of the line, in cycles.
    start: u64,
    drawn: usize,
    playfield: [u8; WIDTH],
    pixels: Vec<u32>,
    frame_done: bool,
    nmi: bool,
    stall: u32,
}

impl Atari5200 {
    fn new(data: &Data) -> Result<Atari5200, String> {
        let cart = crate::header(data).and_then(Cart::from_header).ok_or("no cartridge description")?;
        let image = collect(data, |a| (a < HEADER).then_some(a as usize));
        let first = data.iter().map(|d| d.0).filter(|a| (0x4000..0xc000).contains(a)).min();
        let first = first.ok_or("the ROM is missing")? as usize;
        if image.len() != 0x1_0000 {
            return Err("the firmware is missing".into());
        }
        let canonical = cart.canonical(0xc000 - first);
        Ok(Atari5200 {
            ram: vec![0; 0x4000],
            rom: (0x4000..0xc000).map(|a| image[canonical(a) as usize]).collect(),
            firmware: image[FIRMWARE as usize..].to_vec(),
            canonical,
            antic: Antic {
                dmactl: 0,
                chactl: 0,
                dlist: 0,
                hscrol: 0,
                vscrol: 0,
                pmbase: 0,
                chbase: 0,
                nmien: 0,
                nmist: 0x1f,
                ir: 0,
                row: 0,
                end: 0,
                new_row: true,
                waiting: true,
                scrolled: false,
                scan: 0,
                bytes: [0; 48],
            },
            gtia: Gtia {
                hposp: [0; 4],
                hposm: [0; 4],
                sizep: [0; 4],
                sizem: 0,
                grafp: [0; 4],
                grafm: 0,
                colours: [0; 9],
                prior: 0,
                gractl: 0,
                collisions: [0; 16],
            },
            pokey: Pokey::new(),
            inputs: Inputs::default(),
            selected: 0,
            line: 0,
            start: 0,
            drawn: 0,
            playfield: [0; WIDTH],
            pixels: vec![0; WIDTH * HEIGHT],
            frame_done: false,
            nmi: false,
            stall: 0,
        })
    }

    /// Show POKEY the keypad of the selected controller.
    fn scan_keys(&mut self) {
        let input = self.inputs[self.selected];
        let key = KEYS.iter().find(|k| input.held(k.0)).map(|k| k.1);
        self.pokey.set_keys(key, input.held(Button::B));
    }

    fn memory(&self, a: u16) -> u8 {
        match a {
            0..=0x3fff => self.ram[a as usize],
            0x4000..=0xbfff => self.rom[a as usize - 0x4000],
            0xf000.. => self.firmware[a as usize & 0x7ff],
            _ => 0xff,
        }
    }

    fn instruction_byte(&mut self) -> u8 {
        let v = self.memory(self.antic.dlist);
        // The counter does not carry out of 1K.
        let d = self.antic.dlist;
        self.antic.dlist = d & 0xfc00 | (d + 1) & 0x3ff;
        self.stall += 1;
        v
    }

    fn next_instruction(&mut self) {
        let ir = self.instruction_byte();
        let scrolls = ir & 15 >= 2 && ir & 0x20 != 0;
        let a = &mut self.antic;
        a.ir = ir;
        (a.row, a.end) = match ir & 15 {
            0 => (0, ir >> 4 & 7),
            1 => (0, 0),
            mode => (0, MODES[mode as usize].0 - 1),
        };
        // The first scrolled row starts late, and the one after the last ends
        // early.
        if scrolls && !a.scrolled {
            a.row = a.vscrol;
        } else if !scrolls && a.scrolled {
            a.end = a.vscrol;
        }
        a.scrolled = scrolls;
        if ir & 15 == 1 || ir & 15 >= 2 && ir & 0x40 != 0 {
            let (lo, hi) = (self.instruction_byte(), self.instruction_byte());
            let to = u16::from_le_bytes([lo, hi]);
            if ir & 15 == 1 {
                self.antic.dlist = to;
                self.antic.waiting = ir & 0x40 != 0;
            } else {
                self.antic.scan = to;
            }
        }
    }

    fn start_line(&mut self) {
        self.drawn = 0;
        self.playfield = [0; WIDTH];
        // Memory refresh takes nine cycles of every line.
        self.stall += 9;
        if self.line == FIRST_LINE {
            self.antic.new_row = true;
            self.antic.waiting = false;
            self.antic.scrolled = false;
        }
        if self.line == VBLANK {
            self.interrupt(0x40);
            return;
        }
        if !(FIRST_LINE..VBLANK).contains(&self.line) {
            return;
        }
        self.player_dma();
        if self.antic.waiting || self.antic.dmactl & 0x20 == 0 && self.antic.new_row {
            return;
        }
        let first = self.antic.new_row;
        if first {
            self.next_instruction();
        }
        self.build_playfield(first);
        let a = &mut self.antic;
        a.new_row = a.row == a.end;
        a.row = (a.row + 1) & 15;
        if a.new_row && a.ir & 0x80 != 0 {
            self.interrupt(0x80);
        }
    }

    fn interrupt(&mut self, kind: u8) {
        self.antic.nmist = kind | 0x1f;
        self.nmi |= self.antic.nmien & kind != 0;
    }

    fn player_dma(&mut self) {
        let (ctl, line) = (self.antic.dmactl, self.line as u16);
        let base = (self.antic.pmbase as u16) << 8;
        let single = ctl & 0x10 != 0;
        let fetch = |area: u16| {
            if single {
                base & 0xf800 | (area << 8) + line
            } else {
                base & 0xfc00 | (area << 7) + line / 2
            }
        };
        // Areas: 3 for the missiles, 4-7 for the players.
        if ctl & 0x0c != 0 {
            self.stall += 1;
            if self.gtia.gractl & 1 != 0 {
                self.gtia.grafm = self.memory(fetch(3));
            }
        }
        if ctl & 8 != 0 {
            self.stall += 4;
            if self.gtia.gractl & 2 != 0 {
                self.gtia.grafp = std::array::from_fn(|n| self.memory(fetch(4 + n as u16)));
            }
        }
    }

    /// Fetch the bytes of a row and decode the current line of it.
    fn build_playfield(&mut self, first: bool) {
        let mode = self.antic.ir & 15;
        let width = self.antic.dmactl & 3;
        if mode < 2 || width == 0 {
            return;
        }
        let normal = MODES[mode as usize].1;
        let scrolled = self.antic.ir & 0x10 != 0;
        // Narrow, normal and wide are 32, 40 and 48 characters of 4 clocks. A
        // scrolled line fetches the next wider one.
        let fetched = if scrolled { (width + 1).min(3) } else { width };
        let units = |w: u8| 24 + 8 * w as u16;
        let count = (normal * units(fetched) / 40) as usize;
        if first {
            for n in 0..count {
                self.antic.bytes[n] = self.memory(self.antic.scan);
                let s = self.antic.scan;
                self.antic.scan = s & 0xf000 | (s + 1) & 0xfff;
            }
            self.stall += count as u32;
        }
        let text = mode < 8;
        if text {
            self.stall += count as u32;
        }

        // Clocks are relative to the left edge of the picture.
        let mut x = (128 - 2 * units(fetched) as i32 - LEFT) * 2;
        if scrolled {
            x += (self.antic.hscrol & 15) as i32 * 2;
        }
        let edge = (128 - 2 * units(width) as i32 - LEFT) * 2;
        let visible = edge.max(0)..(edge + units(width) as i32 * 8).min(WIDTH as i32);
        for n in 0..count {
            let b = self.antic.bytes[n];
            let mut pixels = [0u8; 16];
            let mut len = 8;
            let mut put = |bits: u8, per: u8, size: usize, colour: &dyn Fn(u8) -> u8| {
                let mut at = 0;
                for shift in (0..8 / per).rev() {
                    let v = bits >> (shift * per) & ((1 << per) - 1);
                    if at < 16 {
                        pixels[at..at + size].fill(colour(v));
                    }
                    at += size;
                }
                len = at;
            };
            match mode {
                2 | 3 => {
                    let g = self.glyph(b & 0x7f, if mode == 3 { 10 } else { 8 }, 0xfc);
                    let ctl = self.antic.chactl;
                    let blank = b & 0x80 != 0 && ctl & 1 != 0;
                    let g = if blank { 0 } else { g } ^ if b & 0x80 != 0 && ctl & 2 != 0 { 0xff } else { 0 };
                    put(g, 1, 1, &|v| HIRES + v);
                }
                4 | 5 => {
                    let g = self.glyph(b & 0x7f, 8, 0xfc);
                    put(g, 2, 2, &|v| if v == 3 && b & 0x80 != 0 { 4 } else { v });
                }
                6 | 7 => {
                    let g = self.glyph(b & 0x3f, 8, 0xfe);
                    put(g, 1, 2, &|v| if v == 0 { 0 } else { 1 + (b >> 6) });
                }
                // Few pixels per byte: draw them in place, they exceed `pixels`.
                8..=10 => {
                    let (per, size) = [(2, 8), (1, 4), (2, 4)][mode as usize - 8];
                    let mut at = x;
                    for shift in (0..8 / per).rev() {
                        let v = b >> (shift * per) & ((1 << per) - 1);
                        for p in at..at + size {
                            if visible.contains(&p) {
                                self.playfield[p as usize] = v;
                            }
                        }
                        at += size;
                    }
                    x = at;
                    continue;
                }
                11 | 12 => put(b, 1, 2, &|v| v),
                13 | 14 => put(b, 2, 2, &|v| v),
                _ => put(b, 1, 1, &|v| HIRES + v),
            }
            for (p, c) in (x..).zip(&pixels[..len]) {
                if visible.contains(&p) {
                    self.playfield[p as usize] = *c;
                }
            }
            x += len as i32;
        }
        // Outside of the characters, a high-resolution line is background.
    }

    /// A line of a character.
    fn glyph(&self, c: u8, height: u8, mask: u8) -> u8 {
        let a = &self.antic;
        let mut row = a.row;
        if a.ir & 15 == 5 || a.ir & 15 == 7 {
            row /= 2;
        }
        if height == 10 {
            // Lower case hangs down by two lines.
            let low = c & 0x60 == 0x60;
            if low && row < 2 || !low && row >= 8 {
                return 0;
            }
        }
        row &= 7;
        if a.chactl & 4 != 0 {
            row ^= 7;
        }
        self.memory(((a.chbase & mask) as u16) << 8 | (c as u16) << 3 | row as u16)
    }

    fn draw_to(&mut self, x: usize) {
        if (FIRST_LINE..VBLANK).contains(&self.line) {
            for x in self.drawn..x {
                let c = self.pixel(x);
                self.pixels[(self.line - FIRST_LINE) as usize * WIDTH + x] = rgb(c);
            }
        }
        self.drawn = self.drawn.max(x);
    }

    fn pixel(&mut self, x: usize) -> u8 {
        let g = &mut self.gtia;
        let code = self.playfield[x];
        let clock = (x as i32 >> 1) + LEFT;
        // Which playfield a pixel belongs to, for priority and collisions.
        let field = match code {
            0 | HIRES => 0,
            6 => 3,
            c => c,
        };
        let covers = |bits: u8, count: i32, at: u8, size: u8| {
            let scale = [1, 2, 1, 4][(size & 3) as usize];
            let d = clock - at as i32;
            (0..count * scale).contains(&d) && bits >> (count - 1 - d / scale) & 1 != 0
        };
        let p: [bool; 4] = std::array::from_fn(|n| covers(g.grafp[n], 8, g.hposp[n], g.sizep[n]));
        let m: [bool; 4] = std::array::from_fn(|n| covers(g.grafm >> (2 * n) & 3, 2, g.hposm[n], g.sizem >> (2 * n)));
        if p.contains(&true) || m.contains(&true) {
            let fields = if field == 0 { 0 } else { 1 << (field - 1) };
            let players = (0..4).fold(0, |v, n| v | (p[n] as u8) << n);
            for n in 0..4 {
                if m[n] {
                    g.collisions[n] |= fields;
                    g.collisions[8 + n] |= players;
                }
                if p[n] {
                    g.collisions[4 + n] |= fields;
                    g.collisions[12 + n] |= players & !(1 << n);
                }
            }
        }

        let special = g.prior >> 6;
        let back = if special != 0 && code >= HIRES {
            // The three GTIA modes combine four pixels into one of 16 values.
            let group = x & !3;
            let v = (group..group + 4).fold(0, |v, x| v << 1 | self.playfield.get(x).is_some_and(|c| *c == 6) as u8);
            match special {
                1 => g.colours[8] & 0xf0 | v,
                2 => g.colours[if v < 8 { v as usize } else { 8 }],
                _ => v << 4 | g.colours[8] & 15,
            }
        } else {
            match code {
                0 => g.colours[8],
                HIRES | 6 => g.colours[6],
                c => g.colours[3 + c as usize],
            }
        };

        let fifth = g.prior & 0x10 != 0;
        let shown = |n: usize| p[n] || m[n] && !fifth;
        let above = |pair: usize| match g.prior & 15 {
            p if p & 1 != 0 => true,
            p if p & 2 != 0 => pair == 0 || field == 0,
            p if p & 4 != 0 => field == 0,
            p if p & 8 != 0 => !matches!(field, 1 | 2),
            _ => true,
        };
        let mut colour = back;
        if fifth && m.contains(&true) {
            colour = g.colours[7];
        }
        for pair in [2, 0] {
            let (a, b) = (shown(pair), shown(pair + 1));
            if (a || b) && above(pair / 2) {
                colour = match (a, b) {
                    (true, true) if g.prior & 0x20 != 0 => g.colours[pair] | g.colours[pair + 1],
                    (true, _) => g.colours[pair],
                    _ => g.colours[pair + 1],
                };
            }
        }
        // High-resolution pixels only change the brightness.
        if code == 6 && special == 0 {
            colour = colour & 0xf0 | g.colours[5] & 0x0f;
        }
        colour
    }

    fn write_gtia(&mut self, r: usize, v: u8) {
        let g = &mut self.gtia;
        match r {
            0x00..=0x03 => g.hposp[r] = v,
            0x04..=0x07 => g.hposm[r - 4] = v,
            0x08..=0x0b => g.sizep[r - 8] = v,
            0x0c => g.sizem = v,
            0x0d..=0x10 => g.grafp[r - 0x0d] = v,
            0x11 => g.grafm = v,
            0x12..=0x1a => g.colours[r - 0x12] = v & 0xfe,
            0x1b => g.prior = v,
            0x1d => g.gractl = v,
            0x1e => g.collisions = [0; 16],
            _ => {}
        }
    }

    fn write_antic(&mut self, r: u16, v: u8, now: u64) {
        let a = &mut self.antic;
        match r {
            0 => a.dmactl = v,
            1 => a.chactl = v,
            2 => a.dlist = a.dlist & 0xff00 | v as u16,
            3 => a.dlist = a.dlist & 0xff | (v as u16) << 8,
            4 => a.hscrol = v,
            5 => a.vscrol = v & 15,
            7 => a.pmbase = v,
            9 => a.chbase = v,
            10 => {
                // The CPU continues shortly before the end of the line.
                let at = now - self.start;
                self.stall += if at <= 104 { 104 - at } else { CYCLES - at + 104 } as u32;
            }
            14 => a.nmien = v,
            15 => a.nmist = 0x1f,
            _ => {}
        }
    }
}

impl Bus for Atari5200 {
    fn read(&mut self, a: u16, now: u64) -> u8 {
        match a {
            0xc000..=0xcfff => {
                self.sync(now);
                match a as usize & 31 {
                    r @ 0..=15 => self.gtia.collisions[r],
                    r @ 0x10..=0x13 => !self.inputs[r - 0x10].held(Button::A) as u8,
                    0x14 => 0x0f,
                    _ => 0,
                }
            }
            0xd000..=0xdfff => {
                self.sync(now);
                match a & 15 {
                    11 => (self.line / 2) as u8,
                    15 => self.antic.nmist,
                    _ => 0xff,
                }
            }
            0xe000..=0xefff => self.pokey.read(a & 15, now),
            _ => self.memory(a),
        }
    }

    fn write(&mut self, a: u16, v: u8, now: u64) {
        match a {
            0..=0x3fff => self.ram[a as usize] = v,
            0xc000..=0xcfff => {
                self.sync(now);
                if a & 31 == 31 {
                    self.selected = v as usize & 3;
                    self.scan_keys();
                } else {
                    self.write_gtia(a as usize & 31, v);
                }
            }
            0xd000..=0xdfff => {
                self.sync(now);
                self.write_antic(a & 15, v, now);
            }
            0xe000..=0xefff => self.pokey.write(a & 15, v, now),
            _ => {}
        }
    }

    fn peek(&self, a: u16) -> Option<u8> {
        (!(0xc000..0xf000).contains(&a)).then(|| self.memory(a))
    }

    fn resolve(&self, a: u16) -> u32 {
        (self.canonical)(a as u64) as u32
    }

    fn sync(&mut self, now: u64) {
        while self.start + CYCLES <= now {
            self.draw_to(WIDTH);
            self.start += CYCLES;
            self.line += 1;
            if self.line == LINES {
                self.line = 0;
            } else if self.line == VBLANK {
                self.frame_done = true;
            }
            self.start_line();
        }
        let x = ((now - self.start) as i32 * 2 - LEFT) * 2;
        self.draw_to(x.clamp(0, WIDTH as i32) as usize);
        self.pokey.sync(now);
    }

    fn next_event(&self) -> u64 {
        if self.nmi || self.frame_done {
            return 0;
        }
        (self.start + CYCLES).min(self.pokey.next_event())
    }

    fn take_stall(&mut self) -> u32 {
        std::mem::take(&mut self.stall)
    }
    fn take_nmi(&mut self) -> bool {
        std::mem::take(&mut self.nmi)
    }
    fn irq(&self) -> bool {
        self.pokey.irq()
    }

    fn take_frame(&mut self) -> Option<Frame<'_>> {
        std::mem::take(&mut self.frame_done).then_some(Frame { width: WIDTH, height: HEIGHT, pixels: &self.pixels })
    }

    fn take_sound(&mut self, now: u64, out: &mut Vec<Sample>) {
        self.pokey.take_sound(now, out);
    }

    fn set_input(&mut self, inputs: &Inputs) {
        self.inputs = *inputs;
        for (n, input) in inputs.iter().enumerate() {
            let axis = |low, high| match (input.held(low), input.held(high)) {
                (true, false) => 6,
                (false, true) => 220,
                _ => 114,
            };
            self.pokey.pots[2 * n] = axis(Button::Left, Button::Right);
            self.pokey.pots[2 * n + 1] = axis(Button::Up, Button::Down);
        }
        self.scan_keys();
    }
}
