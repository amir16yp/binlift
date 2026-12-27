//! The calls of the kernel: threads, semaphores, alarms, interrupt handlers,
//! and the table of calls that programs search for and add to.
//!
//! Numbers are those of `syscallnr.h` of ps2sdk. Negative numbers are the
//! variants for interrupt handlers, which do the same here: no thread is
//! switched while a handler runs.
//!
//! A thread is switched by exchanging the registers. Lifted code looks at the
//! program counter after every call of the kernel and every tick, so it leaves
//! the functions it is in by itself.

use crate::hw::{DMAC_CHANNELS, HBLANK};
use crate::machine::{Machine, RAM};
use crate::tlb::Entry;
use lift_mips::r5900::State;

/// Where the table of calls is in the memory of the kernel, and its entries.
const TABLE: u32 = 0x8001_5000;
const ENTRIES: u32 = 256;
/// Where a thread returns to when its function does.
pub(crate) const THREAD_EXIT: u32 = 0xffff_fd00;
/// The number that stands for the processor's own timer among the alarms.
const CPU_TIMER: u32 = u32::MAX;
/// Frames that all threads may be waiting before giving up.
const PATIENCE: u64 = 600;

const RUN: u32 = 1;
const READY: u32 = 2;
const WAIT: u32 = 4;
const SUSPEND: u32 = 8;
const DORMANT: u32 = 16;

#[derive(Clone, Copy, PartialEq)]
enum Wait {
    Sleep,
    Semaphore(u32),
}

#[derive(Default)]
struct Thread {
    entry: u32,
    stack: u32,
    stack_size: u32,
    gp: u32,
    attr: u32,
    option: u32,
    initial_priority: u32,
    priority: u32,
    /// Threads of one priority run in the order of these.
    order: u64,
    dormant: bool,
    suspended: bool,
    waiting: Option<Wait>,
    wakeups: u32,
    /// Its registers while another thread runs.
    context: State,
}

impl Thread {
    fn runnable(&self) -> bool {
        !self.dormant && !self.suspended && self.waiting.is_none()
    }
}

#[derive(Clone, Copy)]
struct Semaphore {
    count: i32,
    max: i32,
    initial: i32,
    attr: u32,
    option: u32,
}

pub(crate) struct Handler {
    /// An interrupt cause, or the number of a DMA channel plus 32.
    pub source: u32,
    pub id: u32,
    pub function: u32,
    pub arg: u32,
    pub enabled: bool,
}

pub(crate) struct Alarm {
    pub id: u32,
    /// In cycles since the start.
    pub at: u64,
    pub ticks: u32,
    pub function: u32,
    pub arg: u32,
}

pub(crate) struct Kernel {
    /// By number; there is no thread 0.
    threads: Vec<Option<Thread>>,
    current: usize,
    order: u64,
    semaphores: Vec<Option<Semaphore>>,
    pub handlers: Vec<Handler>,
    pub alarms: Vec<Alarm>,
    ids: u32,
    /// Where `SetVSyncFlag` asked for a flag and the graphics status.
    pub vsync_flag: Option<(u32, u32)>,
    heap_end: u32,
    imr: u32,
    osd: u32,
    memory_mode: u32,
    /// What SetCPUTimerHandler gave.
    timer: u32,
}

impl Kernel {
    pub fn new() -> Kernel {
        let main = Thread { initial_priority: 1, priority: 1, ..Thread::default() };
        Kernel {
            threads: vec![None, Some(main)],
            current: 1,
            order: 0,
            semaphores: vec![],
            handlers: vec![],
            alarms: vec![],
            ids: 0,
            vsync_flag: None,
            heap_end: RAM as u32 - 0x1_0000,
            imr: 0x7f00,
            osd: 0,
            memory_mode: 0,
            timer: 0,
        }
    }

    /// Where each thread is and what it waits for, for diagnostics.
    pub fn describe(&self, pc: u32) -> Vec<String> {
        let all = self.threads.iter().enumerate().filter_map(|(n, t)| Some((n, t.as_ref()?)));
        all.map(|(n, t)| {
            let (at, ra) = if n == self.current { (pc, 0) } else { (t.context.pc, t.context.r[31] as u32) };
            let wait = match t.waiting {
                _ if t.dormant => "dormant".into(),
                Some(Wait::Sleep) => "sleeping".into(),
                Some(Wait::Semaphore(s)) => format!("waiting for semaphore {s}"),
                None => "ready".into(),
            };
            format!("thread {n}, priority {}: {wait} at {at:#010x}, ra {ra:#010x}", t.priority)
        })
        .collect()
    }

