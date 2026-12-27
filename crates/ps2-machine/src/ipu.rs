//! The image processing unit: decodes the macroblocks of MPEG video. A program
//! reads the headers itself and asks for codes and macroblocks one command at a
//! time.
//!
//! The codes and the inverse cosine transform are done on the processor, since
//! the program waits for each macroblock. Converting a batch of macroblocks to
//! colours is done by the graphics card (`ipu.wgsl`).

mod tables;

use crate::hw::BASES;
use crate::machine::{Machine, RAM};
use lift_gpu::{Batch, Bounds, Rasterizer, Surface};
use std::collections::VecDeque;
use tables::{Codes, END, ESCAPE};

/// Order of the coefficients in the stream: zigzag, or alternate.
#[rustfmt::skip]
const SCANS: [[u8; 64]; 2] = [
    [
        0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14,
        21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53,
        60, 61, 54, 47, 55, 62, 63,
    ],
    [
        0, 8, 16, 24, 1, 9, 2, 10, 17, 25, 32, 40, 48, 56, 57, 49, 41, 33, 26, 18, 3, 11, 4, 12, 19, 27, 34, 42, 50,
        58, 35, 43, 51, 59, 20, 28, 5, 13, 6, 14, 21, 29, 36, 44, 52, 60, 37, 45, 53, 61, 22, 30, 7, 15, 23, 31, 38,
        46, 54, 62, 39, 47, 55, 63,
    ],
];
/// `quantiser_scale` with `q_scale_type`.
const NONLINEAR: [i32; 32] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 14, 16, 18, 20, 22, 24, 28, 32, 36, 40, 44, 48, 52, 56, 64, 72, 80, 88, 96, 104,
    112,
];
/// The channels of the DMA controller, and the unit's interrupt.
const FROM: u32 = 3;
const TO: u32 = 4;
const INTERRUPT: u32 = 8;
/// Macroblocks from which the card pays.
const BATCH: usize = 16;

/// A macroblock as read from the stream: the coefficients of its four blocks of
/// `Y`, then of `Cb` and `Cr`, and whether those of `Y` hold fields.
struct Coded {
    coefficients: [i32; 384],
    intra: bool,
    interlaced: bool,
}

/// The input ran out: the command is tried again when there is more.
struct Starved;
type Decode<T> = Result<T, Starved>;

/// Where the input comes from.
pub(crate) type Source<'a> = dyn FnMut() -> Option<[u64; 2]> + 'a;

pub(crate) struct Ipu {
    /// Bytes that arrived and are not used up, and the bit of the first that is
    /// next.
    input: VecDeque<u8>,
    bit: usize,
    /// What waits to be fetched, a quadword at a time.
    pub output: VecDeque<[u64; 2]>,
    /// A command that waits for more input.
    pending: Option<u32>,
    /// The settings of `CTRL`, and the coded block pattern and flags.
    control: u32,
    pattern: u32,
    error: bool,
    start_code: bool,
    /// What `vdec` and `fdec` gave.
    result: u32,
    /// Quantiser matrices: intra and not, by position in the block.
    matrices: [[u8; 64]; 2],
    colours: [u16; 16],
    thresholds: [u32; 2],
    predictors: [i32; 3],
    card: Option<Rasterizer>,
}

impl Ipu {
    pub fn new() -> Ipu {
        Ipu {
            input: VecDeque::new(),
            bit: 0,
            output: VecDeque::new(),
            pending: None,
            control: 0,
            pattern: 0,
            error: false,
            start_code: false,
            result: 0,
            matrices: [[16; 64]; 2],
            colours: [0; 16],
            thresholds: [0; 2],
            predictors: [0; 3],
            card: None,
        }
    }

    /// The registers, as words.
    pub fn read(&mut self, a: u32) -> u32 {
        let wide = |v: u64| (v >> (8 * (a & 4))) as u32;
        match a & 0x38 {
            0x00 => wide(self.result()),
            0x10 => self.control(),
            0x20 => self.position(),
            0x30 => wide(self.top()),
            _ => 0,
        }
    }

