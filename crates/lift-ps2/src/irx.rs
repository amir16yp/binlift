//! Modules of the second processor (IOP): relocatable programs that call each
//! other through tables of imports and exports. [`link`] places them in the
//! IOP's memory the same way each time, so that code lifted from the result
//! is the code that runs.

use lift_core::{CodeAddr, Image, Isa, PlatformId, Segment};
use lift_ps1::disc::Disc;
use std::collections::HashMap;
use std::io::{Read, Seek};

/// The IOP has 2 MB of memory.
const RAM: u32 = 2 << 20;
/// Where the first module goes. Below are the exception vectors.
const FIRST: u32 = 0x1_0000;
/// Calls of functions that no module provides jump here, one word for each,
/// where there is no code: the machine provides them.
pub const NATIVE: u32 = 0x400;
/// Libraries that are the machine's to provide: those that only the boot ROM
/// of the console has, and those that load modules, which is done here.
const PROVIDED: &[&str] = &["loadcore", "modload", "intrman", "dmacman", "heaplib", "vblank", "secrman", "excepman"];

const IMPORTS: u32 = 0x41e0_0000;
const EXPORTS: u32 = 0x41c0_0000;

#[derive(Clone, Debug)]
pub struct Module {
    pub name: String,
    pub base: u32,
    pub entry: u32,
    pub gp: u32,
    pub text: u32,
    /// Text, data and zeroed data.
    pub size: u32,
}

pub struct Linked {
    /// The IOP's memory from address 0 to the end of the last module.
    pub ram: Vec<u8>,
    pub modules: Vec<Module>,
    /// The functions the machine provides: library and number, the one at
    /// index `n` behind `NATIVE + 4 * n`.
    pub natives: Vec<(String, u32)>,
    /// Addresses of code that relocated data holds.
    pub pointers: Vec<u32>,
    /// Where each function of each library is.
    pub exports: HashMap<(String, u32), u32>,
}

fn half(b: &[u8], at: usize) -> Result<u32, String> {
    let bytes = b.get(at..at + 2).ok_or("the module is cut short")?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]) as u32)
}

fn word(b: &[u8], at: usize) -> Result<u32, String> {
    let bytes = b.get(at..at + 4).ok_or("the module is cut short")?;
    Ok(u32::from_le_bytes(bytes.try_into().expect("four bytes")))
}

fn set(ram: &mut [u8], at: u32, v: u32) {
    ram[at as usize..at as usize + 4].copy_from_slice(&v.to_le_bytes());
}

/// The modules in an `IOPRP` image, which replaces those of the boot ROM.
pub fn rom_modules(image: &[u8]) -> Vec<(String, &[u8])> {
    let Some(directory) = image.windows(6).position(|w| w == b"RESET\0") else { return vec![] };
    let mut out = vec![];
    let (mut at, mut from) = (directory, 0);
    while let Some(entry) = image.get(at..at + 16).filter(|e| e[0] != 0) {
        let name: String = entry[..10].iter().take_while(|&&c| c != 0).map(|&c| c as char).collect();
        let size = u32::from_le_bytes(entry[12..].try_into().expect("four bytes")) as usize;
        if let Some(contents) = image.get(from..from + size).filter(|c| c.starts_with(b"\x7fELF")) {
            out.push((name, contents));
        }
        from += size.next_multiple_of(16);
        at += 16;
    }
    out
}

/// The modules of the boot ROM that are started, in order.
const BOOT: [&str; 14] = [
    "SYSMEM",
    "SYSCLIB",
    "STDIO",
    "TIMEMANI",
    "THREADMAN",
    "IOMAN",
    "ROMDRV",
    "SIFMAN",
    "SIFCMD",
    "CDVDMAN",
    "CDVDFSV",
    "LOADFILE",
    "FILEIO",
    "EESYNC",
];

/// What a disc brings for the second processor.
pub struct Collected {
    /// In the order they are linked.
    pub modules: Vec<(String, Vec<u8>)>,
    /// Names of those started at boot, in order.
    pub boot: Vec<String>,
}

impl Collected {
    pub fn link(&self) -> Result<Linked, String> {
        let modules: Vec<_> = self.modules.iter().map(|(n, b)| (n.clone(), &b[..])).collect();
        link(&modules)
    }
}

