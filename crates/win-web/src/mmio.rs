//! winmm's files of chunks: in files, in memory, or by a procedure of the
//! program's.

use crate::core::{global, *};
use crate::files;
use std::collections::BTreeMap;

const RIFF: u32 = u32::from_le_bytes(*b"RIFF");
const LIST: u32 = u32::from_le_bytes(*b"LIST");
const MEMORY: u32 = u32::from_le_bytes(*b"MEM ");
const DOS: u32 = u32::from_le_bytes(*b"DOS ");

const NOT_FOUND: i32 = 257;
const CANNOT_READ: i32 = 261;
const CANNOT_WRITE: i32 = 262;
const CANNOT_SEEK: i32 = 263;
const NO_CHUNK: i32 = 265;
const UNBUFFERED: i32 = 266;
const BAD_HANDLE: i32 = 5;
const DIRTY: u32 = 0x1000_0000;

#[derive(Clone, Copy)]
enum Place {
    File(i64),
    /// Where it is, how much of it is filled, its size, and by how much it may grow.
    Memory { at: u32, filled: u32, size: u32, grow: u32, own: bool },
    /// A procedure, and the `MMIOINFO` that it is given.
    Procedure { f: u32, info: u32 },
}
#[derive(Clone, Copy)]
struct Stream {
    place: Place,
    position: u32,
    flags: u32,
    procedure: u32,
    kind: u32,
    /// What the program sees of a file by `mmioGetInfo`: where that is, how large,
    /// where it begins in the file and how much of it is filled.
    buffer: (u32, u32, u32, u32),
    own: bool,
}

#[derive(Default)]
struct Streams {
    all: BTreeMap<u32, Stream>,
    next: u32,
    procedures: BTreeMap<u32, u32>,
}
fn streams() -> &'static mut Streams {
    global!(STREAMS: Streams = Streams::default())
}
fn stream(h: u32) -> Option<&'static mut Stream> {
    streams().all.get_mut(&h)
}

/// Read from where the stream is: how much there was, or -1.
fn take(h: u32, to: u32, length: u32) -> i32 {
    let Some(s) = stream(h) else { return -1 };
    let done = match s.place {
        Place::File(file) => {
            files::x_SetFilePointer(file, s.position as i32, 0, 0);
            let done = alloc(4);
            let worked = files::x_ReadFile(file, to, length, done, 0) != 0;
            let n: i32 = read(done);
            free(done);
            if worked { n } else { -1 }
        }
        Place::Memory { at, filled, .. } => {
            let n = length.min(filled.saturating_sub(s.position));
            bytes(to, n).copy_from_slice(bytes(at + s.position, n));
            n as i32
        }
        Place::Procedure { f, info } => call(f, &[info, 0, to, length]) as i32,
    };
    if let Some(s) = stream(h).filter(|_| done > 0) {
        s.position += done as u32;
    }
    done
}
fn give(h: u32, from: u32, length: u32) -> i32 {
    let Some(s) = stream(h) else { return -1 };
    let done = match s.place {
        Place::File(file) => {
            files::x_SetFilePointer(file, s.position as i32, 0, 0);
            let done = alloc(4);
            let worked = files::x_WriteFile(file, from, length, done, 0) != 0;
            let n: i32 = read(done);
            free(done);
            if worked { n } else { -1 }
        }
        Place::Memory { mut at, filled, mut size, grow, own } => {
            let end = s.position.saturating_add(length);
            if end > size {
                if grow == 0 || !own {
                    return -1;
                }
                size = (end - size).div_ceil(grow) * grow + size;
                at = memory().realloc(at, size);
                if at == 0 {
                    return -1;
                }
            }
            s.place = Place::Memory { at, filled: filled.max(end), size, grow, own };
            bytes(at + s.position, length).copy_from_slice(bytes(from, length));
            length as i32
        }
        Place::Procedure { f, info } => call(f, &[info, 1, from, length]) as i32,
    };
    if let Some(s) = stream(h).filter(|_| done > 0) {
        s.position += done as u32;
    }
    done
}
fn seek(h: u32, by: i32, from: u32) -> i32 {
    let Some(s) = stream(h) else { return -1 };
    let end = match s.place {
        Place::File(file) => files::x_GetFileSize(file, 0) as i64,
        Place::Memory { filled, .. } => filled as i64,
        // Where it is, it knows without the procedure.
        Place::Procedure { .. } if (by, from) == (0, 1) => return s.position as i32,
        Place::Procedure { f, info } => {
            // From the place that this knows, as the program may have read ahead.
            let (by, from) = match from {
                1 => (s.position as i32 + by, 0),
                2 => (call(f, &[info, 2, 0, 2]) as i32 - by, 0),
                _ => (by, from),
            };
            let at = call(f, &[info, 2, by as u32, from]) as i32;
            if let Some(s) = stream(h).filter(|_| at >= 0) {
                s.position = at as u32;
            }
            return at;
        }
    };
    let to = match from {
        0 => by as i64,
        1 => s.position as i64 + by as i64,
        // Windows takes it from the end, whatever is written of it.
        2 => end - by as i64,
        _ => return -1,
    };
    if to < 0 || (matches!(s.place, Place::Memory { .. }) && to > end) {
        return -1;
    }
    s.position = to as u32;
    to as i32
}

