//! `msvcrt.dll`'s files, by number and as streams, formatted text, and the
//! folders. In text mode `\r\n` in a file is `\n` to the program.

use super::strings::{at, length, set};
use super::{errno, set_errno, EACCES, EBADF, EEXIST, EINVAL, ENOENT};
use crate::core::{global, *};
use crate::files;
use std::collections::BTreeMap;

const READ: u32 = 1;
const WRITE: u32 = 2;
const EOF: u32 = 0x10;
const ERROR: u32 = 0x20;
const BOTH: u32 = 0x80;
const BINARY: u32 = 0x8000;

/// `FILE`, as its macros read it: `_cnt` stays 0, so that they call for each
/// character.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Stream {
    pointer: u32,
    count: i32,
    base: u32,
    flags: u32,
    file: i32,
    rest: [u32; 3],
}
const fn standard(flags: u32, file: i32) -> Stream {
    Stream { pointer: 0, count: 0, base: 0, flags, file, rest: [0; 3] }
}
#[no_mangle]
pub static mut crt_iob: [Stream; 20] = {
    let mut all = [standard(0, -1); 20];
    all[0] = standard(READ, 0);
    all[1] = standard(WRITE, 1);
    all[2] = standard(WRITE, 2);
    all
};
//= data _iob = crt_iob

fn iob() -> u32 {
    std::ptr::addr_of!(crt_iob) as u32
}
//= ptr __iob_func()
#[no_mangle]
pub extern "C" fn x___iob_func() -> u32 {
    iob()
}
//= ptr __p__iob() = x___iob_func
//= ptr __acrt_iob_func(i32)
#[no_mangle]
pub extern "C" fn x___acrt_iob_func(n: u32) -> u32 {
    iob() + 32 * n
}

// ---- Files by number -------------------------------------------------------------

struct File {
    handle: i64,
    text: bool,
    append: bool,
    /// Bytes that were given back, the last first.
    back: Vec<u8>,
}

#[derive(Default)]
struct Open {
    files: BTreeMap<i32, File>,
    /// What the console has of a line that has not ended.
    line: Vec<u8>,
}
fn open() -> &'static mut Open {
    global!(OPEN: Open = Open::default())
}
fn console(fd: i32) -> bool {
    (0..3).contains(&fd) && !open().files.contains_key(&fd)
}

/// Open a path as `fopen` does: how to access it and what if it is or is not
/// there.
fn open_file(path: u32, access: u32, disposition: u32, text: bool, append: bool) -> i32 {
    let handle = files::x_CreateFileA(path, access, 3, 0, disposition, 0x80, 0);
    if handle == -1 {
        set_errno(match last_error() {
            5 => EACCES,
            80 | 183 => EEXIST,
            _ => ENOENT,
        });
        return -1;
    }
    let o = open();
    let fd = (3..).find(|n| !o.files.contains_key(n)).unwrap_or(3);
    o.files.insert(fd, File { handle, text, append, back: Vec::new() });
    fd
}
fn close_file(fd: i32) -> i32 {
    match open().files.remove(&fd) {
        Some(f) => {
            crate::kernel::x_CloseHandle(f.handle);
            0
        }
        None if console(fd) => 0,
        None => {
            set_errno(EBADF);
            -1
        }
    }
}
/// Bytes as they are in the file.
fn raw_read(handle: i64, to: &mut [u8]) -> usize {
    let mut done = 0u32;
    let at = |p: &mut [u8]| p.as_mut_ptr() as u32;
    let count = std::ptr::addr_of_mut!(done) as u32;
    if to.is_empty() || files::x_ReadFile(handle, at(to), to.len() as u32, count, 0) == 0 {
        return 0;
    }
    done as usize
}
/// What a read gives the program, in text mode or not.
fn read_fd(fd: i32, to: &mut [u8]) -> Option<usize> {
    let Some(f) = open().files.get_mut(&fd) else {
        // Nothing is typed.
        return console(fd).then_some(0);
    };
    let mut n = 0;
    while n < to.len() {
        if let Some(c) = f.back.pop() {
            to[n] = c;
            n += 1;
            continue;
        }
        let got = raw_read(f.handle, &mut to[n..]);
        if got == 0 {
            break;
        }
        if !f.text {
            n += got;
            continue;
        }
        let end = n + got;
        let mut i = n;
        while i < end {
            let c = to[i];
            i += 1;
            if c == 0x1a {
                return Some(n);
            }
            if c == b'\r' {
                let next = if i < end {
                    Some(to[i])
                } else {
                    let mut one = [0];
                    (raw_read(f.handle, &mut one) == 1).then(|| {
                        files::x_SetFilePointer(f.handle, -1, 0, 1);
                        one[0]
                    })
                };
                if next == Some(b'\n') {
                    continue;
                }
            }
            to[n] = c;
            n += 1;
        }
    }
    Some(n)
}
fn write_console(bytes: &[u8]) {
    let o = open();
    o.line.extend_from_slice(bytes);
    while let Some(end) = o.line.iter().position(|&c| c == b'\n') {
        let line: Vec<u8> = o.line.drain(..=end).collect();
        crate::host::log(String::from_utf8_lossy(&line[..end]).trim_end_matches('\r'));
    }
}
fn flush_console() {
    let o = open();
    if !o.line.is_empty() {
        crate::host::log(&String::from_utf8_lossy(&std::mem::take(&mut o.line)));
    }
}
fn write_fd(fd: i32, bytes: &[u8]) -> Option<usize> {
    let Some(f) = open().files.get_mut(&fd) else {
        if console(fd) {
            write_console(bytes);
            return Some(bytes.len());
        }
        set_errno(EBADF);
        return None;
    };
    f.back.clear();
    let mut out = Vec::new();
    if f.text {
        for &c in bytes {
            if c == b'\n' {
                out.push(b'\r');
            }
            out.push(c);
        }
    } else {
        out.extend_from_slice(bytes);
    }
    if f.append {
        files::x_SetFilePointer(f.handle, 0, 0, 2);
    }
    let mut done = 0u32;
    let count = std::ptr::addr_of_mut!(done) as u32;
    (files::x_WriteFile(f.handle, out.as_ptr() as u32, out.len() as u32, count, 0) != 0).then_some(bytes.len())
}
fn seek_fd(fd: i32, to: i64, from: u32) -> i64 {
    let Some(f) = open().files.get_mut(&fd) else {
        set_errno(EBADF);
        return -1;
    };
    let to = if from == 1 { to - f.back.len() as i64 } else { to };
    f.back.clear();
    let mut at = 0i64;
    let out = std::ptr::addr_of_mut!(at) as u32;
    if from > 2 || files::x_SetFilePointerEx(f.handle, to, out, from) == 0 {
        set_errno(EINVAL);
        return -1;
    }
    at
}
fn tell_fd(fd: i32) -> i64 {
    let held = open().files.get(&fd).map_or(0, |f| f.back.len() as i64);
    let now = seek_fd_keeping(fd);
    if now < 0 {
        now
    } else {
        now - held
    }
}
fn seek_fd_keeping(fd: i32) -> i64 {
    let Some(f) = open().files.get(&fd) else { return -1 };
    let mut at = 0i64;
    files::x_SetFilePointerEx(f.handle, 0, std::ptr::addr_of_mut!(at) as u32, 1);
    at
}
fn size_fd(fd: i32) -> i64 {
    open().files.get(&fd).map_or(-1, |f| files::x_GetFileSize(f.handle, 0) as u32 as i64)
}

