//! Recompiling Super FX code to LLVM IR, ahead of time.
//!
//! The code is in ROM, which never changes, so a block is known by where it
//! begins in the ROM. Each instruction of a block becomes a call of the
//! runtime's code for that very instruction. Almost any byte is one, so code
//! is only looked for where something leads: where a trial run entered it, the
//! targets of its branches and jumps, and the addresses the program names when
//! it starts the chip. The rest is left to the interpreter.
//!
//! A block can be left after any instruction, when the time it was given is up,
//! and taken up again at the next.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// Longer stretches are split.
const LONGEST: usize = 64;
/// Code that the program names stops within this many instructions.
const REACH: usize = 400;

fn length(opcode: u8) -> usize {
    match opcode {
        0x05..=0x0f | 0xa0..=0xaf => 2,
        0xf0..=0xff => 3,
        _ => 1,
    }
}

/// The offsets and opcodes of a block, and where it leads.
struct Block {
    code: Vec<u8>,
    next: Vec<usize>,
}

fn block(rom: &[u8], start: usize) -> Block {
    let mut code = vec![];
    let mut next = vec![];
    let mut at = start;
    // An address in the same bank of 32K, as the code has it.
    let near = |at: usize, address: u16| at & !0x7fff | (address & 0x7fff) as usize;
    let byte = |at: usize| rom.get(at).copied().unwrap_or(0);
    // Set when the instruction before jumps: this one is the last.
    let mut last = false;
    // The prefixes change what `IWT` and its like do.
    let mut prefixed = false;
    while at < rom.len() {
        let opcode = byte(at);
        code.push(opcode);
        let after = at + length(opcode);
        if last {
            break;
        }
        match opcode {
            0x00 => break,
            0x05..=0x0f => {
                next.push(after.wrapping_add_signed(byte(at + 1) as i8 as isize));
                if opcode != 0x05 {
                    next.push(after + 1);
                }
                last = true;
            }
            // `LOOP` may go on.
            0x3c => {
                next.push(after + 1);
                last = true;
            }
            0x98..=0x9d => last = true,
            // `LINK`: a call will come back here.
            0x91..=0x94 => next.push(after + (opcode & 15) as usize),
            0xfd | 0xff if !prefixed => {
                next.push(near(at, u16::from_le_bytes([byte(at + 1), byte(at + 2)])));
                last = opcode == 0xff;
            }
            _ => {}
        }
        prefixed = matches!(opcode, 0x3d..=0x3f);
        at = after;
        if code.len() >= LONGEST && !last && !prefixed {
            next.push(at);
            break;
        }
    }
    next.retain(|&n| n < rom.len());
    Block { code, next }
}

/// Addresses that the program's own code hands to a routine: a bank in `A` and
/// an address in `X`, then a long call.
fn named(rom: &[u8], banks: &BTreeSet<usize>, out: &mut BTreeSet<usize>) {
    for w in rom.windows(6) {
        let pair = match *w {
            [0xa9, bank, 0xa2, low, high, 0x22] => Some((bank, low, high)),
            [0xa2, low, high, 0xa9, bank, 0x22] => Some((bank, low, high)),
            _ => None,
        };
        let Some((bank, low, high)) = pair else { continue };
        let start = (bank as usize) << 15 | (u16::from_le_bytes([low, high]) & 0x7fff) as usize;
        if banks.contains(&(bank as usize)) && high >= 0x80 && start < rom.len() && stops(rom, start) {
            out.insert(start);
        }
    }
}

/// Whether the code from `start` comes to a `STOP`.
fn stops(rom: &[u8], start: usize) -> bool {
    let mut at = start;
    for _ in 0..REACH {
        match rom.get(at) {
            Some(0) => return true,
            Some(&opcode) => at += length(opcode),
            None => break,
        }
    }
    false
}

