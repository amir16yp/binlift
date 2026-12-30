//! Exceptions of 32-bit programs, as far as Windows has a part in them. A
//! function that catches, or has objects to destroy, links a record with its
//! handler at `fs:[0]`. Windows will not call those handlers here, as they are
//! in pages that are no longer executable, so raising and unwinding are done
//! by the runtime: the same way as for the web.
//!
//! Handlers are jumped to, with a return address that leads back, so that one
//! that never returns leaves nothing behind.

use crate::{die, dll::callable, probe, Thread};
use lift_x86::State;

/// Where handlers return to. Nothing is at these addresses.
const DISPATCHED: u32 = 0xffff_fe00;
const UNWOUND: u32 = 0xffff_fe10;
/// The handler of the record that is linked while a handler runs.
const RUNNING: u32 = 0xffff_fe20;
/// The end of the chain.
const END: u32 = u32::MAX;
const NONCONTINUABLE: u32 = 1;
const UNWINDING: u32 = 2;
const EXIT_UNWIND: u32 = 4;
/// Sizes of `EXCEPTION_RECORD` and of the x86 `CONTEXT`.
const RECORD: u32 = 0x50;
const CONTEXT: u32 = 0x2cc;
/// Where `CONTEXT` has EDI, ESI, EBX, EDX, ECX, EAX, EBP and ESP, and which
/// registers of the CPU those are.
const REGISTERS: [(u32, usize); 8] = [(0x9c, 7), (0xa0, 6), (0xa4, 3), (0xa8, 2), (0xac, 1), (0xb0, 0), (0xb4, 5), (0xc4, 4)];
const EIP: u32 = 0xb8;
const EFLAGS: u32 = 0xc0;

unsafe fn read(at: u32) -> u32 {
    std::ptr::read_unaligned(at as usize as *const u32)
}

unsafe fn write(at: u32, v: u32) {
    std::ptr::write_unaligned(at as usize as *mut u32, v)
}

/// Do what is at `rip` if it is the runtime's to do.
pub unsafe fn handle(t: *mut Thread, rip: u64, raise: bool, unwind: bool) -> bool {
    let s = &mut (*t).state;
    match rip as u32 {
        DISPATCHED => dispatched(s),
        UNWOUND => unwound(s),
        _ if raise => raise_exception(s),
        _ if unwind => rtl_unwind(s),
        _ => return false,
    }
    true
}

/// The first record from `frame` on whose handler is the program's. Others are
/// those of the runtime, or of Windows.
unsafe fn guest_frame(mut frame: u32) -> u32 {
    while frame != END && frame != 0 && (read(frame + 4) == RUNNING || !callable(read(frame + 4) as u64)) {
        frame = read(frame);
    }
    frame
}

/// Go on at `to` with the stack pointer at `esp`.
fn go(s: &mut State, to: u32, esp: u32) {
    s.rip = to as u64;
    s.gpr[4] = esp as u64;
}

/// Jump to the handler of `frame` so that it returns to `back`, keeping
/// `state` above its arguments, all below `base`.
unsafe fn enter_handler(s: &mut State, back: u32, base: u32, state: &[u32], record: u32, frame: u32, context: u32) {
    let words = 6 + state.len() as u32;
    let esp = (base - 4 * words - 24) & !3;
    probe(esp as u64, base as u64);
    // Windows links a record of its own while a handler runs. The C library
    // counts on it: after unwinding, it links what was first back in.
    let running = esp + 4 * words;
    write(running, read(s.base[4] as u32));
    write(running + 4, RUNNING);
    write(s.base[4] as u32, running);
    // The last word is what a handler may write the frame of a nested one to.
    let dispatcher = esp + 4 * (words - 1);
    let call = [back, record, frame, context, dispatcher];
    for (i, v) in call.iter().chain(state).chain(&[0]).enumerate() {
        write(esp + 4 * i as u32, *v);
    }
    go(s, read(frame + 4), esp);
}

/// `RaiseException(code, flags, count, arguments)`, as it has been called.
unsafe fn raise_exception(s: &mut State) {
    let esp = s.gpr[4] as u32;
    let [back, code, flags, count, arguments]: [u32; 5] = std::array::from_fn(|i| read(esp + 4 * i as u32));
    let after = esp + 20;

    let context = (after - CONTEXT - RECORD - 16) & !15;
    let record = context + CONTEXT;
    probe(context as u64, esp as u64);
    let count = if arguments == 0 { 0 } else { count.min(15) };
    // The arguments may lie where the record goes.
    let mut given = [0; 15];
    for i in 0..count {
        given[i as usize] = read(arguments + 4 * i);
    }
    std::ptr::write_bytes(context as usize as *mut u8, 0, (CONTEXT + RECORD) as usize);
    // All of the context but the floating point and debug registers.
    write(context, 0x1_0007);
    for (at, register) in REGISTERS {
        write(context + at, s.gpr[register] as u32);
    }
    write(context + 0xc4, after);
    write(context + EIP, back);
    write(context + EFLAGS, s.eflags());
    for (at, segment) in [(0xbc, 1), (0xc8, 2)] {
        write(context + at, s.sel[segment] as u32);
    }
    for (i, v) in [code, flags & NONCONTINUABLE, 0, back, count].iter().enumerate() {
        write(record + 4 * i as u32, *v);
    }
    for i in 0..count {
        write(record + 20 + 4 * i, given[i as usize]);
    }
    offer(s, read(s.base[4] as u32), record, context);
}