    fn next_id(&mut self) -> u32 {
        self.ids += 1;
        self.ids
    }

    fn next_order(&mut self) -> u64 {
        self.order += 1;
        self.order
    }

    /// The number of a thread, where 0 stands for the running one.
    fn thread_id(&self, id: u32) -> usize {
        if id == 0 {
            self.current
        } else {
            id as usize
        }
    }

    fn thread(&mut self, id: u32) -> Option<&mut Thread> {
        let id = self.thread_id(id);
        self.threads.get_mut(id)?.as_mut()
    }

    /// The thread that should be running.
    fn best(&self) -> Option<usize> {
        let ready = self.threads.iter().enumerate().filter_map(|(n, t)| Some((n, t.as_ref()?)));
        ready.filter(|(_, t)| t.runnable()).min_by_key(|(_, t)| (t.priority, t.order)).map(|(n, _)| n)
    }

    /// End a wait, with the result its call is to give if not what it was.
    fn wake(&mut self, id: usize, result: Option<i32>) {
        let order = self.next_order();
        if let Some(t) = self.threads[id].as_mut() {
            (t.waiting, t.order) = (None, order);
            if let Some(result) = result {
                t.context.r[2] = result as i64 as u64;
            }
        }
    }

    fn waiters(&self, semaphore: u32) -> impl Iterator<Item = (usize, &Thread)> {
        let all = self.threads.iter().enumerate().filter_map(|(n, t)| Some((n, t.as_ref()?)));
        all.filter(move |(_, t)| t.waiting == Some(Wait::Semaphore(semaphore)))
    }

    fn signal(&mut self, id: u32) -> i32 {
        let Some(Some(s)) = self.semaphores.get(id as usize).copied() else { return -1 };
        match self.waiters(id).min_by_key(|(_, t)| (t.priority, t.order)).map(|(n, _)| n) {
            Some(n) => self.wake(n, None),
            None => self.semaphores[id as usize] = Some(Semaphore { count: (s.count + 1).min(s.max.max(1)), ..s }),
        }
        id as i32
    }

    /// Take from a semaphore if it has something.
    fn take(&mut self, id: u32) -> Option<bool> {
        let s = self.semaphores.get_mut(id as usize)?.as_mut()?;
        let free = s.count > 0;
        s.count -= free as i32;
        Some(free)
    }

    fn delete_semaphore(&mut self, id: u32) -> i32 {
        if self.semaphores.get_mut(id as usize).and_then(Option::take).is_none() {
            return -1;
        }
        let waiting: Vec<usize> = self.waiters(id).map(|(n, _)| n).collect();
        for n in waiting {
            self.wake(n, Some(-1));
        }
        id as i32
    }
}

