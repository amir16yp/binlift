//! The sound processor: two cores of 24 voices that play ADPCM samples from
//! 2 MB of their own memory, and a stream of plain samples for each core.
//!
//! The program's calls name settings as Sony's library does (the numbers are
//! ps2sdk's); a driver running on the second processor writes [`registers`].

mod registers;
mod reverb;

use lift_runtime::sound::Sample;

const RAM: usize = 2 << 20;
/// Bytes of a stream that hold 256 samples of each side.
const BLOCK: u32 = 1024;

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
    // Settings.
    volume: [u16; 2],
    pitch: u16,
    envelope: [u16; 2],
    start: u32,
    repeat: u32,
    // State.
    phase: Phase,
    level: i32,
    wait: u32,
    address: u32,
    /// Position in the block, with 12 fractional bits.
    position: u32,
    block: [i16; 28],
    decoded: bool,
    history: [i32; 2],
    last: i32,
    /// The latest sample, which may vary the pitch of the next voice.
    out: i32,
}

/// Samples that are streamed from the other processor's memory.
#[derive(Clone, Copy)]
struct Stream {
    address: u32,
    size: u32,
    /// Bytes of it that have been played.
    position: u32,
    sample: u32,
    repeat: bool,
}

#[derive(Clone, Copy)]
struct Core {
    voices: [Voice; 24],
    // Switches, a bit for each voice.
    modulate: u32,
    noisy: u32,
    ended: u32,
    mix_left: u32,
    mix_right: u32,
    /// Which sources reach the output.
    mix: u16,
    /// Master, other core's and stream's volumes.
    master: [u16; 2],
    other: [u16; 2],
    input: [u16; 2],
    /// Settings that are kept and read back.
    kept: [u32; 64],
    noise_clock: u32,
    stream: Option<Stream>,
    /// Voices that are sent to the effects.
    wet_left: u32,
    wet_right: u32,
    attribute: u16,
    /// The address whose use interrupts, and where transfers go.
    interrupt_at: u32,
    transfer: u32,
    /// Which transfers are played as they come.
    automatic: u16,
    effect: [u16; 2],
    effect_start: u32,
    effect_end: u32,
    reverb: [u32; 22],
    coefficients: [i16; 10],
    reverberated: [i32; 2],
}

impl Core {
    fn new(second: bool) -> Core {
        Core {
            voices: [Voice::default(); 24],
            modulate: 0,
            noisy: 0,
            ended: 0,
            mix_left: 0xff_ffff,
            mix_right: 0xff_ffff,
            mix: if second { 0xffc } else { 0xff0 },
            master: [0; 2],
            other: [0x7fff; 2],
            input: [0x7fff; 2],
            kept: [0; 64],
            noise_clock: 0,
            stream: None,
            wet_left: 0xff_ffff,
            wet_right: 0xff_ffff,
            attribute: 0,
            interrupt_at: 0x1000,
            transfer: 0,
            automatic: 0,
            effect: [0; 2],
            effect_start: if second { 0x1f_fff0 } else { 0x1d_fff0 },
            effect_end: if second { 0x1f_fffe } else { 0x1d_fffe },
            reverb: [0; 22],
            coefficients: [0; 10],
            reverberated: [0; 2],
        }
    }
}

pub(crate) struct Spu2 {
    ram: Box<[u8]>,
    cores: [Core; 2],
    noise: i16,
    noise_count: u32,
    ticks: u32,
    /// What was last written to each register.
    registers: Box<[u16]>,
    /// Cores whose interrupt has happened, and whether one is new.
    latched: u8,
    raised: bool,
}

/// A volume register: fixed levels, or where a sweep ends.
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

impl Spu2 {
    pub fn new() -> Spu2 {
        Spu2 {
            ram: vec![0; RAM].into(),
            cores: [Core::new(false), Core::new(true)],
            noise: 1,
            noise_count: 0,
            ticks: 0,
            registers: vec![0; 0x400].into(),
            latched: 0,
            raised: false,
        }
    }

