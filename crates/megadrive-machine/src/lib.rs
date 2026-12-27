//! The Sega Mega Drive around the CPU: dispatching to lifted code,
//! interpreting the rest (what runs from RAM, or was not found), keeping time
//! and delivering interrupts.
//!
//! Effects within a line are seen from the next line on, as pictures are drawn
//! a line at a time.

mod bus;
mod eeprom;
mod svp;
mod vdp;
mod ym2612;
mod z80;

pub use bus::Bus;
use bus::SaveRam;
use eeprom::Eeprom;
use lift_core::eval::{Evaluator, Host as Guest, Next};
use lift_core::{Architecture, CodeAddr, CodeSource, Lifted, RegId, Ty};
use lift_m68k::{State, BCD, CLOCKS_PER_CYCLE, CPU, STOP, TRAP};
use lift_megadrive::{Header, BEYOND, MAX_ROM, PAGE, PLACES};
use lift_runtime::abi::Program;
use lift_runtime::sound::Sample;
use lift_runtime::{Button, Config, Controller, Explorer, Frame, Host};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::c_void;
use std::rc::Rc;
pub use vdp::WIDTH;

/// A, B and C of the console are Y, B and A of a gamepad, so that they keep
/// their order; Z, Y, X and Mode are R, X, L and Select.
const PAD: &[Button] = {
    use Button::*;
    &[Up, Down, Left, Right, Y, B, A, Start, L, X, R, Select]
};

pub const CONTROLLER: Controller = Controller { id: "megadrive", name: "Mega Drive", players: &[PAD, PAD] };

/// Master clock of the two kinds of machine, in Hz.
const NTSC: u64 = 53_693_175;
const PAL: u64 = 53_203_424;

/// Host call depth beyond which nested calls are refused (see `lift-llvm`).
const MAX_DEPTH: u32 = 1000;
const CACHE: usize = 1 << 15;
/// The guest PC once the host asked to stop. No code lives there, so every
/// lifted function unwinds.
const STOPPED: u32 = 0xffff_fff1;

struct Cached {
    at: u32,
    words: [u16; 5],
    insn: Rc<Lifted>,
}

/// Where interpreted execution arrived other than from the instruction before.
#[derive(Default)]
struct Watch {
    arrivals: BTreeSet<u32>,
    /// Arrivals in switched banks, by place and bank.
    switched: BTreeMap<(usize, usize), BTreeSet<u32>>,
    expected: u32,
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
    /// The numbers of the lifted pieces for switched banks, by place and bank.
    places: HashMap<(usize, usize), u64>,
    cache: Vec<Option<Cached>>,
    eval: Evaluator,
    sound: Vec<Sample>,
    /// Instructions executed by the interpreter.
    pub interpreted: u64,
    /// Where execution left lifted code, and how many instructions were then
    /// interpreted before it returned.
    pub missed: HashMap<u32, u64>,
    watch: Option<Watch>,
}

struct Live<'a>(&'a Bus);
impl CodeSource for Live<'_> {
    fn fetch16(&self, a: u64) -> Option<u16> {
        self.0.peek16(a as u32)
    }
    fn fetch32(&self, a: u64) -> Option<u32> {
        Some((self.fetch16(a)? as u32) << 16 | self.fetch16(a + 2)? as u32)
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
            Ty::I32 => self.load32(a as u32) as u64,
            Ty::I16 => self.load16(a as u32) as u64,
            _ => self.load8(a as u32) as u64,
        }
    }
    fn store(&mut self, a: u64, ty: Ty, v: u64) {
        match ty {
            Ty::I32 => self.store32(a as u32, v as u32),
            Ty::I16 => self.store16(a as u32, v as u16),
            _ => self.store8(a as u32, v as u8),
        }
    }
    fn intrinsic(&mut self, name: &'static str, a: &[u64]) -> u64 {
        assert_eq!(name, BCD, "unknown intrinsic");
        lift_m68k::bcd(a[0] as u32, a[1] as u32, a[2] as u32) as u64
    }
    fn spend(&mut self, cycles: u64) {
        self.cpu.budget -= cycles as i32;
    }
}

/// Whether an access can change when the hardware next needs attention.
fn is_device(a: u32) -> bool {
    (0xa0_0000..0xe0_0000).contains(&(a & 0xff_ffff))
}

impl Machine {
    pub fn new(program: Program, mut config: Config) -> Result<Box<Machine>, String> {
        let mut bus = console(&program, &mut config)?;
        let height = bus.vdp.height;
        let host = Host::open(config, CONTROLLER, WIDTH, height)?;
        if !host.config.software {
            match bus.vdp.use_hardware() {
                Ok(name) if host.config.verbose => lift_runtime::report!("drawing on {name}"),
                Ok(_) => {}
                Err(e) => lift_runtime::report!("drawing without the graphics card: {e}"),
            }
        }
        Ok(Self::with_host(program, bus, host))
    }

