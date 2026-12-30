//! Sound: a voice of DirectSound's plays a ring for each device, which the
//! thread of `winmm.rs` fills by calling the program or from what it queued.
//! Samples of every format are made into 16 bits for the ring.

use super::{fail, rwops};
use crate::core::{global, *};
use crate::dsound;
use crate::winmm::work;
use std::collections::{BTreeMap, VecDeque};

const U8: u16 = 0x0008;
const S16: u16 = 0x8010;
const S32: u16 = 0x8020;
const F32: u16 = 0x8120;

struct Device {
    voice: usize,
    format: u16,
    channels: u8,
    callback: u32,
    userdata: u32,
    queued: VecDeque<u8>,
    /// What the program writes into, and how much at once.
    buffer: u32,
    size: u32,
    /// The ring's bytes.
    length: u32,
    silence: u8,
    /// Bytes to keep ahead of what is heard.
    ahead: u64,
    heard: u64,
    written: u64,
    last: u32,
    paused: bool,
}

#[derive(Default)]
struct Audio {
    devices: BTreeMap<u32, Device>,
    /// `SDL_LockAudio`: the thread that holds it, and how often.
    lock: (u32, u32),
    streams: BTreeMap<u32, Stream>,
}

fn audio() -> &'static mut Audio {
    global!(AUDIO: Audio = Audio::default())
}

// ---- Samples -----------------------------------------------------------------

fn known(format: u16) -> bool {
    matches!(format, 0x0008 | 0x8008 | 0x0010 | 0x8010 | 0x1010 | 0x9010 | 0x8020 | 0x9020 | 0x8120 | 0x9120)
}

/// Samples of a format, from -1 to 1.
fn decode(data: &[u8], format: u16) -> Vec<f32> {
    let width = (format as usize & 0xff) / 8;
    let (signed, big, float) = (format & 0x8000 != 0, format & 0x1000 != 0, format & 0x100 != 0);
    data.chunks_exact(width.max(1))
        .map(|c| {
            let mut four = [0u8; 4];
            // The sample in the high bytes of a number of 32 bits.
            for (i, &b) in c.iter().enumerate() {
                four[if big { 3 - i } else { 4 - width + i }] = b;
            }
            let bits = u32::from_le_bytes(four);
            if float {
                f32::from_bits(bits)
            } else {
                let v = if signed { bits as i32 } else { (bits ^ 0x8000_0000) as i32 };
                v as f32 / 2_147_483_648.0
            }
        })
        .collect()
}

fn encode(samples: &[f32], format: u16) -> Vec<u8> {
    let width = (format as usize & 0xff) / 8;
    let (signed, big, float) = (format & 0x8000 != 0, format & 0x1000 != 0, format & 0x100 != 0);
    let mut out = Vec::with_capacity(samples.len() * width);
    for &s in samples {
        let bits = if float {
            s.to_bits()
        } else {
            let v = (s as f64 * 2_147_483_648.0).clamp(-2_147_483_648.0, 2_147_483_647.0) as i32 as u32;
            if signed {
                v
            } else {
                v ^ 0x8000_0000
            }
        };
        let four = bits.to_le_bytes();
        for i in 0..width {
            out.push(four[if big { 3 - i } else { 4 - width + i }]);
        }
    }
    out
}

/// The same sound in another number of channels.
fn remap(samples: &[f32], from: usize, to: usize) -> Vec<f32> {
    if from == to || from == 0 || to == 0 {
        return samples.to_vec();
    }
    let mut out = Vec::with_capacity(samples.len() / from * to);
    for frame in samples.chunks_exact(from) {
        for i in 0..to {
            out.push(match () {
                _ if to == 1 => frame.iter().sum::<f32>() / from as f32,
                _ if from == 1 && i < 2 => frame[0],
                _ => frame.get(i).copied().unwrap_or(0.0),
            });
        }
    }
    out
}

/// The same sound at another rate, in a straight line between samples.
fn resample(samples: &[f32], channels: usize, from: u32, to: u32) -> Vec<f32> {
    if from == to || channels == 0 || from == 0 || to == 0 {
        return samples.to_vec();
    }
    let frames = samples.len() / channels;
    let count = (frames as u64 * to as u64 / from as u64) as usize;
    let mut out = Vec::with_capacity(count * channels);
    for n in 0..count {
        let at = n as f64 * from as f64 / to as f64;
        let (i, part) = (at as usize, at.fract() as f32);
        for c in 0..channels {
            let a = samples[i * channels + c];
            let b = samples[(i + 1).min(frames - 1) * channels + c];
            out.push(a + (b - a) * part);
        }
    }
    out
}

