//! A small assembler for test programs, in Zilog's syntax.
//!
//! Besides instructions there are labels (`name:`), constants (`name = value`),
//! `bank N`, `org ADDRESS`, `db`, `dw` and `ds COUNT[, BYTE]`. Numbers are
//! decimal, `$` hex or `%` binary, and can be added and subtracted. `<` and `>`
//! take the low and high byte.
//!
//! Banks are 16 KB. The first is at `$0000`, the second at `$4000` and all
//! others at `$8000`.

use crate::text::{bits, extended, operand_bytes, template};
use std::collections::HashMap;

/// An instruction form: its text, and the bytes before and after the operands.
struct Form {
    text: String,
    head: Vec<u8>,
    tail: Vec<u8>,
}

fn forms() -> Vec<Form> {
    let mut all = vec![];
    let mut add = |t: String, head: &[u8], tail: &[u8]| {
        all.push(Form { text: squeeze(&t), head: head.to_vec(), tail: tail.to_vec() });
    };
    for op in 0..=255u8 {
        if let Some(t) = template(op, None) {
            add(t, &[op], &[]);
        }
        add(bits(op, None), &[0xcb, op], &[]);
        if let Some(t) = extended(op) {
            add(t, &[0xed, op], &[]);
        }
        for (prefix, name) in [(0xdd, "ix"), (0xfd, "iy")] {
            if let Some(t) = template(op, Some(name)) {
                add(t, &[prefix, op], &[]);
            }
            // Eight codes test a bit of memory; the sixth is the usual one.
            if !(0x40..0x80).contains(&op) || op & 7 == 6 {
                add(bits(op, Some(name)), &[prefix, 0xcb], &[op]);
            }
        }
    }
    // The most literal forms first: `ld a,(…)` is not `ld a,{n}`. Where an
    // instruction has several codes, the first one is meant.
    all.sort_by_key(|f| (f.text.matches('{').count(), usize::MAX - f.text.len()));
    all
}

/// A ROM of at least 32 KB, and the labels with their CPU addresses.
pub fn assemble(source: &str) -> Result<(Vec<u8>, HashMap<String, u16>), String> {
    let forms = forms();
    let mut labels = HashMap::new();
    // The first pass only finds the labels.
    for pass in 0..2 {
        let mut rom = vec![0; 0x8000];
        let mut at = 0usize;
        for (number, line) in source.lines().enumerate() {
            let fail = |what: &str| format!("line {}: {what}: {}", number + 1, line.trim());
            let mut line = line.split(';').next().unwrap_or("").trim();
            let cpu = |at: usize| (if at < 0x8000 { at } else { 0x8000 | at & 0x3fff }) as u16;
            if let Some((name, rest)) = line.split_once(':') {
                if labels.insert(name.trim().to_lowercase(), cpu(at)).is_some() && pass == 0 {
                    return Err(fail("label defined twice"));
                }
                line = rest.trim();
            }
            if line.is_empty() {
                continue;
            }
            let value = |e: &str| match evaluate(&squeeze(e), &labels) {
                Some(v) => Ok(v),
                None if pass == 0 => Ok(0),
                None => Err(fail("unknown value")),
            };
            if let Some((name, v)) = line.split_once('=') {
                let v = value(v)?;
                labels.insert(name.trim().to_lowercase(), v as u16);
                continue;
            }
            let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            let mut bytes = vec![];
            match word.to_lowercase().as_str() {
                "bank" => at = value(rest)? as usize * 0x4000,
                "org" => {
                    let a = value(rest)? as usize;
                    at = if at < 0x8000 { a } else { (at & !0x3fff) | (a & 0x3fff) };
                }
                "db" => {
                    for e in rest.split(',') {
                        bytes.push(value(e)? as u8);
                    }
                }
                "dw" => {
                    for e in rest.split(',') {
                        bytes.extend((value(e)? as u16).to_le_bytes());
                    }
                }
                "ds" => {
                    let (n, fill) = rest.split_once(',').unwrap_or((rest, "0"));
                    bytes = vec![value(fill)? as u8; value(n)? as usize];
                }
                _ => {
                    // `ix-2` is `ix+-2`.
                    let text = squeeze(line).replace("ix-", "ix+-").replace("iy-", "iy+-");
                    let here = cpu(at);
                    let found = forms.iter().find_map(|form| {
                        encode(form, &text, here, &|e| {
                            // Labels further down are not known in the first pass.
                            let later = |e: &str| e.split(['+', '-']).any(is_name);
                            evaluate(e, &labels).or_else(|| (pass == 0 && later(e)).then_some(here as i64))
                        })
                    });
                    bytes = found.ok_or_else(|| fail("no such instruction"))?;
                }
            }
            if !bytes.is_empty() {
                let end = at + bytes.len();
                if end > rom.len() {
                    rom.resize(end.next_multiple_of(0x4000), 0);
                }
                rom[at..end].copy_from_slice(&bytes);
                at = end;
            }
        }
        if pass == 1 {
            return Ok((rom, labels));
        }
    }
    unreachable!()
}

