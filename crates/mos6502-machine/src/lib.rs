//! The part of a runtime that all 6502 consoles share: dispatching to lifted
//! code, interpreting the rest, keeping time, and delivering interrupts.
//!
//! A console is a [`Bus`]. It is told the exact cycle of every access and
//! catches up with it first, so effects within a scanline come out right even
//! though nothing is emulated in lock step.

mod link;
mod overlay;

use lift_6502::state::State;
use lift_6502::{BLOCK, JAM, PORTS, SYNC};
pub use link::{play, Cable};
pub use overlay::Overlays;

pub use lift_6502::{HUC6280, MOS6502, PORT_MAP, PORT_SPEED, PORT_VIDEO, RP2A03, WDC65SC02};
use lift_core::eval::{Evaluator, Host as Guest, Next};
use lift_core::{Architecture, CodeAddr, CodeSource, Lifted, RegId, Ty};
use lift_runtime::abi::Program;
use lift_runtime::sound::Sample;
use lift_runtime::{Controller, Frame, Host, Inputs};
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::PathBuf;
use std::rc::Rc;

/// Pieces of the original image by address, as in [`Program::data`].
pub type Data<'a> = [(u64, &'a [u8])];

/// Everything on the other side of the CPU's pins. Times are in clocks since
/// power-on, which are CPU cycles unless [`Bus::clocks_per_cycle`] says
/// otherwise; an access happens at the end of the cycle `now`.
pub trait Bus {
    fn read(&mut self, a: u16, now: u64) -> u8;
    fn write(&mut self, a: u16, v: u8, now: u64);
    /// Accesses to what is not in the address space; see [`lift_6502::PORTS`].
    fn read_port(&mut self, _port: u16, _now: u64) -> u8 {
        0
    }
    fn write_port(&mut self, _port: u16, _v: u8, _now: u64) {}
    /// May only change when a port is written to.
    fn clocks_per_cycle(&self) -> u32 {
        1
    }
    /// Memory that can hold code, without side effects.
    fn peek(&self, a: u16) -> Option<u8>;
    /// Whether the byte of code at an address is only known when it is read, as
    /// [`CodeSource::patched`] says.
    fn patched(&self, _a: u16) -> bool {
        false
    }
    /// What processors on the cartridge ran, recompiled and interpreted.
    fn chip_counts(&self) -> Option<(&'static str, [u64; 2])> {
        None
    }
    /// The image address of what is mapped at a CPU address.
    fn resolve(&self, a: u16) -> u32;
    /// Let the hardware catch up.
    fn sync(&mut self, now: u64);
    /// When [`Bus::sync`] must be called at the latest, given what is known now.
    fn next_event(&self) -> u64;
    /// Clocks the CPU has been stopped for since the last call.
    fn take_stall(&mut self) -> u32;
    /// Whether an NMI has been requested since the last call.
    fn take_nmi(&mut self) -> bool;
    /// Level of the interrupt line.
    fn irq(&self) -> bool;
    fn irq_vector(&self) -> u16 {
        0xfffe
    }
    /// The CPU has been stopped until further notice. It is told by
    /// [`Bus::sync`] turning this off again. Starts only with a write.
    fn asleep(&self) -> bool {
        false
    }
    /// The image addresses at which lifted code begins, before anything runs.
    fn set_lifted(&mut self, _starts: &[u32]) {}
    /// A picture that was completed since the last call.
    fn take_frame(&mut self) -> Option<Frame<'_>>;
    /// Append the sound up to `now`, which is the time of the last sync.
    fn take_sound(&mut self, now: u64, out: &mut Vec<Sample>);
    fn set_input(&mut self, inputs: &Inputs);
    /// Battery-backed memory, if it was written to.
    fn save_data(&self) -> Option<&[u8]> {
        None
    }
    /// Connect the console to others. `Err` returns the cable if it does not
    /// fit.
    fn plug_in(&mut self, cable: Cable) -> Result<(), Cable> {
        Err(cable)
    }
}

