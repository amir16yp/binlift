//! CPU execution: dispatching to lifted code, interpreting the rest, memory,
//! time, and delivering interrupts and exceptions.

use crate::io::{self, Io, SRAM};
use crate::rdp::Rdp;
use crate::rsp::native::Native;
use crate::rsp::Rsp;
use crate::saves::{self, Flash};
use lift_core::eval::{Evaluator, Host as Guest, Next};
use lift_core::{Architecture, CodeAddr, CodeSource, Lifted, RegId, Ty};
use lift_mips::vr4300::state::{SR_ERL, SR_EXL, SR_IE};
use lift_mips::vr4300::{lift, State, VR4300};
pub use lift_runtime::abi::Program;
use lift_runtime::abi::LiftedFn;
use lift_runtime::sound::Sample;
use lift_runtime::{Frame, Host, Inputs};
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::PathBuf;
use std::rc::Rc;

/// With the Expansion Pak.
const RAM: usize = 8 << 20;
pub const CLOCK: u64 = 93_750_000;
/// Host call depth beyond which nested calls are refused (see `lift-llvm`).
const MAX_DEPTH: u32 = 1000;
const CACHE: usize = 1 << 16;
/// Longest the CPU runs before the hardware catches up.
const SLICE: u64 = 4096;
const FRAME: u64 = CLOCK / 60;
/// Lines of a whole picture, and the first one that is not shown.
const LINES: u64 = 262;
const BLANK: u64 = 240;

/// Values the guest PC takes to make the host return. No code lives there.
const EXIT: u32 = 0xffff_ff00;
const STOPPED: u32 = 0xffff_fff0;
/// Where interrupts and exceptions go.
const VECTOR: u32 = 0x8000_0180;
/// Where the CPU goes when the TLB has no entry for an address.
const REFILL: u32 = 0x8000_0000;
/// Where a handler returns to when it was called from the middle of an access.
const RETRY: u32 = 0xffff_ff10;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Event {
    Pi,
    Si,
    Dp,
    Ai,
}

/// Whether an instruction has a delay slot.
fn is_branch(word: u32) -> bool {
    match word >> 26 {
        // `jr` and `jalr`.
        0 => matches!(word & 63, 8 | 9),
        // Branches on the sign, jumps and the other branches.
        1..=7 | 20..=23 => true,
        // Branches on the floating point condition.
        17 => word >> 21 & 31 == 8,
        _ => false,
    }
}

struct Cached {
    pc: u32,
    words: (u32, u32),
    insn: Rc<Lifted>,
}

#[derive(Clone, Copy, Default)]
struct TlbEntry {
    mask: u64,
    hi: u64,
    lo: [u64; 2],
}

/// Bytes that must be unchanged for an overlay's code to run.
const COMPARED: u32 = 64;

struct Overlay {
    ram: u32,
    rom: u32,
    len: u32,
}

/// `cpu` must stay first: lifted code gets a pointer to it, and the FFI layer
/// turns that back into a pointer to the whole machine.
#[repr(C)]
pub struct Machine {
    pub cpu: State,
    pub(crate) ram: Box<[u8]>,
    pub(crate) spmem: Box<[u8; 0x2000]>,
    rom: &'static [u8],
    pub(crate) sram: Box<[u8]>,
    pub(crate) eeprom: Vec<u8>,
    pub(crate) flash: Flash,
    /// The Controller Pak of the first controller.
    pub(crate) pak: Box<[u8]>,
    /// Whether the saves changed since they were written.
    pub(crate) dirty: bool,
    save: Option<PathBuf>,
    pub(crate) io: Io,
    pub(crate) rsp: Rsp,
    /// Its recompiled microcode.
    pub(crate) native: Native,
    /// Instructions it has run ahead of its time.
    pub(crate) rsp_ahead: u64,
    /// Its instructions that ran recompiled, and interpreted.
    pub(crate) rsp_ran: [u64; 2],
    pub(crate) rdp: Rdp,
    /// The time up to which the signal processor has run.
    rsp_at: u64,
    /// The memory of the controller interface.
    pub(crate) pif: [u8; 64],
    /// The registers of the system control coprocessor.
    cp0: [u64; 32],
    tlb: [TlbEntry; 32],
    host: Host,
    stop: bool,
    pub(crate) inputs: Inputs,
    pub(crate) dpad: bool,
    /// Cycles since power on, up to the last [`Machine::sync`].
    now: u64,
    /// What the budget was last set to.
    scheduled: i32,
    frame_start: u64,
    shown: bool,
    interrupted_line: bool,
    events: Vec<(u64, Event)>,
    pub(crate) samples: Vec<Sample>,
    pub(crate) resample: u64,
    picture: Vec<u32>,
    program: Program,
    /// The first words of each lifted function, as they were.
    originals: HashMap<u32, [u32; 4]>,
    /// The lifted pieces of code that the program loads by itself.
    overlays: Vec<Overlay>,
    cache: Vec<Option<Cached>>,
    eval: Evaluator,
    /// Instructions executed by the interpreter.
    pub interpreted: u64,
    /// Where execution left lifted code, and how many instructions were then
    /// interpreted before it returned.
    pub missed: HashMap<u32, u64>,
}

