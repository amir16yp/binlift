//! PlayStation machine for recompiled programs.
//!
//! Implemented: the memory map, the GPU, the GTE, the video decoder (MDEC),
//! sound without effects, the CD-ROM drive, DMA, root counters, interrupts, digital controllers,
//! memory cards and a replacement for the BIOS. Not implemented: XA and
//! CD audio, reverberation, analogue controllers, and cycle-exact timing.

mod bios;
mod card;
mod cdrom;
mod gpu;
mod gte;
mod io;
mod machine;
mod mdec;
mod spu;

pub use machine::Ps1;

use lift_core::Image;
use lift_runtime::abi::Program;
use lift_runtime::{Button, Config, Controller, Host};
use std::io::Cursor;
use std::path::{Path, PathBuf};

/// The window; pictures of all resolutions are scaled to it.
pub const WIDTH: usize = 640;
pub const HEIGHT: usize = 480;
/// NTSC.
pub const FPS: f64 = 59.94;

const PAD: &[Button] = {
    use Button::*;
    &[Up, Down, Left, Right, A, B, X, Y, L, R, L2, R2, Start, Select]
};
pub const CONTROLLER: Controller = Controller { id: "ps1", name: "PlayStation", players: &[PAD, PAD] };

pub use cdrom::Media;

pub fn open_disc(path: Option<PathBuf>) -> Result<Option<Media>, String> {
    let Some(path) = path else { return Ok(None) };
    let path = lift_ps1::disc::image_path(&path);
    let fail = |e: std::io::Error| format!("cannot read the disc {}: {e}", path.display());
    let file = std::fs::File::open(&path).map_err(fail)?;
    lift_ps1::disc::Disc::open(Box::new(file) as Box<dyn cdrom::Image>).map(Some).map_err(fail)
}

/// The disc image next to a program: of its name, or called `disc`.
pub fn disc_beside(program: &Path) -> Option<PathBuf> {
    ["cue", "bin", "iso"]
        .iter()
        .flat_map(|e| [program.with_extension(e), program.with_file_name(format!("disc.{e}"))])
        .find(|p| p.exists())
}

/// A machine that interprets a program without any lifted code. `disc` is the
/// image to read from, if the program did not come from `--disc`.
pub fn interpret(image: &Image, mut config: Config, disc: Option<Vec<u8>>) -> Result<Box<Ps1>, String> {
    let data = image.segments.iter().map(|s| (s.addr, &*s.bytes.clone().leak())).collect();
    let program = Program { entry: image.entry.addr, functions: &[], data };
    let media = match config.disc.take() {
        Some(path) => open_disc(Some(path))?,
        None => disc
            .map(|d| lift_ps1::disc::Disc::open(Box::new(Cursor::new(d)) as Box<dyn cdrom::Image>))
            .transpose()
            .map_err(|e| e.to_string())?,
    };
    let host = Host::open(config, CONTROLLER, WIDTH, HEIGHT)?;
    Ok(Ps1::new(program, host, media))
}
