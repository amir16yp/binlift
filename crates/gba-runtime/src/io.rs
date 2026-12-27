//! I/O registers, timers, DMA, interrupts, and the passage of time.

use crate::machine::Gba;
use crate::ppu::Picture;
use crate::sound::{self, Sound};
use crate::{HEIGHT, WIDTH};
use lift_runtime::{Button, Frame, Input};

const DISPSTAT: u32 = 0x004;
const VCOUNT: u32 = 0x006;
const BG2X: u32 = 0x028;
const BG3Y_H: u32 = 0x03e;
const DMA0: u32 = 0x0b0;
const TIMER0: u32 = 0x100;
const SIOCNT: u32 = 0x128;
const KEYINPUT: u32 = 0x130;
const KEYCNT: u32 = 0x132;
const IE: u32 = 0x200;
const IF: u32 = 0x202;
const IME: u32 = 0x208;
const HALTCNT: u32 = 0x301;

pub const IRQ_VBLANK: u16 = 1 << 0;
const IRQ_HBLANK: u16 = 1 << 1;
const IRQ_VCOUNT: u16 = 1 << 2;
const IRQ_TIMER0: u16 = 1 << 3;
const IRQ_SERIAL: u16 = 1 << 7;
const IRQ_DMA0: u16 = 1 << 8;
const IRQ_KEYPAD: u16 = 1 << 12;

const LINE_CYCLES: u32 = 1232;
const HBLANK_AT: u32 = 1006;
const LINES: u16 = 228;

/// mGBA's debug console, supported by most homebrew libraries.
const DEBUG_TEXT: u32 = 0x04ff_f600;
const DEBUG_FLAGS: u32 = 0x04ff_f700;
const DEBUG_ENABLE: u32 = 0x04ff_f780;

const BUTTONS: [Button; 10] = [
    Button::A,
    Button::B,
    Button::Select,
    Button::Start,
    Button::Right,
    Button::Left,
    Button::Up,
    Button::Down,
    Button::R,
    Button::L,
];

#[derive(Clone, Copy, Default)]
struct Timer {
    reload: u16,
    control: u16,
    counter: u16,
    /// Cycles since the last count.
    fraction: u32,
}

impl Timer {
    fn enabled(&self) -> bool {
        self.control & 0x80 != 0
    }
    fn cascades(&self) -> bool {
        self.control & 4 != 0
    }
    fn prescale(&self) -> u32 {
        [1, 64, 256, 1024][(self.control & 3) as usize]
    }
    /// Count up `n` times and return how often it overflowed.
    fn count(&mut self, n: u32) -> u32 {
        let left = 0x1_0000 - self.counter as u32;
        if n < left {
            self.counter += n as u16;
            return 0;
        }
        let period = 0x1_0000 - self.reload as u32;
        let n = n - left;
        self.counter = self.reload + (n % period) as u16;
        1 + n / period
    }
}

/// Addresses latched when a channel is enabled.
#[derive(Clone, Copy, Default)]
struct Dma {
    src: u32,
    dst: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum DmaStart {
    Now,
    VBlank,
    HBlank,
    /// A sound channel, by its FIFO's address, needs samples.
    Fifo(u32),
}

pub struct Io {
    /// Raw register contents, as last written.
    pub regs: [u16; 0x200],
    timers: [Timer; 4],
    dma: [Dma; 4],
    sound: Sound,
    line_cycle: u32,
    /// Cycles granted to the CPU at the last reschedule.
    slice: i32,
    keys: u16,
}

impl Io {
    pub fn new() -> Io {
        let mut io = Io {
            regs: [0; 0x200],
            timers: Default::default(),
            dma: Default::default(),
            sound: Sound::new(),
            line_cycle: 0,
            slice: 0,
            keys: 0x3ff,
        };
        io.regs[0] = 0x80;
        io.regs[0x20 / 2] = 0x100;
        io.regs[0x26 / 2] = 0x100;
        io.regs[0x30 / 2] = 0x100;
        io.regs[0x36 / 2] = 0x100;
        io.regs[0x300 / 2] = 1;
        io
    }

    fn get(&self, r: u32) -> u16 {
        self.regs[r as usize / 2]
    }
    fn set(&mut self, r: u32, v: u16) {
        self.regs[r as usize / 2] = v;
    }
    fn get32(&self, r: u32) -> u32 {
        self.get(r) as u32 | (self.get(r + 2) as u32) << 16
    }

    pub fn raise(&mut self, irq: u16) {
        let v = self.get(IF) | irq;
        self.set(IF, v);
    }
    /// An enabled interrupt is waiting, regardless of the master enable; this
    /// is the condition that ends a halt.
    pub fn irq_waiting(&self) -> bool {
        self.get(IE) & self.get(IF) & 0x3fff != 0
    }
    pub fn irq_pending(&self) -> bool {
        self.irq_waiting() && self.get(IME) & 1 != 0
    }
    pub fn enable_master(&mut self) {
        self.set(IME, 1);
    }

