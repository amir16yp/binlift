//! `SDL_RWops`: streams over the program's files and memory. The structure has
//! its functions in it, which programs call, so those are functions of this
//! runtime with addresses of their own.

use super::fail;
use crate::core::{global, *};
use std::collections::BTreeMap;

const SIZE: u32 = 0;
const SEEK: u32 = 4;
const READ: u32 = 8;
const WRITE: u32 = 12;
const CLOSE: u32 = 16;
const KIND: u32 = 20;
/// For memory: where it begins, where one is, and where it ends.
const BASE: u32 = 24;
const HERE: u32 = 28;
const STOP: u32 = 32;
const LENGTH: u32 = 48;

/// Files by their stream: the handle.
fn files() -> &'static mut BTreeMap<u32, i64> {
    global!(FILES: BTreeMap<u32, i64> = BTreeMap::new())
}

//= ptr SDL_AllocRW()
#[no_mangle]
pub extern "C" fn x_SDL_AllocRW() -> u32 {
    alloc(LENGTH)
}

//= void SDL_FreeRW(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_FreeRW(rw: u32) {
    free(rw);
}

fn stream(kind: u32, names: [&str; 5]) -> u32 {
    let rw = x_SDL_AllocRW();
    for (at, name) in [SIZE, SEEK, READ, WRITE, CLOSE].into_iter().zip(names) {
        write(rw + at, named(name));
    }
    write(rw + KIND, kind);
    rw
}

fn memory_stream(at: u32, length: u32, read_only: bool) -> u32 {
    if at == 0 || length as i32 <= 0 {
        fail("a stream needs memory to be over");
        return 0;
    }
    let write_name = if read_only { "binlift_rw_refuse" } else { "binlift_rw_mem_write" };
    let names = ["binlift_rw_mem_size", "binlift_rw_mem_seek", "binlift_rw_mem_read", write_name, "binlift_rw_mem_close"];
    let rw = stream(if read_only { 5 } else { 4 }, names);
    write(rw + BASE, at);
    write(rw + HERE, at);
    write(rw + STOP, at + length);
    rw
}

//= ptr SDL_RWFromMem(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RWFromMem(at: u32, length: u32) -> u32 {
    memory_stream(at, length, false)
}

//= ptr SDL_RWFromConstMem(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RWFromConstMem(at: u32, length: u32) -> u32 {
    memory_stream(at, length, true)
}

//= ptr SDL_RWFromFile(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RWFromFile(path: u32, mode: u32) -> u32 {
    let mode = cstr(mode);
    let plus = mode.contains(&b'+');
    let (access, disposition) = match mode.first() {
        Some(b'r') => (if plus { 0xc000_0000 } else { 0x8000_0000 }, 3),
        Some(b'w') => (if plus { 0xc000_0000 } else { 0x4000_0000 }, 2),
        Some(b'a') => (if plus { 0xc000_0000 } else { 0x4000_0000 }, 4),
        _ => {
            fail("that is no way to open a file");
            return 0;
        }
    };
    let handle = crate::files::x_CreateFileA(path, access, 3, 0, disposition, 0x80, 0);
    if handle == -1 {
        fail(&format!("couldn't open {}", String::from_utf8_lossy(cstr(path))));
        return 0;
    }
    if mode.first() == Some(&b'a') {
        crate::files::x_SetFilePointerEx(handle, 0, 0, 2);
    }
    let names =
        ["binlift_rw_file_size", "binlift_rw_file_seek", "binlift_rw_file_read", "binlift_rw_file_write", "binlift_rw_file_close"];
    let rw = stream(1, names);
    files().insert(rw, handle);
    rw
}

/// There are no `FILE*` of a C library that the runtime knows.
//= ptr SDL_RWFromFP(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RWFromFP(_file: u32, _close: i32) -> u32 {
    super::unsupported("a stream over a FILE*");
    0
}

//= q64 binlift_rw_mem_size(ptr)
#[no_mangle]
pub extern "C" fn x_binlift_rw_mem_size(rw: u32) -> i64 {
    (read::<u32>(rw + STOP) - read::<u32>(rw + BASE)) as i64
}
//= q64 binlift_rw_mem_seek(ptr, q64, i32)
#[no_mangle]
pub extern "C" fn x_binlift_rw_mem_seek(rw: u32, offset: i64, whence: i32) -> i64 {
    let (base, here, stop): (u32, u32, u32) = (read(rw + BASE), read(rw + HERE), read(rw + STOP));
    let from = match whence {
        0 => base,
        1 => here,
        _ => stop,
    };
    let to = (from as i64 + offset).clamp(base as i64, stop as i64) as u32;
    write(rw + HERE, to);
    (to - base) as i64
}

