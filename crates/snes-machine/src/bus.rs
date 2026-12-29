//! Everything on the other side of the CPU's pins: the memory map, the
//! registers, DMA, and the beam that the rest is timed by.

use crate::apu::Apu;
use crate::cx4::{self, Cx4};
use crate::gsu::native::Native;
use crate::gsu::{Cart, Gsu};
use crate::mouse::Mouse;
use crate::necdsp::{self, Dsp};
use crate::ppu::{Ppu, OVERSCAN, ROW, WIDTH};
use crate::sa1::Sa1;
use crate::st018::{self, St018};
use lift_runtime::chip::Native as Recompiled;
use lift_runtime::{Inputs, Pointer};
use lift_snes::Mapping;

/// Master clocks in most lines, when the first dot of the picture comes, and
/// when the horizontal blank begins.
const LINE: u64 = 1364;
const PICTURE: u64 = 88;
const HBLANK: u64 = 1096;
/// The least clocks that a step of the multiplier takes: it goes with the CPU's
/// cycles.
const STEP: u64 = 6;

/// A chip with a program of its own, what it reaches, and its time.
struct OnCart<C: lift_runtime::chip::Chip> {
    chip: C,
    env: C::Env,
    native: Recompiled,
    /// The master clock up to which it has run, and how many instructions it
    /// is ahead of that.
    at: u64,
    ahead: u64,
}

impl<C: lift_runtime::chip::Chip> OnCart<C> {
    /// Let it run for `count` instruction times.
    fn advance(&mut self, count: u64) {
        let left = count.saturating_sub(self.ahead);
        self.ahead = self.ahead.saturating_sub(count);
        self.native.run(&mut self.chip, &self.env, left);
    }
}

/// What an address reaches of a DSP or ST01x.
enum DspPort {
    Data,
    Status,
    /// A byte of the larger chip's memory.
    Ram(usize),
}

/// Multiplication and division, which go a bit at a time.
#[derive(Default)]
struct Arithmetic {
    multiplicand: u8,
    dividend: u16,
    /// `$4214` and `$4216`.
    quotient: u16,
    product: u16,
    divides: bool,
    shift: u32,
    /// The bits left to do, and when the last was done.
    left: u32,
    at: u64,
}

impl Arithmetic {
    fn start(&mut self, v: u8, divides: bool, now: u64) {
        self.run(now);
        (self.divides, self.at) = (divides, now);
        if divides {
            (self.product, self.shift, self.left) = (self.dividend, (v as u32) << 16, 16);
        } else {
            self.quotient = (v as u16) << 8 | self.multiplicand as u16;
            (self.product, self.shift, self.left) = (0, v as u32, 8);
        }
    }

