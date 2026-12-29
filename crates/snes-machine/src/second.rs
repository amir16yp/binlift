//! Running the SA-1 alongside the console's CPU.
//!
//! Lifted code is handed the machine and finds the CPU state at its start, so
//! the two states change places while the SA-1 runs. It runs in slices: up to
//! now whenever the console looks at what they share, and at least once a line.
//! Its cycles take 2 master clocks, or more where it waits for memory. At the end of a slice the guest PC is set to [`YIELD`], which makes lifted
//! code return.

use crate::{Machine, YIELD};
use lift_65816::state::{State, MODE_E, MODE_RESET};

impl Machine {
    /// Before the console's CPU reaches what the two share, the other one
    /// catches up.
    pub(crate) fn sa1_meet(&mut self, a: u32) {
        if self.bus.sa1.is_none() {
            return;
        }
        let (bank, low) = (a >> 16 & 0xff, a & 0xffff);
        let shared = if bank & 0x40 == 0 {
            matches!(low, 0x2200..=0x23ff | 0x3000..=0x37ff | 0x6000..=0x7fff)
        } else {
            (0x40..0x50).contains(&bank)
        };
        if shared {
            self.sa1_run(self.now());
            if self.bus.irq_line() {
                self.reschedule();
            }
        }
    }

    /// The console's CPU keeps what is at `a` busy for some clocks.
    pub(crate) fn sa1_hold(&mut self, a: u32, clocks: u32) {
        if let Some(sa1) = &mut self.bus.sa1 {
            sa1.hold(a & 0xff_ffff, clocks);
        }
    }

    /// The SA-1 is about to interpret `size` bytes. They count as if they were
    /// in ROM, but may be in its memories.
    pub(crate) fn sa1_fetch(&mut self, pc: u32, size: u32) {
        let slow = self.cpu.slow;
        if let Some(sa1) = self.bus.sa1.as_mut().filter(|_| self.bus.sa1_side) {
            self.cpu.budget += (0..size).map(|n| slow as i32 - sa1.time(pc + n) as i32).sum::<i32>();
        }
    }

    /// Let the SA-1 run up to `now`.
    pub(crate) fn sa1_run(&mut self, now: u64) {
        if self.bus.sa1_side || self.stop {
            return;
        }
        loop {
            let Some(sa1) = &mut self.bus.sa1 else { return };
            if std::mem::take(&mut sa1.starting) {
                let pc = sa1.reset_vector() as u32;
                sa1.cpu = State { s: 0x1ff, i: 1, mode: MODE_RESET, pc, slow: 2, fast: 2, idle: 2, ..State::default() };
                (sa1.debt, sa1.rest, sa1.expected) = (0, 0, u64::MAX);
            }
            if sa1.held() {
                sa1.time = now;
                return;
            }
            // A slice ends where the timer is due.
            let timer = sa1.timer_due(sa1.time);
            let until = now.min(timer);
            if until <= sa1.time {
                return;
            }
            self.sa1_slice(until);
            if let Some(sa1) = self.bus.sa1.as_mut().filter(|_| until == timer) {
                sa1.fire_timer();
            }
        }
    }

    fn sa1_slice(&mut self, until: u64) {
        let Some(sa1) = &mut self.bus.sa1 else { return };
        let clocks = until - sa1.time;
        let budget = clocks as i64 - sa1.debt;
        sa1.time = until;
        sa1.debt = (-budget).max(0);
        if budget <= 0 {
            return;
        }
        let rom = sa1.contend(clocks, crate::sa1::Sa1::shared(self.cpu.pc) == Some(crate::sa1::Shared::Rom));
        (sa1.cpu.slow, sa1.cpu.fast) = (rom, rom);
        std::mem::swap(&mut self.cpu, &mut sa1.cpu);
        if let Some(w) = &mut self.watch {
            std::mem::swap(&mut w.expected, &mut sa1.expected);
        }
        let deadline = self.deadline;
        self.bus.sa1_side = true;
        self.cpu.budget = budget.min(i32::MAX as i64) as i32 - 1;
        self.sa1_execute();
        self.bus.sa1_side = false;
        self.deadline = deadline;
        let Some(sa1) = &mut self.bus.sa1 else { return };
        if !sa1.waiting && !sa1.stopped {
            sa1.debt = (-(self.cpu.budget as i64 + sa1.rest as i64 + 1)).max(0);
        }
        sa1.rest = 0;
        std::mem::swap(&mut self.cpu, &mut sa1.cpu);
        if let Some(w) = &mut self.watch {
            std::mem::swap(&mut w.expected, &mut sa1.expected);
        }
    }