/// Ask the handler of `frame`, or be done if there is none left.
unsafe fn offer(s: &mut State, frame: u32, record: u32, context: u32) {
    let frame = guest_frame(frame);
    if frame != END && frame != 0 {
        enter_handler(s, DISPATCHED, context, &[frame, record, context], record, frame, context);
        return;
    }
    let code = read(record);
    // A thread's name, told to a debugger: without one, the program goes on.
    if code == 0x406d_1388 {
        return resume(s, context);
    }
    let what = if code == 0xe06d_7363 { "nothing catches the C++ exception" } else { "nothing catches the exception" };
    die(what, code as u64);
}

/// Go on with the registers of `context`.
unsafe fn resume(s: &mut State, context: u32) {
    for (at, register) in REGISTERS {
        s.gpr[register] = read(context + at) as u64;
    }
    s.set_eflags(read(context + EFLAGS));
    s.rip = read(context + EIP) as u64;
}

/// A handler that was asked has returned: the stack has its four arguments,
/// and then what was kept.
unsafe fn dispatched(s: &mut State) {
    let esp = s.gpr[4] as u32;
    let [frame, record, context]: [u32; 3] = std::array::from_fn(|i| read(esp + 16 + 4 * i as u32));
    write(s.base[4] as u32, read(esp + 32));
    match s.gpr[0] as u32 {
        // Go on where it was raised, perhaps with other registers.
        0 if read(record + 4) & NONCONTINUABLE == 0 => resume(s, context),
        0 => die("the program went on after an exception that does not allow it", read(record) as u64),
        _ => offer(s, read(frame), record, context),
    }
}

/// `RtlUnwind(target, ip, record, value)`: have the handlers of the frames
/// inside `target` clean up, or all of them, and unlink them. Then return to
/// the caller, with `value` in EAX.
unsafe fn rtl_unwind(s: &mut State) {
    let esp = s.gpr[4] as u32;
    let [back, target, _, record, value]: [u32; 5] = std::array::from_fn(|i| read(esp + 4 * i as u32));
    let after = esp + 20;
    let mut base = esp - 32;
    let record = if record != 0 {
        record
    } else {
        base -= RECORD;
        probe(base as u64, esp as u64);
        std::ptr::write_bytes(base as usize as *mut u8, 0, RECORD as usize);
        // `STATUS_UNWIND`.
        write(base, 0xc000_0027);
        write(base + 12, back);
        base
    };
    let flags = read(record + 4);
    write(record + 4, flags | UNWINDING | if target == 0 { EXIT_UNWIND } else { 0 });
    unwind(s, [target, record, back, after, base, value]);
}

/// Where the link to the innermost record of the program inside `target` is.
unsafe fn innermost(s: &State, target: u32) -> Option<(u32, u32)> {
    let mut link = s.base[4] as u32;
    loop {
        let frame = read(link);
        if frame == target || frame == END || frame == 0 {
            return None;
        }
        if read(frame + 4) == RUNNING {
            write(link, read(frame));
            continue;
        }
        if callable(read(frame + 4) as u64) {
            return Some((link, frame));
        }
        link = frame;
    }
}

unsafe fn unwind(s: &mut State, state: [u32; 6]) {
    let [target, record, back, after, base, value] = state;
    let Some((_, frame)) = innermost(s, target) else {
        s.gpr[0] = value as u64;
        return go(s, back, after);
    };
    // Handlers are given a context, which those of unwinding leave alone.
    enter_handler(s, UNWOUND, base, &[target, record, back, after, base, value], record, frame, 0);
}

unsafe fn unwound(s: &mut State) {
    let esp = s.gpr[4] as u32;
    let state: [u32; 6] = std::array::from_fn(|i| read(esp + 16 + 4 * i as u32));
    write(s.base[4] as u32, read(esp + 44));
    if let Some((link, frame)) = innermost(s, state[0]) {
        write(link, read(frame));
    }
    unwind(s, state);
}
