//! x86 binaries as NASM source that assembles back to the same bytes.
//!
//! For programs that cannot be rebuilt through LLVM IR, above all 16-bit ones.
//! NASM has a choice of encodings for many instructions, so each one is tried
//! in several spellings and written the way that gives the original bytes, or
//! as `db` if none does.

use anyhow::{bail, ensure, Context, Result};
use lift_core::CodeSource;
use lift_x86::insn::{Arg, Insn, Op};
use lift_x86::{decode, Level, MODE_32, MODE_REAL};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::Command;

/// A file seen as code.
pub struct Binary<'a> {
    pub bytes: &'a [u8],
    /// 16 or 32.
    pub bits: u8,
    /// Stretches of the file and the address each is loaded at.
    pub mapped: Vec<(usize, u64, usize)>,
    /// Addresses where code starts.
    pub entries: Vec<u64>,
}

impl Binary<'_> {
    fn offset(&self, address: u64) -> Option<usize> {
        self.mapped.iter().find_map(|&(at, base, len)| {
            let into = usize::try_from(address.checked_sub(base)?).ok()?;
            (into < len && at + into < self.bytes.len()).then_some(at + into)
        })
    }
}

impl Binary<'_> {
    fn address(&self, offset: usize) -> Option<u64> {
        self.mapped.iter().find_map(|&(at, base, len)| {
            let into = offset.checked_sub(at)?;
            (into < len).then_some(base + into as u64)
        })
    }
}

impl CodeSource for Binary<'_> {
    fn fetch8(&self, addr: u64) -> Option<u8> {
        self.offset(addr).map(|o| self.bytes[o])
    }
    fn fetch16(&self, addr: u64) -> Option<u16> {
        Some(u16::from_le_bytes([self.fetch8(addr)?, self.fetch8(addr + 1)?]))
    }
    fn fetch32(&self, addr: u64) -> Option<u32> {
        Some(self.fetch16(addr)? as u32 | (self.fetch16(addr + 2)? as u32) << 16)
    }
}

struct Code {
    /// By file offset.
    instructions: BTreeMap<usize, Insn>,
    /// File offsets that branches lead to, and whether by a call.
    labels: BTreeMap<usize, bool>,
}

/// Whether the unclaimed bytes from `o` read as a routine: instructions that
/// reach a return or jump without running into anything unlikely.
fn looks_like_code(b: &Binary, mode: u8, mut o: usize, taken: &[bool]) -> bool {
    let start = o;
    for count in 1..200 {
        if o >= b.bytes.len() || taken[o] {
            return false;
        }
        let Some(address) = b.address(o) else { return false };
        let Some(i) = decode(Level::I386, b, address, mode) else { return false };
        // Zeroes are `ADD [BX+SI], AL`.
        let unlikely = matches!(i.op, Op::Undefined | Op::Hlt | Op::Into | Op::Bound | Op::Salc | Op::Arpl)
            || b.bytes[o..].starts_with(&[0, 0]);
        if unlikely || o + i.len as usize > b.bytes.len() {
            return false;
        }
        o += i.len as usize;
        if matches!(i.op, Op::Ret | Op::RetFar | Op::Iret | Op::Jmp) {
            // Text decodes too, as conditional jumps and increments.
            let printable = b.bytes[start..o].iter().filter(|c| (0x20..0x7f).contains(*c)).count();
            return count >= 5 && printable * 4 < (o - start) * 3;
        }
    }
    false
}

