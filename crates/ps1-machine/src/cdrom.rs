//! The CD-ROM drive: commands, their delayed responses and the sectors read.
//! Audio tracks and XA streams are not played.

use lift_ps1::disc::{Disc, DATA};
use std::collections::VecDeque;
use std::io::{Read, Seek};

pub trait Image: Read + Seek {}
impl<T: Read + Seek> Image for T {}
pub type Media = Disc<Box<dyn Image>>;

const CLOCK: u64 = 33_868_800;
/// Cycles until a command is acknowledged, and until it then completes.
const ACKNOWLEDGE: u64 = 30_000;
const COMPLETE: u64 = 100_000;

const DATA_READY: u8 = 1;
const DONE: u8 = 2;
const OK: u8 = 3;
const ERROR: u8 = 5;

const MOTOR: u8 = 0x02;
const READING: u8 = 0x20;
const SEEKING: u8 = 0x40;

struct Response {
    at: u64,
    kind: u8,
    bytes: Vec<u8>,
}

pub struct Cdrom {
    pub disc: Option<Media>,
    index: u8,
    params: Vec<u8>,
    response: VecDeque<u8>,
    enable: u8,
    flags: u8,
    pending: VecDeque<Response>,
    /// The sector `Setloc` asked for.
    seek: Option<u32>,
    position: u32,
    mode: u8,
    status: u8,
    next_sector: Option<u64>,
    sector: [u8; 2352],
    fifo: VecDeque<u8>,
    /// Whether it was said that there is no disc.
    warned: bool,
}

fn from_bcd(v: u8) -> u32 {
    (v >> 4) as u32 * 10 + (v & 15) as u32
}
fn bcd(v: u32) -> u8 {
    (v / 10 * 16 + v % 10) as u8
}
fn time(frames: u32) -> [u8; 3] {
    [bcd(frames / 4500), bcd(frames / 75 % 60), bcd(frames % 75)]
}

impl Cdrom {
    pub fn new(disc: Option<Media>) -> Cdrom {
        Cdrom {
            disc,
            index: 0,
            params: vec![],
            response: VecDeque::new(),
            // The BIOS leaves all interrupts of the drive enabled, and programs
            // count on it for their first command.
            enable: 0x1f,
            flags: 0,
            pending: VecDeque::new(),
            seek: None,
            position: 0,
            mode: 0,
            status: MOTOR,
            next_sector: None,
            sector: [0; 2352],
            fifo: VecDeque::new(),
            warned: false,
        }
    }

    pub fn read(&mut self, port: u32) -> u8 {
        match port {
            0 => {
                self.index
                    | (self.params.is_empty() as u8) << 3
                    | ((self.params.len() < 16) as u8) << 4
                    | (!self.response.is_empty() as u8) << 5
                    | (!self.fifo.is_empty() as u8) << 6
            }
            1 => self.response.pop_front().unwrap_or(0),
            2 => self.data(),
            _ if self.index & 1 == 0 => self.enable | 0xe0,
            _ => self.flags | 0xe0,
        }
    }

    /// The next byte of the sector, also for DMA.
    pub fn data(&mut self) -> u8 {
        self.fifo.pop_front().unwrap_or(0)
    }

    pub fn write(&mut self, port: u32, v: u8, now: u64) {
        match (port, self.index) {
            (0, _) => self.index = v & 3,
            (1, 0) => self.command(v, now),
            (2, 0) => self.params.push(v),
            (2, 1) => self.enable = v & 0x1f,
            (3, 0) => {
                if v & 0x80 == 0 {
                    self.fifo.clear();
                } else if self.fifo.is_empty() {
                    let range = if self.mode & 0x20 != 0 { 12..2352 } else { 24..24 + DATA };
                    self.fifo = self.sector[range].iter().copied().collect();
                }
            }
            (3, 1) => {
                self.flags &= !(v & 0x1f);
                if v & 0x40 != 0 {
                    self.params.clear();
                }
            }
            _ => {}
        }
    }

    fn respond(&mut self, at: u64, kind: u8, bytes: Vec<u8>) {
        // In the order they are due.
        let n = self.pending.partition_point(|r| r.at <= at);
        self.pending.insert(n, Response { at, kind, bytes });
    }

    fn interval(&self) -> u64 {
        CLOCK / if self.mode & 0x80 != 0 { 150 } else { 75 }
    }

    fn stop_reading(&mut self) {
        self.next_sector = None;
        self.status &= !(READING | SEEKING);
        self.pending.retain(|r| r.kind != DATA_READY);
    }

