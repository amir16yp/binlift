//! The Super Nintendo around the CPU: dispatching to lifted code, interpreting
//! the rest (what runs from RAM, or was not found), keeping time and
//! delivering interrupts.
//!
//! Of the coprocessors there are the Super FX, SA-1 and Cx4, and the DSP, ST010,
//! ST011 and ST018 with their firmware. A mouse can be plugged in; light guns are
//! not provided.

mod apu;
mod bus;
mod cx4;
mod dsp;
mod gsu;
mod mouse;
mod necdsp;
mod ppu;
mod sa1;
mod second;
mod spc700;
mod st018;

pub use bus::Bus;
use lift_65816::state::{State, MODE_E, MODE_RESET};
use lift_65816::{CPU, DECIMAL, STP, WAI};
use lift_core::eval::{Evaluator, Host as Guest, Next};
use lift_core::{Architecture, CodeAddr, CodeSource, Lifted, RegId, Ty};
use lift_runtime::abi::Program;
use lift_runtime::sound::Sample;
use lift_runtime::{Button, Config, Controller, Explorer, Frame, Host, Stays};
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
    ram: Stays,
}

/// What a trial run saw.
pub struct Observed {
    /// Where execution went other than straight on, with the modes.
    pub arrivals: Vec<CodeAddr>,
    pub ram: Vec<lift_runtime::RamCode>,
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
    /// The guest PC that [`YIELD`] stands in for.
    resume: u32,
    /// The CPU's speed has changed, which lifted code is to notice.
    look: bool,
    /// Lifted copies of code that runs in work memory: number, address, bytes.
    ram_code: Vec<(u64, u32, &'static [u8])>,
}

/// The guest PC while the SA-1 hands back: as [`STOPPED`], but it goes on.
const YIELD: u32 = 0xffff_fff1;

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
    superfx: bool,
    sa1: bool,
    cx4: bool,
    dsp: Option<necdsp::Firmware>,
    st018: Option<st018::Firmware>,
    /// The program is played with the mouse.
    wants_mouse: bool,
    /// Where in work memory it keeps its pointer, two words, if that is known.
    pointer_at: Option<usize>,
}

fn cartridge(data: &[(u64, &[u8])]) -> Result<Cartridge, String> {
    let header = data.iter().find(|d| d.0 == HEADER).map(|d| d.1).filter(|h| h.len() >= 12);
    let header = header.ok_or("the program has no cartridge header")?;
    let word = |n: usize| u32::from_le_bytes(header[n..n + 4].try_into().unwrap()) as usize;
    let mapping = match header[0] {
        0 => Mapping::LoRom,
        1 => Mapping::HiRom,
        2 => Mapping::ExHiRom,
        3 => Mapping::Sa1,
        _ => Mapping::ExLoRom,
    };
    let rom = lift_snes::rom_of(mapping, word(1), data.iter().copied());
    let superfx = lift_snes::is_superfx(header[7]);
    let sa1 = mapping == Mapping::Sa1;
    let firmware = data.iter().find(|d| d.0 == lift_snes::FIRMWARE);
    let dsp = firmware.and_then(|d| necdsp::Firmware::parse(d.1));
    let st018 = firmware.and_then(|d| st018::Firmware::parse(d.1));
    let ram = match word(8) {
        0 if sa1 => 0x4_0000,
        // The larger chips keep their own memory alive.
        _ if dsp.as_ref().is_some_and(|f| f.large) => 0x1000,
        n => n,
    };
    let cx4 = lift_snes::is_cx4(header[7], header.get(12).copied().unwrap_or(0));
    let wants_mouse = rom.get(0x7fc0..0x7fca).is_some_and(|title| title == b"MARIOPAINT");
    // Known for the release with this checksum, that of Japan and America.
    let known = rom.get(0x7fde..0x7fe0) == Some(&[0x9e, 0x4b]);
    let pointer_at = (wants_mouse && known).then_some(0x04dc);
    Ok(Cartridge { wants_mouse, pointer_at, superfx, sa1, cx4, dsp, st018, rom, mapping, ram, pal: header[5] != 0, battery: matches!(header[7] & 15, 2 | 5 | 6 | 10) })
}

