//! Game Boy Advance support for the lifter.

pub mod assets;
pub mod codec;

use lift_core::*;
use std::ops::Range;

pub const ROM: u64 = 0x0800_0000;
pub const ROM_END: u64 = 0x0a00_0000;
pub use lift_core::image::RAM_CODE;
/// Cartridge GPIO (real-time clock, sensors) appears inside ROM.
const GPIO: Range<u64> = 0x0800_00c4..0x0800_00ca;

/// A raw cartridge image.
pub struct GbaRom;

/// Header checksum over 0xa0..0xbd, as verified by the boot ROM.
pub fn header_checksum(rom: &[u8]) -> u8 {
    rom[0xa0..0xbd].iter().fold(0u8, |c, &b| c.wrapping_sub(b)).wrapping_sub(0x19)
}

impl BinaryFormat for GbaRom {
    fn detect(&self, b: &[u8]) -> Option<Detection> {
        if b.len() < 0xc0 || b.len() as u64 > ROM_END - ROM {
            return None;
        }
        let mut score = 0;
        let mut evidence = Vec::new();
        let mut add = |ok: bool, points: u8, what: &str| {
            if ok {
                score += points;
                evidence.push(what.to_string());
            }
        };
        add(b[0xb2] == 0x96, 30, "fixed header byte 0x96 at 0xb2");
        add(b[0xbd] == header_checksum(b), 35, "valid header checksum");
        add(b[3] == 0xea, 15, "entry point is an ARM branch");
        add(b[4..8] == [0x24, 0xff, 0xae, 0x51], 15, "boot logo present");
        (score >= 45).then_some(Detection { format: "GBA ROM", isa: Isa::Arm7tdmi, confidence: score, evidence })
    }

    fn load(&self, b: &[u8]) -> Result<Image, String> {
        if b.len() < 0xc0 {
            return Err("file is smaller than a cartridge header".into());
        }
        let title: String = b[0xa0..0xac].iter().take_while(|&&c| c != 0).map(|&c| c as char).collect();
        let mut image = Image {
            format: "GBA ROM",
            isa: Isa::Arm7tdmi,
            platform: PlatformId::Gba,
            title: title.trim().to_string(),
            segments: vec![Segment {
                name: "rom".into(),
                addr: ROM,
                bytes: b.to_vec(),
                executable: true,
                read_only: true,
            }],
            volatile: vec![],
            banking: None,
            entry: CodeAddr::new(ROM, 0),
            functions: vec![],
        };
        adopt(&mut image);
        Ok(image)
    }
}

/// Recognise an image from another container (such as ELF) as a GBA program
/// by its memory layout, and annotate it accordingly.
pub fn adopt(image: &mut Image) -> bool {
    let in_rom = |s: &Segment| (ROM..ROM_END).contains(&s.addr);
    if !matches!(image.isa, Isa::Arm | Isa::Arm7tdmi) || !(ROM..ROM_END).contains(&image.entry.addr) {
        return false;
    }
    image.isa = Isa::Arm7tdmi;
    image.platform = PlatformId::Gba;
    image.volatile = vec![GPIO];
    for s in image.segments.iter_mut().filter(|s| in_rom(s)) {
        s.read_only = true;
        s.executable = true;
    }
    true
}

pub struct Gba;

impl Platform for Gba {
    fn cycles(&self, at: CodeAddr, size: u32) -> u32 {
        let halfwords = size.div_ceil(2);
        match at.addr >> 24 {
            // 32-bit bus, no wait states.
            0 | 3 => size.div_ceil(4),
            // 16-bit bus with two wait states.
            2 => 3 * halfwords,
            // Sequential ROM fetches at the common 3/1 setting, plus a share
            // of non-sequential and data accesses.
            _ => 3 * halfwords,
        }
    }

    fn vectors(&self) -> &'static [u64] {
        // The usual address and the mirror some libraries use.
        &[0x0300_7ffc, 0x03ff_fffc]
    }

    fn extract_assets(&self, image: &Image, data: &[Range<u64>]) -> Vec<Asset> {
        assets::scan(image, data)
    }
}
