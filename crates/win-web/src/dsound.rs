//! DirectSound 8. The sound data stays in the program's memory, where the
//! page's audio thread reads it and writes back how far it has played.

use crate::com;
use crate::core::{global, *};
use crate::host::{self, log};
use std::collections::BTreeMap;

const VOICES: usize = 512;

/// What the audio thread reads; see `audio.js`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Voice {
    playing: u32,
    data: u32,
    length: u32,
    rate: u32,
    channels: u32,
    bits: u32,
    looping: u32,
    left: f32,
    right: f32,
    /// The byte to play next: the audio thread's, but for a seek.
    position: u32,
    seek: u32,
}

const SILENT: Voice = Voice {
    playing: 0,
    data: 0,
    length: 0,
    rate: 44100,
    channels: 2,
    bits: 16,
    looping: 0,
    left: 1.0,
    right: 1.0,
    position: 0,
    seek: 0,
};

static mut TABLE: [Voice; VOICES] = [SILENT; VOICES];

struct Buffer {
    voice: Option<usize>,
    primary: bool,
    volume: i32,
    pan: i32,
    rate: u32,
    position: [f32; 3],
    least: f32,
    most: f32,
    space: u32,
    /// 0 for a place in the world, 1 from the listener, 2 for nowhere.
    mode: u32,
    velocity: [f32; 3],
    format: (u32, u32, u32),
}

struct Sound {
    buffers: BTreeMap<u32, Buffer>,
    spaces: BTreeMap<u32, u32>,
    at: [f32; 3],
    front: [f32; 3],
    top: [f32; 3],
    listener: u32,
    mixing: bool,
}

fn sound() -> &'static mut Sound {
    global!(SOUND: Sound = Sound {
        buffers: BTreeMap::new(),
        spaces: BTreeMap::new(),
        at: [0.0; 3],
        front: [0.0, 0.0, 1.0],
        top: [0.0, 1.0, 0.0],
        listener: 0,
        mixing: false,
    })
}

fn voice(i: usize) -> &'static mut Voice {
    unsafe { &mut *std::ptr::addr_of_mut!(TABLE).cast::<Voice>().add(i) }
}

fn buffer(this: u32) -> &'static mut Buffer {
    let this = sound().spaces.get(&this).copied().unwrap_or(this);
    sound().buffers.get_mut(&this).unwrap_or_else(|| die("binlift: not a sound buffer"))
}

/// The object whose references those of `object` are: a buffer's interface in
/// space has none of its own.
pub fn counted(object: u32) -> u32 {
    sound().spaces.get(&object).copied().unwrap_or(object)
}

/// The last reference to `object` is gone: if it is a buffer, its voice and,
/// unless a duplicate still plays them, its samples are free again.
pub fn released(object: u32) {
    let Some(i) = sound().buffers.get_mut(&object).and_then(|b| b.voice.take()) else { return };
    let (data, seek) = (voice(i).data, voice(i).seek);
    // The count of seeks goes on, so that the mixer starts the next anew.
    *voice(i) = Voice { seek: seek.wrapping_add(1), ..SILENT };
    if (0..VOICES).all(|n| voice(n).data != data) {
        free(data);
    }
}

/// A voice that no buffer has, silent.
fn unused() -> Option<usize> {
    let i = (0..VOICES).find(|&i| voice(i).data == 0);
    if i.is_none() {
        log("binlift: all the voices are taken, so there is no new sound buffer");
    }
    i
}

/// Hundredths of a decibel to a gain.
fn gain(hundredths: i32) -> f32 {
    if hundredths <= -10000 {
        0.0
    } else {
        10f32.powf(hundredths as f32 / 2000.0)
    }
}

fn mix(b: &Buffer) {
    let Some(i) = b.voice else { return };
    let mut left = gain(b.volume) * gain(-b.pan.max(0));
    let mut right = gain(b.volume) * gain(b.pan.min(0));
    if b.space != 0 && b.mode != 2 {
        let s = sound();
        let to: Vec<f32> = (0..3).map(|i| b.position[i] - if b.mode == 1 { 0.0 } else { s.at[i] }).collect();
        let distance = to.iter().map(|v| v * v).sum::<f32>().sqrt();
        let near = b.least.max(0.001) / distance.clamp(b.least.max(0.001), b.most.max(b.least.max(0.001)));
        let (f, t) = (s.front, s.top);
        let side = [t[1] * f[2] - t[2] * f[1], t[2] * f[0] - t[0] * f[2], t[0] * f[1] - t[1] * f[0]];
        let across = if distance > 0.0 { (0..3).map(|i| to[i] * side[i]).sum::<f32>() / distance } else { 0.0 };
        left *= near * (1.0 - across.max(0.0) * 0.7);
        right *= near * (1.0 + across.min(0.0) * 0.7);
    }
    let v = voice(i);
    v.left = left;
    v.right = right;
    v.rate = b.rate;
}

