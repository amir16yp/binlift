//! The output directory.
//!
//! ```text
//! main.ll             entry point and function table
//! code/*.ll           lifted code
//! data.c              embeds the files in data/ at their guest addresses
//! manifest.json       what is where
//! data/*.bin          the original image in pieces; edit these to mod it
//! data/decoded/*.bin  decompressed resources, for inspection
//! data/strings.txt
//! imports.txt         for Windows programs: what each imported function became
//! runtime/            the runtime library of the platform
//! build.*             recompiles everything; needs only clang
//! ```

use crate::{build, progress, rebuild, registry, Lifted};
use anyhow::{Context, Result};
use lift_llvm::DataPiece;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::fs;
use std::ops::Range;
use std::path::Path;

#[derive(Serialize, Deserialize)]
pub struct Manifest {
    pub format: String,
    pub title: String,
    pub isa: String,
    /// Library with the matching runtime.
    pub runtime: Option<String>,
    pub transforms: Vec<String>,
    pub pieces: Vec<Piece>,
    pub assets: Vec<AssetInfo>,
}

#[derive(Serialize, Deserialize)]
pub struct Piece {
    pub addr: u64,
    pub size: usize,
    /// `code` pieces include literal pools and jump tables; they are kept
    /// because programs copy and checksum their own code.
    pub kind: String,
    pub file: String,
    /// It belongs with the piece before, which it follows in memory.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub joined: bool,
}

#[derive(Serialize, Deserialize)]
pub struct AssetInfo {
    pub kind: String,
    pub addr: u64,
    pub size: u64,
    pub referenced: bool,
    pub note: String,
    pub decoded: Option<String>,
}

/// Data regions smaller than this stay part of the surrounding code.
const MIN_PIECE: u64 = 256;

fn pieces(l: &Lifted) -> Vec<(Range<u64>, &'static str)> {
    let mut out = Vec::new();
    for s in &l.image.segments {
        let mut at = s.addr;
        let rest = if s.executable { "code" } else { "data" };
        let inside = |d: &&Range<u64>| s.range().contains(&d.start) && d.end - d.start >= MIN_PIECE;
        for d in l.data.iter().filter(inside) {
            if d.start > at {
                out.push((at..d.start, rest));
            }
            out.push((d.clone(), "data"));
            at = d.end;
        }
        if at < s.range().end {
            out.push((at..s.range().end, rest));
        }
    }
    out
}

/// Write what is at `r` to the data folder, in one file or in several.
fn write_piece(l: &Lifted, dir: &Path, r: &Range<u64>, kind: &str) -> Result<Vec<DataPiece>> {
    let bytes = l.image.bytes(r.start, (r.end - r.start) as usize).context("piece outside the image")?;
    let mut out: Vec<DataPiece> = Vec::new();
    let mut addr = r.start;
    for part in lift_llvm::embeddable(bytes) {
        let file = format!("data/{addr:08x}_{kind}.bin");
        fs::write(dir.join(&file), part)?;
        out.push(DataPiece { file, addr, len: part.len(), joined: !out.is_empty() });
        addr += part.len() as u64;
    }
    Ok(out)
}