/// The console around a cartridge, with what is on its board.
fn bus(cart: Cartridge) -> Bus {
    let mut bus = Bus::new(cart.rom, cart.mapping, cart.ram, cart.pal);
    bus.pointer_at = cart.pointer_at;
    if cart.superfx {
        bus.add_superfx();
    }
    if cart.sa1 {
        bus.sa1 = Some(Box::new(sa1::Sa1::new(cart.pal)));
    }
    if cart.cx4 {
        bus.add_cx4();
    }
    if let Some(firmware) = cart.dsp {
        bus.add_dsp(firmware);
    }
    if let Some(firmware) = cart.st018 {
        bus.add_st018(firmware);
    }
    bus
}

impl Machine {
    pub fn new(program: Program, mut config: Config) -> Result<Box<Machine>, String> {
        let cart = cartridge(&program.data)?;
        let mut ports = [cart.wants_mouse, false];
        for name in &config.with {
            match name.as_str() {
                "mouse" => ports[0] = true,
                "mouse2" => ports[1] = true,
                "pad" => ports = [false; 2],
                _ => return Err(format!("no hardware called {name}; for the Super Nintendo there are mouse (in the first port), mouse2 (in the second), and pad (no mouse in either)")),
            }
        }
        config.fps = Bus::frames_per_second(cart.pal);
        if !cart.battery {
            config.save = None;
        }
        let mut bus = bus(cart);
        if let Some(saved) = config.save.as_ref().and_then(|p| lift_runtime::system::read_file(p)) {
            let n = saved.len().min(bus.sram.len());
            bus.sram[..n].copy_from_slice(&saved[..n]);
            bus.restore_chips();
        }
        let mut host = Host::open(config, CONTROLLER, WIDTH, HEIGHT)?;
        for port in (0..2).filter(|&n| ports[n]) {
            bus.add_mouse(port);
        }
        if bus.has_mouse() {
            host.use_pointer();
        }
        if !host.config.software {
            match bus.ppu.use_hardware() {
                Ok(name) if host.config.verbose => lift_runtime::report!("drawing on {name}"),
                Ok(_) => {}
                Err(e) => lift_runtime::report!("drawing without the graphics card: {e}"),
            }
        }
        Ok(Self::with_host(program, bus, host))
    }

    fn with_host(program: Program, bus: Bus, host: Host) -> Box<Machine> {
        let pc = program.entry as u32 & 0xff_ffff;
        let mut m = Box::new(Machine {
            cpu: State { s: 0x1ff, i: 1, mode: MODE_RESET, pc, slow: 8, fast: 8, idle: 6, ..State::default() },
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
            resume: 0,
            look: false,
            ram_code: vec![],
        });
        for &(addr, bytes) in &m.program.data {
            if addr >= lift_core::image::RAM_CODE {
                m.ram_code.push(((addr >> 32) & 0xffff, addr as u32, bytes));
            }
        }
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
        let event = if self.look || self.bus.irq_line() || self.bus.nmi { now } else { self.bus.next_event().max(now) };
        // The budget is exhausted when it is negative, not when it is zero.
        let cycles = (event - now) as i32 - 1;
        self.cpu.budget = cycles;
        self.deadline = now.wrapping_add(cycles as i64 as u64);
    }

    /// The time of an access to `a`. Before a register is reached, the lines
    /// that have passed have held the CPU up: how soon the main loop notices
    /// them differs between lifted and interpreted code, and must not show.
    fn time_of(&mut self, a: u32) -> u64 {
        if a & 0x40_0000 == 0 && (0x2000..0x6000).contains(&(a & 0xffff)) {
            let now = self.now();
            self.bus.sync(now);
            self.deadline = self.deadline.wrapping_add(self.bus.take_stall());
        }
        self.now()
    }

    pub fn load(&mut self, a: u32) -> u8 {
        if self.bus.sa1_side {
            return self.sa1_load(a & 0xff_ffff);
        }
        self.sa1_meet(a);
        self.spend_access(a);
        let now = self.time_of(a);
        let v = self.bus.read(a & 0xff_ffff, now);
        // Only registers can change what happens next.
        if a & 0x40_0000 == 0 && (0x2000..0x6000).contains(&(a & 0xffff)) {
            self.reschedule();
        }
        v
    }

    pub fn store(&mut self, a: u32, v: u8) {
        if self.bus.sa1_side {
            return self.sa1_store(a & 0xff_ffff, v);
        }
        self.sa1_meet(a);
        self.spend_access(a);
        let now = self.time_of(a);
        if a & 0x40_ffff == 0x420b && v != 0 {
            // The DMA may copy what the two share.
            self.sa1_run(now);
        }
        self.bus.write(a & 0xff_ffff, v, now);
        if a & 0x40_0000 == 0 && (0x2000..0x6000).contains(&(a & 0xffff)) {
            self.deadline = self.deadline.wrapping_add(self.bus.take_stall());
            let fast = self.bus.rom_time();
            self.look |= fast != self.cpu.fast;
            self.cpu.fast = fast;
            self.reschedule();
        }
    }