//= i32 _open(path, i32, va)
#[no_mangle]
pub extern "C" fn x__open(path: u32, how: u32, _mode: u32) -> i32 {
    let access = match how & 3 {
        0 => 0x8000_0000,
        1 => 0x4000_0000,
        _ => 0xc000_0000,
    };
    // `_O_CREAT`, `_O_TRUNC`, `_O_EXCL`.
    let disposition = match (how & 0x100 != 0, how & 0x200 != 0, how & 0x400 != 0) {
        (true, _, true) => 1,
        (true, true, _) => 2,
        (true, false, _) => 4,
        (false, true, _) => 5,
        _ => 3,
    };
    let binary = how & BINARY != 0 || how & 0x4000 == 0 && unsafe { super::crt_fmode } == BINARY;
    open_file(path, access, disposition, !binary, how & 8 != 0)
}
//= i32 _sopen(path, i32, i32, va)
#[no_mangle]
pub extern "C" fn x__sopen(path: u32, how: u32, _share: u32, mode: u32) -> i32 {
    x__open(path, how, mode)
}
//= i32 _creat(path, i32)
#[no_mangle]
pub extern "C" fn x__creat(path: u32, _mode: u32) -> i32 {
    x__open(path, 0x302, 0)
}
//= i32 _close(i32)
#[no_mangle]
pub extern "C" fn x__close(fd: i32) -> i32 {
    close_file(fd)
}
//= i32 _read(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x__read(fd: i32, to: u32, n: u32) -> i32 {
    match read_fd(fd, bytes(to, n)) {
        Some(n) => n as i32,
        None => {
            set_errno(EBADF);
            -1
        }
    }
}
//= i32 _write(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x__write(fd: i32, from: u32, n: u32) -> i32 {
    write_fd(fd, bytes(from, n)).map_or(-1, |n| n as i32)
}
//= i32 _lseek(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x__lseek(fd: i32, to: i32, from: u32) -> i32 {
    seek_fd(fd, to as i64, from) as i32
}
//= q64 _lseeki64(i32, q64, i32)
#[no_mangle]
pub extern "C" fn x__lseeki64(fd: i32, to: i64, from: u32) -> i64 {
    seek_fd(fd, to, from)
}
//= i32 _tell(i32)
#[no_mangle]
pub extern "C" fn x__tell(fd: i32) -> i32 {
    tell_fd(fd) as i32
}
//= q64 _telli64(i32)
#[no_mangle]
pub extern "C" fn x__telli64(fd: i32) -> i64 {
    tell_fd(fd)
}
//= i32 _filelength(i32)
#[no_mangle]
pub extern "C" fn x__filelength(fd: i32) -> i32 {
    size_fd(fd) as i32
}
//= q64 _filelengthi64(i32)
#[no_mangle]
pub extern "C" fn x__filelengthi64(fd: i32) -> i64 {
    size_fd(fd)
}
//= i32 _eof(i32)
#[no_mangle]
pub extern "C" fn x__eof(fd: i32) -> i32 {
    (tell_fd(fd) >= size_fd(fd)) as i32
}
//= i32 _commit(i32) => 0
//= i32 _isatty(i32)
#[no_mangle]
pub extern "C" fn x__isatty(fd: i32) -> i32 {
    if console(fd) {
        64
    } else {
        0
    }
}
//= i32 _setmode(i32, i32)
#[no_mangle]
pub extern "C" fn x__setmode(fd: i32, mode: u32) -> i32 {
    let Some(f) = open().files.get_mut(&fd) else { return 0x4000 };
    let was = if f.text { 0x4000 } else { BINARY as i32 };
    f.text = mode != BINARY;
    was
}
//= i32 _get_osfhandle(i32)
#[no_mangle]
pub extern "C" fn x__get_osfhandle(fd: i32) -> i32 {
    match open().files.get(&fd) {
        Some(f) => f.handle as i32,
        // `GetStdHandle`'s.
        None if console(fd) => -10 - fd,
        None => -1,
    }
}
//= i32 _open_osfhandle(i32, i32)
#[no_mangle]
pub extern "C" fn x__open_osfhandle(handle: i32, flags: u32) -> i32 {
    let o = open();
    let fd = (3..).find(|n| !o.files.contains_key(n)).unwrap_or(3);
    o.files.insert(fd, File { handle: handle as i64, text: flags & 0x4000 != 0, append: flags & 8 != 0, back: Vec::new() });
    fd
}

// ---- Streams ---------------------------------------------------------------------

fn flags(s: u32) -> u32 {
    read(s + 12)
}
fn mark(s: u32, bits: u32) {
    write(s + 12, flags(s) | bits);
}
fn fd_of(s: u32) -> i32 {
    read(s + 16)
}
/// The streams that are not of `_iob`.
fn streams() -> &'static mut Vec<u32> {
    global!(STREAMS: Vec<u32> = Vec::new())
}

fn stream_read(s: u32, to: &mut [u8]) -> usize {
    match read_fd(fd_of(s), to) {
        Some(n) => {
            if n < to.len() {
                mark(s, EOF);
            }
            n
        }
        None => {
            mark(s, ERROR);
            0
        }
    }
}
pub(crate) fn get(s: u32) -> i32 {
    let mut one = [0];
    if stream_read(s, &mut one) == 1 {
        one[0] as i32
    } else {
        -1
    }
}
pub(crate) fn unget(s: u32, c: i32) -> i32 {
    if c == -1 {
        return -1;
    }
    let Some(f) = open().files.get_mut(&fd_of(s)) else { return -1 };
    f.back.push(c as u8);
    write(s + 12, flags(s) & !EOF);
    c as u8 as i32
}
fn put_bytes(s: u32, data: &[u8]) -> bool {
    let done = s != 0 && write_fd(fd_of(s), data).is_some();
    if !done && s != 0 {
        mark(s, ERROR);
    }
    done
}

