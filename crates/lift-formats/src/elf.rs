use crate::unwind::{self, Memory};
use crate::{u16le, u32le, u64le};
use lift_core::{BinaryFormat, CodeAddr, Detection, Image, Isa, PlatformId, Segment, Symbol};

/// ELF. Little-endian files of 32 bits, and of 64 bits for x86-64, can be
/// loaded.
pub struct Elf;

const PT_LOAD: u32 = 1;
/// Where `.eh_frame` is, for the runtime library.
const PT_GNU_EH_FRAME: u32 = 0x6474_e550;
const PF_X: u32 = 1;
const PF_W: u32 = 2;
const SHT_SYMTAB: u32 = 2;
const SHT_RELA: u32 = 4;
const SHT_DYNSYM: u32 = 11;
const SHT_INIT_ARRAY: u32 = 14;
const SHT_FINI_ARRAY: u32 = 15;
/// `R_X86_64_RELATIVE`.
const RELATIVE: u64 = 8;
/// The CPU mode of `lift-x86` for 64-bit code; 32-bit code is mode 0.
const MODE_64: u8 = 2;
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
        let wide = match b.get(4..6) {
            Some(&[1, 1]) => false,
            Some(&[2, 1]) if u16le(b, 18).map(machine) == Some(Isa::X86_64) => true,
            _ => return Err("only little-endian ELF files, 32-bit or x86-64, can be loaded".into()),
        };
        load(b, wide).ok_or_else(|| "truncated or corrupt ELF file".into())
    }
}

/// The fields of a section header that matter here.
struct SectionHeader {
    kind: u32,
    addr: u64,
    offset: usize,
    size: usize,
    link: usize,
}

