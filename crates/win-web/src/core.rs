//! Memory, threads, computed calls, traps and the start of the program.

use crate::host::{self, log};
use lift_x86::state::State;

/// The end of the program's memory, where the runtime's begins. The link must
/// say the same (`--global-base`).
pub const GUEST_END: u32 = 0x2000_0000;

/// The replaced functions are at these addresses, sixteen bytes apart.
pub const APIS: u32 = 0xfe00_0000;
/// Methods of interfaces that are not written: interface and number.
pub const MISSING: u32 = 0xfd00_0000;
/// Callbacks return here.
const RETURN: u32 = 0xffff_0000;
const BUDGET: i32 = 200_000;

pub type Lifted = unsafe extern "C" fn(*mut State);

#[repr(C)]
pub struct Api {
    f: Option<Lifted>,
    name: *const u8,
}
#[repr(C)]
struct Entry {
    key: u64,
    f: Lifted,
}
#[repr(C)]
struct DataRow {
    to: u64,
    length: u64,
    bytes: *const u8,
}
#[repr(C)]
struct Data {
    count: u64,
    rows: *const DataRow,
}
#[repr(C)]
pub struct Program {
    abi: u32,
    zero: u32,
    entry: u64,
    table: *const Entry,
    count: u64,
    data: *const Data,
}
#[repr(C)]
struct Import {
    slot: u64,
    value: *const u8,
}

/// A DLL that came with the program, in its image.
#[repr(C)]
struct Module {
    name: *const u8,
    base: u32,
    size: u32,
    entry: u32,
    /// Whether the program itself imports from it.
    at_start: u32,
}
#[repr(C)]
struct Export {
    name: *const u8,
    module: u32,
    ordinal: u32,
    at: u32,
}

extern "C" {
    #[link_name = "bl.modules"]
    static MODULES: [Module; 0];
    #[link_name = "bl.module_count"]
    static MODULE_COUNT: u64;
    #[link_name = "bl.module_exports"]
    static EXPORTS: [Export; 0];
    #[link_name = "bl.module_export_count"]
    static EXPORT_COUNT: u64;
    #[link_name = "bl.apis"]
    static APIS_TABLE: [Api; 0];
    #[link_name = "bl.api_count"]
    static API_COUNT: u64;
    #[link_name = "bl.imports"]
    static IMPORTS: [Import; 0];
    #[link_name = "bl.import_count"]
    static IMPORT_COUNT: u64;
    #[link_name = "bl.code"]
    static CODE: [[u64; 2]; 0];
    #[link_name = "bl.code_count"]
    static CODE_COUNT: u64;
    /// Where the image is, its size and its TLS directory.
    #[link_name = "bl.image"]
    static IMAGE: [u64; 3];
}

/// A thread of the program.
pub struct Thread {
    pub id: u32,
    pub cpu: *mut State,
    teb: u32,
    pub start: u32,
    pub parameter: u32,
    pub done: bool,
    pub code: u32,
    pub suspended: i32,
    /// Whether the program made it, which ends with the last of these.
    pub own: bool,
    /// How much stack the program asked for when it made it.
    asked: u32,
    /// The stack of the runtime's own code in this thread.
    stack: Vec<u8>,
}

impl Thread {
    /// Where the thread block is.
    pub fn teb(&self) -> u32 {
        self.teb
    }
}

pub struct Core {
    program: *const Program,
    memory: Memory,
    pub threads: Vec<Thread>,
    current: usize,
    pub image_base: u32,
    pub image_size: u32,
    /// How often each module is open, and whether it ever was.
    opened: Vec<(u32, bool)>,
}

/// The state of the runtime, which only the thread with the lock touches. No
/// reference to it may be kept over a call into the program or a wait.
macro_rules! global {
    ($name:ident: $type:ty = $value:expr) => {{
        static mut $name: Option<$type> = None;
        #[allow(static_mut_refs, clippy::macro_metavars_in_unsafe)]
        unsafe {
            $name.get_or_insert_with(|| $value)
        }
    }};
}
pub(crate) use global;

