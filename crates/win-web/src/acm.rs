//! msacm32: from one format of sound to another. There are the converters that
//! Windows has for PCM, for G.711 and for both kinds of ADPCM, each of which
//! goes between PCM and its own.

use crate::core::{global, *};
use std::collections::BTreeMap;

const PCM: u32 = 1;
const MS: u32 = 2;
const A_LAW: u32 = 6;
const MU_LAW: u32 = 7;
const IMA: u32 = 0x11;

const BAD_HANDLE: i32 = 5;
const BAD_FLAG: i32 = 10;
const BAD_PARAMETER: i32 = 11;
const NOT_POSSIBLE: i32 = 512;
const BUSY: i32 = 513;
const UNPREPARED: i32 = 514;

const DONE: u32 = 0x1_0000;
const PREPARED: u32 = 0x2_0000;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Format {
    tag: u32,
    channels: u32,
    rate: u32,
    align: u32,
    bits: u32,
    /// How many samples a block has of each channel, 1 without blocks.
    samples: u32,
}
impl Format {
    fn read(at: u32) -> Option<Format> {
        let half = |o: u32| read::<u16>(at + o) as u32;
        let (tag, channels, rate, align, bits) = (half(0), half(2), read::<u32>(at + 4), half(12), half(14));
        let f = Format { tag, channels, rate, align, bits, samples: 1 };
        if !(1..=2).contains(&channels) || rate == 0 || align == 0 {
            return None;
        }
        let samples = match tag {
            PCM => return (matches!(bits, 8 | 16) && align == channels * bits / 8).then_some(f),
            A_LAW | MU_LAW => return (bits == 8 && align == channels).then_some(f),
            MS if bits == 4 && align > 7 * channels => (align - 7 * channels) * 2 / channels + 2,
            IMA if bits == 4 && align > 4 * channels && align % (4 * channels) == 0 => (align - 4 * channels) * 2 / channels + 1,
            _ => return None,
        };
        // It says so itself, and may leave some of a block out.
        let said = if half(16) >= 2 { half(18) } else { samples };
        (said >= 2 && said <= samples).then_some(Format { samples: said, ..f })
    }
    /// The bytes for some samples of each channel: whole blocks.
    fn bytes(&self, frames: u32) -> u32 {
        frames / self.samples * self.align
    }
    fn write(&self, to: u32, room: u32) -> i32 {
        let extra = match self.tag {
            PCM => 0,
            MS => 32,
            IMA => 2,
            _ => 0,
        };
        // PCM needs no size of what follows.
        let size = if self.tag == PCM { 16 } else { 18 + extra };
        if room < size {
            return NOT_POSSIBLE;
        }
        write(to, self.tag as u16);
        write(to + 2, self.channels as u16);
        write(to + 4, self.rate);
        write(to + 8, (self.rate as u64 * self.align as u64 / self.samples as u64) as u32);
        write(to + 12, self.align as u16);
        write(to + 14, self.bits as u16);
        if room >= 18 {
            write(to + 16, extra as u16);
        }
        if extra != 0 {
            write(to + 18, self.samples as u16);
        }
        if self.tag == MS {
            write(to + 20, 7u16);
            for (i, (a, b)) in COEFFICIENTS.iter().enumerate() {
                write(to + 22 + 4 * i as u32, *a as i16);
                write(to + 24 + 4 * i as u32, *b as i16);
            }
        }
        0
    }
    /// The usual form of a packed format for such a sound.
    fn packed(tag: u32, channels: u32, rate: u32) -> Format {
        let align = 256 * channels * (rate / 11025).clamp(1, 8);
        let align = if align / channels / 256 >= 4 { 1024 * channels } else { align };
        let samples = match tag {
            MS => (align - 7 * channels) * 2 / channels + 2,
            _ => (align - 4 * channels) * 2 / channels + 1,
        };
        Format { tag, channels, rate, align, bits: 4, samples }
    }
}

// ---- The formats, as 16 bits a sample in between ----------------------------------------------------

const COEFFICIENTS: [(i32, i32); 7] = [(256, 0), (512, -256), (0, 0), (192, 64), (240, 0), (460, -208), (392, -232)];
const ADAPTION: [i32; 16] = [230, 230, 230, 230, 307, 409, 512, 614, 768, 614, 512, 409, 307, 230, 230, 230];
const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143,
    157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552,
    1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487,
    12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];
const TURNS: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];

fn half(b: &[u8], at: usize) -> i32 {
    i16::from_le_bytes([b[at], b[at + 1]]) as i32
}

