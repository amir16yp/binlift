//! The serial port of controllers and memory cards (`SIO2`): a queue of
//! commands, their bytes by register or DMA channels 11 and 12, and the devices
//! that answer.

use super::hw::{CH_SIO_IN, CH_SIO_OUT, IRQ_SIO2};
use super::{Sub, RAM};
use std::collections::VecDeque;
use std::path::PathBuf;

/// Bytes of a page of a card with its spare bytes, pages of a block, and pages.
const PAGE: usize = 528;
const BLOCK: usize = 16;
const PAGES: usize = 16384;

/// The state of one controller: buttons as they are sent (a pressed one is a
/// zero), and the sticks: right across and down, left across and down.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Pad {
    pub buttons: u16,
    pub sticks: [u8; 4],
}

#[derive(Clone, Copy, Default)]
struct PadState {
    config: bool,
    analog: bool,
    pressure: bool,
    motors: [u8; 6],
}

/// A memory card: its pages, and where they are kept.
struct Card {
    data: Vec<u8>,
    file: PathBuf,
    changed: bool,
    sector: usize,
    /// Position of the next byte that is read or written.
    at: usize,
    terminator: u8,
}

#[derive(Default)]
pub(super) struct Sio2 {
    queue: [u32; 16],
    input: VecDeque<u8>,
    output: VecDeque<u8>,
    control: u32,
    /// Whether any device answered the last queue.
    present: bool,
    interrupt: u32,
}

/// Controllers and cards, which keep their state across restarts.
#[derive(Default)]
pub(super) struct Devices {
    pub pads: [Option<Pad>; 2],
    states: [PadState; 2],
    cards: [Option<Card>; 2],
}

/// The pressure of each button in the order it is sent, by its bit.
const PRESSURES: [u32; 12] = [5, 7, 4, 6, 12, 13, 14, 15, 10, 11, 8, 9];

impl Devices {
    /// Put a card into a slot, kept in `file`, which need not exist yet: the
    /// console then finds it unformatted.
    pub fn insert(&mut self, slot: usize, file: PathBuf) {
        let mut data = std::fs::read(&file).unwrap_or_default();
        data.resize(PAGES * PAGE, 0xff);
        self.cards[slot] = Some(Card { data, file, changed: false, sector: 0, at: 0, terminator: 0x55 });
    }

    /// Write cards that were written to.
    pub fn save(&mut self) {
        for card in self.cards.iter_mut().flatten().filter(|c| c.changed) {
            if let Some(folder) = card.file.parent() {
                let _ = std::fs::create_dir_all(folder);
            }
            match std::fs::write(&card.file, &card.data) {
                Ok(()) => card.changed = false,
                Err(e) => eprintln!("cannot write {}: {e}", card.file.display()),
            }
        }
    }

    /// A controller's answer to `sent`.
    fn pad(&mut self, port: usize, sent: &[u8]) -> Option<Vec<u8>> {
        let pad = self.pads[port]?;
        let state = &mut self.states[port];
        let argument = |n: usize| sent.get(n).copied().unwrap_or(0);
        let command = argument(1);
        let id = match (state.config, state.analog, state.pressure) {
            (true, ..) => 0xf3,
            (_, false, _) => 0x41,
            (_, true, false) => 0x73,
            _ => 0x79,
        };
        // What a poll says.
        let mut poll = pad.buttons.to_le_bytes().to_vec();
        poll.extend(pad.sticks);
        poll.extend(PRESSURES.map(|bit| if pad.buttons & 1 << bit == 0 { 0xff } else { 0 }));
        poll.truncate(match id {
            0x41 => 2,
            0x79 => 18,
            _ => 6,
        });
        let data: Vec<u8> = match command {
            0x42 => poll,
            0x43 => {
                let answer = if state.config { vec![0; 6] } else { poll };
                state.config = argument(3) != 0;
                answer
            }
            0x40 => vec![0, 0, 2, 0, 0, 0x5a],
            0x41 if state.analog => vec![0xff, 0xff, 3, 0, 0, 0x5a],
            0x44 => {
                state.analog = argument(3) != 0;
                state.pressure &= state.analog;
                vec![0; 6]
            }
            0x45 => vec![3, 2, state.analog as u8, 2, 1, 0],
            0x46 if argument(3) == 0 => vec![0, 0, 1, 2, 0, 0x0a],
            0x46 => vec![0, 0, 1, 1, 1, 0x14],
            0x47 => vec![0, 0, 2, 0, 1, 0],
            0x4c => vec![0, 0, 0, if argument(3) == 0 { 4 } else { 7 }, 0, 0],
            0x4d => {
                let old = state.motors.to_vec();
                state.motors = std::array::from_fn(|n| argument(3 + n));
                old
            }
            0x4f => {
                state.analog = true;
                state.pressure = argument(5) & 3 == 3;
                vec![0, 0, 0, 0, 0, 0x5a]
            }
            _ => vec![0; 6],
        };
        let mut answer = vec![0xff, id, 0x5a];
        answer.extend(data);
        Some(answer)
    }

