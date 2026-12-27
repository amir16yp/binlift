//! The registers of the second processor: its interrupt controller, DMA
//! channels, timers and its end of the link to the program's processor.

use std::collections::{HashMap, VecDeque};

/// Cycles of the processor in a second.
pub(super) const CLOCK: u64 = 36_864_000;
const HBLANK: u64 = CLOCK / 15_734;

pub(super) const IRQ_VBLANK: u32 = 0;
pub(super) const IRQ_CDVD: u32 = 2;
pub(super) const IRQ_DMA: u32 = 3;
pub(super) const IRQ_SPU: u32 = 9;
pub(super) const IRQ_EVBLANK: u32 = 11;
pub(super) const IRQ_SIO2: u32 = 17;

pub(super) const CH_CDVD: usize = 3;
pub(super) const CH_SPU: usize = 4;
pub(super) const CH_SPU2: usize = 7;
pub(super) const CH_SIF0: usize = 9;
pub(super) const CH_SIF1: usize = 10;
pub(super) const CH_SIO_IN: usize = 11;
pub(super) const CH_SIO_OUT: usize = 12;
pub(super) const CHANNELS: usize = 13;

const START: u32 = 1 << 24;

/// Flags of the link.
const SIF_INIT: u32 = 0x1_0000;

#[derive(Clone, Copy, Default)]
pub(crate) struct Channel {
    pub madr: u32,
    pub bcr: u32,
    pub chcr: u32,
    pub tadr: u32,
}

impl Channel {
    /// Bytes of a transfer given as blocks of words.
    pub fn bytes(&self) -> u32 {
        let (size, count) = (self.bcr & 0xffff, self.bcr >> 16);
        4 * size * count.max(1)
    }
}

#[derive(Clone, Copy, Default)]
struct Timer {
    mode: u32,
    target: u32,
    /// Ticks of its own clock at which it was zero, and those last looked at.
    zero: u64,
    seen: u64,
}

impl Timer {
    fn period(&self, n: usize) -> u64 {
        let outside = self.mode & 0x100 != 0;
        match n {
            // Pixels, lines.
            0 if outside => 3,
            1 | 3 if outside => HBLANK,
            2 if self.mode & 0x200 != 0 => 8,
            4 | 5 => [1, 8, 16, 256][(self.mode >> 13 & 3) as usize],
            _ => 1,
        }
    }
    fn top(n: usize) -> u64 {
        if n < 3 {
            0x1_0000
        } else {
            0x1_0000_0000
        }
    }
}

/// The interrupt line of each timer.
const TIMER_IRQS: [u32; 6] = [4, 5, 6, 14, 15, 16];

/// A transfer between the two memories.
pub(crate) struct Transfer {
    pub to: u32,
    pub data: Vec<u8>,
    /// Whether the receiver is interrupted when it has arrived.
    pub interrupt: bool,
}

#[derive(Default)]
pub(crate) struct Hardware {
    pub now: u64,
    pub stat: u32,
    pub mask: u32,
    pub channels: [Channel; CHANNELS],
    pub dpcr: [u32; 3],
    /// Interrupt control of the two groups of channels.
    pub dicr: [u32; 2],
    timers: [Timer; 6],
    /// Addresses and flags of the link: from the program's processor and to it.
    pub mscom: u32,
    pub smcom: u32,
    pub msflg: u32,
    pub smflg: u32,
    /// What goes to the program's memory.
    pub outgoing: VecDeque<Transfer>,
    /// Completions of channels that take a while.
    pub completions: Vec<(u64, usize)>,
    other: HashMap<u32, u32>,
}

/// Where a channel's four registers are.
fn channel_at(a: u32) -> Option<(usize, u32)> {
    match a {
        0x1f80_1080..=0x1f80_10ef => Some(((a - 0x1f80_1080) as usize / 16, a & 12)),
        0x1f80_1500..=0x1f80_155f => Some((7 + (a - 0x1f80_1500) as usize / 16, a & 12)),
        _ => None,
    }
}

