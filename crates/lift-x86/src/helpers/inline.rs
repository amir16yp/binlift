//! LLVM IR for the helpers that lifted code calls most, to be put into its
//! modules and inlined there. The operation is a constant at each call, so what
//! is left is its own instructions; the rest still goes to the runtime.
//!
//! The vector operations are written here; the x87 ones are `x87.c`.

use super::vector::Code;
use super::{PURE, STATE};
use crate::state::{Fpu, State};
use std::fmt::Write;
use std::mem::offset_of;
use std::sync::LazyLock;

/// The function to call instead of `helper` and the definitions it needs.
pub fn inline(helper: &str) -> Option<(&'static str, &'static str)> {
    static VECTOR: LazyLock<String> = LazyLock::new(vector);
    static X87: LazyLock<String> = LazyLock::new(x87);
    match helper {
        PURE => Some((PURE_INLINE, &VECTOR)),
        STATE => Some((STATE_INLINE, &X87)),
        _ => None,
    }
}

const PURE_INLINE: &str = "x86_pure_inline";
const STATE_INLINE: &str = "x86_state_inline";

/// `x87.c` as compiled, made fit to be part of another module.
fn x87() -> String {
    let compiled = include_str!("x87.ll");
    let defined: Vec<&str> = compiled
        .lines()
        .filter(|l| l.starts_with("define "))
        .filter_map(|l| l.split_once('@')?.1.split_once('(').map(|n| n.0))
        .collect();
    let mut out = String::new();
    for line in compiled.lines() {
        if ["source_filename", "target ", "attributes ", "!", ";"].iter().any(|p| line.starts_with(p)) {
            continue;
        }
        // Attributes and metadata, which other versions may not know.
        let line = line.split(", !").next().unwrap_or(line).replace(" captures(none)", "");
        let mut words: Vec<&str> = line.split(' ').collect();
        words.retain(|w| !(w.len() > 1 && w.starts_with('#') && w[1..].bytes().all(|b| b.is_ascii_digit())));
        let mut line = words.join(" ");
        if line.starts_with("define ") {
            line = line.replace("define internal ", "define ").replace("define ", "define internal ");
            line = line.replace(") {", ") alwaysinline {");
        }
        // Names that nothing else in a module has.
        for name in &defined {
            if !name.starts_with("x87_") {
                line = line.replace(&format!("@{name}("), &format!("@x87_{name}("));
            }
        }
        out.push_str(&line);
        out.push('\n');
    }
    let unit = offset_of!(State, fpu);
    write!(
        out,
        "declare i64 @{STATE}(ptr, i32, i64, i64)
define internal i64 @{STATE_INLINE}(ptr %cpu, i32 %operation, i64 %a, i64 %b) alwaysinline {{
entry:
  %out = alloca i64, align 8
  %kind = and i32 %operation, 255
  %x87 = icmp eq i32 %kind, 0
  br i1 %x87, label %try, label %call
try:
  %opcode = lshr i32 %operation, 8
  %unit = getelementptr i8, ptr %cpu, i64 {unit}
  %done = call i32 @x87_fast(ptr %unit, i32 %opcode, i64 %a, ptr %out)
  %handled = icmp ne i32 %done, 0
  br i1 %handled, label %fast, label %call
fast:
  %value = load i64, ptr %out, align 8
  ret i64 %value
call:
  %result = call i64 @{STATE}(ptr %cpu, i32 %operation, i64 %a, i64 %b)
  ret i64 %result
}}"
    )
    .unwrap();
    out
}

/// Offsets `x87.c` takes for granted.
const _: () = {
    assert!(offset_of!(Fpu, regs) == 0);
    assert!(std::mem::size_of::<(u64, u16)>() == 16);
    assert!(offset_of!((u64, u16), 0) == 0 && offset_of!((u64, u16), 1) == 8);
    assert!(offset_of!(Fpu, control) == 128 && offset_of!(Fpu, status) == 130);
    assert!(offset_of!(Fpu, empty) == 132 && offset_of!(Fpu, opcode) == 134);
    assert!(offset_of!(Fpu, underflow) == 136);
};

