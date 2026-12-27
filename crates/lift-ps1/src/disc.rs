//! CD images: raw ones with 2352 bytes per sector (`.bin`), and plain ISO 9660
//! ones with the 2048 data bytes only.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const RAW: usize = 2352;
pub const DATA: usize = 2048;
const SYNC: [u8; 12] = [0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0];

/// A `.cue` sheet stands for the first file it names.
pub fn image_path(path: &Path) -> PathBuf {
    let cue = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("cue"));
    let named = cue.then(|| std::fs::read_to_string(path).ok()).flatten().and_then(|sheet| {
        let line = sheet.lines().find_map(|l| l.trim().strip_prefix("FILE"))?;
        Some(path.with_file_name(line.split('"').nth(1)?))
    });
    named.unwrap_or_else(|| path.to_path_buf())
}

pub struct Disc<R> {
    image: R,
    raw: bool,
    sectors: u32,
}

impl<R: Read + Seek> Disc<R> {
    pub fn open(mut image: R) -> std::io::Result<Disc<R>> {
        let len = image.seek(SeekFrom::End(0))?;
        image.seek(SeekFrom::Start(0))?;
        let mut head = [0; 12];
        let raw = image.read_exact(&mut head).is_ok() && head == SYNC;
        let sectors = (len / if raw { RAW } else { DATA } as u64) as u32;
        Ok(Disc { image, raw, sectors })
    }

    pub fn sectors(&self) -> u32 {
        self.sectors
    }

    /// A sector as it is on the disc. For plain images, sync pattern and header
    /// are made up, and the data is in mode 2, form 1.
    pub fn raw(&mut self, lba: u32) -> Option<[u8; RAW]> {
        if lba >= self.sectors {
            return None;
        }
        let mut s = [0; RAW];
        if self.raw {
            self.image.seek(SeekFrom::Start(lba as u64 * RAW as u64)).ok()?;
            self.image.read_exact(&mut s).ok()?;
        } else {
            s[..12].copy_from_slice(&SYNC);
            let time = lba + 150;
            let bcd = |v: u32| (v / 10 * 16 + v % 10) as u8;
            s[12..16].copy_from_slice(&[bcd(time / 4500), bcd(time / 75 % 60), bcd(time % 75), 2]);
            s[18] = 8;
            s[22] = 8;
            self.image.seek(SeekFrom::Start(lba as u64 * DATA as u64)).ok()?;
            self.image.read_exact(&mut s[24..24 + DATA]).ok()?;
        }
        Some(s)
    }

    /// The 2048 data bytes of a sector.
    pub fn data(&mut self, lba: u32) -> Option<[u8; DATA]> {
        let s = self.raw(lba)?;
        let from = if s[15] == 1 { 16 } else { 24 };
        Some(s[from..from + DATA].try_into().expect("in range"))
    }

    /// The system identifier of the volume descriptor.
    pub fn system(&mut self) -> Option<String> {
        let d = self.data(16)?;
        (&d[1..6] == b"CD001").then(|| String::from_utf8_lossy(&d[8..40]).trim_end().to_string())
    }

    /// First sector and size of a file, by a path such as `\DIR\NAME.EXT;1`.
    /// Case, the device name and the version do not matter.
    pub fn find(&mut self, path: &str) -> Option<(u32, u32)> {
        let path = path.rsplit(':').next().unwrap_or(path);
        let d = self.data(16)?;
        let le = |b: &[u8]| u32::from_le_bytes(b[..4].try_into().expect("four bytes"));
        let (mut lba, mut size) = (le(&d[158..]), le(&d[166..]));
        let base = |n: &str| n.split(';').next().unwrap_or(n).trim_end_matches('.').to_ascii_uppercase();
        for part in path.split(['\\', '/']).filter(|p| !p.is_empty()) {
            let want = base(part);
            let mut found = None;
            'directory: for n in 0..size.div_ceil(DATA as u32).min(64) {
                let d = self.data(lba + n)?;
                let mut at = 0;
                while at + 34 <= DATA && d[at] != 0 {
                    let len = d[at] as usize;
                    let name_len = d[at + 32] as usize;
                    let name = d.get(at + 33..at + 33 + name_len)?;
                    if base(&String::from_utf8_lossy(name)) == want {
                        found = Some((le(&d[at + 2..]), le(&d[at + 10..])));
                        break 'directory;
                    }
                    at += len;
                }
            }
            (lba, size) = found?;
        }
        Some((lba, size))
    }

    /// Name, size and whether it is a directory of each entry of a directory.
    pub fn list(&mut self, path: &str) -> Option<Vec<(String, u32, bool)>> {
        let le = |b: &[u8]| u32::from_le_bytes(b[..4].try_into().expect("four bytes"));
        let root = self.data(16)?;
        let named = path.rsplit(':').next().unwrap_or(path).trim_matches(['\\', '/']);
        let (lba, size) = if named.is_empty() { (le(&root[158..]), le(&root[166..])) } else { self.find(path)? };
        let mut entries = vec![];
        for n in 0..size.div_ceil(DATA as u32).min(64) {
            let d = self.data(lba + n)?;
            let mut at = 0;
            while at + 34 <= DATA && d[at] != 0 {
                let name = d.get(at + 33..at + 33 + d[at + 32] as usize)?;
                // A directory starts with a record of itself; a file does not.
                if n == 0 && at == 0 && name != [0] {
                    return None;
                }
                // The first two records are the directory and its parent.
                if name != [0] && name != [1] {
                    let name = String::from_utf8_lossy(name);
                    let name = name.split(';').next().unwrap_or_default().to_string();
                    entries.push((name, le(&d[at + 10..]), d[at + 25] & 2 != 0));
                }
                at += d[at] as usize;
            }
        }
        Some(entries)
    }

    /// Contents of a file.
    pub fn read(&mut self, path: &str) -> Option<Vec<u8>> {
        let (lba, size) = self.find(path)?;
        if size > 16 << 20 {
            return None;
        }
        self.contents(lba, size)
    }

    /// Contents of the file at a sector, however large it is.
    pub fn contents(&mut self, lba: u32, size: u32) -> Option<Vec<u8>> {
        let size = size as usize;
        // No CD holds more.
        if size > 700 << 20 {
            return None;
        }
        let mut out = Vec::with_capacity(size + DATA);
        for n in 0..size.div_ceil(DATA) as u32 {
            out.extend(self.data(lba + n)?);
        }
        out.truncate(size);
        Some(out)
    }

    /// The program the console starts, as named by `SYSTEM.CNF`.
    pub fn boot_path(&mut self) -> String {
        let cnf = self.read("SYSTEM.CNF").unwrap_or_default();
        let cnf = String::from_utf8_lossy(&cnf);
        let named = cnf.lines().find_map(|l| {
            let (key, value) = l.split_once('=')?;
            (key.trim() == "BOOT").then(|| value.split_whitespace().next().unwrap_or("").to_string())
        });
        named.unwrap_or_else(|| "cdrom:\\PSX.EXE;1".into())
    }
}