#[derive(Clone, Copy)]
struct Kind {
    format: u16,
    channels: u8,
    rate: u32,
}

fn convert(data: &[u8], from: Kind, to: Kind) -> Vec<u8> {
    let samples = remap(&decode(data, from.format), from.channels as usize, to.channels as usize);
    encode(&resample(&samples, to.channels as usize, from.rate, to.rate), to.format)
}

// ---- Devices -----------------------------------------------------------------

/// Open a device as `desired` says, which is always what is obtained: what the
/// ring cannot play is converted on the way.
fn open(id: u32, desired: u32, obtained: u32) -> bool {
    let (mut rate, mut format): (u32, u16) = (read(desired), read(desired + 4));
    let (mut channels, mut samples): (u8, u16) = (read(desired + 6), read(desired + 8));
    if rate == 0 {
        rate = 22050;
    }
    if format == 0 {
        format = S16;
    }
    if channels == 0 {
        channels = 2;
    }
    if samples == 0 {
        samples = 1024;
    }
    if !known(format) || channels > 8 || !(1000..=192_000).contains(&rate) {
        fail("sound of that format cannot be played");
        return false;
    }
    let size = samples as u32 * channels as u32 * (format as u32 & 0xff) / 8;
    let silence = if format == U8 { 128u8 } else { 0 };
    let out = channels.min(2) as u32;
    let frame = 2 * out;
    let chunk = samples as u32 * frame;
    let ahead = (2 * chunk).max(rate / 12 * frame) as u64;
    let length = (rate * frame * 2).max(4 * chunk);
    let length = length - length % frame;
    let Some(voice) = dsound::ring(rate, out, length) else {
        fail("no voice is free");
        return false;
    };
    dsound::ring_bits(voice, 16);
    dsound::ring_set(voice, false, 1.0, 1.0);
    let (callback, userdata): (u32, u32) = (read(desired + 16), read(desired + 20));
    for to in [desired, obtained] {
        if to != 0 {
            write(to, rate);
            write(to + 4, format);
            write(to + 6, channels);
            write(to + 7, silence);
            write(to + 8, samples);
            write(to + 12, size);
        }
    }
    if obtained != 0 {
        write(obtained + 16, callback);
        write(obtained + 20, userdata);
    }
    let device = Device {
        voice,
        format,
        channels,
        callback,
        userdata,
        queued: VecDeque::new(),
        buffer: alloc(size),
        size,
        length,
        silence,
        ahead,
        heard: 0,
        written: 0,
        last: 0,
        paused: true,
    };
    audio().devices.insert(id, device);
    work();
    true
}

//= i32 SDL_OpenAudio(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_OpenAudio(desired: u32, obtained: u32) -> i32 {
    if audio().devices.contains_key(&1) {
        return fail("audio is open already");
    }
    if open(1, desired, obtained) {
        0
    } else {
        -1
    }
}

//= i32 SDL_OpenAudioDevice(ptr, i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_OpenAudioDevice(_name: u32, capture: i32, desired: u32, obtained: u32, _changes: i32) -> i32 {
    if capture != 0 {
        super::unsupported("recording");
        return 0;
    }
    let id = (2..).find(|i| !audio().devices.contains_key(i)).unwrap_or(2);
    if open(id, desired, obtained) {
        id as i32
    } else {
        0
    }
}

//= void SDL_PauseAudioDevice(i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_PauseAudioDevice(id: u32, pause: i32) {
    let Some(d) = audio().devices.get_mut(&id) else { return };
    d.paused = pause != 0;
    if d.paused {
        dsound::ring_set(d.voice, false, 1.0, 1.0);
    } else {
        // Write on from where the voice is.
        d.last = dsound::ring_at(d.voice).1 % d.length;
        (d.heard, d.written) = (d.last as u64, d.last as u64);
        dsound::ring_set(d.voice, true, 1.0, 1.0);
    }
    work();
}
//= void SDL_PauseAudio(i32)
#[no_mangle]
pub extern "C" fn x_SDL_PauseAudio(pause: i32) {
    x_SDL_PauseAudioDevice(1, pause);
}

