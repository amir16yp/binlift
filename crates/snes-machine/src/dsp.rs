//! The sample player of the sound unit: eight voices of compressed samples with
//! envelopes, noise, pitch modulation and echo, at 32 kHz.
//!
//! A sample is computed at once, where the hardware spreads the work over the
//! 32 cycles that it takes.

const VOICES: usize = 8;

/// Samples between two steps of an envelope or of the noise, by rate.
#[rustfmt::skip]
const PERIOD: [u16; 32] = [
    0, 2048, 1536, 1280, 1024, 768, 640, 512, 384, 320, 256, 192, 160, 128, 96, 80,
    64, 48, 40, 32, 24, 20, 16, 12, 10, 8, 6, 5, 4, 3, 2, 1,
];

/// The rates do not all step at the same time.
#[rustfmt::skip]
const OFFSET: [u16; 32] = [
    0, 0, 1040, 536, 0, 1040, 536, 0, 1040, 536, 0, 1040, 536, 0, 1040, 536,
    0, 1040, 536, 0, 1040, 536, 0, 1040, 536, 0, 1040, 536, 0, 1040, 0, 0,
];

/// Samples from a key press to the first sound.
const START: u8 = 5;

/// Half of the bell curve that weighs four neighbouring samples.
#[rustfmt::skip]
const GAUSS: [i16; 512] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2,
    2, 2, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4, 5, 5, 5, 5,
    6, 6, 6, 6, 7, 7, 7, 8, 8, 8, 9, 9, 9, 10, 10, 10,
    11, 11, 11, 12, 12, 13, 13, 14, 14, 15, 15, 15, 16, 16, 17, 17,
    18, 19, 19, 20, 20, 21, 21, 22, 23, 23, 24, 24, 25, 26, 27, 27,
    28, 29, 29, 30, 31, 32, 32, 33, 34, 35, 36, 36, 37, 38, 39, 40,
    41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56,
    58, 59, 60, 61, 62, 64, 65, 66, 67, 69, 70, 71, 73, 74, 76, 77,
    78, 80, 81, 83, 84, 86, 87, 89, 90, 92, 94, 95, 97, 99, 100, 102,
    104, 106, 107, 109, 111, 113, 115, 117, 118, 120, 122, 124, 126, 128, 130, 132,
    134, 137, 139, 141, 143, 145, 147, 150, 152, 154, 156, 159, 161, 163, 166, 168,
    171, 173, 175, 178, 180, 183, 186, 188, 191, 193, 196, 199, 201, 204, 207, 210,
    212, 215, 218, 221, 224, 227, 230, 233, 236, 239, 242, 245, 248, 251, 254, 257,
    260, 263, 267, 270, 273, 276, 280, 283, 286, 290, 293, 297, 300, 304, 307, 311,
    314, 318, 321, 325, 328, 332, 336, 339, 343, 347, 351, 354, 358, 362, 366, 370,
    374, 378, 381, 385, 389, 393, 397, 401, 405, 410, 414, 418, 422, 426, 430, 434,
    439, 443, 447, 451, 456, 460, 464, 469, 473, 477, 482, 486, 491, 495, 499, 504,
    508, 513, 517, 522, 527, 531, 536, 540, 545, 550, 554, 559, 563, 568, 573, 577,
    582, 587, 592, 596, 601, 606, 611, 615, 620, 625, 630, 635, 640, 644, 649, 654,
    659, 664, 669, 674, 678, 683, 688, 693, 698, 703, 708, 713, 718, 723, 728, 732,
    737, 742, 747, 752, 757, 762, 767, 772, 777, 782, 787, 792, 797, 802, 806, 811,
    816, 821, 826, 831, 836, 841, 846, 851, 855, 860, 865, 870, 875, 880, 884, 889,
    894, 899, 904, 908, 913, 918, 923, 927, 932, 937, 941, 946, 951, 955, 960, 965,
    969, 974, 978, 983, 988, 992, 997, 1001, 1005, 1010, 1014, 1019, 1023, 1027, 1032, 1036,
    1040, 1045, 1049, 1053, 1057, 1061, 1066, 1070, 1074, 1078, 1082, 1086, 1090, 1094, 1098, 1102,
    1106, 1109, 1113, 1117, 1121, 1125, 1128, 1132, 1136, 1139, 1143, 1146, 1150, 1153, 1157, 1160,
    1164, 1167, 1170, 1174, 1177, 1180, 1183, 1186, 1190, 1193, 1196, 1199, 1202, 1205, 1207, 1210,
    1213, 1216, 1219, 1221, 1224, 1227, 1229, 1232, 1234, 1237, 1239, 1241, 1244, 1246, 1248, 1251,
    1253, 1255, 1257, 1259, 1261, 1263, 1265, 1267, 1269, 1270, 1272, 1274, 1275, 1277, 1279, 1280,
    1282, 1283, 1284, 1286, 1287, 1288, 1290, 1291, 1292, 1293, 1294, 1295, 1296, 1297, 1297, 1298,
    1299, 1300, 1300, 1301, 1302, 1302, 1303, 1303, 1303, 1304, 1304, 1304, 1304, 1304, 1305, 1305,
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
    /// The envelope as last computed, before its limits and whether or not it
    /// was time for a step. The bent line looks at this one.
    hidden: i32,
    /// Samples until a voice that was started sounds.
    delay: u8,
    /// The next block of the sample.
    block: u16,
    /// The decoded block, after the last three samples of the one before.
    samples: [i16; 19],
    /// Position in the block, with 12 bits of fraction.
    position: u32,
    /// The two samples that the decoder filters with.
    old: [i32; 2],
    /// Set on the last block.
    ending: u8,
}

