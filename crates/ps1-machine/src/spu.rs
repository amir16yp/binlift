//! The sound processor: 24 voices playing ADPCM samples from 512 KB of its
//! own memory, each with an envelope. Reverberation, noise, pitch modulation
//! and its interrupt are left out.

use lift_runtime::sound::{Sample, RATE};

const RAM: usize = 512 * 1024;
/// Samples per second of the chip.
const SOURCE: u32 = 44_100;

#[derive(Clone, Copy, Default, PartialEq)]
enum Phase {
    #[default]
    Off,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone, Copy, Default)]
struct Voice {
    phase: Phase,
    level: i32,
    wait: u32,
    address: usize,
    /// Position in the block, with 12 fractional bits.
    position: u32,
    block: [i16; 28],
    decoded: bool,
    history: [i32; 2],
    last: i32,
}

pub struct Spu {
    ram: Box<[u8]>,
    /// The registers from `1F801C00`, in halfwords.
    regs: [u16; 0x200],
    voices: [Voice; 24],
    ended: u32,
    address: usize,
    /// Resampling from the chip's rate to the output's.
    phase: u32,
    previous: [i32; 2],
}

const KEY_ON: usize = 0x188 / 2;
const KEY_OFF: usize = 0x18c / 2;
const ENDED: usize = 0x19c / 2;
const ADDRESS: usize = 0x1a6 / 2;
const DATA: usize = 0x1a8 / 2;
const CONTROL: usize = 0x1aa / 2;
const STATUS: usize = 0x1ae / 2;

/// A volume register: fixed levels, or the current level of a sweep.
fn volume(v: u16) -> i32 {
    if v & 0x8000 != 0 {
        if v & 0x2000 != 0 {
            0
        } else {
            0x7fff
        }
    } else {
        ((v << 1) as i16) as i32
    }
}

impl Spu {
    pub fn new() -> Spu {
        Spu {
            ram: vec![0; RAM].into(),
            regs: [0; 0x200],
            voices: [Voice::default(); 24],
            ended: 0,
            address: 0,
            phase: 0,
            previous: [0; 2],
        }
    }

    /// `offset` is from `1F801C00`.
    pub fn read(&self, offset: u32) -> u16 {
        let n = (offset / 2) as usize;
        match n {
            _ if n < 0xc0 && n % 8 == 6 => self.voices[n / 8].level as u16,
            ENDED => self.ended as u16,
            _ if n == ENDED + 1 => (self.ended >> 16) as u16,
            STATUS => self.regs[CONTROL] & 0x3f,
            _ => self.regs.get(n).copied().unwrap_or(0),
        }
    }

    pub fn write(&mut self, offset: u32, v: u16) {
        let n = (offset / 2) as usize;
        let Some(r) = self.regs.get_mut(n) else { return };
        *r = v;
        match n {
            KEY_ON => self.key(v as u32, true),
            _ if n == KEY_ON + 1 => self.key((v as u32) << 16, true),
            KEY_OFF => self.key(v as u32, false),
            _ if n == KEY_OFF + 1 => self.key((v as u32) << 16, false),
            ADDRESS => self.address = v as usize * 8,
            DATA => self.store(v),
            _ => {}
        }
    }

    /// Write at the transfer address, as DMA and the data register do.
    pub fn store(&mut self, v: u16) {
        self.ram[self.address % RAM] = v as u8;
        self.ram[(self.address + 1) % RAM] = (v >> 8) as u8;
        self.address = (self.address + 2) % RAM;
    }

    pub fn load(&mut self) -> u16 {
        let v = u16::from_le_bytes([self.ram[self.address % RAM], self.ram[(self.address + 1) % RAM]]);
        self.address = (self.address + 2) % RAM;
        v
    }

    fn key(&mut self, voices: u32, on: bool) {
        for n in (0..24).filter(|n| voices >> n & 1 != 0) {
            let start = self.regs[n * 8 + 3] as usize * 8;
            let v = &mut self.voices[n];
            if on {
                *v = Voice { phase: Phase::Attack, address: start % RAM, ..Voice::default() };
                self.regs[n * 8 + 7] = self.regs[n * 8 + 3];
                self.ended &= !(1 << n);
            } else if v.phase != Phase::Off {
                v.phase = Phase::Release;
                v.wait = 0;
            }
        }
    }

