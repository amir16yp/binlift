//! Mikey: timers, interrupts, the display, and sound.
//!
//! The display has no timing of its own. Timer 0 counts the pixels of a line
//! and timer 2 the lines of a picture, as the program sets them up.

use crate::memory::Memory;
use crate::suzy::{HEIGHT, WIDTH};
use crate::uart::Uart;
use lift_lynx::Rotation;
use lift_runtime::sound::{Sample, Synth};
use mos6502_machine::Cable;

/// Ticks per second. The CPU needs four for a cycle.
pub const CLOCK: u64 = 16_000_000;
/// Ticks between pictures with the usual setting of the timers.
pub const FRAME: u64 = 159 * 105 * 16;
/// Ticks that reading a line of the picture takes from the CPU.
const LINE_COST: u32 = 320;
/// Lines before the picture begins.
const BLANK: usize = 3;

/// Eight timers, then the counters of the four sound channels.
const COUNTERS: usize = 12;
const CHANNEL: usize = 8;
/// The timer that is the clock of the serial port.
const SERIAL: usize = 4;

#[derive(Clone, Copy, Default)]
struct Counter {
    backup: u8,
    control: u8,
    /// Its value at the time `since`.
    count: u8,
    since: u64,
    done: bool,
}

impl Counter {
    fn runs(&self) -> bool {
        self.control & 8 != 0 && (self.control & 0x10 != 0 || !self.done)
    }
    /// Ticks per step, unless it counts another counter.
    fn unit(&self) -> Option<u64> {
        (self.control & 7 != 7).then(|| 16 << (self.control & 7))
    }
    fn end(&self) -> Option<u64> {
        self.unit().filter(|_| self.runs()).map(|u| self.since + (self.count as u64 + 1) * u)
    }
    fn value(&self, now: u64) -> u8 {
        match self.unit().filter(|_| self.runs()) {
            Some(u) => self.count.saturating_sub(((now - self.since) / u) as u8),
            None => self.count,
        }
    }
}

/// Which counter can count the ends of this one.
fn follower(n: usize) -> Option<usize> {
    [Some(2), Some(3), Some(4), Some(5), None, Some(7), None, Some(8), Some(9), Some(10), Some(11), Some(1)][n]
}

#[derive(Clone, Copy, Default)]
struct Channel {
    volume: i8,
    feedback: u8,
    output: i8,
    shifter: u16,
}

impl Channel {
    fn step(&mut self, control: u8) {
        let taps = (self.feedback & 0x3f) as u16 | (self.feedback as u16 & 0xc0) << 4 | control as u16 & 0x80;
        let one = (self.shifter & taps).count_ones() & 1 == 0;
        self.shifter = self.shifter << 1 & 0xfff | one as u16;
        let v = if one { self.volume } else { self.volume.saturating_neg() };
        self.output = if control & 0x20 != 0 { self.output.saturating_add(v) } else { v };
    }
}

pub struct Mikey {
    counters: [Counter; COUNTERS],
    channels: [Channel; 4],
    /// Left and right in the high and low half.
    attenuation: [u8; 4],
    attenuate: u8,
    /// Bits of channels that are off.
    silent: u8,
    synth: Synth,
    pending: u8,
    pub uart: Uart,
    display: u16,
    display_control: u8,
    green: [u8; 16],
    /// Blue in the high half.
    blue_red: [u8; 16],
    /// Lines since the last picture.
    line: usize,
    /// Where the next line of the picture is.
    at: u16,
    last_frame: u64,
    pub frame_done: bool,
    pub pixels: Vec<u32>,
    rotation: Rotation,
    pub io_direction: u8,
    pub io_data: u8,
    pub stall: u32,
    /// The next time something happens that cannot wait.
    pub next_event: u64,
}