/// Open what `mode` says into a stream.
fn open_stream(s: u32, path: u32, mode: &[u8]) -> bool {
    let plus = mode.contains(&b'+');
    let (mut access, disposition, mut flag) = match mode.first() {
        Some(b'r') => (0x8000_0000, 3, READ),
        Some(b'w') => (0x4000_0000, if mode.contains(&b'x') { 1 } else { 2 }, WRITE),
        Some(b'a') => (0x4000_0000, 4, WRITE),
        _ => {
            set_errno(EINVAL);
            return false;
        }
    };
    if plus {
        (access, flag) = (0xc000_0000, BOTH);
    }
    let binary = mode.contains(&b'b') || !mode.contains(&b't') && unsafe { super::crt_fmode } == BINARY;
    let fd = open_file(path, access, disposition, !binary, mode[0] == b'a');
    if fd < 0 {
        return false;
    }
    bytes(s, 32).fill(0);
    write(s + 12, flag);
    write(s + 16, fd);
    true
}
fn new_stream() -> u32 {
    let s = alloc(32);
    bytes(s, 32).fill(0);
    streams().push(s);
    s
}
fn drop_stream(s: u32) {
    if let Some(i) = streams().iter().position(|&x| x == s) {
        streams().swap_remove(i);
        free(s);
    } else {
        write(s + 12, 0u32);
    }
}

//= ptr fopen(path, ptr)
//= ptr _wfopen(wpath, wstr) = x_fopen
//= ptr _fsopen(path, ptr, i32) = x__fsopen
#[no_mangle]
pub extern "C" fn x_fopen(path: u32, mode: u32) -> u32 {
    let s = new_stream();
    if open_stream(s, path, cstr(mode)) {
        s
    } else {
        drop_stream(s);
        0
    }
}
#[no_mangle]
pub extern "C" fn x__fsopen(path: u32, mode: u32, _share: u32) -> u32 {
    x_fopen(path, mode)
}
//= i32 fopen_s(ptr, path, ptr)
//= i32 _wfopen_s(ptr, wpath, wstr) = x_fopen_s
#[no_mangle]
pub extern "C" fn x_fopen_s(to: u32, path: u32, mode: u32) -> i32 {
    if to == 0 {
        return EINVAL;
    }
    let s = x_fopen(path, mode);
    write(to, s);
    if s == 0 {
        errno()
    } else {
        0
    }
}
//= ptr freopen(path, ptr, ptr)
//= ptr _wfreopen(wpath, wstr, ptr) = x_freopen
#[no_mangle]
pub extern "C" fn x_freopen(path: u32, mode: u32, s: u32) -> u32 {
    close_file(fd_of(s));
    if open_stream(s, path, cstr(mode)) {
        s
    } else {
        0
    }
}
//= ptr _fdopen(i32, ptr)
#[no_mangle]
pub extern "C" fn x__fdopen(fd: i32, mode: u32) -> u32 {
    if !open().files.contains_key(&fd) && !console(fd) {
        set_errno(EBADF);
        return 0;
    }
    let mode = cstr(mode);
    let s = new_stream();
    write(s + 12, if mode.contains(&b'+') { BOTH } else if mode.first() == Some(&b'r') { READ } else { WRITE });
    write(s + 16, fd);
    s
}
//= ptr tmpfile()
#[no_mangle]
pub extern "C" fn x_tmpfile() -> u32 {
    let n = global!(NUMBER: u32 = 0);
    *n += 1;
    let name = format!("C:\\Game\\t{n}.tmp\0");
    x_fopen(name.as_ptr() as u32, b"w+b\0".as_ptr() as u32)
}
//= i32 fclose(ptr)
#[no_mangle]
pub extern "C" fn x_fclose(s: u32) -> i32 {
    if s == 0 {
        set_errno(EINVAL);
        return -1;
    }
    let result = close_file(fd_of(s));
    drop_stream(s);
    result
}
pub(crate) fn flush_all() {
    flush_console();
    files::flush_all();
}
//= i32 _fcloseall()
#[no_mangle]
pub extern "C" fn x__fcloseall() -> i32 {
    let all = streams().clone();
    for &s in &all {
        x_fclose(s);
    }
    all.len() as i32
}
//= i32 fflush(ptr)
#[no_mangle]
pub extern "C" fn x_fflush(s: u32) -> i32 {
    if s == 0 || console(fd_of(s)) {
        flush_console();
    }
    0
}
//= i32 _flushall()
#[no_mangle]
pub extern "C" fn x__flushall() -> i32 {
    flush_console();
    streams().len() as i32 + 3
}