pub fn core() -> &'static mut Core {
    global!(CORE: Core = Core {
        program: std::ptr::null(),
        memory: Memory::new(),
        threads: Vec::new(),
        current: 0,
        image_base: 0,
        image_size: 0,
        opened: Vec::new(),
    })
}

pub fn die(message: &str) -> ! {
    log(message);
    unsafe {
        host::blw_alert(message.as_ptr(), message.len());
        host::blw_exit(70);
    }
    ::core::arch::wasm32::unreachable()
}

// ---- Guest memory ------------------------------------------------------------

pub fn read<T: Copy>(a: u32) -> T {
    assert!(a != 0, "the program passed a null pointer");
    unsafe { std::ptr::read_unaligned(a as usize as *const T) }
}

pub fn write<T>(a: u32, v: T) {
    assert!(a != 0, "the program passed a null pointer");
    unsafe { std::ptr::write_unaligned(a as usize as *mut T, v) }
}

/// Write unless the program gave no place for it.
pub fn put<T>(a: u32, v: T) {
    if a != 0 {
        write(a, v);
    }
}

pub fn bytes<'a>(a: u32, len: u32) -> &'a mut [u8] {
    if len == 0 {
        return &mut [];
    }
    assert!(a != 0, "the program passed a null pointer");
    unsafe { std::slice::from_raw_parts_mut(a as usize as *mut u8, len as usize) }
}

/// A zero-terminated string.
pub fn cstr<'a>(a: u32) -> &'a [u8] {
    if a == 0 {
        return &[];
    }
    let mut n = 0;
    while read::<u8>(a + n) != 0 {
        n += 1;
    }
    bytes(a, n)
}

/// Write a string with its zero into a buffer of `capacity`, cut if need be.
pub fn put_str(to: u32, capacity: u32, s: &[u8]) {
    if to == 0 || capacity == 0 {
        return;
    }
    let n = s.len().min(capacity as usize - 1);
    bytes(to, n as u32).copy_from_slice(&s[..n]);
    write(to + n as u32, 0u8);
}

/// Pages come in units of 64 KiB, as `VirtualAlloc` gives them out, and small
/// blocks in sizes of powers of two, each with its size in the eight bytes
/// before it.
pub struct Memory {
    /// For each unit, how many the region that begins there has, -1 inside one.
    units: Vec<i32>,
    freed: [Vec<u32>; 12],
    chunk: u32,
    chunk_end: u32,
}

const UNIT: u32 = 0x10000;

impl Memory {
    fn new() -> Memory {
        let mut units = vec![0; (GUEST_END / UNIT) as usize];
        units[0] = 1;
        Memory { units, freed: Default::default(), chunk: 0, chunk_end: 0 }
    }

    /// Pages at `at`, or anywhere from the top if 0. Zeroed. 0 if there are none.
    pub fn pages(&mut self, at: u32, size: u32) -> u32 {
        let n = (size as u64 + (at % UNIT) as u64).div_ceil(UNIT as u64) as usize;
        if n == 0 || n > self.units.len() {
            return 0;
        }
        let from = if at != 0 {
            let from = (at / UNIT) as usize;
            if (from..from + n).any(|i| i >= self.units.len() || self.units[i] != 0) {
                return 0;
            }
            from
        } else {
            let (mut run, mut i) = (0, self.units.len());
            while run < n {
                if i == 1 {
                    return 0;
                }
                i -= 1;
                run = if self.units[i] != 0 { 0 } else { run + 1 };
            }
            i
        };
        self.units[from] = n as i32;
        self.units[from + 1..from + n].fill(-1);
        let address = from as u32 * UNIT;
        bytes(address, n as u32 * UNIT).fill(0);
        address
    }

    /// Keep what is at `at` from being given out, though parts may be taken.
    fn reserve(&mut self, at: u32, size: u32) {
        for unit in at / UNIT..(at + size).div_ceil(UNIT) {
            if self.units.get(unit as usize) == Some(&0) {
                self.pages(unit * UNIT, UNIT);
            }
        }
    }

