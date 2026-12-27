//! The Sega Master System for recompiled cartridges: dispatching to lifted
//! code, interpreting the rest, keeping time, delivering interrupts, and the
//! hardware.
//!
//! The video hardware catches up line by line before every access. The timing is
//! that of a 60 Hz console. Not implemented: the FM sound unit, the light gun,
//! paddles, the card slot and 3-D glasses.

mod bus;
mod cart;
mod psg;
mod vdp;

/// The sound chip, which the Mega Drive has too.
pub use psg::Psg;

use bus::Bus;
use cart::Cart;
use lift_core::eval::{Evaluator, Host as Guest, Next};
use lift_core::{Architecture, CodeAddr, CodeSource, Flow, Lifted, RegId, Ty};
use lift_runtime::abi::Program;
use lift_runtime::sound::Sample;
use lift_runtime::{Arrivals, Button, Config, Controller, Explorer, Frame, Host};
use lift_z80::{State, HALT, SYNC, Z80};
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;
use vdp::{HEIGHT, LINE, LINES, WIDTH};

pub const CLOCK: u64 = 3_579_545;
pub const FPS: f64 = CLOCK as f64 / (LINE * LINES) as f64;

pub const CONTROLLER: Controller = Controller {
    id: "sms",
    name: "Master System",
    players: {
        use Button::*;
        &[&[Up, Down, Left, Right, A, B, Start, Select], &[Up, Down, Left, Right, A, B]]
    },
};

/// Names and descriptions of optional hardware.
const EXTRAS: &[(&str, &str)] = &[("japanese", "a Japanese console, which some programs change their language for")];

/// Host call depth beyond which nested calls are refused (see `lift-llvm`).
const MAX_DEPTH: u32 = 1000;
const CACHE: usize = 1 << 14;
/// The guest PC once the host asked to stop. No code lives there, so every
/// lifted function unwinds.
const STOPPED: u32 = 0xffff_fff0;

struct Cached {
    at: u32,
    bytes: [u8; 6],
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
}

