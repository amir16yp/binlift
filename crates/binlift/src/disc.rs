//! Bootable CD images: every binary on the disc, and on the floppy image it
//! boots from, becomes a folder of NASM source. A build script assembles them
//! into a copy of the image.

use crate::nasm::{self, Binary, Spellings};
use anyhow::{ensure, Context, Result};
use lift_analysis::Options;
use lift_formats::pe::{self, Pe};
use serde::Serialize;
use std::fs;
use std::path::Path;

const SECTOR: usize = 2048;
const BUILD_PS1: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/disc.ps1"));
const BUILD_CMD: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/build.cmd"));
const BUILD_SH: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/disc.sh"));

/// Whether this is a CD image.
pub fn detect(bytes: &[u8]) -> bool {
    bytes.get(16 * SECTOR + 1..16 * SECTOR + 6) == Some(b"CD001") && !lift_ps1::is_disc(bytes)
}

/// A file on the disc or the floppy, and where its bytes are in the image.
struct File {
    path: String,
    extents: Vec<(usize, usize)>,
    size: usize,
    /// Where the directory records the size, and whether also big-endian.
    size_field: Option<(usize, bool)>,
}

impl File {
    fn read(&self, image: &[u8]) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(self.size);
        for &(at, len) in &self.extents {
            out.extend(image.get(at..at + len).with_context(|| format!("{} is outside the image", self.path))?);
        }
        ensure!(out.len() >= self.size, "{} is truncated", self.path);
        out.truncate(self.size);
        Ok(out)
    }
}

fn u16le(b: &[u8], at: usize) -> usize {
    b.get(at..at + 2).map_or(0, |v| u16::from_le_bytes([v[0], v[1]]) as usize)
}

fn u32le(b: &[u8], at: usize) -> usize {
    b.get(at..at + 4).map_or(0, |v| u32::from_le_bytes(v.try_into().unwrap()) as usize)
}