fn load(b: &[u8], wide: bool) -> Option<Image> {
    let isa = machine(u16le(b, 18)?);
    let x86 = matches!(isa, Isa::X86 | Isa::X86_64);
    let word = |o: usize| u32le(b, o);
    // An address-sized field.
    let long = |o: usize| if wide { u64le(b, o) } else { word(o).map(u64::from) };
    let entry = long(24)?;

    let (phoff, shoff) = if wide { (long(32)?, long(40)?) } else { (long(28)?, long(32)?) };
    let fields = if wide { 54 } else { 42 };
    let (phsize, phnum) = (u16le(b, fields)? as usize, u16le(b, fields + 2)? as usize);
    let (shsize, shnum) = (u16le(b, fields + 4)? as usize, u16le(b, fields + 6)? as usize);

    let mut segments = Vec::new();
    let mut frames = None;
    for i in 0..phnum {
        let p = (phoff as usize).checked_add(i * phsize)?;
        let (offset, vaddr, paddr, filesz, memsz, flags) = if wide {
            (long(p + 8)?, long(p + 16)?, long(p + 24)?, long(p + 32)?, long(p + 40)?, word(p + 4)?)
        } else {
            (long(p + 4)?, long(p + 8)?, long(p + 12)?, long(p + 16)?, long(p + 20)?, word(p + 24)?)
        };
        // A process has its uninitialized data; a ROM only what is in the file.
        let size = if x86 { memsz.max(filesz) } else { filesz };
        if word(p)? == PT_GNU_EH_FRAME && x86 {
            frames = Some(vaddr);
        }
        if word(p)? != PT_LOAD || size == 0 {
            continue;
        }
        let (offset, filesz) = (offset as usize, filesz as usize);
        let mut bytes = b.get(offset..offset.checked_add(filesz)?)?.to_vec();
        if size > 1 << 30 {
            return None;
        }
        bytes.resize(size as usize, 0);
        segments.push(Segment {
            name: format!("load{i}"),
            // Without an operating system, this is the load address: startup
            // code moves data to its run address.
            addr: if x86 { vaddr } else { paddr },
            bytes,
            executable: flags & PF_X != 0,
            read_only: flags & PF_W == 0,
        });
    }

    // ARM function symbols carry the Thumb bit in bit 0.
    let code = |a: u64| {
        if isa == Isa::Arm {
            CodeAddr::new(if a & 1 != 0 { a & !1 } else { a & !3 }, (a & 1) as u8)
        } else {
            CodeAddr::new(a, if isa == Isa::X86_64 { MODE_64 } else { 0 })
        }
    };

    let header = |i: usize| {
        let s = (shoff as usize).checked_add(i.checked_mul(shsize)?)?;
        Some(if wide {
            SectionHeader {
                kind: word(s + 4)?,
                addr: long(s + 16)?,
                offset: long(s + 24)? as usize,
                size: long(s + 32)? as usize,
                link: word(s + 40)? as usize,
            }
        } else {
            SectionHeader {
                kind: word(s + 4)?,
                addr: long(s + 12)?,
                offset: long(s + 16)? as usize,
                size: long(s + 20)? as usize,
                link: word(s + 24)? as usize,
            }
        })
    };
    let executable = |a: u64| segments.iter().any(|s: &Segment| s.executable && s.range().contains(&a));

    let mut functions = Vec::new();
    // Code addresses without names.
    let mut pointers = Vec::new();
    for i in 0..shnum {
        let s = header(i)?;
        let data = || b.get(s.offset..s.offset.checked_add(s.size)?);
        match s.kind {
            SHT_SYMTAB | SHT_DYNSYM => {
                let strings = header(s.link)?.offset;
                for sym in data()?.chunks_exact(if wide { 24 } else { 16 }) {
                    let (name, value, info) = if wide {
                        (u32le(sym, 0)?, u64le(sym, 8)?, sym[4])
                    } else {
                        (u32le(sym, 0)?, u32le(sym, 4)? as u64, sym[12])
                    };
                    if info & 15 != STT_FUNC || value == 0 {
                        continue;
                    }
                    let name = b.get(strings.checked_add(name as usize)?..)?;
                    let name = name.split(|&c| c == 0).next()?;
                    functions.push(Symbol { at: code(value), name: String::from_utf8_lossy(name).into_owned() });
                }
            }
            SHT_INIT_ARRAY | SHT_FINI_ARRAY if x86 && s.addr != 0 => {
                let step = if wide { 8 } else { 4 };
                for at in (s.offset..s.offset.checked_add(s.size)?).step_by(step) {
                    pointers.push(long(at)?);
                }
            }
            // Position-independent x86-64 code lists its pointers.
            SHT_RELA if wide && x86 => {
                for r in data()?.chunks_exact(24) {
                    if u64le(r, 8)? & 0xffff_ffff == RELATIVE {
                        pointers.push(u64le(r, 16)?);
                    }
                }
            }
            _ => {}
        }
    }
    // What a stripped file still says of every function.
    let view = View { segments: &segments, wide };
    let described = frames.and_then(|at| {
        let start = unwind::eh_frame_at(&view, at)?;
        let end = segments.iter().find(|s| s.range().contains(&start))?.range().end;
        unwind::eh_frame(&view, start, end)
    });
    pointers.extend(described.unwrap_or_default());
    pointers.sort_unstable();
    pointers.dedup();
    for p in pointers.into_iter().filter(|&p| executable(p)) {
        functions.push(Symbol { at: code(p), name: format!("sub_{p:x}") });
    }
    // A table and its dynamic copy name the same functions.
    functions.sort_by_key(|s| s.at);
    functions.dedup_by_key(|s| s.at);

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

/// The loaded program.
struct View<'a> {
    segments: &'a [Segment],
    wide: bool,
}

impl Memory for View<'_> {
    fn at(&self, addr: u64) -> Option<&[u8]> {
        let s = self.segments.iter().find(|s| s.range().contains(&addr))?;
        s.bytes.get((addr - s.addr) as usize..)
    }
    fn is_code(&self, addr: u64) -> bool {
        self.segments.iter().any(|s| s.executable && s.range().contains(&addr))
    }
    fn wide(&self) -> bool {
        self.wide
    }
}
