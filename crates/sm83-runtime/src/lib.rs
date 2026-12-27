//! Entry points called by generated code; see `lift-llvm` for the contract.

#![allow(clippy::missing_safety_doc)]

use gb_runtime::Machine;
use lift_runtime::abi::{Program, RawProgram};
use lift_runtime::Config;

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
    machine(cpu).load(a as u16)
}
#[no_mangle]
pub unsafe extern "C" fn blrt_store8(cpu: *mut Machine, a: u64, v: u8) {
    machine(cpu).store(a as u16, v)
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
pub unsafe extern "C" fn sm83_sync(cpu: *mut Machine) {
    machine(cpu).remap()
}
#[no_mangle]
pub unsafe extern "C" fn sm83_halt(cpu: *mut Machine) {
    machine(cpu).halt()
}
#[no_mangle]
pub unsafe extern "C" fn sm83_stop(cpu: *mut Machine) {
    machine(cpu).stop_instruction()
}
#[no_mangle]
pub unsafe extern "C" fn sm83_jam(cpu: *mut Machine, opcode: u32) {
    machine(cpu).jam(opcode as u8)
}

fn start(program: Program) -> Result<(), String> {
    let mut config = Config::parse(lift_runtime::system::arguments())?;
    let exe = lift_runtime::system::program_path();
    config.title = exe.file_stem().map_or(gb_runtime::CONTROLLER.name.into(), |s| s.to_string_lossy().into_owned());
    if config.save.is_none() && !config.headless {
        config.save = Some(exe.with_extension("sav"));
    }
    gb_runtime::play(program, config)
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