    fn with_host(program: Program, bus: Bus, host: Host) -> Box<Machine> {
        let mut m = Box::new(Machine {
            cpu: State { s: 1, mask: 7, ..State::default() },
            bus,
            deadline: 0,
            host,
            stop: false,
            places: places(&program),
            program,
            cache: std::iter::repeat_with(|| None).take(CACHE).collect(),
            eval: Evaluator::default(),
            sound: vec![],
            interpreted: 0,
            missed: HashMap::new(),
            watch: None,
        });
        // The reset vectors.
        m.cpu.a[7] = m.load32(0);
        m.cpu.pc = m.program.entry as u32 & 0xff_ffff;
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
        let event = if self.bus.vdp.interrupt() != 0 { now } else { self.bus.vdp.next_event().max(now) };
        // The budget is exhausted when it is negative, not when it is zero.
        let cycles = (event - now) as i32 - 1;
        self.cpu.budget = cycles;
        self.deadline = now.wrapping_add(cycles as i64 as u64);
    }

    /// After an access to a device.
    fn settle(&mut self) {
        self.deadline = self.deadline.wrapping_add(self.bus.take_stall());
        self.reschedule();
    }

    pub fn load8(&mut self, a: u32) -> u8 {
        let now = self.now();
        let v = self.bus.read8(a, now);
        if is_device(a) {
            self.settle();
        }
        v
    }

    pub fn load16(&mut self, a: u32) -> u16 {
        let now = self.now();
        let v = self.bus.read16(a, now);
        if is_device(a) {
            self.settle();
        }
        v
    }

    pub fn load32(&mut self, a: u32) -> u32 {
        (self.load16(a) as u32) << 16 | self.load16(a.wrapping_add(2)) as u32
    }

    pub fn store8(&mut self, a: u32, v: u8) {
        let now = self.now();
        self.bus.write8(a, v, now);
        if is_device(a) {
            self.settle();
        }
    }

    pub fn store16(&mut self, a: u32, v: u16) {
        let now = self.now();
        self.bus.write16(a, v, now);
        if is_device(a) {
            self.settle();
        }
    }

    pub fn store32(&mut self, a: u32, v: u32) {
        self.store16(a, (v >> 16) as u16);
        self.store16(a.wrapping_add(2), v as u16);
    }

    /// Bring the hardware up to date, and the host.
    fn catch_up(&mut self) {
        let now = self.now();
        self.bus.sync(now);
        self.deadline = self.deadline.wrapping_add(self.bus.take_stall());
        if std::mem::take(&mut self.bus.vdp.frame_ready) {
            self.bus.vdp.complete();
            let frame = Frame { width: WIDTH, height: self.bus.vdp.height, pixels: &self.bus.vdp.pixels };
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
        }
    }

    /// Enter the handler of a vector, saving where to come back to.
    fn exception(&mut self, vector: u32) {
        let (sr, pc) = (self.cpu.sr(), self.cpu.pc);
        self.cpu.set_sr(sr & 0x7fff | 0x2000);
        self.cpu.a[7] = self.cpu.a[7].wrapping_sub(4);
        self.store32(self.cpu.a[7], pc);
        self.cpu.a[7] = self.cpu.a[7].wrapping_sub(2);
        self.store16(self.cpu.a[7], sr);
        self.cpu.pc = self.load32(vector * 4) & 0xff_ffff;
    }