fn timer_at(a: u32) -> Option<(usize, u32)> {
    match a {
        0x1f80_1100..=0x1f80_112f => Some(((a - 0x1f80_1100) as usize / 16, a & 12)),
        0x1f80_1480..=0x1f80_14af => Some((3 + (a - 0x1f80_1480) as usize / 16, a & 12)),
        _ => None,
    }
}

impl Hardware {
    pub fn new() -> Hardware {
        // The kernel of the program's processor has set up its end.
        Hardware { msflg: SIF_INIT, ..Hardware::default() }
    }

    pub fn raise(&mut self, line: u32) {
        self.stat |= 1 << line;
    }

    /// A channel has finished.
    pub fn complete(&mut self, channel: usize) {
        self.channels[channel].chcr &= !START;
        let (group, bit) = if channel < 7 { (0, channel) } else { (1, channel - 7) };
        if self.dicr[group] & 1 << (16 + bit) != 0 {
            self.dicr[group] |= 1 << (24 + bit);
            self.raise(IRQ_DMA);
        }
    }

    pub fn complete_in(&mut self, channel: usize, cycles: u64) {
        self.completions.push((self.now + cycles, channel));
    }

    /// Whether a channel is about to finish.
    pub fn completing(&self, channel: usize) -> bool {
        self.completions.iter().any(|c| c.1 == channel)
    }

    /// Raise a line after a while.
    pub fn raise_in(&mut self, line: u32, cycles: u64) {
        self.completions.push((self.now + cycles, CHANNELS + line as usize));
    }

    pub fn enable_channel_interrupt(&mut self, channel: usize, on: bool) -> bool {
        let (group, bit) = if channel < 7 { (0, channel) } else { (1, channel - 7) };
        let enable = 1 << (16 + bit);
        let was = self.dicr[group] & enable != 0;
        // The flags are cleared by ones, so they are written as zeroes.
        let kept = self.dicr[group] & 0x7fff_ffff;
        self.dicr[group] = if on { kept | enable | 1 << 23 } else { kept & !enable };
        was
    }

    /// A channel whose interrupt waits.
    pub fn channel_pending(&self) -> Option<usize> {
        (0..CHANNELS).find(|&c| {
            let (group, bit) = if c < 7 { (0, c) } else { (1, c - 7) };
            self.dicr[group] & 1 << (24 + bit) != 0 && self.dicr[group] & 1 << (16 + bit) != 0
        })
    }

    pub fn acknowledge_channel(&mut self, channel: usize) {
        let (group, bit) = if channel < 7 { (0, channel) } else { (1, channel - 7) };
        self.dicr[group] &= !(1 << (24 + bit));
    }

    /// Let time pass for the timers and the transfers under way.
    pub fn advance(&mut self, now: u64) {
        self.now = now;
        let mut n = 0;
        while n < self.completions.len() {
            if self.completions[n].0 <= now {
                let (_, channel) = self.completions.swap_remove(n);
                match channel.checked_sub(CHANNELS) {
                    Some(line) => self.raise(line as u32),
                    None => self.complete(channel),
                }
            } else {
                n += 1;
            }
        }
        for (n, line) in TIMER_IRQS.into_iter().enumerate() {
            let t = &mut self.timers[n];
            let ticks = now / t.period(n);
            let (count, before) = (ticks.wrapping_sub(t.zero), t.seen.wrapping_sub(t.zero));
            t.seen = ticks;
            let target = t.target as u64;
            let mut raise = false;
            if before < target && count >= target {
                t.mode |= 0x800;
                raise |= t.mode & 0x10 != 0;
                if t.mode & 0x08 != 0 && target != 0 {
                    t.zero += count - count % target;
                }
            }
            if count >= Timer::top(n) {
                t.mode |= 0x1000;
                raise |= t.mode & 0x20 != 0;
                t.zero += count - count % Timer::top(n);
            }
            if raise {
                self.stat |= 1 << line;
            }
        }
    }

