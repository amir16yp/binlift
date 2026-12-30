//! Exceptions of 32-bit programs, as far as Windows has a part in them. A
//! function that catches, or has objects to destroy, links a record with its
//! handler at `fs:[0]`. To raise an exception, Windows calls the handlers from
//! the innermost on. The handler is the compiler's own code, in the program or
//! its libraries: it matches types, unwinds with `RtlUnwind` and jumps to the
//! `catch`. So Visual C++, Borland, Delphi and the rest need nothing of their
//! own here. (GCC's DWARF and `setjmp` exceptions need not even this.)
//!
//! Handlers are not called from here but jumped to, with a return address that
//! leads back, so that one that never returns leaves nothing behind: lifted code
//! follows the program's stack wherever it goes.

use crate::core::{self as rt, *};
use lift_x86::state::State;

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

/// The first record of the chain is at the start of the thread's block.
fn chain() -> u32 {
    rt::current().teb()
}

/// The handler of the record that is linked while a handler runs.
const RUNNING: &str = "binlift_eh_dispatched";

fn running(frame: u32) -> bool {
    frame != END && frame != 0 && read::<u32>(frame + 4) == named(RUNNING)
}

/// Go on at `to` with the stack pointer at `esp`.
fn go(s: &mut State, to: u32, esp: u32) {
    s.rip = to as u64;
    s.gpr[4] = esp as u64;
}

/// Jump to the handler of `frame` so that it returns to `back`, keeping
/// `state` above its arguments, all below `base`.
fn enter_handler(s: &mut State, back: &str, base: u32, state: &[u32], record: u32, frame: u32, context: u32) {
    let words = 6 + state.len() as u32;
    let esp = (base - 4 * words - 24) & !3;
    // Windows links a record of its own while a handler runs. The C library
    // counts on it: after unwinding, it links what was first back in.
    let running = esp + 4 * words;
    write(running, read::<u32>(chain()));
    write(running + 4, named(RUNNING));
    write(chain(), running);
    // The last word is what a handler may write the frame of a nested one to.
    let dispatcher = esp + 4 * (words - 1);
    let call = [named(back), record, frame, context, dispatcher];
    for (i, v) in call.iter().chain(state).chain(&[0]).enumerate() {
        write(esp + 4 * i as u32, *v);
    }
    go(s, read(frame + 4), esp);
}

// ---- Raising -----------------------------------------------------------------

//= jump RaiseException(cpu, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_RaiseException(cpu: *mut State, code: u32, flags: u32, count: u32, arguments: u32) {
    let s = unsafe { &mut *cpu };
    let esp = s.gpr[4] as u32;
    let (back, after) = (read::<u32>(esp), esp + 20);

    let context = (after - CONTEXT - RECORD - 16) & !15;
    let record = context + CONTEXT;
    bytes(context, CONTEXT + RECORD).fill(0);
    // All of the context but the floating point and debug registers.
    write(context, 0x1_0007u32);
    for (at, register) in REGISTERS {
        write(context + at, s.gpr[register] as u32);
    }
    write(context + 0xc4, after);
    write(context + EIP, back);
    write(context + EFLAGS, s.eflags());
    for (i, segment) in [(0xbc, 1), (0xc8, 2)] {
        write(context + i, s.sel[segment] as u32);
    }
    let count = if arguments == 0 { 0 } else { count.min(15) };
    for (i, v) in [code, flags & NONCONTINUABLE, 0, back, count].iter().enumerate() {
        write(record + 4 * i as u32, *v);
    }
    for i in 0..count {
        write(record + 20 + 4 * i, read::<u32>(arguments + 4 * i));
    }
    offer(s, read(chain()), record, context, context);
}

/// Ask the handler of `frame`, or be done if there is none left.
fn offer(s: &mut State, mut frame: u32, record: u32, context: u32, base: u32) {
    while running(frame) {
        frame = read(frame);
    }
    if frame != END && frame != 0 {
        enter_handler(s, "binlift_eh_dispatched", base, &[frame, record, context], record, frame, context);
        return;
    }
    let code: u32 = read(record);
    // A thread's name, told to a debugger: without one, the program goes on.
    if code == 0x406d_1388 {
        return resume(s, context);
    }
    // A `throw` of C++: say what, which tells why.
    if code == 0xe06d_7363 && read::<u32>(record + 16) >= 3 {
        let what = thrown(read(record + 24), read(record + 28));
        die(&format!("binlift: the program threw {what}, which nothing catches"));
    }
    die(&format!("binlift: nothing catches the exception {code:#x} of the program"));
}

