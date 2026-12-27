//! The libraries of the IOP's boot ROM, provided here because programs have no
//! copy of them: interrupts and the switching of threads (`intrman`), loading
//! modules, heaps, vertical blanks, DMA channels and the security chip. Sony's
//! thread manager runs on top, lifted, so `intrman` keeps its layout of saved
//! registers. Numbers and layouts are those of ps2sdk.

use super::hw::{CH_SIF1, IRQ_DMA, IRQ_EVBLANK, IRQ_VBLANK};
use super::{Sub, BOOT, IDLE, MODULE_DONE, RETURN};
use std::collections::HashMap;

/// Errors of the kernel.
const ILLEGAL_INTRCODE: i32 = -101;
const CPU_DISABLED: i32 = -102;
const NOT_ENABLED: i32 = -103;
const HANDLER_FOUND: i32 = -104;
const HANDLER_NOT_FOUND: i32 = -105;
const NO_MODULE: i32 = -202;

/// Where handlers of interrupts run, and the size of a saved set of registers.
const INTERRUPT_STACK: (u32, u32) = (0x8000, 0x9000);
const FRAME: u32 = 0x98;
/// Where the arguments of modules are put.
const ARGUMENTS: u32 = 0x7000;

/// Types of a saved set of registers.
const BY_INTERRUPT: u32 = 0xffff_fffe;
const BY_SWITCH: u32 = 0xf0ff_000c;

#[derive(Default)]
pub(super) struct Kernel {
    /// Interrupt handlers by number: function and argument.
    handlers: HashMap<u32, (u32, u32)>,
    /// Whether interrupts are let through by the controller.
    pub control: u32,
    pub in_interrupt: bool,
    /// The thread manager's two callbacks.
    switch: u32,
    preempt: u32,
    /// Modules whose entries have been called: those that are in memory, as far
    /// as programs can tell.
    started: std::collections::HashSet<usize>,
    /// What waits for the start to be over, by priority.
    callbacks: Vec<(u32, u32)>,
    /// Modules that wait to be started at boot.
    pub boot: std::collections::VecDeque<usize>,
    /// Modules being started for a program: stack, return address, where the
    /// result goes, and the number.
    loading: Vec<(u32, u32, u32, u32)>,
    /// The event flag of vertical blanks, and handlers: edge, priority,
    /// function and argument.
    pub(super) vblank_event: u32,
    vblank: Vec<(u32, u32, u32, u32)>,
}

impl Kernel {
    /// A kernel with the modules that are started at boot, and interrupts on.
    pub fn new(boot: &[usize]) -> Kernel {
        Kernel { control: 1, boot: boot.iter().copied().collect(), ..Kernel::default() }
    }
}

impl Sub {
    pub(super) fn interrupts_allowed(&self) -> bool {
        !self.kernel.in_interrupt && self.kernel.control != 0 && self.cpu.sr & 0x401 == 0x401
    }

    pub(super) fn interrupt_pending(&self) -> bool {
        self.hw.stat & self.hw.mask != 0 || self.hw.channel_pending().is_some()
    }

    /// Call a function of the guest from here, on the interrupt stack.
    pub(super) fn call(&mut self, function: u32, args: [u32; 4]) -> u32 {
        self.call_in(function, args, true)
    }

    /// [`Sub::call`], saying whether the function is to believe that it runs in
    /// an interrupt: the thread manager creates nothing there.
    fn call_in(&mut self, function: u32, args: [u32; 4], interrupt: bool) -> u32 {
        let saved = self.cpu.clone();
        let nested = std::mem::replace(&mut self.kernel.in_interrupt, interrupt);
        self.cpu.r[4..8].copy_from_slice(&args);
        // Below a caller that is already on the interrupt stack.
        self.cpu.r[29] = if (INTERRUPT_STACK.0..INTERRUPT_STACK.1).contains(&self.cpu.r[29]) {
            self.cpu.r[29] - 32
        } else {
            INTERRUPT_STACK.1 - 32
        };
        self.cpu.r[31] = RETURN;
        self.cpu.pc = function;
        self.run_until(Some(RETURN), false);
        self.kernel.in_interrupt = nested;
        let (result, budget) = (self.cpu.r[2], self.cpu.budget);
        self.cpu = saved;
        self.cpu.budget = budget;
        result
    }

