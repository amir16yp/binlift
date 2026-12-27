//! CPU execution: dispatching to lifted code, interpreting the rest, memory,
//! time, interrupts, and the calls of the kernel.

use crate::hw::Hardware;
use crate::iop::Iop;
use crate::kernel::{Kernel, THREAD_EXIT};
use crate::link::Link;
use crate::tlb::{Entry, Tlb};
use lift_core::eval::{Evaluator, Host as Guest, Next};
use lift_core::{Architecture, CodeAddr, CodeSource, Lifted, RegId, Ty};
use lift_mips::r5900::{lift, State, EE};
use lift_runtime::abi::LiftedFn;
pub use lift_runtime::abi::Program;
use lift_runtime::{Frame, Host};
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::io::Write;
use std::rc::Rc;

pub(crate) const RAM: usize = 32 << 20;
const SCRATCHPAD: u32 = 0x7000_0000;
pub(crate) const CLOCK: u64 = 294_912_000;
const FRAME: u64 = CLOCK / 60;
/// Lines of a whole picture, and those that are shown.
const LINES: u64 = 262;
const SHOWN: u64 = 224;
/// Host call depth beyond which nested calls are refused (see `lift-llvm`).
const MAX_DEPTH: u32 = 1000;
const CACHE: usize = 1 << 16;
/// Longest the CPU runs before the hardware catches up.
const SLICE: u64 = 8192;
/// Values the guest PC takes to make the host return. No code lives there.
const EXIT: u32 = 0xffff_ff00;
const RETURN: u32 = 0xffff_fe00;
const STOPPED: u32 = 0xffff_fff0;
/// The stack of interrupt handlers, in the memory of the kernel.
const INTERRUPT_STACK: u64 = 0x000f_f000;

/// Interrupts of the processor that are enabled, in the status register.
const IE: u32 = 1;
const EIE: u32 = 1 << 16;
/// Causes of the interrupt controller.
const VBLANK_START: u32 = 2;
const VBLANK_END: u32 = 3;

struct Cached {
    pc: u32,
    words: (u32, u32),
    insn: Rc<Lifted>,
}

/// `cpu` must stay first: lifted code gets a pointer to it, and the FFI layer
/// turns that back into a pointer to the whole machine.
#[repr(C)]
pub struct Machine {
    pub cpu: State,
    pub(crate) ram: Box<[u8]>,
    scratchpad: Box<[u8]>,
    pub(crate) hw: Hardware,
    status: u32,
    cp0: [u32; 32],

    pub(crate) in_interrupt: bool,
    pub(crate) kernel: Kernel,
    pub(crate) iop: Iop,
    pub(crate) link: Option<Link>,
    pub(crate) tlb: Tlb,
    pub(crate) reported: HashSet<String>,
    /// The line being written to the serial port.
    serial: Vec<u8>,
    pub(crate) host: Host,
    pub(crate) stop: bool,
    pub(crate) now: u64,
    /// What the budget was last set to.
    scheduled: i32,
    frame_start: u64,
    shown: bool,
    program: Program,
    /// The first words of each lifted function, as they were.
    originals: HashMap<u32, [u32; 4]>,
    cache: Vec<Option<Cached>>,
    eval: Evaluator,
    /// Instructions executed by the interpreter.
    pub interpreted: u64,
    /// Where execution left lifted code, and how many instructions were then
    /// interpreted before it returned.
    pub missed: HashMap<u32, u64>,
}

struct Live<'a>(&'a Machine);
impl CodeSource for Live<'_> {
    fn fetch16(&self, a: u64) -> Option<u16> {
        let w = self.0.fetch(a as u32 & !3)?;
        Some((w >> (8 * (a as u32 & 2))) as u16)
    }
    fn fetch32(&self, a: u64) -> Option<u32> {
        self.0.fetch(a as u32)
    }
}

