//! Programs built with `/MD` leave exceptions to a DLL of the C library. Its
//! handlers are native code, which raises and unwinds through Windows, and goes
//! on in the program by jumping there. So that DLL's imports of the functions
//! the runtime does are turned to it, its handlers are called like the
//! program's, and the frames of the runtime that a jump leaves behind are freed.

use crate::{arch, is_code, key, GetModuleHandleA, GetProcAddress, Thread, VirtualAlloc, VirtualProtect, ADDRESSES};
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// A call of native code into lifted code, which has not returned.
pub struct Level {
    /// Where the guest's stack pointer was: above it, the caller is gone.
    entry_sp: u64,
    until: u64,
    /// The top of the runtime's stack that the call began with.
    host_base: u64,
    /// Which stack: fibers have their own.
    stack: u64,
    /// The call of native code that it waits for: where the return address is,
    /// and what it was.
    pub native: Option<(u64, u64)>,
}

/// Addresses that fault when called, one for each function of the runtime.
static TRAPS: AtomicUsize = AtomicUsize::new(0);
/// Modules whose handlers are not called: Windows' own, and the runtime.
static SYSTEM: [[AtomicUsize; 2]; 4] = [const { [const { AtomicUsize::new(0) }; 2] }; 4];
const APART: usize = 16;
/// The DLL's functions of `setjmp`.
const SETJMP: [&[u8]; 4] = [b"_setjmp3\0", b"__intrinsic_setjmp\0", b"__intrinsic_setjmpex\0", b"_setjmpex\0"];
static SAVERS: [[AtomicUsize; 4]; 4] = [const { [const { AtomicUsize::new(0) }; 4] }; 4];
pub fn hooked() -> bool {
    TRAPS.load(Relaxed) != 0
}

/// Whether the runtime calls a handler of exceptions there.
pub fn callable(handler: u64) -> bool {
    if is_code(handler) {
        return true;
    }
    // The last addresses are the runtime's marks.
    hooked()
        && handler != 0
        && handler < 0xffff_0000_u64.max(usize::MAX as u64 - 0xffff)
        && !SYSTEM.iter().any(|[from, to]| (from.load(Relaxed) as u64..to.load(Relaxed) as u64).contains(&handler))
}

/// The function that a call to `address` is for, if it is one of the traps.
pub fn trapped(address: u64) -> Option<u64> {
    let traps = TRAPS.load(Relaxed) as u64;
    let n = address.checked_sub(traps).filter(|&n| traps != 0 && n < (ADDRESSES.len() * APART) as u64)?;
    Some(crate::address(n as usize / APART))
}

unsafe fn read32(at: *const u8) -> usize {
    at.cast::<u32>().read_unaligned() as usize
}

/// Where a module ends, from its headers.
unsafe fn end(base: *const u8) -> usize {
    let nt = base.add(read32(base.add(0x3c)));
    base as usize + read32(nt.add(24 + 56))
}

/// The module's import descriptors: the name of the DLL and its addresses.
unsafe fn imports(base: *mut u8) -> impl Iterator<Item = (Vec<u8>, *mut usize)> {
    let nt = base.add(read32(base.add(0x3c)));
    let directory = if size_of::<usize>() == 8 { 24 + 112 } else { 24 + 96 };
    let table = read32(nt.add(directory + 8));
    (0..).map_while(move |i| {
        let entry = base.add(table + 20 * i);
        let (name, addresses) = (read32(entry.add(12)), read32(entry.add(16)));
        (table != 0 && name != 0).then(|| {
            let name = std::ffi::CStr::from_ptr(base.add(name).cast()).to_bytes().to_ascii_lowercase();
            (name, base.add(addresses).cast::<usize>())
        })
    })
}

/// Turn the imports of the C library's DLLs that the program uses to the
/// runtime.
pub unsafe fn hook(own: *const c_void) {
    let program = GetModuleHandleA(std::ptr::null()).cast::<u8>();
    let libraries: Vec<*mut u8> = imports(program)
        // The C++ library throws again what it has kept, for another thread.
        .filter(|(name, _)| [&b"vcruntime"[..], b"msvcr", b"msvcp", b"concrt"].iter().any(|p| name.starts_with(p)))
        .filter_map(|(name, _)| {
            let name = [name.as_slice(), b"\0"].concat();
            let module = GetModuleHandleA(name.as_ptr()).cast::<u8>();
            (!module.is_null()).then_some(module)
        })
        .collect();
    if libraries.is_empty() {
        return;
    }
    // Readable and writable, so not executable.
    let traps = VirtualAlloc(std::ptr::null_mut(), 0x1000, 0x3000, 4) as usize;
    if traps == 0 {
        return;
    }
    let mut any = false;
    for (&module, savers) in libraries.iter().zip(SAVERS.iter()) {
        for (name, saver) in SETJMP.iter().zip(savers) {
            saver.store(GetProcAddress(module.cast(), name.as_ptr()) as usize, Relaxed);
        }
    }
    for module in libraries {
        for (_, mut slot) in imports(module) {
            while *slot != 0 {
                let which = [crate::RAISE, crate::UNWIND, crate::UNWIND_EX]
                    .into_iter()
                    .find(|&w| crate::is(*slot as u64, w));
                let mut old = 0;
                if let Some(w) = which {
                    if VirtualProtect(slot.cast(), size_of::<usize>(), 4, &mut old) != 0 {
                        *slot = traps + APART * w;
                        VirtualProtect(slot.cast(), size_of::<usize>(), old, &mut old);
                        any = true;
                    }
                }
                slot = slot.add(1);
            }
        }
    }
    if !any {
        return;
    }
    let windows: [&[u8]; 3] = [b"ntdll.dll\0", b"kernel32.dll\0", b"kernelbase.dll\0"];
    let modules = windows.map(|n| GetModuleHandleA(n.as_ptr()).cast::<u8>().cast_const());
    for (module, [from, to]) in modules.into_iter().chain([own.cast()]).zip(&SYSTEM) {
        if !module.is_null() {
            from.store(module as usize, Relaxed);
            to.store(end(module), Relaxed);
        }
    }
    TRAPS.store(traps, Relaxed);
}

