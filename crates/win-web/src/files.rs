//! The program's files. Those that were bundled come from the page; what the
//! program writes is kept by the browser and wins over the bundle.
//!
//! The program sits in `C:\Game`. Bundled files are named by their path below
//! it, in small letters with `/`.

use crate::core::{global, *};
use crate::host::{self, log};
use std::collections::{BTreeMap, BTreeSet};

pub const FOLDER: &str = "C:\\Game";

#[derive(Clone)]
pub struct File {
    name: String,
    /// Its contents once they are the program's own. Until then they stay with
    /// the page, of which only what is read is fetched.
    data: Option<Vec<u8>>,
    length: u64,
    at: u64,
    written: bool,
}

impl File {
    pub fn length(&self) -> u64 {
        self.data.as_ref().map_or(self.length, |d| d.len() as u64)
    }

    /// Copy what is at `at` into `to`; returns how much there was.
    pub fn read_at(&self, at: u64, to: &mut [u8]) -> usize {
        let n = (to.len() as u64).min(self.length().saturating_sub(at)) as usize;
        if n == 0 {
            return 0;
        }
        match &self.data {
            Some(data) => to[..n].copy_from_slice(&data[at as usize..at as usize + n]),
            None => unsafe {
                host::blw_file_read(self.name.as_ptr(), self.name.len(), at as f64, to.as_mut_ptr(), n);
            },
        }
        n
    }

    /// The contents, to be changed.
    fn own(&mut self) -> &mut Vec<u8> {
        if self.data.is_none() {
            let mut all = vec![0; self.length as usize];
            self.read_at(0, &mut all);
            self.data = Some(all);
        }
        self.data.get_or_insert_with(Vec::new)
    }
}

/// What a handle stands for, for whoever outlives the handle.
pub fn of(handle: i64) -> Option<File> {
    files().open.get(&handle).cloned()
}

#[derive(Default)]
pub struct Files {
    open: BTreeMap<i64, File>,
    finds: BTreeMap<i64, Vec<(String, u32, bool)>>,
    deleted: BTreeSet<String>,
    /// What this run has written, which the other threads must see too.
    saved: BTreeMap<String, Vec<u8>>,
    folders: BTreeSet<String>,
    next: i64,
    current: String,
    missed: BTreeSet<String>,
}

pub fn files() -> &'static mut Files {
    global!(FILES: Files = Files { next: 0x100, ..Default::default() })
}

/// Windows takes no notice of spaces and dots at the end of a name.
fn ending(name: &str) -> &str {
    name.trim_end_matches([' ', '.'])
}

/// The name of a path in the bundle: relative to the program's folder, or the
/// whole path for what is elsewhere.
pub fn key(path: &[u8]) -> String {
    let p = String::from_utf8_lossy(path).replace('\\', "/").to_ascii_lowercase();
    // A drive's letter without a slash is of where one is on that drive.
    let p = match p.strip_prefix("c:") {
        Some(rest) if !rest.starts_with('/') => rest.to_string(),
        _ => p,
    };
    let full =
        if p.as_bytes().get(1) == Some(&b':') || p.starts_with('/') { p } else { format!("{}{p}", files().current) };
    let mut parts = Vec::new();
    for part in full.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(ending(p)),
        }
    }
    let joined = parts.join("/");
    match joined.strip_prefix("c:/game") {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => rest.trim_start_matches('/').to_string(),
        _ => joined,
    }
}

pub fn size(name: &str) -> Option<u32> {
    if files().deleted.contains(name) {
        return None;
    }
    if let Some(data) = files().saved.get(name) {
        return Some(data.len() as u32);
    }
    let n = unsafe { host::blw_file_size(name.as_ptr(), name.len()) };
    u32::try_from(n).ok()
}

/// A file as it is now, at its beginning.
fn load(name: &str) -> Option<File> {
    let length = size(name)? as u64;
    let data = files().saved.get(name).cloned();
    Some(File { name: name.to_string(), data, length, at: 0, written: false })
}

/// All that is in a file.
pub fn contents(name: &str) -> Option<Vec<u8>> {
    let file = load(name)?;
    let mut all = vec![0; file.length() as usize];
    file.read_at(0, &mut all);
    Some(all)
}