struct Live<'a>(&'a Machine);
impl CodeSource for Live<'_> {
    fn fetch16(&self, a: u64) -> Option<u16> {
        let w = self.0.fetch(a as u32 & !3)?;
        Some((w >> (16 - 8 * (a as u32 & 2))) as u16)
    }
    fn fetch32(&self, a: u64) -> Option<u32> {
        self.0.fetch(a as u32)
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
            Ty::I8 => self.load8(a as u32) as u64,
            Ty::I16 => self.load16(a as u32) as u64,
            Ty::I64 => self.load64(a as u32),
            _ => self.load32(a as u32) as u64,
        }
    }
    fn store(&mut self, a: u64, ty: Ty, v: u64) {
        match ty {
            Ty::I8 => self.store8(a as u32, v as u8),
            Ty::I16 => self.store16(a as u32, v as u16),
            Ty::I64 => self.store64(a as u32, v),
            _ => self.store32(a as u32, v as u32),
        }
    }
    fn intrinsic(&mut self, name: &'static str, a: &[u64]) -> u64 {
        let n = |i: usize| a[i] as u32;
        match name {
            lift::MFC0 => return self.mfc0(n(0)),
            lift::MTC0 => self.mtc0(n(0), a[1]),
            lift::TLB => self.tlb_op(n(0)),
            lift::ERET => return self.eret() as u64,
            lift::FPU => self.cpu.fpu(n(0)),
            lift::FCC => return self.cpu.condition() as u64,
            lift::CFC1 => return self.cfc1(n(0)) as u64,
            lift::CTC1 => self.ctc1(n(0), n(1)),
            lift::FGET32 => return self.cpu.get32(n(0)) as u64,
            lift::FSET32 => self.cpu.set32(n(0), n(1)),
            lift::FGET64 => return self.cpu.get64(n(0)),
            lift::FSET64 => self.cpu.set64(n(0), a[1]),
            lift::DMULT => self.dmult(a[0], a[1], n(2) != 0),
            _ => unreachable!("unknown intrinsic {name}"),
        }
        0
    }
}

fn word_at(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map_or(0, |w| u32::from_be_bytes(w.try_into().expect("four bytes")))
}

