//! The CD-ROM drive: a SCSI device behind a simple interface, with a sample
//! player and 64K of memory for it.
//!
//! Known approximations: the time the head needs to move is a guess, and
//! accesses to the sample memory take no time.

use crate::sound::CLOCK;
use lift_pce::disc::{Disc, RATE, RAW, SECTOR};
use lift_runtime::sound::{Sample, Synth};
use std::collections::VecDeque;

const SECTOR_TIME: u64 = CLOCK as u64 / RATE as u64;
/// The time of a sound sample, in clocks shifted by this.
const FRACTION: u32 = 16;
const SAMPLE_TIME: u64 = (CLOCK * 65536.0 / 44_100.0) as u64;
/// Of a step of the sample player at its highest rate, 32 kHz.
const STEP_TIME: u64 = (CLOCK * 65536.0 / 32_000.0) as u64;

// Lines, as the program reads them.
const BUSY: u8 = 0x80;
const REQUEST: u8 = 0x40;
const MESSAGE: u8 = 0x20;
const CONTROL: u8 = 0x10;
const INPUT: u8 = 8;

// Interrupts.
const DATA_READY: u8 = 0x40;
const TRANSFER_DONE: u8 = 0x20;
const SAMPLES_END: u8 = 8;
const SAMPLES_HALF: u8 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Free,
    Command,
    Data,
    Status,
    Message,
}

/// What happens when a piece of music ends.
#[derive(Clone, Copy, PartialEq, Eq)]
enum AtEnd {
    Stop,
    Repeat,
    /// Stop and end the command only then, which interrupts.
    Report,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Playing {
    Stopped,
    Paused,
    Running,
}

/// Music from the disc.
struct Music {
    state: Playing,
    at_end: AtEnd,
    from: u32,
    to: u32,
    sector: u32,
    /// Sample within the sector.
    sample: usize,
    buffer: [u8; RAW],
    /// The time of the next sample, shifted by [`FRACTION`].
    next: u64,
    level: [i16; 2],
}

/// The sample player (MSM5205) and its memory.
struct Samples {
    memory: Vec<u8>,
    latch: u16,
    read_at: u16,
    write_at: u16,
    buffer: u8,
    left: u16,
    control: u8,
    rate: u8,
    playing: bool,
    ended: bool,
    half: bool,
    low_nibble: bool,
    signal: i32,
    step: i32,
    next: u64,
}

struct Fader {
    control: u8,
    since: u64,
}

impl Fader {
    fn level(&self, samples: bool, now: u64) -> f32 {
        let c = self.control;
        if c & 8 == 0 || (c & 2 != 0) != samples {
            return 1.0;
        }
        let seconds = if c & 4 != 0 { 2.5 } else { 6.0 };
        let passed = now.saturating_sub(self.since) as f64 / CLOCK / seconds;
        (1.0 - passed).max(0.0) as f32
    }
}

pub struct Cd {
    disc: Disc,
    phase: Phase,
    request: bool,
    /// The program's side of the handshake.
    acknowledge: bool,
    data: u8,
    command: Vec<u8>,
    /// Bytes for the program.
    output: VecDeque<u8>,
    /// Sectors still to be read, and when the next one is there.
    read_at: u32,
    read_left: u32,
    read_next: u64,
    /// Where the head is.
    head: u32,
    failed: bool,
    /// Why the last command failed.
    sense: u8,
    enabled: u8,
    /// Which side of the music the program looks at.
    right: bool,
    reset: u8,
    dma: u8,
    music: Music,
    samples: Samples,
    fader: Fader,
    synth: Synth,
}

fn bcd(v: u32) -> u8 {
    (v / 10 * 16 + v % 10) as u8
}

fn from_bcd(v: u8) -> u32 {
    (v >> 4) as u32 * 10 + (v & 15) as u32
}

/// Minutes, seconds and sectors.
fn msf(v: u32) -> [u8; 3] {
    [bcd(v / RATE / 60), bcd(v / RATE % 60), bcd(v % RATE)]
}

/// Bytes in a command.
fn length(command: u8) -> usize {
    match command >> 5 {
        0 => 6,
        _ => 10,
    }
}

impl Samples {
    fn write(&mut self, v: u8) {
        self.memory[self.write_at as usize] = v;
        self.write_at = self.write_at.wrapping_add(1);
        self.left = self.left.saturating_add(1);
    }