/// Every file's name.
pub fn names() -> Vec<String> {
    let n = unsafe { host::blw_file_list(std::ptr::null_mut(), 0) };
    let mut all = vec![0; n];
    unsafe { host::blw_file_list(all.as_mut_ptr(), n) };
    let f = files();
    let mut names: BTreeSet<String> = String::from_utf8_lossy(&all).lines().map(String::from).collect();
    names.extend(f.saved.keys().cloned());
    names.retain(|n| !f.deleted.contains(n));
    names.into_iter().collect()
}

fn is_folder(name: &str) -> bool {
    name.is_empty()
        || name == "c:"
        || name.starts_with("c:/users")
        || files().folders.contains(name)
        || names().iter().any(|n| n.strip_prefix(name).is_some_and(|r| r.starts_with('/')))
}

fn save(f: &File) {
    let Some(data) = &f.data else { return };
    files_saved(&f.name, data);
    unsafe { host::blw_file_save(f.name.as_ptr(), f.name.len(), data.as_ptr(), data.len() as i32) }
}

fn files_saved(name: &str, data: &[u8]) {
    files().saved.insert(name.to_string(), data.to_vec());
}

const INVALID: i64 = -1;

fn open(path: &[u8], access: u32, disposition: u32) -> i64 {
    let name = key(path);
    let found = load(&name);
    let exists = found.is_some();
    let empty = || File { name: name.clone(), data: Some(Vec::new()), length: 0, at: 0, written: false };
    let mut file = match (disposition, found) {
        (1, Some(_)) => {
            set_error(80);
            return INVALID;
        }
        (1 | 2 | 4, None) | (2 | 5, Some(_)) => empty(),
        (_, Some(file)) => file,
        (_, None) => {
            // For whoever chose what to bundle.
            if files().missed.insert(name.clone()) {
                log(&format!("binlift: no file {name} (bundle it with --include if the program needs it)"));
            }
            set_error(2);
            return INVALID;
        }
    };
    let f = files();
    f.deleted.remove(&name);
    f.next += 4;
    // One that is new is there however it was opened; one that is cut to
    // nothing changes.
    file.written = !exists || access & 0x4000_0000 != 0 && matches!(disposition, 2 | 5);
    if file.written {
        // It is there from now on, though what is in it is seen once it is closed.
        f.saved.insert(name, Vec::new());
    }
    f.open.insert(f.next, file);
    set_error(if exists && matches!(disposition, 2 | 4) { 183 } else { 0 });
    f.next
}

/// Whether the handle was a file's, which is now closed.
pub fn close(handle: i64) -> bool {
    match files().open.remove(&handle) {
        Some(f) => {
            if f.written {
                save(&f);
            }
            true
        }
        None => false,
    }
}

pub fn flush_all() {
    let written: Vec<i64> = files().open.iter().filter(|f| f.1.written).map(|f| *f.0).collect();
    for handle in written {
        x_FlushFileBuffers(handle);
    }
}

//= i64 CreateFileA(ptr, i32, i32, ptr, i32, i32, i64)
#[no_mangle]
pub extern "C" fn x_CreateFileA(
    path: u32,
    access: u32,
    _share: u32,
    _sa: u32,
    disposition: u32,
    _flags: u32,
    _template: i64,
) -> i64 {
    open(cstr(path), access, disposition)
}

//= i64 CreateFileW(wstr, i32, i32, ptr, i32, i32, i64)
#[no_mangle]
pub extern "C" fn x_CreateFileW(
    path: u32,
    access: u32,
    _share: u32,
    _sa: u32,
    disposition: u32,
    _flags: u32,
    _template: i64,
) -> i64 {
    open(cstr(path), access, disposition)
}

//= i32 ReadFile(i64, ptr, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_ReadFile(handle: i64, to: u32, len: u32, done: u32, overlapped: u32) -> i32 {
    let Some(f) = files().open.get_mut(&handle) else {
        put(done, 0u32);
        set_error(6);
        return 0;
    };
    // An overlapped read says itself where, and here it is over at once.
    if overlapped != 0 {
        f.at = read::<u32>(overlapped + 8) as u64 | (read::<u32>(overlapped + 12) as u64) << 32;
    }
    let n = f.read_at(f.at, bytes(to, len));
    f.at += n as u64;
    put(done, n as u32);
    finished(overlapped, n as u32);
    if overlapped != 0 && n == 0 && len != 0 {
        set_error(38);
        return 0;
    }
    1
}

