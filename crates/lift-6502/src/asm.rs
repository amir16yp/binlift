//! A small two-pass assembler, for tests and built-in firmware.
//!
//! ```text
//! name = $2000        ; constant
//!     .org $8000      ; also starts output there, padding with zeros
//! loop: lda name+1,x
//!     bne loop
//!     .byte 1, <loop, "text"
//!     .word loop
//!     .res 16, $ff    ; count, value
//! ```
//!
//! Expressions are terms joined by `+` and `-`; a leading `<` or `>` takes the
//! low or high byte of the whole. An operand is a zero page address if its value
//! is below 256 and already known when it is first seen. Undocumented
//! instructions are available by the names in [`crate::opcode::Op`].

use crate::opcode::Mode;
use crate::{Mos6502, MOS6502};
use std::collections::HashMap;

type Symbols = HashMap<String, i64>;

/// `None` if a symbol is not defined yet.
fn eval(e: &str, symbols: &Symbols, pc: i64) -> Result<Option<i64>, String> {
    let e = e.trim();
    if let Some(r) = e.strip_prefix('<') {
        return Ok(eval(r, symbols, pc)?.map(|v| v & 0xff));
    }
    if let Some(r) = e.strip_prefix('>') {
        return Ok(eval(r, symbols, pc)?.map(|v| v >> 8 & 0xff));
    }
    let mut sum = Some(0);
    let mut rest = e;
    let mut sign = 1;
    loop {
        let end = rest.find(['+', '-']).unwrap_or(rest.len());
        let term = rest[..end].trim();
        let number = |s: &str, radix| i64::from_str_radix(s, radix).map_err(|_| format!("bad number {term:?}"));
        let v = if let Some(h) = term.strip_prefix('$') {
            Some(number(h, 16)?)
        } else if let Some(b) = term.strip_prefix('%') {
            Some(number(b, 2)?)
        } else if term == "*" {
            Some(pc)
        } else if term.starts_with(|c: char| c.is_ascii_digit()) {
            Some(number(term, 10)?)
        } else if term.is_empty() {
            return Err(format!("missing value in {e:?}"));
        } else {
            symbols.get(term).copied()
        };
        sum = sum.zip(v).map(|(s, v)| s + sign * v);
        let Some(op) = rest[end..].chars().next() else { return Ok(sum) };
        sign = if op == '+' { 1 } else { -1 };
        rest = &rest[end + 1..];
    }
}

/// Split off an addressing mode; `wide` prefers 16-bit addresses.
fn operand(text: &str, wide: impl Fn(&str) -> bool) -> (Vec<Mode>, String) {
    let t: String = text.split_whitespace().collect();
    let l = t.to_lowercase();
    let cut = |a: usize, b: usize| t[a..t.len() - b].to_string();
    if t.is_empty() {
        (vec![Mode::Imp, Mode::Acc], t)
    } else if l == "a" {
        (vec![Mode::Acc], t)
    } else if t.starts_with('#') {
        (vec![Mode::Imm], cut(1, 0))
    } else if l.starts_with('(') && l.ends_with(",x)") {
        (vec![Mode::Izx, Mode::Iax], cut(1, 3))
    } else if l.starts_with('(') && l.ends_with("),y") {
        (vec![Mode::Izy], cut(1, 3))
    } else if l.starts_with('(') && l.ends_with(')') {
        (vec![Mode::Izp, Mode::Ind], cut(1, 1))
    } else {
        let (short, long, e) = if l.ends_with(",x") {
            (Mode::Zpx, Mode::Abx, cut(0, 2))
        } else if l.ends_with(",y") {
            (Mode::Zpy, Mode::Aby, cut(0, 2))
        } else {
            (Mode::Zp, Mode::Abs, t)
        };
        (if wide(&e) { vec![Mode::Rel, long] } else { vec![Mode::Rel, short, long] }, e)
    }
}

fn find(cpu: &Mos6502, name: &str, modes: &[Mode]) -> Option<(u8, Mode)> {
    let ok = |n: u8, m: Mode| cpu.table[n as usize].1 == m && cpu.mnemonic(n) == name;
    let search = |m: Mode, official: bool| (0..=255).find(|&n| ok(n, m) && (!official || cpu.is_official(n)));
    modes.iter().find_map(|&m| search(m, true).or_else(|| search(m, false)).map(|n| (n, m)))
}

/// The mode of `TST`, given that of its second operand.
fn after_immediate(m: Mode) -> Option<Mode> {
    Some(match m {
        Mode::Zp => Mode::ImmZp,
        Mode::Zpx => Mode::ImmZpx,
        Mode::Abs => Mode::ImmAbs,
        Mode::Abx => Mode::ImmAbx,
        _ => return None,
    })
}

/// Split at commas outside of quotes.
fn list(s: &str) -> Vec<&str> {
    let mut quoted = false;
    s.split(|c| {
        quoted ^= c == '"';
        c == ',' && !quoted
    })
    .map(str::trim)
    .collect()
}

/// Returns the address of the first byte, the bytes, and all symbols.
pub fn assemble(source: &str) -> Result<(u16, Vec<u8>, Symbols), String> {
    assemble_for(&MOS6502, source)
}

