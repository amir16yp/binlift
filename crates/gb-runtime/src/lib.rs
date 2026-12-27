//! Game Boy and Game Boy Color for recompiled cartridges: dispatching to
//! lifted code, interpreting the rest, keeping time, delivering interrupts, and
//! the hardware.
//!
//! The hardware is told the exact cycle of every access and catches up with it
//! first, so nothing is emulated in lock step. Not implemented: the link cable,
//! the infrared port, effects within a single line of the picture, and the
//! restrictions on reaching video memory while it is drawn.

mod apu;
mod boards;
mod bus;
mod cart;
mod ppu;

use bus::Bus;
use cart::{Cart, CLOCK};
use lift_core::eval::{Evaluator, Host as Guest, Next};
use lift_core::{Architecture, CodeAddr, CodeSource, Flow, Lifted, RegId, Ty};
use lift_runtime::abi::Program;
use lift_runtime::sound::Sample;
use lift_runtime::{Arrivals, Button, Config, Controller, Explorer, Frame, Host, RamCode, Stays};
use lift_sm83::{State, HALT, JAM, SM83, STOP, SYNC};
use ppu::{HEIGHT, LINE, LINES, WIDTH};
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;

pub const FPS: f64 = CLOCK as f64 / (LINE * LINES as u64) as f64;

pub const CONTROLLER: Controller = Controller {
    id: "gb",
    name: "Game Boy",
    players: {
        use Button::*;
        &[&[Up, Down, Left, Right, A, B, Start, Select]]
    },
};

/// Names and descriptions of optional hardware.
const EXTRAS: &[(&str, &str)] = &[("dmg", "an original Game Boy, also for programs that can use colour")];

/// Host call depth beyond which nested calls are refused (see `lift-llvm`).
const MAX_DEPTH: u32 = 1000;
const CACHE: usize = 1 << 14;
/// The guest PC once the host asked to stop. No code lives there, so every
/// lifted function unwinds.
const STOPPED: u32 = 0xffff_fff0;

struct Cached {
    at: u32,
    bytes: [u8; 4],
    insn: Rc<Lifted>,
}

