//! A small assembler for the 68000, for test programs.
//!
//! ```text
//! .org $200                   ; where the following code goes
//! name = $c00004
//! loop:  move.w #$8144,name   ; names and numbers are absolute long addresses
//!        move.l (a0)+,d0      ; `.w` after one makes it absolute short
//!        move.w 4(a1,d0.w),d1
//!        lea table(pc),a0
//!        movem.l d0-d7/a0-a6,-(sp)
//!        dbra d1,loop         ; branches are words, `.s` makes them short
//! dc.b 1, 'a', "text"   dc.w $1234   dc.l loop   .fill 16, 0   .even
//! ```

use std::collections::HashMap;

type Labels = HashMap<String, i64>;

/// Assemble a program. Returns the address of the first `.org` and the bytes;
/// later ones may only move forward, filling the gap with zeros.
pub fn assemble(source: &str) -> Result<(u32, Vec<u8>), String> {
    let mut labels = Labels::new();
    // The first pass places the labels, the second resolves them.
    pass(source, &mut labels, false)?;
    pass(source, &mut labels, true)
}

struct Ctx<'a> {
    labels: &'a Labels,
    /// Every name is known by now.
    last: bool,
    /// Address of the instruction.
    pc: i64,
}

/// Split at the last operator of `ops` that is outside parentheses and quotes.
fn split_operator<'a>(s: &'a str, ops: &[&str]) -> Option<(&'a str, &'a str, &'a str)> {
    let bytes = s.as_bytes();
    let mut depth = 0;
    for n in (1..bytes.len()).rev() {
        match bytes[n] {
            b')' => depth += 1,
            b'(' => depth -= 1,
            _ if depth == 0 => {
                for op in ops {
                    let before = s[..n].trim_end();
                    let binary = !before.is_empty() && !before.ends_with(['+', '-', '|', '<', '>', '*']);
                    if s[n..].starts_with(op) && binary {
                        return Some((&s[..n], &s[n..n + op.len()], &s[n + op.len()..]));
                    }
                }
            }
            _ => {}
        }
    }
    None
}

impl Ctx<'_> {
    fn value(&self, s: &str) -> Result<i64, String> {
        let s = s.trim();
        for ops in [&["|"][..], &["<<", ">>"], &["+", "-"], &["*"]] {
            if let Some((a, op, b)) = split_operator(s, ops) {
                let (a, b) = (self.value(a)?, self.value(b)?);
                return Ok(match op {
                    "|" => a | b,
                    "<<" => a << b,
                    ">>" => a >> b,
                    "+" => a + b,
                    "-" => a - b,
                    _ => a * b,
                });
            }
        }
        if let Some(inner) = s.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            return self.value(inner);
        }
        if let Some(rest) = s.strip_prefix('-') {
            return Ok(-self.value(rest)?);
        }
        let number = |text: &str, radix| i64::from_str_radix(text, radix).map_err(|_| format!("bad number {s:?}"));
        if let Some(h) = s.strip_prefix('$') {
            return number(h, 16);
        }
        if let Some(b) = s.strip_prefix('%') {
            return number(b, 2);
        }
        if s.starts_with(|c: char| c.is_ascii_digit()) {
            return number(s, 10);
        }
        if let Some(c) = s.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
            return Ok(c.bytes().fold(0, |v, b| v << 8 | b as i64));
        }
        match self.labels.get(s) {
            Some(&v) => Ok(v),
            None if !self.last && !s.is_empty() => Ok(0),
            None => Err(format!("unknown name {s:?}")),
        }
    }

    /// A value that must fit in `bits`, signed or not.
    fn fits(&self, s: &str, bits: u32) -> Result<i64, String> {
        let v = self.value(s)?;
        if self.last && !(-(1i64 << (bits - 1))..1i64 << bits).contains(&v) {
            return Err(format!("{s} does not fit in {bits} bits"));
        }
        Ok(v)
    }
}

fn register(s: &str) -> Option<u8> {
    match s {
        "sp" => Some(15),
        _ => {
            let (kind, n) = s.split_at_checked(1)?;
            let n = n.parse::<u8>().ok().filter(|&n| n < 8)?;
            match kind {
                "d" => Some(n),
                "a" => Some(8 + n),
                _ => None,
            }
        }
    }
}

