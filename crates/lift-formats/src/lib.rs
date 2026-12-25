//! Platform-independent executable containers.
//!
//! ELF32 can be loaded. PE, Mach-O, NDS and WebAssembly are identified along
//! with their instruction set, but have no loader yet.

mod elf;

pub use elf::Elf;

use lift_core::{BinaryFormat, Detection, Image, Isa};

pub(crate) fn u16le(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(o..o.checked_add(2)?)?.try_into().ok()?))
}
pub(crate) fn u32le(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o.checked_add(4)?)?.try_into().ok()?))
}

/// A container that is recognised but not loadable.
pub struct Sniffer {
    pub format: &'static str,
    probe: fn(&[u8]) -> Option<Isa>,
}

pub static SNIFFERS: [Sniffer; 4] = [
    Sniffer { format: "PE", probe: probe_pe },
    Sniffer { format: "Mach-O", probe: probe_macho },
    Sniffer { format: "Nintendo DS ROM", probe: probe_nds },
    Sniffer { format: "WebAssembly", probe: |b| b.starts_with(b"\0asm").then_some(Isa::Wasm) },
];

impl BinaryFormat for Sniffer {
    fn detect(&self, bytes: &[u8]) -> Option<Detection> {
        let isa = (self.probe)(bytes)?;
        Some(Detection { format: self.format, isa, confidence: 90, evidence: vec!["header signature".into()] })
    }
    fn load(&self, _: &[u8]) -> Result<Image, String> {
        Err(format!("{} files are recognised, but there is no loader for them yet", self.format))
    }
}

fn probe_pe(b: &[u8]) -> Option<Isa> {
    let pe = u32le(b, 0x3c)? as usize;
    if !b.starts_with(b"MZ") || b.get(pe..pe.checked_add(4)?)? != b"PE\0\0" {
        return None;
    }
    Some(match u16le(b, pe + 4)? {
        0x14c => Isa::X86,
        0x8664 => Isa::X86_64,
        0x1c0 | 0x1c2 | 0x1c4 => Isa::Arm,
        0xaa64 => Isa::Aarch64,
        m => Isa::Unknown(m as u32),
    })
}

fn probe_macho(b: &[u8]) -> Option<Isa> {
    if !matches!(u32le(b, 0)?, 0xfeed_face | 0xfeed_facf) {
        return None;
    }
    Some(match u32le(b, 4)? {
        7 => Isa::X86,
        0x0100_0007 => Isa::X86_64,
        12 => Isa::Arm,
        0x0100_000c => Isa::Aarch64,
        18 => Isa::PowerPc,
        m => Isa::Unknown(m),
    })
}

fn probe_nds(b: &[u8]) -> Option<Isa> {
    // The header checksum (CRC-16/MODBUS over 0x15e bytes) is conclusive.
    let crc = b.get(..0x15e)?.iter().fold(0xffffu16, |mut c, &x| {
        c ^= x as u16;
        for _ in 0..8 {
            c = if c & 1 != 0 { c >> 1 ^ 0xa001 } else { c >> 1 };
        }
        c
    });
    (u16le(b, 0x15e)? == crc && u32le(b, 0x20)? >= 0x200).then_some(Isa::Arm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_pe_and_rejects_noise() {
        let mut pe = vec![0u8; 0x100];
        pe[..2].copy_from_slice(b"MZ");
        pe[0x3c] = 0x80;
        pe[0x80..0x86].copy_from_slice(b"PE\0\0\x64\x86");
        assert_eq!(probe_pe(&pe), Some(Isa::X86_64));
        pe[0x3c..0x40].fill(0xff);
        for s in &SNIFFERS {
            assert!(s.detect(&pe).is_none(), "{}", s.format);
            assert!(s.detect(&[]).is_none());
            assert!(s.detect(&vec![0; 0x400]).is_none());
        }
    }
}