    /// A word of the quadword at the front of the output, which its last word
    /// takes away.
    pub fn read_fifo(&mut self, a: u32) -> u32 {
        let front = self.output.front().copied().unwrap_or_default();
        if a & 12 == 12 {
            self.output.pop_front();
        }
        (front[(a >> 3 & 1) as usize] >> (8 * (a & 4))) as u32
    }

    /// Whether the input has room for another quadword.
    pub fn hungry(&self) -> bool {
        self.input.len() <= 128
    }

    pub fn push(&mut self, q: [u64; 2]) {
        self.input.extend(q.iter().flat_map(|w| w.to_le_bytes()));
    }

    /// Convert batches of macroblocks on the graphics card from now on.
    pub fn use_hardware(&mut self) -> Result<(), String> {
        self.card = Some(Rasterizer::new(include_str!("ipu.wgsl"))?);
        Ok(())
    }

    fn intra_precision(&self) -> u32 {
        self.control >> 16 & 3
    }

    // The registers.

    pub fn write_control(&mut self, v: u32) {
        if v >> 30 & 1 != 0 {
            (self.pending, self.bit) = (None, 0);
            self.input.clear();
            self.output.clear();
        }
        self.control = v & 0x07f3_0000;
    }

    pub fn control(&self) -> u32 {
        self.control
            | self.quadwords().min(8)
            | (self.output.len() as u32).min(8) << 4
            | self.pattern << 8
            | (self.error as u32) << 14
            | (self.start_code as u32) << 15
            | (self.pending.is_some() as u32) << 31
    }

    fn quadwords(&self) -> u32 {
        self.input.len().div_ceil(16) as u32
    }

    /// Where the next bit is: programs work out their place in the stream.
    pub fn position(&self) -> u32 {
        let held = self.quadwords();
        let skipped = self.input.len().wrapping_neg() & 15;
        let bit = (skipped * 8 + self.bit) as u32 & 127;
        bit | held.saturating_sub(1).min(8) << 8 | held.min(1) << 16
    }

    pub fn result(&self) -> u64 {
        self.result as u64 | (self.pending.is_some() as u64) << 63
    }

