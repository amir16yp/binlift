//! The second processor (IOP) running its modules: a MIPS R3000 with its own
//! memory and hardware. Sony's modules and the game's run lifted, or are
//! interpreted where there is no lifted code; the libraries of the boot ROM are
//! provided by [`kernel`].

mod cdvd;
mod hw;
mod kernel;
mod sio2;
mod sound;
#[cfg(test)]
mod tests;

use lift_core::eval::{Evaluator, Host as Guest, Next};
use lift_core::{Architecture, CodeAddr, CodeSource, Lifted, RegId, Ty};
use lift_mips::{lift, MipsState, R3000A};
use lift_ps2::irx::{Linked, Module};
use lift_runtime::abi::{LiftedFn, Program};
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::rc::Rc;

pub(crate) use hw::Transfer;
use hw::{Hardware, CH_SIF1};
pub(crate) use sio2::Pad;

const RAM: usize = 2 << 20;
const CACHE: usize = 1 << 14;
/// Cycles of one sample of sound.
const SAMPLE: u64 = hw::CLOCK / 48_000;
/// Longest the processor runs before the hardware catches up.
const SLICE: u64 = 1024;

/// Values the program counter takes for this to act. No code lives there.
const RETURN: u32 = 0xffff_fe00;
const BOOT: u32 = 0xffff_fd00;
const IDLE: u32 = 0xffff_fc00;
const MODULE_DONE: u32 = 0xffff_fb00;
const YIELD: u32 = 0xffff_fa00;
const STOPPED: u32 = 0xffff_fff0;

struct Cached {
    pc: u32,
    words: (u32, u32),
    insn: Rc<Lifted>,
}

/// `cpu` must stay first: lifted code gets a pointer to it.
#[repr(C)]
pub struct Sub {
    pub(crate) cpu: MipsState,
    ram: Box<[u8]>,
    scratchpad: Box<[u8]>,
    pub(crate) hw: Hardware,
    kernel: kernel::Kernel,
    pub(crate) disc: Option<crate::iop::Disc>,
    cdvd: cdvd::Cdvd,
    sio2: sio2::Sio2,
    devices: sio2::Devices,
    pub(crate) spu: crate::spu2::Spu2,
    /// Cores whose channel waits for its data to be heard.
    playing: [bool; 2],
    /// When the next sample is due, and those not taken yet.
    sample_at: u64,
    heard: Vec<lift_runtime::sound::Sample>,
    /// The memory as it was linked, to start over from.
    image: Vec<u8>,
    modules: Vec<Module>,
    natives: Vec<(String, u32)>,
    exports: HashMap<(String, u32), u32>,
    /// Modules started at boot, in order.
    order: Vec<usize>,
    booted: bool,
    program: Program,
    originals: HashMap<u32, [u32; 2]>,
    cache: Vec<Option<Cached>>,
    eval: Evaluator,
    /// Cycles that are left to run, and what the budget was last set to.
    left: i64,
    scheduled: i32,
    now: u64,
    /// Where execution was when lifted code was made to return.
    resume: u32,
    /// What is to arrive from the program's processor.
    incoming: std::collections::VecDeque<Transfer>,
    reported: HashSet<String>,
    pub(crate) stopped: bool,
    pub interpreted: u64,
}

struct Live<'a>(&'a Sub);
impl CodeSource for Live<'_> {
    fn fetch16(&self, a: u64) -> Option<u16> {
        let w = self.0.fetch(a as u32 & !3)?;
        Some((w >> (8 * (a as u32 & 2))) as u16)
    }
    fn fetch32(&self, a: u64) -> Option<u32> {
        self.0.fetch(a as u32)
    }
}

impl Guest for Sub {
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
        let n = |i: usize| a[i] as u32;
        match name {
            lift::MFC0 => return self.mfc0(n(0)) as u64,
            lift::MTC0 => self.cpu.mtc0(n(0), n(1)),
            lift::RFE => self.cpu.rfe(),
            _ => self.report(format!("the instruction {name}")),
        }
        0
    }
}