impl Guest for Machine {
    fn reg(&mut self, r: RegId) -> u64 {
        self.cpu.reg(r)
    }
    fn set_reg(&mut self, r: RegId, v: u64) {
        self.cpu.set_reg(r, v)
    }
    fn load(&mut self, a: u64, ty: Ty) -> u64 {
        match ty {
            Ty::I8 => self.load8(a as u32) as u64,
            Ty::I16 => self.load16(a as u32) as u64,
            Ty::I64 => self.load64(a as u32),
            _ => self.load32(a as u32) as u64,
        }
    }
    fn store(&mut self, a: u64, ty: Ty, v: u64) {
        match ty {
            Ty::I8 => self.store8(a as u32, v as u8),
            Ty::I16 => self.store16(a as u32, v as u16),
            Ty::I64 => self.store64(a as u32, v),
            _ => self.store32(a as u32, v as u32),
        }
    }
    fn intrinsic(&mut self, name: &'static str, a: &[u64]) -> u64 {
        let n = |i: usize| a[i] as u32;
        match name {
            lift::MFC0 => return self.mfc0(n(0)) as u64,
            lift::MTC0 => self.mtc0(n(0), n(1)),
            lift::COP0 => self.cop0(n(0)),
            lift::CPCOND0 => return self.cpcond0() as u64,
            lift::ERET => return self.eret() as u64,
            lift::FPU => self.cpu.fpu(n(0)),
            lift::FCC => return self.cpu.condition() as u64,
            lift::CFC1 => return self.cpu.cfc1(n(0)) as u64,
            lift::CTC1 => self.cpu.ctc1(n(0), n(1)),
            lift::MMI => self.mmi(n(0)),
            lift::VU => self.vu(n(0)),
            lift::VGET => return self.cpu.vget(n(0)),
            lift::VSET => self.cpu.vset(n(0), a[1]),
            lift::CFC2 => return self.cpu.cfc2(n(0)) as u64,
            lift::CTC2 => self.cpu.ctc2(n(0), n(1)),
            _ => unreachable!("unknown intrinsic {name}"),
        }
        0
    }
}

impl Machine {
    pub fn new(program: Program, host: Host) -> Result<Box<Machine>, String> {
        Machine::with_second(program, Program::default(), host)
    }

    /// A machine whose second processor runs `second` for what of the disc's
    /// modules was lifted.
    pub fn with_second(program: Program, second: Program, host: Host) -> Result<Box<Machine>, String> {
        if let Some(name) = host.config.with.first() {
            return Err(format!("unknown hardware {name}; there is none to add"));
        }
        let mut m = Box::new(Machine {
            cpu: State::default(),
            ram: vec![0; RAM].into(),
            scratchpad: vec![0; 0x4000].into(),
            hw: Hardware::new(),
            status: 0x7000_0000 | EIE | IE,
            cp0: [0; 32],
            in_interrupt: false,
            kernel: Kernel::new(),
            iop: Iop::new(None),
            link: None,
            tlb: Tlb::default(),
            reported: HashSet::new(),
            serial: vec![],
            host,
            stop: false,
            now: 0,
            scheduled: 0,
            frame_start: 0,
            shown: false,
            program,
            originals: HashMap::new(),
            cache: std::iter::repeat_with(|| None).take(CACHE).collect(),
            eval: Evaluator::default(),
            interpreted: 0,
            missed: HashMap::new(),
        });
        m.iop.disc = m.host.config.disc.as_deref().map(crate::iop::open_disc).transpose()?;
        // A card in each slot, when there is somewhere to keep them.
        let save = m.host.config.save.clone();
        m.iop.cards = crate::memcard::Cards::new([save.clone(), save.map(|p| p.with_extension("mc2"))]);
        if let Some(disc) = &m.host.config.disc {
            // Without a place for them, cards would be lost when the program ends.
            let save = m.host.config.save.as_deref();
            // Without its drivers running, their services are stood in for.
            m.link = Link::start(disc, second, save).unwrap_or_else(|e| {
                eprintln!("{e}; standing in for its services");
                None
            });
        }
        if !m.host.config.software {
            match m.hw.gs.use_hardware() {
                Ok(name) if m.host.config.verbose => eprintln!("drawing on {name}"),
                Ok(_) => {}
                Err(e) => eprintln!("drawing without the graphics card: {e}"),
            }
            if let Err(e) = m.hw.ipu.use_hardware() {
                eprintln!("converting video without the graphics card: {e}");
            }
        }
        for &(addr, bytes) in &m.program.data {
            let at = addr as usize;
            let to = m.ram.get_mut(at..at + bytes.len()).ok_or("the program does not fit into memory")?;
            to.copy_from_slice(bytes);
        }
        m.cpu.pc = m.program.entry as u32;
        m.cpu.r[29] = (RAM - 0x1000) as u64;
        m.cpu.r[31] = EXIT as i32 as u64;
        for f in m.program.functions {
            let at = f.key as u32;
            if let Some(words) = m.words(at) {
                m.originals.insert(at, words);
            }
        }
        m.reschedule();
        Ok(m)
    }