impl Machine {
    /// A `syscall` instruction. `$v1` says which call of the kernel.
    pub fn syscall(&mut self) {
        let number = (self.cpu.r[3] as i32).unsigned_abs();
        let [a, b, c, d] = [4, 5, 6, 7].map(|r| self.cpu.r[r] as u32);
        let result: i32 = match number {
            // ResetEE, SetGsCrt, resuming after an interrupt.
            0x01..=0x03 | 0x05 | 0x08 | 0x09 => 0,
            // Exit and ExecOSD.
            0x04 | 0x7b => return self.halt(),
            // LoadExecPS2: another program from the disc.
            0x06 => return self.load_exec(a),
            // ExecPS2: entry, gp, argc, argv.
            0x07 => {
                self.cpu.pc = a;
                self.cpu.r[28] = b as i32 as u64;
                self.cpu.r[4] = c as u64;
                self.cpu.r[5] = d as i32 as u64;
                return self.expire();
            }
            // Handlers of interrupts from the second processor, which never come.
            0x0a => self.kernel.next_id() as i32,
            0x0b | 0x0c => 0,
            // Handlers of exceptions, which are not raised.
            0x0d..=0x0f => 0,
            // AddIntcHandler and AddDmacHandler: cause, handler, next, argument.
            0x10 | 0x12 => {
                let source = if number == 0x10 { a } else { 32 + a };
                let id = self.kernel.next_id();
                self.kernel.handlers.push(Handler { source, id, function: b, arg: d, enabled: true });
                id as i32
            }
            0x11 | 0x13 => {
                let source = if number == 0x11 { a } else { 32 + a };
                self.kernel.handlers.retain(|h| h.source != source || h.id != b);
                0
            }
            // Enabling and disabling causes and channels.
            0x14 | 0x1a => self.hw.enable_interrupt(a, true),
            0x15 | 0x1b => self.hw.enable_interrupt(a, false),
            0x16 | 0x1c => self.hw.enable_dma_interrupt(a % DMAC_CHANNELS, true),
            0x17 | 0x1d => self.hw.enable_dma_interrupt(a % DMAC_CHANNELS, false),
            // SetAlarm: lines to wait, handler, argument.
            0x18 | 0x1e | 0xfc | 0xfd => {
                self.sync();
                let id = self.kernel.next_id();
                let ticks = a & 0xffff;
                let at = self.now + ticks.max(1) as u64 * HBLANK;
                self.kernel.alarms.push(Alarm { id, at, ticks, function: b, arg: c });
                id as i32
            }
            0x19 | 0x1f | 0xfe | 0xff => {
                let before = self.kernel.alarms.len();
                self.kernel.alarms.retain(|x| x.id != a);
                if self.kernel.alarms.len() < before {
                    0
                } else {
                    -1
                }
            }
            0x20..=0x3a => self.thread_call(number, a, b),
            // There is no thread 0x3b to join.
            0x3b => -1,
            // SetupThread: gp, stack or -1, its size.
            0x3c => {
                let top = if b == !0 { RAM as u32 - 0x1000 } else { b.wrapping_add(c) };
                if let Some(t) = self.kernel.thread(0) {
                    (t.gp, t.stack, t.stack_size) = (a, top.wrapping_sub(c), c);
                }
                (top & !15) as i32
            }
            // SetupHeap: start, size or -1.
            0x3d => {
                self.kernel.heap_end = if b == !0 { RAM as u32 - 0x2_0000 } else { a.wrapping_add(b) };
                self.kernel.heap_end as i32
            }
            0x3e => self.kernel.heap_end as i32,
            0x40..=0x49 => self.semaphore_call(number, a, b),
            // The settings of the console, and the old and new forms of them.
            0x4a => {
                self.kernel.osd = self.load32(a);
                0
            }
            0x4b => {
                let osd = self.kernel.osd;
                self.store32(a, osd);
                0
            }
            // Where the picture is on the screen.
            0x4c..=0x4f | 0x80 => 0,
            // The caches and the scratchpad are always as if set up.
            0x59 | 0x60..=0x62 | 0x64 | 0x66 | 0x68 | 0x6a | 0x82 => 0,
            // Event flags, which the kernel of the console does not have either.
            0x50..=0x53 => 0,
            // PutTLBEntry: mask, high, two pages.
            0x55 => self.tlb.write_random(Entry { mask: a, high: b, low: [c, d] }) as i32,
            // SetTLBEntry: the same after an index.
            0x56 => {
                let last = self.cpu.r[8] as u32;
                self.tlb.write(a as usize, Entry { mask: b, high: c, low: [d, last] });
                a as i32
            }
            // GetTLBEntry: index, where the four words go.
            0x57 => match self.tlb.read(a as usize) {
                Some(e) => {
                    for (at, v) in [(b, e.mask), (c, e.high), (d, e.low[0]), (self.cpu.r[8] as u32, e.low[1])] {
                        self.store32(at, v);
                    }
                    a as i32
                }
                None => -1,
            },
            // ProbeTLBEntry: the high word, where the others go.
            0x58 => match self.tlb.probe(a) {
                Some(n) => {
                    let e = self.tlb.read(n).unwrap_or_default();
                    for (at, v) in [(b, e.mask), (c, e.low[0]), (d, e.low[1])] {
                        self.store32(at, v);
                    }
                    n as i32
                }
                None => -1,
            },
            // Enable and disable one handler: its cause or channel, its number.
            0x5c..=0x5f => {
                let source = if number < 0x5e { a } else { 32 + a };
                let found = self.kernel.handlers.iter_mut().find(|h| h.source == source && h.id == b);
                found.map_or(-1, |h| {
                    h.enabled = number % 2 == 0;
                    0
                })
            }
            // SetCPUTimerHandler and SetCPUTimer: the cycles until it calls.
            0x6c => std::mem::replace(&mut self.kernel.timer, a) as i32,
            0x6d => {
                self.sync();
                self.kernel.alarms.retain(|x| x.id != CPU_TIMER);
                let (at, function) = (self.now + a as u64, self.kernel.timer);
                if a != 0 && function != 0 {
                    self.kernel.alarms.push(Alarm { id: CPU_TIMER, at, ticks: 0, function, arg: 0 });
                }
                0
            }
            // Copy: to, from, bytes. Programs put their own patches in place with it.
            0x5a => {
                for n in 0..c.min(RAM as u32) {
                    let v = self.load8(b.wrapping_add(n));
                    self.store8(a.wrapping_add(n), v);
                }
                0
            }
            // GetEntryAddress
            0x5b => self.load32(TABLE + 4 * (a % ENTRIES)) as i32,
            0x63 | 0x67 => self.mfc0(a) as i32,
            0x6b | 0x72 | 0x75 | 0x7c => 0,
            // SetOsdConfigParam2 and GetOsdConfigParam2: nothing is kept.
            0x6e => 0,
            0x6f => {
                for n in 0..b.min(128) {
                    self.store8(a.wrapping_add(n), 0);
                }
                0
            }
            0x70 => self.kernel.imr as i32,
            0x71 => std::mem::replace(&mut self.kernel.imr, a) as i32,
            0x73 => {
                self.kernel.vsync_flag = (a != 0).then_some((a, b));
                0
            }
            0x74 => {
                if a < ENTRIES {
                    self.store32(TABLE + 4 * a, b);
                }
                0
            }
            // How a transfer to the second processor is getting on: all are done.
            0x76 => -1,
            0x77 => {
                self.sif_send(a, b);
                1
            }
            0x78 => 0,
            // The registers of the link. Those with the top bit are software's.
            0x79 => {
                self.set_sif_register(a, b);
                0
            }
            0x7a => self.sif_register(a) as i32,
            // PSMode, and MachineType.
            0x7d | 0x7e => 0,
            0x7f => RAM as i32,
            // FindAddress: the first word between two addresses with a value.
            0x83 => {
                let words = b.saturating_sub(a).min(RAM as u32) / 4;
                (0..words).map(|n| a + 4 * n).find(|&at| self.load32(at) == c).unwrap_or(0) as i32
            }
            0x85 => std::mem::replace(&mut self.kernel.memory_mode, a) as i32,
            0x86 => self.kernel.memory_mode as i32,
            0x87 => 0,
            _ => return self.own_call(number),
        };
        self.cpu.r[2] = result as i64 as u64;
        self.expire();
        self.schedule();
    }

