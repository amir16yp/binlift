//! The sample player of the sound unit: eight voices of compressed samples with
//! envelopes, noise, pitch modulation and echo, at 32 kHz.
//!
//! Between samples it interpolates linearly, where the hardware uses a
//! Gaussian filter, so it sounds a little brighter.

const VOICES: usize = 8;

/// Samples between two steps of an envelope or of the noise, by rate.
#[rustfmt::skip]
const PERIOD: [u16; 32] = [
    0, 2048, 1536, 1280, 1024, 768, 640, 512, 384, 320, 256, 192, 160, 128, 96, 80,
    64, 48, 40, 32, 24, 20, 16, 12, 10, 8, 6, 5, 4, 3, 2, 1,
];

#[derive(Clone, Copy, Default, PartialEq)]
enum Stage {
    #[default]
    Release,
    Attack,
    Decay,
    Sustain,
}

#[derive(Clone, Copy, Default)]
struct Voice {
    stage: Stage,
    /// 0 to `0x7ff`.
    envelope: i32,
    /// The next block of the sample.
    block: u16,
    /// The decoded block, and the last sample of the one before.
    samples: [i16; 17],
    /// Position in the block, with 12 bits of fraction.
    position: u32,
    /// The two samples that the decoder filters with.
    old: [i32; 2],
    /// Set on the last block.
    ending: u8,
    out: i32,
}

pub struct Dsp {
    pub regs: [u8; 128],
    voices: [Voice; VOICES],
    /// Voices to start at the next sample.
    key_on: u8,
    counter: u32,
    noise: i32,
    echo_at: usize,
    /// The last echoes, for the filter.
    history: [[i32; 2]; 8],
}

impl Default for Dsp {
    fn default() -> Self {
        let mut regs = [0; 128];
        // Silent, and nothing writes echoes over the program.
        regs[0x6c] = 0xe0;
        Dsp {
            regs,
            voices: [Voice::default(); VOICES],
            key_on: 0,
            counter: 0,
            noise: -0x4000,
            echo_at: 0,
            history: [[0; 2]; 8],
        }
    }
}

fn clamp(v: i32) -> i32 {
    v.clamp(-0x8000, 0x7fff)
}

impl Dsp {
    pub fn write(&mut self, r: u8, v: u8) {
        if r >= 128 {
            return;
        }
        match r {
            0x4c => self.key_on = v,
            // Writing clears the flags.
            0x7c => {
                self.regs[0x7c] = 0;
                return;
            }
            _ => {}
        }
        self.regs[r as usize] = v;
    }

    fn due(&self, rate: u8) -> bool {
        let p = PERIOD[rate as usize] as u32;
        p != 0 && self.counter.is_multiple_of(p)
    }

    fn directory(&self, ram: &[u8], n: usize, second: bool) -> u16 {
        let entry = ((self.regs[0x5d] as usize) << 8) + self.regs[n * 16 + 4] as usize * 4 + 2 * second as usize;
        u16::from_le_bytes([ram[entry & 0xffff], ram[(entry + 1) & 0xffff]])
    }

    /// Decode the next nine bytes of a voice's sample.
    fn decode(&mut self, ram: &[u8], n: usize) {
        let v = &mut self.voices[n];
        let header = ram[v.block as usize];
        let (range, filter) = (header >> 4, header >> 2 & 3);
        v.samples[0] = v.samples[16];
        for i in 0..16 {
            let byte = ram[(v.block as usize + 1 + i / 2) & 0xffff];
            let nibble = ((byte << (4 * (i & 1))) as i8 >> 4) as i32;
            let mut s = if range <= 12 { nibble << range >> 1 } else { nibble >> 3 << 11 };
            let [p1, p2] = v.old;
            s += match filter {
                0 => 0,
                1 => p1 + (-p1 >> 4),
                2 => p1 * 2 + (-p1 * 3 >> 5) - p2 + (p2 >> 4),
                _ => p1 * 2 + (-p1 * 13 >> 6) - p2 + (p2 * 3 >> 4),
            };
            let s = ((clamp(s) << 1) as i16) >> 1;
            v.old = [s as i32, p1];
            v.samples[i + 1] = s.wrapping_mul(2);
        }
        v.ending = header & 3;
        v.block = v.block.wrapping_add(9);
    }

    fn envelope(&mut self, n: usize) {
        let regs = &self.regs[n * 16..];
        let (adsr1, adsr2, gain) = (regs[5], regs[6], regs[7]);
        let v = self.voices[n];
        let mut e = v.envelope;
        let mut stage = v.stage;
        if stage == Stage::Release {
            e -= 8;
        } else if adsr1 & 0x80 != 0 {
            match stage {
                Stage::Attack => {
                    let rate = (adsr1 & 15) * 2 + 1;
                    if self.due(rate) {
                        e += if rate == 31 { 1024 } else { 32 };
                        if e >= 0x7e0 {
                            stage = Stage::Decay;
                        }
                    }
                }
                _ => {
                    let rate = if stage == Stage::Decay { (adsr1 >> 4 & 7) * 2 + 16 } else { adsr2 & 31 };
                    if self.due(rate) {
                        e -= ((e - 1) >> 8) + 1;
                    }
                    if stage == Stage::Decay && e >> 8 <= (adsr2 >> 5) as i32 {
                        stage = Stage::Sustain;
                    }
                }
            }
        } else if gain & 0x80 == 0 {
            e = (gain as i32) << 4;
        } else if self.due(gain & 31) {
            e += match gain >> 5 & 3 {
                0 => -32,
                1 => -(((e - 1) >> 8) + 1),
                2 => 32,
                _ if e < 0x600 => 32,
                _ => 8,
            };
        }
        self.voices[n].envelope = e.clamp(0, 0x7ff);
        self.voices[n].stage = stage;
    }

