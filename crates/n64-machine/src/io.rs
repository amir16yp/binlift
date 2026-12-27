//! The hardware registers and what is behind them.

use crate::machine::{Event, Machine};
use crate::rdp;
use crate::rsp::Action;
use crate::saves::data_crc;
use lift_runtime::{Button, Input};

/// Interrupts, as bits of the MIPS interface.
pub const SP: u32 = 1;
pub const SI: u32 = 2;
pub const AI: u32 = 4;
pub const VI: u32 = 8;
pub const PI: u32 = 16;
pub const DP: u32 = 32;

/// Clock of the video circuit of an NTSC console, which the sound rate is
/// derived from.
const VIDEO_CLOCK: u64 = 48_681_812;
/// SRAM of a cartridge that saves to it.
pub const SRAM: usize = 0x8000;

#[derive(Default)]
pub struct Io {
    pub mi_pending: u32,
    pub mi_mask: u32,
    pub vi: [u32; 16],
    ai_address: u32,
    ai_control: u32,
    pub ai_rate: u32,
    /// The playing buffer and the one after it, as address and length.
    pub ai_queue: Vec<(u32, u32)>,
    pi: [u32; 4],
    si_address: u32,
    sp_address: u32,
    sp_dram: u32,
    sp_status: u32,
    sp_semaphore: u32,
    dp_start: u32,
    dp_end: u32,
    /// Up to where commands have been carried out.
    dp_current: u32,
    /// Whether commands come from the signal processor's data memory.
    dp_xbus: bool,
}
impl Io {
    /// The signal processor is halted after the boot code.
    pub(crate) fn sp_boot(&mut self) {
        self.sp_status = 1;
    }

    pub(crate) fn sp_running(&self) -> bool {
        self.sp_status & 1 == 0
    }
}

impl Machine {
    pub(crate) fn port_read(&mut self, p: u32) -> u32 {
        let io = &mut self.io;
        match p {
            0x0404_0000 => io.sp_address,
            0x0404_0004 => io.sp_dram,
            // Halted unless something was started.
            0x0404_0010 => io.sp_status,
            0x0404_001c => std::mem::replace(&mut io.sp_semaphore, 1),
            0x0408_0000 => self.rsp.pc(),
            0x0410_0000 => io.dp_start,
            0x0410_0004 => io.dp_end,
            0x0410_0008 => io.dp_current,
            // Ready for commands.
            0x0410_000c => 0x80 | io.dp_xbus as u32,
            0x0430_0004 => 0x0202_0102,
            0x0430_0008 => io.mi_pending,
            0x0430_000c => io.mi_mask,
            0x0440_0010 => self.line() as u32 * 2,
            0x0440_0000..=0x0440_003c => io.vi[(p as usize & 0x3c) / 4],
            0x0450_0004 => io.ai_queue.first().map_or(0, |b| b.1),
            0x0450_000c => {
                let full = (io.ai_queue.len() == 2) as u32;
                full | full << 31 | (!io.ai_queue.is_empty() as u32) << 30
            }
            // The boot code leaves the memory set up.
            0x0470_000c => 0x14,
            0x0480_0018 => (io.mi_pending & SI != 0) as u32 * 0x1000,
            _ => 0,
        }
    }

