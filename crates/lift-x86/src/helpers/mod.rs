//! The functions lifted code calls for what the IR cannot express. They do not
//! depend on a platform: compiled programs link to the C symbols here, and an
//! interpreter passes [`lift_core::eval::Host::intrinsic`] on to
//! [`intrinsic`].
//!
//! A platform provides memory, and the traps and port accesses named by the
//! constants of this module.

pub mod inline;
mod fpu;
pub mod soft;
pub mod system;
pub mod vector;

use crate::state::State;

/// `x86_pure(code, a, b, c, control) -> i64`, see [`vector::Code`].
pub const PURE: &str = "x86_pure";
/// `x86_state(cpu, operation, a, b) -> i64`, see [`system::Operation`].
pub const STATE: &str = "x86_state";

/// Provided by the platform: `INT n`, `INT3` and `INTO`, with the vector.
pub const INT: &str = "x86_int";
/// Provided by the platform: a fault raised by an instruction, with the vector.
/// The PC is that of the instruction.
pub const FAULT: &str = "x86_fault";
/// Provided by the platform: an opcode the CPU does not have. The PC is that of
/// the instruction.
pub const UNDEFINED: &str = "x86_undefined";
/// Provided by the platform: `HLT`.
pub const HALT: &str = "x86_halt";
/// Provided by the platform: 0 for `SYSCALL`, 1 `SYSENTER`, 2 `SYSRET`,
/// 3 `SYSEXIT`.
pub const SYSCALL: &str = "x86_syscall";
/// Provided by the platform: a VT-x instruction or `RSM`. The argument is the
/// ModRM or opcode byte that tells them apart.
pub const VIRTUALIZATION: &str = "x86_vmx";
/// Provided by the platform: `x86_in(cpu, port, bytes) -> i64`.
pub const IN: &str = "x86_in";
/// Provided by the platform: `x86_out(cpu, port, bytes, value)`.
pub const OUT: &str = "x86_out";

/// Run a helper for an interpreter. `None` if the platform must handle `name`.
pub fn intrinsic(state: &mut State, name: &str, args: &[u64]) -> Option<u64> {
    match name {
        PURE => Some(x86_pure(args[0] as u32, args[1], args[2], args[3], args[4])),
        STATE => Some(system::execute(state, args[0] as u32, args[1], args[2])),
        _ => None,
    }
}

#[no_mangle]
pub extern "C" fn x86_pure(code: u32, a: u64, b: u64, c: u64, control: u64) -> u64 {
    vector::pure(vector::Code::from_index(code as u64), a, b, c, control)
}

/// A new thread's state, for platforms that are not written in Rust.
#[no_mangle]
pub extern "C" fn x86_state_new(mode: u8) -> *mut State {
    Box::into_raw(Box::new(State { mode, ..State::default() }))
}

/// # Safety
/// `cpu` must come from [`x86_state_new`], and nothing may use it any more.
#[no_mangle]
pub unsafe extern "C" fn x86_state_free(cpu: *mut State) {
    drop(Box::from_raw(cpu));
}

/// # Safety
/// `cpu` must point to the [`State`] a lifted function was called with.
#[no_mangle]
pub unsafe extern "C" fn x86_state(cpu: *mut State, operation: u32, a: u64, b: u64) -> u64 {
    system::execute(&mut *cpu, operation, a, b)
}