/// The files of the ISO 9660 tree.
fn iso_files(image: &[u8]) -> Result<Vec<File>> {
    let root = 16 * SECTOR + 156;
    let mut directories = vec![(String::new(), u32le(image, root + 2) * SECTOR, u32le(image, root + 10))];
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    while let Some((prefix, start, length)) = directories.pop() {
        if !seen.insert(start) {
            continue;
        }
        let mut at = start;
        while at < start + length {
            let record = *image.get(at).context("a directory is outside the image")? as usize;
            if record == 0 {
                // Records do not cross sectors.
                at = (at / SECTOR + 1) * SECTOR;
                continue;
            }
            let name_length = image[at + 32] as usize;
            let name = image.get(at + 33..at + 33 + name_length).context("truncated directory")?;
            // The directory itself and its parent.
            if !matches!(name, [0] | [1]) {
                let name = String::from_utf8_lossy(name);
                let name = name.split(';').next().unwrap_or_default().trim_end_matches('.');
                // Names come from the image and become paths.
                let name: String = name.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
                if !name.is_empty() && name != ".." {
                    let path = format!("{prefix}{name}");
                    let from = u32le(image, at + 2) * SECTOR;
                    let size = u32le(image, at + 10);
                    if image[at + 25] & 2 != 0 {
                        directories.push((format!("{path}/"), from, size));
                    } else {
                        let extents = vec![(from, size.next_multiple_of(SECTOR))];
                        out.push(File { path, extents, size, size_field: Some((at + 10, true)) });
                    }
                }
            }
            at += record;
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

/// The floppy or disk the BIOS boots from, as `(offset, length)`.
fn boot_image(image: &[u8]) -> Option<(usize, usize)> {
    let record = 17 * SECTOR;
    if image.get(record + 7..record + 30)? != b"EL TORITO SPECIFICATION" {
        return None;
    }
    // The catalog's default entry follows its validation entry.
    let entry = u32le(image, record + 0x47) * SECTOR + 32;
    if *image.get(entry)? != 0x88 {
        return None;
    }
    let at = u32le(image, entry + 8) * SECTOR;
    let length = match image[entry + 1] & 15 {
        1 => 1200 * 1024,
        2 => 1440 * 1024,
        3 => 2880 * 1024,
        // No emulation: the sectors the BIOS loads are all there is.
        0 => u16le(image, entry + 6) * 512,
        _ => return None,
    };
    (at + length <= image.len() && length >= 512).then_some((at, length))
}

/// The root directory of a FAT12 floppy at `base`.
fn floppy_files(image: &[u8], base: usize, length: usize) -> Vec<File> {
    let b = &image[base..base + length];
    let sector = u16le(b, 11);
    let cluster = b[13] as usize * sector;
    let (reserved, fats, entries, per_fat) = (u16le(b, 14), b[16] as usize, u16le(b, 17), u16le(b, 22));
    if sector != 512 || cluster == 0 || per_fat == 0 {
        return vec![];
    }
    let fat = reserved * sector;
    let root = fat + fats * per_fat * sector;
    let data = root + (entries * 32).next_multiple_of(sector);
    let next = |c: usize| {
        let v = u16le(b, fat + c * 3 / 2);
        if c % 2 == 0 {
            v & 0xfff
        } else {
            v >> 4
        }
    };
    let mut out = Vec::new();
    for i in 0..entries {
        let at = root + 32 * i;
        let Some(e) = b.get(at..at + 32) else { break };
        if e[0] == 0 {
            break;
        }
        // Deleted, a volume label, a directory or part of a long name.
        if e[0] == 0xe5 || e[11] & 0x18 != 0 {
            continue;
        }
        let text = |r: std::ops::Range<usize>| {
            let t = String::from_utf8_lossy(&e[r]).trim_end().to_string();
            t.chars().map(|c| if "\\/:*?\"<>|.".contains(c) { '_' } else { c }).collect::<String>()
        };
        let (stem, ext) = (text(0..8), text(8..11));
        let path = if ext.is_empty() { stem } else { format!("{stem}.{ext}") };
        let mut extents = Vec::new();
        let mut c = u16le(e, 26);
        while (2..0xff0).contains(&c) && extents.len() < 4096 {
            let from = data + (c - 2) * cluster;
            if from + cluster > length {
                break;
            }
            extents.push((base + from, cluster));
            c = next(c);
        }
        out.push(File { path, extents, size: u32le(e, 28), size_field: Some((base + at + 28, false)) });
    }
    out
}

/// Where a file's code is and where it starts; `None` for files that are not
/// programs. A program of a kind that cannot be followed gets no entry points.
fn program<'a>(path: &str, b: &'a [u8]) -> Option<(&'static str, Binary<'a>)> {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_uppercase();
    let extension = name.rsplit_once('.').map_or("", |e| e.1);
    let listed = ["COM", "EXE", "SYS", "BIN", "DLL", "DRV", "VXD", "OVL", "386", "CPL", "SCR", "OCX"];
    let flat = |kind, org: u64, entries: Vec<u64>| {
        Some((kind, Binary { bytes: b, bits: 16, mapped: vec![(0, org, b.len())], entries }))
    };
    if b.starts_with(b"MZ") && b.len() >= 0x40 {
        if let Some(p) = Pe::parse(b) {
            let mapped = p.sections.iter().map(|s| {
                let held = s.raw_size.min(s.virtual_size.max(1)) as usize;
                (s.raw_offset as usize, p.image_base + s.rva as u64, held)
            });
            let mut entries = vec![p.image_base + p.entry as u64];
            entries.extend(p.exports(b).iter().filter(|e| p.is_code(e.0)).map(|e| p.image_base + e.0 as u64));
            if p.machine != pe::MACHINE_I386 {
                entries.clear();
            }
            return Some(("PE program", Binary { bytes: b, bits: 32, mapped: mapped.collect(), entries }));
        }
        let new = u32le(b, 0x3c);
        let kind = match b.get(new..new + 2) {
            Some(b"NE") => Some("16-bit Windows program"),
            Some(b"LE") | Some(b"LX") => Some("Windows driver"),
            _ => None,
        };
        let header = u16le(b, 8) * 16;
        let entry = (u16le(b, 0x16) * 16 + u16le(b, 0x14)) as u64 & 0xfffff;
        let mapped = vec![(header.min(b.len()), 0, b.len().saturating_sub(header))];
        let entries = vec![entry];
        return Some((kind.unwrap_or("DOS program"), Binary { bytes: b, bits: 16, mapped, entries }));
    }
    if !listed.contains(&extension) {
        return None;
    }
    match (name.as_str(), extension) {
        // The DOS kernel files are flat images entered at their start.
        ("IO.SYS" | "MSDOS.SYS", _) => flat("DOS system file", 0, vec![0]),
        // A device driver: its header names two routines.
        (_, "SYS") if b.len() > 18 && b.starts_with(&[0xff; 4]) => {
            flat("DOS device driver", 0, vec![u16le(b, 6) as u64, u16le(b, 8) as u64])
        }
        (_, "COM") => flat("DOS program", 0x100, vec![0x100]),
        _ => flat("data or unknown program", 0, vec![]),
    }
}

#[derive(Serialize)]
struct Item {
    /// Source to assemble, or the file to copy, relative to the output folder.
    source: String,
    assemble: bool,
    extents: Vec<(usize, usize)>,
    size: usize,
    size_field: Option<usize>,
    big_endian_too: bool,
}

/// What was found on a disc.
pub struct Report {
    pub kind: &'static str,
    pub binaries: usize,
    pub with_code: usize,
    pub other_files: usize,
    pub cabinets: usize,
    /// Binaries that also have LLVM IR.
    pub llvm: usize,
}

/// Write the sources and build script of the disc image `bytes` into `dir`.
/// `name` is what the script calls the image it builds.
pub fn lift(bytes: &[u8], dir: &Path, name: &str, mut progress: impl FnMut(&str)) -> Result<Report> {
    ensure!(detect(bytes), "not a CD image");
    let boot = boot_image(bytes).context("the disc is not bootable")?;
    // Start clean, but only ever remove what an earlier run created here.
    if dir.join("disc.json").exists() {
        for d in ["src", "files"].map(|d| dir.join(d)) {
            if d.exists() {
                fs::remove_dir_all(d)?;
            }
        }
    }
    let work = dir.join("work");
    fs::create_dir_all(&work).with_context(|| format!("cannot create {}", work.display()))?;
    fs::write(dir.join("original.iso"), bytes)?;

    let cd = iso_files(bytes)?;
    let floppy = floppy_files(bytes, boot.0, boot.1);
    let sector = File { path: "BOOTSECT".into(), extents: vec![(boot.0, 512)], size: 512, size_field: None };
    let mut report = Report { kind: "bootable disc", binaries: 0, with_code: 0, other_files: 0, cabinets: 0, llvm: 0 };
    let mut spellings = Spellings::default();
    let mut items = Vec::new();
    let mut listing = String::new();
    let all = std::iter::once(("boot", &sector))
        .chain(floppy.iter().map(|f| ("floppy", f)))
        .chain(cd.iter().map(|f| ("cd", f)));
    for (area, file) in all {
        let content = file.read(bytes)?;
        if content.starts_with(b"MZ") && Pe::parse(&content).is_some() || content.len() > 0x40 && ne(&content) {
            report.kind = "bootable Windows disc";
        }
        if file.path.to_ascii_uppercase().ends_with(".CAB") {
            report.cabinets += 1;
        }
        let found = if area == "boot" {
            let code = Binary { bytes: &content, bits: 16, mapped: vec![(0, 0x7c00, 512)], entries: vec![0x7c00] };
            Some(("boot sector", code))
        } else {
            program(&file.path, &content)
        };
        // The boot sector is also the first of the floppy, which no file covers.
        let (source, assemble) = match &found {
            Some((kind, binary)) => {
                let folder = format!("src/{area}/{}", file.path);
                fs::create_dir_all(dir.join(&folder))?;
                let source = format!("{folder}/main.asm");
                progress(&source);
                let heading = format!("{area}/{}: {kind}", file.path);
                let s = nasm::write(binary, &heading, &dir.join(&source), &work, &mut spellings)?;
                report.binaries += 1;
                report.with_code += (s.instructions > 0) as usize;
                listing += &format!(
                    "{source}: {kind}, {} instructions, {} of {} bytes",
                    s.instructions,
                    s.code_bytes,
                    content.len()
                );
                // 32 and 64-bit programs also go through LLVM. The image keeps
                // using the assembly until their output can run on its system.
                if *kind == "PE program" {
                    match llvm(&content, &dir.join(&folder), &file.path) {
                        Ok(()) => {
                            report.llvm += 1;
                            listing += "; LLVM IR in llvm/";
                        }
                        Err(e) => listing += &format!("; no LLVM IR: {e:#}"),
                    }
                }
                listing.push('\n');
                (source, true)
            }
            None => {
                let source = format!("files/{area}/{}", file.path);
                let to = dir.join(&source);
                fs::create_dir_all(to.parent().context("a file without a folder")?)?;
                fs::write(to, &content)?;
                report.other_files += 1;
                (source, false)
            }
        };
        items.push(Item {
            source,
            assemble,
            extents: file.extents.clone(),
            size: file.size,
            size_field: file.size_field.map(|f| f.0),
            big_endian_too: file.size_field.is_some_and(|f| f.1),
        });
    }
    fs::remove_dir_all(&work)?;
    fs::write(dir.join("disc.json"), serde_json::to_string(&items)?)?;
    fs::write(dir.join("binaries.txt"), listing)?;
    fs::write(dir.join("build.ps1"), BUILD_PS1.replace("@NAME@", name))?;
    fs::write(dir.join("build.cmd"), BUILD_CMD)?;
    crate::build::write_shell(&dir.join("build.sh"), &BUILD_SH.replace("@NAME@", name))?;
    Ok(report)
}

/// Lift a 32 or 64-bit program into `folder/llvm`, with build scripts if it
/// is an executable.
fn llvm(bytes: &[u8], folder: &Path, path: &str) -> Result<()> {
    let mut l = crate::lift(bytes, &Options::default(), &[])?;
    let name = path.rsplit('/').next().unwrap_or(path);
    l.image.title = name.rsplit_once('.').map_or(name, |n| n.0).to_string();
    let to = folder.join("llvm");
    crate::output::write(&l, &to, None)?;
    // DLLs cannot be rebuilt yet; their code is still there to read.
    let program = crate::output::program_name(&l.image.title);
    let _ = crate::rebuild::install(&to, &l, bytes, &program, None);
    Ok(())
}

/// A 16-bit Windows program.
fn ne(b: &[u8]) -> bool {
    let at = u32le(b, 0x3c);
    b.starts_with(b"MZ") && b.get(at..at + 2) == Some(b"NE")
}
