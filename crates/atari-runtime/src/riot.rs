//! The 6532: RAM, a timer, and the ports with joystick and console switches.

use lift_runtime::{Button, Input, Inputs};

pub struct Riot {
    pub ram: [u8; 128],
    /// Output latches and direction bits (1 = output) of both ports.
    out: [u8; 2],
    ddr: [u8; 2],
    /// Levels on the pins; pressed is low.
    pins: [u8; 2],
    timer: u8,
    /// Logarithm of the cycles per timer step.
    shift: u32,
    set_at: u64,
    /// The interrupt flag was cleared at this time.
    cleared_at: u64,
}

impl Riot {
    pub fn new() -> Riot {
        Riot {
            ram: [0; 128],
            out: [0; 2],
            ddr: [0; 2],
            pins: [0xff, 0x3f],
            timer: 0xff,
            shift: 10,
            set_at: 0,
            cleared_at: 0,
        }
    }

    /// Both joysticks, and the console's switches, which player 1 operates.
    /// `pause` is the 7800's button; the 2600 has the colour switch there.
    pub fn set_input(&mut self, inputs: &Inputs, pause: Option<Button>) {
        let stick = |i: Input| {
            [Button::Up, Button::Down, Button::Left, Button::Right]
                .into_iter()
                .enumerate()
                .fold(0, |v, (n, b)| v | (i.held(b) as u8) << n)
        };
        let sticks = stick(inputs[0]) << 4 | stick(inputs[1]);
        let held = |b| inputs[0].held(b) as u8;
        let switches = held(Button::Start) | held(Button::Select) << 1 | pause.map_or(0, held) << 3;
        self.pins = [!sticks, 0x3f & !switches];
    }

    pub fn read(&mut self, a: u16, now: u64) -> u8 {
        if a & 4 == 0 {
            let port = (a >> 1 & 1) as usize;
            return if a & 1 != 0 {
                self.ddr[port]
            } else {
                self.out[port] & self.ddr[port] | self.pins[port] & !self.ddr[port]
            };
        }
        let passed = now.saturating_sub(1).saturating_sub(self.set_at);
        let end = ((self.timer as u64) << self.shift) + 1;
        if a & 1 != 0 {
            let expired = self.set_at + end;
            return if now >= expired && self.cleared_at < expired { 0x80 } else { 0 };
        }
        self.cleared_at = now;
        let steps = (passed >> self.shift) + 1;
        if steps <= self.timer as u64 {
            self.timer - steps as u8
        } else {
            // Past zero it counts single cycles.
            ((self.timer as u64) << self.shift).wrapping_sub(passed).wrapping_sub(1) as u8
        }
    }

    pub fn write(&mut self, a: u16, v: u8, now: u64) {
        if a & 0x14 == 0x14 {
            self.timer = v;
            self.shift = [0, 3, 6, 10][(a & 3) as usize];
            self.set_at = now;
            self.cleared_at = now;
        } else if a & 4 == 0 {
            let port = (a >> 1 & 1) as usize;
            if a & 1 != 0 {
                self.ddr[port] = v;
            } else {
                self.out[port] = v;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer() {
        let mut r = Riot::new();
        r.write(0x296, 10, 100); // TIM64T
        assert_eq!(r.read(0x284, 104), 9);
        assert_eq!(r.read(0x284, 100 + 64), 9);
        assert_eq!(r.read(0x284, 100 + 65), 8);
        assert_eq!(r.read(0x284, 100 + 64 * 10), 0);
        assert_eq!(r.read(0x285, 100 + 64 * 10), 0);
        assert_eq!(r.read(0x284, 100 + 64 * 10 + 1), 0xff);
        r.write(0x296, 1, 1000);
        assert_eq!(r.read(0x285, 1100), 0x80);
    }

    #[test]
    fn ports() {
        let mut r = Riot::new();
        let mut i = Inputs::default();
        i[0].press(Button::Left);
        i[0].press(Button::Start);
        i[1].press(Button::Right);
        i[1].press(Button::Up);
        r.set_input(&i, None);
        assert_eq!(r.read(0x280, 0), 0xb6);
        assert_eq!(r.read(0x282, 0), 0x3e);
        r.write(0x281, 0xf0, 0);
        r.write(0x280, 0x5a, 0);
        assert_eq!(r.read(0x280, 0), 0x56);
    }
}
