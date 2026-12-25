//! Entry points called by generated code; see `lift-llvm` for the contract.
//! The header stored in the program tells which console it is for.

#![allow(clippy::missing_safety_doc)]

use lift_runtime::abi::{Program, RawProgram};
use lift_runtime::{Config, Host};
use mos6502_machine::{Console, Machine};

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
pub unsafe extern "C" fn blrt_resolve(cpu: *mut Machine, a: u64) -> u64 {
    machine(cpu).resolve(a as u16) as u64
}
#[no_mangle]
pub unsafe extern "C" fn blrt_call_indirect(cpu: *mut Machine, ret: u64) {
    machine(cpu).call_indirect(ret as u32)
}
#[no_mangle]
pub unsafe extern "C" fn m6502_sync(cpu: *mut Machine) {
    machine(cpu).remap()
}
#[no_mangle]
pub unsafe extern "C" fn m6502_block(cpu: *mut Machine, what: u64) {
    machine(cpu).block(what)
}
#[no_mangle]
pub unsafe extern "C" fn m6502_jam(cpu: *mut Machine, opcode: u32) {
    machine(cpu).jam(opcode as u8)
}

fn console(p: &Program) -> Option<&'static Console> {
    nes_runtime::console(&p.data)
        .or_else(|| atari_runtime::console(&p.data))
        .or_else(|| lynx_runtime::console(&p.data))
        .or_else(|| pce_runtime::console(&p.data))
}

fn start(program: Program) -> Result<(), String> {
    let mut config = Config::parse(std::env::args().skip(1))?;
    let console = console(&program).ok_or("the program does not say which console it is for")?;
    let exe = std::env::current_exe().unwrap_or_default();
    config.title = exe.file_stem().map_or(console.controller.name.into(), |s| s.to_string_lossy().into_owned());
    config.fps = console.fps;
    if config.save.is_none() && !config.headless {
        config.save = Some(exe.with_extension("sav"));
    }
    let host = Host::open(config, console.controller, console.width, console.height)?;
    Machine::new(program, console, host)?.run();
    Ok(())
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
