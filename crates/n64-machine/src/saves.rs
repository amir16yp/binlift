//! FlashRAM, which some cartridges save to, and the Controller Pak, a memory
//! card that plugs into a controller.

const FLASH: usize = 0x2_0000;
/// What one program command writes, and what one erase command clears.
const PAGE: usize = 128;
const SECTOR: usize = 128 * PAGE;
/// Identifies the memory as flash, and as an MX29L1100.
const TYPE: u32 = 0x1111_8000;
const MAKER: u32 = 0x00c2_001e;

pub const PAK: usize = 0x8000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Array,
    Status,
    /// Transfers fill the page buffer.
    Load,
}

/// What the next execute command erases.
#[derive(Clone, Copy)]
enum Erase {
    Nothing,
    Sector(usize),
    Chip,
}

pub struct Flash {
    pub data: Box<[u8]>,
    /// Whether the program has spoken to the memory. A cartridge's header does
    /// not say which kind of memory it has; only programs for flash write
    /// commands to it.
    pub present: bool,
    mode: Mode,
    erase: Erase,
    buffer: [u8; PAGE],
    status: u8,
}

impl Flash {
    pub fn new() -> Flash {
        Flash {
            data: vec![0xff; FLASH].into(),
            present: false,
            mode: Mode::Array,
            erase: Erase::Nothing,
            buffer: [0xff; PAGE],
            status: 0,
        }
    }

    /// A write to the command register. Says whether the contents changed.
    pub fn command(&mut self, v: u32) -> bool {
        self.present = true;
        let page = (v & 0xffff) as usize % (FLASH / PAGE);
        match v >> 24 {
            0x4b => self.erase = Erase::Sector(page * PAGE / SECTOR * SECTOR),
            0x78 => {}
            0x3c => self.erase = Erase::Chip,
            0xd2 => {
                let range = match std::mem::replace(&mut self.erase, Erase::Nothing) {
                    Erase::Nothing => return false,
                    Erase::Sector(at) => at..at + SECTOR,
                    Erase::Chip => 0..FLASH,
                };
                self.data[range].fill(0xff);
                (self.status, self.mode) = (0x08, Mode::Status);
                return true;
            }
            0xb4 => self.mode = Mode::Load,
            0xa5 => {
                // Programming can only clear bits.
                for (to, from) in self.data[page * PAGE..][..PAGE].iter_mut().zip(self.buffer) {
                    *to &= from;
                }
                (self.status, self.mode) = (0x04, Mode::Status);
                return true;
            }
            0xe1 => self.mode = Mode::Status,
            0xf0 => self.mode = Mode::Array,
            _ => {}
        }
        false
    }

    /// A word of the status and identification registers.
    pub fn register(&self, at: u32) -> u32 {
        if at & 4 == 0 {
            TYPE | self.status as u32
        } else {
            MAKER
        }
    }

    /// Byte `n` of a transfer to RAM that starts at `from`.
    pub fn read(&self, from: u32, n: u32) -> u8 {
        if self.mode == Mode::Status {
            let at = (from + n) & 7;
            return self.register(at).to_be_bytes()[at as usize & 3];
        }
        // This memory counts its addresses in words of 16 bits.
        self.data[((from & 0xffff) as usize * 2 + n as usize) % FLASH]
    }

    /// Byte `n` of a transfer from RAM.
    pub fn write(&mut self, n: u32, v: u8) {
        if self.mode == Mode::Load {
            self.buffer[n as usize % PAGE] = v;
        }
    }
}

/// The check byte that goes with 32 bytes of a pak.
pub fn data_crc(data: &[u8]) -> u8 {
    let mut crc = 0u8;
    // The data is followed by eight zeroes.
    for byte in data.iter().copied().chain([0]) {
        for bit in (0..8).rev() {
            let tap = if crc & 0x80 != 0 { 0x85 } else { 0 };
            crc = (crc << 1 | (byte >> bit & 1)) ^ tap;
        }
    }
    crc
}

/// A pak as the console formats it, with no notes on it.
pub fn formatted_pak() -> Box<[u8]> {
    let mut pak: Box<[u8]> = vec![0; PAK].into();
    // The identification: a serial number, the device, one bank, and two sums.
    let mut id = [0u8; 32];
    id[25] = 1;
    id[26] = 1;
    let sum = id[..28].chunks(2).fold(0u16, |s, w| s.wrapping_add(u16::from_be_bytes([w[0], w[1]])));
    id[28..30].copy_from_slice(&sum.to_be_bytes());
    id[30..32].copy_from_slice(&0xfff2u16.wrapping_sub(sum).to_be_bytes());
    for at in [0x20, 0x60, 0x80, 0xc0] {
        pak[at..at + 32].copy_from_slice(&id);
    }
    // The table of pages and its copy: all but the first five are free.
    let mut table = [0u8; 256];
    table[10..].chunks_mut(2).for_each(|entry| entry[1] = 3);
    table[1] = table[10..].iter().fold(0u8, |s, &b| s.wrapping_add(b));
    pak[0x100..0x200].copy_from_slice(&table);
    pak[0x200..0x300].copy_from_slice(&table);
    pak
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flash_commands() {
        let mut f = Flash::new();
        f.command(0xe100_0000);
        assert_eq!((f.register(0), f.register(4)), (TYPE, MAKER));
        assert_eq!(f.read(0x0800_0000, 4), MAKER.to_be_bytes()[0]);

        f.command(0xb400_0000);
        (0..PAGE as u32).for_each(|n| f.write(n, n as u8));
        assert!(f.command(0xa500_0081));
        assert_eq!(f.register(0) & 0xff, 0x04);
        f.command(0xf000_0000);
        // Page 129, at half its offset.
        assert_eq!(f.read(0x0800_0000 + 129 * 64, 5), 5);

        f.command(0x4b00_0081);
        f.command(0x7800_0000);
        assert!(f.command(0xd200_0000));
        assert_eq!(f.register(0) & 0xff, 0x08);
        assert!(f.data.iter().all(|&b| b == 0xff));
    }

    #[test]
    fn pak_is_formatted() {
        let pak = formatted_pak();
        let word = |at: usize| u16::from_be_bytes([pak[at], pak[at + 1]]);
        let sum = (0..14).fold(0u16, |s, n| s.wrapping_add(word(0x20 + 2 * n)));
        assert_eq!((word(0x3c), word(0x3e)), (sum, 0xfff2 - sum));
        // 123 free pages, whose entries add up to 3 each.
        assert_eq!(pak[0x101], (123 * 3) as u8);
        assert_eq!(data_crc(&[0; 32]), 0);
    }
}
