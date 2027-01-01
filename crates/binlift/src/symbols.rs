//! Names of functions and variables from outside sources, one file per program:
//! `<dir>/<platform>/<sha1>.json`. They are written into the LLVM IR as function
//! names and comments, and change nothing that the program does.
//!
//! Those of a Windows program may also come from its
//! [PDB](crate::pdb_symbols).
//!
//! The hash is that of the program without what dumping tools add to it: see
//! [`sha1`].

use crate::Lifted;
use anyhow::{ensure, Context as _, Result};
use lift_65816::opcode::{Mode, Op};
use lift_x86::insn::Arg;
use lift_core::{CodeAddr, Image, Isa, PlatformId};
use lift_llvm::{Note, Notes};
use serde::Deserialize;
use sha1::{Digest, Sha1};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
pub struct Database {
    pub sha1: String,
    #[serde(default)]
    pub sources: Vec<Source>,
    pub symbols: Vec<Symbol>,
}

#[derive(Deserialize)]
pub struct Source {
    pub id: String,
    pub url: String,
    pub license: String,
    #[serde(default)]
    pub revision: String,
}

#[derive(Deserialize)]
pub struct Symbol {
    /// Hexadecimal, such as `0x00806b`.
    pub addr: String,
    #[serde(default)]
    pub space: Space,
    pub kind: Kind,
    pub name: String,
    /// Bytes that a variable or table takes.
    #[serde(default)]
    pub size: Option<u32>,
    /// Decoder mode of a function. A function that has one is lifted even if
    /// nothing else leads to it, so it must be right.
    #[serde(default)]
    pub mode: Option<u8>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Space {
    /// The address the processor uses.
    #[default]
    Cpu,
    /// The offset in the file that was hashed.
    Rom,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Function,
    /// A label inside a function.
    Code,
    Data,
}

/// A location, the same for all addresses that are mirrors of it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Place {
    Rom(u64),
    Address(u64),
}

impl Place {
    fn offset_from(self, start: Place) -> Option<u64> {
        match (start, self) {
            (Place::Rom(a), Place::Rom(b)) | (Place::Address(a), Place::Address(b)) => b.checked_sub(a),
            _ => None,
        }
    }
}

/// The directory name of a program's platform.
fn directory(bytes: &[u8], platform: PlatformId) -> String {
    if platform == PlatformId::Generic && bytes.starts_with(b"MZ") {
        return "windows".into();
    }
    format!("{platform:?}").to_ascii_lowercase()
}

/// The program without copier and emulator headers, and N64 ROMs in the byte
/// order of the console.
fn normalize(bytes: &[u8], platform: PlatformId) -> Cow<'_, [u8]> {
    match platform {
        PlatformId::Snes => lift_snes::strip_copier_header(bytes).into(),
        PlatformId::Nes if bytes.starts_with(b"NES\x1a") && bytes.len() > 16 => bytes[16..].into(),
        PlatformId::N64 if bytes.starts_with(&[0x37, 0x80, 0x40, 0x12]) => {
            bytes.chunks(2).flat_map(|c| c.iter().rev().copied()).collect::<Vec<_>>().into()
        }
        PlatformId::N64 if bytes.starts_with(&[0x40, 0x12, 0x37, 0x80]) => {
            bytes.chunks(4).flat_map(|c| c.iter().rev().copied()).collect::<Vec<_>>().into()
        }
        _ => bytes.into(),
    }
}

/// The hash that names the database of a program.
pub fn sha1(bytes: &[u8], platform: PlatformId) -> String {
    Sha1::digest(normalize(bytes, platform)).iter().map(|b| format!("{b:02x}")).collect()
}

/// The database for a program. `given` is a directory or one file; without it,
/// `metadbs/symbols` in the current directory and beside binlift are tried.
pub fn find(bytes: &[u8], platform: PlatformId, given: Option<&Path>) -> Result<Option<Database>> {
    let hash = sha1(bytes, platform);
    let within = |dir: &Path| dir.join(directory(bytes, platform)).join(format!("{hash}.json"));
    let path: Option<PathBuf> = match given {
        Some(p) if p.is_file() => Some(p.into()),
        Some(p) => {
            ensure!(p.is_dir(), "no symbols at {}", p.display());
            Some(within(p))
        }
        None => {
            crate::metadbs::places().map(|d| within(&d.join("symbols"))).find(|p| p.is_file())
        }
    };
    let Some(path) = path.filter(|p| p.is_file()) else { return Ok(None) };
    let text = std::fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
    let db: Database = serde_json::from_str(&text).with_context(|| format!("in {}", path.display()))?;
    ensure!(db.sha1.eq_ignore_ascii_case(&hash), "{} is for another program than this one ({hash})", path.display());
    Ok(Some(db))
}

fn address(s: &Symbol) -> Option<u64> {
    u64::from_str_radix(s.addr.trim_start_matches("0x"), 16).ok()
}

