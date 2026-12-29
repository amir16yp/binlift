//! winmm's notes: one device, which is a small synthesizer whose sound goes the
//! way of DirectSound's, and streams of events with a time each. The thread of
//! `winmm.rs` plays them.

use crate::core::{global, *};
use crate::dsound;
use crate::winmm::{notify, now, work};
use std::collections::{BTreeMap, VecDeque};

const RATE: u32 = 44100;
/// How many frames the ring has, and how far ahead of the ear it is written.
const FRAMES: u32 = 16384;
const AHEAD: u32 = 2646;
const VOICES: usize = 64;
const TABLE: usize = 1024;

const BAD_DEVICE: i32 = 2;
const BAD_HANDLE: i32 = 5;
const BAD_PARAMETER: i32 = 11;
const UNPREPARED: i32 = 64;
const STILL_PLAYING: i32 = 65;

const DONE: u32 = 1;
const PREPARED: u32 = 2;
const QUEUED: u32 = 4;
const OF_STREAM: u32 = 8;

const OPENED: u32 = 0x3c7;
const CLOSED: u32 = 0x3c8;
const FINISHED: u32 = 0x3c9;
const REACHED: u32 = 0x3ca;

// ---- The synthesizer -----------------------------------------------------------------------

/// A kind of instrument: how strong its harmonics are, how long its sound takes
/// to come, to fade and to end, in seconds, and how loud it stays.
struct Kind {
    harmonics: &'static [f32],
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
}
const fn kind(harmonics: &'static [f32], attack: f32, decay: f32, sustain: f32, release: f32) -> Kind {
    Kind { harmonics, attack, decay, sustain, release }
}
/// By eights of the programs: pianos, bells, organs, guitars, basses, strings,
/// ensembles, brass, reeds, pipes, leads, pads, effects, plucked ones of the
/// world, things that are struck, and noises.
const KINDS: [Kind; 16] = [
    kind(&[1.0, 0.5, 0.3, 0.2, 0.1, 0.05], 0.003, 0.9, 0.0, 0.15),
    kind(&[1.0, 0.0, 0.0, 0.4, 0.0, 0.0, 0.0, 0.15], 0.001, 0.5, 0.0, 0.3),
    kind(&[1.0, 0.7, 0.5, 0.6, 0.0, 0.3, 0.0, 0.3], 0.01, 1.0, 1.0, 0.05),
    kind(&[1.0, 0.6, 0.4, 0.3, 0.2, 0.1, 0.05], 0.002, 0.6, 0.0, 0.1),
    kind(&[1.0, 0.7, 0.3, 0.1], 0.003, 0.7, 0.2, 0.08),
    kind(&[1.0, 0.5, 0.4, 0.3, 0.2, 0.15, 0.1], 0.06, 1.0, 0.8, 0.2),
    kind(&[1.0, 0.5, 0.35, 0.25, 0.2, 0.1], 0.1, 1.0, 0.85, 0.3),
    kind(&[0.8, 1.0, 0.8, 0.6, 0.5, 0.4, 0.3, 0.2], 0.03, 0.3, 0.7, 0.1),
    kind(&[1.0, 0.1, 0.7, 0.1, 0.5, 0.1, 0.3], 0.03, 0.3, 0.8, 0.08),
    kind(&[1.0, 0.15, 0.05], 0.05, 0.5, 0.9, 0.1),
    kind(&[1.0, 0.5, 0.33, 0.25, 0.2, 0.17, 0.14, 0.12, 0.11, 0.1], 0.005, 0.2, 0.7, 0.1),
    kind(&[1.0, 0.4, 0.2, 0.2, 0.1], 0.25, 1.0, 0.8, 0.6),
    kind(&[1.0, 0.0, 0.5, 0.0, 0.3, 0.2], 0.1, 1.5, 0.5, 0.6),
    kind(&[1.0, 0.8, 0.5, 0.4, 0.3, 0.2, 0.15], 0.002, 0.4, 0.0, 0.1),
    kind(&[1.0, 0.0, 0.6, 0.0, 0.0, 0.3], 0.001, 0.2, 0.0, 0.1),
    kind(&[1.0, 0.9, 0.9, 0.8, 0.8, 0.7, 0.7, 0.6], 0.05, 0.8, 0.4, 0.3),
];

