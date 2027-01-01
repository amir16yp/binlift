//! What a PE file, the Windows headers and a PDB say about types, for the
//! experimental pointer analysis.

use lift_analysis::pointers::{Facts, Hint, Signature, TypeKind, Vtable};
use lift_formats::pe::{self, Pe};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

fn u32at(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map_or(0, |v| u32::from_le_bytes(v.try_into().unwrap()))
}

fn text_at(b: &[u8], at: usize) -> String {
    let rest = b.get(at..).unwrap_or_default();
    String::from_utf8_lossy(rest.split(|&c| c == 0).next().unwrap_or_default()).into_owned()
}

/// Gather everything known about a 32-bit program. `None` for other files.
pub fn gather(bytes: &[u8], pdb: Option<&Path>) -> Option<Facts> {
    let p = Pe::parse(bytes)?;
    if p.machine != pe::MACHINE_I386 {
        return None;
    }
    let base = p.image_base;
    let mut facts = Facts { image: base..base + p.size_of_image as u64, ..Facts::default() };
    let read = |rva: u32| p.offset(rva).map(|o| u32at(bytes, o));
    for rva in p.relocations(bytes) {
        let at = base + rva as u64;
        facts.relocations.insert(at);
        facts.relocated_values.insert(at, read(rva).unwrap_or(0));
    }
    if facts.relocations.is_empty() {
        facts.notes.push("the file has no relocations: constants cannot be told from addresses".into());
    }
    imports(&p, bytes, &mut facts);
    vtables(&p, bytes, &mut facts);
    symbols(&p, bytes, pdb, &mut facts);
    Some(facts)
}

/// Imported names by slot address, typed from the Windows headers.
fn imports(p: &Pe, b: &[u8], facts: &mut Facts) {
    let Some((at, _)) = p.directory(pe::directory::IMPORT) else { return };
    let mut slots = Vec::new();
    for n in 0..1024 {
        let Some(d) = p.offset(at + 20 * n) else { break };
        let (names, table) = (u32at(b, d), u32at(b, d + 16));
        if table == 0 {
            break;
        }
        let names = if names == 0 { table } else { names };
        for i in 0..65536 {
            let Some(entry) = p.offset(names + 4 * i).map(|o| u32at(b, o)).filter(|&e| e != 0) else { break };
            // Imports by ordinal have no name to look up.
            if entry & 0x8000_0000 == 0 {
                if let Some(o) = p.offset(entry + 2) {
                    slots.push((p.image_base + (table + 4 * i) as u64, text_at(b, o)));
                }
            }
        }
    }
    let wanted: HashSet<&str> = slots.iter().map(|s| s.1.as_str()).collect();
    match signatures(&wanted) {
        Ok(found) => {
            let missing = slots.iter().filter(|s| !found.contains_key(&s.1)).count();
            if missing > 0 {
                facts.notes.push(format!("{missing} imports are not declared in the headers read"));
            }
            facts.imports = slots.into_iter().filter_map(|(a, n)| Some((a, found.get(&n)?.clone()))).collect();
        }
        Err(e) => facts.notes.push(format!("no import signatures: {e}")),
    }
}

const HEADERS: &str = "#include <winsock2.h>\n#include <ws2tcpip.h>\n#include <windows.h>\n#include <shellapi.h>\n\
    #include <shlwapi.h>\n#include <shlobj.h>\n#include <commctrl.h>\n#include <commdlg.h>\n#include <mmsystem.h>\n\
    #include <objbase.h>\n#include <winternl.h>\n#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\n\
    #include <wchar.h>\n#include <ctype.h>\n#include <math.h>\n#include <time.h>\n#include <process.h>\n#include <io.h>\n";