//= i32 mmioOpenA(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_mmioOpenA(name: u32, info: u32, flags: u32) -> i32 {
    let error = |e: i32| {
        if info != 0 {
            write(info + 12, e);
        }
        0
    };
    let field = |at: u32| if info != 0 { read::<u32>(info + at) } else { 0 };
    let (kind, mut procedure) = (field(4), field(8));
    if procedure == 0 {
        procedure = streams().procedures.get(&kind).copied().unwrap_or(0);
    }
    if flags & 0x4000 != 0 && procedure == 0 {
        return (files::x_GetFileAttributesA(name) != -1) as i32;
    }
    if flags & 0x200 != 0 && procedure == 0 {
        return files::x_unlink(name).eq(&0) as i32;
    }
    let place = if procedure != 0 {
        let own = alloc(72);
        if info != 0 {
            bytes(own, 72).copy_from_slice(bytes(info, 72));
        }
        write(own, flags);
        write(own + 8, procedure);
        write(own + 44, 0u32);
        let result = call(procedure, &[own, 3, name, 0]) as i32;
        if result != 0 {
            free(own);
            return error(result);
        }
        Place::Procedure { f: procedure, info: own }
    } else if kind == MEMORY || (name == 0 && info != 0 && kind != DOS) {
        let (size, at, grow) = (field(20), field(24), field(48));
        if at != 0 {
            Place::Memory { at, filled: if flags & 0x1000 != 0 { 0 } else { size }, size, grow: 0, own: false }
        } else {
            Place::Memory { at: alloc(size), filled: 0, size, grow, own: true }
        }
    } else if name == 0 {
        // A file that is open already.
        Place::File(field(48) as i32 as i64)
    } else {
        let access = [0x8000_0000u32, 0x4000_0000, 0xc000_0000][(flags & 3).min(2) as usize];
        let file = files::x_CreateFileA(name, access, 3, 0, if flags & 0x1000 != 0 { 2 } else { 3 }, 0x80, 0);
        if file == -1 {
            return error(NOT_FOUND);
        }
        Place::File(file)
    };
    let all = streams();
    all.next += 1;
    let h = 0x3_0000 + all.next;
    let position = 0;
    all.all.insert(h, Stream { place, position, flags, procedure, kind, buffer: (0, 0, 0, 0), own: false });
    if flags & 0x1_0000 != 0 || (field(20) != 0 && matches!(place, Place::File(_))) {
        let size = if field(20) != 0 { field(20) } else { 8192 };
        x_mmioSetBuffer(h, field(24), size, 0);
    }
    error(0);
    h as i32
}
//= i32 mmioClose(i32, i32)
#[no_mangle]
pub extern "C" fn x_mmioClose(h: u32, flags: u32) -> i32 {
    let Some(s) = streams().all.remove(&h) else { return BAD_HANDLE };
    if s.own {
        free(s.buffer.0);
    }
    match s.place {
        Place::File(file) if flags & 0x10 == 0 => {
            files::close(file);
        }
        Place::File(_) => {}
        Place::Memory { at, own, .. } => {
            if own {
                free(at);
            }
        }
        Place::Procedure { f, info } => {
            let result = call(f, &[info, 4, flags, 0]) as i32;
            free(info);
            return result;
        }
    }
    0
}
//= i32 mmioRead(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_mmioRead(h: u32, to: u32, length: i32) -> i32 {
    if length < 0 { -1 } else { take(h, to, length as u32) }
}
//= i32 mmioWrite(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_mmioWrite(h: u32, from: u32, length: i32) -> i32 {
    if length < 0 { -1 } else { give(h, from, length as u32) }
}
//= i32 mmioSeek(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_mmioSeek(h: u32, by: i32, from: u32) -> i32 {
    seek(h, by, from)
}
//= i32 mmioFlush(i32, i32)
#[no_mangle]
pub extern "C" fn x_mmioFlush(h: u32, _flags: u32) -> i32 {
    // Nothing is held back.
    if stream(h).is_some() { 0 } else { BAD_HANDLE }
}