    /// `sceSdInit`.
    pub fn reset(&mut self) {
        self.cores = [Core::new(false), Core::new(true)];
    }

    /// `sceSdSetParam`.
    pub fn set_parameter(&mut self, entry: u16, v: u16) {
        let core = &mut self.cores[(entry & 1) as usize];
        let id = (entry >> 8) as usize;
        let voice = &mut core.voices[(entry >> 1 & 31).min(23) as usize];
        match id {
            0 | 1 => voice.volume[id] = v,
            2 => voice.pitch = v,
            3 | 4 => voice.envelope[id - 3] = v,
            8 => core.mix = v,
            9 | 10 => core.master[id - 9] = v,
            11 | 12 => core.effect[id - 11] = v,
            13 | 14 => core.other[id - 13] = v,
            15 | 16 => core.input[id - 15] = v,
            _ => core.kept[id & 63] = v as u32,
        }
    }

    pub fn parameter(&self, entry: u16) -> u16 {
        let core = &self.cores[(entry & 1) as usize];
        let id = (entry >> 8) as usize;
        let voice = &core.voices[(entry >> 1 & 31).min(23) as usize];
        match id {
            0 | 1 => voice.volume[id],
            2 => voice.pitch,
            3 | 4 => voice.envelope[id - 3],
            // The envelope's level.
            5 => voice.level as u16,
            8 => core.mix,
            9 | 10 => core.master[id - 9],
            11 | 12 => core.effect[id - 11],
            13 | 14 => core.other[id - 13],
            15 | 16 => core.input[id - 15],
            _ => core.kept[id & 63] as u16,
        }
    }

    /// `sceSdSetSwitch`: a bit for each voice.
    pub fn set_switch(&mut self, entry: u16, v: u32) {
        let core = &mut self.cores[(entry & 1) as usize];
        let id = entry >> 8;
        match id {
            0x13 => core.modulate = v,
            0x14 => core.noisy = v,
            0x15 | 0x16 => {
                for (n, voice) in core.voices.iter_mut().enumerate().filter(|(n, _)| v >> n & 1 != 0) {
                    if id == 0x15 {
                        let kept = Voice {
                            volume: voice.volume,
                            pitch: voice.pitch,
                            envelope: voice.envelope,
                            start: voice.start,
                            ..Voice::default()
                        };
                        *voice = Voice { phase: Phase::Attack, address: voice.start, repeat: voice.start, ..kept };
                        core.ended &= !(1 << n);
                    } else if voice.phase != Phase::Off {
                        (voice.phase, voice.wait) = (Phase::Release, 0);
                    }
                }
            }
            0x17 => core.ended = 0,
            0x18 => core.mix_left = v,
            0x19 => core.wet_left = v,
            0x1a => core.mix_right = v,
            0x1b => core.wet_right = v,
            _ => core.kept[id as usize & 63] = v,
        }
    }

    pub fn switch(&self, entry: u16) -> u32 {
        let core = &self.cores[(entry & 1) as usize];
        match entry >> 8 {
            0x13 => core.modulate,
            0x14 => core.noisy,
            0x17 => core.ended,
            0x18 => core.mix_left,
            0x19 => core.wet_left,
            0x1a => core.mix_right,
            0x1b => core.wet_right,
            id => core.kept[id as usize & 63],
        }
    }

    /// `sceSdSetAddr`: an address in bytes.
    pub fn set_address(&mut self, entry: u16, v: u32) {
        let core = &mut self.cores[(entry & 1) as usize];
        let voice = &mut core.voices[(entry >> 1 & 31).min(23) as usize];
        match entry >> 8 {
            0x20 => voice.start = v,
            0x21 => voice.repeat = v,
            id => core.kept[id as usize & 63] = v,
        }
    }

    pub fn address(&self, entry: u16) -> u32 {
        let core = &self.cores[(entry & 1) as usize];
        let voice = &core.voices[(entry >> 1 & 31).min(23) as usize];
        match entry >> 8 {
            0x20 => voice.start,
            0x21 => voice.repeat,
            0x22 => voice.address,
            id => core.kept[id as usize & 63],
        }
    }

