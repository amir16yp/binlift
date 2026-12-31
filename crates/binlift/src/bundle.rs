//! Which files of a Windows program's folder go into its web build: those that
//! the program names, and those that are asked for by hand.

use crate::progress;
use anyhow::{ensure, Context, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Files from this size on go into the build in pieces, of which the page fetches
/// only those that the program reads. `worker.js` knows the size of a piece too.
const LARGE: u64 = 4 << 20;
const PIECE: u64 = 1 << 20;

/// What no program reads of its own folder.
const NEVER: [&str; 6] = ["exe", "dll", "url", "ico", "lnk", "dylib"];

/// Files below `folder`, by their path relative to it with `/`.
fn walk(folder: &Path, under: &str, out: &mut BTreeMap<String, PathBuf>) -> Result<()> {
    for entry in fs::read_dir(folder).with_context(|| format!("cannot read {}", folder.display()))? {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        let relative = format!("{under}{name}");
        if path.is_dir() {
            walk(&path, &format!("{relative}/"), out)?;
        } else {
            out.insert(relative, path);
        }
    }
    Ok(())
}

/// The strings of a program, narrow and wide, in small letters with `/`.
fn strings(bytes: &[u8]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut take = |text: &mut String| {
        if text.len() >= 3 && text.len() < 260 {
            out.insert(text.to_ascii_lowercase().replace('\\', "/"));
        }
        text.clear();
    };
    let printable = |b: u8| (0x20..0x7f).contains(&b);
    let mut text = String::new();
    for &b in bytes {
        if printable(b) {
            text.push(b as char);
        } else {
            take(&mut text);
        }
    }
    take(&mut text);
    for start in 0..2 {
        for pair in bytes[start.min(bytes.len())..].chunks_exact(2) {
            if pair[1] == 0 && printable(pair[0]) {
                text.push(pair[0] as char);
            } else {
                take(&mut text);
            }
        }
        take(&mut text);
    }
    out
}

/// `*` and `?`, over the whole of `name`.
fn matches(pattern: &[u8], name: &[u8]) -> bool {
    match pattern.first() {
        None => name.is_empty(),
        Some(b'*') => (0..=name.len()).any(|i| matches(&pattern[1..], &name[i..])),
        Some(&c) => name.first().is_some_and(|&n| c == b'?' || c == n) && matches(&pattern[1..], &name[1..]),
    }
}

/// A string such as `data_%02d.rar` as a pattern, if enough of it is fixed.
fn pattern(text: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        // Flags and widths, up to the letter.
        chars.by_ref().find(|c| c.is_ascii_alphabetic())?;
        out.push('*');
    }
    let fixed = out.chars().filter(|c| c.is_ascii_alphanumeric()).count();
    (out.contains('*') && out.contains('.') && fixed >= 3).then_some(out)
}