/// The modules on a disc: the replacement of the boot ROM, if it has one, and
/// every module file. `None` when there is no replacement, without which the
/// processor cannot be started.
pub fn collect<R: Read + Seek>(disc: &mut Disc<R>) -> Option<Collected> {
    let mut paths = vec![];
    let mut directories = vec![String::new()];
    let mut seen = 0;
    while let Some(directory) = directories.pop() {
        for (name, size, is_directory) in disc.list(&directory).unwrap_or_default() {
            let path = format!("{directory}\\{name}");
            if is_directory {
                // A damaged disc may name a directory inside itself.
                seen += 1;
                if seen < 1000 && path.matches('\\').count() < 8 {
                    directories.push(path);
                }
            } else if size < 4 << 20 {
                let upper = name.to_ascii_uppercase();
                let upper = upper.split(';').next().unwrap_or("").to_string();
                let replacement = upper.starts_with("IOPRP") && upper.ends_with(".IMG");
                if replacement || upper.ends_with(".IRX") {
                    paths.push((!replacement, upper, path));
                }
            }
        }
    }
    paths.sort();
    let (mut modules, mut names) = (vec![], vec![]);
    let mut replaced = false;
    for (is_module, name, path) in paths {
        let Some(bytes) = disc.find(&path).and_then(|(lba, size)| disc.contents(lba, size)) else { continue };
        if !is_module {
            // One replacement is used.
            if !replaced {
                for (name, contents) in rom_modules(&bytes) {
                    names.push(name.clone());
                    modules.push((name, contents.to_vec()));
                }
                replaced = !modules.is_empty();
            }
        } else if bytes.starts_with(b"\x7fELF") && bytes.get(16..18) == Some(&[0x80, 0xff]) {
            modules.push((name.trim_end_matches(".IRX").to_string(), bytes));
        }
    }
    if !replaced {
        return None;
    }
    // The memory manager gives out what is above itself, so it goes last.
    if let Some(n) = modules.iter().position(|m| m.0 == "SYSMEM") {
        let sysmem = modules.remove(n);
        modules.push(sysmem);
    }
    let mut boot: Vec<String> = BOOT.iter().filter(|b| names.iter().any(|n| n == *b)).map(|b| b.to_string()).collect();
    // Others of the replacement are started before the last, which tells the
    // program that the processor is up.
    let others: Vec<String> =
        names.into_iter().filter(|n| !boot.contains(n) && !PROVIDED.contains(&&*n.to_ascii_lowercase())).collect();
    let at = boot.len().saturating_sub(1);
    boot.splice(at..at, others);
    Some(Collected { modules, boot })
}

/// Put one module at `base` of `ram` and move its addresses there.
fn load(ram: &mut Vec<u8>, name: &str, b: &[u8], base: u32, pointers: &mut Vec<u32>) -> Result<Module, String> {
    let fail = |what: &str| format!("{name}: {what}");
    if !b.starts_with(b"\x7fELF") || half(b, 16)? != 0xff80 {
        return Err(fail("not a module of the IOP"));
    }
    let (programs, sections) = (word(b, 28)? as usize, word(b, 32)? as usize);
    let (program_count, section_count) = (half(b, 44)? as usize, half(b, 48)? as usize);
    let load = (0..program_count).map(|n| programs + 32 * n).find(|&p| word(b, p) == Ok(1));
    let load = load.ok_or_else(|| fail("nothing to load"))?;
    let (offset, file, size) = (word(b, load + 4)? as usize, word(b, load + 16)? as usize, word(b, load + 20)?);
    if base.checked_add(size).is_none_or(|end| end > RAM) {
        return Err(fail("the modules do not fit in the IOP's memory"));
    }
    let contents = b.get(offset..offset + file).ok_or_else(|| fail("cut short"))?;
    ram.resize((base + size) as usize, 0);
    ram[base as usize..base as usize + file].copy_from_slice(contents);

    let section = |n: usize| sections + 40 * n;
    let info = (0..section_count).map(section).find(|&s| word(b, s + 4) == Ok(0x7000_0080));
    let info = word(b, info.ok_or_else(|| fail("no description"))? + 16)? as usize;
    let (entry, gp, text) = (word(b, info + 4)?, word(b, info + 8)?, word(b, info + 12)?);

    let mut high: Vec<u32> = vec![];
    for s in (0..section_count).map(section) {
        // Relocations without addends.
        if word(b, s + 4)? != 9 {
            continue;
        }
        let (from, length) = (word(b, s + 16)? as usize, word(b, s + 20)? as usize);
        for r in (from..from + length).step_by(8) {
            let (place, kind) = (word(b, r)?, word(b, r + 4)? & 0xff);
            if place.checked_add(4).is_none_or(|end| end > size) {
                return Err(fail("a relocation outside the module"));
            }
            let at = base + place;
            let old = word(ram, at as usize)?;
            match kind {
                // A pointer.
                2 => {
                    set(ram, at, old.wrapping_add(base));
                    if old < text && old % 4 == 0 {
                        pointers.push(old + base);
                    }
                }
                // A jump.
                4 => set(ram, at, old & 0xfc00_0000 | ((old << 2 & 0x0fff_ffff).wrapping_add(base) >> 2 & 0x03ff_ffff)),
                // The upper half, known only with the lower one that follows.
                5 => high.push(at),
                6 => {
                    let low = old as i16 as u32;
                    for h in high.drain(..) {
                        let upper = word(ram, h as usize)?;
                        let value = (upper << 16).wrapping_add(low).wrapping_add(base);
                        set(ram, h, upper & 0xffff_0000 | value.wrapping_add(0x8000) >> 16);
                    }
                    set(ram, at, old & 0xffff_0000 | old.wrapping_add(base) & 0xffff);
                }
                _ => return Err(fail(&format!("relocation of type {kind}"))),
            }
        }
    }
    Ok(Module { name: name.to_string(), base, entry: base + entry, gp: base + gp, text, size })
}

