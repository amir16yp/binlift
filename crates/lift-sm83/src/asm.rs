//! A small assembler for test programs, in the syntax of RGBDS.
//!
//! Besides instructions there are labels (`name:`), constants (`name = value`),
//! `bank N`, `org ADDRESS`, `db`, `dw` and `ds COUNT[, BYTE]`. Numbers are
//! decimal, `$` hex or `%` binary, and can be added and subtracted. `<` and `>`
//! take the low and high byte.

use crate::text::{prefixed, template};
use std::collections::HashMap;

/// A ROM of at least 32 KB, and the labels with their CPU addresses.
pub fn assemble(source: &str) -> Result<(Vec<u8>, HashMap<String, u16>), String> {
    let mut forms: Vec<(String, Vec<u8>)> = vec![];
    for op in 0..=255u8 {
        if let Some(t) = template(op) {
            forms.push((squeeze(&t), vec![op]));
        }
        forms.push((squeeze(&prefixed(op)), vec![0xcb, op]));
    }
    // Forms without operands first: `ld a, b` is not `ld a, {n}`.
    forms.sort_by_key(|f| f.0.contains('{'));

    let mut labels = HashMap::new();
    // The first pass only finds the labels.
    for pass in 0..2 {
        let mut rom = vec![0; 0x8000];
        let (mut bank, mut at) = (0usize, 0usize);
        for (number, line) in source.lines().enumerate() {
            let fail = |what: &str| format!("line {}: {what}: {}", number + 1, line.trim());
            let mut line = line.split(';').next().unwrap_or("").trim();
            let cpu = |at: usize| if at < 0x4000 { at as u16 } else { 0x4000 | (at & 0x3fff) as u16 };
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
                "bank" => {
                    bank = value(rest)? as usize;
                    at = bank * 0x4000;
                }
                "org" => {
                    let a = value(rest)? as usize;
                    at = if bank == 0 { a } else { bank * 0x4000 + (a & 0x3fff) };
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
                    // `sp-2` is `sp+-2`.
                    let text = squeeze(line).replace("sp-", "sp+-");
                    let here = cpu(at);
                    let found = forms.iter().find_map(|(form, code)| {
                        encode(form, code, &text, here, &|e| {
                            evaluate(e, &labels).or_else(|| (pass == 0 && is_name(e)).then_some(here as i64))
                        })
                    });
                    bytes = found.ok_or_else(|| fail("no such instruction"))?;
                    if bytes == [0x10] {
                        bytes.push(0);
                    }
                }
            }
            if !bytes.is_empty() {
                let end = at + bytes.len();
                if end > rom.len() {
                    rom.resize(end.next_multiple_of(0x8000), 0);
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
    let reserved = ["a", "b", "c", "d", "e", "h", "l", "af", "bc", "de", "hl", "sp", "z", "nz", "nc"];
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
fn encode(form: &str, code: &[u8], text: &str, here: u16, value: &dyn Fn(&str) -> Option<i64>) -> Option<Vec<u8>> {
    let mut out = code.to_vec();
    let Some(open) = form.find('{') else {
        return (form == text).then_some(out);
    };
    let close = form.find('}')?;
    let operand = text.strip_prefix(&form[..open])?.strip_suffix(&form[close + 1..])?;
    let v = value(operand)?;
    match &form[open + 1..close] {
        "nn" => out.extend((v as u16).to_le_bytes()),
        "r" => out.push(i8::try_from(v - (here as i64 + 2)).ok()? as u8),
        "s" => out.push(i8::try_from(v).ok()? as u8),
        "h" => out.push(matches!(v, 0..=0xff | 0xff00..=0xffff).then_some(v as u8)?),
        _ => out.push((-128..256).contains(&v).then_some(v as u8)?),
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assembles() {
        let source = "
            port = $ff40
            org $100
            start: ld a, <start    ; low byte
                   ld [hl+], a
                   ldh [port], a
                   jr nz, start
                   jp later
                   bit 7, [hl]
            later: ld hl, sp-2
            bank 1
            there: dw there, later
        ";
        let (rom, labels) = assemble(source).unwrap();
        assert_eq!(
            rom[0x100..0x10f],
            [0x3e, 0, 0x22, 0xe0, 0x40, 0x20, 0xf9, 0xc3, 0x0c, 1, 0xcb, 0x7e, 0xf8, 0xfe, 0]
        );
        assert_eq!(rom[0x4000..0x4004], [0, 0x40, 0x0c, 1]);
        assert_eq!(labels["there"], 0x4000);
        assert!(assemble("ld a, nowhere").is_err());
        assert!(assemble("frob").is_err());
    }
}