    /// Replace the program by another of the disc. Threads and handlers go.
    fn load_exec(&mut self, path: u32) {
        let path: String =
            (0..256).map(|n| self.load8(path.wrapping_add(n))).take_while(|&c| c != 0).map(|c| c as char).collect();
        let elf = self.iop.disc.as_mut().and_then(|d| d.read(&path));
        let word =
            |b: &[u8], at: usize| b.get(at..at + 4).map(|w| u32::from_le_bytes(w.try_into().expect("four bytes")));
        let entry = elf.as_deref().filter(|b| b.starts_with(b"\x7fELF")).and_then(|b| {
            let (headers, count) = (word(b, 28)? as usize, word(b, 44)? & 0xffff);
            for header in (0..count as usize).map(|n| headers + 32 * n).filter(|&h| word(b, h) == Some(1)) {
                let [from, to, size, all] = [4, 8, 16, 20].map(|k| word(b, header + k));
                let (from, to, size) = (from? as usize, to?, size? as usize);
                let memory = self.memory(to, all?.max(size as u32) as usize)?;
                memory.fill(0);
                memory[..size].copy_from_slice(b.get(from..from + size)?);
            }
            word(b, 24)
        });
        let Some(entry) = entry else { return self.crash(&format!("cannot load the program {path}")) };
        self.kernel = Kernel::new();
        self.cpu.pc = entry;
        self.expire();
    }

    /// A call that the program added to the table, or one that is missing.
    fn own_call(&mut self, number: u32) {
        let function = if number < ENTRIES { self.load32(TABLE + 4 * number) } else { 0 };
        if function == 0 {
            self.report(format!("kernel call {number:#x}"));
            self.cpu.r[2] = -1i64 as u64;
        } else {
            let args = [4, 5, 6].map(|r| self.cpu.r[r] as u32);
            self.cpu.r[2] = self.call(function, args);
        }
        self.expire();
    }