    pub(crate) fn port_write(&mut self, p: u32, v: u32) {
        match p {
            0x0404_0000 => self.io.sp_address = v & 0x1fff,
            0x0404_0004 => self.io.sp_dram = v & 0x00ff_ffff,
            0x0404_0008 => self.sp_dma(v, false),
            0x0404_000c => self.sp_dma(v, true),
            0x0404_0010 => self.sp_control(v),
            0x0404_001c => self.io.sp_semaphore = 0,
            0x0408_0000 => self.rsp.jump(v),
            0x0410_0000 => {
                let at = v & 0x00ff_fff8;
                (self.io.dp_start, self.io.dp_current, self.io.dp_end) = (at, at, at);
            }
            0x0410_0004 => self.run_rdp(v & 0x00ff_fff8),
            0x0410_000c => {
                if v & 1 != 0 {
                    self.io.dp_xbus = false;
                }
                if v & 2 != 0 {
                    self.io.dp_xbus = true;
                }
            }
            0x0430_0000 => {
                if v & 0x800 != 0 {
                    self.lower(DP);
                }
            }
            0x0430_000c => {
                // A pair of clear and set bits for each interrupt.
                for n in 0..6 {
                    if v >> (2 * n) & 1 != 0 {
                        self.io.mi_mask &= !(1 << n);
                    }
                    if v >> (2 * n + 1) & 1 != 0 {
                        self.io.mi_mask |= 1 << n;
                    }
                }
                self.expire();
            }
            // Writing the current line acknowledges the interrupt.
            0x0440_0010 => self.lower(VI),
            0x0440_0000..=0x0440_003c => self.io.vi[(p as usize & 0x3c) / 4] = v,
            0x0450_0000 => self.io.ai_address = v & 0x00ff_fff8,
            0x0450_0004 => self.play_buffer(v & 0x3_fff8),
            0x0450_0008 => self.io.ai_control = v & 1,
            0x0450_000c => self.lower(AI),
            0x0450_0010 => self.io.ai_rate = v & 0x3fff,
            0x0460_0000 => self.io.pi[0] = v & 0x00ff_fffe,
            0x0460_0004 => self.io.pi[1] = v & !1,
            0x0460_0008 => self.cartridge_dma(v, true),
            0x0460_000c => self.cartridge_dma(v, false),
            0x0460_0010 => {
                if v & 2 != 0 {
                    self.lower(PI);
                }
            }
            0x0480_0000 => self.io.si_address = v & 0x00ff_fff8,
            0x0480_0004 => {
                self.sync();
                self.joybus();
                let at = self.io.si_address;
                for (n, b) in self.pif.into_iter().enumerate() {
                    self.ram_set(at + n as u32, b);
                }
                self.schedule(Event::Si, 4000);
            }
            0x0480_0010 => {
                let at = self.io.si_address;
                self.pif = std::array::from_fn(|n| self.ram_get(at + n as u32));
                self.schedule(Event::Si, 4000);
            }
            0x0480_0018 => self.lower(SI),
            _ => {}
        }
    }

    pub(crate) fn raise(&mut self, what: u32) {
        self.io.mi_pending |= what;
        self.expire();
    }

    fn lower(&mut self, what: u32) {
        self.io.mi_pending &= !what;
        self.expire();
    }

    fn sp_dma(&mut self, v: u32, to_ram: bool) {
        // Blocks of `length` bytes, `skip` apart in RAM.
        let length = (v & 0xff8) + 8;
        let (count, skip) = ((v >> 12 & 0xff) + 1, v >> 20 & 0xff8);
        let memory = self.io.sp_address & 0x1000;
        let (mut at, mut ram) = (self.io.sp_address & 0xff8, self.io.sp_dram & !7);
        for _ in 0..count {
            for _ in 0..length {
                let sp = (memory | at & 0xfff) as usize;
                if to_ram {
                    let b = self.spmem[sp];
                    self.ram_set(ram, b);
                } else {
                    self.spmem[sp] = self.ram_get(ram);
                }
                (at, ram) = (at + 1, ram + 1);
            }
            ram += skip;
        }
    }

    fn sp_control(&mut self, v: u32) {
        let io = &mut self.io;
        let pair = |status: &mut u32, clear: u32, bit: u32| {
            if v >> clear & 1 != 0 {
                *status &= !bit;
            }
            if v >> (clear + 1) & 1 != 0 {
                *status |= bit;
            }
        };
        let was_running = io.sp_running();
        pair(&mut io.sp_status, 0, 1);
        if v & 4 != 0 {
            io.sp_status &= !2;
        }
        pair(&mut io.sp_status, 5, 0x20);
        pair(&mut io.sp_status, 7, 0x40);
        for n in 0..8 {
            pair(&mut io.sp_status, 9 + 2 * n, 0x80 << n);
        }
        if v & 8 != 0 {
            self.lower(SP);
        }
        if v & 0x10 != 0 {
            self.raise(SP);
        }
        if !was_running && self.io.sp_running() {
            self.start_rsp();
        }
    }