/// Declarations from the SDK, as clang reads them.
fn signatures(wanted: &HashSet<&str>) -> Result<HashMap<String, Signature>, String> {
    let source = std::env::temp_dir().join(format!("binlift-headers-{}.c", std::process::id()));
    std::fs::write(&source, HEADERS).map_err(|e| e.to_string())?;
    let out = Command::new("clang")
        .args(["-m32", "-w", "-fsyntax-only", "-fno-color-diagnostics", "-Xclang", "-ast-dump"])
        .arg(&source)
        .output();
    let _ = std::fs::remove_file(&source);
    let out = out.map_err(|e| format!("cannot run clang: {e}"))?;
    if !out.status.success() {
        return Err("clang cannot read the Windows headers".into());
    }
    let dump = String::from_utf8_lossy(&out.stdout);
    let mut found = HashMap::new();
    let mut current: Option<Signature> = None;
    for line in dump.lines() {
        if let Some(rest) = line.strip_prefix("| |-ParmVarDecl ").or_else(|| line.strip_prefix("| `-ParmVarDecl ")) {
            if let (Some(s), Some((written, real))) = (current.as_mut(), quoted_type(rest)) {
                let hint = hint(&written, &real);
                // Wider values fill two slots.
                if real.contains("long long") || real == "double" {
                    s.params.push(hint.clone());
                }
                s.params.push(hint);
            }
            continue;
        }
        if !line.starts_with("| ") {
            if let Some(s) = current.take() {
                found.insert(s.name.clone(), s);
            }
            current = declaration(line).filter(|s| wanted.contains(s.name.as_str()));
        }
    }
    found.extend(current.map(|s| (s.name.clone(), s)));
    Ok(found)
}

/// `name 'RET (PARAMS) attributes'` of a `FunctionDecl` line.
fn declaration(line: &str) -> Option<Signature> {
    let line = line.strip_prefix("|-FunctionDecl ")?;
    let (before, kind) = line.split_once(" '")?;
    let name = before.rsplit(' ').next()?.to_string();
    let (kind, _) = kind.split_once('\'')?;
    let (ret, _) = kind.split_once('(')?;
    let ret = ret.trim();
    let callee_pops = kind.contains("__attribute__((stdcall))");
    Some(Signature { name, params: vec![], ret: hint(ret, ret), callee_pops })
}

/// The written and underlying type at the end of a `ParmVarDecl` line.
fn quoted_type(line: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = line.split('\'').collect();
    match parts.as_slice() {
        [.., written, ":", real, _] => Some((written.to_string(), real.to_string())),
        [_, written, ..] => Some((written.to_string(), written.to_string())),
        _ => None,
    }
}

/// What a C type holds.
fn hint(written: &str, real: &str) -> Hint {
    let either = ["LPARAM", "WPARAM", "LRESULT", "_PTR"];
    let kind = if real.contains('*') || real.ends_with(']') {
        TypeKind::Pointer
    } else if either.iter().any(|e| written.contains(e)) {
        TypeKind::Vague
    } else {
        let words = ["int", "char", "short", "long", "float", "double", "bool", "_Bool", "wchar_t", "enum"];
        let number = real.split(' ').any(|w| words.contains(&w));
        if number {
            TypeKind::Number
        } else {
            TypeKind::Vague
        }
    };
    Hint { kind, name: written.to_string() }
}

/// Runs of relocated pointers into code, with MSVC's class names.
fn vtables(p: &Pe, b: &[u8], facts: &mut Facts) {
    let word = |address: u64| {
        let rva = u32::try_from(address.checked_sub(p.image_base)?).ok()?;
        Some(u32at(b, p.offset(rva)?))
    };
    let is_code = |v: u64| v.checked_sub(p.image_base).is_some_and(|r| p.is_code(r as u32));
    let points_to_code = |at: u64| facts.relocated_values.get(&at).is_some_and(|&v| is_code(v as u64));
    let class = |table: u64| {
        // The word before a vtable points to a locator, which names the type.
        let locator = *facts.relocated_values.get(&(table - 4))? as u64;
        let descriptor = word(locator + 12)? as u64;
        let rva = u32::try_from(descriptor.checked_sub(p.image_base)?).ok()?;
        let name = text_at(b, p.offset(rva)? + 8);
        let name = name.strip_prefix(".?AV").or_else(|| name.strip_prefix(".?AU"))?;
        Some(name.trim_end_matches('@').split('@').rev().collect::<Vec<_>>().join("::"))
    };
    let mut tables = Vec::new();
    let mut done = 0;
    for &at in &facts.relocations {
        let in_code = at.checked_sub(p.image_base).is_some_and(|r| p.is_code(r as u32));
        if at < done || in_code || !points_to_code(at) {
            continue;
        }
        let functions: Vec<u64> = (0..)
            .map(|i| at + 4 * i)
            .take_while(|&a| points_to_code(a))
            .map(|a| facts.relocated_values[&a] as u64)
            .collect();
        done = at + 4 * functions.len() as u64;
        let class = class(at);
        if class.is_some() || functions.len() > 1 {
            tables.push(Vtable { class, functions });
        }
    }
    facts.vtables = tables;
}

