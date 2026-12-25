//! Atari 2600, 5200 and 7800 (NTSC) for recompiled cartridges.
//!
//! Only one joystick is connected, and no paddles.

mod a2600;
mod a5200;
mod a7800;
mod palette;
mod pokey;
mod riot;
mod tia;
mod tia_sound;

use lift_atari::HEADER;
use mos6502_machine::{Console, Data};

pub static CONSOLES: [&Console; 3] = [&a2600::CONSOLE, &a5200::CONSOLE, &a7800::CONSOLE];

fn header<'a>(data: &Data<'a>) -> Option<&'a [u8]> {
    data.iter().find(|d| d.0 == HEADER).map(|d| d.1)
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
