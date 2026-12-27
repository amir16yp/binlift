//! The SA-1: a second 65C816 on the cartridge at 10.74 MHz, with its own
//! memory map, 2K of fast RAM, and units for DMA, character conversion,
//! arithmetic and reading bit streams.
//!
//! It runs the same ROM as the console's CPU, so the same lifted code serves
//! both. This is everything but the CPU: [`crate::Machine`] runs that.
//!
//! Approximations: neither CPU slows the other down on the buses they share,
//! the write protection registers are not enforced, and DMA takes no time.

use lift_65816::State;

pub const IRAM: usize = 0x800;

/// What crosses over from one side to the other.
#[derive(Default)]
pub struct Sa1 {
    pub iram: Vec<u8>,
    /// The registers `$2200` to `$225F`, as last written.
    r: Vec<u8>,
    /// The second CPU while the first one runs, and the other way round.
    pub cpu: State,
    /// The master clock up to which it has run, and how far a block then ran
    /// past it, in the units of the lifted code.
    pub time: u64,
    pub debt: i64,
    /// What is left of the time slice while an interrupt is looked at.
    pub rest: i32,
    /// Where interpreted execution of it was expected next.
    pub expected: u64,
    pub interpreted: u64,
    pub waiting: bool,
    pub stopped: bool,
    /// Set when the console releases it from reset.
    pub starting: bool,
    /// It asked for the console's attention (`$2300` bit 7), and the console
    /// for its (`$2301` bit 7).
    to_console: bool,
    from_console: bool,
    nmi: bool,
    nmi_taken: bool,
    dma_done: bool,
    timer: bool,
    /// A character conversion is waiting for the console to copy it.
    converting: bool,
    convert_irq: bool,
    /// The line of the second kind of conversion.
    line: u8,
    /// Where the timer counts from.
    timer_from: u64,
    latched: (u16, u16),
    result: u64,
    overflow: bool,
    /// Bits already taken from the byte at the stream's address.
    bit: u32,
}

impl Sa1 {
    pub fn new() -> Sa1 {
        let mut s = Sa1 { iram: vec![0; IRAM], r: vec![0; 0x60], ..Sa1::default() };
        s.r[0x00] = 0x20;
        for n in 0..4 {
            s.r[0x20 + n] = n as u8;
        }
        s
    }

