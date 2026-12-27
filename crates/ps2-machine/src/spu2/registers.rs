//! The registers as the second processor sees them, at offsets from the chip's
//! base: how Sony's sound driver works the chip. Addresses in them count
//! 16-bit words.

use super::{Spu2, RAM};

/// The half of a 32-bit value that an offset names: the first half of an
/// address is its upper one.
fn address_half(old: u32, at: u32, v: u16) -> u32 {
    let words = old / 2;
    let words = if at & 2 == 0 { words & 0xffff | u32::from(v & 0xf) << 16 } else { words & !0xffff | u32::from(v) };
    words * 2
}

/// The first half of a set of switches is that of the first 16 voices.
fn switch_half(old: u32, at: u32, v: u16) -> u32 {
    if at & 2 == 0 {
        old & !0xffff | u32::from(v)
    } else {
        old & 0xffff | u32::from(v) << 16
    }
}

/// Where a register is: which core, and its offset in the first.
fn place(at: u32) -> (usize, u32) {
    match at {
        0x760..0x7b0 => (((at - 0x760) / 0x28) as usize, 0x760 + (at - 0x760) % 0x28),
        0..0x760 => ((at >> 10 & 1) as usize, at & 0x3ff),
        _ => (0, at),
    }
}

impl Spu2 {
    pub fn write_register(&mut self, at: u32, v: u16) {
        let at = at & 0x7fe;
        self.registers[at as usize / 2] = v;
        let (core, r) = place(at);
        let c = core as u16;
        match r {
            0..0x180 => {
                let (voice, id) = ((r / 16) as u16, (r % 16 / 2) as u16);
                if id == 5 {
                    self.cores[core].voices[voice as usize].level = i32::from(v & 0x7fff);
                } else if id < 5 {
                    self.set_parameter(id << 8 | voice << 1 | c, v);
                }
            }
            // Switches, a bit for each voice.
            0x180..0x198 => {
                let id = [0x13, 0x14, 0x18, 0x19, 0x1a, 0x1b][((r - 0x180) / 4) as usize];
                let all = switch_half(self.switch(id << 8 | c), r, v);
                self.set_switch(id << 8 | c, all);
            }
            0x198 => self.cores[core].mix = v,
            0x19a => {
                let core_ = &mut self.cores[core];
                core_.attribute = v;
                core_.noise_clock = u32::from(v >> 8 & 63);
                if v & 0x40 == 0 {
                    self.latched &= !(1 << core);
                }
            }
            0x19c | 0x19e => self.cores[core].interrupt_at = address_half(self.cores[core].interrupt_at, r, v),
            // Key on and off act on the bits that are written.
            0x1a0..0x1a8 => {
                let id = if r < 0x1a4 { 0x15 } else { 0x16 };
                self.set_switch(id << 8 | c, switch_half(0, r, v));
            }
            0x1a8 | 0x1aa => self.cores[core].transfer = address_half(self.cores[core].transfer, r, v),
            0x1ac => self.transfer_in(core, &v.to_le_bytes()),
            0x1b0 => self.cores[core].automatic = v,
            0x1c0..0x2e0 => {
                let n = ((r - 0x1c0) / 12) as usize;
                let voice = &mut self.cores[core].voices[n];
                match (r - 0x1c0) % 12 {
                    part @ (0 | 2) => voice.start = address_half(voice.start, part, v),
                    part @ (4 | 6) => voice.repeat = address_half(voice.repeat, part, v),
                    part => voice.address = address_half(voice.address, part, v),
                }
            }
            0x2e0 | 0x2e2 => self.cores[core].effect_start = address_half(self.cores[core].effect_start, r, v),
            0x2e4..0x33c => {
                let n = ((r - 0x2e4) / 4) as usize;
                self.cores[core].reverb[n] = address_half(self.cores[core].reverb[n] * 2, r, v) / 2;
            }
            0x33c | 0x33e => self.cores[core].effect_end = address_half(self.cores[core].effect_end, r, v),
            0x340 | 0x342 => self.cores[core].ended = 0,
            0x760 | 0x762 => self.cores[core].master[(r as usize - 0x760) / 2] = v,
            0x764 | 0x766 => self.cores[core].effect[(r as usize - 0x764) / 2] = v,
            0x768 | 0x76a => self.cores[core].other[(r as usize - 0x768) / 2] = v,
            0x76c | 0x76e => self.cores[core].input[(r as usize - 0x76c) / 2] = v,
            0x774..0x788 => self.cores[core].coefficients[(r as usize - 0x774) / 2] = v as i16,
            _ => {}
        }
    }

    pub fn read_register(&self, at: u32) -> u16 {
        let at = at & 0x7fe;
        let (core, r) = place(at);
        let c = &self.cores[core];
        let half = |v: u32| if r & 2 == 0 { v as u16 } else { (v >> 16) as u16 };
        let address = |v: u32, first: bool| if first { (v / 2 >> 16) as u16 } else { (v / 2) as u16 };
        match r {
            0..0x180 if r % 16 == 10 => c.voices[(r / 16) as usize].level as u16,
            0x1a8 | 0x1aa => address(c.transfer, r == 0x1a8),
            0x1c0..0x2e0 => {
                let voice = &c.voices[((r - 0x1c0) / 12) as usize];
                let part = (r - 0x1c0) % 12;
                let v = [voice.start, voice.repeat, voice.address][part as usize / 4];
                address(v, part % 4 == 0)
            }
            0x340 | 0x342 => half(c.ended),
            // Ready for a transfer.
            0x344 => 0x80,
            0x770 | 0x772 => c.master[(r as usize - 0x770) / 2],
            // Which cores' interrupts have happened.
            0x7c2 => u16::from(self.latched) << 2,
            _ => self.registers[at as usize / 2],
        }
    }

    /// Whether an address a core watches was touched since last asked.
    pub fn take_interrupt(&mut self) -> bool {
        std::mem::take(&mut self.raised)
    }

    pub(super) fn touch(&mut self, from: u32, size: u32) {
        for (n, core) in self.cores.iter().enumerate() {
            let inside = core.interrupt_at.wrapping_sub(from) < size;
            if inside && core.attribute & 0x40 != 0 && self.latched & 1 << n == 0 {
                self.latched |= 1 << n;
                self.raised = true;
            }
        }
    }

    /// Data into the chip's memory where a core's transfer address points.
    pub fn transfer_in(&mut self, core: usize, data: &[u8]) {
        let at = self.cores[core & 1].transfer;
        self.write(at, data);
        self.touch(at, data.len() as u32);
        self.cores[core & 1].transfer = (at + data.len() as u32) % RAM as u32;
    }

    pub fn transfer_out(&mut self, core: usize, size: u32) -> Vec<u8> {
        let at = self.cores[core & 1].transfer;
        let data = self.read(at, size);
        self.touch(at, size);
        self.cores[core & 1].transfer = (at + size) % RAM as u32;
        data
    }

    /// Whether a transfer to a core is to be played rather than stored.
    pub fn plays_transfers(&self, core: usize) -> bool {
        self.cores[core & 1].automatic & (1 << (core & 1)) != 0
    }
}
