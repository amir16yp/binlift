//! A replacement for the BIOS: the calls through `A0`, `B0` and `C0`, system
//! calls, and what the kernel does on an interrupt. Threads are not provided.

use crate::card::{self, BLOCK, SECTOR};
use crate::io;
use crate::machine::{Ps1, CALLBACK_DONE, EXCEPTION_DONE, RAM};
use lift_mips::state::{SR_IEC, SR_IM2};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Default)]
struct Event {
    class: u32,
    spec: u32,
    mode: u32,
    handler: u32,
    enabled: bool,
    ready: bool,
}

struct File {
    source: Source,
    at: usize,
}

enum Source {
    Disc(Vec<u8>),
    /// A file on a memory card. With `nowait`, events say when it is done.
    Card { slot: usize, entry: usize, nowait: bool },
}

/// The events of memory cards: for a file, and for the hardware.
const CARD_SOFTWARE: u32 = 0xf400_0001;
const CARD_HARDWARE: u32 = 0xf000_0011;
const CARD_DONE: u32 = 0x0004;

/// The card and the file name of a path such as `bu00:NAME`.
fn card_path(path: &[u8]) -> Option<(usize, &[u8])> {
    match path {
        [b'b', b'u', port, _, b':', name @ ..] => Some(((*port == b'1') as usize, name)),
        _ => None,
    }
}

#[derive(Default)]
pub struct Bios {
    events: Vec<Option<Event>>,
    /// Where `HookEntryInt` wants interrupts to continue.
    hook: u32,
    /// Buffers of `InitPad`, and whether `StartPad` was called.
    pads: [u32; 2],
    polling: bool,
    /// Where PAD_init wants the buttons of both controllers.
    buttons_at: u32,
    files: Vec<Option<File>>,
    /// What `firstfile` looks for, and where `nextfile` goes on.
    search: (usize, Vec<u8>, usize),
    /// The last card a sector was read from or written to.
    card_port: u32,
    /// Blocks of the heap: address, size and whether in use.
    heap: Vec<(u32, u32, bool)>,
    seed: u32,
    line: Vec<u8>,
    reported: BTreeSet<(u32, u32)>,
}

/// Registers as saved around interrupts and callbacks.
struct Context {
    r: [u32; 32],
    hi: u32,
    lo: u32,
    pc: u32,
}

/// Handler mode of an event that calls a function.
const CALLBACK: u32 = 0x1000;
const EVENT_HANDLE: u32 = 0xf100_0000;

impl Ps1 {
    fn save_context(&self) -> Context {
        Context { r: self.cpu.r, hi: self.cpu.hi, lo: self.cpu.lo, pc: self.cpu.pc }
    }

    fn restore_context(&mut self, c: &Context) {
        (self.cpu.r, self.cpu.hi, self.cpu.lo, self.cpu.pc) = (c.r, c.hi, c.lo, c.pc);
    }

    /// Run a guest function from the host.
    fn call_guest(&mut self, function: u32) {
        let saved = self.save_context();
        // Room for the arguments a callee may store.
        self.cpu.r[29] = (self.cpu.r[29] - 0x100) & !7;
        self.cpu.r[31] = CALLBACK_DONE;
        self.cpu.pc = function;
        self.run_until(Some(CALLBACK_DONE));
        if !self.stop {
            self.restore_context(&saved);
        }
    }

    fn deliver(&mut self, class: u32, spec: u32) {
        for n in 0..self.bios.events.len() {
            let Some(e) = self.bios.events[n] else { continue };
            if e.enabled && e.class == class && e.spec == spec {
                if e.mode == CALLBACK && e.handler != 0 {
                    self.call_guest(e.handler);
                } else if let Some(e) = &mut self.bios.events[n] {
                    e.ready = true;
                }
            }
        }
    }

