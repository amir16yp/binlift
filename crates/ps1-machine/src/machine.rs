//! CPU execution: dispatching to lifted code, interpreting the rest, time, and
//! delivering interrupts.

use crate::bios::Bios;
use crate::card::Card;
use crate::cdrom::{Cdrom, Media};
use crate::gpu::Gpu;
use crate::gte::Gte;
use crate::io::{self, Io};
use crate::spu::Spu;
use lift_core::eval::{Evaluator, Host as Guest, Next};
use lift_core::{Architecture, CodeAddr, CodeSource, Lifted, RegId, Ty};
use lift_mips::state::{SR_IEC, SR_IM2};
use lift_mips::{lift, MipsState, R3000A};
use lift_runtime::abi::{LiftedFn, Program};
use lift_runtime::sound::Sample;
use lift_runtime::{Button, Frame, Host, Input};
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::PathBuf;
use std::rc::Rc;

pub const RAM: usize = 2 << 20;
pub const CLOCK: u64 = 33_868_800;
/// Host call depth beyond which nested calls are refused (see `lift-llvm`).
const MAX_DEPTH: u32 = 1000;
const CACHE: usize = 1 << 16;
/// Longest the CPU runs before the hardware catches up.
const SLICE: u64 = 1024;
/// Cycles per sound sample.
const SAMPLE: u64 = CLOCK / 44_100;
/// Lines shown of a frame.
const VISIBLE: u64 = 240;

/// Values the guest PC takes to make the host return. No code lives there, so
/// every lifted function unwinds.
pub const EXIT: u32 = 0xffff_ff00;
pub const STOPPED: u32 = 0xffff_fff0;
pub const EXCEPTION_DONE: u32 = 0xffff_ffe0;
pub const CALLBACK_DONE: u32 = 0xffff_ffd0;

struct Cached {
    pc: u32,
    words: (u32, u32),
    insn: Rc<Lifted>,
}

/// `cpu` must stay first: lifted code gets a pointer to it, and the FFI layer
/// turns that back into a pointer to the whole machine.
#[repr(C)]
pub struct Ps1 {
    pub cpu: MipsState,
    pub(crate) ram: Box<[u8]>,
    scratch: [u8; 1024],
    pub(crate) gte: Gte,
    pub(crate) gpu: Gpu,
    pub(crate) spu: Spu,
    pub(crate) cdrom: Cdrom,
    pub(crate) io: Io,
    pub(crate) bios: Bios,
    pub(crate) cards: [Card; 2],
    pub(crate) host: Host,
    pub(crate) stop: bool,
    pub(crate) in_exception: bool,
    /// Cycles since power on, up to the last [`Ps1::sync`].
    pub(crate) now: u64,
    /// What the budget was last set to.
    scheduled: i32,
    frame_start: u64,
    shown: bool,
    next_sample: u64,
    samples: Vec<Sample>,
    picture: Vec<u32>,
    program: Program,
    /// The first words of each lifted function, as they were.
    originals: HashMap<u32, [u32; 4]>,
    /// The lifted pieces of code on the disc: where each goes, and its bytes.
    overlays: Vec<(u32, &'static [u8])>,
    cache: Vec<Option<Cached>>,
    eval: Evaluator,
    /// Instructions executed by the interpreter.
    pub interpreted: u64,
    /// Where execution left lifted code, and how many instructions were then
    /// interpreted before it returned.
    pub missed: HashMap<u32, u64>,
}

/// Bytes that must be unchanged for an overlay's code to run.
const COMPARED: usize = 64;

struct Live<'a>(&'a Ps1);
impl CodeSource for Live<'_> {
    fn fetch16(&self, a: u64) -> Option<u16> {
        self.0.fetch(a as u32 & !1).map(|v| v as u16)
    }
    fn fetch32(&self, a: u64) -> Option<u32> {
        self.0.fetch(a as u32)
    }
}