/// One of IMA's, which goes on with what was before it.
fn ima_step(nibble: u8, sample: &mut i32, index: &mut i32) -> i16 {
    let step = STEPS[*index as usize];
    let mut by = step >> 3;
    for (bit, part) in [(4, step), (2, step >> 1), (1, step >> 2)] {
        if nibble & bit != 0 {
            by += part;
        }
    }
    *sample = (*sample + if nibble & 8 != 0 { -by } else { by }).clamp(-32768, 32767);
    *index = (*index + TURNS[(nibble & 7) as usize]).clamp(0, 88);
    *sample as i16
}
/// One of Microsoft's.
fn ms_step(nibble: u8, (a, b): (i32, i32), delta: &mut i32, one: &mut i32, two: &mut i32) -> i16 {
    let signed = if nibble & 8 != 0 { nibble as i32 - 16 } else { nibble as i32 };
    let next = (((*one * a + *two * b) >> 8) + signed * *delta).clamp(-32768, 32767);
    (*two, *one) = (*one, next);
    *delta = (ADAPTION[nibble as usize] * *delta >> 8).max(16);
    next as i16
}

fn unpack(f: &Format, block: &[u8], out: &mut Vec<i16>) {
    let n = f.channels as usize;
    let start = out.len();
    if f.tag == IMA {
        let mut state: Vec<(i32, i32)> = (0..n).map(|c| (half(block, 4 * c), (block[4 * c + 2] as i32).min(88))).collect();
        out.resize(start + f.samples as usize * n, 0);
        state.iter().enumerate().for_each(|(c, s)| out[start + c] = s.0 as i16);
        // Eight samples of one channel, then of the next.
        for (i, b) in block[4 * n..].iter().enumerate() {
            let (c, group) = (i / 4 % n, i / 4 / n);
            for (k, nibble) in [b & 15, b >> 4].into_iter().enumerate() {
                let frame = 1 + 8 * group + 2 * (i % 4) + k;
                let (sample, index) = &mut state[c];
                let v = ima_step(nibble, sample, index);
                if frame < f.samples as usize {
                    out[start + frame * n + c] = v;
                }
            }
        }
        return;
    }
    let word = |i: usize, c: usize| half(block, n + 2 * n * i + 2 * c);
    let mut state: Vec<_> =
        (0..n).map(|c| (COEFFICIENTS[(block[c] as usize).min(6)], word(0, c), word(1, c), word(2, c))).collect();
    out.extend(state.iter().map(|s| s.3 as i16));
    out.extend(state.iter().map(|s| s.2 as i16));
    let nibbles = block[7 * n..].iter().flat_map(|b| [b >> 4, b & 15]);
    for (i, nibble) in nibbles.take((f.samples as usize - 2) * n).enumerate() {
        let s = &mut state[i % n];
        out.push(ms_step(nibble, s.0, &mut s.1, &mut s.2, &mut s.3));
    }
}

/// Pack one block, whose samples there are all of.
fn pack(f: &Format, samples: &[i16], indices: &mut [i32; 2], out: &mut Vec<u8>) {
    let n = f.channels as usize;
    let start = out.len();
    out.resize(start + f.align as usize, 0);
    let block = &mut out[start..];
    for c in 0..n {
        let of = |i: usize| samples.get(i * n + c).copied().unwrap_or(0) as i32;
        if f.tag == IMA {
            let (mut sample, mut index) = (of(0), indices[c]);
            block[4 * c..4 * c + 2].copy_from_slice(&(sample as i16).to_le_bytes());
            block[4 * c + 2] = index as u8;
            for i in 1..f.samples as usize {
                let (step, off) = (STEPS[index as usize], of(i) - sample);
                let mut left = off.abs();
                let mut nibble = if off < 0 { 8 } else { 0 };
                for (bit, part) in [(4, step), (2, step >> 1), (1, step >> 2)] {
                    if left >= part {
                        nibble |= bit;
                        left -= part;
                    }
                }
                ima_step(nibble, &mut sample, &mut index);
                let at = i - 1;
                block[4 * n + at / 8 * 4 * n + 4 * c + at % 8 / 2] |= nibble << (4 * (at % 2));
            }
            indices[c] = index;
            continue;
        }
        // The predictor that is wrong the least for this block.
        let run = |which: usize, mut put: Option<&mut [u8]>| -> i64 {
            let coefficients = COEFFICIENTS[which];
            let first = (2..5.min(f.samples as usize))
                .map(|i| (of(i) - ((of(i - 1) * coefficients.0 + of(i - 2) * coefficients.1) >> 8)).abs())
                .sum::<i32>();
            let (mut delta, mut one, mut two, mut wrong) = ((first / 12).max(16), of(1), of(0), 0i64);
            if let Some(b) = &mut put {
                b[c] = which as u8;
                for (i, v) in [delta, one, two].into_iter().enumerate() {
                    b[n + 2 * n * i + 2 * c..][..2].copy_from_slice(&(v as i16).to_le_bytes());
                }
            }
            for i in 2..f.samples as usize {
                let guess = (one * coefficients.0 + two * coefficients.1) >> 8;
                let off = of(i) - guess;
                let nibble = ((off + if off < 0 { -delta / 2 } else { delta / 2 }) / delta).clamp(-8, 7) as u8 & 15;
                let made = ms_step(nibble, coefficients, &mut delta, &mut one, &mut two) as i64;
                wrong += (made - of(i) as i64).pow(2);
                if let Some(b) = &mut put {
                    let at = (i - 2) * n + c;
                    b[7 * n + at / 2] |= if at % 2 == 0 { nibble << 4 } else { nibble };
                }
            }
            wrong
        };
        let best = (0..7).min_by_key(|&w| run(w, None)).unwrap_or(0);
        run(best, Some(&mut block[..]));
    }
}