#[derive(Clone, Copy)]
struct Channel {
    program: u8,
    volume: f32,
    expression: f32,
    pan: f32,
    /// How far the wheel bends the notes, as a factor, and by how many half
    /// tones it can.
    bend: f32,
    wheel: f32,
    range: f32,
    pedal: bool,
    /// The number of a setting that is to be made.
    setting: u16,
}
const CHANNEL: Channel =
    Channel { program: 0, volume: 0.62, expression: 1.0, pan: 0.5, bend: 1.0, wheel: 0.0, range: 2.0, pedal: false, setting: 0x3fff };

struct Note {
    channel: u8,
    key: u8,
    gain: f32,
    phase: f32,
    step: f32,
    table: usize,
    /// How much of a drum's sound is noise, and how its tone falls.
    noise: f32,
    fall: f32,
    level: f32,
    rising: bool,
    rise: f32,
    fade: f32,
    stays: f32,
    end: f32,
    held: bool,
    ended: bool,
}

struct Synth {
    voice: Option<usize>,
    /// The frame of the ring that is written next.
    at: u32,
    channels: [Channel; 16],
    notes: Vec<Note>,
    tables: Vec<Vec<f32>>,
    seed: u32,
    volume: [f32; 2],
    asked: u32,
}
fn synth() -> &'static mut Synth {
    global!(SYNTH: Synth = Synth {
        voice: None,
        at: 0,
        channels: [CHANNEL; 16],
        notes: Vec::new(),
        tables: KINDS.iter().map(table).collect(),
        seed: 1,
        volume: [1.0; 2],
        asked: !0,
    })
}
fn table(kind: &Kind) -> Vec<f32> {
    let whole: f32 = kind.harmonics.iter().map(|h| h * h).sum::<f32>().sqrt();
    let wave = |i: usize| {
        let turn = i as f32 / TABLE as f32 * std::f32::consts::TAU;
        kind.harmonics.iter().enumerate().map(|(n, h)| h * (turn * (n + 1) as f32).sin()).sum::<f32>() / whole
    };
    (0..TABLE).map(wave).collect()
}