    fn thread_call(&mut self, number: u32, a: u32, b: u32) -> i32 {
        match number {
            // CreateThread
            0x20 => {
                let [entry, stack, stack_size, gp, priority] =
                    [4, 8, 12, 16, 20].map(|n| self.load32(a.wrapping_add(n)));
                let [attr, option] = [28, 32].map(|n| self.load32(a.wrapping_add(n)));
                let thread = Thread {
                    entry,
                    stack,
                    stack_size,
                    gp,
                    attr,
                    option,
                    initial_priority: priority,
                    priority,
                    dormant: true,
                    ..Thread::default()
                };
                let threads = &mut self.kernel.threads;
                let free = threads.iter().skip(1).position(Option::is_none).map(|n| n + 1);
                let id = free.unwrap_or(threads.len());
                if id == threads.len() {
                    threads.push(None);
                }
                threads[id] = Some(thread);
                id as i32
            }
            // DeleteThread
            0x21 => {
                let id = a as usize;
                match self.kernel.threads.get(id) {
                    Some(Some(t)) if t.dormant && id != self.kernel.current => {
                        self.kernel.threads[id] = None;
                        a as i32
                    }
                    _ => -1,
                }
            }
            // StartThread: number, argument.
            0x22 => {
                let order = self.kernel.next_order();
                let Some(t) = self.kernel.thread(a).filter(|t| t.dormant) else { return -1 };
                let mut context = State::default();
                context.pc = t.entry;
                context.r[4] = b as i32 as u64;
                context.r[28] = t.gp as i32 as u64;
                context.r[29] = (t.stack.wrapping_add(t.stack_size).wrapping_sub(16) & !15) as i32 as u64;
                context.r[31] = THREAD_EXIT as i32 as u64;
                t.context = context;
                (t.priority, t.order, t.dormant) = (t.initial_priority, order, false);
                (t.suspended, t.waiting, t.wakeups) = (false, None, 0);
                a as i32
            }
            // ExitThread and ExitDeleteThread
            0x23 | 0x24 => {
                self.exit_thread(number == 0x24);
                0
            }
            // TerminateThread
            0x25 | 0x26 => match self.kernel.thread(a) {
                Some(t) if !t.dormant => {
                    (t.dormant, t.waiting) = (true, None);
                    a as i32
                }
                _ => -1,
            },
            // Disabling and enabling the switching of threads.
            0x27 | 0x28 => 0,
            // ChangeThreadPriority gives the old one.
            0x29 | 0x2a => {
                let order = self.kernel.next_order();
                match self.kernel.thread(a) {
                    Some(t) => {
                        t.order = order;
                        std::mem::replace(&mut t.priority, b) as i32
                    }
                    None => -1,
                }
            }
            // RotateThreadReadyQueue: the first of a priority goes last.
            0x2b | 0x2c => {
                let order = self.kernel.next_order();
                let first = self
                    .kernel
                    .threads
                    .iter_mut()
                    .flatten()
                    .filter(|t| t.runnable() && t.priority == a)
                    .min_by_key(|t| t.order);
                if let Some(t) = first {
                    t.order = order;
                }
                a as i32
            }
            // ReleaseWaitThread
            0x2d | 0x2e => {
                if self.kernel.thread(a).is_some_and(|t| t.waiting.is_some()) {
                    let id = self.kernel.thread_id(a);
                    self.kernel.wake(id, Some(-1));
                    a as i32
                } else {
                    -1
                }
            }
            // GetThreadId
            0x2f => self.kernel.current as i32,
            // ReferThreadStatus: number, where to describe it.
            0x30 | 0x31 => self.thread_status(a, b),
            // SleepThread
            0x32 => {
                let current = self.kernel.current as i32;
                if let Some(t) = self.kernel.thread(0) {
                    if t.wakeups > 0 {
                        t.wakeups -= 1;
                    } else {
                        t.waiting = Some(Wait::Sleep);
                    }
                }
                current
            }
            // WakeupThread
            0x33 | 0x34 => {
                let id = self.kernel.thread_id(a);
                let Some(t) = self.kernel.thread(a).filter(|t| !t.dormant) else { return -1 };
                if t.waiting == Some(Wait::Sleep) {
                    self.kernel.wake(id, None);
                } else {
                    t.wakeups += 1;
                }
                a as i32
            }
            // CancelWakeupThread gives how many there were.
            0x35 | 0x36 => self.kernel.thread(a).map_or(-1, |t| std::mem::take(&mut t.wakeups) as i32),
            // SuspendThread and ResumeThread
            0x37..=0x3a => self.kernel.thread(a).map_or(-1, |t| {
                t.suspended = number < 0x39;
                a as i32
            }),
            _ => {
                self.report(format!("kernel call {number:#x}"));
                -1
            }
        }
    }

