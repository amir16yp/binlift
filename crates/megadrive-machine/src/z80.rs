//! The Z80, which drives the sound chips. It runs a program that the game
//! copies into its RAM, so it is always interpreted.

use crate::bus::Sound;
use lift_core::eval::{Evaluator, Host, Next};
use lift_core::{Architecture, CodeAddr, CodeSource, Lifted, RegId, Ty};
use lift_z80::{State, HALT, PORTS, REFRESH, Z80};
use std::rc::Rc;

/// Master clocks per clock of the Z80.
const DIVIDER: u64 = 15;
const CACHE: usize = 1 << 11;

struct Cached {
    at: u16,
    bytes: [u8; 5],
    insn: Rc<Lifted>,
}

pub struct SoundCpu {
    cpu: State,
    halted: bool,
    /// How far it has run, in master clocks.
    time: u64,
    eval: Evaluator,
    cache: Vec<Option<Cached>>,
}

/// The CPU with its bus, at the time of the running instruction.
struct View<'a> {
    cpu: &'a mut State,
    sound: &'a mut Sound,
    rom: &'a [u8],
    now: u64,
}

impl Host for View<'_> {
    fn reg(&mut self, r: RegId) -> u64 {
        self.cpu.reg(r)
    }
    fn set_reg(&mut self, r: RegId, v: u64) {
        self.cpu.set_reg(r, v)
    }
    fn load(&mut self, a: u64, _: Ty) -> u64 {
        let a = a as u32;
        if a == REFRESH {
            return self.now / DIVIDER / 4 & 0x7f;
        }
        if a >= PORTS {
            return 0xff;
        }
        self.sound.read(a as u16, self.rom, self.now) as u64
    }
    fn store(&mut self, a: u64, _: Ty, v: u64) {
        let a = a as u32;
        if a < PORTS {
            self.sound.write(a as u16, v as u8, self.now);
        }
    }
    fn intrinsic(&mut self, name: &'static str, _: &[u64]) -> u64 {
        unreachable!("unknown intrinsic {name}")
    }
    fn spend(&mut self, cycles: u64) {
        self.cpu.budget -= cycles as i32;
    }
}

struct Ram<'a>(&'a Sound);

impl CodeSource for Ram<'_> {
    fn fetch8(&self, a: u64) -> Option<u8> {
        // Code runs from the RAM.
        Some(self.0.ram[a as usize & 0x1fff])
    }
    fn fetch16(&self, _: u64) -> Option<u16> {
        None
    }
    fn fetch32(&self, _: u64) -> Option<u32> {
        None
    }
}

impl SoundCpu {
    pub fn new() -> SoundCpu {
        SoundCpu {
            cpu: State::default(),
            halted: false,
            time: 0,
            eval: Evaluator::default(),
            cache: std::iter::repeat_with(|| None).take(CACHE).collect(),
        }
    }

    pub fn reset(&mut self) {
        self.cpu = State::default();
        self.halted = false;
    }

    /// Run until `now`, unless the Z80 is held in reset or its bus is taken.
    /// `interrupt` says whether the video chip requests one.
    pub fn run(&mut self, now: u64, sound: &mut Sound, rom: &[u8], stopped: bool) {
        if stopped {
            self.time = self.time.max(now);
            return;
        }
        while self.time < now {
            self.cpu.budget = 0;
            if sound.interrupt && self.cpu.iff1 != 0 {
                self.interrupt(sound);
            } else if self.halted {
                self.cpu.budget -= 4;
            } else {
                self.step(sound, rom);
            }
            self.time += (-self.cpu.budget).max(4) as u64 * DIVIDER;
        }
    }

    fn interrupt(&mut self, sound: &mut Sound) {
        self.halted = false;
        (self.cpu.iff1, self.cpu.iff2) = (0, 0);
        let pc = self.cpu.pc as u16;
        for byte in [(pc >> 8) as u8, pc as u8] {
            self.cpu.sp = self.cpu.sp.wrapping_sub(1);
            sound.write(self.cpu.sp, byte, self.time);
        }
        // All that sound drivers use is mode 1.
        self.cpu.pc = 0x38;
        self.cpu.budget -= 13;
    }

    fn step(&mut self, sound: &mut Sound, rom: &[u8]) {
        let at = self.cpu.pc as u16;
        let bytes = std::array::from_fn(|n| sound.ram[at.wrapping_add(n as u16) as usize & 0x1fff]);
        let slot = at as usize % CACHE;
        let insn = match &self.cache[slot] {
            Some(c) if c.at == at && c.bytes == bytes => c.insn.clone(),
            _ => {
                let Some(i) = Z80.lift(&Ram(sound), CodeAddr::new(at as u64, 0)) else { return };
                let insn = Rc::new(i);
                self.cache[slot] = Some(Cached { at, bytes, insn: insn.clone() });
                insn
            }
        };
        let mut view = View { cpu: &mut self.cpu, sound, rom, now: self.time };
        match self.eval.step(&insn, &mut view) {
            Next::Goto { addr, .. } => self.cpu.pc = addr as u32 & 0xffff,
            Next::Syscall { name, next, .. } => {
                self.cpu.pc = next.addr as u32 & 0xffff;
                self.halted = name == HALT;
            }
        }
    }
}