fn mix_all() {
    sound().buffers.values().filter(|b| b.space != 0).for_each(mix);
}

fn new_buffer(primary: bool) -> u32 {
    let object = com::create("IDirectSoundBuffer8");
    let b = Buffer {
        voice: None,
        primary,
        volume: 0,
        pan: 0,
        rate: 44100,
        position: [0.0; 3],
        least: 1.0,
        most: 1e9,
        space: 0,
        mode: 0,
        velocity: [0.0; 3],
        format: (2, 44100, 16),
    };
    sound().buffers.insert(object, b);
    object
}

//= i32 DirectSoundCreate8|DirectSoundCreate(ptr, ptr, ptr) = x_DirectSoundCreate8
#[no_mangle]
pub extern "C" fn x_DirectSoundCreate8(_device: u32, to: u32, _outer: u32) -> i32 {
    write(to, device());
    0
}
/// Have the page mix, if it does not yet.
fn begin_mixing() {
    if !std::mem::replace(&mut sound().mixing, true) {
        unsafe { host::blw_audio(std::ptr::addr_of!(TABLE).cast(), VOICES) };
    }
}
/// A new device.
pub fn device() -> u32 {
    begin_mixing();
    com::create("IDirectSound8")
}
/// A voice of the runtime's own that plays a ring of 16-bit sound for ever.
pub fn ring(rate: u32, channels: u32, length: u32) -> Option<usize> {
    begin_mixing();
    let i = unused()?;
    let v = voice(i);
    *v = Voice { data: alloc(length), length, rate, channels, looping: 1, seek: v.seek, ..SILENT };
    v.playing = 1;
    Some(i)
}
/// Have a ring hold samples of so many bits.
pub fn ring_bits(i: usize, bits: u32) {
    let v = voice(i);
    v.bits = bits;
    if bits == 8 {
        bytes(v.data, v.length).fill(128);
    }
}
pub fn ring_set(i: usize, playing: bool, left: f32, right: f32) {
    let v = voice(i);
    (v.playing, v.left, v.right) = (playing as u32, left, right);
}
pub fn ring_close(i: usize) {
    let (data, seek) = (voice(i).data, voice(i).seek);
    *voice(i) = Voice { seek: seek.wrapping_add(1), ..SILENT };
    free(data);
}