    fn thread_status(&mut self, a: u32, to: u32) -> i32 {
        let id = self.kernel.thread_id(a);
        let running = id == self.kernel.current;
        let Some(t) = self.kernel.thread(a) else { return -1 };
        let status = match (t.dormant, t.waiting.is_some(), t.suspended) {
            (true, ..) => DORMANT,
            (_, true, true) => WAIT | SUSPEND,
            (_, true, _) => WAIT,
            (_, _, true) => SUSPEND,
            _ if running => RUN,
            _ => READY,
        };
        let (kind, on) = match t.waiting {
            Some(Wait::Sleep) => (1, 0),
            Some(Wait::Semaphore(s)) => (2, s),
            None => (0, 0),
        };
        let fields = [
            status,
            t.entry,
            t.stack,
            t.stack_size,
            t.gp,
            t.initial_priority,
            t.priority,
            t.attr,
            t.option,
            kind,
            on,
            t.wakeups,
        ];
        if to != 0 {
            for (n, v) in fields.into_iter().enumerate() {
                self.store32(to.wrapping_add(4 * n as u32), v);
            }
        }
        status as i32
    }

    fn semaphore_call(&mut self, number: u32, a: u32, b: u32) -> i32 {
        match number {
            // CreateSema: the structure has the counts from its second word.
            0x40 => {
                let [max, initial, _, attr, option] = [4, 8, 12, 16, 20].map(|n| self.load32(a.wrapping_add(n)));
                let (max, initial) = (max as i32, initial as i32);
                let semaphores = &mut self.kernel.semaphores;
                let id = semaphores.iter().position(Option::is_none).unwrap_or(semaphores.len());
                if id == semaphores.len() {
                    semaphores.push(None);
                }
                semaphores[id] = Some(Semaphore { count: initial, max, initial, attr, option });
                id as i32
            }
            0x41 | 0x49 => self.kernel.delete_semaphore(a),
            0x42 | 0x43 => self.kernel.signal(a),
            // WaitSema
            0x44 => match self.kernel.take(a) {
                Some(true) => a as i32,
                Some(false) if !self.in_interrupt => {
                    if let Some(t) = self.kernel.thread(0) {
                        t.waiting = Some(Wait::Semaphore(a));
                    }
                    a as i32
                }
                _ => -1,
            },
            // PollSema
            0x45 | 0x46 => match self.kernel.take(a) {
                Some(true) => a as i32,
                _ => -1,
            },
            // ReferSemaStatus
            _ => {
                let Some(Some(s)) = self.kernel.semaphores.get(a as usize).copied() else { return -1 };
                let waiting = self.kernel.waiters(a).count() as u32;
                let fields = [s.count as u32, s.max as u32, s.initial as u32, waiting, s.attr, s.option];
                for (n, v) in fields.into_iter().enumerate() {
                    self.store32(b.wrapping_add(4 * n as u32), v);
                }
                a as i32
            }
        }
    }

    pub(crate) fn exit_thread(&mut self, delete: bool) {
        let current = self.kernel.current;
        if delete {
            self.kernel.threads[current] = None;
        } else if let Some(t) = self.kernel.threads[current].as_mut() {
            t.dormant = true;
        }
    }

    /// Run the thread that should be running, letting time and interrupts
    /// pass while all of them wait.
    pub(crate) fn schedule(&mut self) {
        if self.in_interrupt || self.stop {
            return;
        }
        let deadline = self.host.frame + PATIENCE;
        let next = loop {
            if let Some(next) = self.kernel.best() {
                break next;
            }
            if self.host.frame >= deadline {
                return self.crash("every thread is waiting, and nothing wakes one");
            }
            self.idle();
            if self.stop {
                return self.halt();
            }
        };
        let current = self.kernel.current;
        if next == current {
            return;
        }
        let Some(thread) = self.kernel.threads[next].as_mut() else { return };
        let mut context = std::mem::take(&mut thread.context);
        // What belongs to the host and to the machine stays.
        (context.budget, context.depth, context.vumem) = (self.cpu.budget, self.cpu.depth, self.cpu.vumem);
        let old = std::mem::replace(&mut self.cpu, context);
        if let Some(t) = self.kernel.threads[current].as_mut() {
            t.context = old;
        }
        self.kernel.current = next;
    }
}
