//! Memory cards, as the service of `mcserv` offers them: each card is a folder
//! of the host, with the card's files and directories in it.
//!
//! Numbers and layouts are those of ps2sdk's `libmc`, for both its older and
//! its newer modules.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const NO_ENTRY: i32 = -4;
const DENIED: i32 = -5;
const NOT_EMPTY: i32 = -6;
const NO_HANDLE: i32 = -7;
const NO_CARD: i32 = -10;
/// Free clusters of a kilobyte that an 8 MB card reports.
const FREE: u32 = 8000;

/// What the service does, by the numbers of the newer and the older module.
#[derive(Clone, Copy, PartialEq)]
enum Function {
    Info,
    Open,
    Close,
    Seek,
    Read,
    Write,
    Flush,
    ChangeDirectory,
    List,
    SetInfo,
    Delete,
    Format,
    Space,
    Other,
}

fn function(number: u32) -> Function {
    use Function::*;
    match number {
        0x01 | 0x78 => Info,
        0x02 | 0x71 => Open,
        0x03 | 0x72 => Close,
        0x04 | 0x75 => Seek,
        0x05 | 0x73 => Read,
        0x06 | 0x74 => Write,
        0x0a | 0x7a => Flush,
        0x0c | 0x7b => ChangeDirectory,
        0x0d | 0x76 => List,
        0x0e | 0x7c => SetInfo,
        0x0f | 0x79 => Delete,
        0x10 | 0x11 | 0x77 | 0x80 => Format,
        0x12 => Space,
        _ => Other,
    }
}

/// An entry of a directory: name, size, whether a directory, and when changed.
type Entry = (String, u32, bool, u64);

#[derive(Default)]
struct Card {
    folder: Option<PathBuf>,
    /// The current directory, as its parts.
    current: Vec<String>,
    /// What is left to report of a listing.
    listing: std::collections::VecDeque<Entry>,
    /// Whether the program has been told of the card.
    seen: bool,
}

/// What a call answers: the result, and data for the program's memory.
pub(crate) type Reply = (i32, Vec<(u32, Vec<u8>)>);

#[derive(Default)]
pub(crate) struct Cards {
    cards: [Card; 2],
    files: Vec<Option<File>>,
}

fn word(bytes: &[u8], at: usize) -> u32 {
    bytes.get(at..at + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().expect("four bytes")))
}

fn text(bytes: &[u8]) -> String {
    bytes.iter().take_while(|&&c| c != 0).map(|&c| c as char).collect()
}

/// Whether the host accepts `name` as a file of its own folder.
fn plain(name: &str) -> bool {
    const DEVICES: [&str; 6] = ["con", "prn", "aux", "nul", "com", "lpt"];
    let stem = name.split('.').next().unwrap_or("").to_ascii_lowercase();
    let device = DEVICES.iter().any(|d| stem.trim_end_matches(|c: char| c.is_ascii_digit()) == *d);
    !device
        && name.len() <= 32
        && !name.ends_with(['.', ' '])
        && !name.chars().any(|c| c < ' ' || "\\/:*?\"<>|".contains(c))
}

/// Whether `name` fits a pattern with `*` and `?`.
fn fits(pattern: &[u8], name: &[u8]) -> bool {
    match pattern.split_first() {
        None => name.is_empty(),
        Some((b'*', rest)) => (0..=name.len()).any(|n| fits(rest, &name[n..])),
        Some((&p, rest)) => name.split_first().is_some_and(|(&c, more)| (p == b'?' || p == c) && fits(rest, more)),
    }
}

/// `sceMcStDateTime` of seconds since 1970.
fn date(seconds: u64) -> [u8; 8] {
    let (days, rest) = ((seconds / 86_400) as i64 + 719_468, seconds % 86_400);
    let era = days / 146_097;
    let day = days - era * 146_097;
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let of_year = day - (365 * year + year / 4 - year / 100);
    let shifted = (5 * of_year + 2) / 153;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    let year = (year + era * 400 + (month <= 2) as i64) as u16;
    let [low, high] = year.to_le_bytes();
    let day = (of_year - (153 * shifted + 2) / 5 + 1) as u8;
    let time = [(rest % 60) as u8, (rest / 60 % 60) as u8, (rest / 3600) as u8];
    [0, time[0], time[1], time[2], day, month as u8, low, high]
}

