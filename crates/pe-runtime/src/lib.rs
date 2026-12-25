//! What a lifted Windows program needs: this is thin glue, not an emulator.
//!
//! The rebuilt executable keeps the original's data, imports and resources at
//! their addresses. Its code pages are no longer executable, and it imports a
//! DLL holding the lifted code and this runtime. Guest memory is process memory
//! and the guest stack is the thread's stack; lifted code itself runs on a
//! second stack per thread.
//!
//! * **Into lifted code:** whatever calls an original code address (the loader
//!   calling the entry point, Windows calling a callback) faults, and the fault
//!   handler redirects to [`bl_enter`].
//! * **Out to native code:** [`bl_native`] loads the guest registers into the
//!   CPU, switches to the guest stack and makes a real call.
//!
//! Lifted code and this runtime have the width of the original program.
#![cfg(all(windows, any(target_arch = "x86_64", target_arch = "x86")))]

#[cfg_attr(target_arch = "x86_64", path = "x64.rs")]
#[cfg_attr(target_arch = "x86", path = "x86.rs")]
mod arch;

use arch::{Word, MODE};
use lift_x86::State;
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Keeps the guest state first, so that the `cpu` of lifted code is the thread.
#[repr(C)]
pub struct Thread {
    state: State,
    /// Where lifted code continues on its stack.
    host_sp: u64,
    /// The original address that was called.
    target: u64,
}

fn key(address: u64) -> u64 {
    address | (MODE as u64) << 61
}

/// The return address on top of the guest stack.
unsafe fn top_of_stack(t: *const Thread) -> u64 {
    *((*t).state.gpr[4] as usize as *const Word) as u64
}

#[repr(C)]
struct Function {
    key: u64,
    run: unsafe extern "C" fn(*mut State),
}

/// The descriptor `lift-llvm` emits.
#[repr(C)]
pub struct Program {
    version: u32,
    reserved: u32,
    entry: u64,
    functions: *const Function,
    count: u64,
    data: *const c_void,
}

/// The address ranges that held code, emitted by the rebuilder.
#[repr(C)]
pub struct CodeRanges {
    count: u64,
    ranges: [[u64; 2]; 0],
}

extern "C" {
    static bl_program: Program;
    static bl_code: CodeRanges;
}

// Only pointers to a `Thread` cross these.
#[allow(improper_ctypes)]
#[link(name = "kernel32")]
extern "system" {
    fn AddVectoredExceptionHandler(first: u32, handler: unsafe extern "system" fn(*mut Pointers) -> i32) -> *mut c_void;
    fn TlsAlloc() -> u32;
    fn TlsGetValue(slot: u32) -> *mut Thread;
    fn TlsSetValue(slot: u32, value: *mut Thread) -> i32;
    fn VirtualAlloc(address: *mut u8, size: usize, kind: u32, protect: u32) -> *mut u8;
    fn ExitProcess(code: u32) -> !;
    fn GetLastError() -> u32;
    fn SetLastError(code: u32);
}

#[repr(C)]
pub struct Record {
    code: u32,
    flags: u32,
    next: *const c_void,
    address: *const c_void,
    parameters: u32,
    information: [usize; 15],
}

#[repr(C)]
pub struct Pointers {
    record: *const Record,
    context: *mut u8,
}

const ACCESS_VIOLATION: u32 = 0xc000_0005;
/// The access was an instruction fetch.
const EXECUTE: usize = 8;
/// Exit code when the lifted program cannot go on.
const FAILED: u32 = 0xe0b1_0001;

/// The TLS slot of the current [`Thread`].
static SLOT: AtomicUsize = AtomicUsize::new(0);

fn die(what: &str, address: u64) -> ! {
    eprintln!("binlift: {what} at {address:#x}");
    // SAFETY: ends the process.
    unsafe { ExitProcess(FAILED) }
}

fn is_code(address: u64) -> bool {
    // SAFETY: the rebuilder emits `count` ranges after the count.
    let ranges = unsafe { std::slice::from_raw_parts(bl_code.ranges.as_ptr(), bl_code.count as usize) };
    ranges.iter().any(|r| (r[0]..r[0] + r[1]).contains(&address))
}

/// The thread's state, created when it first runs lifted code.
unsafe fn thread() -> *mut Thread {
    let slot = SLOT.load(Relaxed) as u32;
    // Callbacks must not change what the caller sees as the last error.
    let error = GetLastError();
    let mut t = TlsGetValue(slot);
    if t.is_null() {
        // Committed memory, so that no guard pages are involved.
        let stack = VirtualAlloc(std::ptr::null_mut(), arch::HOST_STACK, 0x3000, 4);
        if stack.is_null() {
            die("out of memory for a stack", 0);
        }
        t = Box::into_raw(Box::new(Thread { state: State::default(), host_sp: 0, target: 0 }));
        (*t).host_sp = (stack as u64 + arch::HOST_STACK as u64 - 64) & !15;
        (*t).state.mode = MODE;
        (*t).state.base[arch::THREAD_SEGMENT] = arch::thread_block();
        (*t).state.budget = i32::MAX;
        TlsSetValue(slot, t);
    }
    SetLastError(error);
    t
}