/// Say in an `OVERLAPPED` that so much was moved, and set its event.
fn finished(overlapped: u32, n: u32) {
    if overlapped != 0 {
        write(overlapped, 0u32);
        write(overlapped + 4, n);
        crate::kernel::set_event(read::<i32>(overlapped + 16) as i64, true);
    }
}

//= i32 GetOverlappedResult(i64, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetOverlappedResult(_handle: i64, overlapped: u32, done: u32, _wait: i32) -> i32 {
    put(done, read::<u32>(overlapped + 4));
    1
}

//= i32 WriteFile(i64, ptr, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_WriteFile(handle: i64, from: u32, len: u32, done: u32, overlapped: u32) -> i32 {
    put(done, len);
    if handle == -11 || handle == -12 {
        let text = String::from_utf8_lossy(bytes(from, len));
        log(text.trim_end_matches('\n'));
        return 1;
    }
    let Some(f) = files().open.get_mut(&handle) else {
        set_error(6);
        return 0;
    };
    if overlapped != 0 {
        f.at = read::<u32>(overlapped + 8) as u64 | (read::<u32>(overlapped + 12) as u64) << 32;
    }
    let at = f.at as usize;
    let data = f.own();
    data.resize(data.len().max(at + len as usize), 0);
    data[at..at + len as usize].copy_from_slice(bytes(from, len));
    f.at += len as u64;
    f.written = true;
    finished(overlapped, len);
    1
}

//= i32 SetFilePointer(i64, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SetFilePointer(handle: i64, low: i32, high: u32, from: u32) -> i32 {
    let Some(f) = files().open.get_mut(&handle) else {
        set_error(6);
        return -1;
    };
    let distance = if high == 0 { low as i64 } else { (read::<i32>(high) as i64) << 32 | low as u32 as i64 };
    let base = match from {
        0 => 0,
        1 => f.at as i64,
        _ => f.length() as i64,
    };
    if base + distance < 0 {
        set_error(131);
        return -1;
    }
    f.at = (base + distance) as u64;
    put(high, (f.at >> 32) as u32);
    set_error(0);
    f.at as i32
}

//= i32 GetFileSize(i64, ptr)
#[no_mangle]
pub extern "C" fn x_GetFileSize(handle: i64, high: u32) -> i32 {
    let Some(f) = files().open.get(&handle) else {
        set_error(6);
        return -1;
    };
    put(high, (f.length() >> 32) as u32);
    set_error(0);
    f.length() as i32
}

//= i32 SetEndOfFile(i64)
#[no_mangle]
pub extern "C" fn x_SetEndOfFile(handle: i64) -> i32 {
    let Some(f) = files().open.get_mut(&handle) else { return 0 };
    let end = f.at as usize;
    f.own().resize(end, 0);
    f.written = true;
    1
}

//= i32 FlushFileBuffers(i64)
#[no_mangle]
pub extern "C" fn x_FlushFileBuffers(handle: i64) -> i32 {
    if let Some(f) = of(handle).filter(|f| f.written) {
        save(&f);
    }
    1
}

//= i32 GetFileType(i64)
#[no_mangle]
pub extern "C" fn x_GetFileType(handle: i64) -> i32 {
    if files().open.contains_key(&handle) {
        1
    } else {
        2
    }
}

//= ok DeleteFileA(path) = x_unlink
//= ok DeleteFileW(wpath) = x_unlink
#[no_mangle]
pub extern "C" fn x_unlink(path: u32) -> i32 {
    let name = key(cstr(path));
    if size(&name).is_none() {
        return -1;
    }
    unsafe { host::blw_file_save(name.as_ptr(), name.len(), std::ptr::null(), -1) };
    files().deleted.insert(name);
    0
}

//= i32 RemoveDirectoryA(path)
//= i32 RemoveDirectoryW(wpath) = x_RemoveDirectoryA
#[no_mangle]
pub extern "C" fn x_RemoveDirectoryA(path: u32) -> i32 {
    let name = key(cstr(path));
    let under = format!("{name}/");
    if names().iter().any(|n| n.starts_with(&under)) || files().folders.iter().any(|f| f.starts_with(&under)) {
        set_error(145);
        return 0;
    }
    if !files().folders.remove(&name) {
        set_error(2);
        return 0;
    }
    1
}