//= i32 fgetc|getc(ptr) = x_fgetc
//= i32 _getc_nolock|_fgetc_nolock(ptr) = x_fgetc
#[no_mangle]
pub extern "C" fn x_fgetc(s: u32) -> i32 {
    get(s)
}
//= i32 getchar()
#[no_mangle]
pub extern "C" fn x_getchar() -> i32 {
    get(iob())
}
//= i32 _filbuf(ptr)
#[no_mangle]
pub extern "C" fn x__filbuf(s: u32) -> i32 {
    write(s + 4, 0i32);
    get(s)
}
//= i32 _flsbuf(i32, ptr)
#[no_mangle]
pub extern "C" fn x__flsbuf(c: i32, s: u32) -> i32 {
    write(s + 4, 0i32);
    x_fputc(c, s)
}
//= i32 ungetc(i32, ptr)
#[no_mangle]
pub extern "C" fn x_ungetc(c: i32, s: u32) -> i32 {
    unget(s, c)
}
//= ptr fgets(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_fgets(to: u32, size: i32, s: u32) -> u32 {
    if size <= 0 {
        return 0;
    }
    let mut n = 0;
    while n < size as u32 - 1 {
        let c = get(s);
        if c < 0 {
            break;
        }
        write(to + n, c as u8);
        n += 1;
        if c == b'\n' as i32 {
            break;
        }
    }
    if n == 0 && size > 1 {
        return 0;
    }
    write(to + n, 0u8);
    to
}
//= ptr gets(ptr) => 0
//= i32 fread(ptr, i32, i32, ptr)
//= i32 _fread_nolock(ptr, i32, i32, ptr) = x_fread
#[no_mangle]
pub extern "C" fn x_fread(to: u32, size: u32, count: u32, s: u32) -> u32 {
    let Some(all) = size.checked_mul(count).filter(|&n| n != 0) else { return 0 };
    stream_read(s, bytes(to, all)) as u32 / size
}
//= i32 fwrite(ptr, i32, i32, ptr)
//= i32 _fwrite_nolock(ptr, i32, i32, ptr) = x_fwrite
#[no_mangle]
pub extern "C" fn x_fwrite(from: u32, size: u32, count: u32, s: u32) -> u32 {
    let Some(all) = size.checked_mul(count).filter(|&n| n != 0) else { return 0 };
    if put_bytes(s, bytes(from, all)) {
        count
    } else {
        0
    }
}
//= i32 fputc|putc(i32, ptr) = x_fputc
//= i32 _putc_nolock|_fputc_nolock(i32, ptr) = x_fputc
#[no_mangle]
pub extern "C" fn x_fputc(c: i32, s: u32) -> i32 {
    if put_bytes(s, &[c as u8]) {
        c as u8 as i32
    } else {
        -1
    }
}
//= i32 putchar(i32)
#[no_mangle]
pub extern "C" fn x_putchar(c: i32) -> i32 {
    x_fputc(c, iob() + 32)
}
//= i32 fputs(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_fputs(text: u32, s: u32) -> i32 {
    if put_bytes(s, cstr(text)) {
        0
    } else {
        -1
    }
}
//= i32 puts(ptr)
#[no_mangle]
pub extern "C" fn x_puts(text: u32) -> i32 {
    write_console(cstr(text));
    write_console(b"\n");
    0
}

fn narrowed(wide: u32) -> Vec<u8> {
    (0..length(wide, 2)).map(|i| at(wide, i, 2).try_into().unwrap_or(b'?')).collect()
}
//= i16 fgetwc|getwc(ptr) = x_fgetwc
#[no_mangle]
pub extern "C" fn x_fgetwc(s: u32) -> u16 {
    get(s) as u16
}
//= i16 getwchar()
#[no_mangle]
pub extern "C" fn x_getwchar() -> u16 {
    x_getchar() as u16
}
//= i16 ungetwc(i16, ptr)
#[no_mangle]
pub extern "C" fn x_ungetwc(c: u16, s: u32) -> u16 {
    if c == 0xffff {
        c
    } else {
        unget(s, c as i32) as u16
    }
}
//= ptr fgetws(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_fgetws(to: u32, size: i32, s: u32) -> u32 {
    if size <= 0 {
        return 0;
    }
    let mut n = 0;
    while n < size as u32 - 1 {
        let c = get(s);
        if c < 0 {
            break;
        }
        set(to, n, 2, c as u32);
        n += 1;
        if c == b'\n' as i32 {
            break;
        }
    }
    if n == 0 && size > 1 {
        return 0;
    }
    set(to, n, 2, 0);
    to
}
//= i16 fputwc|putwc(i16, ptr) = x_fputwc
#[no_mangle]
pub extern "C" fn x_fputwc(c: u16, s: u32) -> u16 {
    if x_fputc(u8::try_from(c).unwrap_or(b'?') as i32, s) < 0 {
        0xffff
    } else {
        c
    }
}
//= i16 putwchar(i16)
#[no_mangle]
pub extern "C" fn x_putwchar(c: u16) -> u16 {
    x_fputwc(c, iob() + 32)
}
//= i32 fputws(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_fputws(text: u32, s: u32) -> i32 {
    if put_bytes(s, &narrowed(text)) {
        0
    } else {
        -1
    }
}
//= i32 _putws(ptr)
#[no_mangle]
pub extern "C" fn x__putws(text: u32) -> i32 {
    write_console(&narrowed(text));
    write_console(b"\n");
    0
}

fn seek_stream(s: u32, to: i64, from: u32) -> i32 {
    if seek_fd(fd_of(s), to, from) < 0 {
        return -1;
    }
    write(s + 12, flags(s) & !EOF);
    0
}
//= i32 fseek(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_fseek(s: u32, to: i32, from: u32) -> i32 {
    seek_stream(s, to as i64, from)
}
//= i32 _fseeki64(ptr, q64, i32)
#[no_mangle]
pub extern "C" fn x__fseeki64(s: u32, to: i64, from: u32) -> i32 {
    seek_stream(s, to, from)
}
//= i32 ftell(ptr)
#[no_mangle]
pub extern "C" fn x_ftell(s: u32) -> i32 {
    tell_fd(fd_of(s)) as i32
}
//= q64 _ftelli64(ptr)
#[no_mangle]
pub extern "C" fn x__ftelli64(s: u32) -> i64 {
    tell_fd(fd_of(s))
}
//= void rewind(ptr)
#[no_mangle]
pub extern "C" fn x_rewind(s: u32) {
    seek_stream(s, 0, 0);
    write(s + 12, flags(s) & !ERROR);
}
//= i32 fgetpos(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_fgetpos(s: u32, to: u32) -> i32 {
    let at = tell_fd(fd_of(s));
    if at < 0 {
        return -1;
    }
    write(to, at);
    0
}
//= i32 fsetpos(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_fsetpos(s: u32, from: u32) -> i32 {
    seek_stream(s, read(from), 0)
}
//= i32 feof(ptr)
#[no_mangle]
pub extern "C" fn x_feof(s: u32) -> i32 {
    (flags(s) & EOF) as i32
}
//= i32 ferror(ptr)
#[no_mangle]
pub extern "C" fn x_ferror(s: u32) -> i32 {
    (flags(s) & ERROR) as i32
}
//= void clearerr(ptr)
#[no_mangle]
pub extern "C" fn x_clearerr(s: u32) {
    write(s + 12, flags(s) & !(EOF | ERROR));
}
//= i32 _fileno(ptr)
#[no_mangle]
pub extern "C" fn x__fileno(s: u32) -> i32 {
    fd_of(s)
}
//= i32 setvbuf(ptr, ptr, i32, i32) => 0
//= void setbuf(ptr, ptr) => 0
//= void _lock_file|_unlock_file(ptr) => 0
//= void perror(ptr)
#[no_mangle]
pub extern "C" fn x_perror(what: u32) {
    let mut line = if what == 0 { Vec::new() } else { cstr(what).to_vec() };
    if !line.is_empty() {
        line.extend_from_slice(b": ");
    }
    line.extend_from_slice(super::strings::error_text(errno()).as_bytes());
    line.push(b'\n');
    write_console(&line);
}
//= void _wperror(ptr)
#[no_mangle]
pub extern "C" fn x__wperror(what: u32) {
    let text = if what == 0 { String::new() } else { String::from_utf8_lossy(&narrowed(what)).into_owned() + "\0" };
    x_perror(if what == 0 { 0 } else { text.as_ptr() as u32 })
}