/// [`assemble`] for another member of the family.
pub fn assemble_for(cpu: &Mos6502, source: &str) -> Result<(u16, Vec<u8>, Symbols), String> {
    let mut symbols = Symbols::new();
    // Instructions decided to use 16-bit addresses must do so in both passes.
    let mut wide_lines = std::collections::HashSet::new();
    for pass in 0..2 {
        let mut start = None;
        let mut out: Vec<u8> = Vec::new();
        for (number, line) in source.lines().enumerate() {
            let fail = |e: String| format!("line {}: {e}: {}", number + 1, line.trim());
            let mut code = line.split(';').next().unwrap().trim();
            let pc = start.unwrap_or(0) + out.len() as i64;
            if let Some((name, value)) = code.split_once('=') {
                let v = eval(value, &symbols, pc).map_err(fail)?;
                symbols.insert(name.trim().into(), v.ok_or_else(|| fail("undefined symbol".into()))?);
                continue;
            }
            if let Some((name, rest)) = code.split_once(':').filter(|(n, _)| !n.contains([' ', '"'])) {
                if symbols.insert(name.into(), pc).is_some_and(|old| pass == 0 || old != pc) {
                    return Err(fail("symbol defined twice".into()));
                }
                code = rest.trim();
            }
            if code.is_empty() {
                continue;
            }
            let value = |e: &str| match eval(e, &symbols, pc).map_err(fail)? {
                None if pass == 1 => Err(fail(format!("undefined symbol in {e:?}"))),
                v => Ok(v.unwrap_or(0)),
            };
            let (name, args) = code.split_once(char::is_whitespace).unwrap_or((code, ""));
            match name {
                ".org" => {
                    let to = value(args)?;
                    let from = *start.get_or_insert(to);
                    let len = usize::try_from(to - from).ok().filter(|l| *l >= out.len());
                    out.resize(len.ok_or_else(|| fail("cannot move backwards".into()))?, 0);
                }
                ".byte" => {
                    for e in list(args) {
                        match e.strip_prefix('"').and_then(|e| e.strip_suffix('"')) {
                            Some(text) => out.extend(text.bytes()),
                            None => out.push(value(e)? as u8),
                        }
                    }
                }
                ".word" => {
                    for e in list(args) {
                        out.extend((value(e)? as u16).to_le_bytes());
                    }
                }
                ".res" => {
                    let a = list(args);
                    let fill = a.get(1).map_or(Ok(0), |e| value(e))? as u8;
                    out.resize(out.len() + value(a[0])? as usize, fill);
                }
                _ => {
                    let name = &name.to_lowercase();
                    let unknown = || fail("no such instruction or addressing mode".into());
                    let relative = |e: &str, size: i64| {
                        let d = value(e)? - pc - size;
                        if pass == 1 && !(-128..128).contains(&d) {
                            return Err(fail("branch out of range".into()));
                        }
                        Ok(d as u8)
                    };
                    // Instructions with several operands.
                    let parts = list(args);
                    if let ([from, to, len], Some((opcode, _))) = (&parts[..], find(cpu, name, &[Mode::Blk])) {
                        out.push(opcode);
                        for e in [from, to, len] {
                            out.extend((value(e)? as u16).to_le_bytes());
                        }
                        continue;
                    }
                    if let ([zp, to], Some((opcode, _))) = (&parts[..], find(cpu, name, &[Mode::Zpr])) {
                        out.extend([opcode, value(zp)? as u8, relative(to, 3)?]);
                        continue;
                    }
                    let (first, args) = match args.split_once(',') {
                        Some((i, rest)) if i.starts_with('#') => (Some(&i[1..]), rest),
                        _ => (None, args),
                    };
                    let is_wide = |e: &str| !matches!(eval(e, &symbols, pc), Ok(Some(0..=0xff)));
                    if pass == 0 && is_wide(&operand(args, |_| true).1) {
                        wide_lines.insert(number);
                    }
                    let (mut modes, e) = operand(args, |_| wide_lines.contains(&number));
                    if first.is_some() {
                        modes = modes.into_iter().filter_map(after_immediate).collect();
                    }
                    let (opcode, mode) = find(cpu, name, &modes).ok_or_else(unknown)?;
                    out.push(opcode);
                    if let Some(i) = first {
                        out.push(value(i)? as u8);
                    }
                    match mode {
                        Mode::Imp | Mode::Acc => {}
                        Mode::Rel => out.push(relative(&e, 2)?),
                        Mode::ImmZp | Mode::ImmZpx => out.push(value(&e)? as u8),
                        m if m.operand_bytes() == 1 => out.push(value(&e)? as u8),
                        _ => out.extend((value(&e)? as u16).to_le_bytes()),
                    }
                }
            }
        }
        if pass == 1 {
            return Ok((start.unwrap_or(0) as u16, out, symbols));
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assembles() {
        let (at, code, symbols) = assemble(
            r#"
            zp = $10
                .org $8000
            top: lda #<data
                sta zp+1,x
                sta zp,y        ; there is no zero page form
                jmp (vec)
                lsr
                bne top
            data: .byte 1, "a,b", >data
                .org $8014
            vec: .word top-1
                .res 2, $ff
            "#,
        )
        .unwrap();
        assert_eq!(at, 0x8000);
        assert_eq!(symbols["data"], 0x800d);
        let expected = [
            0xa9, 0x0d, 0x95, 0x11, 0x99, 0x10, 0x00, 0x6c, 0x14, 0x80, 0x4a, 0xd0, 0xf3, 1, b'a', b',', b'b', 0x80, 0,
            0, 0xff, 0x7f, 0xff, 0xff,
        ];
        assert_eq!(code, expected);
        assert!(assemble("lda nowhere").is_err());
        assert!(assemble("x: x:").is_err());
        assert!(assemble("sta #1").is_err());
    }
}
