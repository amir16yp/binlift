//! The Super Nintendo around the CPU: dispatching to lifted code, interpreting
//! the rest (what runs from RAM, or was not found), keeping time and
//! delivering interrupts.
//!
//! Effects within a line are seen from the next line on, as pictures are drawn
//! a line at a time. Coprocessors, light guns and mice are not provided.

mod apu;
mod bus;
mod dsp;
mod ppu;
mod spc700;

pub use bus::Bus;
use lift_65816::state::{State, MODE_E, MODE_RESET};
use lift_65816::{CPU, DECIMAL, STP, WAI};
use lift_core::eval::{Evaluator, Host as Guest, Next};
use lift_core::{Architecture, CodeAddr, CodeSource, Lifted, RegId, Ty};
use lift_runtime::abi::Program;
use lift_runtime::sound::Sample;
use lift_runtime::{Button, Config, Controller, Explorer, Frame, Host};
use lift_snes::{Mapping, HEADER};
pub use ppu::{HEIGHT, WIDTH};
use std::collections::{BTreeSet, HashMap};
use std::ffi::c_void;
use std::rc::Rc;

const PAD: &[Button] = {
    use Button::*;
    &[Up, Down, Left, Right, A, B, X, Y, L, R, Start, Select]
};

pub const CONTROLLER: Controller = Controller { id: "snes", name: "Super Nintendo", players: &[PAD, PAD] };

/// Host call depth beyond which nested calls are refused (see `lift-llvm`).
const MAX_DEPTH: u32 = 1000;
const CACHE: usize = 1 << 14;
/// The guest PC once the host asked to stop. No code lives there, so every
/// lifted function unwinds.
const STOPPED: u32 = 0xffff_fff0;

/// An address with its mode, as the function table and `lift-llvm` have it.
fn key(pc: u32, mode: u8) -> u64 {
    pc as u64 | (mode as u64) << lift_65816::state::LAYOUT.mode_shift
}

struct Cached {
    at: u64,
    bytes: [u8; 4],
    insn: Rc<Lifted>,
}

/// Where interpreted execution arrived other than from the instruction before.
#[derive(Default)]
struct Watch {
    arrivals: BTreeSet<u64>,
    expected: u64,
}

/// `cpu` must stay first: lifted code gets a pointer to it, and the FFI layer
/// turns that back into a pointer to the whole machine.
#[repr(C)]
pub struct Machine {
    pub cpu: State,
    pub bus: Bus,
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
    pub missed: HashMap<u64, u64>,
    watch: Option<Watch>,
}

struct Live<'a>(&'a Bus);
impl CodeSource for Live<'_> {
    fn fetch8(&self, a: u64) -> Option<u8> {
        self.0.peek(a as u32)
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
    fn intrinsic(&mut self, name: &'static str, a: &[u64]) -> u64 {
        assert_eq!(name, DECIMAL, "unknown intrinsic");
        lift_65816::decimal(a[0] as u32, a[1] as u32, a[2] as u32) as u64
    }
    fn spend(&mut self, cycles: u64) {
        self.cpu.budget -= cycles as i32;
    }
}

/// What the cartridge header of the lifted image says.
struct Cartridge {
    rom: Vec<u8>,
    mapping: Mapping,
    ram: usize,
    pal: bool,
    battery: bool,
}

fn cartridge(data: &[(u64, &[u8])]) -> Result<Cartridge, String> {
    let header = data.iter().find(|d| d.0 == HEADER).map(|d| d.1).filter(|h| h.len() >= 12);
    let header = header.ok_or("the program has no cartridge header")?;
    let word = |n: usize| u32::from_le_bytes(header[n..n + 4].try_into().unwrap()) as usize;
    let mapping = match header[0] {
        0 => Mapping::LoRom,
        1 => Mapping::HiRom,
        _ => Mapping::ExHiRom,
    };
    let rom = lift_snes::rom_of(mapping, word(1), data.iter().copied());
    Ok(Cartridge { rom, mapping, ram: word(8), pal: header[5] != 0, battery: matches!(header[7] & 15, 2 | 5 | 6) })
}

impl Machine {
    pub fn new(program: Program, mut config: Config) -> Result<Box<Machine>, String> {
        if let Some(name) = config.with.first() {
            return Err(format!("no hardware called {name}; for the Super Nintendo there is nothing"));
        }
        let cart = cartridge(&program.data)?;
        config.fps = Bus::frames_per_second(cart.pal);
        if !cart.battery {
            config.save = None;
        }
        let mut bus = Bus::new(cart.rom, cart.mapping, cart.ram, cart.pal);
        if let Some(saved) = config.save.as_ref().and_then(|p| std::fs::read(p).ok()) {
            let n = saved.len().min(bus.sram.len());
            bus.sram[..n].copy_from_slice(&saved[..n]);
        }
        let host = Host::open(config, CONTROLLER, WIDTH, HEIGHT)?;
        Ok(Self::with_host(program, bus, host))
    }