    /// Say something once.
    pub(crate) fn report(&mut self, what: String) {
        if self.reported.insert(what.clone()) {
            eprintln!("not supported: {what}");
        }
    }

    /// Where an address is in main memory, if it is in it. The same memory
    /// appears cached, uncached, and in the kernel's segments.
    fn ram_at(a: u32) -> Option<usize> {
        let at = match a >> 28 {
            0 | 2 | 3 => a & 0x0fff_ffff,
            8..=11 => a & 0x1fff_ffff,
            _ => return None,
        };
        ((at as usize) < RAM).then_some(at as usize)
    }

    pub(crate) fn memory(&mut self, a: u32, size: usize) -> Option<&mut [u8]> {
        if let Some(at) = Self::ram_at(a) {
            return self.ram.get_mut(at..at + size);
        }
        let at = a.wrapping_sub(SCRATCHPAD) as usize;
        if at < self.scratchpad.len() {
            return self.scratchpad.get_mut(at..at + size);
        }
        // What the program has mapped itself.
        let to = self.tlb.translate(a)?;
        match to.checked_sub(SCRATCHPAD) {
            Some(at) => self.scratchpad.get_mut(at as usize..at as usize + size),
            None => self.ram.get_mut(to as usize..to as usize + size),
        }
    }

    fn read(&mut self, a: u32, size: u32) -> u64 {
        if let Some(bytes) = self.memory(a, size as usize) {
            let mut all = [0; 8];
            all[..size as usize].copy_from_slice(bytes);
            return u64::from_le_bytes(all);
        }
        let p = a & 0x1fff_ffff;
        if (0x1000_0000..0x1300_0000).contains(&p) {
            self.sync();
            let word = self.port_read(p & !3);
            return match size {
                8 => word as u64 | (self.port_read(p + 4) as u64) << 32,
                _ => word as u64 >> (8 * (p & 3)),
            };
        }
        self.report(format!("a read of {a:#010x}"));
        0
    }

    fn write(&mut self, a: u32, size: u32, v: u64) {
        if let Some(to) = self.memory(a, size as usize) {
            to.copy_from_slice(&v.to_le_bytes()[..size as usize]);
            return;
        }
        let p = a & 0x1fff_ffff;
        if (0x1000_0000..0x1300_0000).contains(&p) {
            self.sync();
            if p == 0x1000_f180 {
                return self.serial_out(v as u8);
            }
            // The FIFOs take quadwords, which arrive as two halves.
            if (0x1000_4000..0x1000_8000).contains(&p) {
                return self.fifo(p, size, v);
            }
            self.port_write(p & !3, v as u32);
            if size == 8 {
                self.port_write(p + 4, (v >> 32) as u32);
            }
            self.expire();
            return;
        }
        self.report(format!("a write to {a:#010x}"));
    }

    fn serial_out(&mut self, c: u8) {
        self.serial.push(c);
        if c == b'\n' || self.serial.len() > 1000 {
            let _ = std::io::stdout().write_all(&self.serial);
            self.serial.clear();
        }
    }

    pub fn load8(&mut self, a: u32) -> u8 {
        self.read(a, 1) as u8
    }
    pub fn load16(&mut self, a: u32) -> u16 {
        self.read(a & !1, 2) as u16
    }
    pub fn load32(&mut self, a: u32) -> u32 {
        self.read(a & !3, 4) as u32
    }
    pub fn load64(&mut self, a: u32) -> u64 {
        self.read(a & !7, 8)
    }
    pub fn store8(&mut self, a: u32, v: u8) {
        self.write(a, 1, v as u64)
    }
    pub fn store16(&mut self, a: u32, v: u16) {
        self.write(a & !1, 2, v as u64)
    }
    pub fn store32(&mut self, a: u32, v: u32) {
        self.write(a & !3, 4, v as u64)
    }
    pub fn store64(&mut self, a: u32, v: u64) {
        self.write(a & !7, 8, v)
    }

    pub fn mfc0(&mut self, reg: u32) -> u32 {
        self.sync();
        match reg {
            9 => (self.now as u32).wrapping_add(self.cp0[9]),
            12 => self.status,
            15 => 0x2e20,
            _ => self.cp0[reg as usize & 31],
        }
    }

