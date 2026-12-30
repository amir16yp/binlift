//! The decoder against NASM: assemble each line, decode it, assemble what was
//! decoded, and check that both mean the same instruction.

use lift_core::CodeSource;
use lift_x86::insn::Arg;
use lift_x86::{decode, Insn, Level, MODE_16, MODE_32, MODE_64};
use std::path::PathBuf;
use std::process::Command;

struct Bytes(u64, Vec<u8>);

impl CodeSource for Bytes {
    fn fetch8(&self, addr: u64) -> Option<u8> {
        self.1.get(addr.checked_sub(self.0)? as usize).copied()
    }
    fn fetch16(&self, addr: u64) -> Option<u16> {
        Some(u16::from_le_bytes([self.fetch8(addr)?, self.fetch8(addr + 1)?]))
    }
    fn fetch32(&self, addr: u64) -> Option<u32> {
        Some(self.fetch16(addr)? as u32 | (self.fetch16(addr + 2)? as u32) << 16)
    }
}

/// Assemble each line, returning its offset and bytes, or the line's error.
fn assemble(dir: &PathBuf, bits: u32, lines: &[String]) -> Result<Vec<(u64, Vec<u8>)>, String> {
    let (source, binary, listing) = (dir.join("a.asm"), dir.join("a.bin"), dir.join("a.lst"));
    let mut text = format!("bits {bits}\n");
    for (n, line) in lines.iter().enumerate() {
        text.push_str(&format!("l{n}: {line}\n"));
    }
    text.push_str(&format!("l{}:\n", lines.len()));
    // A table of the label offsets gives the extent of each line.
    for n in 0..=lines.len() {
        text.push_str(&format!("dd l{n}\n"));
    }
    std::fs::write(&source, text).unwrap();
    let out = Command::new("nasm")
        .args(["-f", "bin", "-w-all", "-o"])
        .arg(&binary)
        .arg("-l")
        .arg(&listing)
        .arg(&source)
        .output()
        .unwrap();
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    let image = std::fs::read(&binary).unwrap();
    let table = &image[image.len() - 4 * (lines.len() + 1)..];
    let at = |n: usize| u32::from_le_bytes(table[4 * n..][..4].try_into().unwrap()) as usize;
    Ok((0..lines.len()).map(|n| (at(n) as u64, image[at(n)..at(n + 1)].to_vec())).collect())
}

/// Our syntax in NASM's.
fn to_nasm(i: &Insn) -> String {
    let mut text = i.to_string();
    for (from, to) in [("tbyte ptr ", "tword "), ("xmmword ptr ", "oword "), ("ymmword ptr ", "yword "), (" ptr ", " ")] {
        text = text.replace(from, to);
    }
    // `seg:[x]` is written `[seg:x]`.
    for seg in ["es", "cs", "ss", "ds", "fs", "gs"] {
        text = text.replace(&format!("{seg}:["), &format!("[{seg}:"));
    }
    for n in 0..8 {
        text = text.replace(&format!("st({n})"), &format!("st{n}"));
    }
    text = text.replace(" st,", " st0,").replace(", st\u{0}", ", st0");
    if let Some(t) = text.strip_suffix(", st") {
        text = format!("{t}, st0");
    }
    text = text.replace("ljmp ", "jmp far ").replace("lcall ", "call far ").replace("jmp far 0x", "jmp 0x");
    text = text.replace("call far 0x", "call 0x");
    // An address beyond 32 bits takes a special form.
    if i.args().any(|a| matches!(a, Arg::Mem(m) if m.base.is_none() && m.disp as u64 > u32::MAX as u64)) {
        text = text.replace("qword [ds:", "[abs qword ");
    }
    if let Some(Arg::Rel(t)) = i.args().next() {
        let delta = t.wrapping_sub(i.addr) as i64;
        let mnemonic = text.split(' ').next().unwrap().to_string();
        text = format!("{mnemonic} $+({delta})");
    }
    text
}

/// What an instruction does, apart from how it was encoded.
fn meaning(i: &Insn) -> String {
    let args: Vec<Arg> = i
        .args()
        .map(|a| match a {
            Arg::Rel(t) => Arg::Rel(t.wrapping_sub(i.addr)),
            a => a,
        })
        .collect();
    format!("{} {} {args:?} {:?}", i.op.name(), i.width, i.rep)
}