// ---- Folders and paths ----------------------------------------------------------

fn done(ok: bool) -> i32 {
    if ok {
        0
    } else {
        set_errno(if last_error() == 183 { EEXIST } else { ENOENT });
        -1
    }
}
//= i32 remove|_unlink(path) = x_remove
//= i32 _wunlink|_wremove(wpath) = x_remove
#[no_mangle]
pub extern "C" fn x_remove(path: u32) -> i32 {
    done(files::x_unlink(path) == 0)
}
//= i32 rename(path, path)
//= i32 _wrename(wpath, wpath) = x_rename
#[no_mangle]
pub extern "C" fn x_rename(from: u32, to: u32) -> i32 {
    done(files::x_MoveFileA(from, to) != 0)
}
//= i32 _access(path, i32)
//= i32 _waccess(wpath, i32) = x__access
#[no_mangle]
pub extern "C" fn x__access(path: u32, _how: u32) -> i32 {
    done(files::x_GetFileAttributesA(path) != -1)
}
//= i32 _mkdir(path)
//= i32 _wmkdir(wpath) = x__mkdir
#[no_mangle]
pub extern "C" fn x__mkdir(path: u32) -> i32 {
    done(files::x_CreateDirectoryA(path, 0) != 0)
}
//= i32 _rmdir(path)
//= i32 _wrmdir(wpath) = x__rmdir
#[no_mangle]
pub extern "C" fn x__rmdir(path: u32) -> i32 {
    done(files::x_RemoveDirectoryA(path) != 0)
}
//= i32 _chdir(path)
//= i32 _wchdir(wpath) = x__chdir
#[no_mangle]
pub extern "C" fn x__chdir(path: u32) -> i32 {
    done(files::x_SetCurrentDirectoryA(path) != 0)
}
//= ptr _getcwd(ptr, i32)
#[no_mangle]
pub extern "C" fn x__getcwd(to: u32, size: u32) -> u32 {
    let (to, size) = if to == 0 { (alloc(size.max(260)), size.max(260)) } else { (to, size) };
    if files::x_GetCurrentDirectoryA(size, to) as u32 >= size {
        set_errno(super::ERANGE);
        return 0;
    }
    to
}

/// `struct _stat`, of the sizes that `msvcrt.dll` has.
fn describe(to: u32, folder: bool, size: u32) -> i32 {
    bytes(to, 36).fill(0);
    write(to + 6, if folder { 0x41ffu16 } else { 0x81b6 });
    write(to + 8, 1u16);
    write(to + 20, size);
    0
}
//= i32 _stat(path, ptr)
#[no_mangle]
pub extern "C" fn x__stat(path: u32, to: u32) -> i32 {
    let attributes = files::x_GetFileAttributesA(path);
    if attributes == -1 {
        return done(false);
    }
    let folder = attributes & 0x10 != 0;
    let size = if folder { 0 } else { files::size(&files::key(cstr(path))).unwrap_or(0) };
    describe(to, folder, size)
}
//= i32 _fstat(i32, ptr)
#[no_mangle]
pub extern "C" fn x__fstat(fd: i32, to: u32) -> i32 {
    let size = size_fd(fd);
    if size < 0 && !console(fd) {
        set_errno(EBADF);
        return -1;
    }
    describe(to, false, size.max(0) as u32)
}

fn split(path: u32, parts: [u32; 4], w: u32) {
    let all: Vec<u32> = super::strings::units(path, w);
    let is = |c: u32, of: &str| of.chars().any(|x| x as u32 == c);
    let drive = if all.get(1) == Some(&(':' as u32)) { 2 } else { 0 };
    let name = all.iter().rposition(|&c| is(c, "\\/")).map_or(drive, |i| i + 1).max(drive);
    let dot = all[name..].iter().rposition(|&c| is(c, ".")).map_or(all.len(), |i| name + i);
    let pieces = [&all[..drive], &all[drive..name], &all[name..dot], &all[dot..]];
    for (to, piece) in parts.iter().zip(pieces) {
        if *to != 0 {
            for (i, c) in piece.iter().chain(&[0]).enumerate() {
                set(*to, i as u32, w, *c);
            }
        }
    }
}
//= void _splitpath(ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x__splitpath(path: u32, drive: u32, folder: u32, name: u32, ending: u32) {
    split(path, [drive, folder, name, ending], 1)
}
//= void _wsplitpath(ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x__wsplitpath(path: u32, drive: u32, folder: u32, name: u32, ending: u32) {
    split(path, [drive, folder, name, ending], 2)
}
//= void _makepath(ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x__makepath(to: u32, drive: u32, folder: u32, name: u32, ending: u32) {
    let text = |a: u32| if a == 0 { &[][..] } else { cstr(a) };
    let mut all = Vec::new();
    if let Some(&letter) = text(drive).first() {
        all.extend_from_slice(&[letter, b':']);
    }
    all.extend_from_slice(text(folder));
    if !text(folder).is_empty() && !matches!(all.last(), Some(b'\\' | b'/')) {
        all.push(b'\\');
    }
    all.extend_from_slice(text(name));
    if !text(ending).is_empty() && text(ending)[0] != b'.' {
        all.push(b'.');
    }
    all.extend_from_slice(text(ending));
    put_str(to, 260, &all);
}
//= ptr _fullpath(ptr, path, i32)
#[no_mangle]
pub extern "C" fn x__fullpath(to: u32, path: u32, size: u32) -> u32 {
    let (to, size) = if to == 0 { (alloc(260), 260) } else { (to, size) };
    let n = files::x_GetFullPathNameA(path, size, to, 0) as u32;
    if n == 0 || n >= size {
        0
    } else {
        to
    }
}

// ---- Formatted text ----------------------------------------------------------

