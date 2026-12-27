//! Nintendo 64 machine for recompiled programs.
//!
//! Implemented: the memory map and TLB, the signal processor (RSP), which runs
//! the program's own microcode, the graphics processor (RDP), the
//! video interface, sound output, the cartridge and controller DMA, the CPU's
//! timer and interrupts, four controllers, and EEPROM and SRAM saves. The boot
//! code is replaced. Not implemented: controller paks and FlashRAM.
mod io;
mod machine;
mod rdp;
mod rsp;
mod saves;

pub use machine::{Machine, Program};
pub use rsp::recompile::source as recompile_rsp;

use lift_core::Image;
use lift_runtime::{Button, Config, Controller, Host};

/// The window; pictures of all resolutions are scaled to it.
pub const WIDTH: usize = 640;
pub const HEIGHT: usize = 480;
/// NTSC.
pub const FPS: f64 = 60.0;

/// The directions are the control stick, `X`, `Y`, `Select` and `R2` the C
/// buttons, and `L2` is Z.
const PAD: &[Button] = {
    use Button::*;
    &[Up, Down, Left, Right, A, B, L2, L, R, X, Y, Select, R2, Start]
};
pub const CONTROLLER: Controller = Controller { id: "n64", name: "Nintendo 64", players: &[PAD, PAD, PAD, PAD] };

/// A machine that interprets a program without any lifted code.
pub fn interpret(image: &Image, config: Config) -> Result<Box<Machine>, String> {
    let data = image.segments.iter().map(|s| (s.addr, &*s.bytes.clone().leak())).collect();
    let program = Program { entry: image.entry.addr, functions: &[], data };
    let host = Host::open(config, CONTROLLER, WIDTH, HEIGHT)?;
    Machine::new(program, host)
}