    /// Save the registers below the stack, as `intrman` lays them out.
    fn save(&mut self, kind: u32) -> u32 {
        let frame = (self.cpu.r[29].wrapping_sub(FRAME)) & !7;
        for n in 1..32 {
            self.store32(frame + 4 * n as u32, self.cpu.r[n]);
        }
        self.store32(frame, kind);
        let (hi, lo, pc) = (self.cpu.hi, self.cpu.lo, self.cpu.pc);
        // The status as an exception leaves it.
        let sr = self.cpu.sr & !0x3f | self.cpu.sr << 2 & 0x3c;
        for (at, v) in [(0x80, hi), (0x84, lo), (0x88, sr), (0x8c, pc), (0x90, self.kernel.control)] {
            self.store32(frame + at, v);
        }
        frame
    }

    fn restore(&mut self, frame: u32) {
        for n in 1..32 {
            self.cpu.r[n] = self.load32(frame + 4 * n as u32);
        }
        let [hi, lo, sr, pc, control] = [0x80, 0x84, 0x88, 0x8c, 0x90].map(|at| self.load32(frame + at));
        (self.cpu.hi, self.cpu.lo, self.cpu.pc, self.kernel.control) = (hi, lo, pc, control);
        self.cpu.sr = sr & !0xf | sr >> 2 & 0xf;
    }

    /// `syscall`: the number is in `v0`.
    pub fn syscall(&mut self) {
        let [a0, a1, a2] = [4, 5, 6].map(|n| self.cpu.r[n]);
        match self.cpu.r[2] {
            0x04 => {
                self.cpu.r[2] = if self.cpu.sr & 0x404 == 0x404 { 0x404 } else { 0 };
                self.cpu.sr &= !0x404;
            }
            0x08 => self.cpu.sr |= 0x405,
            0x10 => {
                self.cpu.r[2] = self.cpu.sr & 0x414;
                self.cpu.sr &= !0x404;
            }
            0x14 => self.cpu.sr = self.cpu.sr & !0x414 | a0,
            // Switch threads: the thread manager chooses whose registers come
            // back.
            0x20 => {
                let frame = self.save(BY_SWITCH);
                self.store32(frame + 8, a0);
                self.store32(frame + 12, a1);
                self.store32(frame + 0x90, a2);
                let next = match self.kernel.switch {
                    0 => frame,
                    f => self.call(f, [frame, 0, 0, 0]),
                };
                self.restore(next);
            }
            n => self.report(format!("syscall {n:#x} of the IOP")),
        }
    }

    /// Run the handlers of what is pending, then let the thread manager choose
    /// which thread goes on.
    pub(super) fn interrupt(&mut self) {
        let frame = self.save(BY_INTERRUPT);
        self.kernel.in_interrupt = true;
        for _ in 0..64 {
            if let Some(channel) = self.hw.channel_pending() {
                self.hw.acknowledge_channel(channel);
                // Channels follow the lines, one number apart from the second
                // group on.
                let number = channel as u32 + if channel < 7 { 0x20 } else { 0x21 };
                if let Some(&(f, arg)) = self.kernel.handlers.get(&number) {
                    if self.call(f, [arg, 0, 0, 0]) == 0 && channel != CH_SIF1 {
                        self.hw.enable_channel_interrupt(channel, false);
                    }
                }
                continue;
            }
            let pending = self.hw.stat & self.hw.mask;
            if pending == 0 {
                break;
            }
            let line = pending.trailing_zeros();
            self.hw.stat &= !(1 << line);
            if line == IRQ_VBLANK || line == IRQ_EVBLANK {
                self.vertical_blank(line == IRQ_EVBLANK);
            }
            match self.kernel.handlers.get(&line) {
                Some(&(f, arg)) if line != IRQ_DMA => {
                    if self.call(f, [arg, 0, 0, 0]) == 0 {
                        self.hw.mask &= !(1 << line);
                    }
                }
                _ => {}
            }
        }
        let next = if self.kernel.preempt != 0 && self.call(self.kernel.preempt, [0; 4]) != 0 {
            self.call(self.kernel.switch, [frame, 0, 0, 0])
        } else {
            frame
        };
        self.kernel.in_interrupt = false;
        self.restore(next);
    }

    fn event(&mut self, number: u32, args: [u32; 4]) {
        if let Some(&f) = self.exports.get(&("thevent".into(), number)) {
            self.call(f, args);
        }
    }

    /// Wake those that wait for a blank to begin or end, and call handlers.
    fn vertical_blank(&mut self, end: bool) {
        let event = self.kernel.vblank_event;
        if event != 0 {
            // Bits: begins, ends, in it, out of it. The first two are pulses.
            let set = if end { 2 | 8 } else { 1 | 4 };
            self.event(7, [event, set, 0, 0]);
            self.event(9, [event, !(if end { 1 | 4 | 2 } else { 2 | 8 | 1 }), 0, 0]);
        }
        let handlers: Vec<_> = self.kernel.vblank.iter().filter(|h| h.0 == end as u32).copied().collect();
        for (_, _, f, arg) in handlers {
            self.call(f, [arg, 0, 0, 0]);
        }
    }

