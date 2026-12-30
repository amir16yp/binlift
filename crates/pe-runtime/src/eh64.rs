//! Exceptions of 64-bit programs, as far as Windows has a part in them. Every
//! image has a table of its functions that tells what each does to the stack
//! and which handles exceptions in it. Lifted code keeps the program's stack
//! and return addresses as they were, so Windows can walk that stack with
//! those tables. It cannot call the handlers, which are in pages that are no
//! longer executable, so the runtime raises and unwinds.

use crate::{die, dll, is_code, probe, run, Thread};
use lift_x86::State;
use std::ffi::c_void;

/// Where the program's functions return to. Nothing is at these addresses.
const DISPATCHED: u64 = 0xffff_ffff_ffff_fe00;
const CALLED: u64 = 0xffff_ffff_ffff_fe10;
const CONSOLIDATED: u64 = 0xffff_ffff_ffff_fe20;

const CONTEXT: usize = 0x4d0;
const RECORD: usize = 0x98;
const UNWINDING: u32 = 2;
const EXIT_UNWIND: u32 = 4;
const TARGET_UNWIND: u32 = 0x20;
const CONSOLIDATE: u32 = 0x8000_0029;
const LONGJUMP: u32 = 0x8000_0026;

/// `DISPATCHER_CONTEXT`.
#[repr(C)]
#[derive(Default)]
struct Told {
    control_pc: u64,
    image_base: u64,
    entry: u64,
    frame: u64,
    target_ip: u64,
    context: u64,
    handler: u64,
    data: u64,
    history: u64,
    scope: u64,
}

#[link(name = "ntdll")]
extern "system" {
    fn RtlLookupFunctionEntry(pc: u64, base: *mut u64, history: *mut c_void) -> *const c_void;
    fn RtlVirtualUnwind(
        kind: u32,
        base: u64,
        pc: u64,
        entry: *const c_void,
        context: *mut u8,
        data: *mut u64,
        frame: *mut u64,
        pointers: *mut c_void,
    ) -> u64;
}

unsafe fn get<T: Copy>(at: u64) -> T {
    std::ptr::read_unaligned(at as usize as *const T)
}

unsafe fn put<T>(at: u64, v: T) {
    std::ptr::write_unaligned(at as usize as *mut T, v)
}

/// The registers of `CONTEXT` are in the order of their numbers.
unsafe fn register(context: u64, n: usize) -> u64 {
    context + 0x78 + 8 * n as u64
}

unsafe fn pc(context: u64) -> u64 {
    get(context + 0xf8)
}

/// The registers as the caller of the function that runs has them.
unsafe fn capture(s: &State, c: u64) {
    std::ptr::write_bytes(c as usize as *mut u8, 0, CONTEXT);
    // The control, integer and vector registers.
    put(c + 0x30, 0x10_000bu32);
    put(c + 0x34, s.mxcsr);
    put(c + 0x44, s.eflags());
    for n in 0..16 {
        put(register(c, n), s.gpr[n]);
        put(c + 0x1a0 + 16 * n as u64, [s.ymm[n][0], s.ymm[n][1]]);
    }
    put(c + 0xf8, get::<u64>(s.gpr[4]));
    put(register(c, 4), s.gpr[4] + 8);
}

unsafe fn restore(s: &mut State, c: u64) {
    for n in 0..16 {
        s.gpr[n] = get(register(c, n));
        let low: [u64; 2] = get(c + 0x1a0 + 16 * n as u64);
        s.ymm[n][..2].copy_from_slice(&low);
    }
    s.rip = pc(c);
}

/// Undo in `c` what the function at its program counter has done, so that it
/// holds what the caller had. Gives the handler the function has for `kind`.
unsafe fn virtual_unwind(t: *const Thread, c: u64, kind: u32, told: &mut Told) -> u64 {
    let handler = unwind_frame(c, kind, told);
    // A call of native code has the runtime's address in place of its own.
    if let Some(back) = dll::replaced(t, get::<u64>(register(c, 4)) - 8) {
        put(c + 0xf8, back);
    }
    handler
}

