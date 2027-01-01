//! Reads `.p8` text carts and `.p8.png` picture carts.

use anyhow::{bail, ensure, Context, Result};
use std::path::Path;

/// Bytes of a cart's data: graphics, map, flags, music and sound effects.
pub const ROM: usize = 0x4300;

pub struct Cart {
    pub rom: Vec<u8>,
    /// The program, in P8SCII.
    pub code: Vec<u8>,
}

const HEADER: &[u8] = b"pico-8 cartridge";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Whether a file of this name and these contents is a cart. Only the name
/// tells a picture cart from another picture.
pub fn is_cart(name: &str, bytes: &[u8]) -> bool {
    bytes.starts_with(HEADER) || name.to_ascii_lowercase().ends_with(".p8.png") && bytes.starts_with(PNG)
}

impl Cart {
    pub fn load(bytes: &[u8]) -> Result<Cart> {
        Cart::load_beside(bytes, None)
    }

    /// As [`Cart::load`], with the folder that `#include` lines are read from.
    pub fn load_beside(bytes: &[u8], folder: Option<&Path>) -> Result<Cart> {
        if bytes.starts_with(PNG) {
            from_png(bytes)
        } else {
            ensure!(bytes.starts_with(HEADER), "not a PICO-8 cart");
            from_text(&String::from_utf8_lossy(bytes), folder)
        }
    }
}

/// The characters that `.p8` files write for P8SCII 128 to 153.
const GLYPHS: [char; 26] = [
    '█', '▒', '🐱', '⬇', '░', '✽', '●', '♥', '☉', '웃', '⌂', '⬅', '😐', '♪', '🅾', '◆', '…', '➡', '★', '⧗', '⬆', 'ˇ',
    '∧', '❎', '▤', '▥',
];

fn p8scii(line: &str, out: &mut Vec<u8>) {
    for c in line.chars() {
        if c.is_ascii() {
            out.push(c as u8);
        } else if let Some(i) = GLYPHS.iter().position(|&g| g == c) {
            out.push(128 + i as u8);
        } else if c != '\u{fe0f}' {
            out.push(b'?');
        }
    }
}

fn hex(s: &[u8]) -> u32 {
    s.iter().fold(0, |n, &c| n << 4 | (c as char).to_digit(16).unwrap_or(0))
}

/// The code of a file that a cart includes: Lua, another cart's code, or one
/// of its tabs, as `other.p8:1`.
fn included(line: &str, folder: Option<&Path>, out: &mut Vec<u8>) -> Result<()> {
    let folder = folder.with_context(|| format!("cannot read what '{line}' includes"))?;
    let mut file = line.trim_start_matches("#include").trim();
    let mut tab = None;
    if let Some((name, number)) = file.rsplit_once(':') {
        if let Ok(n) = number.parse::<usize>() {
            (file, tab) = (name, Some(n));
        }
    }
    let path = folder.join(file);
    let text = std::fs::read_to_string(&path).with_context(|| format!("cannot include {}", path.display()))?;
    let lua = if text.starts_with("pico-8 cartridge") {
        let lines = text.lines().skip_while(|l| *l != "__lua__").skip(1);
        lines.take_while(|l| !(l.starts_with("__") && l.ends_with("__"))).collect::<Vec<_>>().join("\n")
    } else {
        text
    };
    // Tabs are parted by a line of `-->8`.
    let mut at = 0;
    for l in lua.lines() {
        if l.starts_with("-->8") {
            at += 1;
        }
        if tab.is_none_or(|t| t == at) {
            p8scii(l, out);
            out.push(b'\n');
        }
    }
    Ok(())
}

