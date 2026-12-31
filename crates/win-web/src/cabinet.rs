//! `cabinet.dll`'s reading of cabinets, through the functions that the program
//! gives it for files and memory. Only cabinets that are stored or packed with
//! MSZIP, and whole in one file, are read.

use crate::core::{alloc, bytes, call, cstr, free, global, write};
use std::collections::BTreeMap;

/// What a program's `FDICreate` was given.
#[derive(Clone, Copy)]
struct Functions {
    open: u32,
    read: u32,
    write: u32,
    close: u32,
    seek: u32,
}

fn contexts() -> &'static mut BTreeMap<u32, Functions> {
    global!(CONTEXTS: BTreeMap<u32, Functions> = BTreeMap::new())
}

//= ptr FDICreate(i32, i32, i32, i32, i32, i32, i32, i32, ptr)
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn x_FDICreate(
    _allocate: u32,
    _release: u32,
    open: u32,
    read: u32,
    write: u32,
    close: u32,
    seek: u32,
    _processor: u32,
    _error: u32,
) -> u32 {
    let handle = alloc(4);
    contexts().insert(handle, Functions { open, read, write, close, seek });
    handle
}
//= i32 FDIDestroy(ptr)
#[no_mangle]
pub extern "C" fn x_FDIDestroy(handle: u32) -> i32 {
    let had = contexts().remove(&handle).is_some();
    if had {
        free(handle);
    }
    had as i32
}

/// All of an open file.
fn contents(f: Functions, file: u32) -> Vec<u8> {
    let length = call(f.seek, &[file, 0, 2]) as i32;
    call(f.seek, &[file, 0, 0]);
    if length <= 0 {
        return Vec::new();
    }
    let at = alloc(length as u32);
    let got = (call(f.read, &[file, at, length as u32]) as i32).clamp(0, length);
    let all = bytes(at, got as u32).to_vec();
    free(at);
    all
}

fn u16_at(c: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(c.get(at..at + 2)?.try_into().ok()?) as usize)
}
fn u32_at(c: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(c.get(at..at + 4)?.try_into().ok()?) as usize)
}

struct Member {
    name: Vec<u8>,
    size: usize,
    start: usize,
    folder: usize,
    /// Date, time and attributes.
    stamp: [u16; 3],
}

/// The files of a cabinet and the unpacked bytes of each folder.
fn unpack(c: &[u8]) -> Option<(Vec<Member>, Vec<Vec<u8>>)> {
    if !c.starts_with(b"MSCF") {
        return None;
    }
    let (folders, files, flags) = (u16_at(c, 26)?, u16_at(c, 28)?, u16_at(c, 30)?);
    let mut at = 36;
    let (mut in_folder, mut in_data) = (0, 0);
    if flags & 4 != 0 {
        let reserved = u16_at(c, 36)?;
        (in_folder, in_data) = (*c.get(38)? as usize, *c.get(39)? as usize);
        at = 40 + reserved;
    }
    // Parts of a set are not followed.
    if flags & 3 != 0 {
        return None;
    }
    let mut data = Vec::new();
    for _ in 0..folders {
        let (mut block, blocks, kind) = (u32_at(c, at)?, u16_at(c, at + 4)?, u16_at(c, at + 6)? & 15);
        at += 8 + in_folder;
        let mut out = Vec::new();
        for _ in 0..blocks {
            let (packed, size) = (u16_at(c, block + 4)?, u16_at(c, block + 6)?);
            let from = block + 8 + in_data;
            let part = c.get(from..from + packed)?;
            block = from + packed;
            let before = out.len();
            match kind {
                0 => out.extend_from_slice(part),
                // Each block of MSZIP is "CK" and deflate, which may look back
                // into the blocks before it.
                1 => inflate(part.strip_prefix(b"CK")?, &mut out)?,
                _ => return None,
            }
            if out.len() - before != size {
                return None;
            }
        }
        data.push(out);
    }
    let mut at = u32_at(c, 16)?;
    let mut members = Vec::new();
    for _ in 0..files {
        let (size, start, folder) = (u32_at(c, at)?, u32_at(c, at + 4)?, u16_at(c, at + 8)?);
        let stamp = [u16_at(c, at + 10)? as u16, u16_at(c, at + 12)? as u16, u16_at(c, at + 14)? as u16];
        let name = c.get(at + 16..)?.split(|&b| b == 0).next()?.to_vec();
        at += 17 + name.len();
        members.push(Member { name, size, start, folder, stamp });
    }
    Some((members, data))
}