//= void SDL_CloseAudioDevice(i32)
#[no_mangle]
pub extern "C" fn x_SDL_CloseAudioDevice(id: u32) {
    if let Some(d) = audio().devices.remove(&id) {
        dsound::ring_close(d.voice);
        free(d.buffer);
    }
}
//= void SDL_CloseAudio()
#[no_mangle]
pub extern "C" fn x_SDL_CloseAudio() {
    x_SDL_CloseAudioDevice(1);
}

//= i32 SDL_GetAudioDeviceStatus(i32)
#[no_mangle]
pub extern "C" fn x_SDL_GetAudioDeviceStatus(id: u32) -> i32 {
    audio().devices.get(&id).map_or(0, |d| if d.paused { 2 } else { 1 })
}
//= i32 SDL_GetAudioStatus()
#[no_mangle]
pub extern "C" fn x_SDL_GetAudioStatus() -> i32 {
    x_SDL_GetAudioDeviceStatus(1)
}

// One lock stands for every device's, as one thread runs at a time.
//= void SDL_LockAudio()
#[no_mangle]
pub extern "C" fn x_SDL_LockAudio() {
    let me = current().id;
    while audio().lock.1 != 0 && audio().lock.0 != me {
        wait(1.0);
    }
    audio().lock = (me, audio().lock.1 + 1);
}

//= void SDL_UnlockAudio()
#[no_mangle]
pub extern "C" fn x_SDL_UnlockAudio() {
    let lock = &mut audio().lock;
    if lock.0 == current().id && lock.1 != 0 {
        lock.1 -= 1;
        changed();
    }
}

//= void SDL_LockAudioDevice(i32)
#[no_mangle]
pub extern "C" fn x_SDL_LockAudioDevice(_id: u32) {
    x_SDL_LockAudio();
}
//= void SDL_UnlockAudioDevice(i32)
#[no_mangle]
pub extern "C" fn x_SDL_UnlockAudioDevice(_id: u32) {
    x_SDL_UnlockAudio();
}

//= i32 SDL_QueueAudio(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_QueueAudio(id: u32, data: u32, length: u32) -> i32 {
    let Some(d) = audio().devices.get_mut(&id) else { return fail("that is no audio device") };
    if d.callback != 0 {
        return fail("a device with a callback takes no queued sound");
    }
    d.queued.extend(bytes(data, length).iter());
    0
}
//= i32 SDL_DequeueAudio(i32, ptr, i32) => 0
//= i32 SDL_GetQueuedAudioSize(i32)
#[no_mangle]
pub extern "C" fn x_SDL_GetQueuedAudioSize(id: u32) -> i32 {
    audio().devices.get(&id).map_or(0, |d| d.queued.len() as i32)
}
//= void SDL_ClearQueuedAudio(i32)
#[no_mangle]
pub extern "C" fn x_SDL_ClearQueuedAudio(id: u32) {
    if let Some(d) = audio().devices.get_mut(&id) {
        d.queued.clear();
    }
}

/// Fill the ring of one device as far as it wants to be; returns how long that
/// can wait.
fn feed(id: u32) -> f64 {
    loop {
        let Some(d) = audio().devices.get_mut(&id) else { return f64::INFINITY };
        if d.paused {
            return 50.0;
        }
        let at = dsound::ring_at(d.voice).1 % d.length;
        d.heard += ((at + d.length - d.last) % d.length) as u64;
        d.last = at;
        d.written = d.written.max(d.heard);
        if d.written >= d.heard + d.ahead {
            return 10.0;
        }
        if audio().lock.1 != 0 {
            return 2.0;
        }
        let Some(d) = audio().devices.get_mut(&id) else { continue };
        let (callback, userdata, buffer, size) = (d.callback, d.userdata, d.buffer, d.size);
        bytes(buffer, size).fill(d.silence);
        if callback != 0 {
            x_SDL_LockAudio();
            call(callback, &[userdata, buffer, size]);
            x_SDL_UnlockAudio();
        } else {
            let n = d.queued.len().min(size as usize);
            for (to, from) in bytes(buffer, n as u32).iter_mut().zip(d.queued.drain(..n)) {
                *to = from;
            }
        }
        // The call may have closed it.
        let Some(d) = audio().devices.get_mut(&id).filter(|d| d.buffer == buffer && !d.paused) else { continue };
        let chunk = bytes(buffer, size);
        let made;
        let out: &[u8] = if d.format == S16 && d.channels <= 2 {
            chunk
        } else {
            let kind = |format, channels| Kind { format, channels, rate: 1 };
            made = convert(chunk, kind(d.format, d.channels), kind(S16, d.channels.min(2)));
            &made
        };
        let data = dsound::ring_at(d.voice).0;
        let mut done = 0;
        while done < out.len() {
            let to = (d.written % d.length as u64) as u32;
            let n = (out.len() - done).min((d.length - to) as usize);
            bytes(data + to, n as u32).copy_from_slice(&out[done..done + n]);
            done += n;
            d.written += n as u64;
        }
    }
}