/// Whether there is a frame of the program left to look at from `c` on. Native
/// code comes between them if a DLL has the handlers.
unsafe fn more(c: u64) -> bool {
    let (at, sp): (u64, u64) = (pc(c), get(register(c, 4)));
    if dll::hooked() {
        at != 0 && sp < crate::arch::stack_base()
    } else {
        is_code(at)
    }
}

unsafe fn unwind_frame(c: u64, kind: u32, told: &mut Told) -> u64 {
    let at = pc(c);
    let mut base = 0;
    let entry = RtlLookupFunctionEntry(at, &mut base, std::ptr::null_mut());
    (told.control_pc, told.image_base, told.entry) = (at, base, entry as u64);
    if entry.is_null() {
        // A leaf: it has only the address to return to.
        let sp: u64 = get(register(c, 4));
        told.frame = sp;
        put(c + 0xf8, get::<u64>(sp));
        put(register(c, 4), sp + 8);
        return 0;
    }
    let (mut data, mut frame) = (0, 0);
    let handler = RtlVirtualUnwind(kind, base, at, entry, c as usize as *mut u8, &mut data, &mut frame, std::ptr::null_mut());
    (told.frame, told.data, told.handler) = (frame, data, handler);
    handler
}

/// Call a function of the program that returns, below `below`, leaving the
/// registers as they were.
unsafe fn call(t: *mut Thread, below: u64, f: u64, arguments: [u64; 4]) -> u64 {
    let s = &mut (*t).state;
    let (was, rip) = (s.gpr, s.rip);
    // The return address below 32 bytes of room.
    let sp = ((below - 64) & !15) - 40;
    probe(sp, below);
    put(sp, CALLED);
    for (register, v) in [1, 2, 8, 9].into_iter().zip(arguments) {
        s.gpr[register] = v;
    }
    s.gpr[4] = sp;
    s.rip = f;
    run(t, crate::key(CALLED), u64::MAX);
    let s = &mut (*t).state;
    let result = s.gpr[0];
    (s.gpr, s.rip) = (was, rip);
    result
}

/// Go past a call that the runtime made: on to where Windows' own frames lead,
/// the context of what raised the exception or was unwound to. Its address is
/// left above the 32 bytes of room that the callee had.
unsafe fn bridge(c: u64) {
    if matches!(pc(c), DISPATCHED | CONSOLIDATED) {
        let at: u64 = get(get::<u64>(register(c, 4)) + 32);
        // A `Dispatch` begins with the context, as the copy of one is.
        std::ptr::copy(at as usize as *const u8, c as usize as *mut u8, CONTEXT);
    }
}

/// What is kept on the program's stack while the handlers are asked: the
/// context where it was raised, the record, the context of the frame that is
/// asked, the one of its caller, and what the handler is told.
#[repr(C, align(16))]
struct Dispatch {
    context: [u8; CONTEXT],
    record: [u8; RECORD + 8],
    at: [u8; CONTEXT],
    caller: [u8; CONTEXT],
    told: Told,
}

unsafe fn offer(t: *mut Thread, d: *mut Dispatch) {
    let s = &mut (*t).state;
    let record = (&raw mut (*d).record) as u64;
    let context = (&raw mut (*d).context) as u64;
    let (at, caller) = ((&raw mut (*d).at) as u64, (&raw mut (*d).caller) as u64);
    let code: u32 = get(record);
    loop {
        bridge(at);
        if !more(at) {
            break;
        }
        std::ptr::copy_nonoverlapping(at as usize as *const u8, caller as usize as *mut u8, CONTEXT);
        let mut told = Told { context, ..Told::default() };
        let handler = virtual_unwind(t, caller, 1, &mut told);
        if !dll::callable(handler) {
            std::ptr::copy_nonoverlapping(caller as usize as *const u8, at as usize as *mut u8, CONTEXT);
            continue;
        }
        let frame = told.frame;
        (&raw mut (*d).told).write(told);
        // Called like any function: the return address below 32 bytes of room.
        let sp = ((d as u64 - 64) & !15) - 40;
        probe(sp, d as u64);
        put(sp, DISPATCHED);
        put(sp + 40, d as u64);
        (s.gpr[1], s.gpr[2], s.gpr[8], s.gpr[9]) = (record, frame, context, (&raw mut (*d).told) as u64);
        (s.gpr[4], s.rip) = (sp, handler);
        return;
    }
    // A thread's name, told to a debugger.
    if code == 0x406d_1388 || code == 0x4001_0006 {
        return restore(s, context);
    }
    let what = if code == 0xe06d_7363 { "nothing catches the C++ exception" } else { "nothing catches the exception" };
    die(what, code as u64);
}