/// Calls to original code arrive here as faults.
unsafe extern "system" fn on_fault(p: *mut Pointers) -> i32 {
    let record = &*(*p).record;
    let target = record.information[1] as u64;
    if record.code != ACCESS_VIOLATION || record.information[0] != EXECUTE || !is_code(target) {
        return 0;
    }
    let pc = (*p).context.add(arch::CONTEXT_PC).cast::<Word>();
    if *pc as u64 != target {
        return 0;
    }
    (*thread()).target = target;
    *pc = arch::bl_enter as *const () as Word;
    -1
}

/// Run lifted and native code from the guest PC until it reaches `until`.
unsafe fn run(t: *mut Thread, until: u64) {
    let functions = std::slice::from_raw_parts(bl_program.functions, bl_program.count as usize);
    loop {
        let rip = (*t).state.rip;
        let at = key(rip);
        if at == until {
            return;
        }
        match functions.binary_search_by_key(&at, |f| f.key) {
            Ok(i) => (functions[i].run)(&raw mut (*t).state),
            Err(_) if is_code(rip) => die("the lifter missed the code", rip),
            Err(_) => {
                let back = top_of_stack(t);
                arch::give_x87(&(*t).state);
                arch::bl_native(t, rip as Word);
                arch::take_x87(&mut (*t).state);
                (*t).state.rip = back;
            }
        }
    }
}

/// The first Rust frame of a call into lifted code, on the lifted code's stack.
unsafe extern "C" fn bl_run(t: *mut Thread) -> *mut Thread {
    // The caller's return address is on top of the guest stack.
    arch::take_x87(&mut (*t).state);
    let back = top_of_stack(t);
    (*t).state.rip = (*t).target;
    // A callback must leave the interrupted code's call depth alone.
    let depth = (*t).state.depth;
    (*t).state.depth = 0;
    run(t, key(back));
    (*t).state.depth = depth;
    arch::give_x87(&(*t).state);
    t
}

#[no_mangle]
pub unsafe extern "system" fn DllMain(_module: *const c_void, reason: u32, _reserved: *const c_void) -> i32 {
    if reason == 1 {
        let slot = TlsAlloc();
        // Only the first 64 slots are in the thread block itself.
        if slot >= 64 {
            return 0;
        }
        SLOT.store(slot as usize, Relaxed);
        AddVectoredExceptionHandler(1, on_fault);
    }
    1
}

/// What the rebuilt executable imports, so that the loader brings this DLL in.
#[no_mangle]
pub extern "C" fn bl_anchor() {}

/// Named by the program's `main`, which a DLL does not use.
#[no_mangle]
pub extern "C" fn blrt_main(_program: *const Program, _argc: i32, _argv: *const c_void) -> i32 {
    0
}

/// # Safety
/// `cpu` must be that of the running lifted code.
#[no_mangle]
pub unsafe extern "C" fn blrt_call_indirect(cpu: *mut State, until: u64) {
    run(cpu.cast(), until);
}

/// # Safety
/// `cpu` must be that of the running lifted code.
#[no_mangle]
pub unsafe extern "C" fn blrt_tick(cpu: *mut State) {
    (*cpu).budget = i32::MAX;
}

macro_rules! traps {
    ($($name:ident: $what:literal),*) => {$(
        /// # Safety
        /// `cpu` must be that of the running lifted code.
        #[no_mangle]
        pub unsafe extern "C" fn $name(cpu: *mut State, argument: u32) {
            die(&format!("{} {argument:#x}", $what), (*cpu).rip);
        }
    )*};
}

traps! {
    x86_int: "unhandled interrupt",
    x86_fault: "unhandled CPU fault",
    x86_undefined: "undefined instruction",
    x86_halt: "HLT",
    x86_syscall: "direct system call",
    x86_vmx: "virtualization instruction"
}

/// # Safety
/// `cpu` must be that of the running lifted code.
#[no_mangle]
pub unsafe extern "C" fn x86_in(cpu: *mut State, _port: u32, _bytes: u32) -> u64 {
    die("port input", (*cpu).rip);
}

/// # Safety
/// `cpu` must be that of the running lifted code.
#[no_mangle]
pub unsafe extern "C" fn x86_out(cpu: *mut State, _port: u32, _bytes: u32, _value: u32) {
    die("port output", (*cpu).rip);
}