    /// `sceSdSetCoreAttr`; only the clock of the noise has an effect.
    pub fn set_attribute(&mut self, entry: u16, v: u16) {
        if entry & !1 == 8 {
            self.cores[(entry & 1) as usize].noise_clock = v as u32 & 63;
        }
    }

    /// Upload samples into the chip's memory.
    pub fn write(&mut self, to: u32, data: &[u8]) {
        for (n, &b) in data.iter().enumerate() {
            self.ram[(to as usize + n) % RAM] = b;
        }
    }

    pub fn read(&self, from: u32, size: u32) -> Vec<u8> {
        (0..size.min(RAM as u32)).map(|n| self.ram[(from + n) as usize % RAM]).collect()
    }

    /// Play from the other processor's memory, once or around and around.
    pub fn stream(&mut self, core: usize, address: u32, size: u32, start: u32, repeat: bool) {
        let size = size & !(BLOCK - 1);
        let position = if start >= address && start - address < size { (start - address) & !(BLOCK - 1) } else { 0 };
        self.cores[core & 1].stream = (size != 0).then_some(Stream { address, size, position, sample: 0, repeat });
    }

    pub fn stop(&mut self, core: usize) {
        self.cores[core & 1].stream = None;
    }

    /// Where the stream has got to: the address, and which half in bit 24.
    pub fn stream_status(&self, core: usize) -> u32 {
        self.cores[core & 1].stream.map_or(0, |s| {
            let half = (s.position >= s.size / 2) as u32;
            (s.address + s.position) & 0xff_ffff | half << 24
        })
    }

    fn decode(&mut self, core: usize, n: usize) {
        let v = &mut self.cores[core].voices[n];
        let at = |k: u32| self.ram[(v.address + k) as usize % RAM];
        let (header, flags) = (at(0), at(1));
        let shift = match header & 15 {
            13.. => 9,
            s => s,
        };
        let (f0, f1) = [(0, 0), (60, 0), (115, -52), (98, -55), (122, -60)][((header >> 4) & 7).min(4) as usize];
        for k in 0..28 {
            let nibble = at(2 + k / 2) >> (4 * (k & 1)) & 15;
            let sample = (((nibble as u16) << 12) as i16 >> shift) as i32;
            let s = sample + (v.history[0] * f0 + v.history[1] * f1 + 32) / 64;
            let s = s.clamp(-0x8000, 0x7fff);
            v.history = [s, v.history[0]];
            v.block[k as usize] = s as i16;
        }
        if flags & 4 != 0 {
            v.repeat = v.address;
        }
        v.decoded = true;
    }