    fn next_event(&self) -> u32 {
        let line = if self.line_cycle < HBLANK_AT { HBLANK_AT } else { LINE_CYCLES } - self.line_cycle;
        let timers = self.timers.iter().filter(|t| t.enabled() && !t.cascades());
        timers.map(|t| (0x1_0000 - t.counter as u32) * t.prescale() - t.fraction).fold(line, u32::min)
    }

    fn check_keypad(&mut self) {
        let c = self.get(KEYCNT);
        let (mask, pressed) = (c & 0x3ff, !self.keys & 0x3ff);
        let hit = if c & 0x8000 != 0 { pressed & mask == mask } else { pressed & mask != 0 };
        if c & 0x4000 != 0 && mask != 0 && hit {
            self.raise(IRQ_KEYPAD);
        }
    }

    fn set_input(&mut self, input: Input) {
        self.keys = BUTTONS.iter().enumerate().filter(|(_, b)| input.held(**b)).fold(0x3ff, |k, (i, _)| k & !(1 << i));
        self.check_keypad();
    }
}

impl Gba {
    /// Bring the hardware up to date with the cycles the CPU has spent.
    pub(crate) fn sync(&mut self) {
        let spent = self.io.slice - self.cpu.budget;
        self.io.slice = self.cpu.budget;
        if spent > 0 {
            self.advance(spent as u32);
        }
    }

    /// Set how long the CPU may run before something needs attention.
    pub(crate) fn reschedule(&mut self) {
        let now = self.stop || self.io.irq_pending() && self.cpu.irq_enabled();
        self.io.slice = if now { 0 } else { self.io.next_event() as i32 };
        self.cpu.budget = self.io.slice;
    }

    /// Sleep until an enabled interrupt arrives.
    pub(crate) fn halt(&mut self) {
        while !self.io.irq_waiting() && !self.stop {
            self.advance(self.io.next_event());
        }
    }

    fn advance(&mut self, mut cycles: u32) {
        while cycles > 0 {
            let n = cycles.min(self.io.next_event());
            cycles -= n;
            self.io.sound.advance(n as u64);
            self.advance_timers(n);
            self.io.line_cycle += n;
            if self.io.line_cycle == HBLANK_AT {
                self.hblank();
            } else if self.io.line_cycle == LINE_CYCLES {
                self.io.line_cycle = 0;
                self.next_line();
            }
        }
    }

    fn advance_timers(&mut self, cycles: u32) {
        let mut carry = 0;
        for i in 0..4 {
            let t = &mut self.io.timers[i];
            if !t.enabled() {
                carry = 0;
                continue;
            }
            let ticks = if t.cascades() && i > 0 {
                carry
            } else {
                t.fraction += cycles;
                let n = t.fraction / t.prescale();
                t.fraction %= t.prescale();
                n
            };
            carry = t.count(ticks);
            if carry > 0 && t.control & 0x40 != 0 {
                self.io.raise(IRQ_TIMER0 << i);
            }
            if i < 2 {
                // More than one at a time only happens if the timer runs
                // faster than any sound.
                for _ in 0..carry.min(32) {
                    let hungry = self.io.sound.timer(i);
                    for n in (0..2).filter(|n| hungry >> n & 1 != 0) {
                        self.start_dma(DmaStart::Fifo(0x0400_0000 + sound::FIFO + 4 * n));
                    }
                }
            }
        }
    }

    fn hblank(&mut self) {
        let y = self.io.get(VCOUNT);
        if (y as usize) < HEIGHT {
            self.ppu.render_line(y as usize, &self.io.regs);
        }
        let stat = self.io.get(DISPSTAT) | 2;
        self.io.set(DISPSTAT, stat);
        if stat & 0x10 != 0 {
            self.io.raise(IRQ_HBLANK);
        }
        if (y as usize) < HEIGHT {
            self.start_dma(DmaStart::HBlank);
        }
    }

    fn next_line(&mut self) {
        let y = (self.io.get(VCOUNT) + 1) % LINES;
        self.io.set(VCOUNT, y);
        let mut stat = self.io.get(DISPSTAT) & !7;
        // The flag is already clear on the last line.
        if (HEIGHT as u16..LINES - 1).contains(&y) {
            stat |= 1;
        }
        if stat >> 8 == y {
            stat |= 4;
        }
        self.io.set(DISPSTAT, stat);
        if stat & 4 != 0 && stat & 0x20 != 0 {
            self.io.raise(IRQ_VCOUNT);
        }
        if y as usize == HEIGHT {
            if stat & 8 != 0 {
                self.io.raise(IRQ_VBLANK);
            }
            self.start_dma(DmaStart::VBlank);
            self.ppu.latch_affine(&self.io.regs, None);
            self.present();
        }
    }

