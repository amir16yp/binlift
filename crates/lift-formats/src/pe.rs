//! Windows PE, 32 and 64 bit, for x86.

use crate::{u16le, u32le, u64le};
use lift_core::{BinaryFormat, CodeAddr, Detection, Image, Isa, PlatformId, Segment, Symbol};

/// Data directory indices.
pub mod directory {
    pub const EXPORT: usize = 0;
    pub const IMPORT: usize = 1;
    pub const RESOURCE: usize = 2;
    pub const EXCEPTION: usize = 3;
    pub const SECURITY: usize = 4;
    pub const RELOCATION: usize = 5;
    pub const TLS: usize = 9;
    pub const LOAD_CONFIG: usize = 10;
    pub const BOUND_IMPORT: usize = 11;
    pub const DELAY_IMPORT: usize = 13;
}

pub const MACHINE_I386: u16 = 0x14c;
pub const MACHINE_AMD64: u16 = 0x8664;
/// Section characteristics.
pub const SECTION_EXECUTE: u32 = 0x2000_0000;
pub const SECTION_WRITE: u32 = 0x8000_0000;
/// The CPU modes of `lift-x86`.
const MODE_32: u8 = 0;
const MODE_64: u8 = 2;

#[derive(Clone, Debug)]
pub struct Section {
    pub name: [u8; 8],
    pub virtual_size: u32,
    pub rva: u32,
    pub raw_size: u32,
    pub raw_offset: u32,
    pub characteristics: u32,
}

/// A function or variable that a program takes from a DLL.
#[derive(Clone, Debug)]
pub struct Import {
    /// Address of the pointer to it.
    pub slot: u64,
    pub dll: String,
    /// `None` if it is known by `ordinal` only.
    pub name: Option<String>,
    pub ordinal: u16,
}

/// The headers of a PE file.
#[derive(Clone, Debug)]
pub struct Pe {
    pub machine: u16,
    /// PE32+.
    pub wide: bool,
    pub characteristics: u16,
    pub image_base: u64,
    pub entry: u32,
    pub size_of_image: u32,
    pub size_of_headers: u32,
    pub section_alignment: u32,
    pub file_alignment: u32,
    pub dll_characteristics: u16,
    /// Offset of the `PE` signature.
    pub header: usize,
    /// Offset of the optional header.
    pub optional: usize,
    /// Offset of the section table.
    pub section_table: usize,
    /// `(rva, size)` of each data directory.
    pub directories: Vec<(u32, u32)>,
    pub sections: Vec<Section>,
}

impl Pe {
    pub fn parse(b: &[u8]) -> Option<Pe> {
        if !b.starts_with(b"MZ") {
            return None;
        }
        let header = u32le(b, 0x3c)? as usize;
        if b.get(header..header.checked_add(4)?)? != b"PE\0\0" {
            return None;
        }
        let machine = u16le(b, header + 4)?;
        let count = u16le(b, header + 6)? as usize;
        let optional_size = u16le(b, header + 20)? as usize;
        let optional = header + 24;
        let wide = match u16le(b, optional)? {
            0x10b => false,
            0x20b => true,
            _ => return None,
        };
        let directory_count = u32le(b, optional + if wide { 108 } else { 92 })?.min(16) as usize;
        let first = optional + if wide { 112 } else { 96 };
        let directories = (0..directory_count)
            .map(|i| Some((u32le(b, first + 8 * i)?, u32le(b, first + 8 * i + 4)?)))
            .collect::<Option<_>>()?;
        let section_table = optional + optional_size;
        let sections = (0..count)
            .map(|i| {
                let at = section_table + 40 * i;
                Some(Section {
                    name: b.get(at..at + 8)?.try_into().ok()?,
                    virtual_size: u32le(b, at + 8)?,
                    rva: u32le(b, at + 12)?,
                    raw_size: u32le(b, at + 16)?,
                    raw_offset: u32le(b, at + 20)?,
                    characteristics: u32le(b, at + 36)?,
                })
            })
            .collect::<Option<_>>()?;
        Some(Pe {
            machine,
            wide,
            characteristics: u16le(b, header + 22)?,
            image_base: if wide { u64le(b, optional + 24)? } else { u32le(b, optional + 28)? as u64 },
            entry: u32le(b, optional + 16)?,
            section_alignment: u32le(b, optional + 32)?,
            file_alignment: u32le(b, optional + 36)?,
            size_of_image: u32le(b, optional + 56)?,
            size_of_headers: u32le(b, optional + 60)?,
            dll_characteristics: u16le(b, optional + 70)?,
            header,
            optional,
            section_table,
            directories,
            sections,
        })
    }