/// The tables of one kind in a module: where each is, and its library.
fn tables(ram: &[u8], m: &Module, magic: u32) -> Vec<(u32, String)> {
    let found =
        (m.base..m.base + m.size.saturating_sub(20)).step_by(4).filter(|&at| word(ram, at as usize) == Ok(magic));
    found
        .map(|at| {
            let name = ram[at as usize + 12..at as usize + 20].iter();
            (at, name.take_while(|&&c| c != 0 && c != b' ').map(|&c| c as char).collect())
        })
        .collect()
}

/// Load the modules one after the other and connect their imports, in the
/// order given: the first to export a library provides it.
pub fn link(modules: &[(String, &[u8])]) -> Result<Linked, String> {
    let mut ram = vec![0; FIRST as usize];
    let (mut loaded, mut pointers) = (vec![], vec![]);
    let mut base = FIRST;
    for (name, bytes) in modules {
        let m = load(&mut ram, name, bytes, base, &mut pointers)?;
        base = (m.base + m.size).next_multiple_of(0x100);
        loaded.push(m);
    }

    let mut exports: HashMap<(String, u32), u32> = HashMap::new();
    for m in &loaded {
        for (at, library) in tables(&ram, m, EXPORTS) {
            if PROVIDED.contains(&library.as_str()) {
                continue;
            }
            for n in 0.. {
                let function = word(&ram, (at + 20 + 4 * n) as usize)?;
                if function == 0 {
                    break;
                }
                exports.entry((library.clone(), n)).or_insert(function);
            }
        }
    }

    let mut natives: Vec<(String, u32)> = vec![];
    let mut stubs = vec![];
    for m in &loaded {
        for (at, library) in tables(&ram, m, IMPORTS) {
            // Pairs of `jr ra` and `li zero, number`.
            let mut stub = at + 20;
            while word(&ram, stub as usize)? == 0x03e0_0008 && word(&ram, stub as usize + 4)? >> 16 == 0x2400 {
                stubs.push((stub, library.clone(), word(&ram, stub as usize + 4)? & 0xffff));
                stub += 8;
            }
        }
    }
    for (stub, library, number) in stubs {
        let target = exports.get(&(library.clone(), number)).copied().unwrap_or_else(|| {
            let wanted = (library, number);
            let n = natives.iter().position(|n| *n == wanted).unwrap_or_else(|| {
                natives.push(wanted);
                natives.len() - 1
            });
            NATIVE + 4 * n as u32
        });
        // `j target`, with the old second word doing nothing in its slot.
        set(&mut ram, stub, 0x0800_0000 | target >> 2 & 0x03ff_ffff);
    }
    Ok(Linked { ram, modules: loaded, natives, pointers, exports })
}