//= i32 CreateDirectoryA(path, ptr)
#[no_mangle]
pub extern "C" fn x_CreateDirectoryA(path: u32, _sa: u32) -> i32 {
    let name = key(cstr(path));
    if is_folder(&name) || size(&name).is_some() {
        set_error(183);
        return 0;
    }
    files().folders.insert(name);
    1
}

//= i32 GetFileAttributesA(path)
//= i32 GetFileAttributesW(wpath) = x_GetFileAttributesA
#[no_mangle]
pub extern "C" fn x_GetFileAttributesA(path: u32) -> i32 {
    let name = key(cstr(path));
    if size(&name).is_some() {
        0x80
    } else if is_folder(&name) {
        0x10
    } else {
        set_error(2);
        -1
    }
}

fn matches(pattern: &[u8], name: &[u8]) -> bool {
    match pattern.first() {
        None => name.is_empty(),
        Some(b'*') => (0..=name.len()).any(|i| matches(&pattern[1..], &name[i..])),
        Some(&c) => name.first().is_some_and(|&n| c == b'?' || c == n) && matches(&pattern[1..], &name[1..]),
    }
}

/// `WIN32_FIND_DATAA`.
fn found(to: u32, entry: &(String, u32, bool)) {
    bytes(to, 320).fill(0);
    write(to, if entry.2 { 0x10u32 } else { 0x80 });
    write(to + 32, entry.1);
    put_str(to + 44, 260, entry.0.as_bytes());
}

//= i64 FindFirstFileA(path, ptr)
#[no_mangle]
pub extern "C" fn x_FindFirstFileA(path: u32, to: u32) -> i64 {
    let pattern = key(cstr(path));
    let (folder, mut pattern) = match pattern.rsplit_once('/') {
        Some((f, p)) => (format!("{f}/"), p.to_string()),
        None => (String::new(), pattern),
    };
    if pattern == "*.*" {
        pattern = "*".into();
    }
    let mut entries = BTreeMap::new();
    for name in names() {
        let Some(rest) = name.strip_prefix(&folder) else { continue };
        let (first, is_folder) = match rest.split_once('/') {
            Some((first, _)) => (first, true),
            None => (rest, false),
        };
        // ".*" at the end also stands for no ending at all.
        let bare = pattern.strip_suffix(".*").filter(|_| !first.contains('.'));
        if matches(pattern.as_bytes(), first.as_bytes()) || bare.is_some_and(|p| matches(p.as_bytes(), first.as_bytes())) {
            let length = if is_folder { 0 } else { size(&name).unwrap_or(0) };
            entries.insert(first.to_string(), (length, is_folder));
        }
    }
    let mut list: Vec<_> = entries.into_iter().map(|(n, (s, d))| (n, s, d)).rev().collect();
    let Some(first) = list.pop() else {
        set_error(2);
        return INVALID;
    };
    found(to, &first);
    let f = files();
    f.next += 4;
    f.finds.insert(f.next, list);
    f.next
}

//= i32 FindNextFileA(i64, ptr)
#[no_mangle]
pub extern "C" fn x_FindNextFileA(handle: i64, to: u32) -> i32 {
    match files().finds.get_mut(&handle).and_then(Vec::pop) {
        Some(e) => {
            found(to, &e);
            1
        }
        None => {
            set_error(18);
            0
        }
    }
}

//= i32 FindClose(i64)
#[no_mangle]
pub extern "C" fn x_FindClose(handle: i64) -> i32 {
    files().finds.remove(&handle).is_some() as i32
}

//= i32 GetCurrentDirectoryA(i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetCurrentDirectoryA(capacity: u32, to: u32) -> i32 {
    let current = files().current.trim_end_matches('/').replace('/', "\\");
    let whole = if current.as_bytes().get(1) == Some(&b':') {
        current
    } else if current.is_empty() {
        FOLDER.into()
    } else {
        format!("{FOLDER}\\{current}")
    };
    // Without room, how much there has to be, the zero included.
    if whole.len() as u32 >= capacity {
        return whole.len() as i32 + 1;
    }
    put_str(to, capacity, whole.as_bytes());
    whole.len() as i32
}