fn from_law(tag: u32, b: u8) -> i16 {
    if tag == MU_LAW {
        let b = !b;
        let v = (((b & 15) as i32) << 3 | 0x84) << (b >> 4 & 7);
        return (if b & 0x80 != 0 { 0x84 - v } else { v - 0x84 }) as i16;
    }
    let b = b ^ 0x55;
    let (part, low) = (b >> 4 & 7, ((b & 15) as i32) << 4);
    let v = if part == 0 { low + 8 } else { (low + 0x108) << (part - 1) };
    (if b & 0x80 != 0 { v } else { -v }) as i16
}
fn to_law(tag: u32, v: i16) -> u8 {
    if tag == MU_LAW {
        let (sign, v) = (((v < 0) as u8) << 7, ((v as i32).abs().min(32635) + 0x84) as u32);
        let part = 24 - v.leading_zeros();
        return !(sign | (part as u8) << 4 | (v >> (part + 3) & 15) as u8);
    }
    let v = v as i32;
    let (sign, v) = if v >= 0 { (0x80, v) } else { (0, -v - 1) };
    let part = if v < 256 { 0 } else { 24 - (v as u32).leading_zeros() };
    let low = if part == 0 { v >> 4 } else { v >> (part + 3) } & 15;
    (sign | (part as u8) << 4 | low as u8) ^ 0x55
}

// ---- Streams -----------------------------------------------------------------------------------

struct Stream {
    from: Format,
    to: Format,
    /// Where IMA's steps are, which go on from one buffer to the next.
    indices: [i32; 2],
}
#[derive(Default)]
struct Streams {
    all: BTreeMap<u32, Stream>,
    next: u32,
}
fn streams() -> &'static mut Streams {
    global!(STREAMS: Streams = Streams::default())
}

/// Whether one of the converters goes from one format to the other.
fn possible(from: &Format, to: &Format) -> bool {
    let same = from.channels == to.channels && from.rate == to.rate;
    match (from.tag, to.tag) {
        (PCM, PCM) => true,
        (PCM, MS) | (MS, PCM) => same,
        (PCM, _) => same && from.bits == 16,
        (_, PCM) => same && to.bits == 16,
        _ => false,
    }
}

