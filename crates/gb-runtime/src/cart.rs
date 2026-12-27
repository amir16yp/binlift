//! The cartridge: ROM, bank controller, RAM and clock.

use crate::boards::{Mbc6, Mbc7, Mmm01, Tama5};
use lift_gb::{offset, Header, Mapper, BANK};

/// Ticks of the machine per second.
pub const CLOCK: u64 = 4_194_304;

/// The clock of an MBC3 cartridge. It runs on emulated time, so that runs can
/// be repeated, and catches up with real time between them.
#[derive(Default)]
struct Rtc {
    /// Seconds it showed at tick `since`.
    seconds: u64,
    since: u64,
    halted: bool,
    carry: bool,
    latched: [u8; 5],
}

/// Days after which the day counter overflows.
const DAYS: u64 = 512 * 86_400;

impl Rtc {
    fn read(&mut self, now: u64) -> u64 {
        if !self.halted {
            let passed = now.saturating_sub(self.since) / CLOCK;
            self.seconds += passed;
            self.since += passed * CLOCK;
        }
        self.carry |= self.seconds >= DAYS;
        self.seconds %= DAYS;
        self.seconds
    }

    fn registers(&mut self, now: u64) -> [u8; 5] {
        let s = self.read(now);
        let day = s / 86_400;
        let high = (day >> 8) as u8 & 1 | (self.halted as u8) << 6 | (self.carry as u8) << 7;
        [(s % 60) as u8, (s / 60 % 60) as u8, (s / 3600 % 24) as u8, day as u8, high]
    }

    fn write(&mut self, register: usize, v: u8, now: u64) {
        let mut r = self.registers(now).map(u64::from);
        r[register] = v as u64;
        self.halted = r[4] & 0x40 != 0;
        self.carry = r[4] & 0x80 != 0;
        self.seconds = r[0] + 60 * r[1] + 3600 * r[2] + 86_400 * (r[3] | (r[4] & 1) << 8);
        // Writing the seconds also starts the current one over.
        if register == 0 || !self.halted {
            self.since = now;
        }
    }
}

fn unix_time() -> u64 {
    lift_runtime::system::unix_time()
}

/// Bytes the clock adds to the save file: what it shows, when that was, and
/// whether it is stopped.
const CLOCK_SAVE: usize = 17;

pub struct Cart {
    rom: Vec<u8>,
    pub header: Header,
    ram: Vec<u8>,
    ram_on: bool,
    /// The bank registers.
    low: u16,
    high: u8,
    mode: bool,
    mmm01: Mmm01,
    mbc6: Mbc6,
    mbc7: Mbc7,
    tama5: Tama5,
    rtc: Rtc,
    latch: u8,
    written: bool,
    /// The save file as it would be written now.
    save: Vec<u8>,
}

impl Cart {
    pub fn new(data: &[(u64, &[u8])], saved: Option<Vec<u8>>) -> Result<Cart, String> {
        let mut rom = Vec::new();
        for (addr, bytes) in data {
            if let Some(at) = offset(*addr) {
                if rom.len() < at + bytes.len() {
                    rom.resize(at + bytes.len(), 0);
                }
                rom[at..at + bytes.len()].copy_from_slice(bytes);
            }
        }
        let header = Header::parse(&rom).ok_or("the program holds no Game Boy cartridge")??;
        let mut ram = vec![0; header.ram_len];
        let mut rtc = Rtc::default();
        if let Some(saved) = saved {
            let n = saved.len().min(ram.len());
            ram[..n].copy_from_slice(&saved[..n]);
            if let Some(clock) = saved.get(ram.len()..ram.len() + CLOCK_SAVE).filter(|_| header.clock) {
                let number = |at: usize| u64::from_le_bytes(clock[at..at + 8].try_into().unwrap());
                rtc.seconds = number(0);
                rtc.halted = clock[16] != 0;
                if !rtc.halted {
                    rtc.seconds += unix_time().saturating_sub(number(8));
                }
            }
        }
        Ok(Cart {
            rom,
            header,
            ram,
            ram_on: false,
            low: (header.mapper != Mapper::WisdomTree) as u16,
            high: 0,
            mode: false,
            mmm01: Mmm01::default(),
            mbc6: Mbc6::default(),
            mbc7: Mbc7::new(),
            tama5: Tama5::default(),
            rtc,
            latch: 0xff,
            written: false,
            save: vec![],
        })
    }

