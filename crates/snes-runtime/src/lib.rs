//! The library recompiled Super Nintendo programs link to: the entry points
//! that generated code calls (see `lift-llvm` for the contract), around
//! `snes-machine`.

#![allow(clippy::missing_safety_doc)]

use lift_runtime::abi::{Program, RawProgram};
use lift_runtime::Config;
use snes_machine::Machine;

/// The machine a CPU state pointer belongs to.
///
/// # Safety
/// `cpu` must be the pointer the dispatcher passed to the lifted function.
/// `Machine` is `repr(C)` with the CPU state first, so the addresses coincide.
unsafe fn machine<'a>(cpu: *mut Machine) -> &'a mut Machine {
    &mut *cpu
}

#[no_mangle]
pub unsafe extern "C" fn blrt_load8(cpu: *mut Machine, a: u64) -> u8 {
    machine(cpu).load(a as u32)
}
#[no_mangle]
pub unsafe extern "C" fn blrt_store8(cpu: *mut Machine, a: u64, v: u8) {
    machine(cpu).store(a as u32, v)
}
#[no_mangle]
pub unsafe extern "C" fn blrt_tick(cpu: *mut Machine) {
    machine(cpu).tick()
}
#[no_mangle]
pub unsafe extern "C" fn blrt_call_indirect(cpu: *mut Machine, ret: u64) {
    machine(cpu).call_indirect(ret)
}
#[no_mangle]
pub unsafe extern "C" fn w65816_wai(cpu: *mut Machine) {
    machine(cpu).wait()
}
#[no_mangle]
pub unsafe extern "C" fn w65816_stp(cpu: *mut Machine) {
    machine(cpu).halt()
}
#[no_mangle]
pub extern "C" fn w65816_decimal(a: u32, m: u32, how: u32) -> u32 {
    lift_65816::decimal(a, m, how)
}

fn start(program: Program) -> Result<(), String> {
    let mut config = Config::parse(std::env::args().skip(1))?;
    let exe = std::env::current_exe().unwrap_or_default();
    config.title = exe.file_stem().map_or("Super Nintendo".into(), |s| s.to_string_lossy().into_owned());
    if config.save.is_none() && !config.headless {
        config.save = Some(exe.with_extension("sav"));
    }
    snes_machine::play(program, config)
}

#[no_mangle]
pub unsafe extern "C" fn blrt_main(raw: *const RawProgram, _argc: i32, _argv: *const *const u8) -> i32 {
    // Guest calls nest on the host stack, so use a generous one.
    let result = Program::from_raw(raw).and_then(|p| {
        std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn(move || start(p))
            .map_err(|e| e.to_string())?
            .join()
            .unwrap_or_else(|_| Err("the runtime panicked".into()))
    });
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}