    /// The kernel's exception handler, for interrupts.
    pub(crate) fn exception(&mut self) {
        let saved = self.save_context();
        let sr = self.cpu.sr;
        self.in_exception = true;
        self.cpu.push_mode();
        self.cpu.cause = 0x400;
        self.cpu.epc = saved.pc;
        let pending = self.io.status & self.io.mask;
        if pending & io::VBLANK != 0 {
            self.deliver(0xf000_0001, 0x1000);
            self.deliver(0xf200_0003, 0x0002);
        }
        for n in 0..3 {
            if pending & io::TIMER0 << n != 0 {
                self.deliver(0xf200_0000 + n, 0x0002);
            }
        }
        if pending & io::SPU != 0 {
            self.deliver(0xf000_0009, 0x0020);
        }
        let hook = self.bios.hook;
        // A program may bring its own handler for the exception vector.
        let own = self.load32(0x80) != 0;
        if hook != 0 {
            let word = |p: &mut Ps1, n: u32| p.load32(hook + 4 * n);
            // A `jmp_buf`: ra, sp, fp, s0 to s7 and gp.
            let registers = [31, 29, 30, 16, 17, 18, 19, 20, 21, 22, 23, 28];
            for (n, r) in registers.into_iter().enumerate() {
                self.cpu.r[r] = word(self, n as u32);
            }
            self.cpu.r[2] = 1;
            self.cpu.pc = self.cpu.r[31];
            self.run_until(Some(EXCEPTION_DONE));
        } else if own {
            self.cpu.pc = 0x8000_0080;
            self.run_until(Some(saved.pc));
        } else {
            self.io.status &= !pending;
        }
        self.in_exception = false;
        if !self.stop {
            self.restore_context(&saved);
            self.cpu.sr = sr;
        }
    }

    /// The buttons of both controllers in one word, as `PAD_dr` has them: the
    /// bytes of each are the other way round than a controller sends them.
    fn both_pads(&self) -> u32 {
        let [one, two] = self.io.buttons.map(|b| b.swap_bytes() as u32);
        one | two << 16
    }

    pub(crate) fn bios_vblank(&mut self) {
        if self.bios.buttons_at != 0 {
            let buttons = self.both_pads();
            self.store32(self.bios.buttons_at, buttons);
        }
        if !self.bios.polling {
            return;
        }
        for (n, buffer) in self.bios.pads.into_iter().enumerate() {
            if buffer != 0 {
                let [low, high] = self.io.buttons[n].to_le_bytes();
                for (k, v) in [0, 0x41, low, high].into_iter().enumerate() {
                    self.store8(buffer + k as u32, v);
                }
            }
        }
    }

    pub fn syscall(&mut self) {
        match self.cpu.r[4] {
            // EnterCriticalSection says whether interrupts were enabled.
            1 => {
                self.cpu.r[2] = (self.cpu.sr & (SR_IEC | SR_IM2) == SR_IEC | SR_IM2) as u32;
                self.cpu.sr &= !(SR_IEC | SR_IM2);
            }
            2 => {
                self.cpu.sr |= SR_IEC | SR_IM2;
                self.expire();
            }
            _ => {}
        }
    }

    pub fn breakpoint(&mut self, code: u32) {
        // Compilers check divisions with codes 6 and 7.
        if !matches!(code >> 10, 6 | 7) && !matches!(code, 6 | 7) && self.bios.reported.insert((0, code)) {
            eprintln!("breakpoint {code:#x} before {:#010x}", self.cpu.pc);
        }
    }

    fn string(&mut self, mut a: u32) -> Vec<u8> {
        let mut out = vec![];
        while out.len() < 4096 && a != 0 {
            match self.load8(a) {
                0 => break,
                c => out.push(c),
            }
            a = a.wrapping_add(1);
        }
        out
    }

    fn put_string(&mut self, a: u32, s: &[u8]) {
        for (n, &c) in s.iter().chain(&[0]).enumerate() {
            self.store8(a.wrapping_add(n as u32), c);
        }
    }

    fn print(&mut self, c: u8) {
        if c == b'\n' {
            println!("{}", String::from_utf8_lossy(&self.bios.line));
            self.bios.line.clear();
        } else {
            self.bios.line.push(c);
        }
    }