fn convert(s: &mut Stream, data: &[u8], begins: bool) -> Vec<u8> {
    if begins {
        s.indices = [0; 2];
    }
    let (from, to) = (s.from, s.to);
    let mut samples: Vec<i16> = match (from.tag, from.bits) {
        (PCM, 8) => data.iter().map(|b| ((*b as i16) - 128) << 8).collect(),
        (PCM, _) => data.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect(),
        (A_LAW | MU_LAW, _) => data.iter().map(|b| from_law(from.tag, *b)).collect(),
        _ => {
            let mut out = Vec::new();
            data.chunks_exact(from.align as usize).for_each(|b| unpack(&from, b, &mut out));
            out
        }
    };
    if from.channels != to.channels {
        samples = if to.channels == 2 {
            samples.iter().flat_map(|v| [*v, *v]).collect()
        } else {
            samples.chunks_exact(2).map(|p| p[0].saturating_add(p[1])).collect()
        };
    }
    if from.rate != to.rate {
        samples = at_rate(&samples, to.channels as usize, from.rate as u64, to.rate as u64);
    }
    match (to.tag, to.bits) {
        (PCM, 8) => samples.iter().map(|v| ((*v >> 8) + 128) as u8).collect(),
        (PCM, _) => samples.iter().flat_map(|v| v.to_le_bytes()).collect(),
        (A_LAW | MU_LAW, _) => samples.iter().map(|v| to_law(to.tag, *v)).collect(),
        _ => {
            let mut out = Vec::new();
            samples.chunks((to.samples * to.channels) as usize).for_each(|b| pack(&to, b, &mut s.indices, &mut out));
            out
        }
    }
}
/// The sound at the other rate: as Windows does it, of the samples the nearest
/// ones, anew for each buffer.
fn at_rate(samples: &[i16], n: usize, from: u64, to: u64) -> Vec<i16> {
    let frames = (samples.len() / n) as u64;
    let nearest = |k: u64| if to > from { (2 * k * from).saturating_sub(to).div_ceil(2 * to) } else { (2 * k + 1) * from / (2 * to) };
    let picked = (0..).map(nearest).take_while(|i| *i < frames);
    picked.flat_map(|i| &samples[i as usize * n..][..n]).copied().collect()
}

//= i32 acmGetVersion() => 83890176
//= i32 acmMetrics(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_acmMetrics(_object: u32, what: u32, to: u32) -> i32 {
    // How many converters there are, and the size of the largest format.
    write(to, match what { 1 => 4, 50 => 50, _ => 0u32 });
    if matches!(what, 1..=6 | 50) { 0 } else { 8 }
}

//= i32 acmFormatSuggest(i32, ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_acmFormatSuggest(_driver: u32, from: u32, to: u32, room: u32, flags: u32) -> i32 {
    if from == 0 || to == 0 {
        return BAD_PARAMETER;
    }
    if flags & !0xf_0000 != 0 {
        return BAD_FLAG;
    }
    let Some(f) = Format::read(from) else { return NOT_POSSIBLE };
    let wanted = |flag: u32, at: u32, other: u32| if flags & flag == 0 { other } else { read::<u16>(to + at) as u32 };
    // PCM becomes what it is, and all else PCM.
    let tag = wanted(0x1_0000, 0, PCM);
    let channels = wanted(0x2_0000, 2, f.channels);
    let rate = if flags & 0x4_0000 != 0 { read(to + 4) } else { f.rate };
    let bits = wanted(0x8_0000, 14, if f.tag == PCM && tag == PCM { f.bits } else { 16 });
    let made = match tag {
        PCM => Format { tag, channels, rate, align: channels * bits / 8, bits, samples: 1 },
        A_LAW | MU_LAW => Format { tag, channels, rate, align: channels, bits: 8, samples: 1 },
        MS | IMA if channels != 0 => Format::packed(tag, channels, rate),
        _ => return NOT_POSSIBLE,
    };
    let right = (1..=2).contains(&channels) && rate != 0 && matches!(made.bits, 4 | 8 | 16);
    if !right || !possible(&f, &made) || (flags & 0x8_0000 != 0 && bits != made.bits) {
        return NOT_POSSIBLE;
    }
    made.write(to, room)
}

