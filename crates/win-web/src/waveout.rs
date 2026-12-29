//! winmm's waves out: each device is a voice of DirectSound's that plays a ring,
//! which the thread of `winmm.rs` fills from the program's buffers.

use crate::core::{global, *};
use crate::dsound;
use crate::winmm::{notify, work};
use std::collections::{BTreeMap, VecDeque};

const BAD_DEVICE: i32 = 2;
const NOT_ENABLED: i32 = 3;
const BAD_HANDLE: i32 = 5;
const BAD_PARAMETER: i32 = 11;
const BAD_FORMAT: i32 = 32;
const STILL_PLAYING: i32 = 33;
const UNPREPARED: i32 = 34;

// The flags of a `WAVEHDR`, which has its loops after them.
const DONE: u32 = 1;
const PREPARED: u32 = 2;
const BEGIN_LOOP: u32 = 4;
const END_LOOP: u32 = 8;
const QUEUED: u32 = 0x10;

const OPENED: u32 = 0x3bb;
const CLOSED: u32 = 0x3bc;
const FINISHED: u32 = 0x3bd;

/// Seconds that the ring holds, and how far ahead of the ear it is written.
const RING: u32 = 4;
const AHEAD: f64 = 0.1;

struct Wave {
    voice: usize,
    rate: u32,
    /// Bytes of a frame, and of the ring.
    frame: u32,
    length: u32,
    silence: u8,
    flags: u32,
    callback: u32,
    instance: u32,
    volume: u32,
    paused: bool,
    /// Bytes of the ring that were heard, and that were written, since the start.
    heard: u64,
    written: u64,
    /// Where the voice was last seen.
    last: u32,
    /// Of what was heard, the bytes that were not the program's.
    skipped: u64,
    queue: VecDeque<u32>,
    offset: u32,
    /// Those of a loop that have been written once, and how often it goes again.
    looped: Vec<u32>,
    loops: Option<u32>,
    /// Written, with where they end, but not yet heard.
    ending: VecDeque<(u64, u32)>,
}

#[derive(Default)]
struct Waves {
    all: BTreeMap<u32, Wave>,
    next: u32,
}
fn waves() -> &'static mut Waves {
    global!(WAVES: Waves = Waves::default())
}
fn wave(h: u32) -> Option<&'static mut Wave> {
    waves().all.get_mut(&h)
}

fn tell(h: u32, message: u32, about: u32) {
    let Some(w) = wave(h) else { return };
    let (flags, callback, instance) = (w.flags, w.callback, w.instance);
    notify(flags, callback, instance, h, message, about);
}

fn give(h: u32, header: u32) {
    let flags: u32 = read(header + 16);
    write(header + 16, flags & !QUEUED | DONE);
    tell(h, FINISHED, header);
}

/// Note how far the voice is, write on, and return what has been heard to its
/// end.
fn fill(w: &mut Wave) -> Vec<u32> {
    let (data, at) = dsound::ring_at(w.voice);
    w.heard += ((at + w.length - w.last) % w.length) as u64;
    w.last = at;
    if w.heard > w.written {
        // Nothing was there to play.
        w.skipped += w.heard - w.written;
        w.written = w.heard;
    }
    let mut over = Vec::new();
    while w.ending.front().is_some_and(|e| e.0 <= w.heard) {
        over.extend(w.ending.pop_front().map(|e| e.1));
    }
    let target = w.heard + (w.rate as f64 * AHEAD) as u64 * w.frame as u64;
    while w.written < target {
        let Some(&header) = w.queue.front() else { break };
        let (from, size, flags): (u32, u32, u32) = (read(header), read(header + 4), read(header + 16));
        if w.offset == 0 && flags & BEGIN_LOOP != 0 && w.loops.is_none() {
            w.loops = Some(read::<u32>(header + 20).max(1) - 1);
        }
        let to = (w.written % w.length as u64) as u32;
        let n = (size - w.offset).min((target - w.written) as u32).min(w.length - to);
        if n != 0 {
            bytes(data + to, n).copy_from_slice(bytes(from + w.offset, n));
            w.offset += n;
            w.written += n as u64;
        }
        if w.offset < size {
            continue;
        }
        w.queue.pop_front();
        w.offset = 0;
        match w.loops {
            None => w.ending.push_back((w.written, header)),
            Some(left) => {
                w.looped.push(header);
                if flags & END_LOOP != 0 {
                    // An empty loop would never end.
                    let empty = w.looped.iter().all(|&h| read::<u32>(h + 4) == 0);
                    if left > 0 && !empty {
                        w.loops = Some(left - 1);
                        w.looped.drain(..).rev().for_each(|h| w.queue.push_front(h));
                    } else {
                        w.loops = None;
                        let end = w.written;
                        w.ending.extend(w.looped.drain(..).map(|h| (end, h)));
                    }
                }
            }
        }
    }
    // Silence after it, in case no more comes in time.
    let mut at = w.written;
    while at < target {
        let to = (at % w.length as u64) as u32;
        let n = ((target - at) as u32).min(w.length - to);
        bytes(data + to, n).fill(w.silence);
        at += n as u64;
    }
    over
}