    fn printf(&mut self) {
        let format = self.string(self.cpu.r[4]);
        let mut argument = 1;
        let mut next = |p: &mut Ps1| {
            let n = argument;
            argument += 1;
            if n < 4 {
                p.cpu.r[4 + n]
            } else {
                p.load32(p.cpu.r[29] + 4 * n as u32)
            }
        };
        let mut chars = format.into_iter().peekable();
        while let Some(c) = chars.next() {
            if c != b'%' {
                self.print(c);
                continue;
            }
            let (mut left, mut zero, mut width) = (false, false, 0);
            let kind = loop {
                match chars.next() {
                    Some(b'-') => left = true,
                    Some(b'0') if width == 0 => zero = true,
                    Some(d @ b'0'..=b'9') => width = width * 10 + (d - b'0') as usize,
                    Some(b'l' | b'h' | b'+' | b' ' | b'#' | b'.') => {}
                    other => break other.unwrap_or(b'%'),
                }
            };
            let text = match kind {
                b'd' | b'i' => (next(self) as i32).to_string(),
                b'u' => next(self).to_string(),
                b'x' => format!("{:x}", next(self)),
                b'X' => format!("{:X}", next(self)),
                b'c' => (next(self) as u8 as char).to_string(),
                b's' => {
                    let a = next(self);
                    String::from_utf8_lossy(&self.string(a)).into_owned()
                }
                _ => "%".into(),
            };
            let pad = width.saturating_sub(text.len());
            let fill = if zero && !left { b'0' } else { b' ' };
            if !left {
                (0..pad).for_each(|_| self.print(fill));
            }
            text.bytes().for_each(|c| self.print(c));
            if left {
                (0..pad).for_each(|_| self.print(b' '));
            }
        }
    }

    fn malloc(&mut self, size: u32) -> u32 {
        let size = size.max(1).saturating_add(7) & !7;
        let heap = &mut self.bios.heap;
        let Some(n) = heap.iter().position(|&(_, s, used)| !used && s >= size) else { return 0 };
        let (a, s, _) = heap[n];
        heap[n] = (a, size, true);
        if s > size {
            heap.insert(n + 1, (a + size, s - size, false));
        }
        a
    }

    fn free(&mut self, address: u32) {
        let heap = &mut self.bios.heap;
        if let Some(b) = heap.iter_mut().find(|b| b.0 == address) {
            b.2 = false;
        }
        heap.dedup_by(|b, a| {
            let join = !a.2 && !b.2;
            if join {
                a.1 += b.1;
            }
            join
        });
    }

    fn copy(&mut self, to: u32, from: u32, n: u32) {
        let bytes: Vec<u8> = (0..n.min(RAM as u32)).map(|k| self.load8(from.wrapping_add(k))).collect();
        for (k, b) in bytes.into_iter().enumerate() {
            self.store8(to.wrapping_add(k as u32), b);
        }
    }

    fn open(&mut self, path: &[u8], mode: u32) -> u32 {
        let source = if let Some((slot, name)) = card_path(path) {
            let card = &mut self.cards[slot];
            let entry = if mode & 0x200 != 0 {
                // The upper half of the mode says how many blocks to make.
                card.create(name, (mode >> 16) as usize)
            } else {
                card.find(name)
            };
            entry.map(|entry| Source::Card { slot, entry, nowait: mode & 0x8000 != 0 })
        } else {
            let path = String::from_utf8_lossy(path).into_owned();
            let disc = path.strip_prefix("cdrom:").and_then(|p| self.cdrom.disc.as_mut()?.read(p));
            disc.map(Source::Disc)
        };
        let Some(source) = source else { return u32::MAX };
        self.bios.files.push(Some(File { source, at: 0 }));
        // 0 and 1 are the console.
        self.bios.files.len() as u32 + 1
    }


    fn file_len(&self, source: &Source) -> usize {
        match source {
            Source::Disc(data) => data.len(),
            &Source::Card { slot, entry, .. } => self.cards[slot].len(entry).min(15 * BLOCK),
        }
    }

    fn seek(&mut self, handle: u32, offset: u32, whence: u32) -> u32 {
        let Some(mut file) = self.take_file(handle) else { return u32::MAX };
        let base = if whence == 1 { file.at as i64 } else { 0 };
        file.at = (base + offset as i32 as i64).clamp(0, self.file_len(&file.source) as i64) as usize;
        let at = file.at as u32;
        self.put_file(handle, file);
        at
    }

    /// A file leaves its slot while it is used.
    fn take_file(&mut self, handle: u32) -> Option<File> {
        self.bios.files.get_mut((handle as usize).checked_sub(2)?)?.take()
    }

    fn put_file(&mut self, handle: u32, file: File) {
        self.bios.files[handle as usize - 2] = Some(file);
    }