//= i32 SetCurrentDirectoryA(path)
#[no_mangle]
pub extern "C" fn x_SetCurrentDirectoryA(path: u32) -> i32 {
    let mut name = key(cstr(path));
    if !name.is_empty() {
        name.push('/');
    }
    files().current = name;
    1
}

//= i32 GetFullPathNameA(path, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GetFullPathNameA(path: u32, capacity: u32, to: u32, file: u32) -> i32 {
    let given = String::from_utf8_lossy(cstr(path)).replace('/', "\\");
    let given = match given.strip_prefix("C:").or_else(|| given.strip_prefix("c:")) {
        Some(rest) if !rest.starts_with('\\') => rest.to_string(),
        _ => given,
    };
    let whole = if given.as_bytes().get(1) == Some(&b':') {
        given
    } else if given.starts_with('\\') {
        format!("C:{given}")
    } else {
        let current = files().current.trim_end_matches('/').replace('/', "\\");
        match (current.as_bytes().get(1), current.is_empty()) {
            (Some(b':'), _) => format!("{current}\\{given}"),
            (_, true) => format!("{FOLDER}\\{given}"),
            _ => format!("{FOLDER}\\{current}\\{given}"),
        }
    };
    let (drive, rest) = whole.split_at(2);
    let mut parts: Vec<&str> = Vec::new();
    for part in rest.split('\\') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(ending(p)),
        }
    }
    let mut out = format!("{drive}\\{}", parts.join("\\"));
    if rest.ends_with('\\') && !parts.is_empty() {
        out.push('\\');
    }
    if out.len() as u32 >= capacity {
        return out.len() as i32 + 1;
    }
    put_str(to, capacity, out.as_bytes());
    let name = out.rfind('\\').map_or(0, |i| i + 1);
    put(file, if name < out.len() { to + name as u32 } else { 0 });
    out.len() as i32
}

// There is one drive, C.
//= i32 GetDriveTypeA(ptr)
#[no_mangle]
pub extern "C" fn x_GetDriveTypeA(root: u32) -> i32 {
    match cstr(root).first() {
        None | Some(b'c' | b'C' | b'\\') => 3,
        _ => 1,
    }
}
//= i32 GetLogicalDriveStringsA(i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetLogicalDriveStringsA(capacity: u32, to: u32) -> i32 {
    if capacity < 5 {
        return 5;
    }
    bytes(to, 5).copy_from_slice(b"C:\\\0\0");
    4
}
//= i32 GetVolumeInformationA(ptr, ptr, i32, ptr, ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_GetVolumeInformationA(
    root: u32,
    name: u32,
    room: u32,
    serial: u32,
    longest: u32,
    flags: u32,
    system: u32,
    system_room: u32,
) -> i32 {
    if x_GetDriveTypeA(root) != 3 {
        set_error(3);
        return 0;
    }
    put_str(name, room, b"");
    put(serial, 0x1234_5678u32);
    put(longest, 255u32);
    put(flags, 3u32);
    put_str(system, system_room, b"NTFS");
    1
}
// 8 GB are free. Sectors are of 2048 bytes, so that reads are of whole ones
// whichever the program expects.
//= i32 GetDiskFreeSpaceA(ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GetDiskFreeSpaceA(_root: u32, per_cluster: u32, per_sector: u32, free: u32, all: u32) -> i32 {
    put(per_cluster, 2u32);
    put(per_sector, 2048u32);
    put(free, 1u32 << 21);
    put(all, 1u32 << 22);
    1
}