/// Do what is due; returns how long that can wait.
pub fn play() -> f64 {
    let mut next = f64::INFINITY;
    for h in waves().all.keys().copied().collect::<Vec<_>>() {
        // What was called before may have closed this one.
        let Some(w) = wave(h) else { continue };
        if w.paused {
            continue;
        }
        let over = fill(w);
        if !w.queue.is_empty() || !w.ending.is_empty() {
            next = 10.0;
        } else {
            next = next.min(50.0);
        }
        over.into_iter().for_each(|header| give(h, header));
    }
    next
}

fn set_volume(w: &Wave) {
    let [left, right] = [w.volume & 0xffff, w.volume >> 16].map(|v| v as f32 / 65535.0);
    dsound::ring_set(w.voice, !w.paused, left, right);
}

//= i32 waveOutGetNumDevs() => 1
//= i32 waveOutGetDevCapsA(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_waveOutGetDevCapsA(device: u32, to: u32, size: u32) -> i32 {
    if device != 0 && device != u32::MAX && wave(device).is_none() {
        return BAD_DEVICE;
    }
    let mut caps = [0u8; 52];
    caps[..2].copy_from_slice(&1u16.to_le_bytes());
    caps[2..4].copy_from_slice(&100u16.to_le_bytes());
    caps[5] = 1;
    caps[8..15].copy_from_slice(b"Speaker");
    // All the usual formats, two channels, volumes and exact positions.
    caps[40..44].copy_from_slice(&0xfffu32.to_le_bytes());
    caps[44] = 2;
    caps[48..52].copy_from_slice(&(4u32 | 8 | 0x20).to_le_bytes());
    let n = size.min(52);
    bytes(to, n).copy_from_slice(&caps[..n as usize]);
    0
}
//= i32 waveOutOpen(ptr, i32, ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_waveOutOpen(to: u32, device: u32, format: u32, callback: u32, instance: u32, flags: u32) -> i32 {
    if device != 0 && device != u32::MAX {
        return BAD_DEVICE;
    }
    if format == 0 {
        return BAD_PARAMETER;
    }
    let (tag, channels, rate, bits) =
        (read::<u16>(format), read::<u16>(format + 2) as u32, read::<u32>(format + 4), read::<u16>(format + 14) as u32);
    if tag != 1 || !(1..=2).contains(&channels) || !(1000..=192_000).contains(&rate) || (bits != 8 && bits != 16) {
        return BAD_FORMAT;
    }
    // Only asking whether it could be.
    if flags & 1 != 0 {
        return 0;
    }
    let frame = channels * bits / 8;
    let length = RING * rate * frame;
    let Some(voice) = dsound::ring(rate, channels, length) else { return NOT_ENABLED };
    dsound::ring_bits(voice, bits);
    let all = waves();
    all.next += 1;
    let h = 0x5_0000 + all.next;
    all.all.insert(h, Wave {
        voice,
        rate,
        frame,
        length,
        silence: if bits == 8 { 128 } else { 0 },
        flags,
        callback,
        instance,
        volume: u32::MAX,
        paused: false,
        heard: 0,
        written: 0,
        last: dsound::ring_at(voice).1 % length,
        skipped: 0,
        queue: VecDeque::new(),
        offset: 0,
        looped: Vec::new(),
        loops: None,
        ending: VecDeque::new(),
    });
    put(to, h);
    work();
    tell(h, OPENED, 0);
    0
}
//= i32 waveOutClose(i32)
#[no_mangle]
pub extern "C" fn x_waveOutClose(h: u32) -> i32 {
    let Some(w) = wave(h) else { return BAD_HANDLE };
    if !w.queue.is_empty() || !w.ending.is_empty() || !w.looped.is_empty() {
        return STILL_PLAYING;
    }
    let voice = w.voice;
    tell(h, CLOSED, 0);
    dsound::ring_close(voice);
    waves().all.remove(&h);
    0
}
//= i32 waveOutPrepareHeader(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_waveOutPrepareHeader(h: u32, header: u32, size: u32) -> i32 {
    if wave(h).is_none() {
        return BAD_HANDLE;
    }
    if header == 0 || size < 32 {
        return BAD_PARAMETER;
    }
    write(header + 16, (read::<u32>(header + 16) | PREPARED) & !DONE);
    0
}
//= i32 waveOutUnprepareHeader(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_waveOutUnprepareHeader(h: u32, header: u32, size: u32) -> i32 {
    if wave(h).is_none() {
        return BAD_HANDLE;
    }
    if header == 0 || size < 32 {
        return BAD_PARAMETER;
    }
    let flags: u32 = read(header + 16);
    if flags & QUEUED != 0 {
        return STILL_PLAYING;
    }
    write(header + 16, flags & !PREPARED);
    0
}
//= i32 waveOutWrite(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_waveOutWrite(h: u32, header: u32, size: u32) -> i32 {
    let Some(w) = wave(h) else { return BAD_HANDLE };
    if header == 0 || size < 32 {
        return BAD_PARAMETER;
    }
    let flags: u32 = read(header + 16);
    if flags & PREPARED == 0 {
        return UNPREPARED;
    }
    if flags & QUEUED != 0 {
        return STILL_PLAYING;
    }
    write(header + 16, flags & !DONE | QUEUED);
    w.queue.push_back(header);
    work();
    0
}
/// Give every buffer back, and count from the start again.
//= i32 waveOutReset(i32)
#[no_mangle]
pub extern "C" fn x_waveOutReset(h: u32) -> i32 {
    let Some(w) = wave(h) else { return BAD_HANDLE };
    let back: Vec<u32> = w.ending.drain(..).map(|e| e.1).chain(w.looped.drain(..)).chain(w.queue.drain(..)).collect();
    let (data, at) = dsound::ring_at(w.voice);
    bytes(data, w.length).fill(w.silence);
    (w.heard, w.written, w.skipped, w.last) = (0, 0, 0, at % w.length);
    (w.offset, w.loops, w.paused) = (0, None, false);
    // It writes on from where the voice is.
    let here = w.last as u64;
    (w.heard, w.written, w.skipped) = (here, here, here);
    set_volume(w);
    back.into_iter().for_each(|header| give(h, header));
    0
}
//= i32 waveOutBreakLoop(i32)
#[no_mangle]
pub extern "C" fn x_waveOutBreakLoop(h: u32) -> i32 {
    let Some(w) = wave(h) else { return BAD_HANDLE };
    w.loops = w.loops.map(|_| 0);
    0
}
//= i32 waveOutPause(i32)
#[no_mangle]
pub extern "C" fn x_waveOutPause(h: u32) -> i32 {
    let Some(w) = wave(h) else { return BAD_HANDLE };
    w.paused = true;
    set_volume(w);
    0
}
//= i32 waveOutRestart(i32)
#[no_mangle]
pub extern "C" fn x_waveOutRestart(h: u32) -> i32 {
    let Some(w) = wave(h) else { return BAD_HANDLE };
    w.paused = false;
    set_volume(w);
    work();
    0
}
//= i32 waveOutGetPosition(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_waveOutGetPosition(h: u32, to: u32, size: u32) -> i32 {
    let Some(w) = wave(h) else { return BAD_HANDLE };
    if to == 0 || size < 8 {
        return BAD_PARAMETER;
    }
    let at = dsound::ring_at(w.voice).1;
    let heard = w.heard + ((at + w.length - w.last) % w.length) as u64;
    let played = heard.min(w.written).saturating_sub(w.skipped);
    let value = match read::<u32>(to) {
        1 => played / w.frame as u64 * 1000 / w.rate as u64,
        2 => played / w.frame as u64,
        _ => {
            write(to, 4u32);
            played
        }
    };
    write(to + 4, value as u32);
    0
}
//= i32 waveOutSetVolume(i32, i32)
#[no_mangle]
pub extern "C" fn x_waveOutSetVolume(h: u32, volume: u32) -> i32 {
    // Of the device, by its number, is of all that are open on it.
    for (_, w) in waves().all.iter_mut().filter(|w| *w.0 == h || h == 0 || h == u32::MAX) {
        w.volume = volume;
        set_volume(w);
    }
    0
}
//= i32 waveOutGetVolume(i32, ptr)
#[no_mangle]
pub extern "C" fn x_waveOutGetVolume(h: u32, to: u32) -> i32 {
    write(to, wave(h).map_or(u32::MAX, |w| w.volume));
    0
}
//= i32 waveOutGetID(i32, ptr)
#[no_mangle]
pub extern "C" fn x_waveOutGetID(h: u32, to: u32) -> i32 {
    if wave(h).is_none() {
        return BAD_HANDLE;
    }
    write(to, 0u32);
    0
}
