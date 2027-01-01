//! Names from the PDB of a Windows program, read with `llvm-pdbutil`, as a
//! [`Database`](crate::symbols::Database). Like any other, they go into the
//! LLVM IR as function names and comments. Functions that the PDB knows are
//! also lifted where nothing else leads to them.

use crate::symbols::{Database, Kind, Source, Space, Symbol};
use lift_formats::pe::Pe;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The PDB of a program: `given`, or else where the program says it was built,
/// or a file of that name beside it. `recorded` is what the program says.
pub(crate) fn locate(recorded: Option<&Path>, program: Option<&Path>, given: Option<&Path>) -> Option<PathBuf> {
    if let Some(given) = given {
        return Some(given.into());
    }
    let recorded = recorded?;
    if recorded.is_file() {
        return Some(recorded.into());
    }
    // The record is a Windows path, which other systems do not take apart.
    let name = recorded.to_str()?.rsplit(['\\', '/']).next()?;
    Some(program?.parent()?.join(name)).filter(|p| p.is_file())
}

/// The symbols of the program `bytes`, which is the file at `program`. `None`
/// if there is no PDB for it; `Err` says why one that is there cannot be used.
pub fn read(bytes: &[u8], program: Option<&Path>, given: Option<&Path>) -> Result<Option<Database>, String> {
    let Some(pe) = Pe::parse(bytes) else { return Ok(None) };
    let recorded = crate::facts::codeview(&pe, bytes);
    let Some(path) = locate(recorded.as_ref().map(|r| r.1.as_path()), program, given) else { return Ok(None) };
    let dump = ["dump", "-summary", "-symbols", "-globals", "-publics"];
    let out = match Command::new("llvm-pdbutil").args(dump).arg(&path).output() {
        Ok(o) if o.status.success() => o.stdout,
        Ok(_) => return Err(format!("llvm-pdbutil cannot read {}", path.display())),
        Err(e) => return Err(format!("no names from {}: cannot run llvm-pdbutil: {e}", path.display())),
    };
    let text = String::from_utf8_lossy(&out);
    let guid = text.lines().find_map(|l| l.trim().strip_prefix("GUID: "));
    if recorded.as_ref().map(|r| r.0.as_str()) != guid {
        return Err(format!("{} belongs to another build; ignored", path.display()));
    }
    let sections: Vec<u64> = pe.sections.iter().map(|s| pe.image_base + s.rva as u64).collect();
    let source = Source {
        id: "pdb".into(),
        url: path.display().to_string(),
        license: String::new(),
        revision: String::new(),
    };
    Ok(Some(Database { sha1: String::new(), sources: vec![source], symbols: parse(&text, &sections) }))
}

/// The symbols in the output of `llvm-pdbutil dump`. `sections` are the
/// addresses of the program's sections.
fn parse(text: &str, sections: &[u64]) -> Vec<Symbol> {
    // `segment:offset`, the offset in decimal, and segments are sections.
    let address = |line: &str| {
        let (segment, offset) = line.split_once("addr = ")?.1.split(',').next()?.trim().split_once(':')?;
        let section = sections.get(segment.parse::<usize>().ok()?.checked_sub(1)?)?;
        Some(section + offset.parse::<u64>().ok()?)
    };
    let symbol = |at: u64, kind: Kind, name: String| Symbol {
        addr: format!("{at:x}"),
        space: Space::Cpu,
        kind,
        name,
        size: None,
        mode: None,
        note: None,
    };
    let (mut out, mut publics) = (Vec::new(), Vec::new());
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let is = |kinds: [&str; 2]| kinds.iter().any(|k| line.contains(k));
        let function = is(["| S_GPROC32 ", "| S_LPROC32 "]);
        let data = is(["| S_GDATA32 ", "| S_LDATA32 "]);
        let public = line.contains("| S_PUB32 ");
        if !function && !data && !public {
            continue;
        }
        let Some((_, name)) = line.split_once('`') else { continue };
        let Some((name, _)) = name.rsplit_once('`') else { continue };
        let Some(first) = lines.next() else { break };
        // Data has its address after its type, on the same line.
        if let Some(at) = address(first) {
            if public {
                let code = first.contains("function") || first.contains("code");
                publics.push(symbol(at, if code { Kind::Function } else { Kind::Data }, undecorate(name)));
            } else {
                out.push(symbol(at, if data { Kind::Data } else { Kind::Function }, name.into()));
            }
        }
    }
    // Publics have only linker names, so they are for what is otherwise unnamed.
    let mut named: BTreeSet<String> = out.iter().map(|s| s.addr.clone()).collect();
    out.extend(publics.into_iter().filter(|s| named.insert(s.addr.clone())));
    out
}

/// The name in a linker name: `?name@scope@@...` of C++, `_name@8` of C. What
/// is more involved stays as it is.
fn undecorate(name: &str) -> String {
    if let Some(rest) = name.strip_prefix('?') {
        let path = rest.split("@@").next().unwrap_or(rest);
        if path.starts_with('?') {
            return name.into();
        }
        return path.split('@').rev().collect::<Vec<_>>().join("::");
    }
    let Some(plain) = name.strip_prefix(['_', '@']) else { return name.into() };
    match plain.rsplit_once('@') {
        Some((head, bytes)) if bytes.bytes().all(|b| b.is_ascii_digit()) => head.into(),
        _ => plain.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dump_of_a_pdb_is_understood() {
        let dump = "
     4 | S_GPROC32 [size = 44] `Game::update`
           parent = 0, end = 0, addr = 0001:0016, code size = 64
           type = `0x1001 (void ())`, debug size = 0, flags = none
    48 | S_GDATA32 [size = 24] `score`
           type = 0x0074 (int), addr = 0002:0004
    72 | S_PUB32 [size = 36] `?update@Game@@QAEXXZ`
           flags = function, addr = 0001:0016
   108 | S_PUB32 [size = 20] `_helper@8`
           flags = none, addr = 0001:0096
   128 | S_GPROC32 [size = 44] `removed`
           parent = 0, end = 0, addr = 0000:0000, code size = 0
";
        let got: Vec<_> = parse(dump, &[0x401000, 0x402000])
            .into_iter()
            .map(|s| (s.addr, s.kind == Kind::Function, s.name))
            .collect();
        let want = |a: &str, f: bool, n: &str| (a.to_string(), f, n.to_string());
        assert_eq!(
            got,
            [want("401010", true, "Game::update"), want("402004", false, "score"), want("401060", false, "helper")]
        );
    }

    #[test]
    fn linker_names() {
        assert_eq!(undecorate("?update@Game@@QAEXXZ"), "Game::update");
        assert_eq!(undecorate("??0Game@@QAE@XZ"), "??0Game@@QAE@XZ");
        assert_eq!(undecorate("_main"), "main");
        assert_eq!(undecorate("@fast@4"), "fast");
        assert_eq!(undecorate("WinMain"), "WinMain");
    }
}
