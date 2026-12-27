//! Support for the Atari cartridge consoles.
//!
//! Their ROM dumps usually have no header, so [`BinaryFormat::detect`] judges
//! them by size, vectors, and the hardware registers the code uses. What it
//! concludes is stored in the image as a [`HEADER`] segment for the runtime.

pub mod a2600;
pub mod harmony;
pub mod a5200;
pub mod a7800;

pub use a2600::{Atari2600, Atari2600Rom};
pub use a5200::{Atari5200, Atari5200Rom};
pub use a7800::{Atari7800, Atari7800Rom};

use lift_core::{Segment, Window};

/// Describes the cartridge to the runtime. Not visible to the CPU. The first
/// four bytes name the console.
pub const HEADER: u64 = 0x2000_0000;

fn header(bytes: Vec<u8>) -> Segment {
    Segment { name: "header".into(), addr: HEADER, bytes, executable: false, read_only: true }
}

fn rom(name: String, addr: u64, bytes: &[u8]) -> Segment {
    Segment { name, addr, bytes: bytes.to_vec(), executable: true, read_only: true }
}

fn window(range: std::ops::Range<u64>, fixed: Option<u64>) -> Window {
    Window { range, fixed, usual: None }
}

fn count(bytes: &[u8], f: impl Fn(&[u8]) -> bool) -> usize {
    bytes.windows(3).filter(|w| f(w)).count()
}

/// Stores with an absolute address, `STA`, `STX` or `STY`, to a page.
fn stores_to_page(bytes: &[u8], page: u8) -> usize {
    count(bytes, |w| matches!(w[0], 0x8c..=0x8e | 0x9d | 0x99) && w[2] == page)
}

fn word(b: &[u8], at: usize) -> u64 {
    u16::from_le_bytes([b[at], b[at + 1]]) as u64
}

macro_rules! untimed_platform {
    ($name:ident, $vectors:expr) => {
        pub struct $name;
        impl lift_core::Platform for $name {
            /// The 6502 backend counts cycles itself.
            fn exact_interrupts(&self) -> bool {
                true
            }

            fn cycles(&self, _: lift_core::CodeAddr, _: u32) -> u32 {
                0
            }
            fn vectors(&self) -> &'static [u64] {
                $vectors
            }
            fn extract_assets(&self, _: &lift_core::Image, _: &[std::ops::Range<u64>]) -> Vec<lift_core::Asset> {
                vec![]
            }
        }
    };
}
use untimed_platform;

#[cfg(test)]
mod tests;
