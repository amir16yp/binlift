//! The reader of the Windows Media Format SDK, `IWMSyncReader`. No browser
//! decodes Windows Media, so binlift converts a program's sounds to IMA ADPCM
//! when it builds, under names made from what is in them, and the reader gives
//! the program the samples of those.

use crate::com;
use crate::core::{self, global, *};
use crate::files;
use crate::host::log;
use std::collections::BTreeMap;

#[derive(Default)]
struct Reader {
    pcm: Vec<u8>,
    channels: u32,
    rate: u32,
    /// Where the next sample is from, and where the range ends.
    at: usize,
    end: usize,
    /// The buffer that samples are given in, and the room it has.
    buffer: u32,
}

#[derive(Default)]
struct Media {
    readers: BTreeMap<u32, Reader>,
    /// The other objects of a reader, and which reader each is of.
    parts: BTreeMap<u32, u32>,
    /// The memory and length of each sample's buffer.
    buffers: BTreeMap<u32, (u32, u32)>,
}

fn media() -> &'static mut Media {
    global!(MEDIA: Media = Media::default())
}

/// As many bytes as one sample has at most.
const SAMPLE: u32 = 0x4000;
const FAIL: i32 = 0x8000_4005u32 as i32;
const NO_MORE_SAMPLES: i32 = 0xc00d_0bcfu32 as i32;
const NOT_FOUND: i32 = 0xc00d_07f0u32 as i32;

fn reader(object: u32) -> Option<&'static mut Reader> {
    let m = media();
    let of = m.parts.get(&object).copied().unwrap_or(object);
    m.readers.get_mut(&of)
}

fn part(of: u32, interface: &str) -> u32 {
    let object = com::create(interface);
    media().parts.insert(object, of);
    object
}

pub fn header(of: u32) -> u32 {
    let object = part(of, "IWMHeaderInfo");
    // The query gives the reference.
    com::x_IUnknown_Release(object);
    object
}

/// Give back the memory of a reader that the program is done with.
pub fn released(object: u32) {
    if let Some(r) = media().readers.get_mut(&object) {
        r.pcm = Vec::new();
    }
}

/// The samples of an IMA ADPCM `.wav`, as 16 bits each.
fn decode(wav: &[u8]) -> Option<Reader> {
    const INDEX: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];
    const STEP: [i32; 89] = [
        7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97,
        107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796,
        876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428,
        4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385,
        24623, 27086, 29794, 32767,
    ];
    let number = |at: usize| Some(u32::from_le_bytes(wav.get(at..at + 4)?.try_into().ok()?));
    let (mut at, mut channels, mut rate, mut align, mut frames) = (12, 0, 0, 0, usize::MAX);
    let data = loop {
        let (id, length) = (wav.get(at..at + 4)?, number(at + 4)? as usize);
        let body = wav.get(at + 8..(at + 8 + length).min(wav.len()))?;
        match id {
            b"fmt " => {
                channels = number(at + 10)? as usize & 0xffff;
                rate = number(at + 12)?;
                align = number(at + 20)? as usize & 0xffff;
            }
            b"fact" => frames = number(at + 8)? as usize,
            b"data" => break body,
            _ => {}
        }
        at += 8 + length + length % 2;
    };
    if !(1..=2).contains(&channels) || align <= 4 * channels {
        return None;
    }
    let mut samples: Vec<i16> = Vec::new();
    for block in data.chunks(align).filter(|b| b.len() > 4 * channels) {
        let first = samples.len();
        let groups = (block.len() - 4 * channels) / (4 * channels);
        samples.resize(first + (1 + 8 * groups) * channels, 0);
        for c in 0..channels {
            let mut value = i32::from(i16::from_le_bytes([block[4 * c], block[4 * c + 1]]));
            let mut index = i32::from(block[4 * c + 2]).min(88);
            samples[first + c] = value as i16;
            for n in 0..8 * groups {
                let byte = block[4 * channels * (1 + n / 8) + 4 * c + n % 8 / 2];
                let code = i32::from(byte >> (4 * (n % 2)) & 15);
                let step = STEP[index as usize];
                let mut change = step >> 3;
                for (bit, part) in [(4, step), (2, step >> 1), (1, step >> 2)] {
                    if code & bit != 0 {
                        change += part;
                    }
                }
                value = (value + if code & 8 != 0 { -change } else { change }).clamp(-32768, 32767);
                index = (index + INDEX[(code & 7) as usize]).clamp(0, 88);
                samples[first + (n + 1) * channels + c] = value as i16;
            }
        }
    }
    samples.truncate(frames.saturating_mul(channels));
    let pcm: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    let end = pcm.len();
    Some(Reader { pcm, channels: channels as u32, rate, end, ..Default::default() })
}