/// Copy as many whole things as there are of `count`, and move on.
fn through(rw: u32, at: u32, size: u32, count: u32, writing: bool) -> i32 {
    let (here, stop): (u32, u32) = (read(rw + HERE), read(rw + STOP));
    if size == 0 {
        return 0;
    }
    let n = count.min((stop - here) / size);
    let (to, from) = if writing { (here, at) } else { (at, here) };
    crate::sdl::surface::copy_bytes(to, from, n * size);
    write(rw + HERE, here + n * size);
    n as i32
}
//= i32 binlift_rw_mem_read(ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_binlift_rw_mem_read(rw: u32, to: u32, size: u32, count: u32) -> i32 {
    through(rw, to, size, count, false)
}
//= i32 binlift_rw_mem_write(ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_binlift_rw_mem_write(rw: u32, from: u32, size: u32, count: u32) -> i32 {
    through(rw, from, size, count, true)
}
//= i32 binlift_rw_refuse(ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_binlift_rw_refuse(_rw: u32, _from: u32, _size: u32, _count: u32) -> i32 {
    fail("that stream can only be read");
    0
}
//= i32 binlift_rw_mem_close(ptr)
#[no_mangle]
pub extern "C" fn x_binlift_rw_mem_close(rw: u32) -> i32 {
    x_SDL_FreeRW(rw);
    0
}

fn handle(rw: u32) -> i64 {
    files().get(&rw).copied().unwrap_or(-1)
}
fn position(handle: i64, offset: i64, whence: i32) -> i64 {
    let to = alloc(8);
    let moved = crate::files::x_SetFilePointerEx(handle, offset, to, whence as u32);
    let at = read::<i64>(to);
    free(to);
    if moved != 0 {
        at
    } else {
        -1
    }
}
//= q64 binlift_rw_file_size(ptr)
#[no_mangle]
pub extern "C" fn x_binlift_rw_file_size(rw: u32) -> i64 {
    let h = handle(rw);
    let was = position(h, 0, 1);
    let end = position(h, 0, 2);
    position(h, was, 0);
    end
}
//= q64 binlift_rw_file_seek(ptr, q64, i32)
#[no_mangle]
pub extern "C" fn x_binlift_rw_file_seek(rw: u32, offset: i64, whence: i32) -> i64 {
    position(handle(rw), offset, whence)
}
//= i32 binlift_rw_file_read(ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_binlift_rw_file_read(rw: u32, to: u32, size: u32, count: u32) -> i32 {
    let done = alloc(4);
    crate::files::x_ReadFile(handle(rw), to, size.saturating_mul(count), done, 0);
    let n = read::<u32>(done);
    free(done);
    n.checked_div(size).unwrap_or(0) as i32
}
//= i32 binlift_rw_file_write(ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_binlift_rw_file_write(rw: u32, from: u32, size: u32, count: u32) -> i32 {
    let done = alloc(4);
    let wrote = crate::files::x_WriteFile(handle(rw), from, size.saturating_mul(count), done, 0);
    free(done);
    if wrote != 0 {
        count as i32
    } else {
        0
    }
}
//= i32 binlift_rw_file_close(ptr)
#[no_mangle]
pub extern "C" fn x_binlift_rw_file_close(rw: u32) -> i32 {
    if let Some(h) = files().remove(&rw) {
        crate::files::close(h);
    }
    x_SDL_FreeRW(rw);
    0
}

// ---- Through a stream's own functions ----------------------------------------

/// The program may have made the stream itself.
pub fn rw_read(rw: u32, to: u32, length: u32) -> u32 {
    let mut done = 0;
    while done < length {
        let n = call(read(rw + READ), &[rw, to + done, 1, length - done]);
        if n == 0 || n > length - done {
            break;
        }
        done += n;
    }
    done
}
pub fn rw_write(rw: u32, from: u32, length: u32) -> bool {
    length == 0 || call(read(rw + WRITE), &[rw, from, 1, length]) == length
}
pub fn rw_close(rw: u32) {
    call(read(rw + CLOSE), &[rw]);
}

/// All that is left in a stream.
pub fn rest(rw: u32) -> Vec<u8> {
    let buffer = alloc(0x1_0000);
    let mut all = Vec::new();
    loop {
        let n = rw_read(rw, buffer, 0x1_0000);
        all.extend_from_slice(bytes(buffer, n));
        if n < 0x1_0000 {
            break;
        }
    }
    free(buffer);
    all
}

