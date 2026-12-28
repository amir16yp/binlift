//! Packed Windows programs: those that hold their code compressed and unpack it
//! when they start.
//!
//! No packer is known by name. The program's own unpacker is interpreted until
//! it goes to code that it has written. That may be a further unpacker, so this
//! is repeated until the program does something that unpackers do not, such as
//! calling most Windows functions. The last code reached is the real program's.
//! What memory holds then, and the imports the unpacker has looked up, make up
//! an ordinary program that can be lifted.

use anyhow::{bail, ensure, Context, Result};
use lift_core::eval::{Evaluator, Host, Next};
use lift_core::{Architecture, CodeAddr, CodeSource, Lifted, RegId, Ty};
use crate::progress;
use lift_formats::pe::{directory, Pe, MACHINE_AMD64, MACHINE_I386, SECTION_EXECUTE, SECTION_WRITE};
use lift_x86::{helpers, State, LONG_MODE, PROTECTED_MODE, X86};
use std::rc::Rc;

const STACK: u64 = 0x7ff0_0000;
const STACK_SIZE: usize = 0x10_0000;
/// Memory that the unpacker allocates.
const HEAP: u64 = 0x6000_0000;
const HEAP_LIMIT: u64 = 0x1000_0000;
/// The addresses given out for libraries and functions. Nothing is there.
const MODULES: u64 = 0x7000_0000;
const FUNCTIONS: u64 = 0x7100_0000;
const FUNCTIONS_END: u64 = 0x7200_0000;
/// Where the program would return to.
const EXIT: u64 = 0x7300_0000;
/// Far more than unpacking takes.
const MAX_STEPS: u64 = 4_000_000_000;
/// The same for what was unpacked. It may be the real program, which can be at
/// work for long before it calls anything.
const MAX_MORE_STEPS: u64 = 200_000_000;
const MAX_LAYERS: usize = 16;
const MAX_IMAGE: u32 = 0x1000_0000;

/// A function that was looked up: the library, and the name or ordinal.
#[derive(Clone, Debug, PartialEq)]
struct Function {
    dll: String,
    name: Result<String, u16>,
}

struct Machine {
    cpu: &'static X86,
    /// The size of an address.
    pointer: Ty,
    state: State,
    base: u64,
    image: Vec<u8>,
    /// Which bytes of the image the program has written.
    written: Vec<bool>,
    stack: Vec<u8>,
    heap: Vec<u8>,
    modules: Vec<String>,
    functions: Vec<Function>,
    /// Where in the image the address of a function was put.
    slots: Vec<u64>,
    /// The first access to memory that is not there.
    fault: Option<u64>,
    unknown: Option<&'static str>,
}

impl Machine {
    fn memory(&self, addr: u64, size: usize) -> Option<&[u8]> {
        [(self.base, &self.image), (STACK, &self.stack), (HEAP, &self.heap)].into_iter().find_map(|(at, bytes)| {
            let from = addr.checked_sub(at)? as usize;
            bytes.get(from..from.checked_add(size)?)
        })
    }

    fn memory_mut(&mut self, addr: u64, size: usize) -> Option<&mut [u8]> {
        [(self.base, &mut self.image), (STACK, &mut self.stack), (HEAP, &mut self.heap)].into_iter().find_map(|(at, bytes)| {
            let from = addr.checked_sub(at)? as usize;
            bytes.get_mut(from..from.checked_add(size)?)
        })
    }

    fn address(&mut self, addr: u64) -> u64 {
        self.load(addr, self.pointer)
    }