/// What is left of a level after one frame, to be a third of it after a time.
fn per_frame(seconds: f32) -> f32 {
    (-1.0 / (seconds * RATE as f32)).exp()
}
fn begin(channel: u8, key: u8, velocity: u8) {
    let s = synth();
    let c = s.channels[channel as usize];
    let gain = (velocity as f32 / 127.0).powi(2) * 0.22;
    let tone = |key: f32| 440.0 * 2f32.powf((key - 69.0) / 12.0) * TABLE as f32 / RATE as f32;
    let note = if channel == 9 {
        // Of drums the key says which.
        let (hertz, noise, fall, time) = match key {
            35 | 36 => (110.0, 0.05, 0.05, 0.12),
            37 | 38 | 40 => (190.0, 0.7, 0.2, 0.1),
            39 => (0.0, 1.0, 1.0, 0.08),
            42 | 44 => (0.0, 1.0, 1.0, 0.03),
            46 => (0.0, 1.0, 1.0, 0.2),
            41 | 43 | 45 | 47 | 48 | 50 => (60.0 + 12.0 * (key as f32 - 40.0), 0.1, 0.3, 0.18),
            49 | 51 | 52 | 53 | 55 | 57 | 59 => (0.0, 1.0, 1.0, 0.6),
            56 | 67 | 68 | 80 | 81 => (30.0 * (key as f32 - 30.0), 0.0, 1.0, 0.1),
            60..=66 => (90.0 + 15.0 * (66.0 - key as f32), 0.1, 0.4, 0.12),
            _ => (400.0, 0.5, 1.0, 0.05),
        };
        Note {
            channel,
            key,
            gain: gain * 1.4,
            phase: 0.0,
            step: hertz * TABLE as f32 / RATE as f32,
            table: 9,
            noise,
            fall: if fall < 1.0 { per_frame(fall) } else { 1.0 },
            level: 1.0,
            rising: false,
            rise: 1.0,
            fade: per_frame(time),
            stays: 0.0,
            end: per_frame(time),
            held: false,
            ended: false,
        }
    } else {
        let which = c.program as usize / 8;
        let k = &KINDS[which];
        Note {
            channel,
            key,
            gain,
            phase: 0.0,
            step: tone(key as f32),
            table: which,
            noise: 0.0,
            fall: 1.0,
            level: 0.0,
            rising: true,
            rise: 1.0 / (k.attack * RATE as f32),
            // High notes fade sooner.
            fade: per_frame(k.decay * 2f32.powf((60.0 - key as f32) / 24.0)),
            stays: k.sustain,
            end: per_frame(k.release),
            held: true,
            ended: false,
        }
    };
    if s.notes.len() >= VOICES {
        // The quietest makes room.
        let quiet = (0..s.notes.len()).min_by(|&a, &b| {
            let loud = |n: &Note| n.level * n.gain;
            loud(&s.notes[a]).total_cmp(&loud(&s.notes[b]))
        });
        quiet.into_iter().for_each(|i| {
            s.notes.swap_remove(i);
        });
    }
    s.notes.push(note);
}
fn end(channel: u8, key: u8) {
    let s = synth();
    let pedal = s.channels[channel as usize].pedal;
    for n in s.notes.iter_mut().filter(|n| n.channel == channel && n.key == key && n.held) {
        n.held = false;
        n.ended = !pedal;
    }
}
fn silence() {
    synth().notes.iter_mut().for_each(|n| (n.held, n.ended, n.end) = (false, true, n.end.min(per_frame(0.02))));
}
fn reset() {
    silence();
    synth().channels = [CHANNEL; 16];
}

/// One message, of three bytes from the lowest.
fn message(m: u32) {
    let [status, a, b, _] = m.to_le_bytes();
    let (channel, a, b) = (status & 15, a & 127, b & 127);
    let c = &mut synth().channels[channel as usize];
    let turn = |c: &mut Channel| c.bend = 2f32.powf(c.wheel * c.range / 12.0);
    match status >> 4 {
        8 => end(channel, a),
        9 if b == 0 => end(channel, a),
        9 => begin(channel, a, b),
        11 => match a {
            7 => c.volume = (b as f32 / 127.0).powi(2),
            11 => c.expression = (b as f32 / 127.0).powi(2),
            10 => c.pan = b as f32 / 127.0,
            64 => {
                c.pedal = b >= 64;
                if b < 64 {
                    synth().notes.iter_mut().filter(|n| n.channel == channel && !n.held).for_each(|n| n.ended = true);
                }
            }
            6 if c.setting == 0 => {
                c.range = b as f32;
                turn(c);
            }
            100 => c.setting = c.setting & !127 | b as u16,
            101 => c.setting = c.setting & 127 | (b as u16) << 7,
            98 | 99 => c.setting = 0x3fff,
            121 => (*c).clone_from(&Channel { program: c.program, volume: c.volume, pan: c.pan, ..CHANNEL }),
            120 | 123..=127 => {
                for n in synth().notes.iter_mut().filter(|n| n.channel == channel) {
                    (n.held, n.ended) = (false, true);
                }
            }
            _ => {}
        },
        12 => c.program = a,
        14 => {
            c.wheel = ((b as i32) << 7 | a as i32) as f32 / 8192.0 - 1.0;
            turn(c);
        }
        15 if status == 0xff => reset(),
        _ => {}
    }
}
/// What is longer: resets and the volume of all.
fn long_message(m: &[u8]) {
    match m {
        [0xf0, 0x7e, _, 9, ..] | [0xf0, 0x41, _, 0x42, 0x12, 0x40, 0, 0x7f, ..] => reset(),
        [0xf0, 0x7f, _, 4, 1, _, v, ..] => synth().volume = [(*v as f32 / 127.0).powi(2); 2],
        _ => {}
    }
}