impl Sub {
    /// A processor with `linked` in its memory, which starts the modules named
    /// in `boot` and runs `program` for what was lifted.
    pub fn new(linked: Linked, boot: &[String], program: Program) -> Box<Sub> {
        let order = boot.iter().filter_map(|name| linked.modules.iter().position(|m| &m.name == name)).collect();
        let mut originals = HashMap::new();
        let word = |at: usize| linked.ram.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().expect("four")));
        for f in program.functions {
            if let (Some(a), Some(b)) = (word(f.key as usize), word(f.key as usize + 4)) {
                originals.insert(f.key as u32, [a, b]);
            }
        }
        let mut sub = Box::new(Sub {
            cpu: MipsState::default(),
            ram: vec![0; RAM].into(),
            scratchpad: vec![0; 0x400].into(),
            hw: Hardware::new(),
            kernel: kernel::Kernel::default(),
            disc: None,
            cdvd: cdvd::Cdvd::new(),
            sio2: Default::default(),
            devices: Default::default(),
            spu: crate::spu2::Spu2::new(),
            playing: [false; 2],
            sample_at: 0,
            heard: vec![],
            image: linked.ram,
            modules: linked.modules,
            natives: linked.natives,
            exports: linked.exports,
            order,
            booted: false,
            program,
            originals,
            cache: std::iter::repeat_with(|| None).take(CACHE).collect(),
            eval: Evaluator::default(),
            left: 0,
            scheduled: 0,
            now: 0,
            resume: 0,
            incoming: Default::default(),
            reported: HashSet::new(),
            stopped: false,
            interpreted: 0,
        });
        sub.reset();
        sub
    }

    /// Start over, as after a reboot.
    pub fn reset(&mut self) {
        self.ram.fill(0);
        self.ram[..self.image.len()].copy_from_slice(&self.image);
        self.hw = Hardware::new();
        self.hw.now = self.now;
        self.kernel = kernel::Kernel::new(&self.order);
        self.cdvd = cdvd::Cdvd::new();
        self.sio2 = Default::default();
        self.spu.reset();
        self.playing = [false; 2];
        self.cpu = MipsState::default();
        self.cpu.sr = 0x401;
        self.cpu.r[29] = 0xf000;
        self.cpu.pc = BOOT;
        self.booted = false;
        self.incoming.clear();
    }

    pub(crate) fn report(&mut self, what: String) {
        if self.reported.insert(what.clone()) {
            eprintln!("iop: not supported: {what}");
        }
    }

    fn crash(&mut self, what: &str) {
        eprintln!("iop stopped: {what} (at {:#010x}, ra {:#010x})", self.cpu.pc, self.cpu.r[31]);
        self.stopped = true;
        self.cpu.pc = STOPPED;
    }

    fn string(&mut self, a: u32, most: u32) -> String {
        (0..most).map(|n| self.load8(a.wrapping_add(n))).take_while(|&c| c != 0).map(|c| c as char).collect()
    }

    fn at(a: u32) -> Option<usize> {
        let p = a & 0x1fff_ffff;
        (p < 0x80_0000).then_some(p as usize % RAM)
    }

    fn read(&mut self, a: u32, size: u32) -> u32 {
        let memory = match Self::at(a) {
            Some(at) => self.ram.get(at..at + size as usize),
            None => {
                let at = (a & 0x1fff_ffff).wrapping_sub(0x1f80_0000) as usize;
                self.scratchpad.get(at..at + size as usize)
            }
        };
        if let Some(bytes) = memory {
            let mut all = [0; 4];
            all[..size as usize].copy_from_slice(bytes);
            return u32::from_le_bytes(all);
        }
        self.sync();
        let p = a & 0x1fff_ffff;
        match p {
            0x1f80_1000..=0x1f80_1fff | 0x1d00_0000..=0x1d00_00ff => self.hw.read(p & !3) >> (8 * (p & 3)),
            0x1f40_2000..=0x1f40_20ff => self.cdvd_read(p & 0xff) as u32,
            0x1f80_8200..=0x1f80_82ff => self.sio2_read(p & 0xff),
            0x1f90_0000..=0x1f90_07ff => {
                let at = p & 0x7ff;
                let low = u32::from(self.sound_read(at & !1));
                if size == 4 {
                    low | u32::from(self.sound_read(at + 2)) << 16
                } else {
                    low >> (8 * (at & 1))
                }
            }
            // The boot ROM, of which there is no copy.
            0x1fc0_0000.. => 0,
            _ => {
                self.report(format!("a read of {a:#010x}"));
                0
            }
        }
    }

    fn write(&mut self, a: u32, size: u32, v: u32) {
        let memory = match Self::at(a) {
            Some(at) => self.ram.get_mut(at..at + size as usize),
            None => {
                let at = (a & 0x1fff_ffff).wrapping_sub(0x1f80_0000) as usize;
                self.scratchpad.get_mut(at..at + size as usize)
            }
        };
        if let Some(to) = memory {
            to.copy_from_slice(&v.to_le_bytes()[..size as usize]);
            return;
        }
        self.sync();
        let p = a & 0x1fff_ffff;
        match p {
            0x1f80_1000..=0x1f80_1fff | 0x1d00_0000..=0x1d00_00ff => {
                let mut v = v;
                // A half of a register of a channel.
                if size < 4 && matches!(p, 0x1f80_1080..=0x1f80_10ef | 0x1f80_1500..=0x1f80_155f) {
                    let shift = 8 * (p & 3);
                    let mask = (1u32 << (8 * size)) - 1;
                    v = self.hw.read(p & !3) & !(mask << shift) | (v & mask) << shift;
                    self.hw.write(p & !3, v, &self.ram);
                } else {
                    self.hw.write(p & !3, v, &self.ram);
                }
                self.arrive();
            }
            0x1f40_2000..=0x1f40_20ff => self.cdvd_write(p & 0xff, v as u8),
            0x1f80_8200..=0x1f80_82ff => self.sio2_write(p & 0xff, v),
            0x1f90_0000..=0x1f90_07ff => {
                self.sound_write(p & 0x7fe, v as u16);
                if size == 4 {
                    self.sound_write((p & 0x7fe) + 2, (v >> 16) as u16);
                }
            }
            // The cache.
            _ if a >= 0xfffe_0000 => {}
            _ => self.report(format!("a write to {a:#010x}")),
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

    pub fn mfc0(&mut self, reg: u32) -> u32 {
        match reg {
            // The processor, which modules check to be the IOP.
            15 => 0x1f,
            _ => self.cpu.mfc0(reg),
        }
    }
    pub fn mtc0(&mut self, reg: u32, v: u32) {
        self.cpu.mtc0(reg, v)
    }
    pub fn rfe(&mut self) {
        self.cpu.rfe()
    }
    pub fn breakpoint(&mut self, code: u32) {
        self.crash(&format!("break {code}"));
    }
    pub fn undefined(&mut self, word: u32) {
        self.crash(&format!("undefined instruction {word:#010x}"));
    }

    /// Data for this memory from the program's processor.
    pub(crate) fn receive(&mut self, transfer: Transfer) {
        self.incoming.push_back(transfer);
        self.arrive();
    }

    /// Put what has arrived into memory, as far as the channel is ready for it.
    fn arrive(&mut self) {
        while let Some(t) = self.incoming.front() {
            // A packet waits until the channel is armed again.
            if t.interrupt && self.hw.channels[CH_SIF1].chcr & 1 << 24 == 0 {
                return;
            }
            let Some(t) = self.incoming.pop_front() else { return };
            let to = t.to as usize % RAM;
            let n = t.data.len().min(RAM - to);
            self.ram[to..to + n].copy_from_slice(&t.data[..n]);
            if t.interrupt {
                self.hw.complete(CH_SIF1);
            }
        }
    }

    /// Bring the time up to the present.
    fn sync(&mut self) {
        let elapsed = (self.scheduled - self.cpu.budget).max(0);
        self.scheduled = self.cpu.budget;
        self.now += elapsed as u64;
        self.left -= elapsed as i64;
        self.hw.now = self.now;
    }

    fn reschedule(&mut self) {
        self.scheduled = SLICE as i32;
        self.cpu.budget = SLICE as i32;
    }

    /// Whether the word at `pc` jumps to itself, as a thread with nothing to do
    /// does.
    fn idles(&self, pc: u32) -> bool {
        self.fetch(pc).is_some_and(|w| w == 0x1000_ffff || w == 0x0800_0000 | pc >> 2 & 0x03ff_ffff)
    }

    fn skip_time(&mut self) {
        self.sync();
        let pass = SLICE.min(self.left.max(0) as u64);
        self.now += pass;
        self.left -= pass as i64;
        self.catch_up();
    }

    /// Let the hardware act on the time that has passed.
    fn catch_up(&mut self) {
        self.hw.advance(self.now);
        self.cdvd_advance();
        self.sio2_advance();
        self.sound_advance();
        while self.sample_at <= self.now {
            self.sample_at += SAMPLE;
            let sample = self.sample();
            // A second is kept at most, should nothing take them.
            if self.heard.len() < 48_000 {
                self.heard.push(sample);
            }
        }
        self.arrive();
    }

    /// The budget ran out: the hardware catches up.
    pub fn tick(&mut self) {
        self.sync();
        if self.idles(self.cpu.pc) {
            self.skip_time();
        }
        self.catch_up();
        self.reschedule();
        // Lifted code returns, for the loop below to act.
        let interrupted = self.interrupts_allowed() && self.interrupt_pending();
        if !self.kernel.in_interrupt && (self.left <= 0 || interrupted) && self.cpu.pc != STOPPED {
            self.resume = self.cpu.pc;
            self.cpu.pc = YIELD;
        }
    }

    /// Run for `cycles`.
    pub fn run(&mut self, cycles: u64) {
        if self.stopped {
            return;
        }
        self.left += cycles as i64;
        self.reschedule();
        self.run_until(None, false);
        self.sync();
        self.catch_up();
    }

    /// Plug a controller into a port, or pull it out.
    pub(crate) fn plug(&mut self, port: usize, pad: Option<Pad>) {
        self.devices.pads[port] = pad;
    }

    pub(crate) fn insert_card(&mut self, slot: usize, file: std::path::PathBuf) {
        self.devices.insert(slot, file);
    }

    pub(crate) fn save_cards(&mut self) {
        self.devices.save();
    }

    /// A vertical blank begins or ends.
    pub(crate) fn blank(&mut self, end: bool) {
        self.hw.raise(if end { hw::IRQ_EVBLANK } else { hw::IRQ_VBLANK });
    }

    pub(crate) fn take_sound(&mut self) -> Vec<lift_runtime::sound::Sample> {
        std::mem::take(&mut self.heard)
    }

    /// Whether the start of the console is over.
    pub fn booted(&self) -> bool {
        self.booted
    }

    #[cfg(test)]
    pub(crate) fn describe(&self) -> String {
        format!(
            "pc {:#x} ra {:#x} sr {:#x} stat {:#x} mask {:#x} dicr {:#x?} interpreted {} now {} left {}",
            self.cpu.pc,
            self.cpu.r[31],
            self.cpu.sr,
            self.hw.stat,
            self.hw.mask,
            self.hw.dicr,
            self.interpreted,
            self.now,
            self.left
        )
    }

    #[cfg(test)]
    pub(crate) fn waiting(&self) -> Vec<&str> {
        self.kernel.boot.iter().map(|&n| self.modules[n].name.as_str()).collect()
    }

    /// A call from lifted code to an address it could not name.
    pub fn call_indirect(&mut self, ret: u64) {
        let depth = self.cpu.depth;
        if depth < 200 {
            self.cpu.depth += 1;
            self.run_until(Some(ret as u32), true);
            self.cpu.depth = depth;
        }
    }

    fn lookup(&self, pc: u32) -> Option<LiftedFn> {
        let f = self.program.lookup(pc as u64)?;
        let same =
            self.originals.get(&pc).is_none_or(|o| self.fetch(pc) == Some(o[0]) && self.fetch(pc + 4) == Some(o[1]));
        same.then_some(f)
    }

    /// Execute until the program counter is `until`; without it, until the time
    /// is up. `nested` runs are inside lifted code, which a yield unwinds.
    fn run_until(&mut self, until: Option<u32>, nested: bool) {
        while !self.stopped {
            let pc = self.cpu.pc;
            if until == Some(pc) {
                return;
            }
            if until.is_none() && self.left <= 0 && pc != YIELD {
                return;
            }
            if pc != YIELD && self.interrupts_allowed() && self.interrupt_pending() {
                self.interrupt();
                continue;
            }
            match pc {
                YIELD if nested => return,
                YIELD => self.cpu.pc = self.resume,
                STOPPED => return,
                BOOT => self.boot_next(),
                MODULE_DONE => self.module_done(),
                IDLE => self.skip_time(),
                _ if (lift_ps2::irx::NATIVE..lift_ps2::irx::NATIVE + 0x1000).contains(&pc) => {
                    self.native(((pc - lift_ps2::irx::NATIVE) / 4) as usize)
                }
                _ => match self.lookup(pc) {
                    // SAFETY: `f` was emitted for this ABI and gets a pointer
                    // valid for the whole processor.
                    Some(f) => unsafe { f(self as *mut Sub as *mut c_void) },
                    None => self.interpret_one(),
                },
            }
        }
    }

    fn fetch(&self, a: u32) -> Option<u32> {
        let at = Self::at(a).filter(|_| a % 4 == 0)?;
        Some(u32::from_le_bytes(self.ram.get(at..at + 4)?.try_into().expect("four bytes")))
    }

    fn interpret_one(&mut self) {
        let pc = self.cpu.pc;
        // Below the first code there is nothing to run.
        if pc & 0x1fff_ffff < lift_ps2::irx::NATIVE {
            return self.crash("a call through a null pointer");
        }
        let Some(word) = self.fetch(pc) else {
            return self.crash("execution left memory");
        };
        if self.idles(pc) {
            return self.skip_time();
        }
        let words = (word, self.fetch(pc.wrapping_add(4)).unwrap_or(0));
        let slot = (pc as usize >> 2) % CACHE;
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
        self.cpu.budget -= count;
        let mut eval = std::mem::take(&mut self.eval);
        let next = eval.step(&insn, self);
        self.eval = eval;
        if self.stopped {
            return;
        }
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
            // Interpreted code need not unwind.
            self.sync();
            self.catch_up();
            self.reschedule();
        }
    }
}