/// Call for the sound that is due; returns how long that can wait.
pub fn play() -> f64 {
    let ids: Vec<u32> = audio().devices.keys().copied().collect();
    let sound = ids.into_iter().map(feed).fold(f64::INFINITY, f64::min);
    sound.min(super::thread::timers())
}

// ---- Drivers -----------------------------------------------------------------

//= i32 SDL_AudioInit(ptr) => 0
//= void SDL_AudioQuit()
#[no_mangle]
pub extern "C" fn x_SDL_AudioQuit() {
    for id in audio().devices.keys().copied().collect::<Vec<_>>() {
        x_SDL_CloseAudioDevice(id);
    }
}
//= i32 SDL_GetNumAudioDrivers() => 1
//= ptr SDL_GetAudioDriver(i32)
#[no_mangle]
pub extern "C" fn x_SDL_GetAudioDriver(index: i32) -> u32 {
    if index == 0 {
        super::constant("directsound")
    } else {
        0
    }
}
//= ptr SDL_GetCurrentAudioDriver()
#[no_mangle]
pub extern "C" fn x_SDL_GetCurrentAudioDriver() -> u32 {
    super::constant("directsound")
}
//= i32 SDL_GetNumAudioDevices(i32)
#[no_mangle]
pub extern "C" fn x_SDL_GetNumAudioDevices(capture: i32) -> i32 {
    (capture == 0) as i32
}
//= ptr SDL_GetAudioDeviceName(i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_GetAudioDeviceName(index: i32, capture: i32) -> u32 {
    if index == 0 && capture == 0 {
        super::constant("Browser")
    } else {
        0
    }
}

// ---- Mixing and converting ---------------------------------------------------

//= void SDL_MixAudioFormat(ptr, ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_MixAudioFormat(to: u32, from: u32, format: u32, length: u32, volume: i32) {
    let format = format as u16;
    if !known(format) || volume == 0 {
        return;
    }
    let loud = volume.clamp(0, 128) as f32 / 128.0;
    let limit = if format & 0x100 != 0 { f32::MAX } else { 1.0 };
    let mixed: Vec<f32> = decode(bytes(to, length), format)
        .iter()
        .zip(decode(bytes(from, length), format))
        .map(|(a, b)| (a + b * loud).clamp(-limit, limit))
        .collect();
    let out = encode(&mixed, format);
    bytes(to, out.len() as u32).copy_from_slice(&out);
}
/// Mixes in the format of the device that `SDL_OpenAudio` opened.
//= void SDL_MixAudio(ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_MixAudio(to: u32, from: u32, length: u32, volume: i32) {
    let format = audio().devices.get(&1).map_or(S16, |d| d.format);
    x_SDL_MixAudioFormat(to, from, format as u32, length, volume);
}

// An `SDL_AudioCVT`. What to do is kept where SDL keeps its filters.
const CVT_FILTERS: u32 = 40;

