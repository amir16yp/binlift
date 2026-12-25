//! Running programs without lifting them.

use crate::registry;
use anyhow::{anyhow, Context, Result};
use lift_core::PlatformId;
use lift_runtime::abi::Program;
use lift_runtime::{Config, Host};
use mos6502_machine::Machine;

/// Run a ROM in the interpreter until the host stops it.
pub fn interpret(bytes: &[u8], mut config: Config) -> Result<()> {
    let image = registry::load(bytes)?;
    let run = |e: String| anyhow!(e);
    if image.format == "GBA ROM" {
        config.fps = gba_runtime::FPS;
        gba_runtime::Gba::interpret(bytes, config).map_err(run)?.run();
        return Ok(());
    }
    anyhow::ensure!(
        !matches!(image.platform, PlatformId::Generic | PlatformId::Gba),
        "{} files cannot be interpreted",
        image.format
    );
    // The program is needed until the process ends, or a test does.
    let data = image.segments.into_iter().map(|s| (s.addr, &*s.bytes.leak())).collect();
    let program = Program { entry: image.entry.addr, functions: &[], data };
    let console = registry::console(&program.data).context("no runtime for this platform")?;
    config.fps = console.fps;
    let host = Host::open(config, console.controller, console.width, console.height).map_err(run)?;
    Machine::new(program, console, host).map_err(run)?.run();
    Ok(())
}
