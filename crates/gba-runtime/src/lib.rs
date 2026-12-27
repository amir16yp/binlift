//! Game Boy Advance machine for recompiled cartridges.
//!
//! Implemented: the memory map, the scanline renderer (all six video modes,
//! sprites, windows, blending), all sound channels, timers, DMA, interrupts,
//! buttons, the BIOS calls, and SRAM/Flash saves. Not implemented: the sound
//! driver in the BIOS, EEPROM saves, the link port, and cycle-exact timing.

mod bios;
mod bus;
mod ffi;
mod io;
mod machine;
mod ppu;
mod save;
mod sound;

use lift_runtime::{Button, Controller};
pub use machine::{Gba, Observed, RamCode};

pub const WIDTH: usize = 240;
pub const HEIGHT: usize = 160;
/// 16.78 MHz / 280896 cycles per frame.
pub const FPS: f64 = 59.7275;
pub const CONTROLLER: Controller = Controller {
    id: "gba",
    name: "Game Boy Advance",
    players: {
        use Button::*;
        &[&[Up, Down, Left, Right, A, B, L, R, Start, Select]]
    },
};