fn address_register(s: &str) -> Option<u16> {
    register(s).filter(|&r| r >= 8).map(|r| (r - 8) as u16)
}

fn data_register(s: &str) -> Option<u16> {
    register(s).filter(|&r| r < 8).map(u16::from)
}

/// A register list such as `d0-d3/a0/a5-a6`, bit 0 for d0.
fn register_list(s: &str) -> Option<u16> {
    s.split('/').try_fold(0u16, |mask, part| {
        let (from, to) = part.split_once('-').unwrap_or((part, part));
        let (from, to) = (register(from)?, register(to)?);
        (from <= to).then(|| (from..=to).fold(mask, |m, r| m | 1 << r))
    })
}

/// The mode and register fields of an operand, and its extension words.
struct Operand {
    mode: u16,
    reg: u16,
    ext: Vec<u16>,
}

impl Operand {
    fn field(&self) -> u16 {
        self.mode << 3 | self.reg
    }
    fn new(mode: u16, reg: u16, ext: Vec<u16>) -> Operand {
        Operand { mode, reg, ext }
    }
}

fn long_words(v: i64) -> Vec<u16> {
    vec![(v >> 16) as u16, v as u16]
}

/// `size` is 1, 2 or 4; `at` is where the extension words of this operand go.
fn operand(cx: &Ctx, s: &str, size: u32, at: i64) -> Result<Operand, String> {
    if let Some(r) = register(s) {
        return Ok(Operand::new((r / 8) as u16, (r % 8) as u16, vec![]));
    }
    if let Some(v) = s.strip_prefix('#') {
        let v = cx.fits(v, if size == 4 { 32 } else { 8 * size })?;
        let ext = match size {
            1 => vec![v as u16 & 0xff],
            2 => vec![v as u16],
            _ => long_words(v),
        };
        return Ok(Operand::new(7, 4, ext));
    }
    if let Some(r) = s.strip_prefix("-(").and_then(|s| s.strip_suffix(')')).and_then(address_register) {
        return Ok(Operand::new(4, r, vec![]));
    }
    if let Some(r) = s.strip_prefix('(').and_then(|s| s.strip_suffix(")+")).and_then(address_register) {
        return Ok(Operand::new(3, r, vec![]));
    }
    // `disp(an)`, `disp(an,xn)`, `disp(pc)` and `disp(pc,xn)`.
    if let Some(inner) = s.strip_suffix(')') {
        if let Some(open) = inner.rfind('(') {
            let (disp, inside) = (&inner[..open], &inner[open + 1..]);
            let (base, index) = match inside.split_once(',') {
                Some((b, i)) => (b, Some(i)),
                None => (inside, None),
            };
            let pc = base == "pc";
            if pc || address_register(base).is_some() {
                let mut d = if disp.is_empty() { 0 } else { cx.value(disp)? };
                if pc {
                    d -= at;
                }
                let extension = match index {
                    None => {
                        if cx.last && i16::try_from(d).is_err() {
                            return Err(format!("{s}: the displacement is too large"));
                        }
                        d as u16
                    }
                    Some(x) => {
                        let (name, long) = match x.split_once('.') {
                            Some((n, width)) => (n, width == "l"),
                            None => (x, false),
                        };
                        let x = register(name).ok_or_else(|| format!("{s}: {name} is no register"))?;
                        if cx.last && i8::try_from(d).is_err() {
                            return Err(format!("{s}: the displacement is too large"));
                        }
                        (x as u16) << 12 | (long as u16) << 11 | d as u16 & 0xff
                    }
                };
                return Ok(match (pc, index, address_register(base)) {
                    (true, None, _) => Operand::new(7, 2, vec![extension]),
                    (true, Some(_), _) => Operand::new(7, 3, vec![extension]),
                    (false, None, Some(r)) if disp.is_empty() => Operand::new(2, r, vec![]),
                    (false, None, Some(r)) => Operand::new(5, r, vec![extension]),
                    (false, Some(_), Some(r)) => Operand::new(6, r, vec![extension]),
                    _ => unreachable!(),
                });
            }
        }
    }
    if let Some(a) = s.strip_suffix(".w") {
        return Ok(Operand::new(7, 0, vec![cx.value(a)? as u16]));
    }
    let v = cx.value(s.strip_suffix(".l").unwrap_or(s))?;
    Ok(Operand::new(7, 1, long_words(v)))
}

