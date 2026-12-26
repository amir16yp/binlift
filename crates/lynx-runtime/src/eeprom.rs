//! The memory for saved games on some cartridges, a serial chip.
//!
//! It is wired to lines that have another purpose: the counter for the address
//! in the ROM selects the chip and clocks it, and data goes both ways over a
//! line of Mikey. Writing takes no time here, so the chip is always ready.

use lift_lynx::Eeprom as Kind;

const CLOCK: usize = 2;
const SELECT: usize = 0x80;

#[derive(Clone, Copy)]
enum Phase {
    /// Waits for the bit that starts a command.
    Idle,
    /// Receives a command and address, and has got so many bits.
    Command(u32),
    /// Receives data for an address, or for all of them.
    Data(u32, Option<usize>),
    /// Sends so many more bits.
    Reading(u32),
    /// Until it is no longer selected.
    Done,
}

pub struct Eeprom {
    kind: Kind,
    pub bytes: Vec<u8>,
    phase: Phase,
    shifter: u32,
    clock: bool,
    writable: bool,
    /// What the chip puts on the line.
    pub output: bool,
    pub written: bool,
}

impl Eeprom {
    pub fn new(kind: Kind, saved: Option<Vec<u8>>) -> Eeprom {
        let mut bytes = saved.unwrap_or_default();
        bytes.resize(kind.size, 0xff);
        Eeprom {
            kind,
            bytes,
            phase: Phase::Idle,
            shifter: 0,
            clock: false,
            writable: false,
            output: true,
            written: false,
        }
    }

    /// The counter has changed, while the program sends `input`.
    pub fn sync(&mut self, counter: usize, input: bool) {
        let rises = counter & CLOCK != 0 && !self.clock;
        self.clock = counter & CLOCK != 0;
        if counter & SELECT == 0 {
            (self.phase, self.output) = (Phase::Idle, true);
        } else if rises {
            self.step(input);
        }
    }

    fn width(&self) -> u32 {
        if self.kind.words {
            16
        } else {
            8
        }
    }

    fn step(&mut self, input: bool) {
        self.shifter = self.shifter << 1 | input as u32;
        match self.phase {
            Phase::Idle if input => {
                (self.phase, self.shifter) = (Phase::Command(0), 0);
            }
            Phase::Command(n) if n + 1 < self.kind.address_bits + 2 => self.phase = Phase::Command(n + 1),
            Phase::Command(_) => self.command(),
            Phase::Data(n, at) if n > 1 => self.phase = Phase::Data(n - 1, at),
            Phase::Data(_, at) => {
                let v = self.shifter;
                match at {
                    Some(at) => self.store(at, v),
                    None => (0..self.units()).for_each(|at| self.store(at, v)),
                }
                self.phase = Phase::Done;
            }
            Phase::Reading(n) => {
                // Without a new command it goes on with ones.
                // The data moves up in the shifter as the input follows it.
                self.output = n == 0 || self.shifter >> self.width() & 1 != 0;
                self.phase = Phase::Reading(n.saturating_sub(1));
            }
            Phase::Idle | Phase::Done => {}
        }
    }

    fn units(&self) -> usize {
        self.kind.size * 8 / self.width() as usize
    }

    fn command(&mut self) {
        let bits = self.kind.address_bits;
        let address = self.shifter & ((1 << bits) - 1);
        // Some chips ignore the highest bit.
        let at = address as usize % self.units();
        self.phase = Phase::Done;
        match (self.shifter >> bits & 3, address >> (bits - 2)) {
            (2, _) => {
                self.shifter = self.load(at);
                self.output = false;
                self.phase = Phase::Reading(self.width());
            }
            (1, _) => self.phase = Phase::Data(self.width(), Some(at)),
            (3, _) => self.store(at, 0xffff),
            (_, 0) => self.writable = false,
            (_, 1) => self.phase = Phase::Data(self.width(), None),
            (_, 2) => (0..self.units()).for_each(|at| self.store(at, 0xffff)),
            _ => self.writable = true,
        }
    }

    fn load(&self, at: usize) -> u32 {
        if self.kind.words {
            u16::from_le_bytes([self.bytes[at * 2], self.bytes[at * 2 + 1]]) as u32
        } else {
            self.bytes[at] as u32
        }
    }

    fn store(&mut self, at: usize, v: u32) {
        if !self.writable {
            return;
        }
        self.written = true;
        if self.kind.words {
            self.bytes[at * 2..][..2].copy_from_slice(&(v as u16).to_le_bytes());
        } else {
            self.bytes[at] = v as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Selects the chip and sends bits.
    fn send(e: &mut Eeprom, bits: &str) {
        e.sync(0, false);
        for b in bits.bytes().filter(|b| *b != b' ') {
            e.sync(SELECT, b == b'1');
            e.sync(SELECT | CLOCK, b == b'1');
        }
    }

    fn receive(e: &mut Eeprom, count: usize) -> u32 {
        (0..count).fold(0, |v, _| {
            e.sync(SELECT, false);
            e.sync(SELECT | CLOCK, false);
            v << 1 | e.output as u32
        })
    }

    #[test]
    fn commands() {
        let mut e = Eeprom::new(Kind { size: 128, address_bits: 6, words: true }, None);
        send(&mut e, "1 01 000101 0001001000110100");
        assert!(!e.written, "protected at first");
        send(&mut e, "1 00 110000");
        send(&mut e, "1 01 000101 0001001000110100");
        assert_eq!(e.bytes[10..12], [0x34, 0x12]);
        send(&mut e, "1 10 000101");
        assert!(!e.output, "a zero comes first");
        assert_eq!(receive(&mut e, 16), 0x1234);
        send(&mut e, "1 11 000101");
        assert!(e.output, "ready");
        assert_eq!(e.bytes[10..12], [0xff, 0xff]);
        send(&mut e, "1 00 010000 0000000000000111");
        assert_eq!(e.bytes[126..], [7, 0]);
        send(&mut e, "1 00 000000");
        send(&mut e, "1 00 100000");
        assert_eq!(e.bytes[0], 7, "protected again");

        let mut e = Eeprom::new(Kind { size: 256, address_bits: 9, words: false }, Some(vec![1, 2, 0xa5]));
        send(&mut e, "1 10 000000010");
        assert_eq!(receive(&mut e, 8), 0xa5);
        assert_eq!(e.bytes.len(), 256);
    }
}