/// Why the program's strings speak for a file, if they do.
fn named<'a>(relative: &str, strings: &'a BTreeSet<String>, patterns: &[(&'a str, String)]) -> Option<&'a str> {
    let relative = relative.to_ascii_lowercase();
    let name = relative.rsplit('/').next().unwrap_or(&relative);
    let extension = name.rsplit_once('.').map(|(_, e)| format!(".{e}"));
    // By name or path, as a whole or at the end of a longer path.
    let whole = strings.iter().find(|s| {
        let s = s.trim_start_matches("./");
        s == name || s == relative || s.ends_with(&format!("/{name}"))
    });
    // By a pattern, or by the extension alone, which programs put to names.
    whole
        .or_else(|| extension.and_then(|e| strings.get(&e)))
        .map(String::as_str)
        .or_else(|| {
            patterns
                .iter()
                .find(|(_, p)| matches(p.as_bytes(), relative.as_bytes()) || matches(p.as_bytes(), name.as_bytes()))
                .map(|p| p.0)
        })
        // A folder that is named with what follows it.
        .or_else(|| {
            let (folder, _) = relative.split_once('/')?;
            strings.get(&format!("{folder}/")).map(String::as_str)
        })
}

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// The program's icon as an `.ico` file: its first group of icons, with the
/// pictures that the group names, from the resources of the program.
fn icon(exe: &[u8]) -> Option<Vec<u8>> {
    let pe = u32_at(exe, 0x3c)?;
    let optional = pe + 24;
    let directories = optional + if u16_at(exe, optional)? == 0x20b { 112 } else { 96 };
    let resources = u32_at(exe, directories + 16)?;
    let sections = optional + u16_at(exe, pe + 20)?;
    // Where in the file an address of the loaded program is.
    let at = |rva: usize| {
        (0..u16_at(exe, pe + 6)?).find_map(|i| {
            let s = sections + 40 * i;
            let (start, size, raw) = (u32_at(exe, s + 12)?, u32_at(exe, s + 16)?, u32_at(exe, s + 20)?);
            (start..start + size).contains(&rva).then(|| rva - start + raw)
        })
    };
    let root = at(resources).filter(|_| resources != 0)?;
    // The entries of a directory: a number and where it leads.
    let entries = |directory: usize| -> Option<Vec<(usize, usize)>> {
        let count = u16_at(exe, directory + 12)? + u16_at(exe, directory + 14)?;
        (0..count).map(|i| Some((u32_at(exe, directory + 16 + 8 * i)?, u32_at(exe, directory + 20 + 8 * i)?))).collect()
    };
    // Below a type and a name there are languages; any one will do.
    let data = |mut to: usize| -> Option<&[u8]> {
        for _ in 0..2 {
            if to & 0x8000_0000 == 0 {
                break;
            }
            to = entries(root + (to & 0x7fff_ffff))?.first()?.1;
        }
        let (start, size) = (at(u32_at(exe, root + to)?)?, u32_at(exe, root + to + 4)?);
        exe.get(start..start + size)
    };
    let of_type = |wanted: usize| -> Option<Vec<(usize, usize)>> {
        let to = entries(root)?.into_iter().find(|e| e.0 == wanted)?.1;
        entries(root + (to & 0x7fff_ffff))
    };
    let group = data(of_type(14)?.first()?.1)?;
    let pictures = of_type(3)?;
    let found: Vec<(&[u8], &[u8])> = (0..u16_at(group, 4)?)
        .filter_map(|i| {
            let entry = group.get(6 + 14 * i..20 + 14 * i)?;
            let id = u16_at(entry, 12)?;
            Some((&entry[..8], data(pictures.iter().find(|p| p.0 == id)?.1)?))
        })
        .collect();
    if found.is_empty() {
        return None;
    }
    let mut out = vec![0, 0, 1, 0];
    out.extend((found.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * found.len();
    for (head, picture) in &found {
        out.extend_from_slice(head);
        out.extend((picture.len() as u32).to_le_bytes());
        out.extend((offset as u32).to_le_bytes());
        offset += picture.len();
    }
    found.iter().for_each(|f| out.extend_from_slice(f.1));
    Some(out)
}

/// Copy a file into the folder `to`, as pieces that are named by their number.
fn cut(from: &Path, to: &Path) -> Result<u64> {
    fs::create_dir_all(to)?;
    let mut file = fs::File::open(from)?;
    let (mut size, mut n) = (0, 0);
    loop {
        let mut piece = Vec::new();
        file.by_ref().take(PIECE).read_to_end(&mut piece)?;
        if piece.is_empty() {
            return Ok(size);
        }
        fs::write(to.join(format!("{n:05}")), &piece)?;
        (size, n) = (size + piece.len() as u64, n + 1);
    }
}

/// The header of an ASF file, which holds Windows Media audio.
const ASF: [u8; 16] = [0x30, 0x26, 0xb2, 0x75, 0x8e, 0x66, 0xcf, 0x11, 0xa6, 0xd9, 0, 0xaa, 0, 0x62, 0xce, 0x6c];
const ASF_PROPERTIES: [u8; 16] =
    [0xa1, 0xdc, 0xab, 0x8c, 0x47, 0xa9, 0xcf, 0x11, 0x8e, 0xe4, 0, 0xc0, 0x0c, 0x20, 0x53, 0x65];
const ASF_VIDEO: [u8; 16] =
    [0xc0, 0xef, 0x19, 0xbc, 0x4d, 0x5b, 0xcf, 0x11, 0xa8, 0xfd, 0, 0x80, 0x5f, 0x5c, 0x44, 0x2b];

/// The ASF audio files that are somewhere in `bytes`: whole files, or
/// resources of a program or a library.
fn asf(bytes: &[u8]) -> Vec<&[u8]> {
    let find = |within: &[u8], what: &[u8; 16]| within.windows(16).position(|w| w == what);
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(start) = find(&bytes[at..], &ASF).map(|n| at + n) {
        at = start + 16;
        let number = |o: usize| Some(u64::from_le_bytes(bytes.get(o..o + 8)?.try_into().ok()?) as usize);
        let Some(header) = number(start + 16).and_then(|n| bytes.get(start..start.checked_add(n)?)) else {
            continue;
        };
        let length = find(header, &ASF_PROPERTIES).and_then(|p| number(start + p + 40));
        let Some(whole) = length.and_then(|n| bytes.get(start..start.checked_add(n)?)) else { continue };
        if whole.len() >= header.len() && find(header, &ASF_VIDEO).is_none() {
            found.push(whole);
            at = start + whole.len();
        }
    }
    found
}

/// The name of a sound by what is in it, as the runtime finds it: FNV-1a.
fn media_name(data: &[u8]) -> String {
    let hash = data.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3));
    format!("binlift/wma/{hash:016x}.wav")
}

/// No browser decodes Windows Media, so every such sound is converted with
/// `ffmpeg` and bundled, for the runtime to give the program in its place.
/// Returns how many bytes were added.
fn windows_media(sources: &[Vec<u8>], files: &Path, list: &mut Vec<serde_json::Value>) -> Result<u64> {
    let sounds: BTreeMap<String, &[u8]> =
        sources.iter().flat_map(|s| asf(s)).map(|data| (media_name(data), data)).collect();
    if sounds.is_empty() {
        return Ok(0);
    }
    progress::step(format_args!("converting {} Windows Media sounds", sounds.len()));
    fs::create_dir_all(files.join("binlift/wma"))?;
    let mut size = 0;
    for (name, data) in &sounds {
        let to = files.join(name);
        let source = to.with_extension("wma");
        fs::write(&source, data)?;
        let status = Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y", "-f", "asf", "-i"])
            .arg(&source)
            .args(["-vn", "-c:a", "adpcm_ima_wav"])
            .arg(&to)
            .status();
        fs::remove_file(&source)?;
        match status {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                progress::step(format_args!("warning: ffmpeg is not installed, so these sounds will be silent"));
                return Ok(size);
            }
            Err(e) => return Err(e).context("cannot run ffmpeg"),
            Ok(status) if !status.success() => {
                progress::step(format_args!("warning: a sound could not be converted and will be silent"));
                let _ = fs::remove_file(&to);
            }
            _ => {
                size += fs::metadata(&to)?.len();
                list.push(serde_json::json!([name, name]));
            }
        }
    }
    Ok(size)
}

/// Put the files of the program at `file`, whose contents are `bytes`, into
/// `dir/files`, and their list into `dir/files.json`. `include` names more, as
/// files, folders or patterns, relative to the program's folder or not.
pub fn collect(file: &Path, bytes: &[u8], include: &[String], dir: &Path) -> Result<()> {
    let folder = file.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut all = BTreeMap::new();
    walk(folder, "", &mut all)?;
    let strings = strings(bytes);
    let patterns: Vec<(&str, String)> = strings.iter().filter_map(|s| Some((s.as_str(), pattern(s)?))).collect();
    let mut chosen: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut report = String::new();
    for (relative, path) in &all {
        let extension = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        // What a build of this program left there is not the program's.
        if NEVER.contains(&extension.as_str()) || relative.contains(".lifted/") {
            continue;
        }
        if let Some(why) = named(relative, &strings, &patterns) {
            chosen.insert(relative.clone(), path.clone());
            report += &format!("{relative}\tthe program has {why:?}\n");
        } else if relative.contains('/') && matches!(extension.as_str(), "asi" | "m3d" | "flt") {
            // Plugins are lifted with the program, which searches for them.
            chosen.insert(relative.clone(), path.clone());
            report += &format!("{relative}\ta plugin\n");
        }
    }
    for wanted in include {
        let before = chosen.len();
        let given = Path::new(wanted);
        let here =
            if given.exists() && given.strip_prefix(folder).is_err() && given.is_absolute() { None } else { Some(()) };
        if here.is_none() {
            // From elsewhere: it goes to the program's folder.
            let name = given.file_name().context("--include needs a name")?.to_string_lossy().into_owned();
            if given.is_dir() {
                let mut inside = BTreeMap::new();
                walk(given, &format!("{name}/"), &mut inside)?;
                chosen.extend(inside);
            } else {
                chosen.insert(name.clone(), given.to_path_buf());
            }
            report += &format!("{name}\t--include {wanted}\n");
            continue;
        }
        let relative = given.strip_prefix(folder).unwrap_or(given).to_string_lossy().replace('\\', "/");
        let relative = relative.trim_start_matches("./").trim_end_matches('/').to_ascii_lowercase();
        let mut found = false;
        for (name, path) in &all {
            let lower = name.to_ascii_lowercase();
            if matches(relative.as_bytes(), lower.as_bytes()) || lower.starts_with(&format!("{relative}/")) {
                found = true;
                if chosen.insert(name.clone(), path.clone()).is_none() {
                    report += &format!("{name}\t--include {wanted}\n");
                }
            }
        }
        ensure!(found || chosen.len() > before, "--include {wanted}: there is no such file in {}", folder.display());
    }
    let files = dir.join("files");
    let _ = fs::remove_dir_all(&files);
    fs::create_dir_all(&files)?;
    let (mut size, mut list) = (0, Vec::new());
    for (relative, path) in &chosen {
        let to = files.join(relative);
        fs::create_dir_all(to.parent().context("a file has a folder")?)?;
        let large = fs::metadata(path)?.len() >= LARGE;
        let copied = if large { cut(path, &to) } else { fs::copy(path, &to).map_err(Into::into) };
        let length = copied.with_context(|| format!("cannot copy {}", path.display()))?;
        size += length;
        let mut entry = vec![relative.to_ascii_lowercase().into(), relative.clone().into()];
        if large {
            entry.push(length.into());
        }
        list.push(serde_json::Value::Array(entry));
    }
    let libraries = all.iter().filter(|(n, _)| n.to_ascii_lowercase().ends_with(".dll"));
    let mut sources = vec![bytes.to_vec()];
    for path in chosen.values().chain(libraries.map(|(_, path)| path)).collect::<BTreeSet<_>>() {
        sources.push(fs::read(path)?);
    }
    size += windows_media(&sources, &files, &mut list)?;
    fs::write(dir.join("files.json"), serde_json::to_string_pretty(&list)?)?;
    // What stays behind, so that the page can say when one of these is missed.
    let left: Vec<String> = all.keys().filter(|n| !chosen.contains_key(*n)).map(|n| n.to_ascii_lowercase()).collect();
    fs::write(dir.join("left.json"), serde_json::to_string(&left)?)?;
    fs::write(dir.join("files.txt"), report)?;
    // The page's icon: the program's own, or else one that lies beside it.
    let stem = file.file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let beside = || {
        let icons = || all.iter().filter(|(n, _)| n.to_ascii_lowercase().ends_with(".ico"));
        let own = icons().find(|(n, _)| n.to_ascii_lowercase() == format!("{stem}.ico"));
        fs::read(own.or_else(|| icons().next())?.1).ok()
    };
    let _ = fs::remove_file(dir.join("favicon.ico"));
    if let Some(icon) = icon(bytes).or_else(beside) {
        fs::write(dir.join("favicon.ico"), icon)?;
    }
    progress::step(format_args!(
        "bundling {} files of {} bytes; see files.txt, and --include for more",
        list.len(),
        size
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        let strings = strings(b"data_%02d.pak\0Data\\Cursor.scene\0.rar\0levels/\0c\0o\0n\0f\0.\0i\0n\0i\0\0\0");
        let patterns: Vec<_> = strings.iter().filter_map(|s| Some((s.as_str(), pattern(s)?))).collect();
        for file in ["data_01.pak", "data/cursor.scene", "x.rar", "levels/1.bin", "conf.ini"] {
            assert!(named(file, &strings, &patterns).is_some(), "{file}");
        }
        assert!(named("readme.txt", &strings, &patterns).is_none());
        assert!(pattern("%s\\%s").is_none());
    }

    #[test]
    fn large_files_are_cut() {
        let dir = std::env::temp_dir().join(format!("binlift-cut-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let whole: Vec<u8> = (0..2 * PIECE + 5).map(|i| (i % 251) as u8).collect();
        fs::write(dir.join("whole"), &whole).unwrap();
        assert_eq!(cut(&dir.join("whole"), &dir.join("pieces")).unwrap(), whole.len() as u64);
        let pieces = (0..3).flat_map(|n| fs::read(dir.join(format!("pieces/{n:05}"))).unwrap());
        assert!(pieces.eq(whole));
        fs::remove_dir_all(dir).unwrap();
    }
}