pub struct Dsp {
    pub regs: [u8; 128],
    voices: [Voice; VOICES],
    /// Voices to start when the keys are looked at next, and those started the
    /// last time. That is every other sample.
    key_on: u8,
    started: u8,
    look: bool,
    counter: u32,
    noise: i32,
    echo_at: usize,
    /// The size of the echo's ring, which only changes where it begins anew.
    echo_length: usize,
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
            started: 0,
            look: false,
            counter: 0,
            noise: 0x4000,
            echo_at: 0,
            echo_length: 0,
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
        p != 0 && (self.counter + OFFSET[rate as usize] as u32).is_multiple_of(p)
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
        v.samples.copy_within(16.., 0);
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
            v.samples[i + 3] = s.wrapping_mul(2);
        }
        v.ending = header & 3;
        v.block = v.block.wrapping_add(9);
    }

    fn envelope(&mut self, n: usize) {
        let regs = &self.regs[n * 16..];
        let (adsr1, adsr2, gain) = (regs[5], regs[6], regs[7]);
        let mut v = self.voices[n];
        if v.stage == Stage::Release {
            self.voices[n].envelope = (v.envelope - 8).max(0);
            return;
        }
        let mut e = v.envelope;
        let falling = |e: i32| e - 1 - ((e - 1) >> 8);
        let (rate, level);
        if adsr1 & 0x80 != 0 {
            level = adsr2 >> 5;
            if v.stage == Stage::Attack {
                rate = (adsr1 & 15) * 2 + 1;
                e += if rate == 31 { 0x400 } else { 0x20 };
            } else {
                rate = if v.stage == Stage::Decay { (adsr1 >> 4 & 7) * 2 + 16 } else { adsr2 & 31 };
                e = falling(e);
            }
        } else {
            // Without an envelope the decay still ends, at a level that is
            // looked for in the wrong register.
            level = gain >> 5;
            rate = if gain & 0x80 == 0 { 31 } else { gain & 31 };
            e = match gain >> 5 {
                0..=3 => (gain as i32) << 4,
                4 => e - 0x20,
                5 => falling(e),
                7 if v.hidden as u32 >= 0x600 => e + 8,
                _ => e + 0x20,
            };
        }
        if v.stage == Stage::Decay && e >> 8 == level as i32 {
            v.stage = Stage::Sustain;
        }
        v.hidden = e;
        if !(0..=0x7ff).contains(&e) {
            e = e.clamp(0, 0x7ff);
            if v.stage == Stage::Attack {
                v.stage = Stage::Decay;
            }
        }
        if self.due(rate) {
            v.envelope = e;
        }
        self.voices[n] = v;
    }

    /// Four neighbouring samples of a voice, weighed by where it is between
    /// the middle two.
    fn interpolated(v: &Voice) -> i32 {
        let (at, part) = ((v.position >> 12) as usize, (v.position >> 4 & 0xff) as usize);
        let weighed = |n: usize, weight: usize| GAUSS[weight] as i32 * v.samples[at + n] as i32 >> 11;
        // The first three wrap around, which only the loudest samples do.
        let sum = weighed(0, 255 - part) + weighed(1, 511 - part) + weighed(2, 256 + part);
        clamp(sum as i16 as i32 + weighed(3, part)) & !1
    }

    /// The next stereo sample.
    pub fn sample(&mut self, ram: &mut [u8]) -> [i16; 2] {
        self.counter = self.counter.checked_sub(1).unwrap_or(30719);
        let flags = self.regs[0x6c];
        if self.due(flags & 31) {
            self.noise = (self.noise << 13 ^ self.noise << 14) & 0x4000 ^ self.noise >> 1;
        }
        self.look = !self.look;
        if self.look {
            self.key_on &= !self.started;
            self.started = self.key_on;
        }
        let mut main = [0i32; 2];
        let mut echo_in = [0i32; 2];
        let mut previous = 0;
        for n in 0..VOICES {
            let bit = 1u8 << n;
            let regs = &self.regs[n * 16..];
            let mut pitch = (u16::from_le_bytes([regs[2], regs[3]]) & 0x3fff) as i32;
            if n > 0 && self.regs[0x2d] & bit != 0 {
                pitch += (previous >> 5) * pitch >> 10;
            }
            if self.voices[n].delay > 0 {
                if self.voices[n].delay == START {
                    // The first three samples are those of no block.
                    let block = self.directory(ram, n, false);
                    self.voices[n] = Voice { stage: Stage::Attack, delay: START, block, position: 3 << 12, ..Voice::default() };
                    self.regs[0x7c] &= !bit;
                    self.decode(ram, n);
                }
                let v = &mut self.voices[n];
                (v.delay, v.envelope, v.hidden) = (v.delay - 1, 0, 0);
                pitch = 0;
            }

            let v = &self.voices[n];
            let s = if self.regs[0x3d] & bit != 0 { (self.noise * 2) as i16 as i32 } else { Self::interpolated(v) };
            let out = (s * v.envelope >> 11) & !1;
            previous = out;
            self.regs[n * 16 + 8] = (v.envelope >> 4) as u8;
            self.regs[n * 16 + 9] = (out >> 8) as u8;
            for side in 0..2 {
                let level = out * self.regs[n * 16 + side] as i8 as i32 >> 7;
                main[side] = clamp(main[side] + level);
                if self.regs[0x4d] & bit != 0 {
                    echo_in[side] = clamp(echo_in[side] + level);
                }
            }

            // The last block of a sample without a loop is not heard.
            let v = &mut self.voices[n];
            if flags & 0x80 != 0 || v.ending == 1 {
                (v.stage, v.envelope) = (Stage::Release, 0);
            }
            if self.look {
                if self.regs[0x5c] & bit != 0 {
                    v.stage = Stage::Release;
                }
                if self.started & bit != 0 {
                    (v.stage, v.delay) = (Stage::Attack, START);
                }
            }
            if v.delay == 0 {
                self.envelope(n);
            }

            // Samples are unpacked in fours, and no step reaches beyond the next.
            let v = &mut self.voices[n];
            let within = (v.position as i32 - (3 << 12)) & 0x3fff;
            v.position += ((within + pitch).min(0x7fff) - within) as u32;
            if v.position >= 16 << 12 {
                v.position -= 16 << 12;
                if v.ending & 1 != 0 {
                    self.regs[0x7c] |= bit;
                    self.voices[n].block = self.directory(ram, n, true);
                }
                self.decode(ram, n);
            }
        }

        // The echo: a ring in the sound memory, through an 8-tap filter.
        let base = (self.regs[0x6d] as usize) << 8;
        let at = (base + self.echo_at) & 0xffff;
        self.history.rotate_left(1);
        self.history[7] = std::array::from_fn(|side| {
            let a = (at + 2 * side) & 0xffff;
            (i16::from_le_bytes([ram[a], ram[(a + 1) & 0xffff]]) >> 1) as i32
        });
        let echo: [i32; 2] = std::array::from_fn(|side| {
            let tap = |k: usize| self.history[k][side] * self.regs[k * 16 + 15] as i8 as i32 >> 6;
            // All but the newest wrap around.
            let sum: i32 = (0..7).map(tap).sum();
            clamp(sum as i16 as i32 + tap(7) as i16 as i32) & !1
        });
        if flags & 0x20 == 0 {
            for side in 0..2 {
                let v = clamp(echo_in[side] + (echo[side] * self.regs[0x0d] as i8 as i32 >> 7)) & !1;
                for (i, byte) in (v as i16).to_le_bytes().into_iter().enumerate() {
                    ram[(at + 2 * side + i) & 0xffff] = byte;
                }
            }
        }
        if self.echo_at == 0 {
            self.echo_length = (self.regs[0x7d] & 15) as usize * 0x800;
        }
        self.echo_at += 4;
        if self.echo_at >= self.echo_length {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A voice that plays a constant sample forever, at its full level.
    fn constant() -> (Dsp, Vec<u8>) {
        let mut ram = vec![0; 0x10000];
        ram[0x200..0x204].copy_from_slice(&[0x00, 0x03, 0x00, 0x03]);
        ram[0x300] = 0xb3;
        ram[0x301..0x309].fill(0x77);
        let mut d = Dsp::default();
        for (r, v) in [(0x6c, 0x20), (0x5d, 2), (0, 0x7f), (3, 0x10), (7, 0x7f), (0x0c, 0x7f), (0x4c, 1)] {
            d.write(r, v);
        }
        (d, ram)
    }

    #[test]
    fn weights_add_up() {
        for n in 0..256 {
            let sum: i32 = [255 - n, 511 - n, 256 + n, n].iter().map(|&i| GAUSS[i] as i32).sum();
            assert!((2047..=2049).contains(&sum), "{n}: {sum}");
        }
    }

    #[test]
    fn a_voice_starts_after_five_samples_and_its_level_shows() {
        let (mut d, mut ram) = constant();
        let sounds: Vec<i16> = (0..10).map(|_| d.sample(&mut ram)[0]).collect();
        assert!(sounds[..6].iter().all(|&s| s == 0) && sounds[7] > 5000, "{sounds:?}");
        assert_eq!(d.regs[8], 0x7f);
        // Silenced, it does not keep showing the level.
        d.write(0x6c, 0xa0);
        d.sample(&mut ram);
        d.sample(&mut ram);
        assert_eq!((d.regs[8], d.regs[9]), (0, 0));
    }

    #[test]
    fn the_echo_changes_its_length_where_it_begins() {
        let (mut d, mut ram) = constant();
        d.write(0x7d, 1);
        d.sample(&mut ram);
        d.write(0x7d, 2);
        for _ in 1..0x200 {
            d.sample(&mut ram);
        }
        assert_eq!((d.echo_at, d.echo_length), (0, 0x800));
        d.sample(&mut ram);
        assert_eq!((d.echo_at, d.echo_length), (4, 0x1000));
    }

    #[test]
    fn a_sample_without_a_loop_ends() {
        let (mut d, mut ram) = constant();
        ram[0x300] = 0xb0;
        ram[0x309] = 0xb1;
        for _ in 0..60 {
            d.sample(&mut ram);
        }
        assert_eq!((d.regs[0x7c] & 1, d.regs[8]), (1, 0));
    }
}