    fn count(&mut self) {
        if self.control & 0x10 == 0 {
            if self.left == 0 {
                self.ended = true;
                if self.control & 0x40 != 0 {
                    self.playing = false;
                }
            } else {
                self.left -= 1;
            }
            self.half = self.left < 0x8000;
        }
    }

    /// The next byte. What the program gets is the one before.
    fn read(&mut self) -> u8 {
        let v = std::mem::replace(&mut self.buffer, self.memory[self.read_at as usize]);
        self.read_at = self.read_at.wrapping_add(1);
        self.count();
        v
    }

    fn write_control(&mut self, v: u8, now: u64) {
        if v & 0x80 != 0 {
            (self.latch, self.read_at, self.write_at, self.left) = (0, 0, 0, 0);
            (self.playing, self.ended, self.half, self.signal) = (false, false, false, 0);
            self.control = v;
            return;
        }
        if v & 0x20 == 0 {
            self.playing = false;
        } else if !self.playing {
            (self.playing, self.half, self.low_nibble, self.signal, self.step) = (true, false, false, 0, 0);
            self.next = (now << FRACTION) + self.period();
        }
        if v & 0x10 != 0 {
            (self.left, self.ended) = (self.latch, false);
        }
        if v & 8 != 0 {
            self.read_at = if v & 4 != 0 { self.latch } else { self.latch.wrapping_sub(1) };
        }
        if v & 2 != 0 && self.control & 2 == 0 {
            self.write_at = if v & 1 != 0 { self.latch } else { self.latch.wrapping_sub(1) };
        }
        self.control = v;
    }

    fn period(&self) -> u64 {
        STEP_TIME * (16 - (self.rate as u64 & 15))
    }

    fn step(&mut self) {
        self.next += self.period();
        let byte = self.memory[self.read_at as usize];
        let nibble = if self.low_nibble { byte & 15 } else { byte >> 4 } as i32;
        if self.low_nibble {
            self.read_at = self.read_at.wrapping_add(1);
            self.count();
        }
        self.low_nibble = !self.low_nibble;
        let size = (16.0 * 1.1f64.powi(self.step)) as i32;
        let part = |bit: i32| if nibble >> bit & 1 != 0 { size >> (2 - bit) } else { 0 };
        let change = size / 8 + (0..3).map(part).sum::<i32>();
        self.signal = (self.signal + if nibble & 8 != 0 { -change } else { change }).clamp(-2048, 2047);
        self.step = (self.step + [-1, -1, -1, -1, 2, 4, 6, 8][nibble as usize & 7]).clamp(0, 48);
    }
}

impl Cd {
    pub fn new(disc: Disc) -> Cd {
        let end = disc.len();
        Cd {
            disc,
            phase: Phase::Free,
            request: false,
            acknowledge: false,
            data: 0,
            command: vec![],
            output: VecDeque::new(),
            read_at: 0,
            read_left: 0,
            read_next: u64::MAX,
            head: 0,
            failed: false,
            sense: 0,
            enabled: 0,
            right: false,
            reset: 0,
            dma: 0,
            music: Music {
                state: Playing::Stopped,
                at_end: AtEnd::Stop,
                from: 0,
                to: end,
                sector: 0,
                sample: 0,
                buffer: [0; RAW],
                next: 0,
                level: [0; 2],
            },
            samples: Samples {
                memory: vec![0; 0x1_0000],
                latch: 0,
                read_at: 0,
                write_at: 0,
                buffer: 0,
                left: 0,
                control: 0,
                rate: 0,
                playing: false,
                ended: false,
                half: false,
                low_nibble: false,
                signal: 0,
                step: 0,
                next: 0,
            },
            fader: Fader { control: 0, since: 0 },
            synth: Synth::new(CLOCK),
        }
    }

    fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.request = phase != Phase::Free && phase != Phase::Data;
        if phase == Phase::Status {
            self.data = self.failed as u8;
            self.dma &= !1;
        } else if phase == Phase::Message {
            self.data = 0;
        }
    }

    /// Offer the next byte of data, if it is there.
    fn offer(&mut self) {
        if self.dma & 3 != 0 {
            while let Some(v) = self.output.pop_front() {
                self.samples.write(v);
            }
        }
        match self.output.pop_front() {
            Some(v) => (self.data, self.request) = (v, true),
            None if self.read_left == 0 => self.enter(Phase::Status),
            None => self.request = false,
        }
    }

