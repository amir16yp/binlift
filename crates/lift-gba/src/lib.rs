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

/// Work RAM and the cartridge, read and written where they are: the same
/// addresses, mirrors and alignment as `gba_runtime`'s memory map, which
/// publishes `bl_ewram`, `bl_iwram`, `bl_rom` and `bl_rom_length`.
fn memory_access() -> String {
    let mut out = String::from(
        "@bl_ewram = external global ptr\n@bl_iwram = external global ptr\n\
         @bl_rom = external global ptr\n@bl_rom_length = external global i64\n",
    );
    for bits in [8u32, 16, 32] {
        let size = bits / 8;
        // Accesses are aligned.
        let (ewram, iwram, rom) = (0x3_ffff & !(size - 1), 0x7fff & !(size - 1), 0x1ff_ffff & !(size - 1));
        // Region 13 also holds the serial save chip of some cartridges.
        out += &format!(
            "define internal zeroext i{bits} @bl_load{bits}(ptr %cpu, i64 %a) alwaysinline {{
  %a32 = and i64 %a, 4294967295
  %region = lshr i64 %a32, 24
  switch i64 %region, label %slow [
    i64 2, label %ewram
    i64 3, label %iwram
    i64 8, label %rom
    i64 9, label %rom
    i64 10, label %rom
    i64 11, label %rom
    i64 12, label %rom
  ]
ewram:
  %eat = and i64 %a, {ewram}
  %ebase = load ptr, ptr @bl_ewram
  %ep = getelementptr i8, ptr %ebase, i64 %eat
  %ev = load i{bits}, ptr %ep, align {size}
  ret i{bits} %ev
iwram:
  %iat = and i64 %a, {iwram}
  %ibase = load ptr, ptr @bl_iwram
  %ip = getelementptr i8, ptr %ibase, i64 %iat
  %iv = load i{bits}, ptr %ip, align {size}
  ret i{bits} %iv
rom:
  %rat = and i64 %a, {rom}
  %length = load i64, ptr @bl_rom_length
  %end = add i64 %rat, {size}
  %inside = icmp ule i64 %end, %length
  br i1 %inside, label %cartridge, label %slow
cartridge:
  %rbase = load ptr, ptr @bl_rom
  %rp = getelementptr i8, ptr %rbase, i64 %rat
  %rv = load i{bits}, ptr %rp, align 1
  ret i{bits} %rv
slow:
  %v = call zeroext i{bits} @blrt_load{bits}(ptr %cpu, i64 %a)
  ret i{bits} %v
}}
define internal void @bl_store{bits}(ptr %cpu, i64 %a, i{bits} zeroext %v) alwaysinline {{
  %a32 = and i64 %a, 4294967295
  %region = lshr i64 %a32, 24
  switch i64 %region, label %slow [
    i64 2, label %ewram
    i64 3, label %iwram
  ]
ewram:
  %eat = and i64 %a, {ewram}
  %ebase = load ptr, ptr @bl_ewram
  %ep = getelementptr i8, ptr %ebase, i64 %eat
  store i{bits} %v, ptr %ep, align {size}
  ret void
iwram:
  %iat = and i64 %a, {iwram}
  %ibase = load ptr, ptr @bl_iwram
  %ip = getelementptr i8, ptr %ibase, i64 %iat
  store i{bits} %v, ptr %ip, align {size}
  ret void
slow:
  call void @blrt_store{bits}(ptr %cpu, i64 %a, i{bits} zeroext %v)
  ret void
}}
"
        );
    }
    out
}

impl Platform for Gba {
    fn memory_access(&self) -> Option<String> {
        Some(memory_access())
    }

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