// ---- What the program sees of a file ---------------------------------------------------

//= i32 mmioSetBuffer(i32, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_mmioSetBuffer(h: u32, at: u32, size: u32, _flags: u32) -> i32 {
    let Some(s) = stream(h) else { return BAD_HANDLE };
    if s.own {
        free(s.buffer.0);
    }
    s.own = at == 0 && size != 0;
    s.buffer = (if s.own { alloc(size) } else { at }, size, s.position, 0);
    0
}
//= i32 mmioGetInfo(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_mmioGetInfo(h: u32, to: u32, _flags: u32) -> i32 {
    let Some(s) = stream(h) else { return BAD_HANDLE };
    bytes(to, 72).fill(0);
    let (at, size, start, filled) = match s.place {
        Place::Memory { at, filled, size, .. } => (at, size, 0, filled),
        _ => {
            // A place that is not in it is one before it is filled.
            if !(s.buffer.2..=s.buffer.2 + s.buffer.3).contains(&s.position) {
                (s.buffer.2, s.buffer.3) = (s.position, 0);
            }
            s.buffer
        }
    };
    let writes = if s.flags & 3 != 0 { at + size } else { at };
    let next = if at == 0 { 0 } else { at + s.position - start };
    let words = [s.flags, s.kind, s.procedure, 0, 0, size, at, next, at + filled, writes, start, s.position];
    words.into_iter().enumerate().for_each(|(i, v)| write(to + 4 * i as u32, v));
    write(to + 68, h);
    0
}
//= i32 mmioSetInfo(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_mmioSetInfo(h: u32, from: u32, _flags: u32) -> i32 {
    let Some(s) = stream(h) else { return BAD_HANDLE };
    let (at, next) = (read::<u32>(from + 24), read::<u32>(from + 28));
    let start = if matches!(s.place, Place::Memory { .. }) { 0 } else { s.buffer.2 };
    if at != 0 {
        // What the program wrote into it goes to the file.
        let dirty = read::<u32>(from) & DIRTY != 0;
        if dirty && !matches!(s.place, Place::Memory { .. }) {
            s.position = start;
            give(h, at, next - at);
        }
        if let Some(s) = stream(h) {
            s.position = start + (next - at);
        }
    }
    0
}
//= i32 mmioAdvance(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_mmioAdvance(h: u32, info: u32, flags: u32) -> i32 {
    if info != 0 {
        x_mmioSetInfo(h, info, 0);
    }
    let Some(s) = stream(h) else { return BAD_HANDLE };
    if !matches!(s.place, Place::Memory { .. }) {
        let (at, size) = (s.buffer.0, s.buffer.1);
        if at == 0 {
            return UNBUFFERED;
        }
        let start = s.position;
        // One that is written begins empty.
        let filled = if flags & 1 == 0 { take(h, at, size) } else { 0 };
        if filled < 0 {
            return CANNOT_READ;
        }
        let Some(s) = stream(h) else { return BAD_HANDLE };
        (s.position, s.buffer.2, s.buffer.3) = (start, start, filled as u32);
    }
    if info != 0 {
        x_mmioGetInfo(h, info, 0);
    }
    0
}
//= i32 mmioInstallIOProcA(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_mmioInstallIOProcA(kind: u32, f: u32, flags: u32) -> i32 {
    let all = &mut streams().procedures;
    match flags & 0xf_0000 {
        0x1_0000 => {
            all.insert(kind, f);
            f as i32
        }
        0x2_0000 => all.remove(&kind).unwrap_or(0) as i32,
        _ => all.get(&kind).copied().unwrap_or(0) as i32,
    }
}
//= i32 mmioStringToFOURCCA(ptr, i32)
#[no_mangle]
pub extern "C" fn x_mmioStringToFOURCCA(text: u32, flags: u32) -> i32 {
    let mut out = *b"    ";
    out.iter_mut().zip(cstr(text)).for_each(|(o, c)| *o = if flags & 0x10 != 0 { c.to_ascii_uppercase() } else { *c });
    i32::from_le_bytes(out)
}

