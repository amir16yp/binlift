//! Splits PICO-8's Lua into tokens.

use anyhow::{bail, Result};

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Name(String),
    /// A number in 16.16 fixed point.
    Num(i32),
    Str(Vec<u8>),
    /// A keyword or punctuation.
    Sym(&'static str),
    End,
}

pub struct Token {
    pub tok: Tok,
    pub line: u32,
}

const KEYWORDS: [&str; 22] = [
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in", "local", "nil",
    "not", "or", "repeat", "return", "then", "true", "until", "while",
];

/// Longest first, so that the first that matches is the one meant.
const PUNCTUATION: [&str; 55] = [
    ">>>=", "<<>=", ">><=", "...", "..=", "^^=", "<<=", ">>=", ">>>", "<<>", ">><", "::", "..", "==", "~=", "!=", "<=",
    ">=", "<<", ">>", "^^", "+=", "-=", "*=", "/=", "\\=", "%=", "^=", "|=", "&=", "+", "-", "*", "/", "\\", "%", "^",
    "#", "&", "~", "|", "<", ">", "=", "(", ")", "{", "}", "[", "]", ";", ":", ",", ".", "?",
];

fn name_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c >= 128
}

/// The level of a long bracket that starts here: `[[` is 0, `[=[` is 1.
fn long_open(s: &[u8]) -> Option<usize> {
    let level = s.get(1..)?.iter().take_while(|&&c| c == b'=').count();
    (s.first() == Some(&b'[') && s.get(1 + level) == Some(&b'[')).then_some(level)
}

pub fn lex(s: &[u8]) -> Result<Vec<Token>> {
    let (mut i, mut line, mut out) = (0, 1, vec![]);
    let at = |i: usize| s.get(i).copied().unwrap_or(0);
    // The text of a long bracket, and where it ends.
    let long = |i: usize, level: usize, line: &mut u32| {
        let mut start = i + level + 2;
        if at(start) == b'\n' {
            start += 1;
            *line += 1;
        }
        let close = format!("]{}]", "=".repeat(level));
        let end = (start..s.len()).find(|&j| s[j..].starts_with(close.as_bytes())).unwrap_or(s.len());
        let body = &s[start.min(end)..end];
        *line += body.iter().filter(|&&c| c == b'\n').count() as u32;
        (body.to_vec(), end + close.len())
    };
    while i < s.len() {
        let c = s[i];
        if c == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if s[i..].starts_with(b"--") || s[i..].starts_with(b"//") {
            match long_open(&s[i + 2..]) {
                Some(level) => i = long(i + 2, level, &mut line).1,
                None => {
                    while i < s.len() && s[i] != b'\n' {
                        i += 1;
                    }
                }
            }
            continue;
        }
        let tok = if c.is_ascii_digit() || c == b'.' && at(i + 1).is_ascii_digit() {
            let radix = match (c, at(i + 1) | 32) {
                (b'0', b'x') => 16,
                (b'0', b'b') => 2,
                _ => 10,
            };
            if radix != 10 {
                i += 2;
            }
            let (mut whole, mut frac, mut scale) = (0u64, 0u64, 1u64);
            let mut point = false;
            loop {
                let d = at(i);
                if let Some(d) = (d as char).to_digit(radix) {
                    if !point {
                        whole = (whole * radix as u64 + d as u64) & 0xffff_ffff;
                    } else if scale < 1 << 32 {
                        frac = frac * radix as u64 + d as u64;
                        scale *= radix as u64;
                    }
                } else if d == b'.' && !point && at(i + 1) != b'.' {
                    point = true;
                } else {
                    break;
                }
                i += 1;
            }
            let mut v = (whole << 16).wrapping_add((frac << 16) / scale);
            if radix == 10 && at(i) | 32 == b'e' {
                let sign = if at(i + 1) == b'-' { -1 } else { 1 };
                i += 1 + matches!(at(i + 1), b'+' | b'-') as usize;
                let mut e = 0;
                while at(i).is_ascii_digit() {
                    e = (e * 10 + (at(i) - b'0') as i32).min(20);
                    i += 1;
                }
                v = (v as f64 * 10f64.powi(sign * e)) as u64;
            }
            Tok::Num(v as u32 as i32)
        } else if name_byte(c) {
            let start = i;
            while name_byte(at(i)) {
                // Each glyph is a name of its own.
                i += 1;
                if c >= 128 || at(i) >= 128 {
                    break;
                }
            }
            let word: String = s[start..i].iter().map(|&b| b as char).collect();
            match KEYWORDS.iter().find(|&&k| k == word) {
                Some(k) => Tok::Sym(k),
                None => Tok::Name(word),
            }
        } else if c == b'"' || c == b'\'' {
            i += 1;
            let mut text = vec![];
            while i < s.len() && s[i] != c && s[i] != b'\n' {
                if s[i] != b'\\' {
                    text.push(s[i]);
                    i += 1;
                    continue;
                }
                i += 1;
                let e = at(i);
                i += 1;
                match e {
                    b'n' | b'\n' => text.push(b'\n'),
                    b't' => text.push(b'\t'),
                    b'r' => text.push(b'\r'),
                    b'a' => text.push(7),
                    b'b' => text.push(8),
                    b'f' => text.push(12),
                    b'v' => text.push(11),
                    b'*' => text.push(1),
                    b'#' => text.push(2),
                    b'-' => text.push(3),
                    b'|' => text.push(4),
                    b'+' => text.push(5),
                    b'^' => text.push(6),
                    b'x' => {
                        let h = |c: u8| (c as char).to_digit(16).unwrap_or(0) as u8;
                        text.push(h(at(i)) << 4 | h(at(i + 1)));
                        i += 2;
                    }
                    b'z' => {
                        while at(i).is_ascii_whitespace() {
                            line += (at(i) == b'\n') as u32;
                            i += 1;
                        }
                    }
                    d if d.is_ascii_digit() => {
                        let mut v = (d - b'0') as u32;
                        for _ in 0..2 {
                            if at(i).is_ascii_digit() {
                                v = v * 10 + (at(i) - b'0') as u32;
                                i += 1;
                            }
                        }
                        text.push(v as u8);
                    }
                    other => text.push(other),
                }
            }
            i += 1;
            Tok::Str(text)
        } else if let Some(level) = long_open(&s[i..]) {
            let (text, end) = long(i, level, &mut line);
            i = end;
            Tok::Str(text)
        } else if c == b'@' || c == b'$' {
            i += 1;
            Tok::Sym(if c == b'@' { "@" } else { "$" })
        } else if let Some(p) = PUNCTUATION.iter().find(|p| s[i..].starts_with(p.as_bytes())) {
            i += p.len();
            Tok::Sym(p)
        } else {
            bail!("line {line}: unexpected character {:?}", c as char);
        };
        out.push(Token { tok, line });
    }
    out.push(Token { tok: Tok::End, line: u32::MAX });
    Ok(out)
}
