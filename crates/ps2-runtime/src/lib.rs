//! The library recompiled PlayStation 2 programs link to: the entry points that
//! generated code calls (see `lift-llvm` for the contract), around
//! `ps2-machine`.

#![allow(clippy::missing_safety_doc)]

use lift_runtime::abi::{Program, RawProgram};
use lift_runtime::{Config, Host};
use ps2_machine::{Machine, Sub, CONTROLLER, FPS, HEIGHT, WIDTH};
use std::sync::atomic::{AtomicPtr, Ordering};

/// Export a function of the machine under the name generated code uses. The
/// CPU state pointer the dispatcher passes is that of the whole machine, which
/// is `repr(C)` with the state first.
macro_rules! export {
    ($($name:ident($($arg:ident: $ty:ty),*) $(-> $ret:ty)? = $m:ident => $body:expr;)*) => {$(
        #[no_mangle]
        pub unsafe extern "C" fn $name(cpu: *mut Machine $(, $arg: $ty)*) $(-> $ret)? {
            let $m = &mut *cpu;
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
    ee_syscall(_code: u32) = m => m.syscall();
    ee_break(code: u32) = m => m.breakpoint(code);
    ee_trap(word: u32) = m => m.trap(word);
    ee_undefined(word: u32) = m => m.undefined(word);
    ee_mfc0(reg: u32) -> u32 = m => m.mfc0(reg);
    ee_mtc0(reg: u32, v: u32) = m => m.mtc0(reg, v);
    ee_cop0(funct: u32) = m => m.cop0(funct);
    ee_cpcond0() -> u32 = m => m.cpcond0();
    ee_eret() -> u32 = m => m.eret();
    ee_fpu(word: u32) = m => m.cpu.fpu(word);
    ee_fcc() -> u32 = m => m.cpu.condition();
    ee_cfc1(reg: u32) -> u32 = m => m.cpu.cfc1(reg);
    ee_ctc1(reg: u32, v: u32) = m => m.cpu.ctc1(reg, v);
    ee_mmi(word: u32) = m => m.mmi(word);
    ee_vu(word: u32) = m => m.vu(word);
    ee_vget(half: u32) -> u64 = m => m.cpu.vget(half);
    ee_vset(half: u32, v: u64) = m => m.cpu.vset(half, v);
    ee_cfc2(reg: u32) -> u32 = m => m.cpu.cfc2(reg);
    ee_ctc2(reg: u32, v: u32) = m => m.cpu.ctc2(reg, v);
}

/// The same for the code of the second processor, which gets a pointer to it.
macro_rules! export_sub {
    ($($name:ident($($arg:ident: $ty:ty),*) $(-> $ret:ty)? = $m:ident => $body:expr;)*) => {$(
        #[no_mangle]
        pub unsafe extern "C" fn $name(cpu: *mut Sub $(, $arg: $ty)*) $(-> $ret)? {
            let $m = &mut *cpu;
            $body
        }
    )*};
}

export_sub! {
    iop_blrt_load8(a: u64) -> u8 = s => s.load8(a as u32);
    iop_blrt_load16(a: u64) -> u16 = s => s.load16(a as u32);
    iop_blrt_load32(a: u64) -> u32 = s => s.load32(a as u32);
    iop_blrt_store8(a: u64, v: u8) = s => s.store8(a as u32, v);
    iop_blrt_store16(a: u64, v: u16) = s => s.store16(a as u32, v);
    iop_blrt_store32(a: u64, v: u32) = s => s.store32(a as u32, v);
    iop_blrt_tick() = s => s.tick();
    iop_blrt_call_indirect(ret: u64) = s => s.call_indirect(ret);
    iop_mips_syscall(_code: u32) = s => s.syscall();
    iop_mips_break(code: u32) = s => s.breakpoint(code);
    iop_mips_undefined(word: u32) = s => s.undefined(word);
    iop_mips_mfc0(reg: u32) -> u32 = s => s.mfc0(reg);
    iop_mips_mtc0(reg: u32, v: u32) = s => s.mtc0(reg, v);
    iop_mips_rfe() = s => s.rfe();
    // The second processor has no geometry coprocessor.
    iop_mips_mfc2(_reg: u32) -> u32 = _s => 0;
    iop_mips_cfc2(_reg: u32) -> u32 = _s => 0;
    iop_mips_mtc2(_reg: u32, _v: u32) = s => s.undefined(0);
    iop_mips_ctc2(_reg: u32, _v: u32) = s => s.undefined(0);
    iop_mips_gte(command: u32) = s => s.undefined(command);
}

/// The lifted code of the second processor, if there is any.
static SECOND: AtomicPtr<RawProgram> = AtomicPtr::new(std::ptr::null_mut());

#[no_mangle]
pub unsafe extern "C" fn iop_blrt_register(raw: *const RawProgram) {
    SECOND.store(raw.cast_mut(), Ordering::Release);
}

fn start(program: Program) -> Result<(), String> {
    let mut config = Config::parse(std::env::args().skip(1))?;
    let exe = std::env::current_exe().unwrap_or_default();
    config.title = exe.file_stem().map_or("PlayStation 2".into(), |s| s.to_string_lossy().into_owned());
    config.fps = FPS;
    // The memory cards are folders beside the program.
    if config.save.is_none() && !config.headless {
        config.save = Some(exe.with_extension("mc"));
    }
    // The disc image beside the program, of its name, unless one was given.
    if config.disc.is_none() {
        config.disc = ["iso", "bin"].map(|e| exe.with_extension(e)).into_iter().find(|p| p.exists());
    }
    let second = SECOND.load(Ordering::Acquire);
    // SAFETY: only generated code registers, with a descriptor of this ABI.
    let second = if second.is_null() { Program::default() } else { unsafe { Program::from_raw(second) }? };
    Machine::with_second(program, second, Host::open(config, CONTROLLER, WIDTH, HEIGHT)?)?.run();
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