    pub fn release(&mut self, a: u32) -> bool {
        let i = (a / UNIT) as usize;
        if i == 0 || i >= self.units.len() || self.units[i] <= 0 {
            return false;
        }
        let n = self.units[i] as usize;
        self.units[i..i + n].fill(0);
        true
    }

    /// The region that holds `a`: its start and size.
    pub fn region(&self, a: u32) -> Option<(u32, u32)> {
        let mut i = (a / UNIT) as usize;
        if i == 0 || i >= self.units.len() || self.units[i] == 0 {
            return None;
        }
        while self.units[i] < 0 {
            i -= 1;
        }
        Some((i as u32 * UNIT, self.units[i] as u32 * UNIT))
    }

    pub fn malloc(&mut self, size: u32) -> u32 {
        if size > GUEST_END {
            return 0;
        }
        let class = (0..11).find(|&c| (32 << c) >= size + 8).unwrap_or(11);
        let header = if class == 11 {
            self.pages(0, size + 8)
        } else if let Some(h) = self.freed[class as usize].pop() {
            h
        } else {
            let block = 32 << class;
            if self.chunk_end - self.chunk < block {
                self.chunk = self.pages(0, 1 << 20);
                self.chunk_end = if self.chunk == 0 { 0 } else { self.chunk + (1 << 20) };
                if self.chunk == 0 {
                    return 0;
                }
            }
            self.chunk += block;
            self.chunk - block
        };
        if header == 0 {
            return 0;
        }
        write(header, class);
        write(header + 4, size);
        header + 8
    }

    pub fn free(&mut self, p: u32) {
        if !(UNIT..GUEST_END).contains(&p) {
            return;
        }
        match read::<u32>(p - 8) {
            11 => {
                self.release(p - 8);
            }
            class if class < 11 => self.freed[class as usize].push(p - 8),
            _ => log(&format!("binlift: freeing {p:#x}, which was not allocated")),
        }
    }

    pub fn size(&self, p: u32) -> u32 {
        read(p - 4)
    }

    /// Give the block at `p` another size without moving it, if there is room.
    pub fn resize(&mut self, p: u32, size: u32) -> bool {
        let class = read::<u32>(p - 8);
        let room = if class < 11 { 32 << class } else { self.region(p - 8).map_or(0, |r| r.1) };
        let fits = size as u64 + 8 <= room as u64;
        if fits {
            write(p - 4, size);
        }
        fits
    }

    pub fn realloc(&mut self, p: u32, size: u32) -> u32 {
        if p == 0 {
            return self.malloc(size);
        }
        let old = self.size(p);
        if self.resize(p, size) {
            return p;
        }
        let new = self.malloc(size);
        if new != 0 {
            unsafe {
                std::ptr::copy_nonoverlapping(p as usize as *const u8, new as usize as *mut u8, old.min(size) as usize)
            };
            self.free(p);
        }
        new
    }
}

/// Zeroed memory that the program may be given.
pub fn alloc(size: u32) -> u32 {
    let p = core().memory.malloc(size.max(1));
    if p == 0 {
        die("binlift: the program's memory is full");
    }
    bytes(p, size).fill(0);
    p
}

pub fn free(p: u32) {
    core().memory.free(p);
}

pub fn memory() -> &'static mut Memory {
    &mut core().memory
}

// ---- What the lifted code and the marshalling call ----------------------------

fn api_table() -> &'static [Api] {
    unsafe { std::slice::from_raw_parts(std::ptr::addr_of!(APIS_TABLE).cast(), API_COUNT as usize) }
}

fn api_name(n: usize) -> &'static str {
    let p = api_table()[n].name as usize as u32;
    std::str::from_utf8(cstr(p)).unwrap_or("?")
}