fn text(f: u32, arguments: u32) -> Vec<u8> {
    crate::text::format_for(cstr(f), arguments, false, 3)
}
fn wide_text(f: u32, arguments: u32) -> Vec<u8> {
    crate::text::format_for(&narrowed(f), arguments, true, 3)
}
/// Put all of `s` and a zero.
fn put_all(to: u32, s: &[u8], w: u32) -> i32 {
    for (i, &c) in s.iter().chain(&[0]).enumerate() {
        set(to, i as u32, w, c as u32);
    }
    s.len() as i32
}
/// `_snprintf`: what does not fit is cut, without a zero.
fn put_old(to: u32, size: u32, s: &[u8], w: u32) -> i32 {
    for (i, &c) in s.iter().chain(&[0]).take(size as usize).enumerate() {
        set(to, i as u32, w, c as u32);
    }
    if s.len() > size as usize {
        -1
    } else {
        s.len() as i32
    }
}
/// C99's `snprintf`: always ended, and says what it would take.
fn put_new(to: u32, size: u32, s: &[u8], w: u32) -> i32 {
    if size != 0 {
        let n = s.len().min(size as usize - 1);
        put_all(to, &s[..n], w);
    }
    s.len() as i32
}
/// `sprintf_s`: nothing, if not all fits.
fn put_safe(to: u32, size: u32, s: &[u8], w: u32) -> i32 {
    if s.len() < size as usize {
        return put_all(to, s, w);
    }
    if size != 0 {
        set(to, 0, w, 0);
    }
    set_errno(super::ERANGE);
    -1
}
/// `_snprintf_s`: at most `count` characters, or `_TRUNCATE` for what fits.
fn put_counted(to: u32, size: u32, count: u32, s: &[u8], w: u32) -> i32 {
    let room = size.saturating_sub(1) as usize;
    if s.len() <= room.min(count as usize) {
        return put_safe(to, size, s, w);
    }
    if count == u32::MAX || (count as usize) < size as usize {
        put_all(to, &s[..room.min(count as usize)], w);
    } else if size != 0 {
        set(to, 0, w, 0);
    }
    -1
}

macro_rules! printing {
    ($w:literal, $text:ident: $all:ident $old:ident $new:ident $safe:ident $counted:ident $count:ident) => {
        #[no_mangle]
        pub extern "C" fn $all(to: u32, f: u32, a: u32) -> i32 {
            put_all(to, &$text(f, a), $w)
        }
        #[no_mangle]
        pub extern "C" fn $old(to: u32, size: u32, f: u32, a: u32) -> i32 {
            put_old(to, size, &$text(f, a), $w)
        }
        #[no_mangle]
        pub extern "C" fn $new(to: u32, size: u32, f: u32, a: u32) -> i32 {
            put_new(to, size, &$text(f, a), $w)
        }
        #[no_mangle]
        pub extern "C" fn $safe(to: u32, size: u32, f: u32, a: u32) -> i32 {
            put_safe(to, size, &$text(f, a), $w)
        }
        #[no_mangle]
        pub extern "C" fn $counted(to: u32, size: u32, count: u32, f: u32, a: u32) -> i32 {
            put_counted(to, size, count, &$text(f, a), $w)
        }
        #[no_mangle]
        pub extern "C" fn $count(f: u32, a: u32) -> i32 {
            $text(f, a).len() as i32
        }
    };
}
//= i32 sprintf(ptr, ptr, va)
//= i32 vsprintf(ptr, ptr, ptr) = x_sprintf
//= i32 _snprintf(ptr, i32, ptr, va)
//= i32 _vsnprintf(ptr, i32, ptr, ptr) = x__snprintf
//= i32 snprintf(ptr, i32, ptr, va)
//= i32 vsnprintf(ptr, i32, ptr, ptr) = x_snprintf
//= i32 sprintf_s(ptr, i32, ptr, va)
//= i32 vsprintf_s(ptr, i32, ptr, ptr) = x_sprintf_s
//= i32 _snprintf_s(ptr, i32, i32, ptr, va)
//= i32 _vsnprintf_s(ptr, i32, i32, ptr, ptr) = x__snprintf_s
//= i32 _scprintf(ptr, va)
//= i32 _vscprintf(ptr, ptr) = x__scprintf
printing!(1, text: x_sprintf x__snprintf x_snprintf x_sprintf_s x__snprintf_s x__scprintf);
//= i32 swprintf|_swprintf(ptr, ptr, va) = x_swprintf
//= i32 vswprintf|_vswprintf(ptr, ptr, ptr) = x_swprintf
//= i32 _snwprintf(ptr, i32, ptr, va)
//= i32 _vsnwprintf(ptr, i32, ptr, ptr) = x__snwprintf
//= i32 swprintf_s(ptr, i32, ptr, va)
//= i32 vswprintf_s(ptr, i32, ptr, ptr) = x_swprintf_s
//= i32 _snwprintf_s(ptr, i32, i32, ptr, va)
//= i32 _vsnwprintf_s(ptr, i32, i32, ptr, ptr) = x__snwprintf_s
//= i32 _scwprintf(ptr, va)
//= i32 _vscwprintf(ptr, ptr) = x__scwprintf
printing!(2, wide_text: x_swprintf x__snwprintf x_snwprintf x_swprintf_s x__snwprintf_s x__scwprintf);

fn print_to(s: u32, data: Vec<u8>) -> i32 {
    if put_bytes(s, &data) {
        data.len() as i32
    } else {
        -1
    }
}
//= i32 printf|printf_s(ptr, va) = x_printf
//= i32 vprintf|vprintf_s(ptr, ptr) = x_printf
#[no_mangle]
pub extern "C" fn x_printf(f: u32, a: u32) -> i32 {
    print_to(iob() + 32, text(f, a))
}
//= i32 fprintf|fprintf_s(ptr, ptr, va) = x_fprintf
//= i32 vfprintf|vfprintf_s(ptr, ptr, ptr) = x_fprintf
#[no_mangle]
pub extern "C" fn x_fprintf(s: u32, f: u32, a: u32) -> i32 {
    print_to(s, text(f, a))
}
//= i32 wprintf|wprintf_s(ptr, va) = x_wprintf
//= i32 vwprintf|vwprintf_s(ptr, ptr) = x_wprintf
#[no_mangle]
pub extern "C" fn x_wprintf(f: u32, a: u32) -> i32 {
    print_to(iob() + 32, wide_text(f, a))
}
//= i32 fwprintf|fwprintf_s(ptr, ptr, va) = x_fwprintf
//= i32 vfwprintf|vfwprintf_s(ptr, ptr, ptr) = x_fwprintf
#[no_mangle]
pub extern "C" fn x_fwprintf(s: u32, f: u32, a: u32) -> i32 {
    print_to(s, wide_text(f, a))
}

