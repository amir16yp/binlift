//! CD images: a `.cue` sheet and the files it names.

use std::cell::RefCell;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Data bytes in a sector.
pub const SECTOR: usize = 2048;
/// Bytes in a sector of sound, and in a raw one.
pub const RAW: usize = 2352;
/// Sectors per second.
pub const RATE: u32 = 75;
/// Every data track says this in its second sector.
const SIGNATURE: &[u8] = b"PC Engine CD-ROM SYSTEM";

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Track {
    pub number: u8,
    pub audio: bool,
    /// First sector, not counting a gap before it.
    pub start: u32,
    /// Where the gap begins.
    pub gap: u32,
    pub end: u32,
    file: usize,
    /// The first sector that the file has, and where.
    stored: u32,
    offset: u64,
    size: u32,
}

pub struct Disc {
    pub tracks: Vec<Track>,
    files: Vec<RefCell<File>>,
}

fn time(s: &str) -> Option<u32> {
    let mut parts = s.split(':').map(|p| p.parse::<u32>().ok());
    let (m, s, f) = (parts.next()??, parts.next()??, parts.next()??);
    Some((m * 60 + s) * RATE + f)
}

/// Offset and size of the samples in a WAVE file.
fn wave(f: &mut File) -> Option<(u64, u64)> {
    let mut head = [0; 12];
    f.seek(SeekFrom::Start(0)).ok()?;
    f.read_exact(&mut head).ok()?;
    if &head[..4] != b"RIFF" || &head[8..] != b"WAVE" {
        return None;
    }
    let mut at = 12;
    loop {
        let mut chunk = [0; 8];
        f.seek(SeekFrom::Start(at)).ok()?;
        f.read_exact(&mut chunk).ok()?;
        let size = u32::from_le_bytes(chunk[4..].try_into().unwrap()) as u64;
        if &chunk[..4] == b"fmt " {
            let mut format = [0; 16];
            f.read_exact(&mut format).ok()?;
            // Two channels of 16 bits at 44.1 kHz, as on the disc.
            if format[..8] != [1, 0, 2, 0, 0x44, 0xac, 0, 0] || format[14] != 16 {
                return None;
            }
        }
        if &chunk[..4] == b"data" {
            return Some((at + 8, size));
        }
        at += 8 + size + (size & 1);
    }
}

/// A track while its sheet is read.
struct Draft {
    number: u8,
    audio: bool,
    size: u32,
    /// Silence that is not in the file.
    pregap: u32,
    /// Times within the file.
    index: [Option<u32>; 2],
    file: usize,
}

impl Disc {
    pub fn open(cue: &Path) -> Result<Disc, String> {
        let error = |what: String| format!("{}: {what}", cue.display());
        let sheet = std::fs::read(cue).map_err(|e| error(e.to_string()))?;
        let sheet = String::from_utf8_lossy(&sheet).into_owned();
        let mut files: Vec<(PathBuf, File, u64, u64)> = vec![];
        let mut drafts: Vec<Draft> = vec![];
        for line in sheet.lines().map(|l| l.trim_start_matches('\u{feff}').trim()) {
            let words: Vec<&str> = line.split_whitespace().collect();
            let bad = || error(format!("cannot understand {line:?}"));
            match words.first().map(|w| w.to_ascii_uppercase()).as_deref() {
                Some("FILE") => {
                    let (name, kind) = match line.split('"').collect::<Vec<_>>()[..] {
                        [_, name, kind] => (name, kind.trim()),
                        _ if words.len() == 3 => (words[1], words[2]),
                        _ => return Err(bad()),
                    };
                    let path = cue.with_file_name(name);
                    let mut f = File::open(&path).map_err(|e| error(format!("cannot open {name}: {e}")))?;
                    let (offset, size) = match kind.to_ascii_uppercase().as_str() {
                        "BINARY" => (0, f.metadata().map_err(|e| error(e.to_string()))?.len()),
                        "WAVE" => wave(&mut f).ok_or(error(format!("{name} must have 16 bits, stereo, 44.1 kHz")))?,
                        _ => return Err(error(format!("{kind} files are not supported; convert them to WAVE"))),
                    };
                    files.push((path, f, offset, size));
                }
                Some("TRACK") => {
                    let number = words.get(1).and_then(|n| n.parse().ok()).ok_or_else(bad)?;
                    let kind = words.get(2).ok_or_else(bad)?.to_ascii_uppercase();
                    let size = match kind.as_str() {
                        "AUDIO" | "MODE1/2352" => RAW,
                        "MODE1/2048" => SECTOR,
                        _ => return Err(error(format!("tracks of type {kind} are not supported"))),
                    };
                    let file = files.len().checked_sub(1).ok_or_else(bad)?;
                    let audio = kind == "AUDIO";
                    drafts.push(Draft { number, audio, size: size as u32, pregap: 0, index: [None; 2], file });
                }
                Some("PREGAP") => {
                    let t = words.get(1).and_then(|t| time(t)).ok_or_else(bad)?;
                    drafts.last_mut().ok_or_else(bad)?.pregap = t;
                }
                Some("INDEX") => {
                    let n: usize = words.get(1).and_then(|n| n.parse().ok()).ok_or_else(bad)?;
                    let t = words.get(2).and_then(|t| time(t)).ok_or_else(bad)?;
                    if let Some(index) = drafts.last_mut().ok_or_else(bad)?.index.get_mut(n) {
                        *index = Some(t);
                    }
                }
                _ => {}
            }
        }
        if drafts.is_empty() {
            return Err(error("no tracks".into()));
        }

        let mut tracks: Vec<Track> = vec![];
        // Where the disc and the file continue.
        let (mut at, mut offset) = (0, 0);
        for (n, d) in drafts.iter().enumerate() {
            let start = d.index[1].ok_or(error(format!("track {} has no INDEX 01", d.number)))?;
            let first = d.index[0].unwrap_or(start);
            let (_, _, begin, size) = files[d.file];
            if n == 0 || drafts[n - 1].file != d.file {
                offset = begin;
            }
            let next = drafts.get(n + 1).filter(|next| next.file == d.file);
            let count = match next.map(|next| next.index[0].or(next.index[1])) {
                Some(end) => end.unwrap_or(0).checked_sub(first),
                None => Some(((begin + size).saturating_sub(offset) / d.size as u64) as u32),
            };
            let count = count.ok_or(error(format!("track {} ends before it begins", d.number)))?;
            let stored = at + d.pregap;
            tracks.push(Track {
                number: d.number,
                audio: d.audio,
                start: stored + start.saturating_sub(first),
                gap: at,
                end: stored + count,
                file: d.file,
                offset,
                stored,
                size: d.size,
            });
            at = stored + count;
            offset += count as u64 * d.size as u64;
        }
        Ok(Disc { tracks, files: files.into_iter().map(|f| RefCell::new(f.1)).collect() })
    }