/// Follow the control flow from the entry points.
fn discover(b: &Binary) -> Code {
    let mode = if b.bits == 16 { MODE_REAL } else { MODE_32 };
    let mut code = Code { instructions: BTreeMap::new(), labels: BTreeMap::new() };
    let mut taken = vec![false; b.bytes.len()];
    let mut work = Vec::new();
    for &e in &b.entries {
        if let Some(o) = b.offset(e) {
            code.labels.insert(o, true);
            work.push(e);
        }
    }
    let mut tried = vec![false; b.bytes.len()];
    loop {
        let Some(mut at) = work.pop() else {
            // Routines reached only through pointers usually begin where
            // another one ends, or set up a stack frame.
            let found = code.instructions.iter().filter_map(|(&o, i)| {
                matches!(i.op, Op::Ret | Op::RetFar | Op::Iret | Op::Jmp).then_some(o + i.len as usize)
            });
            let frames = b.bytes.windows(3).enumerate().filter(|w| w.1 == [0x55, 0x8b, 0xec]).map(|w| w.0);
            let next: Vec<usize> = found
                .chain(frames)
                .filter(|&o| o < b.bytes.len() && !taken[o] && !tried[o])
                .collect();
            for o in next {
                tried[o] = true;
                if looks_like_code(b, mode, o, &taken) {
                    code.labels.entry(o).or_insert(true);
                    work.extend(b.address(o));
                }
            }
            if work.is_empty() {
                break;
            }
            continue;
        };
        while let Some(o) = b.offset(at) {
            let Some(i) = decode(Level::Skylake, b, at, mode) else { break };
            let end = o + i.len as usize;
            if matches!(i.op, Op::Undefined | Op::Ud2) || end > b.bytes.len() || taken[o..end].contains(&true) {
                break;
            }
            taken[o..end].fill(true);
            code.instructions.insert(o, i);
            if let Some(Arg::Rel(t)) = i.args().next() {
                if let Some(to) = b.offset(t) {
                    *code.labels.entry(to).or_default() |= i.op == Op::Call;
                    work.push(t);
                }
            }
            if matches!(i.op, Op::Jmp | Op::JmpFar | Op::Ret | Op::RetFar | Op::Iret) {
                break;
            }
            at = i.next();
        }
    }
    code.labels.retain(|o, _| code.instructions.contains_key(o));
    code
}

fn is_branch(i: &Insn) -> bool {
    matches!(i.args().next(), Some(Arg::Rel(_)))
}

/// A branch to `target`, sized as the original is.
fn branch(i: &Insn, target: &str) -> String {
    let text = i.to_string();
    let name = text.split(' ').next().unwrap_or_default();
    let size = match i.opcode {
        0xeb | 0x70..=0x7f => "short ",
        0xe9 | 0x0f80..=0x0f8f => "near ",
        _ => "",
    };
    format!("{name} {size}{target}")
}

/// Ways NASM might be told to encode an instruction, most natural first.
fn spellings(i: &Insn) -> Vec<String> {
    let mut text = i.to_string();
    if let Some(rest) = text.strip_prefix("ljmp ") {
        text = format!("jmp {}{rest}", if rest.contains('[') { "far " } else { "" });
    } else if let Some(rest) = text.strip_prefix("lcall ") {
        text = format!("call {}{rest}", if rest.contains('[') { "far " } else { "" });
    }
    text = text.replace("xmmword ptr ", "oword ").replace("ymmword ptr ", "yword ");
    text = text.replace("tbyte ptr ", "tword ").replace(" ptr ", " ");

    // `seg:[x]` becomes `[x]` or `[seg:x]`.
    let mut forms = vec![text.clone()];
    if let Some(open) = text.find(":[") {
        let (before, segment) = text[..open].split_at(open - 2);
        let inside = &text[open + 2..];
        forms = vec![format!("{before}[{inside}"), format!("{before}[{segment}:{inside}")];
        // Some instructions take no size on their memory operand.
        for size in ["byte ", "word ", "dword ", "qword "] {
            if let Some(b) = before.strip_suffix(size) {
                forms.push(format!("{b}[{inside}"));
                forms.push(format!("{b}[{segment}:{inside}"));
                break;
            }
        }
        for f in forms.clone() {
            forms.push(f.replacen('[', "[byte ", 1));
            forms.push(f.replacen('[', "[word ", 1));
        }
    }
    if let Some(Arg::Imm(v, _)) = i.args().last() {
        let immediate = format!("{v:#x}");
        for f in forms.clone() {
            if let Some(head) = f.strip_suffix(&immediate) {
                forms.push(format!("{head}strict byte {immediate}"));
                forms.push(format!("{head}strict word {immediate}"));
                forms.push(format!("{head}strict dword {immediate}"));
                // Sign-extended bytes read better as negative numbers.
                let signed = if i.width == 16 { v as u16 as i16 as i64 } else { v as u32 as i32 as i64 };
                if signed < 0 {
                    forms.push(format!("{head}-{:#x}", -signed));
                    forms.push(format!("{head}strict byte -{:#x}", -signed));
                }
                if v == 1 {
                    forms.push(format!("{head}1"));
                }
            }
        }
    }
    // Between two registers NASM always picks one of the two encodings; the
    // macros of `OTHER_ENCODING` give the other.
    let registers = i.args().filter(|a| matches!(a, Arg::Reg(_))).count();
    if registers == 2 {
        if let Some((name, operands)) = text.split_once(' ') {
            if OTHERS.iter().any(|o| o.0 == name) {
                forms.push(format!("{name}_ {operands}"));
            }
        }
    }
    forms
}