/// Watches a program that is interpreted.
pub trait Observer {
    /// Before an instruction runs.
    fn step(&mut self, bus: &dyn Bus, at: u16, insn: &Lifted);
    /// After a picture was completed.
    fn frame(&mut self, bus: &dyn Bus);
}

/// What goes into a console besides the program.
#[derive(Default)]
pub struct Setup {
    pub saved: Option<Vec<u8>>,
    /// Those of [`Console::extras`] that were asked for.
    pub with: Vec<String>,
    /// The disc in the drive.
    pub disc: Option<PathBuf>,
}

impl Setup {
    pub fn has(&self, name: &str) -> bool {
        self.with.iter().any(|w| w == name)
    }
}

/// Builds a console with a cartridge.
pub type Insert = fn(&Data, Setup) -> Result<Box<dyn Bus>, String>;

/// What the host needs to know about a console.
#[derive(Clone, Copy)]
pub struct Console {
    pub controller: Controller,
    pub width: usize,
    pub height: usize,
    pub fps: f64,
    pub insert: Insert,
    /// Names and descriptions of optional hardware.
    pub extras: &'static [(&'static str, &'static str)],
    pub cpu: &'static lift_6502::Mos6502,
}

/// Put the pieces of a ROM back together. `offset` gives the place of an image
/// address in it, or `None` if it is not part of the ROM.
pub fn collect(data: &Data, offset: impl Fn(u64) -> Option<usize>) -> Vec<u8> {
    let mut out = Vec::new();
    for (addr, bytes) in data {
        if let Some(at) = offset(*addr) {
            if out.len() < at + bytes.len() {
                out.resize(at + bytes.len(), 0);
            }
            out[at..at + bytes.len()].copy_from_slice(bytes);
        }
    }
    out
}

/// Host call depth beyond which nested calls are refused (see `lift-llvm`).
const MAX_DEPTH: u32 = 1000;
const CACHE: usize = 1 << 14;
/// The guest PC once the host asked to stop. No code lives there, so every
/// lifted function unwinds.
const STOPPED: u32 = 0xffff_fff0;

struct Cached {
    at: u32,
    bytes: [u8; 8],
    insn: Rc<Lifted>,
}

/// `cpu` must stay first: lifted code gets a pointer to it, and the FFI layer
/// turns that back into a pointer to the whole machine.
#[repr(C)]
pub struct Machine {
    pub cpu: State,
    pub bus: Box<dyn Bus>,
    /// The time at which the budget is used up.
    deadline: u64,
    /// Clocks per cycle.
    scale: u32,
    model: &'static lift_6502::Mos6502,
    host: Host,
    stop: bool,
    program: Program,
    cache: Vec<Option<Cached>>,
    eval: Evaluator,
    sound: Vec<Sample>,
    /// Instructions executed by the interpreter.
    pub interpreted: u64,
    /// Where execution left lifted code, and how many instructions were then
    /// interpreted before it returned.
    pub missed: HashMap<u32, u64>,
    pub observer: Option<Box<dyn Observer>>,
}

struct Live<'a>(&'a dyn Bus);
impl CodeSource for Live<'_> {
    fn fetch8(&self, a: u64) -> Option<u8> {
        self.0.peek(a as u16)
    }
    fn fetch16(&self, _: u64) -> Option<u16> {
        None
    }
    fn fetch32(&self, _: u64) -> Option<u32> {
        None
    }
    fn patched(&self, a: u64) -> bool {
        self.0.patched(a as u16)
    }
}

impl Guest for Machine {
    fn reg(&mut self, r: RegId) -> u64 {
        self.cpu.reg(r)
    }
    fn set_reg(&mut self, r: RegId, v: u64) {
        self.cpu.set_reg(r, v)
    }
    fn load(&mut self, a: u64, _: Ty) -> u64 {
        self.load(a as u32) as u64
    }
    fn store(&mut self, a: u64, _: Ty, v: u64) {
        self.store(a as u32, v as u8)
    }
    fn intrinsic(&mut self, name: &'static str, _: &[u64]) -> u64 {
        unreachable!("unknown intrinsic {name}")
    }
    fn spend(&mut self, cycles: u64) {
        self.cpu.budget -= cycles as i32;
    }
}