/// One device, which is the primary one: its name and that of no driver.
fn enumerate(callback: u32, context: u32, wide: bool) -> i32 {
    let text = |s: &str| {
        let at = alloc(64);
        let out: Vec<u8> =
            if wide { s.encode_utf16().flat_map(u16::to_le_bytes).collect() } else { s.as_bytes().to_vec() };
        bytes(at, out.len() as u32).copy_from_slice(&out);
        at
    };
    let (name, driver) = (text("Primary Sound Driver"), text(""));
    call(callback, &[0, name, driver, context]);
    free(name);
    free(driver);
    0
}
//= i32 DirectSoundEnumerateA(i32, i32)
#[no_mangle]
pub extern "C" fn x_DirectSoundEnumerateA(callback: u32, context: u32) -> i32 {
    enumerate(callback, context, false)
}
//= i32 DirectSoundEnumerateW(i32, i32)
#[no_mangle]
pub extern "C" fn x_DirectSoundEnumerateW(callback: u32, context: u32) -> i32 {
    enumerate(callback, context, true)
}
/// Where its data is, and how far it is heard.
pub fn ring_at(i: usize) -> (u32, u32) {
    (voice(i).data, unsafe { std::ptr::read_volatile(&voice(i).position) })
}
//= i32 IDirectSound8_Compact(ptr) => 0
//= i32 IDirectSound8_Initialize(ptr, ptr) => 0
//= i32 IDirectSound8_GetSpeakerConfig(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSound8_GetSpeakerConfig(_this: u32, to: u32) -> i32 {
    // Stereo.
    write(to, 4u32);
    0
}
//= i32 IDirectSound8_VerifyCertification(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSound8_VerifyCertification(_this: u32, to: u32) -> i32 {
    write(to, 1u32);
    0
}
//= i32 IDirectSound8_SetCooperativeLevel(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirectSound8_SetCooperativeLevel(_this: u32, _window: u32, _level: u32) -> i32 {
    0
}
//= i32 IDirectSound8_GetCaps(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSound8_GetCaps(_this: u32, to: u32) -> i32 {
    let size = read::<u32>(to);
    bytes(to + 4, size.saturating_sub(4)).fill(0);
    // Rates, and mixing in hardware for as many voices as there are.
    for (at, v) in
        [(4, 0xf5f), (8, 100), (12, 200_000), (16, 1), (20, VOICES as u32), (24, VOICES as u32), (28, VOICES as u32)]
    {
        write(to + at, v);
    }
    0
}
//= i32 IDirectSound8_SetSpeakerConfig(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirectSound8_SetSpeakerConfig(_this: u32, _config: u32) -> i32 {
    0
}
//= i32 IDirectSound8_CreateSoundBuffer(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSound8_CreateSoundBuffer(_this: u32, description: u32, to: u32, _outer: u32) -> i32 {
    let (flags, length, format) =
        (read::<u32>(description + 4), read::<u32>(description + 8), read::<u32>(description + 16));
    let object = new_buffer(flags & 1 != 0);
    if flags & 1 == 0 {
        let Some(i) = unused() else { return 0x8878_000au32 as i32 };
        let v = voice(i);
        *v = Voice { seek: v.seek, ..SILENT };
        v.data = alloc(length);
        v.length = length;
        v.channels = read::<u16>(format + 2) as u32;
        v.rate = read(format + 4);
        v.bits = read::<u16>(format + 14) as u32;
        // Eight-bit silence is in the middle.
        if v.bits == 8 {
            bytes(v.data, length).fill(128);
        }
        let b = buffer(object);
        b.voice = Some(i);
        b.rate = v.rate;
        b.format = (v.channels, v.rate, v.bits);
    }
    write(to, object);
    0
}
//= i32 IDirectSound8_DuplicateSoundBuffer(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSound8_DuplicateSoundBuffer(_this: u32, of: u32, to: u32) -> i32 {
    let Some(from) = buffer(of).voice else { return 0x8007_0057u32 as i32 };
    let Some(i) = unused() else { return 0x8878_000au32 as i32 };
    *voice(i) = Voice { playing: 0, position: 0, seek: voice(i).seek, ..*voice(from) };
    let object = new_buffer(false);
    let (volume, pan, rate, format) = (buffer(of).volume, buffer(of).pan, buffer(of).rate, buffer(of).format);
    let b = buffer(object);
    (b.voice, b.volume, b.pan, b.rate, b.format) = (Some(i), volume, pan, rate, format);
    mix(b);
    write(to, object);
    0
}

