//! The code between a call as lifted x86-64 makes it and a function of the
//! host: arguments out of the guest's registers and stack, the result back.

use crate::{Api, Kind};
use lift_core::RegId;
use lift_x86::state::{gpr, segment_base, ymm, LAYOUT, MODE, MXCSR, PC, REGISTERS};
use std::collections::BTreeMap;
use std::fmt::Write as _;

fn offset(r: RegId) -> u32 {
    REGISTERS[r.0 as usize].offset
}

/// Put the layout of the CPU state into IR.
pub fn fill(text: &str) -> String {
    let mut out = text.to_string();
    let mut set = |name: &str, v: u32| out = out.replace(&format!("${{{name}}}"), &v.to_string());
    for (n, name) in ["rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi"].iter().enumerate() {
        set(name, offset(gpr(n as u8)));
    }
    for n in 8..16 {
        set(&format!("r{n}"), offset(gpr(n)));
    }
    set("rip", offset(PC));
    set("mode", offset(MODE));
    set("mxcsr", offset(MXCSR));
    set("gs_base", offset(segment_base(5)));
    set("xmm0", offset(ymm(0, 0)));
    set("xmm6", offset(ymm(6, 0)));
    set("budget", LAYOUT.budget_offset);
    set("depth", LAYOUT.depth_offset);
    out
}

/// The type a host function sees.
fn host_type(t: &str) -> &str {
    match t {
        "wstr" | "path" | "wpath" | "file" | "cpu" | "va" => "ptr",
        "ok" => "i32",
        "s8" => "i8",
        "s16" => "i16",
        "jump" => "void",
        t => t,
    }
}

/// The functions that convert an argument.
fn converter(t: &str) -> Option<&'static str> {
    match t {
        "wstr" => Some("bl.narrow"),
        "path" => Some("bl.path"),
        "wpath" => Some("bl.wpath"),
        "file" => Some("bl.file"),
        _ => None,
    }
}