    fn run(&mut self, now: u64) {
        let steps = (now.saturating_sub(self.at) / STEP).min(self.left as u64);
        self.at += steps * STEP;
        self.left -= steps as u32;
        for _ in 0..steps {
            if self.divides {
                self.quotient <<= 1;
                self.shift >>= 1;
                if self.product as u32 >= self.shift {
                    self.product -= self.shift as u16;
                    self.quotient |= 1;
                }
            } else {
                if self.quotient & 1 != 0 {
                    self.product = self.product.wrapping_add(self.shift as u16);
                }
                self.quotient >>= 1;
                self.shift <<= 1;
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Channel {
    /// Registers `$43x0` to `$43xA`.
    control: u8,
    target: u8,
    source: u16,
    bank: u8,
    /// Bytes left, or the address of HDMA data in indirect mode.
    count: u16,
    indirect_bank: u8,
    table: u16,
    lines: u8,
    transfer: bool,
    done: bool,
    /// `$43xB`, which does nothing.
    unused: u8,
}

/// The registers on the B bus that each unit of a transfer goes to.
fn pattern(control: u8) -> &'static [u8] {
    match control & 7 {
        0 => &[0],
        1 => &[0, 1],
        2 | 6 => &[0, 0],
        3 | 7 => &[0, 0, 1, 1],
        4 => &[0, 1, 2, 3],
        _ => &[0, 1, 0, 1],
    }
}

pub struct Bus {
    rom: Vec<u8>,
    mapping: Mapping,
    /// The Super FX, and the time up to which it has run.
    gsu: Option<Box<Gsu>>,
    gsu_at: u64,
    /// Its recompiled code, and the instructions it has run ahead of time.
    native: Native,
    pub sa1: Option<Box<Sa1>>,
    cx4: Option<Box<OnCart<Cx4>>>,
    dsp: Option<Box<OnCart<Dsp>>>,
    st018: Option<Box<OnCart<St018>>>,
    /// Set while the SA-1 runs: memory is then as it sees it.
    pub sa1_side: bool,
    wram: Box<[u8; 0x2_0000]>,
    pub sram: Vec<u8>,
    pub sram_written: bool,
    pub ppu: Ppu,
    pub apu: Apu,
    pal: bool,
    /// The frequency of the master clock.
    master: u64,
    /// ROM in the upper half of the banks is read at full speed.
    fast: bool,

    channels: [Channel; 8],
    hdma: u8,
    /// The channels whose DMA is not done. An HDMA on one ends it.
    dma_left: u8,
    wram_address: u32,
    /// The last value on the data bus, which unmapped reads see.
    open: u8,

    nmitimen: u8,
    htime: u16,
    vtime: u16,
    arithmetic: Arithmetic,
    pads: [u16; 2],
    /// Mice take the place of controllers.
    mice: [Option<Mouse>; 2],
    /// Where in work memory the program keeps its pointer, if that is known.
    pub pointer_at: Option<usize>,
    /// What the last automatic read of the controllers found.
    auto: [u16; 2],
    auto_until: u64,
    shift: [u32; 2],
    strobe: bool,
    wrio: u8,

    line: usize,
    line_start: u64,
    in_hblank: bool,
    /// Columns of the line that are drawn already.
    drawn: usize,
    irq_at: u64,
    vblank: bool,
    nmi_flag: bool,
    pub nmi: bool,
    pub irq: bool,
    /// Clocks the CPU has been stopped for.
    stall: u64,

    /// Rows as they are drawn, and the picture that they make.
    rows: Box<[u32]>,
    picture: Box<[u32]>,
    /// The picture has both halves of an interlaced one.
    woven: bool,
    pub frame_ready: bool,
}

impl Bus {
    pub fn new(rom: Vec<u8>, mapping: Mapping, ram: usize, pal: bool) -> Bus {
        let master = if pal { 21_281_370 } else { 21_477_272 };
        Bus {
            rom,
            mapping,
            gsu: None,
            gsu_at: 0,
            native: Native::default(),
            sa1: None,
            cx4: None,
            dsp: None,
            st018: None,
            sa1_side: false,
            wram: Box::new([0x55; 0x2_0000]),
            sram: vec![0xff; ram],
            sram_written: false,
            ppu: Ppu::new(pal),
            apu: Apu::new(master),
            pal,
            master,
            fast: false,
            channels: [Channel { control: 0xff, target: 0xff, source: 0xffff, bank: 0xff, ..Channel::default() }; 8],
            hdma: 0,
            dma_left: 0,
            wram_address: 0,
            open: 0,
            nmitimen: 0,
            htime: 0x1ff,
            vtime: 0x1ff,
            arithmetic: Arithmetic { multiplicand: 0xff, dividend: 0xffff, ..Arithmetic::default() },
            pads: [0; 2],
            mice: [None, None],
            pointer_at: None,
            auto: [0; 2],
            auto_until: 0,
            shift: [0; 2],
            strobe: false,
            wrio: 0xff,
            line: 0,
            line_start: 0,
            in_hblank: false,
            drawn: 0,
            irq_at: u64::MAX,
            vblank: false,
            nmi_flag: false,
            nmi: false,
            irq: false,
            stall: 0,
            rows: vec![0; ROW * OVERSCAN].into(),
            picture: vec![0; 2 * ROW * OVERSCAN].into(),
            woven: false,
            frame_ready: false,
        }
    }

    pub fn add_superfx(&mut self) {
        self.gsu = Some(Box::default());
        self.native = Native::new();
    }

    /// What the Super FX ran recompiled, and interpreted.
    pub fn superfx_counts(&self) -> Option<[u64; 2]> {
        self.gsu.as_ref().map(|_| self.native.ran)
    }

    pub fn add_cx4(&mut self) {
        let env = cx4::Rom(self.rom.clone());
        self.cx4 = Some(Box::new(OnCart { chip: Cx4::default(), env, native: Recompiled::new::<Cx4>(), at: 0, ahead: 0 }));
    }

    pub fn add_dsp(&mut self, env: necdsp::Firmware) {
        let chip = Dsp::new(env.large);
        self.dsp = Some(Box::new(OnCart { chip, env, native: Recompiled::new::<Dsp>(), at: 0, ahead: 0 }));
    }

    pub fn add_st018(&mut self, env: st018::Firmware) {
        self.st018 = Some(Box::new(OnCart { chip: St018::default(), env, native: Recompiled::new::<St018>(), at: 0, ahead: 0 }));
    }

    /// Put the saved memory back into the chip that keeps it.
    pub fn restore_chips(&mut self) {
        if let Some(d) = self.dsp.as_mut().filter(|d| d.env.large) {
            for (word, b) in d.chip.ram.iter_mut().zip(self.sram.chunks_exact(2)) {
                *word = u16::from_le_bytes([b[0], b[1]]);
            }
        }
    }

    /// And take it back out to be saved.
    pub fn keep_chips(&mut self) {
        if let Some(d) = self.dsp.as_ref().filter(|d| d.env.large) {
            let now: Vec<u8> = d.chip.ram.iter().flat_map(|w| w.to_le_bytes()).collect();
            self.sram_written |= now != self.sram;
            self.sram = now;
        }
    }

    fn dsp_at(&self, a: u32) -> Option<DspPort> {
        let d = self.dsp.as_ref()?;
        let (bank, low) = (a >> 16 & 0x7f, a & 0xffff);
        let pick = |status: bool| if status { DspPort::Status } else { DspPort::Data };
        if d.env.large {
            return match bank {
                0x60..=0x67 if low < 0x8000 => Some(pick(low & 1 != 0)),
                0x68..=0x6f if low < 0x1000 => Some(DspPort::Ram(low as usize)),
                _ => None,
            };
        }
        match self.mapping {
            Mapping::LoRom | Mapping::ExLoRom if self.rom.len() > 0x10_0000 => {
                ((0x60..=0x6f).contains(&bank) && low < 0x8000).then(|| pick(low & 0x4000 != 0))
            }
            Mapping::LoRom | Mapping::ExLoRom => {
                let first = if self.sram.is_empty() { 0x30 } else { 0x20 };
                ((first..0x40).contains(&bank) && low >= 0x8000).then(|| pick(low & 0x4000 != 0))
            }
            _ => (bank < 0x20 && (0x6000..0x8000).contains(&low)).then(|| pick(low & 0x1000 != 0)),
        }
    }

    /// Whether `a` is one of the ST018's ports.
    fn st018_at(&self, a: u32) -> bool {
        self.st018.is_some() && a & 0x40_ff00 == 0x3800
    }

    fn dsp_read(&mut self, port: DspPort, now: u64) -> u8 {
        self.run_chips(now);
        let Some(d) = &mut self.dsp else { return 0 };
        match port {
            DspPort::Data => d.chip.read_data(),
            DspPort::Status => d.chip.status(),
            DspPort::Ram(at) => (d.chip.ram[at >> 1 & 0x7ff] >> (8 * (at & 1))) as u8,
        }
    }

    fn dsp_write(&mut self, port: DspPort, v: u8, now: u64) {
        self.run_chips(now);
        let Some(d) = &mut self.dsp else { return };
        match port {
            DspPort::Data => d.chip.write_data(v),
            DspPort::Status => {}
            DspPort::Ram(at) => {
                let (word, shift) = (&mut d.chip.ram[at >> 1 & 0x7ff], 8 * (at & 1));
                *word = *word & !(0xff << shift) | (v as u16) << shift;
            }
        }
    }

    /// Note where the code of the chips is entered.
    pub fn watch_chips(&mut self) {
        if let Some(gsu) = &mut self.gsu {
            gsu.watch();
        }
        if let Some(c) = &mut self.cx4 {
            c.native.seen = Some(Default::default());
        }
        if let Some(d) = &mut self.dsp {
            d.native.seen = Some(Default::default());
        }
        if let Some(s) = &mut self.st018 {
            s.native.seen = Some(Default::default());
        }
    }

    /// The module for the code that was entered.
    pub fn chip_source(&mut self, rom: &[u8]) -> Option<(&'static str, &'static str, String)> {
        if let Some(gsu) = &mut self.gsu {
            return crate::gsu::recompile::source(rom, &gsu.arrivals()).map(|ir| ("Super FX", "superfx", ir));
        }
        if let Some(d) = &mut self.dsp {
            let seen = necdsp::leaders(&d.env, &d.native.seen.take()?);
            let ir = lift_runtime::chip::recompile::<Dsp>("blrt_dsp_steps", 256, &seen, |at| necdsp::decode(&d.env, at));
            return ir.map(|ir| ("DSP", "dsp", ir));
        }
        if let Some(s) = &mut self.st018 {
            let mut seen = s.native.seen.take()?;
            // The reset, software interrupt and interrupt vectors.
            seen.extend([0, 8, 0x18]);
            let ir = lift_runtime::chip::recompile::<St018>("blrt_st018_steps", 256, &seen, |at| st018::decode(&s.env, at));
            return ir.map(|ir| ("ST018", "st018", ir));
        }
        let c = self.cx4.as_mut()?;
        let seen = c.native.seen.take()?;
        let ir = lift_runtime::chip::recompile::<Cx4>("blrt_cx4_steps", 256, &seen, |at| cx4::decode(rom, at));
        ir.map(|ir| ("Cx4", "cx4", ir))
    }

    /// What the chips other than the Super FX ran recompiled, and interpreted.
    pub fn chip_counts(&self) -> Vec<(&'static str, [u64; 2])> {
        let cx4 = self.cx4.iter().map(|c| ("Cx4", c.native.ran));
        let dsp = self.dsp.iter().map(|d| ("DSP", d.native.ran));
        cx4.chain(dsp).chain(self.st018.iter().map(|s| ("ST018", s.native.ran))).collect()
    }

    /// Let the chips do what they had time for.
    fn run_chips(&mut self, now: u64) {
        if let Some(c) = &mut self.cx4 {
            let count = now.saturating_sub(c.at) * cx4::RATE / self.master;
            if count != 0 {
                c.at += count * self.master / cx4::RATE;
                let count = c.chip.wait(count);
                c.advance(count);
                c.ahead += c.chip.take_extra();
            }
        }
        if let Some(d) = &mut self.dsp {
            let rate = if d.env.large { 10_000_000 } else { 8_000_000 };
            let count = now.saturating_sub(d.at) * rate / self.master;
            if count != 0 {
                d.at += count * self.master / rate;
                d.advance(count);
            }
        }
        if let Some(s) = &mut self.st018 {
            // About one instruction every two master clocks.
            let count = now.saturating_sub(s.at) / 2;
            s.at += count * 2;
            let count = count - s.chip.starting(count);
            s.advance(count);
        }
    }
    /// The Cx4's part of the memory map, if `a` is in it.
    fn cx4_at(&self, a: u32) -> Option<u32> {
        let (bank, low) = (a >> 16 & 0xff, a & 0xffff);
        (self.cx4.is_some() && bank & 0x40 == 0 && (0x6000..0x8000).contains(&low)).then_some(low)
    }

    /// Let the Super FX do what it had time for.
    fn run_gsu(&mut self, now: u64) {
        let Some(gsu) = &mut self.gsu else { return };
        if !gsu.running() {
            self.gsu_at = now;
            return;
        }
        let clocks = now.saturating_sub(self.gsu_at);
        self.gsu_at = now;
        let mut cart = Cart { rom: &self.rom, ram: &mut self.sram };
        self.native.run(gsu, &mut cart, clocks);
    }

    pub fn frames_per_second(pal: bool) -> f64 {
        if pal {
            50.007
        } else {
            60.099
        }
    }

    /// The picture that was drawn last: its width, height and dots. With half
    /// dots or interlace it has twice as many both ways.
    pub fn picture(&mut self) -> (usize, usize, &[u32]) {
        self.ppu.finish(&mut self.rows);
        let height = self.ppu.height();
        let rows = self.rows.chunks_exact(ROW).take(height);
        let interlaced = self.ppu.interlaced();
        if !interlaced && !self.ppu.wide {
            self.woven = false;
            for (to, from) in self.picture.iter_mut().zip(rows.flat_map(|r| r.chunks_exact(2))) {
                *to = from[1];
            }
            return (WIDTH, height, &self.picture[..WIDTH * height]);
        }
        // Of an interlaced picture, the other half is still there from before.
        let both = !interlaced || !std::mem::replace(&mut self.woven, true);
        self.woven = interlaced;
        for (pair, row) in self.picture.chunks_exact_mut(2 * ROW).zip(rows) {
            let (even, odd) = pair.split_at_mut(ROW);
            if both || !self.ppu.field {
                even.copy_from_slice(row);
            }
            if both || self.ppu.field {
                odd.copy_from_slice(row);
            }
        }
        (ROW, 2 * height, &self.picture[..2 * ROW * height])
    }

    /// Put a mouse into a port, counted from 0.
    pub fn add_mouse(&mut self, port: usize) {
        self.mice[port] = Some(Mouse::default());
    }

    pub fn has_mouse(&self) -> bool {
        self.mice.iter().any(Option::is_some)
    }

    pub fn point(&mut self, pointer: Pointer) {
        let word = |at: usize| u16::from_le_bytes([self.wram[at], self.wram[at + 1]]) as i16 as f32;
        let program = self.pointer_at.map(|at| (word(at), word(at + 2)));
        self.mice.iter_mut().flatten().for_each(|m| m.point(pointer, program));
    }

    /// What is in the ports starts to send its state.
    fn latch_ports(&mut self) {
        for n in 0..2 {
            self.shift[n] = match &mut self.mice[n] {
                Some(m) => m.latch(),
                None => (self.pads[n] as u32) << 16 | 0xffff,
            };
        }
    }

    /// Clocks that the CPU takes to reach `a`.
    pub fn access_time(&self, a: u32) -> u32 {
        let low = a & 0xffff;
        if a & 0x40_8000 != 0 {
            if a & 0x80_0000 != 0 { self.rom_time() } else { 8 }
        } else {
            match low {
                0..=0x1fff | 0x6000..=0x7fff => 8,
                0x4000..=0x41ff => 12,
                _ => 6,
            }
        }
    }

    /// The same for ROM in the upper half of the banks.
    pub fn rom_time(&self) -> u32 {
        if self.fast { 6 } else { 8 }
    }

    pub fn set_input(&mut self, inputs: &Inputs) {
        use lift_runtime::Button::*;
        const ORDER: [lift_runtime::Button; 12] = [B, Y, Select, Start, Up, Down, Left, Right, A, X, L, R];
        for (pad, input) in self.pads.iter_mut().zip(inputs) {
            *pad = ORDER.iter().enumerate().fold(0, |v, (n, &b)| v | (input.held(b) as u16) << (15 - n));
        }
    }

    pub fn take_stall(&mut self) -> u64 {
        std::mem::take(&mut self.stall)
    }

    /// Whether anything asks the CPU for an interrupt.
    pub fn irq_line(&self) -> bool {
        self.irq
            || self.gsu.as_ref().is_some_and(|g| g.interrupt())
            || self.sa1.as_ref().is_some_and(|s| s.console_irq())
            || self.cx4.as_ref().is_some_and(|c| c.chip.irq)
    }

    /// The place in ROM that an address shows as the banks are now.
    pub fn rom_offset(&self, a: u32) -> Option<usize> {
        match &self.sa1 {
            Some(sa1) => Mapping::HiRom.rom_offset(0xc0_0000 | sa1.rom_offset(a)? as u32 & 0x3f_ffff, self.rom.len()),
            None => self.mapping.rom_offset(a, self.rom.len()),
        }
    }

    /// Whether switched banks show something else at `a` than the image has.
    pub fn remapped(&self, a: u32) -> bool {
        self.sa1.is_some() && self.rom_offset(a) != self.mapping.rom_offset(a, self.rom.len())
    }

    // Memory.

    fn sram_at(&self, bank: u32, low: u32) -> Option<usize> {
        // The larger chips show their memory elsewhere.
        if self.sram.is_empty() || self.dsp.as_ref().is_some_and(|d| d.env.large) {
            return None;
        }
        if self.gsu.is_some() {
            // All of banks 70 and 71, and the first 8K in the others.
            let at = match bank & 0x7f {
                0x70 | 0x71 => Some((bank as usize & 1) << 16 | low as usize),
                0..=0x3f => (0x6000..0x8000).contains(&low).then_some(low as usize & 0x1fff),
                _ => None,
            };
            return at.map(|a| a % self.sram.len());
        }
        let at = match self.mapping {
            Mapping::LoRom | Mapping::ExLoRom => {
                let used = low < 0x8000 && matches!(bank, 0x70..=0x7d | 0xf0..=0xff);
                used.then_some((bank as usize & 15) << 15 | low as usize)
            }
            _ => {
                let used = (0x6000..0x8000).contains(&low) && matches!(bank & 0x7f, 0x20..=0x3f);
                used.then_some((bank as usize & 31) << 13 | (low as usize & 0x1fff))
            }
        };
        at.map(|a| a % self.sram.len())
    }

    /// Where work memory is at an address, if it is there.
    fn wram_at(a: u32) -> Option<usize> {
        let (bank, low) = (a >> 16 & 0xff, a & 0xffff);
        if bank & 0xfe == 0x7e {
            Some((a & 0x1_ffff) as usize)
        } else {
            (bank & 0x40 == 0 && low < 0x2000).then_some(low as usize)
        }
    }

    /// `len` bytes of work memory from `a` on, if they are there.
    pub fn ram(&self, a: u32, len: usize) -> Option<&[u8]> {
        if self.sa1_side {
            return None;
        }
        let at = Self::wram_at(a)?;
        Self::wram_at(a + len.max(1) as u32 - 1)?;
        self.wram.get(at..at + len)
    }

    /// Memory that can hold code, without side effects.
    pub fn peek(&self, a: u32) -> Option<u8> {
        if self.sa1.is_some() {
            return self.sa1_peek(a);
        }
        if let Some(at) = Self::wram_at(a) {
            return Some(self.wram[at]);
        }
        if let Some(at) = self.sram_at(a >> 16 & 0xff, a & 0xffff) {
            return Some(self.sram[at]);
        }
        if let Some(gsu) = &self.gsu {
            let bank = a >> 16 & 0x7f;
            let shows = (0x40..0x60).contains(&bank) || bank < 0x40 && a & 0x8000 != 0;
            // While it has the ROM, the console sees interrupt vectors that
            // lead into RAM.
            if shows && gsu.owns_rom() {
                const VECTORS: [u8; 16] = [0, 1, 0, 1, 4, 1, 0, 1, 0, 1, 8, 1, 0, 1, 12, 1];
                return Some(VECTORS[a as usize & 15]);
            }
            // Banks 40 to 5F show the ROM without gaps.
            if (0x40..0x60).contains(&bank) {
                return Some(self.rom[((bank as usize & 0x1f) << 16 | a as usize & 0xffff) % self.rom.len()]);
            }
        }
        self.mapping.rom_offset(a, self.rom.len()).map(|o| self.rom[o])
    }

    pub fn read(&mut self, a: u32, now: u64) -> u8 {
        let (bank, low) = (a >> 16 & 0xff, a & 0xffff);
        let v = if let Some(v) = self.sa1_console_read(a) {
            v
        } else if let Some(port) = self.dsp_at(a) {
            self.dsp_read(port, now)
        } else if self.st018_at(a) {
            self.run_chips(now);
            self.st018.as_mut().map_or(0, |s| s.chip.console_read(a))
        } else if let Some(at) = self.cx4_at(a) {
            self.run_chips(now);
            self.cx4.as_ref().map_or(0, |c| c.chip.console_read(at))
        } else if let Some(v) = self.cx4.as_ref().filter(|c| c.chip.running_at_vector(a)).map(|c| c.chip.vectors[a as usize & 0x1f]) {
            v
        } else if bank & 0x40 == 0 && (0x2000..0x6000).contains(&low) {
            self.read_register(low, now)
        } else if self.gsu.is_some() && self.sram_at(bank, low).is_some() {
            self.run_gsu(now);
            let taken = self.gsu.as_ref().is_some_and(|g| g.owns_ram());
            self.peek(a).filter(|_| !taken).unwrap_or(self.open)
        } else {
            self.peek(a).unwrap_or(self.open)
        };
        self.open = v;
        v
    }

    pub fn write(&mut self, a: u32, v: u8, now: u64) {
        let (bank, low) = (a >> 16 & 0xff, a & 0xffff);
        self.open = v;
        if self.sa1_console_write(a, v, now) {
            return;
        }
        if let Some(port) = self.dsp_at(a) {
            return self.dsp_write(port, v, now);
        }
        if self.st018_at(a) {
            self.run_chips(now);
            if let Some(s) = &mut self.st018 {
                s.chip.console_write(a, v);
            }
            return;
        }
        if let Some(at) = self.cx4_at(a) {
            self.run_chips(now);
            if let Some(c) = &mut self.cx4 {
                c.chip.console_write(at, v, &c.env);
            }
            return;
        }
        if let Some(at) = Self::wram_at(a) {
            self.wram[at] = v;
        } else if bank & 0x40 == 0 && (0x2000..0x6000).contains(&low) {
            self.write_register(low, v, now);
        } else if let Some(at) = self.sram_at(bank, low) {
            self.run_gsu(now);
            self.sram[at] = v;
            self.sram_written = true;
        }
    }

    fn read_register(&mut self, a: u32, now: u64) -> u8 {
        let open = self.open;
        match a {
            0x3000..=0x32ff if self.gsu.is_some() => {
                self.run_gsu(now);
                // Reading the status acknowledges its interrupt, not the timer's.
                self.gsu.as_mut().expect("just checked").read(a)
            }
            0x2137 => {
                if self.wrio & 0x80 != 0 {
                    self.latch(now);
                }
                open
            }
            0x2100..=0x213f => {
                self.place_beam(now);
                self.ppu.read(a as u8, open)
            }
            0x2140..=0x217f => self.apu.read_port((a & 3) as usize, now),
            0x2180 => {
                let v = self.wram[self.wram_address as usize];
                self.wram_address = (self.wram_address + 1) & 0x1_ffff;
                v
            }
            0x4016 | 0x4017 => {
                let n = (a & 1) as usize;
                if self.strobe {
                    match &mut self.mice[n] {
                        Some(m) => m.next_speed(),
                        None => self.shift[n] = (self.pads[n] as u32) << 16 | 0xffff,
                    }
                }
                let bit = (self.shift[n] >> 31) as u8;
                if !self.strobe {
                    self.shift[n] = self.shift[n] << 1 | 1;
                }
                open & 0xfc | bit | if n == 1 { 0x1c } else { 0 }
            }
            0x4210 => {
                let flag = std::mem::take(&mut self.nmi_flag);
                (flag as u8) << 7 | open & 0x70 | 2
            }
            0x4211 => (std::mem::take(&mut self.irq) as u8) << 7 | open & 0x7f,
            0x4212 => {
                let h = now.saturating_sub(self.line_start);
                (self.vblank as u8) << 7
                    | ((!(4..HBLANK).contains(&h)) as u8) << 6
                    | open & 0x3e
                    | (now < self.auto_until) as u8
            }
            0x4213 => self.wrio,
            0x4214..=0x4217 => {
                self.arithmetic.run(now);
                let word = if a < 0x4216 { self.arithmetic.quotient } else { self.arithmetic.product };
                (word >> (8 * (a & 1))) as u8
            }
            0x4218..=0x421f => {
                let n = (a - 0x4218) as usize;
                // Only two controllers are there.
                let pad = self.auto.get(n / 2).copied().unwrap_or(0);
                (pad >> (8 * (n & 1))) as u8
            }
            0x4300..=0x437f => {
                let c = &self.channels[(a >> 4 & 7) as usize];
                match a & 15 {
                    0 => c.control,
                    1 => c.target,
                    2 => c.source as u8,
                    3 => (c.source >> 8) as u8,
                    4 => c.bank,
                    5 => c.count as u8,
                    6 => (c.count >> 8) as u8,
                    7 => c.indirect_bank,
                    8 => c.table as u8,
                    9 => (c.table >> 8) as u8,
                    10 => c.lines,
                    11 | 15 => c.unused,
                    _ => open,
                }
            }
            _ => open,
        }
    }

    /// How many columns of the line the beam has passed.
    fn column(&self, now: u64) -> usize {
        ((now.saturating_sub(self.line_start).saturating_sub(PICTURE) / 4) as usize).min(WIDTH)
    }

    /// Tell the picture chips what they are at while a program reaches them.
    fn place_beam(&mut self, now: u64) {
        self.ppu.busy = !self.vblank && !self.ppu.blank();
        let h = now.saturating_sub(self.line_start);
        let shows = !self.vblank && self.line != 0 && (PICTURE..HBLANK).contains(&h);
        self.ppu.at = shows.then(|| (self.line, self.column(now).min(WIDTH - 1)));
    }

    /// Draw the line as far as the beam has come.
    fn draw_to(&mut self, column: usize) {
        if (1..=self.ppu.height()).contains(&self.line) && column > self.drawn {
            self.ppu.scanline(self.line, self.drawn..column, &mut self.rows);
            self.drawn = column;
        }
    }

    fn latch(&mut self, now: u64) {
        let dot = (now.saturating_sub(self.line_start) / 4) as u16;
        self.ppu.latch(dot, self.line as u16);
    }

    fn write_register(&mut self, a: u32, v: u8, now: u64) {
        let set_low = |w: &mut u16| *w = *w & 0xff00 | v as u16;
        match a {
            0x3000..=0x32ff if self.gsu.is_some() => {
                self.run_gsu(now);
                if let Some(gsu) = &mut self.gsu {
                    gsu.write(a, v);
                }
                // What it writes is to be saved too.
                self.sram_written = true;
            }
            0x2100..=0x213f => {
                self.place_beam(now);
                if !self.vblank && !self.in_hblank && self.ppu.shows(a as u8) {
                    self.draw_to(self.column(now));
                }
                self.ppu.write(a as u8, v);
            }
            0x2140..=0x217f => self.apu.write_port((a & 3) as usize, v, now),
            0x2180 => {
                self.wram[self.wram_address as usize] = v;
                self.wram_address = (self.wram_address + 1) & 0x1_ffff;
            }
            0x2181..=0x2183 => {
                let shift = 8 * (a - 0x2181);
                self.wram_address = (self.wram_address & !(0xff << shift) | (v as u32) << shift) & 0x1_ffff;
            }
            0x4016 => {
                if v & 1 != 0 && !self.strobe {
                    self.latch_ports();
                }
                self.strobe = v & 1 != 0;
            }
            0x4200 => {
                // Enabling the interrupt during the blank raises it at once.
                if v & 0x80 != 0 && self.nmitimen & 0x80 == 0 && self.nmi_flag {
                    self.nmi = true;
                }
                self.nmitimen = v;
                if v & 0x30 == 0 {
                    self.irq = false;
                }
                self.plan_irq(now);
            }
            0x4201 => {
                if self.wrio & 0x80 != 0 && v & 0x80 == 0 {
                    self.latch(now);
                }
                self.wrio = v;
            }
            0x4202 => self.arithmetic.multiplicand = v,
            0x4203 => self.arithmetic.start(v, false, now),
            0x4204 => set_low(&mut self.arithmetic.dividend),
            0x4205 => self.arithmetic.dividend = self.arithmetic.dividend & 0xff | (v as u16) << 8,
            0x4206 => self.arithmetic.start(v, true, now),
            0x4207 => self.htime = self.htime & 0x100 | v as u16,
            0x4208 => self.htime = self.htime & 0xff | (v as u16 & 1) << 8,
            0x4209 => self.vtime = self.vtime & 0x100 | v as u16,
            0x420a => self.vtime = self.vtime & 0xff | (v as u16 & 1) << 8,
            0x420b => self.dma(v, now),
            0x420c => self.hdma = v,
            0x420d => self.fast = v & 1 != 0,
            0x4300..=0x437f => {
                let c = &mut self.channels[(a >> 4 & 7) as usize];
                match a & 15 {
                    0 => c.control = v,
                    1 => c.target = v,
                    2 => set_low(&mut c.source),
                    3 => c.source = c.source & 0xff | (v as u16) << 8,
                    4 => c.bank = v,
                    5 => set_low(&mut c.count),
                    6 => c.count = c.count & 0xff | (v as u16) << 8,
                    7 => c.indirect_bank = v,
                    8 => set_low(&mut c.table),
                    9 => c.table = c.table & 0xff | (v as u16) << 8,
                    10 => c.lines = v,
                    11 | 15 => c.unused = v,
                    _ => {}
                }
            }
            _ => {}
        }
    }

    // DMA.

    /// One byte between the buses.
    fn transfer(&mut self, control: u8, a: u32, b: u8, now: u64) {
        let b = 0x2100 | b as u32;
        // Work memory cannot be copied to itself through its port, and the
        // registers cannot be reached from this side.
        let loops = b == 0x2180 && Self::wram_at(a).is_some();
        let low = a & 0xffff;
        let registers = matches!(low, 0x2100..=0x21ff | 0x4000..=0x421f | 0x4300..=0x437f);
        let hidden = a & 0x40_0000 == 0 && registers;
        if control & 0x80 == 0 {
            let v = if hidden { 0 } else { self.read(a, now) };
            if !loops {
                self.write_register(b, v, now);
            }
        } else {
            let v = if loops { self.open } else { self.read_register(b, now) };
            if !hidden {
                self.write(a, v, now);
            }
        }
    }

    /// Copy while the CPU stands still. Time goes on: the picture is drawn, and
    /// HDMA comes in between.
    fn dma(&mut self, channels: u8, now: u64) {
        let mut at = now.next_multiple_of(8) + 8;
        self.dma_left = channels;
        for n in 0..8 {
            if self.dma_left >> n & 1 == 0 {
                continue;
            }
            at += 8;
            let pattern = pattern(self.channels[n].control);
            for i in 0.. {
                while self.next_event() <= at {
                    self.sync(at);
                    at += self.take_stall();
                }
                if self.dma_left >> n & 1 == 0 {
                    break;
                }
                let c = self.channels[n];
                let a = (c.bank as u32) << 16 | c.source as u32;
                self.transfer(c.control, a, c.target.wrapping_add(pattern[i % pattern.len()]), at);
                at += 8;
                let c = &mut self.channels[n];
                if c.control & 0x08 == 0 {
                    c.source = c.source.wrapping_add(if c.control & 0x10 != 0 { 0xffff } else { 1 });
                }
                c.count = c.count.wrapping_sub(1);
                if c.count == 0 {
                    break;
                }
            }
            self.dma_left &= !(1 << n);
        }
        self.stall += at - now;
    }

    fn table_byte(&mut self, n: usize) -> u8 {
        let c = self.channels[n];
        self.channels[n].table = c.table.wrapping_add(1);
        self.peek((c.bank as u32) << 16 | c.table as u32).unwrap_or(0)
    }

    /// The next entry of an HDMA table.
    fn next_entry(&mut self, n: usize) {
        let lines = self.table_byte(n);
        self.channels[n].lines = lines;
        if self.channels[n].control & 0x40 != 0 {
            let lo = self.table_byte(n);
            let hi = self.table_byte(n);
            self.channels[n].count = u16::from_le_bytes([lo, hi]);
            self.stall += 16;
        }
        self.channels[n].done = lines == 0;
        self.channels[n].transfer = lines != 0;
    }

    /// Begin a picture. Every channel may run again, also one that is off now:
    /// a program may turn it on further down, with the table it set by hand.
    pub(crate) fn hdma_start(&mut self) {
        for n in 0..8 {
            self.channels[n].done = false;
            self.channels[n].transfer = false;
            if self.hdma >> n & 1 != 0 {
                self.dma_left &= !(1 << n);
                self.channels[n].table = self.channels[n].source;
                self.stall += 8;
                self.next_entry(n);
            }
        }
        self.stall += if self.hdma != 0 { 18 } else { 0 };
    }

    pub(crate) fn hdma_line(&mut self, now: u64) {
        let mut active = false;
        for n in 0..8 {
            if self.hdma >> n & 1 == 0 || self.channels[n].done {
                continue;
            }
            active = true;
            self.dma_left &= !(1 << n);
            self.stall += 8;
            if self.channels[n].transfer {
                for &offset in pattern(self.channels[n].control) {
                    let c = self.channels[n];
                    let a = if c.control & 0x40 != 0 {
                        self.channels[n].count = c.count.wrapping_add(1);
                        (c.indirect_bank as u32) << 16 | c.count as u32
                    } else {
                        self.channels[n].table = c.table.wrapping_add(1);
                        (c.bank as u32) << 16 | c.table as u32
                    };
                    self.transfer(c.control, a, c.target.wrapping_add(offset), now);
                    self.stall += 8;
                }
            }
            let c = &mut self.channels[n];
            c.lines = c.lines.wrapping_sub(1);
            c.transfer = c.lines & 0x80 != 0;
            if c.lines & 0x7f == 0 {
                self.next_entry(n);
            }
        }
        self.stall += if active { 18 } else { 0 };
    }

    // Time.

    /// When the line or pixel interrupt of this line is due.
    fn plan_irq(&mut self, now: u64) {
        let (h, v) = (self.nmitimen & 0x10 != 0, self.nmitimen & 0x20 != 0);
        let on_line = (h || v) && (!v || self.line == self.vtime as usize);
        let at = self.line_start + if h { self.htime as u64 * 4 + 14 } else { 10 };
        let fits = !h || self.htime < 340;
        self.irq_at = if on_line && fits && at > now { at } else { u64::MAX };
    }

    /// Clocks in this line. One is shorter in every other picture, or longer,
    /// so that the colour carrier shifts.
    fn line_clocks(&self) -> u64 {
        match (self.pal, self.ppu.interlaced(), self.ppu.field, self.line) {
            (false, false, true, 240) => LINE - 4,
            (true, true, true, 311) => LINE + 4,
            _ => LINE,
        }
    }

    /// Lines in this picture.
    fn lines(&self) -> usize {
        let extra = self.ppu.interlaced() && !self.ppu.field;
        extra as usize + if self.pal { 312 } else { 262 }
    }

    pub fn next_event(&self) -> u64 {
        let beam = self.line_start + if self.in_hblank { self.line_clocks() } else { HBLANK };
        beam.min(self.irq_at)
    }

    pub fn sync(&mut self, now: u64) {
        while self.next_event() <= now {
            let at = self.next_event();
            self.run_gsu(at);
            self.run_chips(at);
            if self.irq_at == at {
                self.irq = true;
                self.irq_at = u64::MAX;
            } else if !self.in_hblank {
                self.in_hblank = true;
                let height = self.ppu.height();
                self.draw_to(WIDTH);
                if self.line <= height {
                    self.hdma_line(at);
                }
            } else {
                self.in_hblank = false;
                self.drawn = 0;
                self.line_start += self.line_clocks();
                // The CPU stands still while work memory is refreshed. Without
                // that, a loop that waits for the beam can miss it for good.
                self.stall += 40;
                self.line = if self.line + 1 < self.lines() { self.line + 1 } else { 0 };
                self.new_line();
                self.plan_irq(self.line_start);
            }
        }
    }

    fn new_line(&mut self) {
        if self.line == 0 {
            self.vblank = false;
            self.nmi_flag = false;
            self.ppu.start();
            self.hdma_start();
        } else if self.line == self.ppu.height() + 1 {
            self.vblank = true;
            self.nmi_flag = true;
            self.nmi |= self.nmitimen & 0x80 != 0;
            self.ppu.vblank();
            self.frame_ready = true;
            if self.nmitimen & 1 != 0 {
                self.latch_ports();
                self.auto = self.shift.map(|w| (w >> 16) as u16);
                self.shift = self.shift.map(|w| w << 16 | 0xffff);
                self.auto_until = self.line_start + 4224;
            }
        }
    }
}

/// What the two CPUs of an SA-1 cartridge reach.
impl Bus {
    fn bwram(&self, at: usize) -> u8 {
        self.sram.get(at % self.sram.len().max(1)).copied().unwrap_or(0)
    }

    fn set_bwram(&mut self, at: usize, v: u8) {
        let size = self.sram.len().max(1);
        if let Some(b) = self.sram.get_mut(at % size) {
            *b = v;
            self.sram_written = true;
        }
    }

    fn pixel(&self, at: usize) -> u8 {
        let Some(sa1) = &self.sa1 else { return 0 };
        let (byte, shift, mask) = sa1.pixel(at);
        self.bwram(byte) >> shift & mask
    }

    fn set_pixel(&mut self, at: usize, v: u8) {
        let Some(sa1) = &self.sa1 else { return };
        let (byte, shift, mask) = sa1.pixel(at);
        if !sa1.may_write_bwram(byte, true) {
            return;
        }
        let old = self.bwram(byte);
        self.set_bwram(byte, old & !(mask << shift) | (v & mask) << shift);
    }

    /// Memory as the CPU that runs sees it, without side effects.
    fn sa1_peek(&self, a: u32) -> Option<u8> {
        let sa1 = self.sa1.as_ref()?;
        let (bank, low) = (a >> 16 & 0xff, a & 0xffff);
        if !self.sa1_side {
            if let Some(at) = Self::wram_at(a) {
                return Some(self.wram[at]);
            }
        }
        let system = bank & 0x40 == 0;
        Some(match (bank, low) {
            (_, 0..=0x7ff) if system && self.sa1_side => sa1.iram[low as usize],
            (_, 0x3000..=0x37ff) if system => sa1.iram[(low - 0x3000) as usize],
            (_, 0x6000..=0x7fff) if system && !self.sa1_side => self.bwram(sa1.console_window(low)),
            (_, 0x6000..=0x7fff) if system => match sa1.own_window(low) {
                (at, false) => self.bwram(at),
                (at, true) => self.pixel(at),
            },
            (0x40..=0x4f, _) => self.bwram((a & 0xf_ffff) as usize),
            (0x60..=0x6f, _) if self.sa1_side => self.pixel((a & 0xf_ffff) as usize),
            _ => self.rom[self.rom_offset(a)?],
        })
    }

    fn sa1_console_read(&mut self, a: u32) -> Option<u8> {
        let (bank, low) = (a >> 16 & 0xff, a & 0xffff);
        let system = bank & 0x40 == 0;
        let sa1 = self.sa1.as_mut()?;
        if system && (0x2200..0x2400).contains(&low) {
            return Some(sa1.console_read(low).unwrap_or(self.open));
        }
        if system {
            if let Some(v) = sa1.console_vector(a).filter(|_| bank == 0) {
                return Some(v);
            }
            if (0x3000..0x3800).contains(&low) {
                return Some(sa1.iram[(low - 0x3000) as usize]);
            }
            return None;
        }
        // While it converts characters, BW-RAM reads as planes.
        sa1.converted((a & 0xf_ffff) as usize, &self.sram).filter(|_| (0x40..0x50).contains(&bank))
    }

    fn sa1_console_write(&mut self, a: u32, v: u8, now: u64) -> bool {
        let (bank, low) = (a >> 16 & 0xff, a & 0xffff);
        let system = bank & 0x40 == 0;
        let Some(sa1) = &mut self.sa1 else { return false };
        match low {
            0x2200..=0x23ff if system => {
                let dma = sa1.write(low, v, false, now);
                if low == 0x2200 && sa1.starting {
                    sa1.time = now;
                }
                if dma {
                    let clocks = self.sa1_dma();
                    if let Some(sa1) = &mut self.sa1 {
                        sa1.debt += clocks as i64;
                    }
                }
            }
            0x3000..=0x37ff if system => {
                let at = (low - 0x3000) as usize;
                if sa1.may_write_iram(at, false) {
                    sa1.iram[at] = v;
                }
            }
            0x6000..=0x7fff if system => {
                let at = sa1.console_window(low);
                if sa1.may_write_bwram(at, false) {
                    self.set_bwram(at, v);
                }
            }
            _ if (0x40..0x50).contains(&bank) => {
                let at = (a & 0xf_ffff) as usize;
                if sa1.may_write_bwram(at, false) {
                    self.set_bwram(at, v);
                }
            }
            _ => return false,
        }
        true
    }

    /// The SA-1 reads.
    pub fn sa1_read(&mut self, a: u32) -> u8 {
        let (bank, low) = (a >> 16 & 0xff, a & 0xffff);
        if bank & 0x40 != 0 || !(0x2200..0x2400).contains(&low) {
            return self.sa1_peek(a).unwrap_or(0);
        }
        let Some(sa1) = &self.sa1 else { return 0 };
        if !matches!(low, 0x230c | 0x230d) {
            let Some(sa1) = &mut self.sa1 else { return 0 };
            return sa1.read(low, sa1.time);
        }
        let (at, bit) = sa1.stream();
        let word = (0..3).fold(0u32, |w, n| w | (self.sa1_peek(at + n).unwrap_or(0) as u32) << (8 * n)) >> bit;
        if low == 0x230c {
            return word as u8;
        }
        if let Some(sa1) = self.sa1.as_mut().filter(|s| s.advances_on_read()) {
            sa1.advance();
        }
        (word >> 8) as u8
    }

    /// The SA-1 writes. Returns the clocks that a DMA then stops it for.
    pub fn sa1_write(&mut self, a: u32, v: u8) -> u32 {
        let (bank, low) = (a >> 16 & 0xff, a & 0xffff);
        let system = bank & 0x40 == 0;
        let Some(sa1) = &mut self.sa1 else { return 0 };
        match low {
            0x2200..=0x23ff if system => {
                if sa1.write(low, v, true, sa1.time) {
                    return self.sa1_dma();
                }
            }
            0..=0x7ff | 0x3000..=0x37ff if system => {
                let at = (low & 0x7ff) as usize;
                if sa1.may_write_iram(at, true) {
                    sa1.iram[at] = v;
                }
            }
            0x6000..=0x7fff if system => match sa1.own_window(low) {
                (at, false) if sa1.may_write_bwram(at, true) => self.set_bwram(at, v),
                (at, true) => self.set_pixel(at, v),
                _ => {}
            },
            _ if (0x40..0x50).contains(&bank) => {
                let at = (a & 0xf_ffff) as usize;
                if sa1.may_write_bwram(at, true) {
                    self.set_bwram(at, v);
                }
            }
            _ if (0x60..0x70).contains(&bank) => self.set_pixel((a & 0xf_ffff) as usize, v),
            _ => {}
        }
        0
    }

    /// Returns how many clocks it takes: 4 for a byte from or to BW-RAM, and
    /// otherwise 2.
    fn sa1_dma(&mut self) -> u32 {
        let Some(sa1) = &mut self.sa1 else { return 0 };
        let (kind, source, to_bwram, target, count) = sa1.dma();
        for n in 0..count {
            let from = source + n;
            let v = match kind {
                0 => self.rom_offset(from).map_or(0, |o| self.rom[o]),
                1 => self.bwram((from & 0x3_ffff) as usize),
                _ => self.sa1.as_ref().map_or(0, |s| s.iram[from as usize % s.iram.len()]),
            };
            let to = (target + n) as usize;
            if to_bwram {
                self.set_bwram(to & 0x3_ffff, v);
            } else if let Some(sa1) = &mut self.sa1 {
                let size = sa1.iram.len();
                sa1.iram[to % size] = v;
            }
        }
        count * if to_bwram || kind == 1 { 4 } else { 2 }
    }
}