impl Guest for Ps1 {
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
            lift::MFC0 => return self.cpu.mfc0(a(0)) as u64,
            lift::MTC0 => self.mtc0(a(0), a(1)),
            lift::RFE => self.rfe(),
            lift::MFC2 => return self.gte.data(a(0)) as u64,
            lift::CFC2 => return self.gte.control(a(0)) as u64,
            lift::MTC2 => self.gte.set_data(a(0), a(1)),
            lift::CTC2 => self.gte.set_control(a(0), a(1)),
            lift::GTE => self.gte.command(a(0)),
            _ => unreachable!("unknown intrinsic {name}"),
        }
        0
    }
}

/// The files of the two memory cards.
fn card_files(host: &Host) -> [Option<PathBuf>; 2] {
    let save = host.config.save.as_ref();
    [save.cloned(), save.map(|p| p.with_extension("2.sav"))]
}

/// Offset in RAM, which is mirrored four times.
fn in_ram(physical: u32) -> Option<usize> {
    (physical < 4 * RAM as u32).then_some(physical as usize & (RAM - 1))
}

fn physical(a: u32) -> u32 {
    a & 0x1fff_ffff
}

impl Ps1 {
    pub fn new(program: Program, host: Host, disc: Option<Media>) -> Box<Ps1> {
        let header = program.data.iter().find(|(a, _)| *a == lift_ps1::HEADER).map(|(_, b)| *b).unwrap_or_default();
        let word = |n: usize| {
            header.get(4 * n..4 * n + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().expect("four bytes")))
        };
        let mut p = Box::new(Ps1 {
            cpu: MipsState::default(),
            ram: vec![0; RAM].into(),
            scratch: [0; 1024],
            gte: Gte::default(),
            gpu: Gpu::new(),
            spu: Spu::new(),
            cdrom: Cdrom::new(disc),
            io: Io::new(),
            bios: Bios::default(),
            cards: card_files(&host).map(|path| Card::new(path.and_then(|p| std::fs::read(p).ok()))),
            host,
            stop: false,
            in_exception: false,
            now: 0,
            scheduled: 0,
            frame_start: 0,
            shown: false,
            next_sample: SAMPLE,
            samples: vec![],
            picture: vec![0; crate::WIDTH * crate::HEIGHT],
            program,
            originals: HashMap::new(),
            overlays: vec![],
            cache: std::iter::repeat_with(|| None).take(CACHE).collect(),
            eval: Evaluator::default(),
            interpreted: 0,
            missed: HashMap::new(),
        });
        if !p.host.config.software {
            match p.gpu.use_hardware() {
                Ok(name) if p.host.config.verbose => eprintln!("drawing on {name}"),
                Ok(_) => {}
                Err(e) => eprintln!("drawing without the graphics card: {e}"),
            }
        }
        for (addr, bytes) in p.program.data.clone() {
            if let Some(at) = in_ram(physical(addr as u32)).filter(|_| addr < lift_ps1::HEADER) {
                let n = bytes.len().min(RAM - at);
                p.ram[at..at + n].copy_from_slice(&bytes[..n]);
            }
        }
        let data = |at: u64| p.program.data.iter().find(|(a, _)| *a == at).map(|(_, b)| *b);
        let table = data(lift_ps1::overlays::TABLE).unwrap_or_default();
        p.overlays = (1u64..)
            .zip(table.chunks_exact(8))
            .filter_map(|(number, entry)| {
                let ram = u32::from_le_bytes(entry[..4].try_into().expect("four bytes"));
                Some((ram, data(lift_ps1::overlays::BYTES + (number << 24))?))
            })
            .collect();
        for f in p.program.functions.iter().filter(|f| f.key >> 32 == 0) {
            let at = f.key as u32;
            if let Some(words) = p.words(at) {
                p.originals.insert(at, words);
            }
        }
        p.cpu.pc = word(0);
        p.cpu.r[28] = word(1);
        p.cpu.r[29] = word(2);
        p.cpu.r[30] = word(2);
        p.cpu.r[31] = EXIT;
        // What the BIOS leaves behind: interrupts enabled.
        p.cpu.sr = 0x4000_0000 | SR_IEC | SR_IM2;
        p.reschedule();
        p
    }

    fn words(&self, a: u32) -> Option<[u32; 4]> {
        let at = in_ram(physical(a))?;
        let b = self.ram.get(at..at + 16)?;
        Some(std::array::from_fn(|n| u32::from_le_bytes(b[4 * n..4 * n + 4].try_into().expect("four bytes"))))
    }

    fn fetch(&self, a: u32) -> Option<u32> {
        let at = in_ram(physical(a))?;
        let b = self.ram.get(at & !3..(at & !3) + 4)?;
        Some(u32::from_le_bytes(b.try_into().expect("four bytes")))
    }

    fn read(&mut self, a: u32, size: u32) -> u32 {
        let p = physical(a);
        let memory: &[u8] = if let Some(at) = in_ram(p) {
            &self.ram[at..]
        } else if (0x1f80_0000..0x1f80_0400).contains(&p) {
            &self.scratch[(p - 0x1f80_0000) as usize..]
        } else if (0x1f80_1000..0x1f80_3000).contains(&p) {
            return self.port_read(p - 0x1f80_1000, size);
        } else if (0x1f00_0000..0x1f80_0000).contains(&p) {
            // Nothing on the expansion port.
            return u32::MAX;
        } else {
            return 0;
        };
        memory.iter().take(size as usize).rev().fold(0, |v, &b| v << 8 | b as u32)
    }

    fn write(&mut self, a: u32, size: u32, v: u32) {
        // With the cache isolated, stores do not reach memory.
        if self.cpu.sr & 0x1_0000 != 0 {
            return;
        }
        let p = physical(a);
        let memory: &mut [u8] = if let Some(at) = in_ram(p) {
            &mut self.ram[at..]
        } else if (0x1f80_0000..0x1f80_0400).contains(&p) {
            &mut self.scratch[(p - 0x1f80_0000) as usize..]
        } else if (0x1f80_1000..0x1f80_3000).contains(&p) {
            return self.port_write(p - 0x1f80_1000, size, v);
        } else {
            return;
        };
        for (n, b) in memory.iter_mut().take(size as usize).enumerate() {
            *b = (v >> (8 * n)) as u8;
        }
    }

    pub fn load8(&mut self, a: u32) -> u8 {
        self.read(a, 1) as u8
    }
    pub fn load16(&mut self, a: u32) -> u16 {
        self.read(a & !1, 2) as u16
    }
    pub fn load32(&mut self, a: u32) -> u32 {
        self.read(a & !3, 4)
    }
    pub fn store8(&mut self, a: u32, v: u8) {
        self.write(a, 1, v as u32)
    }
    pub fn store16(&mut self, a: u32, v: u16) {
        self.write(a & !1, 2, v as u32)
    }
    pub fn store32(&mut self, a: u32, v: u32) {
        self.write(a & !3, 4, v)
    }

    pub fn mtc0(&mut self, reg: u32, v: u32) {
        self.cpu.mtc0(reg, v);
        self.expire();
    }

    pub fn rfe(&mut self) {
        self.cpu.rfe();
        self.expire();
    }

    pub fn mfc2(&self, reg: u32) -> u32 {
        self.gte.data(reg)
    }
    pub fn cfc2(&self, reg: u32) -> u32 {
        self.gte.control(reg)
    }
    pub fn mtc2(&mut self, reg: u32, v: u32) {
        self.gte.set_data(reg, v)
    }
    pub fn ctc2(&mut self, reg: u32, v: u32) {
        self.gte.set_control(reg, v)
    }
    pub fn gte_command(&mut self, command: u32) {
        self.gte.command(command)
    }

    /// Look at the hardware at the next opportunity.
    pub(crate) fn expire(&mut self) {
        self.sync();
        self.cpu.budget = -1;
        self.scheduled = -1;
    }

    fn frame_cycles(&self) -> u64 {
        if self.gpu.pal() {
            CLOCK / 50
        } else {
            CLOCK * 1001 / 60_000
        }
    }

    /// The line of the picture being sent to the screen.
    pub(crate) fn line(&self) -> u64 {
        let lines = if self.gpu.pal() { 314 } else { 263 };
        (self.now - self.frame_start) * lines / self.frame_cycles()
    }

    /// Bring the hardware up to the present.
    pub(crate) fn sync(&mut self) {
        let elapsed = (self.scheduled - self.cpu.budget).max(0) as u64;
        self.scheduled = self.cpu.budget;
        if elapsed == 0 {
            return;
        }
        self.now += elapsed;
        self.advance_timers(elapsed);
        while self.next_sample <= self.now {
            self.spu.step(&mut self.samples);
            self.next_sample += SAMPLE;
        }
        if self.cdrom.tick(self.now) {
            self.raise(io::CDROM);
        }
        if self.io.pad_interrupt.is_some_and(|at| at <= self.now) {
            self.io.pad_interrupt = None;
            self.raise(io::PAD);
        }
        if !self.shown && self.line() >= VISIBLE {
            self.shown = true;
            self.vblank();
        }
        if self.now - self.frame_start >= self.frame_cycles() {
            self.frame_start += self.frame_cycles();
            self.shown = false;
        }
    }

    pub(crate) fn reschedule(&mut self) {
        let mut next = SLICE;
        for (n, t) in self.io.timers.iter().enumerate() {
            next = next.min(t.until_interrupt(n));
        }
        let until = |at: u64| at.saturating_sub(self.now).max(32);
        next = next.min(until(self.cdrom.due()));
        next = next.min(until(self.io.pad_interrupt.unwrap_or(u64::MAX)));
        if self.irq_pending() {
            next = 0;
        }
        self.scheduled = next as i32;
        self.cpu.budget = next as i32;
    }

    fn vblank(&mut self) {
        self.gpu.show(&mut self.picture, crate::WIDTH, crate::HEIGHT);
        self.host.play(&self.samples);
        self.samples.clear();
        let frame = Frame { width: crate::WIDTH, height: crate::HEIGHT, pixels: &self.picture };
        self.host.interpreted(self.interpreted);
        match self.host.present(frame) {
            Some(inputs) => {
                self.io.buttons = [buttons(inputs[0]), buttons(inputs[1])];
                self.raise(io::VBLANK);
                self.bios_vblank();
            }
            None => self.stop = true,
        }
    }

    fn irq_pending(&self) -> bool {
        self.io.status & self.io.mask != 0 && self.cpu.sr & (SR_IEC | SR_IM2) == SR_IEC | SR_IM2 && !self.in_exception
    }

    /// The cycle budget ran out: let the hardware catch up and deliver
    /// interrupts.
    pub fn tick(&mut self) {
        self.sync();
        if !self.stop && self.irq_pending() {
            self.exception();
        }
        if self.stop {
            self.cpu.pc = STOPPED;
        } else {
            self.reschedule();
        }
    }

    pub fn run(&mut self) {
        self.run_until(None);
        for (card, path) in self.cards.iter().zip(card_files(&self.host)) {
            if let Some(path) = path.filter(|_| card.dirty) {
                if let Err(e) = std::fs::write(&path, &card.data) {
                    eprintln!("cannot write {}: {e}", path.display());
                }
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
    pub fn call_indirect(&mut self, ret: u64) {
        let depth = self.cpu.depth;
        if depth < MAX_DEPTH {
            self.cpu.depth += 1;
            self.run_until(Some(ret as u32));
            self.cpu.depth = depth;
        }
    }

    /// The lifted function starting at or continuing from `pc`, unless other
    /// code has since been loaded there.
    fn lookup(&mut self, pc: u32) -> Option<LiftedFn> {
        // Lifted code knows the addresses of the program's own segment only.
        let canonical = physical(pc) | 0x8000_0000;
        let own = self.program.lookup(canonical as u64);
        let unchanged = || self.originals.get(&canonical).is_none_or(|o| self.words(canonical) == Some(*o));
        let f = own.filter(|_| unchanged()).or_else(|| {
            self.overlays.iter().zip(1u64..).find_map(|(&(ram, bytes), number)| {
                self.is_loaded(ram, bytes, canonical).then(|| self.program.lookup(number << 32 | canonical as u64))?
            })
        })?;
        self.cpu.pc = canonical;
        Some(f)
    }

    /// Whether the code at `pc` is that of a piece: what follows is as on the
    /// disc.
    fn is_loaded(&self, ram: u32, bytes: &[u8], pc: u32) -> bool {
        let from = pc.wrapping_sub(ram) as usize;
        let Some(rest) = bytes.get(from..).filter(|r| !r.is_empty()) else { return false };
        let n = rest.len().min(COMPARED);
        in_ram(physical(pc)).and_then(|at| self.ram.get(at..at + n)) == Some(&rest[..n])
    }

    /// Execute from the guest PC until it equals `until` or the host stops.
    /// Guest state lives entirely in `self`, so it does not matter which host
    /// frame ends up executing which guest code.
    pub(crate) fn run_until(&mut self, until: Option<u32>) {
        // Entry address of the current stretch of interpreted code.
        let mut missed = None;
        while !self.stop {
            let pc = self.cpu.pc;
            if until == Some(pc) {
                return;
            }
            match pc {
                EXIT => {
                    self.stop = true;
                }
                // These end an inner run, whatever it waits for.
                STOPPED | EXCEPTION_DONE | CALLBACK_DONE => return,
                _ if matches!(physical(pc), 0xa0 | 0xb0 | 0xc0) => self.bios_call(physical(pc)),
                _ => {
                    if let Some(f) = self.lookup(pc) {
                        // SAFETY: `f` was emitted for this ABI and gets a
                        // pointer valid for the whole machine.
                        unsafe { f(self as *mut Ps1 as *mut c_void) };
                        missed = None;
                    } else {
                        self.interpret_one();
                        *self.missed.entry(*missed.get_or_insert(pc)).or_default() += 1;
                    }
                }
            }
        }
    }

    fn interpret_one(&mut self) {
        let pc = self.cpu.pc;
        let Some(word) = self.fetch(pc).filter(|_| pc % 4 == 0) else {
            return self.crash(&format!("execution left RAM at {pc:#010x}"));
        };
        let words = (word, self.fetch(pc.wrapping_add(4)).unwrap_or(0));
        let slot = (pc as usize >> 2) % CACHE;
        // Compare the instruction words, so loaded code may change freely.
        let insn = match &self.cache[slot] {
            Some(c) if c.pc == pc && c.words == words => c.insn.clone(),
            _ => {
                let at = CodeAddr::new(pc as u64, 0);
                let insn = Rc::new(R3000A.lift(&Live(self), at).expect("just fetched"));
                self.cache[slot] = Some(Cached { pc, words, insn: insn.clone() });
                insn
            }
        };
        let count = insn.size as i32 / 4;
        self.interpreted += count as u64;
        self.cpu.budget -= count * 2;
        let mut eval = std::mem::take(&mut self.eval);
        let next = eval.step(&insn, self);
        self.eval = eval;
        match next {
            Next::Goto { addr, .. } => self.cpu.pc = addr as u32,
            Next::Syscall { name, arg, next } => {
                self.cpu.pc = next.addr as u32;
                match name {
                    lift::SYSCALL => self.syscall(),
                    lift::BREAK => self.breakpoint(arg as u32),
                    _ => self.undefined(arg as u32),
                }
            }
        }
        if self.cpu.budget < 0 {
            self.tick();
        }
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
}

/// The buttons as a digital pad reports them.
fn buttons(input: Input) -> u16 {
    use Button::*;
    #[rustfmt::skip]
    let order = [
        (Select, 0), (Start, 3), (Up, 4), (Right, 5), (Down, 6), (Left, 7),
        (L2, 8), (R2, 9), (L, 10), (R, 11),
        // Triangle, circle, cross and square by where they are.
        (X, 12), (A, 13), (B, 14), (Y, 15),
    ];
    order.into_iter().filter(|(b, _)| input.held(*b)).fold(0xffff, |v, (_, bit)| v & !(1 << bit))
}