//= i32 SDL_BuildAudioCVT(ptr, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_BuildAudioCVT(
    cvt: u32,
    from_format: u32,
    from_channels: u32,
    from_rate: u32,
    to_format: u32,
    to_channels: u32,
    to_rate: u32,
) -> i32 {
    let (from_format, to_format) = (from_format as u16, to_format as u16);
    let (a, b) = (from_channels & 255, to_channels & 255);
    if cvt == 0 || !known(from_format) || !known(to_format) || a == 0 || b == 0 || from_rate == 0 || to_rate == 0 {
        return fail("those formats cannot be converted");
    }
    bytes(cvt, 84).fill(0);
    let needed = from_format != to_format || a != b || from_rate != to_rate;
    let wide = |f: u16| f as u32 & 0xff;
    let ratio = (wide(to_format) * b) as f64 * to_rate as f64 / ((wide(from_format) * a) as f64 * from_rate as f64);
    write(cvt, needed as i32);
    write(cvt + 4, from_format);
    write(cvt + 6, to_format);
    write(cvt + 8, to_rate as f64 / from_rate as f64);
    write(cvt + 28, (ratio.ceil() as i32).max(1));
    write(cvt + 32, ratio);
    for (i, v) in [a, from_rate, b, to_rate].into_iter().enumerate() {
        write(cvt + CVT_FILTERS + 4 * i as u32, v);
    }
    needed as i32
}

//= i32 SDL_ConvertAudio(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_ConvertAudio(cvt: u32) -> i32 {
    let (buffer, length): (u32, u32) = (read(cvt + 16), read(cvt + 20));
    if buffer == 0 {
        return fail("there is no sound to convert");
    }
    let at = |i: u32| read::<u32>(cvt + CVT_FILTERS + 4 * i);
    let out = if read::<i32>(cvt) == 0 {
        bytes(buffer, length).to_vec()
    } else {
        let from = Kind { format: read(cvt + 4), channels: at(0) as u8, rate: at(1) };
        let to = Kind { format: read(cvt + 6), channels: at(2) as u8, rate: at(3) };
        convert(bytes(buffer, length), from, to)
    };
    bytes(buffer, out.len() as u32).copy_from_slice(&out);
    write(cvt + 24, out.len() as i32);
    0
}

// ---- Streams that convert ----------------------------------------------------

struct Stream {
    from: Kind,
    to: Kind,
    /// Bytes that do not yet make a whole frame.
    held: Vec<u8>,
    ready: VecDeque<u8>,
}

//= ptr SDL_NewAudioStream(i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_NewAudioStream(
    from_format: u32,
    from_channels: u32,
    from_rate: u32,
    to_format: u32,
    to_channels: u32,
    to_rate: u32,
) -> u32 {
    let from = Kind { format: from_format as u16, channels: from_channels as u8, rate: from_rate };
    let to = Kind { format: to_format as u16, channels: to_channels as u8, rate: to_rate };
    let good = |k: Kind| known(k.format) && k.channels > 0 && k.rate > 0;
    if !good(from) || !good(to) {
        fail("those formats cannot be converted");
        return 0;
    }
    let handle = alloc(4);
    audio().streams.insert(handle, Stream { from, to, held: Vec::new(), ready: VecDeque::new() });
    handle
}
//= i32 SDL_AudioStreamPut(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_AudioStreamPut(stream: u32, data: u32, length: u32) -> i32 {
    let Some(s) = audio().streams.get_mut(&stream) else { return fail("that is no audio stream") };
    s.held.extend_from_slice(bytes(data, length));
    let frame = (s.from.format as usize & 0xff) / 8 * s.from.channels as usize;
    let whole = s.held.len() / frame * frame;
    let out = convert(&s.held[..whole], s.from, s.to);
    s.held.drain(..whole);
    s.ready.extend(out);
    0
}
//= i32 SDL_AudioStreamGet(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_AudioStreamGet(stream: u32, to: u32, length: u32) -> i32 {
    let Some(s) = audio().streams.get_mut(&stream) else { return fail("that is no audio stream") };
    let n = s.ready.len().min(length as usize);
    for (to, from) in bytes(to, n as u32).iter_mut().zip(s.ready.drain(..n)) {
        *to = from;
    }
    n as i32
}
//= i32 SDL_AudioStreamAvailable(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_AudioStreamAvailable(stream: u32) -> i32 {
    audio().streams.get(&stream).map_or(0, |s| s.ready.len() as i32)
}
/// Every whole frame is converted as it is put.
//= i32 SDL_AudioStreamFlush(ptr) => 0
//= void SDL_AudioStreamClear(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_AudioStreamClear(stream: u32) {
    if let Some(s) = audio().streams.get_mut(&stream) {
        s.held.clear();
        s.ready.clear();
    }
}
//= void SDL_FreeAudioStream(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_FreeAudioStream(stream: u32) {
    if audio().streams.remove(&stream).is_some() {
        free(stream);
    }
}

