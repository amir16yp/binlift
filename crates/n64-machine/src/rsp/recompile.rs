//! Recompiling the signal processor's microcode to LLVM IR, ahead of time.
//!
//! Every piece of microcode that a cartridge holds is found by what only it
//! has: the vector instructions. It is translated in runs that end with a
//! jump. A run is known by its instructions and not by an address, so it does
//! not matter where, or in which order, the program loads it. The vector
//! instructions are the runtime's, one for each operation. What the two
//! processors share, such as DMA and the status register, is left to the
//! interpreter, as is anything that was not found.

use super::Rsp;
use std::collections::HashSet;
use std::fmt::Write;
use std::mem::offset_of;

/// Zero words in a row that no code has.
const PADDING: usize = 8;
/// Shorter stretches are chance.
const SHORTEST: usize = 24;
/// So many vector instructions make a stretch microcode.
const VECTORS: usize = 4;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Plain,
    Jump,
    /// Ends a run without being part of it: the interpreter's.
    Stop,
}

/// What the processor makes of a word, or that it is no instruction of its.
pub(crate) fn kind(word: u32) -> Option<Kind> {
    let (rs, rt, rd) = (word >> 21 & 31, word >> 16 & 31, word >> 11 & 31);
    let shift = word >> 6 & 31;
    Some(match word >> 26 {
        0 => match word & 63 {
            0 | 2 | 3 if rs == 0 => Kind::Plain,
            4 | 6 | 7 | 32..=39 | 42 | 43 if shift == 0 => Kind::Plain,
            8 if rt == 0 && rd == 0 && shift == 0 => Kind::Jump,
            9 if rt == 0 && shift == 0 => Kind::Jump,
            13 => Kind::Stop,
            _ => return None,
        },
        1 if matches!(rt, 0 | 1 | 16 | 17) => Kind::Jump,
        2..=5 => Kind::Jump,
        6 | 7 if rt == 0 => Kind::Jump,
        8..=14 => Kind::Plain,
        15 if rs == 0 => Kind::Plain,
        16 if matches!(rs, 0 | 4) && word & 0x7ff == 0 && rd < 16 => Kind::Stop,
        18 if rs & 16 != 0 => Kind::Plain,
        18 if matches!(rs, 0 | 2 | 4 | 6) && word & 0x7f == 0 => Kind::Plain,
        32 | 33 | 35 | 36 | 37 | 39 | 40 | 41 | 43 => Kind::Plain,
        50 | 58 if rd <= 11 => Kind::Plain,
        _ => return None,
    })
}

/// The number of instructions that run without a break from the first of
/// `words` on: up to a jump and its delay slot, or before what stops.
pub(crate) fn length(mut words: impl Iterator<Item = u32>) -> usize {
    let mut n = 0;
    while let Some(word) = words.next() {
        match kind(word) {
            Some(Kind::Plain) => n += 1,
            Some(Kind::Jump) => {
                let slot = words.next().and_then(kind);
                return n + if slot == Some(Kind::Plain) { 2 } else { 0 };
            }
            _ => break,
        }
    }
    n
}

fn is_vector(word: u32) -> bool {
    matches!(word >> 26, 50 | 58) || word >> 25 == 0x25
}

/// The runs of the microcode in `bytes`.
fn runs(bytes: &[u8], out: &mut Vec<Vec<u32>>, seen: &mut HashSet<Vec<u32>>) {
    let words: Vec<u32> = bytes.chunks_exact(4).map(|w| u32::from_be_bytes(w.try_into().expect("four bytes"))).collect();
    let mut begin = 0;
    let mut zeros = 0;
    for n in 0..=words.len() {
        zeros = if words.get(n) == Some(&0) { zeros + 1 } else { 0 };
        if n < words.len() && kind(words[n]).is_some() && zeros < PADDING {
            continue;
        }
        let stretch = &words[begin..n];
        begin = n + 1;
        if stretch.len() < SHORTEST || stretch.iter().filter(|&&w| is_vector(w)).count() < VECTORS {
            continue;
        }
        let mut at = 0;
        while at < stretch.len() {
            let len = length(stretch[at..].iter().copied());
            if len == 0 {
                at += 1;
                continue;
            }
            let run = stretch[at..at + len].to_vec();
            if seen.insert(run.clone()) {
                out.push(run);
            }
            at += len;
        }
    }
}

/// The instructions of one function.
#[derive(Default)]
struct Body {
    out: String,
    values: u32,
}

impl Body {
    /// Add an instruction that has a value, and return its name.
    fn value(&mut self, instruction: std::fmt::Arguments) -> String {
        self.values += 1;
        let name = format!("%v{}", self.values);
        _ = writeln!(self.out, "  {name} = {instruction}");
        name
    }

    fn line(&mut self, instruction: std::fmt::Arguments) {
        _ = writeln!(self.out, "  {instruction}");
    }

    fn field(&mut self, offset: usize) -> String {
        self.value(format_args!("getelementptr i8, ptr %s, i64 {offset}"))
    }