/// A `sceMcTblGetDir`.
fn describe((name, size, directory, changed): &Entry) -> [u8; 64] {
    let mut out = [0; 64];
    out[..8].copy_from_slice(&date(*changed));
    out[8..16].copy_from_slice(&date(*changed));
    out[16..20].copy_from_slice(&size.to_le_bytes());
    // Readable, writable, executable, closed and existing, and what it is.
    let mode: u16 = 0x8487 | if *directory { 0x20 } else { 0x10 };
    out[20..22].copy_from_slice(&mode.to_le_bytes());
    for (to, c) in out[32..63].iter_mut().zip(name.chars()) {
        *to = c as u8;
    }
    out
}

impl Cards {
    /// Put the folders of the two cards in; without one, a slot is empty.
    pub fn new(folders: [Option<PathBuf>; 2]) -> Cards {
        let cards = folders.map(|folder| Card { folder, ..Card::default() });
        Cards { cards, files: vec![] }
    }

    /// The parts of `path`, from the root of the card.
    fn parts(&self, port: usize, path: &str) -> Vec<String> {
        let mut out = if path.starts_with('/') { vec![] } else { self.cards[port].current.clone() };
        for part in path.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    out.pop();
                }
                _ => out.push(part.into()),
            }
        }
        out
    }

    fn host(&self, port: usize, parts: &[String]) -> Option<PathBuf> {
        let mut out = self.cards[port].folder.clone()?;
        for part in parts {
            if !plain(part) {
                return None;
            }
            out.push(part);
        }
        Some(out)
    }

    fn entries(&self, port: usize, path: &str) -> Vec<Entry> {
        let mut parts = self.parts(port, path);
        let pattern = parts.pop().unwrap_or_else(|| "*".into());
        let Some(folder) = self.host(port, &parts) else { return vec![] };
        let changed = |m: &fs::Metadata| {
            let since = m.modified().unwrap_or(SystemTime::UNIX_EPOCH).duration_since(UNIX_EPOCH);
            since.map_or(0, |d| d.as_secs())
        };
        let mut all: Vec<Entry> = fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let (name, m) = (e.file_name().into_string().ok()?, e.metadata().ok()?);
                Some((name, if m.is_dir() { 0 } else { m.len() as u32 }, m.is_dir(), changed(&m)))
            })
            .collect();
        all.sort();
        // Directories below the root list themselves and what holds them.
        if !parts.is_empty() {
            all.splice(0..0, [(".".into(), 0, true, 0), ("..".into(), 0, true, 0)]);
        }
        all.retain(|e| fits(pattern.as_bytes(), e.0.as_bytes()));
        all
    }

    /// A call of the service. `read` reads the program's memory.
    pub fn call(&mut self, number: u32, args: &[u8], read: &mut dyn FnMut(u32, usize) -> Vec<u8>) -> Reply {
        use Function::*;
        let function = function(number);
        let at = |n| word(args, n);
        // Calls on a file name it, the others a port and a slot.
        if matches!(function, Close | Seek | Read | Write | Flush) {
            return self.file_call(function, number, args, read);
        }
        let (port, slot) = match function {
            Info | Format => (at(4), at(8)),
            _ => (at(0), at(4)),
        };
        let port = port as usize;
        let present = slot == 0 && self.cards.get(port).is_some_and(|c| c.folder.is_some());
        if function == Info {
            let mut out = vec![0; if number == 0x01 { 192 } else { 64 }];
            let mut result = NO_CARD;
            if present {
                // A card of the second generation, formatted.
                out[..4].copy_from_slice(&2u32.to_le_bytes());
                out[4..8].copy_from_slice(&FREE.to_le_bytes());
                if let Some(formatted) = out.get_mut(144) {
                    *formatted = 1;
                }
                // A card that the program has not heard of is a new one.
                result = if std::mem::replace(&mut self.cards[port].seen, true) { 0 } else { -1 };
            }
            return (result, vec![(at(28), out)]);
        }
        if !present {
            return (NO_CARD, vec![]);
        }
        if let Some(folder) = &self.cards[port].folder {
            if fs::create_dir_all(folder).is_err() {
                return (NO_CARD, vec![]);
            }
        }
        let (flags, most, table) = (at(8), at(12), at(16));
        let name = text(args.get(20..).unwrap_or_default());
        let path = || self.host(port, &self.parts(port, &name));
        match function {
            Open => {
                let Some(path) = path() else { return (DENIED, vec![]) };
                // Making a directory.
                if flags & 0x40 != 0 {
                    return (if fs::create_dir(path).is_ok() { 0 } else { NO_ENTRY }, vec![]);
                }
                let write = flags & 2 != 0;
                let opened = OpenOptions::new()
                    .read(true)
                    .write(write)
                    .create(write && flags & 0x200 != 0)
                    .truncate(write && flags & 0x400 != 0)
                    .open(path);
                let Ok(file) = opened else { return (NO_ENTRY, vec![]) };
                let free = self.files.iter().position(Option::is_none).unwrap_or(self.files.len());
                if free == self.files.len() {
                    if free >= 16 {
                        return (NO_HANDLE, vec![]);
                    }
                    self.files.push(None);
                }
                self.files[free] = Some(file);
                (free as i32, vec![])
            }
            ChangeDirectory => {
                let parts = self.parts(port, &name);
                if !self.host(port, &parts).is_some_and(|p| p.is_dir()) {
                    return (NO_ENTRY, vec![]);
                }
                // The directory that was current is given back.
                let mut before = format!("/{}", self.cards[port].current.join("/")).into_bytes();
                before.resize(1024, 0);
                self.cards[port].current = parts;
                (0, vec![(table, before)])
            }
            List => {
                // The first call of a listing says so, others go on with it.
                if flags == 0 {
                    self.cards[port].listing = self.entries(port, &name).into();
                }
                let listing = &mut self.cards[port].listing;
                let take = listing.len().min(most as usize);
                let out: Vec<u8> = listing.drain(..take).flat_map(|e| describe(&e)).collect();
                (take as i32, vec![(table, out)])
            }
            SetInfo => {
                let Some(from) = path().filter(|p| p.exists()) else { return (NO_ENTRY, vec![]) };
                // Renaming; the times and attributes are the host's.
                if flags & 0x10 != 0 {
                    let new = text(&read(table.wrapping_add(32), 32));
                    if !plain(&new) || new.is_empty() || fs::rename(&from, from.with_file_name(new)).is_err() {
                        return (DENIED, vec![]);
                    }
                }
                (0, vec![])
            }
            Delete => {
                let Some(path) = path().filter(|p| p.exists() && Some(p) != self.cards[port].folder.as_ref()) else {
                    return (NO_ENTRY, vec![]);
                };
                let done = if path.is_dir() { fs::remove_dir(path) } else { fs::remove_file(path) };
                (if done.is_ok() { 0 } else { NOT_EMPTY }, vec![])
            }
            // Folders are always formatted, and nothing of the host is erased
            // wholesale.
            Format => (0, vec![]),
            Space => (FREE as i32, vec![]),
            _ => (0, vec![]),
        }
    }

    fn file_call(
        &mut self,
        function: Function,
        number: u32,
        args: &[u8],
        read: &mut dyn FnMut(u32, usize) -> Vec<u8>,
    ) -> Reply {
        use Function::*;
        let at = |n| word(args, n);
        let [fd, size, offset, origin, buffer, param] = [at(0), at(12), at(16), at(20), at(24), at(28)];
        if function == Flush {
            return (0, vec![]);
        }
        let Some(slot) = self.files.get_mut(fd as usize) else { return (DENIED, vec![]) };
        if function == Close {
            return (if slot.take().is_some() { 0 } else { DENIED }, vec![]);
        }
        let Some(file) = slot else { return (DENIED, vec![]) };
        match function {
            Seek => {
                let offset = offset as i32 as i64;
                let to = match origin {
                    0 => SeekFrom::Start(offset.max(0) as u64),
                    1 => SeekFrom::Current(offset),
                    _ => SeekFrom::End(offset),
                };
                (file.seek(to).map_or(DENIED, |p| p as i32), vec![])
            }
            Read => {
                let mut data = vec![];
                if (&mut *file).take(size.min(1 << 23) as u64).read_to_end(&mut data).is_err() {
                    return (DENIED, vec![]);
                }
                // Nothing is left over for the program to copy into place.
                let end = vec![0; if number == 0x05 { 192 } else { 64 }];
                (data.len() as i32, vec![(buffer, data), (param, end)])
            }
            Write => {
                // Bytes before the first aligned one come with the call.
                let mut data = args.get(32..32 + origin.min(16) as usize).unwrap_or_default().to_vec();
                data.extend(read(buffer, size.min(1 << 23) as usize));
                (file.write_all(&data).map_or(DENIED, |_| data.len() as i32), vec![])
            }
            _ => (DENIED, vec![]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(flags: u32, most: u32, table: u32, name: &str) -> Vec<u8> {
        let mut args: Vec<u8> = [0, 0, flags, most, table].iter().flat_map(|w| w.to_le_bytes()).collect();
        args.extend(name.bytes());
        args.resize(1044, 0);
        args
    }

    fn file(fd: i32, size: u32, offset: u32, origin: u32, buffer: u32) -> Vec<u8> {
        [fd as u32, 0, 0, size, offset, origin, buffer, 0x99, 0, 0, 0, 0].iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    #[test]
    fn saves_and_finds_a_file() {
        let folder = std::env::temp_dir().join(format!("ps2-card-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let mut cards = Cards::new([Some(folder.clone()), None]);
        let mut memory = |at: u32, size: usize| (0..size).map(|n| (at as usize + n) as u8).collect::<Vec<_>>();
        assert_eq!(cards.call(0x02, &named(0x40, 0, 0, "/SAVE"), &mut memory).0, 0);
        assert_eq!(cards.call(0x0c, &named(0, 0, 0x100, "/SAVE"), &mut memory).0, 0);
        let fd = cards.call(0x02, &named(0x202, 0, 0, "data"), &mut memory).0;
        assert_eq!(cards.call(0x06, &file(fd, 20, 0, 0, 16), &mut memory).0, 20);
        assert_eq!(cards.call(0x04, &file(fd, 0, 4, 0, 0), &mut memory).0, 4);
        let (n, writes) = cards.call(0x05, &file(fd, 100, 0, 0, 0x500), &mut memory);
        assert_eq!((n, writes[0].0, &writes[0].1[..3]), (16, 0x500, &[20, 21, 22][..]));
        assert_eq!(cards.call(0x03, &file(fd, 0, 0, 0, 0), &mut memory).0, 0);
        let (n, writes) = cards.call(0x0d, &named(0, 8, 0x800, "/SAVE/d*"), &mut memory);
        assert_eq!((n, writes[0].1.len(), &writes[0].1[32..37]), (1, 64, &b"data\0"[..]));
        // Nothing outside the card can be named.
        assert_eq!(cards.call(0x02, &named(1, 0, 0, "/../../x"), &mut memory).0, NO_ENTRY);
        assert_eq!(cards.call(0x02, &named(0x202, 0, 0, "/a\\..\\b"), &mut memory).0, DENIED);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn dates_are_of_the_calendar() {
        assert_eq!(date(1_104_580_800), [0, 0, 0, 12, 1, 1, 0xd5, 0x07]);
    }
}
