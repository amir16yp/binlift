//! Entry points called by generated code; see `lift-llvm` for the contract.
//! The header stored in the program tells which console it is for.

#![allow(clippy::missing_safety_doc)]

use lift_runtime::abi::{Program, RawProgram};
use lift_runtime::Config;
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
    let mut config = Config::parse(lift_runtime::system::arguments())?;
    let console = console(&program).ok_or("the program does not say which console it is for")?;
    let exe = lift_runtime::system::program_path();
    config.title = exe.file_stem().map_or(console.controller.name.into(), |s| s.to_string_lossy().into_owned());
    if config.save.is_none() && !config.headless {
        config.save = Some(exe.with_extension("sav"));
    }
    let disc = exe.with_extension("cue");
    if config.disc.is_none() && disc.exists() {
        config.disc = Some(disc);
    }
    mos6502_machine::play(program, console, config)
}

#[no_mangle]
pub unsafe extern "C" fn blrt_main(raw: *const RawProgram, _argc: i32, _argv: *const *const u8) -> i32 {
    match Program::from_raw(raw) {
        Ok(p) => lift_runtime::system::launch(move || start(p)),
        Err(e) => {
            lift_runtime::report!("{e}");
            1
        }
    }
}