    fn word(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.r[at], self.r[at + 1]])
    }

    fn long(&self, at: usize) -> u32 {
        self.word(at) as u32 | (self.r[at + 2] as u32) << 16
    }

    /// Whether the console holds it in reset or has stopped it.
    pub fn held(&self) -> bool {
        self.r[0x00] & 0x60 != 0 || self.stopped
    }

    pub fn reset_vector(&self) -> u16 {
        self.word(0x03)
    }

    /// The vector of an interrupt that is due, and whether it is the one that
    /// cannot be masked.
    pub fn pending(&self, masked: bool) -> Option<(u16, bool)> {
        let enabled = self.r[0x0a];
        if self.nmi && !self.nmi_taken && enabled & 0x10 != 0 {
            return Some((self.word(0x05), true));
        }
        (self.irq_line() && !masked).then(|| (self.word(0x07), false))
    }

    /// Whether anything asks for an interrupt, masked or not.
    pub fn irq_line(&self) -> bool {
        let enabled = self.r[0x0a];
        self.from_console && enabled & 0x80 != 0
            || self.timer && enabled & 0x40 != 0
            || self.dma_done && enabled & 0x20 != 0
    }

    pub fn take_nmi(&mut self) {
        self.nmi_taken = true;
    }

    /// Whether it asks the console for an interrupt.
    pub fn console_irq(&self) -> bool {
        let enabled = self.r[0x01];
        self.to_console && enabled & 0x80 != 0 || self.convert_irq && enabled & 0x20 != 0
    }

    /// The vector the console reads in place of the cartridge's.
    pub fn console_vector(&self, a: u32) -> Option<u8> {
        let (scnt, at) = (self.r[0x09], a & 1);
        match a & !1 {
            0xffea if scnt & 0x10 != 0 => Some(self.r[0x0c + at as usize]),
            0xffee if scnt & 0x40 != 0 => Some(self.r[0x0e + at as usize]),
            _ => None,
        }
    }

    /// The place in ROM that an address shows to either CPU, as a `HiROM`
    /// address of the first 4 MB or beyond.
    pub fn rom_offset(&self, a: u32) -> Option<usize> {
        let (bank, low) = (a >> 16 & 0xff, (a & 0xffff) as usize);
        let area = |n: usize| self.r[0x20 + n];
        if bank >= 0xc0 {
            let block = (area((bank as usize >> 4) & 3) & 7) as usize;
            return Some(block << 20 | (bank as usize & 15) << 16 | low);
        }
        if bank & 0x40 != 0 || low < 0x8000 {
            return None;
        }
        let n = ((bank >> 5 & 1) | (bank >> 6 & 2)) as usize;
        let block = if area(n) & 0x80 != 0 { (area(n) & 7) as usize } else { n };
        Some(block << 20 | (bank as usize & 0x1f) << 15 | low & 0x7fff)
    }

    /// The part of BW-RAM in the console's window at `$6000`.
    pub fn console_window(&self, low: u32) -> usize {
        (self.r[0x24] & 0x1f) as usize * 0x2000 + (low as usize & 0x1fff)
    }

    /// The window of its own at `$6000`, which may show BW-RAM as pixels.
    pub fn own_window(&self, low: u32) -> (usize, bool) {
        let at = (low as usize) & 0x1fff;
        if self.r[0x25] & 0x80 != 0 {
            ((self.r[0x25] & 0x7f) as usize * 0x2000 + at, true)
        } else {
            ((self.r[0x25] & 0x1f) as usize * 0x2000 + at, false)
        }
    }

    /// Which byte of BW-RAM holds pixel `at`, with its shift and mask.
    pub fn pixel(&self, at: usize) -> (usize, u32, u8) {
        if self.r[0x3f] & 0x80 != 0 {
            (at / 4, (at as u32 & 3) * 2, 3)
        } else {
            (at / 2, (at as u32 & 1) * 4, 15)
        }
    }

    /// The console's read of a register.
    pub fn console_read(&mut self, a: u32) -> Option<u8> {
        (a == 0x2300).then(|| {
            (self.to_console as u8) << 7
                | (self.r[0x09] & 0x40)
                | (self.convert_irq as u8) << 5
                | (self.r[0x09] & 0x1f)
        })
    }

    /// Its own read of a register; the bit stream is read by the caller.
    pub fn read(&mut self, a: u32, now: u64) -> u8 {
        match a {
            0x2301 => {
                (self.from_console as u8) << 7
                    | (self.timer as u8) << 6
                    | (self.dma_done as u8) << 5
                    | (self.nmi as u8) << 4
                    | (self.r[0x00] & 15)
            }
            0x2302 => {
                let (h, v) = self.counters(now);
                self.latched = (h, v);
                h as u8
            }
            0x2303 => (self.latched.0 >> 8) as u8,
            0x2304 => self.latched.1 as u8,
            0x2305 => (self.latched.1 >> 8) as u8,
            0x2306..=0x230a => (self.result >> (8 * (a - 0x2306))) as u8,
            0x230b => (self.overflow as u8) << 7,
            _ => 0,
        }
    }

    /// Both CPUs write here; each has its own registers. Returns whether the
    /// write asks for a DMA to happen now.
    pub fn write(&mut self, a: u32, v: u8, own: bool, now: u64) -> bool {
        let n = (a - 0x2200) as usize;
        if n >= 0x60 {
            return false;
        }
        // The console's side: control, interrupts, vectors and the ROM banks.
        let console = matches!(n, 0x00..=0x08 | 0x20..=0x24 | 0x26 | 0x28 | 0x29);
        let both = matches!(n, 0x31..=0x37);
        if !both && own == console {
            return false;
        }
        let old = self.r[n];
        self.r[n] = v;
        match n {
            0x00 => {
                if v & 0x80 != 0 {
                    self.from_console = true;
                }
                if v & 0x10 != 0 {
                    self.nmi = true;
                    self.nmi_taken = false;
                }
                if old & 0x20 != 0 && v & 0x20 == 0 {
                    self.starting = true;
                    self.stopped = false;
                    self.waiting = false;
                }
            }
            0x02 => {
                if v & 0x80 != 0 {
                    self.to_console = false;
                }
                if v & 0x20 != 0 {
                    self.convert_irq = false;
                }
            }
            0x09 => {
                if v & 0x80 != 0 {
                    self.to_console = true;
                }
            }
            0x0b => {
                self.from_console &= v & 0x80 == 0;
                self.timer &= v & 0x40 == 0;
                self.dma_done &= v & 0x20 == 0;
                if v & 0x10 != 0 {
                    self.nmi = false;
                }
            }
            0x11 => self.timer_from = now,
            0x31 => {
                if v & 0x80 != 0 {
                    self.converting = false;
                }
            }
            0x36 | 0x37 => return self.dma_starts(n),
            0x47 | 0x4f => self.convert_line(n & 8),
            0x50 => {
                if v & 2 != 0 {
                    self.result = 0;
                    self.overflow = false;
                }
            }
            0x54 => self.calculate(),
            0x58 => {
                if v & 0x80 == 0 {
                    self.advance();
                }
            }
            0x5b => self.bit = 0,
            _ => {}
        }
        false
    }

    fn dma_starts(&mut self, n: usize) -> bool {
        let control = self.r[0x30];
        if control & 0x80 == 0 {
            return false;
        }
        if control & 0x20 != 0 {
            // The first kind of conversion happens as the console reads.
            if control & 0x10 != 0 && n == 0x36 {
                self.converting = true;
                self.convert_irq = true;
                self.line = 0;
            }
            return false;
        }
        let to_bwram = control & 0x04 != 0;
        n == if to_bwram { 0x37 } else { 0x36 }
    }

    /// What to copy: source kind, source, whether to BW-RAM, destination, size.
    pub fn dma(&mut self) -> (u8, u32, bool, u32, u32) {
        self.dma_done = true;
        let control = self.r[0x30];
        (control & 3, self.long(0x32), control & 0x04 != 0, self.long(0x35), self.word(0x38) as u32)
    }

    /// Bytes per line of pixels of 8 pixels, and bits per pixel.
    fn format(&self) -> (usize, usize) {
        let bits = 8 >> (self.r[0x31] & 3).min(2);
        (1 << (self.r[0x31] >> 2 & 7).min(5), bits)
    }

    /// The console copies from BW-RAM while a conversion is on: it gets planes.
    pub fn converted(&self, at: usize, bwram: &[u8]) -> Option<u8> {
        if !self.converting || bwram.is_empty() {
            return None;
        }
        let (width, bits) = self.format();
        let start = self.long(0x32) as usize & 0x3_ffff;
        let offset = (at + 0x4_0000 - start) & 0x3_ffff;
        let (tile, within) = (offset / (8 * bits), offset % (8 * bits));
        let (y, plane) = (within % 16 / 2, within / 16 * 2 + within % 2);
        let row = start + (tile / width * 8 + y) * width * bits + tile % width * bits;
        let per_byte = 8 / bits;
        let mut v = 0;
        for x in 0..8 {
            let pixel = bwram[(row + x / per_byte) % bwram.len()] >> (x % per_byte * bits);
            v |= (pixel >> plane & 1) << (7 - x);
        }
        Some(v)
    }

    fn convert_line(&mut self, from: usize) {
        if self.r[0x30] & 0xb0 != 0xa0 {
            return;
        }
        let (_, bits) = self.format();
        let line = self.line as usize;
        let mut at = self.long(0x35) as usize & (IRAM - 1) & !(16 * bits - 1);
        at += (line & 8) * bits + (line & 7) * 2;
        for plane in 0..bits {
            let v = (0..8).fold(0, |v, x| v | (self.r[0x40 + from + x] >> plane & 1) << (7 - x));
            self.iram[(at + ((plane & 6) << 3) + (plane & 1)) % IRAM] = v;
        }
        self.line = (self.line + 1) & 15;
    }

    fn calculate(&mut self) {
        let a = self.word(0x51) as i16;
        let b = self.word(0x53);
        match self.r[0x50] & 3 {
            0 => self.result = (a as i32 * b as i16 as i32) as u32 as u64,
            1 => {
                self.result = match b {
                    0 => 0,
                    _ => {
                        // The remainder is never negative.
                        let remainder = (a as i32).rem_euclid(b as i32);
                        let quotient = (a as i32 - remainder) / b as i32;
                        (quotient as u16 as u64) | (remainder as u64) << 16
                    }
                };
                self.r[0x51..0x53].fill(0);
            }
            _ => {
                let sum = self.result.wrapping_add((a as i32 * b as i16 as i32) as i64 as u64);
                self.overflow = sum >> 40 != 0;
                self.result = sum & 0xff_ffff_ffff;
            }
        }
        self.r[0x53..0x55].fill(0);
    }

    /// The address of the bit stream, and the bits used of its first byte.
    pub fn stream(&self) -> (u32, u32) {
        (self.long(0x59), self.bit)
    }

    /// Whether reading the second byte of the stream moves it on.
    pub fn advances_on_read(&self) -> bool {
        self.r[0x58] & 0x80 != 0
    }

    pub fn advance(&mut self) {
        let shift = match self.r[0x58] & 15 {
            0 => 16,
            n => n as u32,
        };
        self.bit += shift;
        let at = self.long(0x59) + self.bit / 8;
        self.bit &= 7;
        self.r[0x59..0x5c].copy_from_slice(&at.to_le_bytes()[..3]);
    }

    /// Where the timer is: dots and lines, or one long count.
    fn counters(&self, now: u64) -> (u16, u16) {
        let dots = now.saturating_sub(self.timer_from) / 4;
        if self.r[0x10] & 0x80 != 0 {
            ((dots & 0x1ff) as u16, (dots >> 9 & 0x1ff) as u16)
        } else {
            ((dots % 341) as u16, (dots / 341 % 262) as u16)
        }
    }

    /// The next time after `after` that the timer asks for an interrupt.
    pub fn timer_due(&self, after: u64) -> u64 {
        let control = self.r[0x10];
        if control & 3 == 0 {
            return u64::MAX;
        }
        let (line, lines) = if control & 0x80 != 0 { (512, 512) } else { (341, 262) };
        let h = if control & 1 != 0 { self.word(0x12) as u64 & 0x1ff } else { 0 };
        let v = self.word(0x14) as u64 & 0x1ff;
        // Every line, or one line of each picture.
        let (period, at) = if control & 2 != 0 { (line * lines, v * line + h) } else { (line, h) };
        let dots = after.saturating_sub(self.timer_from) / 4;
        let mut next = dots - dots % period + at;
        if next <= dots {
            next += period;
        }
        self.timer_from + next * 4
    }

    pub fn fire_timer(&mut self) {
        self.timer = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(s: &mut Sa1, a: u32, v: u16) {
        s.write(a, v as u8, true, 0);
        s.write(a + 1, (v >> 8) as u8, true, 0);
    }

    fn result(s: &mut Sa1) -> u64 {
        (0..5).fold(0, |v, n| v | (s.read(0x2306 + n, 0) as u64) << (8 * n))
    }

    #[test]
    fn arithmetic() {
        let mut s = Sa1::new();
        set(&mut s, 0x2251, -3i16 as u16);
        set(&mut s, 0x2253, 7);
        assert_eq!(result(&mut s), -21i32 as u32 as u64);
        s.write(0x2250, 1, true, 0);
        set(&mut s, 0x2251, -7i16 as u16);
        set(&mut s, 0x2253, 2);
        // -7 = 2 * -4 + 1
        assert_eq!(result(&mut s), 1 << 16 | (-4i16 as u16 as u64));
        s.write(0x2250, 2, true, 0);
        for _ in 0..2 {
            set(&mut s, 0x2251, 100);
            set(&mut s, 0x2253, 100);
        }
        assert_eq!(result(&mut s), 20_000);
    }

    #[test]
    fn converts_characters() {
        let mut s = Sa1::new();
        // One tile wide, 4 bits, from the start of BW-RAM.
        s.write(0x2231, 1, false, 0);
        s.write(0x2230, 0xb0, true, 0);
        for n in 0..3 {
            s.write(0x2232 + n, 0, false, 0);
        }
        s.write(0x2236, 0, false, 0);
        s.write(0x2201, 0x20, false, 0);
        assert!(s.console_irq());
        let mut bwram = vec![0; 64];
        // The second row begins with the pixels 5 and 2.
        bwram[4] = 0x25;
        let byte = |n| s.converted(n, &bwram).unwrap();
        assert_eq!([byte(2), byte(3), byte(18), byte(19)], [0x80, 0x40, 0x80, 0]);
    }

    #[test]
    fn banks() {
        let mut s = Sa1::new();
        assert_eq!(s.rom_offset(0x20_8000), Some(0x10_0000));
        assert_eq!(s.rom_offset(0x80_8000), Some(0x20_0000));
        assert_eq!(s.rom_offset(0xd1_0000), Some(0x11_0000));
        s.write(0x2220, 0x85, false, 0);
        assert_eq!(s.rom_offset(0x00_8000), Some(0x50_0000));
        assert_eq!(s.rom_offset(0x00_2000), None);
    }
}
