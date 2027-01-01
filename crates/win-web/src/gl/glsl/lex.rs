//! The words of GLSL, after its preprocessor.

use std::collections::BTreeMap;

#[derive(Clone, PartialEq, Debug)]
pub enum Token {
    Name(String),
    Int(i32),
    UInt(u32),
    Float(f32),
    Mark(&'static str),
    End,
}

/// A token and the line that it is on.
pub type Placed = (Token, u32);

const MARKS: [&str; 46] = [
    "<<=", ">>=", "++", "--", "<=", ">=", "==", "!=", "&&", "||", "^^", "+=", "-=", "*=", "/=", "%=", "<<", ">>", "(", ")", "[", "]",
    "{", "}", ".", ",", ";", "+", "-", "*", "/", "%", "<", ">", "=", "!", "&", "|", "^", "~", "?", ":", "#", "&=", "|=", "^=",
];

fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut all = text.chars().peekable();
    while let Some(c) = all.next() {
        match (c, all.peek()) {
            ('/', Some('/')) => {
                while all.peek().is_some_and(|&c| c != '\n') {
                    all.next();
                }
            }
            ('/', Some('*')) => {
                all.next();
                let mut last = ' ';
                out.push(' ');
                for c in all.by_ref() {
                    if last == '*' && c == '/' {
                        break;
                    }
                    if c == '\n' {
                        out.push('\n');
                    }
                    last = c;
                }
            }
            ('\\', Some('\n')) => {
                all.next();
            }
            ('\r' | '\0', _) => {}
            _ => out.push(c),
        }
    }
    out
}

fn words(line: &str, number: u32) -> Result<Vec<Token>, String> {
    let b = line.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    let digit = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    while i < b.len() {
        let c = b[i];
        let from = i;
        if c.is_ascii_whitespace() {
            i += 1;
        } else if c.is_ascii_alphabetic() || c == b'_' {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(Token::Name(line[from..i].into()));
        } else if c.is_ascii_digit() || (c == b'.' && digit(i + 1)) {
            if c == b'0' && matches!(b.get(i + 1), Some(b'x' | b'X')) {
                i += 2;
                while i < b.len() && b[i].is_ascii_hexdigit() {
                    i += 1;
                }
                let v = u32::from_str_radix(&line[from + 2..i], 16).map_err(|_| format!("0:{number}: a wrong number"))?;
                if matches!(b.get(i), Some(b'u' | b'U')) {
                    i += 1;
                    out.push(Token::UInt(v));
                } else {
                    out.push(Token::Int(v as i32));
                }
                continue;
            }
            let mut real = false;
            while digit(i) {
                i += 1;
            }
            if b.get(i) == Some(&b'.') {
                real = true;
                i += 1;
                while digit(i) {
                    i += 1;
                }
            }
            if matches!(b.get(i), Some(b'e' | b'E')) && (digit(i + 1) || matches!(b.get(i + 1), Some(b'+' | b'-')) && digit(i + 2)) {
                real = true;
                i += 2;
                while digit(i) {
                    i += 1;
                }
            }
            let text = &line[from..i];
            let wrong = || format!("0:{number}: a wrong number");
            if !real && matches!(b.get(i), Some(b'u' | b'U')) {
                i += 1;
                out.push(Token::UInt(text.parse::<u32>().map_err(|_| wrong())?));
                continue;
            }
            if matches!(b.get(i), Some(b'f' | b'F')) {
                i += 1;
                real = true;
            }
            out.push(if real {
                Token::Float(text.parse().map_err(|_| wrong())?)
            } else if text.len() > 1 && text.starts_with('0') {
                Token::Int(i32::from_str_radix(text, 8).map_err(|_| wrong())?)
            } else {
                Token::Int(text.parse::<i64>().map_err(|_| wrong())? as i32)
            });
        } else {
            let found = MARKS.iter().filter(|m| b[i..].starts_with(m.as_bytes())).max_by_key(|m| m.len());
            let mark = found.ok_or_else(|| format!("0:{number}: a character that is not GLSL's"))?;
            i += mark.len();
            out.push(Token::Mark(mark));
        }
    }
    Ok(out)
}

#[derive(Clone)]
struct Macro {
    /// Of a macro that is called.
    parameters: Option<Vec<String>>,
    body: Vec<Token>,
}