    /// The next stereo sample.
    pub fn sample(&mut self, ram: &mut [u8]) -> [i16; 2] {
        self.counter = (self.counter + 1) % 30720;
        let flags = self.regs[0x6c];
        if self.due(flags & 31) {
            let bit = (self.noise ^ self.noise >> 1) & 1;
            self.noise = (((self.noise >> 1) & 0x3fff | bit << 14) << 17) >> 17;
        }
        let keys = std::mem::take(&mut self.key_on);
        let mut main = [0i32; 2];
        let mut echo_in = [0i32; 2];
        let mut previous = 0;
        for n in 0..VOICES {
            let bit = 1u8 << n;
            if keys & bit != 0 {
                let start = self.directory(ram, n, false);
                self.voices[n] = Voice { stage: Stage::Attack, block: start, ..Voice::default() };
                self.regs[0x7c] &= !bit;
                self.decode(ram, n);
            }
            if self.regs[0x5c] & bit != 0 || flags & 0x80 != 0 {
                self.voices[n].stage = Stage::Release;
                if flags & 0x80 != 0 {
                    self.voices[n].envelope = 0;
                }
            }
            if self.voices[n].stage == Stage::Release && self.voices[n].envelope == 0 {
                self.voices[n].out = 0;
                previous = 0;
                continue;
            }
            self.envelope(n);
            let v = &self.voices[n];
            let at = (v.position >> 12) as usize;
            let part = (v.position & 0xfff) as i32;
            let (a, b) = (v.samples[at] as i32, v.samples[at + 1] as i32);
            let mut s = a + ((b - a) * part >> 12);
            if self.regs[0x3d] & bit != 0 {
                s = self.noise * 2;
            }
            let out = (s * v.envelope >> 11) & !1;
            self.voices[n].out = out;
            self.regs[n * 16 + 8] = (self.voices[n].envelope >> 4) as u8;
            self.regs[n * 16 + 9] = (out >> 8) as u8;
            for side in 0..2 {
                let level = out * self.regs[n * 16 + side] as i8 as i32 >> 7;
                main[side] = clamp(main[side] + level);
                if self.regs[0x4d] & bit != 0 {
                    echo_in[side] = clamp(echo_in[side] + level);
                }
            }

            let regs = &self.regs[n * 16..];
            let mut pitch = (u16::from_le_bytes([regs[2], regs[3]]) & 0x3fff) as i32;
            if n > 0 && self.regs[0x2d] & bit != 0 {
                pitch += (previous >> 5) * pitch >> 10;
            }
            previous = out;
            self.voices[n].position += pitch.clamp(0, 0x3fff) as u32;
            while self.voices[n].position >= 16 << 12 {
                self.voices[n].position -= 16 << 12;
                let ending = self.voices[n].ending;
                if ending & 1 != 0 {
                    self.regs[0x7c] |= bit;
                    self.voices[n].block = self.directory(ram, n, true);
                    if ending & 2 == 0 {
                        self.voices[n].stage = Stage::Release;
                        self.voices[n].envelope = 0;
                    }
                }
                self.decode(ram, n);
            }
        }

        // The echo: a ring in the sound memory, through an 8-tap filter.
        let base = (self.regs[0x6d] as usize) << 8;
        let length = ((self.regs[0x7d] & 15) as usize * 0x800).max(4);
        let at = (base + self.echo_at) & 0xffff;
        self.history.rotate_left(1);
        self.history[7] = std::array::from_fn(|side| {
            let a = (at + 2 * side) & 0xffff;
            (i16::from_le_bytes([ram[a], ram[(a + 1) & 0xffff]]) >> 1) as i32
        });
        let echo: [i32; 2] = std::array::from_fn(|side| {
            let sum: i32 = (0..8).map(|k| self.history[k][side] * self.regs[k * 16 + 15] as i8 as i32 >> 6).sum();
            clamp(sum) & !1
        });
        if flags & 0x20 == 0 {
            for side in 0..2 {
                let v = clamp(echo_in[side] + (echo[side] * self.regs[0x0d] as i8 as i32 >> 7)) & !1;
                for (i, byte) in (v as i16).to_le_bytes().into_iter().enumerate() {
                    ram[(at + 2 * side + i) & 0xffff] = byte;
                }
            }
        }
        self.echo_at += 4;
        if self.echo_at >= length {
            self.echo_at = 0;
        }

        std::array::from_fn(|side| {
            let dry = main[side] * self.regs[0x0c + 0x10 * side] as i8 as i32 >> 7;
            let wet = echo[side] * self.regs[0x2c + 0x10 * side] as i8 as i32 >> 7;
            if flags & 0x40 != 0 {
                0
            } else {
                clamp(dry + wet) as i16
            }
        })
    }
}
