//! Memory cards: 128 KB in the layout of the console, so that the file can be
//! used by other programs, reached through the BIOS or the controller port.
//!
//! The first of 16 blocks is the directory, a frame of 128 bytes for each of
//! the other blocks.

pub const SIZE: usize = 0x2_0000;
pub const SECTOR: usize = 128;
pub const BLOCK: usize = 0x2000;
const BLOCKS: usize = 15;
/// The longest name of a file.
const NAME: usize = 20;

/// States of a directory frame. Free ones have `A` in the upper half.
const FIRST: u8 = 0x51;
const MIDDLE: u8 = 0x52;
const LAST: u8 = 0x53;
const FREE: u8 = 0xa0;

pub struct Card {
    pub data: Box<[u8]>,
    /// Changed since it was read.
    pub dirty: bool,
    /// Not written since it was put in, which the card says.
    fresh: bool,
    /// The exchange over the controller port: command, sector, sum and the
    /// data of a write.
    command: u8,
    sector: u16,
    sum: u8,
    buffer: [u8; SECTOR],
    last: u8,
}

impl Card {
    pub fn new(saved: Option<Vec<u8>>) -> Card {
        let mut card = Card {
            data: vec![0; SIZE].into(),
            dirty: false,
            fresh: true,
            command: 0,
            sector: 0,
            sum: 0,
            buffer: [0; SECTOR],
            last: 0,
        };
        match saved {
            Some(bytes) if bytes.len() == SIZE => card.data.copy_from_slice(&bytes),
            _ => card.clear(),
        }
        card
    }

    fn clear(&mut self) {
        self.data.fill(0);
        self.data[..2].copy_from_slice(b"MC");
        self.seal(0);
        for n in 0..BLOCKS {
            let frame = self.entry(n);
            frame[0] = FREE;
            frame[8..10].fill(0xff);
            self.seal(n + 1);
        }
        // The list of broken sectors, which is empty.
        for frame in 16..36 {
            self.data[frame * SECTOR..][..4].fill(0xff);
            self.data[frame * SECTOR + 8..][..2].fill(0xff);
            self.seal(frame);
        }
        self.data.copy_within(0..SECTOR, 63 * SECTOR);
    }

    pub fn format(&mut self) {
        self.clear();
        self.dirty = true;
    }

    /// Put the checksum at the end of a frame.
    fn seal(&mut self, frame: usize) {
        let frame = &mut self.data[frame * SECTOR..][..SECTOR];
        frame[SECTOR - 1] = frame[..SECTOR - 1].iter().fold(0, |x, b| x ^ b);
    }

    fn entry(&mut self, n: usize) -> &mut [u8] {
        &mut self.data[(n + 1) * SECTOR..][..SECTOR]
    }

    fn state(&self, n: usize) -> u8 {
        self.data[(n + 1) * SECTOR]
    }

    pub fn name(&self, n: usize) -> &[u8] {
        let name = &self.data[(n + 1) * SECTOR + 10..][..NAME];
        &name[..name.iter().position(|&c| c == 0).unwrap_or(NAME)]
    }

    pub fn len(&self, n: usize) -> usize {
        let at = (n + 1) * SECTOR + 4;
        u32::from_le_bytes(self.data[at..at + 4].try_into().expect("four bytes")) as usize
    }

    /// The blocks of the file that starts in `n`.
    fn chain(&self, mut n: usize) -> Vec<usize> {
        let mut chain = vec![n];
        loop {
            let at = (n + 1) * SECTOR + 8;
            n = u16::from_le_bytes([self.data[at], self.data[at + 1]]) as usize;
            if n >= BLOCKS || chain.len() == BLOCKS {
                return chain;
            }
            chain.push(n);
        }
    }

    pub fn find(&self, name: &[u8]) -> Option<usize> {
        (0..BLOCKS).find(|&n| self.state(n) == FIRST && self.name(n) == name)
    }

    /// The next file from block `from` on whose name fits the pattern.
    pub fn search(&self, from: usize, pattern: &[u8]) -> Option<usize> {
        (from..BLOCKS).find(|&n| self.state(n) == FIRST && matches(pattern, self.name(n)))
    }