/// Replace the macros in `tokens`. Those in `within` are being replaced already.
fn expand(tokens: &[Placed], macros: &BTreeMap<String, Macro>, within: &mut Vec<String>, out: &mut Vec<Placed>) -> Result<(), String> {
    let mut i = 0;
    while i < tokens.len() {
        let (token, line) = &tokens[i];
        i += 1;
        let Token::Name(name) = token else {
            out.push((token.clone(), *line));
            continue;
        };
        if name == "__LINE__" {
            out.push((Token::Int(*line as i32), *line));
            continue;
        }
        let Some(m) = macros.get(name).filter(|_| !within.contains(name)) else {
            out.push((token.clone(), *line));
            continue;
        };
        let mut body: Vec<Placed> = m.body.iter().map(|t| (t.clone(), *line)).collect();
        if let Some(parameters) = &m.parameters {
            if tokens.get(i).map(|t| &t.0) != Some(&Token::Mark("(")) {
                out.push((token.clone(), *line));
                continue;
            }
            i += 1;
            let mut arguments = vec![Vec::new()];
            let mut depth = 0;
            loop {
                let Some((t, at)) = tokens.get(i) else { return Err(format!("0:{line}: {name} is not closed")) };
                i += 1;
                match t {
                    Token::Mark("(") => depth += 1,
                    Token::Mark(")") if depth == 0 => break,
                    Token::Mark(")") => depth -= 1,
                    Token::Mark(",") if depth == 0 => {
                        arguments.push(Vec::new());
                        continue;
                    }
                    _ => {}
                }
                arguments.last_mut().into_iter().for_each(|a| a.push((t.clone(), *at)));
            }
            let mut filled = Vec::new();
            for (t, at) in body {
                match &t {
                    Token::Name(n) if parameters.contains(n) => {
                        let which = parameters.iter().position(|p| p == n).unwrap_or(0);
                        if let Some(a) = arguments.get(which) {
                            expand(a, macros, within, &mut filled)?;
                        }
                    }
                    _ => filled.push((t, at)),
                }
            }
            body = filled;
        }
        if within.len() > 32 {
            return Err(format!("0:{line}: macros without end"));
        }
        within.push(name.clone());
        expand(&body, macros, within, out)?;
        within.pop();
    }
    Ok(())
}

/// The value of the condition of `#if`.
fn condition(tokens: &[Token], at: &mut usize, least: u8) -> i64 {
    let mut left = match tokens.get(*at) {
        Some(Token::Int(v)) => {
            *at += 1;
            *v as i64
        }
        Some(Token::Mark(m @ ("!" | "-" | "+" | "~"))) => {
            *at += 1;
            let v = condition(tokens, at, 11);
            match *m {
                "!" => (v == 0) as i64,
                "-" => -v,
                "~" => !v,
                _ => v,
            }
        }
        Some(Token::Mark("(")) => {
            *at += 1;
            let v = condition(tokens, at, 0);
            *at += 1;
            v
        }
        _ => {
            *at += 1;
            0
        }
    };
    while let Some(Token::Mark(m)) = tokens.get(*at) {
        let binds = match *m {
            "||" => 1,
            "&&" => 2,
            "|" => 3,
            "^" => 4,
            "&" => 5,
            "==" | "!=" => 6,
            "<" | ">" | "<=" | ">=" => 7,
            "<<" | ">>" => 8,
            "+" | "-" => 9,
            "*" | "/" | "%" => 10,
            _ => break,
        };
        if binds <= least {
            break;
        }
        *at += 1;
        let right = condition(tokens, at, binds);
        left = match *m {
            "||" => (left != 0 || right != 0) as i64,
            "&&" => (left != 0 && right != 0) as i64,
            "|" => left | right,
            "^" => left ^ right,
            "&" => left & right,
            "==" => (left == right) as i64,
            "!=" => (left != right) as i64,
            "<" => (left < right) as i64,
            ">" => (left > right) as i64,
            "<=" => (left <= right) as i64,
            ">=" => (left >= right) as i64,
            "<<" => left.wrapping_shl(right as u32),
            ">>" => left.wrapping_shr(right as u32),
            "+" => left.wrapping_add(right),
            "-" => left.wrapping_sub(right),
            "*" => left.wrapping_mul(right),
            "/" => left.checked_div(right).unwrap_or(0),
            _ => left.checked_rem(right).unwrap_or(0),
        };
    }
    left
}

