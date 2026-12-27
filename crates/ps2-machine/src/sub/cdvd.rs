//! The registers of the disc drive: commands that move the head and read
//! through DMA channel 3, and those of its second controller, which knows the
//! time and the console's settings.

use super::hw::{CH_CDVD, IRQ_CDVD};
use super::{Sub, RAM};
use std::collections::VecDeque;

/// Bits of the ready register: a command can be taken, or one is running.
const READY: u8 = 0x40 | 0x0c;
const BUSY: u8 = 0x80 | 0x0c;
const STOPPED: u8 = 0x00;
const PAUSED: u8 = 0x0a;
const SEEKING: u8 = 0x12;
/// The interrupt of a finished command.
const COMPLETE: u8 = 1;

/// More than a CD holds.
const CD_SECTORS: u32 = 360_000;

#[derive(Default)]
struct Read {
    sector: u32,
    left: u32,
    /// Bytes delivered for each sector.
    size: u32,
}

#[derive(Default)]
pub(super) struct Cdvd {
    command: u8,
    parameters: Vec<u8>,
    error: u8,
    pending: u8,
    status: u8,
    sticky: u8,
    busy: bool,
    reading: Option<Read>,
    /// When the running command is done, or the next data is there.
    due: u64,
    sector: u32,
    s_command: u8,
    s_parameters: Vec<u8>,
    results: VecDeque<u8>,
}

fn bcd(v: u32) -> u8 {
    (v / 10 * 16 + v % 10) as u8
}

impl Cdvd {
    pub fn new() -> Cdvd {
        Cdvd { status: PAUSED, sticky: PAUSED, ..Cdvd::default() }
    }

    fn set_status(&mut self, status: u8) {
        self.status = status;
        self.sticky |= status;
    }

    /// The second controller's answers.
    fn second(&mut self, command: u8) {
        let parameter = self.s_parameters.first().copied().unwrap_or(0);
        let answer: Vec<u8> = match command {
            // The version of the drive's controller.
            0x03 if parameter == 0 => vec![3, 6, 2, 0],
            0x03 => vec![0x81],
            0x05 => {
                self.sticky = self.status & 1;
                vec![0]
            }
            // The clock: status, second, minute, hour, 0, day, month, year.
            0x08 => vec![0, 0, 0, 0x12, 0, 0x01, 0x01, 0x00],
            0x12 | 0x17 => vec![0; 9],
            0x22 => vec![0; 10],
            0x36 => vec![0; 15],
            // The settings of the console: all as at first.
            0x41 => vec![0; 16],
            _ => vec![0],
        };
        self.results = answer.into();
        self.s_parameters.clear();
    }
}

impl Sub {
    fn dvd(&self) -> bool {
        self.disc.as_ref().is_some_and(|d| d.sectors() > CD_SECTORS)
    }

    pub(super) fn cdvd_read(&mut self, register: u32) -> u8 {
        let dvd = self.dvd();
        let present = self.disc.is_some();
        let c = &mut self.cdvd;
        match register {
            0x04 => c.command,
            0x05 if c.busy => BUSY,
            0x05 => READY,
            0x06 => std::mem::take(&mut c.error),
            0x08 => c.pending,
            0x0a => c.status,
            0x0b => c.sticky,
            // Where the head is: minutes, seconds, frames.
            0x0c => bcd(c.sector / 4500),
            0x0d => bcd(c.sector / 75 % 60 + 2),
            0x0e => bcd(c.sector % 75),
            // The kind of disc.
            0x0f if !present => 0,
            0x0f if dvd => 0x14,
            0x0f => 0x12,
            0x13 => 4,
            0x16 => c.s_command,
            0x17 if c.results.is_empty() => 0x40,
            0x17 => 0,
            0x18 => c.results.pop_front().unwrap_or(0),
            _ => 0,
        }
    }

    pub(super) fn cdvd_write(&mut self, register: u32, v: u8) {
        match register {
            0x04 => self.cdvd_command(v),
            0x05 => {
                if self.cdvd.parameters.len() < 16 {
                    self.cdvd.parameters.push(v);
                }
            }
            // Give up what is running.
            0x07 if self.cdvd.busy => {
                self.cdvd.reading = None;
                self.cdvd.error = 1;
                self.cdvd_finish();
            }
            0x08 => self.cdvd.pending &= !v,
            0x16 => {
                self.cdvd.s_command = v;
                self.cdvd.second(v);
            }
            0x17 => {
                if self.cdvd.s_parameters.len() < 16 {
                    self.cdvd.s_parameters.push(v);
                }
            }
            _ => {}
        }
    }

    fn cdvd_finish(&mut self) {
        self.cdvd.busy = false;
        self.cdvd.set_status(PAUSED);
        self.cdvd.pending |= COMPLETE;
        self.hw.raise(IRQ_CDVD);
    }

