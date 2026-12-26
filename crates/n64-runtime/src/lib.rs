//! The library recompiled Nintendo 64 programs link to: the entry points that
//! generated code calls (see `lift-llvm` for the contract), around
//! `n64-machine`.

#![allow(clippy::missing_safety_doc)]

use lift_runtime::abi::{Program, RawProgram};
use lift_runtime::{Config, Host};
use n64_machine::{Machine, CONTROLLER, FPS, HEIGHT, WIDTH};

/// The machine a CPU state pointer belongs to.
///
/// # Safety
/// `cpu` must be the pointer the dispatcher passed to the lifted function.
/// `Machine` is `repr(C)` with the CPU state first, so the addresses coincide.
unsafe fn n64<'a>(cpu: *mut Machine) -> &'a mut Machine {
    &mut *cpu
}

/// Export a function of the machine under the name generated code uses.
macro_rules! export {
    ($($name:ident($($arg:ident: $ty:ty),*) $(-> $ret:ty)? = $m:ident => $body:expr;)*) => {$(
        #[no_mangle]
        pub unsafe extern "C" fn $name(cpu: *mut Machine $(, $arg: $ty)*) $(-> $ret)? {
            let $m = n64(cpu);
            $body
        }
    )*};
}

export! {
    blrt_load8(a: u64) -> u8 = m => m.load8(a as u32);
    blrt_load16(a: u64) -> u16 = m => m.load16(a as u32);
    blrt_load32(a: u64) -> u32 = m => m.load32(a as u32);
    blrt_load64(a: u64) -> u64 = m => m.load64(a as u32);
    blrt_store8(a: u64, v: u8) = m => m.store8(a as u32, v);
    blrt_store16(a: u64, v: u16) = m => m.store16(a as u32, v);
    blrt_store32(a: u64, v: u32) = m => m.store32(a as u32, v);
    blrt_store64(a: u64, v: u64) = m => m.store64(a as u32, v);
    blrt_tick() = m => m.tick();
    blrt_call_indirect(ret: u64) = m => m.call_indirect(ret);
    n64_syscall(_code: u32) = m => m.syscall();
    n64_break(code: u32) = m => m.breakpoint(code);
    n64_trap(word: u32) = m => m.trap(word);
    n64_undefined(word: u32) = m => m.undefined(word);
    n64_mfc0(reg: u32) -> u64 = m => m.mfc0(reg);
    n64_mtc0(reg: u32, v: u64) = m => m.mtc0(reg, v);
    n64_tlb(funct: u32) = m => m.tlb_op(funct);
    n64_eret() -> u32 = m => m.eret();
    n64_fpu(word: u32) = m => m.cpu.fpu(word);
    n64_fcc() -> u32 = m => m.cpu.condition();
    n64_cfc1(reg: u32) -> u32 = m => m.cfc1(reg);
    n64_ctc1(reg: u32, v: u32) = m => m.ctc1(reg, v);
    n64_fget32(reg: u32) -> u32 = m => m.cpu.get32(reg);
    n64_fset32(reg: u32, v: u32) = m => m.cpu.set32(reg, v);
    n64_fget64(reg: u32) -> u64 = m => m.cpu.get64(reg);
    n64_fset64(reg: u32, v: u64) = m => m.cpu.set64(reg, v);
    n64_dmult(x: u64, y: u64, signed: u32) = m => m.dmult(x, y, signed != 0);
}

fn start(program: Program) -> Result<(), String> {
    let mut config = Config::parse(std::env::args().skip(1))?;
    let exe = std::env::current_exe().unwrap_or_default();
    config.title = exe.file_stem().map_or("Nintendo 64".into(), |s| s.to_string_lossy().into_owned());
    config.fps = FPS;
    config.save.get_or_insert_with(|| exe.with_extension("sav"));
    Machine::new(program, Host::open(config, CONTROLLER, WIDTH, HEIGHT)?)?.run();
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