// ---- WAV files ---------------------------------------------------------------

const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107,
    118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963,
    1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894,
    6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794,
    32767,
];

/// Microsoft's ADPCM: blocks that begin with two samples of each channel.
fn ms_adpcm(data: &[u8], channels: usize, align: usize) -> Vec<u8> {
    const ADAPT: [i32; 16] = [230, 230, 230, 230, 307, 409, 512, 614, 768, 614, 512, 409, 307, 230, 230, 230];
    const FIRST: [(i32, i32); 7] = [(256, 0), (512, -256), (0, 0), (192, 64), (240, 0), (460, -208), (392, -232)];
    let mut out = Vec::new();
    for block in data.chunks(align) {
        if block.len() < 7 * channels {
            break;
        }
        let two = |at: usize| i16::from_le_bytes([block[at], block[at + 1]]) as i32;
        let mut state: Vec<((i32, i32), i32, i32, i32)> = (0..channels)
            .map(|c| {
                let coefficients = FIRST[(block[c] as usize).min(6)];
                let delta = two(channels + 2 * c);
                (coefficients, delta, two(3 * channels + 2 * c), two(5 * channels + 2 * c))
            })
            .collect();
        for older in [true, false] {
            for s in &state {
                out.extend((if older { s.3 } else { s.2 } as i16).to_le_bytes());
            }
        }
        let nibbles = block[7 * channels..].iter().flat_map(|&b| [b >> 4, b & 15]);
        for (n, nibble) in nibbles.enumerate() {
            let (k, delta, one, two) = &mut state[n % channels];
            let signed = if nibble > 7 { nibble as i32 - 16 } else { nibble as i32 };
            let v = ((*one * k.0 + *two * k.1) / 256 + signed * *delta).clamp(-32768, 32767);
            (*two, *one) = (*one, v);
            *delta = (ADAPT[nibble as usize] * *delta / 256).max(16);
            out.extend((v as i16).to_le_bytes());
        }
    }
    out
}

/// IMA's ADPCM: each channel's nibbles come in words of four bytes.
fn ima_adpcm(data: &[u8], channels: usize, align: usize) -> Vec<u8> {
    const INDEX: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];
    let mut out = Vec::new();
    for block in data.chunks(align) {
        if block.len() < 4 * channels {
            break;
        }
        let words = (block.len() - 4 * channels) / (4 * channels);
        let mut samples = vec![0i16; (1 + 8 * words) * channels];
        for c in 0..channels {
            let mut value = i16::from_le_bytes([block[4 * c], block[4 * c + 1]]) as i32;
            let mut index = (block[4 * c + 2] as i32).min(88);
            samples[c] = value as i16;
            for w in 0..words {
                let at = 4 * channels * (1 + w) + 4 * c;
                for (n, nibble) in block[at..at + 4].iter().flat_map(|&b| [b & 15, b >> 4]).enumerate() {
                    let step = STEPS[index as usize];
                    let mut change = step >> 3;
                    for (bit, part) in [(4, step), (2, step >> 1), (1, step >> 2)] {
                        if nibble & bit != 0 {
                            change += part;
                        }
                    }
                    value = (value + if nibble & 8 != 0 { -change } else { change }).clamp(-32768, 32767);
                    index = (index + INDEX[nibble as usize & 7]).clamp(0, 88);
                    samples[(1 + 8 * w + n) * channels + c] = value as i16;
                }
            }
        }
        out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    }
    out
}

/// A-law and mu-law: a byte for a sample.
fn companded(data: &[u8], mu: bool) -> Vec<u8> {
    data.iter()
        .flat_map(|&b| {
            let v = if mu {
                let b = !b;
                let v = (((b as i32 & 15) << 3) + 0x84 << (b >> 4 & 7)) - 0x84;
                if b & 0x80 != 0 {
                    -v
                } else {
                    v
                }
            } else {
                let b = b ^ 0x55;
                let (exponent, mantissa) = ((b >> 4 & 7) as i32, ((b as i32 & 15) << 4) + 8);
                let v = if exponent == 0 { mantissa } else { (mantissa + 0x100) << (exponent - 1) };
                if b & 0x80 != 0 {
                    v
                } else {
                    -v
                }
            };
            (v as i16).to_le_bytes()
        })
        .collect()
}