impl Mikey {
    pub fn new(rotation: Rotation) -> Mikey {
        let mut counters = [Counter::default(); COUNTERS];
        for (n, backup, control) in [(0, 158, 0x18), (2, 104, 0x1f)] {
            counters[n] = Counter { backup, control, count: backup, ..Counter::default() };
        }
        let mut m = Mikey {
            counters,
            channels: [Channel::default(); 4],
            attenuation: [0xff; 4],
            attenuate: 0,
            silent: 0,
            synth: Synth::new(CLOCK as f64),
            pending: 0,
            uart: Uart::default(),
            display: 0,
            display_control: 0,
            green: [0; 16],
            blue_red: [0; 16],
            line: 0,
            at: 0,
            last_frame: 0,
            frame_done: false,
            pixels: vec![0; (WIDTH * HEIGHT) as usize],
            rotation,
            io_direction: 0,
            io_data: 0,
            stall: 0,
            next_event: 0,
        };
        m.schedule();
        m
    }

    /// Whether the end of a counter has an effect the program may notice
    /// without asking.
    fn matters(&self, n: usize, depth: usize) -> bool {
        let c = &self.counters[n];
        let next = |f: usize| self.counters[f].control & 7 == 7 && self.counters[f].runs();
        n == 0
            || n == 2
            || n == SERIAL && self.uart.busy()
            || n < CHANNEL && n != SERIAL && c.control & 0x80 != 0
            || depth < COUNTERS && follower(n).is_some_and(|f| next(f) && self.matters(f, depth + 1))
    }

    fn schedule(&mut self) {
        let ends = (0..COUNTERS).filter_map(|n| self.counters[n].end().filter(|_| self.matters(n, 0)));
        let cable = self.uart.cable.as_ref().map_or(u64::MAX, |c| c.next_event());
        self.next_event = ends.min().unwrap_or(u64::MAX).min(self.last_frame + 2 * FRAME).min(cable);
    }

    pub fn plug_in(&mut self, cable: Cable) {
        self.uart.cable = Some(cable);
        self.schedule();
    }

    /// The interrupts that are requested, by timer.
    pub fn pending(&self) -> u8 {
        self.pending | (self.uart.irq() as u8) << SERIAL
    }

    /// Everything up to `now` for which nobody else is needed.
    fn run(&mut self, now: u64, m: &Memory) {
        loop {
            let ends = self.counters.iter().enumerate().filter_map(|(n, c)| Some((c.end()?, n)));
            let end = ends.min().filter(|e| e.0 <= now);
            let limit = end.map_or(now, |e| e.0);
            if let Some((_, v)) = self.uart.cable.as_mut().and_then(|c| c.receive(limit)) {
                self.uart.receive(v);
            } else if let Some((at, n)) = end {
                self.expire(n, at, m);
            } else {
                break;
            }
        }
    }

    pub fn sync(&mut self, now: u64, m: &Memory) {
        self.run(now, m);
        if let Some(c) = &mut self.uart.cable {
            c.sync(now);
            self.run(now, m);
        }
        if now >= self.last_frame + 2 * FRAME {
            // The host wants pictures even if the program does not.
            self.pixels.fill(0);
            (self.frame_done, self.last_frame) = (true, now);
        }
        self.schedule();
    }

    fn expire(&mut self, n: usize, at: u64, m: &Memory) {
        let c = &mut self.counters[n];
        c.done = true;
        if c.control & 0x10 != 0 {
            (c.count, c.since) = (c.backup, at);
        }
        let control = c.control;
        if n >= CHANNEL {
            self.channels[n - CHANNEL].step(control);
            self.update_sound(at);
        } else if n == SERIAL {
            let c = &self.counters[n];
            let period = (c.backup as u64 + 1) * c.unit().unwrap_or(0);
            self.uart.step(at, period);
        } else if control & 0x80 != 0 {
            self.pending |= 1 << n;
        }
        if n == 0 {
            self.end_line(m);
        } else if n == 2 {
            (self.line, self.last_frame, self.frame_done) = (0, at, true);
        }
        if let Some(f) = follower(n) {
            let c = &mut self.counters[f];
            if c.control & 7 == 7 && c.runs() {
                if c.count == 0 {
                    self.expire(f, at, m);
                } else {
                    c.count -= 1;
                }
            }
        }
    }