    pub fn create(&mut self, name: &[u8], blocks: usize) -> Option<usize> {
        if name.is_empty() || name.len() > NAME || self.find(name).is_some() {
            return None;
        }
        let blocks = blocks.max(1);
        let free: Vec<usize> = (0..BLOCKS).filter(|&n| self.state(n) & 0xf0 == FREE).take(blocks).collect();
        if free.len() < blocks {
            return None;
        }
        for (k, &n) in free.iter().enumerate() {
            let next = free.get(k + 1).map_or(0xffff, |&n| n as u16);
            let entry = self.entry(n);
            entry.fill(0);
            entry[0] = match k {
                0 => FIRST,
                _ if k + 1 < blocks => MIDDLE,
                _ => LAST,
            };
            entry[8..10].copy_from_slice(&next.to_le_bytes());
            if k == 0 {
                entry[4..8].copy_from_slice(&((blocks * BLOCK) as u32).to_le_bytes());
                entry[10..10 + name.len()].copy_from_slice(name);
            }
            self.seal(n + 1);
        }
        self.dirty = true;
        Some(free[0])
    }

    pub fn delete(&mut self, name: &[u8]) -> bool {
        let Some(first) = self.find(name) else { return false };
        for n in self.chain(first) {
            let entry = self.entry(n);
            entry[0] = FREE | entry[0] & 0x0f;
            self.seal(n + 1);
        }
        self.dirty = true;
        true
    }

    pub fn rename(&mut self, from: &[u8], to: &[u8]) -> bool {
        if to.is_empty() || to.len() > NAME || self.find(to).is_some() {
            return false;
        }
        let Some(n) = self.find(from) else { return false };
        let name = &mut self.entry(n)[10..10 + NAME + 1];
        name.fill(0);
        name[..to.len()].copy_from_slice(to);
        self.seal(n + 1);
        self.dirty = true;
        true
    }

    /// Where byte `at` of the file in `n` is on the card.
    fn offset(chain: &[usize], at: usize) -> Option<usize> {
        Some((chain.get(at / BLOCK)? + 1) * BLOCK + at % BLOCK)
    }

    pub fn read_file(&self, n: usize, at: usize, count: usize) -> Vec<u8> {
        let chain = self.chain(n);
        (at..at.saturating_add(count)).map_while(|at| Self::offset(&chain, at)).map(|at| self.data[at]).collect()
    }

    /// How many bytes fitted.
    pub fn write_file(&mut self, n: usize, at: usize, bytes: &[u8]) -> usize {
        let chain = self.chain(n);
        let mut count = 0;
        for (k, &v) in bytes.iter().enumerate() {
            let Some(to) = Self::offset(&chain, at + k) else { break };
            self.data[to] = v;
            count += 1;
        }
        self.dirty |= count > 0;
        count
    }

    pub fn read_sector(&self, sector: usize) -> Option<&[u8]> {
        self.data.get(sector * SECTOR..(sector + 1) * SECTOR)
    }

    pub fn write_sector(&mut self, sector: usize, bytes: &[u8; SECTOR]) -> bool {
        let Some(to) = self.data.get_mut(sector * SECTOR..(sector + 1) * SECTOR) else { return false };
        to.copy_from_slice(bytes);
        (self.dirty, self.fresh) = (true, false);
        true
    }

