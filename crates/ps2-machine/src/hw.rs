//! The registers of the Emotion Engine's peripherals: the interrupt controller,
//! timers, the DMA controller, and the paths to the graphics synthesizer.

use crate::gs::{Gif, Gs};
use crate::ipu::Ipu;
use crate::machine::{Machine, CLOCK, RAM};
use crate::vif::Vectors;
use std::collections::HashMap;

pub(crate) const DMAC_CHANNELS: u32 = 10;
/// Channels whose data goes somewhere.
const VIF0: u32 = 0;
const VIF1: u32 = 1;
const GIF: u32 = 2;
const FROM_IPU: u32 = 3;
const TO_IPU: u32 = 4;
const FROM_SPR: u32 = 8;
const TO_SPR: u32 = 9;
/// Bases of the channels' registers.
pub(crate) const BASES: [u32; DMAC_CHANNELS as usize] = [
    0x1000_8000,
    0x1000_9000,
    0x1000_a000,
    0x1000_b000,
    0x1000_b400,
    0x1000_c000,
    0x1000_c400,
    0x1000_c800,
    0x1000_d000,
    0x1000_d400,
];
const D_STAT: u32 = 0x1000_e010;
const D_PCR: u32 = 0x1000_e020;
/// The shape of interleaved transfers.
const D_SQWC: u32 = 0x1000_e030;
const I_STAT: u32 = 0x1000_f000;
const I_MASK: u32 = 0x1000_f010;
pub(crate) const HBLANK: u64 = CLOCK / 15_734;

#[derive(Clone, Copy, Default)]
struct Timer {
    mode: u32,
    compare: u32,
    /// Ticks of the timer's own clock since the start, at which it was zero.
    zero: u64,
    seen: u64,
}

impl Timer {
    fn period(&self) -> u64 {
        [2, 32, 512, HBLANK][(self.mode & 3) as usize]
    }
    fn count(&self, now: u64) -> u64 {
        (now / self.period()).wrapping_sub(self.zero)
    }
}

pub(crate) struct Hardware {
    pub gs: Gs,
    gif: Gif,
    pub vectors: Vectors,
    pub ipu: Ipu,
    stat: u32,
    mask: u32,
    dma_status: u32,
    dma_mask: u32,
    timers: [Timer; 4],
    now: u64,
    /// Registers without an effect, which read as written.
    pub(crate) other: HashMap<u32, u32>,
    /// Halves of a quadword written to a FIFO.
    half: Option<u64>,
}

impl Hardware {
    pub fn new() -> Self {
        Hardware {
            gs: Gs::new(),
            gif: Gif::default(),
            vectors: Vectors::new(),
            ipu: Ipu::new(),
            stat: 0,
            mask: 0,
            dma_status: 0,
            dma_mask: 0,
            timers: [Timer::default(); 4],
            now: 0,
            other: HashMap::new(),
            half: None,
        }
    }

    pub fn raise_dma(&mut self, channel: u32) {
        self.dma_status |= 1 << channel;
    }

    pub fn dma_pending(&self, channel: u32) -> bool {
        self.dma_status & 1 << channel != 0
    }

    pub fn raise(&mut self, cause: u32) {
        self.stat |= 1 << cause;
    }

    pub fn enable_interrupt(&mut self, cause: u32, on: bool) -> i32 {
        let bit = 1u32 << (cause & 31);
        let was = self.mask & bit != 0;
        self.mask = if on { self.mask | bit } else { self.mask & !bit };
        (was != on) as i32
    }

    pub fn enable_dma_interrupt(&mut self, channel: u32, on: bool) -> i32 {
        let bit = 1 << channel;
        let was = self.dma_mask & bit != 0;
        self.dma_mask = if on { self.dma_mask | bit } else { self.dma_mask & !bit };
        (was != on) as i32
    }