    /// Sectors on the disc.
    pub fn len(&self) -> u32 {
        self.tracks.last().map_or(0, |t| t.end)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The track a sector belongs to.
    pub fn track(&self, sector: u32) -> Option<&Track> {
        self.tracks.iter().find(|t| (t.gap..t.end).contains(&sector))
    }

    fn read(&self, t: &Track, sector: u32, skip: u64, out: &mut [u8]) -> Option<()> {
        let n = sector.checked_sub(t.stored)?;
        let mut f = self.files[t.file].borrow_mut();
        f.seek(SeekFrom::Start(t.offset + n as u64 * t.size as u64 + skip)).ok()?;
        f.read_exact(out).ok()
    }

    pub fn data(&self, sector: u32) -> Option<[u8; SECTOR]> {
        let t = self.track(sector).filter(|t| !t.audio)?;
        let mut out = [0; SECTOR];
        self.read(t, sector, if t.size as usize == RAW { 16 } else { 0 }, &mut out)?;
        Some(out)
    }

    /// The samples of a sector: left and right, two bytes each.
    pub fn sound(&self, sector: u32) -> Option<[u8; RAW]> {
        let t = self.track(sector).filter(|t| t.audio)?;
        let mut out = [0; RAW];
        self.read(t, sector, 0, &mut out)?;
        Some(out)
    }

    /// Whether the disc is for the PC Engine.
    pub fn is_pc_engine(&self) -> bool {
        let first = self.tracks.iter().find(|t| !t.audio);
        let second = first.and_then(|t| self.data(t.start + 1));
        second.is_some_and(|d| d.windows(SIGNATURE.len()).any(|w| w == SIGNATURE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheets() {
        let dir = std::env::temp_dir().join(format!("lift-pce-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Sound with a gap in the file, then data with one that is not, then
        // another file.
        let mut one = vec![];
        for n in 0..10u8 {
            one.extend([n; RAW]);
        }
        for n in 10..14u8 {
            one.extend([n; SECTOR]);
        }
        one[10 * RAW + SECTOR + 32..][..SIGNATURE.len()].copy_from_slice(SIGNATURE);
        std::fs::write(dir.join("one.bin"), &one).unwrap();
        let mut two = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x44\xac\0\0\x10\xb1\x02\0\x04\0\x10\0data".to_vec();
        two.extend((3 * RAW as u32).to_le_bytes());
        two.extend([77; 3 * RAW]);
        std::fs::write(dir.join("track 2.wav"), &two).unwrap();
        let sheet = "FILE \"one.bin\" BINARY\r\n  TRACK 01 AUDIO\r\n    INDEX 01 00:00:00\r\n  \
            TRACK 02 MODE1/2048\r\n    PREGAP 00:02:00\r\n    INDEX 01 00:00:10\r\n\
            FILE \"track 2.wav\" WAVE\r\n  TRACK 03 AUDIO\r\n    INDEX 00 00:00:00\r\n    INDEX 01 00:00:01\r\n";
        std::fs::write(dir.join("disc.cue"), sheet).unwrap();
        let d = Disc::open(&dir.join("disc.cue")).unwrap();
        let places: Vec<_> = d.tracks.iter().map(|t| (t.gap, t.start, t.end)).collect();
        assert_eq!(places, [(0, 0, 10), (10, 160, 164), (164, 165, 167)]);
        assert_eq!((d.sound(9).unwrap()[5], d.sound(166).unwrap()[RAW - 1]), (9, 77));
        assert_eq!((d.data(160).unwrap()[0], d.data(163).unwrap()[SECTOR - 1]), (10, 13));
        assert!(d.data(9).is_none() && d.data(100).is_none() && d.sound(167).is_none());
        assert!(d.is_pc_engine());
        drop(d);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(Disc::open(&dir.join("disc.cue")).is_err());
    }
}