    fn banks(&self) -> usize {
        self.rom.len() / BANK
    }

    /// The bank at an address below `$8000`.
    pub fn bank(&self, a: u16) -> usize {
        let high = a >= 0x4000;
        let n = match self.header.mapper {
            Mapper::None => high as usize,
            Mapper::Mmm01 => self.mmm01.bank(high, self.banks()),
            Mapper::Tama5 if high => self.tama5.rom_bank(),
            // Lifted code fits when the two halves are a bank in order.
            Mapper::Mbc6 if high => {
                let [a, b] = self.mbc6.rom;
                return if self.mbc6.flash == [false; 2] && a % 2 == 0 && b == a + 1 {
                    a as usize / 2 % self.banks()
                } else {
                    0x7fff
                };
            }
            // Two bits pick the game, four a bank of it.
            Mapper::Mbc1Multi => {
                let game = (self.high as usize) << 4;
                if high {
                    game | self.low as usize & 15
                } else if self.mode {
                    game
                } else {
                    0
                }
            }
            Mapper::WisdomTree => self.low as usize * 2 + high as usize,
            Mapper::Mbc1 => {
                if high {
                    (self.high as usize) << 5 | self.low as usize
                } else if self.mode {
                    (self.high as usize) << 5
                } else {
                    0
                }
            }
            _ if high => self.low as usize,
            _ => 0,
        };
        n % self.banks()
    }

    pub fn rom(&self, a: u16) -> u8 {
        if self.header.mapper == Mapper::Mbc6 && a >= 0x4000 {
            let half = (a >> 13 & 1) as usize;
            if self.mbc6.flash[half] {
                return 0xff;
            }
            return self.rom[(self.mbc6.rom[half] as usize * 0x2000 + (a as usize & 0x1fff)) % self.rom.len()];
        }
        self.rom[self.bank(a) * BANK + (a as usize & (BANK - 1))]
    }

    /// The d-pad, which tilts the cartridges that can tell.
    pub fn tilt(&mut self, pad: u8) {
        self.mbc7.tilt = pad;
    }

    /// A write below `$8000`.
    pub fn control(&mut self, a: u16, v: u8, now: u64) {
        match self.header.mapper {
            Mapper::None | Mapper::Tama5 => {}
            Mapper::Mmm01 => {
                if a < 0x2000 {
                    self.ram_on = v & 0x0f == 0x0a;
                }
                self.mmm01.write(a, v);
            }
            Mapper::Mbc6 => {
                self.mbc6.write(a, v);
                self.ram_on = self.mbc6.ram_on;
            }
            Mapper::Mbc7 => {
                self.mbc7.enable(a, v);
                if a >> 13 == 1 {
                    self.low = v as u16 & 0x7f;
                }
            }
            Mapper::WisdomTree => {
                if a < 0x4000 {
                    self.low = a & 0xff;
                }
            }
            // These keep in `latch` what $A000 reaches instead of RAM.
            Mapper::HuC1 | Mapper::HuC3 => match a >> 13 {
                0 => {
                    self.latch = v & 0x0f;
                    self.ram_on = true;
                }
                1 => self.low = (v as u16 & if self.header.mapper == Mapper::HuC1 { 0x3f } else { 0x7f }).max(1),
                2 => self.high = v & 3,
                _ => {}
            },
            Mapper::Camera => match a >> 13 {
                0 => self.ram_on = v & 0x0f == 0x0a,
                1 => self.low = v as u16 & 0x3f,
                2 => self.high = v & 0x1f,
                _ => {}
            },
            Mapper::Mbc1 | Mapper::Mbc1Multi => match a >> 13 {
                0 => self.ram_on = v & 0x0f == 0x0a,
                1 => self.low = (v as u16 & 0x1f).max(1),
                2 => self.high = v & 3,
                _ => self.mode = v & 1 != 0,
            },
            Mapper::Mbc2 => {
                if a < 0x4000 {
                    if a & 0x100 != 0 {
                        self.low = (v as u16 & 0x0f).max(1);
                    } else {
                        self.ram_on = v & 0x0f == 0x0a;
                    }
                }
            }
            Mapper::Mbc3 => match a >> 13 {
                0 => self.ram_on = v & 0x0f == 0x0a,
                // The large variant has 256 banks.
                1 => self.low = (v as u16 & if self.banks() > 128 { 0xff } else { 0x7f }).max(1),
                2 => self.high = v,
                _ => {
                    if self.latch == 0 && v == 1 {
                        self.rtc.latched = self.rtc.registers(now);
                    }
                    self.latch = v;
                }
            },
            Mapper::Mbc5 => match a >> 12 {
                0 | 1 => self.ram_on = v & 0x0f == 0x0a,
                2 => self.low = self.low & 0x100 | v as u16,
                3 => self.low = self.low & 0xff | (v as u16 & 1) << 8,
                4 | 5 => self.high = v & if self.header.rumble { 7 } else { 15 },
                _ => {}
            },
        }
    }