impl Machine {
    pub fn new(program: Program, console: &Console, host: Host) -> Result<Box<Machine>, String> {
        let saved = host.config.save.as_ref().and_then(|p| lift_runtime::system::read_file(p));
        let with = host.config.with.clone();
        if let Some(name) = with.iter().find(|w| console.extras.iter().all(|e| e.0 != **w)) {
            let known: String = console.extras.iter().map(|(n, what)| format!("\n  {n:<16} {what}")).collect();
            let known = if known.is_empty() { " nothing".into() } else { known };
            return Err(format!("no hardware called {name}; for the {} there is:{known}", console.controller.name));
        }
        let disc = host.config.disc.clone();
        let mut m = Box::new(Machine {
            cpu: State { s: 0xfd, i: 1, pc: program.entry as u32, ..State::default() },
            bus: (console.insert)(&program.data, Setup { saved, with, disc })?,
            deadline: 0,
            scale: 1,
            model: console.cpu,
            host,
            stop: false,
            program,
            cache: std::iter::repeat_with(|| None).take(CACHE).collect(),
            eval: Evaluator::default(),
            sound: vec![],
            interpreted: 0,
            missed: HashMap::new(),
            observer: None,
        });
        m.scale = m.bus.clocks_per_cycle();
        let starts: Vec<u32> = m.program.functions.iter().map(|f| f.key as u32).collect();
        m.bus.set_lifted(&starts);
        m.reschedule();
        Ok(m)
    }

    fn now(&self) -> u64 {
        self.deadline.wrapping_sub((self.cpu.budget as i64 * self.scale as i64) as u64)
    }

    /// Choose the next time the hardware needs attention.
    fn reschedule(&mut self) {
        let now = self.now();
        // While an interrupt is masked, look at the mask before every block.
        let event = if self.bus.irq() { now } else { self.bus.next_event().clamp(now, now + (1 << 20)) };
        // The budget is exhausted when it is negative, not when it is zero.
        let cycles = (event - now).div_ceil(self.scale as u64) as i32 - 1;
        self.cpu.budget = cycles;
        self.deadline = now.wrapping_add((cycles as i64 * self.scale as i64) as u64);
    }

    fn after_access(&mut self) {
        self.deadline = self.deadline.wrapping_add(self.bus.take_stall() as u64);
        self.reschedule();
    }

    /// Addresses from [`PORTS`] on are ports.
    pub fn load(&mut self, a: u32) -> u8 {
        let now = self.now();
        let v = if a < PORTS { self.bus.read(a as u16, now) } else { self.bus.read_port((a - PORTS) as u16, now) };
        self.after_access();
        v
    }

    pub fn store(&mut self, a: u32, v: u8) {
        let now = self.now();
        if a < PORTS {
            self.bus.write(a as u16, v, now);
        } else {
            self.bus.write_port((a - PORTS) as u16, v, now);
            self.scale = self.bus.clocks_per_cycle();
            // With another scale the budget stands for another time.
            self.deadline = now.wrapping_add((self.cpu.budget as i64 * self.scale as i64) as u64);
        }
        self.after_access();
        while self.bus.asleep() && !self.stop {
            let now = self.now();
            let wait = self.bus.next_event().saturating_sub(now).max(1);
            self.deadline = self.deadline.wrapping_add(wait);
            self.catch_up();
            self.reschedule();
        }
    }

