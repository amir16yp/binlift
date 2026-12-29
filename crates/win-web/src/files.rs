//! The program's files. Those that were bundled come from the page; what the
//! program writes is kept by the browser and wins over the bundle.
//!
//! The program sits in `C:\Game`. Bundled files are named by their path below
//! it, in small letters with `/`.

use crate::core::{global, *};
use crate::host::{self, log};
use std::collections::{BTreeMap, BTreeSet};

pub const FOLDER: &str = "C:\\Game";

pub struct File {
    name: String,
    data: Vec<u8>,
    at: u64,
    written: bool,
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

/// The name of a path in the bundle: relative to the program's folder, or the
/// whole path for what is elsewhere.
pub fn key(path: &[u8]) -> String {
    let p = String::from_utf8_lossy(path).replace('\\', "/").to_ascii_lowercase();
    let full =
        if p.as_bytes().get(1) == Some(&b':') || p.starts_with('/') { p } else { format!("{}{p}", files().current) };
    let mut parts = Vec::new();
    for part in full.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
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

fn load(name: &str) -> Option<Vec<u8>> {
    if let Some(data) = files().saved.get(name) {
        return Some(data.clone());
    }
    let mut data = vec![0; size(name)? as usize];
    unsafe { host::blw_file_read(name.as_ptr(), name.len(), data.as_mut_ptr()) };
    Some(data)
}

/// Every file's name.
fn names() -> Vec<String> {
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
    files_saved(&f.name, &f.data);
    unsafe { host::blw_file_save(f.name.as_ptr(), f.name.len(), f.data.as_ptr(), f.data.len() as i32) }
}

fn files_saved(name: &str, data: &[u8]) {
    files().saved.insert(name.to_string(), data.to_vec());
}

const INVALID: i64 = -1;

fn open(path: &[u8], access: u32, disposition: u32) -> i64 {
    let name = key(path);
    let found = load(&name);
    let exists = found.is_some();
    let data = match (disposition, found) {
        (1, Some(_)) => {
            set_error(80);
            return INVALID;
        }
        (1 | 2 | 4, None) => Vec::new(),
        (2 | 5, Some(_)) => Vec::new(),
        (_, Some(data)) => data,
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
    let written = access & 0x4000_0000 != 0 && (!exists || matches!(disposition, 2 | 5));
    f.open.insert(f.next, File { name, data, at: 0, written });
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
pub extern "C" fn x_ReadFile(handle: i64, to: u32, len: u32, done: u32, _overlapped: u32) -> i32 {
    let Some(f) = files().open.get_mut(&handle) else {
        put(done, 0u32);
        set_error(6);
        return 0;
    };
    let at = (f.at as usize).min(f.data.len());
    let n = (len as usize).min(f.data.len() - at);
    bytes(to, n as u32).copy_from_slice(&f.data[at..at + n]);
    f.at += n as u64;
    put(done, n as u32);
    1
}

//= i32 WriteFile(i64, ptr, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_WriteFile(handle: i64, from: u32, len: u32, done: u32, _overlapped: u32) -> i32 {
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
    let at = f.at as usize;
    f.data.resize(f.data.len().max(at + len as usize), 0);
    f.data[at..at + len as usize].copy_from_slice(bytes(from, len));
    f.at += len as u64;
    f.written = true;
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
        _ => f.data.len() as i64,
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
    put(high, 0u32);
    files().open.get(&handle).map_or(-1, |f| f.data.len() as i32)
}

//= i32 SetEndOfFile(i64)
#[no_mangle]
pub extern "C" fn x_SetEndOfFile(handle: i64) -> i32 {
    let Some(f) = files().open.get_mut(&handle) else { return 0 };
    f.data.resize(f.at as usize, 0);
    f.written = true;
    1
}

//= i32 FlushFileBuffers(i64)
#[no_mangle]
pub extern "C" fn x_FlushFileBuffers(handle: i64) -> i32 {
    let written = files().open.get(&handle).filter(|f| f.written).map(|f| (f.name.clone(), f.data.clone()));
    if let Some((name, data)) = written {
        save(&File { name, data, at: 0, written: true });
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

//= i32 CreateDirectoryA(path, ptr)
#[no_mangle]
pub extern "C" fn x_CreateDirectoryA(path: u32, _sa: u32) -> i32 {
    let name = key(cstr(path));
    if is_folder(&name) {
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
        if matches(pattern.as_bytes(), first.as_bytes()) {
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
