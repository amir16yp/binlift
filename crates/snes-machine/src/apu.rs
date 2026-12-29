//! The sound unit: its CPU with 64K of memory of its own, three timers, the
//! sample player, and four ports to the main CPU.
//!
//! No image of its boot ROM is needed: the program that receives the game's
//! code is replaced by one of ours in Rust, which follows the same protocol.
//! So where that ROM shows, only its reset vector is what the hardware has.

use crate::dsp::Dsp;
use crate::spc700::{Memory, Spc};
use lift_runtime::sound::{Sample, RATE};

/// Cycles of the sound CPU per second.
const CLOCK: u64 = 1_024_000;
const BOOT: u16 = 0xffc0;
/// How long the boot program takes to react to a port.
const REACTION: u64 = 24;
/// The test register as it is after a reset: timers run, memory can be written.
const TEST: u8 = 0x0a;
/// Cycles that the test register can add to each access.
const WAITS: [u64; 4] = [0, 1, 4, 9];

#[derive(Clone, Copy)]
enum Boot {
    /// Waiting for the first block.
    Ready,
    /// Receiving the byte with this number.
    Receiving { to: u16, index: u8 },
}

struct Unit {
    ram: Box<[u8; 0x10000]>,
    dsp: Dsp,
    dsp_address: u8,
    /// What the main CPU wrote, and what it reads.
    from_cpu: [u8; 4],
    to_cpu: [u8; 4],
    control: u8,
    /// The test register, which games leave alone, and whether it can be
    /// written: not while the direct page is the second.
    test: u8,
    guarded: bool,
    /// Accesses to memory in this instruction.
    accesses: u64,
    targets: [u8; 3],
    stages: [u8; 3],
    counters: [u8; 3],
}

impl Unit {
    /// Whether the boot ROM hides the memory at `a`. Writes go to the memory.
    fn shows_boot(&self, a: u16) -> bool {
        a >= BOOT && self.control & 0x80 != 0
    }

    /// Cycles the test register adds to an instruction of `cycles`.
    fn waits(&mut self, cycles: u64) -> u64 {
        let memory = std::mem::take(&mut self.accesses).min(cycles);
        memory * WAITS[(self.test >> 4 & 3) as usize] + (cycles - memory) * WAITS[(self.test >> 6) as usize]
    }

    fn timers(&mut self, before: u64, after: u64) {
        for (n, period) in [128, 128, 16].into_iter().enumerate() {
            for _ in before / period..after / period {
                if self.control >> n & 1 != 0 && self.test & 9 == 8 {
                    self.stages[n] = self.stages[n].wrapping_add(1);
                    if self.stages[n] == self.targets[n] {
                        self.stages[n] = 0;
                        self.counters[n] = (self.counters[n] + 1) & 15;
                    }
                }
            }
        }
    }
}

impl Memory for Unit {
    fn read(&mut self, a: u16) -> u8 {
        if !(0xf0..=0xff).contains(&a) && !self.shows_boot(a) {
            self.accesses += 1;
        }
        match a {
            0xf2 => self.dsp_address,
            0xf3 => self.dsp.regs[(self.dsp_address & 127) as usize],
            0xf4..=0xf7 => self.from_cpu[(a - 0xf4) as usize],
            0xfd..=0xff => std::mem::take(&mut self.counters[(a - 0xfd) as usize]),
            0xf0 | 0xf1 | 0xfa..=0xfc => 0,
            _ if self.shows_boot(a) => match a {
                0xfffe | 0xffff => BOOT.to_le_bytes()[(a & 1) as usize],
                _ => 0,
            },
            _ => self.ram[a as usize],
        }
    }
    fn write(&mut self, a: u16, v: u8) {
        if !(0xf0..=0xff).contains(&a) {
            self.accesses += 1;
        }
        match a {
            0xf0 if !self.guarded => self.test = v,
            0xf0 => {}
            0xf1 => {
                for n in 0..3 {
                    if v >> n & 1 != 0 && self.control >> n & 1 == 0 {
                        (self.stages[n], self.counters[n]) = (0, 0);
                    }
                }
                if v & 0x10 != 0 {
                    self.from_cpu[..2].fill(0);
                }
                if v & 0x20 != 0 {
                    self.from_cpu[2..].fill(0);
                }
                self.control = v;
            }
            0xf2 => self.dsp_address = v,
            0xf3 => self.dsp.write(self.dsp_address, v),
            0xf4..=0xf7 => self.to_cpu[(a - 0xf4) as usize] = v,
            0xfa..=0xfc => self.targets[(a - 0xfa) as usize] = v,
            _ if self.test & 2 != 0 => self.ram[a as usize] = v,
            _ => {}
        }
    }
}

pub struct Apu {
    cpu: Spc,
    unit: Unit,
    /// Set while the boot program runs.
    boot: Option<Boot>,
    /// When the boot program acts on what it has seen.
    react: Option<u64>,
    cycles: u64,
    /// Master clocks per second of the console.
    master: u64,
    next_sample: u64,
    /// Samples at 32 kHz that are not yet converted, and where in them the
    /// next output sample is.
    raw: Vec<Sample>,
    position: u32,
}

impl Apu {
    pub fn new(master: u64) -> Apu {
        let mut unit = Unit {
            ram: Box::new([0; 0x10000]),
            dsp: Dsp::default(),
            dsp_address: 0,
            from_cpu: [0; 4],
            to_cpu: [0; 4],
            control: 0x80,
            test: TEST,
            guarded: false,
            accesses: 0,
            targets: [0; 3],
            stages: [0; 3],
            counters: [0; 3],
        };
        unit.to_cpu = [0xaa, 0xbb, 0, 0];
        Apu {
            cpu: {
                let mut cpu = Spc::default();
                (cpu.sp, cpu.pc) = (0xef, BOOT);
                cpu
            },
            unit,
            boot: Some(Boot::Ready),
            react: None,
            cycles: 0,
            master,
            next_sample: 32,
            raw: vec![[0; 2]],
            position: 0,
        }
    }

