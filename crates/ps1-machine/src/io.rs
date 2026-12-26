//! The I/O ports: interrupt controller, DMA, root counters and controllers.

use crate::machine::Ps1;
use crate::mdec::Mdec;

pub const VBLANK: u32 = 1;
pub const CDROM: u32 = 1 << 2;
pub const DMA: u32 = 1 << 3;
pub const TIMER0: u32 = 1 << 4;
pub const PAD: u32 = 1 << 7;
pub const SPU: u32 = 1 << 9;

/// A root counter.
#[derive(Clone, Copy, Default)]
pub struct Timer {
    pub count: u32,
    pub mode: u32,
    pub target: u32,
    /// Cycles not yet counted.
    rest: u64,
}

#[derive(Clone, Copy, Default)]
pub struct Channel {
    address: u32,
    block: u32,
    control: u32,
}

#[derive(Default)]
pub struct Io {
    pub status: u32,
    pub mask: u32,
    pub dma: [Channel; 7],
    dpcr: u32,
    dicr: u32,
    pub timers: [Timer; 3],
    /// Buttons of the two controllers, as they report them: 0 is pressed.
    pub buttons: [u16; 2],
    pad_control: u16,
    pad_mode: u16,
    pad_baud: u16,
    pad_step: u8,
    pad_data: Option<u8>,
    /// Whether the exchange is with the memory card.
    pad_card: bool,
    pub pad_interrupt: Option<u64>,
    pub(crate) mdec: Mdec,
}

impl Io {
    pub fn new() -> Io {
        Io { buttons: [0xffff; 2], dpcr: 0x0765_4321, ..Io::default() }
    }
}

impl Timer {
    /// Cycles per count of counter `n`.
    fn period(&self, n: usize) -> u64 {
        let source = self.mode >> 8 & 3;
        match n {
            // Dot clock, at 320 pixels.
            0 if source & 1 != 0 => 5,
            // Horizontal blank.
            1 if source & 1 != 0 => 2146,
            2 if source & 2 != 0 => 8,
            _ => 1,
        }
    }

    /// True if it interrupts.
    fn advance(&mut self, n: usize, cycles: u64) -> bool {
        self.rest += cycles;
        let steps = self.rest / self.period(n);
        self.rest %= self.period(n);
        if steps == 0 {
            return false;
        }
        let old = self.count as u64;
        let new = old + steps;
        let target = self.target as u64;
        let reset = self.mode & 8 != 0 && target != 0;
        let hit = old < target && new >= target || reset && new >= target + target;
        let full = !reset && new > 0xffff;
        self.count = if reset && old <= target { (new % (target + 1)) as u32 } else { new as u32 & 0xffff };
        self.mode |= (hit as u32) << 11 | (full as u32) << 12;
        hit && self.mode & 0x10 != 0 || full && self.mode & 0x20 != 0
    }

    /// Cycles until it next interrupts, if it will.
    pub fn until_interrupt(&self, n: usize) -> u64 {
        let at = match (self.mode & 0x10 != 0, self.mode & 0x20 != 0) {
            (true, _) if self.target > self.count => self.target,
            (true, _) => self.target + 0x1_0000,
            (_, true) => 0x1_0000,
            _ => return u64::MAX,
        };
        ((at - self.count.min(at)) as u64 * self.period(n)).max(64)
    }
}

impl Ps1 {
    pub(crate) fn raise(&mut self, what: u32) {
        self.io.status |= what;
    }

    pub(crate) fn advance_timers(&mut self, cycles: u64) {
        for n in 0..3 {
            if self.io.timers[n].advance(n, cycles) {
                self.raise(TIMER0 << n);
            }
        }
    }