    fn present(&mut self) {
        self.ppu.finish();
        let Picture(pixels) = &self.ppu.picture;
        self.host.interpreted(self.interpreted);
        match self.host.present(Frame { width: WIDTH, height: HEIGHT, pixels }) {
            Some(inputs) => self.io.set_input(inputs[0]),
            None => self.stop = true,
        }
        self.samples.clear();
        self.io.sound.take(&mut self.samples);
        self.host.play(&self.samples);
        if lift_runtime::system::autosave_due(self.host.frame) {
            self.write_save();
        }
    }

    fn start_dma(&mut self, when: DmaStart) {
        for ch in 0..4 {
            let c = self.io.get(DMA0 + 12 * ch as u32 + 10);
            let start = match c >> 12 & 3 {
                0 => DmaStart::Now,
                1 => DmaStart::VBlank,
                2 => DmaStart::HBlank,
                // The two channels in the middle feed the sound unit. For the
                // last one this means video capture.
                _ if ch == 1 || ch == 2 => DmaStart::Fifo(self.io.dma[ch].dst & !3),
                _ => continue,
            };
            if c & 0x8000 != 0 && start == when {
                self.run_dma(ch, c);
            }
        }
    }

    fn run_dma(&mut self, ch: usize, control: u16) {
        let base = DMA0 + 12 * ch as u32;
        if control >> 12 & 3 == 3 {
            return self.run_fifo_dma(ch, control);
        }
        let max = if ch == 3 { 0x1_0000 } else { 0x4000 };
        let count = match self.io.get(base + 8) as u32 & (max - 1) {
            0 => max,
            n => n,
        };
        let unit = if control & 0x400 != 0 { 4 } else { 2u32 };
        let step = |mode: u16| match mode & 3 {
            1 => unit.wrapping_neg(),
            2 => 0,
            _ => unit,
        };
        let (dst_step, src_step) = (step(control >> 5), step(control >> 7));
        let Dma { mut src, mut dst } = self.io.dma[ch];
        (src, dst) = (src & !(unit - 1), dst & !(unit - 1));
        for _ in 0..count {
            if unit == 4 {
                let v = self.load32(src);
                self.store32(dst, v);
            } else {
                let v = self.load16(src);
                self.store16(dst, v);
            }
            src = src.wrapping_add(src_step);
            dst = dst.wrapping_add(dst_step);
        }
        self.save.finish_transfer();
        let reload = control >> 5 & 3 == 3;
        self.io.dma[ch] = Dma { src, dst: if reload { self.io.get32(base + 4) & 0x0fff_ffff } else { dst } };
        let repeats = control & 0x200 != 0 && control >> 12 & 3 != 0;
        if !repeats {
            self.io.set(base + 10, control & !0x8000);
        }
        if control & 0x4000 != 0 {
            self.io.raise(IRQ_DMA0 << ch);
        }
    }

    /// Four words, whatever the registers say about size and destination.
    fn run_fifo_dma(&mut self, ch: usize, control: u16) {
        let Dma { mut src, dst } = self.io.dma[ch];
        for _ in 0..4 {
            let v = self.load32(src);
            for b in v.to_le_bytes() {
                self.io.sound.write(dst & 0xfc, b);
            }
            src = match control >> 7 & 3 {
                1 => src.wrapping_sub(4),
                2 => src,
                _ => src.wrapping_add(4),
            };
        }
        self.io.dma[ch].src = src;
        if control & 0x200 == 0 {
            self.io.set(DMA0 + 12 * ch as u32 + 10, control & !0x8000);
        }
        if control & 0x4000 != 0 {
            self.io.raise(IRQ_DMA0 << ch);
        }
    }

    pub(crate) fn io_read(&mut self, a: u32) -> u16 {
        let r = a & 0xff_ffff;
        if r >= 0x400 {
            return if a == DEBUG_ENABLE && self.debug_on { 0x1dea } else { 0 };
        }
        match r {
            DISPSTAT | VCOUNT | IF | 0x084 | 0x100..=0x10e => {
                self.sync();
                self.reschedule();
            }
            _ => {}
        }
        match r {
            0x100..=0x10e if r & 2 == 0 => self.io.timers[(r as usize - 0x100) / 4].counter,
            KEYINPUT => self.io.keys,
            _ if sound::REGISTERS.contains(&r) => {
                u16::from_le_bytes([self.io.sound.read(r), self.io.sound.read(r + 1)])
            }
            // Write-only registers.
            0x010..=0x046 | 0x04c | 0x054 => 0,
            0x0b0..=0x0de if (r - DMA0) % 12 != 10 => 0,
            _ => self.io.get(r),
        }
    }