    /// A card's answer to `sent`, `length` bytes long.
    fn card(&mut self, slot: usize, sent: &[u8], length: usize) -> Option<Vec<u8>> {
        let card = self.cards[slot].as_mut()?;
        let argument = |n: usize| sent.get(n).copied().unwrap_or(0);
        let command = argument(1);
        let size = PAGES * PAGE;
        // Most answers end with 0x2b and the terminator.
        let mut answer = vec![0; length.max(4)];
        let end = answer.len();
        (answer[end - 2], answer[end - 1]) = (0x2b, card.terminator);
        match command {
            0x21..=0x23 => {
                card.sector = u32::from_le_bytes([2, 3, 4, 5].map(argument)) as usize % PAGES;
                card.at = card.sector * PAGE;
            }
            // Page size, pages of a block and pages.
            0x26 if end >= 13 => {
                let spec = [0x00, 0x02, 0x10, 0x00, 0x00, 0x40, 0x00, 0x00];
                answer.fill(0);
                answer[2] = 0x2b;
                answer[3..11].copy_from_slice(&spec);
                answer[11] = spec.iter().fold(0, |a, b| a ^ b);
                answer[12] = card.terminator;
            }
            0x27 => {
                card.terminator = argument(2);
                answer[end - 1] = card.terminator;
            }
            0x28 => answer[end - 2] = card.terminator,
            // Write or read so many bytes, with their parity.
            0x42 | 0x43 => {
                let n = (argument(2) as usize).min(end.saturating_sub(6));
                answer.fill(0);
                answer[3] = 0x2b;
                let mut parity = 0;
                for k in 0..n {
                    let at = (card.at + k) % size;
                    if command == 0x42 {
                        card.data[at] = argument(3 + k);
                        card.changed = true;
                        parity ^= card.data[at];
                    } else {
                        answer[4 + k] = card.data[at];
                        parity ^= card.data[at];
                    }
                }
                card.at = (card.at + n) % size;
                answer[end - 2] = parity;
                answer[end - 1] = card.terminator;
            }
            0x82 => {
                let from = card.sector / BLOCK * BLOCK * PAGE;
                card.data[from..from + BLOCK * PAGE].fill(0xff);
                card.changed = true;
            }
            0xf3 => card.terminator = 0x55,
            _ => {}
        }
        Some(answer)
    }

    /// One command to the device that its first byte names.
    fn transaction(&mut self, port: usize, sent: &[u8], length: usize) -> (Vec<u8>, bool) {
        let answer = match sent.first() {
            Some(0x01) if port < 2 => self.pad(port, sent),
            Some(0x81) if port >= 2 => self.card(port - 2, sent, length),
            _ => None,
        };
        let present = answer.is_some();
        let mut answer = answer.unwrap_or_default();
        answer.resize(length, if present { 0 } else { 0xff });
        (answer, present)
    }
}

impl Sub {
    pub(super) fn sio2_read(&mut self, register: u32) -> u32 {
        let s = &mut self.sio2;
        match register {
            0x00..0x40 => s.queue[register as usize / 4],
            0x64 => u32::from(s.output.pop_front().unwrap_or(0xff)),
            0x68 => s.control,
            // Whether a device is there.
            0x6c if s.present => 0x1100,
            0x6c => 0x1_d100,
            0x70 => 0xf,
            0x80 => s.interrupt,
            _ => 0,
        }
    }

    pub(super) fn sio2_write(&mut self, register: u32, v: u32) {
        match register {
            0x00..0x40 => self.sio2.queue[register as usize / 4] = v,
            0x60 => {
                if self.sio2.input.len() < 0x1000 {
                    self.sio2.input.push_back(v as u8);
                }
            }
            0x68 => {
                // Resetting empties the queues of bytes.
                if v & 0xc != 0 {
                    self.sio2.input.clear();
                    self.sio2.output.clear();
                }
                // Neither they nor the bit that starts a transfer stay set.
                self.sio2.control = v & !0xd;
                if v & 1 != 0 {
                    self.sio2_transfer();
                }
            }
            0x80 => self.sio2.interrupt &= !v,
            _ => {}
        }
    }

    /// Run the queued commands.
    fn sio2_transfer(&mut self) {
        let sending = self.hw.channels[CH_SIO_IN];
        let by_dma = sending.chcr & 1 << 24 != 0;
        let receiving = self.hw.channels[CH_SIO_OUT];
        // A block of the channel holds one command.
        let block = |c: super::hw::Channel| 4 * (c.bcr & 0xffff) as usize;
        // One status stands for all the commands of a queue, which the pad
        // driver fills with both ports: an empty one must not hide the other.
        self.sio2.present = false;
        for (n, entry) in self.sio2.queue.into_iter().enumerate() {
            let (port, sent, received) = ((entry & 3) as usize, entry >> 8 & 0x1ff, entry >> 18 & 0x1ff);
            if sent == 0 {
                break;
            }
            let bytes: Vec<u8> = if by_dma {
                let from = (sending.madr as usize + n * block(sending)) % RAM;
                self.ram.iter().skip(from).take(sent as usize).copied().collect()
            } else {
                let n = (sent as usize).min(self.sio2.input.len());
                self.sio2.input.drain(..n).collect()
            };
            let (mut answer, present) = self.devices.transaction(port, &bytes, received.max(sent) as usize);
            self.sio2.present |= present;
            if receiving.chcr & 1 << 24 != 0 && block(receiving) != 0 {
                answer.resize(block(receiving), 0);
            }
            self.sio2.output.extend(answer);
        }
        if by_dma {
            self.hw.complete_in(CH_SIO_IN, 500);
        }
        self.sio2.interrupt |= 1;
        self.hw.raise_in(IRQ_SIO2, 1000);
    }

    /// Give the receiving channel what the devices sent.
    pub(super) fn sio2_advance(&mut self) {
        let c = self.hw.channels[CH_SIO_OUT];
        if c.chcr & 1 << 24 == 0 || self.sio2.output.is_empty() || self.hw.completing(CH_SIO_OUT) {
            return;
        }
        let n = (c.bytes() as usize).min(self.sio2.output.len());
        let at = c.madr as usize % RAM;
        for (k, b) in self.sio2.output.drain(..n).enumerate() {
            self.ram[(at + k) % RAM] = b;
        }
        self.hw.complete_in(CH_SIO_OUT, 600);
    }
}
