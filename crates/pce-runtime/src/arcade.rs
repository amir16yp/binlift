//! The Arcade Card: 2M of memory behind four ports, which step through it.

const SIZE: usize = 0x20_0000;

#[derive(Clone, Copy, Default)]
struct Port {
    base: u32,
    offset: u16,
    step: u16,
    control: u8,
}

// Bits of the control register.
const STEP: u8 = 1;
const USE_OFFSET: u8 = 2;
const NEGATIVE: u8 = 8;
const STEP_BASE: u8 = 0x10;

impl Port {
    fn moved(&self) -> u32 {
        let sign = if self.control & NEGATIVE != 0 { 0xff_0000 } else { 0 };
        self.base.wrapping_add(self.offset as u32 + sign) & 0xff_ffff
    }

    /// The address for an access. The port then moves on.
    fn next(&mut self) -> usize {
        let at = if self.control & USE_OFFSET != 0 { self.moved() } else { self.base };
        if self.control & STEP != 0 {
            if self.control & STEP_BASE != 0 {
                self.base = (self.base + self.step as u32) & 0xff_ffff;
            } else {
                self.offset = self.offset.wrapping_add(self.step);
            }
        }
        at as usize % SIZE
    }

    /// Add the offset to the base for good, if the program chose this register
    /// to do that.
    fn trigger(&mut self, which: u8) {
        if self.control >> 5 & 3 == which {
            self.base = self.moved();
        }
    }
}

pub struct ArcadeCard {
    memory: Vec<u8>,
    ports: [Port; 4],
    shifter: u32,
    shift: u8,
    rotate: u8,
}

fn set_byte(v: u32, n: u16, byte: u8) -> u32 {
    let mut b = v.to_le_bytes();
    b[n as usize] = byte;
    u32::from_le_bytes(b)
}

impl ArcadeCard {
    pub fn new() -> ArcadeCard {
        ArcadeCard { memory: vec![0; SIZE], ports: Default::default(), shifter: 0, shift: 0, rotate: 0 }
    }

    pub fn load(&mut self, port: usize) -> u8 {
        self.memory[self.ports[port].next()]
    }

    pub fn store(&mut self, port: usize, v: u8) {
        self.memory[self.ports[port].next()] = v;
    }

    /// Registers, by the lower half of their address.
    pub fn read(&mut self, a: u16) -> u8 {
        if a & 0x80 == 0 {
            let n = a as usize >> 4 & 3;
            let p = &self.ports[n];
            return match a & 15 {
                0 | 1 => self.load(n),
                r @ 2..=4 => p.base.to_le_bytes()[r as usize - 2],
                r @ (5 | 6) => p.offset.to_le_bytes()[r as usize - 5],
                r @ (7 | 8) => p.step.to_le_bytes()[r as usize - 7],
                9 => p.control,
                _ => 0,
            };
        }
        match a & 0xff {
            r @ 0xe0..=0xe3 => self.shifter.to_le_bytes()[r as usize & 3],
            0xe4 => self.shift,
            0xe5 => self.rotate,
            0xfe => 0x10,
            0xff => 0x51,
            _ => 0,
        }
    }

    pub fn write(&mut self, a: u16, v: u8) {
        if a & 0x80 == 0 {
            let n = a as usize >> 4 & 3;
            let p = &mut self.ports[n];
            match a & 15 {
                0 | 1 => self.store(n, v),
                r @ 2..=4 => p.base = set_byte(p.base, r - 2, v),
                r @ (5 | 6) => {
                    p.offset = set_byte(p.offset as u32, r - 5, v) as u16;
                    p.trigger(r as u8 - 4);
                }
                r @ (7 | 8) => p.step = set_byte(p.step as u32, r - 7, v) as u16,
                9 => p.control = v & 0x7f,
                10 => p.trigger(3),
                _ => {}
            }
            return;
        }
        // Counts from 8 up go the other way.
        let v4 = v as u32 & 15;
        match a & 0xff {
            r @ 0xe0..=0xe3 => self.shifter = set_byte(self.shifter, r & 3, v),
            0xe4 => {
                self.shift = v4 as u8;
                self.shifter = if v4 < 8 { self.shifter << v4 } else { self.shifter >> (16 - v4) };
            }
            0xe5 => {
                self.rotate = v4 as u8;
                self.shifter = if v4 < 8 { self.shifter.rotate_left(v4) } else { self.shifter.rotate_right(16 - v4) };
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ports_and_shifter() {
        let mut c = ArcadeCard::new();
        // Port 1 at $012340, in steps of 2.
        for (r, v) in [(2, 0x40), (3, 0x23), (4, 1), (7, 2), (9, STEP | STEP_BASE)] {
            c.write(0x10 + r, v);
        }
        c.store(1, 0xaa);
        c.write(0x10, 0xbb);
        assert_eq!((c.memory[0x12340], c.memory[0x12342], c.read(0x12)), (0xaa, 0xbb, 0x44));
        // With an offset of -2 that is then made permanent.
        c.write(0x19, USE_OFFSET | NEGATIVE | 0x40);
        c.write(0x15, 0xfe);
        c.write(0x16, 0xff);
        assert_eq!((c.read(0x12), c.read(0x13)), (0x42, 0x23));
        c.write(0x15, 0);
        c.write(0x19, 0);
        assert_eq!(c.load(1), 0xbb);
        (0..4).for_each(|n| c.write(0xe0 + n, 0x11 << n));
        c.write(0xe4, 4);
        assert_eq!(c.shifter, 0x8442_2110);
        c.write(0xe5, 12);
        assert_eq!((c.shifter, c.read(0xe5)), (0x0844_2211, 12));
        assert_eq!([0xfe, 0xff].map(|r| c.read(r)), [0x10, 0x51]);
    }
}
