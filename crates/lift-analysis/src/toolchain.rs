//! Guesses which compiler produced an image.

use lift_core::*;

#[derive(Clone, Debug)]
pub struct Guess {
    pub toolchain: &'static str,
    pub evidence: String,
}

fn find(image: &Image, needle: &[u8]) -> Option<u64> {
    image.segments.iter().find_map(|s| {
        let at = s.bytes.windows(needle.len()).position(|w| w == needle)?;
        Some(s.addr + at as u64)
    })
}

/// Libraries and compilers whose fingerprints appear in the image, strongest
/// first. An empty result means "unknown", not "none".
pub fn identify(image: &Image) -> Vec<Guess> {
    let mut out = Vec::new();
    let mut add = |toolchain, evidence| out.push(Guess { toolchain, evidence });

    if let Some(a) = find(image, b"GCC: (") {
        add("GCC", format!("version string at {a:#x}"));
    }
    if matches!(image.isa, Isa::Arm7tdmi | Isa::Arm) {
        // libgcc's _call_via_rX: BX r0; NOP; BX r1; NOP; ... The NOP is
        // MOV r8, r8 in every release that targets ARMv4T.
        let table: Vec<u8> = (0..4u16).flat_map(|r| [0x4700 | r << 3, 0x46c0]).flat_map(u16::to_le_bytes).collect();
        if let Some(a) = find(image, &table) {
            add("GCC", format!("libgcc _call_via_rX veneers at {a:#x}"));
        }
    }
    if image.platform == PlatformId::Gba {
        if let Some(a) = find(image, b"Smsh") {
            add("Nintendo AGB SDK", format!("m4a sound engine marker at {a:#x}"));
        }
        if let Some(a) = find(image, b"AGBCC") {
            add("agbcc", format!("marker at {a:#x}"));
        }
        if let Some(a) = find(image, b"Maxmod") {
            add("devkitARM", format!("Maxmod library at {a:#x}"));
        }
    }
    out
}