struct Live<'a>(&'a Bus);
impl CodeSource for Live<'_> {
    fn fetch8(&self, a: u64) -> Option<u8> {
        Some(self.0.peek(a as u16))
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
    pub fn new(program: Program, host: Host) -> Result<Box<Machine>, String> {
        let saved = host.config.save.as_ref().and_then(|p| lift_runtime::system::read_file(p));
        let with = &host.config.with;
        if let Some(name) = with.iter().find(|w| EXTRAS.iter().all(|e| e.0 != **w)) {
            let known: String = EXTRAS.iter().map(|(n, what)| format!("\n  {n:<16} {what}")).collect();
            return Err(format!("no hardware called {name}; for the Master System there is:{known}"));
        }
        let japanese = with.iter().any(|w| w == "japanese");
        let cart = Cart::new(&program.data, saved)?;
        // The stack is where the firmware leaves it.
        let cpu = State { sp: 0xdff0, pc: program.entry as u32, ..State::default() };
        let mut m = Box::new(Machine {
            cpu,
            bus: Box::new(Bus::new(cart, japanese)),
            deadline: 0,
            host,
            stop: false,
            program,
            cache: std::iter::repeat_with(|| None).take(CACHE).collect(),
            eval: Evaluator::default(),
            sound: vec![],
            interpreted: 0,
            missed: HashMap::new(),
            watch: None,
        });
        // The processor is the faster one for a picture this small.
        if m.host.config.hardware && !m.host.config.software {
            match m.bus.vdp.use_hardware() {
                Ok(name) if m.host.config.verbose => lift_runtime::report!("drawing on {name}"),
                Ok(_) => {}
                Err(e) => lift_runtime::report!("drawing without the graphics card: {e}"),
            }
        }
        m.reschedule();
        Ok(m)
    }

    fn now(&self) -> u64 {
        self.deadline.wrapping_sub(self.cpu.budget as i64 as u64)
    }

    /// Whether an interrupt would be taken now.
    fn due(&self) -> bool {
        self.bus.pause || (self.bus.vdp.interrupt() && self.cpu.iff1 != 0)
    }

    /// Choose the next time the hardware needs attention.
    fn reschedule(&mut self) {
        let now = self.now();
        // While an interrupt waits to be enabled, look before every block.
        let waiting = self.bus.pause || self.bus.vdp.interrupt();
        let event = if waiting { now } else { self.bus.vdp.next_event().max(now) };
        // The budget is exhausted when it is negative, not when it is zero.
        self.cpu.budget = (event - now) as i32 - 1;
        self.deadline = now.wrapping_add(self.cpu.budget as i64 as u64);
    }

    pub fn load(&mut self, a: u32) -> u8 {
        let now = self.now();
        let v = self.bus.read(a, now);
        self.reschedule();
        v
    }

    pub fn store(&mut self, a: u32, v: u8) {
        let now = self.now();
        self.bus.write(a, v, now);
        self.reschedule();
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
        self.bus.vdp.sync(now);
        if std::mem::take(&mut self.bus.vdp.frame_done) {
            self.bus.vdp.complete();
            let frame = Frame { width: WIDTH, height: HEIGHT, pixels: &self.bus.vdp.pixels };
            self.host.interpreted(self.interpreted);
            match self.host.present(frame) {
                Some(inputs) => self.bus.set_input(inputs),
                None => self.stop = true,
            }
            self.sound.clear();
            self.bus.psg.take_sound(now, &mut self.sound);
            self.host.play(&self.sound);
            if lift_runtime::system::autosave_due(self.host.frame) {
                self.write_save();
            }
        }
    }

    /// Let time pass without the CPU, up to the next event.
    fn wait(&mut self) {
        let now = self.now();
        let wait = self.bus.vdp.next_event().saturating_sub(now).max(1);
        self.deadline = self.deadline.wrapping_add(wait);
        self.catch_up();
    }

    fn interrupt(&mut self) {
        let to = if std::mem::take(&mut self.bus.pause) {
            // Cannot be disabled, and remembers whether interrupts were.
            self.cpu.iff2 = self.cpu.iff1;
            self.cpu.budget -= 11;
            0x66
        } else {
            self.cpu.iff2 = 0;
            self.cpu.budget -= 13;
            if self.cpu.im == 2 {
                // Nothing drives the data bus, so the vector is at `$xxFF`.
                let at = (self.cpu.i as u32) << 8 | 0xff;
                let low = self.load(at);
                low as u16 | (self.load((at + 1) & 0xffff) as u16) << 8
            } else {
                0x38
            }
        };
        self.cpu.iff1 = 0;
        let pc = self.cpu.pc as u16;
        for byte in [(pc >> 8) as u8, pc as u8] {
            self.cpu.sp = self.cpu.sp.wrapping_sub(1);
            self.store(self.cpu.sp as u32, byte);
        }
        self.cpu.pc = self.bus.resolve(to);
    }

    /// The budget ran out: let the hardware catch up and deliver interrupts.
    /// May change the PC, which makes lifted callers unwind.
    pub fn tick(&mut self) {
        self.catch_up();
        if self.stop {
            self.cpu.pc = STOPPED;
            return;
        }
        if self.due() {
            self.interrupt();
        }
        self.remap();
        self.reschedule();
    }

    /// `HALT`: sleep until an interrupt is taken, which happens at the next
    /// tick, due at once.
    pub fn halt(&mut self) {
        while !self.due() && !self.stop {
            self.wait();
        }
        if self.stop {
            self.cpu.pc = STOPPED;
        }
        self.reschedule();
    }

    /// Write what the console keeps without power, if the program changed it.
    fn write_save(&mut self) {
        if let (Some(path), Some(data)) = (&self.host.config.save, self.bus.cart.save_data()) {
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
        // Compare the bytes, so code in RAM may change freely. The longest
        // instruction, after `EI`, has five.
        let bytes = std::array::from_fn(|n| self.bus.peek(a.wrapping_add(n as u16)));
        let slot = (at as usize ^ at as usize >> 16) % CACHE;
        let insn = match &self.cache[slot] {
            Some(c) if c.at == at && c.bytes == bytes => c.insn.clone(),
            _ => {
                let Some(i) = Z80.lift(&Live(&self.bus), CodeAddr::new(at as u64, 0)) else {
                    return self.crash(&format!("an instruction at {a:#06x} leaves memory"));
                };
                let insn = Rc::new(i);
                self.cache[slot] = Some(Cached { at, bytes, insn: insn.clone() });
                insn
            }
        };
        if let Some(w) = &mut self.watch {
            let next = (insn.flow == Flow::Next).then(|| (at + insn.size) as u64);
            w.visit(at as u64, next, bytes[..2] == [0xed, 0x4d]);
        }
        self.interpreted += 1;
        let mut eval = std::mem::take(&mut self.eval);
        let next = eval.step(&insn, self);
        self.eval = eval;
        match next {
            Next::Goto { addr, .. } => self.cpu.pc = addr as u32,
            Next::Syscall { name, next, .. } => {
                self.cpu.pc = next.addr as u32;
                match name {
                    SYNC => self.remap(),
                    HALT => self.halt(),
                    _ => unreachable!("unknown trap {name}"),
                }
            }
        }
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
pub fn observe(program: Program, frames: u64) -> Result<Vec<u64>, String> {
    let config = Config { frames: Some(frames), headless: true, mute: true, software: true, ..Config::default() };
    let host = Host::with_backend(config, Box::new(Explorer::default()));
    let mut m = Machine::new(program, host)?;
    m.watch = Some(Arrivals::default());
    m.run();
    Ok(m.watch.take().map(|w| w.at.into_iter().collect()).unwrap_or_default())
}

/// Run a program, lifted or not, until the host stops it.
pub fn play(program: Program, mut config: Config) -> Result<(), String> {
    config.fps = FPS;
    let host = Host::open(config, CONTROLLER, WIDTH, HEIGHT)?;
    Machine::new(program, host)?.run();
    Ok(())
}