    fn poll_interrupts(&mut self) {
        let level = self.bus.vdp.interrupt();
        if level > self.cpu.mask {
            self.cpu.budget -= (44 * CLOCKS_PER_CYCLE) as i32;
            self.bus.vdp.acknowledge(level);
            self.exception(24 + level as u32);
            self.cpu.mask = level;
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

    /// An exception that an instruction raised; the PC is where it returns to.
    pub fn trap(&mut self, vector: u32) {
        let handler = self.load32(vector * 4) & 0xff_ffff;
        if handler < 0x200 || handler & 1 != 0 {
            return self.crash(&format!("exception {vector} without a handler at {:#08x}", self.cpu.pc));
        }
        self.exception(vector);
        self.reschedule();
    }

    /// `STOP`: sleep until an interrupt is taken.
    pub fn wait(&mut self) {
        while !self.stop && self.bus.vdp.interrupt() <= self.cpu.mask {
            let now = self.now();
            self.deadline = self.deadline.wrapping_add(self.bus.vdp.next_event().saturating_sub(now).max(1));
            self.catch_up();
            self.reschedule();
        }
        if self.stop {
            self.cpu.pc = STOPPED;
        } else {
            self.poll_interrupts();
            self.reschedule();
        }
    }

    /// Write what the console keeps without power, if the program changed it.
    fn write_save(&mut self) {
        let memory = self.bus.save.as_ref().filter(|s| s.written).map(|s| &s.bytes);
        let chip = self.bus.eeprom.as_ref().filter(|e| e.written).map(|e| &e.bytes);
        if let (Some(path), Some(bytes)) = (&self.host.config.save, memory.or(chip)) {
            if let Err(e) = lift_runtime::system::write_file(path, bytes) {
                lift_runtime::report!("cannot write {}: {e}", path.display());
            }
        }
    }

    pub fn run(&mut self) {
        self.run_until(None);
        self.write_save();
        if self.host.config.verbose {
            lift_runtime::report!("{} frames, {} instructions interpreted", self.host.frame, self.interpreted);
            if let Some(p) = &self.bus.svp {
                let [native, stepped] = p.native.ran;
                lift_runtime::report!("SVP: {native} instructions recompiled, {stepped} interpreted");
            }
            let mut missed: Vec<_> = self.missed.iter().collect();
            missed.sort_by_key(|(k, n)| (std::cmp::Reverse(**n), **k));
            for (entry, n) in missed.iter().take(20) {
                lift_runtime::report!("  {n:>10} from {entry:#08x}");
            }
        }
    }

    /// A call from lifted code to an address it could not name. `ret` is the
    /// address to come back to.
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
        // Entry of the current stretch of interpreted code.
        let mut missed = None;
        while !self.stop {
            let at = self.cpu.pc;
            if until == Some(at) {
                return;
            }
            let key = if self.bus.remapped(at) {
                self.places.get(&(at as usize / PAGE, self.bus.bank_at(at))).map(|n| n << 32 | at as u64)
            } else {
                Some(at as u64)
            };
            if let Some(f) = key.and_then(|k| self.program.lookup(k)) {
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
        let at = self.cpu.pc;
        if self.cpu.budget < 0 {
            self.tick();
            if self.cpu.pc != at {
                return;
            }
        }
        let Some(first) = self.bus.peek16(at) else {
            return self.crash(&format!("execution left memory at {at:#08x}"));
        };
        // Compare the words, so code in RAM may change freely.
        let words = std::array::from_fn(|n| match n {
            0 => first,
            _ => self.bus.peek16(at + 2 * n as u32).unwrap_or(0),
        });
        let slot = (at as usize >> 1) % CACHE;
        let insn = match &self.cache[slot] {
            Some(c) if c.at == at && c.words == words => c.insn.clone(),
            _ => {
                let Some(i) = CPU.lift(&Live(&self.bus), CodeAddr::new(at as u64, 0)) else {
                    return self.crash(&format!("an instruction at {at:#08x} leaves memory"));
                };
                let insn = Rc::new(i);
                self.cache[slot] = Some(Cached { at, words, insn: insn.clone() });
                insn
            }
        };
        // A return from an exception may lead anywhere, any time.
        let returns = first == 0x4e73;
        if let Some(w) = &mut self.watch {
            if at != w.expected {
                if self.bus.remapped(at) {
                    w.switched.entry((at as usize / PAGE, self.bus.bank_at(at))).or_default().insert(at);
                } else {
                    w.arrivals.insert(at);
                }
            }
            w.expected = at + insn.size;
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
                    TRAP => self.trap(arg as u32),
                    STOP => self.wait(),
                    _ => unreachable!("unknown trap {name}"),
                }
            }
        }
        if let Some(w) = &mut self.watch {
            if returns {
                w.expected = self.cpu.pc;
            } else if first & 0xff80 == 0x4e80 {
                // Where a jump or call leads counts, even if that is straight on.
                w.expected = STOPPED;
            }
        }
    }

    fn crash(&mut self, what: &str) {
        lift_runtime::report!("guest stopped: {what}");
        let c = &self.cpu;
        lift_runtime::report!("  d {:08x?}\n  a {:08x?}\n  sr {:04x}", c.d, c.a, c.sr());
        self.stop = true;
        self.cpu.pc = STOPPED;
    }
}

/// The pieces lifted for switched banks, as [`PLACES`] lists them.
fn places(program: &Program) -> HashMap<(usize, usize), u64> {
    let list = program.data.iter().find(|d| d.0 == PLACES).map_or(&[][..], |d| d.1);
    let word = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
    list.as_chunks::<8>().0.iter().zip(1..).map(|(c, n)| ((word(c), word(&c[4..])), n)).collect()
}

/// The hardware for a program, as its cartridge and the options ask.
fn console(program: &Program, config: &mut Config) -> Result<Bus, String> {
    let mut rom = vec![];
    for (addr, bytes) in program.data.iter().filter(|d| d.0 != PLACES) {
        // What only shows after switching banks follows the first 4 MB.
        let at = if *addr >= BEYOND { MAX_ROM + (*addr - BEYOND) as usize } else { *addr as usize };
        rom.resize(rom.len().max(at + bytes.len()), 0xff);
        rom[at..at + bytes.len()].copy_from_slice(bytes);
    }
    let header = Header::parse(&rom).ok_or("the program has no cartridge header")?;
    let (mut pal, mut overseas, mut six) = (false, true, false);
    if !header.america {
        (pal, overseas) = if header.japan { (false, false) } else { (header.europe, true) };
    }
    for name in &config.with {
        match name.as_str() {
            "six-buttons" => six = true,
            "japanese" => (pal, overseas) = (false, false),
            "pal" => (pal, overseas) = (true, true),
            "ntsc" => pal = false,
            _ => {
                return Err(format!(
                    "no hardware called {name}; for the Mega Drive there is six-buttons, japanese, pal and ntsc"
                ))
            }
        }
    }
    let clock = if pal { PAL } else { NTSC };
    let lines = if pal { 313 } else { 262 };
    config.fps = clock as f64 / (vdp::LINE * lines) as f64;
    let size = rom.len();
    let mut bus = Bus::new(rom, clock, pal, overseas);
    bus.six_buttons = six;
    if is_svp(&bus.rom) {
        bus.add_svp();
    }
    let saved = config.save.as_ref().and_then(|p| lift_runtime::system::read_file(p));
    match header.save {
        _ if header.eeprom.is_some() => bus.eeprom = header.eeprom.map(|chip| Eeprom::new(chip, saved)),
        Some(at) => {
            let mut save = SaveRam::new(at, size);
            if let Some(old) = saved {
                let n = old.len().min(save.bytes.len());
                save.bytes[..n].copy_from_slice(&old[..n]);
            }
            bus.save = Some(save);
        }
        None => config.save = None,
    }
    Ok(bus)
}

/// Whether a cartridge has the SVP on its board: Virtua Racing.
fn is_svp(rom: &[u8]) -> bool {
    let product = rom.get(0x180..0x18e).unwrap_or_default();
    let named = [&b"MK-1229"[..], b"G-7001"].iter().any(|n| product.windows(n.len()).any(|w| w == *n));
    named || rom.get(0x1c8..0x1ca) == Some(b"SV")
}

/// Recompile the SVP code of a program to LLVM IR: what a trial run of
/// `frames` pictures enters, and what that leads to. `None` without an SVP.
pub fn recompile_coprocessor(program: Program, frames: u64) -> Result<Option<(&'static str, &'static str, String)>, String> {
    let mut config = Config { frames: Some(frames), headless: true, mute: true, software: true, ..Config::default() };
    let mut bus = console(&program, &mut config)?;
    let Some(p) = &mut bus.svp else { return Ok(None) };
    p.native.seen = Some(Default::default());
    p.chip.watch();
    let host = Host::with_backend(config, Box::new(Explorer::default()));
    let mut m = Machine::with_host(program, bus, host);
    m.run();
    let Some(p) = &mut m.bus.svp else { return Ok(None) };
    let seen = p.native.seen.take().unwrap_or_default();
    let images = p.chip.images();
    let rom = &m.bus.rom;
    let ir = lift_runtime::chip::recompile::<svp::Svp>("blrt_svp_steps", 256, &seen, |at| svp::decode(rom, &images, at));
    Ok(ir.map(|ir| ("SVP", "svp", ir)))
}

/// Run a program, lifted or not, until the host stops it.
pub fn play(program: Program, config: Config) -> Result<(), String> {
    Machine::new(program, config)?.run();
    Ok(())
}

/// What a trial run saw.
pub struct Observed {
    /// Where control arrived other than straight on.
    pub arrivals: Vec<CodeAddr>,
    /// The same in switched banks: the place, the bank in it, and where.
    pub switched: Vec<(usize, usize, Vec<CodeAddr>)>,
}

/// Run a program without lifted code and note what it does.
pub fn observe(program: Program, frames: u64) -> Result<Observed, String> {
    let mut config = Config { frames: Some(frames), headless: true, mute: true, software: true, ..Config::default() };
    let bus = console(&program, &mut config)?;
    let host = Host::with_backend(config, Box::new(Explorer::default()));
    let mut m = Machine::with_host(program, bus, host);
    m.watch = Some(Watch::default());
    m.run();
    let watch = m.watch.take().unwrap_or_default();
    let code = |a: BTreeSet<u32>| a.into_iter().map(|a| CodeAddr::new(a as u64, 0)).collect();
    let switched = watch.switched.into_iter().map(|((place, bank), a)| (place, bank, code(a))).collect();
    Ok(Observed { arrivals: code(watch.arrivals), switched })
}