    /// The program has taken or given a byte, and lets go of the line.
    fn next_byte(&mut self, now: u64) {
        match self.phase {
            Phase::Command if self.command.len() == length(self.command[0]) => self.execute(now),
            Phase::Command => self.request = true,
            Phase::Data => self.offer(),
            Phase::Status => self.enter(Phase::Message),
            Phase::Message => self.enter(Phase::Free),
            Phase::Free => {}
        }
    }

    fn set_acknowledge(&mut self, on: bool, now: u64) {
        if on && !self.acknowledge && self.request {
            self.request = false;
            if self.phase == Phase::Command {
                self.command.push(self.data);
            }
        } else if !on && self.acknowledge && !self.request && self.phase != Phase::Free {
            self.next_byte(now);
        }
        self.acknowledge = on;
    }

    fn answer(&mut self, bytes: &[u8]) {
        self.output.extend(bytes);
        self.phase = Phase::Data;
        self.offer();
    }

    fn finish(&mut self, failed: bool) {
        self.failed = failed;
        if failed {
            // An illegal request.
            self.sense = 5;
        }
        self.enter(Phase::Status);
    }

    /// The place that a command for the player names.
    fn place(&self) -> Option<u32> {
        let c = &self.command;
        let track = |n: u32| self.disc.tracks.iter().find(|t| t.number as u32 == n).map(|t| t.start);
        match c[9] >> 6 {
            0 => Some(u32::from_be_bytes([0, c[3], c[4], c[5]])),
            1 => {
                let [m, s, f] = [c[2], c[3], c[4]].map(from_bcd);
                Some(((m * 60 + s) * RATE + f).saturating_sub(2 * RATE))
            }
            // The one after the last is the end of the disc.
            2 => track(from_bcd(c[2])).or(Some(self.disc.len())),
            _ => None,
        }
    }

    fn play(&mut self, sector: u32, now: u64) {
        self.head = sector;
        self.music.sector = sector;
        self.music.sample = 0;
        self.music.state = Playing::Running;
        self.music.next = now << FRACTION;
        self.fill();
    }

    fn fill(&mut self) {
        self.music.buffer = self.disc.sound(self.music.sector).unwrap_or([0; RAW]);
    }

    fn silence(&mut self, state: Playing) {
        self.music.state = state;
        self.music.level = [0; 2];
    }

