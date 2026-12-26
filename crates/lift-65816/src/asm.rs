//! A small assembler for the 65C816, for test programs and firmware.
//!
//! ```text
//! .org $8000          ; where the following code runs
//! .a16  .i8           ; how wide immediates are (rep and sep are not followed)
//! name = $12
//! loop:  lda $2100    ; dp, abs or long by the number of digits (2, 4, 6)
//!        sta table,x  ; labels are absolute, `>label` is long, `<label` direct
//!        lda #<label  ; in immediates: low byte, high byte, `^` the bank
//!        bne loop
//! .db 1, 2   .dw $1234, loop   .dl label   .fill 16, 0
//! ```

use crate::opcode::{Mode, Op, TABLE};
use std::collections::HashMap;

/// Assemble a program. Returns the address of the first `.org` and the bytes;
/// later ones may only move forward, filling the gap with zeros.
pub fn assemble(source: &str) -> Result<(u32, Vec<u8>), String> {
    let mut labels = HashMap::new();
    // The first pass places the labels, the second resolves them.
    pass(source, &mut labels, false)?;
    pass(source, &mut labels, true)
}

struct Value {
    v: i64,
    /// Bytes it was written with: what kind of address it is.
    size: usize,
}

fn value(s: &str, labels: &HashMap<String, i64>, last: bool) -> Result<Value, String> {
    let s = s.trim();
    // Sums and differences.
    if let Some(at) = s.char_indices().skip(1).filter(|(_, c)| matches!(c, '+' | '-')).map(|(n, _)| n).last() {
        let (a, b) = (value(&s[..at], labels, last)?, value(&s[at + 1..], labels, last)?);
        let v = if s.as_bytes()[at] == b'+' { a.v + b.v } else { a.v - b.v };
        return Ok(Value { v, size: a.size });
    }
    let number = |text: &str, radix, digits: usize| {
        let v = i64::from_str_radix(text, radix).map_err(|_| format!("bad number {s:?}"))?;
        Ok(Value { v, size: digits.clamp(1, 3) })
    };
    if let Some(h) = s.strip_prefix('$') {
        return number(h, 16, h.len().div_ceil(2));
    }
    if let Some(b) = s.strip_prefix('%') {
        return number(b, 2, b.len().div_ceil(8));
    }
    if s.starts_with(|c: char| c.is_ascii_digit()) {
        let v = number(s, 10, 1)?;
        let size = if v.v > 0xffff { 3 } else if v.v > 0xff { 2 } else { 1 };
        return Ok(Value { v: v.v, size });
    }
    match labels.get(s) {
        Some(&v) => Ok(Value { v, size: 2 }),
        None if !last => Ok(Value { v: 0, size: 2 }),
        None => Err(format!("unknown name {s:?}")),
    }
}

/// An expression with `<`, `>` or `^` to take a part of it.
fn immediate(s: &str, labels: &HashMap<String, i64>, last: bool) -> Result<i64, String> {
    let (shift, rest) = match s.as_bytes().first() {
        Some(b'<') => (0, &s[1..]),
        Some(b'>') => (8, &s[1..]),
        Some(b'^') => (16, &s[1..]),
        _ => return Ok(value(s, labels, last)?.v),
    };
    Ok(value(rest, labels, last)?.v >> shift & 0xff)
}

fn pass(source: &str, labels: &mut HashMap<String, i64>, last: bool) -> Result<(u32, Vec<u8>), String> {
    let mut out = Vec::new();
    let mut origin = None;
    let (mut m8, mut x8) = (true, true);
    for (number, line) in source.lines().enumerate() {
        let fail = |e: String| format!("line {}: {e}", number + 1);
        let mut line = line.split(';').next().unwrap().trim();
        let pc = origin.unwrap_or(0) as i64 + out.len() as i64;
        if let Some((name, rest)) = line.split_once(':') {
            if !name.contains(char::is_whitespace) {
                labels.insert(name.into(), pc);
                line = rest.trim();
            }
        }
        if let Some((name, v)) = line.split_once('=') {
            let v = value(v, labels, last).map_err(fail)?.v;
            labels.insert(name.trim().into(), v);
            continue;
        }
        if line.is_empty() {
            continue;
        }
        let (word, operand) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let operand: String = operand.chars().filter(|c| !c.is_whitespace()).collect();
        let pc = origin.unwrap_or(0) as i64 + out.len() as i64;
        let emit = |out: &mut Vec<u8>, v: i64, bytes: usize| out.extend((0..bytes).map(|n| (v >> (8 * n)) as u8));
        match word {
            ".a8" => m8 = true,
            ".a16" => m8 = false,
            ".i8" => x8 = true,
            ".i16" => x8 = false,
            ".org" => {
                let to = value(&operand, labels, last).map_err(fail)?.v;
                match origin {
                    None => origin = Some(to as u32),
                    Some(o) => {
                        let at = to - o as i64;
                        if at < out.len() as i64 {
                            return Err(fail(format!(".org {to:#x} goes backwards")));
                        }
                        out.resize(at as usize, 0);
                    }
                }
            }
            ".db" | ".dw" | ".dl" => {
                let size = match word {
                    ".db" => 1,
                    ".dw" => 2,
                    _ => 3,
                };
                for item in operand.split(',') {
                    let v = immediate(item, labels, last).map_err(fail)?;
                    emit(&mut out, v, size);
                }
            }
            ".fill" => {
                let (n, v) = operand.split_once(',').unwrap_or((&operand, "0"));
                let n = value(n, labels, last).map_err(fail)?.v;
                let v = value(v, labels, last).map_err(fail)?.v;
                out.resize(out.len() + n as usize, v as u8);
            }
            _ => {
                let op = Op::ALL.iter().copied().find(|o| o.name() == word);
                let op = op.ok_or_else(|| fail(format!("unknown instruction {word:?}")))?;
                let find = |mode| TABLE.iter().position(|&e| e == (op, mode));
                let (opcode, mode, v) = encode(op, &operand, find, labels, last, pc, (m8, x8)).map_err(fail)?;
                out.push(opcode as u8);
                emit(&mut out, v, mode.operand_bytes(m8, x8) as usize);
            }
        }
    }
    Ok((origin.unwrap_or(0), out))
}