    /// The clock register that is selected instead of RAM.
    fn clock_register(&self) -> Option<usize> {
        (self.header.clock && (8..=12).contains(&self.high)).then(|| self.high as usize - 8)
    }

    fn ram_at(&self, a: u16) -> Option<usize> {
        if self.ram.is_empty() {
            return None;
        }
        if self.header.mapper == Mapper::Mbc6 {
            return Some(self.mbc6.ram_at(a) % self.ram.len());
        }
        let bank = match self.header.mapper {
            Mapper::Mmm01 => self.mmm01.ram_bank(),
            Mapper::Mbc1 if self.mode => self.high as usize,
            Mapper::Mbc3 | Mapper::Mbc5 | Mapper::HuC1 | Mapper::HuC3 | Mapper::Camera => self.high as usize,
            _ => 0,
        };
        Some((bank * 0x2000 + (a as usize & 0x1fff)) % self.ram.len())
    }

    /// A read from `$A000..$C000`.
    pub fn read_ram(&self, a: u16) -> u8 {
        match (self.header.mapper, self.latch) {
            // The infrared port sees no light.
            (Mapper::HuC1 | Mapper::HuC3, 0x0e) => return 0xc0,
            // The clock of the HuC3 is not there, but never busy.
            (Mapper::HuC3, 0x0c) => return 0x80,
            (Mapper::HuC3, 0x0d) => return 0x81,
            // The registers of the camera: no picture is ever being taken.
            _ if self.header.mapper == Mapper::Camera && self.high >= 0x10 => return 0,
            _ => {}
        }
        match self.header.mapper {
            Mapper::Mbc7 => return self.mbc7.read(a),
            Mapper::Tama5 => return self.tama5.read(a),
            _ => {}
        }
        // Its RAM can be read at any time.
        if self.header.mapper == Mapper::Camera {
            return self.ram_at(a).map_or(0xff, |at| self.ram[at]);
        }
        if !self.ram_on && self.header.mapper != Mapper::None {
            return 0xff;
        }
        if let Some(r) = self.clock_register() {
            return self.rtc.latched[r];
        }
        match self.ram_at(a) {
            Some(at) if self.header.mapper == Mapper::Mbc2 => self.ram[at] | 0xf0,
            Some(at) => self.ram[at],
            None => 0xff,
        }
    }

    pub fn write_ram(&mut self, a: u16, v: u8, now: u64) {
        match self.header.mapper {
            Mapper::HuC1 if self.latch == 0x0e => return,
            // Only mode $A writes; the others read or talk to other parts.
            Mapper::HuC3 if self.latch != 0x0a => return,
            Mapper::Camera if self.high >= 0x10 => return,
            Mapper::Mbc7 => {
                self.written |= self.mbc7.write(a, v, &mut self.ram);
                return;
            }
            Mapper::Tama5 => {
                self.written |= self.tama5.write(a, v, &mut self.ram);
                return;
            }
            _ => {}
        }
        if !self.ram_on && self.header.mapper != Mapper::None {
            return;
        }
        if let Some(r) = self.clock_register() {
            self.rtc.write(r, v, now);
        } else if let Some(at) = self.ram_at(a) {
            self.ram[at] = v;
        } else {
            return;
        }
        self.written = true;
    }

