//! The sound chip's registers and its DMA channels, one for each core.

use super::hw::{CH_SPU, CH_SPU2, IRQ_SPU};
use super::{Sub, RAM};

const CHANNEL: [usize; 2] = [CH_SPU, CH_SPU2];

impl Sub {
    pub(super) fn sound_read(&mut self, at: u32) -> u16 {
        // The data register reads through.
        if at & !0x400 == 0x1ac {
            let data = self.spu.transfer_out((at >> 10) as usize, 2);
            return u16::from_le_bytes([data[0], data[1]]);
        }
        self.spu.read_register(at)
    }

    pub(super) fn sound_write(&mut self, at: u32, v: u16) {
        self.spu.write_register(at, v);
        self.sound_interrupt();
    }

    fn sound_interrupt(&mut self) {
        if self.spu.take_interrupt() {
            self.hw.raise(IRQ_SPU);
        }
    }

    /// Start transfers that the channels ask for.
    pub(super) fn sound_advance(&mut self) {
        for (core, n) in CHANNEL.into_iter().enumerate() {
            let channel = self.hw.channels[n];
            if channel.chcr & 1 << 24 == 0 || self.hw.completing(n) || self.playing[core] {
                continue;
            }
            let at = channel.madr as usize % RAM;
            let size = (channel.bytes() as usize).min(RAM - at);
            let to_chip = channel.chcr & 1 != 0;
            if to_chip && self.spu.plays_transfers(core) && size >= 1024 {
                // Played as it arrives: done when it has been heard.
                self.playing[core] = true;
                self.spu.stream(core, at as u32, size as u32, 0, false);
                continue;
            }
            if to_chip {
                self.spu.transfer_in(core, &self.ram[at..at + size]);
            } else {
                let data = self.spu.transfer_out(core, size as u32);
                self.ram[at..at + data.len()].copy_from_slice(&data);
            }
            self.hw.complete_in(n, size as u64 / 2 + 100);
        }
        self.sound_interrupt();
    }

    /// One sample, at 48 kHz.
    pub(super) fn sample(&mut self) -> lift_runtime::sound::Sample {
        let sample = self.spu.tick(&self.ram);
        for (core, n) in CHANNEL.into_iter().enumerate() {
            if self.playing[core] && self.spu.stream_status(core) == 0 {
                self.playing[core] = false;
                self.hw.complete(n);
            }
        }
        self.sound_interrupt();
        sample
    }
}