/// Open the Windows Media file whose contents are `data`.
fn open(object: u32, data: &[u8]) -> i32 {
    // The file's own length, since a stream may hold more than the file.
    let properties = [0xa1, 0xdc, 0xab, 0x8c, 0x47, 0xa9, 0xcf, 0x11, 0x8e, 0xe4, 0, 0xc0, 0x0c, 0x20, 0x53, 0x65];
    let length = data
        .windows(16)
        .position(|w| w == properties)
        .and_then(|p| data.get(p + 40..p + 48))
        .map_or(data.len(), |b| u64::from_le_bytes(std::array::from_fn(|i| b[i])) as usize);
    let data = &data[..length.min(data.len())];
    let hash = data.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3));
    let name = format!("binlift/wma/{hash:016x}.wav");
    let Some(found) = files::contents(&name).and_then(|wav| decode(&wav)) else {
        log(&format!("binlift: a Windows Media sound was not converted when building ({name})"));
        return FAIL;
    };
    let buffer = reader(object).map_or(0, |r| r.buffer);
    media().readers.insert(object, Reader { buffer, ..found });
    0
}

/// All of a stream of the program's, from its beginning.
fn stream(stream: u32) -> Vec<u8> {
    let method = |n: u32| read::<u32>(read::<u32>(stream) + 4 * n);
    let memory = alloc(SAMPLE + 4);
    // `Seek(0, STREAM_SEEK_SET, NULL)`, then `Read` to the end.
    core::call(method(5), &[stream, 0, 0, 0, 0]);
    let mut all = Vec::new();
    loop {
        write(memory + SAMPLE, 0u32);
        let failed = (core::call(method(3), &[stream, memory, SAMPLE, memory + SAMPLE]) as i32) < 0;
        let n = read::<u32>(memory + SAMPLE).min(SAMPLE);
        all.extend_from_slice(bytes(memory, n));
        if failed || n == 0 || all.len() > 1 << 26 {
            break;
        }
    }
    core::free(memory);
    all
}

//= i32 WMCreateSyncReader(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_WMCreateSyncReader(_certificate: u32, _rights: u32, out: u32) -> i32 {
    let object = com::create("IWMSyncReader");
    media().readers.insert(object, Reader::default());
    put(out, object);
    0
}
//= i32 IWMSyncReader_Open(ptr, wstr)
#[no_mangle]
pub extern "C" fn x_IWMSyncReader_Open(object: u32, path: u32) -> i32 {
    match files::contents(&files::key(&cstr(path))) {
        Some(data) => open(object, &data),
        None => FAIL,
    }
}
//= i32 IWMSyncReader_OpenStream(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IWMSyncReader_OpenStream(object: u32, from: u32) -> i32 {
    open(object, &stream(from))
}
//= i32 IWMSyncReader_Close(ptr)
#[no_mangle]
pub extern "C" fn x_IWMSyncReader_Close(object: u32) -> i32 {
    released(object);
    0
}
/// How many bytes `time`, in units of 100 ns, is of a reader's samples.
fn bytes_of(r: &Reader, time: u64) -> usize {
    let frames = time.saturating_mul(u64::from(r.rate)) / 10_000_000;
    frames.saturating_mul(u64::from(2 * r.channels)).min(r.pcm.len() as u64) as usize
}
//= i32 IWMSyncReader_SetRange(ptr, q64, q64)
#[no_mangle]
pub extern "C" fn x_IWMSyncReader_SetRange(object: u32, start: i64, duration: i64) -> i32 {
    let Some(r) = reader(object) else { return FAIL };
    r.at = bytes_of(r, start.max(0) as u64);
    r.end = if duration > 0 { bytes_of(r, (start.max(0) + duration) as u64) } else { r.pcm.len() };
    0
}
//= i32 IWMSyncReader_GetNextSample(ptr, i32, ptr, ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IWMSyncReader_GetNextSample(
    object: u32,
    _stream: u32,
    sample: u32,
    time: u32,
    duration: u32,
    flags: u32,
    output: u32,
    number: u32,
) -> i32 {
    put(sample, 0u32);
    let Some(r) = reader(object) else { return FAIL };
    let n = (r.end.min(r.pcm.len()).saturating_sub(r.at)).min(SAMPLE as usize);
    if n == 0 {
        return NO_MORE_SAMPLES;
    }
    // Programs copy from a sample and release it before the next, so one
    // buffer serves.
    if r.buffer == 0 {
        r.buffer = com::create("INSSBuffer");
        media().buffers.insert(r.buffer, (alloc(SAMPLE), 0));
    }
    let (buffer, from) = (r.buffer, r.at);
    r.at += n;
    let (memory, length) = media().buffers.entry(buffer).or_default();
    *length = n as u32;
    bytes(*memory, n as u32).copy_from_slice(&r.pcm[from..from + n]);
    let time_of = |b: usize| b as u64 * 10_000_000 / u64::from(r.rate * 2 * r.channels).max(1);
    put(time, time_of(from));
    put(duration, time_of(n));
    put(flags, 0u32);
    put(output, 0u32);
    put(number, 1u16);
    com::give(sample, buffer);
    0
}
//= i32 IWMSyncReader_GetOutputCount(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IWMSyncReader_GetOutputCount(_object: u32, out: u32) -> i32 {
    put(out, 1u32);
    0
}
//= i32 IWMSyncReader_GetOutputFormatCount(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IWMSyncReader_GetOutputFormatCount(_object: u32, _output: u32, out: u32) -> i32 {
    put(out, 1u32);
    0
}
//= i32 IWMSyncReader_GetOutputProps(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IWMSyncReader_GetOutputProps(object: u32, _output: u32, out: u32) -> i32 {
    put(out, part(object, "IWMOutputMediaProps"));
    0
}
//= i32 IWMSyncReader_GetOutputFormat(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IWMSyncReader_GetOutputFormat(object: u32, output: u32, _format: u32, out: u32) -> i32 {
    x_IWMSyncReader_GetOutputProps(object, output, out)
}
//= i32 IWMSyncReader_GetMaxOutputSampleSize(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IWMSyncReader_GetMaxOutputSampleSize(_object: u32, _output: u32, out: u32) -> i32 {
    put(out, SAMPLE);
    0
}
//= i32 IWMSyncReader_GetMaxStreamSampleSize(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IWMSyncReader_GetMaxStreamSampleSize(_object: u32, _stream: u32, out: u32) -> i32 {
    put(out, SAMPLE);
    0
}

