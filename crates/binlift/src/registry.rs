//! The one place that knows which formats, instruction sets and platforms
//! are compiled in. Support for a new one is added here.

use anyhow::{anyhow, Context, Result};
use lift_core::*;
use std::ops::Range;

pub fn formats() -> Vec<&'static dyn BinaryFormat> {
    let mut v: Vec<&'static dyn BinaryFormat> = vec![
        // Before the plain ELF loader and the PlayStation, which they also match.
        &lift_ps2::Ps2Elf,
        &lift_ps2::Ps2Disc,
        &lift_formats::Elf,
        &lift_formats::PeFile,
        &lift_gba::GbaRom,
        &lift_gb::GameBoyRom,
        &lift_sms::MasterSystemRom,
        &lift_nes::NesRom,
        &lift_megadrive::MegaDriveRom,
        &lift_snes::SnesRom,
        &lift_atari::Atari2600Rom,
        &lift_atari::Atari5200Rom,
        &lift_atari::Atari7800Rom,
        &lift_lynx::LynxRom,
        &lift_pce::HuCard,
        &lift_ps1::PsxExe,
        &lift_ps1::PsxDisc,
        &lift_n64::N64Rom,
    ];
    v.extend(lift_formats::SNIFFERS.iter().map(|s| s as &dyn BinaryFormat));
    v
}

/// Every format that matches, best first.
pub fn detect(bytes: &[u8]) -> Vec<(&'static dyn BinaryFormat, Detection)> {
    let mut v: Vec<_> = formats().into_iter().filter_map(|f| Some((f, f.detect(bytes)?))).collect();
    v.sort_by_key(|(_, d)| std::cmp::Reverse(d.confidence));
    v
}

pub fn load(bytes: &[u8]) -> Result<Image> {
    let (format, d) = detect(bytes).into_iter().next().context("unrecognised file format")?;
    let mut image = format.load(bytes).map_err(|e| anyhow!("{e} ({})", d.isa))?;
    // Containers such as ELF do not name the machine they are meant for.
    if image.platform == PlatformId::Generic {
        lift_gba::adopt(&mut image);
        lift_ps1::adopt(&mut image);
    }
    Ok(image)
}

pub fn architecture(isa: Isa) -> Option<&'static dyn Architecture> {
    match isa {
        Isa::Arm7tdmi => Some(&lift_arm7tdmi::ARM7TDMI),
        Isa::Sm83 => Some(&lift_sm83::SM83),
        Isa::Z80 => Some(&lift_z80::Z80),
        Isa::Mos6502 => Some(&lift_6502::MOS6502),
        Isa::Rp2a03 => Some(&lift_6502::RP2A03),
        Isa::W65c816 => Some(&lift_65816::CPU),
        Isa::M68000 => Some(&lift_m68k::CPU),
        Isa::Wdc65sc02 => Some(&lift_6502::WDC65SC02),
        Isa::Huc6280 => Some(&lift_6502::HUC6280),
        Isa::Mips => Some(&lift_mips::R3000A),
        Isa::Allegrex => Some(&lift_mips::ALLEGREX),
        Isa::Vr4300 => Some(&lift_mips::vr4300::VR4300),
        Isa::R5900 => Some(&lift_mips::r5900::EE),
        Isa::X86_16 => Some(&lift_x86::REAL_MODE),
        Isa::X86 => Some(&lift_x86::PROTECTED_MODE),
        Isa::X86_64 => Some(&lift_x86::LONG_MODE),
        _ => None,
    }
}

pub fn platform(id: PlatformId) -> &'static dyn Platform {
    match id {
        PlatformId::Gba => &lift_gba::Gba,
        PlatformId::GameBoy => &lift_gb::GameBoy,
        PlatformId::MasterSystem => &lift_sms::MasterSystem,
        PlatformId::Nes => &lift_nes::Nes,
        PlatformId::MegaDrive => &lift_megadrive::MegaDrive,
        PlatformId::Snes => &lift_snes::Snes,
        PlatformId::Atari2600 => &lift_atari::Atari2600,
        PlatformId::Atari5200 => &lift_atari::Atari5200,
        PlatformId::Atari7800 => &lift_atari::Atari7800,
        PlatformId::Lynx => &lift_lynx::Lynx,
        PlatformId::PcEngine => &lift_pce::PcEngine,
        PlatformId::PlayStation => &lift_ps1::PlayStation,
        PlatformId::N64 => &lift_n64::Nintendo64,
        PlatformId::Ps2 => &lift_ps2::PlayStation2,
        PlatformId::Psp | PlatformId::Generic => &Bare,
    }
}

/// A machine about which nothing is known.
struct Bare;

impl Platform for Bare {
    fn interprets(&self) -> bool {
        false
    }
    fn cycles(&self, _: CodeAddr, _: u32) -> u32 {
        1
    }
    fn extract_assets(&self, _: &Image, _: &[Range<u64>]) -> Vec<Asset> {
        vec![]
    }
}

/// Static library with the runtime of a platform.
pub fn runtime_library(platform: PlatformId) -> Option<&'static str> {
    match platform {
        PlatformId::Gba => Some("gba_runtime"),
        PlatformId::GameBoy => Some("sm83_runtime"),
        PlatformId::MasterSystem => Some("z80_runtime"),
        PlatformId::Nes
        | PlatformId::Atari2600
        | PlatformId::Atari5200
        | PlatformId::Atari7800
        | PlatformId::Lynx
        | PlatformId::PcEngine => Some("mos6502_runtime"),
        PlatformId::Snes => Some("snes_runtime"),
        PlatformId::MegaDrive => Some("megadrive_runtime"),
        PlatformId::PlayStation => Some("ps1_runtime"),
        PlatformId::N64 => Some("n64_runtime"),
        PlatformId::Ps2 => Some("ps2_runtime"),
        PlatformId::Psp | PlatformId::Generic => None,
    }
}

/// The emulated hardware of 6502 consoles, to interpret programs with.
pub fn console(data: &mos6502_machine::Data) -> Option<&'static mos6502_machine::Console> {
    nes_runtime::console(data)
        .or_else(|| atari_runtime::console(data))
        .or_else(|| lynx_runtime::console(data))
        .or_else(|| pce_runtime::console(data))
}