    fn sa1_execute(&mut self) {
        let Some(sa1) = &mut self.bus.sa1 else { return };
        if sa1.waiting {
            if !(sa1.irq_line() || sa1.pending(true).is_some()) {
                return;
            }
            sa1.waiting = false;
        }
        self.sa1_interrupts();
        self.resume = self.cpu.pc;
        self.run_until(None);
        if self.cpu.pc == YIELD {
            self.cpu.pc = self.resume;
        }
    }

    /// Hand back to the console's CPU.
    fn sa1_yield(&mut self) {
        if self.cpu.pc != YIELD {
            self.resume = self.cpu.pc;
            self.cpu.pc = YIELD;
        }
    }

    pub(crate) fn sa1_tick(&mut self) {
        if self.stop {
            return self.sa1_yield();
        }
        if let Some(sa1) = &mut self.bus.sa1 {
            self.cpu.budget += std::mem::take(&mut sa1.rest);
        }
        self.sa1_interrupts();
        if self.cpu.budget < 0 {
            self.sa1_yield();
        }
    }

    fn sa1_interrupts(&mut self) {
        let Some(sa1) = &mut self.bus.sa1 else { return };
        if let Some((vector, unmaskable)) = sa1.pending(self.cpu.i != 0) {
            if unmaskable {
                sa1.take_nmi();
            }
            let e = self.cpu.mode & MODE_E != 0;
            let pc = self.cpu.pc;
            // Two cycles; what is pushed takes its own time.
            self.cpu.budget -= 4;
            if !e {
                self.push((pc >> 16) as u8);
            }
            self.push((pc >> 8) as u8);
            self.push(pc as u8);
            self.push(if e { self.cpu.p() & !0x10 } else { self.cpu.p() });
            self.cpu.i = 1;
            self.cpu.d = 0;
            self.cpu.pc = vector as u32;
        }
        self.sa1_look();
    }

    /// While an interrupt is asked for but masked, or has just been asked for,
    /// look again before every block.
    fn sa1_look(&mut self) {
        let Some(sa1) = &mut self.bus.sa1 else { return };
        if (sa1.irq_line() || sa1.pending(true).is_some()) && self.cpu.budget > 0 {
            sa1.rest += std::mem::take(&mut self.cpu.budget);
        }
    }

    pub(crate) fn sa1_load(&mut self, a: u32) -> u8 {
        self.sa1_spend(a);
        self.bus.sa1_read(a)
    }

    fn sa1_spend(&mut self, a: u32) {
        if let Some(sa1) = &mut self.bus.sa1 {
            self.cpu.budget -= sa1.time(a) as i32;
        }
    }

    pub(crate) fn sa1_store(&mut self, a: u32, v: u8) {
        self.sa1_spend(a);
        self.cpu.budget -= self.bus.sa1_write(a, v) as i32;
        if a & 0x40_0000 == 0 && matches!(a & 0xffff, 0x2200..=0x23ff) {
            self.sa1_look();
        }
    }

    pub(crate) fn sa1_wait(&mut self) {
        let Some(sa1) = &mut self.bus.sa1 else { return };
        if sa1.irq_line() || sa1.pending(true).is_some() {
            return self.sa1_interrupts();
        }
        (sa1.waiting, sa1.debt) = (true, 0);
        self.sa1_yield();
    }

    pub(crate) fn sa1_halt(&mut self) {
        if let Some(sa1) = &mut self.bus.sa1 {
            (sa1.stopped, sa1.debt) = (true, 0);
        }
        self.sa1_yield();
    }
}