unsafe fn dispatched(t: *mut Thread) {
    let s = &mut (*t).state;
    let d = get::<u64>(s.gpr[4] + 32) as usize as *mut Dispatch;
    let record = (&raw mut (*d).record) as u64;
    if s.gpr[0] as u32 != 0 {
        (&raw mut (*d).at).write((&raw const (*d).caller).read());
        offer(t, d);
    } else if get::<u32>(record + 4) & 1 != 0 {
        die("the program went on after an exception that does not allow it", get::<u32>(record) as u64);
    } else {
        restore(s, (&raw mut (*d).context) as u64);
    }
}

/// `RaiseException(code, flags, count, arguments)`, as it has been called.
unsafe fn raise_exception(t: *mut Thread) {
    let s = &(*t).state;
    let (code, flags, arguments) = (s.gpr[1] as u32, s.gpr[2] as u32, s.gpr[9]);
    let count = if arguments == 0 { 0 } else { (s.gpr[8] as u32).min(15) };
    // The arguments may lie where the record goes.
    let mut given = [0u64; 15];
    for (i, v) in given.iter_mut().enumerate().take(count as usize) {
        *v = get(arguments + 8 * i as u64);
    }
    let d = ((s.gpr[4] - size_of::<Dispatch>() as u64 - 256) & !15) as usize as *mut Dispatch;
    probe(d as u64, s.gpr[4]);
    let context = (&raw mut (*d).context) as u64;
    let record = (&raw mut (*d).record) as u64;
    capture(s, context);
    (&raw mut (*d).at).write((&raw const (*d).context).read());
    std::ptr::write_bytes(record as usize as *mut u8, 0, RECORD);
    put(record, code);
    put(record + 4, flags & 1);
    put(record + 16, pc(context));
    put(record + 24, count);
    for (i, v) in given.iter().enumerate().take(count as usize) {
        put(record + 32 + 8 * i as u64, *v);
    }
    offer(t, d);
}

/// Go to `c`. An unwind that "consolidates" first runs a function of the
/// program, such as a `catch` block, which returns where to go on. As with
/// Windows, it runs below `below`: what it unwinds is still there, such as what
/// was thrown.
unsafe fn go_to(t: *mut Thread, c: u64, record: u64, below: u64) {
    let s = &mut (*t).state;
    restore(s, c);
    if record != 0 && get::<u32>(record) == LONGJUMP && get::<u32>(record + 24) >= 1 {
        long_jump(s, get(record + 32));
    }
    if record == 0 || get::<u32>(record) != CONSOLIDATE || get::<u32>(record + 24) == 0 {
        return arrive(t);
    }
    let sp = ((below - CONTEXT as u64 - 64) & !15) - 40;
    probe(sp, below);
    // The context may lie where its copy goes.
    std::ptr::copy(c as usize as *const u8, (sp + 64) as usize as *mut u8, CONTEXT);
    put(sp, CONSOLIDATED);
    put(sp + 40, sp + 64);
    s.gpr[1] = record;
    s.gpr[4] = sp;
    s.rip = get(record + 32);
}

