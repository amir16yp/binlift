//! Turns a lifted Windows executable back into one that runs.
//!
//! The original file is kept: its headers, data, imports and resources stay at
//! their addresses. The code sections stop being executable, and a DLL with the
//! lifted code (and the `pe-runtime` glue) is added to the imports. The output
//! directory holds that patched file and a script that builds the DLL.

use crate::{build, Lifted};
use anyhow::{ensure, Context, Result};
use lift_core::Image;
use lift_formats::pe::{self, directory, Pe};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

/// Complete the output directory of a lifted Windows executable, of which
/// `bytes` is the original: the patched executable and the build scripts.
/// `program` names what gets built; `runtime` replaces the bundled library.
pub fn install(dir: &Path, l: &Lifted, bytes: &[u8], program: &str, runtime: Option<&Path>) -> Result<()> {
    let pe = Pe::parse(bytes).context("not a PE file")?;
    ensure!(cfg!(all(windows, target_env = "msvc")), "Windows executables can only be rebuilt on Windows");
    ensure!(matches!(pe.machine, pe::MACHINE_AMD64 | pe::MACHINE_I386), "only x86 executables can be rebuilt");
    // IMAGE_FILE_DLL.
    ensure!(pe.characteristics & 0x2000 == 0, "DLLs cannot be rebuilt yet");
    ensure!(pe.directory(14).is_none(), ".NET programs hold no native code to rebuild");
    debug_assert_eq!(l.image.format, "PE");
    let dll = format!("{program}_lifted.dll");
    let image = dir.join("image");
    fs::create_dir_all(&image).with_context(|| format!("cannot create {}", image.display()))?;
    fs::write(image.join(format!("{program}.exe")), patch(bytes, &pe, &dll)?)?;
    build::install_windows(dir, pe.wide, program, &dll, runtime)
}

/// Fit the emitted modules, the first of which holds the entry point, to a
/// Windows program.
pub fn adapt(image: &Image, modules: &mut [String]) {
    let main = modules[0]
        .replace("@bl_data = external constant { i64, ptr }", "@bl_data = constant { i64, ptr } zeroinitializer");
    modules[0] = main + &code_ranges(image);
    for m in &mut modules[1..] {
        *m = with_memory(m);
    }
}

/// Where the code was, for the runtime.
fn code_ranges(image: &Image) -> String {
    let rows: Vec<String> = image
        .segments
        .iter()
        .filter(|s| s.executable)
        .map(|s| format!("[2 x i64] [i64 {}, i64 {}]", s.addr, s.bytes.len()))
        .collect();
    let n = rows.len();
    format!(
        "\n@bl_code = constant {{ i64, [{n} x [2 x i64]] }} {{ i64 {n}, [{n} x [2 x i64]] [{}] }}\n",
        rows.join(", ")
    )
}
/// Guest memory is the process's own, so define the accessors in place of
/// declaring them. Volatile keeps the accesses and their order.
pub(crate) fn with_memory(module: &str) -> String {
    with_window(module, 0)
}

/// Let the compiler treat the accesses as those of any other memory. Faster, but
/// a thread that waits for another to write may then never see it.
pub(crate) fn without_volatile(module: &str) -> String {
    module.replace("= load volatile ", "= load ").replace("  store volatile ", "  store ")
}

/// The same for a guest whose addresses begin at `window` in the process.
pub(crate) fn with_window(module: &str, window: u64) -> String {
    let at = |out: &mut String| {
        if window != 0 {
            *out = out.replace("%p = inttoptr i64 %a to ptr", &format!("%w = add i64 %a, {window}\n  %p = inttoptr i64 %w to ptr"));
        }
    };
    let mut out = module.to_string();
    for bits in [8, 16, 32, 64] {
        let load = format!("declare zeroext i{bits} @blrt_load{bits}(ptr, i64)");
        let mut body = String::new();
        let _ = write!(
            body,
            "define internal zeroext i{bits} @blrt_load{bits}(ptr %cpu, i64 %a) alwaysinline {{
  %p = inttoptr i64 %a to ptr
  %v = load volatile i{bits}, ptr %p, align 1
  ret i{bits} %v
}}"
        );
        out = out.replacen(&load, &body, 1);
        let store = format!("declare void @blrt_store{bits}(ptr, i64, i{bits} zeroext)");
        let body = format!(
            "define internal void @blrt_store{bits}(ptr %cpu, i64 %a, i{bits} zeroext %v) alwaysinline {{
  %p = inttoptr i64 %a to ptr
  store volatile i{bits} %v, ptr %p, align 1
  ret void
}}"
        );
        out = out.replacen(&store, &body, 1);
    }
    at(&mut out);
    out
}