    /// Start a transfer to the program's memory: a chain of entries, each the
    /// source, its size, and the tag that the other end receives.
    pub fn send_chain(&mut self, ram: &[u8]) {
        let word = |a: u32| {
            let a = (a as usize) % (ram.len() - 4);
            u32::from_le_bytes([ram[a], ram[a + 1], ram[a + 2], ram[a + 3]])
        };
        let mut at = self.channels[CH_SIF0].tadr;
        for _ in 0..256 {
            let [from, words, count, to] = [0, 4, 8, 12].map(|k| word(at.wrapping_add(k)));
            let start = (from & 0xff_ffff) as usize;
            let size = 4 * (words & 0xff_ffff) as usize;
            let mut data =
                ram.get(start..start + size.min(ram.len() - start.min(ram.len()))).unwrap_or_default().to_vec();
            data.resize(16 * (count & 0xffff) as usize, 0);
            self.outgoing.push_back(Transfer { to, data, interrupt: count >> 31 != 0 });
            if from >> 31 != 0 {
                break;
            }
            at = at.wrapping_add(16);
        }
        self.complete_in(CH_SIF0, 2000);
    }

    pub fn read(&mut self, a: u32) -> u32 {
        if let Some((c, register)) = channel_at(a) {
            let c = &self.channels[c];
            return [c.madr, c.bcr, c.chcr, c.tadr][register as usize / 4];
        }
        if let Some((n, register)) = timer_at(a) {
            let t = &mut self.timers[n];
            return match register {
                0 => ((self.now / t.period(n)).wrapping_sub(t.zero) % Timer::top(n)) as u32,
                4 => {
                    let mode = t.mode;
                    t.mode &= !0x1800;
                    mode
                }
                _ => t.target,
            };
        }
        match a {
            0x1f80_1070 => self.stat,
            0x1f80_1074 => self.mask,
            0x1f80_10f0 => self.dpcr[0],
            0x1f80_10f4 => self.dicr[0],
            0x1f80_1570 => self.dpcr[1],
            0x1f80_1574 => self.dicr[1],
            0x1f80_15f0 => self.dpcr[2],
            0x1d00_0000 => self.mscom,
            0x1d00_0010 => self.smcom,
            0x1d00_0020 => self.msflg,
            0x1d00_0030 => self.smflg,
            0x1d00_0060 => 0x1d00_0060,
            _ => self.other.get(&a).copied().unwrap_or(0),
        }
    }

    /// A write of a whole register. `ram` holds what a chain refers to.
    pub fn write(&mut self, a: u32, v: u32, ram: &[u8]) {
        if let Some((n, register)) = channel_at(a) {
            let c = &mut self.channels[n];
            match register {
                0 => c.madr = v,
                4 => c.bcr = v,
                12 => c.tadr = v,
                _ => {
                    c.chcr = v;
                    if n == CH_SIF0 && v & START != 0 {
                        self.send_chain(ram);
                    }
                }
            }
            return;
        }
        if let Some((n, register)) = timer_at(a) {
            let t = &mut self.timers[n];
            match register {
                0 => t.zero = (self.now / t.period(n)).wrapping_sub(v as u64),
                4 => {
                    // Writing the mode starts from zero.
                    t.mode = v & 0x6fff;
                    t.zero = self.now / t.period(n);
                }
                _ => t.target = v,
            }
            t.seen = self.now / t.period(n);
            return;
        }
        match a {
            0x1f80_1070 => self.stat &= v,
            0x1f80_1074 => self.mask = v,
            0x1f80_10f0 => self.dpcr[0] = v,
            0x1f80_1570 => self.dpcr[1] = v,
            0x1f80_15f0 => self.dpcr[2] = v,
            // Ones clear flags.
            0x1f80_10f4 => self.dicr[0] = v & 0x00ff_ffff | self.dicr[0] & !v & 0x7f00_0000,
            0x1f80_1574 => self.dicr[1] = v & 0x00ff_ffff | self.dicr[1] & !v & 0x7f00_0000,
            0x1d00_0010 => self.smcom = v,
            // This end clears the other's flags and sets its own.
            0x1d00_0020 => self.msflg &= !v,
            0x1d00_0030 => self.smflg |= v,
            _ => {
                self.other.insert(a, v);
            }
        }
    }
}