/// `cpu` must stay first: lifted code gets a pointer to it, and the FFI layer
/// turns that back into a pointer to the whole machine.
#[repr(C)]
pub struct Machine {
    pub cpu: State,
    bus: Box<Bus>,
    /// The time at which the budget is used up.
    deadline: u64,
    /// Ticks per machine cycle.
    scale: u32,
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
    /// Filled in during a trial run.
    watch: Option<Arrivals>,
    /// What a trial run executed in RAM.
    stays: Stays,
    /// Lifted copies of code that runs in RAM: number, address and bytes.
    ram_code: Vec<(u64, u32, &'static [u8])>,
}

struct Live<'a>(&'a Bus);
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
    pub fn new(program: Program, host: Host) -> Result<Box<Machine>, String> {
        let saved = host.config.save.as_ref().and_then(|p| lift_runtime::system::read_file(p));
        let with = &host.config.with;
        if let Some(name) = with.iter().find(|w| EXTRAS.iter().all(|e| e.0 != **w)) {
            let known: String = EXTRAS.iter().map(|(n, what)| format!("\n  {n:<16} {what}")).collect();
            return Err(format!("no hardware called {name}; for the Game Boy there is:{known}"));
        }
        let original = with.iter().any(|w| w == "dmg");
        let cart = Cart::new(&program.data, saved)?;
        let colour = cart.header.colour && !original;
        // What the firmware leaves behind. Programs tell the consoles apart by A.
        let mut cpu = State { sp: 0xfffe, pc: program.entry as u32, ..State::default() };
        if colour {
            (cpu.a, cpu.zf, cpu.d, cpu.e, cpu.l) = (0x11, 1, 0xff, 0x56, 0x0d);
        } else {
            (cpu.a, cpu.c, cpu.e, cpu.h, cpu.l) = (0x01, 0x13, 0xd8, 0x01, 0x4d);
            (cpu.zf, cpu.hf, cpu.cf) = (1, 1, 1);
        }
        let mut m = Box::new(Machine {
            cpu,
            bus: Box::new(Bus::new(cart, colour)),
            deadline: 0,
            scale: 4,
            host,
            stop: false,
            program,
            cache: std::iter::repeat_with(|| None).take(CACHE).collect(),
            eval: Evaluator::default(),
            sound: vec![],
            interpreted: 0,
            missed: HashMap::new(),
            watch: None,
            stays: Stays::default(),
            ram_code: vec![],
        });
        for &(addr, bytes) in &m.program.data {
            if addr >= lift_core::image::RAM_CODE {
                m.ram_code.push(((addr >> 32) & 0xffff, addr as u32, bytes));
            }
        }
        // The processor is the faster one for a picture this small.
        if m.host.config.hardware && !m.host.config.software {
            match m.bus.ppu.use_hardware() {
                Ok(name) if m.host.config.verbose => lift_runtime::report!("drawing on {name}"),
                Ok(_) => {}
                Err(e) => lift_runtime::report!("drawing without the graphics card: {e}"),
            }
        }
        m.reschedule();
        Ok(m)
    }

    fn now(&self) -> u64 {
        self.deadline.wrapping_sub((self.cpu.budget as i64 * self.scale as i64) as u64)
    }

    /// Choose the next time the hardware needs attention.
    fn reschedule(&mut self) {
        let now = self.now();
        // While an interrupt waits to be enabled, look before every block.
        let event =
            if self.bus.pending() != 0 { now } else { self.bus.next_event().clamp(now, now.saturating_add(1 << 20)) };
        // The budget is exhausted when it is negative, not when it is zero.
        let cycles = (event - now).div_ceil(self.scale as u64) as i32 - 1;
        self.cpu.budget = cycles;
        self.deadline = now.wrapping_add((cycles as i64 * self.scale as i64) as u64);
    }

    fn after_access(&mut self) {
        self.deadline = self.deadline.wrapping_add(std::mem::take(&mut self.bus.stall) as u64);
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

    /// Bring the hardware up to date, and the host.
    fn catch_up(&mut self) {
        let now = self.now();
        self.bus.sync(now);
        self.deadline = self.deadline.wrapping_add(std::mem::take(&mut self.bus.stall) as u64);
        if std::mem::take(&mut self.bus.ppu.frame_done) {
            self.bus.ppu.complete();
            let frame = Frame { width: WIDTH, height: HEIGHT, pixels: &self.bus.ppu.pixels };
            self.host.interpreted(self.interpreted);
            match self.host.present(frame) {
                Some(inputs) => self.bus.set_input(inputs[0]),
                None => self.stop = true,
            }
            self.sound.clear();
            self.bus.apu.take_sound(now, &mut self.sound);
            self.host.play(&self.sound);
            if lift_runtime::system::autosave_due(self.host.frame) {
                self.write_save();
            }
        }
    }

    /// Let time pass without the CPU, up to the next event.
    fn wait(&mut self) {
        let now = self.now();
        let wait = self.bus.next_event().saturating_sub(now).clamp(1, 1 << 20);
        self.deadline = self.deadline.wrapping_add(wait);
        self.catch_up();
    }

    fn interrupt(&mut self) {
        let pending = self.bus.pending();
        let n = pending.trailing_zeros();
        self.bus.acknowledge(1 << n);
        self.cpu.ime = 0;
        self.cpu.budget -= 3;
        let pc = self.cpu.pc as u16;
        for byte in [(pc >> 8) as u8, pc as u8] {
            self.cpu.sp = self.cpu.sp.wrapping_sub(1);
            self.cpu.budget -= 1;
            self.store(self.cpu.sp, byte);
        }
        self.cpu.pc = self.bus.resolve(0x40 + 8 * n as u16);
    }

    /// The budget ran out: let the hardware catch up and deliver interrupts.
    /// May change the PC, which makes lifted callers unwind.
    pub fn tick(&mut self) {
        self.catch_up();
        if self.stop {
            self.cpu.pc = STOPPED;
            return;
        }
        if self.bus.pending() != 0 && self.cpu.ime != 0 {
            self.interrupt();
        }
        self.remap();
        self.reschedule();
    }

    /// `HALT`: sleep until an interrupt is requested. It is taken at the next
    /// tick, which is due at once.
    pub fn halt(&mut self) {
        while self.bus.pending() == 0 && !self.stop {
            self.wait();
        }
        if self.stop {
            self.cpu.pc = STOPPED;
        }
        self.reschedule();
    }

    /// `STOP`: switch the speed of a Game Boy Color, or sleep until a button
    /// is pressed.
    pub fn stop_instruction(&mut self) {
        let now = self.now();
        if self.bus.switch_speed(now) {
            // With another scale the budget stands for another time.
            self.scale = self.bus.scale();
            self.deadline = now.wrapping_add((self.cpu.budget as i64 * self.scale as i64) as u64);
            self.reschedule();
        } else {
            let enabled = std::mem::replace(&mut self.bus.enabled, 0x10);
            self.halt();
            self.bus.enabled = enabled;
            self.reschedule();
        }
    }

    /// Write what the console keeps without power, if the program changed it.
    fn write_save(&mut self) {
        let now = self.now();
        if let (Some(path), Some(data)) = (&self.host.config.save, self.bus.cart.save_data(now)) {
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
            if let Some(f) = self.lookup(pc) {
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

    /// The lifted function starting at or continuing from `pc`.
    fn lookup(&self, pc: u32) -> Option<lift_runtime::abi::LiftedFn> {
        if pc & 0xffff < 0x8000 {
            return self.program.lookup(pc as u64);
        }
        // Only a copy of what is in memory now will do.
        self.ram_code.iter().find_map(|&(number, ram, bytes)| {
            let inside = (pc.wrapping_sub(ram) as usize) < bytes.len();
            let same = || (0..).zip(bytes).all(|(n, &b)| self.bus.peek((ram as u16).wrapping_add(n)) == Some(b));
            (inside && same()).then(|| self.program.lookup(number << 32 | pc as u64))?
        })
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
        if self.bus.peek(a).is_none() {
            return self.crash(&format!("execution left memory at {a:#06x}"));
        }
        // Compare the bytes, so code in RAM may change freely.
        let bytes = std::array::from_fn(|n| self.bus.peek(a.wrapping_add(n as u16)).unwrap_or(0));
        let slot = (at as usize ^ at as usize >> 16) % CACHE;
        let insn = match &self.cache[slot] {
            Some(c) if c.at == at && c.bytes == bytes => c.insn.clone(),
            _ => {
                let Some(i) = SM83.lift(&Live(&self.bus), CodeAddr::new(at as u64, 0)) else {
                    return self.crash(&format!("an instruction at {a:#06x} leaves memory"));
                };
                let insn = Rc::new(i);
                self.cache[slot] = Some(Cached { at, bytes, insn: insn.clone() });
                insn
            }
        };
        if let Some(w) = &mut self.watch {
            let in_ram = at & 0xffff >= 0x8000;
            self.stays.runs(at, in_ram.then(|| &bytes[..insn.size as usize]));
            let next = (insn.flow == Flow::Next).then(|| (at + insn.size) as u64);
            w.visit(at as u64, next, bytes[0] == 0xd9);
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
                    HALT => self.halt(),
                    STOP => self.stop_instruction(),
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
        lift_runtime::report!("guest stopped: {what}");
        let c = &self.cpu;
        lift_runtime::report!(
            "  af {:02x}{:02x} bc {:02x}{:02x} de {:02x}{:02x} hl {:02x}{:02x} sp {:04x}",
            c.a,
            c.f(),
            c.b,
            c.c,
            c.d,
            c.e,
            c.h,
            c.l,
            c.sp
        );
        self.stop = true;
        self.cpu.pc = STOPPED;
    }
}

/// Interpret a program for some pictures and report where it went other than
/// straight on.
pub fn observe(program: Program, frames: u64) -> Result<(Vec<u64>, Vec<RamCode>), String> {
    let config = Config { frames: Some(frames), headless: true, mute: true, software: true, ..Config::default() };
    let host = Host::with_backend(config, Box::new(Explorer::default()));
    let mut m = Machine::new(program, host)?;
    m.watch = Some(Arrivals::default());
    m.run();
    let at = m.watch.take().map(|w| w.at.into_iter().collect()).unwrap_or_default();
    Ok((at, std::mem::take(&mut m.stays).finish()))
}

/// Run a program, lifted or not, until the host stops it.
pub fn play(program: Program, mut config: Config) -> Result<(), String> {
    config.fps = FPS;
    let host = Host::open(config, CONTROLLER, WIDTH, HEIGHT)?;
    Machine::new(program, host)?.run();
    Ok(())
}

#[cfg(test)]
mod tests;