/// Split operands at the commas outside parentheses and quotes.
fn split_operands(s: &str) -> Vec<String> {
    let (mut out, mut current, mut depth, mut quote) = (vec![], String::new(), 0, None);
    for c in s.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(c),
            (None, '(') => depth += 1,
            (None, ')') => depth -= 1,
            (None, ',') if depth == 0 => {
                out.push(std::mem::take(&mut current));
                continue;
            }
            (None, c) if c.is_whitespace() => continue,
            _ => {}
        }
        current.push(c);
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn size_bits(size: u32) -> u16 {
    match size {
        1 => 0,
        2 => 1,
        _ => 2,
    }
}

fn condition(name: &str) -> Option<u16> {
    let name = match name {
        "hs" => "cc",
        "lo" => "cs",
        "ra" => "f",
        n => n,
    };
    crate::decode::CONDITIONS.iter().position(|&c| c == name).map(|n| n as u16)
}

fn instruction(cx: &Ctx, name: &str, suffix: Option<&str>, args: &[String]) -> Result<Vec<u16>, String> {
    let size = match suffix {
        Some("b" | "s") => 1,
        Some("l") => 4,
        _ => 2,
    };
    let arg = |n: usize| args.get(n).map(String::as_str).ok_or_else(|| format!("{name} needs more operands"));
    // Operands whose extension words start at the given word of the instruction.
    let at = |n: usize, size: u32, word: usize| operand(cx, arg(n)?, size, cx.pc + 2 * word as i64);
    let word = |first: u16, parts: &[&Operand]| {
        let mut out = vec![first];
        for p in parts {
            out.extend(&p.ext);
        }
        Ok(out)
    };
    let quick = |n: usize| -> Result<u16, String> {
        let v = cx.value(arg(n)?.strip_prefix('#').ok_or("an immediate expected")?)?;
        if cx.last && !(1..=8).contains(&v) {
            return Err(format!("{v} is not from 1 to 8"));
        }
        Ok(v as u16 & 7)
    };
    let immediate = |n: usize| arg(n).map(|s| s.starts_with('#'));

    // Branches.
    let branch = |cc: u16| -> Result<Vec<u16>, String> {
        let d = cx.value(arg(0)?)? - (cx.pc + 2);
        if suffix == Some("s") || suffix == Some("b") {
            if cx.last && (d == 0 || i8::try_from(d).is_err()) {
                return Err("out of range for a short branch".into());
            }
            Ok(vec![0x6000 | cc << 8 | d as u16 & 0xff])
        } else {
            if cx.last && i16::try_from(d).is_err() {
                return Err("out of range".into());
            }
            Ok(vec![0x6000 | cc << 8, d as u16])
        }
    };

    match name {
        "nop" => return Ok(vec![0x4e71]),
        "reset" => return Ok(vec![0x4e70]),
        "rts" => return Ok(vec![0x4e75]),
        "rte" => return Ok(vec![0x4e73]),
        "rtr" => return Ok(vec![0x4e77]),
        "trapv" => return Ok(vec![0x4e76]),
        "illegal" => return Ok(vec![0x4afc]),
        "stop" => return Ok(vec![0x4e72, at(0, 2, 1)?.ext[0]]),
        "trap" => return Ok(vec![0x4e40 | cx.value(arg(0)?.trim_start_matches('#'))? as u16 & 15]),
        "bra" => return branch(0),
        "bsr" => return branch(1),
        "jmp" | "jsr" | "pea" => {
            let e = at(0, 4, 1)?;
            let base = match name {
                "jmp" => 0x4ec0,
                "jsr" => 0x4e80,
                _ => 0x4840,
            };
            return word(base | e.field(), &[&e]);
        }
        "lea" => {
            let e = at(0, 4, 1)?;
            let to = address_register(arg(1)?).ok_or("lea needs an address register")?;
            return word(0x41c0 | to << 9 | e.field(), &[&e]);
        }
        "chk" => {
            let e = at(0, 2, 1)?;
            let to = data_register(arg(1)?).ok_or("chk needs a data register")?;
            return word(0x4180 | to << 9 | e.field(), &[&e]);
        }
        "swap" => return Ok(vec![0x4840 | data_register(arg(0)?).ok_or("swap needs a data register")?]),
        "ext" => {
            let r = data_register(arg(0)?).ok_or("ext needs a data register")?;
            return Ok(vec![if size == 4 { 0x48c0 } else { 0x4880 } | r]);
        }
        "exg" => {
            let (x, y) = (register(arg(0)?).ok_or("register")? as u16, register(arg(1)?).ok_or("register")? as u16);
            let op = match (x < 8, y < 8) {
                (true, true) => 0xc140 | x << 9 | y,
                (false, false) => 0xc148 | (x - 8) << 9 | (y - 8),
                (true, false) => 0xc188 | x << 9 | (y - 8),
                (false, true) => 0xc188 | y << 9 | (x - 8),
            };
            return Ok(vec![op]);
        }
        "link" => {
            let r = address_register(arg(0)?).ok_or("link needs an address register")?;
            return Ok(vec![0x4e50 | r, at(1, 2, 1)?.ext[0]]);
        }
        "unlk" => return Ok(vec![0x4e58 | address_register(arg(0)?).ok_or("register")?]),
        "movem" => {
            let long = if size == 4 { 0x40 } else { 0 };
            let store = register_list(arg(0)?);
            let (list, other, load) = match store {
                Some(list) => (list, 1, 0),
                None => (register_list(arg(1)?).ok_or("no register list")?, 0, 0x400),
            };
            let e = at(other, size, 2)?;
            // With predecrement the list is written backwards.
            let list = if e.mode == 4 { list.reverse_bits() } else { list };
            let mut out = vec![0x4880 | load | long | e.field(), list];
            out.extend(&e.ext);
            return Ok(out);
        }
        "movep" => {
            let long = if size == 4 { 0x40 } else { 0 };
            let (data, memory, to_memory) = match data_register(arg(0)?) {
                Some(d) => (d, at(1, size, 1)?, 0x80),
                None => (data_register(arg(1)?).ok_or("movep needs a data register")?, at(0, size, 1)?, 0),
            };
            if memory.mode != 5 {
                return Err("movep needs d16(an)".into());
            }
            return word(0x0108 | data << 9 | to_memory | long | memory.reg, &[&memory]);
        }
        "moveq" => {
            let v = cx.fits(arg(0)?.strip_prefix('#').ok_or("an immediate expected")?, 8)?;
            let to = data_register(arg(1)?).ok_or("moveq needs a data register")?;
            return Ok(vec![0x7000 | to << 9 | v as u16 & 0xff]);
        }
        "move" | "movea" => {
            match (arg(0)?, arg(1)?) {
                ("sr", _) => {
                    let e = at(1, 2, 1)?;
                    return word(0x40c0 | e.field(), &[&e]);
                }
                (_, "sr" | "ccr") => {
                    let e = at(0, 2, 1)?;
                    let base = if arg(1)? == "sr" { 0x46c0 } else { 0x44c0 };
                    return word(base | e.field(), &[&e]);
                }
                (from, "usp") => return Ok(vec![0x4e60 | address_register(from).ok_or("register")?]),
                ("usp", to) => return Ok(vec![0x4e68 | address_register(to).ok_or("register")?]),
                _ => {}
            }
            let from = at(0, size, 1)?;
            let to = at(1, size, 1 + from.ext.len())?;
            let top = match size {
                1 => 0x1000,
                2 => 0x3000,
                _ => 0x2000,
            };
            return word(top | to.reg << 9 | to.mode << 6 | from.field(), &[&from, &to]);
        }
        "clr" | "neg" | "negx" | "not" | "tst" | "tas" | "nbcd" => {
            let e = at(0, size, 1)?;
            let base = match name {
                "negx" => 0x4000,
                "clr" => 0x4200,
                "neg" => 0x4400,
                "not" => 0x4600,
                "tst" => 0x4a00,
                "tas" => return word(0x4ac0 | e.field(), &[&e]),
                _ => return word(0x4800 | e.field(), &[&e]),
            };
            return word(base | size_bits(size) << 6 | e.field(), &[&e]);
        }
        "mulu" | "muls" | "divu" | "divs" => {
            let e = at(0, 2, 1)?;
            let to = data_register(arg(1)?).ok_or("a data register expected")?;
            let base = match name {
                "divu" => 0x80c0,
                "divs" => 0x81c0,
                "mulu" => 0xc0c0,
                _ => 0xc1c0,
            };
            return word(base | to << 9 | e.field(), &[&e]);
        }
        "abcd" | "sbcd" | "addx" | "subx" | "cmpm" => {
            let base = match name {
                "abcd" => 0xc100,
                "sbcd" => 0x8100,
                "addx" => 0xd100 | size_bits(size) << 6,
                "subx" => 0x9100 | size_bits(size) << 6,
                _ => 0xb108 | size_bits(size) << 6,
            };
            if let (Some(y), Some(x)) = (data_register(arg(0)?), data_register(arg(1)?)) {
                return Ok(vec![base | x << 9 | y]);
            }
            let (y, x) = (at(0, size, 1)?, at(1, size, 1)?);
            let memory = if name == "cmpm" { 0 } else { 8 };
            return Ok(vec![base | memory | x.reg << 9 | y.reg]);
        }
        "btst" | "bchg" | "bclr" | "bset" => {
            let kind = ["btst", "bchg", "bclr", "bset"].iter().position(|&n| n == name).unwrap() as u16;
            if let Some(d) = data_register(arg(0)?) {
                let e = at(1, 1, 1)?;
                return word(0x0100 | d << 9 | kind << 6 | e.field(), &[&e]);
            }
            let number = at(0, 1, 1)?;
            let e = at(1, 1, 2)?;
            return word(0x0800 | kind << 6 | e.field(), &[&number, &e]);
        }
        "asl" | "asr" | "lsl" | "lsr" | "roxl" | "roxr" | "rol" | "ror" => {
            let kind: u16 = match &name[..name.len() - 1] {
                "as" => 0,
                "ls" => 1,
                "rox" => 2,
                _ => 3,
            };
            let left = if name.ends_with('l') { 0x100 } else { 0 };
            if args.len() == 1 {
                let e = at(0, 2, 1)?;
                return word(0xe0c0 | kind << 9 | left | e.field(), &[&e]);
            }
            let to = data_register(arg(1)?).ok_or("a data register expected")?;
            let count = match data_register(arg(0)?) {
                Some(d) => d << 9 | 0x20,
                None => quick(0)? << 9,
            };
            return Ok(vec![0xe000 | count | left | size_bits(size) << 6 | kind << 3 | to]);
        }
        "addq" | "subq" => {
            let n = quick(0)?;
            let e = at(1, size, 1)?;
            let sub = if name == "subq" { 0x100 } else { 0 };
            return word(0x5000 | n << 9 | sub | size_bits(size) << 6 | e.field(), &[&e]);
        }
        _ => {}
    }

    // The two-operand arithmetic, with its immediate and address forms.
    let (line, imm) = match name.trim_end_matches(['i', 'a']) {
        "or" => (0x8000, 0x0000),
        "and" => (0xc000, 0x0200),
        "sub" => (0x9000, 0x0400),
        "add" => (0xd000, 0x0600),
        "eor" => (0xb000, 0x0a00),
        "cmp" => (0xb000, 0x0c00),
        _ => {
            if let Some(cc) = name.strip_prefix("db").and_then(|c| if c == "ra" { Some(1) } else { condition(c) }) {
                let r = data_register(arg(0)?).ok_or("a data register expected")?;
                let d = cx.value(arg(1)?)? - (cx.pc + 2);
                return Ok(vec![0x50c8 | cc << 8 | r, d as u16]);
            }
            if let Some(cc) = name.strip_prefix('b').and_then(condition).filter(|&c| c > 1) {
                return branch(cc);
            }
            if let Some(cc) = name.strip_prefix('s').and_then(condition) {
                let e = at(0, 1, 1)?;
                return word(0x50c0 | cc << 8 | e.field(), &[&e]);
            }
            return Err(format!("unknown instruction {name:?}"));
        }
    };
    let bits = size_bits(size) << 6;
    let to = arg(1)?;
    if to == "sr" || to == "ccr" {
        let v = at(0, 2, 1)?;
        let size = if to == "sr" { 0x40 } else { 0 };
        return word(imm | size | 0x3c, &[&v]);
    }
    if let Some(a) = address_register(to) {
        let from = at(0, size, 1)?;
        let opmode = if size == 4 { 0x1c0 } else { 0x0c0 };
        return word(line | a << 9 | opmode | from.field(), &[&from]);
    }
    if immediate(0)? {
        let v = at(0, size, 1)?;
        let e = at(1, size, 1 + v.ext.len())?;
        return word(imm | bits | e.field(), &[&v, &e]);
    }
    let dst = data_register(to);
    match dst {
        Some(d) if name != "eor" => {
            let e = at(0, size, 1)?;
            word(line | d << 9 | bits | e.field(), &[&e])
        }
        _ => {
            let d = data_register(arg(0)?).ok_or("one operand must be a data register")?;
            let e = at(1, size, 1)?;
            word(line | d << 9 | 0x100 | bits | e.field(), &[&e])
        }
    }
}