    fn command(&mut self, command: u8, now: u64) {
        if self.disc.is_none() && !std::mem::replace(&mut self.warned, true) {
            eprintln!("there is no disc in the drive: start with --disc FILE, or put the image, named like the program, beside it");
        }
        let params = std::mem::take(&mut self.params);
        let p = |n: usize| params.get(n).copied().unwrap_or(0);
        let ack = now + ACKNOWLEDGE;
        let done = ack + COMPLETE;
        if self.disc.is_none() && !matches!(command, 0x01 | 0x19 | 0x0a) {
            return self.respond(ack, ERROR, vec![0x11, 0x80]);
        }
        let status = self.status;
        match command {
            0x02 => {
                let frames = from_bcd(p(0)) * 4500 + from_bcd(p(1)) * 75 + from_bcd(p(2));
                self.seek = Some(frames.saturating_sub(150));
                self.respond(ack, OK, vec![status]);
            }
            0x06 | 0x1b => {
                self.stop_reading();
                self.position = self.seek.take().unwrap_or(self.position);
                self.status |= READING;
                self.next_sector = Some(ack + self.interval());
                self.respond(ack, OK, vec![self.status]);
            }
            0x07 | 0x08 | 0x09 | 0x0a | 0x1e => {
                self.respond(ack, OK, vec![status]);
                self.stop_reading();
                if command == 0x0a {
                    self.mode = 0x20;
                    self.status = MOTOR;
                }
                self.respond(done, DONE, vec![self.status]);
            }
            0x0e => {
                self.mode = p(0);
                self.respond(ack, OK, vec![status]);
            }
            0x0f => self.respond(ack, OK, vec![status, self.mode, 0, 0, 0]),
            0x10 => {
                let bytes = self.sector[12..20].to_vec();
                self.respond(ack, OK, bytes);
            }
            0x11 => {
                let [m, s, f] = time(self.position + 150);
                let [rm, rs, rf] = time(self.position);
                self.respond(ack, OK, vec![1, 1, rm, rs, rf, m, s, f]);
            }
            0x13 => self.respond(ack, OK, vec![status, 1, 1]),
            0x14 => {
                let sectors = self.disc.as_ref().map_or(0, |d| d.sectors());
                let [m, s, _] = time(if p(0) == 0 { sectors + 150 } else { 150 });
                self.respond(ack, OK, vec![status, m, s]);
            }
            0x15 | 0x16 => {
                self.stop_reading();
                self.position = self.seek.take().unwrap_or(self.position);
                self.respond(ack, OK, vec![self.status | SEEKING]);
                self.respond(done, DONE, vec![self.status]);
            }
            0x19 => self.respond(ack, OK, vec![0x94, 0x09, 0x19, 0xc0]),
            0x1a => {
                self.respond(ack, OK, vec![status]);
                self.respond(done, DONE, vec![0x02, 0x00, 0x20, 0x00, b'S', b'C', b'E', b'A']);
            }
            _ => self.respond(ack, OK, vec![status]),
        }
    }

    /// Cycle of the next thing to happen.
    pub fn due(&self) -> u64 {
        let response = if self.flags == 0 { self.pending.front().map(|r| r.at) } else { None };
        response.into_iter().chain(self.next_sector).min().unwrap_or(u64::MAX)
    }

    /// Advance to `now`. True if the drive wants to interrupt.
    pub fn tick(&mut self, now: u64) -> bool {
        if self.next_sector.is_some_and(|at| at <= now) {
            // The drive waits while the last one has not been taken.
            if self.pending.iter().any(|r| r.kind == DATA_READY) {
                self.next_sector = Some(now + self.interval());
            } else {
                let sector = self.disc.as_mut().and_then(|d| d.raw(self.position));
                match sector {
                    Some(s) => {
                        self.position += 1;
                        self.next_sector = Some(now + self.interval());
                        // Audio sectors of a stream go to the speakers only.
                        if !(self.mode & 0x40 != 0 && s[18] & 0x04 != 0) {
                            self.sector = s;
                            self.respond(now, DATA_READY, vec![self.status]);
                        }
                    }
                    None => {
                        self.stop_reading();
                        self.respond(now, ERROR, vec![self.status | 0x04, 0x10]);
                    }
                }
            }
        }
        if self.flags != 0 || self.pending.front().is_none_or(|r| r.at > now) {
            return false;
        }
        let r = self.pending.pop_front().expect("checked");
        self.flags = r.kind;
        self.response = r.bytes.into();
        self.enable & r.kind != 0
    }
}