/// Instructions with a second register-to-register encoding, and its opcode.
const OTHERS: [(&str, u8); 11] = [
    ("add", 0x02),
    ("or", 0x0a),
    ("adc", 0x12),
    ("sbb", 0x1a),
    ("and", 0x22),
    ("sub", 0x2a),
    ("xor", 0x32),
    ("cmp", 0x3a),
    ("test", 0x84),
    ("xchg", 0x86),
    ("mov", 0x8a),
];

/// Macros such as `mov_ bp, sp`: the same instruction in its other encoding.
fn macros(bits: u8) -> String {
    let mut out = String::from("; `mov_` and the like are the other encoding of the same instruction.\n");
    let sets = [
        (0, ["al", "cl", "dl", "bl", "ah", "ch", "dh", "bh"]),
        (1, ["ax", "cx", "dx", "bx", "sp", "bp", "si", "di"]),
        (2, ["eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi"]),
    ];
    for (size, names) in sets {
        for (n, name) in names.iter().enumerate() {
            let _ = writeln!(out, "%define r_{name} {n}\n%define s_{name} {size}");
        }
    }
    // The operand size that needs a prefix is the one the segment is not.
    let prefixed = if bits == 16 { 2 } else { 1 };
    let _ = write!(
        out,
        "%macro other 3\n%if s_%2 = {prefixed}\n    db 0x66\n%endif\n    db %1 + (s_%2 != 0), 0xc0 + r_%2 * 8 + r_%3\n%endmacro\n"
    );
    for (name, opcode) in OTHERS {
        let _ = writeln!(out, "%macro {name}_ 2\n    other {opcode:#04x}, %1, %2\n%endmacro");
    }
    out
}

fn nasm(source: &Path, output: &Path) -> Result<std::process::Output> {
    Command::new("nasm")
        .args(["-f", "bin", "-w-all", "-o"])
        .arg(output)
        .arg(source)
        .output()
        .context("cannot run nasm; is it on the PATH?")
}

/// The line numbers NASM's messages name.
fn error_lines(stderr: &str) -> BTreeSet<usize> {
    stderr
        .lines()
        .filter(|l| l.contains("error:"))
        .filter_map(|l| l.split(".asm:").nth(1)?.split(':').next()?.parse().ok())
        .collect()
}

/// What each line assembles to, or `None` if NASM rejects it.
fn assemble_lines(lines: &[String], bits: u8, work: &Path) -> Result<Vec<Option<Vec<u8>>>> {
    let (source, output) = (work.join("probe.asm"), work.join("probe.bin"));
    let mut rejected = BTreeSet::new();
    loop {
        // Each line between two labels, and the labels' values at the end.
        let mut text = format!("bits {bits}\n{}", macros(bits));
        let header = text.matches('\n').count();
        for (n, l) in lines.iter().enumerate() {
            let l = if rejected.contains(&n) { "" } else { l };
            let _ = writeln!(text, "L{n}:\n{l}");
        }
        let _ = writeln!(text, "L{}:", lines.len());
        for n in 0..=lines.len() {
            let _ = writeln!(text, "dd L{n}");
        }
        fs::write(&source, text)?;
        let out = nasm(&source, &output)?;
        if out.status.success() {
            break;
        }
        // Line `n` of the input is the file's line `header` + 2n + 2.
        let bad = error_lines(&String::from_utf8_lossy(&out.stderr));
        let before = rejected.len();
        rejected.extend(bad.iter().filter(|&&l| l >= header + 2).map(|&l| (l - header - 2) / 2));
        ensure!(rejected.len() > before, "nasm failed:\n{}", String::from_utf8_lossy(&out.stderr));
    }
    let binary = fs::read(&output)?;
    let table = binary.len() - 4 * (lines.len() + 1);
    let at = |n: usize| u32::from_le_bytes(binary[table + 4 * n..table + 4 * n + 4].try_into().unwrap()) as usize;
    Ok((0..lines.len()).map(|n| (!rejected.contains(&n)).then(|| binary[at(n)..at(n + 1)].to_vec())).collect())
}