fn align(v: usize, to: usize) -> usize {
    v.next_multiple_of(to.max(1))
}

fn put16(b: &mut [u8], at: usize, v: u16) {
    b[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

fn put32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// The original with its code made non-executable and `dll` imported.
fn patch(original: &[u8], pe: &Pe, dll: &str) -> Result<Vec<u8>> {
    let mut out = original.to_vec();
    for (i, s) in pe.sections.iter().enumerate() {
        put32(&mut out, pe.section_table + 40 * i + 36, s.characteristics & !pe::SECTION_EXECUTE);
    }
    // The lifted code uses absolute addresses: no ASLR (0x40, 0x20). Indirect
    // call checks (0x4000) would reject nothing useful. NX (0x100) is what
    // turns calls to the old code into faults.
    put16(&mut out, pe.optional + 70, pe.dll_characteristics & !0x4060 | 0x100);

    let new_header = pe.section_table + 40 * pe.sections.len();
    let first_raw = pe.sections.iter().filter(|s| s.raw_size != 0).map(|s| s.raw_offset).min();
    let room = first_raw.map_or(pe.size_of_headers, |r| r.min(pe.size_of_headers)) as usize;
    ensure!(new_header + 40 <= room, "no room in the headers for another section");

    let rva = align(pe.size_of_image as usize, pe.section_alignment as usize);
    let old: Vec<&[u8]> = match pe.directory(directory::IMPORT) {
        Some((at, _)) => {
            let from = pe.offset(at).context("the import table is not in the file")?;
            let entries = original.get(from..).context("truncated import table")?.chunks_exact(20);
            // Name and first thunk of zero end the table.
            entries.take_while(|e| e[12..].iter().any(|&b| b != 0)).collect()
        }
        None => vec![],
    };
    let table = (old.len() + 2) * 20;
    // Lookup table and address table: one name and the terminator each.
    let lookup = align(table, 8);
    let pointer = if pe.wide { 8 } else { 4 };
    let addresses = lookup + 2 * pointer;
    let name = addresses + 2 * pointer;
    let function = align(name + dll.len() + 1, 2);
    let mut section: Vec<u8> = old.concat();
    let at = |offset: usize| (rva + offset) as u32;
    for v in [at(lookup), 0, 0, at(name), at(addresses)] {
        section.extend(v.to_le_bytes());
    }
    section.resize(lookup, 0);
    for _ in 0..2 {
        section.extend(&(at(function) as u64).to_le_bytes()[..pointer]);
        section.extend(&[0; 8][..pointer]);
    }
    section.extend(dll.as_bytes());
    section.resize(function, 0);
    section.extend(b"\0\0bl_anchor\0");

    let raw = align(out.len(), pe.file_alignment as usize);
    let raw_size = align(section.len(), pe.file_alignment as usize);
    let header = &mut out[new_header..new_header + 40];
    header[..8].copy_from_slice(b".binlift");
    for (offset, v) in [(8, section.len()), (12, rva), (16, raw_size), (20, raw)] {
        put32(header, offset, v as u32);
    }
    header[24..36].fill(0);
    // Initialized data, readable and writable: the loader fills in addresses.
    put32(header, 36, 0x40 | 0x4000_0000 | pe::SECTION_WRITE);

    put16(&mut out, pe.header + 6, pe.sections.len() as u16 + 1);
    put32(&mut out, pe.optional + 56, (rva + align(section.len(), pe.section_alignment as usize)) as u32);
    // The checksum is only checked for drivers.
    put32(&mut out, pe.optional + 64, 0);
    let directories = pe.optional + if pe.wide { 112 } else { 96 };
    let mut set_directory = |index: usize, value: (u32, u32)| {
        if index < pe.directories.len() {
            put32(&mut out, directories + 8 * index, value.0);
            put32(&mut out, directories + 8 * index + 4, value.1);
        }
    };
    set_directory(directory::IMPORT, (at(0), table as u32));
    // A signature no longer matches, and bound addresses may not either.
    set_directory(directory::SECURITY, (0, 0));
    set_directory(directory::BOUND_IMPORT, (0, 0));

    out.resize(raw, 0);
    section.resize(raw_size, 0);
    out.extend(section);
    Ok(out)
}