    /// Copy a block, as described at [`BLOCK`]. Nothing can interrupt it.
    pub fn block(&mut self, what: u64) {
        let [mut from, mut to, len] = [32, 16, 0].map(|n| (what >> n) as u16);
        let (step_from, step_to) = match (what >> 48) as u8 {
            0xc3 => (u16::MAX, u16::MAX),
            0xd3 => (1, 0),
            _ => (1, 1),
        };
        let (alternate_from, alternate_to) = ((what >> 48) as u8 == 0xf3, (what >> 48) as u8 == 0xe3);
        for n in 0..if len == 0 { 0x1_0000 } else { len as u32 } {
            let odd = n as u16 & 1;
            self.cpu.budget -= 6;
            let v = self.load(from.wrapping_add(if alternate_from { odd } else { 0 }) as u32);
            self.store(to.wrapping_add(if alternate_to { odd } else { 0 }) as u32, v);
            if !alternate_from {
                from = from.wrapping_add(step_from);
            }
            if !alternate_to {
                to = to.wrapping_add(step_to);
            }
        }
        self.remap();
    }

    pub fn resolve(&self, a: u16) -> u32 {
        self.bus.resolve(a)
    }

    /// The bank mapping may have changed. If the PC is somewhere else now, the
    /// lifted caller unwinds.
    pub fn remap(&mut self) {
        self.cpu.pc = self.bus.resolve(self.cpu.pc as u16);
    }

    fn push(&mut self, v: u8) {
        self.store((self.model.zero_page() | 0x100 | self.cpu.s as u16) as u32, v);
        self.cpu.s = self.cpu.s.wrapping_sub(1);
    }

    fn interrupt(&mut self, vector: u16) {
        self.cpu.budget -= 7;
        let pc = self.cpu.pc as u16;
        self.push((pc >> 8) as u8);
        self.push(pc as u8);
        self.push(self.cpu.p() & !0x20 | self.model.status_ones());
        self.cpu.i = 1;
        if self.model.interrupts_clear_decimal() {
            self.cpu.d = 0;
        }
        let lo = self.load(vector as u32);
        let hi = self.load(vector as u32 + 1);
        self.cpu.pc = self.bus.resolve(u16::from_le_bytes([lo, hi]));
    }

    /// Bring the hardware up to date, and the host.
    fn catch_up(&mut self) {
        let now = self.now();
        self.bus.sync(now);
        self.deadline = self.deadline.wrapping_add(self.bus.take_stall() as u64);
        if let Some(frame) = self.bus.take_frame() {
            self.host.interpreted(self.interpreted);
            match self.host.present(frame) {
                Some(inputs) => self.bus.set_input(&inputs),
                None => self.stop = true,
            }
            self.sound.clear();
            self.bus.take_sound(now, &mut self.sound);
            self.host.play(&self.sound);
            if lift_runtime::system::autosave_due(self.host.frame) {
                self.write_save();
            }
            if let Some(o) = &mut self.observer {
                o.frame(&*self.bus);
            }
        }
    }

    /// The budget ran out: let the hardware catch up and deliver interrupts.
    /// May change the PC, which makes lifted callers unwind.
    pub fn tick(&mut self) {
        self.catch_up();
        if self.stop {
            self.cpu.pc = STOPPED;
            return;
        }
        if self.bus.take_nmi() {
            self.interrupt(0xfffa);
        } else if self.bus.irq() && self.cpu.i == 0 {
            self.interrupt(self.bus.irq_vector());
        }
        // Hardware may have changed what is mapped, too.
        self.remap();
        self.reschedule();
    }

    /// Write what the console keeps without power, if the program changed it.
    fn write_save(&mut self) {
        if let (Some(path), Some(data)) = (&self.host.config.save, self.bus.save_data()) {
            if let Err(e) = lift_runtime::system::write_file(path, data) {
                lift_runtime::report!("cannot write {}: {e}", path.display());
            }
        }
    }

    pub fn run(&mut self) {
        self.run_until(None);
        self.write_save();
        if self.host.config.verbose {
            lift_runtime::report!("{} frames, {} instructions interpreted", self.host.frame, self.interpreted);
            if let Some((name, [native, interpreted])) = self.bus.chip_counts() {
                lift_runtime::report!("{name}: {native} instructions recompiled, {interpreted} interpreted");
            }
            let mut missed: Vec<_> = self.missed.iter().collect();
            missed.sort_by_key(|(k, n)| (std::cmp::Reverse(**n), **k));
            for (entry, n) in missed.iter().take(20) {
                lift_runtime::report!("  {n:>10} from {entry:#08x}");
            }
        }
    }