/// The bits of deflate, the lowest first.
struct Bits<'a> {
    from: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, n: u32) -> Option<u32> {
        let mut v = 0;
        for i in 0..n {
            let byte = *self.from.get(self.at / 8)?;
            v |= u32::from(byte >> (self.at % 8) & 1) << i;
            self.at += 1;
        }
        Some(v)
    }
}

/// A canonical Huffman code: how many codes each length has, and the symbols in
/// the order of their codes.
struct Code {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Code {
    fn new(lengths: &[u8]) -> Code {
        let mut counts = [0u16; 16];
        for &n in lengths {
            counts[n as usize] += 1;
        }
        counts[0] = 0;
        let mut symbols = Vec::new();
        for n in 1..16 {
            symbols.extend((0..lengths.len()).filter(|&s| lengths[s] == n).map(|s| s as u16));
        }
        Code { counts, symbols }
    }
    fn next(&self, bits: &mut Bits) -> Option<u16> {
        let (mut code, mut first, mut index) = (0u32, 0u32, 0u32);
        for n in 1..16 {
            code |= bits.take(1)?;
            let count = u32::from(self.counts[n]);
            if code < first + count {
                return self.symbols.get((index + code - first) as usize).copied();
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }
}

/// The lengths and distances of deflate: what a symbol starts at and how many
/// bits follow it.
fn run(symbol: u32, per_step: u32, base: u32) -> (u32, u32) {
    let extra = (symbol / per_step).saturating_sub(1);
    let start = if extra == 0 { symbol } else { (symbol % per_step + per_step) << extra };
    (base + start, extra)
}

/// Add what one deflate stream unpacks to.
fn inflate(from: &[u8], out: &mut Vec<u8>) -> Option<()> {
    let mut bits = Bits { from, at: 0 };
    loop {
        let last = bits.take(1)?;
        let (literals, distances) = match bits.take(2)? {
            0 => {
                let at = bits.at.div_ceil(8);
                let length = u16_at(from, at)?;
                out.extend_from_slice(from.get(at + 4..at + 4 + length)?);
                bits.at = (at + 4 + length) * 8;
                if last != 0 {
                    return Some(());
                }
                continue;
            }
            1 => {
                let lengths: Vec<u8> = (0..288).map(|s| if s < 144 { 8 } else if s < 256 { 9 } else if s < 280 { 7 } else { 8 }).collect();
                (Code::new(&lengths), Code::new(&[5; 30]))
            }
            2 => {
                let (nl, nd, nc) = (bits.take(5)? + 257, bits.take(5)? + 1, bits.take(4)? + 4);
                let mut lengths = [0u8; 19];
                for &i in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15].iter().take(nc as usize) {
                    lengths[i] = bits.take(3)? as u8;
                }
                let code = Code::new(&lengths);
                let mut all = Vec::new();
                while all.len() < (nl + nd) as usize {
                    let (value, times) = match code.next(&mut bits)? {
                        16 => (*all.last()?, bits.take(2)? + 3),
                        17 => (0, bits.take(3)? + 3),
                        18 => (0, bits.take(7)? + 11),
                        n => (n as u8, 1),
                    };
                    all.extend(std::iter::repeat_n(value, times as usize));
                }
                (Code::new(&all[..nl as usize]), Code::new(all.get(nl as usize..(nl + nd) as usize)?))
            }
            _ => return None,
        };
        loop {
            let symbol = u32::from(literals.next(&mut bits)?);
            if symbol < 256 {
                out.push(symbol as u8);
                continue;
            }
            if symbol == 256 {
                break;
            }
            let length = if symbol == 285 {
                258
            } else {
                let (start, extra) = run(symbol - 257, 4, 3);
                start + bits.take(extra)?
            };
            let (start, extra) = run(u32::from(distances.next(&mut bits)?), 2, 1);
            let distance = (start + bits.take(extra)?) as usize;
            let from = out.len().checked_sub(distance)?;
            for i in 0..length as usize {
                out.push(out[from + i]);
            }
        }
        if last != 0 {
            return Some(());
        }
    }
}

/// `FDINOTIFICATION`, and what the program's function says of it.
fn notify(to: u32, kind: u32, size: u32, name: u32, user: u32, file: u32, stamp: [u16; 3]) -> i32 {
    let at = alloc(40);
    bytes(at, 40).fill(0);
    let empty = alloc(1);
    write(empty, 0u8);
    write(at, size);
    write(at + 4, if name != 0 { name } else { empty });
    write(at + 8, empty);
    write(at + 12, empty);
    write(at + 16, user);
    write(at + 20, file);
    for (i, v) in stamp.iter().enumerate() {
        write(at + 24 + 2 * i as u32, *v);
    }
    let answer = call(to, &[kind, at]) as i32;
    free(at);
    free(empty);
    answer
}

//= i32 FDICopy(ptr, ptr, ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_FDICopy(handle: u32, name: u32, folder: u32, _flags: u32, tell: u32, _decrypt: u32, user: u32) -> i32 {
    let Some(f) = contexts().get(&handle).copied() else { return 0 };
    let mut path = cstr(folder).to_vec();
    path.extend_from_slice(cstr(name));
    path.push(0);
    let at = alloc(path.len() as u32);
    bytes(at, path.len() as u32).copy_from_slice(&path);
    // `_O_BINARY | _O_RDONLY`.
    let file = call(f.open, &[at, 0x8000, 0]);
    free(at);
    if file == u32::MAX {
        return 0;
    }
    let all = contents(f, file);
    call(f.close, &[file]);
    let Some((members, data)) = unpack(&all) else {
        crate::host::log("binlift: a cabinet could not be read");
        return 0;
    };
    // `fdintCABINET_INFO`.
    notify(tell, 0, 0, 0, user, 0, [0; 3]);
    for m in members {
        let Some(content) = data.get(m.folder).and_then(|d| d.get(m.start..m.start + m.size)) else { return 0 };
        let named = alloc(m.name.len() as u32 + 1);
        bytes(named, m.name.len() as u32).copy_from_slice(&m.name);
        write(named + m.name.len() as u32, 0u8);
        // `fdintCOPY_FILE`, which answers with where to write it, or 0 to skip.
        let out = notify(tell, 2, m.size as u32, named, user, 0, m.stamp);
        let mut done = out != -1;
        if out != 0 && out != -1 {
            if !content.is_empty() {
                let at = alloc(content.len() as u32);
                bytes(at, content.len() as u32).copy_from_slice(content);
                done = call(f.write, &[out as u32, at, content.len() as u32]) as usize == content.len();
                free(at);
            }
            // `fdintCLOSE_FILE_INFO`: the program closes it.
            done &= notify(tell, 3, 0, named, user, out as u32, m.stamp) != 0;
        }
        free(named);
        if !done {
            return 0;
        }
    }
    1
}

//= i32 FDIIsCabinet(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_FDIIsCabinet(handle: u32, file: u32, to: u32) -> i32 {
    let Some(f) = contexts().get(&handle).copied() else { return 0 };
    let all = contents(f, file);
    if !all.starts_with(b"MSCF") || all.len() < 36 {
        return 0;
    }
    if to != 0 {
        // `FDICABINETINFO`.
        bytes(to, 28).fill(0);
        write(to, u32_at(&all, 8).unwrap_or(0) as u32);
        for (i, from) in [26, 28, 32, 34].into_iter().enumerate() {
            write(to + 4 + 2 * i as u32, u16_at(&all, from).unwrap_or(0) as u16);
        }
    }
    1
}