    pub fn top(&mut self) -> u64 {
        let busy = self.pending.is_some() || self.input.len() * 8 < self.bit + 32;
        self.peek_buffered() as u64 | (busy as u64) << 63
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    // The stream.

    fn peek_buffered(&self) -> u32 {
        let wide = (0..5).fold(0u64, |v, n| v << 8 | self.input.get(n).copied().unwrap_or(0) as u64);
        (wide >> (8 - self.bit)) as u32
    }

    /// Have at least `bits` bits at hand.
    fn need(&mut self, bits: usize, source: &mut Source) -> Decode<()> {
        while self.input.len() * 8 < self.bit + bits {
            let q = source().ok_or(Starved)?;
            self.input.extend(q.iter().flat_map(|w| w.to_le_bytes()));
        }
        Ok(())
    }

    fn peek(&mut self, source: &mut Source) -> Decode<u32> {
        // The end of a stream may be shorter than what is looked at.
        if self.need(32, source).is_err() && self.input.len() * 8 < self.bit + 1 {
            return Err(Starved);
        }
        Ok(self.peek_buffered())
    }

    fn skip(&mut self, bits: u32, source: &mut Source) -> Decode<()> {
        self.need(bits as usize, source)?;
        let to = self.bit + bits as usize;
        self.input.drain(..to / 8);
        self.bit = to % 8;
        Ok(())
    }

    fn take(&mut self, bits: u32, source: &mut Source) -> Decode<u32> {
        let v = self.peek(source)?;
        self.skip(bits, source)?;
        Ok(if bits == 0 { 0 } else { v >> (32 - bits) })
    }

    fn code(&mut self, table: &Codes, source: &mut Source) -> Decode<Option<(i32, u32)>> {
        let next = self.peek(source)?;
        let found = table.find(next);
        if let Some((_, length)) = found {
            self.skip(length, source)?;
        }
        Ok(found)
    }

    // Commands.

    /// A command written to `CMD`.
    pub fn command(&mut self, v: u32, source: &mut Source) -> bool {
        (self.error, self.start_code) = (false, false);
        if v >> 28 == 0 {
            // bclr: forget the input, and start at a bit of what comes.
            (self.pending, self.bit) = (None, 0);
            self.input.clear();
            let bits = v & 127;
            if bits != 0 {
                // Takes effect on the next quadword.
                if let Some(q) = source() {
                    self.input.extend(q.iter().flat_map(|w| w.to_le_bytes()));
                    self.input.drain(..bits as usize / 8);
                    self.bit = bits as usize % 8;
                } else {
                    self.pending = Some(v);
                }
            }
            return self.pending.is_none();
        }
        self.pending = Some(v);
        self.resume(source)
    }

    /// Go on with a command that waited. True when it is done.
    pub fn resume(&mut self, source: &mut Source) -> bool {
        let Some(v) = self.pending else { return false };
        // Keep what arrives, so that a command can start over.
        let mut taken = vec![];
        let (bit, held, output) = (self.bit, self.input.clone(), self.output.len());
        let (predictors, matrices) = (self.predictors, self.matrices);
        let mut keeping = || {
            let q = source();
            taken.extend(q);
            q
        };
        match self.run(v, &mut keeping) {
            Ok(()) => {
                self.pending = None;
                true
            }
            Err(Starved) => {
                (self.bit, self.input, self.predictors, self.matrices) = (bit, held, predictors, matrices);
                self.input.extend(taken.iter().flatten().flat_map(|w: &u64| w.to_le_bytes()));
                self.output.truncate(output);
                false
            }
        }
    }

    fn run(&mut self, v: u32, source: &mut Source) -> Decode<()> {
        let skip = v & 63;
        match v >> 28 {
            0 => {
                self.need(128, source)?;
                let bits = v & 127;
                self.skip(bits, source)
            }
            1 => self.decode_slice(v, source),
            2 => self.decode_macroblock(v, source),
            3 => {
                self.skip(skip, source)?;
                let table = match v >> 26 & 3 {
                    0 => tables::address_increment(),
                    1 => match self.control >> 24 & 7 {
                        2 => tables::type_p(),
                        3 => tables::type_b(),
                        4 => tables::type_d(),
                        _ => tables::type_i(),
                    },
                    2 => tables::motion(),
                    _ => tables::dual_prime(),
                };
                let found = self.code(table, source)?;
                self.error = found.is_none();
                let (mut value, mut length) = found.unwrap_or((0, 0));
                if v >> 26 & 3 == 2 && value != 0 {
                    if self.take(1, source)? != 0 {
                        value = -value;
                    }
                    length += 1;
                }
                self.result = length << 16 | value as u32 & 0xffff;
                Ok(())
            }
            4 => {
                self.skip(skip, source)?;
                self.result = self.peek(source)?;
                Ok(())
            }
            5 => {
                self.skip(skip, source)?;
                let which = (v >> 27 & 1) as usize;
                // Given in zigzag order.
                for &at in &SCANS[0] {
                    self.matrices[which][at as usize] = self.take(8, source)? as u8;
                }
                Ok(())
            }
            6 => {
                for n in 0..16 {
                    let v = self.take(16, source)? as u16;
                    self.colours[n] = v.swap_bytes();
                }
                Ok(())
            }
            7 => self.convert(v, source),
            8 => self.pack(v, source),
            9 => {
                self.thresholds = [v & 0x1ff, v >> 16 & 0x1ff];
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// The coefficients of one block.
    fn block(&mut self, component: usize, intra: bool, scale: i32, source: &mut Source) -> Decode<[i32; 64]> {
        let mpeg1 = self.control >> 23 & 1 != 0;
        let scan = &SCANS[(self.control >> 20 & 1) as usize];
        let matrix = self.matrices[!intra as usize];
        let table = if intra && self.control >> 21 & 1 != 0 { tables::dct_one() } else { tables::dct_zero() };
        let mut block = [0i32; 64];
        let mut n = 0;
        if intra {
            let sizes = if component == 0 { tables::dc_luminance() } else { tables::dc_chrominance() };
            let size = self.code(sizes, source)?.map_or(0, |c| c.0 as u32);
            if size != 0 {
                let bits = self.take(size, source)? as i32;
                // Values that start with a zero are negative.
                let difference = if bits >> (size - 1) == 0 { bits - (1 << size) + 1 } else { bits };
                self.predictors[component] += difference;
            }
            block[0] = self.predictors[component] * (8 >> self.intra_precision());
            n = 1;
        }
        loop {
            let next = self.peek(source)?;
            let (run, mut level) = if !intra && n == 0 && next >> 31 != 0 {
                self.skip(1, source)?;
                (0, if self.take(1, source)? != 0 { -1 } else { 1 })
            } else {
                match self.code(table, source)? {
                    Some((END, _)) => break,
                    Some((ESCAPE, _)) => {
                        let run = self.take(6, source)?;
                        let level = if !mpeg1 {
                            (self.take(12, source)? as i32) << 20 >> 20
                        } else {
                            match self.take(8, source)? as i32 {
                                0 => self.take(8, source)? as i32,
                                128 => self.take(8, source)? as i32 - 256,
                                l => (l << 24) >> 24,
                            }
                        };
                        (run, level)
                    }
                    Some((value, _)) => {
                        let level = value & 255;
                        (value as u32 >> 8, if self.take(1, source)? != 0 { -level } else { level })
                    }
                    None => {
                        self.error = true;
                        break;
                    }
                }
            };
            n += run as usize;
            if n > 63 {
                self.error = true;
                break;
            }
            let at = scan[n] as usize;
            let weight = matrix[at] as i32;
            level =
                if intra { level * weight * scale / 16 } else { (2 * level + level.signum()) * weight * scale / 32 };
            // MPEG-1 keeps coefficients odd.
            if mpeg1 && level & 1 == 0 {
                level -= level.signum();
            }
            block[at] = level.clamp(-2048, 2047);
            n += 1;
        }
        // MPEG-2 keeps their sum odd.
        if !mpeg1 && block.iter().sum::<i32>() & 1 == 0 {
            block[63] ^= 1;
        }
        Ok(block)
    }

    /// A macroblock, as far as reading the stream takes it.
    fn macroblock(
        &mut self,
        intra: bool,
        pattern: u32,
        scale_code: u32,
        interlaced: bool,
        source: &mut Source,
    ) -> Decode<Coded> {
        let scale = if self.control >> 22 & 1 != 0 { NONLINEAR[scale_code as usize] } else { 2 * scale_code as i32 };
        let mut coefficients = [0; 384];
        for n in 0..6usize {
            if pattern & 32 >> n == 0 {
                continue;
            }
            let block = self.block(n.saturating_sub(3), intra, scale, source)?;
            coefficients[64 * n..64 * (n + 1)].copy_from_slice(&block);
        }
        Ok(Coded { coefficients, intra, interlaced })
    }

    fn reset_predictors(&mut self) {
        self.predictors = [128 << self.intra_precision(); 3];
    }

    /// `bdec`: one macroblock, as signed 16-bit values.
    fn decode_macroblock(&mut self, v: u32, source: &mut Source) -> Decode<()> {
        let (intra, reset, interlaced) = (v >> 27 & 1 != 0, v >> 26 & 1 != 0, v >> 25 & 1 != 0);
        self.skip(v & 63, source)?;
        if reset {
            self.reset_predictors();
        }
        self.pattern = 63;
        if !intra {
            self.pattern = self.code(tables::block_pattern(), source)?.map_or(0, |c| c.0 as u32);
        }
        let values = samples(&self.macroblock(intra, self.pattern, v >> 16 & 31, interlaced, source)?);
        for eight in values.chunks_exact(8) {
            let half = |k: usize| (0..4).fold(0u64, |v, n| v | (eight[k + n] as u16 as u64) << (16 * n));
            self.output.push_back([half(0), half(4)]);
        }
        self.start_code = self.at_start_code(source);
        Ok(())
    }

    fn at_start_code(&mut self, source: &mut Source) -> bool {
        self.peek(source).is_ok_and(|next| next >> 9 == 0)
    }

    /// `idec`: the macroblocks of an intra slice, as colours.
    fn decode_slice(&mut self, v: u32, source: &mut Source) -> Decode<()> {
        let (dct_type, signed, dither, short) =
            (v >> 24 & 1 != 0, v >> 25 & 1 != 0, v >> 26 & 1 != 0, v >> 27 & 1 != 0);
        let mut scale_code = v >> 16 & 31;
        self.skip(v & 63, source)?;
        self.reset_predictors();
        let mut interlaced = dct_type && self.take(1, source)? != 0;
        // The whole slice is read first, and then transformed at once.
        let mut slice = vec![];
        loop {
            slice.push(self.macroblock(true, 63, scale_code, interlaced, source)?);
            if self.error || self.at_start_code(source) {
                break;
            }
            let increment = self.code(tables::address_increment(), source)?;
            let kind = self.code(tables::type_i(), source)?;
            let (Some(_), Some((kind, _))) = (increment, kind) else {
                self.error = true;
                break;
            };
            if kind & 16 != 0 {
                scale_code = self.take(5, source)?;
            }
            interlaced = dct_type && self.take(1, source)? != 0;
        }
        let pixels = match &mut self.card {
            Some(card) if slice.len() >= BATCH => decode_on_card(card, &slice, self.thresholds),
            _ => decode(&slice, self.thresholds),
        };
        self.emit(&pixels, short, dither, signed);
        self.start_code = true;
        Ok(())
    }

    /// Put pixels into the output, as 32 or 16 bits.
    fn emit(&mut self, pixels: &[u32], short: bool, dither: bool, signed: bool) {
        let flip = if signed { 0x0080_8080 } else { 0 };
        if short {
            for (row, eight) in pixels.chunks_exact(8).enumerate() {
                let value = |n: usize| {
                    let mut p = eight[n];
                    if dither {
                        // Rows are sixteen pixels, so eight begin at 0 or 8.
                        p = dithered(p, DITHER[row / 2 % 4][n % 4]);
                    }
                    narrow(p ^ flip) as u64
                };
                let half = |k: usize| (0..4).fold(0u64, |v, n| v | value(k + n) << (16 * n));
                self.output.push_back([half(0), half(4)]);
            }
        } else {
            for four in pixels.chunks_exact(4) {
                let pair = |k: usize| (four[k] ^ flip) as u64 | ((four[k + 1] ^ flip) as u64) << 32;
                self.output.push_back([pair(0), pair(2)]);
            }
        }
    }

    /// `csc`: macroblocks of 8-bit values to colours.
    fn convert(&mut self, v: u32, source: &mut Source) -> Decode<()> {
        let (count, dither, short) = ((v & 0x7ff) as usize, v >> 26 & 1 != 0, v >> 27 & 1 != 0);
        let mut input = Vec::with_capacity(count * 384);
        for _ in 0..count * 384 {
            input.push(self.take(8, source)? as u8);
        }
        let pixels = match &mut self.card {
            Some(card) if count >= BATCH => convert_on_card(card, &input, self.thresholds),
            _ => input
                .chunks_exact(384)
                .flat_map(|m| colours(m.try_into().expect("a macroblock"), self.thresholds))
                .collect(),
        };
        self.emit(&pixels, short, dither, false);
        Ok(())
    }

    /// `pack`: macroblocks of 32-bit colours to 16 bits or to 4-bit indices.
    fn pack(&mut self, v: u32, source: &mut Source) -> Decode<()> {
        let (count, short) = ((v & 0x7ff) as usize, v >> 27 & 1 != 0);
        for _ in 0..count {
            let mut pixels = [0u32; 256];
            for p in &mut pixels {
                *p = self.take(32, source)?.swap_bytes();
            }
            if short {
                self.emit(&pixels, true, false, false);
                continue;
            }
            // The nearest of the sixteen colours.
            let indices = pixels.map(|p| {
                let part = |c: u16, n: u32| (c >> n & 31) as i32;
                let p = narrow(p);
                let distance = |&c: &u16| [0, 5, 10].iter().map(|&n| (part(c, n) - part(p, n)).pow(2)).sum::<i32>();
                (0..16).min_by_key(|&n| distance(&self.colours[n])).unwrap_or(0) as u64
            });
            for eight in indices.chunks_exact(32) {
                let half = |k: usize| (0..16).fold(0u64, |v, n| v | eight[k + n] << (4 * n));
                self.output.push_back([half(0), half(16)]);
            }
        }
        Ok(())
    }
}

/// A 32-bit pixel as 16 bits; the middle alpha becomes the alpha bit.
fn narrow(p: u32) -> u16 {
    ((p >> 3 & 31) | (p >> 11 & 31) << 5 | (p >> 19 & 31) << 10 | ((p >> 24 == 0x40) as u32) << 15) as u16
}

/// Added to colours before they lose their low bits.
const DITHER: [[i32; 4]; 4] = [[-4, 0, -3, 1], [2, -2, 3, -1], [-3, 1, -4, 0], [3, -1, 2, -2]];

fn dithered(p: u32, by: i32) -> u32 {
    let part = |n: u32| (((p >> n & 255) as i32 + by).clamp(0, 255) as u32) << n;
    part(0) | part(8) | part(16) | p & 0xff00_0000
}

/// The terms of the transform: for each position, one per frequency.
fn cosines() -> &'static [[f32; 8]; 8] {
    static COSINES: std::sync::OnceLock<[[f32; 8]; 8]> = std::sync::OnceLock::new();
    COSINES.get_or_init(|| {
        std::array::from_fn(|x| {
            std::array::from_fn(|u| {
                let scale = if u == 0 { 0.5f32.sqrt() } else { 1.0 };
                0.5 * scale * ((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI / 16.0).cos()
            })
        })
    })
}

/// The inverse cosine transform of a block.
fn transform(block: &[i32]) -> [i32; 64] {
    let cosines = cosines();
    let mut rows = [0.0f32; 64];
    for y in 0..8 {
        for x in 0..8 {
            rows[y * 8 + x] = (0..8).map(|u| cosines[x][u] * block[y * 8 + u] as f32).sum();
        }
    }
    std::array::from_fn(|k| {
        let (x, y) = (k % 8, k / 8);
        (0..8).map(|v| cosines[y][v] * rows[v * 8 + x]).sum::<f32>().round() as i32
    })
}

/// The values of a macroblock: 256 of `Y`, then 64 of `Cb` and 64 of `Cr`.
/// `ipu.wgsl` does the same.
fn samples(coded: &Coded) -> [i32; 384] {
    let mut out = [0; 384];
    for (n, block) in coded.coefficients.chunks_exact(64).enumerate() {
        for (k, v) in transform(block).into_iter().enumerate() {
            let (x, y) = (k % 8, k / 8);
            let at = match n {
                // Field blocks hold every other line.
                0..=3 if coded.interlaced => (n / 2 + 2 * y) * 16 + 8 * (n % 2) + x,
                0..=3 => (8 * (n / 2) + y) * 16 + 8 * (n % 2) + x,
                _ => 256 + 64 * (n - 4) + k,
            };
            out[at] = if coded.intra { v.clamp(0, 255) } else { v.clamp(-256, 255) };
        }
    }
    out
}

/// The colours of intra macroblocks.
fn decode(slice: &[Coded], thresholds: [u32; 2]) -> Vec<u32> {
    slice.iter().flat_map(|coded| colours(&samples(coded).map(|v| v as u8), thresholds)).collect()
}

/// The colours of a macroblock of `Y`, `Cb` and `Cr`, as the hardware rounds
/// them. `ipu.wgsl` does the same.
fn colours(m: &[u8; 384], thresholds: [u32; 2]) -> Vec<u32> {
    (0..256)
        .map(|n| {
            let (x, y) = (n % 16, n / 16);
            let chroma = y / 2 * 8 + x / 2;
            let luma = 0x95 * (m[n] as i32 - 16).max(0) >> 6;
            let (cb, cr) = (m[256 + chroma] as i32 - 128, m[320 + chroma] as i32 - 128);
            let part = |v: i32| ((luma + v + 1) >> 1).clamp(0, 255) as u32;
            let r = part(0xcc * cr >> 6);
            let g = part((-0x68 * cr >> 6) + (-0x32 * cb >> 6));
            let b = part(0x102 * cb >> 6);
            // Dark colours may be made clear.
            let below = |t: u32| r < t && g < t && b < t;
            if below(thresholds[0]) {
                0
            } else {
                r | g << 8 | b << 16 | if below(thresholds[1]) { 0x40 << 24 } else { 0x80 << 24 }
            }
        })
        .collect()
}

/// [`colours`] of many macroblocks at once.
fn convert_on_card(card: &mut Rasterizer, input: &[u8], thresholds: [u32; 2]) -> Vec<u32> {
    let data = input.chunks_exact(4).map(|w| u32::from_le_bytes(w.try_into().expect("four bytes"))).collect();
    on_card(card, data, input.len() / 384, thresholds, false)
}

/// [`decode`] on the graphics card.
fn decode_on_card(card: &mut Rasterizer, slice: &[Coded], thresholds: [u32; 2]) -> Vec<u32> {
    let mut data: Vec<u32> = cosines().iter().flatten().map(|c| c.to_bits()).collect();
    for coded in slice {
        data.push(coded.interlaced as u32);
        data.extend(coded.coefficients.map(|v| v as u32));
    }
    on_card(card, data, slice.len(), thresholds, true)
}

/// Run `ipu.wgsl` over `count` macroblocks, given as values or coefficients.
fn on_card(card: &mut Rasterizer, data: Vec<u32>, count: usize, thresholds: [u32; 2], coded: bool) -> Vec<u32> {
    // Sixteen macroblocks beside each other.
    let (width, height) = (256, 16 * count.div_ceil(16) as u32);
    let mut batch = Batch::new(4);
    batch.data = data;
    let area = Bounds { left: 0, right: width, top: 0, bottom: height };
    batch.push(&[thresholds[0], thresholds[1], count as u32, coded as u32], area);
    let mut color = vec![0; (width * height) as usize];
    let surface = Surface { width, height, color: &mut color, depth: &mut [], changed: 0..height };
    card.draw(&mut batch, surface);
    let at = |n: usize, k: usize| (n / 16 * 16 + k / 16) * width as usize + n % 16 * 16 + k % 16;
    (0..count).flat_map(|n| (0..256).map(move |k| at(n, k))).map(|at| color[at]).collect()
}

impl Machine {
    /// A command written to the unit's `CMD`.
    pub(crate) fn ipu_command(&mut self, v: u32) {
        let mut ipu = std::mem::replace(&mut self.hw.ipu, Ipu::new());
        if ipu.command(v, &mut || self.ipu_take()) {
            self.hw.raise(INTERRUPT);
        }
        self.hw.ipu = ipu;
        self.ipu_run();
    }

    /// Move what can move: input from its channel, a waiting command, and
    /// output to its channel.
    pub(crate) fn ipu_run(&mut self) {
        let mut ipu = std::mem::replace(&mut self.hw.ipu, Ipu::new());
        while ipu.hungry() {
            let Some(q) = self.ipu_take() else { break };
            ipu.push(q);
        }
        if ipu.busy() && ipu.resume(&mut || self.ipu_take()) {
            self.hw.raise(INTERRUPT);
        }
        self.ipu_give(&mut ipu);
        self.hw.ipu = ipu;
    }

    fn register(&self, channel: u32, at: u32) -> u32 {
        self.hw.other.get(&(BASES[channel as usize] + at)).copied().unwrap_or(0)
    }

    fn set_register(&mut self, channel: u32, at: u32, v: u32) {
        self.hw.other.insert(BASES[channel as usize] + at, v);
    }

    fn finish(&mut self, channel: u32) {
        let control = self.register(channel, 0);
        self.set_register(channel, 0, control & !0x100);
        self.hw.raise_dma(channel);
    }

    /// The next quadword of the channel into the unit, which may follow a chain
    /// of tags.
    fn ipu_take(&mut self) -> Option<[u64; 2]> {
        // A chain of empty tags that never ends would hang the host.
        for _ in 0..0x1000 {
            let control = self.register(TO, 0);
            if control & 0x100 == 0 {
                return None;
            }
            let chain = control >> 2 & 3 == 1;
            let (madr, qwc) = (self.register(TO, 0x10), self.register(TO, 0x20) & 0xffff);
            // Whether the tag in hand is the last.
            let last = !chain || matches!(control >> 28 & 7, 0 | 7) || control & 0x80 != 0 && control >> 31 != 0;
            if qwc != 0 {
                let q = self.quad_at(madr);
                self.set_register(TO, 0x10, madr.wrapping_add(16));
                self.set_register(TO, 0x20, qwc - 1);
                if qwc == 1 && last {
                    self.finish(TO);
                }
                return Some(q);
            }
            // A chain that was not begun has no tag yet.
            if !chain || last && control >> 16 != 0 {
                self.finish(TO);
                return None;
            }
            let tadr = self.register(TO, 0x30);
            let tag = self.quad_at(tadr)[0];
            let (count, id, address) = (tag as u32 & 0xffff, tag >> 28 & 7, (tag >> 32) as u32);
            let after = tadr.wrapping_add(16);
            let madr = if matches!(id, 0 | 3 | 4) { address } else { after };
            let next = match id {
                1 => after.wrapping_add(16 * count),
                2 => address,
                5 | 6 => {
                    self.report("a call in the chain into the image unit".into());
                    after
                }
                _ => after,
            };
            self.set_register(TO, 0, control & 0xffff | tag as u32 & 0xffff_0000);
            self.set_register(TO, 0x10, madr);
            self.set_register(TO, 0x20, count);
            self.set_register(TO, 0x30, next);
        }
        None
    }

    /// Output to memory, as far as the channel asks.
    fn ipu_give(&mut self, ipu: &mut Ipu) {
        if self.register(FROM, 0) & 0x100 == 0 {
            return;
        }
        let (mut madr, mut qwc) = (self.register(FROM, 0x10), self.register(FROM, 0x20) & 0xffff);
        while qwc != 0 {
            let Some(q) = ipu.output.pop_front() else { break };
            let at = if madr & 0x8000_0000 != 0 { 0x7000_0000 | madr & 0x3ff0 } else { madr & (RAM as u32 - 1) & !15 };
            self.store64(at, q[0]);
            self.store64(at + 8, q[1]);
            (madr, qwc) = (madr.wrapping_add(16), qwc - 1);
        }
        self.set_register(FROM, 0x10, madr);
        self.set_register(FROM, 0x20, qwc);
        if qwc == 0 {
            self.finish(FROM);
        }
    }
}

#[cfg(test)]
mod tests;
