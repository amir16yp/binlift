//! CPU execution: dispatching to lifted code, interpreting the rest, and
//! delivering interrupts.

use crate::bios;
use crate::io::Io;
use crate::ppu::Ppu;
use crate::save::Save;
use lift_arm::{lift, state, ArmState};
use lift_arm7tdmi::ARM7TDMI;
use lift_core::eval::{Evaluator, Host as Guest, Next};
use lift_core::{Architecture, CodeAddr, CodeSource, Flow, Lifted, Platform, RegId, Ty};
use lift_runtime::abi::Program;
use lift_runtime::sound::Sample;
use lift_runtime::{Arrivals, Config, Explorer, Host};
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;

/// Host call depth beyond which nested calls are refused (see `lift-llvm`).
const MAX_DEPTH: u32 = 1000;
const CACHE: usize = 1 << 16;

/// The guest PC takes this value once the host asked to stop. No code lives
/// there, so every lifted function unwinds.
const STOPPED: u32 = 0xffff_fff0;

struct Cached {
    at: CodeAddr,
    bits: u32,
    insn: Rc<Lifted>,
}

/// `cpu` must stay first: lifted code gets a pointer to it, and the FFI layer
/// turns that back into a pointer to the whole machine.
#[repr(C)]
pub struct Gba {
    pub cpu: ArmState,
    pub(crate) ewram: Box<[u8]>,
    pub(crate) iwram: Box<[u8]>,
    pub(crate) rom: Vec<u8>,
    pub(crate) ppu: Ppu,
    pub(crate) io: Io,
    pub(crate) save: Save,
    pub(crate) host: Host,
    pub(crate) stop: bool,
    pub(crate) samples: Vec<Sample>,
    program: Program,
    cache: Vec<Option<Cached>>,
    eval: Evaluator,
    /// Instructions executed by the interpreter.
    pub interpreted: u64,
    /// Where execution left lifted code, and how many instructions were then
    /// interpreted before it returned.
    pub missed: HashMap<u64, u64>,
    /// Text the guest printed through mGBA's debug registers.
    pub log: Vec<String>,
    pub(crate) debug_text: [u8; 256],
    pub(crate) debug_on: bool,
    /// Filled in during a trial run.
    watch: Option<Arrivals>,
}

struct Live<'a>(&'a Gba);
impl CodeSource for Live<'_> {
    fn fetch16(&self, a: u64) -> Option<u16> {
        self.0.fetch(a as u32 & !1, 2).map(|v| v as u16)
    }
    fn fetch32(&self, a: u64) -> Option<u32> {
        self.0.fetch(a as u32 & !3, 4)
    }
}

impl Guest for Gba {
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
            _ => self.load32(a as u32) as u64,
        }
    }
    fn store(&mut self, a: u64, ty: Ty, v: u64) {
        match ty {
            Ty::I8 => self.store8(a as u32, v as u8),
            Ty::I16 => self.store16(a as u32, v as u16),
            _ => self.store32(a as u32, v as u32),
        }
    }
    fn intrinsic(&mut self, name: &'static str, a: &[u64]) -> u64 {
        let a = |i: usize| a[i] as u32;
        match name {
            lift::MRS => self.cpu.mrs(a(0) != 0) as u64,
            lift::MSR => {
                self.msr(a(0) != 0, a(1), a(2));
                0
            }
            lift::RESTORE_CPSR => self.restore_cpsr() as u64,
            lift::READ_USER => *self.cpu.user_reg(a(0) as usize) as u64,
            lift::WRITE_USER => {
                *self.cpu.user_reg(a(0) as usize) = a(1);
                0
            }
            _ => unreachable!("unknown intrinsic {name}"),
        }
    }
}