    /// Go on with the start of the console: the next module, or sleep.
    pub(super) fn boot_next(&mut self) {
        // The event flag of blanks, once there is a thread manager.
        if self.kernel.vblank_event == 0 && self.kernel.switch != 0 {
            if let Some(&create) = self.exports.get(&("thevent".into(), 4)) {
                // Attribute (many may wait), option, bits.
                for (n, v) in [2, 0, 0].into_iter().enumerate() {
                    self.store32(ARGUMENTS + 0xf00 + 4 * n as u32, v);
                }
                let id = self.call_in(create, [ARGUMENTS + 0xf00, 0, 0, 0], false);
                self.kernel.vblank_event = id;
                self.hw.mask |= 1 << IRQ_VBLANK | 1 << IRQ_EVBLANK;
            }
        }
        if let Some(n) = self.kernel.boot.pop_front() {
            let name = self.modules[n].name.clone();
            self.start(n, &name, &[], BOOT);
        } else if !self.kernel.callbacks.is_empty() {
            let (_, function) = self.kernel.callbacks.remove(0);
            // The thread manager's, which comes last, ends the thread that
            // started the console and so does not return.
            self.booted = self.kernel.callbacks.is_empty();
            // What a callback is told: nothing.
            for n in 0..4 {
                self.store32(ARGUMENTS + 0x800 + 4 * n, 0);
            }
            self.cpu.r[4..8].copy_from_slice(&[ARGUMENTS + 0x800, 0, 0, 0]);
            (self.cpu.r[31], self.cpu.pc) = (BOOT, function);
        } else {
            self.booted = true;
            match self.exports.get(&("thbase".into(), 24)) {
                // Sleep for good: the other threads have work.
                Some(&sleep) => (self.cpu.r[31], self.cpu.pc) = (IDLE, sleep),
                None => self.cpu.pc = IDLE,
            }
        }
    }

    /// Call the entry of a module with `argv` of its name and `args`.
    fn start(&mut self, module: usize, name: &str, args: &[u8], ret: u32) {
        self.kernel.started.insert(module);
        let (entry, gp) = (self.modules[module].entry, self.modules[module].gp);
        let mut text: Vec<u8> = name.bytes().chain([0]).collect();
        let mut starts = vec![0];
        for piece in args.split_inclusive(|&c| c == 0) {
            starts.push(text.len() as u32);
            text.extend(piece);
        }
        text.push(0);
        text.truncate(0x400);
        let strings = ARGUMENTS + 0x100;
        for (n, &b) in text.iter().enumerate() {
            self.store8(strings + n as u32, b);
        }
        starts.truncate(32);
        for (n, &at) in starts.iter().enumerate() {
            self.store32(ARGUMENTS + 4 * n as u32, strings + at);
        }
        self.store32(ARGUMENTS + 4 * starts.len() as u32, 0);
        // The memory manager is told the size of the memory.
        let first = if self.modules[module].name == "SYSMEM" { 2 << 20 } else { starts.len() as u32 };
        self.cpu.r[4] = first;
        self.cpu.r[5] = ARGUMENTS;
        (self.cpu.r[6], self.cpu.r[7]) = (0, 0);
        (self.cpu.r[28], self.cpu.r[31], self.cpu.pc) = (gp, ret, entry);
    }

    /// The module that a path names, by the file's name.
    fn module_of(&self, path: &str) -> Option<usize> {
        let file = path.rsplit([':', '\\', '/']).next()?;
        let file = file.split(';').next()?;
        let stem = file.split('.').next()?.to_ascii_uppercase();
        self.modules.iter().rposition(|m| m.name.split('.').next() == Some(&stem))
    }

    /// Load and start a module that a program asks for. The caller goes on when
    /// its entry returns.
    fn load_module(&mut self, path: u32, length: u32, args: u32, result: u32) {
        let name = self.string(path, 256);
        let Some(module) = self.module_of(&name) else {
            self.report(format!("the module {name}"));
            return self.ret(NO_MODULE as u32);
        };
        let data: Vec<u8> = (0..length.min(0x300)).map(|n| self.load8(args + n)).collect();
        self.kernel.loading.push((self.cpu.r[29], self.cpu.r[31], result, module as u32 + 1));
        self.start(module, &name, &data, MODULE_DONE);
    }