    /// The CPU takes the time of an access.
    fn spend_access(&mut self, a: u32) {
        let clocks = self.bus.access_time(a);
        self.cpu.budget -= clocks as i32;
        self.sa1_hold(a, clocks);
    }

    /// Bring the hardware up to date, and the host.
    fn catch_up(&mut self) {
        let now = self.now();
        self.bus.sync(now);
        self.deadline = self.deadline.wrapping_add(self.bus.take_stall());
        self.sa1_run(self.now());
        if std::mem::take(&mut self.bus.frame_ready) {
            self.host.interpreted(self.interpreted + self.bus.superfx_counts().map_or(0, |c| c[1]));
            let (width, height, pixels) = self.bus.picture();
            match self.host.present(Frame { width, height, pixels }) {
                Some(inputs) => {
                    self.bus.set_input(&inputs);
                    if let Some(p) = self.host.pointer().filter(|_| self.bus.has_mouse()) {
                        self.bus.point(p);
                    }
                }
                None => self.stop = true,
            }
            self.bus.apu.run(now);
            self.sound.clear();
            self.bus.apu.take_sound(&mut self.sound);
            self.host.play(&self.sound);
            if lift_runtime::system::autosave_due(self.host.frame) {
                self.write_save();
            }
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
        // Two cycles; what is pushed and read takes its own time.
        self.cpu.budget -= 14;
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
        } else if self.bus.irq_line() && self.cpu.i == 0 {
            self.interrupt(0xffee, 0xfffe);
        }
    }