impl Gba {
    pub fn new(program: Program, host: Host) -> Box<Gba> {
        let mut g = Box::new(Gba {
            cpu: ArmState::default(),
            ewram: vec![0; 0x4_0000].into(),
            iwram: vec![0; 0x8000].into(),
            rom: vec![],
            ppu: Ppu::new(),
            io: Io::new(),
            save: Save::None,
            host,
            stop: false,
            samples: vec![],
            program,
            cache: std::iter::repeat_with(|| None).take(CACHE).collect(),
            eval: Evaluator::default(),
            interpreted: 0,
            missed: HashMap::new(),
            log: vec![],
            debug_text: [0; 256],
            debug_on: false,
            watch: None,
        });
        for (addr, bytes) in g.program.data.clone() {
            g.map(addr as u32, bytes);
        }
        let saved = g.host.config.save.as_ref().and_then(|p| std::fs::read(p).ok());
        g.save = Save::detect(&g.rom, saved);
        // The state the boot ROM leaves behind.
        g.cpu.set_banked_sp(state::MODE_SVC, 0x0300_7fe0);
        g.cpu.set_banked_sp(state::MODE_IRQ, 0x0300_7fa0);
        g.cpu.r[13] = 0x0300_7f00;
        g.cpu.r[14] = 0x0800_0000;
        g.set_pc_key(g.program.entry);
        g.reschedule();
        g
    }

    /// Interpret a cartridge image without any lifted code.
    pub fn interpret(rom: &[u8], config: Config) -> Result<Box<Gba>, String> {
        let program = Program { entry: lift_gba::ROM, ..Default::default() };
        let host = Host::open(config, crate::CONTROLLER, crate::WIDTH, crate::HEIGHT)?;
        let mut g = Gba::new(program, host);
        g.map(lift_gba::ROM as u32, rom);
        let saved = g.host.config.save.as_ref().and_then(|p| std::fs::read(p).ok());
        g.save = Save::detect(&g.rom, saved);
        Ok(g)
    }

    /// Interpret a cartridge for some pictures and report where it went other
    /// than straight on, with the instruction set in the lowest bit.
    pub fn observe(program: Program, frames: u64) -> Result<Vec<u64>, String> {
        let config = Config { frames: Some(frames), headless: true, mute: true, ..Config::default() };
        let host = Host::with_backend(config, Box::new(Explorer::default()));
        let mut g = Gba::new(program, host);
        g.watch = Some(Arrivals::default());
        g.run();
        Ok(g.watch.take().map(|w| w.at.into_iter().collect()).unwrap_or_default())
    }

    fn map(&mut self, addr: u32, bytes: &[u8]) {
        if (0x08..0x0e).contains(&(addr >> 24)) {
            let at = (addr & 0x1ff_ffff) as usize;
            if self.rom.len() < at + bytes.len() {
                self.rom.resize(at + bytes.len(), 0);
            }
            self.rom[at..at + bytes.len()].copy_from_slice(bytes);
        } else {
            for (a, &b) in (addr..).zip(bytes) {
                match a >> 24 {
                    2 => self.ewram[a as usize & 0x3_ffff] = b,
                    3 => self.iwram[a as usize & 0x7fff] = b,
                    _ => {}
                }
            }
        }
    }

    fn key(&self) -> u64 {
        (self.cpu.r[15] | self.cpu.t as u32) as u64
    }
    pub(crate) fn set_pc_key(&mut self, key: u64) {
        self.cpu.r[15] = key as u32 & !1;
        self.cpu.t = key as u8 & 1;
    }

    pub(crate) fn msr(&mut self, spsr: bool, mask: u32, v: u32) {
        self.sync();
        self.cpu.msr(spsr, mask, v);
        self.reschedule();
    }

    pub(crate) fn restore_cpsr(&mut self) -> u32 {
        self.sync();
        self.cpu.restore_cpsr();
        self.reschedule();
        self.cpu.t as u32
    }

    pub fn run(&mut self) {
        self.run_until(None);
        if let (Some(path), Some(data)) = (&self.host.config.save, self.save.modified()) {
            if let Err(e) = std::fs::write(path, data) {
                eprintln!("cannot write {}: {e}", path.display());
            }
        }
        if self.host.config.verbose {
            eprintln!("{} frames, {} instructions interpreted", self.host.frame, self.interpreted);
            let mut missed: Vec<_> = self.missed.iter().collect();
            missed.sort_by_key(|(k, n)| (std::cmp::Reverse(**n), **k));
            for (entry, n) in missed.iter().take(20) {
                eprintln!("  {n:>10} from {entry:#010x}");
            }
        }
    }

    /// A call from lifted code to an address it could not name.
    pub(crate) fn call_indirect(&mut self, ret: u64) {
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
        // Entry address of the current stretch of interpreted code.
        let mut missed = None;
        while !self.stop {
            let key = self.key();
            if until == Some(key) {
                return;
            }
            if let Some(f) = self.program.lookup(key) {
                // SAFETY: `f` was emitted for this ABI and gets a pointer
                // valid for the whole machine, derived from `self`.
                unsafe { f(self as *mut Gba as *mut c_void) };
                missed = None;
            } else if key < 0x4000 {
                bios::step(self);
            } else {
                self.interpret_one();
                *self.missed.entry(*missed.get_or_insert(key)).or_default() += 1;
            }
        }
    }

