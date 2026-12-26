//! Which cartridges save in a serial EEPROM, and how it is wired. The header
//! does not say, so the games are known by their product codes.

/// How a board connects the chip's clock and data lines to the CPU.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wiring {
    Sega,
    ElectronicArts,
    Acclaim16M,
    /// Word writes switch between the ROM and the chip.
    Acclaim32M,
    Codemasters,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Eeprom {
    /// In bytes. Chips of 128 take the address first, larger ones name
    /// themselves before it.
    pub size: usize,
    /// How many bytes one write can fill.
    pub page: usize,
    pub wiring: Wiring,
}

impl Eeprom {
    /// The chip of a cartridge image, which has at least its header.
    pub(crate) fn find(rom: &[u8]) -> Option<Eeprom> {
        use Wiring::*;
        let code = &rom[0x180..0x18e];
        let has = |id: &str| code.windows(id.len()).any(|w| w == id.as_bytes());
        let chip = |size, page, wiring| Some(Eeprom { size, page, wiring });
        const GAMES: &[(&str, usize, usize, Wiring)] = &[
            ("T-50176", 128, 4, ElectronicArts),
            ("T-50396", 128, 4, ElectronicArts),
            ("T-50446", 128, 4, ElectronicArts),
            ("T-50516", 128, 4, ElectronicArts),
            ("T-50606", 128, 4, ElectronicArts),
            ("T-12046", 128, 4, Sega),
            ("T-12053", 128, 4, Sega),
            ("MK-1215", 128, 4, Sega),
            ("MK-1228", 128, 4, Sega),
            ("G-5538", 128, 4, Sega),
            ("PR-1993", 128, 4, Sega),
            ("G-4060", 128, 4, Sega),
            ("00001211", 128, 4, Sega),
            ("00004076", 128, 4, Sega),
            ("G-4524", 128, 4, Sega),
            ("00054503", 128, 4, Sega),
            ("T-81033", 256, 4, Acclaim16M),
            ("T-081326", 256, 4, Acclaim16M),
            ("T-081276", 256, 8, Acclaim32M),
            ("T-81406", 512, 16, Acclaim32M),
            ("T-081586", 2048, 16, Acclaim32M),
            ("T-81476", 8192, 64, Acclaim32M),
            ("T-81576", 8192, 64, Acclaim32M),
            ("T-120106", 1024, 16, Codemasters),
            ("T-120096", 2048, 16, Codemasters),
            ("T-120146", 8192, 64, Codemasters),
        ];
        if let Some(&(_, size, page, wiring)) = GAMES.iter().find(|g| has(g.0)) {
            return chip(size, page, wiring);
        }
        // Some games of Codemasters have no code of their own.
        if has("00000000") && rom.starts_with(b"DNLD") {
            match rom[0x18e..0x190] {
                [0x16, 0x8b] => return chip(1024, 16, Codemasters),
                [0x16, 0x5e] => return chip(2048, 16, Codemasters),
                _ => {}
            }
        }
        // What Sega's header says for a serial chip.
        (rom[0x1b0..0x1b3] == [b'R', b'A', 0xe8]).then_some(Eeprom { size: 128, page: 4, wiring: Sega })
    }
}