    fn execute(&mut self, now: u64) {
        let c = std::mem::take(&mut self.command);
        self.command = c.clone();
        self.failed = false;
        self.output.clear();
        match c[0] {
            // Is it ready?
            0 => self.finish(false),
            3 => {
                let mut sense = [0; 18];
                (sense[0], sense[2], sense[7]) = (0x70, std::mem::take(&mut self.sense), 10);
                let count = (c[4] as usize).clamp(1, sense.len());
                self.answer(&sense[..count]);
            }
            8 => {
                let at = u32::from_be_bytes([0, c[1] & 0x1f, c[2], c[3]]);
                if self.music.state == Playing::Running {
                    self.silence(Playing::Stopped);
                }
                if at >= self.disc.len() {
                    return self.finish(true);
                }
                let distance = at.abs_diff(self.head) as u64;
                (self.read_at, self.read_left) = (at, if c[4] == 0 { 256 } else { c[4] as u32 });
                self.read_next = now + SECTOR_TIME * (3 + distance / 6000);
                self.phase = Phase::Data;
                self.request = false;
            }
            0xd8 => {
                let Some(at) = self.place() else { return self.finish(true) };
                self.music.from = at;
                self.music.to = self.disc.track(at).map_or(self.disc.len(), |t| t.end);
                self.music.at_end = AtEnd::Stop;
                self.play(at, now);
                if c[1] & 1 == 0 {
                    // Wait there for the end to be set.
                    self.silence(Playing::Paused);
                }
                self.finish(false);
            }
            0xd9 => {
                let Some(at) = self.place() else { return self.finish(true) };
                self.music.to = at;
                self.music.at_end = match c[1] & 3 {
                    1 => AtEnd::Repeat,
                    2 => AtEnd::Report,
                    _ => AtEnd::Stop,
                };
                if c[1] & 3 == 0 {
                    self.silence(Playing::Stopped);
                } else if self.music.state != Playing::Running {
                    self.music.state = Playing::Running;
                    self.music.next = now << FRACTION;
                }
                if self.music.at_end == AtEnd::Report {
                    // The status follows at the end.
                    self.phase = Phase::Data;
                    (self.request, self.read_left) = (false, 1);
                    self.read_next = u64::MAX;
                } else {
                    self.finish(false);
                }
            }
            0xda => {
                if self.music.state == Playing::Running {
                    self.silence(Playing::Paused);
                }
                self.finish(false);
            }
            0xdd => {
                let state = match self.music.state {
                    Playing::Running => 0,
                    Playing::Paused => 2,
                    Playing::Stopped => 3,
                };
                let at = if self.music.state == Playing::Stopped { self.head } else { self.music.sector };
                let track = self.disc.track(at).unwrap_or(&self.disc.tracks[0]);
                let index = (at >= track.start) as u8;
                let [m, s, f] = msf(at.abs_diff(track.start));
                let [am, asec, af] = msf(at + 2 * RATE);
                let kind = if track.audio { 1 } else { 0x41 };
                let q = [state, kind, bcd(track.number as u32), index, m, s, f, am, asec, af];
                let count = (c[1] as usize).clamp(1, 10);
                self.answer(&q[..count]);
            }
            0xde => {
                let tracks = &self.disc.tracks;
                let answer = match c[1] {
                    0 => vec![bcd(tracks[0].number as u32), bcd(tracks[tracks.len() - 1].number as u32)],
                    1 => msf(self.disc.len() + 2 * RATE).to_vec(),
                    2 => {
                        let n = from_bcd(c[2]);
                        let track = tracks.iter().find(|t| t.number as u32 == n);
                        let (at, kind) = match track {
                            Some(t) => (t.start, if t.audio { 0 } else { 4 }),
                            // The end of the disc counts as one.
                            None if n == 0xaa || n == 110 || n > tracks.len() as u32 => (self.disc.len(), 4),
                            None => (tracks[0].start, if tracks[0].audio { 0 } else { 4 }),
                        };
                        [&msf(at + 2 * RATE)[..], &[kind]].concat()
                    }
                    _ => return self.finish(true),
                };
                self.answer(&answer);
            }
            _ => self.finish(true),
        }
    }

    fn sync_reading(&mut self, now: u64) {
        while self.read_left > 0 && self.read_next <= now {
            // The drive waits until its buffer has been emptied.
            if !self.output.is_empty() || self.request {
                self.read_next = now + 1000;
                return;
            }
            let Some(data) = self.disc.data(self.read_at) else {
                self.read_left = 0;
                return self.finish(true);
            };
            const { assert!(SECTOR == 2048) };
            self.output.extend(data);
            self.read_at += 1;
            self.read_left -= 1;
            self.head = self.read_at;
            self.read_next += SECTOR_TIME;
            self.offer();
        }
    }

    fn music_sample(&mut self) {
        let m = &mut self.music;
        m.next += SAMPLE_TIME;
        if m.sample * 4 >= RAW {
            m.sample = 0;
            m.sector += 1;
            self.head = m.sector;
            if m.sector >= m.to {
                match m.at_end {
                    AtEnd::Repeat => m.sector = m.from,
                    end => {
                        self.silence(Playing::Stopped);
                        if end == AtEnd::Report && self.phase == Phase::Data {
                            self.read_left = 0;
                            self.finish(false);
                        }
                        return;
                    }
                }
            }
            self.fill();
        }
        let m = &mut self.music;
        let b = &m.buffer[m.sample * 4..][..4];
        m.level = [i16::from_le_bytes([b[0], b[1]]), i16::from_le_bytes([b[2], b[3]])];
        m.sample += 1;
    }

    fn mix(&mut self, now: u64) {
        let samples = self.samples.signal as f32 / 2048.0 * 0.5 * self.fader.level(true, now);
        let music = self.fader.level(false, now) * 0.7;
        self.synth.set(now, self.music.level.map(|v| v as f32 / 32768.0 * music + samples));
    }

    fn next_sounds(&self) -> [Option<u64>; 2] {
        let running = self.music.state == Playing::Running;
        [running.then_some(self.music.next), self.samples.playing.then_some(self.samples.next)]
    }