fn check(mode: u8, bits: u32, source: &str) {
    let dir = std::env::temp_dir().join(format!("lift-x86-nasm-{}-{bits}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let lines: Vec<String> =
        source.lines().filter(|l| !l.is_empty() && !l.starts_with(';')).map(str::to_string).collect();
    let assembled = assemble(&dir, bits, &lines).unwrap_or_else(|e| panic!("{e}"));
    let mut failures = Vec::new();
    let mut again = Vec::new();
    let mut decoded = Vec::new();
    for (line, (at, bytes)) in lines.iter().zip(&assembled) {
        let code = Bytes(*at, bytes.clone());
        match decode(Level::Skylake, &code, *at, mode) {
            Some(i) if i.len as usize == bytes.len() && i.op != lift_x86::insn::Op::Undefined => {
                again.push(to_nasm(&i));
                decoded.push((line, bytes, i));
            }
            i => failures.push(format!("{line}: {bytes:02x?} decoded as {:?}", i.map(|i| (i.len, i.to_string())))),
        }
    }
    match assemble(&dir, bits, &again) {
        Err(e) => {
            for l in e.lines().take(40) {
                let number: usize = l.split(':').find_map(|p| p.parse().ok()).unwrap_or(2);
                let text = again.get(number.wrapping_sub(2)).map(String::as_str).unwrap_or("?");
                failures.push(format!("{text}: {}", l.rsplit(':').next().unwrap_or(l)));
            }
        }
        Ok(back) => {
            for (((line, bytes, first), text), (at, other)) in decoded.iter().zip(&again).zip(back) {
                let second = decode(Level::Skylake, &Bytes(at, other.clone()), at, mode);
                if second.map(|s| meaning(&s)) != Some(meaning(first)) {
                    failures.push(format!("{line}: {bytes:02x?} read as `{text}`, which is {other:02x?}"));
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failures.is_empty(), "{bits}-bit, {} failures:\n{}", failures.len(), failures.join("\n"));
}

/// The additions since SSE3, shared with the CPU comparison.
fn modern(bits: u32) -> String {
    let all = include_str!("cpu/instructions.asm");
    let from = all.find("; Bit manipulation").expect("the section of additions");
    let to = all.find("; Edge forms").unwrap_or(all.len());
    let lines = all[from..to].lines().chain(include_str!("asm/modern.asm").lines());
    lines
        .filter_map(|l| {
            if bits == 64 {
                let l = l.replace("[ebx]", "[rbx]");
                // These take a 64-bit register here.
                let l = if l.starts_with("inv") { l.replace("eax", "rax") } else { l };
                return Some(l + "\n");
            }
            let l = l.replace("rsi", "esi").replace("rdi", "edi");
            let long = l.split(|c: char| !c.is_ascii_alphanumeric()).any(|word| {
                let digits = |p: &str| word.strip_prefix(p).and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| n >= 8);
                matches!(word, "rax" | "rbx" | "rcx" | "rdx") || digits("r") || digits("xmm") || digits("ymm")
                    || word.starts_with('r') && word.ends_with('d') && digits_of(word)
            });
            (!long).then(|| l + "\n")
        })
        .collect()
}

/// Whether a word like `r8d` names a register only 64-bit mode has.
fn digits_of(word: &str) -> bool {
    word[1..word.len() - 1].parse::<u8>().is_ok_and(|n| n >= 8)
}

fn missing() -> bool {
    let missing = Command::new("nasm").arg("-v").output().is_err();
    if missing {
        eprintln!("nasm not found, skipping");
    }
    missing
}

#[test]
fn sixteen_bit() {
    if !missing() {
        let old = concat!(include_str!("asm/common.asm"), include_str!("asm/legacy.asm"));
        check(MODE_16, 16, &(old.to_string() + &modern(16)));
    }
}

#[test]
fn thirty_two_bit() {
    if !missing() {
        let old = concat!(include_str!("asm/common.asm"), include_str!("asm/legacy.asm"));
        check(MODE_32, 32, &(old.to_string() + &modern(32)));
    }
}

#[test]
fn sixty_four_bit() {
    if !missing() {
        // 16-bit addressing and a few instructions do not exist here.
        let common: String = include_str!("asm/common.asm")
            .lines()
            .filter(|l| !["lds ", "les "].iter().any(|p| l.starts_with(p)))
            .map(|l| {
                let l = l.replace("bx+si", "rbx+rsi").replace("bp+si", "rbp+rsi").replace("bx+di", "rbx+rdi");
                let l = l.replace("[bx", "[rbx").replace("[si", "[rsi").replace("[di", "[rdi").replace("[bp", "[rbp");
                let l = l.replace(":bx", ":rbx").replace(":bp", ":rbp");
                let l = l.replace("push ax", "push rax").replace("pop bx", "pop rbx").replace("jmp ax", "jmp rax");
                let l = l.replace("push word [rbx]", "push qword [rbx]").replace("pop word [rsi]", "pop qword [rsi]");
                let l = l.replace("call word [rbx]", "call [rbx]").replace("push word 0x1234", "push 0x1234");
                let l = l.replace("push ax", "push rax");
                let l = l.replace("mov cr0, eax", "mov cr0, rax").replace("mov eax, cr3", "mov rax, cr3");
                let l = l.replace("mov dr7, eax", "mov dr7, rax").replace("mov eax, dr0", "mov rax, dr0");
                l + "\n"
            })
            .collect();
        check(MODE_64, 64, &(common + include_str!("asm/long.asm") + &modern(64)));
    }
}
