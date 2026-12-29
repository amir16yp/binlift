//! A return address that a routine computes is found, though nothing holds it.

use lift_core::{Architecture, CodeAddr, CodeSource};
use lift_x86::{Level, X86};

struct Bytes(&'static [u8]);

impl CodeSource for Bytes {
    fn fetch8(&self, addr: u64) -> Option<u8> {
        self.0.get(addr as usize).copied()
    }
    fn fetch16(&self, addr: u64) -> Option<u16> {
        Some(u16::from_le_bytes([self.fetch8(addr)?, self.fetch8(addr + 1)?]))
    }
    fn fetch32(&self, addr: u64) -> Option<u32> {
        Some(self.fetch16(addr)? as u32 | (self.fetch16(addr + 2)? as u32) << 16)
    }
}

#[test]
fn past_the_call() {
    // As a protection calls the system: CALL $+5; PUSH EAX; MOV EAX, [n];
    // XOR EAX, [n]; XCHG [ESP], EAX; ADD DWORD [ESP+4], 0x18; RET
    let stub = Bytes(&[
        0xe8, 0, 0, 0, 0, 0x50, 0xa1, 0, 0, 0, 0, 0x33, 0x05, 0, 0, 0, 0, 0x87, 0x04, 0x24, 0x83, 0x44, 0x24, 0x04, 0x18, 0xc3,
    ]);
    let x86 = X86::new(Level::Skylake, lift_x86::MODE_32);
    assert_eq!(x86.address_taken(&stub, CodeAddr::new(0, lift_x86::MODE_32)), Some(5 + 0x18));
    // Jumped to instead: CALL $+5; NOP; ADD DWORD [ESP], 0x10; SAR ECX, 0; JMP
    let jumped = Bytes(&[0xe8, 0, 0, 0, 0, 0x90, 0x81, 0x04, 0x24, 0x10, 0, 0, 0, 0xc1, 0xf9, 0x00, 0xe9, 0, 1, 0, 0]);
    assert_eq!(x86.address_taken(&jumped, CodeAddr::new(0, lift_x86::MODE_32)), Some(5 + 0x10));
    // A call that only reads where it is takes no address.
    let here = Bytes(&[0xe8, 0, 0, 0, 0, 0x58, 0xc3]);
    assert_eq!(x86.address_taken(&here, CodeAddr::new(0, lift_x86::MODE_32)), None);
}

#[test]
fn a_disguised_jump() {
    // MOV EAX, [0x20]; PUSH ECX; MOV ECX, [0x24]; ROR EAX, CL; POP ECX;
    // XCHG [ESP+4], EAX; POPFD; RET
    let stub = Bytes(&[
        0xa1, 0x20, 0, 0, 0, 0x51, 0x8b, 0x0d, 0x24, 0, 0, 0, 0xd3, 0xc8, 0x59, 0x87, 0x44, 0x24, 0x04, 0x9d, 0xc3, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0x00, 0x34, 0x12, 0x00, 0x08, 0, 0, 0,
    ]);
    let x86 = X86::new(Level::Penryn, lift_x86::MODE_32);
    assert_eq!(x86.address_taken(&stub, CodeAddr::new(0, lift_x86::MODE_32)), Some(0x1234));
}