/// Where the 65816 finds `addr`.
fn snes_place(wiring: (lift_snes::Mapping, usize), addr: u32) -> Place {
    let (bank, low) = (addr >> 16 & 0xff, addr & 0xffff);
    let system = bank & 0x40 == 0;
    if bank & 0xfe == 0x7e {
        Place::Address(addr.into())
    } else if system && low < 0x2000 {
        // The first 8K of work memory shows up in these banks, too.
        Place::Address(0x7e_0000 | u64::from(low))
    } else if let Some(offset) = wiring.0.rom_offset(addr, wiring.1) {
        Place::Rom(offset as u64)
    } else {
        // Registers are the same in all banks that have them.
        Place::Address(if system { low } else { addr }.into())
    }
}

/// The address an instruction refers to, and whether that depends on the data
/// bank being the program's.
///
/// The direct page is taken to be at 0, and the data bank to be one that shows
/// low memory and registers, which is what programs nearly always do.
fn snes_reference(image: &Image, at: CodeAddr) -> Option<(u32, bool)> {
    let (op, mode, v, len) = lift_65816::decode(image, at)?;
    let bank = at.addr as u32 & 0xff_0000;
    let relative = |off: u16| bank | (at.addr as u16).wrapping_add(1 + len as u16).wrapping_add(off) as u32;
    Some(match mode {
        Mode::Rel => (relative(v as u8 as i8 as u16), false),
        Mode::Rell => (relative(v as u16), false),
        Mode::Long | Mode::Longx => (v, false),
        Mode::Abs if matches!(op, Op::Jsr | Op::Jmp) => (bank | v, false),
        Mode::AbsIndx => (bank | v, false),
        Mode::Abs | Mode::Abx | Mode::Aby | Mode::AbsInd | Mode::AbsIndl => match v {
            0..0x2000 => (0x7e_0000 | v, false),
            0x2000..0x8000 => (v, false),
            _ => (bank | v, true),
        },
        Mode::Dp | Mode::Dpx | Mode::Dpy | Mode::Ind | Mode::Izx | Mode::Izy | Mode::Indl | Mode::Indly => {
            (0x7e_0000 | v, false)
        }
        _ => return None,
    })
}

/// The addresses an x86 instruction names: of memory it uses, of what it
/// calls or jumps to, and constants.
fn x86_references(image: &Image, at: CodeAddr) -> Vec<u64> {
    let Some(insn) = lift_x86::decode(lift_x86::Level::PentiumD, image, at.addr, at.mode) else { return vec![] };
    let named = |a: Arg| match a {
        Arg::Mem(m) => Some(m.disp as u64),
        Arg::Imm(v, _) => Some(v),
        Arg::Rel(to) => Some(to),
        _ => None,
    };
    // Small numbers are offsets and counts, not addresses of the program.
    insn.args().filter_map(named).filter(|&a| a >= 0x1_0000 && image.segments.iter().any(|s| s.range().contains(&a))).collect()
}

/// What was written into a program.
#[derive(Default, PartialEq, Eq, Debug)]
pub struct Applied {
    pub functions: usize,
    pub comments: usize,
}