    fn text(&self, addr: u64) -> Result<String> {
        let bytes: Vec<u8> =
            (addr..addr + 512).map_while(|a| self.memory(a, 1).map(|b| b[0]).filter(|&b| b != 0)).collect();
        ensure!(!bytes.is_empty(), "the unpacker names nothing at {addr:#x}");
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn module(&mut self, name: String) -> u64 {
        let n = self.modules.iter().position(|m| m.eq_ignore_ascii_case(&name)).unwrap_or_else(|| {
            self.modules.push(name);
            self.modules.len() - 1
        });
        MODULES + 0x1_0000 * n as u64
    }

    fn function(&mut self, f: Function) -> u64 {
        let n = self.functions.iter().position(|g| *g == f).unwrap_or_else(|| {
            self.functions.push(f);
            self.functions.len() - 1
        });
        FUNCTIONS + 16 * n as u64
    }

    fn function_at(&self, addr: u64) -> Option<&Function> {
        let n = (FUNCTIONS..FUNCTIONS_END).contains(&addr).then(|| addr - FUNCTIONS)?;
        self.functions.get(n as usize / 16).filter(|_| n % 16 == 0)
    }

    /// Do what the Windows function at `addr` does, and return from it.
    fn call(&mut self, addr: u64) -> Result<u64> {
        let f = self.function_at(addr).cloned().with_context(|| format!("the unpacker goes to {addr:#x}, where nothing is"))?;
        let sp = self.state.gpr[4];
        let ret = self.address(sp);
        let gpr = self.state.gpr;
        let wide = self.pointer == Ty::I64;
        let arg = if wide { [gpr[1], gpr[2], gpr[8], gpr[9]] } else { std::array::from_fn(|i| self.address(sp + 4 + 4 * i as u64)) };
        let name = f.name.clone().unwrap_or_else(|n| format!("#{n}"));
        let (result, args) = match name.as_str() {
            "LoadLibraryA" => {
                let name = self.text(arg[0])?;
                (self.module(name), 1)
            }
            "GetModuleHandleA" if arg[0] == 0 => (self.base, 1),
            "GetModuleHandleA" => {
                let name = self.text(arg[0])?;
                (self.module(name), 1)
            }
            "GetProcAddress" => {
                let n = arg[0].wrapping_sub(MODULES) / 0x1_0000;
                let dll = self.modules.get(n as usize).context("the unpacker looks for a function in no library")?.clone();
                let name = if arg[1] < 0x1_0000 { Err(arg[1] as u16) } else { Ok(self.text(arg[1])?) };
                (self.function(Function { dll, name }), 2)
            }
            "VirtualProtect" => {
                self.store(arg[3], Ty::I32, 0x40);
                (1, 4)
            }
            "VirtualAlloc" => {
                ensure!(arg[0] == 0, "the unpacker allocates memory at {:#x}", arg[0]);
                let at = self.heap.len();
                let end = at + (arg[1] as usize).next_multiple_of(0x1_0000);
                ensure!(end as u64 <= HEAP_LIMIT, "the unpacker allocates too much memory");
                self.heap.resize(end, 0);
                (HEAP + at as u64, 4)
            }
            "VirtualFree" => (1, 3),
            _ => bail!("its first code calls {name} of {}", f.dll),
        };
        self.state.gpr[0] = result;
        // 32-bit functions take their arguments off the stack.
        self.state.gpr[4] = if wide { sp + 8 } else { sp + 4 + 4 * args };
        Ok(ret)
    }

    /// Run from `entry` until the program goes to what it has written.
    fn run(&mut self, entry: u64, steps: u64) -> Result<u64> {
        let mut evaluator = Evaluator::default();
        // What is written ends the run when it is reached, so what was lifted
        // from the image stays true.
        let mut lifted: Vec<Option<Rc<Lifted>>> = vec![None; self.image.len()];
        let mut at = entry;
        for _ in 0..steps {
            let offset = at.checked_sub(self.base).map(|o| o as usize).filter(|&o| o < self.image.len());
            if offset.is_some_and(|o| self.written[o]) {
                return Ok(at);
            }
            if self.function_at(at).is_some() {
                at = self.call(at)?;
                continue;
            }
            ensure!(at != EXIT, "it ends without going to other code");
            let known = offset.and_then(|o| lifted[o].clone());
            let insn = match known {
                Some(i) => i,
                None => {
                    let code = CodeAddr::new(at, self.cpu.mode);
                    let i = self.cpu.lift(&*self, code).with_context(|| format!("it goes to {at:#x}, where nothing is"))?;
                    let i = Rc::new(i);
                    if let Some(o) = offset {
                        lifted[o] = Some(i.clone());
                    }
                    i
                }
            };
            self.state.rip = at;
            match evaluator.step(&insn, self) {
                Next::Goto { addr, .. } => at = addr & self.pointer.mask(),
                Next::Syscall { name, .. } => bail!("it stops at {at:#x} with {name}"),
            }
            if let Some(a) = self.fault {
                bail!("the instruction at {:#x} uses memory at {a:#x}, where nothing is", self.state.rip);
            }
            if let Some(name) = self.unknown {
                bail!("the instruction at {:#x} needs {name}", self.state.rip);
            }
        }
        bail!("it takes too long")
    }
}

impl Host for Machine {
    fn reg(&mut self, r: RegId) -> u64 {
        self.state.reg(r)
    }
    fn set_reg(&mut self, r: RegId, v: u64) {
        self.state.set_reg(r, v)
    }
    fn load(&mut self, addr: u64, ty: Ty) -> u64 {
        let size = ty.bytes() as usize;
        let Some(b) = self.memory(addr, size) else {
            self.fault.get_or_insert(addr);
            return 0;
        };
        let mut v = [0; 8];
        v[..size].copy_from_slice(b);
        u64::from_le_bytes(v)
    }
    fn store(&mut self, addr: u64, ty: Ty, v: u64) {
        let size = ty.bytes() as usize;
        let Some(b) = self.memory_mut(addr, size) else {
            self.fault.get_or_insert(addr);
            return;
        };
        b.copy_from_slice(&v.to_le_bytes()[..size]);
        if let Some(from) = addr.checked_sub(self.base).map(|o| o as usize).filter(|&o| o < self.image.len()) {
            self.written[from..from + size].fill(true);
            if ty == self.pointer && self.function_at(v).is_some() {
                self.slots.push(addr);
            }
        }
    }
    fn intrinsic(&mut self, name: &'static str, args: &[u64]) -> u64 {
        helpers::intrinsic(&mut self.state, name, args).unwrap_or_else(|| {
            self.unknown.get_or_insert(name);
            0
        })
    }
}

impl CodeSource for Machine {
    fn fetch8(&self, addr: u64) -> Option<u8> {
        self.memory(addr, 1).map(|b| b[0])
    }
    fn fetch16(&self, addr: u64) -> Option<u16> {
        self.memory(addr, 2).map(|b| u16::from_le_bytes(b.try_into().unwrap()))
    }
    fn fetch32(&self, addr: u64) -> Option<u32> {
        self.memory(addr, 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()))
    }
}

