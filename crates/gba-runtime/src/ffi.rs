//! Entry points called by generated code; see `lift-llvm` for the contract.

#![allow(clippy::missing_safety_doc)]

use crate::machine::Gba;
use crate::{CONTROLLER, FPS, HEIGHT, WIDTH};
use lift_runtime::abi::{Program, RawProgram};
use lift_runtime::{Config, Host};

/// The machine a CPU state pointer belongs to.
///
/// # Safety
/// `cpu` must be the pointer the dispatcher passed to the lifted function.
/// `Gba` is `repr(C)` with the CPU state first, so the addresses coincide.
unsafe fn gba<'a>(cpu: *mut Gba) -> &'a mut Gba {
    &mut *cpu
}

#[no_mangle]
pub unsafe extern "C" fn blrt_load8(cpu: *mut Gba, a: u64) -> u8 {
    gba(cpu).load8(a as u32)
}
#[no_mangle]
pub unsafe extern "C" fn blrt_load16(cpu: *mut Gba, a: u64) -> u16 {
    gba(cpu).load16(a as u32)
}
#[no_mangle]
pub unsafe extern "C" fn blrt_load32(cpu: *mut Gba, a: u64) -> u32 {
    gba(cpu).load32(a as u32)
}
#[no_mangle]
pub unsafe extern "C" fn blrt_store8(cpu: *mut Gba, a: u64, v: u8) {
    gba(cpu).store8(a as u32, v)
}
#[no_mangle]
pub unsafe extern "C" fn blrt_store16(cpu: *mut Gba, a: u64, v: u16) {
    gba(cpu).store16(a as u32, v)
}
#[no_mangle]
pub unsafe extern "C" fn blrt_store32(cpu: *mut Gba, a: u64, v: u32) {
    gba(cpu).store32(a as u32, v)
}
#[no_mangle]
pub unsafe extern "C" fn blrt_tick(cpu: *mut Gba) {
    gba(cpu).tick()
}
#[no_mangle]
pub unsafe extern "C" fn blrt_call_indirect(cpu: *mut Gba, ret: u64) {
    gba(cpu).call_indirect(ret)
}

#[no_mangle]
pub unsafe extern "C" fn arm_swi(cpu: *mut Gba, imm: u32) {
    gba(cpu).swi(imm)
}
#[no_mangle]
pub unsafe extern "C" fn arm_undefined(cpu: *mut Gba, raw: u32) {
    gba(cpu).undefined(raw)
}
#[no_mangle]
pub unsafe extern "C" fn arm_mrs(cpu: *mut Gba, spsr: u32) -> u32 {
    gba(cpu).cpu.mrs(spsr != 0)
}
#[no_mangle]
pub unsafe extern "C" fn arm_msr(cpu: *mut Gba, spsr: u32, mask: u32, v: u32) {
    gba(cpu).msr(spsr != 0, mask, v)
}
#[no_mangle]
pub unsafe extern "C" fn arm_restore_cpsr(cpu: *mut Gba) -> u32 {
    gba(cpu).restore_cpsr()
}
#[no_mangle]
pub unsafe extern "C" fn arm_read_user(cpu: *mut Gba, n: u32) -> u32 {
    *gba(cpu).cpu.user_reg(n as usize)
}
#[no_mangle]
pub unsafe extern "C" fn arm_write_user(cpu: *mut Gba, n: u32, v: u32) {
    *gba(cpu).cpu.user_reg(n as usize) = v
}

fn start(program: Program) -> Result<(), String> {
    let mut config = Config::parse(lift_runtime::system::arguments())?;
    let exe = lift_runtime::system::program_path();
    config.title = exe.file_stem().map_or("GBA".into(), |s| s.to_string_lossy().into_owned());
    config.fps = FPS;
    if config.save.is_none() && !config.headless {
        config.save = Some(exe.with_extension("sav"));
    }
    let mut g = Gba::new(program, Host::open(config, CONTROLLER, WIDTH, HEIGHT)?);
    g.publish_memory();
    g.run();
    Ok(())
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