    /// Where a transfer with a card does not wait, it returns nothing and an
    /// event follows.
    fn finished(&mut self, source: &Source, count: usize) -> u32 {
        if matches!(source, Source::Card { nowait: true, .. }) {
            self.deliver(CARD_SOFTWARE, CARD_DONE);
            0
        } else {
            count as u32
        }
    }

    fn read_file(&mut self, handle: u32, to: u32, count: u32) -> u32 {
        let Some(mut file) = self.take_file(handle) else { return u32::MAX };
        let n = (count as usize).min(self.file_len(&file.source).saturating_sub(file.at));
        let bytes = match &file.source {
            Source::Disc(data) => data[file.at..file.at + n].to_vec(),
            &Source::Card { slot, entry, .. } => self.cards[slot].read_file(entry, file.at, n),
        };
        for (k, &v) in bytes.iter().enumerate() {
            self.store8(to.wrapping_add(k as u32), v);
        }
        file.at += bytes.len();
        let result = self.finished(&file.source, bytes.len());
        self.put_file(handle, file);
        result
    }

    fn write_file(&mut self, handle: u32, from: u32, count: u32) -> u32 {
        let Some(mut file) = self.take_file(handle) else { return u32::MAX };
        let result = match file.source {
            // A disc cannot be written.
            Source::Disc(_) => u32::MAX,
            Source::Card { slot, entry, .. } => {
                let bytes: Vec<u8> =
                    (0..count.min(15 * BLOCK as u32)).map(|k| self.load8(from.wrapping_add(k))).collect();
                let n = self.cards[slot].write_file(entry, file.at, &bytes);
                file.at += n;
                self.finished(&file.source, n)
            }
        };
        self.put_file(handle, file);
        result
    }

    /// `firstfile` and `nextfile`: describe the next file that fits.
    fn next_file(&mut self, to: u32) -> u32 {
        let (slot, pattern, from) = &self.bios.search;
        let card = &self.cards[*slot];
        let Some(entry) = card.search(*from, pattern) else { return 0 };
        let mut record = [0; 40];
        record[..card.name(entry).len()].copy_from_slice(card.name(entry));
        record[20] = 0x50;
        record[24..28].copy_from_slice(&(card.len(entry) as u32).to_le_bytes());
        let sector = (entry + 1) * BLOCK / SECTOR;
        record[32..36].copy_from_slice(&(sector as u32).to_le_bytes());
        self.bios.search.2 = entry + 1;
        for (k, v) in record.into_iter().enumerate() {
            self.store8(to.wrapping_add(k as u32), v);
        }
        to
    }

    /// `_card_read` and `_card_write`: a whole sector, told by events.
    fn card_sector(&mut self, port: u32, sector: u32, memory: u32, write: bool) -> u32 {
        let slot = (port >> 4 & 1) as usize;
        self.bios.card_port = port;
        let sector = sector as usize;
        if sector >= card::SIZE / SECTOR {
            return 0;
        }
        if write {
            // A null pointer is what `_new_card` users pass to clear a sector.
            let bytes: [u8; SECTOR] =
                std::array::from_fn(|k| if memory == 0 { 0 } else { self.load8(memory.wrapping_add(k as u32)) });
            self.cards[slot].write_sector(sector, &bytes);
        } else {
            let bytes = self.cards[slot].read_sector(sector).map(<[u8]>::to_vec).unwrap_or_default();
            for (k, v) in bytes.into_iter().enumerate() {
                self.store8(memory.wrapping_add(k as u32), v);
            }
        }
        self.deliver(CARD_HARDWARE, CARD_DONE);
        self.deliver(CARD_SOFTWARE, CARD_DONE);
        1
    }

    /// `Load` reads an executable and writes its header to `header`.
    fn load_exe(&mut self, path: &[u8], header: u32) -> u32 {
        let path = String::from_utf8_lossy(path).into_owned();
        let Some(exe) = self.cdrom.disc.as_mut().and_then(|d| d.read(&path)) else { return 0 };
        if exe.len() < 0x800 || !exe.starts_with(b"PS-X EXE") {
            return 0;
        }
        let word = |at: usize| u32::from_le_bytes(exe[at..at + 4].try_into().expect("four bytes"));
        for k in 0..15 {
            self.store32(header + 4 * k, word(0x10 + 4 * k as usize));
        }
        let (to, size) = (word(0x18), word(0x1c) as usize);
        for (n, &b) in exe[0x800..].iter().take(size).enumerate() {
            self.store8(to.wrapping_add(n as u32), b);
        }
        1
    }