impl Machine {
    pub fn new(program: Program, host: Host) -> Result<Box<Machine>, String> {
        let rom = program.data.iter().find(|(a, _)| *a == lift_n64::ROM).map(|(_, b)| *b);
        let rom = rom.filter(|r| r.len() > lift_n64::PROGRAM).ok_or("the program has no cartridge")?;
        let mut eeprom_size = 512;
        let mut dpad = false;
        for name in &host.config.with {
            match name.as_str() {
                "eeprom16k" => eeprom_size = 2048,
                "dpad" => dpad = true,
                _ => return Err(format!("unknown hardware {name}; there is: eeprom16k, dpad")),
            }
        }
        let mut p = Box::new(Machine {
            cpu: State::default(),
            ram: vec![0; RAM].into(),
            spmem: Box::new([0; 0x2000]),
            rom,
            sram: vec![0; SRAM].into(),
            eeprom: vec![0; eeprom_size],
            flash: Flash::new(),
            pak: saves::formatted_pak(),
            dirty: false,
            save: host.config.save.clone(),
            io: Io::default(),
            rsp: Rsp::default(),
            native: Native::new(),
            rsp_ahead: 0,
            rsp_ran: [0; 2],
            rdp: Rdp::default(),
            rsp_at: 0,
            pif: [0; 64],
            cp0: [0; 32],
            tlb: [TlbEntry::default(); 32],
            host,
            stop: false,
            inputs: Inputs::default(),
            dpad,
            now: 0,
            scheduled: 0,
            frame_start: 0,
            shown: false,
            interrupted_line: false,
            events: vec![],
            samples: vec![],
            resample: 0,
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
            match p.rdp.use_hardware() {
                Ok(name) if p.host.config.verbose => eprintln!("drawing on {name}"),
                Ok(_) => {}
                Err(e) => eprintln!("drawing without the graphics card: {e}"),
            }
        }
        p.load_saves()?;        p.boot();
        Ok(p)
    }

    /// What the boot code does: copy the program and set up what it expects.
    fn boot(&mut self) {
        let rom = self.rom;
        let entry = lift_n64::entry(rom);
        let code = &rom[lift_n64::PROGRAM..rom.len().min(lift_n64::PROGRAM + lift_n64::BOOT_SIZE)];
        let at = (entry & 0x1fff_ffff) as usize;
        let n = code.len().min(RAM.saturating_sub(at));
        if n > 0 {
            self.ram[at..at + n].copy_from_slice(&code[..n]);
        }
        // Over that, the pieces that were lifted, so that data edited before a
        // rebuild takes effect.
        for &(addr, bytes) in &self.program.data {
            let at = (addr & 0x1fff_ffff) as usize;
            if addr != lift_n64::ROM && at < RAM {
                let n = bytes.len().min(RAM - at);
                self.ram[at..at + n].copy_from_slice(&bytes[..n]);
            }
        }
        self.spmem[..lift_n64::PROGRAM].copy_from_slice(&rom[..lift_n64::PROGRAM]);
        let cic = lift_n64::cic(rom);
        // TV system (NTSC), cartridge, its address, a cold reset and the RAM.
        for (at, v) in [(0x300, 1), (0x304, 0), (0x308, 0xb000_0000), (0x30c, 0), (0x314, 0), (0x318, RAM as u32)] {
            self.ram[at..at + 4].copy_from_slice(&v.to_be_bytes());
        }
        let seed = match cic {
            6103 => 0x78,
            6105 => 0x91,
            6106 => 0x85,
            _ => 0x3f,
        };
        self.cpu.pc = entry;
        self.cpu.r[20] = 1;
        self.cpu.r[22] = seed;
        self.cpu.r[29] = 0xffff_ffff_a400_1ff0;
        self.cpu.r[31] = EXIT as i32 as u64;
        self.cpu.sr = 0x3400_0000;
        self.cp0[15] = 0x0b22;
        self.cp0[16] = 0x7006_e463;
        self.io.sp_boot();
        let table = self.program.data.iter().find(|(a, _)| *a == lift_n64::overlays::TABLE);
        let words = table.map_or(&[][..], |(_, b)| *b).chunks_exact(4);
        let words: Vec<u32> = words.map(|w| u32::from_le_bytes(w.try_into().expect("four bytes"))).collect();
        self.overlays = words.chunks_exact(3).map(|w| Overlay { ram: w[0], rom: w[1], len: w[2] }).collect();
        for f in self.program.functions.iter().filter(|f| f.key >> 32 == 0) {
            let at = f.key as u32;            if let Some(words) = self.words(at) {
                self.originals.insert(at, words);
            }
        }
        self.reschedule();
    }

    fn save_parts(&mut self) -> [&mut [u8]; 4] {
        [&mut self.eeprom, &mut self.sram, &mut self.flash.data, &mut self.pak]
    }

    fn load_saves(&mut self) -> Result<(), String> {
        let Some(path) = &self.save else { return Ok(()) };
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
        };
        let mut rest = bytes.as_slice();
        for part in self.save_parts() {
            let n = part.len().min(rest.len());
            part[..n].copy_from_slice(&rest[..n]);
            rest = &rest[n..];
        }
        Ok(())
    }