/// `runtime` replaces the bundled runtime library.
pub fn write(l: &Lifted, dir: &Path, runtime: Option<&Path>) -> Result<Manifest> {
    progress::step(format_args!("writing data to {}", dir.display()));
    let data = dir.join("data");
    let code = dir.join("code");
    // Start clean, but only ever remove what an earlier run created here.
    if dir.join("manifest.json").exists() {
        for d in [&data, &code, &dir.join("libs")].into_iter().filter(|d| d.exists()) {
            fs::remove_dir_all(d)?;
        }
    }
    fs::create_dir_all(&code).with_context(|| format!("cannot create {}", code.display()))?;
    for (name, text) in &l.reports {
        fs::write(dir.join(format!("{name}.txt")), text)?;
    }
    fs::create_dir_all(data.join("decoded")).with_context(|| format!("cannot create {}", data.display()))?;

    let mut m = Manifest {
        format: l.image.format.into(),
        title: l.image.title.clone(),
        isa: l.image.isa.to_string(),
        runtime: registry::runtime_library(l.image.platform).map(String::from),
        transforms: l.applied.iter().map(|t| t.0.to_string()).collect(),
        pieces: vec![],
        assets: vec![],
    };
    // A Windows program keeps its data in its own patched executable.
    let windows = l.image.format == "PE" && l.port.is_none();
    for (r, kind) in pieces(l).into_iter().filter(|_| !windows) {
        for p in write_piece(l, dir, &r, kind)? {
            m.pieces.push(Piece { addr: p.addr, size: p.len, kind: kind.into(), file: p.file, joined: p.joined });
        }
    }
    let mut strings = String::new();
    for a in &l.assets {
        let mut decoded = None;
        if let Some(d) = &a.decoded {
            let file = format!("data/decoded/{:08x}_{}.bin", a.range.start, a.kind);
            fs::write(dir.join(&file), d)?;
            decoded = Some(file);
        } else {
            let _ = writeln!(strings, "{:08x}  {:?}", a.range.start, a.note);
        }
        m.assets.push(AssetInfo {
            kind: a.kind.into(),
            addr: a.range.start,
            size: a.range.end - a.range.start,
            referenced: a.referenced,
            note: a.note.clone(),
            decoded,
        });
    }
    fs::write(data.join("strings.txt"), strings)?;
    progress::step("generating LLVM IR");
    let mut modules = l.llvm();
    if windows {
        rebuild::adapt(&l.image, &mut modules);
    }
    if let Some(port) = &l.port {
        for m in &mut modules[1..] {
            *m = if port.system.wide {
                rebuild::with_memory(m)
            } else {
                rebuild::with_window(m, port.system.base)
            };
            if l.fast_memory {
                *m = rebuild::without_volatile(m);
            }
        }
        port.adapt(&l.image, &mut modules);
        for (file, text) in port.support() {
            update(code.join(file), text)?;
        }
        fs::write(dir.join("imports.txt"), port.report(&l.image).0)?;
        let libraries: Vec<&str> = port.libraries.iter().map(|x| x.stem()).collect();
        for (stem, (_, library)) in libraries.iter().zip(&l.libraries) {
            write_library(library, &dir.join("libs").join(stem))?;
        }
        if port.system.prebuilt {
            build::install_web_port(dir, &program_name(&m.title), runtime)?;
        } else {
            build::install_port(dir, &program_name(&m.title), &port.links(), !l.libraries.is_empty(), runtime)?;
        }
    }
    progress::step(format_args!("writing {} LLVM modules", modules.len()));
    update(dir.join("main.ll"), &modules[0])?;
    for (n, text) in modules[1..].iter().enumerate() {
        update(code.join(format!("{n:03}.ll")), text)?;
    }
    fs::write(dir.join("manifest.json"), serde_json::to_string_pretty(&m)?)?;
    let piece = |p: &Piece| DataPiece { file: p.file.clone(), addr: p.addr, len: p.size, joined: p.joined };
    if !windows {
        update(dir.join("data.c"), lift_llvm::data(&m.pieces.iter().map(piece).collect::<Vec<_>>()))?;
    }
    if let Some(name) = &m.runtime {
        if let Some(rom) = l.image.segment(lift_n64::ROM).filter(|_| l.image.platform == lift_core::PlatformId::N64) {
            // The microcode the cartridge holds, as it is or compressed.
            progress::step("recompiling the signal processor's microcode");
            let unpacked = lift_n64::overlays::find(&rom.bytes).data;
            let blocks = std::iter::once(&rom.bytes[..]).chain(unpacked.iter().map(|d| &d.bytes[..]));
            if let Some(ir) = n64_machine::recompile_rsp(blocks) {
                fs::write(dir.join("code").join("rsp.ll"), ir)?;
            }
        }
        if l.image.platform == lift_core::PlatformId::Snes {
            let data = l.image.segments.iter().map(|s| (s.addr, &*s.bytes.clone().leak())).collect();
            let program = lift_runtime::abi::Program { entry: l.image.entry.addr, functions: &[], data };
            // Long enough to see the title and the demonstration of most games.
            if let Some((chip, module, ir)) = snes_machine::recompile_coprocessor(program, 3600).map_err(anyhow::Error::msg)? {
                progress::step(&format!("recompiled the {chip}'s code"));
                fs::write(dir.join("code").join(format!("{module}.ll")), ir)?;
            }
        }
        if l.image.platform == lift_core::PlatformId::MegaDrive {
            let data = l.image.segments.iter().map(|s| (s.addr, &*s.bytes.clone().leak())).collect();
            let program = lift_runtime::abi::Program { entry: l.image.entry.addr, functions: &[], data };
            if let Some((chip, module, ir)) = megadrive_machine::recompile_coprocessor(program, 3600).map_err(anyhow::Error::msg)? {
                progress::step(&format!("recompiled the {chip}'s code"));
                fs::write(dir.join("code").join(format!("{module}.ll")), ir)?;
            }
        }
        if l.image.platform == lift_core::PlatformId::Atari2600 {
            let data: Vec<_> = l.image.segments.iter().map(|s| (s.addr, &*s.bytes)).collect();
            if let Some((chip, module, ir)) = atari_runtime::recompile_coprocessor(&data) {
                progress::step(&format!("recompiled the {chip}'s code"));
                fs::write(dir.join("code").join(format!("{module}.ll")), ir)?;
            }
        }
        build::install(dir, name, &program_name(&m.title), runtime, l.backend)?;
    }
    Ok(m)
}

/// A DLL of a program: its data and its code, which the program's build script
/// makes into a library.
fn write_library(l: &Lifted, dir: &Path) -> Result<()> {
    for folder in ["code", "data"] {
        fs::create_dir_all(dir.join(folder)).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    let mut data = Vec::new();
    for (r, kind) in pieces(l) {
        data.extend(write_piece(l, dir, &r, kind)?);
    }
    fs::write(dir.join("data.c"), lift_llvm::data(&data))?;
    let modules = l.llvm();
    update(dir.join("main.ll"), &modules[0])?;
    for (n, text) in modules[1..].iter().enumerate() {
        fs::write(dir.join("code").join(format!("{n:03}.ll")), rebuild::with_memory(text))?;
    }
    Ok(())
}

pub fn program_name(title: &str) -> String {
    let clean = |c: char| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' };
    let name: String = title.chars().map(clean).collect();
    if name.is_empty() {
        "program".into()
    } else {
        name
    }
}

/// Write a file that is to be compiled, and leave it alone if it already holds
/// that: the build script only compiles again what is newer than its object.
fn update(path: impl AsRef<std::path::Path>, text: impl AsRef<[u8]>) -> std::io::Result<()> {
    let (path, text) = (path.as_ref(), text.as_ref());
    if fs::read(path).is_ok_and(|old| old == text) {
        return Ok(());
    }
    fs::write(path, text)
}
