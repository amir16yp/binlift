//! Nintendo Entertainment System support for the lifter.
//!
//! Besides the program banks, an image holds the file header and the pattern
//! ROM, at addresses the CPU cannot reach. The runtime finds them there.

use lift_6502::home_window;
use lift_core::*;
use std::ops::Range;

/// The 16-byte iNES header.
pub const HEADER: u64 = 0x2000_0000;
/// Pattern (CHR) ROM.
pub const CHR: u64 = 0x1000_0000;

const MAGIC: &[u8] = b"NES\x1a";

/// The cartridge boards that are supported, by iNES mapper number.
pub const MAPPERS: [u16; 58] = [
    0, 1, 2, 3, 4, 5, 7, 9, 10, 11, 13, 16, 18, 19, 21, 22, 23, 24, 25, 26, 30, 32, 33, 34, 65, 66, 67, 68, 69, 70, 71, 73,
    75, 76, 78, 79, 80, 85, 86, 87, 88, 89, 93, 94, 95, 101, 113, 118, 119, 140, 146, 152, 154, 159, 184, 206, 232, 240,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Header {
    pub mapper: u16,
    pub prg_len: usize,
    pub chr_len: usize,
    pub vertical: bool,
    pub four_screen: bool,
    pub battery: bool,
    trainer: bool,
}

impl Header {
    pub fn parse(b: &[u8]) -> Option<Header> {
        let b = b.get(..16).filter(|b| b.starts_with(MAGIC))?;
        let v2 = b[7] & 0x0c == 8;
        // Old tools left text in the last bytes; then byte 7 is not valid.
        let dirty = !v2 && b[12..16].iter().any(|&x| x != 0);
        let high = if dirty { 0 } else { b[7] & 0xf0 };
        let more = |n: u8| if v2 { (n as usize) << 8 } else { 0 };
        Some(Header {
            mapper: (b[6] >> 4 | high) as u16 | more(b[8] & 15) as u16,
            prg_len: (b[4] as usize | more(b[9] & 15)) << 14,
            chr_len: (b[5] as usize | more(b[9] >> 4)) << 13,
            vertical: b[6] & 1 != 0,
            battery: b[6] & 2 != 0,
            trainer: b[6] & 4 != 0,
            four_screen: b[6] & 8 != 0,
        })
    }

    /// The lowest address at which a write can switch program banks.
    pub fn first_register(&self) -> u16 {
        match self.mapper {
            240 => 0x4020,
            79 | 113 | 146 => 0x4100,
            5 => 0x5100,
            16 => 0x6000,
            86 | 140 => 0x6000,
            34 if self.chr_len > 0x2000 => 0x7ffd,
            80 => 0x7ef0,
            _ => 0x8000,
        }
    }

    /// Size of the units in which program ROM is switched, and the windows.
    /// Only windows that no mapper register can change count as fixed.
    pub fn windows(&self) -> (usize, Vec<Window>) {
        let w = |range, fixed, usual| Window { range, fixed, usual };
        let last = |size: usize| (self.prg_len / size).saturating_sub(1) as u64;
        match self.mapper {
            _ if self.prg_len <= 0x4000 => (0x4000, vec![w(0xc000..0x1_0000, Some(0), None)]),
            0 | 3 => (0x8000, vec![w(0x8000..0x1_0000, Some(0), None)]),
            // The last bank is at $C000 after a reset, and nearly always stays.
            // With 512K there are two such banks.
            1 => {
                let usual = (self.prg_len <= 0x4_0000).then(|| last(0x4000));
                (0x4000, vec![w(0x8000..0xc000, None, None), w(0xc000..0x1_0000, None, usual)])
            }
            // 16K switched at $8000, the last bank at $C000.
            2 | 10 | 16 | 159 | 30 | 67 | 68 | 70 | 71 | 73 | 78 | 89 | 93 | 94 | 152 => {
                let l = last(0x4000);
                (0x4000, vec![w(0x8000..0xc000, None, None), w(0xc000..0x1_0000, Some(l), None)])
            }
            // MMC5: even the last bank can be moved.
            5 => {
                let v = vec![
                    w(0x8000..0xa000, None, None),
                    w(0xa000..0xc000, None, None),
                    w(0xc000..0xe000, None, None),
                    w(0xe000..0x1_0000, None, Some(last(0x2000))),
                ];
                (0x2000, v)
            }
            // Both halves move, a block at a time.
            232 => (0x4000, vec![w(0x8000..0xc000, None, None), w(0xc000..0x1_0000, None, Some(3))]),
            // Four windows of 8K.
            4 | 9 | 18 | 19 | 21..=26 | 32 | 33 | 65 | 69 | 75 | 76 | 80 | 85 | 88 | 95 | 118 | 119 | 154 | 206 => {
                let l = last(0x2000);
                let fixed = |n: u64| Some(l - n);
                // Which of the two middle and lower windows never move.
                let (a, c) = match self.mapper {
                    9 => ((fixed(2), None), (fixed(1), None)),
                    33 | 76 | 88 | 95 | 154 | 206 => ((None, None), (fixed(1), None)),
                    // These can swap $8000 and $C000.
                    4 | 21..=23 | 25 | 32 | 65 | 118 | 119 => ((None, None), (None, fixed(1))),
                    _ => ((None, None), (None, None)),
                };
                let v = vec![
                    w(0x8000..0xa000, None, None),
                    w(0xa000..0xc000, a.0, a.1),
                    w(0xc000..0xe000, c.0, c.1),
                    w(0xe000..0x1_0000, Some(l), None),
                ];
                (0x2000, v)
            }
            _ if self.prg_len <= 0x8000 => (0x8000, vec![w(0x8000..0x1_0000, Some(0), None)]),
            _ => (0x8000, vec![w(0x8000..0x1_0000, None, None)]),
        }
    }
}

fn ram_mirror(a: u64) -> u64 {
    if a < 0x2000 {
        a & 0x7ff
    } else {
        a
    }
}
/// 16K of ROM appears twice.
fn small_rom(a: u64) -> u64 {
    if a >= 0x8000 {
        a | 0x4000
    } else {
        ram_mirror(a)
    }
}

pub struct NesRom;

impl BinaryFormat for NesRom {
    fn detect(&self, b: &[u8]) -> Option<Detection> {
        let h = Header::parse(b)?;
        let evidence = vec!["iNES header".into(), format!("mapper {}", h.mapper)];
        Some(Detection { format: "NES ROM", isa: Isa::Rp2a03, confidence: 95, evidence })
    }

    fn load(&self, b: &[u8]) -> Result<Image, String> {
        let h = Header::parse(b).ok_or("no iNES header")?;
        if !MAPPERS.contains(&h.mapper) {
            return Err(format!("NES mapper {} is not supported yet; supported are {MAPPERS:?}", h.mapper));
        }
        let start = 16 + if h.trainer { 512 } else { 0 };
        let prg = b.get(start..start + h.prg_len).filter(|p| !p.is_empty()).ok_or("the program ROM is incomplete")?;
        let chr = b.get(start + h.prg_len..).unwrap_or(&[]);
        let chr = chr.get(..h.chr_len).ok_or("the pattern ROM is incomplete")?;

        let (size, windows) = h.windows();
        let unbanked = matches!(h.mapper, 0 | 3) && h.prg_len > 0x8000;
        if unbanked || h.prg_len % size != 0 || size == 0x2000 && h.prg_len < 0x8000 {
            return Err(format!("mapper {} cannot have {} bytes of program ROM", h.mapper, h.prg_len));
        }
        let mut segments = Vec::new();
        for (n, bank) in prg.chunks(size).enumerate() {
            let n = n as u64;
            // A bank belongs where it always or usually is, else where its
            // jumps say.
            let own = |w: &&Window| w.fixed.or(w.usual) == Some(n);
            let home = windows.iter().find(own).map(|w| w.range.start).unwrap_or_else(|| {
                let free: Vec<Range<u64>> =
                    windows.iter().filter(|w| w.fixed.or(w.usual).is_none()).map(|w| w.range.clone()).collect();
                free[home_window(bank, &free, ram_mirror)].start
            });
            segments.push(Segment {
                name: format!("prg{n}"),
                addr: n << 16 | home,
                bytes: bank.to_vec(),
                executable: true,
                read_only: true,
            });
        }

        // The vectors are in the last bank at power-on. 32K boards leave the
        // choice open; there, too, every bank usually has them.
        let single = windows.len() == 1;
        let mut functions = Vec::new();
        let mut entry = None;
        let start_bank = if single && h.mapper != 0 && h.mapper != 3 { 0 } else { prg.len() / size - 1 };
        let banks: Vec<usize> = if single { (0..prg.len() / size).collect() } else { vec![start_bank] };
        for n in banks {
            let bank = &prg[n * size..][..size];
            let home = segments[n].range().start;
            for (at, name) in [(6, "nmi"), (4, "reset"), (2, "irq")] {
                let v = &bank[size - at..];
                let v = u16::from_le_bytes([v[0], v[1]]) as u64;
                let v = if h.prg_len <= 0x4000 { small_rom(v) } else { v };
                let from = CodeAddr::new(home, 0);
                let probe = Banking { windows: windows.clone(), canonical: ram_mirror, switch: None };
                let hint = probe.window(v).and_then(|w| w.usual).map(|b| b << 16 | v);
                let Some(full) = probe.resolve(from.addr, v).or(hint) else { continue };
                let s = Symbol {
                    at: CodeAddr::new(full, 0),
                    name: if single && n > 0 { format!("{name}_{n}") } else { name.into() },
                };
                if name == "reset" && n == start_bank {
                    entry = Some(s.at);
                }
                if full >= 0x8000 {
                    functions.push(s);
                }
            }
        }
        for (name, addr, bytes) in [("header", HEADER, &b[..16]), ("chr", CHR, chr)] {
            if !bytes.is_empty() {
                let bytes = bytes.to_vec();
                segments.push(Segment { name: name.into(), addr, bytes, executable: false, read_only: true });
            }
        }
        let fixed = windows.iter().all(|w| w.fixed.is_some());
        Ok(Image {
            format: "NES ROM",
            isa: Isa::Rp2a03,
            platform: PlatformId::Nes,
            title: String::new(),
            segments,
            volatile: vec![],
            banking: Some(Banking {
                windows,
                canonical: if h.prg_len <= 0x4000 { small_rom } else { ram_mirror },
                switch: (!fixed).then(|| Switch { mask: 0xffff, first: h.first_register(), last: 0xffff, on_read: false }),
            }),
            entry: entry.ok_or("the reset vector does not point into the cartridge")?,
            functions,
        })
    }
}

pub struct Nes;

impl Platform for Nes {
    /// The 6502 backend counts cycles itself.
    fn exact_interrupts(&self) -> bool {
        true
    }

    fn cycles(&self, _: CodeAddr, _: u32) -> u32 {
        0
    }
    fn extract_assets(&self, _: &Image, _: &[Range<u64>]) -> Vec<Asset> {
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rom(mapper: u8, prg16: u8, prg: &[u8]) -> Vec<u8> {
        let mut b = MAGIC.to_vec();
        b.extend([prg16, 0, mapper << 4, mapper & 0xf0]);
        b.resize(16, 0);
        b.extend(prg);
        b
    }

    #[test]
    fn small_rom_is_mirrored() {
        let mut prg = vec![0xea; 0x4000];
        prg[0x3ffa..].copy_from_slice(&[0, 0x80, 0x10, 0x80, 0x20, 0xc0]);
        let i = NesRom.load(&rom(0, 1, &prg)).unwrap();
        assert_eq!(i.entry.addr, 0xc010);
        assert_eq!(i.resolve(i.entry, 0x8123), Some(0xc123));
        assert_eq!(i.functions.len(), 3);
        assert_eq!(i.functions[0].at.addr, 0xc000);
    }

    #[test]
    fn mmc3_banks_go_where_they_jump() {
        let mut prg = vec![0; 0x1_0000];
        for (bank, high) in [(0, 0x90), (1, 0xa1), (2, 0xb0)] {
            prg[bank * 0x2000..][..6].copy_from_slice(&[0x20, 0, high, 0x4c, 5, high]);
        }
        prg[0xfffc..].copy_from_slice(&[0, 0xe0, 0, 0xe0]);
        let i = NesRom.load(&rom(4, 4, &prg)).unwrap();
        let homes: Vec<u64> = i.segments.iter().take(8).map(|s| s.addr).collect();
        assert_eq!(homes[..3], [0x8000, 0x1_a000, 0x2_a000]);
        assert_eq!(homes[6..], [0x6_c000, 0x7_e000]);
        assert_eq!(i.entry.addr, 0x7_e000);
        assert_eq!(i.resolve(i.entry, 0xc000), None, "can be switched");
        assert_eq!(i.candidates(i.entry, 0xc000), [0x6_c000]);
    }

    #[test]
    fn rejects_what_it_cannot_run() {
        assert!(NesRom.load(&rom(6, 1, &[0; 0x4000])).unwrap_err().contains("mapper 6"));
        assert!(NesRom.load(&rom(0, 2, &[0; 0x4000])).is_err());
        assert!(NesRom.detect(b"GBA").is_none());
    }
}