    pub fn sync(&mut self, now: u64) {
        while let Some(at) = self.next_sounds().into_iter().flatten().min().filter(|t| t >> FRACTION <= now) {
            if self.next_sounds()[0] == Some(at) {
                self.music_sample();
            } else {
                self.samples.step();
            }
            self.mix(at >> FRACTION);
        }
        self.sync_reading(now);
    }

    /// When something happens that the program may be told about.
    pub fn next_event(&self) -> u64 {
        let reading = if self.read_left > 0 { self.read_next } else { u64::MAX };
        let waits = self.music.state == Playing::Running && self.music.at_end == AtEnd::Report;
        let music = if waits { (self.music.next >> FRACTION) + SECTOR_TIME / 4 } else { u64::MAX };
        let interrupts = self.enabled & (SAMPLES_END | SAMPLES_HALF) != 0 && self.samples.playing;
        // Checking for each byte would be exact, but nobody can tell.
        let samples = if interrupts { (self.samples.next + 8 * STEP_TIME) >> FRACTION } else { u64::MAX };
        reading.min(music).min(samples)
    }

    fn interrupts(&self) -> u8 {
        let on = |on: bool, bit: u8| if on { bit } else { 0 };
        on(self.phase == Phase::Data && self.request, DATA_READY)
            | on(matches!(self.phase, Phase::Status | Phase::Message), TRANSFER_DONE)
            | on(self.samples.ended, SAMPLES_END)
            | on(self.samples.half, SAMPLES_HALF)
    }

    pub fn irq(&self) -> bool {
        self.interrupts() & self.enabled & 0x7c != 0
    }

    /// Call [`Cd::sync`] before this and [`Cd::write`].
    pub fn read(&mut self, register: u16, now: u64) -> u8 {
        match register & 15 {
            0 => {
                let lines = match self.phase {
                    Phase::Free => 0,
                    Phase::Command => BUSY | CONTROL,
                    Phase::Data => BUSY | INPUT,
                    Phase::Status => BUSY | CONTROL | INPUT,
                    Phase::Message => BUSY | CONTROL | INPUT | MESSAGE,
                };
                lines | if self.request { REQUEST } else { 0 }
            }
            1 => self.data,
            2 => self.enabled,
            3 => {
                self.right = !self.right;
                self.interrupts() | (self.right as u8) << 1
            }
            4 => self.reset,
            r @ (5 | 6) => self.music.level[self.right as usize].to_le_bytes()[r as usize - 5],
            8 => {
                let v = self.data;
                if self.phase == Phase::Data && self.request {
                    self.request = false;
                    self.next_byte(now);
                }
                v
            }
            10 => self.samples.read(),
            11 => self.dma,
            12 => self.samples.ended as u8 | (self.samples.playing as u8) << 3,
            13 => self.samples.control,
            _ => 0xff,
        }
    }

    pub fn write(&mut self, register: u16, v: u8, now: u64) {
        match register & 15 {
            0 => {
                // The program selects the drive, whatever it was doing.
                (self.read_left, self.acknowledge) = (0, false);
                self.command.clear();
                self.output.clear();
                self.enter(Phase::Command);
            }
            1 => self.data = v,
            2 => {
                self.enabled = v;
                self.set_acknowledge(v & 0x80 != 0, now);
            }
            4 => {
                self.reset = v & 15;
                if v & 2 != 0 {
                    self.read_left = 0;
                    self.command.clear();
                    self.output.clear();
                    self.enabled &= 0x8f;
                    self.silence(Playing::Stopped);
                    self.mix(now);
                    self.enter(Phase::Free);
                }
            }
            8 => self.samples.latch = self.samples.latch & 0xff00 | v as u16,
            9 => self.samples.latch = self.samples.latch & 0xff | (v as u16) << 8,
            10 => self.samples.write(v),
            11 => {
                self.dma = v;
                if v & 3 != 0 && self.phase == Phase::Data && self.request {
                    self.samples.write(self.data);
                    self.offer();
                }
            }
            13 => {
                self.samples.write_control(v, now);
                self.mix(now);
            }
            14 => self.samples.rate = v,
            15 => {
                if self.fader.control != v {
                    self.fader = Fader { control: v, since: now };
                }
                self.mix(now);
            }
            _ => {}
        }
    }