/// The PDB the program was built with: its GUID and path.
pub(crate) fn codeview(p: &Pe, b: &[u8]) -> Option<(String, PathBuf)> {
    let (at, size) = p.directory(6)?;
    (0..size / 28).find_map(|i| {
        let entry = p.offset(at + 28 * i)?;
        let data = u32at(b, entry + 24) as usize;
        if u32at(b, entry + 12) != 2 || b.get(data..data + 4)? != b"RSDS" {
            return None;
        }
        let g = b.get(data + 4..data + 20)?;
        let hex = |r: &[u8]| r.iter().map(|x| format!("{x:02X}")).collect::<String>();
        let guid = format!(
            "{{{:08X}-{:04X}-{:04X}-{}-{}}}",
            u32at(g, 0),
            u16::from_le_bytes([g[4], g[5]]),
            u16::from_le_bytes([g[6], g[7]]),
            hex(&g[8..10]),
            hex(&g[10..16])
        );
        Some((guid, PathBuf::from(text_at(b, data + 24))))
    })
}

fn symbols(p: &Pe, b: &[u8], given: Option<&Path>, facts: &mut Facts) {
    let recorded = codeview(p, b);
    let path = match (given, &recorded) {
        (Some(g), _) => g.to_path_buf(),
        (None, Some((_, r))) if r.is_file() => r.clone(),
        _ => {
            facts.notes.push("no PDB found; name one with --pdb".into());
            return;
        }
    };
    let out = Command::new("llvm-pdbutil").args(["dump", "-summary", "-symbols", "-globals"]).arg(&path).output();
    let text = match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            facts.notes.push(format!("llvm-pdbutil cannot read {}", path.display()));
            return;
        }
    };
    let guid = text.lines().find_map(|l| l.trim().strip_prefix("GUID: "));
    if recorded.as_ref().map(|r| r.0.as_str()) != guid {
        facts.notes.push(format!("{} belongs to another build; ignored", path.display()));
        return;
    }
    // `segment:offset`, the offset in decimal, and segments are sections.
    let address = |line: &str| {
        let (segment, offset) = line.split_once("addr = ")?.1.split(',').next()?.trim().split_once(':')?;
        let section = p.sections.get(segment.parse::<usize>().ok()?.checked_sub(1)?)?;
        Some(p.image_base + section.rva as u64 + offset.parse::<u64>().ok()?)
    };
    // The type as `0x1234 (NAME)`.
    let type_name = |line: &str| {
        let t = line.split_once("type = ")?.1;
        let t = t.split(", addr").next()?;
        let from = t.find('(')? + 1;
        let t = t[from..].split('`').next()?;
        Some(t.strip_suffix(')').unwrap_or(t).trim().to_string())
    };
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let function = line.contains("| S_GPROC32 ") || line.contains("| S_LPROC32 ");
        let data = line.contains("| S_GDATA32 ") || line.contains("| S_LDATA32 ");
        if !function && !data {
            continue;
        }
        let (Some(first), Some(second)) = (lines.next(), lines.peek()) else { break };
        if function {
            let (Some(at), Some(kind)) = (address(first), type_name(second)) else { continue };
            if let Some(params) = parameters(&kind) {
                facts.functions.insert(at, params);
            }
        } else if let (Some(at), Some(kind)) = (address(first), type_name(first)) {
            let hint = symbol_hint(&kind);
            if hint.kind != TypeKind::Vague {
                facts.globals.insert(at, hint);
            }
        }
    }
}

fn symbol_hint(name: &str) -> Hint {
    if name.ends_with('&') {
        Hint { kind: TypeKind::Pointer, name: name.to_string() }
    } else {
        hint(name, name)
    }
}

/// The parameters of `RET (A, B)`, or of a method `RET CLASS::(A)`.
fn parameters(kind: &str) -> Option<Vec<Hint>> {
    let (head, list) = kind.split_once('(')?;
    let list = list.strip_suffix(')')?;
    let mut out = Vec::new();
    if let Some(class) = head.trim_end().strip_suffix("::") {
        let class = class.rsplit(' ').next().unwrap_or(class);
        out.push(Hint { kind: TypeKind::Pointer, name: format!("{class}*") });
    }
    // Commas inside templates and function pointers do not separate.
    let mut depth = 0;
    let mut start = 0;
    for (n, c) in list.char_indices() {
        match c {
            '<' | '(' => depth += 1,
            '>' | ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(symbol_hint(list[start..n].trim()));
                start = n + 1;
            }
            _ => {}
        }
    }
    if !list[start..].trim().is_empty() {
        out.push(symbol_hint(list[start..].trim()));
    }
    Some(out)
}