    /// Let the signal processor execute up to `count` instructions.
    pub(crate) fn step_rsp(&mut self, count: u64) {
        // Its coprocessor 0 registers are those of the two processors.
        let port = |reg: u32| if reg < 8 { 0x0404_0000 + 4 * reg } else { 0x0410_0000 + 4 * (reg & 7) };
        let mut left = count.saturating_sub(self.rsp_ahead);
        self.rsp_ahead = self.rsp_ahead.saturating_sub(count);
        while left > 0 {
            if !self.io.sp_running() {
                break;
            }
            if let Some(ran) = self.native.run(&mut self.rsp, &mut self.spmem) {
                // A run is not cut short: what it took beyond its time is owed.
                self.rsp_ahead = ran.saturating_sub(left);
                self.rsp_ran[0] += ran;
                left = left.saturating_sub(ran);
                continue;
            }
            left -= 1;
            self.rsp_ran[1] += 1;
            match self.rsp.step(&mut self.spmem) {
                None => {}
                Some(Action::Read { rt, reg }) => {
                    let v = self.port_read(port(reg));
                    self.rsp.set(rt, v);
                }
                Some(Action::Write { reg, value }) => self.port_write(port(reg), value),
                Some(Action::Break) => {
                    // Halted and broke.
                    self.io.sp_status |= 3;
                    if self.io.sp_status & 0x40 != 0 {
                        self.raise(SP);
                    }
                }
            }
        }
    }

    /// Run the commands of the graphics processor up to `end`. One that is cut
    /// off waits for the rest of it.
    fn run_rdp(&mut self, end: u32) {
        self.io.dp_end = end;
        let mut at = self.io.dp_current;
        while at + 8 <= end {
            let word = |at: u32| {
                if self.io.dp_xbus {
                    let at = (at & 0xff8) as usize;
                    u64::from_be_bytes(self.spmem[at..at + 8].try_into().expect("eight bytes"))
                } else {
                    (self.ram_word(at) as u64) << 32 | self.ram_word(at + 4) as u64
                }
            };
            let length = rdp::length((word(at) >> 32) as u32);
            if at + 8 * length as u32 > end {
                break;
            }
            let mut words = [0; 22];
            for (n, w) in words[..length].iter_mut().enumerate() {
                *w = word(at + 8 * n as u32);
            }
            at += 8 * length as u32;
            if self.rdp.command(&words[..length], &mut self.ram) {
                self.schedule(Event::Dp, 1000);
            }
        }
        self.io.dp_current = at;
    }
    fn cartridge_dma(&mut self, v: u32, from_ram: bool) {
        let [ram, cart, ..] = self.io.pi;
        let mut length = (v & 0x00ff_ffff) + 1;
        length += length & 1;
        for n in 0..length {
            let (at, from) = (ram.wrapping_add(n), cart.wrapping_add(n));
            let sram = (0x0800_0000..0x1000_0000).contains(&from).then_some(from as usize & (SRAM - 1));
            if sram.is_some() && self.flash.present {
                if from_ram {
                    let v = self.ram_get(at);
                    self.flash.write(n, v);
                } else {
                    let v = self.flash.read(cart, n);
                    self.ram_set(at, v);
                }
            } else if from_ram {
                if let Some(s) = sram {
                    self.sram[s] = self.ram_get(at);
                    self.dirty = true;
                }
            } else {
                let byte = match sram {
                    Some(s) => self.sram[s],
                    None => self.rom_byte(from.wrapping_sub(0x1000_0000)),
                };
                self.ram_set(at, byte);
            }
        }
        self.schedule(Event::Pi, 1000 + length as u64 / 4);
    }

    fn play_buffer(&mut self, length: u32) {
        if length == 0 || self.io.ai_queue.len() == 2 {
            return;
        }
        self.sync();
        self.io.ai_queue.push((self.io.ai_address, length));
        if self.io.ai_queue.len() == 1 {
            self.start_buffer();
        }
    }

    /// Take the samples of the first queued buffer, and note when it ends.
    pub(crate) fn start_buffer(&mut self) {
        let Some(&(address, length)) = self.io.ai_queue.first() else { return };
        let rate = VIDEO_CLOCK / (self.io.ai_rate as u64 + 1).max(1);
        let rate = rate.clamp(1000, 192_000);
        let frames = length as u64 / 4;
        for n in 0..frames {
            let word = self.ram_word(address + 4 * n as u32);
            let sample = [(word >> 16) as i16, word as i16];
            // Each sample lasts until the next one, at the rate of the output.
            self.resample += lift_runtime::sound::RATE as u64;
            while self.resample >= rate {
                self.resample -= rate;
                if self.samples.len() < 48_000 {
                    self.samples.push(sample);
                }
            }
        }
        self.schedule(Event::Ai, frames * crate::machine::CLOCK / rate);
    }