    /// A call from lifted code to an address it could not name.
    pub fn call_indirect(&mut self, ret: u32) {
        let depth = self.cpu.depth;
        if depth < MAX_DEPTH {
            self.cpu.depth += 1;
            self.run_until(Some(ret));
            self.cpu.depth = depth;
        }
    }

    /// Execute from the guest PC until it equals `until` or the host stops.
    /// Guest state lives entirely in `self`, so it does not matter which host
    /// frame ends up executing which guest code.
    fn run_until(&mut self, until: Option<u32>) {
        // Entry address of the current stretch of interpreted code.
        let mut missed = None;
        while !self.stop {
            self.remap();
            let pc = self.cpu.pc;
            if until == Some(pc) {
                return;
            }
            if let Some(f) = self.program.lookup(pc as u64) {
                // SAFETY: `f` was emitted for this ABI and gets a pointer
                // valid for the whole machine, derived from `self`.
                unsafe { f(self as *mut Machine as *mut c_void) };
                missed = None;
            } else {
                self.interpret_one();
                *self.missed.entry(*missed.get_or_insert(pc)).or_default() += 1;
            }
        }
    }

    fn interpret_one(&mut self) {
        let at = self.cpu.pc;
        if self.cpu.budget < 0 {
            self.tick();
            if self.cpu.pc != at {
                return;
            }
        }
        let a = at as u16;
        let Some(first) = self.bus.peek(a) else {
            return self.crash(&format!("execution left memory at {a:#06x}"));
        };
        // Compare the bytes, so code in RAM may change freely. Only block
        // transfers are longer than four.
        let long = matches!(first, 0x73 | 0xc3 | 0xd3 | 0xe3 | 0xf3);
        let more = |n: u16| if n > 3 && !long { None } else { self.bus.peek(a.wrapping_add(n)) };
        let bytes = std::array::from_fn(|n| if n == 0 { first } else { more(n as u16).unwrap_or(0) });
        let slot = (at as usize ^ at as usize >> 16) % CACHE;
        let insn = match &self.cache[slot] {
            Some(c) if c.at == at && c.bytes == bytes => c.insn.clone(),
            _ => {
                let Some(i) = self.model.lift(&Live(&*self.bus), CodeAddr::new(at as u64, 0)) else {
                    return self.crash(&format!("an instruction at {a:#06x} leaves memory"));
                };
                let insn = Rc::new(i);
                self.cache[slot] = Some(Cached { at, bytes, insn: insn.clone() });
                insn
            }
        };
        if let Some(o) = &mut self.observer {
            o.step(&*self.bus, a, &insn);
        }
        self.interpreted += 1;
        let mut eval = std::mem::take(&mut self.eval);
        let next = eval.step(&insn, self);
        self.eval = eval;
        match next {
            Next::Goto { addr, .. } => self.cpu.pc = addr as u32,
            Next::Syscall { name, arg, next } => {
                self.cpu.pc = next.addr as u32;
                match name {
                    SYNC => self.remap(),
                    JAM => self.jam(arg as u8),
                    BLOCK => self.block(arg),
                    _ => unreachable!("unknown trap {name}"),
                }
            }
        }
    }

    pub fn jam(&mut self, opcode: u8) {
        self.crash(&format!("the CPU locked up on opcode {opcode:#04x} before {:#06x}", self.cpu.pc as u16));
    }

    fn crash(&mut self, what: &str) {
        lift_runtime::report!("guest stopped: {what}");
        let c = &self.cpu;
        lift_runtime::report!("  a {:02x} x {:02x} y {:02x} s {:02x} p {:02x}", c.a, c.x, c.y, c.s, c.p());
        self.stop = true;
        self.cpu.pc = STOPPED;
    }
}