/// Go on with the registers of `context`.
fn resume(s: &mut State, context: u32) {
    for (at, register) in REGISTERS {
        s.gpr[register] = read::<u32>(context + at) as u64;
    }
    s.set_eflags(read(context + EFLAGS));
    s.rip = read::<u32>(context + EIP) as u64;
}

/// A handler that was asked has returned: the stack has its four arguments,
/// and then what was kept.
//= jump binlift_eh_dispatched(cpu)
#[no_mangle]
pub extern "C" fn x_binlift_eh_dispatched(cpu: *mut State) {
    let s = unsafe { &mut *cpu };
    let esp = s.gpr[4] as u32;
    let [frame, record, context]: [u32; 3] = read(esp + 16);
    write(chain(), read::<u32>(esp + 32));
    match s.gpr[0] as u32 {
        // Go on where it was raised, perhaps with other registers.
        0 if read::<u32>(record + 4) & NONCONTINUABLE == 0 => resume(s, context),
        0 => die("binlift: the program went on after an exception that does not allow it"),
        _ => offer(s, read(frame), record, context, context),
    }
}

// ---- Unwinding ---------------------------------------------------------------

/// Have the handlers of the frames inside `target` clean up, or all of them,
/// and unlink them. Then return to the caller, with `value` in EAX.
//= jump RtlUnwind(cpu, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_RtlUnwind(cpu: *mut State, target: u32, _to: u32, record: u32, value: u32) {
    let s = unsafe { &mut *cpu };
    let esp = s.gpr[4] as u32;
    let (back, after) = (read::<u32>(esp), esp + 20);
    s.gpr[0] = value as u64;
    let mut base = esp - 32;
    let record = if record != 0 {
        record
    } else {
        base -= RECORD;
        bytes(base, RECORD).fill(0);
        // `STATUS_UNWIND`.
        write(base, 0xc000_0027u32);
        write(base + 12, back);
        base
    };
    let flags: u32 = read(record + 4);
    write(record + 4, flags | UNWINDING | if target == 0 { EXIT_UNWIND } else { 0 });
    unwind(s, [target, record, back, after, base, value]);
}

fn unwind(s: &mut State, state: [u32; 6]) {
    let [target, record, back, after, base, value] = state;
    let mut frame: u32 = read(chain());
    while frame != target && running(frame) {
        frame = read(frame);
        write(chain(), frame);
    }
    if frame == target || frame == END || frame == 0 {
        s.gpr[0] = value as u64;
        return go(s, back, after);
    }
    // Handlers are given a context, which those of unwinding leave alone.
    enter_handler(s, "binlift_eh_unwound", base, &[target, record, back, after, base, value], record, frame, 0);
}

//= jump binlift_eh_unwound(cpu)
#[no_mangle]
pub extern "C" fn x_binlift_eh_unwound(cpu: *mut State) {
    let s = unsafe { &mut *cpu };
    let state: [u32; 6] = read(s.gpr[4] as u32 + 16);
    write(chain(), read::<u32>(s.gpr[4] as u32 + 44));
    let frame: u32 = read(chain());
    write(chain(), read::<u32>(frame));
    unwind(s, state);
}

// ---- What was thrown ---------------------------------------------------------

/// The type of what was thrown, as Visual C++ notes it, and its message if it
/// is a `std::exception`, or its number.
fn thrown(object: u32, info: u32) -> String {
    let text = |at: u32| String::from_utf8_lossy(cstr(at)).into_owned();
    // Thrown again, or by something that keeps no notes.
    if info == 0 {
        return "a C++ exception".into();
    }
    let types: u32 = read(info + 12);
    let names: Vec<String> = (0..read::<u32>(types).min(8))
        .map(|i| text(read::<u32>(read::<u32>(types + 4 + 4 * i) + 4) + 8))
        .collect();
    let Some(first) = names.first() else { return "a C++ exception".into() };
    let about = if names.iter().any(|n| n.contains("exception@")) && object != 0 {
        match read::<u32>(object + 4) {
            0 => String::new(),
            message => format!(" \"{}\"", text(message)),
        }
    } else if first == ".H" && object != 0 {
        format!(" {}", read::<i32>(object))
    } else if first.starts_with(".PA") && object != 0 {
        format!(" \"{}\"", text(read(object)))
    } else {
        String::new()
    };
    format!("{first}{about}")
}
