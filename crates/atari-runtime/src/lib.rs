//! Atari 2600, 5200 and 7800 (NTSC) for recompiled cartridges.
//!
//! Only one joystick is connected, and no paddles.

mod a2600;
mod a5200;
mod a7800;
mod harmony;
mod palette;
mod pokey;
mod riot;
mod thumb;
mod tia;
mod tia_sound;

use lift_atari::HEADER;
use mos6502_machine::{Console, Data};

pub static CONSOLES: [&Console; 3] = [&a2600::CONSOLE, &a5200::CONSOLE, &a7800::CONSOLE];

fn header<'a>(data: &Data<'a>) -> Option<&'a [u8]> {
    data.iter().find(|d| d.0 == HEADER).map(|d| d.1)
}

/// The code of the processor on a cartridge, recompiled: its name and LLVM IR.
pub fn recompile_coprocessor(data: &Data) -> Option<(&'static str, &'static str, String)> {
    let rom = data.iter().find(|d| d.0 == lift_atari::a2600::WHOLE)?.1;
    let h = lift_atari::harmony::Harmony::identify(rom)?;
    let calls = if h.kind == lift_atari::harmony::Kind::Cdf0 { 0x6e0 } else { 0x750 };
    let ir = harmony::recompile(rom, h.entry, calls)?;
    Some(("Harmony's ARM", "harmony", ir))
}

/// The console a program is for, if it is one of these.
pub fn console(data: &Data) -> Option<&'static Console> {
    match header(data)?.get(..4)? {
        b"2600" => Some(&a2600::CONSOLE),
        b"5200" => Some(&a5200::CONSOLE),
        b"7800" => Some(&a7800::CONSOLE),
        _ => None,
    }
}