    pub fn mtc0(&mut self, reg: u32, v: u32) {
        self.sync();
        match reg {
            9 => self.cp0[9] = v.wrapping_sub(self.now as u32),
            12 => self.status = v,
            _ => self.cp0[reg as usize & 31] = v,
        }
        self.expire();
    }

    /// The entry that the registers for it describe.
    fn tlb_entry(&self) -> Entry {
        Entry { mask: self.cp0[5], high: self.cp0[10], low: [self.cp0[2], self.cp0[3]] }
    }

    /// `ei`, `di`, and the instructions of the TLB.
    pub fn cop0(&mut self, funct: u32) {
        match funct {
            56 => self.status |= EIE,
            57 => self.status &= !EIE,
            // tlbr, tlbwi, tlbwr and tlbp.
            1 => {
                if let Some(e) = self.tlb.read(self.cp0[0] as usize & 63) {
                    (self.cp0[5], self.cp0[10], self.cp0[2], self.cp0[3]) = (e.mask, e.high, e.low[0], e.low[1]);
                }
            }
            2 => {
                let entry = self.tlb_entry();
                self.tlb.write(self.cp0[0] as usize & 63, entry);
            }
            6 => {
                let entry = self.tlb_entry();
                self.tlb.write_random(entry);
            }
            8 => self.cp0[0] = self.tlb.probe(self.cp0[10]).map_or(0x8000_0000, |n| n as u32),
            _ => return self.report(format!("the instruction {funct} of the system coprocessor")),
        }
        self.expire();
    }

    /// Whether the DMA channels that were asked about have finished.
    pub fn cpcond0(&mut self) -> u32 {
        self.hw.dma_done() as u32
    }

    pub fn eret(&mut self) -> u32 {
        // From an error, to `ErrorEPC`; from an exception, to `EPC`. Programs
        // use the first as a jump that also changes the status register.
        let error = self.status & 4 != 0;
        self.status &= if error { !4 } else { !2 };
        self.cp0[if error { 30 } else { 14 }]
    }

    pub fn mmi(&mut self, word: u32) {
        if !self.cpu.mmi(word) {
            self.crash(&format!("the parallel instruction {word:#010x} is not supported"));
        }
    }

    pub fn vu(&mut self, word: u32) {
        // callms and callmsr run a microprogram of VU0.
        match word & 63 {
            56 => return self.run_vu(0, Some(word >> 6 & 0x7fff)),
            57 => return self.run_vu(0, Some(self.cpu.cfc2(27))),
            _ => {}
        }
        if !self.cpu.vu(word) {
            self.report(format!("the VU0 instruction {word:#010x}"));
        }
    }

    pub fn breakpoint(&mut self, code: u32) {
        self.crash(&format!("break {code} before {:#010x}", self.cpu.pc));
    }
    pub fn trap(&mut self, _word: u32) {
        self.crash(&format!("a trap before {:#010x}", self.cpu.pc));
    }
    pub fn undefined(&mut self, word: u32) {
        self.crash(&format!("undefined instruction {word:#010x} before {:#010x}", self.cpu.pc));
    }

    pub(crate) fn crash(&mut self, what: &str) {
        eprintln!("guest stopped: {what}");
        eprintln!("  registers {:08x?}", self.cpu.r);
        self.stop = true;
        self.cpu.pc = STOPPED;
    }

    pub(crate) fn halt(&mut self) {
        self.stop = true;
        self.cpu.pc = STOPPED;
    }

    /// Call a function of the guest from the host, as the kernel does with
    /// interrupt handlers. Gives what it returns.
    pub(crate) fn call(&mut self, function: u32, args: [u32; 3]) -> u64 {
        let saved = self.cpu.clone();
        let nested = self.in_interrupt;
        for (n, arg) in args.into_iter().enumerate() {
            self.cpu.r[4 + n] = arg as i32 as u64;
        }
        self.cpu.r[29] = INTERRUPT_STACK;
        self.cpu.r[31] = RETURN as i32 as u64;
        self.cpu.pc = function;
        self.in_interrupt = true;
        self.run_until(Some(RETURN));
        self.in_interrupt = nested;
        let (budget, stopped, result) = (self.cpu.budget, self.stop, self.cpu.r[2]);
        self.cpu = saved;
        self.cpu.budget = budget;
        if stopped {
            self.cpu.pc = STOPPED;
        }
        result
    }