/// The address of a replaced function by name, as the program may call it.
pub fn named(name: &str) -> u32 {
    let found = api_table().iter().enumerate().position(|(n, a)| a.f.is_some() && api_name(n) == name);
    found.map_or(0, |n| APIS + 16 * n as u32)
}

/// Push a function's floating-point result, which 32-bit programs take on the
/// FPU's stack, as an extended number.
#[export_name = "bl32.push"]
pub extern "C" fn push_double(cpu: *mut State, v: f64) {
    let fpu = unsafe { &mut (*cpu).fpu };
    let top = ((fpu.status >> 11).wrapping_sub(1) & 7) as usize;
    fpu.status = fpu.status & !0x3800 | (top as u16) << 11;
    fpu.empty &= !(1 << top);
    let bits = v.to_bits();
    let (e, m) = ((bits >> 52 & 0x7ff) as u16, bits & 0xf_ffff_ffff_ffff);
    let sign = (bits >> 63) as u16 * 0x8000;
    fpu.regs[top] = match e {
        0x7ff => (1 << 63 | m << 11, sign | 0x7fff),
        0 if m == 0 => (0, sign),
        // Too small to be normal as a double, but not as an extended number.
        0 => (m << m.leading_zeros(), sign | (16383 - 1022 - (m.leading_zeros() as u16 - 11))),
        _ => (1 << 63 | m << 11, sign | (e + 16383 - 1023)),
    };
}

#[export_name = "bl32.host"]
pub extern "C" fn host_of(a: u32) -> u32 {
    a
}

#[export_name = "bl32.guest"]
pub extern "C" fn guest_of(p: u32) -> u32 {
    let table = api_table().as_ptr() as usize as u32;
    let index = p.wrapping_sub(table) / std::mem::size_of::<Api>() as u32;
    if p >= table && (index as usize) < api_table().len() {
        APIS + 16 * index
    } else {
        p
    }
}

#[export_name = "bl.result"]
pub extern "C" fn result(r: i32) -> i32 {
    if r != 0 {
        set_error(31);
    }
    (r == 0) as i32
}

#[export_name = "bl.free"]
pub extern "C" fn free_converted(p: u32) {
    free(p);
}

fn narrow_wide(a: u32) -> u32 {
    if a < 0x10000 {
        return a;
    }
    let units: Vec<u16> = (0..).map(|i| read::<u16>(a + 2 * i)).take_while(|&c| c != 0).collect();
    let s = String::from_utf16_lossy(&units);
    let p = alloc(s.len() as u32 + 1);
    bytes(p, s.len() as u32).copy_from_slice(s.as_bytes());
    p
}

#[export_name = "bl.narrow"]
pub extern "C" fn narrow(a: u32) -> u32 {
    narrow_wide(a)
}

#[export_name = "bl.wpath"]
pub extern "C" fn wide_path(a: u32) -> u32 {
    narrow_wide(a)
}

/// Paths stay as Windows writes them: the files are the runtime's own.
#[export_name = "bl.path"]
pub extern "C" fn path(a: u32) -> u32 {
    if a < 0x10000 {
        return a;
    }
    let s = cstr(a);
    let p = alloc(s.len() as u32 + 1);
    bytes(p, s.len() as u32).copy_from_slice(s);
    p
}

pub fn set_error(code: u32) {
    let teb = current().teb;
    write(teb + 0x34, code);
}

pub fn last_error() -> u32 {
    read(current().teb + 0x34)
}

// ---- Threads -----------------------------------------------------------------

pub fn current() -> &'static mut Thread {
    let c = core();
    &mut c.threads[c.current]
}

fn now_running(id: u32) {
    let c = core();
    if let Some(i) = c.threads.iter().position(|t| t.id == id) {
        c.current = i;
    }
}

#[export_name = "bl.enter"]
pub extern "C" fn enter() {
    let id = unsafe { host::blw_lock() };
    now_running(id);
}

#[export_name = "bl.leave"]
pub extern "C" fn leave() {
    unsafe { host::blw_unlock() }
}