/// Write the ring up to a while after what is heard now.
fn render() {
    let s = synth();
    let Some(voice) = s.voice else { return };
    let (data, heard) = dsound::ring_at(voice);
    let heard = heard / 4;
    if (s.at + FRAMES - heard) % FRAMES > AHEAD {
        // It was not written in time.
        s.at = heard;
    }
    let until = (heard + AHEAD) % FRAMES;
    while s.at != until {
        let mut out = [0f32; 2];
        for n in &mut s.notes {
            let c = &s.channels[n.channel as usize];
            let (i, part) = (n.phase as usize, n.phase.fract());
            let table = &s.tables[n.table];
            let mut v = table[i % TABLE] * (1.0 - part) + table[(i + 1) % TABLE] * part;
            if n.noise != 0.0 {
                s.seed ^= s.seed << 13;
                s.seed ^= s.seed >> 17;
                s.seed ^= s.seed << 5;
                v = v * (1.0 - n.noise) * (n.step != 0.0) as u8 as f32 + (s.seed as i32 as f32 / 2147483648.0) * n.noise * 0.6;
            }
            n.phase = (n.phase + n.step * c.bend) % TABLE as f32;
            n.step *= n.fall;
            let v = v * n.level * n.gain * c.volume * c.expression;
            out[0] += v * (1.0 - c.pan).sqrt() * 1.41;
            out[1] += v * c.pan.sqrt() * 1.41;
            if n.ended {
                n.level *= n.end;
            } else if n.rising {
                n.level += n.rise;
                n.rising = n.level < 1.0;
            } else {
                n.level = n.stays + (n.level - n.stays) * n.fade;
            }
        }
        let to = data + 4 * s.at;
        for (side, v) in out.iter().enumerate() {
            let v = v * s.volume[side];
            // What is too loud is bent, not cut.
            write(to + 2 * side as u32, (v / (1.0 + v.abs() * 0.3) * 32767.0).clamp(-32768.0, 32767.0) as i16);
        }
        s.at = (s.at + 1) % FRAMES;
    }
    s.notes.retain(|n| n.rising || n.level > 1e-4);
}

// ---- Devices and streams -----------------------------------------------------------------------

struct Stream {
    running: bool,
    /// Microseconds a quarter, and ticks of that, or frames a second if negative.
    tempo: u32,
    division: u32,
    /// The time of the last event, and how many ticks and milliseconds had gone.
    at: f64,
    ticks: f64,
    gone: f64,
    /// Headers of buffers, and where the next event of the first is.
    queue: VecDeque<u32>,
    offset: u32,
}
impl Stream {
    /// How long a tick is.
    fn tick(&self) -> f64 {
        if self.division & 0x8000 != 0 {
            let frames = (self.division >> 8) as u8 as i8 as f64;
            1000.0 / (-frames * (self.division & 255).max(1) as f64)
        } else {
            self.tempo as f64 / 1000.0 / self.division.max(1) as f64
        }
    }
    /// Count the time until now.
    fn count(&mut self, to: f64) {
        if self.running && to > self.at {
            self.ticks += (to - self.at) / self.tick();
            self.gone += to - self.at;
        }
        self.at = to;
    }
}
struct Output {
    flags: u32,
    callback: u32,
    instance: u32,
    /// The status that messages without one have.
    status: u8,
    stream: Option<Stream>,
}