    /// Byte number `step` of an exchange over the controller port, after the
    /// one that addressed the card. Returns the answer and whether more comes.
    pub fn serial(&mut self, step: u8, v: u8) -> (u8, bool) {
        let before = std::mem::replace(&mut self.last, v);
        let sector = self.sector as usize;
        let valid = sector < SIZE / SECTOR;
        let [high, low] = self.sector.to_be_bytes();
        match (step, self.command) {
            (1, _) => {
                self.command = v;
                (if self.fresh { 0x08 } else { 0 }, matches!(v, 0x52 | 0x53 | 0x57))
            }
            (2, _) => (0x5a, true),
            (3, _) => (0x5d, true),
            // Its identification.
            (4..=9, 0x53) => ([0x5c, 0x5d, 0x04, 0x00, 0x00, 0x80][step as usize - 4], step < 9),
            (4, _) => {
                self.sector = (v as u16) << 8;
                (0, true)
            }
            (5, _) => {
                self.sector |= v as u16;
                let [high, low] = self.sector.to_be_bytes();
                self.sum = high ^ low;
                (before, true)
            }
            // Reading: an acknowledgement, the sector number, data and sum.
            (6, 0x52) => (0x5c, true),
            (7, 0x52) => (0x5d, true),
            (8, 0x52) => (if valid { high } else { 0xff }, true),
            (9, 0x52) => (if valid { low } else { 0xff }, valid),
            (10..=137, 0x52) => {
                let byte = self.data[sector * SECTOR + step as usize - 10];
                self.sum ^= byte;
                (byte, true)
            }
            (138, 0x52) => (self.sum, true),
            (139, 0x52) => (0x47, false),
            // Writing: data and sum, then whether it was taken.
            (6..=133, 0x57) => {
                self.buffer[step as usize - 6] = v;
                self.sum ^= v;
                (before, true)
            }
            (134, 0x57) => {
                self.sum ^= v;
                (before, true)
            }
            (135, 0x57) => (0x5c, true),
            (136, 0x57) => (0x5d, true),
            (137, 0x57) => {
                let buffer = self.buffer;
                let end = match self.sum {
                    _ if !valid => 0xff,
                    0 => {
                        self.write_sector(sector, &buffer);
                        0x47
                    }
                    _ => 0x4e,
                };
                (end, false)
            }
            _ => (0xff, false),
        }
    }
}

/// Whether a name fits a pattern with `?` and `*`. Nothing fits everything.
fn matches(pattern: &[u8], name: &[u8]) -> bool {
    match pattern.split_first() {
        None => name.is_empty(),
        Some((b'*', _)) => true,
        Some((&p, rest)) => name.split_first().is_some_and(|(&c, name)| (p == b'?' || p == c) && matches(rest, name)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files() {
        let mut c = Card::new(None);
        assert_eq!((&c.data[..2], c.data[127]), (&b"MC"[..], 0x0e));
        assert!(!c.dirty);
        let one = c.create(b"BASLUS-00001A", 2).unwrap();
        assert!(c.create(b"BASLUS-00001A", 1).is_none(), "there already");
        assert_eq!(c.write_file(one, BLOCK - 2, &[1, 2, 3, 4]), 4);
        assert_eq!(c.read_file(one, BLOCK - 2, 4), [1, 2, 3, 4]);
        assert_eq!(c.len(one), 2 * BLOCK);
        assert_eq!(c.write_file(one, 2 * BLOCK - 1, &[1, 2]), 1);
        assert_eq!(c.search(0, b"BASLUS-?0001*"), Some(one));
        assert_eq!(c.search(one + 1, b"*"), None);
        assert!(c.create(b"BIG", 14).is_none(), "13 blocks are free");
        assert!(c.rename(b"BASLUS-00001A", b"NEW"));
        let again = Card::new(Some(c.data.to_vec()));
        assert_eq!(again.find(b"NEW"), Some(one));
        assert!(c.delete(b"NEW"));
        assert!(c.create(b"BIG", 15).is_some());
    }

    #[test]
    fn controller_port() {
        let mut c = Card::new(None);
        let exchange = |c: &mut Card, bytes: &[u8]| -> Vec<u8> {
            bytes.iter().enumerate().map(|(n, &v)| c.serial(n as u8 + 1, v).0).collect()
        };
        let data: Vec<u8> = (0..128).collect();
        let sum = data.iter().fold(1 ^ 2, |x, b| x ^ b);
        let mut write = vec![0x57, 0, 0, 1, 2];
        write.extend(&data);
        write.extend([sum, 0, 0, 0]);
        let answers = exchange(&mut c, &write);
        assert_eq!((answers[0], answers.last()), (0x08, Some(&0x47)));
        assert!(c.dirty);
        let mut read = vec![0x52, 0, 0, 1, 2];
        read.resize(139, 0);
        let answers = exchange(&mut c, &read);
        assert_eq!(answers[..2], [0, 0x5a], "no longer new");
        assert_eq!(answers[7..9], [1, 2]);
        assert_eq!(answers[9..137], data);
        assert_eq!(answers[137..], [sum, 0x47]);
    }
}