    fn decode(&mut self, n: usize) {
        let v = &mut self.voices[n];
        let header = self.ram[v.address % RAM];
        let flags = self.ram[(v.address + 1) % RAM];
        let shift = match header & 15 {
            13.. => 9,
            s => s,
        };
        let (f0, f1) = [(0, 0), (60, 0), (115, -52), (98, -55), (122, -60)][((header >> 4) & 7).min(4) as usize];
        for k in 0..28 {
            let byte = self.ram[(v.address + 2 + k / 2) % RAM];
            let nibble = byte >> (4 * (k & 1)) & 15;
            let sample = (((nibble as u16) << 12) as i16 >> shift) as i32;
            let s = sample + (v.history[0] * f0 + v.history[1] * f1 + 32) / 64;
            let s = s.clamp(-0x8000, 0x7fff);
            v.history = [s, v.history[0]];
            v.block[k] = s as i16;
        }
        if flags & 4 != 0 {
            self.regs[n * 8 + 7] = (v.address / 8) as u16;
        }
        v.decoded = true;
    }

    fn envelope(&mut self, n: usize) {
        let (a, b) = (self.regs[n * 8 + 4] as u32, self.regs[n * 8 + 5] as u32);
        let v = &mut self.voices[n];
        // (exponential, falling, shift, step)
        let (exponential, falling, shift, step) = match v.phase {
            Phase::Off => return,
            Phase::Attack => (a >> 15 != 0, false, a >> 10 & 31, a >> 8 & 3),
            Phase::Decay => (true, true, a >> 4 & 15, 0),
            Phase::Sustain => (b >> 15 != 0, b >> 14 & 1 != 0, b >> 8 & 31, b >> 6 & 3),
            Phase::Release => (b >> 5 & 1 != 0, true, b & 31, 0),
        };
        if v.wait > 0 {
            v.wait -= 1;
            return;
        }
        let mut cycles = 1u32 << shift.saturating_sub(11);
        let base = if falling { -8 + step as i32 } else { 7 - step as i32 };
        let mut change = base << 11u32.saturating_sub(shift);
        if exponential && !falling && v.level > 0x6000 {
            cycles *= 4;
        }
        if exponential && falling {
            change = (change * v.level) >> 15;
        }
        v.wait = cycles - 1;
        v.level = (v.level + change).clamp(0, 0x7fff);
        match v.phase {
            Phase::Attack if v.level >= 0x7fff => v.phase = Phase::Decay,
            Phase::Decay if v.level <= ((a & 15) as i32 + 1) * 0x800 => v.phase = Phase::Sustain,
            Phase::Release if v.level == 0 => v.phase = Phase::Off,
            _ => {}
        }
    }

    /// One sample of the chip.
    fn mix(&mut self) -> [i32; 2] {
        let mut out = [0; 2];
        for n in 0..24 {
            if self.voices[n].phase == Phase::Off {
                continue;
            }
            if !self.voices[n].decoded {
                self.decode(n);
            }
            self.envelope(n);
            let pitch = (self.regs[n * 8 + 2] as u32).min(0x4000);
            let v = &mut self.voices[n];
            let index = (v.position >> 12) as usize;
            let (a, b) = (v.last, v.block[index] as i32);
            let s = a + ((b - a) * (v.position & 0xfff) as i32 >> 12);
            let s = s * v.level >> 15;
            v.position += pitch;
            let after = (v.position >> 12) as usize;
            if after != index {
                v.last = v.block[index] as i32;
            }
            if after >= 28 {
                v.position -= 28 << 12;
                v.decoded = false;
                let flags = self.ram[(v.address + 1) % RAM];
                if flags & 1 != 0 {
                    self.ended |= 1 << n;
                    v.address = self.regs[n * 8 + 7] as usize * 8;
                    if flags & 2 == 0 {
                        v.phase = Phase::Off;
                        v.level = 0;
                    }
                } else {
                    v.address += 16;
                }
            }
            for (side, out) in out.iter_mut().enumerate() {
                *out += s * volume(self.regs[n * 8 + side]) >> 15;
            }
        }
        // Off and muted say the control register.
        if self.regs[CONTROL] & 0xc000 != 0xc000 {
            return [0; 2];
        }
        std::array::from_fn(|side| {
            let s = out[side].clamp(-0x8000, 0x7fff) * volume(self.regs[0x180 / 2 + side]) >> 15;
            s.clamp(-0x8000, 0x7fff)
        })
    }

    /// Run for one sample of the chip, adding what that makes at the output rate.
    pub fn step(&mut self, out: &mut Vec<Sample>) {
        let now = self.mix();
        while self.phase < RATE {
            let s = std::array::from_fn(|i| {
                (self.previous[i] + (now[i] - self.previous[i]) * self.phase as i32 / RATE as i32) as i16
            });
            out.push(s);
            self.phase += SOURCE;
        }
        self.phase -= RATE;
        self.previous = now;
    }
}