    /// An address and size, if the directory is present.
    pub fn directory(&self, index: usize) -> Option<(u32, u32)> {
        self.directories.get(index).copied().filter(|d| d.0 != 0 && d.1 != 0)
    }

    pub fn section(&self, rva: u32) -> Option<&Section> {
        self.sections.iter().find(|s| (s.rva..s.rva.saturating_add(s.virtual_size.max(s.raw_size))).contains(&rva))
    }

    /// Where `rva` is in the file.
    pub fn offset(&self, rva: u32) -> Option<usize> {
        if rva < self.size_of_headers {
            return Some(rva as usize);
        }
        let s = self.section(rva)?;
        let into = rva - s.rva;
        (into < s.raw_size).then(|| s.raw_offset as usize + into as usize)
    }

    fn word(&self, b: &[u8], rva: u32) -> Option<u32> {
        u32le(b, self.offset(rva)?)
    }

    /// A pointer as the image holds it.
    fn pointer(&self, b: &[u8], rva: u32) -> Option<u64> {
        let at = self.offset(rva)?;
        if self.wide {
            u64le(b, at)
        } else {
            Some(u32le(b, at)? as u64)
        }
    }

    pub fn is_code(&self, rva: u32) -> bool {
        self.section(rva).is_some_and(|s| self.holds_code(s))
    }

    /// Whether a section holds code. The one a program starts in does even if it
    /// does not say so: Windows has run such programs, and some tools that
    /// unpack a program leave it like that.
    fn holds_code(&self, s: &Section) -> bool {
        s.characteristics & SECTION_EXECUTE != 0 || self.section(self.entry).is_some_and(|e| e.rva == s.rva)
    }

    /// Exported functions, with their names where they have one.
    pub fn exports(&self, b: &[u8]) -> Vec<(u32, Option<String>)> {
        let parse = || {
            let (at, size) = self.directory(directory::EXPORT)?;
            let functions = self.word(b, at + 20)?.min(0x10000);
            let names = self.word(b, at + 24)?.min(0x10000);
            let (table, name_table, ordinals) = (self.word(b, at + 28)?, self.word(b, at + 32)?, self.word(b, at + 36)?);
            let mut out: Vec<(u32, Option<String>)> =
                (0..functions).map(|i| Some((self.word(b, table + 4 * i)?, None))).collect::<Option<_>>()?;
            for i in 0..names {
                let ordinal = u16le(b, self.offset(ordinals + 2 * i)?)? as usize;
                let name = b.get(self.offset(self.word(b, name_table + 4 * i)?)?..)?;
                let name = name.split(|&c| c == 0).next()?;
                if let Some(e) = out.get_mut(ordinal) {
                    e.1 = Some(String::from_utf8_lossy(name).into_owned());
                }
            }
            // An address inside the directory names another DLL's export.
            out.retain(|e| e.0 != 0 && !(at..at + size).contains(&e.0));
            Some(out)
        };
        parse().unwrap_or_default()
    }