/// A shader's text as tokens, with its version.
pub fn tokens(text: &str) -> Result<(Vec<Placed>, u32), String> {
    let mut macros = BTreeMap::new();
    let mut version = 110;
    // Of each `#if`: whether its lines count, and whether one of its parts has.
    let mut open: Vec<(bool, bool)> = Vec::new();
    let mut plain = Vec::new();
    let mut out = Vec::new();
    for (number, line) in without_comments(text).lines().enumerate() {
        let number = number as u32 + 1;
        let on = open.iter().all(|o| o.0);
        let Some(rest) = line.trim_start().strip_prefix('#') else {
            if on {
                plain.extend(words(line, number)?.into_iter().map(|t| (t, number)));
            }
            continue;
        };
        // What is collected sees the macros as they were.
        expand(&plain, &macros, &mut Vec::new(), &mut out)?;
        plain.clear();
        let rest = rest.trim_start();
        let end = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
        let (what, rest) = rest.split_at(end);
        let value = |rest: &str, macros: &BTreeMap<String, Macro>| -> Result<bool, String> {
            let all = words(rest, number)?;
            // `defined` is asked before anything is replaced.
            let mut asked = Vec::new();
            let mut i = 0;
            while i < all.len() {
                if all[i] == Token::Name("defined".into()) {
                    let paren = all.get(i + 1) == Some(&Token::Mark("("));
                    let name = all.get(i + 1 + paren as usize);
                    let there = matches!(name, Some(Token::Name(n)) if macros.contains_key(n));
                    asked.push((Token::Int(there as i32), number));
                    i += 2 + 2 * paren as usize;
                } else {
                    asked.push((all[i].clone(), number));
                    i += 1;
                }
            }
            let mut replaced = Vec::new();
            expand(&asked, macros, &mut Vec::new(), &mut replaced)?;
            let replaced: Vec<Token> = replaced.into_iter().map(|t| t.0).collect();
            Ok(condition(&replaced, &mut 0, 0) != 0)
        };
        let first = || words(rest, number).ok().and_then(|w| w.into_iter().next());
        match what {
            "if" | "ifdef" | "ifndef" => {
                let holds = on && match what {
                    "if" => value(rest, &macros)?,
                    _ => matches!(first(), Some(Token::Name(n)) if macros.contains_key(&n)) == (what == "ifdef"),
                };
                // Inside of lines that do not count, no part does.
                open.push((holds, holds || !on));
            }
            "elif" => {
                let (_, had) = open.pop().ok_or_else(|| format!("0:{number}: #elif without #if"))?;
                let holds = !had && value(rest, &macros)?;
                open.push((holds, had || holds));
            }
            "else" => {
                let (_, had) = open.pop().ok_or_else(|| format!("0:{number}: #else without #if"))?;
                open.push((!had, true));
            }
            "endif" => {
                open.pop().ok_or_else(|| format!("0:{number}: #endif without #if"))?;
            }
            _ if !on => {}
            "version" => {
                if let Some(Token::Int(v)) = first() {
                    version = v as u32;
                }
                macros.insert("__VERSION__".into(), Macro { parameters: None, body: vec![Token::Int(version as i32)] });
            }
            "define" => {
                let rest = rest.trim_start();
                let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(rest.len());
                let (name, mut body) = rest.split_at(end);
                let mut parameters = None;
                // A macro is called if the parenthesis follows at once.
                if let Some(inside) = body.strip_prefix('(') {
                    let (list, after) = inside.split_once(')').ok_or_else(|| format!("0:{number}: a macro is not closed"))?;
                    parameters = Some(list.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect());
                    body = after;
                }
                macros.insert(name.into(), Macro { parameters, body: words(body, number)? });
            }
            "undef" => {
                if let Some(Token::Name(n)) = first() {
                    macros.remove(&n);
                }
            }
            "error" => return Err(format!("0:{number}: #error{rest}")),
            "extension" | "pragma" | "line" | "" => {}
            _ => return Err(format!("0:{number}: #{what} is unknown")),
        }
    }
    if !open.is_empty() {
        return Err("0:1: #if without #endif".into());
    }
    expand(&plain, &macros, &mut Vec::new(), &mut out)?;
    Ok((out, version))
}
