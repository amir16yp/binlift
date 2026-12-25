//! Game Boy Advance machine for recompiled cartridges.
//!
//! Implemented: the memory map, the scanline renderer (all six video modes,
//! sprites, windows, blending), timers, DMA, interrupts, buttons, the BIOS
//! calls, and SRAM/Flash saves. Not implemented: sound output, EEPROM saves,
//! the link port, and cycle-exact timing.

mod bios;
mod bus;
mod ffi;
mod io;
mod machine;
mod ppu;
mod save;

pub use machine::Gba;

pub const WIDTH: usize = 240;
pub const HEIGHT: usize = 160;
/// 16.78 MHz / 280896 cycles per frame.
pub const FPS: f64 = 59.7275;