#[derive(Default)]
struct Outputs {
    all: BTreeMap<u32, Output>,
    next: u32,
}
fn outputs() -> &'static mut Outputs {
    global!(OUTPUTS: Outputs = Outputs::default())
}
fn output(h: u32) -> Option<&'static mut Output> {
    outputs().all.get_mut(&h)
}
fn stream(h: u32) -> Option<&'static mut Stream> {
    output(h)?.stream.as_mut()
}
fn tell(h: u32, message: u32, about: u32) {
    let Some(o) = output(h) else { return };
    let (flags, callback, instance) = (o.flags, o.callback, o.instance);
    notify(flags, callback, instance, h, message, about);
}

fn open(callback: u32, instance: u32, flags: u32, stream: bool) -> u32 {
    let all = outputs();
    all.next += 1;
    let h = 0x4_0000 + all.next;
    let stream = stream.then(|| Stream {
        running: false,
        tempo: 500_000,
        division: 96,
        at: 0.0,
        ticks: 0.0,
        gone: 0.0,
        queue: VecDeque::new(),
        offset: 0,
    });
    all.all.insert(h, Output { flags, callback, instance, status: 0x80, stream });
    if synth().voice.is_none() {
        synth().voice = dsound::ring(RATE, 2, 4 * FRAMES);
    }
    work();
    h
}

/// Give a buffer back.
fn done(h: u32, header: u32) {
    let flags: u32 = read(header + 16);
    write(header + 16, flags & !QUEUED | DONE);
    tell(h, FINISHED, header);
}
/// Give all of them back.
fn give_back(h: u32) {
    while let Some(header) = stream(h).and_then(|s| {
        s.offset = 0;
        s.queue.pop_front()
    }) {
        done(h, header);
    }
}

/// Do what is due; returns how long that can wait again.
pub fn play() -> f64 {
    if outputs().all.is_empty() && synth().notes.is_empty() {
        return f64::INFINITY;
    }
    let mut next = 10f64;
    for h in outputs().all.keys().copied().collect::<Vec<_>>() {
        next = next.min(advance(h));
    }
    render();
    next
}
fn advance(h: u32) -> f64 {
    loop {
        let Some(s) = stream(h).filter(|s| s.running) else { return f64::INFINITY };
        let Some(&header) = s.queue.front() else { return f64::INFINITY };
        let (data, length) = (read::<u32>(header), read::<u32>(header + 8));
        if s.offset + 12 > length {
            s.queue.pop_front();
            s.offset = 0;
            done(h, header);
            continue;
        }
        let [delta, _, event]: [u32; 3] = read(data + s.offset);
        let due = s.at + delta as f64 * s.tick();
        if due > now() {
            return due - now();
        }
        s.count(due);
        let offset = s.offset;
        let value = event & 0xff_ffff;
        let long = event & 0x8000_0000 != 0;
        s.offset += 12 + if long { value.next_multiple_of(4) } else { 0 };
        match event >> 24 & 0xbf {
            0 => message(value),
            1 => s.tempo = value.max(1),
            0x80 if offset + 12 + value <= length => long_message(bytes(data + offset + 12, value)),
            _ => {}
        }
        if event & 0x4000_0000 != 0 {
            write(header + 28, offset);
            tell(h, REACHED, header);
        }
    }
}