    fn envelope(v: &mut Voice) {
        let [a, b] = v.envelope.map(u32::from);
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

    /// The sums of a core's voices: those heard directly, and those sent to the
    /// effects.
    fn voices(&mut self, core: usize) -> [[i32; 2]; 2] {
        let mut out = [[0; 2]; 2];
        for n in 0..24 {
            if self.cores[core].voices[n].phase == Phase::Off {
                continue;
            }
            if !self.cores[core].voices[n].decoded {
                let at = self.cores[core].voices[n].address;
                self.touch(at, 16);
                self.decode(core, n);
            }
            let c = &mut self.cores[core];
            let before = if n == 0 { 0 } else { c.voices[n - 1].out };
            let v = &mut c.voices[n];
            Self::envelope(v);
            let mut pitch = v.pitch as u32;
            if c.modulate >> n & 1 != 0 && n > 0 {
                pitch = (pitch as i32 * (before + 0x8000) >> 15) as u32;
            }
            let index = (v.position >> 12) as usize;
            let (a, b) = (v.last, v.block[index] as i32);
            let mut s = a + ((b - a) * (v.position & 0xfff) as i32 >> 12);
            if c.noisy >> n & 1 != 0 {
                s = self.noise as i32;
            }
            s = s * v.level >> 15;
            v.out = s;
            v.position += pitch.min(0x4000);
            let after = (v.position >> 12) as usize;
            if after != index {
                v.last = v.block[index] as i32;
            }
            if after >= 28 {
                v.position -= 28 << 12;
                v.decoded = false;
                let flags = self.ram[(v.address + 1) as usize % RAM];
                if flags & 1 != 0 {
                    c.ended |= 1 << n;
                    v.address = v.repeat;
                    if flags & 2 == 0 {
                        (v.phase, v.level) = (Phase::Off, 0);
                    }
                } else {
                    v.address += 16;
                }
            }
            for side in 0..2 {
                let heard = s * volume(v.volume[side]) >> 15;
                if [c.mix_left, c.mix_right][side] >> n & 1 != 0 {
                    out[0][side] += heard;
                }
                if [c.wet_left, c.wet_right][side] >> n & 1 != 0 {
                    out[1][side] += heard;
                }
            }
        }
        out.map(|sides| sides.map(|s| s.clamp(-0x8000, 0x7fff)))
    }

    /// The next samples of a core's stream, from `memory`.
    fn streamed(&mut self, core: usize, memory: &[u8]) -> [i32; 2] {
        let Some(s) = &mut self.cores[core].stream else { return [0; 2] };
        let out = [0, 1].map(|side| {
            let at = (s.address + s.position + 512 * side + 2 * s.sample) as usize;
            let bytes = [memory.get(at), memory.get(at + 1)].map(|b| b.copied().unwrap_or(0));
            i16::from_le_bytes(bytes) as i32
        });
        s.sample += 1;
        if s.sample == 256 {
            (s.sample, s.position) = (0, s.position + BLOCK);
            if s.position >= s.size {
                s.position = 0;
                if !s.repeat {
                    self.cores[core].stream = None;
                }
            }
        }
        out
    }

    /// One sample at 48 kHz. `memory` is the other processor's.
    pub fn tick(&mut self, memory: &[u8]) -> Sample {
        // The noise generator of the first core's clock.
        self.noise_count += 4 + (self.cores[0].noise_clock & 3);
        if self.noise_count >= 0x1_0000 >> (self.cores[0].noise_clock >> 2) {
            self.noise_count = 0;
            let n = self.noise as u16;
            let parity = (n >> 15 ^ n >> 12 ^ n >> 11 ^ n >> 10 ^ 1) & 1;
            self.noise = (n << 1 | parity) as i16;
        }
        let mut before = [0; 2];
        for core in 0..2 {
            let [dry, wet] = self.voices(core);
            let input = self.streamed(core, memory);
            let c = &self.cores[core];
            // The sources that `MMIX` lets through to one destination: its bits
            // come in pairs, the left one higher.
            let sum = |side: usize, voices: [i32; 2], first: u32| {
                let on = |bit: u32| c.mix >> (bit + first + 1 - side as u32) & 1 != 0;
                let mut s = 0;
                if on(8) {
                    s += voices[side];
                }
                if on(4) {
                    s += input[side] * (c.input[side] as i16 as i32) >> 15;
                }
                if core == 1 && on(0) {
                    s += before[side] * (c.other[side] as i16 as i32) >> 15;
                }
                s.clamp(-0x8000, 0x7fff)
            };
            let direct = [0, 1].map(|side| sum(side, dry, 2));
            let sent = [0, 1].map(|side| sum(side, wet, 0));
            let effected = self.reverberate(core, sent);
            let c = &self.cores[core];
            before = std::array::from_fn(|side| {
                let s = direct[side] + (effected[side] * (c.effect[side] as i16 as i32) >> 15);
                (s.clamp(-0x8000, 0x7fff) * volume(c.master[side]) >> 15).clamp(-0x8000, 0x7fff)
            });
        }
        self.ticks = self.ticks.wrapping_add(1);
        before.map(|s| s as i16)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Master volumes of both cores up.
    fn audible() -> Spu2 {
        let mut spu = Spu2::new();
        for entry in [0x0980, 0x0a80, 0x0981, 0x0a81] {
            spu.set_parameter(entry, 0x3fff);
        }
        spu
    }

    #[test]
    fn a_voice_plays_a_block_again_and_again() {
        let mut spu = audible();
        // Shift 0, no filter, loop from here to here: all nibbles 7.
        let mut block = [0x77; 16];
        (block[0], block[1]) = (0, 7);
        spu.write(0x5000, &block);
        // Voice 3 of core 1.
        let voice = 1 | 3 << 1;
        spu.set_address(0x2000 | voice, 0x5000);
        for (id, v) in [(0, 0x3fff), (1, 0), (2, 0x1000), (3, 0), (4, 0)] {
            spu.set_parameter(id << 8 | voice, v);
        }
        spu.set_switch(0x1501, 1 << 3);
        let out: Vec<Sample> = (0..200).map(|_| spu.tick(&[])).collect();
        assert!(out[150][0] > 20_000 && out[150][1] == 0, "{:?}", out[150]);
        assert_eq!(spu.switch(0x1701), 1 << 3);
    }

    /// Write an address or a set of switches, upper or lower half first.
    fn pair(spu: &mut Spu2, at: u32, first: u16, second: u16) {
        spu.write_register(at, first);
        spu.write_register(at + 2, second);
    }

    #[test]
    fn registers_reverberation_and_the_interrupt() {
        let mut spu = Spu2::new();
        // A block in memory through the transfer registers, watched by core 0.
        pair(&mut spu, 0x19c, 0, 0x2800);
        spu.write_register(0x19a, 0xc0c0);
        pair(&mut spu, 0x1a8, 0, 0x2800);
        spu.write_register(0x1ac, 0x0700);
        for _ in 0..7 {
            spu.write_register(0x1ac, 0x7777);
        }
        assert!(spu.take_interrupt() && spu.read_register(0x7c2) == 4);
        // Voice 0, only into the effects.
        for (at, v) in [(0x000, 0x3fff), (0x002, 0x3fff), (0x004, 0x1000), (0x006, 0), (0x008, 0)] {
            spu.write_register(at, v);
        }
        pair(&mut spu, 0x1c0, 0, 0x2800);
        pair(&mut spu, 0x188, 0, 0);
        pair(&mut spu, 0x190, 0, 0);
        // Work area 0xe0000..0xeffff, one echo through the first comb.
        pair(&mut spu, 0x2e0, 0xe, 0);
        pair(&mut spu, 0x33c, 0xe, 0xffff);
        pair(&mut spu, 0x2ec, 0, 100);
        pair(&mut spu, 0x2f0, 0, 200);
        pair(&mut spu, 0x2f4, 0, 100);
        pair(&mut spu, 0x2f8, 0, 200);
        for (at, v) in [(0x774, 0x7fff), (0x776, 0x7fff), (0x784, 0x7fff), (0x786, 0x7fff)] {
            spu.write_register(at, v);
        }
        for (at, v) in [(0x760, 0x3fff), (0x762, 0x3fff), (0x764, 0x7fff), (0x766, 0x7fff)] {
            spu.write_register(at, v);
        }
        // Core 0 reaches the output through core 1.
        for at in [0x788, 0x78a] {
            spu.write_register(at, 0x3fff);
        }
        pair(&mut spu, 0x1a0, 1, 0);
        let out: Vec<Sample> = (0..400).map(|_| spu.tick(&[])).collect();
        assert!(out.iter().any(|s| s[0] > 1000), "{:?}", &out[300..304]);
    }

    #[test]
    fn a_stream_is_played_from_memory() {
        let mut spu = audible();
        let mut memory = vec![0; 4096];
        for n in 0..256 {
            memory[1024 + 2 * n..][..2].copy_from_slice(&1000i16.to_le_bytes());
        }
        spu.stream(1, 1024, 2048, 0, true);
        let first = spu.tick(&memory);
        assert!(first[0] > 900 && first[1] == 0, "{first:?}");
        for _ in 0..255 {
            spu.tick(&memory);
        }
        assert_eq!(spu.stream_status(1), 2048 | 1 << 24);
    }
}
