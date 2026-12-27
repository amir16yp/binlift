//! The layout of cartridges with an ARM processor beside the 6507: the
//! Harmony's DPC+ and CDF, CDFJ and CDFJ+ schemes.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    DpcPlus,
    Cdf0,
    Cdf1,
    CdfJ,
    CdfJPlus,
}

/// What a dump tells about its scheme.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Harmony {
    pub kind: Kind,
    /// Where the 6507's banks of 4K begin, and how many there are.
    pub program: usize,
    pub banks: usize,
    /// Where the ARM's code begins and its stack starts.
    pub entry: u32,
    pub stack: u32,
    /// What the ARM's link register holds to return to the 6507.
    pub base: u32,
    pub ram: usize,
    /// Where a patched driver keeps what is added to fast fetch operands.
    pub offset: Option<usize>,
    /// Whether `LDX #` and `LDY #` fetch from streams as `LDA #` does.
    pub ldx: bool,
    pub ldy: bool,
}

fn occurrences(rom: &[u8], what: &[u8]) -> usize {
    rom.windows(what.len()).filter(|w| *w == what).count()
}

fn word(rom: &[u8], at: usize) -> u32 {
    rom.get(at..at + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
}

impl Harmony {
    pub fn identify(rom: &[u8]) -> Option<Harmony> {
        let plain = Harmony {
            kind: Kind::DpcPlus,
            program: 0xc00,
            banks: 6,
            entry: 0xc08,
            stack: 0x4000_1ffc,
            base: 0xc00,
            ram: 0x2000,
            offset: None,
            ldx: false,
            ldy: false,
        };
        // Some DPC+ dumps leave out the driver.
        if matches!(rom.len(), 0x7400 | 0x8000) && occurrences(rom, b"DPC+") >= 2 {
            return Some(plain);
        }
        let sized = matches!(rom.len(), 0x8000 | 0x1_0000 | 0x2_0000 | 0x4_0000 | 0x8_0000);
        if !sized || (occurrences(rom, b"CDF") < 3 && occurrences(rom, b"PLUSCDFJ") == 0) {
            return None;
        }
        let driver = || (0..0x800).step_by(4).map(|at| (at, word(rom, at)));
        let cdf = Harmony { program: 0x1000, banks: 7, entry: 0x808, base: 0x800, ..plain };
        if driver().any(|(at, w)| w == 0x5355_4c50 && word(rom, at + 4) == 0x4a46_4443 && word(rom, at + 8) == 1) {
            let base = word(rom, 0x17f8) & !1;
            let ram = match rom.len() {
                0..=0x8000 => 0x2000,
                0x8001..=0x2_0000 => 0x4000,
                _ => 0x8000,
            };
            return Some(Harmony {
                kind: Kind::CdfJPlus,
                program: 0x800,
                entry: base,
                stack: word(rom, 0x17f4),
                base,
                ram,
                offset: driver().find(|(_, w)| w & 0xffff_f000 == 0xe242_2000).map(|(at, _)| at),
                ldx: driver().any(|(_, w)| w == 0x1352_00a2),
                ldy: driver().any(|(_, w)| w == 0x1352_00a0),
                ..cdf
            });
        }
        let version = driver().find_map(|(at, _)| {
            let is = |n: usize| rom.get(at + n * 4..at + n * 4 + 3) == Some(&b"CDF"[..]);
            (is(0) && is(1) && is(2)).then(|| rom[at + 3])
        });
        let kind = match version {
            Some(b'J') => Kind::CdfJ,
            Some(0) | None => Kind::Cdf0,
            Some(_) => Kind::Cdf1,
        };
        Some(Harmony { kind, ..cdf })
    }

    pub fn dpc(&self) -> bool {
        self.kind == Kind::DpcPlus
    }

    /// The bank at power-on.
    pub fn first_bank(&self) -> usize {
        match self.kind {
            Kind::CdfJPlus => 0,
            _ => self.banks - 1,
        }
    }

    /// The stream that the sound's level is fetched from. Those before it are
    /// the data streams.
    pub fn amplitude(&self) -> u8 {
        match self.kind {
            Kind::CdfJ | Kind::CdfJPlus => 0x23,
            _ => 0x22,
        }
    }

    /// Whether the byte after `opcode` may come from the cartridge's hardware.
    pub fn redirects(&self, opcode: u8, operand: u8) -> bool {
        if self.dpc() {
            return opcode == 0xa9 && operand < 0x28;
        }
        // The offset is patched at run time, so any operand may be meant.
        let in_window = self.offset.is_some() || operand <= self.amplitude();
        (opcode == 0xa9 || opcode == 0xa2 && self.ldx || opcode == 0xa0 && self.ldy) && in_window
    }

    /// Whether `JMP` to this address takes its real target from a stream.
    pub fn fast_jump(&self, target: u16) -> bool {
        match self.kind {
            Kind::DpcPlus => false,
            Kind::Cdf0 | Kind::Cdf1 => target == 0,
            Kind::CdfJ | Kind::CdfJPlus => target <= 1,
        }
    }

    /// The offsets in a bank whose bytes are only known when they are read.
    pub fn changing<'a>(&'a self, bank: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
        (0..bank.len().saturating_sub(1)).flat_map(move |at| {
            let jumps = at + 2 < bank.len()
                && bank[at] == 0x4c
                && bank[at + 2] == 0
                && self.fast_jump(bank[at + 1] as u16);
            let operand = self.redirects(bank[at], bank[at + 1]).then_some(at + 1);
            operand.into_iter().chain(jumps.then_some([at + 1, at + 2]).into_iter().flatten())
        })
    }
}