//= i32 IDirectSoundBuffer8_SetFormat(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSoundBuffer8_SetFormat(this: u32, format: u32) -> i32 {
    // Only the primary buffer's can be set, which has no samples: it is kept.
    if !buffer(this).primary {
        return 0x8878_0032u32 as i32;
    }
    buffer(this).format = (read::<u16>(format + 2) as u32, read(format + 4), read::<u16>(format + 14) as u32);
    0
}
//= i32 IDirectSoundBuffer8_GetFormat(ptr, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSoundBuffer8_GetFormat(this: u32, to: u32, room: u32, size: u32) -> i32 {
    let (channels, rate, bits) = buffer(this).format;
    let align = channels * bits / 8;
    let fields = [1 | channels << 16, rate, rate * align, align | bits << 16, 0];
    let all: Vec<u8> = fields.iter().flat_map(|v| v.to_le_bytes()).take(18).collect();
    if to != 0 {
        let n = room.min(18);
        bytes(to, n).copy_from_slice(&all[..n as usize]);
    }
    put(size, 18u32);
    0
}
//= i32 IDirectSoundBuffer8_GetPan(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSoundBuffer8_GetPan(this: u32, to: u32) -> i32 {
    write(to, buffer(this).pan);
    0
}
//= i32 IDirectSoundBuffer8_Initialize(ptr, ptr, ptr) => 0
// There are no effects.
//= i32 IDirectSoundBuffer8_SetFX(ptr, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSoundBuffer8_SetFX(_this: u32, count: u32, _effects: u32, _results: u32) -> i32 {
    if count == 0 {
        0
    } else {
        0x8000_4001u32 as i32
    }
}
//= i32 IDirectSoundBuffer8_AcquireResources(ptr, i32, i32, ptr) => 0
//= i32 IDirectSoundBuffer8_GetObjectInPath(ptr, ptr, i32, ptr, ptr) => -2147467262
//= i32 IDirectSoundBuffer8_GetCaps(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSoundBuffer8_GetCaps(this: u32, to: u32) -> i32 {
    let b = buffer(this);
    let length = b.voice.map_or(0, |i| voice(i).length);
    for (at, v) in [(4, if b.primary { 1 } else { 8 }), (8, length), (12, 0), (16, 0)] {
        write(to + at, v);
    }
    0
}
//= i32 IDirectSoundBuffer8_Lock(ptr, i32, i32, ptr, ptr, ptr, ptr, i32)
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn x_IDirectSoundBuffer8_Lock(
    this: u32,
    offset: u32,
    size: u32,
    first: u32,
    first_size: u32,
    second: u32,
    second_size: u32,
    flags: u32,
) -> i32 {
    let Some(i) = buffer(this).voice else { return 0x8878_0032u32 as i32 };
    let v = *voice(i);
    let offset = if flags & 1 != 0 { v.position } else { offset % v.length.max(1) };
    let size = if flags & 2 != 0 { v.length } else { size.min(v.length) };
    let one = size.min(v.length - offset);
    write(first, v.data + offset);
    write(first_size, one);
    put(second, if size > one { v.data } else { 0 });
    put(second_size, size - one);
    0
}
//= i32 IDirectSoundBuffer8_Unlock(ptr, ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirectSoundBuffer8_Unlock(_this: u32, _first: u32, _n: u32, _second: u32, _m: u32) -> i32 {
    0
}
//= i32 IDirectSoundBuffer8_Play(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirectSoundBuffer8_Play(this: u32, _r: u32, _priority: u32, flags: u32) -> i32 {
    if let Some(i) = buffer(this).voice {
        mix(buffer(this));
        let v = voice(i);
        v.looping = flags & 1;
        v.playing = 1;
    }
    0
}
//= i32 IDirectSoundBuffer8_Stop(ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSoundBuffer8_Stop(this: u32) -> i32 {
    if let Some(i) = buffer(this).voice {
        voice(i).playing = 0;
    }
    0
}
//= i32 IDirectSoundBuffer8_Restore(ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSoundBuffer8_Restore(_this: u32) -> i32 {
    0
}
//= i32 IDirectSoundBuffer8_SetCurrentPosition(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirectSoundBuffer8_SetCurrentPosition(this: u32, to: u32) -> i32 {
    if let Some(i) = buffer(this).voice {
        let v = voice(i);
        v.position = to % v.length.max(1);
        v.seek = v.seek.wrapping_add(1);
    }
    0
}
//= i32 IDirectSoundBuffer8_GetCurrentPosition(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSoundBuffer8_GetCurrentPosition(this: u32, play: u32, write_at: u32) -> i32 {
    let (at, length) = match buffer(this).voice {
        Some(i) => (unsafe { std::ptr::read_volatile(&voice(i).position) }, voice(i).length),
        None => (0, 1),
    };
    put(play, at);
    put(write_at, (at + 4096) % length.max(1));
    0
}
//= i32 IDirectSoundBuffer8_GetStatus(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSoundBuffer8_GetStatus(this: u32, to: u32) -> i32 {
    let status = buffer(this).voice.map_or(0, |i| {
        let v = voice(i);
        let playing = unsafe { std::ptr::read_volatile(&v.playing) };
        if playing != 0 {
            1 | v.looping * 4
        } else {
            0
        }
    });
    write(to, status);
    0
}
//= i32 IDirectSoundBuffer8_SetVolume(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirectSoundBuffer8_SetVolume(this: u32, to: i32) -> i32 {
    let b = buffer(this);
    b.volume = to;
    mix(b);
    0
}
//= i32 IDirectSoundBuffer8_GetVolume(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSoundBuffer8_GetVolume(this: u32, to: u32) -> i32 {
    write(to, buffer(this).volume);
    0
}
//= i32 IDirectSoundBuffer8_SetPan(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirectSoundBuffer8_SetPan(this: u32, to: i32) -> i32 {
    let b = buffer(this);
    b.pan = to;
    mix(b);
    0
}
//= i32 IDirectSoundBuffer8_SetFrequency(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirectSoundBuffer8_SetFrequency(this: u32, to: u32) -> i32 {
    let b = buffer(this);
    if b.voice.is_some() {
        b.rate = if to == 0 { b.format.1 } else { to };
        mix(b);
    }
    0
}
//= i32 IDirectSoundBuffer8_GetFrequency(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSoundBuffer8_GetFrequency(this: u32, to: u32) -> i32 {
    write(to, buffer(this).rate);
    0
}

