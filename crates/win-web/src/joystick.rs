//! winmm's joysticks: the first gamepad that the page sees, as one with two
//! sticks, a hat and twelve buttons.

use crate::core::{global, *};

const BAD_PARAMETER: i32 = 165;
const UNPLUGGED: i32 = 167;

#[derive(Clone, Copy, Default)]
struct Pad {
    there: bool,
    /// As the standard layout of browsers numbers them, one bit each.
    buttons: u32,
    /// Across and down, of the left stick and of the right.
    sticks: [u32; 2],
}
fn pad() -> &'static mut Pad {
    global!(PAD: Pad = Pad::default())
}

/// What the page saw: the buttons, with the highest bit for a pad that is
/// there, and the two sticks.
pub fn seen(buttons: u32, left: u32, right: u32) {
    *pad() = Pad { there: buttons >> 31 != 0, buttons, sticks: [left, right] };
}

/// Its buttons in Windows's order, and its hat in hundredths of a degree.
fn state() -> (u32, u32) {
    let b = pad().buttons;
    // A, B, X, Y, the shoulders, the triggers, back, start and the sticks.
    let buttons = b & 0xfff;
    let (up, down, left, right) = (b >> 12 & 1, b >> 13 & 1, b >> 14 & 1, b >> 15 & 1);
    let hat = match (right as i32 - left as i32, down as i32 - up as i32) {
        (0, -1) => 0,
        (1, -1) => 4500,
        (1, 0) => 9000,
        (1, 1) => 13500,
        (0, 1) => 18000,
        (-1, 1) => 22500,
        (-1, 0) => 27000,
        (-1, -1) => 31500,
        _ => 0xffff,
    };
    (buttons, hat)
}

//= i32 joyGetNumDevs() => 1
//= i32 joyGetDevCapsA(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_joyGetDevCapsA(id: u32, to: u32, size: u32) -> i32 {
    if id != 0 {
        return BAD_PARAMETER;
    }
    crate::user::pump();
    if !pad().there {
        return UNPLUGGED;
    }
    let mut caps = [0u8; 404];
    let mut set = |at: usize, v: u32| caps[at..at + 4].copy_from_slice(&v.to_le_bytes());
    // The ends of the axes, the buttons, and how often it may be asked.
    for at in [40, 48, 56, 76, 84, 92] {
        set(at, 0xffff);
    }
    set(60, 12);
    set(64, 10);
    set(68, 1000);
    // It has Z, R, U and a hat of four ways.
    set(96, 1 | 2 | 4 | 16 | 32);
    set(100, 6);
    set(104, 5);
    set(108, 32);
    caps[..2].copy_from_slice(&1u16.to_le_bytes());
    caps[4..11].copy_from_slice(b"Gamepad");
    let n = size.min(404);
    bytes(to, n).copy_from_slice(&caps[..n as usize]);
    0
}
//= i32 joyGetPosEx(i32, ptr)
#[no_mangle]
pub extern "C" fn x_joyGetPosEx(id: u32, to: u32) -> i32 {
    if id != 0 || to == 0 {
        return BAD_PARAMETER;
    }
    crate::user::pump();
    let p = *pad();
    if !p.there {
        return UNPLUGGED;
    }
    let (buttons, hat) = state();
    let [left, right] = p.sticks;
    let number = buttons.count_ones();
    let values = [left & 0xffff, left >> 16, 0x7fff, right >> 16, right & 0xffff, 0x7fff, buttons, number, hat];
    for (i, v) in values.iter().enumerate() {
        write(to + 8 + 4 * i as u32, *v);
    }
    0
}
//= i32 joyGetPos(i32, ptr)
#[no_mangle]
pub extern "C" fn x_joyGetPos(id: u32, to: u32) -> i32 {
    if id != 0 || to == 0 {
        return BAD_PARAMETER;
    }
    crate::user::pump();
    if !pad().there {
        return UNPLUGGED;
    }
    let left = pad().sticks[0];
    for (i, v) in [left & 0xffff, left >> 16, 0x7fff, state().0 & 15].iter().enumerate() {
        write(to + 4 * i as u32, *v);
    }
    0
}