    /// The entry of a module started for a program has returned.
    pub(super) fn module_done(&mut self) {
        let sp = self.cpu.r[29];
        let Some(n) = self.kernel.loading.iter().rposition(|l| l.0 == sp) else {
            return self.crash("a module returned that was not started");
        };
        let (_, ra, result, id) = self.kernel.loading.remove(n);
        if result != 0 {
            self.store32(result, self.cpu.r[2]);
        }
        (self.cpu.r[2], self.cpu.pc) = (id, ra);
    }

    fn ret(&mut self, v: u32) {
        self.cpu.r[2] = v;
        self.cpu.pc = self.cpu.r[31];
    }

    /// Continue in the function that another library offers, which returns to
    /// the caller.
    fn pass_on(&mut self, library: &str, number: u32, args: [u32; 4]) {
        match self.exports.get(&(library.into(), number)) {
            Some(&f) => {
                self.cpu.r[4..8].copy_from_slice(&args);
                self.cpu.pc = f;
            }
            None => self.ret(-1i32 as u32),
        }
    }

    /// A call of a function that is provided here.
    pub(super) fn native(&mut self, n: usize) {
        let Some((library, number)) = self.natives.get(n).cloned() else {
            return self.crash(&format!("there is no function {n} of the boot ROM"));
        };
        let [a0, a1, a2, a3] = [4, 5, 6, 7].map(|n| self.cpu.r[n]);
        let v = match (library.as_str(), number) {
            ("intrman", _) => return self.interrupt_manager(number, [a0, a1, a2, a3]),
            // To be called when the modules of the start are in: function,
            // priority.
            ("loadcore", 20) => {
                self.kernel.callbacks.push((a1 & 3, a0));
                self.kernel.callbacks.sort_by_key(|c| c.0);
                0
            }
            ("loadcore", _) => 0,
            ("secrman", 6..=19) => 1,
            ("excepman" | "secrman", _) => 0,
            ("dmacman", _) => self.dma_manager(number, [a0, a1, a2, a3]),
            // LoadStartModule and LoadModule.
            ("modload", 7) => return self.load_module(a0, a1, a2, a3),
            ("modload", 6) => {
                let name = self.string(a0, 256);
                self.module_of(&name).map_or(NO_MODULE as u32, |m| m as u32 + 1)
            }
            // SearchModuleByName: only among those that were started.
            ("modload", 22) => {
                let name = self.string(a0, 256);
                let found = self.module_of(&name).filter(|m| self.kernel.started.contains(m));
                found.map_or(NO_MODULE as u32, |m| m as u32 + 1)
            }
            // StartModule: number, path, length of arguments, arguments, result.
            ("modload", 8) => {
                let result = self.load32(self.cpu.r[29].wrapping_add(16));
                return self.load_module(a1, a2, a3, result);
            }
            ("modload", _) => 0,
            // Heaps are blocks of the memory manager.
            ("heaplib", 4) => 0x1000,
            ("heaplib", 6) => return self.pass_on("sysmem", 4, [0, a1, 0, 0]),
            ("heaplib", 7) => return self.pass_on("sysmem", 5, [a1, 0, 0, 0]),
            ("heaplib", 8) => return self.pass_on("sysmem", 8, [0; 4]),
            ("heaplib", _) => 0,
            ("vblank", 4..=7) => {
                let bit = [1, 2, 4, 8][number as usize - 4];
                return self.pass_on("thevent", 10, [self.kernel.vblank_event, bit, 0, 0]);
            }
            ("vblank", 8) => {
                self.kernel.vblank.push((a0, a1, a2, a3));
                self.kernel.vblank.sort_by_key(|h| h.1);
                self.hw.mask |= 1 << IRQ_VBLANK | 1 << IRQ_EVBLANK;
                0
            }
            ("vblank", 9) => {
                self.kernel.vblank.retain(|h| (h.0, h.2) != (a0, a1));
                0
            }
            ("vblank", _) => 0,
            _ => {
                self.report(format!("{library} function {number}, which no module provides"));
                0
            }
        };
        self.ret(v);
    }

