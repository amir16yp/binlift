//! The library recompiled PlayStation programs link to: the entry points that
//! generated code calls (see `lift-llvm` for the contract), around
//! `ps1-machine`.

#![allow(clippy::missing_safety_doc)]

use lift_runtime::abi::{Program, RawProgram};
use lift_runtime::{Config, Host};
use ps1_machine::{Ps1, CONTROLLER, FPS, HEIGHT, WIDTH};

/// The machine a CPU state pointer belongs to.
///
/// # Safety
/// `cpu` must be the pointer the dispatcher passed to the lifted function.
/// `Ps1` is `repr(C)` with the CPU state first, so the addresses coincide.
unsafe fn ps1<'a>(cpu: *mut Ps1) -> &'a mut Ps1 {
    &mut *cpu
}

#[no_mangle]
pub unsafe extern "C" fn blrt_load8(cpu: *mut Ps1, a: u64) -> u8 {
    ps1(cpu).load8(a as u32)
}
#[no_mangle]
pub unsafe extern "C" fn blrt_load16(cpu: *mut Ps1, a: u64) -> u16 {
    ps1(cpu).load16(a as u32)
}
#[no_mangle]
pub unsafe extern "C" fn blrt_load32(cpu: *mut Ps1, a: u64) -> u32 {
    ps1(cpu).load32(a as u32)
}
#[no_mangle]
pub unsafe extern "C" fn blrt_store8(cpu: *mut Ps1, a: u64, v: u8) {
    ps1(cpu).store8(a as u32, v)
}
#[no_mangle]
pub unsafe extern "C" fn blrt_store16(cpu: *mut Ps1, a: u64, v: u16) {
    ps1(cpu).store16(a as u32, v)
}
#[no_mangle]
pub unsafe extern "C" fn blrt_store32(cpu: *mut Ps1, a: u64, v: u32) {
    ps1(cpu).store32(a as u32, v)
}
#[no_mangle]
pub unsafe extern "C" fn blrt_tick(cpu: *mut Ps1) {
    ps1(cpu).tick()
}
#[no_mangle]
pub unsafe extern "C" fn blrt_call_indirect(cpu: *mut Ps1, ret: u64) {
    ps1(cpu).call_indirect(ret)
}

#[no_mangle]
pub unsafe extern "C" fn mips_syscall(cpu: *mut Ps1, _code: u32) {
    ps1(cpu).syscall()
}
#[no_mangle]
pub unsafe extern "C" fn mips_break(cpu: *mut Ps1, code: u32) {
    ps1(cpu).breakpoint(code)
}
#[no_mangle]
pub unsafe extern "C" fn mips_undefined(cpu: *mut Ps1, word: u32) {
    ps1(cpu).undefined(word)
}
#[no_mangle]
pub unsafe extern "C" fn mips_mfc0(cpu: *mut Ps1, reg: u32) -> u32 {
    ps1(cpu).cpu.mfc0(reg)
}
#[no_mangle]
pub unsafe extern "C" fn mips_mtc0(cpu: *mut Ps1, reg: u32, v: u32) {
    ps1(cpu).mtc0(reg, v)
}
#[no_mangle]
pub unsafe extern "C" fn mips_rfe(cpu: *mut Ps1) {
    ps1(cpu).rfe()
}
#[no_mangle]
pub unsafe extern "C" fn mips_mfc2(cpu: *mut Ps1, reg: u32) -> u32 {
    ps1(cpu).mfc2(reg)
}
#[no_mangle]
pub unsafe extern "C" fn mips_cfc2(cpu: *mut Ps1, reg: u32) -> u32 {
    ps1(cpu).cfc2(reg)
}
#[no_mangle]
pub unsafe extern "C" fn mips_mtc2(cpu: *mut Ps1, reg: u32, v: u32) {
    ps1(cpu).mtc2(reg, v)
}
#[no_mangle]
pub unsafe extern "C" fn mips_ctc2(cpu: *mut Ps1, reg: u32, v: u32) {
    ps1(cpu).ctc2(reg, v)
}
#[no_mangle]
pub unsafe extern "C" fn mips_gte(cpu: *mut Ps1, command: u32) {
    ps1(cpu).gte_command(command)
}

fn start(program: Program) -> Result<(), String> {
    let mut config = Config::parse(std::env::args().skip(1))?;
    let exe = std::env::current_exe().unwrap_or_default();
    config.title = exe.file_stem().map_or("PlayStation".into(), |s| s.to_string_lossy().into_owned());
    config.fps = FPS;
    if config.save.is_none() && !config.headless {
        config.save = Some(exe.with_extension("sav"));
    }
    let disc = ps1_machine::open_disc(config.disc.clone().or_else(|| ps1_machine::disc_beside(&exe)))?;
    Ps1::new(program, Host::open(config, CONTROLLER, WIDTH, HEIGHT)?, disc).run();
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