    /// Ports from `1F801000`. `size` is 1, 2 or 4.
    pub(crate) fn port_read(&mut self, port: u32, size: u32) -> u32 {
        self.sync();
        match port {
            0x040 => self.io.pad_data.take().unwrap_or(0xff) as u32,
            // Ready to send, something received, and the interrupt request.
            0x044 => 5 | (self.io.pad_data.is_some() as u32) << 1 | (self.io.status & PAD) << 2,
            0x048 => self.io.pad_mode as u32,
            0x04a => self.io.pad_control as u32,
            0x04e => self.io.pad_baud as u32,
            // The serial port, with nothing connected.
            0x054 => 5,
            0x070 => self.io.status,
            0x074 => self.io.mask,
            0x080..=0x0ef => {
                let c = self.io.dma[(port as usize - 0x80) / 16];
                let v = [c.address, c.block, c.control, 0][(port as usize / 4) & 3];
                v >> (8 * (port & 3))
            }
            0x0f0 => self.io.dpcr,
            0x0f4..=0x0f7 => self.io.dicr >> (8 * (port & 3)),
            0x100..=0x12f => {
                let n = (port as usize - 0x100) / 16;
                let t = &mut self.io.timers[n.min(2)];
                match port & 0xc {
                    0 => t.count,
                    4 => {
                        let v = t.mode;
                        t.mode &= !0x1800;
                        v
                    }
                    _ => t.target,
                }
            }
            0x800..=0x803 => {
                let mut v = self.cdrom.read(port - 0x800) as u32;
                for k in 1..size {
                    v |= (self.cdrom.read(port - 0x800) as u32) << (8 * k);
                }
                v
            }
            0x810 => self.gpu.read(),
            0x814 => self.gpu.status(self.odd_line()),
            0x820 => self.io.mdec.read(),
            0x824 => self.io.mdec.status(),
            0xc00..=0xfff => {
                let low = self.spu.read(port - 0xc00) as u32;
                if size == 4 {
                    low | (self.spu.read(port - 0xc00 + 2) as u32) << 16
                } else {
                    low >> (8 * (port & 1))
                }
            }
            _ => 0,
        }
    }

    pub(crate) fn port_write(&mut self, port: u32, size: u32, v: u32) {
        self.sync();
        match port {
            0x040 => self.pad_send(v as u8),
            0x048 => self.io.pad_mode = v as u16,
            0x04a => {
                self.io.pad_control = v as u16;
                if v & 0x10 != 0 {
                    self.io.status &= !PAD;
                }
                // Deselecting or resetting ends the exchange.
                if v & 0x40 != 0 || v & 2 == 0 {
                    self.io.pad_step = 0;
                    self.io.pad_data = None;
                }
            }
            0x04e => self.io.pad_baud = v as u16,
            0x070 => self.io.status &= v,
            0x074 => self.io.mask = v & 0x7ff,
            0x080..=0x0ef => {
                let n = (port as usize - 0x80) / 16;
                let c = &mut self.io.dma[n];
                match port & 0xc {
                    0 => c.address = v & 0xff_ffff,
                    4 => c.block = v,
                    8 => {
                        c.control = v;
                        self.start_dma(n);
                    }
                    _ => {}
                }
            }
            0x0f0 => self.io.dpcr = v,
            0x0f4..=0x0f7 => {
                let shift = 8 * (port & 3);
                let mask = if size == 4 { u32::MAX } else { ((1 << (8 * size)) - 1) << shift };
                let v = v << shift;
                let flags = self.io.dicr & !(v & mask) & 0x7f00_0000;
                self.update_dicr(self.io.dicr & !mask & 0x00ff_ffff | v & mask & 0x00ff_ffff | flags);
            }
            0x100..=0x12f => {
                let t = &mut self.io.timers[((port as usize - 0x100) / 16).min(2)];
                match port & 0xc {
                    0 => t.count = v & 0xffff,
                    4 => {
                        t.mode = v & 0x3ff;
                        t.count = 0;
                    }
                    _ => t.target = v & 0xffff,
                }
            }
            0x800..=0x803 => {
                let now = self.now;
                self.cdrom.write(port - 0x800, v as u8, now);
            }
            0x810 => self.gpu.gp0(v),
            0x814 => self.gpu.gp1(v),
            0x820 => self.io.mdec.write(v),
            0x824 => {
                if v & 1 << 31 != 0 {
                    self.io.mdec.reset();
                }
            }
            0xc00..=0xfff => {
                self.spu.write(port - 0xc00, v as u16);
                if size == 4 {
                    self.spu.write(port - 0xc00 + 2, (v >> 16) as u16);
                }
            }
            _ => {}
        }
        self.reschedule();
    }

    /// Whether the line being drawn is odd, as `GPUSTAT` says.
    fn odd_line(&self) -> bool {
        let line = self.line();
        if line >= 240 {
            false
        } else if self.gpu.interlaced() {
            self.host.frame & 1 != 0
        } else {
            line & 1 != 0
        }
    }

