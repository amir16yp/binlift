//! PlayStation 2 machine for recompiled programs.
//!
//! Implemented: main memory and scratchpad, the kernel's calls (threads,
//! semaphores, alarms, interrupt handlers and the rest), the DMA controller, the
//! graphics interface (GIF) and the graphics synthesizer (drawn by the graphics
//! card, or the processor), the direct transfers of VIF1, the timers, the debug
//! serial port, microprograms of both vector units, the video decoder (IPU), the
//! sound processor, memory cards as folders, and stand-ins for the second
//! processor's disc, file, module, controller, memory card and sound services.
//!
//! Not implemented: running the second processor's own modules, and with them
//! games' own sound drivers; reverberation; antialiasing; interleaved DMA; and
//! the memory management unit.

mod gs;
mod hw;
mod iop;
mod ipu;
mod link;
mod memcard;
mod spu2;
mod sub;
mod tlb;
pub use sub::Sub;
mod kernel;
mod machine;
mod raster;
mod vif;

pub use machine::{Machine, Program};

use lift_core::Image;
use lift_runtime::{Button, Config, Controller, Host};

pub const WIDTH: usize = 640;
pub const HEIGHT: usize = 448;
/// NTSC.
pub const FPS: f64 = 60.0;

const PAD: &[Button] = {
    use Button::*;
    &[Up, Down, Left, Right, A, B, X, Y, L, R, L2, R2, Start, Select]
};
pub const CONTROLLER: Controller = Controller { id: "ps2", name: "PlayStation 2", players: &[PAD] };

/// A machine that interprets a program without any lifted code.
pub fn interpret(image: &Image, config: Config) -> Result<Box<Machine>, String> {
    let data = image.segments.iter().map(|s| (s.addr, &*s.bytes.clone().leak())).collect();
    let program = Program { entry: image.entry.addr, functions: &[], data };
    let host = Host::open(config, CONTROLLER, WIDTH, HEIGHT)?;
    Machine::new(program, host)
}