//= i32 midiOutGetNumDevs() => 1
//= i32 midiOutGetDevCapsA(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_midiOutGetDevCapsA(device: u32, to: u32, size: u32) -> i32 {
    if device != 0 && device != u32::MAX {
        return BAD_DEVICE;
    }
    let mut caps = [0u8; 52];
    caps[..2].copy_from_slice(&1u16.to_le_bytes());
    caps[2..4].copy_from_slice(&27u16.to_le_bytes());
    caps[5] = 1;
    caps[8..19].copy_from_slice(b"Synthesizer");
    // Software, its voices, its notes, all channels; volumes and streams.
    for (at, v) in [(40, 7u16), (42, VOICES as u16), (44, VOICES as u16), (46, 0xffff), (48, 1 | 2 | 8)] {
        caps[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }
    let n = size.min(52);
    bytes(to, n).copy_from_slice(&caps[..n as usize]);
    0
}
//= i32 midiOutOpen(ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_midiOutOpen(to: u32, device: u32, callback: u32, instance: u32, flags: u32) -> i32 {
    if device != 0 && device != u32::MAX {
        return BAD_DEVICE;
    }
    let h = open(callback, instance, flags, false);
    write(to, h);
    tell(h, OPENED, 0);
    0
}
//= i32 midiOutClose(i32)
#[no_mangle]
pub extern "C" fn x_midiOutClose(h: u32) -> i32 {
    match output(h) {
        None => return BAD_HANDLE,
        Some(o) if o.stream.as_ref().is_some_and(|s| !s.queue.is_empty()) => return STILL_PLAYING,
        _ => {}
    }
    silence();
    tell(h, CLOSED, 0);
    outputs().all.remove(&h);
    0
}
//= i32 midiOutReset(i32)
#[no_mangle]
pub extern "C" fn x_midiOutReset(h: u32) -> i32 {
    if output(h).is_none() {
        return BAD_HANDLE;
    }
    silence();
    give_back(h);
    0
}
//= i32 midiOutShortMsg(i32, i32)
#[no_mangle]
pub extern "C" fn x_midiOutShortMsg(h: u32, m: u32) -> i32 {
    let Some(o) = output(h) else { return BAD_HANDLE };
    let m = if m & 0x80 != 0 {
        if m & 0xf0 != 0xf0 {
            o.status = m as u8;
        }
        m
    } else {
        m << 8 | o.status as u32
    };
    message(m);
    0
}
//= i32 midiOutLongMsg(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_midiOutLongMsg(h: u32, header: u32, _size: u32) -> i32 {
    if output(h).is_none() {
        return BAD_HANDLE;
    }
    if read::<u32>(header + 16) & PREPARED == 0 {
        return UNPREPARED;
    }
    long_message(bytes(read(header), read(header + 4)));
    done(h, header);
    0
}
//= i32 midiOutPrepareHeader(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_midiOutPrepareHeader(h: u32, header: u32, size: u32) -> i32 {
    if output(h).is_none() {
        return BAD_HANDLE;
    }
    if header == 0 || size < 64 {
        return BAD_PARAMETER;
    }
    write(header + 16, (read::<u32>(header + 16) | PREPARED) & !DONE);
    0
}
//= i32 midiOutUnprepareHeader(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_midiOutUnprepareHeader(h: u32, header: u32, size: u32) -> i32 {
    if output(h).is_none() {
        return BAD_HANDLE;
    }
    if header == 0 || size < 64 {
        return BAD_PARAMETER;
    }
    let flags: u32 = read(header + 16);
    if flags & QUEUED != 0 {
        return STILL_PLAYING;
    }
    write(header + 16, flags & !PREPARED);
    0
}
//= i32 midiOutSetVolume(i32, i32)
#[no_mangle]
pub extern "C" fn x_midiOutSetVolume(_h: u32, volume: u32) -> i32 {
    let s = synth();
    s.asked = volume;
    s.volume = [volume & 0xffff, volume >> 16].map(|v| v as f32 / 65535.0);
    0
}
//= i32 midiOutGetVolume(i32, ptr)
#[no_mangle]
pub extern "C" fn x_midiOutGetVolume(_h: u32, to: u32) -> i32 {
    write(to, synth().asked);
    0
}
//= i32 midiOutGetID(i32, ptr)
#[no_mangle]
pub extern "C" fn x_midiOutGetID(h: u32, to: u32) -> i32 {
    if output(h).is_none() {
        return BAD_HANDLE;
    }
    write(to, 0u32);
    0
}
// All instruments are always there.
//= i32 midiOutCachePatches|midiOutCacheDrumPatches(i32, i32, ptr, i32) => 0