/// A function that takes the CPU state, for the lifted code to call. Adds the
/// declarations it needs to `externs`, by name.
pub fn take_arguments(api: &Api, externs: &mut BTreeMap<String, String>) -> String {
    const INTEGERS: [u8; 4] = [1, 2, 8, 9];
    let mut o = String::new();
    let _ = writeln!(o, "define internal void @{}(ptr %cpu) {{", api.symbol());
    let _ = writeln!(o, "  %sp.p = getelementptr i8, ptr %cpu, i64 {}", offset(gpr(4)));
    let _ = writeln!(o, "  %sp = load i64, ptr %sp.p");
    let mut declare = |ret: &str, name: &str, params: &str| {
        externs.insert(name.into(), format!("declare {ret} @{name}({params})\n"));
    };
    let (ret, value) = match &api.kind {
        // A pointer that is always the same is written as a number.
        Kind::Constant { ret, value } => (if ret == "ptr" { "i64" } else { ret.as_str() }, value.clone()),
        Kind::Data { .. } => unreachable!("variables are not called"),
        Kind::Call { ret, params, host, blocks } => {
            let (mut n, mut args, mut owned) = (0u32, Vec::new(), Vec::new());
            for t in params {
                if t == "cpu" {
                    args.push("ptr %cpu".to_string());
                    continue;
                }
                if t == "va" {
                    // Give the registers their place on the stack, which is
                    // where the caller has the other arguments.
                    for m in n..4 {
                        let r = offset(gpr(INTEGERS[m as usize]));
                        let _ = writeln!(
                            o,
                            "  %h{m}.p = getelementptr i8, ptr %cpu, i64 {r}\n  %h{m} = load i64, ptr %h{m}.p\n  %h{m}.a = add i64 %sp, {}\n  %h{m}.s = inttoptr i64 %h{m}.a to ptr\n  store i64 %h{m}, ptr %h{m}.s",
                            8 + 8 * m
                        );
                    }
                    let _ = writeln!(o, "  %va.a = add i64 %sp, {}\n  %va = inttoptr i64 %va.a to ptr", 8 + 8 * n);
                    args.push("ptr %va".to_string());
                    continue;
                }
                let host = host_type(t);
                if n < 4 {
                    let r = if matches!(host, "double" | "float") { ymm(n as u8, 0) } else { gpr(INTEGERS[n as usize]) };
                    let _ = writeln!(o, "  %a{n}.p = getelementptr i8, ptr %cpu, i64 {}", offset(r));
                } else {
                    let _ = writeln!(o, "  %a{n}.a = add i64 %sp, {}\n  %a{n}.p = inttoptr i64 %a{n}.a to ptr", 8 + 8 * n);
                }
                let raw = if converter(t).is_some() { ".raw" } else { "" };
                let _ = writeln!(o, "  %a{n}{raw} = load {host}, ptr %a{n}.p");
                if let Some(f) = converter(t) {
                    let _ = writeln!(o, "  %a{n} = call ptr @{f}(ptr %a{n}.raw)");
                    declare("ptr", f, "ptr");
                    if t != "file" {
                        owned.push(n);
                    }
                }
                // The caller widens small values, by their sign.
                let widen = match t.as_str() {
                    "s8" | "s16" => "signext ",
                    "i8" | "i16" => "zeroext ",
                    _ => "",
                };
                args.push(format!("{host} {widen}%a{n}"));
                n += 1;
            }
            if *blocks {
                o += "  call void @bl.leave()\n";
            }
            let kind = host_type(ret);
            let assign = if kind == "void" { "" } else { "%r = " };
            let _ = writeln!(o, "  {assign}call {kind} @{host}({})", args.join(", "));
            let types: Vec<&str> = params.iter().map(|p| host_type(p)).collect();
            declare(kind, host, &types.join(", "));
            if *blocks {
                o += "  call void @bl.enter()\n";
                declare("void", "bl.leave", "");
                declare("void", "bl.enter", "");
            }
            if ret == "ok" {
                o += "  %ok = call i32 @bl.result(i32 %r)\n";
                declare("i32", "bl.result", "i32");
            }
            for n in owned {
                let _ = writeln!(o, "  call void @bl.free(ptr %a{n})");
                declare("void", "bl.free", "ptr");
            }
            (ret.as_str(), if ret == "ok" { "%ok" } else { "%r" }.to_string())
        }
    };
    if ret == "jump" {
        o += "  ret void\n}\n";
        return o;
    }
    let kind = host_type(ret);
    match kind {
        "void" => {}
        "float" | "double" => {
            let _ = writeln!(
                o,
                "  %x.p = getelementptr i8, ptr %cpu, i64 {}\n  store i64 0, ptr %x.p\n  store {kind} {value}, ptr %x.p",
                offset(ymm(0, 0))
            );
        }
        _ => {
            let wide = match kind {
                "i64" => format!("i64 {value}"),
                "ptr" if value == "0" => "ptr null".to_string(),
                "ptr" => format!("ptr {value}"),
                t => {
                    let _ = writeln!(o, "  %w = zext {t} {value} to i64");
                    "i64 %w".to_string()
                }
            };
            let _ = writeln!(o, "  %x.p = getelementptr i8, ptr %cpu, i64 {}\n  store {wide}, ptr %x.p", offset(gpr(0)));
        }
    }
    // Return: the address is on the stack.
    let _ = writeln!(
        o,
        "  %ret.p = inttoptr i64 %sp to ptr\n  %ret = load i64, ptr %ret.p\n  %pc.p = getelementptr i8, ptr %cpu, i64 {}\n  store i64 %ret, ptr %pc.p\n  %sp.n = add i64 %sp, 8\n  store i64 %sp.n, ptr %sp.p\n  ret void\n}}",
        offset(PC)
    );
    o
}
