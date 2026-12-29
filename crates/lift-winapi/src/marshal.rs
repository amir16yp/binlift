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
    set("fs_base", offset(segment_base(4)));
    set("xmm0", offset(ymm(0, 0)));
    set("xmm6", offset(ymm(6, 0)));
    set("budget", LAYOUT.budget_offset);
    set("depth", LAYOUT.depth_offset);
    set("selectors", std::mem::offset_of!(lift_x86::state::State, sel) as u32);
    set("gdt_base", std::mem::offset_of!(lift_x86::state::State, system.gdtr.base) as u32);
    set("x87", std::mem::offset_of!(lift_x86::state::State, fpu) as u32);
    out
}

/// The type a host function sees.
fn host_type(t: &str) -> &str {
    match t {
        "wstr" | "path" | "wpath" | "file" | "cpu" | "va" => "ptr",
        "ok" => "i32",
        "q64" => "i64",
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
        Kind::Constant { ret, value, .. } => (if ret == "ptr" { "i64" } else { ret.as_str() }, value.clone()),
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

/// The same for 32-bit code: everything is on the stack, in slots of 4 bytes,
/// and the function removes its arguments unless there may be any number.
/// Pointers are guest addresses, which `bl32.host` turns into the process's own.
pub fn take_arguments32(api: &Api, externs: &mut BTreeMap<String, String>) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "define internal void @{}(ptr %cpu) {{", api.symbol());
    let _ = writeln!(o, "  %sp.p = getelementptr i8, ptr %cpu, i64 {}", offset(gpr(4)));
    let _ = writeln!(o, "  %sp = load i32, ptr %sp.p");
    let mut declare = |ret: &str, name: &str, params: &str| {
        externs.insert(name.into(), format!("declare {ret} @{name}({params})\n"));
    };
    declare("ptr", "bl32.host", "i32");
    let none = String::new();
    let (ret, params, host, blocks, constant) = match &api.kind {
        Kind::Call { ret, params, host, blocks } => (ret, params, host, blocks, None),
        Kind::Constant { ret, params, value } => (ret, params, &none, &false, Some(value)),
        Kind::Data { .. } => unreachable!("{}: 32-bit programs share no variables", api.name),
    };
    let (mut slot, mut args, mut owned, mut variadic) = (0u32, Vec::new(), Vec::new(), false);
    for (n, t) in params.iter().enumerate() {
        if t == "cpu" {
            args.push("ptr %cpu".to_string());
            continue;
        }
        let _ = writeln!(o, "  %a{n}.a = add i32 %sp, {}\n  %a{n}.p = call ptr @bl32.host(i32 %a{n}.a)", 4 + 4 * slot);
        if t == "va" {
            variadic = true;
            args.push(format!("ptr %a{n}.p"));
            continue;
        }
        let kind = host_type(t);
        match kind {
            "ptr" => {
                let raw = if converter(t).is_some() { ".raw" } else { "" };
                let _ = writeln!(o, "  %a{n}.g = load i32, ptr %a{n}.p, align 4\n  %a{n}{raw} = call ptr @bl32.host(i32 %a{n}.g)");
                if let Some(f) = converter(t) {
                    let _ = writeln!(o, "  %a{n} = call ptr @{f}(ptr %a{n}.raw)");
                    declare("ptr", f, "ptr");
                    if t != "file" {
                        owned.push(n);
                    }
                }
            }
            // Numbers of 64 bits are two slots.
            "i64" if t == "q64" => {
                let _ = writeln!(o, "  %a{n} = load i64, ptr %a{n}.p, align 4");
            }
            // Handles and sizes are a slot, and -1 stays -1.
            "i64" => {
                let _ = writeln!(o, "  %a{n}.g = load i32, ptr %a{n}.p, align 4\n  %a{n} = sext i32 %a{n}.g to i64");
            }
            _ => {
                let _ = writeln!(o, "  %a{n} = load {kind}, ptr %a{n}.p, align 4");
            }
        }
        let widen = match t.as_str() {
            "s8" | "s16" => "signext ",
            "i8" | "i16" => "zeroext ",
            _ => "",
        };
        args.push(format!("{kind} {widen}%a{n}"));
        slot += if kind == "double" || t == "q64" { 2 } else { 1 };
    }
    if *blocks {
        o += "  call void @bl.leave()\n";
    }
    let kind = host_type(ret);
    let assign = if kind == "void" { "" } else { "%r = " };
    if let Some(value) = constant {
        if kind != "void" {
            let value = if kind == "ptr" { "null" } else { value };
            let _ = writeln!(o, "  %r = select i1 true, {kind} {value}, {kind} {value}");
        }
    } else {
        let _ = writeln!(o, "  {assign}call {kind} @{host}({})", args.join(", "));
        let types: Vec<&str> = params.iter().map(|p| host_type(p)).collect();
        declare(kind, host, &types.join(", "));
    }
    if *blocks {
        o += "  call void @bl.enter()\n";
        declare("void", "bl.leave", "");
        declare("void", "bl.enter", "");
    }
    // It has set the registers itself.
    if ret == "jump" {
        o += "  ret void\n}\n";
        return o;
    }
    if ret == "ok" {
        o += "  %ok = call i32 @bl.result(i32 %r)\n";
        declare("i32", "bl.result", "i32");
    }
    for n in owned {
        let _ = writeln!(o, "  call void @bl.free(ptr %a{n})");
        declare("void", "bl.free", "ptr");
    }
    let value = if ret == "ok" { "%ok" } else { "%r" };
    let result = match kind {
        "void" => None,
        // 32-bit code returns decimals on the FPU stack.
        "float" => {
            declare("void", "bl32.push", "ptr, double");
            let _ = writeln!(o, "  %d = fpext float {value} to double\n  call void @bl32.push(ptr %cpu, double %d)");
            None
        }
        "double" => {
            declare("void", "bl32.push", "ptr, double");
            let _ = writeln!(o, "  call void @bl32.push(ptr %cpu, double {value})");
            None
        }
        // And numbers of 64 bits in EDX:EAX.
        "i64" if ret == "q64" => {
            let _ = writeln!(
                o,
                "  %w = and i64 {value}, 4294967295\n  %up = lshr i64 {value}, 32\n  %d.p = getelementptr i8, ptr %cpu, i64 {}\n  store i64 %up, ptr %d.p",
                offset(gpr(2))
            );
            Some("%w")
        }
        "ptr" => {
            declare("i32", "bl32.guest", "ptr");
            let _ = writeln!(o, "  %g = call i32 @bl32.guest(ptr {value})\n  %w = zext i32 %g to i64");
            Some("%w")
        }
        "i64" => Some(value),
        t => {
            let _ = writeln!(o, "  %w = zext {t} {value} to i64");
            Some("%w")
        }
    };
    if let Some(v) = result {
        let _ = writeln!(o, "  %x.p = getelementptr i8, ptr %cpu, i64 {}\n  store i64 {v}, ptr %x.p", offset(gpr(0)));
    }
    let pop = 4 + if variadic || api.cdecl { 0 } else { 4 * slot };
    let _ = writeln!(
        o,
        "  %ret.p = call ptr @bl32.host(i32 %sp)\n  %ret = load i32, ptr %ret.p, align 4\n  %ret.w = zext i32 %ret to i64\n  %pc.p = getelementptr i8, ptr %cpu, i64 {}\n  store i64 %ret.w, ptr %pc.p\n  %sp.n = add i32 %sp, {pop}\n  store i32 %sp.n, ptr %sp.p\n  ret void\n}}",
        offset(PC)
    );
    o
}