    fn write_saves(&mut self) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        let Some(path) = self.save.clone() else { return };
        let bytes = self.save_parts().concat();
        if let Err(e) = std::fs::write(&path, bytes) {
            eprintln!("cannot write {}: {e}", path.display());
        }
    }

    pub(crate) fn rom_byte(&self, at: u32) -> u8 {
        self.rom.get(at as usize).copied().unwrap_or(0)
    }
    pub(crate) fn start_rsp(&mut self) {
        self.sync();
        self.rsp_at = self.now;
        self.expire();
    }

    pub(crate) fn ram_get(&self, at: u32) -> u8 {
        self.ram.get((at & 0x00ff_ffff) as usize).copied().unwrap_or(0)
    }
    pub(crate) fn ram_set(&mut self, at: u32, v: u8) {
        if let Some(b) = self.ram.get_mut((at & 0x00ff_ffff) as usize) {
            *b = v;
        }
    }
    pub(crate) fn ram_word(&self, at: u32) -> u32 {
        word_at(&self.ram, (at & 0x00ff_fffc) as usize)
    }

    /// The physical address, unless the TLB maps none.
    fn physical(&self, a: u32) -> Option<u32> {
        if a & 0xc000_0000 == 0x8000_0000 {
            return Some(a & 0x1fff_ffff);
        }
        self.tlb.iter().find_map(|e| {
            let offset = e.mask as u32 | 0x1fff;
            if (a ^ e.hi as u32) & !offset != 0 {
                return None;
            }
            let global = e.lo[0] & e.lo[1] & 1 != 0;
            if !global && (e.hi ^ self.cp0[10]) & 0xff != 0 {
                return None;
            }
            let half = (offset >> 1) + 1;
            let lo = e.lo[(a & half != 0) as usize];
            (lo & 2 != 0).then_some(((lo >> 6) as u32) << 12 & !(offset >> 1) | a & (offset >> 1))
        })
    }

    /// The physical address of a load or store. A missing page is loaded by the
    /// program's own handler, which is called from here: lifted code cannot
    /// leave an instruction and repeat it.
    fn mapped(&mut self, a: u32, store: bool) -> Option<u32> {
        let p = self.physical(a);
        if p.is_some() || self.stop {
            return p;
        }
        if self.cpu.sr & SR_EXL == 0 {
            let saved = (self.cpu.pc, self.cp0[13], self.cp0[14]);
            self.tlb_miss(a, store, RETRY, false);
            self.run_until(Some(RETRY));
            (self.cpu.pc, self.cp0[13], self.cp0[14]) = saved;
        }
        let p = self.physical(a);
        if p.is_none() {
            self.crash(&format!("access to the unmapped address {a:#010x}, which the program did not map"));
        }
        p
    }

    /// Raise the exception for an address the TLB does not translate.
    fn tlb_miss(&mut self, a: u32, store: bool, from: u32, delay_slot: bool) {
        let hi = (a & !0x1fff) | (self.cp0[10] as u32 & 0xff);
        let matches = self.tlb.iter().any(|e| (a ^ e.hi as u32) & !(e.mask as u32 | 0x1fff) == 0);
        let nested = self.cpu.sr & SR_EXL != 0;
        self.cp0[8] = a as i32 as u64;
        self.cp0[10] = hi as i32 as u64;
        self.cp0[4] = self.cp0[4] & !0x007f_fff0 | ((a >> 13) << 4) as u64;
        self.exception(if store { 3 } else { 2 }, from);
        if !nested {
            self.cp0[13] |= (delay_slot as u64) << 31;
            // An entry that is there but not valid is not a refill.
            if !matches {
                self.cpu.pc = REFILL;
            }
        }
    }

    fn memory(&self, p: u32, size: usize) -> Option<&[u8]> {
        let (memory, at): (&[u8], usize) = if (p as usize) < RAM {
            (&self.ram, p as usize)
        } else if (0x0400_0000..0x0400_2000).contains(&p) {
            (&self.spmem[..], (p - 0x0400_0000) as usize)
        } else if (0x1000_0000..0x1fc0_0000).contains(&p) {
            (self.rom, (p - 0x1000_0000) as usize)
        } else if (0x1fc0_07c0..0x1fc0_0800).contains(&p) {
            (&self.pif, (p - 0x1fc0_07c0) as usize)
        } else {
            return None;
        };
        memory.get(at..at + size)
    }

    /// Read `size` bytes, most significant first.
    fn read(&mut self, a: u32, size: u32) -> u64 {
        let Some(p) = self.mapped(a, false) else { return 0 };
        if let Some(bytes) = self.memory(p, size as usize) {
            return bytes.iter().fold(0, |v, &b| v << 8 | b as u64);
        }
        // The status of flash memory. SRAM is only reached by transfers.
        if (0x0800_0000..0x0802_0000).contains(&p) && self.flash.present {
            let word = self.flash.register(p & !3);
            return (word >> (8 * (4 - size.min(4) - (p & 3).min(4 - size.min(4))))) as u64;
        }
        if (0x0400_0000..0x0500_0000).contains(&p) {
            // Registers are words.
            self.sync();
            let word = self.port_read(p & !3);
            return match size {
                1 => (word >> (24 - 8 * (p & 3))) as u8 as u64,
                2 => (word >> (16 - 8 * (p & 2))) as u16 as u64,
                _ => word as u64,
            };
        }
        0
    }

    fn write(&mut self, a: u32, size: u32, v: u64) {
        let Some(p) = self.mapped(a, true) else { return };
        let bytes = &v.to_be_bytes()[8 - size as usize..];
        let (memory, at): (&mut [u8], usize) = if (p as usize) < RAM {
            (&mut self.ram, p as usize)
        } else if (0x0400_0000..0x0400_2000).contains(&p) {
            (&mut self.spmem[..], (p - 0x0400_0000) as usize)
        } else if (0x1fc0_07c0..0x1fc0_0800).contains(&p) {
            (&mut self.pif, (p - 0x1fc0_07c0) as usize)
        } else {
            if p == 0x0801_0000 {
                self.dirty |= self.flash.command(v as u32);
            }
            if (0x0400_0000..0x0500_0000).contains(&p) {
                self.sync();
                self.port_write(p & !3, (v << (8 * (4 - size.min(4) - (p & 3).min(4 - size.min(4))))) as u32);
            }
            return;
        };
        if let Some(to) = memory.get_mut(at..at + size as usize) {
            to.copy_from_slice(bytes);
        }
    }

    pub fn load8(&mut self, a: u32) -> u8 {
        self.read(a, 1) as u8
    }
    pub fn load16(&mut self, a: u32) -> u16 {
        self.read(a & !1, 2) as u16
    }
    pub fn load32(&mut self, a: u32) -> u32 {
        self.read(a & !3, 4) as u32
    }
    pub fn load64(&mut self, a: u32) -> u64 {
        self.read(a & !7, 8)
    }
    pub fn store8(&mut self, a: u32, v: u8) {
        self.write(a, 1, v as u64)
    }
    pub fn store16(&mut self, a: u32, v: u16) {
        self.write(a & !1, 2, v as u64)
    }
    pub fn store32(&mut self, a: u32, v: u32) {
        self.write(a & !3, 4, v as u64)
    }
    pub fn store64(&mut self, a: u32, v: u64) {
        self.write(a & !7, 8, v)
    }

    pub fn mfc0(&mut self, reg: u32) -> u64 {
        self.sync();
        match reg {
            // Counts every second cycle.
            9 => (self.now / 2).wrapping_add(self.cp0[9]) as u32 as u64,
            12 => self.cpu.sr as u64,
            13 => self.cause(),
            // Entries that may be replaced at random.
            1 => 31 - self.now % (32 - self.cp0[6].min(31)),
            _ => self.cp0[reg as usize & 31],
        }
    }

    pub fn mtc0(&mut self, reg: u32, v: u64) {
        self.sync();
        match reg {
            9 => self.cp0[9] = (v as u32).wrapping_sub((self.now / 2) as u32) as u64,
            11 => {
                self.cp0[11] = v as u32 as u64;
                // Acknowledges the timer.
                self.cp0[13] &= !0x8000;
            }
            12 => self.cpu.sr = v as u32,
            13 => self.cp0[13] = self.cp0[13] & !0x300 | v & 0x300,
            8 | 15 => {}
            _ => self.cp0[reg as usize & 31] = v,
        }
        self.expire();
    }

    fn cause(&self) -> u64 {
        self.cp0[13] & !0x400 | if self.io.mi_pending & self.io.mi_mask != 0 { 0x400 } else { 0 }
    }

    pub fn tlb_op(&mut self, funct: u32) {
        let index = (self.cp0[0] & 31) as usize;
        match funct {
            1 => {
                let e = self.tlb[index];
                (self.cp0[5], self.cp0[10], self.cp0[2], self.cp0[3]) = (e.mask, e.hi, e.lo[0], e.lo[1]);
            }
            8 => {
                let hi = self.cp0[10];
                let found = self.tlb.iter().position(|e| {
                    let global = e.lo[0] & e.lo[1] & 1 != 0;
                    (hi ^ e.hi) as u32 & !(e.mask as u32 | 0x1fff) == 0 && (global || (hi ^ e.hi) & 0xff == 0)
                });
                self.cp0[0] = found.map_or(0x8000_0000, |n| n as u64);
            }
            _ => {
                let at = if funct == 6 { (self.mfc0(1) & 31) as usize } else { index };
                let mask = self.cp0[5] & 0x01ff_e000;
                self.tlb[at] = TlbEntry { mask, hi: self.cp0[10] & !mask, lo: [self.cp0[2], self.cp0[3]] };
            }
        }
    }

    pub fn eret(&mut self) -> u32 {
        let (bit, from) = if self.cpu.sr & SR_ERL != 0 { (SR_ERL, 30) } else { (SR_EXL, 14) };
        self.cpu.sr &= !bit;
        self.expire();
        self.cp0[from] as u32
    }

    pub fn cfc1(&mut self, reg: u32) -> u32 {
        match reg {
            0 => 0x0b00,
            31 => self.cpu.fcr31,
            _ => 0,
        }
    }

    pub fn ctc1(&mut self, reg: u32, v: u32) {
        if reg == 31 {
            self.cpu.fcr31 = v & 0x0183_ffff;
        }
    }

    pub fn dmult(&mut self, x: u64, y: u64, signed: bool) {
        let p = if signed {
            (x as i64 as i128 * y as i64 as i128) as u128
        } else {
            x as u128 * y as u128
        };
        (self.cpu.lo, self.cpu.hi) = (p as u64, (p >> 64) as u64);
    }

    /// Enter the exception handler. `from` is where to continue afterwards.
    fn exception(&mut self, code: u64, from: u32) {
        if self.cpu.sr & SR_EXL == 0 {
            self.cp0[14] = from as i32 as u64;
        }
        self.cp0[13] = self.cp0[13] & !0x8000_007c | code << 2;
        self.cpu.sr |= SR_EXL;
        self.cpu.pc = VECTOR;
    }

    pub fn syscall(&mut self) {
        self.exception(8, self.cpu.pc.wrapping_sub(4));
    }
    pub fn breakpoint(&mut self, _code: u32) {
        self.exception(9, self.cpu.pc.wrapping_sub(4));
    }
    pub fn trap(&mut self, _word: u32) {
        self.exception(13, self.cpu.pc.wrapping_sub(4));
    }

    /// Look at the hardware at the next opportunity.
    pub(crate) fn expire(&mut self) {
        self.sync();
        self.cpu.budget = -1;
        self.scheduled = -1;
    }

    pub(crate) fn schedule(&mut self, event: Event, delay: u64) {
        self.sync();
        self.events.retain(|(_, e)| *e != event);
        self.events.push((self.now + delay, event));
        self.expire();
    }

    /// The line of the picture being sent to the screen.
    pub(crate) fn line(&self) -> u64 {
        (self.now - self.frame_start) * LINES / FRAME
    }

    /// Bring the hardware up to the present.
    pub(crate) fn sync(&mut self) {
        let elapsed = (self.scheduled - self.cpu.budget).max(0) as u64;
        self.scheduled = self.cpu.budget;
        if elapsed == 0 {
            return;
        }
        let before = (self.now / 2).wrapping_add(self.cp0[9]) as u32;
        self.now += elapsed;
        // The timer interrupts when the count passes the compare register.
        let compare = self.cp0[11] as u32;
        let after = (self.now / 2).wrapping_add(self.cp0[9]) as u32;
        if compare.wrapping_sub(before).wrapping_sub(1) < after.wrapping_sub(before) {
            self.cp0[13] |= 0x8000;
        }
    }

    /// Carry out what is due by now.
    fn advance(&mut self) {
        // The signal processor runs at two thirds of the CPU's clock.
        if self.io.sp_running() {
            let count = (self.now - self.rsp_at) * 2 / 3;
            if count > 0 {
                self.rsp_at = self.now;
                self.step_rsp(count);
            }
        }
        while let Some(n) = (0..self.events.len()).filter(|&n| self.events[n].0 <= self.now).min_by_key(|&n| self.events[n].0)
        {
            match self.events.remove(n).1 {
                Event::Pi => self.io.mi_pending |= io::PI,
                Event::Si => self.io.mi_pending |= io::SI,
                Event::Dp => self.io.mi_pending |= io::DP,
                Event::Ai => {
                    self.io.mi_pending |= io::AI;
                    if !self.io.ai_queue.is_empty() {
                        self.io.ai_queue.remove(0);
                        self.start_buffer();
                    }
                }
            }
        }
        // The line counter runs in half lines.
        let wanted = (self.io.vi[3] & 0x3ff) as u64 / 2;
        if !self.interrupted_line && self.line() >= wanted.min(LINES - 1) {
            self.interrupted_line = true;
            self.io.mi_pending |= io::VI;
        }
        if !self.shown && self.line() >= BLANK {
            self.shown = true;
            self.present();
        }
        if self.now - self.frame_start >= FRAME {
            self.frame_start += FRAME;
            self.shown = false;
            self.interrupted_line = false;
        }
    }

    /// Show the frame buffer that the video interface points to.
    fn present(&mut self) {
        // A list may not have ended.
        self.rdp.flush(&mut self.ram);
        let vi = self.io.vi;
        let (format, origin, stride) = (vi[0] & 3, vi[1] & 0x00ff_ffff, vi[2] & 0xfff);
        let span = |v: u32| (v & 0x3ff).saturating_sub(v >> 16 & 0x3ff);
        let size = |length: u32, scale: u32, usual: u32| {
            let n = length * (scale & 0xfff) / 1024;
            if n == 0 { usual } else { n }
        };
        let width = size(span(vi[9]), vi[12], 320).min(640);
        let height = size(span(vi[10]) / 2, vi[13], 240).min(576);
        for y in 0..crate::HEIGHT {
            for x in 0..crate::WIDTH {
                let (sx, sy) = (x as u32 * width / crate::WIDTH as u32, y as u32 * height / crate::HEIGHT as u32);
                let n = sy * stride + sx;
                self.picture[y * crate::WIDTH + x] = match format {
                    2 => {
                        let at = origin + 2 * n;
                        let p = (self.ram_get(at) as u32) << 8 | self.ram_get(at + 1) as u32;
                        let part = |shift: u32| {
                            let v = p >> shift & 31;
                            v << 3 | v >> 2
                        };
                        part(11) << 16 | part(6) << 8 | part(1)
                    }
                    3 => self.ram_word(origin + 4 * n) >> 8,
                    _ => 0,
                };
            }
        }
        self.host.play(&self.samples);
        self.samples.clear();
        self.write_saves();
        let frame = Frame { width: crate::WIDTH, height: crate::HEIGHT, pixels: &self.picture };
        self.host.interpreted(self.interpreted + self.rsp_ran[1]);
        match self.host.present(frame) {
            Some(inputs) => self.inputs = inputs,
            None => self.stop = true,
        }
    }

    fn interrupt_pending(&self) -> bool {
        self.cpu.sr & (SR_IE | SR_EXL | SR_ERL) == SR_IE && (self.cause() as u32 & self.cpu.sr & 0xff00) != 0
    }

    fn reschedule(&mut self) {
        let mut next = SLICE;
        for &(at, _) in &self.events {
            next = next.min(at.saturating_sub(self.now).max(16));
        }
        // Until the timer is due.
        let count = (self.now / 2).wrapping_add(self.cp0[9]) as u32;
        next = next.min((self.cp0[11] as u32).wrapping_sub(count).max(8) as u64 * 2);
        if self.io.sp_running() {
            next = next.min(2000);
        }
        if self.interrupt_pending() {
            next = 0;
        }
        self.scheduled = next as i32;
        self.cpu.budget = next as i32;
    }

    /// The cycle budget ran out: let the hardware catch up and deliver
    /// interrupts. `cpu.pc` is where execution is.
    pub fn tick(&mut self) {
        self.sync();
        self.advance();
        if self.stop {
            self.cpu.pc = STOPPED;
            return;
        }
        if self.interrupt_pending() {
            self.exception(0, self.cpu.pc);
        }
        self.reschedule();
    }

    pub fn run(&mut self) {
        self.run_until(None);
        self.write_saves();
        if self.host.config.verbose {
            eprintln!("{} frames, {} instructions interpreted", self.host.frame, self.interpreted);
            let [native, stepped] = self.rsp_ran;
            eprintln!("signal processor: {native} instructions recompiled, {stepped} interpreted");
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

    fn words(&self, a: u32) -> Option<[u32; 4]> {
        let at = (a & 0x1fff_ffff) as usize;
        let b = self.ram.get(at..at + 16)?;
        Some(std::array::from_fn(|n| word_at(b, 4 * n)))
    }

    /// The lifted function starting at or continuing from `pc`, unless other
    /// code has since been loaded there.
    fn lookup(&mut self, pc: u32) -> Option<LiftedFn> {
        if let Some(f) = self.program.lookup(pc as u64) {
            if self.originals.get(&pc).is_none_or(|o| self.words(pc) == Some(*o)) {
                return Some(f);
            }
        }
        self.overlays.iter().zip(1u64..).find_map(|(o, number)| {
            self.is_loaded(o, pc).then(|| self.program.lookup(number << 32 | pc as u64))?
        })
    }

    /// Whether the code at `pc` is that of the overlay: what follows is as in
    /// the cartridge.
    fn is_loaded(&self, o: &Overlay, pc: u32) -> bool {
        let from = pc.wrapping_sub(o.ram);
        if from >= o.len {
            return false;
        }
        // As far as the page reaches: the next one may be elsewhere or absent.
        let n = (o.len - from).min(COMPARED).min(0x1000 - (pc & 0xfff)) as usize;
        let Some(ram) = self.physical(pc) else { return false };
        let ram = ram as usize;
        let rom = (o.rom + from) as usize;
        self.ram.get(ram..ram + n).is_some_and(|code| self.rom.get(rom..rom + n) == Some(code))
    }

    /// Execute from the guest PC until it equals `until` or the host stops.
    fn run_until(&mut self, until: Option<u32>) {
        // Entry address of the current stretch of interpreted code.
        let mut missed = None;
        while !self.stop {
            let pc = self.cpu.pc;
            if until == Some(pc) {
                return;
            }
            match pc {
                EXIT => self.stop = true,
                STOPPED => return,
                _ => {
                    if let Some(f) = self.lookup(pc) {
                        // SAFETY: `f` was emitted for this ABI and gets a
                        // pointer valid for the whole machine.
                        unsafe { f(self as *mut Machine as *mut c_void) };
                        missed = None;
                    } else {
                        self.interpret_one();
                        *self.missed.entry(*missed.get_or_insert(pc)).or_default() += 1;
                    }
                }
            }
        }
    }

    fn fetch(&self, a: u32) -> Option<u32> {
        if a % 4 != 0 {
            return None;
        }
        let bytes = self.memory(self.physical(a)?, 4)?;
        Some(word_at(bytes, 0))
    }

    fn interpret_one(&mut self) {
        let pc = self.cpu.pc;
        let Some(word) = self.fetch(pc) else {
            if pc % 4 == 0 && self.physical(pc).is_none() {
                return self.tlb_miss(pc, false, pc, false);
            }
            return self.crash(&format!("execution left memory at {pc:#010x}"));
        };
        let next_pc = pc.wrapping_add(4);
        // A jump or branch is not begun while its delay slot is absent.
        if self.physical(next_pc).is_none() && is_branch(word) {
            return self.tlb_miss(next_pc, false, pc, true);
        }
        let words = (word, self.fetch(next_pc).unwrap_or(0));
        let slot = (pc as usize >> 2) % CACHE;
        // Compare the instruction words, so loaded code may change freely.
        let insn = match &self.cache[slot] {
            Some(c) if c.pc == pc && c.words == words => c.insn.clone(),
            _ => {
                let at = CodeAddr::new(pc as u64, 0);
                let insn = Rc::new(VR4300.lift(&Live(self), at).expect("just fetched"));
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
        if self.stop {
            return;
        }
        match next {
            Next::Goto { addr, .. } => self.cpu.pc = addr as u32,
            Next::Syscall { name, arg, next } => {
                self.cpu.pc = next.addr as u32;
                match name {
                    lift::SYSCALL => self.syscall(),
                    lift::BREAK => self.breakpoint(arg as u32),
                    lift::TRAP => self.trap(arg as u32),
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

    fn crash(&mut self, what: &str) {
        eprintln!("guest stopped: {what}");
        eprintln!("  registers {:08x?}", self.cpu.r);
        self.stop = true;
        self.cpu.pc = STOPPED;
    }
}