fn number(rw: u32, size: u32, big: bool) -> u64 {
    let at = alloc(8);
    rw_read(rw, at, size);
    let v = bytes(at, size).iter().enumerate().fold(0u64, |v, (i, &b)| {
        v | (b as u64) << (8 * if big { size - 1 - i as u32 } else { i as u32 })
    });
    free(at);
    v
}
fn put_number(rw: u32, v: u64, size: u32, big: bool) -> i32 {
    let at = alloc(8);
    for i in 0..size {
        write(at + i, (v >> (8 * if big { size - 1 - i } else { i })) as u8);
    }
    let ok = rw_write(rw, at, size);
    free(at);
    ok as i32
}

macro_rules! numbers {
    ($($read:ident $write:ident $size:literal $big:literal;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $read(rw: u32) -> i32 {
            number(rw, $size, $big) as i32
        }
        #[no_mangle]
        pub extern "C" fn $write(rw: u32, v: u32) -> i32 {
            put_number(rw, v as u64, $size, $big)
        }
    )*};
}
//= i32 SDL_ReadU8(ptr)
//= i32 SDL_ReadLE16(ptr)
//= i32 SDL_ReadBE16(ptr)
//= i32 SDL_ReadLE32(ptr)
//= i32 SDL_ReadBE32(ptr)
//= i32 SDL_WriteU8(ptr, i32)
//= i32 SDL_WriteLE16(ptr, i32)
//= i32 SDL_WriteBE16(ptr, i32)
//= i32 SDL_WriteLE32(ptr, i32)
//= i32 SDL_WriteBE32(ptr, i32)
numbers! {
    x_SDL_ReadU8 x_SDL_WriteU8 1 false;
    x_SDL_ReadLE16 x_SDL_WriteLE16 2 false;
    x_SDL_ReadBE16 x_SDL_WriteBE16 2 true;
    x_SDL_ReadLE32 x_SDL_WriteLE32 4 false;
    x_SDL_ReadBE32 x_SDL_WriteBE32 4 true;
}
//= q64 SDL_ReadLE64(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_ReadLE64(rw: u32) -> i64 {
    number(rw, 8, false) as i64
}
//= q64 SDL_ReadBE64(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_ReadBE64(rw: u32) -> i64 {
    number(rw, 8, true) as i64
}
//= i32 SDL_WriteLE64(ptr, q64)
#[no_mangle]
pub extern "C" fn x_SDL_WriteLE64(rw: u32, v: u64) -> i32 {
    put_number(rw, v, 8, false)
}
//= i32 SDL_WriteBE64(ptr, q64)
#[no_mangle]
pub extern "C" fn x_SDL_WriteBE64(rw: u32, v: u64) -> i32 {
    put_number(rw, v, 8, true)
}

// ---- A stream's functions, by name -------------------------------------------

/// What a stream's function says, where -1 is a failure.
fn signed(v: u32) -> i64 {
    if v == u32::MAX {
        -1
    } else {
        v as i64
    }
}
//= q64 SDL_RWsize(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RWsize(rw: u32) -> i64 {
    signed(call(read(rw + SIZE), &[rw]))
}
//= q64 SDL_RWseek(ptr, q64, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RWseek(rw: u32, offset: i64, whence: u32) -> i64 {
    signed(call(read(rw + SEEK), &[rw, offset as u32, (offset >> 32) as u32, whence]))
}
//= q64 SDL_RWtell(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RWtell(rw: u32) -> i64 {
    x_SDL_RWseek(rw, 0, 1)
}
//= i32 SDL_RWread(ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RWread(rw: u32, to: u32, size: u32, count: u32) -> i32 {
    call(read(rw + READ), &[rw, to, size, count]) as i32
}
//= i32 SDL_RWwrite(ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_RWwrite(rw: u32, from: u32, size: u32, count: u32) -> i32 {
    call(read(rw + WRITE), &[rw, from, size, count]) as i32
}
//= i32 SDL_RWclose(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_RWclose(rw: u32) -> i32 {
    call(read(rw + CLOSE), &[rw]) as i32
}

//= ptr SDL_LoadFile_RW(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_LoadFile_RW(rw: u32, length: u32, close: i32) -> u32 {
    if rw == 0 {
        return 0;
    }
    let data = rest(rw);
    if close != 0 {
        rw_close(rw);
    }
    put(length, data.len() as u32);
    super::copy(&data)
}
//= ptr SDL_LoadFile(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_LoadFile(path: u32, length: u32) -> u32 {
    let rw = x_SDL_RWFromFile(path, super::constant("rb"));
    x_SDL_LoadFile_RW(rw, length, 1)
}