    /// `Exec` starts a loaded executable.
    fn exec(&mut self, header: u32, a0: u32, a1: u32) {
        let entry = self.load32(header);
        let gp = self.load32(header + 4);
        let stack = self.load32(header + 0x20).wrapping_add(self.load32(header + 0x24));
        if stack != 0 {
            self.cpu.r[29] = stack;
            self.cpu.r[30] = stack;
        }
        (self.cpu.r[4], self.cpu.r[5], self.cpu.r[28]) = (a0, a1, gp);
        self.cpu.pc = entry;
    }

    fn event(&mut self, handle: u32) -> Option<&mut Event> {
        self.bios.events.get_mut(handle.checked_sub(EVENT_HANDLE)? as usize)?.as_mut()
    }

    fn unknown(&mut self, table: u32, function: u32) {
        if self.bios.reported.insert((table, function)) {
            eprintln!("BIOS function {table:X}({function:#04x}) is not implemented");
        }
    }

    /// A jump to one of the three call tables. The function is in `t1`.
    pub(crate) fn bios_call(&mut self, table: u32) {
        let function = self.cpu.r[9];
        let [a0, a1, a2, a3] = [4, 5, 6, 7].map(|n| self.cpu.r[n]);
        self.sync();
        // Where to go back to, which some calls change.
        self.cpu.pc = self.cpu.r[31];
        let result = match (table, function) {
            (0xa0, 0x13) => {
                // setjmp
                let registers = [31, 29, 30, 16, 17, 18, 19, 20, 21, 22, 23, 28];
                for (n, r) in registers.into_iter().enumerate() {
                    self.store32(a0 + 4 * n as u32, self.cpu.r[r]);
                }
                Some(0)
            }
            (0xa0, 0x14) => {
                // longjmp
                let registers = [31, 29, 30, 16, 17, 18, 19, 20, 21, 22, 23, 28];
                for (n, r) in registers.into_iter().enumerate() {
                    self.cpu.r[r] = self.load32(a0 + 4 * n as u32);
                }
                self.cpu.pc = self.cpu.r[31];
                Some(a1)
            }
            (0xa0, 0x0e | 0x0f) => Some((a0 as i32).unsigned_abs()),
            (0xa0, 0x10) => {
                let s = self.string(a0);
                let s = String::from_utf8_lossy(&s);
                let digits: String = s
                    .trim_start()
                    .chars()
                    .enumerate()
                    .take_while(|(n, c)| c.is_ascii_digit() || *n == 0 && *c == '-')
                    .map(|c| c.1)
                    .collect();
                Some(digits.parse::<i64>().unwrap_or(0) as u32)
            }
            (0xa0, 0x15) | (0xa0, 0x16) => {
                let end = a0 + self.string(a0).len() as u32;
                let mut s = self.string(a1);
                if function == 0x16 {
                    s.truncate(a2 as usize);
                }
                self.put_string(end, &s);
                Some(a0)
            }
            (0xa0, 0x17) | (0xa0, 0x18) => {
                let (mut x, mut y) = (self.string(a0), self.string(a1));
                if function == 0x18 {
                    x.truncate(a2 as usize);
                    y.truncate(a2 as usize);
                }
                Some(x.cmp(&y) as i32 as u32)
            }
            (0xa0, 0x19) => {
                let s = self.string(a1);
                self.put_string(a0, &s);
                Some(a0)
            }
            (0xa0, 0x1a) => {
                let mut s = self.string(a1);
                s.resize(a2.min(RAM as u32) as usize, 0);
                for (n, c) in s.into_iter().enumerate() {
                    self.store8(a0 + n as u32, c);
                }
                Some(a0)
            }
            (0xa0, 0x1b) => Some(self.string(a0).len() as u32),
            (0xa0, 0x1c | 0x1e) => {
                let s = self.string(a0);
                Some(s.iter().position(|&c| c == a1 as u8).map_or(0, |n| a0 + n as u32))
            }
            (0xa0, 0x1d | 0x1f) => {
                let s = self.string(a0);
                Some(s.iter().rposition(|&c| c == a1 as u8).map_or(0, |n| a0 + n as u32))
            }
            (0xa0, 0x25) => Some((a0 as u8).to_ascii_uppercase() as u32),
            (0xa0, 0x26) => Some((a0 as u8).to_ascii_lowercase() as u32),
            (0xa0, 0x27) => {
                self.copy(a1, a0, a2);
                Some(a0)
            }
            (0xa0, 0x28) => {
                (0..a1.min(RAM as u32)).for_each(|n| self.store8(a0 + n, 0));
                Some(a0)
            }
            (0xa0, 0x29 | 0x2d) => {
                let differ = (0..a2.min(RAM as u32)).find_map(|n| {
                    let (x, y) = (self.load8(a0 + n), self.load8(a1 + n));
                    (x != y).then(|| (x as i32 - y as i32) as u32)
                });
                Some(differ.unwrap_or(0))
            }
            (0xa0, 0x2a | 0x2c) => {
                self.copy(a0, a1, a2);
                Some(a0)
            }
            (0xa0, 0x2b) => {
                (0..a2.min(RAM as u32)).for_each(|n| self.store8(a0 + n, a1 as u8));
                Some(a0)
            }
            (0xa0, 0x2e) => {
                Some((0..a2.min(RAM as u32)).find(|n| self.load8(a0 + n) == a1 as u8).map_or(0, |n| a0 + n))
            }
            (0xa0, 0x2f) => {
                self.bios.seed = self.bios.seed.wrapping_mul(0x41c6_4e6d).wrapping_add(12345);
                Some(self.bios.seed >> 16 & 0x7fff)
            }
            (0xa0, 0x30) => {
                self.bios.seed = a0;
                None
            }
            (0xa0, 0x33) => Some(self.malloc(a0)),
            (0xa0, 0x34) => {
                self.free(a0);
                None
            }
            (0xa0, 0x37) => {
                let size = a0.saturating_mul(a1);
                let at = self.malloc(size);
                if at != 0 {
                    (0..size).for_each(|n| self.store8(at + n, 0));
                }
                Some(at)
            }
            (0xa0, 0x38) => {
                let old = self.bios.heap.iter().find(|b| b.0 == a0).map_or(0, |b| b.1);
                let at = if a1 == 0 { 0 } else { self.malloc(a1) };
                if at != 0 {
                    self.copy(at, a0, old.min(a1));
                }
                if at != 0 || a1 == 0 {
                    self.free(a0);
                }
                Some(at)
            }
            (0xa0, 0x39) => {
                self.bios.heap = vec![((a0 + 7) & !7, a1 & !7, false)];
                None
            }
            (0xa0, 0x3c) | (0xb0, 0x3d) => {
                self.print(a0 as u8);
                Some(a0)
            }
            (0xa0, 0x3e) | (0xb0, 0x3f) => {
                for c in self.string(a0) {
                    self.print(c);
                }
                None
            }
            (0xa0, 0x3f) => {
                self.printf();
                None
            }
            (0xa0, 0x42) => {
                let path = self.string(a0);
                Some(self.load_exe(&path, a1))
            }
            (0xa0, 0x43) => {
                self.exec(a0, a1, a2);
                None
            }
            // SetMemSize, which only records what the program says it has.
            (0xa0, 0x9f) => {
                self.store32(0x60, a0);
                None
            }
            // Flushing the cache, and passing commands to the GPU.
            (0xa0, 0x44) => None,
            (0xa0, 0x49) => {
                self.gpu.gp0(a0);
                None
            }
            (0xa0, 0x70 | 0x71 | 0x72 | 0x96 | 0x97 | 0x99) => Some(0),
            (0xb0, 0x00) => Some(0x8000_e000),
            (0xb0, 0x02) => {
                // SetTimer
                let n = (a0 & 3) as usize;
                if n < 3 {
                    self.io.timers[n].target = a1 & 0xffff;
                    let mut mode = if a2 & 0x1000 != 0 { 0x58 } else { 0x48 };
                    if a2 & 1 != 0 {
                        mode |= 0x100;
                    }
                    self.io.timers[n].mode = mode;
                }
                Some(1)
            }
            (0xb0, 0x03) => Some(self.io.timers.get((a0 & 3) as usize).map_or(0, |t| t.count)),
            (0xb0, 0x04 | 0x05) => {
                let bit = if a0 & 3 == 3 { io::VBLANK } else { io::TIMER0 << (a0 & 3) };
                if function == 0x04 {
                    self.io.mask |= bit;
                } else {
                    self.io.mask &= !bit;
                }
                Some(1)
            }
            (0xb0, 0x06) => {
                if let Some(t) = self.io.timers.get_mut((a0 & 3) as usize) {
                    t.count = 0;
                }
                Some(1)
            }
            // Also from interrupt handlers, which is where libraries post that a
            // transfer finished.
            (0xb0, 0x07) => {
                self.deliver(a0, a1);
                None
            }
            (0xb0, 0x08) => {
                let e = Event { class: a0, spec: a1, mode: a2, handler: a3, ..Event::default() };
                let free = self.bios.events.iter().position(Option::is_none);
                let n = free.unwrap_or(self.bios.events.len());
                if free.is_none() {
                    self.bios.events.push(None);
                }
                self.bios.events[n] = Some(e);
                Some(EVENT_HANDLE + n as u32)
            }
            (0xb0, 0x09) => {
                if let Some(e) = self.bios.events.get_mut(a0.wrapping_sub(EVENT_HANDLE) as usize) {
                    *e = None;
                }
                Some(1)
            }
            // WaitEvent: call again until it happened.
            (0xb0, 0x0a) => match self.event(a0) {
                Some(e) if e.enabled && !e.ready => {
                    self.cpu.pc = 0x8000_00b0;
                    self.cpu.budget -= 64;
                    if self.cpu.budget < 0 {
                        self.tick();
                    }
                    None
                }
                Some(e) => {
                    e.ready = false;
                    Some(1)
                }
                None => Some(0),
            },
            (0xb0, 0x0b) => Some(self.event(a0).map_or(0, |e| std::mem::take(&mut e.ready) as u32)),
            (0xb0, 0x0c | 0x0d) => {
                if let Some(e) = self.event(a0) {
                    e.enabled = function == 0x0c;
                    e.ready = false;
                }
                Some(1)
            }
            (0xb0, 0x12) => {
                self.bios.pads = [a0, a2];
                Some(1)
            }
            (0xb0, 0x13) => {
                self.bios.polling = true;
                self.io.mask |= io::VBLANK;
                self.expire();
                Some(1)
            }
            (0xb0, 0x14) => {
                self.bios.polling = false;
                None
            }
            (0xb0, 0x15) => {
                // PAD_init
                self.bios.buttons_at = a1;
                self.io.mask |= io::VBLANK;
                self.expire();
                Some(2)
            }
            (0xb0, 0x16) => Some(self.both_pads()),
            (0xb0, 0x17) => {
                // ReturnFromException
                self.cpu.pc = EXCEPTION_DONE;
                None
            }
            (0xb0, 0x18) => {
                self.bios.hook = 0;
                None
            }
            (0xb0, 0x19) => {
                self.bios.hook = a0;
                None
            }
            (0xb0, 0x20) => {
                for e in self.bios.events.iter_mut().flatten() {
                    if e.class == a0 && e.spec == a1 && e.mode != CALLBACK {
                        e.ready = false;
                    }
                }
                None
            }
            (0xb0, 0x32) => {
                let path = self.string(a0);
                Some(self.open(&path, a1))
            }
            (0xb0, 0x33) => Some(self.seek(a0, a1, a2)),
            (0xb0, 0x34) => Some(self.read_file(a0, a1, a2)),
            (0xb0, 0x35) if a0 == 1 => {
                for n in 0..a2.min(4096) {
                    let c = self.load8(a1 + n);
                    self.print(c);
                }
                Some(a2)
            }
            (0xb0, 0x35) => Some(self.write_file(a0, a1, a2)),
            (0xb0, 0x36) => {
                if let Some(f) = self.bios.files.get_mut((a0 as usize).wrapping_sub(2)) {
                    *f = None;
                }
                Some(a0)
            }
            // format, firstfile, nextfile, rename and erase.
            (0xb0, 0x41) => {
                let path = self.string(a0);
                Some(card_path(&path).map_or(0, |(slot, _)| {
                    self.cards[slot].format();
                    1
                }))
            }
            (0xb0, 0x42) => {
                let path = self.string(a0);
                Some(card_path(&path).map_or(0, |(slot, pattern)| {
                    // No name at all means every file.
                    let pattern = if pattern.is_empty() { b"*" } else { pattern };
                    self.bios.search = (slot, pattern.to_vec(), 0);
                    self.next_file(a1)
                }))
            }
            (0xb0, 0x43) => Some(self.next_file(a0)),
            (0xb0, 0x44) => {
                let (from, to) = (self.string(a0), self.string(a1));
                let done = match (card_path(&from), card_path(&to)) {
                    (Some((slot, from)), Some((_, to))) => self.cards[slot].rename(from, to),
                    _ => false,
                };
                Some(done as u32)
            }
            (0xb0, 0x45) => {
                let path = self.string(a0);
                Some(card_path(&path).is_some_and(|(slot, name)| self.cards[slot].delete(name)) as u32)
            }
            // InitCARD, StartCARD, StopCARD and `_new_card`: nothing to do.
            (0xb0, 0x4a..=0x4c | 0x50) => Some(0),
            (0xb0, 0x4e) => Some(self.card_sector(a0, a1, a2, true)),
            (0xb0, 0x4f) => Some(self.card_sector(a0, a1, a2, false)),
            // `_card_info` and `_card_load`: the card is there and well.
            (0xa0, 0xab | 0xac) => {
                self.bios.card_port = a0;
                self.deliver(CARD_SOFTWARE, CARD_DONE);
                Some(1)
            }
            // Errors: there are none.
            (0xb0, 0x54 | 0x55) => Some(0),
            (0xb0, 0x58) => Some(self.bios.card_port),
            // `_card_status` and `_card_wait`: ready.
            (0xb0, 0x5c | 0x5d) => Some(1),
            // The tables themselves, for patches that have no effect here.
            (0xb0, 0x56 | 0x57) => Some(0x8000_c000),
            (0xb0, 0x5b) | (0xc0, 0x0a) => Some(0),
            (0xc0, 0x02 | 0x03) => Some(0),
            _ => {
                self.unknown(table, function);
                Some(0)
            }
        };
        if let Some(v) = result {
            self.cpu.r[2] = v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lift_runtime::abi::Program;
    use lift_runtime::{Config, Host};

    fn call(p: &mut Ps1, table: u32, function: u32, arguments: [u32; 3]) -> u32 {
        p.cpu.r[9] = function;
        p.cpu.r[4..7].copy_from_slice(&arguments);
        p.bios_call(table);
        p.cpu.r[2]
    }

    #[test]
    fn saves_to_a_memory_card() {
        let mut config = Config::parse(["--headless".to_string()]).unwrap();
        config.save = Some(std::env::temp_dir().join(format!("binlift-card-{}.sav", std::process::id())));
        let file = config.save.clone().unwrap();
        let host = Host::open(config, crate::CONTROLLER, crate::WIDTH, crate::HEIGHT).unwrap();
        let mut p = Ps1::new(Program { entry: 0, functions: &[], data: vec![] }, host, None);

        let (path, pattern, data, back, found) = (0x8001_0000, 0x8001_0100, 0x8001_0200, 0x8001_0300, 0x8001_0400);
        p.put_string(path, b"bu00:BASLUS-00001SAVE");
        p.put_string(pattern, b"bu00:*");
        p.put_string(data, b"progress");
        assert_eq!(call(&mut p, 0xb0, 0x32, [path, 1, 0]), u32::MAX, "not there yet");
        let handle = call(&mut p, 0xb0, 0x32, [path, 0x0001_0202, 0]);
        assert_eq!(call(&mut p, 0xb0, 0x35, [handle, data, 128]), 128);
        assert_eq!(call(&mut p, 0xb0, 0x33, [handle, 0, 0]), 0);
        assert_eq!(call(&mut p, 0xb0, 0x34, [handle, back, 128]), 128);
        assert_eq!(p.string(back), b"progress");
        assert_eq!(call(&mut p, 0xb0, 0x36, [handle, 0, 0]), handle);
        assert_eq!(call(&mut p, 0xb0, 0x42, [pattern, found, 0]), found);
        assert_eq!(p.string(found), b"BASLUS-00001SAVE");
        assert_eq!(call(&mut p, 0xb0, 0x43, [found, 0, 0]), 0);

        p.stop = true;
        p.run();
        let saved = std::fs::read(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(saved.len(), card::SIZE);
        assert_eq!(&saved[BLOCK..BLOCK + 8], b"progress");
    }
}