    /// Acknowledge an interrupt that is pending and enabled: a cause, or a DMA
    /// channel plus 32.
    pub fn take_interrupt(&mut self, source: u32) -> bool {
        let (status, mask) =
            if source < 32 { (&mut self.stat, self.mask) } else { (&mut self.dma_status, self.dma_mask) };
        let bit = 1 << (source % 32);
        let pending = *status & mask & bit != 0;
        if pending {
            *status &= !bit;
        }
        pending
    }

    pub fn dma_done(&self) -> bool {
        let asked = self.other.get(&D_PCR).copied().unwrap_or(0) & 0x3ff;
        (self.dma_status | !asked) & 0x3ff == 0x3ff
    }

    pub fn timers_interrupt(&self) -> bool {
        self.timers.iter().any(|t| t.mode & 0x80 != 0 && t.mode & 0x300 != 0)
    }

    pub fn timers(&mut self, now: u64) {
        self.now = now;
        for n in 0..4 {
            let t = &mut self.timers[n];
            if t.mode & 0x80 == 0 {
                continue;
            }
            let (count, mut raise) = (t.count(now), false);
            if count >= t.compare as u64 && t.seen < t.compare as u64 {
                t.mode |= 0x400;
                raise |= t.mode & 0x100 != 0;
                // Count from zero again.
                if t.mode & 0x40 != 0 && t.compare != 0 {
                    t.zero = t.zero.wrapping_add(count - count % t.compare as u64);
                }
            }
            if count > 0xffff {
                t.mode |= 0x800;
                raise |= t.mode & 0x200 != 0;
                t.zero = t.zero.wrapping_add(count & !0xffff);
            }
            t.seen = t.count(now);
            if raise {
                self.raise(9 + n as u32);
            }
        }
    }
}

impl Machine {
    pub(crate) fn port_read(&mut self, a: u32) -> u32 {
        let hw = &mut self.hw;
        match a {
            0x1000_0000..=0x1000_1fff => {
                let t = hw.timers[(a >> 11 & 3) as usize];
                match a & 0x7f0 {
                    0x00 => (t.count(hw.now) & 0xffff) as u32,
                    0x10 => t.mode,
                    0x20 => t.compare,
                    _ => 0,
                }
            }
            // The graphics interface is never busy.
            0x1000_3020 | 0x1000_3c00 => 0,
            0x1000_2000..=0x1000_203f => hw.ipu.read(a),
            0x1000_7000..=0x1000_700f => hw.ipu.read_fifo(a),
            I_STAT => hw.stat,
            I_MASK => hw.mask,
            D_STAT => hw.dma_status | hw.dma_mask << 16,
            0x1200_1000 => hw.gs.csr as u32,
            0x1200_1004 => (hw.gs.csr >> 32) as u32,
            0x1100_0000..=0x1100_ffff => self.vu_memory(a).map_or(0, |w| *w),
            _ => hw.other.get(&a).copied().unwrap_or(0),
        }
    }

    pub(crate) fn port_write(&mut self, a: u32, v: u32) {
        let hw = &mut self.hw;
        match a {
            0x1000_0000..=0x1000_1fff => {
                let now = hw.now;
                let t = &mut hw.timers[(a >> 11 & 3) as usize];
                match a & 0x7f0 {
                    0x00 => t.zero = (now / t.period()).wrapping_sub(v as u64 & 0xffff),
                    0x10 => {
                        let count = t.count(now) & 0xffff;
                        // The two flags are cleared by writing ones.
                        t.mode = v & 0x3ff | t.mode & !v & 0xc00;
                        t.zero = (now / t.period()).wrapping_sub(count);
                    }
                    0x20 => t.compare = v & 0xffff,
                    _ => {}
                }
                t.seen = t.count(now);
            }
            0x1100_0000..=0x1100_ffff => {
                if let Some(w) = self.vu_memory(a) {
                    *w = v;
                }
            }
            0x1000_2000 => self.ipu_command(v),
            0x1000_2010 => hw.ipu.write_control(v),
            I_STAT => hw.stat &= !v,
            I_MASK => hw.mask ^= v & 0x7fff,
            D_STAT => {
                hw.dma_status &= !(v & 0x3ff);
                hw.dma_mask ^= v >> 16 & 0x3ff;
            }
            0x1200_1000 => hw.gs.clear_status(v),
            0x1200_0000..=0x12ff_ffff => {
                hw.other.insert(a, v);
                hw.gs.privileged(a & 0x1fff, v);
            }
            _ => {
                hw.other.insert(a, v);
                let channel = BASES.iter().position(|&b| b == a);
                if let Some(channel) = channel.filter(|_| v & 0x100 != 0) {
                    match channel as u32 {
                        FROM_IPU | TO_IPU => self.ipu_run(),
                        channel => self.transfer(channel),
                    }
                }
            }
        }
    }