    fn register(&mut self, r: u32) -> String {
        if r == 0 {
            return "0".into();
        }
        let at = self.field(offset_of!(Rsp, r) + 4 * r as usize);
        self.value(format_args!("load i32, ptr {at}"))
    }

    fn set(&mut self, r: u32, value: &str) {
        if r != 0 {
            let at = self.field(offset_of!(Rsp, r) + 4 * r as usize);
            self.line(format_args!("store i32 {value}, ptr {at}"));
        }
    }

    /// The runtime's function `funct` of a table of them.
    fn operation(&mut self, table: &str, funct: u32) -> String {
        let at = self.value(format_args!("getelementptr ptr, ptr @{table}, i64 {funct}"));
        self.value(format_args!("load ptr, ptr {at}"))
    }

    /// One instruction other than a jump.
    fn statement(&mut self, word: u32) {
        let (rs, rt, rd) = (word >> 21 & 31, word >> 16 & 31, word >> 11 & 31);
        let shift = word >> 6 & 31;
        let simm = word as u16 as i16 as i32;
        let imm = word & 0xffff;
        match word >> 26 {
            0 if rd == 0 => {}
            0 => {
                let (s, t) = (self.register(rs), self.register(rt));
                let funct = word & 63;
                // A shift by a register takes its low bits only.
                let amount = match funct {
                    4 | 6 | 7 => self.value(format_args!("and i32 {s}, 31")),
                    _ => shift.to_string(),
                };
                let value = match funct {
                    0 | 4 => self.value(format_args!("shl i32 {t}, {amount}")),
                    2 | 6 => self.value(format_args!("lshr i32 {t}, {amount}")),
                    3 | 7 => self.value(format_args!("ashr i32 {t}, {amount}")),
                    32 | 33 => self.value(format_args!("add i32 {s}, {t}")),
                    34 | 35 => self.value(format_args!("sub i32 {s}, {t}")),
                    36 => self.value(format_args!("and i32 {s}, {t}")),
                    37 => self.value(format_args!("or i32 {s}, {t}")),
                    38 => self.value(format_args!("xor i32 {s}, {t}")),
                    39 => {
                        let or = self.value(format_args!("or i32 {s}, {t}"));
                        self.value(format_args!("xor i32 {or}, -1"))
                    }
                    _ => {
                        let order = if funct == 42 { "slt" } else { "ult" };
                        let less = self.value(format_args!("icmp {order} i32 {s}, {t}"));
                        self.value(format_args!("zext i1 {less} to i32"))
                    }
                };
                self.set(rd, &value);
            }
            8..=14 => {
                let s = self.register(rs);
                let value = match word >> 26 {
                    8 | 9 => self.value(format_args!("add i32 {s}, {simm}")),
                    10 | 11 => {
                        let order = if word >> 26 == 10 { "slt" } else { "ult" };
                        let less = self.value(format_args!("icmp {order} i32 {s}, {simm}"));
                        self.value(format_args!("zext i1 {less} to i32"))
                    }
                    12 => self.value(format_args!("and i32 {s}, {imm}")),
                    13 => self.value(format_args!("or i32 {s}, {imm}")),
                    _ => self.value(format_args!("xor i32 {s}, {imm}")),
                };
                self.set(rt, &value);
            }
            15 => self.set(rt, &(imm << 16).to_string()),
            18 if rs & 16 != 0 => {
                // `vnop` and `vnull` do nothing.
                if !matches!(word & 63, 55 | 63) {
                    let f = self.operation("blrt_rsp_vector", word & 63);
                    self.line(format_args!("call void {f}(ptr %s, i32 {word})"));
                }
            }
            18 => self.line(format_args!("call void @blrt_rsp_move(ptr %s, i32 {word})")),
            50 | 58 => {
                let table = if word >> 26 == 50 { "blrt_rsp_load" } else { "blrt_rsp_store" };
                let f = self.operation(table, rd);
                self.line(format_args!("call void {f}(ptr %s, ptr %m, i32 {word})"));
            }
            op => {
                let s = self.register(rs);
                let address = self.value(format_args!("add i32 {s}, {simm}"));
                let size = match op {
                    32 | 36 | 40 => 1,
                    33 | 37 | 41 => 2,
                    _ => 4,
                };
                if op >= 40 {
                    let t = self.register(rt);
                    self.line(format_args!("call void @blrt_rsp_write(ptr %m, i32 {address}, i32 {size}, i32 {t})"));
                } else {
                    let signed = u32::from(op < 35);
                    let v = self.value(format_args!("call i32 @blrt_rsp_read(ptr %m, i32 {address}, i32 {size}, i32 {signed})"));
                    self.set(rt, &v);
                }
            }
        }
    }