    fn cdvd_command(&mut self, command: u8) {
        let p = std::mem::take(&mut self.cdvd.parameters);
        let word = |at: usize| p.get(at..at + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().expect("four")));
        let dvd = self.dvd();
        self.cdvd.command = command;
        self.cdvd.error = 0;
        self.cdvd.busy = true;
        self.cdvd.reading = None;
        // Commands without data take a moment.
        self.cdvd.due = self.now + 20_000;
        match command {
            0x00 | 0x01 | 0x04 | 0x0f => {}
            0x02 => self.cdvd.set_status(SEEKING),
            0x03 => self.cdvd.set_status(STOPPED),
            0x05 => {
                self.cdvd.sector = word(0);
                self.cdvd.set_status(SEEKING);
            }
            // Read a CD, CD audio or a DVD.
            0x06..=0x08 | 0x0e => {
                let size = match (command, p.get(10).copied().unwrap_or(0)) {
                    (0x08, _) => 2064,
                    (0x07 | 0x0e, 1) => 2368,
                    (0x07 | 0x0e, _) => 2352,
                    (_, 1) => 2328,
                    (_, 2) => 2340,
                    _ => 2048,
                };
                let (sector, left) = (word(0), word(4));
                if (command == 0x08) != dvd && matches!(command, 0x07 | 0x08 | 0x0e) {
                    self.cdvd.error = 0x14;
                    return;
                }
                self.cdvd.set_status(SEEKING);
                self.cdvd.sector = sector;
                self.cdvd.reading = Some(Read { sector, left, size });
            }
            // The table of contents, to where the channel points.
            0x09 => {
                let at = self.hw.channels[CH_CDVD].madr as usize % RAM;
                let end = (at + 2048).min(RAM);
                self.ram[at..end].fill(0);
                if dvd && end - at >= 6 {
                    self.ram[at..at + 6].copy_from_slice(&[0x04, 0x02, 0xf2, 0x00, 0x86, 0x72]);
                }
                self.hw.complete_in(CH_CDVD, 20_000);
            }
            _ => self.cdvd.error = 0x10,
        }
    }

    /// The bytes of one sector as the drive delivers them.
    fn sector(&mut self, lba: u32, size: u32) -> Option<Vec<u8>> {
        let disc = self.disc.as_mut()?;
        Some(match size {
            2064 => {
                let data = disc.data(lba)?;
                let physical = lba + 0x3_0000;
                let mut s = vec![0x20, (physical >> 16) as u8, (physical >> 8) as u8, physical as u8];
                s.resize(12, 0);
                s.extend(data);
                s.resize(2064, 0);
                s
            }
            2048 => disc.data(lba)?.to_vec(),
            // After the sync pattern; or the whole sector.
            2328 => disc.raw(lba)?[24..].to_vec(),
            2340 => disc.raw(lba)?[12..].to_vec(),
            _ => {
                let mut s = disc.raw(lba)?.to_vec();
                s.resize(size as usize, 0);
                s
            }
        })
    }

    /// Deliver data while the channel takes it, and finish commands.
    pub(super) fn cdvd_advance(&mut self) {
        if !self.cdvd.busy || self.now < self.cdvd.due {
            return;
        }
        let Some(mut read) = self.cdvd.reading.take() else { return self.cdvd_finish() };
        let channel = self.hw.channels[CH_CDVD];
        if channel.chcr & 1 << 24 == 0 {
            self.cdvd.reading = Some(read);
            return;
        }
        let mut at = channel.madr as usize % RAM;
        let mut room = channel.bytes();
        let mut sectors = 0u64;
        while read.left > 0 && room >= read.size {
            let Some(bytes) = self.sector(read.sector, read.size) else {
                self.cdvd.error = 0x30;
                return self.cdvd_finish();
            };
            let n = bytes.len().min(RAM - at);
            self.ram[at..at + n].copy_from_slice(&bytes[..n]);
            at = (at + n) % RAM;
            room -= read.size;
            read.sector += 1;
            read.left -= 1;
            sectors += 1;
        }
        self.cdvd.sector = read.sector;
        self.hw.channels[CH_CDVD].madr = at as u32;
        // What is left to take: the blocks that are not filled.
        let block = 4 * (channel.bcr & 0xffff);
        if block != 0 {
            self.hw.channels[CH_CDVD].bcr = channel.bcr & 0xffff | (room / block) << 16;
        }
        if room < read.size || read.left == 0 {
            self.hw.complete(CH_CDVD);
        }
        // Roughly the pace of the drive, without its whole seek times.
        self.cdvd.due = self.now + 2_000 * sectors.clamp(1, 64);
        if read.left == 0 {
            self.cdvd_finish();
        } else {
            self.cdvd.reading = Some(read);
        }
    }
}