    pub(crate) fn fifo(&mut self, a: u32, size: u32, v: u64) {
        if size != 8 {
            return self.report("a FIFO written in parts".into());
        }
        if a & 8 == 0 {
            self.hw.half = Some(v);
        } else if let Some(low) = self.hw.half.take() {
            let channel = match a & !15 {
                0x1000_4000 => VIF0,
                0x1000_5000 => VIF1,
                0x1000_6000 => GIF,
                0x1000_7010 => TO_IPU,
                _ => return self.report(format!("the FIFO at {a:#010x}")),
            };
            self.sink(channel, [low, v]);
        }
    }

    /// Give a quadword to where a channel leads.
    fn sink(&mut self, channel: u32, q: [u64; 2]) {
        match channel {
            GIF => self.hw.gif.quad(q, &mut self.hw.gs),
            TO_IPU => {
                self.hw.ipu.push(q);
                self.ipu_run();
            }
            VIF0 | VIF1 => {
                for w in [q[0] as u32, (q[0] >> 32) as u32, q[1] as u32, (q[1] >> 32) as u32] {
                    self.vif_word(channel as usize, w);
                }
            }
            _ => self.report(format!("DMA channel {channel}")),
        }
    }

    pub(crate) fn quad_at(&mut self, a: u32) -> [u64; 2] {
        // Bit 31 of an address of the DMA controller means the scratchpad.
        let a = if a & 0x8000_0000 != 0 { 0x7000_0000 | a & 0x3ff0 } else { a & (RAM as u32 - 1) & !15 };
        [self.load64(a), self.load64(a + 8)]
    }