    /// The jump at offset `n`: the address it leads to, settled before its
    /// delay slot.
    fn jump(&mut self, word: u32, n: usize) -> String {
        let (rs, rt, rd) = (word >> 21 & 31, word >> 16 & 31, word >> 11 & 31);
        let simm = word as u16 as i16 as i32;
        let (s, t) = (self.register(rs), self.register(rt));
        let link = self.value(format_args!("add i32 %base, {}", 4 * n + 8));
        let link = self.value(format_args!("and i32 {link}, 4092"));
        let (test, linked) = match word >> 26 {
            0 => (None, if word & 63 == 9 { rd } else { 0 }),
            1 => (Some((if rt & 1 == 0 { "slt" } else { "sge" }, "0".to_string())), if rt & 16 != 0 { 31 } else { 0 }),
            2 | 3 => (None, if word >> 26 == 3 { 31 } else { 0 }),
            4 => (Some(("eq", t)), 0),
            5 => (Some(("ne", t)), 0),
            6 => (Some(("sle", "0".to_string())), 0),
            _ => (Some(("sgt", "0".to_string())), 0),
        };
        let to = match test {
            Some((order, with)) => {
                let taken = self.value(format_args!("icmp {order} i32 {s}, {with}"));
                let target = self.value(format_args!("add i32 %base, {}", (4 * n as i32 + 4) + (simm << 2)));
                self.value(format_args!("select i1 {taken}, i32 {target}, i32 {link}"))
            }
            None if word >> 26 == 0 => s,
            None => (word << 2 & 0xffc).to_string(),
        };
        self.set(linked, &link);
        to
    }
}

fn function(out: &mut String, number: usize, run: &[u32]) {
    let bytes: String = run.iter().flat_map(|w| w.to_be_bytes()).map(|b| format!("\\{b:02X}")).collect();
    _ = writeln!(out, "@w{number} = internal constant [{} x i8] c\"{bytes}\"", 4 * run.len());
    let jumps = run.len() >= 2 && kind(run[run.len() - 2]) == Some(Kind::Jump);
    // Where the run can be entered: not at the delay slot of its jump.
    let entries = run.len() - usize::from(jumps);

    let mut body = Body::default();
    let pc = body.field(offset_of!(Rsp, pc));
    let at = body.value(format_args!("load i32, ptr {pc}"));
    let skipped = body.value(format_args!("shl i32 %entry, 2"));
    body.line(format_args!("%base = sub i32 {at}, {skipped}"));
    let cases: String = (1..entries).map(|n| format!(" i32 {n}, label %i{n}")).collect();
    body.line(format_args!("switch i32 %entry, label %i0 [{cases} ]"));
    let mut to = None;
    for (n, &word) in run.iter().enumerate() {
        if n < entries {
            if n > 0 {
                body.line(format_args!("br label %i{n}"));
            }
            _ = writeln!(body.out, "i{n}:");
        }
        if jumps && n == run.len() - 2 {
            to = Some(body.jump(word, n));
        } else {
            body.statement(word);
        }
    }
    let to = to.unwrap_or_else(|| body.value(format_args!("add i32 %base, {}", 4 * run.len())));
    let here = body.value(format_args!("and i32 {to}, 4092"));
    body.line(format_args!("store i32 {here}, ptr {pc}"));
    let after = body.value(format_args!("add i32 {here}, 4"));
    let after = body.value(format_args!("and i32 {after}, 4092"));
    let next = body.field(offset_of!(Rsp, next));
    body.line(format_args!("store i32 {after}, ptr {next}"));
    _ = writeln!(out, "define internal void @f{number}(ptr %s, ptr %m, i32 %entry) {{\n{}  ret void\n}}", body.out);
}

/// The LLVM IR that recompiles the microcode found in these blocks of a
/// cartridge, or `None` if there is none.
pub fn source<'a>(blocks: impl IntoIterator<Item = &'a [u8]>) -> Option<String> {
    let mut all = vec![];
    let mut seen = HashSet::new();
    for block in blocks {
        runs(block, &mut all, &mut seen);
    }
    if all.is_empty() {
        return None;
    }
    let mut out = String::from(
        "; The signal processor's microcode, recompiled.\n\
         @blrt_rsp_vector = external global [64 x ptr]\n\
         @blrt_rsp_load = external global [32 x ptr]\n\
         @blrt_rsp_store = external global [32 x ptr]\n\
         declare void @blrt_rsp_move(ptr, i32)\n\
         declare i32 @blrt_rsp_read(ptr, i32, i32, i32)\n\
         declare void @blrt_rsp_write(ptr, i32, i32, i32)\n\
         declare void @blrt_rsp_register(ptr, i64)\n",
    );
    for (n, run) in all.iter().enumerate() {
        function(&mut out, n, run);
    }
    let list: Vec<String> =
        all.iter().enumerate().map(|(n, run)| format!("{{ ptr, i32, ptr }} {{ ptr @w{n}, i32 {}, ptr @f{n} }}", run.len())).collect();
    let count = all.len();
    _ = writeln!(out, "@runs = internal constant [{count} x {{ ptr, i32, ptr }}] [{}]", list.join(", "));
    _ = writeln!(out, "define internal void @register_runs() {{\n  call void @blrt_rsp_register(ptr @runs, i64 {count})\n  ret void\n}}");
    out.push_str("@llvm.global_ctors = appending global [1 x { i32, ptr, ptr }] [{ i32, ptr, ptr } { i32 65535, ptr @register_runs, ptr null }]\n");
    Some(out)
}
