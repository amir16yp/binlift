//! The serial EEPROM on Bandai's boards: a 24C02, or an X24C01.

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum State {
    #[default]
    Idle,
    /// Which chip, and whether to read. The X24C01 takes the address here.
    Command,
    Address,
    Write,
    Read,
}

#[derive(Default)]
pub struct Eeprom {
    /// An X24C01: 128 bytes, no device address, lowest bit first.
    small: bool,
    clock: bool,
    data: bool,
    state: State,
    /// Bits of the byte so far; 8 is the acknowledgement.
    bits: u8,
    byte: u8,
    address: u8,
    reading: bool,
    /// What the chip puts on the data line.
    pub output: bool,
}

impl Eeprom {
    pub fn new(small: bool) -> Eeprom {
        Eeprom { small, output: true, ..Eeprom::default() }
    }

    /// The lines have changed. Returns whether the memory did.
    pub fn set(&mut self, clock: bool, data: bool, memory: &mut [u8]) -> bool {
        let mut written = false;
        if self.clock && clock && data != self.data {
            // Data that moves while the clock is high starts or stops.
            self.state = if data { State::Idle } else { State::Command };
            (self.bits, self.byte, self.output) = (0, 0, true);
        } else if clock && !self.clock && self.state != State::Idle {
            if self.bits < 8 {
                if self.state != State::Read {
                    let bit = data as u8;
                    self.byte = if self.small { self.byte >> 1 | bit << 7 } else { self.byte << 1 | bit };
                }
                self.bits += 1;
            } else {
                // The ninth pulse; a reader that does not pull low is done.
                if self.state == State::Read && !self.reading && data {
                    self.state = State::Idle;
                }
                self.reading = false;
                (self.bits, self.byte) = (0, 0);
            }
        } else if !clock && self.clock && self.state != State::Idle {
            if self.bits == 8 {
                written = self.take(memory);
            } else if self.state == State::Read && !self.reading {
                let v = memory[self.address as usize % memory.len()];
                let n = if self.small { self.bits } else { 7 - self.bits };
                self.output = v >> n & 1 != 0;
            } else {
                self.output = true;
            }
        }
        (self.clock, self.data) = (clock, data);
        written
    }

    /// A whole byte has passed; acknowledge it.
    fn take(&mut self, memory: &mut [u8]) -> bool {
        self.output = false;
        match self.state {
            State::Command if self.small => {
                // Seven bits of address, then the direction.
                self.address = self.byte & 0x7f;
                self.state = if self.byte & 0x80 != 0 { State::Read } else { State::Write };
                self.reading = self.state == State::Read;
            }
            State::Command => {
                self.state = if self.byte & 1 != 0 { State::Read } else { State::Address };
                self.reading = self.state == State::Read;
            }
            State::Address => {
                self.address = self.byte;
                self.state = State::Write;
            }
            State::Write => {
                let at = self.address as usize % memory.len();
                memory[at] = self.byte;
                self.address = self.address.wrapping_add(1);
                return true;
            }
            State::Read => {
                self.address = self.address.wrapping_add(1);
                // The master acknowledges this one.
                self.output = true;
            }
            State::Idle => {}
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bit(e: &mut Eeprom, memory: &mut [u8], data: bool) -> bool {
        e.set(false, data, memory);
        e.set(true, data, memory);
        let out = e.output;
        e.set(false, data, memory);
        out
    }

    fn start(e: &mut Eeprom, memory: &mut [u8]) {
        e.set(false, true, memory);
        e.set(true, true, memory);
        e.set(true, false, memory);
        e.set(false, false, memory);
    }

    /// Send a byte; true if the chip acknowledged it.
    fn send(e: &mut Eeprom, memory: &mut [u8], v: u8, low_first: bool) -> bool {
        for n in 0..8 {
            let n = if low_first { n } else { 7 - n };
            bit(e, memory, v >> n & 1 != 0);
        }
        !bit(e, memory, true)
    }

    fn receive(e: &mut Eeprom, memory: &mut [u8], low_first: bool, more: bool) -> u8 {
        let mut v = 0;
        for n in 0..8 {
            let n = if low_first { n } else { 7 - n };
            v |= (bit(e, memory, true) as u8) << n;
        }
        bit(e, memory, !more);
        v
    }

    #[test]
    fn writes_and_reads_back() {
        let mut memory = [0; 256];
        let mut e = Eeprom::new(false);
        start(&mut e, &mut memory);
        for v in [0xa0, 5, 0x12, 0x34] {
            assert!(send(&mut e, &mut memory, v, false), "{v:#x}");
        }
        assert_eq!(memory[5..7], [0x12, 0x34]);
        start(&mut e, &mut memory);
        send(&mut e, &mut memory, 0xa0, false);
        send(&mut e, &mut memory, 5, false);
        start(&mut e, &mut memory);
        assert!(send(&mut e, &mut memory, 0xa1, false));
        let a = receive(&mut e, &mut memory, false, true);
        assert_eq!((a, receive(&mut e, &mut memory, false, false)), (0x12, 0x34));

        let mut memory = [0; 128];
        let mut e = Eeprom::new(true);
        start(&mut e, &mut memory);
        assert!(send(&mut e, &mut memory, 9, true));
        assert!(send(&mut e, &mut memory, 0x5a, true));
        assert_eq!(memory[9], 0x5a);
        start(&mut e, &mut memory);
        send(&mut e, &mut memory, 9 | 0x80, true);
        assert_eq!(receive(&mut e, &mut memory, true, false), 0x5a);
    }
}