// The forms of the newer C library. The options' 2 asks for C99's `snprintf`.
fn common(options: u64, to: u32, size: u32, s: &[u8], w: u32) -> i32 {
    if to == 0 {
        s.len() as i32
    } else if options & 2 != 0 {
        put_new(to, size, s, w)
    } else {
        put_old(to, size, s, w)
    }
}
//= i32 __stdio_common_vsprintf(q64, ptr, i32, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x___stdio_common_vsprintf(options: u64, to: u32, size: u32, f: u32, _locale: u32, a: u32) -> i32 {
    common(options, to, size, &text(f, a), 1)
}
//= i32 __stdio_common_vsprintf_s(q64, ptr, i32, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x___stdio_common_vsprintf_s(_options: u64, to: u32, size: u32, f: u32, _locale: u32, a: u32) -> i32 {
    put_safe(to, size, &text(f, a), 1)
}
//= i32 __stdio_common_vsnprintf_s(q64, ptr, i32, i32, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x___stdio_common_vsnprintf_s(_options: u64, to: u32, size: u32, count: u32, f: u32, _locale: u32, a: u32) -> i32 {
    put_counted(to, size, count, &text(f, a), 1)
}
//= i32 __stdio_common_vswprintf(q64, ptr, i32, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x___stdio_common_vswprintf(options: u64, to: u32, size: u32, f: u32, _locale: u32, a: u32) -> i32 {
    common(options, to, size, &wide_text(f, a), 2)
}
//= i32 __stdio_common_vswprintf_s(q64, ptr, i32, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x___stdio_common_vswprintf_s(_options: u64, to: u32, size: u32, f: u32, _locale: u32, a: u32) -> i32 {
    put_safe(to, size, &wide_text(f, a), 2)
}
//= i32 __stdio_common_vsnwprintf_s(q64, ptr, i32, i32, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x___stdio_common_vsnwprintf_s(_options: u64, to: u32, size: u32, count: u32, f: u32, _locale: u32, a: u32) -> i32 {
    put_counted(to, size, count, &wide_text(f, a), 2)
}
//= i32 __stdio_common_vfprintf|__stdio_common_vfprintf_s(q64, ptr, ptr, ptr, ptr) = x___stdio_common_vfprintf
#[no_mangle]
pub extern "C" fn x___stdio_common_vfprintf(_options: u64, s: u32, f: u32, _locale: u32, a: u32) -> i32 {
    print_to(s, text(f, a))
}
//= i32 __stdio_common_vfwprintf|__stdio_common_vfwprintf_s(q64, ptr, ptr, ptr, ptr) = x___stdio_common_vfwprintf
#[no_mangle]
pub extern "C" fn x___stdio_common_vfwprintf(_options: u64, s: u32, f: u32, _locale: u32, a: u32) -> i32 {
    print_to(s, wide_text(f, a))
}

// ---- Scanning ----------------------------------------------------------------

/// Where `scanf` reads from, a character at a time, with one that can be given
/// back.
enum Source {
    Text { at: u32, left: u32, w: u32 },
    Stream(u32),
}
struct Scanner {
    from: Source,
    held: Option<u32>,
    taken: u32,
}
impl Scanner {
    fn peek(&mut self) -> Option<u32> {
        if self.held.is_none() {
            self.held = match &mut self.from {
                Source::Text { at: s, left, w } => {
                    let c = if *left == 0 { 0 } else { at(*s, 0, *w) };
                    (c != 0).then(|| {
                        *s += *w;
                        *left -= 1;
                        c
                    })
                }
                Source::Stream(s) => u32::try_from(get(*s)).ok(),
            };
        }
        self.held
    }
    fn next(&mut self) -> Option<u32> {
        let c = self.peek();
        self.held = None;
        self.taken += c.is_some() as u32;
        c
    }
    fn spaces(&mut self) {
        while self.peek().is_some_and(|c| matches!(c, 9..=13 | 32)) {
            self.next();
        }
    }
    /// Take the next character if it is one of these and there is room.
    fn take(&mut self, to: &mut Vec<u32>, width: usize, is: impl Fn(u32) -> bool) -> bool {
        match self.peek() {
            Some(c) if to.len() < width && is(c) => {
                self.next();
                to.push(c);
                true
            }
            _ => false,
        }
    }
    fn end(&mut self) {
        if let (Source::Stream(s), Some(c)) = (&self.from, self.held) {
            unget(*s, c as i32);
        }
    }
}

fn is_digit(c: u32, radix: u32) -> bool {
    char::from_u32(c).is_some_and(|c| c.to_digit(radix).is_some())
}
fn any_of(set: &str) -> impl Fn(u32) -> bool + '_ {
    move |c| set.chars().any(|x| x as u32 == c)
}