/// Whether a program may be packed: compilers do not make the section that a
/// program starts in writable, but unpackers write there or next to it.
pub fn may_be_packed(b: &[u8]) -> bool {
    const DLL: u16 = 0x2000;
    const BOTH: u32 = SECTION_EXECUTE | SECTION_WRITE;
    Pe::parse(b).is_some_and(|pe| {
        let start = pe.section(pe.entry).is_some_and(|s| s.characteristics & BOTH == BOTH);
        matches!(pe.machine, MACHINE_I386 | MACHINE_AMD64) && pe.characteristics & DLL == 0 && start
    })
}

/// The program inside a packed one, or `b` itself if it is not packed.
pub fn if_packed(b: Vec<u8>) -> Vec<u8> {
    if !may_be_packed(&b) {
        return b;
    }
    progress::step("looking for packed code by running the unpacker, if there is one");
    match unpack(&b) {
        Ok(unpacked) => {
            progress::step(format_args!("unpacked {} bytes to {}", b.len(), unpacked.len()));
            unpacked
        }
        Err(e) => {
            progress::step(format_args!("lifting it as it is, as it was not unpacked: {e:#}"));
            b
        }
    }
}

/// The program that a packed one unpacks, as a file that is not packed.
pub fn unpack(b: &[u8]) -> Result<Vec<u8>> {
    let pe = Pe::parse(b).context("not a PE file")?;
    ensure!(pe.size_of_image <= MAX_IMAGE, "it takes up too much memory");
    let mut image = vec![0; pe.size_of_image as usize];
    let headers = b.len().min(pe.size_of_headers as usize).min(image.len());
    image[..headers].copy_from_slice(&b[..headers]);
    for s in &pe.sections {
        let size = if s.virtual_size == 0 { s.raw_size } else { s.raw_size.min(s.virtual_size) } as usize;
        let from = b.get(s.raw_offset as usize..).context("a section is past the end of the file")?;
        let from = &from[..size.min(from.len())];
        let to = image.get_mut(s.rva as usize..s.rva as usize + from.len()).context("a section is outside the image")?;
        to.copy_from_slice(from);
    }
    let (cpu, pointer) = if pe.wide { (&LONG_MODE, Ty::I64) } else { (&PROTECTED_MODE, Ty::I32) };
    let mut m = Machine {
        cpu,
        pointer,
        state: State { mode: cpu.mode, ..State::default() },
        base: pe.image_base,
        written: vec![false; image.len()],
        image,
        stack: vec![0; STACK_SIZE],
        heap: vec![],
        modules: vec![],
        functions: vec![],
        slots: vec![],
        fault: None,
        unknown: None,
    };
    m.state.set_eflags(0x202);
    // As the loader does. Slots that the unpacker leaves alone stay imports.
    for i in pe.imports(b) {
        let name = i.name.ok_or(i.ordinal);
        let address = m.function(Function { dll: i.dll, name });
        let slot = m.memory_mut(i.slot, pointer.bytes() as usize).context("the import table is outside the image")?;
        slot.copy_from_slice(&address.to_le_bytes()[..pointer.bytes() as usize]);
        m.slots.push(i.slot);
    }
    // As after a call: 8 less than a multiple of 16.
    let sp = STACK + STACK_SIZE as u64 - 0x1008;
    m.state.gpr[4] = sp;
    m.store(sp, pointer, EXIT);
    let mut entry = m.run(pe.image_base + pe.entry as u64, MAX_STEPS)?;
    for _ in 0..MAX_LAYERS {
        let unpacked = rebuild(b, &pe, &mut m, entry);
        m.written.fill(false);
        match m.run(entry, MAX_MORE_STEPS) {
            Ok(next) => entry = next,
            // The program itself, which is not for here to run.
            Err(_) => return Ok(unpacked),
        }
    }
    bail!("it keeps unpacking more code")
}