/// Take from a `jmp_buf` the registers that `longjmp` gives back, as
/// `RtlRestoreContext` does after unwinding for it.
unsafe fn long_jump(s: &mut State, buffer: u64) {
    for (i, n) in [3, 4, 5, 6, 7, 12, 13, 14, 15].into_iter().enumerate() {
        s.gpr[n] = get(buffer + 8 + 8 * i as u64);
    }
    s.rip = get(buffer + 80);
    s.mxcsr = get(buffer + 88);
    for n in 6..16 {
        let low: [u64; 2] = get(buffer + 96 + 16 * (n as u64 - 6));
        s.ymm[n][..2].copy_from_slice(&low);
    }
}

unsafe fn consolidated(t: *mut Thread) {
    let s = &mut (*t).state;
    let c: u64 = get(s.gpr[4] + 32);
    let to = s.gpr[0];
    restore(s, c);
    s.rip = to;
    arrive(t);
}

/// Where an unwinding ends may be in the middle of a function of the DLL, which
/// catches with a `__try` of its own: that is jumped to, not called.
unsafe fn arrive(t: *mut Thread) {
    if dll::hooked() && !is_code((*t).state.rip) {
        dll::resume_native(t, (*t).state.gpr[4]);
        crate::arch::jump(t);
    }
}

/// Have the handlers of the frames inside `target` clean up, then go on at `ip`
/// in it, with `value` in RAX.
unsafe fn unwind(t: *mut Thread, target: u64, ip: u64, record: u64, value: u64) {
    let s = &(*t).state;
    // Everything here goes below what the program has on its stack.
    let was = s.gpr[4];
    let c = (was - CONTEXT as u64 - 64) & !15;
    let caller = (c - CONTEXT as u64) & !15;
    let spare = (caller - RECORD as u64 - 64) & !15;
    probe(spare, was);
    capture(s, c);
    let record = if record != 0 {
        record
    } else {
        std::ptr::write_bytes(spare as usize as *mut u8, 0, RECORD);
        // `STATUS_UNWIND`.
        put(spare, 0xc000_0027u32);
        spare
    };
    let flags: u32 = get(record + 4);
    put(record + 4, flags | UNWINDING | if target == 0 { EXIT_UNWIND } else { 0 });
    loop {
        bridge(c);
        if !more(c) {
            break;
        }
        std::ptr::copy_nonoverlapping(c as usize as *const u8, caller as usize as *mut u8, CONTEXT);
        let mut told = Told { target_ip: ip, context: c, ..Told::default() };
        let handler = virtual_unwind(t, caller, 2, &mut told);
        let (frame, here) = (told.frame, told.frame == target);
        if dll::callable(handler) {
            if here {
                put(record + 4, get::<u32>(record + 4) | TARGET_UNWIND);
            }
            call(t, spare - 128, handler, [record, frame, c, (&raw const told) as u64]);
        }
        if here {
            put(c + 0xf8, ip);
            put(register(c, 0), value);
            return go_to(t, c, record, spare - 128);
        }
        std::ptr::copy_nonoverlapping(caller as usize as *const u8, c as usize as *mut u8, CONTEXT);
    }
    die("the program unwinds to a frame that is not there", target);
}

/// Return from a function of Windows that the runtime has done.
unsafe fn leave(s: &mut State) {
    s.rip = get(s.gpr[4]);
    s.gpr[4] += 8;
}

/// Do what is at `rip` if it is the runtime's to do.
pub unsafe fn handle(t: *mut Thread, rip: u64, raise: bool, unwinding: bool) -> bool {
    let s = &mut (*t).state;
    let [rcx, rdx, r8, r9] = [s.gpr[1], s.gpr[2], s.gpr[8], s.gpr[9]];
    match rip {
        DISPATCHED => dispatched(t),
        CONSOLIDATED => consolidated(t),
        _ if raise => raise_exception(t),
        // `RtlUnwindEx` and `RtlUnwind` begin with the same four arguments.
        _ if unwinding => unwind(t, rcx, rdx, r8, r9),
        _ if crate::is(rip, crate::RESTORE) => go_to(t, rcx, rdx, s.gpr[4].min(rcx)),
        _ if crate::is(rip, crate::CAPTURE) => {
            capture(s, rcx);
            leave(s);
        }
        _ => return false,
    }
    true
}