    fn pad_send(&mut self, v: u8) {
        if self.io.pad_control & 2 == 0 {
            return;
        }
        let slot = (self.io.pad_control >> 13 & 1) as usize;
        let buttons = self.io.buttons[slot];
        if self.io.pad_step == 0 {
            self.io.pad_card = v == 0x81;
        }
        // A digital pad, or the memory card beside it.
        let (reply, more) = match (self.io.pad_step, v) {
            (0, 0x81) => (0xff, true),
            (step, _) if self.io.pad_card && step != 0xff => self.cards[slot].serial(step, v),
            (0, 0x01) => (0xff, true),
            (1, 0x42) => (0x41, true),
            (2, _) => (0x5a, true),
            (3, _) => (buttons as u8, true),
            (4, _) => ((buttons >> 8) as u8, false),
            _ => (0xff, false),
        };
        self.io.pad_data = Some(reply);
        self.io.pad_step = if more { self.io.pad_step + 1 } else { 0xff };
        if more && self.io.pad_control & 0x1000 != 0 {
            self.io.pad_interrupt = Some(self.now + 500);
        }
    }

    fn update_dicr(&mut self, v: u32) {
        let master = v & 1 << 15 != 0 || v & 1 << 23 != 0 && (v >> 16 & v >> 24 & 0x7f) != 0;
        let was = self.io.dicr >> 31 != 0;
        self.io.dicr = v & 0x7fff_ffff | (master as u32) << 31;
        if master && !was {
            self.raise(DMA);
        }
    }

    /// Transfers happen at once.
    fn start_dma(&mut self, n: usize) {
        let c = self.io.dma[n];
        let sync = c.control >> 9 & 3;
        if c.control & 1 << 24 == 0 || sync == 0 && c.control & 1 << 28 == 0 {
            return;
        }
        let from_ram = c.control & 1 != 0;
        let step = if c.control & 2 != 0 { 4u32.wrapping_neg() } else { 4 };
        let words = match sync {
            0 => (c.block.wrapping_sub(1) & 0xffff) + 1,
            _ => (c.block & 0xffff) * (c.block >> 16),
        }
        .min(0x8_0000);
        let mut address = c.address & 0x1f_fffc;
        // The video decoder hands out nothing before it has its input.
        if n == 1 && !self.io.mdec.has(words as usize) {
            return;
        }
        if n == 2 && sync == 2 {
            // A list of packets, linked by their first words.
            for _ in 0..0x4_0000 {
                let header = self.load32(address);
                for k in 0..header >> 24 {
                    let word = self.load32(address + 4 + 4 * k);
                    self.gpu.gp0(word);
                }
                if header & 0x80_0000 != 0 {
                    break;
                }
                address = header & 0x1f_fffc;
            }
            self.io.dma[n].address = 0xff_ffff;
        } else {
            for k in 0..words {
                match (n, from_ram) {
                    // An empty ordering table, each entry pointing back.
                    (6, _) => {
                        let v = if k + 1 == words { 0x00ff_ffff } else { address.wrapping_sub(4) & 0x1f_fffc };
                        self.store32(address, v);
                        address = address.wrapping_sub(4) & 0x1f_fffc;
                        continue;
                    }
                    (2, true) => {
                        let v = self.load32(address);
                        self.gpu.gp0(v);
                    }
                    (2, false) => {
                        let v = self.gpu.read();
                        self.store32(address, v);
                    }
                    (3, _) => {
                        let v = u32::from_le_bytes(std::array::from_fn(|_| self.cdrom.data()));
                        self.store32(address, v);
                    }
                    (4, true) => {
                        let v = self.load32(address);
                        self.spu.store(v as u16);
                        self.spu.store((v >> 16) as u16);
                    }
                    (4, false) => {
                        let v = self.spu.load() as u32 | (self.spu.load() as u32) << 16;
                        self.store32(address, v);
                    }
                    (0, true) => {
                        let v = self.load32(address);
                        self.io.mdec.write(v);
                    }
                    (1, false) => {
                        let v = self.io.mdec.read();
                        self.store32(address, v);
                    }
                    _ => {}
                }
                address = address.wrapping_add(step) & 0x1f_fffc;
            }
        }
        self.io.dma[n].control &= !(1 << 24 | 1 << 28);
        if self.io.dicr & 1 << (16 + n) != 0 {
            self.update_dicr(self.io.dicr | 1 << (24 + n));
        }
        // It may be what a waiting transfer from the decoder needs.
        if n == 0 {
            self.start_dma(1);
        }
    }
}