//= i32 midiStreamOpen(ptr, ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_midiStreamOpen(to: u32, device: u32, count: u32, callback: u32, instance: u32, flags: u32) -> i32 {
    if to == 0 || device == 0 || count != 1 {
        return BAD_PARAMETER;
    }
    if !matches!(read::<u32>(device), 0 | u32::MAX) {
        return BAD_DEVICE;
    }
    write(device, 0u32);
    let h = open(callback, instance, flags, true);
    write(to, h);
    tell(h, OPENED, 0);
    0
}
//= i32 midiStreamClose(i32)
#[no_mangle]
pub extern "C" fn x_midiStreamClose(h: u32) -> i32 {
    if stream(h).is_none() {
        return BAD_HANDLE;
    }
    x_midiStreamStop(h);
    tell(h, CLOSED, 0);
    outputs().all.remove(&h);
    0
}
//= i32 midiStreamOut(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_midiStreamOut(h: u32, header: u32, size: u32) -> i32 {
    let Some(s) = stream(h) else { return BAD_HANDLE };
    if header == 0 || size < 64 || read::<u32>(header + 8) > read::<u32>(header + 4) || read::<u32>(header + 8) % 4 != 0 {
        return BAD_PARAMETER;
    }
    let flags: u32 = read(header + 16);
    if flags & PREPARED == 0 {
        return UNPREPARED;
    }
    if flags & QUEUED != 0 {
        return STILL_PLAYING;
    }
    write(header + 16, flags & !DONE | QUEUED | OF_STREAM);
    if s.queue.is_empty() {
        // The first event's time is from now.
        s.count(now());
    }
    s.queue.push_back(header);
    work();
    0
}
//= i32 midiStreamRestart(i32)
#[no_mangle]
pub extern "C" fn x_midiStreamRestart(h: u32) -> i32 {
    let Some(s) = stream(h) else { return BAD_HANDLE };
    if !s.running {
        (s.running, s.at) = (true, now());
    }
    work();
    0
}
//= i32 midiStreamPause(i32)
#[no_mangle]
pub extern "C" fn x_midiStreamPause(h: u32) -> i32 {
    let Some(s) = stream(h) else { return BAD_HANDLE };
    if s.running {
        s.count(now());
        s.running = false;
        silence();
    }
    0
}
//= i32 midiStreamStop(i32)
#[no_mangle]
pub extern "C" fn x_midiStreamStop(h: u32) -> i32 {
    let Some(s) = stream(h) else { return BAD_HANDLE };
    (s.running, s.ticks, s.gone) = (false, 0.0, 0.0);
    silence();
    give_back(h);
    0
}
//= i32 midiStreamProperty(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_midiStreamProperty(h: u32, at: u32, what: u32) -> i32 {
    let Some(s) = stream(h) else { return BAD_HANDLE };
    let (set, get) = (what & 0x8000_0000 != 0, what & 0x4000_0000 != 0);
    if at == 0 || set == get || read::<u32>(at) < 8 {
        return BAD_PARAMETER;
    }
    if set {
        s.count(now());
    }
    let value = match what & 0x3fff_ffff {
        // The ticks can only be set while it is stopped.
        1 if set && s.running => return BAD_PARAMETER,
        1 => &mut s.division,
        2 => &mut s.tempo,
        _ => return BAD_PARAMETER,
    };
    if set {
        *value = read::<u32>(at + 4).max(1);
    } else {
        write(at + 4, *value);
    }
    0
}
//= i32 midiStreamPosition(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_midiStreamPosition(h: u32, to: u32, size: u32) -> i32 {
    let Some(s) = stream(h) else { return BAD_HANDLE };
    if to == 0 || size < 12 {
        return BAD_PARAMETER;
    }
    let since = if s.running { (now() - s.at).max(0.0) } else { 0.0 };
    let (gone, ticks) = (s.gone + since, s.ticks + since / s.tick());
    let value = match read::<u32>(to) {
        0x20 => ticks as u32,
        // A song's place is in sixteenths.
        0x10 if s.division & 0x8000 == 0 => (ticks * 4.0 / s.division.max(1) as f64) as u32,
        1 => gone as u32,
        _ => {
            write(to, 1u32);
            gone as u32
        }
    };
    write(to + 4, value);
    0
}
