//! Running programs without lifting them.

use crate::registry;
use anyhow::{anyhow, Context, Result};
use lift_core::PlatformId;
use lift_runtime::abi::Program;
use lift_runtime::Config;

/// Run a ROM in the interpreter until the host stops it.
pub fn interpret(bytes: &[u8], mut config: Config) -> Result<()> {
    let image = registry::load(bytes)?;
    let run = |e: String| anyhow!(e);
    if image.format == "GBA ROM" {
        config.fps = gba_runtime::FPS;
        gba_runtime::Gba::interpret(bytes, config).map_err(run)?.run();
        return Ok(());
    }
    let is_game_boy = image.platform == PlatformId::GameBoy;
    if image.platform == PlatformId::PlayStation {
        config.fps = ps1_machine::FPS;
        let disc = (image.format == "PlayStation disc").then(|| bytes.to_vec());
        ps1_machine::interpret(&image, config, disc).map_err(run)?.run();
        return Ok(());
    }
    if image.platform == PlatformId::N64 {
        config.fps = n64_machine::FPS;
        n64_machine::interpret(&image, config).map_err(run)?.run();
        return Ok(());
    }
    if image.platform == PlatformId::Ps2 {
        config.fps = ps2_machine::FPS;
        ps2_machine::interpret(&image, config).map_err(run)?.run();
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
    if image.platform == PlatformId::MegaDrive {
        return megadrive_machine::play(program, config).map_err(run);
    }
    if image.platform == PlatformId::Snes {
        return snes_machine::play(program, config).map_err(run);
    }
    if image.platform == PlatformId::MasterSystem {
        return sms_runtime::play(program, config).map_err(run);
    }
    if is_game_boy {
        return gb_runtime::play(program, config).map_err(run);
    }
    let console = registry::console(&program.data).context("no runtime for this platform")?;
    mos6502_machine::play(program, console, config).map_err(run)
}