/// The function of an import and the slot for its address.
type Slot = (u32, Function);

/// A file with what is in memory now.
fn rebuild(b: &[u8], pe: &Pe, m: &mut Machine, entry: u64) -> Vec<u8> {
    let mut addresses = m.slots.clone();
    addresses.sort_unstable();
    addresses.dedup();
    let mut slots: Vec<Slot> = Vec::new();
    for a in addresses {
        // It may have been overwritten since.
        let value = m.address(a);
        if let Some(f) = m.function_at(value) {
            slots.push(((a - m.base) as u32, f.clone()));
        }
    }
    let imports_at = pe.size_of_image.next_multiple_of(0x1000);
    let (imports, table_size) = import_table(&slots, imports_at, m.pointer.bytes() as usize);

    const HEADERS: usize = 0x1000;
    const OPTIONAL: usize = 0x58;
    // The part of the optional header before the directories, and all of it.
    let fixed = if pe.wide { 112 } else { 96 };
    let sections = OPTIONAL + fixed + 128;
    let mut out = vec![0; HEADERS];
    let mut put = |at: usize, bytes: &[u8]| out[at..at + bytes.len()].copy_from_slice(bytes);
    put(0, b"MZ");
    put(0x3c, &0x40u32.to_le_bytes());
    put(0x40, b"PE\0\0");
    put(0x44, &b[pe.header + 4..pe.header + 24]);
    put(0x46, &(pe.sections.len() as u16 + 1).to_le_bytes());
    put(0x54, &(fixed as u16 + 128).to_le_bytes());
    put(OPTIONAL, &b[pe.optional..pe.optional + fixed]);
    let fields = [
        (16, (entry - m.base) as u32),
        (36, 0x200),
        (56, (imports_at + imports.len() as u32).next_multiple_of(0x1000)),
        (60, HEADERS as u32),
        (fixed - 4, 16),
    ];
    for (at, value) in fields {
        put(OPTIONAL + at, &value.to_le_bytes());
    }
    // What the others describe is the packed file.
    for kept in [directory::RESOURCE, directory::TLS] {
        if let Some((rva, size)) = pe.directory(kept) {
            put(OPTIONAL + fixed + 8 * kept, &rva.to_le_bytes());
            put(OPTIONAL + fixed + 4 + 8 * kept, &size.to_le_bytes());
        }
    }
    if !slots.is_empty() {
        put(OPTIONAL + fixed + 8 * directory::IMPORT, &imports_at.to_le_bytes());
        put(OPTIONAL + fixed + 4 + 8 * directory::IMPORT, &table_size.to_le_bytes());
    }
    let mut contents = Vec::new();
    for s in &pe.sections {
        let size = if s.virtual_size == 0 { s.raw_size } else { s.virtual_size };
        let bytes = &m.image[s.rva as usize..((s.rva + size) as usize).min(m.image.len())];
        let used = bytes.iter().rposition(|&b| b != 0).map_or(0, |n| n + 1);
        contents.push((s.name, size, s.rva, bytes[..used].to_vec(), s.characteristics));
    }
    contents.push((*b".imports", imports.len() as u32, imports_at, imports, 0x4000_0040));
    let mut data: Vec<u8> = Vec::new();
    for (n, (name, size, rva, bytes, characteristics)) in contents.into_iter().enumerate() {
        let at = sections + 40 * n;
        let raw = bytes.len().next_multiple_of(0x200);
        put(at, &name);
        for (i, value) in [size, rva, raw as u32, (HEADERS + data.len()) as u32].into_iter().enumerate() {
            put(at + 8 + 4 * i, &value.to_le_bytes());
        }
        put(at + 36, &characteristics.to_le_bytes());
        let end = data.len() + raw;
        data.extend(bytes);
        data.resize(end, 0);
    }
    out.extend(data);
    out
}