/// A WAV file's rate, format, channels and samples.
fn wav(file: &[u8]) -> Option<(Kind, Vec<u8>)> {
    if file.get(..4)? != b"RIFF" || file.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut at, mut header, mut data) = (12, None, None);
    while at + 8 <= file.len() {
        let length = u32::from_le_bytes(file[at + 4..at + 8].try_into().ok()?) as usize;
        let body = &file[at + 8..file.len().min((at + 8).saturating_add(length))];
        match &file[at..at + 4] {
            b"fmt " => header = Some(body),
            b"data" => data = Some(body),
            _ => {}
        }
        at = (at + 8).saturating_add(length + (length & 1));
    }
    let (header, data) = (header?, data?);
    let word = |i: usize| Some(u16::from_le_bytes(header.get(i..i + 2)?.try_into().ok()?));
    let mut tag = word(0)?;
    let channels = word(2)? as usize;
    let rate = u32::from_le_bytes(header.get(4..8)?.try_into().ok()?);
    let (align, bits) = (word(12)? as usize, word(14)?);
    // The extensible form says its tag further on.
    if tag == 0xfffe {
        tag = word(24)?;
    }
    if channels == 0 || channels > 8 || align == 0 {
        return None;
    }
    let (format, samples) = match (tag, bits) {
        (1, 8) => (U8, data.to_vec()),
        (1, 16) => (S16, data.to_vec()),
        (1, 24) => (S32, data.chunks_exact(3).flat_map(|c| [0, c[0], c[1], c[2]]).collect()),
        (1, 32) => (S32, data.to_vec()),
        (3, 32) => (F32, data.to_vec()),
        (2, 4) => (S16, ms_adpcm(data, channels, align)),
        (17, 4) => (S16, ima_adpcm(data, channels, align)),
        (6, 8) => (S16, companded(data, false)),
        (7, 8) => (S16, companded(data, true)),
        _ => return None,
    };
    Some((Kind { format, channels: channels as u8, rate }, samples))
}

//= ptr SDL_LoadWAV_RW(ptr, i32, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_LoadWAV_RW(rw: u32, close: i32, spec: u32, buffer: u32, length: u32) -> u32 {
    if rw == 0 {
        return 0;
    }
    let file = rwops::rest(rw);
    if close != 0 {
        rwops::rw_close(rw);
    }
    let Some((kind, samples)) = wav(&file) else {
        fail("that is no WAV file that can be read");
        return 0;
    };
    if spec == 0 || buffer == 0 || length == 0 {
        fail("there is nowhere to put the sound");
        return 0;
    }
    let data = super::copy(&samples);
    bytes(spec, 24).fill(0);
    write(spec, kind.rate);
    write(spec + 4, kind.format);
    write(spec + 6, kind.channels);
    write(spec + 7, if kind.format == U8 { 128u8 } else { 0 });
    write(spec + 8, 4096u16);
    write(buffer, data);
    write(length, samples.len() as u32);
    spec
}

//= void SDL_FreeWAV(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_FreeWAV(buffer: u32) {
    if buffer != 0 {
        free(buffer);
    }
}

// ---- Later additions ---------------------------------------------------------

/// The `SDL_AudioSpec` of what is played without conversion.
fn native(spec: u32) {
    bytes(spec, 24).fill(0);
    write(spec, 48000u32);
    write(spec + 4, S16);
    write(spec + 6, 2u8);
    write(spec + 8, 1024u16);
}
//= i32 SDL_GetAudioDeviceSpec(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetAudioDeviceSpec(index: i32, capture: i32, spec: u32) -> i32 {
    if index != 0 || capture != 0 || spec == 0 {
        return fail("there is no such audio device");
    }
    native(spec);
    0
}
//= i32 SDL_GetDefaultAudioInfo(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_GetDefaultAudioInfo(name: u32, spec: u32, capture: i32) -> i32 {
    if capture != 0 || spec == 0 {
        return super::unsupported("recording");
    }
    put(name, super::copy(b"Browser"));
    native(spec);
    0
}
