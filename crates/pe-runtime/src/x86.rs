//! 32-bit Windows: the thunks between native code and lifted code.
//!
//! Unlike 64-bit code, 32-bit code returns floating point numbers on the x87
//! stack, so that stack moves between the FPU and the guest state.

use crate::{bl_run, Thread, SLOT};
use lift_x86::State;
use std::arch::{asm, global_asm};
use std::mem::offset_of;

pub const MODE: u8 = lift_x86::MODE_32;
/// A pointer or a stack slot of the guest.
pub type Word = u32;
/// Where `CONTEXT` holds the program counter.
pub const CONTEXT_PC: usize = 0xb8;
pub const CONTEXT_SP: usize = 0xc4;
/// Address space is scarce.
pub const HOST_STACK: usize = 8 << 20;
/// The segment register that addresses the thread block: FS.
pub const THREAD_SEGMENT: usize = 4;

pub unsafe fn thread_block() -> u64 {
    let teb: u32;
    asm!("mov {}, fs:[0x18]", out(reg) teb);
    teb as u64
}

/// Where the stack that runs begins.
pub unsafe fn stack_base() -> u64 {
    let base: u32;
    asm!("mov {}, fs:[4]", out(reg) base);
    base as u64
}

/// Call `bl_run` anew, leaving whatever is on the runtime's stack.
pub unsafe fn restart(t: *mut Thread) -> ! {
    asm!("jmp {}", sym bl_restart, in("ecx") t, options(noreturn))
}

/// What `FNSAVE` writes: seven words of environment, then `ST(0)` to `ST(7)`.
const ENVIRONMENT: usize = 28;
const IMAGE: usize = ENVIRONMENT + 8 * 10;

/// Move the FPU's registers into the guest state, leaving it empty.
pub unsafe fn take_x87(s: &mut State) {
    let mut image = [0u8; IMAGE];
    // `FNSAVE` also resets the control word, which is the caller's.
    asm!("fnsave [{0}]", "fldcw [{0}]", in(reg) image.as_mut_ptr(), options(nostack));
    let word = |at: usize| u16::from_le_bytes([image[at], image[at + 1]]);
    s.fpu.control = word(0);
    s.fpu.status = word(4);
    let (tags, top) = (word(8), s.fpu.top() as usize);
    s.fpu.empty = (0..8).filter(|i| tags >> (2 * i) & 3 == 3).fold(0, |m, i| m | 1 << i);
    for (i, r) in image[ENVIRONMENT..].chunks_exact(10).enumerate() {
        let significand = u64::from_le_bytes(r[..8].try_into().expect("eight bytes"));
        s.fpu.regs[(top + i) & 7] = (significand, u16::from_le_bytes([r[8], r[9]]));
    }
}

/// Load the guest's x87 registers into the FPU.
pub unsafe fn give_x87(s: &State) {
    let mut image = [0u8; IMAGE];
    let tags = (0..8).filter(|i| s.fpu.empty >> i & 1 != 0).fold(0u16, |t, i| t | 3 << (2 * i));
    for (at, word) in [(0, s.fpu.control), (4, s.fpu.status), (8, tags)] {
        image[at..at + 2].copy_from_slice(&word.to_le_bytes());
    }
    let top = s.fpu.top() as usize;
    for (i, r) in image[ENVIRONMENT..].chunks_exact_mut(10).enumerate() {
        let (significand, exponent) = s.fpu.regs[(top + i) & 7];
        r[..8].copy_from_slice(&significand.to_le_bytes());
        r[8..].copy_from_slice(&exponent.to_le_bytes());
    }
    asm!("frstor [{0}]", in(reg) image.as_ptr(), options(nostack, readonly));
}

extern "C" {
    pub fn bl_enter();
    #[allow(improper_ctypes)]
    pub fn bl_native(t: *mut Thread, target: u32);
    fn bl_restart();
}

global_asm!(
    r#"
.macro load_gprs
    mov ecx, [eax+8]
    mov edx, [eax+16]
    mov ebx, [eax+24]
    mov ebp, [eax+40]
    mov esi, [eax+48]
    mov edi, [eax+56]
.endm
.macro store_gprs
    mov [ecx+16], edx
    mov [ecx+24], ebx
    mov [ecx+32], esp
    mov [ecx+40], ebp
    mov [ecx+48], esi
    mov [ecx+56], edi
.endm
.macro load_vectors
    ldmxcsr [eax+{mxcsr}]
    .irp n,0,1,2,3,4,5,6,7
    movups xmm\n, [eax+{ymm}+32*\n]
    .endr
.endm
.macro store_vectors
    stmxcsr [ecx+{mxcsr}]
    .irp n,0,1,2,3,4,5,6,7
    movups [ecx+{ymm}+32*\n], xmm\n
    .endr
.endm
// Saves EAX and ECX to the thread, whose address is left in ECX.
.macro store_eax_ecx
    push ecx
    mov ecx, [{slot}]
    mov ecx, fs:[0xe10+ecx*4]
    mov [ecx], eax
    pop dword ptr [ecx+8]
.endm

// Native code called an original function: [esp] is its return address.
.globl _bl_enter
_bl_enter:
    store_eax_ecx
    store_gprs
    store_vectors
    cld
// Also jumped to, with the thread in ECX.
.globl _bl_restart
_bl_restart:
    mov esp, [ecx+{host_sp}]
    sub esp, 12
    push ecx
    call {run}
    // The guest returned: give the caller its registers back.
    load_vectors
    mov esp, [eax+32]
    push dword ptr [eax+{rip}]
    push dword ptr [eax]
    load_gprs
    pop eax
    ret

// bl_native(thread, target): call native code with the guest's registers and
// stack, whose top is the return address to replace. The callee may remove
// its arguments from that stack.
.globl _bl_native
_bl_native:
    push ebx
    push esi
    push edi
    push ebp
    mov eax, [esp+20]
    mov ecx, [esp+24]
    push dword ptr [eax+{host_sp}]
    // Callbacks from the callee continue below this.
    mov [eax+{host_sp}], esp
    load_vectors
    mov esp, [eax+32]
    // The target goes below the slot of the return address, which the call
    // overwrites: every register is the callee's to take an argument in, as
    // the frame handlers of the C library take one in EAX.
    mov [esp-4], ecx
    add esp, 4
    load_gprs
    mov eax, [eax]
    call dword ptr [esp-8]
    store_eax_ecx
    store_gprs
    store_vectors
    cld
    mov esp, [ecx+{host_sp}]
    pop dword ptr [ecx+{host_sp}]
    pop ebp
    pop edi
    pop esi
    pop ebx
    ret
"#,
    slot = sym SLOT,
    run = sym bl_run,
    host_sp = const offset_of!(Thread, host_sp),
    rip = const offset_of!(State, rip),
    mxcsr = const offset_of!(State, mxcsr),
    ymm = const offset_of!(State, ymm),
);