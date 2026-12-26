//! The serial port, ComLynx. All consoles share one wire, so each also receives
//! what it sends itself.

use mos6502_machine::Cable;

/// A start bit, eight of data, one for parity, and a stop bit.
const BITS: u32 = 11;
/// Steps of timer 4 for each.
const STEPS: u32 = 8;
/// Instead of data: the line was held for longer than that.
const BREAK: u16 = 0x8000;

// Bits of the control register, when it is written to.
const SEND_IRQ: u8 = 0x80;
const RECEIVE_IRQ: u8 = 0x40;
const PARITY: u8 = 0x10;
const CLEAR_ERRORS: u8 = 8;
const SEND_BREAK: u8 = 2;
const EVEN: u8 = 1;

#[derive(Default)]
pub struct Uart {
    control: u8,
    /// Waits until the one before has been sent.
    waiting: Option<u16>,
    /// Being sent, and for how many more steps.
    sending: Option<(u16, u32)>,
    received: u16,
    ready: bool,
    overrun: bool,
    pub cable: Option<Cable>,
}

impl Uart {
    /// Whether anything depends on timer 4.
    pub fn busy(&self) -> bool {
        self.waiting.is_some() || self.sending.is_some() || self.control & SEND_BREAK != 0
    }

    pub fn irq(&self) -> bool {
        self.control & SEND_IRQ != 0 && self.waiting.is_none() || self.control & RECEIVE_IRQ != 0 && self.ready
    }

    /// Timer 4 reached its end, as it does every `period` ticks.
    pub fn step(&mut self, at: u64, period: u64) {
        match &mut self.sending {
            Some((_, left)) if *left > 1 => *left -= 1,
            Some((v, _)) => {
                let v = *v;
                self.sending = None;
                self.receive(v);
            }
            None => {}
        }
        if self.sending.is_none() {
            let broken = (self.control & SEND_BREAK != 0).then_some(BREAK);
            if let Some(v) = broken.or_else(|| self.waiting.take()) {
                self.sending = Some((v, BITS * STEPS));
                if let Some(c) = &mut self.cable {
                    c.send(at + (BITS * STEPS) as u64 * period, v);
                }
            }
        }
    }

    pub fn receive(&mut self, v: u16) {
        self.overrun |= self.ready;
        (self.received, self.ready) = (v, true);
    }

    fn parity(&self, v: u8) -> bool {
        let even = self.control & EVEN != 0;
        if self.control & PARITY != 0 {
            (v.count_ones() & 1 != 0) == even
        } else {
            // The program provides the bit.
            even
        }
    }

    pub fn write_data(&mut self, v: u8) {
        self.waiting = Some(v as u16 | (self.parity(v) as u16) << 8);
    }

    pub fn read_data(&mut self) -> u8 {
        self.ready = false;
        self.received as u8
    }

    pub fn write_control(&mut self, v: u8) {
        self.control = v;
        if v & CLEAR_ERRORS != 0 {
            self.overrun = false;
        }
    }

    pub fn read_control(&self) -> u8 {
        let ninth = self.received & 0x100 != 0;
        let wrong = self.control & PARITY != 0 && ninth != self.parity(self.received as u8);
        [
            (0x80, self.waiting.is_none()),
            (0x40, self.ready),
            (0x20, self.waiting.is_none() && self.sending.is_none()),
            (0x10, wrong && self.received & BREAK == 0),
            (8, self.overrun),
            (2, self.received & BREAK != 0),
            (1, ninth),
        ]
        .iter()
        .fold(0, |v, (bit, on)| if *on { v | bit } else { v })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hears_itself() {
        let mut u = Uart::default();
        u.write_control(SEND_IRQ | PARITY | EVEN);
        assert_eq!((u.read_control(), u.irq()), (0xa0, true));
        u.write_data(0x61);
        assert!(!u.irq() && u.busy());
        u.step(0, 32);
        u.write_data(0x62);
        assert_eq!(u.read_control() & 0xa0, 0, "one is being sent and one waits");
        (1..88).for_each(|_| u.step(0, 32));
        assert_eq!(u.read_control() & 0x40, 0);
        u.step(0, 32);
        assert_eq!(u.read_control(), 0xc1, "odd number of ones");
        (0..88).for_each(|_| u.step(0, 32));
        assert_eq!((u.read_control(), u.read_data()), (0xe9, 0x62), "too late for the first");
        u.write_control(RECEIVE_IRQ | CLEAR_ERRORS);
        assert_eq!((u.read_control() & 0x48, u.irq()), (0, false));
        assert!(!u.busy());
    }
}