fn squeeze(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase()
}

/// Whether `e` could be a label that is yet to be defined.
fn is_name(e: &str) -> bool {
    let reserved = [
        "a", "b", "c", "d", "e", "h", "l", "i", "r", "af", "bc", "de", "hl", "sp", "ix", "iy", "ixh", "ixl", "iyh",
        "iyl", "z", "nz", "nc", "po", "pe", "p", "m",
    ];
    !reserved.contains(&e)
        && e.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && e.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn evaluate(e: &str, labels: &HashMap<String, u16>) -> Option<i64> {
    if let Some(rest) = e.strip_prefix('<') {
        return Some(evaluate(rest, labels)? & 0xff);
    }
    if let Some(rest) = e.strip_prefix('>') {
        return Some(evaluate(rest, labels)? >> 8 & 0xff);
    }
    if let Some(n) = e.rfind(['+', '-']).filter(|&n| n > 0) {
        let (a, b) = (evaluate(&e[..n], labels)?, evaluate(&e[n + 1..], labels)?);
        return Some(if e.as_bytes()[n] == b'+' { a + b } else { a - b });
    }
    if let Some(rest) = e.strip_prefix('-') {
        return Some(-evaluate(rest, labels)?);
    }
    if let Some(h) = e.strip_prefix('$') {
        i64::from_str_radix(h, 16).ok()
    } else if let Some(b) = e.strip_prefix('%') {
        i64::from_str_radix(b, 2).ok()
    } else {
        e.parse().ok().or_else(|| labels.get(e).map(|&v| v as i64))
    }
}

/// The bytes of `text`, if it is of the given form.
fn encode(form: &Form, text: &str, here: u16, value: &dyn Fn(&str) -> Option<i64>) -> Option<Vec<u8>> {
    let mut out = form.head.clone();
    let mut pattern = form.text.as_str();
    let mut text = text;
    let length = form.head.len() + form.tail.len() + operand_bytes(&form.text) as usize;
    while let Some(open) = pattern.find('{') {
        let close = pattern.find('}')?;
        text = text.strip_prefix(&pattern[..open])?;
        let hole = &pattern[open + 1..close];
        pattern = &pattern[close + 1..];
        // The operand ends where the literal text before the next hole begins.
        let literal = &pattern[..pattern.find('{').unwrap_or(pattern.len())];
        let end =
            if literal.len() == pattern.len() { text.len().checked_sub(literal.len())? } else { text.find(literal)? };
        let v = value(text.get(..end)?)?;
        text = &text[end..];
        match hole {
            "nn" => out.extend((v as u16).to_le_bytes()),
            "r" => out.push(i8::try_from(v - (here as i64 + length as i64)).ok()? as u8),
            "d" => out.push(i8::try_from(v).ok()? as u8),
            _ => out.push((-128..256).contains(&v).then_some(v as u8)?),
        }
    }
    (text == pattern).then(|| {
        out.extend(&form.tail);
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assembles() {
        let source = "
            port = $bf
            org $100
            start: ld a,<start      ; low byte
                   ld (ix-2),a
                   out (port),a
                   jr nz,start
                   ld (iy+3),$7f
                   bit 7,(ix+1)
                   ex af,af'
                   add a,(hl)
                   sub 5
                   ld hl,(start)
            bank 2
            there: dw there,start
        ";
        let (rom, labels) = assemble(source).unwrap();
        assert_eq!(
            rom[0x100..0x119],
            [
                0x3e, 0, 0xdd, 0x77, 0xfe, 0xd3, 0xbf, 0x20, 0xf7, 0xfd, 0x36, 3, 0x7f, 0xdd, 0xcb, 1, 0x7e, 8, 0x86,
                0xd6, 5, 0x2a, 0, 1, 0
            ]
        );
        assert_eq!(rom[0x8000..0x8004], [0, 0x80, 0, 1]);
        assert_eq!(labels["there"], 0x8000);
        assert!(assemble("ld a,nowhere").is_err());
        assert!(assemble("frob").is_err());
    }
}