    /// The budget ran out: let the hardware catch up and deliver interrupts.
    /// May change the PC, which makes lifted callers unwind.
    pub fn tick(&mut self) {
        if self.bus.sa1_side {
            return self.sa1_tick();
        }
        self.look = false;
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
        if self.bus.sa1_side {
            return self.sa1_wait();
        }
        while !(self.bus.nmi || self.bus.irq_line() || self.stop) {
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
        if self.bus.sa1_side {
            return self.sa1_halt();
        }
        while !self.stop {
            self.idle();
        }
        self.cpu.pc = STOPPED;
    }

    /// Write what the console keeps without power, if the program changed it.
    fn write_save(&mut self) {
        self.bus.keep_chips();
        if let (Some(path), true) = (&self.host.config.save, self.bus.sram_written) {
            if let Err(e) = lift_runtime::system::write_file(path, &self.bus.sram) {
                lift_runtime::report!("cannot write {}: {e}", path.display());
            }
        }
    }

    pub fn run(&mut self) {
        self.run_until(None);
        self.write_save();
        if self.host.config.verbose {
            lift_runtime::report!("{} frames, {} instructions interpreted", self.host.frame, self.interpreted);
            if let Some(sa1) = &self.bus.sa1 {
                lift_runtime::report!("SA-1: {} instructions interpreted", sa1.interpreted);
            }
            if let Some([native, stepped]) = self.bus.superfx_counts() {
                lift_runtime::report!("Super FX: {native} instructions recompiled, {stepped} interpreted");
            }
            for (name, [native, stepped]) in self.bus.chip_counts() {
                lift_runtime::report!("{name}: {native} instructions recompiled, {stepped} interpreted");
            }
            let mut missed: Vec<_> = self.missed.iter().collect();
            missed.sort_by_key(|(k, n)| (std::cmp::Reverse(**n), **k));
            for (entry, n) in missed.iter().take(20) {
                lift_runtime::report!("  {n:>10} from {:#08x} in mode {}", *entry & 0xff_ffff, *entry >> 24);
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

    /// The lifted function starting at or continuing from `at`.
    fn lookup(&self, at: u64) -> Option<lift_runtime::abi::LiftedFn> {
        let pc = at as u32 & 0xff_ffff;
        // Switched banks do not show what was lifted.
        if self.bus.remapped(pc) {
            return None;
        }
        if self.bus.ram(pc, 1).is_none() {
            return self.program.lookup(at);
        }
        // Only a copy of what is in memory now will do.
        self.ram_code.iter().find_map(|&(number, ram, bytes)| {
            let inside = (pc.wrapping_sub(ram) as usize) < bytes.len();
            (inside && self.bus.ram(ram, bytes.len()) == Some(bytes)).then(|| self.program.lookup(number << 32 | at))?
        })
    }

    /// Execute from the guest PC until it equals `until` or the host stops.
    /// Guest state lives entirely in `self`, so it does not matter which host
    /// frame ends up executing which guest code.
    fn run_until(&mut self, until: Option<u64>) {
        // Entry of the current stretch of interpreted code.
        let mut missed = None;
        while !self.stop && self.cpu.pc != YIELD {
            let at = key(self.cpu.pc, self.cpu.mode);
            if until == Some(at) {
                return;
            }
            if let Some(f) = self.lookup(at) {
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
            // The SA-1 has no work memory, and its slices come in the middle
            // of the other CPU's stays there.
            if !self.bus.sa1_side {
                w.ram.runs(pc, self.bus.ram(pc, insn.size as usize));
            }
            // What the SA-1 runs from its own memory cannot be lifted.
            if at != w.expected && !(self.bus.sa1_side && self.bus.rom_offset(pc).is_none()) {
                w.arrivals.insert(at);
            }
            // A return from an interrupt may lead anywhere, any time.
            w.expected = if first == 0x40 { u64::MAX } else { key(insn.next().addr as u32, mode) };
        }
        match &mut self.bus.sa1 {
            Some(sa1) if self.bus.sa1_side => sa1.interpreted += 1,
            _ => self.interpreted += 1,
        }
        self.sa1_fetch(pc, insn.size);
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
        lift_runtime::report!("guest stopped: {what}");
        let c = &self.cpu;
        lift_runtime::report!("  a {:04x} x {:04x} y {:04x} s {:04x} p {:02x} db {:02x}", c.a, c.x, c.y, c.s, c.p(), c.db);
        self.stop = true;
        self.cpu.pc = STOPPED;
    }
}

/// Recompile the code of the chip on a program's cartridge to LLVM IR: what a
/// trial run of `frames` pictures enters, and what that leads to. Returns the
/// chip's name, the name of the module and the module, or `None` if there is
/// no chip with code of its own.
pub fn recompile_coprocessor(program: Program, frames: u64) -> Result<Option<(&'static str, &'static str, String)>, String> {
    let cart = cartridge(&program.data)?;
    if !(cart.superfx || cart.cx4 || cart.dsp.is_some() || cart.st018.is_some()) {
        return Ok(None);
    }
    let rom = cart.rom.clone();
    let mut bus = bus(cart);
    bus.watch_chips();
    let config = Config { frames: Some(frames), headless: true, mute: true, ..Config::default() };
    let host = Host::with_backend(config, Box::new(Explorer::default()));
    let mut m = Machine::with_host(program, bus, host);
    m.run();
    Ok(m.bus.chip_source(&rom))
}
/// Run a program, lifted or not, until the host stops it.
pub fn play(program: Program, config: Config) -> Result<(), String> {
    Machine::new(program, config)?.run();
    Ok(())
}

/// Interpret a program for some pictures and report where it went other than
/// straight on: the addresses, with their modes, that lifted code should be
/// able to start at.
pub fn observe(program: Program, frames: u64) -> Result<Observed, String> {
    let bus = bus(cartridge(&program.data)?);
    let config = Config { frames: Some(frames), headless: true, mute: true, ..Config::default() };
    let host = Host::with_backend(config, Box::new(Explorer::default()));
    let mut m = Machine::with_host(program, bus, host);
    m.watch = Some(Watch::default());
    m.run();
    let watch = m.watch.take().unwrap_or_default();
    let shift = lift_65816::state::LAYOUT.mode_shift;
    let arrivals = watch.arrivals.into_iter().map(|k| CodeAddr::new(k & 0xff_ffff, (k >> shift) as u8)).collect();
    Ok(Observed { arrivals, ram: watch.ram.finish() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lift_core::BinaryFormat;

    /// A cartridge of 32K with `code` at `$8000` and `second` at `$8100`.
    fn cartridge_with(map: u8, chip: u8, code: &[u8], second: &[u8]) -> Vec<u8> {
        let mut rom = vec![0; 0x8000];
        rom[..code.len()].copy_from_slice(code);
        rom[0x100..0x100 + second.len()].copy_from_slice(second);
        rom[0x7fc0..0x7fc4].copy_from_slice(b"TEST");
        rom[0x7fd5..0x7fd9].copy_from_slice(&[map, chip, 0x05, 0x03]);
        rom[0x7fdc..0x7fe0].copy_from_slice(&[0xff, 0xff, 0, 0]);
        rom[0x7ffc..0x7ffe].copy_from_slice(&[0, 0x80]);
        rom
    }

    fn run_for(rom: &[u8], frames: u64) -> Box<Machine> {
        let image = lift_snes::SnesRom.load(rom).unwrap();
        let data = image.segments.into_iter().map(|s| (s.addr, &*s.bytes.leak())).collect();
        let program = Program { entry: image.entry.addr, functions: &[], data };
        let bus = bus(cartridge(&program.data).unwrap());
        let config = Config { frames: Some(frames), headless: true, mute: true, ..Config::default() };
        let host = Host::with_backend(config, Box::new(Explorer::default()));
        let mut m = Machine::with_host(program, bus, host);
        m.run();
        m
    }

    #[test]
    fn the_sa1_runs_beside_the_cpu() {
        // Set its reset vector, release it, wait for its answer in I-RAM, keep it.
        let code = [
            0x78, 0xa9, 0x00, 0x8d, 0x03, 0x22, 0xa9, 0x81, 0x8d, 0x04, 0x22, 0xa9, 0x00, 0x8d, 0x00, 0x22, //
            0xad, 0x00, 0x30, 0xc9, 0x42, 0xd0, 0xf9, 0x8d, 0x10, 0x00, 0xdb,
        ];
        // Count to $42 and leave that in I-RAM, once it may write there.
        let second = [0x78, 0xa9, 0xff, 0x8d, 0x2a, 0x22, 0xa9, 0x00, 0x18, 0x69, 0x01, 0xc9, 0x42, 0xd0, 0xf9, 0x8d, 0x00, 0x30, 0xdb];
        let m = run_for(&cartridge_with(0x23, 0x34, &code, &second), 2);
        assert_eq!(m.bus.ram(0x7e_0010, 1), Some(&[0x42][..]));
        assert!(m.bus.sa1.as_ref().is_some_and(|s| s.stopped && s.interpreted > 100));
    }

    /// Yoshi's Island turns HDMA on below the top of every picture, so that no
    /// channel is on when a picture begins.
    #[test]
    fn hdma_turned_on_late_runs_in_every_picture() {
        let mut m = run_for(&cartridge_with(0x20, 0, &[0x78, 0xdb], &[]), 1);
        // One line of $0f for the brightness, and the end of the table.
        for (i, v) in [0x01, 0x0f, 0x00].into_iter().enumerate() {
            m.bus.write(0x7e_1000 + i as u32, v, 0);
        }
        for _ in 0..2 {
            m.bus.write(0x2100, 0x80, 0);
            m.bus.hdma_start();
            for (a, v) in [(0x4300, 0), (0x4301, 0), (0x4304, 0x7e), (0x4308, 0), (0x4309, 0x10), (0x430a, 1), (0x420c, 1)] {
                m.bus.write(a, v, 0);
            }
            for _ in 0..3 {
                m.bus.hdma_line(0);
            }
            assert!(!m.bus.ppu.blank());
            m.bus.write(0x420c, 0, 0);
        }
    }

    #[test]
    fn the_cx4_runs_a_program_from_the_cartridge() {
        // Base $008100, start at 0, wait until it is done, keep R0.
        let code = [
            0x78, 0x9c, 0x49, 0x7f, 0xa9, 0x81, 0x8d, 0x4a, 0x7f, 0x9c, 0x4b, 0x7f, 0x9c, 0x4f, 0x7f, //
            0xad, 0x5e, 0x7f, 0x29, 0x40, 0xd0, 0xf9, 0xad, 0x80, 0x7f, 0x8d, 0x10, 0x00, 0xdb,
        ];
        // ld a,0; add a,3; cmp a,30; skip if z; jmp 1; st r0,a; halt
        let second = [0x00, 0x64, 0x03, 0x84, 0x1e, 0x54, 0x01, 0x26, 0x01, 0x08, 0x60, 0xe0, 0x00, 0xfc];
        let mut rom = cartridge_with(0x20, 0xf3, &code, &second);
        rom[0x7fbf] = 0x10;
        let m = run_for(&rom, 2);
        assert_eq!(m.bus.ram(0x7e_0010, 1), Some(&[30][..]));
        assert_eq!(m.bus.chip_counts()[0].0, "Cx4");
    }
}