/// Spellings that give the original bytes, by instruction length and bytes.
#[derive(Default)]
pub struct Spellings(HashMap<(u8, Vec<u8>), Option<String>>);

impl Spellings {
    fn learn(&mut self, b: &Binary, code: &Code, work: &Path) -> Result<()> {
        let mut wanted = BTreeMap::new();
        for (&o, i) in code.instructions.iter().filter(|(_, i)| !is_branch(i)) {
            let key = (b.bits, b.bytes[o..o + i.len as usize].to_vec());
            if !self.0.contains_key(&key) {
                wanted.entry(key).or_insert_with(|| spellings(i));
            }
        }
        let lines: Vec<String> = wanted.values().flatten().cloned().collect();
        if lines.is_empty() {
            return Ok(());
        }
        let mut results = assemble_lines(&lines, b.bits, work)?.into_iter();
        for (key, forms) in wanted {
            let mut found = None;
            for form in forms {
                let bytes = results.next().context("nasm output is short")?;
                if found.is_none() && bytes.as_ref() == Some(&key.1) {
                    found = Some(form);
                }
            }
            self.0.insert(key, found);
        }
        Ok(())
    }
}

/// `db` lines for data, with text kept readable.
fn data(out: &mut String, bytes: &[u8], at: usize) {
    let text = |b: u8| (0x20..0x7f).contains(&b) && b != b'"';
    let mut n = 0;
    while n < bytes.len() {
        let run = bytes[n..].iter().take_while(|&&b| text(b)).count();
        if run >= 4 {
            // Whole strings, so that they can be searched for and edited.
            let run = run.min(2048);
            let s = String::from_utf8_lossy(&bytes[n..n + run]);
            let _ = writeln!(out, "    db \"{s}\"");
            n += run;
            continue;
        }
        let zeros = bytes[n..].iter().take_while(|&&b| b == 0).count();
        if zeros >= 16 {
            let _ = writeln!(out, "    times {zeros} db 0");
            n += zeros;
            continue;
        }
        // Up to the next text or long run of zeros.
        let mut end = n + 1;
        while end < bytes.len() && end - n < 16 {
            let rest = &bytes[end..];
            if rest.iter().take(4).filter(|&&b| text(b)).count() == 4 || rest.starts_with(&[0; 16]) {
                break;
            }
            end += 1;
        }
        let list: Vec<String> = bytes[n..end].iter().map(|b| format!("{b:#04x}")).collect();
        let _ = writeln!(out, "    db {:<95} ; {:06x}", list.join(", "), at + n);
        n = end;
    }
}

