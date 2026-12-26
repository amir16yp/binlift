//! The serial EEPROM of some cartridges, 512 bytes or 8 KB.
//!
//! It is on a line one bit wide in the upper part of the cartridge space, which
//! programs drive with DMA: they send a request of ones and zeroes, and read the
//! answer the same way. The chip does not say how large it is; the length of
//! the first request does.

const BLOCK: usize = 8;
const SMALL: usize = 0x200;
const LARGE: usize = 0x2000;

pub struct Eeprom {
    pub(super) data: Vec<u8>,
    pub(super) dirty: bool,
    /// The bits of the request so far.
    request: Vec<bool>,
    /// The block being sent, and how many bits have gone out.
    sending: Option<(usize, u32)>,
}

impl Eeprom {
    pub(super) fn new(saved: Option<Vec<u8>>) -> Eeprom {
        let mut data = saved.unwrap_or_default();
        // A size that no request has settled yet is that of the larger chip.
        data.resize(if data.len() == SMALL { SMALL } else { LARGE }, 0xff);
        Eeprom { data, dirty: false, request: vec![], sending: None }
    }

    pub(super) fn write(&mut self, bit: bool) {
        self.sending = None;
        // The longest request is a write with a 14-bit address.
        if self.request.len() < 2 + 14 + 64 + 1 {
            self.request.push(bit);
        }
    }

    pub(super) fn read(&mut self) -> bool {
        self.finish();
        let Some((block, sent)) = self.sending else {
            // Writing takes no time here, so the chip is always ready.
            return true;
        };
        self.sending = (sent < 67).then_some((block, sent + 1));
        // Four bits to be ignored, then the block, highest bit first.
        match sent.checked_sub(4) {
            None => false,
            Some(n) => self.data[block * BLOCK + n as usize / 8] >> (7 - n % 8) & 1 != 0,
        }
    }

    /// The transfer that carried a request has ended.
    pub(super) fn finish(&mut self) {
        if self.request.is_empty() {
            return;
        }
        let request = std::mem::take(&mut self.request);
        let number = |bits: &[bool]| bits.iter().fold(0, |n, &b| n << 1 | b as usize);
        // Two bits of command, the address, the data if any, and a zero.
        let (address, data) = match (request.len(), &request[..]) {
            (9 | 17, [true, true, rest @ ..]) => (&rest[..rest.len() - 1], None),
            (73 | 81, [true, false, rest @ ..]) => {
                let (address, data) = rest.split_at(rest.len() - 65);
                (address, Some(&data[..64]))
            }
            _ => return,
        };
        let size = if address.len() == 6 { SMALL } else { LARGE };
        self.data.resize(size, 0xff);
        // The larger chip ignores the top four bits of its address.
        let block = number(address) % (size / BLOCK);
        match data {
            None => self.sending = Some((block, 0)),
            Some(bits) => {
                for (byte, bits) in self.data[block * BLOCK..][..BLOCK].iter_mut().zip(bits.chunks(8)) {
                    *byte = number(bits) as u8;
                }
                self.dirty = true;
            }
        }
    }
}