    /// Add the sound since the last time to samples from the console.
    pub fn take_sound(&mut self, now: u64, out: &mut [Sample]) {
        let mut own = vec![];
        self.synth.take(now, &mut own);
        for (a, b) in out.iter_mut().zip(own) {
            *a = [a[0].saturating_add(b[0]), a[1].saturating_add(b[1])];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Track 1 has two sectors of sound, track 2 three of data.
    fn drive(name: &str) -> Cd {
        let dir = std::env::temp_dir().join(format!("pce-runtime-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut bytes = [[0, 0x40, 0, 0xc0].repeat(RAW / 4), vec![0; RAW]].concat();
        for n in 1..4u8 {
            bytes.extend([n; SECTOR]);
        }
        std::fs::write(dir.join("a.bin"), bytes).unwrap();
        let sheet = "FILE a.bin BINARY\nTRACK 1 AUDIO\nINDEX 01 0:0:0\nTRACK 2 MODE1/2048\nINDEX 01 0:0:2\n";
        std::fs::write(dir.join("a.cue"), sheet).unwrap();
        let cd = Cd::new(Disc::open(&dir.join("a.cue")).unwrap());
        // Deleting open files does not work everywhere.
        let _ = std::fs::remove_dir_all(&dir);
        cd
    }

    /// Wait for the drive to ask for a byte, and take or give it.
    fn shake(cd: &mut Cd, now: &mut u64, v: Option<u8>) -> u8 {
        while cd.read(0, *now) & REQUEST == 0 {
            *now += 1000;
            assert!(*now < 1 << 32, "nothing happens");
            cd.sync(*now);
        }
        if let Some(v) = v {
            cd.write(1, v, *now);
        }
        let got = cd.read(1, *now);
        let enabled = cd.read(2, *now) & 0x7f;
        cd.write(2, enabled | 0x80, *now);
        assert_eq!(cd.read(0, *now) & REQUEST, 0);
        cd.write(2, enabled, *now);
        got
    }

    fn command(cd: &mut Cd, now: &mut u64, bytes: &[u8]) {
        cd.write(0, 0, *now);
        for b in bytes {
            assert_eq!(cd.read(0, *now), BUSY | REQUEST | CONTROL);
            shake(cd, now, Some(*b));
        }
    }

    fn status(cd: &mut Cd, now: &mut u64) -> u8 {
        assert_eq!(cd.read(0, *now), BUSY | REQUEST | CONTROL | INPUT);
        let status = shake(cd, now, None);
        assert_eq!(cd.read(0, *now), BUSY | REQUEST | CONTROL | INPUT | MESSAGE);
        assert_eq!((shake(cd, now, None), cd.read(0, *now)), (0, 0));
        status
    }

    #[test]
    fn reads_sectors() {
        let (mut cd, mut now) = (drive("read"), 0);
        cd.write(2, DATA_READY | TRANSFER_DONE, now);
        command(&mut cd, &mut now, &[8, 0, 0, 2, 2, 0]);
        assert_eq!((cd.read(0, now), cd.irq()), (BUSY | INPUT, false));
        now = cd.next_event();
        cd.sync(now);
        assert!(cd.irq());
        assert_eq!(cd.read(3, now) & 0x60, DATA_READY);
        // By hand, and then without a handshake.
        assert_eq!(shake(&mut cd, &mut now, None), 1);
        assert!((1..SECTOR).all(|_| cd.read(8, now) == 1));
        assert_eq!((cd.read(0, now), cd.irq()), (BUSY | INPUT, false));
        now += SECTOR_TIME;
        cd.sync(now);
        assert!((0..SECTOR).all(|_| cd.read(8, now) == 2));
        assert_eq!(cd.read(3, now) & 0x60, TRANSFER_DONE);
        assert_eq!(status(&mut cd, &mut now), 0);
        assert!(!cd.irq());
        // Not on the disc.
        command(&mut cd, &mut now, &[8, 0, 1, 0, 1, 0]);
        assert_eq!(status(&mut cd, &mut now), 1);
        command(&mut cd, &mut now, &[3, 0, 0, 0, 3, 0]);
        assert_eq!([0; 3].map(|_| shake(&mut cd, &mut now, None)), [0x70, 0, 5]);
        assert_eq!(status(&mut cd, &mut now), 0);
    }

    #[test]
    fn tells_what_is_on_the_disc() {
        let (mut cd, mut now) = (drive("directory"), 0);
        for (what, answer) in [
            ([0, 0], &[1, 2][..]),
            ([1, 0], &[0, 2, 5]),
            ([2, 1], &[0, 2, 0, 0]),
            ([2, 2], &[0, 2, 2, 4]),
            ([2, 3], &[0, 2, 5, 4]),
        ] {
            command(&mut cd, &mut now, &[0xde, what[0], what[1], 0, 0, 0, 0, 0, 0, 0]);
            let got: Vec<u8> = answer.iter().map(|_| shake(&mut cd, &mut now, None)).collect();
            assert_eq!(got, answer, "{what:?}");
            assert_eq!(status(&mut cd, &mut now), 0);
        }
    }

    #[test]
    fn plays_music() {
        let (mut cd, mut now) = (drive("music"), 0);
        command(&mut cd, &mut now, &[0xd8, 0, 1, 0, 0, 0, 0, 0, 0, 0x80]);
        assert_eq!(status(&mut cd, &mut now), 0);
        assert!(cd.music.state == Playing::Paused);
        cd.write(2, TRANSFER_DONE, now);
        command(&mut cd, &mut now, &[0xd9, 2, 2, 0, 0, 0, 0, 0, 0, 0x80]);
        let start = now;
        cd.sync(now + 1000);
        assert_eq!(cd.music.level, [0x4000, -0x4000]);
        let (a, b) = (cd.read(3, now) & 2, [cd.read(5, now), cd.read(6, now)]);
        assert_eq!((a, b), (2, [0, 0xc0]), "the right side");
        while !cd.irq() {
            now = cd.next_event();
            cd.sync(now);
        }
        assert!((2 * SECTOR_TIME..3 * SECTOR_TIME).contains(&(now - start)), "{}", now - start);
        assert_eq!(status(&mut cd, &mut now), 0);
        command(&mut cd, &mut now, &[0xdd, 10, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(shake(&mut cd, &mut now, None), 3, "stopped");
    }

    #[test]
    fn plays_samples_from_the_disc() {
        let (mut cd, mut now) = (drive("samples"), 0);
        cd.write(8, 0, now);
        cd.write(9, 0x10, now);
        cd.write(13, 3, now);
        cd.write(11, 2, now);
        command(&mut cd, &mut now, &[8, 0, 0, 4, 1, 0]);
        while cd.read(0, now) & CONTROL == 0 {
            now = cd.next_event();
            cd.sync(now);
        }
        assert_eq!(status(&mut cd, &mut now), 0);
        assert_eq!(cd.samples.memory[0xfff..0x1801], [&[0][..], &[3; SECTOR], &[0]].concat());
        // The program sees them two reads late.
        cd.write(13, 8, now);
        assert_eq!([0; 3].map(|_| cd.read(10, now)), [0, 0, 3]);
        // 16 bytes at 16 kHz are over after 2 ms.
        for (r, v) in [(8, 16), (9, 0), (13, 0x10), (8, 0), (9, 0x10), (13, 0xc), (14, 14), (2, 8), (13, 0x60)] {
            cd.write(r, v, now);
        }
        assert_eq!((cd.read(12, now), cd.irq()), (8, false));
        let start = now;
        while !cd.irq() {
            now = cd.next_event();
            cd.sync(now);
        }
        assert!((14_000..18_000).contains(&(now - start)), "{}", now - start);
        assert_eq!((cd.read(12, now), cd.samples.signal != 0), (1, true));
        // The first two nibbles, 0 and 3: 16/8, and then 16/8 + 16/4 + 16/2.
        cd.samples.write_control(0, now);
        cd.samples.write_control(0x2c, now);
        let mut steps = [0; 2];
        for s in &mut steps {
            cd.samples.step();
            *s = cd.samples.signal;
        }
        assert_eq!(steps, [2, 16]);
    }

    #[test]
    fn fades() {
        let f = Fader { control: 0xc, since: 0 };
        assert_eq!([0.0, 1.25, 9.0].map(|s| f.level(false, (s * CLOCK) as u64)), [1.0, 0.5, 0.0]);
        assert_eq!(f.level(true, u64::MAX), 1.0);
    }
}