fn scan(from: Source, f: &[u32], mut arguments: u32, wide: bool) -> i32 {
    let mut s = Scanner { from, held: None, taken: 0 };
    let (mut i, mut count, mut converted) = (0, 0, false);
    let mut next = || {
        arguments += 4;
        read::<u32>(arguments - 4)
    };
    let f_at = |i: usize| f.get(i).copied().unwrap_or(0);
    let is = |i: usize, c: char| f_at(i) == c as u32;
    let mut failed_at_end = false;
    while i < f.len() {
        if matches!(f[i], 9..=13 | 32) {
            s.spaces();
            i += 1;
            continue;
        }
        if !is(i, '%') || is(i + 1, '%') {
            i += is(i, '%') as usize;
            if s.peek() != Some(f[i]) {
                failed_at_end = s.peek().is_none();
                break;
            }
            s.next();
            i += 1;
            continue;
        }
        i += 1;
        let skip = is(i, '*');
        i += skip as usize;
        let mut width = 0usize;
        while is_digit(f_at(i), 10) {
            width = width * 10 + (f_at(i) - '0' as u32) as usize;
            i += 1;
        }
        let (mut short, mut long, mut double) = (false, false, false);
        loop {
            if is(i, 'h') {
                short = true;
            } else if is(i, 'l') || is(i, 'L') {
                double = long;
                long = true;
            } else if is(i, 'I') && is(i + 1, '6') && is(i + 2, '4') {
                double = true;
                i += 2;
            } else {
                break;
            }
            i += 1;
        }
        let Some(kind) = char::from_u32(f_at(i)) else { break };
        i += 1;
        if kind == 'n' {
            if !skip {
                write(next(), s.taken);
            }
            continue;
        }
        if !matches!(kind, 'c' | 'C' | '[') {
            s.spaces();
        }
        if s.peek().is_none() {
            failed_at_end = true;
            break;
        }
        let limit = if width == 0 { usize::MAX } else { width };
        let mut got = Vec::new();
        match kind {
            'd' | 'i' | 'u' | 'x' | 'X' | 'o' | 'p' => {
                s.take(&mut got, limit, any_of("+-"));
                let mut radix = match kind {
                    'x' | 'X' | 'p' => 16,
                    'o' => 8,
                    'i' => 0,
                    _ => 10,
                };
                let zero = s.take(&mut got, limit, any_of("0"));
                if zero && (radix == 0 || radix == 16) && s.take(&mut got, limit, any_of("xX")) {
                    radix = 16;
                } else if radix == 0 {
                    radix = if zero { 8 } else { 10 };
                }
                while s.take(&mut got, limit, |c| is_digit(c, radix)) {}
                if !got.iter().any(|&c| is_digit(c, radix)) {
                    break;
                }
                let negative = got[0] == '-' as u32;
                let mut value = 0u64;
                let digits = got.iter().skip_while(|&&c| any_of("+-")(c));
                for &c in digits {
                    let Some(d) = char::from_u32(c).and_then(|c| c.to_digit(radix)) else { continue };
                    value = value.wrapping_mul(radix as u64).wrapping_add(d as u64);
                }
                if negative {
                    value = value.wrapping_neg();
                }
                if !skip {
                    let to = next();
                    if double {
                        write(to, value);
                    } else if short {
                        write(to, value as u16);
                    } else {
                        write(to, value as u32);
                    }
                }
            }
            'e' | 'E' | 'f' | 'g' | 'G' => {
                s.take(&mut got, limit, any_of("+-"));
                while s.take(&mut got, limit, |c| is_digit(c, 10)) {}
                s.take(&mut got, limit, any_of("."));
                while s.take(&mut got, limit, |c| is_digit(c, 10)) {}
                if got.iter().any(|&c| is_digit(c, 10)) && s.take(&mut got, limit, any_of("eE")) {
                    s.take(&mut got, limit, any_of("+-"));
                    while s.take(&mut got, limit, |c| is_digit(c, 10)) {}
                }
                let (value, used) = super::strings::fraction(&got);
                if used == 0 {
                    break;
                }
                if !skip {
                    let to = next();
                    if long {
                        write(to, value);
                    } else {
                        write(to, value as f32);
                    }
                }
            }
            's' | 'S' | 'c' | 'C' | '[' => {
                let (mut set_of, mut not) = (Vec::new(), false);
                if kind == '[' {
                    not = is(i, '^');
                    i += not as usize;
                    // A `]` at the start is one of the set.
                    let first = i;
                    while i < f.len() && (!is(i, ']') || i == first) {
                        if is(i + 1, '-') && i + 2 < f.len() && !is(i + 2, ']') {
                            set_of.push((f[i].min(f[i + 2]), f[i].max(f[i + 2])));
                            i += 3;
                        } else {
                            set_of.push((f[i], f[i]));
                            i += 1;
                        }
                    }
                    i += 1;
                }
                let limit = match kind {
                    'c' | 'C' if width == 0 => 1,
                    _ => limit,
                };
                while s.take(&mut got, limit, |c| match kind {
                    's' | 'S' => !matches!(c, 9..=13 | 32),
                    '[' => set_of.iter().any(|&(a, b)| (a..=b).contains(&c)) != not,
                    _ => true,
                }) {}
                if got.is_empty() {
                    break;
                }
                if !skip {
                    let to = next();
                    let to_wide = !short && (long || matches!(kind, 'S' | 'C') != wide);
                    let w = if to_wide { 2 } else { 1 };
                    for (n, &c) in got.iter().enumerate() {
                        set(to, n as u32, w, c);
                    }
                    if !matches!(kind, 'c' | 'C') {
                        set(to, got.len() as u32, w, 0);
                    }
                }
            }
            _ => break,
        }
        converted = true;
        count += !skip as i32;
    }
    s.end();
    if failed_at_end && !converted {
        -1
    } else {
        count
    }
}
fn codes(a: u32, w: u32) -> Vec<u32> {
    super::strings::units(a, w)
}
fn text_source(at: u32, left: u32, w: u32) -> Source {
    Source::Text { at, left, w }
}

//= i32 sscanf|sscanf_s(ptr, ptr, va) = x_sscanf
//= i32 vsscanf(ptr, ptr, ptr) = x_sscanf
#[no_mangle]
pub extern "C" fn x_sscanf(from: u32, f: u32, a: u32) -> i32 {
    scan(text_source(from, u32::MAX, 1), &codes(f, 1), a, false)
}
//= i32 _snscanf(ptr, i32, ptr, va)
#[no_mangle]
pub extern "C" fn x__snscanf(from: u32, most: u32, f: u32, a: u32) -> i32 {
    scan(text_source(from, most, 1), &codes(f, 1), a, false)
}
//= i32 swscanf(ptr, ptr, va)
#[no_mangle]
pub extern "C" fn x_swscanf(from: u32, f: u32, a: u32) -> i32 {
    scan(text_source(from, u32::MAX, 2), &codes(f, 2), a, true)
}
//= i32 fscanf|fscanf_s(ptr, ptr, va) = x_fscanf
//= i32 vfscanf(ptr, ptr, ptr) = x_fscanf
#[no_mangle]
pub extern "C" fn x_fscanf(s: u32, f: u32, a: u32) -> i32 {
    scan(Source::Stream(s), &codes(f, 1), a, false)
}
//= i32 fwscanf(ptr, ptr, va)
#[no_mangle]
pub extern "C" fn x_fwscanf(s: u32, f: u32, a: u32) -> i32 {
    scan(Source::Stream(s), &codes(f, 2), a, true)
}
//= i32 scanf|scanf_s(ptr, va) = x_scanf
#[no_mangle]
pub extern "C" fn x_scanf(f: u32, a: u32) -> i32 {
    x_fscanf(iob(), f, a)
}
//= i32 __stdio_common_vsscanf(q64, ptr, i32, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x___stdio_common_vsscanf(_options: u64, from: u32, size: u32, f: u32, _locale: u32, a: u32) -> i32 {
    scan(text_source(from, size, 1), &codes(f, 1), a, false)
}
//= i32 __stdio_common_vfscanf(q64, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x___stdio_common_vfscanf(_options: u64, s: u32, f: u32, _locale: u32, a: u32) -> i32 {
    x_fscanf(s, f, a)
}