/// Let others run until something changes, or for `milliseconds` (for ever if
/// negative).
pub fn wait(milliseconds: f64) {
    let id = unsafe { host::blw_wait(milliseconds) };
    now_running(id);
}

pub fn changed() {
    unsafe { host::blw_signal() }
}

pub fn yield_now() {
    if core().threads.iter().filter(|t| !t.done).count() > 1 {
        leave();
        enter();
    }
}

#[no_mangle]
pub unsafe extern "C" fn blrt_tick(cpu: *mut State) {
    (*cpu).budget = BUDGET;
    yield_now();
}

fn tls() -> Option<[u32; 6]> {
    let at = unsafe { IMAGE[2] } as u32;
    (at != 0).then(|| read(at))
}

/// Reason 1: process start, 2: thread start, 3: its end.
fn tls_callbacks(cpu: *mut State, reason: u32) {
    let Some(d) = tls().filter(|d| d[3] != 0) else { return };
    let base = core().image_base;
    for i in 0.. {
        let f = read::<u32>(d[3] + 4 * i);
        if f == 0 {
            break;
        }
        callback(cpu, f, &[base, reason, 0]);
    }
}

/// The CPU state, stack, thread block and thread-local variables of the thread
/// that is about to run, at `index`.
fn start_thread(index: usize) -> *mut State {
    let cpu = lift_x86::helpers::x86_state_new(0);
    let base = core().image_base;
    // The first thread has as much as the program's header asks for: games keep
    // whole files on their stacks. Others get less, as each takes it at once,
    // unless the program asks for more.
    let asked = read::<u32>(base + read::<u32>(base + 0x3c) + 24 + 72);
    let asked = if index == 0 { asked } else { current().asked };
    let size = asked.clamp(0x10_0000, 0x200_0000).next_multiple_of(0x1_0000);
    let stack = memory().pages(0, size);
    let teb = memory().pages(0, 0x10000);
    if stack == 0 || teb == 0 {
        die("binlift: no memory for a thread");
    }
    static mut NO_DESCRIPTORS: u32 = 0;
    let descriptors = unsafe {
        if NO_DESCRIPTORS == 0 {
            NO_DESCRIPTORS = memory().pages(0, 0x10000);
        }
        NO_DESCRIPTORS
    };
    let id = core().threads[index].id;
    let s = unsafe { &mut *cpu };
    s.gpr[4] = (stack + size - 256) as u64;
    s.budget = BUDGET;
    s.base[4] = teb as u64;
    // Windows programs have no part in descriptor tables: theirs is empty.
    s.system.gdtr.base = descriptors as u64;
    s.sel = [0x23, 0x1b, 0x23, 0x23, 0x3b, 0];
    let peb = teb + 0x1000;
    write(teb, u32::MAX);
    write(teb + 4, stack + size);
    write(teb + 8, stack);
    write(teb + 0x18, teb);
    write(teb + 0x20, 8u32);
    write(teb + 0x24, id);
    write(teb + 0x30, peb);
    write(peb + 8, base);
    if let Some(d) = tls() {
        write(d[2], 0u32);
        let length = d[1] - d[0];
        let block = alloc(length + d[4] + 16);
        bytes(block, length).copy_from_slice(bytes(d[0], length));
        let array = alloc(256);
        write(array, block);
        write(teb + 0x2c, array);
    }
    let t = &mut core().threads[index];
    t.cpu = cpu;
    t.teb = teb;
    cpu
}

fn new_thread(start: u32, parameter: u32, suspended: bool) -> Thread {
    static mut NEXT: u32 = 4;
    let id = unsafe {
        NEXT += 4;
        NEXT - 4
    };
    Thread {
        id,
        cpu: std::ptr::null_mut(),
        teb: 0,
        start,
        parameter,
        done: false,
        code: 259,
        suspended: suspended as i32,
        own: true,
        asked: 0,
        stack: Vec::new(),
    }
}