    /// Run the handlers of what is pending.
    fn interrupts(&mut self) {
        if self.in_interrupt || self.status & (IE | EIE) != IE | EIE {
            return;
        }
        let sources: Vec<u32> = self.kernel.handlers.iter().filter(|h| h.enabled).map(|h| h.source).collect();
        for source in sources {
            // What has no handler stays pending, for programs that poll.
            if !self.hw.take_interrupt(source) {
                continue;
            }
            let calls: Vec<(u32, u32)> = self
                .kernel
                .handlers
                .iter()
                .filter(|h| h.source == source && h.enabled)
                .map(|h| (h.function, h.arg))
                .collect();
            for (function, arg) in calls {
                if !self.stop {
                    self.call(function, [source % 32, arg, 0]);
                }
            }
        }
        // Alarms that are due: their number, the time waited, the argument.
        while !self.stop {
            let Some(n) = self.kernel.alarms.iter().position(|a| a.at <= self.now) else { break };
            let a = self.kernel.alarms.remove(n);
            self.call(a.function, [a.id, a.ticks, a.arg]);
        }
    }

    /// Let some time pass with nothing to run.
    pub(crate) fn idle(&mut self) {
        self.sync();
        self.now += SLICE;
        self.advance();
        self.interrupts();
    }

    /// Look at the hardware at the next opportunity.
    pub(crate) fn expire(&mut self) {
        self.sync();
        self.cpu.budget = -1;
        self.scheduled = -1;
    }

    /// Bring the time up to the present.
    pub(crate) fn sync(&mut self) {
        let elapsed = (self.scheduled - self.cpu.budget).max(0) as u64;
        self.scheduled = self.cpu.budget;
        self.now += elapsed;
    }

    /// Carry out what is due by now.
    fn advance(&mut self) {
        let line = (self.now - self.frame_start) * LINES / FRAME;
        if !self.shown && line >= SHOWN {
            self.shown = true;
            self.hw.raise(VBLANK_START);
            self.iop_vblank();
            self.link_blank(false);
            self.hw.gs.vsync();
            if let Some((flag, status)) = self.kernel.vsync_flag.take() {
                self.store32(flag, 1);
                let csr = self.hw.gs.csr;
                self.store64(status, csr);
            }
            self.present();
        }
        if self.now - self.frame_start >= FRAME {
            self.frame_start += FRAME;
            self.shown = false;
            self.hw.raise(VBLANK_END);
            self.link_blank(true);
        }
        self.hw.timers(self.now);
        match self.link {
            Some(_) => self.link_tick(),
            None => self.iop_tick(),
        }
    }

    fn present(&mut self) {
        let rate = if self.host.config.fps > 0.0 { self.host.config.fps } else { 59.94 };
        let sound = self.link_sound().unwrap_or_else(|| self.sound(rate));
        self.host.play(&sound);
        let frame = Frame { width: crate::WIDTH, height: crate::HEIGHT, pixels: self.hw.gs.picture() };
        self.host.interpreted(self.interpreted + self.link.as_ref().map_or(0, |link| link.sub.interpreted));
        match self.host.present(frame) {
            Some(inputs) => {
                self.iop.input = [inputs[0], inputs[1]];
                self.link_pads();
            }
            None => self.stop = true,
        }
    }

    fn reschedule(&mut self) {
        let next = if self.hw.timers_interrupt() { 1024 } else { SLICE };
        self.scheduled = next as i32;
        self.cpu.budget = next as i32;
    }

    /// The cycle budget ran out: let the hardware catch up and deliver
    /// interrupts. `cpu.pc` is where execution is.
    pub fn tick(&mut self) {
        self.sync();
        self.advance();
        self.interrupts();
        if self.stop {
            self.cpu.pc = STOPPED;
            return;
        }
        self.reschedule();
        // A handler may have woken a thread that goes first.
        self.schedule();
    }

