//! 64-bit Windows: the thunks between native code and lifted code.

use crate::{bl_run, Thread, SLOT};
use lift_x86::State;
use std::arch::{asm, global_asm};
use std::mem::offset_of;

pub const MODE: u8 = lift_x86::MODE_64;
/// A pointer or a stack slot of the guest.
pub type Word = u64;
/// Where `CONTEXT` holds the program counter.
pub const CONTEXT_PC: usize = 0xf8;
pub const CONTEXT_SP: usize = 0x98;
pub const HOST_STACK: usize = 64 << 20;
/// The segment register that addresses the thread block: GS.
pub const THREAD_SEGMENT: usize = 5;

pub unsafe fn thread_block() -> u64 {
    let teb: u64;
    asm!("mov {}, gs:[0x30]", out(reg) teb);
    teb
}

/// Where the stack that runs begins.
pub unsafe fn stack_base() -> u64 {
    let base: u64;
    asm!("mov {}, gs:[8]", out(reg) base);
    base
}

/// Call `bl_run` anew, leaving whatever is on the runtime's stack.
pub unsafe fn restart(t: *mut Thread) -> ! {
    asm!("jmp {}", sym bl_restart, in("rax") t, options(noreturn))
}

/// Go on in native code with the guest's registers and stack.
pub unsafe fn jump(t: *mut Thread) -> ! {
    asm!("jmp {}", sym bl_jump, in("rax") t, options(noreturn))
}

/// Nothing is passed in the x87 unit.
pub unsafe fn take_x87(_: &mut State) {}
/// Nothing is passed in the x87 unit.
pub unsafe fn give_x87(_: &State) {}
#[allow(improper_ctypes)]
extern "C" {
    pub fn bl_enter();
    pub fn bl_native(t: *mut Thread, target: u64);
    fn bl_restart();
    fn bl_jump();
}

global_asm!(
    r#"
.macro load_gprs
    mov rcx, [rax+8]
    mov rdx, [rax+16]
    mov rbx, [rax+24]
    mov rbp, [rax+40]
    mov rsi, [rax+48]
    mov rdi, [rax+56]
    .irp n,8,9,10,12,13,14,15
    mov r\n, [rax+8*\n]
    .endr
.endm
.macro store_gprs
    mov [rax+8], rcx
    mov [rax+16], rdx
    mov [rax+24], rbx
    mov [rax+32], rsp
    mov [rax+40], rbp
    mov [rax+48], rsi
    mov [rax+56], rdi
    .irp n,8,9,10,11,12,13,14,15
    mov [rax+8*\n], r\n
    .endr
.endm
.macro load_vectors
    ldmxcsr [rax+{mxcsr}]
    .irp n,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15
    movups xmm\n, [rax+{ymm}+32*\n]
    .endr
.endm
.macro store_vectors
    stmxcsr [rax+{mxcsr}]
    .irp n,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15
    movups [rax+{ymm}+32*\n], xmm\n
    .endr
.endm
.macro thread_to_rax
    mov rax, [rip+{slot}]
    mov rax, gs:[0x1480+rax*8]
.endm

// Native code called an original function: [rsp] is its return address.
.globl bl_enter
bl_enter:
    push rax
    thread_to_rax
    pop qword ptr [rax]
    store_gprs
    store_vectors
    cld
// Also jumped to, with the thread in RAX.
.globl bl_restart
bl_restart:
    mov rsp, [rax+{host_sp}]
    sub rsp, 32
    mov rcx, rax
    call {run}
    // The guest returned: give the caller its registers back. Also jumped to,
    // with the thread in RAX.
.globl bl_jump
bl_jump:
    load_vectors
    mov rsp, [rax+32]
    push qword ptr [rax+{rip}]
    push qword ptr [rax]
    load_gprs
    mov r11, [rax+88]
    pop rax
    ret

// bl_native(thread, target): call native code with the guest's registers and
// stack, whose top is the return address to replace.
.globl bl_native
bl_native:
    .irp r,rbx,rbp,rsi,rdi,r12,r13,r14,r15
    push \r
    .endr
    sub rsp, 168
    .irp n,6,7,8,9,10,11,12,13,14,15
    movaps [rsp+16*(\n-6)], xmm\n
    .endr
    push qword ptr [rcx+{host_sp}]
    sub rsp, 8
    // Callbacks from the callee continue below this.
    mov [rcx+{host_sp}], rsp
    mov r11, rdx
    mov rax, rcx
    load_vectors
    mov rsp, [rax+32]
    add rsp, 8
    load_gprs
    mov rax, [rax]
    call r11
    push rax
    thread_to_rax
    pop qword ptr [rax]
    store_gprs
    store_vectors
    cld
    mov rsp, [rax+{host_sp}]
    add rsp, 8
    pop qword ptr [rax+{host_sp}]
    .irp n,6,7,8,9,10,11,12,13,14,15
    movaps xmm\n, [rsp+16*(\n-6)]
    .endr
    add rsp, 168
    .irp r,r15,r14,r13,r12,rdi,rsi,rbp,rbx
    pop \r
    .endr
    ret
"#,
    slot = sym SLOT,
    run = sym bl_run,
    host_sp = const offset_of!(Thread, host_sp),
    rip = const offset_of!(State, rip),
    mxcsr = const offset_of!(State, mxcsr),
    ymm = const offset_of!(State, ymm),
);