/// If `rip` is the DLL's `setjmp`, where in the buffer it is to fill the
/// address to go back to belongs: it sees the runtime's.
pub unsafe fn saved(rip: u64, s: &lift_x86::State) -> Option<u64> {
    if !hooked() || !SAVERS.iter().flatten().any(|a| a.load(Relaxed) as u64 == rip) {
        return None;
    }
    #[cfg(target_arch = "x86_64")]
    return Some(s.gpr[1] + 80);
    #[cfg(target_arch = "x86")]
    return Some(u64::from(((s.gpr[4] + 4) as usize as *const u32).read_unaligned()) + 20);
}

/// Note that native code calls into lifted code, or that a level that was left
/// by a jump goes on. Gives where it ends.
pub unsafe fn enter(t: *mut Thread, until: u64) -> u64 {
    if !hooked() {
        return until;
    }
    if std::mem::take(&mut (*t).resume) {
        return (*t).levels.last().map_or(until, |l| l.until);
    }
    let level = Level {
        entry_sp: (*t).state.gpr[4],
        until,
        host_base: (*t).host_sp,
        stack: arch::stack_base(),
        native: None,
    };
    (*t).levels.push(level);
    until
}

pub unsafe fn leave(t: *mut Thread) {
    if hooked() {
        (*t).levels.pop();
    }
}

/// The guest's stack pointer is at `sp`: forget the calls that it is above of.
/// If it has also left a call of native code, which therefore does not return,
/// that level goes on, and its stack is to be used from the start.
pub unsafe fn settle(t: *mut Thread, sp: u64) -> bool {
    let stack = arch::stack_base();
    let levels = &mut (*t).levels;
    while let Some(l) = levels.last_mut() {
        if l.stack != stack {
            break;
        }
        if sp > l.entry_sp {
            levels.pop();
        } else if l.native.is_some_and(|(slot, _)| sp > slot) {
            l.native = None;
            (*t).host_sp = l.host_base;
            (*t).resume = true;
            return true;
        } else {
            break;
        }
    }
    false
}

/// Whether the innermost call into lifted code is gone, though lifted code goes
/// on: an unwinding within it has left its caller behind.
pub unsafe fn left(t: *const Thread, rip: u64, sp: u64) -> bool {
    hooked()
        && (*t).levels.last().is_some_and(|l| key(rip) != l.until && sp > l.entry_sp && l.stack == arch::stack_base())
}

/// Note a call of native code, giving what was noted before.
pub unsafe fn calls(t: *mut Thread, slot: u64, back: u64) -> Option<(u64, u64)> {
    (*t).levels.last_mut().and_then(|l| l.native.replace((slot, back)))
}

pub unsafe fn returned(t: *mut Thread, was: Option<(u64, u64)>) {
    if let Some(l) = (*t).levels.last_mut() {
        l.native = was;
    }
}

/// Native code is to be jumped into with the stack at `sp`: forget what that
/// leaves behind, keeping the runtime's frames that it will return to.
#[cfg(target_arch = "x86_64")]
pub unsafe fn resume_native(t: *mut Thread, sp: u64) {
    let stack = arch::stack_base();
    let levels = &mut (*t).levels;
    let caller = |l: &Level| l.stack == stack && l.native.is_some_and(|(slot, _)| slot >= sp);
    if let Some(i) = levels.iter().rposition(caller) {
        if let Some(inner) = levels.get(i + 1) {
            (*t).host_sp = inner.host_base;
        }
        levels.truncate(i + 1);
    }
}

/// What the return address at `slot` was before a call of native code replaced
/// it.
#[cfg(target_arch = "x86_64")]
pub unsafe fn replaced(t: *const Thread, slot: u64) -> Option<u64> {
    let stack = arch::stack_base();
    (*t).levels.iter().rev().filter(|l| l.stack == stack).filter_map(|l| l.native).find(|n| n.0 == slot).map(|n| n.1)
}