/// The import table for `slots`, to be put at `at`, and the size of its first
/// part, the directory.
fn import_table(slots: &[Slot], at: u32, step: usize) -> (Vec<u8>, u32) {
    // An entry of the directory is for slots in a row of the same library.
    let runs: Vec<&[Slot]> = slots.chunk_by(|a, b| a.0 + step as u32 == b.0 && a.1.dll.eq_ignore_ascii_case(&b.1.dll)).collect();
    let directory = 20 * (runs.len() + 1);
    let lists: usize = runs.iter().map(|r| step * (r.len() + 1)).sum();
    let mut out = vec![0; directory + lists];
    let mut list = directory;
    for (n, run) in runs.iter().enumerate() {
        let name = at + out.len() as u32;
        out.extend(run[0].1.dll.bytes().chain([0]));
        for (i, value) in [(0, at + list as u32), (12, name), (16, run[0].0)] {
            out[20 * n + i..][..4].copy_from_slice(&value.to_le_bytes());
        }
        for (_, f) in *run {
            let entry = match &f.name {
                Err(ordinal) => 1 << (8 * step - 1) | *ordinal as u64,
                Ok(name) => {
                    let hint = at + out.len() as u32;
                    out.extend([0, 0].into_iter().chain(name.bytes()).chain([0]));
                    hint as u64
                }
            };
            out[list..list + step].copy_from_slice(&entry.to_le_bytes()[..step]);
            list += step;
        }
        list += step;
    }
    (out, directory as u32)
}