    pub(crate) fn io_write8(&mut self, a: u32, v: u8) {
        let r = a & 0xff_ffff;
        if (DEBUG_TEXT..DEBUG_TEXT + 256).contains(&a) {
            self.debug_text[(a - DEBUG_TEXT) as usize] = v;
            return;
        }
        if r == HALTCNT {
            self.sync();
            self.halt();
            self.reschedule();
            return;
        }
        if r >= 0x400 {
            return;
        }
        if sound::REGISTERS.contains(&r) {
            // Writing half of a register must not start a note in the other.
            self.sync();
            self.io.sound.write(r, v);
            self.reschedule();
            return;
        }
        let shift = 8 * (r & 1);
        let old = match r & !1 {
            // Writing ones acknowledges; leave the other byte alone.
            IF => 0,
            0x100..=0x10e if r & 2 == 0 => self.io.timers[(r as usize - 0x100) / 4].reload,
            even => self.io.get(even),
        };
        self.io_write16(a & !1, old & !(0xff << shift) | (v as u16) << shift);
    }

    pub(crate) fn io_write16(&mut self, a: u32, v: u16) {
        let r = a & 0xff_ffff;
        if r >= 0x400 {
            return self.debug_write(a, v);
        }
        match r {
            // These only affect drawing.
            0x000 | 0x008..=0x026 | 0x040..=0x05e => return self.io.set(r, v),
            BG2X..=BG3Y_H => {
                self.io.set(r, v);
                if matches!(r, 0x028..=0x02e | 0x038..=0x03e) {
                    self.ppu.latch_affine(&self.io.regs, Some(r));
                }
                return;
            }
            KEYINPUT | VCOUNT => return,
            _ => {}
        }
        self.sync();
        match r {
            DISPSTAT => {
                let status = self.io.get(DISPSTAT) & 7;
                self.io.set(DISPSTAT, v & !7 | status);
            }
            IF => {
                let left = self.io.get(IF) & !v;
                self.io.set(IF, left);
            }
            KEYCNT => {
                self.io.set(KEYCNT, v);
                self.io.check_keypad();
            }
            0x100..=0x10e => {
                let t = &mut self.io.timers[((r - TIMER0) / 4) as usize];
                if r & 2 == 0 {
                    t.reload = v;
                } else {
                    if v & 0x80 != 0 && !t.enabled() {
                        t.counter = t.reload;
                        t.fraction = 0;
                    }
                    t.control = v;
                    self.io.set(r, v);
                }
            }
            0x0b0..=0x0de => {
                let was_on = self.io.get(r) & 0x8000 != 0;
                self.io.set(r, v);
                if (r - DMA0) % 12 == 10 && v & 0x8000 != 0 && !was_on {
                    let base = r - 10;
                    let ch = ((r - DMA0) / 12) as usize;
                    self.io.dma[ch] =
                        Dma { src: self.io.get32(base) & 0x0fff_ffff, dst: self.io.get32(base + 4) & 0x0fff_ffff };
                    if v >> 12 & 3 == 0 {
                        self.run_dma(ch, v);
                    }
                }
            }
            SIOCNT => {
                // Nothing is connected: a transfer finishes at once.
                self.io.set(SIOCNT, v & !0x80);
                if v & 0x4080 == 0x4080 {
                    self.io.raise(IRQ_SERIAL);
                }
            }
            _ if sound::REGISTERS.contains(&r) => {
                let [low, high] = v.to_le_bytes();
                self.io.sound.write(r, low);
                self.io.sound.write(r + 1, high);
            }
            _ => self.io.set(r, v),
        }
        self.reschedule();
    }

    fn debug_write(&mut self, a: u32, v: u16) {
        match a {
            DEBUG_ENABLE => self.debug_on = v == 0xc0de,
            DEBUG_FLAGS if self.debug_on && v & 0x100 != 0 => {
                let text = self.debug_text.split(|&b| b == 0).next().unwrap_or(&[]);
                let text = String::from_utf8_lossy(text).into_owned();
                println!("{text}");
                self.log.push(text);
                self.debug_text.fill(0);
            }
            _ if (DEBUG_TEXT..DEBUG_TEXT + 256).contains(&a) => {
                let i = (a - DEBUG_TEXT) as usize;
                self.debug_text[i..i + 2].copy_from_slice(&v.to_le_bytes());
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Timer;

    #[test]
    fn timer_overflows() {
        let mut t = Timer { reload: 0xfffe, counter: 0xffff, control: 0x80, fraction: 0 };
        assert_eq!(t.count(1), 1);
        assert_eq!(t.counter, 0xfffe);
        assert_eq!(t.count(5), 2);
        assert_eq!(t.counter, 0xffff);
        assert_eq!(t.count(0), 0);
    }
}