/// The opcode, addressing mode and operand value of an instruction.
fn encode(
    op: Op,
    operand: &str,
    find: impl Fn(Mode) -> Option<usize>,
    labels: &HashMap<String, i64>,
    last: bool,
    pc: i64,
    (m8, x8): (bool, bool),
) -> Result<(usize, Mode, i64), String> {
    use Mode as M;
    let pick = |mode: Mode, v: i64| {
        find(mode).map(|o| (o, mode, v)).ok_or_else(|| format!("{} cannot take {operand:?}", op.name()))
    };
    let get = |s: &str| value(s, labels, last);
    if operand.is_empty() || operand == "a" {
        return match find(M::Acc) {
            Some(o) => Ok((o, M::Acc, 0)),
            None => pick(M::Imp, 0),
        };
    }
    if matches!(op, Op::Mvn | Op::Mvp) {
        // Written source first, stored destination first.
        let (from, to) = operand.split_once(',').ok_or("two banks expected")?;
        return pick(M::Move, get(to)?.v | get(from)?.v << 8);
    }
    if let Some(s) = operand.strip_prefix('#') {
        let v = immediate(s, labels, last)?;
        let mode = [M::Imm8, M::ImmM, M::ImmX].into_iter().find(|&m| find(m).is_some());
        let mode = mode.ok_or_else(|| format!("{} has no immediate form", op.name()))?;
        let bytes = mode.operand_bytes(m8, x8);
        if last && !(-0x8000..1 << (8 * bytes)).contains(&v) {
            return Err(format!("{v:#x} does not fit"));
        }
        return pick(mode, v);
    }
    // Branches.
    for (mode, bytes) in [(M::Rel, 1), (M::Rell, 2)] {
        if find(mode).is_some() {
            let target = get(operand)?.v;
            let off = (target - (pc + 1 + bytes)) as i16;
            if last && bytes == 1 && i8::try_from(off).is_err() {
                return Err(format!("branch to {operand} is out of range"));
            }
            return pick(mode, off as u16 as i64);
        }
    }
    if let Some(inner) = operand.strip_prefix('[') {
        if let Some(a) = inner.strip_suffix("],y") {
            return pick(M::Indly, get(a)?.v);
        }
        let v = get(inner.strip_suffix(']').ok_or("missing ]")?)?;
        return if find(M::AbsIndl).is_some() { pick(M::AbsIndl, v.v) } else { pick(M::Indl, v.v) };
    }
    if let Some(inner) = operand.strip_prefix('(') {
        if let Some(a) = inner.strip_suffix(",s),y") {
            return pick(M::Sry, get(a)?.v);
        }
        if let Some(a) = inner.strip_suffix(",x)") {
            let v = get(a)?.v;
            return if find(M::AbsIndx).is_some() { pick(M::AbsIndx, v) } else { pick(M::Izx, v) };
        }
        if let Some(a) = inner.strip_suffix("),y") {
            return pick(M::Izy, get(a)?.v);
        }
        let v = get(inner.strip_suffix(')').ok_or("missing )")?)?.v;
        if find(M::AbsInd).is_some() {
            return pick(M::AbsInd, v);
        }
        return if op == Op::Pei { pick(M::Dp, v) } else { pick(M::Ind, v) };
    }
    let (address, index) = operand.split_once(',').unwrap_or((operand, ""));
    let (forced, address) = match address.as_bytes().first() {
        Some(b'<') => (Some(1), &address[1..]),
        Some(b'>') => (Some(3), &address[1..]),
        _ => (None, address),
    };
    let v = get(address)?;
    let size = forced.unwrap_or(v.size);
    let modes: &[Mode] = match index {
        "" => &[M::Dp, M::Abs, M::Long],
        "x" => &[M::Dpx, M::Abx, M::Longx],
        "y" => &[M::Dpy, M::Aby],
        "s" => return pick(M::Sr, v.v),
        _ => return Err(format!("unknown index {index:?}")),
    };
    // The size as written, or else the next one up or down that there is.
    let from = (size - 1).min(modes.len() - 1);
    let mode = (from..modes.len()).chain((0..from).rev()).map(|n| modes[n]).find(|&m| find(m).is_some());
    pick(mode.ok_or_else(|| format!("{} cannot take {operand:?}", op.name()))?, v.v)
}