    fn interrupt_manager(&mut self, number: u32, [a0, a1, a2, a3]: [u32; 4]) {
        let line = a0 & 0xff;
        let channel = (0x20..0x2e).contains(&line).then(|| (line - if line < 0x28 { 0x20 } else { 0x21 }) as usize);
        let v = match number {
            // RegisterIntrHandler: number, mode, function, argument.
            4 => {
                if line >= 0x40 {
                    ILLEGAL_INTRCODE
                } else if self.kernel.handlers.contains_key(&line) {
                    HANDLER_FOUND
                } else {
                    self.kernel.handlers.insert(line, (a2, a3));
                    0
                }
            }
            5 => self.kernel.handlers.remove(&line).map_or(HANDLER_NOT_FOUND, |_| 0),
            // EnableIntr.
            6 => {
                match channel {
                    Some(c) => {
                        self.hw.enable_channel_interrupt(c, true);
                        self.hw.mask |= 1 << IRQ_DMA;
                    }
                    None if line < 32 => self.hw.mask |= 1 << line,
                    None => {}
                }
                0
            }
            // DisableIntr: number, where to say what was on.
            7 => {
                let was = match channel {
                    Some(c) => self.hw.enable_channel_interrupt(c, false),
                    None => {
                        let was = self.hw.mask & 1 << (line & 31) != 0;
                        self.hw.mask &= !(1 << (line & 31));
                        was
                    }
                };
                if a1 != 0 {
                    self.store32(a1, if was { a0 } else { -1i32 as u32 });
                }
                if was {
                    0
                } else {
                    NOT_ENABLED
                }
            }
            8 | 10 => {
                self.cpu.sr &= !0x401;
                0
            }
            9 | 11 => {
                self.cpu.sr |= 0x401;
                0
            }
            // CpuInvokeInKmode: a function and up to three arguments.
            14 => {
                self.cpu.r[4..7].copy_from_slice(&[a1, a2, a3]);
                self.cpu.pc = a0;
                return;
            }
            15 | 16 => 0,
            // CpuSuspendIntr: where the state goes.
            17 | 19 | 21 => {
                let was = std::mem::take(&mut self.kernel.control);
                if a0 != 0 {
                    self.store32(a0, was);
                }
                if was != 0 {
                    0
                } else {
                    CPU_DISABLED
                }
            }
            18 | 20 | 22 => {
                self.kernel.control = a0;
                0
            }
            // QueryIntrContext and QueryIntrStack.
            23 => self.kernel.in_interrupt as i32,
            24 => (INTERRUPT_STACK.0..INTERRUPT_STACK.1).contains(&a0) as i32,
            28 => {
                self.kernel.switch = a0;
                0
            }
            29 => {
                self.kernel.switch = 0;
                0
            }
            30 => {
                self.kernel.preempt = a0;
                0
            }
            31 => {
                self.kernel.preempt = 0;
                0
            }
            _ => 0,
        };
        self.ret(v as u32);
    }

    fn dma_manager(&mut self, number: u32, [a0, a1, a2, a3]: [u32; 4]) -> u32 {
        // The registers of a channel.
        let base = |c: u32| if c < 7 { 0x1f80_1080 + 16 * c } else { 0x1f80_1500 + 16 * (c - 7) };
        let group = |c: u32| if c < 7 { (0x1f80_10f0, c) } else { (0x1f80_1570, c - 7) };
        match number {
            4 | 6 | 8 | 10 => {
                let at = base(a0) + [0, 4, 8, 12][(number as usize - 4) / 2];
                self.store32(at, a1);
                0
            }
            5 | 7 | 9 | 11 => self.load32(base(a0) + [0, 4, 8, 12][(number as usize - 5) / 2]),
            14 | 16 | 18 | 20 | 22 => {
                let at = [0x1f80_10f0, 0x1f80_1570, 0x1f80_15f0, 0x1f80_10f4, 0x1f80_1574][(number as usize - 14) / 2];
                self.store32(at, a0);
                0
            }
            15 | 17 | 19 | 21 | 23 => self
                .load32([0x1f80_10f0, 0x1f80_1570, 0x1f80_15f0, 0x1f80_10f4, 0x1f80_1574][(number as usize - 15) / 2]),
            // sceSetSliceDMA: channel, address, words of a block, blocks,
            // direction.
            28 => {
                let direction = self.load32(self.cpu.r[29].wrapping_add(16));
                self.store32(base(a0), a1);
                self.store32(base(a0) + 4, a2 & 0xffff | a3 << 16);
                self.store32(base(a0) + 8, direction & 1 | 0x200);
                1
            }
            32 => {
                let at = base(a0) + 8;
                let v = self.load32(at);
                self.store32(at, v | 1 << 24);
                0
            }
            34 | 35 => {
                let (register, bit) = group(a0);
                let v = self.load32(register);
                let enable = 8 << (4 * bit);
                self.store32(register, if number == 34 { v | enable } else { v & !enable });
                0
            }
            33 => {
                let (register, bit) = group(a0);
                let v = self.load32(register);
                self.store32(register, v & !(7 << (4 * bit)) | (a1 & 7) << (4 * bit));
                0
            }
            _ => 0,
        }
    }
}