    /// What a DLL offers: the ordinal, the name if it has one, and where it is.
    /// Without those that only name another DLL's.
    pub fn export_table(&self, b: &[u8]) -> Vec<(u32, Option<String>, u32)> {
        let parse = || {
            let (at, size) = self.directory(directory::EXPORT)?;
            let first = self.word(b, at + 16)?;
            let functions = self.word(b, at + 20)?.min(0x10000);
            let names = self.word(b, at + 24)?.min(0x10000);
            let (table, name_table, ordinals) = (self.word(b, at + 28)?, self.word(b, at + 32)?, self.word(b, at + 36)?);
            let mut out: Vec<(u32, Option<String>, u32)> = (0..functions)
                .map(|i| Some((first.wrapping_add(i), None, self.word(b, table + 4 * i)?)))
                .collect::<Option<_>>()?;
            for i in 0..names {
                let index = u16le(b, self.offset(ordinals + 2 * i)?)? as usize;
                let name = b.get(self.offset(self.word(b, name_table + 4 * i)?)?..)?;
                let name = name.split(|&c| c == 0).next()?;
                if let Some(e) = out.get_mut(index) {
                    e.1 = Some(String::from_utf8_lossy(name).into_owned());
                }
            }
            out.retain(|e| e.2 != 0 && !(at..at + size).contains(&e.2));
            Some(out)
        };
        parse().unwrap_or_default()
    }

    /// Where each function with unwind information begins (PE32+). A function
    /// in several pieces has an entry for each. Those of all but the first are
    /// chained to it, and no function begins there.
    pub fn unwind_entries(&self, b: &[u8]) -> Vec<u32> {
        const CHAINED: u8 = 4;
        let Some((at, size)) = self.directory(directory::EXCEPTION).filter(|_| self.machine == MACHINE_AMD64) else {
            return vec![];
        };
        let chained = |entry: u32| {
            let info = self.word(b, entry + 8).and_then(|i| b.get(self.offset(i)?));
            info.is_some_and(|flags| flags >> 3 & CHAINED != 0)
        };
        (0..size / 12)
            .map(|i| at + 12 * i)
            .filter(|&e| !chained(e))
            .filter_map(|e| self.word(b, e))
            .filter(|&r| r != 0)
            .collect()
    }

    /// The functions that Control Flow Guard lets computed calls go to (PE32+).
    /// Short ones that call nothing have no unwind information.
    pub fn guarded_functions(&self, b: &[u8]) -> Vec<u32> {
        let parse = || {
            let (at, _) = self.directory(directory::LOAD_CONFIG).filter(|_| self.machine == MACHINE_AMD64)?;
            // Older linkers write a shorter structure.
            if self.word(b, at)? < 148 {
                return None;
            }
            let table = u32::try_from(self.pointer(b, at + 128)?.checked_sub(self.image_base)?).ok()?;
            let count = self.pointer(b, at + 136)?.min(self.size_of_image as u64 / 4) as u32;
            // Each address has so many bytes of flags after it.
            let step = 4 + (self.word(b, at + 144)? >> 28);
            Some((0..count).map_while(|i| self.word(b, table + step * i)).collect())
        };
        parse().unwrap_or_default()
    }

    /// Relative addresses of the absolute pointers the loader would adjust.
    pub fn relocations(&self, b: &[u8]) -> Vec<u32> {
        let mut out = Vec::new();
        let Some((at, size)) = self.directory(directory::RELOCATION) else { return out };
        let mut block = at;
        while block + 8 <= at + size {
            let (Some(page), Some(length)) = (self.word(b, block), self.word(b, block + 4)) else { break };
            if length < 8 {
                break;
            }
            for i in 0..(length - 8) / 2 {
                let Some(e) = self.offset(block + 8 + 2 * i).and_then(|o| u16le(b, o)) else { break };
                // HIGHLOW and DIR64.
                if matches!(e >> 12, 3 | 10) {
                    out.push(page + (e & 0xfff) as u32);
                }
            }
            block += length;
        }
        out
    }