fn render(
    b: &Binary,
    code: &Code,
    spellings: &Spellings,
    raw: &BTreeSet<usize>,
    heading: &str,
    probe: bool,
) -> (String, Vec<(usize, usize)>) {
    let mut out = format!("; {heading}\n; Assembles to the original, byte for byte.\nbits {}\n\n", b.bits);
    let other = code.instructions.iter().any(|(&o, i)| {
        let bytes = b.bytes[o..o + i.len as usize].to_vec();
        matches!(spellings.0.get(&(b.bits, bytes)), Some(Some(s)) if s.split(' ').next().is_some_and(|n| n.ends_with('_')))
    });
    if other {
        out += &macros(b.bits);
        out.push('\n');
    }
    let name = |o: usize| format!("{}_{o:05x}", if code.labels[&o] { "sub" } else { "loc" });
    // Which file offset each line of the source comes from.
    let mut lines = Vec::new();
    let mut o = 0;
    while o < b.bytes.len() {
        if let Some(i) = code.instructions.get(&o) {
            if let Some(&called) = code.labels.get(&o) {
                if called {
                    out.push('\n');
                }
                let _ = writeln!(out, "{}:", name(o));
            }
            let len = i.len as usize;
            let bytes = &b.bytes[o..o + len];
            let text = if raw.contains(&o) {
                None
            } else if let Some(Arg::Rel(t)) = i.args().next() {
                // A branch out of the file, or into an instruction, stays raw.
                b.offset(t).filter(|to| code.labels.contains_key(to)).map(|to| branch(i, &name(to)))
            } else {
                spellings.0.get(&(b.bits, bytes.to_vec())).cloned().flatten()
            };
            let label = if probe { format!("check_{o}:\n") } else { String::new() };
            out += &label;
            lines.push((out.matches('\n').count() + 1, o));
            match text {
                Some(t) => {
                    let _ = writeln!(out, "    {t:<40} ; {o:06x}");
                }
                None => {
                    let list: Vec<String> = bytes.iter().map(|b| format!("{b:#04x}")).collect();
                    let _ = writeln!(out, "    db {:<37} ; {o:06x}  {i}", list.join(", "));
                }
            }
            if probe {
                let _ = writeln!(out, "end_{o}:");
            }
            o += len;
        } else {
            let end = code.instructions.range(o..).next().map_or(b.bytes.len(), |(&n, _)| n);
            data(&mut out, &b.bytes[o..end], o);
            o = end;
        }
    }
    if probe {
        for o in code.instructions.keys() {
            let _ = writeln!(out, "dd check_{o}, end_{o}");
        }
    }
    (out, lines)
}

/// What a source file holds.
pub struct Summary {
    pub instructions: usize,
    pub code_bytes: usize,
}

/// Write `source`, checked to assemble back to the bytes of `b`. `work` holds
/// temporary files.
pub fn write(b: &Binary, heading: &str, source: &Path, work: &Path, spellings: &mut Spellings) -> Result<Summary> {
    fs::create_dir_all(work)?;
    let code = discover(b);
    spellings.learn(b, &code, work)?;
    let mut raw = BTreeSet::new();
    let output = work.join("check.bin");
    let check = work.join("check.asm");
    loop {
        let (text, lines) = render(b, &code, spellings, &raw, heading, true);
        fs::write(&check, &text)?;
        let out = nasm(&check, &output)?;
        let before = raw.len();
        if out.status.success() {
            let got = fs::read(&output)?;
            let table = got.len() - 8 * code.instructions.len();
            if got[..table] == *b.bytes {
                break;
            }
            let at = |n: usize| u32::from_le_bytes(got[n..n + 4].try_into().expect("four bytes")) as usize;
            let (mut wrong, mut moved) = (vec![], vec![]);
            // The table counts labels in the output, which the sections of
            // the input keep at file offsets while every length is right.
            for (n, (&o, i)) in code.instructions.iter().enumerate() {
                let (start, end) = (at(table + 8 * n), at(table + 8 * n + 4));
                let expected = &b.bytes[o..o + i.len as usize];
                if raw.contains(&o) {
                    continue;
                }
                if end - start != expected.len() || !is_branch(i) && got[start..end] != *expected {
                    wrong.push(o);
                } else if got[start..end] != *expected {
                    moved.push(o);
                }
            }
            // A branch is only at fault once nothing else is.
            raw.extend(if wrong.is_empty() { moved } else { wrong });
        } else {
            let at_line = |l: usize| lines.iter().rev().find(|x| x.0 <= l).map(|x| x.1);
            raw.extend(error_lines(&String::from_utf8_lossy(&out.stderr)).into_iter().filter_map(at_line));
        }
        if raw.len() == before {
            bail!("cannot reproduce the bytes of {heading}");
        }
    }
    let (text, _) = render(b, &code, spellings, &raw, heading, false);
    fs::write(&check, &text)?;
    let out = nasm(&check, &output)?;
    ensure!(out.status.success() && fs::read(&output)? == b.bytes, "cannot reproduce the bytes of {heading}");
    fs::write(source, text)?;
    let code_bytes = code.instructions.values().map(|i| i.len as usize).sum();
    Ok(Summary { instructions: code.instructions.len() - raw.len(), code_bytes })
}