fn from_text(text: &str, folder: Option<&Path>) -> Result<Cart> {
    let mut rom = vec![0; ROM];
    let mut code = vec![];
    // Sound effects that the file leaves out still have a speed.
    for s in 0..64 {
        rom[0x3200 + s * 68 + 65] = 16;
    }
    for m in 0..64 {
        rom[0x3100 + m * 4..][..4].copy_from_slice(&[0x41, 0x42, 0x43, 0x44]);
    }
    let (mut section, mut row) = ("", 0);
    for line in text.lines() {
        if line.len() > 4 && line.starts_with("__") && line.ends_with("__") {
            (section, row) = (line, 0);
            continue;
        }
        let b = line.as_bytes();
        match section {
            "__lua__" if line.starts_with("#include ") => included(line, folder, &mut code)?,
            "__lua__" => {
                p8scii(line, &mut code);
                code.push(b'\n');
            }
            // A digit per pixel, the left one first: the low half of its byte.
            "__gfx__" if row < 128 => {
                for (x, c) in b.iter().take(128).enumerate() {
                    rom[row * 64 + x / 2] |= (hex(&[*c]) as u8) << (4 * (x % 2));
                }
            }
            "__gff__" if row < 2 => pairs(b, &mut rom[0x3000 + row * 128..][..128]),
            "__map__" if row < 32 => pairs(b, &mut rom[0x2000 + row * 128..][..128]),
            "__sfx__" if row < 64 && b.len() >= 168 => {
                let at = 0x3200 + row * 68;
                for i in 0..4 {
                    rom[at + 64 + i] = hex(&b[i * 2..i * 2 + 2]) as u8;
                }
                for n in 0..32 {
                    let d = &b[8 + n * 5..13 + n * 5];
                    let (pitch, wave, vol, effect) = (hex(&d[..2]), hex(&d[2..3]), hex(&d[3..4]), hex(&d[4..]));
                    let v = pitch & 63 | (wave & 7) << 6 | (vol & 7) << 9 | (effect & 7) << 12 | (wave >> 3) << 15;
                    rom[at + n * 2..][..2].copy_from_slice(&(v as u16).to_le_bytes());
                }
            }
            "__music__" if row < 64 && b.len() >= 11 => {
                let flags = hex(&b[..2]);
                for ch in 0..4 {
                    let v = hex(&b[3 + ch * 2..5 + ch * 2]) as u8 & 0x7f;
                    rom[0x3100 + row * 4 + ch] = v | if flags & 1 << ch != 0 { 0x80 } else { 0 };
                }
            }
            _ => {}
        }
        row += 1;
    }
    Ok(Cart { rom, code })
}

fn pairs(text: &[u8], into: &mut [u8]) {
    for (b, d) in into.iter_mut().zip(text.chunks_exact(2)) {
        *b = hex(d) as u8;
    }
}