// ---- Sound in space -----------------------------------------------------------

/// The interface that places a buffer in space.
pub fn space(of: u32) -> u32 {
    if buffer(of).space == 0 {
        let object = com::create("IDirectSound3DBuffer");
        sound().spaces.insert(object, of);
        buffer(of).space = object;
        mix(buffer(of));
    }
    buffer(of).space
}

pub fn listener() -> u32 {
    if sound().listener == 0 {
        sound().listener = com::create("IDirectSound3DListener");
    }
    sound().listener
}

//= i32 IDirectSound3DBuffer_SetPosition(ptr, float, float, float, i32)
#[no_mangle]
pub extern "C" fn x_IDirectSound3DBuffer_SetPosition(this: u32, x: f32, y: f32, z: f32, _when: u32) -> i32 {
    let b = buffer(this);
    b.position = [x, y, z];
    mix(b);
    0
}
//= i32 IDirectSound3DBuffer_SetMinDistance(ptr, float, i32)
#[no_mangle]
pub extern "C" fn x_IDirectSound3DBuffer_SetMinDistance(this: u32, to: f32, _when: u32) -> i32 {
    buffer(this).least = to;
    mix(buffer(this));
    0
}
//= i32 IDirectSound3DBuffer_SetMaxDistance(ptr, float, i32)
#[no_mangle]
pub extern "C" fn x_IDirectSound3DBuffer_SetMaxDistance(this: u32, to: f32, _when: u32) -> i32 {
    buffer(this).most = to;
    mix(buffer(this));
    0
}
//= i32 IDirectSound3DBuffer_SetMode(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirectSound3DBuffer_SetMode(this: u32, mode: u32, _when: u32) -> i32 {
    buffer(this).mode = mode;
    mix(buffer(this));
    0
}
//= i32 IDirectSound3DBuffer_SetVelocity(ptr, float, float, float, i32)
#[no_mangle]
pub extern "C" fn x_IDirectSound3DBuffer_SetVelocity(this: u32, x: f32, y: f32, z: f32, _when: u32) -> i32 {
    buffer(this).velocity = [x, y, z];
    0
}
//= i32 IDirectSound3DListener_SetVelocity(ptr, float, float, float, i32) => 0
// Cones are not heard.
//= i32 IDirectSound3DBuffer_SetConeAngles(ptr, i32, i32, i32) => 0
//= i32 IDirectSound3DBuffer_SetConeOrientation(ptr, float, float, float, i32) => 0
//= i32 IDirectSound3DBuffer_SetConeOutsideVolume(ptr, i32, i32) => 0
fn vector(to: u32, v: [f32; 3]) {
    (0..3).for_each(|i| write(to + 4 * i as u32, v[i]));
}
fn vector_at(at: u32) -> [f32; 3] {
    [read(at), read(at + 4), read(at + 8)]
}
//= i32 IDirectSound3DBuffer_GetPosition(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSound3DBuffer_GetPosition(this: u32, to: u32) -> i32 {
    vector(to, buffer(this).position);
    0
}
//= i32 IDirectSound3DBuffer_GetVelocity(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSound3DBuffer_GetVelocity(this: u32, to: u32) -> i32 {
    vector(to, buffer(this).velocity);
    0
}
//= i32 IDirectSound3DBuffer_GetMinDistance(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSound3DBuffer_GetMinDistance(this: u32, to: u32) -> i32 {
    write(to, buffer(this).least);
    0
}
//= i32 IDirectSound3DBuffer_GetMaxDistance(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSound3DBuffer_GetMaxDistance(this: u32, to: u32) -> i32 {
    write(to, buffer(this).most);
    0
}
//= i32 IDirectSound3DBuffer_GetMode(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSound3DBuffer_GetMode(this: u32, to: u32) -> i32 {
    write(to, buffer(this).mode);
    0
}
// `DS3DBUFFER`: its size, place, velocity, cone, distances and mode.
//= i32 IDirectSound3DBuffer_GetAllParameters(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSound3DBuffer_GetAllParameters(this: u32, to: u32) -> i32 {
    let b = buffer(this);
    vector(to + 4, b.position);
    vector(to + 16, b.velocity);
    write(to + 28, 360u32);
    write(to + 32, 360u32);
    vector(to + 36, [0.0, 0.0, 1.0]);
    write(to + 48, 0u32);
    write(to + 52, b.least);
    write(to + 56, b.most);
    write(to + 60, b.mode);
    0
}
//= i32 IDirectSound3DBuffer_SetAllParameters(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirectSound3DBuffer_SetAllParameters(this: u32, from: u32, _when: u32) -> i32 {
    let b = buffer(this);
    (b.position, b.velocity) = (vector_at(from + 4), vector_at(from + 16));
    (b.least, b.most, b.mode) = (read(from + 52), read(from + 56), read(from + 60));
    mix(b);
    0
}
//= i32 IDirectSound3DListener_GetPosition(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSound3DListener_GetPosition(_this: u32, to: u32) -> i32 {
    vector(to, sound().at);
    0
}
//= i32 IDirectSound3DListener_GetOrientation(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSound3DListener_GetOrientation(_this: u32, front: u32, top: u32) -> i32 {
    vector(front, sound().front);
    vector(top, sound().top);
    0
}
// `DS3DLISTENER`: its size, place, velocity, front, top and three factors.
//= i32 IDirectSound3DListener_GetAllParameters(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSound3DListener_GetAllParameters(_this: u32, to: u32) -> i32 {
    let s = sound();
    for (i, v) in [s.at, [0.0; 3], s.front, s.top, [1.0; 3]].into_iter().enumerate() {
        vector(to + 4 + 12 * i as u32, v);
    }
    0
}
//= i32 IDirectSound3DListener_SetAllParameters(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirectSound3DListener_SetAllParameters(_this: u32, from: u32, _when: u32) -> i32 {
    let s = sound();
    (s.at, s.front, s.top) = (vector_at(from + 4), vector_at(from + 28), vector_at(from + 40));
    mix_all();
    0
}
//= i32 IDirectSound3DListener_SetPosition(ptr, float, float, float, i32)
#[no_mangle]
pub extern "C" fn x_IDirectSound3DListener_SetPosition(_this: u32, x: f32, y: f32, z: f32, _when: u32) -> i32 {
    sound().at = [x, y, z];
    mix_all();
    0
}
//= i32 IDirectSound3DListener_SetOrientation(ptr, float, float, float, float, float, float, i32)
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn x_IDirectSound3DListener_SetOrientation(
    _this: u32,
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    e: f32,
    f: f32,
    _when: u32,
) -> i32 {
    sound().front = [a, b, c];
    sound().top = [d, e, f];
    mix_all();
    0
}
//= i32 IDirectSound3DListener_SetDistanceFactor(ptr, float, i32)
//= i32 IDirectSound3DListener_SetDopplerFactor(ptr, float, i32) = x_IDirectSound3DListener_SetDistanceFactor
//= i32 IDirectSound3DListener_SetRolloffFactor(ptr, float, i32) = x_IDirectSound3DListener_SetDistanceFactor
#[no_mangle]
pub extern "C" fn x_IDirectSound3DListener_SetDistanceFactor(_this: u32, _to: f32, _when: u32) -> i32 {
    0
}
//= i32 IDirectSound3DListener_CommitDeferredSettings(ptr)
#[no_mangle]
pub extern "C" fn x_IDirectSound3DListener_CommitDeferredSettings(_this: u32) -> i32 {
    mix_all();
    0
}