    fn end_line(&mut self, m: &Memory) {
        self.line += 1;
        let flip = self.display_control & 2 != 0;
        let Some(y) = self.line.checked_sub(BLANK + 1).filter(|y| *y < HEIGHT as usize) else { return };
        if y == 0 {
            self.at = self.display & !3 | if flip { 3 } else { 0 };
        }
        let on = self.display_control & 1 != 0;
        if on {
            self.stall += LINE_COST;
        }
        let (width, height) = (WIDTH as usize, HEIGHT as usize);
        for x in 0..width {
            let n = (x / 2) as u16;
            let a = if flip { self.at.wrapping_sub(n) } else { self.at.wrapping_add(n) };
            let high = (x & 1 == 0) != flip;
            let pen = (m.bytes[a as usize] >> if high { 4 } else { 0 } & 15) as usize;
            let place = match self.rotation {
                Rotation::None => y * width + x,
                Rotation::Left => (width - 1 - x) * height + y,
                Rotation::Right => x * height + height - 1 - y,
            };
            let (green, blue_red) = (self.green[pen] as u32, self.blue_red[pen] as u32);
            let colour = (blue_red & 15) << 16 | green << 8 | blue_red >> 4;
            self.pixels[place] = if on { colour * 0x11 } else { 0 };
        }
        let line = width as u16 / 2;
        self.at = if flip { self.at.wrapping_sub(line) } else { self.at.wrapping_add(line) };
    }

    fn update_sound(&mut self, at: u64) {
        let level = [4, 0].map(|side| {
            let part = |n: usize| {
                let bit = 1 << (n + side);
                let gain = match (self.silent & bit != 0, self.attenuate & bit != 0) {
                    (true, _) => 0.0,
                    (_, false) => 1.0,
                    _ => (self.attenuation[n] >> side & 15) as f32 / 16.0,
                };
                self.channels[n].output as f32 * gain
            };
            (0..4).map(part).sum::<f32>() / 512.0
        });
        self.synth.set(at, level);
    }

    pub fn take_sound(&mut self, now: u64, out: &mut Vec<Sample>) {
        self.synth.take(now, out);
    }

    /// Call [`Mikey::sync`] before this and [`Mikey::write`].
    pub fn read(&mut self, a: u8, now: u64) -> u8 {
        let status = |c: &Counter| (c.done as u8) << 3;
        match a {
            0..=0x1f => {
                let c = &self.counters[a as usize / 4];
                match a & 3 {
                    0 => c.backup,
                    1 => c.control,
                    2 => c.value(now),
                    _ => status(c),
                }
            }
            0x20..=0x3f => {
                let n = (a as usize - 0x20) / 8;
                let (channel, c) = (&self.channels[n], &self.counters[CHANNEL + n]);
                match a & 7 {
                    0 => channel.volume as u8,
                    1 => channel.feedback,
                    2 => channel.output as u8,
                    3 => channel.shifter as u8,
                    4 => c.backup,
                    5 => c.control,
                    6 => c.value(now),
                    _ => (channel.shifter >> 4) as u8 & 0xf0 | status(c),
                }
            }
            0x40..=0x43 => self.attenuation[a as usize & 3],
            0x44 => self.attenuate,
            0x50 => self.silent,
            0x80 | 0x81 => self.pending(),
            0x88 => 1,
            0x8b => {
                // The power supply is plugged in, and maybe a cable. Bit 4
                // is up to the cartridge.
                let resting = (1..=BLANK).contains(&self.line);
                let output = self.io_data & if resting { !8 } else { !0 };
                let input = 0x11 | if self.uart.cable.is_some() { 4 } else { 0 };
                self.io_direction & output | !self.io_direction & input
            }
            0x8c => self.uart.read_control(),
            0x8d => {
                let v = self.uart.read_data();
                self.schedule();
                v
            }
            0xa0..=0xaf => self.green[a as usize & 15],
            0xb0..=0xbf => self.blue_red[a as usize & 15],
            _ => 0xff,
        }
    }

