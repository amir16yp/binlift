//! The part of a runtime that all 6502 consoles share: dispatching to lifted
//! code, interpreting the rest, keeping time, and delivering interrupts.
//!
//! A console is a [`Bus`]. It is told the exact cycle of every access and
//! catches up with it first, so effects within a scanline come out right even
//! though nothing is emulated in lock step.

use lift_6502::state::State;
use lift_6502::{JAM, SYNC};
pub use lift_6502::{MOS6502, RP2A03};
use lift_core::eval::{Evaluator, Host as Guest, Next};
use lift_core::{Architecture, CodeAddr, CodeSource, Lifted, RegId, Ty};
use lift_runtime::abi::Program;
use lift_runtime::sound::Sample;
use lift_runtime::{Controller, Frame, Host, Inputs};
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;

/// Pieces of the original image by address, as in [`Program::data`].
pub type Data<'a> = [(u64, &'a [u8])];

/// Everything on the other side of the CPU's pins. Times are in CPU cycles
/// since power-on; an access happens at the end of the cycle `now`.
pub trait Bus {
    fn read(&mut self, a: u16, now: u64) -> u8;
    fn write(&mut self, a: u16, v: u8, now: u64);
    /// Memory that can hold code, without side effects.
    fn peek(&self, a: u16) -> Option<u8>;
    /// The image address of what is mapped at a CPU address.
    fn resolve(&self, a: u16) -> u32;
    /// Let the hardware catch up.
    fn sync(&mut self, now: u64);
    /// When [`Bus::sync`] must be called at the latest, given what is known now.
    fn next_event(&self) -> u64;
    /// Cycles the CPU has been stopped for since the last call.
    fn take_stall(&mut self) -> u32;
    /// Whether an NMI has been requested since the last call.
    fn take_nmi(&mut self) -> bool;
    /// Level of the interrupt line.
    fn irq(&self) -> bool;
    /// A picture that was completed since the last call.
    fn take_frame(&mut self) -> Option<Frame<'_>>;
    /// Append the sound up to `now`, which is the time of the last sync.
    fn take_sound(&mut self, now: u64, out: &mut Vec<Sample>);
    fn set_input(&mut self, inputs: &Inputs);
    /// Battery-backed memory, if it was written to.
    fn save_data(&self) -> Option<&[u8]> {
        None
    }
}

/// Builds a console with a cartridge and save data.
pub type Insert = fn(&Data, Option<Vec<u8>>) -> Result<Box<dyn Bus>, String>;

/// What the host needs to know about a console.
#[derive(Clone, Copy)]
pub struct Console {
    pub controller: Controller,
    pub width: usize,
    pub height: usize,
    pub fps: f64,
    pub insert: Insert,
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
    bytes: [u8; 3],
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
}

impl Guest for Machine {
    fn reg(&mut self, r: RegId) -> u64 {
        self.cpu.reg(r)
    }
    fn set_reg(&mut self, r: RegId, v: u64) {
        self.cpu.set_reg(r, v)
    }
    fn load(&mut self, a: u64, _: Ty) -> u64 {
        self.load(a as u16) as u64
    }
    fn store(&mut self, a: u64, _: Ty, v: u64) {
        self.store(a as u16, v as u8)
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
        let saved = host.config.save.as_ref().and_then(|p| std::fs::read(p).ok());
        let mut m = Box::new(Machine {
            cpu: State { s: 0xfd, i: 1, pc: program.entry as u32, ..State::default() },
            bus: (console.insert)(&program.data, saved)?,
            deadline: 0,
            model: console.cpu,
            host,
            stop: false,
            program,
            cache: std::iter::repeat_with(|| None).take(CACHE).collect(),
            eval: Evaluator::default(),
            sound: vec![],
            interpreted: 0,
            missed: HashMap::new(),
        });
        m.reschedule();
        Ok(m)
    }

    fn now(&self) -> u64 {
        self.deadline.wrapping_sub(self.cpu.budget as i64 as u64)
    }