/// Start a thread of the program; returns its id.
pub fn spawn(start: u32, parameter: u32, suspended: bool, asked: u32) -> u32 {
    let mut t = new_thread(start, parameter, suspended);
    t.asked = asked;
    t.stack = vec![0; 1 << 20];
    let top = (t.stack.as_mut_ptr() as usize + t.stack.len()) & !15;
    let id = t.id;
    core().threads.push(t);
    unsafe { host::blw_spawn(id, top as *mut u8) };
    id
}

/// What a new worker calls, on the stack that was made for it.
#[no_mangle]
pub extern "C" fn bl_thread_main(id: u32) {
    enter();
    now_running(id);
    while current().suspended > 0 && !current().done {
        wait(-1.0);
    }
    if !current().done {
        let index = core().current;
        let cpu = start_thread(index);
        tls_callbacks(cpu, 2);
        tell_modules(2);
        let (start, parameter) = (current().start, current().parameter);
        let code = callback(cpu, start, &[parameter]);
        let _ = cpu;
        finish(code);
    }
    leave();
}

/// Tell the program that this thread ends, and end it.
fn finish(code: u32) {
    tell_modules(3);
    tls_callbacks(current().cpu, 3);
    end_thread(code);
    // The program ends with its last thread.
    if core().threads.iter().all(|t| t.done || !t.own) {
        crate::kernel::x_ExitProcess(code as i32);
    }
}
/// The same from inside of it. Does not return.
pub fn exit_thread(code: u32) {
    finish(code);
    leave();
    unsafe { host::blw_halt() }
}

pub fn end_thread(code: u32) {
    let t = current();
    t.done = true;
    t.code = code;
    changed();
}

// ---- The program's DLLs --------------------------------------------------------

fn modules() -> &'static [Module] {
    unsafe { std::slice::from_raw_parts(std::ptr::addr_of!(MODULES).cast(), MODULE_COUNT as usize) }
}

fn imports() -> &'static [Import] {
    unsafe { std::slice::from_raw_parts(std::ptr::addr_of!(IMPORTS).cast(), IMPORT_COUNT as usize) }
}

/// Put the data and the imports of the image that are in this range as they are
/// at the start.
fn fill(base: u32, size: u32) {
    let data = unsafe { &*(*core().program).data };
    for row in unsafe { std::slice::from_raw_parts(data.rows, data.count as usize) } {
        if (row.to as u32).wrapping_sub(base) < size {
            unsafe { std::ptr::copy(row.bytes, row.to as u32 as usize as *mut u8, row.length as usize) };
        }
    }
    for i in imports().iter().filter(|i| (i.slot as u32).wrapping_sub(base) < size) {
        write(i.slot as u32, guest_of(i.value as usize as u32));
    }
}

fn module_at(address: u32) -> Option<usize> {
    modules().iter().position(|m| address.wrapping_sub(m.base) < m.size)
}

/// The DLL of a name, which may have a path and need not have its extension.
pub fn module_named(name: &str) -> Option<usize> {
    let name = name.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
    let name = name.trim_end_matches(".dll");
    modules().iter().position(|m| {
        let own = String::from_utf8_lossy(cstr(m.name as usize as u32)).to_ascii_lowercase();
        own.trim_end_matches(".dll") == name
    })
}

pub fn module_base(i: usize) -> u32 {
    modules()[i].base
}

/// The program and its DLLs that are open: their names, places and sizes.
pub fn module_list() -> Vec<(String, u32, u32)> {
    let base = core().image_base;
    let program = module_file(base).unwrap_or_else(|| "game.exe".into());
    let mut all = vec![(program, base, 0x1000)];
    for (i, m) in modules().iter().enumerate() {
        if m.base != base && core().opened[i].0 > 0 {
            all.push((module_file(m.base).unwrap_or_default(), m.base, m.size));
        }
    }
    all
}

/// The file name of the DLL that is at `handle`.
/// The program or DLL that `at` is in: where it starts, and its size.
pub fn image_of(at: u32) -> Option<(u32, u32)> {
    let c = core();
    let own = (c.image_base, c.image_size);
    std::iter::once(own).chain(modules().iter().map(|m| (m.base, m.size))).find(|&(base, size)| at.wrapping_sub(base) < size)
}