fn pass(source: &str, labels: &mut Labels, last: bool) -> Result<(u32, Vec<u8>), String> {
    let mut out: Vec<u8> = Vec::new();
    let mut origin = None;
    for (number, line) in source.lines().enumerate() {
        let fail = |e: String| format!("line {}: {e}", number + 1);
        let mut quote = None;
        let end = line.char_indices().find(|&(_, c)| {
            match quote {
                Some(q) if c == q => quote = None,
                None if c == '\'' || c == '"' => quote = Some(c),
                _ => {}
            }
            quote.is_none() && c == ';'
        });
        let mut line = line[..end.map_or(line.len(), |e| e.0)].trim();
        let pc = origin.unwrap_or(0) as i64 + out.len() as i64;
        if let Some((name, rest)) = line.split_once(':') {
            if !name.contains(|c: char| c.is_whitespace() || c == '\'' || c == '"') {
                labels.insert(name.into(), pc);
                line = rest.trim();
            }
        }
        if line.is_empty() {
            continue;
        }
        if let Some((name, v)) = line.split_once('=') {
            let cx = Ctx { labels, last, pc };
            let v = cx.value(v).map_err(fail)?;
            labels.insert(name.trim().into(), v);
            continue;
        }
        let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let args = split_operands(rest);
        let cx = Ctx { labels, last, pc };
        match word {
            ".org" => {
                let to = cx.value(rest).map_err(fail)?;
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
            ".even" => out.resize(out.len().next_multiple_of(2), 0),
            "dc.b" | "dc.w" | "dc.l" => {
                let size = match word {
                    "dc.b" => 1,
                    "dc.w" => 2,
                    _ => 4,
                };
                for item in &args {
                    if let Some(text) = item.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
                        out.extend(text.bytes());
                        continue;
                    }
                    let v = cx.value(item).map_err(fail)?;
                    out.extend((0..size).rev().map(|n| (v >> (8 * n)) as u8));
                }
            }
            ".fill" => {
                let n = cx.value(args.first().map_or("", |s| s)).map_err(fail)?;
                let v = args.get(1).map_or(Ok(0), |v| cx.value(v)).map_err(fail)?;
                out.resize(out.len() + n as usize, v as u8);
            }
            _ => {
                let (name, suffix) = match word.split_once('.') {
                    Some((n, s)) => (n, Some(s)),
                    None => (word, None),
                };
                if pc & 1 != 0 {
                    return Err(fail("an instruction at an odd address".into()));
                }
                for w in instruction(&cx, name, suffix, &args).map_err(fail)? {
                    out.extend(w.to_be_bytes());
                }
            }
        }
    }
    Ok((origin.unwrap_or(0), out))
}