    /// Choose the next time the hardware needs attention.
    fn reschedule(&mut self) {
        let now = self.now();
        // While an interrupt is masked, look at the mask before every block.
        let event = if self.bus.irq() { now } else { self.bus.next_event().clamp(now, now + (1 << 20)) };
        // The budget is exhausted when it is negative, not when it is zero.
        self.cpu.budget = (event - now) as i32 - 1;
        self.deadline = event.wrapping_sub(1);
    }

    fn after_access(&mut self) {
        self.cpu.budget -= self.bus.take_stall() as i32;
        self.reschedule();
    }

    pub fn load(&mut self, a: u16) -> u8 {
        let now = self.now();
        let v = self.bus.read(a, now);
        self.after_access();
        v
    }

    pub fn store(&mut self, a: u16, v: u8) {
        let now = self.now();
        self.bus.write(a, v, now);
        self.after_access();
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
        self.store(0x100 | self.cpu.s as u16, v);
        self.cpu.s = self.cpu.s.wrapping_sub(1);
    }

    fn interrupt(&mut self, vector: u16) {
        self.cpu.budget -= 7;
        let pc = self.cpu.pc as u16;
        self.push((pc >> 8) as u8);
        self.push(pc as u8);
        self.push(self.cpu.p());
        self.cpu.i = 1;
        let lo = self.load(vector);
        let hi = self.load(vector + 1);
        self.cpu.pc = self.bus.resolve(u16::from_le_bytes([lo, hi]));
    }

    /// The budget ran out: let the hardware catch up and deliver interrupts.
    /// May change the PC, which makes lifted callers unwind.
    pub fn tick(&mut self) {
        let now = self.now();
        self.bus.sync(now);
        self.cpu.budget -= self.bus.take_stall() as i32;
        if let Some(frame) = self.bus.take_frame() {
            match self.host.present(frame) {
                Some(inputs) => self.bus.set_input(&inputs),
                None => self.stop = true,
            }
            self.sound.clear();
            self.bus.take_sound(now, &mut self.sound);
            self.host.play(&self.sound);
        }
        if self.stop {
            self.cpu.pc = STOPPED;
            return;
        }
        if self.bus.take_nmi() {
            self.interrupt(0xfffa);
        } else if self.bus.irq() && self.cpu.i == 0 {
            self.interrupt(0xfffe);
        }
        self.reschedule();
    }

    pub fn run(&mut self) {
        self.run_until(None);
        if let (Some(path), Some(data)) = (&self.host.config.save, self.bus.save_data()) {
            if let Err(e) = std::fs::write(path, data) {
                eprintln!("cannot write {}: {e}", path.display());
            }
        }
        if self.host.config.verbose {
            eprintln!("{} frames, {} instructions interpreted", self.host.frame, self.interpreted);
            let mut missed: Vec<_> = self.missed.iter().collect();
            missed.sort_by_key(|(k, n)| (std::cmp::Reverse(**n), **k));
            for (entry, n) in missed.iter().take(20) {
                eprintln!("  {n:>10} from {entry:#08x}");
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
        let rest = |n| self.bus.peek(a.wrapping_add(n)).unwrap_or(0);
        // Compare the bytes, so code in RAM may change freely.
        let bytes = [first, rest(1), rest(2)];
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
                    _ => unreachable!("unknown trap {name}"),
                }
            }
        }
    }

    pub fn jam(&mut self, opcode: u8) {
        self.crash(&format!("the CPU locked up on opcode {opcode:#04x} before {:#06x}", self.cpu.pc as u16));
    }

    fn crash(&mut self, what: &str) {
        eprintln!("guest stopped: {what}");
        let c = &self.cpu;
        eprintln!("  a {:02x} x {:02x} y {:02x} s {:02x} p {:02x}", c.a, c.x, c.y, c.s, c.p());
        self.stop = true;
        self.cpu.pc = STOPPED;
    }
}