//= i32 acmStreamOpen(ptr, i32, ptr, ptr, ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_acmStreamOpen(
    to: u32,
    _driver: u32,
    from_format: u32,
    to_format: u32,
    filter: u32,
    _callback: u32,
    _instance: u32,
    flags: u32,
) -> i32 {
    if from_format == 0 || to_format == 0 || (to == 0 && flags & 1 == 0) {
        return BAD_PARAMETER;
    }
    let (Some(from), Some(other)) = (Format::read(from_format), Format::read(to_format)) else { return NOT_POSSIBLE };
    if filter != 0 || !possible(&from, &other) {
        return NOT_POSSIBLE;
    }
    // Only one that goes on by itself calls back, and none of these does.
    if flags & 2 != 0 {
        return NOT_POSSIBLE;
    }
    if !matches!(flags & 0x7_0000, 0 | 0x2_0000) {
        return BAD_PARAMETER;
    }
    // It may only be asked whether that is possible.
    if flags & 1 != 0 {
        return 0;
    }
    let all = streams();
    all.next += 1;
    let h = 0x5_0000 + all.next;
    all.all.insert(h, Stream { from, to: other, indices: [0; 2] });
    write(to, h);
    0
}
//= i32 acmStreamClose(i32, i32)
#[no_mangle]
pub extern "C" fn x_acmStreamClose(h: u32, _flags: u32) -> i32 {
    if streams().all.remove(&h).is_some() { 0 } else { BAD_HANDLE }
}
//= i32 acmStreamReset(i32, i32)
#[no_mangle]
pub extern "C" fn x_acmStreamReset(h: u32, _flags: u32) -> i32 {
    if streams().all.contains_key(&h) { 0 } else { BAD_HANDLE }
}
//= i32 acmStreamSize(i32, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_acmStreamSize(h: u32, given: u32, to: u32, flags: u32) -> i32 {
    let Some(s) = streams().all.get(&h) else { return BAD_HANDLE };
    if flags > 1 {
        return BAD_FLAG;
    }
    let (from, other) = (&s.from, &s.to);
    // Room for all that comes of the source, or a source that leaves room.
    let scaled = |v: u32, a: &Format, b: &Format| (v as u64 * b.rate as u64).div_ceil(a.rate as u64) as u32;
    let size = if flags == 0 {
        let frames = given / from.align * from.samples;
        let frames = if from.rate == other.rate { frames } else { scaled(frames, from, other) };
        // What does not fill a block still takes one.
        frames.div_ceil(other.samples) * other.align
    } else {
        let frames = given / other.align * other.samples;
        let frames = if from.rate == other.rate { frames } else { scaled(frames, other, from) };
        from.bytes(frames)
    };
    if size == 0 {
        return NOT_POSSIBLE;
    }
    write(to, size);
    0
}

//= i32 acmStreamPrepareHeader(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_acmStreamPrepareHeader(h: u32, header: u32, _flags: u32) -> i32 {
    if !streams().all.contains_key(&h) {
        return BAD_HANDLE;
    }
    if header == 0 || read::<u32>(header) < 84 {
        return BAD_PARAMETER;
    }
    write(header + 4, read::<u32>(header + 4) & !DONE | PREPARED);
    // The buffers that it was prepared with.
    [12, 16, 28, 32].iter().enumerate().for_each(|(i, at)| write(header + 44 + 4 * i as u32, read::<u32>(header + at)));
    0
}
//= i32 acmStreamUnprepareHeader(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_acmStreamUnprepareHeader(h: u32, header: u32, _flags: u32) -> i32 {
    if !streams().all.contains_key(&h) {
        return BAD_HANDLE;
    }
    if header == 0 || read::<u32>(header) < 84 {
        return BAD_PARAMETER;
    }
    let flags: u32 = read(header + 4);
    if flags & PREPARED == 0 {
        return UNPREPARED;
    }
    if flags & 0x10_0000 != 0 {
        return BUSY;
    }
    // They have to be the same ones, at least as long.
    let kept = |i: u32| read::<u32>(header + 44 + 4 * i);
    if read::<u32>(header + 12) != kept(0) || read::<u32>(header + 28) != kept(2) {
        return BAD_PARAMETER;
    }
    write(header + 4, flags & !PREPARED);
    0
}
//= i32 acmStreamConvert(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_acmStreamConvert(h: u32, header: u32, flags: u32) -> i32 {
    let Some(s) = streams().all.get_mut(&h) else { return BAD_HANDLE };
    if header == 0 || read::<u32>(header) < 84 {
        return BAD_PARAMETER;
    }
    let status: u32 = read(header + 4);
    if status & PREPARED == 0 {
        return UNPREPARED;
    }
    let (source, length, target, room) =
        (read::<u32>(header + 12), read::<u32>(header + 16), read::<u32>(header + 28), read::<u32>(header + 32));
    let (from, to) = (s.from, s.to);
    // As much as there is room for, in whole blocks unless it is the end.
    let mut frames = length / from.align * from.samples;
    let fits = room / to.align * to.samples;
    let fits = if from.rate == to.rate {
        fits
    } else {
        (fits as u64 * from.rate as u64 / to.rate as u64) as u32
    };
    frames = frames.min(fits);
    if from.samples == 1 && to.samples > 1 {
        let ends = flags & 0x20 != 0 || flags & 4 == 0;
        frames = if ends && frames == length / from.align { frames } else { frames / to.samples * to.samples };
    }
    let used = from.bytes(frames);
    let made = convert(s, bytes(source, used), flags & 0x10 != 0);
    let n = (made.len() as u32).min(room);
    bytes(target, n).copy_from_slice(&made[..n as usize]);
    write(header + 20, used);
    write(header + 36, n);
    write(header + 4, status | DONE);
    0
}