    fn boot_step(&mut self) {
        let Some(state) = self.boot else { return };
        let ports = self.unit.from_cpu;
        let seen = match state {
            Boot::Ready => ports[0] == 0xcc,
            // The next byte, or a number beyond it: the end of the block.
            Boot::Receiving { index, .. } => (ports[0].wrapping_sub(index) as i8) >= 0,
        };
        if !seen {
            self.react = None;
            return;
        }
        if self.cycles < *self.react.get_or_insert(self.cycles + REACTION) {
            return;
        }
        self.react = None;
        let address = u16::from_le_bytes([ports[2], ports[3]]);
        self.unit.to_cpu[0] = ports[0];
        self.boot = match state {
            Boot::Receiving { to, index } if ports[0] == index => {
                self.unit.ram[to as usize] = ports[1];
                Some(Boot::Receiving { to: to.wrapping_add(1), index: index.wrapping_add(1) })
            }
            _ if ports[1] != 0 => Some(Boot::Receiving { to: address, index: 0 }),
            _ => {
                self.cpu.pc = address;
                None
            }
        };
    }

    /// Run up to the master clock `now`.
    pub fn run(&mut self, now: u64) {
        let until = (now as u128 * CLOCK as u128 / self.master as u128) as u64;
        while self.cycles < until {
            // A program may start over by jumping back to the boot ROM.
            if self.boot.is_none() && self.unit.shows_boot(self.cpu.pc) {
                self.boot = Some(Boot::Ready);
                self.cpu.sp = 0xef;
                self.unit.ram[..0xf0].fill(0);
                self.unit.to_cpu[..2].copy_from_slice(&[0xaa, 0xbb]);
            }
            let spent = if self.boot.is_some() {
                self.boot_step();
                4
            } else if self.unit.test & 4 != 0 {
                // The test register can stop the CPU for good.
                4
            } else {
                self.unit.guarded = self.cpu.p;
                let cycles = self.cpu.step(&mut self.unit) as u64;
                cycles + self.unit.waits(cycles)
            };
            self.unit.timers(self.cycles, self.cycles + spent);
            self.cycles += spent;
            while self.cycles >= self.next_sample {
                self.next_sample += 32;
                let s = self.unit.dsp.sample(&mut self.unit.ram[..]);
                self.raw.push(s);
            }
        }
    }

    pub fn read_port(&mut self, n: usize, now: u64) -> u8 {
        self.run(now);
        self.unit.to_cpu[n]
    }
    pub fn write_port(&mut self, n: usize, v: u8, now: u64) {
        self.run(now);
        self.unit.from_cpu[n] = v;
    }

    /// Append the sound so far, at the host's rate.
    pub fn take_sound(&mut self, out: &mut Vec<Sample>) {
        // Whole numbers, so that the result does not depend on how often this
        // is called: `position` counts in samples divided by `RATE`.
        let (rate, mut at) = (RATE, 0);
        while at + 1 < self.raw.len() {
            let (a, b) = (self.raw[at], self.raw[at + 1]);
            let part = self.position as i64;
            out.push(std::array::from_fn(|n| (a[n] as i64 + (b[n] as i64 - a[n] as i64) * part / rate as i64) as i16));
            self.position += 32_000;
            at += (self.position / rate) as usize;
            self.position %= rate;
        }
        self.raw.drain(..at.min(self.raw.len() - 1));
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    /// Send a program the way games do, and run it.
    #[test]
    fn boot_protocol_and_program() {
        let mut apu = Apu::new(1_024_000);
        let mut now = 0;
        let mut wait = |apu: &mut Apu, port: usize, v: u8| {
            for _ in 0..10_000 {
                now += 8;
                if apu.read_port(port, now) == v {
                    return now;
                }
            }
            panic!("port {port} never shows {v:#x}");
        };
        let now = wait(&mut apu, 0, 0xaa);
        assert_eq!(apu.read_port(1, now), 0xbb);
        // mov a,$f4; mov $f5,a; bra back
        let program = [0xe4, 0xf4, 0xc4, 0xf5, 0x2f, 0xfa];
        for (n, v) in [(2, 0x00), (3, 0x02), (1, 1), (0, 0xcc)] {
            apu.write_port(n, v, now);
        }
        let mut now = wait(&mut apu, 0, 0xcc);
        for (i, b) in program.into_iter().enumerate() {
            apu.write_port(0, i as u8, now);
            apu.write_port(1, b, now);
            now = wait(&mut apu, 0, i as u8);
        }
        for (n, v) in [(2, 0x00), (3, 0x02), (1, 0), (0, program.len() as u8 + 2)] {
            apu.write_port(n, v, now);
        }
        let now = wait(&mut apu, 0, program.len() as u8 + 2);
        apu.run(now + 200);
        apu.write_port(0, 0x5a, now + 200);
        apu.run(now + 400);
        assert_eq!(apu.read_port(1, now + 400), 0x5a);
    }

    #[test]
    fn the_boot_rom_hides_memory() {
        let mut unit = Apu::new(1_024_000).unit;
        unit.write(0xfffe, 0x12);
        assert_eq!(unit.read(0xfffe), 0xc0);
        unit.write(0xf1, 0);
        assert_eq!(unit.read(0xfffe), 0x12);
        // Without its bit in the test register, memory cannot be written.
        unit.write(0xf0, 0x08);
        unit.write(0xfffe, 0x34);
        assert_eq!(unit.read(0xfffe), 0x12);
    }
}