//= i32 IWMOutputMediaProps_GetMediaType(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IWMOutputMediaProps_GetMediaType(object: u32, to: u32, size: u32) -> i32 {
    let Some(r) = reader(object) else { return FAIL };
    // A `WM_MEDIA_TYPE`, and after it the `WAVEFORMATEX` it points to.
    const TYPE: u32 = 72;
    const FORMAT: u32 = 18;
    put(size, TYPE + FORMAT);
    if to == 0 {
        return 0;
    }
    bytes(to, TYPE + FORMAT).fill(0);
    let audio: [u32; 4] = [0x7364_7561, 0x0010_0000, 0xaa00_0080, 0x719b_3800];
    let pcm: [u32; 4] = [1, 0x0010_0000, 0xaa00_0080, 0x719b_3800];
    let wave: [u32; 4] = [0x0558_9f81, 0x11ce_c356, 0xaa00_01bf, 0x5a59_5500];
    let align = 2 * r.channels;
    for i in 0..4 {
        write(to + 4 * i, audio[i as usize]);
        write(to + 16 + 4 * i, pcm[i as usize]);
        write(to + 44 + 4 * i, wave[i as usize]);
    }
    write(to + 32, 1u32);
    write(to + 40, align);
    write(to + 64, FORMAT);
    write(to + 68, to + TYPE);
    let format = to + TYPE;
    write(format, 1u16);
    write(format + 2, r.channels as u16);
    write(format + 4, r.rate);
    write(format + 8, r.rate * align);
    write(format + 12, align as u16);
    write(format + 14, 16u16);
    0
}

//= i32 IWMHeaderInfo_GetAttributeByName(ptr, ptr, wstr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IWMHeaderInfo_GetAttributeByName(
    object: u32,
    _stream: u32,
    name: u32,
    kind: u32,
    value: u32,
    length: u32,
) -> i32 {
    let Some(r) = reader(object) else { return FAIL };
    if !cstr(name).eq_ignore_ascii_case(b"Duration") {
        return NOT_FOUND;
    }
    let frames = r.pcm.len() as u64 / u64::from(2 * r.channels).max(1);
    // `WMT_TYPE_QWORD`.
    put(kind, 4u32);
    put(value, frames * 10_000_000 / u64::from(r.rate).max(1));
    put(length, 8u16);
    0
}

//= i32 INSSBuffer_GetBufferAndLength(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_INSSBuffer_GetBufferAndLength(object: u32, to: u32, length: u32) -> i32 {
    let Some(&(memory, n)) = media().buffers.get(&object) else { return FAIL };
    put(to, memory);
    put(length, n);
    0
}
//= i32 INSSBuffer_GetBuffer(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_INSSBuffer_GetBuffer(object: u32, to: u32) -> i32 {
    x_INSSBuffer_GetBufferAndLength(object, to, 0)
}
//= i32 INSSBuffer_GetLength(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_INSSBuffer_GetLength(object: u32, length: u32) -> i32 {
    let Some(&(_, n)) = media().buffers.get(&object) else { return FAIL };
    put(length, n);
    0
}