    /// Carry out the commands in the memory of the controller interface.
    pub(crate) fn joybus(&mut self) {
        let mut at = 0;
        let mut channel = 0;
        while at < 63 {
            let send = self.pif[at];
            match send {
                0xfe => break,
                0x00 => {
                    channel += 1;
                    at += 1;
                    continue;
                }
                0xfd | 0xff => {
                    at += 1;
                    continue;
                }
                _ => {}
            }
            let (send, receive) = ((send & 0x3f) as usize, (self.pif[at + 1] & 0x3f) as usize);
            let (from, to) = (at + 2, at + 2 + send);
            if to + receive > 64 || send == 0 {
                break;
            }
            let command: Vec<u8> = self.pif[from..to].to_vec();
            match self.device(channel, &command) {
                Some(answer) => {
                    for (n, b) in answer.into_iter().take(receive).enumerate() {
                        self.pif[to + n] = b;
                    }
                }
                // Nothing there.
                None => self.pif[at + 1] |= 0x80,
            }
            at = to + receive;
            channel += 1;
        }
    }

    fn device(&mut self, channel: usize, command: &[u8]) -> Option<Vec<u8>> {
        let block = command.get(1).map_or(0, |&b| b as usize * 8 % self.eeprom.len());
        match (channel, command[0]) {
            // The first controller has a pak in it, the others none.
            (0, 0x00 | 0xff) => Some(vec![0x05, 0x00, 0x01]),
            (1..=3, 0x00 | 0xff) => Some(vec![0x05, 0x00, 0x02]),
            // Read or write 32 bytes of the pak, at an address whose low
            // bits check the others.
            (0, 0x02) if command.len() >= 3 => {
                let at = (u16::from_be_bytes([command[1], command[2]]) & !0x1f) as usize;
                let mut answer = self.pak.get(at..at + 32).map_or(vec![0; 32], <[u8]>::to_vec);
                answer.push(data_crc(&answer));
                Some(answer)
            }
            (0, 0x03) if command.len() >= 35 => {
                let at = (u16::from_be_bytes([command[1], command[2]]) & !0x1f) as usize;
                if let Some(to) = self.pak.get_mut(at..at + 32) {
                    to.copy_from_slice(&command[3..35]);
                    self.dirty = true;
                }
                Some(vec![data_crc(&command[3..35])])
            }
            (0..=3, 0x01) => Some(controller(self.inputs[channel], self.dpad).to_vec()),
            (4, 0x00 | 0xff) => Some(vec![0, if self.eeprom.len() > 512 { 0xc0 } else { 0x80 }, 0]),
            (4, 0x04) => Some(self.eeprom[block..block + 8].to_vec()),
            (4, 0x05) if command.len() >= 10 => {
                self.eeprom[block..block + 8].copy_from_slice(&command[2..10]);
                self.dirty = true;
                Some(vec![0])
            }
            _ => None,
        }
    }
}

/// The state of a controller as it reports it.
fn controller(input: Input, dpad: bool) -> [u8; 4] {
    use Button::*;
    #[rustfmt::skip]
    let order = [
        (A, 15), (B, 14), (L2, 13), (Start, 12), (L, 5), (R, 4),
        // The C buttons: up, down, left, right.
        (X, 3), (Select, 2), (Y, 1), (R2, 0),
    ];
    let mut buttons: u16 = order.into_iter().filter(|(b, _)| input.held(*b)).fold(0, |v, (_, bit)| v | 1 << bit);
    let (mut x, mut y) = (0i8, 0i8);
    if dpad {
        for (b, bit) in [(Up, 11), (Down, 10), (Left, 9), (Right, 8)] {
            buttons |= (input.held(b) as u16) << bit;
        }
    } else {
        // About as far as a real stick reaches.
        let axis = |low, high| (input.held(high) as i8 - input.held(low) as i8) * 80;
        (x, y) = (axis(Left, Right), axis(Down, Up));
    }
    let [high, low] = buttons.to_be_bytes();
    [high, low, x as u8, y as u8]
}