    /// File offset of the zero-terminated array of TLS callbacks, and the
    /// callbacks' addresses.
    pub fn tls_callbacks(&self, b: &[u8]) -> Option<(usize, Vec<u64>)> {
        let (at, _) = self.directory(directory::TLS)?;
        let array = self.pointer(b, at + if self.wide { 24 } else { 12 })?;
        let array = u32::try_from(array.checked_sub(self.image_base)?).ok()?;
        let step = if self.wide { 8 } else { 4 };
        let callbacks = (0..64)
            .map_while(|i| self.pointer(b, array + step * i).filter(|&p| p != 0))
            .collect::<Vec<_>>();
        Some((self.offset(array)?, callbacks))
    }

    /// What the program takes from DLLs, by the slot that the loader fills in.
    /// Including those that the program would only load when it needs them.
    pub fn imports(&self, b: &[u8]) -> Vec<Import> {
        let mut out = Vec::new();
        let text = |rva: u32| {
            let name = b.get(self.offset(rva)?..)?.split(|&c| c == 0).next()?;
            Some(String::from_utf8_lossy(name).into_owned())
        };
        let step = if self.wide { 8 } else { 4 };
        // Each directory's entry size, and where it has the names of the
        // functions, the name of the library and the slots.
        let mut libraries = Vec::new();
        for (which, size, fields) in [(directory::IMPORT, 20, [0, 12, 16]), (directory::DELAY_IMPORT, 32, [16, 4, 12])] {
            let Some((at, _)) = self.directory(which) else { continue };
            for n in 0..1024 {
                let word = |i: u32| self.word(b, at + size * n + i);
                let [Some(names), Some(dll), Some(table)] = fields.map(word) else { break };
                // Delayed entries of very old linkers hold addresses, which
                // the first field's lowest bit tells apart.
                if table == 0 || which == directory::DELAY_IMPORT && word(0).is_none_or(|a| a & 1 == 0) {
                    break;
                }
                libraries.push((names, dll, table));
            }
        }
        for (names, dll, table) in libraries {
            let Some(dll) = text(dll) else { continue };
            let names = if names == 0 { table } else { names };
            for i in 0..65536 {
                let Some(entry) = self.pointer(b, names + step * i).filter(|&e| e != 0) else { break };
                let by_ordinal = entry >> (8 * step - 1) != 0;
                let name = if by_ordinal { None } else { text((entry as u32).wrapping_add(2)) };
                let slot = self.image_base + (table + step * i) as u64;
                out.push(Import { slot, dll: dll.clone(), name, ordinal: entry as u16 });
            }
        }
        out
    }