    pub fn run(&mut self) {
        self.run_until(None);
        if let Some(link) = &mut self.link {
            link.sub.save_cards();
        }
        if !self.serial.is_empty() {
            let _ = std::io::stdout().write_all(&self.serial);
        }
        if self.host.config.verbose {
            eprintln!("{} frames, {} instructions interpreted", self.host.frame, self.interpreted);
            if let Some(link) = &self.link {
                eprintln!("iop: {} instructions interpreted", link.sub.interpreted);
            }
            for line in self.kernel.describe(self.cpu.pc) {
                eprintln!("  {line}");
            }
            let mut missed: Vec<_> = self.missed.iter().collect();
            missed.sort_by_key(|(k, n)| (std::cmp::Reverse(**n), **k));
            for (entry, n) in missed.iter().take(20) {
                eprintln!("  {n:>10} from {entry:#010x}");
            }
        }
    }

    /// A call from lifted code to an address it could not name.
    pub fn call_indirect(&mut self, ret: u64) {
        let depth = self.cpu.depth;
        if depth < MAX_DEPTH {
            self.cpu.depth += 1;
            self.run_until(Some(ret as u32));
            self.cpu.depth = depth;
        }
    }

    fn words(&self, a: u32) -> Option<[u32; 4]> {
        let at = Self::ram_at(a)?;
        let b = self.ram.get(at..at + 16)?;
        Some(std::array::from_fn(|n| u32::from_le_bytes(b[4 * n..4 * n + 4].try_into().expect("four bytes"))))
    }

    /// The lifted function starting at or continuing from `pc`, unless other
    /// code has since been loaded there.
    fn lookup(&mut self, pc: u32) -> Option<LiftedFn> {
        let f = self.program.lookup(pc as u64)?;
        self.originals.get(&pc).is_none_or(|o| self.words(pc) == Some(*o)).then_some(f)
    }

    /// Execute from the guest PC until it equals `until` or the host stops.
    fn run_until(&mut self, until: Option<u32>) {
        // Entry address of the current stretch of interpreted code.
        let mut missed = None;
        while !self.stop {
            let pc = self.cpu.pc;
            if until == Some(pc) {
                return;
            }
            match pc {
                EXIT => self.stop = true,
                STOPPED => return,
                THREAD_EXIT => {
                    self.exit_thread(false);
                    self.schedule();
                }
                _ => {
                    if let Some(f) = self.lookup(pc) {
                        // SAFETY: `f` was emitted for this ABI and gets a
                        // pointer valid for the whole machine.
                        unsafe { f(self as *mut Machine as *mut c_void) };
                        missed = None;
                    } else {
                        self.interpret_one();
                        *self.missed.entry(*missed.get_or_insert(pc)).or_default() += 1;
                    }
                }
            }
        }
    }

    fn fetch(&self, a: u32) -> Option<u32> {
        let at = Self::ram_at(a).filter(|_| a % 4 == 0)?;
        Some(u32::from_le_bytes(self.ram.get(at..at + 4)?.try_into().expect("four bytes")))
    }

    fn interpret_one(&mut self) {
        let pc = self.cpu.pc;
        let Some(word) = self.fetch(pc) else {
            return self.crash(&format!("execution left memory at {pc:#010x}"));
        };
        let words = (word, self.fetch(pc.wrapping_add(4)).unwrap_or(0));
        let slot = (pc as usize >> 2) % CACHE;
        // Compare the instruction words, so loaded code may change freely.
        let insn = match &self.cache[slot] {
            Some(c) if c.pc == pc && c.words == words => c.insn.clone(),
            _ => {
                let at = CodeAddr::new(pc as u64, 0);
                let insn = Rc::new(EE.lift(&Live(self), at).expect("just fetched"));
                self.cache[slot] = Some(Cached { pc, words, insn: insn.clone() });
                insn
            }
        };
        let count = insn.size as i32 / 4;
        self.interpreted += count as u64;
        self.cpu.budget -= count;
        let mut eval = std::mem::take(&mut self.eval);
        let next = eval.step(&insn, self);
        self.eval = eval;
        if self.stop {
            return;
        }
        match next {
            Next::Goto { addr, .. } => self.cpu.pc = addr as u32,
            Next::Syscall { name, arg, next } => {
                self.cpu.pc = next.addr as u32;
                match name {
                    lift::SYSCALL => self.syscall(),
                    lift::BREAK => self.breakpoint(arg as u32),
                    lift::TRAP => self.trap(arg as u32),
                    _ => self.undefined(arg as u32),
                }
            }
        }
        if self.cpu.budget < 0 {
            self.tick();
        }
    }
}
