use crate::{u16le, u32le};
use lift_core::{BinaryFormat, CodeAddr, Detection, Image, Isa, PlatformId, Segment, Symbol};

/// ELF. Little-endian 32-bit files can be loaded.
pub struct Elf;

const PT_LOAD: u32 = 1;
const PF_X: u32 = 1;
const PF_W: u32 = 2;
const SHT_SYMTAB: u32 = 2;
const STT_FUNC: u8 = 2;

fn machine(m: u16) -> Isa {
    match m {
        3 => Isa::X86,
        8 => Isa::Mips,
        20 | 21 => Isa::PowerPc,
        40 => Isa::Arm,
        62 => Isa::X86_64,
        183 => Isa::Aarch64,
        243 => Isa::RiscV,
        m => Isa::Unknown(m as u32),
    }
}

impl BinaryFormat for Elf {
    fn detect(&self, b: &[u8]) -> Option<Detection> {
        if !b.starts_with(b"\x7fELF") || b.len() < 0x34 {
            return None;
        }
        let big = b[5] == 2;
        let m = u16::from_le_bytes([b[18], b[19]]);
        let isa = machine(if big { m.swap_bytes() } else { m });
        let bits = if b[4] == 2 { 64 } else { 32 };
        let endian = if big { "big" } else { "little" };
        Some(Detection {
            format: "ELF",
            isa,
            confidence: 100,
            evidence: vec![format!("ELF magic, {bits}-bit {endian}-endian")],
        })
    }

    fn load(&self, b: &[u8]) -> Result<Image, String> {
        if b.get(4..6) != Some(&[1, 1]) {
            return Err("only 32-bit little-endian ELF files can be loaded".into());
        }
        load32(b).ok_or_else(|| "truncated or corrupt ELF file".into())
    }
}

fn load32(b: &[u8]) -> Option<Image> {
    let isa = machine(u16le(b, 18)?);
    let word = |o: usize| u32le(b, o);
    let entry = word(24)?;

    let (phoff, phsize, phnum) = (word(28)? as usize, u16le(b, 42)? as usize, u16le(b, 44)? as usize);
    let mut segments = Vec::new();
    for i in 0..phnum {
        let p = phoff.checked_add(i * phsize)?;
        let (offset, paddr, filesz, flags) =
            (word(p + 4)? as usize, word(p + 12)?, word(p + 16)? as usize, word(p + 24)?);
        if word(p)? != PT_LOAD || filesz == 0 {
            continue;
        }
        segments.push(Segment {
            name: format!("load{i}"),
            // The load address: startup code moves data to its run address.
            addr: paddr as u64,
            bytes: b.get(offset..offset.checked_add(filesz)?)?.to_vec(),
            executable: flags & PF_X != 0,
            read_only: flags & PF_W == 0,
        });
    }

    // ARM function symbols carry the Thumb bit in bit 0.
    let code = |a: u32| {
        if isa == Isa::Arm {
            CodeAddr::new(if a & 1 != 0 { a & !1 } else { a & !3 } as u64, (a & 1) as u8)
        } else {
            CodeAddr::new(a as u64, 0)
        }
    };

    let mut functions = Vec::new();
    let (shoff, shsize, shnum) = (word(32)? as usize, u16le(b, 46)? as usize, u16le(b, 48)? as usize);
    for i in 0..shnum {
        let s = shoff.checked_add(i * shsize)?;
        if word(s + 4)? != SHT_SYMTAB {
            continue;
        }
        let (off, size, link) = (word(s + 16)? as usize, word(s + 20)? as usize, word(s + 24)? as usize);
        let strings = word(shoff.checked_add(link.checked_mul(shsize)?)? + 16)? as usize;
        for sym in b.get(off..off.checked_add(size)?)?.chunks_exact(16) {
            let (name, value) = (u32le(sym, 0)? as usize, u32le(sym, 4)?);
            if sym[12] & 15 != STT_FUNC || value == 0 {
                continue;
            }
            let name = b.get(strings.checked_add(name)?..)?;
            let name = name.split(|&c| c == 0).next()?;
            functions.push(Symbol { at: code(value), name: String::from_utf8_lossy(name).into_owned() });
        }
    }

    Some(Image {
        format: "ELF",
        isa,
        platform: PlatformId::Generic,
        title: String::new(),
        segments,
        volatile: vec![],
        banking: None,
        entry: code(entry),
        functions,
    })
}