/// A picture cart hides a byte in the low two bits of each pixel's channels.
fn from_png(bytes: &[u8]) -> Result<Cart> {
    let (mut at, mut data, mut size) = (8, vec![], (0, 0));
    while at + 12 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[at..at + 4].try_into()?) as usize;
        let body = bytes.get(at + 8..at + 8 + len).context("cut short")?;
        match &bytes[at + 4..at + 8] {
            b"IHDR" => {
                ensure!(body.len() >= 13 && body[8..13] == [8, 6, 0, 0, 0], "a cart's picture is 8-bit RGBA");
                size = (
                    u32::from_be_bytes(body[..4].try_into()?) as usize,
                    u32::from_be_bytes(body[4..8].try_into()?) as usize,
                );
            }
            b"IDAT" => data.extend_from_slice(body),
            _ => {}
        }
        at += 12 + len;
    }
    let (w, h) = size;
    ensure!((w, h) == (160, 205), "a cart's picture is 160 by 205, not {w} by {h}");
    let stride = w * 4;
    let raw = crate::inflate::inflate(data.get(2..).context("no picture")?, (stride + 1) * h)
        .context("the picture cannot be unpacked")?;
    ensure!(raw.len() == (stride + 1) * h, "the picture is cut short");
    let mut pixels = vec![0u8; stride * h];
    for y in 0..h {
        let filter = raw[y * (stride + 1)];
        for x in 0..stride {
            let i = y * stride + x;
            let a = if x >= 4 { pixels[i - 4] as i32 } else { 0 };
            let b = if y > 0 { pixels[i - stride] as i32 } else { 0 };
            let c = if x >= 4 && y > 0 { pixels[i - stride - 4] as i32 } else { 0 };
            let p = match filter {
                0 => 0,
                1 => a,
                2 => b,
                3 => (a + b) / 2,
                4 => {
                    let (pa, pb, pc) = ((b - c).abs(), (a - c).abs(), (a + b - 2 * c).abs());
                    if pa <= pb && pa <= pc {
                        a
                    } else if pb <= pc {
                        b
                    } else {
                        c
                    }
                }
                _ => bail!("unknown PNG filter {filter}"),
            };
            pixels[i] = raw[y * (stride + 1) + 1 + x].wrapping_add(p as u8);
        }
    }
    let hidden: Vec<u8> =
        pixels.chunks_exact(4).map(|p| (p[3] & 3) << 6 | (p[0] & 3) << 4 | (p[1] & 3) << 2 | p[2] & 3).collect();
    Ok(Cart { rom: hidden[..ROM].to_vec(), code: unpack(&hidden[ROM..0x8000]) })
}

/// The program of a picture cart, which may be compressed either of two ways.
fn unpack(s: &[u8]) -> Vec<u8> {
    let length = (s[4] as usize) << 8 | s[5] as usize;
    let mut out: Vec<u8> = Vec::with_capacity(length);
    let copy = |out: &mut Vec<u8>, back: usize, n: usize| {
        for _ in 0..n {
            let c = out.len().checked_sub(back).map_or(0, |i| out[i]);
            out.push(c);
        }
    };
    if s.starts_with(b"\0pxa") {
        let mut bit = 8 * 8;
        let mut read = |n: u32| {
            (0..n).fold(0usize, |v, i| {
                let b = s.get(bit / 8).map_or(0, |&b| b >> (bit % 8) & 1);
                bit += 1;
                v | (b as usize) << i
            })
        };
        let mut front: Vec<u8> = (0..=255).collect();
        while out.len() < length {
            if read(1) == 1 {
                let mut unary = 0;
                while read(1) == 1 && unary < 8 {
                    unary += 1;
                }
                let i = (read(4 + unary) + (((1 << unary) - 1) << 4)) & 255;
                let c = front.remove(i);
                front.insert(0, c);
                out.push(c);
            } else {
                let width = if read(1) == 0 {
                    15
                } else if read(1) == 0 {
                    10
                } else {
                    5
                };
                let back = read(width) + 1;
                if width == 10 && back == 1 {
                    // A stretch that is not compressed.
                    loop {
                        let c = read(8) as u8;
                        if c == 0 {
                            break;
                        }
                        out.push(c);
                    }
                } else {
                    let mut n = 3;
                    loop {
                        let part = read(3);
                        n += part;
                        if part != 7 {
                            break;
                        }
                    }
                    copy(&mut out, back, n);
                }
            }
        }
    } else if s.starts_with(b":c:\0") {
        const COMMON: &[u8] = b"\n 0123456789abcdefghijklmnopqrstuvwxyz!#%(){}[]<>+=/*:;.,~_";
        let mut i = 8;
        while out.len() < length && i + 1 < s.len() {
            let c = s[i] as usize;
            i += 1;
            if c == 0 {
                out.push(s[i]);
                i += 1;
            } else if c <= COMMON.len() {
                out.push(COMMON[c - 1]);
            } else {
                let next = s[i] as usize;
                i += 1;
                copy(&mut out, (c - 0x3c) * 16 + (next & 15), (next >> 4) + 2);
            }
        }
    } else {
        out.extend(s.iter().take_while(|&&c| c != 0));
    }
    out
}