impl Linked {
    /// The linked modules as a program to lift.
    pub fn image(&self) -> Image {
        let segment = |name: String, from: u32, to: u32, executable| Segment {
            name,
            addr: from as u64,
            bytes: self.ram[from as usize..to as usize].to_vec(),
            executable,
            read_only: false,
        };
        let segments = self.modules.iter().flat_map(|m| {
            [
                segment(m.name.clone(), m.base, m.base + m.text, true),
                segment(format!("{}.data", m.name), m.base + m.text, m.base + m.size, false),
            ]
        });
        let entry = self.modules.first().map_or(FIRST, |m| m.entry);
        Image {
            format: "PlayStation 2 IOP modules",
            isa: Isa::Mips,
            platform: PlatformId::PlayStation,
            title: "iop".into(),
            segments: segments.filter(|s| !s.bytes.is_empty()).collect(),
            volatile: vec![],
            banking: None,
            entry: CodeAddr::new(entry as u64, 0),
            functions: vec![],
        }
    }

    /// Where code is known to start: entries, exports and pointers.
    pub fn entries(&self) -> Vec<CodeAddr> {
        self.modules
            .iter()
            .map(|m| m.entry)
            .chain(self.pointers.iter().copied())
            .map(|a| CodeAddr::new(a as u64, 0))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A module with code that takes the address of its own data, and calls a
    /// function of the library `name`, which it exports if `export`.
    fn module(export: bool) -> Vec<u8> {
        let mut code: Vec<u32> = vec![
            0x3c02_0000, // lui v0, %hi(data)
            0x2442_0048, // addiu v0, v0, %lo(data)
            0x0c00_0000, // jal 0
            0,
        ];
        if export {
            code.extend([EXPORTS, 0, 0x101, u32::from_le_bytes(*b"name"), 0, 0, 0]);
        } else {
            code.extend([IMPORTS, 0, 0x101, u32::from_le_bytes(*b"name"), 0, 0x03e0_0008, 0x2400_0000]);
            code.extend([0, 0]);
        }
        code.resize(18, 0);
        let text = 4 * code.len() as u32;
        let relocations: [[u32; 2]; 4] = [[0, 5], [4, 6], [8, 4], [36, 2]];
        let count = if export { 4 } else { 3 };

        let (programs, info, contents) = (52u32, 84u32, 112u32);
        let relocation = contents + text;
        let sections = relocation + 8 * count;
        let mut b = b"\x7fELF\x01\x01\x01".to_vec();
        b.resize(52, 0);
        b[16..18].copy_from_slice(&0xff80u16.to_le_bytes());
        b[28..32].copy_from_slice(&programs.to_le_bytes());
        b[32..36].copy_from_slice(&sections.to_le_bytes());
        b[44..46].copy_from_slice(&1u16.to_le_bytes());
        b[48..50].copy_from_slice(&2u16.to_le_bytes());
        let put = |b: &mut Vec<u8>, all: &[u32]| b.extend(all.iter().flat_map(|w| w.to_le_bytes()));
        put(&mut b, &[1, contents, 0, 0, text, text + 16, 7, 16]);
        put(&mut b, &[0xffff_ffff, 0, 0, text, 0, 16, 0]);
        put(&mut b, &code);
        put(&mut b, &relocations.concat()[..2 * count as usize]);
        put(&mut b, &[0, 0x7000_0080, 0, 0, info, 28, 0, 0, 0, 0]);
        put(&mut b, &[0, 9, 0, 0, relocation, 8 * count, 0, 0, 0, 8]);
        b
    }

    #[test]
    fn modules_are_moved_and_connected() {
        let (a, b) = (module(false), module(true));
        let linked = link(&[("a".into(), &a[..]), ("b".into(), &b[..])]).unwrap();
        let [first, second] = [&linked.modules[0], &linked.modules[1]];
        assert_eq!((first.base, second.base), (FIRST, FIRST + 0x100));
        let at = |a: u32| word(&linked.ram, a as usize).unwrap();
        // The address of the data.
        assert_eq!(at(first.base), 0x3c02_0001);
        assert_eq!(at(first.base + 4), 0x2442_0048);
        assert_eq!(at(first.base + 8), 0x0c00_0000 | first.base >> 2);
        // The import jumps to the export, which holds the other's address.
        assert_eq!(at(first.base + 36), 0x0800_0000 | second.base >> 2);
        assert_eq!(at(second.base + 36), second.base);
        assert!(linked.natives.is_empty());
        assert_eq!(linked.pointers, [second.base]);

        let alone = link(&[("a".into(), &a[..])]).unwrap();
        assert_eq!(alone.natives, [("name".to_string(), 0)]);
    }
}