    fn interpret_one(&mut self) {
        let at = CodeAddr::new(self.cpu.r[15] as u64, self.cpu.t);
        let slot = (at.addr as usize >> 1) % CACHE;
        // Compare the instruction bits, so code in RAM may change freely. A
        // Thumb BL is looked at as a pair.
        let bits = match self.fetch_window(at) {
            Some(b) => b,
            None => return self.crash(&format!("execution left mapped memory at {:#010x}", at.addr)),
        };
        let insn = match &self.cache[slot] {
            Some(c) if c.at == at && c.bits == bits => c.insn.clone(),
            _ => {
                let insn = Rc::new(ARM7TDMI.lift(&Live(self), at).expect("just fetched"));
                self.cache[slot] = Some(Cached { at, bits, insn: insn.clone() });
                insn
            }
        };
        if let Some(w) = &mut self.watch {
            let next = (insn.flow == Flow::Next).then(|| (at.addr + insn.size as u64) | at.mode as u64);
            w.visit(at.addr | at.mode as u64, next, false);
        }
        self.interpreted += 1;
        self.cpu.budget -= lift_gba::Gba.cycles(at, insn.size) as i32;
        let mut eval = std::mem::take(&mut self.eval);
        let next = eval.step(&insn, self);
        self.eval = eval;
        match next {
            Next::Goto { addr, mode } => {
                self.cpu.r[15] = addr as u32;
                self.cpu.t = mode;
            }
            Next::Syscall { name, arg, next } => {
                self.cpu.r[15] = next.addr as u32;
                self.cpu.t = next.mode;
                if name == lift::SWI {
                    self.swi(arg as u32);
                } else {
                    self.undefined(arg as u32);
                }
            }
        }
        if self.cpu.budget < 0 {
            self.tick();
        }
    }

    fn fetch_window(&self, at: CodeAddr) -> Option<u32> {
        let a = at.addr as u32;
        if at.mode == 0 {
            return self.fetch(a & !3, 4);
        }
        let first = self.fetch(a, 2)?;
        Some(first | self.fetch(a.wrapping_add(2), 2).unwrap_or(0) << 16)
    }

    fn fetch(&self, a: u32, n: usize) -> Option<u32> {
        let (mem, at): (&[u8], usize) = match a >> 24 {
            2 => (&self.ewram, a as usize & 0x3_ffff),
            3 => (&self.iwram, a as usize & 0x7fff),
            6 => (&self.ppu.vram, crate::ppu::vram_index(a)),
            8..=13 => (&self.rom, a as usize & 0x1ff_ffff),
            _ => return None,
        };
        let b = mem.get(at..at + n)?;
        Some(b.iter().rev().fold(0, |v, &x| v << 8 | x as u32))
    }

    pub(crate) fn swi(&mut self, imm: u32) {
        // ARM code puts the function number in the top byte of the comment.
        let n = if self.cpu.t == 0 { imm >> 16 } else { imm };
        self.sync();
        bios::call(self, n as u8);
        self.reschedule();
        if self.stop {
            self.cpu.r[15] = STOPPED;
        }
    }

    pub(crate) fn undefined(&mut self, raw: u32) {
        self.crash(&format!("undefined instruction {raw:#x} before {:#010x}", self.cpu.r[15]));
    }

    pub(crate) fn crash(&mut self, what: &str) {
        eprintln!("guest stopped: {what}");
        eprintln!("  registers {:08x?} cpsr {:08x}", self.cpu.r, self.cpu.cpsr());
        self.stop = true;
        self.cpu.r[15] = STOPPED;
    }

    /// The cycle budget ran out: let the hardware catch up and deliver
    /// interrupts. May change the PC, which makes lifted callers unwind.
    pub(crate) fn tick(&mut self) {
        self.sync();
        if self.stop {
            self.cpu.r[15] = STOPPED;
        } else if self.io.irq_pending() && self.cpu.irq_enabled() {
            let key = self.key();
            if let Some(w) = &mut self.watch {
                w.interrupt(key);
            }
            bios::enter_irq(self);
        }
        self.reschedule();
    }
}