    fn with_host(program: Program, bus: Bus, host: Host) -> Box<Machine> {
        let pc = program.entry as u32 & 0xff_ffff;
        let mut m = Box::new(Machine {
            cpu: State { s: 0x1ff, i: 1, mode: MODE_RESET, pc, ..State::default() },
            bus,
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
        m.reschedule();
        m
    }

    fn now(&self) -> u64 {
        self.deadline.wrapping_sub(self.cpu.budget as i64 as u64)
    }

    /// Choose the next time the hardware needs attention.
    fn reschedule(&mut self) {
        let now = self.now();
        // While an interrupt is pending, look at the mask before every block.
        let event = if self.bus.irq || self.bus.nmi { now } else { self.bus.next_event().max(now) };
        // The budget is exhausted when it is negative, not when it is zero.
        let cycles = (event - now) as i32 - 1;
        self.cpu.budget = cycles;
        self.deadline = now.wrapping_add(cycles as i64 as u64);
    }

    pub fn load(&mut self, a: u32) -> u8 {
        let now = self.now();
        let v = self.bus.read(a & 0xff_ffff, now);
        // Only registers can change what happens next.
        if a & 0x40_0000 == 0 && (0x2000..0x6000).contains(&(a & 0xffff)) {
            self.reschedule();
        }
        v
    }

    pub fn store(&mut self, a: u32, v: u8) {
        let now = self.now();
        self.bus.write(a & 0xff_ffff, v, now);
        if a & 0x40_0000 == 0 && (0x2000..0x6000).contains(&(a & 0xffff)) {
            self.deadline = self.deadline.wrapping_add(self.bus.take_stall());
            self.reschedule();
        }
    }

    /// Bring the hardware up to date, and the host.
    fn catch_up(&mut self) {
        let now = self.now();
        self.bus.sync(now);
        self.deadline = self.deadline.wrapping_add(self.bus.take_stall());
        if std::mem::take(&mut self.bus.frame_ready) {
            let frame = Frame { width: WIDTH, height: HEIGHT, pixels: self.bus.picture() };
            match self.host.present(frame) {
                Some(inputs) => self.bus.set_input(&inputs),
                None => self.stop = true,
            }
            self.bus.apu.run(now);
            self.sound.clear();
            self.bus.apu.take_sound(&mut self.sound);
            self.host.play(&self.sound);
        }
    }

    fn push(&mut self, v: u8) {
        self.store(self.cpu.s as u32, v);
        let mut s = self.cpu.s.wrapping_sub(1);
        if self.cpu.mode & MODE_E != 0 {
            s = 0x100 | s & 0xff;
        }
        self.cpu.s = s;
    }

    fn interrupt(&mut self, native: u32, emulation: u32) {
        let pc = self.cpu.pc;
        let e = self.cpu.mode & MODE_E != 0;
        self.cpu.budget -= 56;
        if !e {
            self.push((pc >> 16) as u8);
        }
        self.push((pc >> 8) as u8);
        self.push(pc as u8);
        // The break flag is clear.
        self.push(if e { self.cpu.p() & !0x10 } else { self.cpu.p() });
        self.cpu.i = 1;
        self.cpu.d = 0;
        let vector = if e { emulation } else { native };
        let lo = self.load(vector);
        let hi = self.load(vector + 1);
        self.cpu.pc = u16::from_le_bytes([lo, hi]) as u32;
    }

    fn poll_interrupts(&mut self) {
        if std::mem::take(&mut self.bus.nmi) {
            self.interrupt(0xffea, 0xfffa);
        } else if self.bus.irq && self.cpu.i == 0 {
            self.interrupt(0xffee, 0xfffe);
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
        self.poll_interrupts();
        self.reschedule();
    }

    /// Let time pass until the hardware's next event.
    fn idle(&mut self) {
        let now = self.now();
        self.deadline = self.deadline.wrapping_add(self.bus.next_event().saturating_sub(now).max(1));
        self.catch_up();
        self.reschedule();
    }

    /// `WAI`: sleep until an interrupt is requested, masked or not.
    pub fn wait(&mut self) {
        while !(self.bus.nmi || self.bus.irq || self.stop) {
            self.idle();
        }
        if self.stop {
            self.cpu.pc = STOPPED;
        } else {
            self.poll_interrupts();
            self.reschedule();
        }
    }

    /// `STP`: nothing but a reset wakes the CPU again. Pictures go on.
    pub fn halt(&mut self) {
        while !self.stop {
            self.idle();
        }
        self.cpu.pc = STOPPED;
    }

    pub fn run(&mut self) {
        self.run_until(None);
        if let (Some(path), true) = (&self.host.config.save, self.bus.sram_written) {
            if let Err(e) = std::fs::write(path, &self.bus.sram) {
                eprintln!("cannot write {}: {e}", path.display());
            }
        }
        if self.host.config.verbose {
            eprintln!("{} frames, {} instructions interpreted", self.host.frame, self.interpreted);
            let mut missed: Vec<_> = self.missed.iter().collect();
            missed.sort_by_key(|(k, n)| (std::cmp::Reverse(**n), **k));
            for (entry, n) in missed.iter().take(20) {
                eprintln!("  {n:>10} from {:#08x} in mode {}", *entry & 0xff_ffff, *entry >> 24);
            }
        }
    }

    /// A call from lifted code to an address it could not name. `ret` is the
    /// address and mode to come back with.
    pub fn call_indirect(&mut self, ret: u64) {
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
    fn run_until(&mut self, until: Option<u64>) {
        // Entry of the current stretch of interpreted code.
        let mut missed = None;
        while !self.stop {
            let at = key(self.cpu.pc, self.cpu.mode);
            if until == Some(at) {
                return;
            }
            if let Some(f) = self.program.lookup(at) {
                // SAFETY: `f` was emitted for this ABI and gets a pointer
                // valid for the whole machine, derived from `self`.
                unsafe { f(self as *mut Machine as *mut c_void) };
                missed = None;
            } else {
                self.interpret_one();
                *self.missed.entry(*missed.get_or_insert(at)).or_default() += 1;
            }
        }
    }

    fn interpret_one(&mut self) {
        let (pc, mode) = (self.cpu.pc, self.cpu.mode);
        if self.cpu.budget < 0 {
            self.tick();
            if (self.cpu.pc, self.cpu.mode) != (pc, mode) {
                return;
            }
        }
        let at = key(pc, mode);
        let Some(first) = self.bus.peek(pc) else {
            return self.crash(&format!("execution left memory at {pc:#08x}"));
        };
        // Compare the bytes, so code in RAM may change freely.
        let bytes = std::array::from_fn(|n| match n {
            0 => first,
            _ => self.bus.peek(pc & 0xff_0000 | (pc + n as u32) & 0xffff).unwrap_or(0),
        });
        let slot = (pc as usize ^ (mode as usize) << 11) % CACHE;
        let insn = match &self.cache[slot] {
            Some(c) if c.at == at && c.bytes == bytes => c.insn.clone(),
            _ => {
                let Some(i) = CPU.lift(&Live(&self.bus), CodeAddr::new(pc as u64, mode)) else {
                    return self.crash(&format!("an instruction at {pc:#08x} leaves memory"));
                };
                let insn = Rc::new(i);
                self.cache[slot] = Some(Cached { at, bytes, insn: insn.clone() });
                insn
            }
        };
        if let Some(w) = &mut self.watch {
            if at != w.expected {
                w.arrivals.insert(at);
            }
            // A return from an interrupt may lead anywhere, any time.
            w.expected = if first == 0x40 { u64::MAX } else { key(insn.next().addr as u32, mode) };
        }
        self.interpreted += 1;
        let mut eval = std::mem::take(&mut self.eval);
        let next = eval.step(&insn, self);
        self.eval = eval;
        match next {
            Next::Goto { addr, mode } => (self.cpu.pc, self.cpu.mode) = (addr as u32, mode),
            Next::Syscall { name, next, .. } => {
                (self.cpu.pc, self.cpu.mode) = (next.addr as u32, next.mode);
                match name {
                    WAI => self.wait(),
                    STP => self.halt(),
                    _ => unreachable!("unknown trap {name}"),
                }
            }
        }
        // Coming back from a return from interrupt is no news.
        if let (Some(w), 0x40) = (&mut self.watch, first) {
            w.expected = key(self.cpu.pc, self.cpu.mode);
        }
    }

    fn crash(&mut self, what: &str) {
        eprintln!("guest stopped: {what}");
        let c = &self.cpu;
        eprintln!("  a {:04x} x {:04x} y {:04x} s {:04x} p {:02x} db {:02x}", c.a, c.x, c.y, c.s, c.p(), c.db);
        self.stop = true;
        self.cpu.pc = STOPPED;
    }
}

/// Run a program, lifted or not, until the host stops it.
pub fn play(program: Program, config: Config) -> Result<(), String> {
    Machine::new(program, config)?.run();
    Ok(())
}

/// Interpret a program for some pictures and report where it went other than
/// straight on: the addresses, with their modes, that lifted code should be
/// able to start at.
pub fn observe(program: Program, frames: u64) -> Result<Vec<CodeAddr>, String> {
    let cart = cartridge(&program.data)?;
    let bus = Bus::new(cart.rom, cart.mapping, cart.ram, cart.pal);
    let config = Config { frames: Some(frames), headless: true, mute: true, ..Config::default() };
    let host = Host::with_backend(config, Box::new(Explorer::default()));
    let mut m = Machine::with_host(program, bus, host);
    m.watch = Some(Watch::default());
    m.run();
    let arrivals = m.watch.take().map(|w| w.arrivals).unwrap_or_default();
    let shift = lift_65816::state::LAYOUT.mode_shift;
    Ok(arrivals.into_iter().map(|k| CodeAddr::new(k & 0xff_ffff, (k >> shift) as u8)).collect())
}