    /// The file as if it had been linked for the address `base`. `None` without
    /// a relocation table, which says what to change.
    pub fn rebased(&self, b: &[u8], base: u64) -> Option<Vec<u8>> {
        // Without the table it can still be moved if it holds no address at
        // all, which the header tells apart from the table having been removed.
        const STRIPPED: u16 = 1;
        if self.directory(directory::RELOCATION).is_none() && self.characteristics & STRIPPED != 0 {
            return None;
        }
        let mut out = b.to_vec();
        let by = base.wrapping_sub(self.image_base);
        for rva in self.relocations(b) {
            let at = self.offset(rva)?;
            if self.wide {
                let v = u64le(b, at)?.wrapping_add(by);
                out[at..at + 8].copy_from_slice(&v.to_le_bytes());
            } else {
                let v = u32le(b, at)?.wrapping_add(by as u32);
                out[at..at + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        let (at, size) = if self.wide { (24, 8) } else { (28, 4) };
        out[self.optional + at..self.optional + at + size].copy_from_slice(&base.to_le_bytes()[..size]);
        Some(out)
    }

    /// Everything the headers and tables say is the start of a function.
    fn functions(&self, b: &[u8], mode: u8) -> Vec<Symbol> {
        let symbol = |rva: u32, name: String| Symbol { at: CodeAddr::new(self.image_base + rva as u64, mode), name };
        let mut out: Vec<Symbol> = Vec::new();
        for (rva, name) in self.exports(b) {
            if self.is_code(rva) {
                out.push(symbol(rva, name.unwrap_or_else(|| format!("export_{rva:x}"))));
            }
        }
        let mut rest: Vec<u32> = self.unwind_entries(b);
        rest.extend(self.guarded_functions(b));
        // Pointers into code that the image holds are callbacks, virtual
        // functions and jump tables.
        for at in self.relocations(b) {
            if let Some(target) = self.pointer(b, at).and_then(|p| p.checked_sub(self.image_base)) {
                rest.extend(u32::try_from(target).ok());
            }
        }
        if let Some((_, callbacks)) = self.tls_callbacks(b) {
            rest.extend(callbacks.iter().filter_map(|p| u32::try_from(p.checked_sub(self.image_base)?).ok()));
        }
        rest.sort_unstable();
        rest.dedup();
        out.extend(rest.into_iter().filter(|&r| self.is_code(r)).map(|r| symbol(r, format!("sub_{r:x}"))));
        out
    }

    fn image(&self, b: &[u8]) -> Result<Image, String> {
        let (isa, mode) = match self.machine {
            MACHINE_I386 => (Isa::X86, MODE_32),
            MACHINE_AMD64 => (Isa::X86_64, MODE_64),
            m => return Err(format!("PE files for machine {m:#x} cannot be loaded, only x86 ones")),
        };
        let mut segments = self
            .sections
            .iter()
            .filter(|s| s.virtual_size.max(s.raw_size) != 0)
            .map(|s| {
                let size = if s.virtual_size == 0 { s.raw_size } else { s.virtual_size } as usize;
                let held = size.min(s.raw_size as usize);
                let from = s.raw_offset as usize;
                let mut bytes = b.get(from..from + held).ok_or("a section extends past the file")?.to_vec();
                bytes.resize(size, 0);
                Ok(Segment {
                    name: String::from_utf8_lossy(&s.name).trim_end_matches('\0').into(),
                    addr: self.image_base + s.rva as u64,
                    bytes,
                    executable: self.holds_code(s),
                    // Code that does not say so was left that way by a tool, and
                    // that it says it is written means as little.
                    read_only: s.characteristics & SECTION_WRITE == 0
                        || (self.holds_code(s) && s.characteristics & SECTION_EXECUTE == 0),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        // Code computes addresses from the image base, where the headers are.
        let headers = b.len().min(self.size_of_headers as usize);
        segments.insert(
            0,
            Segment {
                name: "headers".into(),
                addr: self.image_base,
                bytes: b[..headers].to_vec(),
                executable: false,
                read_only: true,
            },
        );
        // The loader replaces what the file has in the import table.
        let step = if self.wide { 8 } else { 4 };
        let mut volatile: Vec<_> = self.imports(b).iter().map(|i| i.slot..i.slot + step).collect();
        volatile.sort_by_key(|r| r.start);
        volatile.dedup();
        Ok(Image {
            format: "PE",
            isa,
            platform: PlatformId::Generic,
            title: String::new(),
            segments,
            volatile,
            banking: None,
            entry: CodeAddr::new(self.image_base + self.entry as u64, mode),
            functions: self.functions(b, mode),
        })
    }
}

/// The PE loader.
pub struct PeFile;

impl BinaryFormat for PeFile {
    fn detect(&self, b: &[u8]) -> Option<Detection> {
        let pe = Pe::parse(b)?;
        let isa = match pe.machine {
            MACHINE_I386 => Isa::X86,
            MACHINE_AMD64 => Isa::X86_64,
            _ => return None,
        };
        let bits = if pe.wide { "PE32+" } else { "PE32" };
        Some(Detection { format: "PE", isa, confidence: 100, evidence: vec![format!("MZ and PE signatures, {bits}")] })
    }

    fn load(&self, b: &[u8]) -> Result<Image, String> {
        Pe::parse(b).ok_or("truncated or corrupt PE file")?.image(b)
    }
}