pub fn module_file(handle: u32) -> Option<String> {
    let m = &modules()[module_at(handle)?];
    Some(String::from_utf8_lossy(cstr(m.name as usize as u32)).into_owned())
}

/// The DLLs that one imports from.
fn needed(i: usize) -> Vec<usize> {
    let m = &modules()[i];
    let mut all = Vec::new();
    for import in imports().iter().filter(|x| (x.slot as u32).wrapping_sub(m.base) < m.size) {
        if let Some(j) = module_at(import.value as usize as u32).filter(|j| *j != i && !all.contains(j)) {
            all.push(j);
        }
    }
    all
}

/// Open a DLL, and the first time start it after those that it needs. One that
/// was closed before begins with its data as at first. Returns its handle, or 0
/// if it did not want to start.
pub fn open_module(i: usize) -> u32 {
    let m = &modules()[i];
    let (users, used) = core().opened[i];
    core().opened[i] = (users + 1, true);
    if users == 0 {
        if used {
            fill(m.base, m.size);
        }
        for j in needed(i) {
            open_module(j);
        }
        if m.entry != 0 && call(m.entry, &[m.base, 1, 0]) == 0 {
            log(&format!("binlift: {} did not start", module_file(m.base).unwrap_or_default()));
            core().opened[i].0 = 0;
            return 0;
        }
    }
    m.base
}

pub fn close_module(handle: u32) {
    let Some(i) = module_at(handle) else { return };
    let users = core().opened[i].0;
    core().opened[i].0 = users.saturating_sub(1);
    if users == 1 {
        let m = &modules()[i];
        if m.entry != 0 {
            call(m.entry, &[m.base, 0, 0]);
        }
        for j in needed(i) {
            close_module(modules()[j].base);
        }
    }
}

/// Tell the DLLs that a thread starts (2) or ends (3).
fn tell_modules(reason: u32) {
    for (i, m) in modules().iter().enumerate() {
        if m.entry != 0 && core().opened[i].0 != 0 {
            call(m.entry, &[m.base, reason, 0]);
        }
    }
}

/// What a DLL exports under a name, or under a number if `name` is one.
pub fn export(handle: u32, name: u32) -> u32 {
    let all = unsafe { std::slice::from_raw_parts(std::ptr::addr_of!(EXPORTS).cast::<Export>(), EXPORT_COUNT as usize) };
    let found = all.iter().filter(|e| e.module == handle).find(|e| {
        if name < 0x10000 {
            e.ordinal == name
        } else {
            !e.name.is_null() && cstr(e.name as usize as u32) == cstr(name)
        }
    });
    found.map_or(0, |e| e.at)
}

// ---- Running -----------------------------------------------------------------

fn find(at: u32) -> Option<Lifted> {
    let p = unsafe { &*core().program };
    let table = unsafe { std::slice::from_raw_parts(p.table, p.count as usize) };
    table.binary_search_by_key(&(at as u64), |e| e.key).ok().map(|i| table[i].f)
}

/// Run from the program counter until it is `until`. The lifted code calls this
/// for computed calls.
#[no_mangle]
pub unsafe extern "C" fn blrt_call_indirect(cpu: *mut State, until: u64) {
    loop {
        let at = (*cpu).rip as u32;
        if at == until as u32 {
            return;
        }
        let n = at.wrapping_sub(APIS) / 16;
        if at >= APIS && (n as usize) < api_table().len() {
            match api_table()[n as usize].f {
                Some(f) => f(cpu),
                None => die(&format!(
                    "binlift: the program called {}, which is not written for the web",
                    api_name(n as usize)
                )),
            }
            continue;
        }
        if (MISSING..APIS).contains(&at) {
            die(&crate::com::missing(at - MISSING));
        }
        match find(at) {
            Some(f) => f(cpu),
            None => {
                let code = std::slice::from_raw_parts(std::ptr::addr_of!(CODE).cast::<[u64; 2]>(), CODE_COUNT as usize);
                let missed = code.iter().any(|r| (r[0]..r[1]).contains(&(at as u64)));
                let esp = (*cpu).gpr[4] as u32;
                let back = if esp != 0 { read::<u32>(esp) } else { 0 };
                die(&if missed {
                    format!("binlift: the lifter missed the code at {at:#x} (called from before {back:#x})")
                } else {
                    format!("binlift: the program jumped to {at:#x}, where nothing is (called from before {back:#x})")
                });
            }
        }
    }
}