/// Put a file somewhere else, and with `leave`, not take it from where it was.
fn place(from: u32, to: u32, fail: bool, leave: bool) -> i32 {
    let (a, b) = (key(cstr(from)), key(cstr(to)));
    let Some(mut file) = load(&a) else {
        set_error(2);
        return 0;
    };
    if fail && size(&b).is_some() {
        // CopyFile and MoveFile say this differently.
        set_error(if leave { 80 } else { 183 });
        return 0;
    }
    if a == b {
        return 1;
    }
    file.own();
    file.name = b.clone();
    files().deleted.remove(&b);
    save(&file);
    if !leave {
        x_unlink(from);
    }
    1
}
//= i32 MoveFileA(path, path)
#[no_mangle]
pub extern "C" fn x_MoveFileA(from: u32, to: u32) -> i32 {
    place(from, to, true, false)
}
//= i32 CopyFileA(path, path, i32)
#[no_mangle]
pub extern "C" fn x_CopyFileA(from: u32, to: u32, fail: i32) -> i32 {
    place(from, to, fail != 0, true)
}
//= i32 SetFileAttributesA(path, i32) => 1

//= i32 GetTempPathA(i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetTempPathA(capacity: u32, to: u32) -> i32 {
    let path = b"C:\\Users\\Player\\AppData\\Local\\Temp\\";
    if path.len() as u32 >= capacity {
        return path.len() as i32 + 1;
    }
    put_str(to, capacity, path);
    path.len() as i32
}
//= i32 GetTempFileNameA(ptr, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetTempFileNameA(folder: u32, prefix: u32, number: u32, to: u32) -> i32 {
    let folder = String::from_utf8_lossy(cstr(folder)).trim_end_matches('\\').to_string();
    let prefix: String = String::from_utf8_lossy(cstr(prefix)).chars().take(3).collect();
    let mut n = number & 0xffff;
    loop {
        let name = format!("{folder}\\{prefix}{:x}.tmp", if number == 0 { n + 1 } else { n });
        if number != 0 || size(&key(name.as_bytes())).is_none() {
            put_str(to, 260, name.as_bytes());
            if number == 0 {
                // It is there from now on, so that nobody else takes it.
                files_saved(&key(name.as_bytes()), &[]);
                n += 1;
            }
            return n as i32;
        }
        n += 1;
    }
}
//= i32 OpenFile(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_OpenFile(path: u32, about: u32, how: u32) -> i32 {
    let (access, disposition) = match (how & 3, how & 0x1000) {
        (0, 0) => (0x8000_0000, 3),
        (_, 0) => (0xc000_0000, 3),
        _ => (0xc000_0000, 2),
    };
    let handle = open(cstr(path), access, disposition);
    if about != 0 {
        bytes(about, 136).fill(0);
        write(about, 136u8);
        write(about + 1, 1u8);
        if handle == INVALID {
            write(about + 2, last_error() as u16);
        }
        put_str(about + 8, 128, cstr(path));
    }
    handle as i32
}

/// `WIN32_FIND_DATAW` from what was found, which is the same before the names.
fn widen_found(narrow: u32, to: u32) {
    bytes(to, 592).fill(0);
    let head: [u8; 44] = read(narrow);
    bytes(to, 44).copy_from_slice(&head);
    for (i, c) in String::from_utf8_lossy(cstr(narrow + 44)).encode_utf16().take(259).enumerate() {
        write(to + 44 + 2 * i as u32, c);
    }
}

//= i64 FindFirstFileExW(wpath, i32, ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_FindFirstFileExW(path: u32, _level: u32, to: u32, _how: u32, _filter: u32, _flags: u32) -> i64 {
    let narrow = alloc(320);
    let found = x_FindFirstFileA(path, narrow);
    if found != INVALID {
        widen_found(narrow, to);
    }
    free(narrow);
    found
}

//= i32 FindNextFileW(i64, ptr)
#[no_mangle]
pub extern "C" fn x_FindNextFileW(handle: i64, to: u32) -> i32 {
    let narrow = alloc(320);
    let found = x_FindNextFileA(handle, narrow);
    if found != 0 {
        widen_found(narrow, to);
    }
    free(narrow);
    found
}

//= i32 SetFilePointerEx(i64, q64, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SetFilePointerEx(handle: i64, distance: i64, to: u32, from: u32) -> i32 {
    let Some(f) = files().open.get_mut(&handle) else {
        set_error(6);
        return 0;
    };
    let base = match from {
        0 => 0,
        1 => f.at as i64,
        _ => f.length() as i64,
    };
    if base + distance < 0 {
        set_error(131);
        return 0;
    }
    f.at = (base + distance) as u64;
    put(to, f.at as u32);
    if to != 0 {
        write(to + 4, (f.at >> 32) as u32);
    }
    1
}