/// How an operation on the lanes of two quadwords reads in IR.
enum Lanes {
    /// An instruction, and the width of a lane.
    Plain(&'static str, u32),
    /// An intrinsic.
    Call(&'static str, u32),
    Compare(&'static str, u32),
    /// The result is the first operand where the comparison holds.
    Pick(&'static str, u32),
    Average(u32),
    /// The high half of signed or unsigned 16-bit products.
    High(&'static str),
    /// A shift of every lane by the same count: larger counts than the lane
    /// clear it, or for an arithmetic shift fill it with its sign.
    Shift(&'static str, u32),
    /// Lanes narrowed with saturation, from this width, to a signed or unsigned
    /// range.
    Pack(u32, bool),
    /// The lanes of the low or high halves, taking turns.
    Unpack(u32, bool),
    MultiplyAdd,
    Differences,
    Widen,
}

fn operations() -> Vec<(Code, Lanes)> {
    use Code::*;
    use Lanes::*;
    vec![
        (AddB, Plain("add", 8)), (AddW, Plain("add", 16)), (AddD, Plain("add", 32)),
        (SubB, Plain("sub", 8)), (SubW, Plain("sub", 16)), (SubD, Plain("sub", 32)),
        (MulLoW, Plain("mul", 16)),
        (AddSB, Call("sadd.sat", 8)), (AddSW, Call("sadd.sat", 16)),
        (AddUsB, Call("uadd.sat", 8)), (AddUsW, Call("uadd.sat", 16)),
        (SubSB, Call("ssub.sat", 8)), (SubSW, Call("ssub.sat", 16)),
        (SubUsB, Call("usub.sat", 8)), (SubUsW, Call("usub.sat", 16)),
        (CmpEqB, Compare("eq", 8)), (CmpEqW, Compare("eq", 16)), (CmpEqD, Compare("eq", 32)),
        (CmpGtB, Compare("sgt", 8)), (CmpGtW, Compare("sgt", 16)), (CmpGtD, Compare("sgt", 32)),
        (MinUb, Pick("ult", 8)), (MaxUb, Pick("ugt", 8)), (MinSw, Pick("slt", 16)), (MaxSw, Pick("sgt", 16)),
        (AvgB, Average(8)), (AvgW, Average(16)),
        (MulHiW, High("sext")), (MulHiUw, High("zext")),
        (SrlW, Shift("lshr", 16)), (SrlD, Shift("lshr", 32)), (SrlQ, Shift("lshr", 64)),
        (SraW, Shift("ashr", 16)), (SraD, Shift("ashr", 32)),
        (SllW, Shift("shl", 16)), (SllD, Shift("shl", 32)), (SllQ, Shift("shl", 64)),
        (PackSsWb, Pack(16, true)), (PackSsDw, Pack(32, true)), (PackUsWb, Pack(16, false)),
        (UnpackLoB, Unpack(8, false)), (UnpackHiB, Unpack(8, true)),
        (UnpackLoW, Unpack(16, false)), (UnpackHiW, Unpack(16, true)),
        (UnpackLoD, Unpack(32, false)), (UnpackHiD, Unpack(32, true)),
        (MaddWd, MultiplyAdd), (SadBw, Differences), (MulUdq, Widen),
    ]
}

/// The body of one operation on `%a` and `%b`, returning.
fn body(kind: &Lanes, out: &mut String, declarations: &mut std::collections::BTreeSet<String>) {
    let mut line = |s: String| {
        out.push_str("  ");
        out.push_str(&s);
        out.push('\n');
    };
    let vector = |bits: u32| format!("<{} x i{bits}>", 64 / bits);
    // Both operands as vectors.
    let operands = |t: &str, line: &mut dyn FnMut(String)| {
        line(format!("%x = bitcast i64 %a to {t}"));
        line(format!("%y = bitcast i64 %b to {t}"));
    };
    let finish = |t: &str, v: &str, line: &mut dyn FnMut(String)| {
        line(format!("%r = bitcast {t} {v} to i64"));
        line("ret i64 %r".into());
    };
    match *kind {
        Lanes::Plain(op, bits) => {
            let t = vector(bits);
            operands(&t, &mut line);
            line(format!("%v = {op} {t} %x, %y"));
            finish(&t, "%v", &mut line);
        }
        Lanes::Call(name, bits) => {
            let t = vector(bits);
            let function = format!("@llvm.{name}.v{}i{bits}", 64 / bits);
            declarations.insert(format!("declare {t} {function}({t}, {t})"));
            operands(&t, &mut line);
            line(format!("%v = call {t} {function}({t} %x, {t} %y)"));
            finish(&t, "%v", &mut line);
        }
        Lanes::Compare(op, bits) => {
            let (t, n) = (vector(bits), 64 / bits);
            operands(&t, &mut line);
            line(format!("%c = icmp {op} {t} %x, %y"));
            line(format!("%v = sext <{n} x i1> %c to {t}"));
            finish(&t, "%v", &mut line);
        }
        Lanes::Pick(op, bits) => {
            let (t, n) = (vector(bits), 64 / bits);
            operands(&t, &mut line);
            line(format!("%c = icmp {op} {t} %x, %y"));
            line(format!("%v = select <{n} x i1> %c, {t} %x, {t} %y"));
            finish(&t, "%v", &mut line);
        }
        Lanes::Average(bits) => {
            let (t, n) = (vector(bits), 64 / bits);
            let wide = format!("<{n} x i{}>", 2 * bits);
            let ones = vec![format!("i{} 1", 2 * bits); n as usize].join(", ");
            operands(&t, &mut line);
            line(format!("%wx = zext {t} %x to {wide}"));
            line(format!("%wy = zext {t} %y to {wide}"));
            line(format!("%s = add {wide} %wx, %wy"));
            line(format!("%u = add {wide} %s, <{ones}>"));
            line(format!("%h = lshr {wide} %u, <{ones}>"));
            line(format!("%v = trunc {wide} %h to {t}"));
            finish(&t, "%v", &mut line);
        }
        Lanes::High(extend) => {
            operands("<4 x i16>", &mut line);
            line(format!("%wx = {extend} <4 x i16> %x to <4 x i32>"));
            line(format!("%wy = {extend} <4 x i16> %y to <4 x i32>"));
            line("%p = mul <4 x i32> %wx, %wy".into());
            line("%h = lshr <4 x i32> %p, <i32 16, i32 16, i32 16, i32 16>".into());
            line("%v = trunc <4 x i32> %h to <4 x i16>".into());
            finish("<4 x i16>", "%v", &mut line);
        }
        Lanes::Shift(op, bits) => {
            line(format!("%over = icmp uge i64 %b, {bits}"));
            if op == "ashr" {
                line(format!("%n = select i1 %over, i64 {}, i64 %b", bits - 1));
            } else {
                line(format!("%n = select i1 %over, i64 0, i64 %b"));
            }
            let v = if bits == 64 {
                line(format!("%v = {op} i64 %a, %n"));
                "%v".to_string()
            } else {
                let (t, n) = (vector(bits), 64 / bits);
                line(format!("%c = trunc i64 %n to i{bits}"));
                line(format!("%x = bitcast i64 %a to {t}"));
                line(format!("%one = insertelement {t} poison, i{bits} %c, i32 0"));
                let zeros = vec!["i32 0"; n as usize].join(", ");
                line(format!("%counts = shufflevector {t} %one, {t} poison, <{n} x i32> <{zeros}>"));
                line(format!("%s = {op} {t} %x, %counts"));
                line(format!("%v = bitcast {t} %s to i64"));
                "%v".to_string()
            };
            if op == "ashr" {
                line(format!("ret i64 {v}"));
            } else {
                line(format!("%r = select i1 %over, i64 0, i64 {v}"));
                line("ret i64 %r".into());
            }
        }
        Lanes::Pack(from, signed) => {
            let (to, n) = (from / 2, 128 / from);
            let t = vector(from);
            let wide = format!("<{n} x i{from}>");
            let narrow = format!("<{n} x i{to}>");
            let (low, high) = if signed { (-(1i64 << (to - 1)), (1i64 << (to - 1)) - 1) } else { (0, (1 << to) - 1) };
            let splat = |v: i64| vec![format!("i{from} {v}"); n as usize].join(", ");
            operands(&t, &mut line);
            let all: Vec<String> = (0..n).map(|i| format!("i32 {i}")).collect();
            line(format!("%both = shufflevector {t} %x, {t} %y, <{n} x i32> <{}>", all.join(", ")));
            line(format!("%c = icmp slt {wide} %both, <{}>", splat(low)));
            line(format!("%l = select <{n} x i1> %c, {wide} <{}>, {wide} %both", splat(low)));
            line(format!("%d = icmp sgt {wide} %l, <{}>", splat(high)));
            line(format!("%h = select <{n} x i1> %d, {wide} <{}>, {wide} %l", splat(high)));
            line(format!("%v = trunc {wide} %h to {narrow}"));
            finish(&narrow, "%v", &mut line);
        }
        Lanes::Unpack(bits, high) => {
            let (t, n) = (vector(bits), 64 / bits);
            let base = if high { n / 2 } else { 0 };
            let order: Vec<String> = (0..n / 2).map(|i| format!("i32 {}, i32 {}", base + i, n + base + i)).collect();
            operands(&t, &mut line);
            line(format!("%v = shufflevector {t} %x, {t} %y, <{n} x i32> <{}>", order.join(", ")));
            finish(&t, "%v", &mut line);
        }
        Lanes::MultiplyAdd => {
            operands("<4 x i16>", &mut line);
            line("%wx = sext <4 x i16> %x to <4 x i32>".into());
            line("%wy = sext <4 x i16> %y to <4 x i32>".into());
            line("%p = mul <4 x i32> %wx, %wy".into());
            line("%e = shufflevector <4 x i32> %p, <4 x i32> poison, <2 x i32> <i32 0, i32 2>".into());
            line("%o = shufflevector <4 x i32> %p, <4 x i32> poison, <2 x i32> <i32 1, i32 3>".into());
            line("%v = add <2 x i32> %e, %o".into());
            finish("<2 x i32>", "%v", &mut line);
        }
        Lanes::Differences => {
            for (name, ty) in [("usub.sat", "<8 x i8>"), ("vector.reduce.add", "i16")] {
                if ty == "i16" {
                    declarations.insert("declare i16 @llvm.vector.reduce.add.v8i16(<8 x i16>)".into());
                } else {
                    declarations.insert(format!("declare {ty} @llvm.{name}.v8i8({ty}, {ty})"));
                }
            }
            operands("<8 x i8>", &mut line);
            line("%g = call <8 x i8> @llvm.usub.sat.v8i8(<8 x i8> %x, <8 x i8> %y)".into());
            line("%l = call <8 x i8> @llvm.usub.sat.v8i8(<8 x i8> %y, <8 x i8> %x)".into());
            line("%d = or <8 x i8> %g, %l".into());
            line("%w = zext <8 x i8> %d to <8 x i16>".into());
            line("%s = call i16 @llvm.vector.reduce.add.v8i16(<8 x i16> %w)".into());
            line("%r = zext i16 %s to i64".into());
            line("ret i64 %r".into());
        }
        Lanes::Widen => {
            line("%x = and i64 %a, 4294967295".into());
            line("%y = and i64 %b, 4294967295".into());
            line("%r = mul i64 %x, %y".into());
            line("ret i64 %r".into());
        }
    }
}

fn vector() -> String {
    let mut functions = String::new();
    let mut declarations = std::collections::BTreeSet::new();
    let mut cases = String::new();
    let mut blocks = String::new();
    for (code, kind) in operations() {
        let n = code as u32;
        writeln!(functions, "define internal i64 @x86_vector_{n}(i64 %a, i64 %b) alwaysinline {{").unwrap();
        body(&kind, &mut functions, &mut declarations);
        functions.push_str("}\n");
        writeln!(cases, "    i32 {n}, label %case{n}").unwrap();
        writeln!(blocks, "case{n}:\n  %r{n} = call i64 @x86_vector_{n}(i64 %a, i64 %b)\n  ret i64 %r{n}").unwrap();
    }
    let declarations: String = declarations.into_iter().map(|d| d + "\n").collect();
    format!(
        "{declarations}{functions}declare i64 @{PURE}(i32, i64, i64, i64, i64) nounwind willreturn memory(none)
define internal i64 @{PURE_INLINE}(i32 %code, i64 %a, i64 %b, i64 %c, i64 %control) alwaysinline {{
entry:
  switch i32 %code, label %other [
{cases}  ]
{blocks}other:
  %r = call i64 @{PURE}(i32 %code, i64 %a, i64 %b, i64 %c, i64 %control)
  ret i64 %r
}}
"
    )
}

/// The operations written here, for a test to compare with the runtime's.
pub fn inlined() -> Vec<Code> {
    operations().into_iter().map(|o| o.0).collect()
}