/// The LLVM IR for the code of `rom` that begins at `seen` and what it leads
/// to, or `None` if there is none.
pub fn source(rom: &[u8], seen: &BTreeSet<usize>) -> Option<String> {
    if seen.is_empty() {
        return None;
    }
    let banks = seen.iter().map(|&s| s >> 15).collect();
    let mut work: BTreeSet<usize> = seen.clone();
    named(rom, &banks, &mut work);
    let mut done = BTreeSet::new();
    let mut out = String::from(
        "; The Super FX's code, recompiled.\n\
         @blrt_gsu_steps = external global [256 x ptr]\n\
         declare void @blrt_gsu_register(ptr, i64)\n",
    );
    // Each place that can be entered: its block, and which instruction of it.
    let mut list = BTreeMap::new();
    while let Some(start) = work.pop_first() {
        if start >= rom.len() || !done.insert(start) {
            continue;
        }
        let b = block(rom, start);
        work.extend(b.next.iter().filter(|n| !done.contains(n)));
        _ = writeln!(out, "define internal i32 @g{start}(ptr %g, ptr %cart, i32 %first, i32 %left) {{");
        _ = writeln!(out, "  %stop = add i32 %first, %left");
        let cases: String = (1..b.code.len()).map(|n| format!(" i32 {n}, label %c{n}")).collect();
        _ = writeln!(out, "  switch i32 %first, label %c0 [{cases} ]");
        let mut at = start;
        for (n, &opcode) in b.code.iter().enumerate() {
            list.entry(at).and_modify(|e| if n == 0 { *e = (start, n) }).or_insert((start, n));
            at += length(opcode);
            _ = writeln!(out, "c{n}:");
            _ = writeln!(out, "  %a{n} = getelementptr ptr, ptr @blrt_gsu_steps, i64 {opcode}");
            _ = writeln!(out, "  %f{n} = load ptr, ptr %a{n}");
            _ = writeln!(out, "  %j{n} = call zeroext i1 %f{n}(ptr %g, ptr %cart)");
            let count = n + 1;
            _ = writeln!(out, "  %d{n} = sub i32 {count}, %first");
            if count == b.code.len() {
                _ = writeln!(out, "  ret i32 %d{n}");
                continue;
            }
            _ = writeln!(out, "  %e{n} = icmp eq i32 %stop, {count}");
            // The delay slot of a jump comes next, whatever it says.
            let leave = if jumps(&b.code, n) { format!("%e{n}") } else { format!("%x{n}") };
            if !jumps(&b.code, n) {
                _ = writeln!(out, "  %x{n} = or i1 %e{n}, %j{n}");
            }
            _ = writeln!(out, "  br i1 {leave}, label %r{n}, label %c{count}\nr{n}:\n  ret i32 %d{n}");
        }
        out.push_str("}\n");
    }
    let count = list.len();
    let list: Vec<String> = list
        .iter()
        .map(|(at, (start, first))| format!("{{ i32, i32, ptr }} {{ i32 {at}, i32 {first}, ptr @g{start} }}"))
        .collect();
    _ = writeln!(out, "@blocks = internal constant [{count} x {{ i32, i32, ptr }}] [{}]", list.join(", "));
    _ = writeln!(out, "define internal void @register_blocks() {{\n  call void @blrt_gsu_register(ptr @blocks, i64 {count})\n  ret void\n}}");
    out.push_str("@llvm.global_ctors = appending global [1 x { i32, ptr, ptr }] [{ i32, ptr, ptr } { i32 65535, ptr @register_blocks, ptr null }]\n");
    Some(out)
}

/// Whether instruction `n` of a block is the jump before its delay slot.
fn jumps(code: &[u8], n: usize) -> bool {
    n + 2 == code.len() && matches!(code[n], 0x05..=0x0f | 0x3c | 0x98..=0x9d | 0xff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_branches() {
        // inc r0; bne back; nop; stop
        let rom = [0xd0, 0x08, 0xfd, 0x01, 0x00, 0x01];
        let b = block(&rom, 0);
        assert_eq!((b.code.as_slice(), b.next.as_slice()), (&[0xd0, 0x08, 0x01][..], &[0, 4][..]));
        let ir = source(&rom, &[0].into()).unwrap();
        assert!(ir.contains("@g0(") && ir.contains("@g4(") && ir.contains("[4 x { i32, i32, ptr }]"), "{ir}");
    }
}