    /// Carry out a DMA transfer at once.
    fn transfer(&mut self, channel: u32) {
        let base = BASES[channel as usize];
        let reg = |m: &Machine, at: u32| m.hw.other.get(&(base + at)).copied().unwrap_or(0);
        let (control, mut madr, qwc, mut tadr) = (reg(self, 0), reg(self, 0x10), reg(self, 0x20), reg(self, 0x30));
        let mut spr = reg(self, 0x80) & 0x3ff0;
        let mut move_quads = |m: &mut Machine, from: u32, count: u32| {
            for n in 0..count {
                let at = from.wrapping_add(16 * n);
                match channel {
                    FROM_SPR => {
                        let q = m.quad_at(0x8000_0000 | spr);
                        m.store64(at & (RAM as u32 - 1), q[0]);
                        m.store64((at + 8) & (RAM as u32 - 1), q[1]);
                    }
                    TO_SPR => {
                        let q = m.quad_at(at);
                        m.store64(0x7000_0000 | spr, q[0]);
                        m.store64(0x7000_0008 | spr, q[1]);
                    }
                    // From the graphics synthesizer to memory.
                    VIF1 if control & 1 == 0 => {
                        let q = m.hw.gs.download();
                        m.store64(at & (RAM as u32 - 1), q[0]);
                        m.store64((at + 8) & (RAM as u32 - 1), q[1]);
                    }
                    _ => {
                        let q = m.quad_at(at);
                        m.sink(channel, q);
                    }
                }
                spr = (spr + 16) & 0x3ff0;
            }
        };
        match control >> 2 & 3 {
            0 => {
                move_quads(self, madr, qwc & 0xffff);
                madr = madr.wrapping_add((qwc & 0xffff) * 16);
            }
            // A chain of tags, which say where the data is.
            1 => {
                if qwc & 0xffff != 0 {
                    move_quads(self, madr, qwc & 0xffff);
                }
                let mut stack = vec![];
                // A chain that never ends would hang the host.
                for _ in 0..0x1_0000 {
                    let tag = self.quad_at(tadr);
                    let (count, id, address) = (tag[0] as u32 & 0xffff, tag[0] >> 28 & 7, (tag[0] >> 32) as u32);
                    // The rest of the tag may be data for the interface.
                    if control & 0x40 != 0 && channel <= VIF1 {
                        // They are the second half of the tag's quadword, which
                        // the alignment of `direct` goes by.
                        self.vif_skip(channel as usize, 2);
                        self.vif_word(channel as usize, tag[1] as u32);
                        self.vif_word(channel as usize, (tag[1] >> 32) as u32);
                    }
                    let after = tadr.wrapping_add(16);
                    madr = if matches!(id, 0 | 3 | 4) { address } else { after };
                    move_quads(self, madr, count);
                    let end = madr.wrapping_add(count * 16);
                    let mut done = matches!(id, 0 | 7);
                    tadr = match id {
                        1 => end,
                        2 => address,
                        3 | 4 => after,
                        5 => {
                            stack.push(end);
                            address
                        }
                        6 => stack.pop().unwrap_or_else(|| {
                            done = true;
                            tadr
                        }),
                        _ => tadr,
                    };
                    // A tag may ask for an interrupt and end there.
                    done |= control & 0x80 != 0 && tag[0] >> 31 & 1 != 0;
                    if done {
                        break;
                    }
                }
            }
            // Interleaved, to and from the scratchpad: blocks of the memory side
            // with gaps between them.
            _ => {
                let shape = self.hw.other.get(&D_SQWC).copied().unwrap_or(0);
                let (skip, block) = (shape & 0xff, shape >> 16 & 0xff);
                let mut left = qwc & 0xffff;
                while left > 0 {
                    let count = if block == 0 { left } else { block.min(left) };
                    move_quads(self, madr, count);
                    madr = madr.wrapping_add((count + skip) * 16);
                    left -= count;
                }
            }
        }
        let other = &mut self.hw.other;
        other.insert(base, control & !0x100);
        other.insert(base + 0x10, madr);
        other.insert(base + 0x20, 0);
        other.insert(base + 0x30, tadr);
        other.insert(base + 0x80, spr);
        self.hw.dma_status |= 1 << channel;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lift_runtime::{Config, Host};

    #[test]
    fn interleaved_transfers_skip_what_lies_between() {
        let config = Config::parse(["--headless".to_string(), "--software".to_string()]).unwrap();
        let host = Host::open(config, crate::CONTROLLER, crate::WIDTH, crate::HEIGHT).unwrap();
        let program = crate::Program { entry: 0x100_0000, functions: &[], data: vec![] };
        let mut m = Machine::new(program, host).unwrap();
        for n in 0..16 {
            m.store32(0x10_0000 + 16 * n, n + 1);
        }
        // Two quadwords, then one skipped, four in all, to the scratchpad.
        let base = BASES[TO_SPR as usize];
        m.port_write(D_SQWC, 2 << 16 | 1);
        m.port_write(base + 0x10, 0x10_0000);
        m.port_write(base + 0x20, 4);
        m.port_write(base + 0x80, 0);
        m.port_write(base, 0x100 | 2 << 2);
        let got: Vec<u32> = (0..4).map(|n| m.load32(0x7000_0000 + 16 * n)).collect();
        assert_eq!(got, [1, 2, 4, 5]);
    }
}