    /// The contents of the save file, if there is anything to keep.
    pub fn save_data(&mut self, now: u64) -> Option<&[u8]> {
        if !self.header.battery || !(self.written || self.header.clock) {
            return None;
        }
        self.save.clone_from(&self.ram);
        if self.header.clock {
            self.save.extend(self.rtc.read(now).to_le_bytes());
            self.save.extend(unix_time().to_le_bytes());
            self.save.push(self.rtc.halted as u8);
        }
        Some(&self.save)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cart(kind: u8, banks: usize, ram: u8, saved: Option<Vec<u8>>) -> Cart {
        let mut rom = vec![0; banks * BANK];
        for (n, bank) in rom.chunks_mut(BANK).enumerate() {
            bank[0] = n as u8;
            bank[1] = (n >> 8) as u8;
        }
        rom[0x104..0x10c].copy_from_slice(&lift_gb::LOGO);
        (rom[0x147], rom[0x149]) = (kind, ram);
        Cart::new(&[(0, &rom[..BANK]), (0x1_4000, &rom[BANK..])], saved).unwrap()
    }

    fn high_bank(c: &Cart) -> usize {
        c.rom(0x4000) as usize | (c.rom(0x4001) as usize) << 8
    }

    #[test]
    fn mbc1() {
        let mut c = cart(3, 128, 3, None);
        assert_eq!(high_bank(&c), 1);
        c.control(0x2000, 0, 0);
        assert_eq!(high_bank(&c), 1, "bank 0 cannot be selected");
        c.control(0x2000, 0x12, 0);
        c.control(0x4000, 2, 0);
        assert_eq!((high_bank(&c), c.rom(0)), (0x52, 0));
        assert_eq!(c.read_ram(0xa000), 0xff, "RAM is off");
        c.control(0x0000, 0x0a, 0);
        c.control(0x6000, 1, 0);
        c.write_ram(0xa000, 7, 0);
        assert_eq!((c.rom(0), c.read_ram(0xa000)), (0x40, 7));
        assert_eq!(c.save_data(0).unwrap()[2 * 0x2000], 7);
    }

    #[test]
    fn mbc2_and_mbc5() {
        let mut c = cart(6, 16, 0, None);
        c.control(0x0100, 5, 0);
        c.control(0x0000, 0x0a, 0);
        c.write_ram(0xa200, 0x3c, 0);
        assert_eq!((high_bank(&c), c.read_ram(0xa000)), (5, 0xfc), "nibbles, mirrored");

        let mut c = cart(0x1b, 512, 4, None);
        c.control(0x2000, 0, 0);
        assert_eq!(high_bank(&c), 0, "bank 0 can be selected here");
        c.control(0x2000, 3, 0);
        c.control(0x3000, 1, 0);
        assert_eq!(high_bank(&c), 0x103);
    }

    #[test]
    fn other_boards() {
        let mut c = cart(0, 8, 0, None);
        assert_eq!((c.rom(0), high_bank(&c)), (0, 1));
        c.control(0x0002, 0, 0);
        assert_eq!((c.rom(0), high_bank(&c)), (4, 5), "all 32K move");

        let mut c = cart(0xff, 64, 3, None);
        c.control(0x2000, 33, 0);
        c.control(0x4000, 2, 0);
        c.control(0x0000, 0x0a, 0);
        c.write_ram(0xa000, 9, 0);
        assert_eq!((high_bank(&c), c.read_ram(0xa000)), (33, 9));
        c.control(0x0000, 0x0e, 0);
        assert_eq!(c.read_ram(0xa000), 0xc0, "infrared instead of RAM");
    }

    #[test]
    fn rare_controllers() {
        // MBC6: halves of 8K, liftable when they are a bank in order.
        let mut c = cart(0x20, 8, 3, None);
        c.control(0x2000, 6, 0);
        c.control(0x3000, 7, 0);
        assert_eq!((c.bank(0x4000), c.rom(0x4000), c.rom(0x6000)), (3, 3, 0));
        c.control(0x3000, 2, 0);
        assert_eq!((c.bank(0x6000), c.rom(0x6000)), (0x7fff, 1));
        c.control(0x2800, 8, 0);
        assert_eq!(c.rom(0x4000), 0xff, "flash");

        // MBC7: allow writing, write a word, read it back.
        let mut c = cart(0x22, 8, 0, None);
        c.control(0x0000, 0x0a, 0);
        c.control(0x4000, 0x40, 0);
        let clock = |c: &mut Cart, bit: u32| {
            for lines in [0x80, 0xc0] {
                c.write_ram(0xa080, lines | (bit as u8) << 1, 0);
            }
            c.read_ram(0xa080) & 1
        };
        let send = |c: &mut Cart, v: u32, bits: u32| {
            c.write_ram(0xa080, 0, 0);
            (0..bits).rev().for_each(|n| {
                clock(c, v >> n & 1);
            });
        };
        send(&mut c, 0b100_1100_0000, 11);
        send(&mut c, 0b101_0000_0101 << 16 | 0xbeef, 27);
        send(&mut c, 0b110_0000_0101, 11);
        assert_eq!((0..16).fold(0, |v, _| v << 1 | clock(&mut c, 0) as u32), 0xbeef);
        c.tilt(2);
        c.write_ram(0xa000, 0x55, 0);
        c.write_ram(0xa010, 0xaa, 0);
        assert_eq!((c.read_ram(0xa020), c.read_ram(0xa030)), (0x40, 0x82), "tilted left");

        // TAMA5: a byte into its memory and back.
        let mut c = cart(0xfd, 32, 0, None);
        let set = |c: &mut Cart, r: u8, v: u8| {
            c.write_ram(0xa001, r, 0);
            c.write_ram(0xa000, v, 0);
        };
        for (r, v) in [(0, 3), (1, 1), (4, 0xa), (5, 0x5), (6, 0), (7, 9), (6, 2), (7, 9)] {
            set(&mut c, r, v);
        }
        assert_eq!(c.bank(0x4000), 0x13);
        c.write_ram(0xa001, 0x0d, 0);
        assert_eq!(c.read_ram(0xa000), 0xf5);
    }

    #[test]
    fn menus_of_collections() {
        let mut rom = vec![0; 8 * BANK];
        for (n, bank) in rom.chunks_mut(BANK).enumerate() {
            bank[0] = n as u8;
        }
        for at in [0, 6 * BANK] {
            rom[at + 0x104..at + 0x10c].copy_from_slice(&lift_gb::LOGO);
        }
        rom[6 * BANK + 0x147] = 0x0b;
        let mut c = Cart::new(&[(0, &rom[..BANK]), (0x1_4000, &rom[BANK..])], None).unwrap();
        assert_eq!((c.rom(0), c.rom(0x4000)), (6, 7), "the menu");
        // Confine it to 64K at bank 0, and start the game.
        c.control(0x2000, 0, 0);
        c.control(0x6000, 0x1c << 1, 0);
        c.control(0x0000, 0x40, 0);
        assert_eq!((c.rom(0), c.rom(0x4000)), (0, 1));
        c.control(0x2000, 0x1f, 0);
        assert_eq!(c.rom(0x4000), 3, "only two bits of the bank are left");
    }

    #[test]
    fn clock() {
        let mut c = cart(0x10, 4, 3, None);
        c.control(0x0000, 0x0a, 0);
        let read = |c: &mut Cart, r: u8, now| {
            c.control(0x4000, r, now);
            c.control(0x6000, 0, now);
            c.control(0x6000, 1, now);
            c.read_ram(0xa000)
        };
        let now = (86_400 + 3723) * CLOCK;
        assert_eq!([8, 9, 10, 11].map(|r| read(&mut c, r, now)), [3, 2, 1, 1]);
        c.control(0x4000, 8, now);
        c.write_ram(0xa000, 30, now);
        assert_eq!(read(&mut c, 8, now + 5 * CLOCK), 35);
        let saved = c.save_data(now + 5 * CLOCK).unwrap().to_vec();
        assert_eq!(saved.len(), 0x8000 + CLOCK_SAVE);
        let mut c = cart(0x10, 4, 3, Some(saved));
        c.control(0x0000, 0x0a, 0);
        assert!((35..38).contains(&read(&mut c, 8, 0)));
    }
}