//= i64 FindFirstFileW(wpath, ptr)
#[no_mangle]
pub extern "C" fn x_FindFirstFileW(path: u32, to: u32) -> i64 {
    x_FindFirstFileExW(path, 0, to, 0, 0, 0)
}

//= i32 GetFileAttributesExW(wpath, i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetFileAttributesExW(path: u32, _level: u32, to: u32) -> i32 {
    let attributes = x_GetFileAttributesA(path);
    if attributes == -1 {
        return 0;
    }
    bytes(to, 36).fill(0);
    write(to, attributes);
    write(to + 32, size(&key(cstr(path))).unwrap_or(0));
    1
}

//= i32 GetFileInformationByHandle(i64, ptr)
#[no_mangle]
pub extern "C" fn x_GetFileInformationByHandle(handle: i64, to: u32) -> i32 {
    let Some(f) = files().open.get(&handle) else {
        set_error(6);
        return 0;
    };
    let length = f.length();
    bytes(to, 52).fill(0);
    write(to, 0x80u32);
    write(to + 32, (length >> 32) as u32);
    write(to + 36, length as u32);
    write(to + 40, 1u32);
    1
}

/// Write a narrow string as a wide one; returns its length, or what it needs.
fn widen_into(narrow: u32, capacity: u32, to: u32) -> i32 {
    let wide: Vec<u16> = String::from_utf8_lossy(cstr(narrow)).encode_utf16().collect();
    if wide.len() as u32 >= capacity {
        return wide.len() as i32 + 1;
    }
    for (i, c) in wide.iter().chain([&0]).enumerate() {
        write(to + 2 * i as u32, *c);
    }
    wide.len() as i32
}

//= i32 GetCurrentDirectoryW(i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetCurrentDirectoryW(capacity: u32, to: u32) -> i32 {
    let narrow = alloc(1024);
    x_GetCurrentDirectoryA(1024, narrow);
    let n = widen_into(narrow, capacity, to);
    free(narrow);
    n
}

//= i32 GetFullPathNameW(wpath, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_GetFullPathNameW(path: u32, capacity: u32, to: u32, file: u32) -> i32 {
    let narrow = alloc(1024);
    x_GetFullPathNameA(path, 1024, narrow, 0);
    let n = widen_into(narrow, capacity, to);
    free(narrow);
    if file != 0 && (n as u32) < capacity {
        let after = (0..n as u32).rev().find(|&i| read::<u16>(to + 2 * i) == b'\\' as u16).map_or(0, |i| i + 1);
        write(file, if after < n as u32 { to + 2 * after } else { 0 });
    }
    n
}

//= i32 CreateDirectoryW(wpath, ptr) = x_CreateDirectoryA
//= i32 GetDriveTypeW(wpath) = x_GetDriveTypeA
//= i32 AreFileApisANSI() => 1
//= i32 PeekNamedPipe(i64, ptr, i32, ptr, ptr, ptr) => 0
// ---- The calls of 16-bit Windows, which some programs still read with ------------

//= i32 _lopen(ptr, i32)
#[no_mangle]
pub extern "C" fn x__lopen(path: u32, how: u32) -> i32 {
    let access = match how & 3 {
        0 => 0x8000_0000,
        1 => 0x4000_0000,
        _ => 0xc000_0000,
    };
    x_CreateFileA(path, access, 1, 0, 3, 0x80, 0) as i32
}
//= i32 _lread(i32, ptr, i32)
//= i32 _hread(i32, ptr, i32) = x__lread
#[no_mangle]
pub extern "C" fn x__lread(file: i32, to: u32, n: u32) -> i32 {
    let done = alloc(4);
    write(done, 0u32);
    let ok = x_ReadFile(file as i64, to, n, done, 0);
    let count = read::<i32>(done);
    free(done);
    if ok == 0 {
        -1
    } else {
        count
    }
}
//= i32 _llseek(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x__llseek(file: i32, to: i32, from: u32) -> i32 {
    x_SetFilePointer(file as i64, to, 0, from)
}
//= i32 _lclose(i32)
#[no_mangle]
pub extern "C" fn x__lclose(file: i32) -> i32 {
    crate::kernel::x_CloseHandle(file as i64);
    0
}