/// Call a `stdcall` function of the program.
pub fn callback(cpu: *mut State, f: u32, arguments: &[u32]) -> u32 {
    let s = unsafe { &mut *cpu };
    let (esp, eip, depth) = (s.gpr[4] as u32, s.rip, s.depth);
    s.depth = 0;
    let top = ((esp - 64) & !15) - 32;
    write(top, RETURN);
    for (i, a) in arguments.iter().enumerate() {
        write(top + 4 + 4 * i as u32, *a);
    }
    s.gpr[4] = top as u64;
    s.rip = f as u64;
    unsafe { blrt_call_indirect(cpu, RETURN as u64) };
    s.gpr[4] = esp as u64;
    s.rip = eip;
    s.depth = depth;
    s.gpr[0] as u32
}

/// Call a function of the program in this thread.
pub fn call(f: u32, arguments: &[u32]) -> u32 {
    callback(current().cpu, f, arguments)
}

// ---- Traps -------------------------------------------------------------------

fn trapped(cpu: *mut State, what: &str, n: i32) -> ! {
    die(&format!("binlift: {what} {n:#x} at {:#x}", unsafe { (*cpu).rip }))
}

macro_rules! traps {
    ($($name:ident $what:literal;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $name(cpu: *mut State, n: i32) {
            trapped(cpu, $what, n)
        }
    )*};
}
traps! {
    x86_int "unhandled interrupt";
    x86_fault "unhandled CPU fault";
    x86_undefined "undefined instruction";
    x86_halt "HLT";
    x86_syscall "direct system call";
    x86_vmx "virtualization instruction";
}

#[no_mangle]
pub extern "C" fn x86_in(cpu: *mut State, port: i32, _bytes: i32) -> u64 {
    trapped(cpu, "port access", port)
}

#[no_mangle]
pub extern "C" fn x86_out(cpu: *mut State, port: i32, _bytes: i32, _value: i64) -> i64 {
    trapped(cpu, "port access", port)
}

// ---- Start -------------------------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn blrt_main(program: *const Program, _argc: i32, _argv: u32) -> i32 {
    std::panic::set_hook(Box::new(|p| {
        let message = format!("binlift: {p}");
        log(&message);
        host::blw_alert(message.as_ptr(), message.len());
    }));
    // The lock is the thread's before there is a state to guard.
    host::blw_lock();
    let c = core();
    c.program = program;
    c.image_base = IMAGE[0] as u32;
    c.image_size = IMAGE[1] as u32;
    if c.image_base as u64 + c.image_size as u64 > GUEST_END as u64 || c.memory.pages(c.image_base, c.image_size) == 0 {
        die(&format!("binlift: the program cannot be at {:#x}", c.image_base));
    }
    for m in modules() {
        if m.base as u64 + m.size as u64 > GUEST_END as u64 {
            die("binlift: the program's DLLs do not fit into its memory");
        }
        c.memory.reserve(m.base, m.size);
    }
    c.opened = vec![(0, false); modules().len()];
    fill(0, u32::MAX);
    c.threads.push(new_thread(0, 0, false));
    let cpu = start_thread(0);
    tls_callbacks(cpu, 1);
    for (i, m) in modules().iter().enumerate() {
        if m.at_start != 0 {
            open_module(i);
        }
    }
    let code = callback(cpu, (*program).entry as u32, &[]);
    host::blw_exit(code as i32);
    0
}