// ---- Chunks: a name, a size and what is in them, to an even number of bytes ------------------

fn two(h: u32) -> Option<[u32; 2]> {
    let at = alloc(8);
    let whole = take(h, at, 8) == 8;
    let words = read(at);
    free(at);
    whole.then_some(words)
}
//= i32 mmioDescend(i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_mmioDescend(h: u32, chunk: u32, parent: u32, flags: u32) -> i32 {
    if stream(h).is_none() {
        return BAD_HANDLE;
    }
    let (name, kind) = match flags & 0x70 {
        0x10 => (Some(read::<u32>(chunk)), None),
        0x20 => (Some(RIFF), Some(read::<u32>(chunk + 8))),
        0x40 => (Some(LIST), Some(read::<u32>(chunk + 8))),
        _ => (None, None),
    };
    let end = if parent != 0 { read::<u32>(parent + 12) as u64 + read::<u32>(parent + 4) as u64 } else { u64::MAX };
    loop {
        let start = stream(h).map_or(0, |s| s.position);
        let found = if start as u64 >= end { None } else { two(h) };
        // The stream stays where it came to, and the last one is told of.
        let Some([id, size]) = found else { return NO_CHUNK };
        let data = start + 8;
        let mut inner = 0;
        if matches!(id, RIFF | LIST) {
            let at = alloc(4);
            if take(h, at, 4) == 4 {
                inner = read(at);
            }
            free(at);
        }
        [id, size, inner, data, 0].into_iter().enumerate().for_each(|(i, v)| write(chunk + 4 * i as u32, v));
        if name.is_none_or(|n| n == id) && kind.is_none_or(|k| k == inner) {
            return 0;
        }
        let next = data as u64 + (size as u64).next_multiple_of(2);
        if next > i32::MAX as u64 || seek(h, next as i32, 0) == -1 {
            return NO_CHUNK;
        }
    }
}
//= i32 mmioAscend(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_mmioAscend(h: u32, chunk: u32, _flags: u32) -> i32 {
    let Some(s) = stream(h) else { return BAD_HANDLE };
    let (mut size, data) = (read::<u32>(chunk + 4), read::<u32>(chunk + 12));
    if read::<u32>(chunk + 16) & DIRTY != 0 {
        // Its size is known now.
        let now = s.position - data;
        if now % 2 != 0 {
            let zero = alloc(1);
            let done = give(h, zero, 1);
            free(zero);
            if done != 1 {
                return CANNOT_WRITE;
            }
        }
        if now != size {
            size = now;
            write(chunk + 4, size);
            seek(h, data as i32 - 4, 0);
            if give(h, chunk + 4, 4) != 4 {
                return CANNOT_WRITE;
            }
        }
        write(chunk + 16, read::<u32>(chunk + 16) & !DIRTY);
    }
    let end = data as u64 + (size as u64).next_multiple_of(2);
    if end > i32::MAX as u64 || seek(h, end as i32, 0) == -1 { CANNOT_SEEK } else { 0 }
}
//= i32 mmioCreateChunk(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_mmioCreateChunk(h: u32, chunk: u32, flags: u32) -> i32 {
    let Some(s) = stream(h) else { return BAD_HANDLE };
    let start = s.position;
    let inner = flags & 0x60 != 0;
    if inner {
        write(chunk, if flags & 0x20 != 0 { RIFF } else { LIST });
    }
    write(chunk + 12, start + 8);
    write(chunk + 16, DIRTY);
    let length = if inner { 12 } else { 8 };
    if give(h, chunk, length) == length as i32 { 0 } else { CANNOT_WRITE }
}