    pub fn write(&mut self, a: u8, v: u8, now: u64) {
        match a {
            0..=0x1f => self.write_counter(a as usize / 4, a & 3, v, now),
            0x20..=0x3f => {
                let n = (a as usize - 0x20) / 8;
                let c = &mut self.channels[n];
                match a & 7 {
                    0 => c.volume = v as i8,
                    1 => c.feedback = v,
                    2 => {
                        c.output = v as i8;
                        self.update_sound(now);
                    }
                    3 => c.shifter = c.shifter & 0xf00 | v as u16,
                    7 => c.shifter = c.shifter & 0xff | (v as u16 & 0xf0) << 4,
                    register => self.write_counter(CHANNEL + n, register - 4, v, now),
                }
            }
            0x40..=0x43 => self.attenuation[a as usize & 3] = v,
            0x44 => self.attenuate = v,
            0x50 => {
                self.silent = v;
                self.update_sound(now);
            }
            0x80 => self.pending &= !v,
            0x81 => self.pending |= v,
            0x8a => self.io_direction = v,
            0x8b => self.io_data = v,
            0x8c => self.uart.write_control(v),
            0x8d => self.uart.write_data(v),
            0x92 => self.display_control = v,
            0x94 => self.display = self.display & 0xff00 | v as u16,
            0x95 => self.display = self.display & 0xff | (v as u16) << 8,
            0xa0..=0xaf => self.green[a as usize & 15] = v & 15,
            0xb0..=0xbf => self.blue_red[a as usize & 15] = v,
            _ => {}
        }
        self.schedule();
    }

    fn write_counter(&mut self, n: usize, register: u8, v: u8, now: u64) {
        let c = &mut self.counters[n];
        match register {
            0 => c.backup = v,
            1 => {
                (c.count, c.since) = (c.value(now), now);
                c.control = v & !0x40;
                c.done &= v & 0x40 == 0;
            }
            2 => (c.count, c.since) = (v, now),
            _ => c.done = v & 8 != 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timers_count_each_other() {
        let m = Memory::new(&[]);
        let mut k = Mikey::new(Rotation::None);
        // Timer 1 ends every 3 * 32 ticks; timer 3 counts that, once.
        k.write(4, 2, 0);
        k.write(6, 2, 0);
        k.write(5, 0x19, 0);
        k.write(0xe, 1, 0);
        k.write(0xd, 0x8f, 0);
        assert_eq!(k.next_event, 96, "leads to an interrupt");
        k.sync(95, &m);
        assert_eq!((k.read(6, 95), k.read(7, 95)), (0, 0));
        k.sync(96, &m);
        assert_eq!((k.read(6, 96), k.read(7, 96), k.read(0xe, 96), k.pending), (2, 8, 0, 0));
        k.sync(192, &m);
        assert_eq!((k.pending, k.read(0xf, 192)), (8, 8));
        k.write(0x80, 8, 200);
        k.sync(2000, &m);
        assert_eq!(k.pending, 0, "it does not start again");
        k.write(0xd, 0xcf, 2000);
        k.sync(2016, &m);
        assert_eq!(k.pending, 8, "until told to");
    }

    #[test]
    fn picture_from_memory() {
        let mut m = Memory::new(&[]);
        m.write(0x4000, 0x12);
        m.write(0x4000 + 101 * 80 + 79, 0x03);
        for (rotation, first, last) in
            [(Rotation::None, 0, 101 * 160 + 159), (Rotation::Left, 159 * 102, 101), (Rotation::Right, 101, 159 * 102)]
        {
            let mut k = Mikey::new(rotation);
            for (a, v) in [(0x92, 1), (0x94, 0), (0x95, 0x40), (0xa1, 15), (0xb2, 0xf0), (0xb3, 1)] {
                k.write(a, v, 0);
            }
            k.sync(FRAME - 1, &m);
            assert!(!k.frame_done);
            k.sync(FRAME, &m);
            assert!(k.frame_done);
            assert_eq!((k.pixels[first], k.pixels[last]), (0xff00, 0x11_0000), "{rotation:?}");
            assert_eq!(k.stall, 102 * LINE_COST);
            if rotation == Rotation::None {
                assert_eq!(k.pixels[1], 0xff);
            }
        }
    }

    #[test]
    fn square_wave() {
        let mut c = Channel { volume: 50, feedback: 1, ..Channel::default() };
        let out: Vec<i8> = (0..4).map(|_| (c.step(0), c.output).1).collect();
        assert_eq!(out, [50, -50, 50, -50]);
        c.output = 100;
        c.step(0x20);
        assert_eq!(c.output, 127, "collects, but does not wrap");
    }
}