impl Database {
    /// Functions whose symbols say how to decode them.
    pub fn entries(&self) -> impl Iterator<Item = CodeAddr> + '_ {
        self.symbols
            .iter()
            .filter(|s| s.kind == Kind::Function && s.space == Space::Cpu)
            .filter_map(|s| Some(CodeAddr::new(address(s)?, s.mode?)))
    }

    /// Follow a program that was moved by `by` (wrapping) from where it was
    /// linked for.
    pub fn moved(&mut self, by: u64) {
        for s in self.symbols.iter_mut().filter(|s| s.space == Space::Cpu) {
            if let Some(at) = address(s) {
                s.addr = format!("{:x}", at.wrapping_add(by));
            }
        }
    }

    /// Add the symbols of `other`, which are the better ones where both name
    /// the same.
    pub fn add(&mut self, other: Database) {
        self.sources.extend(other.sources);
        self.symbols.extend(other.symbols);
    }

    /// Name the functions of `l` and collect comments on its instructions.
    pub fn apply(&self, l: &mut Lifted) -> Applied {
        let wiring = (l.image.platform == PlatformId::Snes).then(|| lift_snes::wiring(&l.image)).flatten();
        let place = |addr: u64| wiring.map_or(Place::Address(addr), |w| snes_place(w, addr as u32));

        let (mut code, mut data) = (BTreeMap::new(), BTreeMap::new());
        for s in &self.symbols {
            let Some(addr) = address(s) else { continue };
            let at = match s.space {
                Space::Cpu => place(addr),
                Space::Rom => Place::Rom(addr),
            };
            match s.kind {
                // A function is a better name for its address than a label.
                Kind::Function => code.insert(at, s).map_or((), |_| ()),
                Kind::Code => drop(code.entry(at).or_insert(s)),
                Kind::Data => drop(data.insert(at, s)),
            }
        }

        let mut applied = Applied::default();
        for f in l.program.functions.values_mut() {
            if let Some(s) = code.get(&place(f.at.addr)) {
                f.name = s.name.clone();
                applied.functions += 1;
            }
        }

        let operand = |target: u64, guessed: bool| {
            let at = place(target);
            let variable = data.range(..=at).next_back().and_then(|(start, s): (&Place, &&Symbol)| {
                let offset = at.offset_from(*start).filter(|&n| n < u64::from(s.size.unwrap_or(1).max(1)))?;
                Some((s.name.clone(), offset))
            });
            let (name, offset) = variable.or_else(|| code.get(&at).map(|s| (s.name.clone(), 0)))?;
            let offset = if offset == 0 { String::new() } else { format!("+{offset}") };
            let doubt = if guessed { "?" } else { "" };
            Some(format!("{name}{offset}{doubt}"))
        };
        let mut notes = Notes::new();
        for i in l.program.functions.values().flat_map(|f| f.blocks.values()).flat_map(|b| &b.insns) {
            let label = code.get(&place(i.at.addr)).map(|s| match &s.note {
                Some(note) => format!("{}: {note}", s.name),
                None => format!("{}:", s.name),
            });
            // Only the operands of the 65816 and of x86 are understood so far.
            let reference = if wiring.is_some() {
                snes_reference(&l.image, i.at).and_then(|r| operand(r.0.into(), r.1))
            } else if matches!(l.image.isa, Isa::X86 | Isa::X86_64) {
                let names: Vec<_> = x86_references(&l.image, i.at).into_iter().filter_map(|a| operand(a, false)).collect();
                (!names.is_empty()).then(|| names.join(", "))
            } else {
                None
            };
            if label.is_some() || reference.is_some() {
                notes.insert(i.at, Note { label, operand: reference });
            }
        }
        applied.comments = notes.len();
        l.notes = notes;
        applied
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_reach_the_llvm_ir() {
        let mut rom = vec![0u8; 0x8000];
        // lda $19 / jsr $8010 / sta $2100 / bra -2, and rts at $8010.
        rom[..10].copy_from_slice(&[0xa5, 0x19, 0x20, 0x10, 0x80, 0x8d, 0x00, 0x21, 0x80, 0xfe]);
        rom[0x10] = 0x60;
        rom[0x7fc0..0x7fc4].copy_from_slice(b"TEST");
        rom[0x7fd5] = 0x20;
        rom[0x7fdc..0x7fe0].copy_from_slice(&[0xff, 0xff, 0, 0]);
        rom[0x7ffc..0x7ffe].copy_from_slice(&[0, 0x80]);

        let db: Database = serde_json::from_str(
            r#"{"sha1": "", "symbols": [
                {"addr": "0x808000", "kind": "function", "name": "start", "note": "two\nlines"},
                {"addr": "0x10", "space": "rom", "kind": "function", "name": "helper"},
                {"addr": "0x7e0018", "kind": "data", "name": "state", "size": 2},
                {"addr": "0x002100", "kind": "data", "name": "INIDISP"}
            ]}"#,
        )
        .unwrap();
        let options = lift_analysis::Options { observe: 0, ..Default::default() };
        let mut l = crate::lift(&rom, &options, &[]).unwrap();
        assert_eq!(db.apply(&mut l).functions, 2);
        let text = l.llvm().join("\n");
        for expected in ["@start.", "@helper.", "; start: two lines\n", "; state+1\n", "; INIDISP\n", "; helper\n"] {
            assert!(text.contains(expected), "no {expected:?}");
        }
    }

    #[test]
    fn symbols_follow_a_program_that_was_moved() {
        let mut db: Database = serde_json::from_str(
            r#"{"sha1": "", "symbols": [
                {"addr": "0x140001000", "kind": "function", "name": "a", "mode": 2},
                {"addr": "0x10", "space": "rom", "kind": "data", "name": "b"}
            ]}"#,
        )
        .unwrap();
        db.moved(0x1_0000_0000_u64.wrapping_sub(0x1_4000_0000));
        assert_eq!(db.entries().collect::<Vec<_>>(), [CodeAddr::new(0x1_0000_1000, 2)]);
        assert_eq!(db.symbols[1].addr, "0x10");
        assert_eq!(directory(b"MZ", PlatformId::Generic), "windows");
    }

    #[test]
    fn headers_do_not_change_the_hash() {
        let rom = vec![7u8; 0x8000];
        let mut copied = vec![0; 512];
        copied.extend(&rom);
        assert_eq!(sha1(&rom, PlatformId::Snes), sha1(&copied, PlatformId::Snes));
        let z64 = [0x80, 0x37, 0x12, 0x40];
        assert_eq!(sha1(&z64, PlatformId::N64), sha1(&[0x37, 0x80, 0x40, 0x12], PlatformId::N64));
    }
}
