//! The library recompiled Mega Drive programs link to: the entry points that
//! generated code calls (see `lift-llvm` for the contract), around
//! `megadrive-machine`.

#![allow(clippy::missing_safety_doc)]

use lift_runtime::abi::{Program, RawProgram};
use lift_runtime::Config;
use megadrive_machine::Machine;

/// The machine a CPU state pointer belongs to.
///
/// # Safety
/// `cpu` must be the pointer the dispatcher passed to the lifted function.
/// `Machine` is `repr(C)` with the CPU state first, so the addresses coincide.
unsafe fn machine<'a>(cpu: *mut Machine) -> &'a mut Machine {
    &mut *cpu
}

macro_rules! memory {
    ($($load:ident $store:ident $from:ident $to:ident $t:ty;)*) => {$(
        #[no_mangle]
        pub unsafe extern "C" fn $load(cpu: *mut Machine, a: u64) -> $t {
            machine(cpu).$from(a as u32)
        }
        #[no_mangle]
        pub unsafe extern "C" fn $store(cpu: *mut Machine, a: u64, v: $t) {
            machine(cpu).$to(a as u32, v)
        }
    )*};
}

memory! {
    blrt_load8 blrt_store8 load8 store8 u8;
    blrt_load16 blrt_store16 load16 store16 u16;
    blrt_load32 blrt_store32 load32 store32 u32;
}

#[no_mangle]
pub unsafe extern "C" fn blrt_tick(cpu: *mut Machine) {
    machine(cpu).tick()
}
#[no_mangle]
pub unsafe extern "C" fn blrt_call_indirect(cpu: *mut Machine, ret: u64) {
    machine(cpu).call_indirect(ret as u32)
}
#[no_mangle]
pub unsafe extern "C" fn m68k_trap(cpu: *mut Machine, vector: u32) {
    machine(cpu).trap(vector)
}
#[no_mangle]
pub unsafe extern "C" fn m68k_stop(cpu: *mut Machine) {
    machine(cpu).wait()
}
#[no_mangle]
pub extern "C" fn m68k_bcd(a: u32, b: u32, how: u32) -> u32 {
    lift_m68k::bcd(a, b, how)
}

fn start(program: Program) -> Result<(), String> {
    let mut config = Config::parse(std::env::args().skip(1))?;
    let exe = std::env::current_exe().unwrap_or_default();
    config.title = exe.file_stem().map_or("Mega Drive".into(), |s| s.to_string_lossy().into_owned());
    if config.save.is_none() && !config.headless {
        config.save = Some(exe.with_extension("sav"));
    }
    megadrive_machine::play(program, config)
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
