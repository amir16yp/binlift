//! winmm's mixer: one, of the speakers and the waves that play on them, each with
//! a volume and a mute. The page applies both to all its sound.

use crate::core::{global, *};
use crate::host;

const BAD_DEVICE: i32 = 2;
const BAD_PARAMETER: i32 = 11;
const NO_LINE: i32 = 1024;
const NO_CONTROL: i32 = 1025;

/// The speakers, and their one source.
const SPEAKERS: u32 = 0xffff_0000;
const WAVES: u32 = 0x0000_0000;
const VOLUME: u32 = 0x5003_0001;
const MUTE: u32 = 0x2001_0002;

/// Of the speakers and of the waves: two volumes and whether it is mute.
struct Lines {
    volume: [[u32; 2]; 2],
    mute: [bool; 2],
}
fn lines() -> &'static mut Lines {
    global!(LINES: Lines = Lines { volume: [[0xffff; 2]; 2], mute: [false; 2] })
}

fn apply() {
    let l = lines();
    let side = |s: usize| {
        if l.mute[0] || l.mute[1] {
            0.0
        } else {
            (l.volume[0][s] as f32 / 65535.0) * (l.volume[1][s] as f32 / 65535.0)
        }
    };
    unsafe { host::blw_volume(side(0), side(1)) }
}

fn name(to: u32, room: u32, text: &str) {
    bytes(to, room).fill(0);
    bytes(to, text.len() as u32).copy_from_slice(text.as_bytes());
}

/// `MIXERLINEA` of the speakers or of the waves.
fn line(to: u32, waves: bool) {
    let size = read::<u32>(to);
    bytes(to + 4, size.min(168) - 4).fill(0);
    write(to + 4, 0u32);
    write(to + 8, if waves { 0u32 } else { u32::MAX });
    write(to + 12, if waves { WAVES } else { SPEAKERS });
    // Active, and a source.
    write(to + 16, if waves { 0x8000_0001u32 } else { 1 });
    write(to + 24, if waves { 0x1008u32 } else { 4 });
    write(to + 28, 2u32);
    write(to + 32, !waves as u32);
    write(to + 36, 2u32);
    let text = if waves { "Wave" } else { "Speakers" };
    name(to + 40, 16, text);
    name(to + 56, 64, text);
    // It plays waves.
    write(to + 120, 1u32);
    write(to + 128, 1u16);
    write(to + 130, 100u16);
    name(to + 136, 32, "Speaker");
}

/// `MIXERCONTROLA`: a line's volume is its number doubled, its mute the next.
fn control(to: u32, size: u32, id: u32) {
    bytes(to, size).fill(0);
    let mute = id & 1 != 0;
    write(to, size);
    write(to + 4, id);
    write(to + 8, if mute { MUTE } else { VOLUME });
    let text = if mute { "Mute" } else { "Volume" };
    name(to + 20, 16, text);
    name(to + 36, 64, text);
    write(to + 104, if mute { 1u32 } else { 0xffff });
    write(to + 124, if mute { 0u32 } else { 0x200 });
}

//= i32 mixerGetNumDevs() => 1
//= i32 mixerOpen(ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_mixerOpen(to: u32, device: u32, _callback: u32, _instance: u32, flags: u32) -> i32 {
    // By its number, or by that of a wave device.
    if flags >> 28 == 0 && device != 0 {
        return BAD_DEVICE;
    }
    put(to, 0x6_0000u32);
    0
}
//= i32 mixerClose(i32) => 0
//= i32 mixerGetID(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_mixerGetID(_h: u32, to: u32, _flags: u32) -> i32 {
    write(to, 0u32);
    0
}
//= i32 mixerGetDevCapsA(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_mixerGetDevCapsA(_device: u32, to: u32, size: u32) -> i32 {
    let mut caps = [0u8; 48];
    caps[..2].copy_from_slice(&1u16.to_le_bytes());
    caps[2..4].copy_from_slice(&100u16.to_le_bytes());
    caps[5] = 1;
    caps[8..15].copy_from_slice(b"Speaker");
    caps[44] = 1;
    let n = size.min(48);
    bytes(to, n).copy_from_slice(&caps[..n as usize]);
    0
}
//= i32 mixerGetLineInfoA(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_mixerGetLineInfoA(_h: u32, to: u32, flags: u32) -> i32 {
    if to == 0 || read::<u32>(to) < 168 {
        return BAD_PARAMETER;
    }
    let waves = match flags & 0xf {
        0 if read::<u32>(to + 4) == 0 => false,
        1 if read::<u32>(to + 4) == 0 && read::<u32>(to + 8) == 0 => true,
        2 if matches!(read::<u32>(to + 12), SPEAKERS | WAVES) => read::<u32>(to + 12) == WAVES,
        3 if matches!(read::<u32>(to + 24), 4 | 0x1008) => read::<u32>(to + 24) == 0x1008,
        // By what it plays on.
        4 if read::<u32>(to + 120) == 1 => false,
        _ => return NO_LINE,
    };
    line(to, waves);
    0
}
//= i32 mixerGetLineControlsA(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_mixerGetLineControlsA(_h: u32, to: u32, flags: u32) -> i32 {
    if to == 0 || read::<u32>(to) < 24 {
        return BAD_PARAMETER;
    }
    let (which, size, into): (u32, u32, u32) = (read(to + 8), read(to + 16), read(to + 20));
    let base = match read::<u32>(to + 4) {
        SPEAKERS => 0,
        WAVES => 2,
        _ if flags & 0xf == 1 => 0,
        _ => return NO_LINE,
    };
    if size < 148 {
        return BAD_PARAMETER;
    }
    match flags & 0xf {
        0 => {
            if read::<u32>(to + 12) != 2 {
                return BAD_PARAMETER;
            }
            control(into, size, base);
            control(into + size, size, base + 1);
        }
        1 if which < 4 => control(into, size, which),
        2 if which == VOLUME || which == MUTE => control(into, size, base + (which == MUTE) as u32),
        _ => return NO_CONTROL,
    }
    0
}
//= i32 mixerGetControlDetailsA(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_mixerGetControlDetailsA(_h: u32, to: u32, _flags: u32) -> i32 {
    let (id, channels, into): (u32, u32, u32) = (read(to + 4), read(to + 8), read(to + 20));
    if id >= 4 || !(1..=2).contains(&channels) {
        return NO_CONTROL;
    }
    let (l, which) = (lines(), id as usize / 2);
    for c in 0..channels {
        // Of one channel, the louder of the two.
        let value = if id & 1 != 0 {
            l.mute[which] as u32
        } else if channels == 1 {
            l.volume[which][0].max(l.volume[which][1])
        } else {
            l.volume[which][c as usize]
        };
        write(into + 4 * c, value);
    }
    0
}
//= i32 mixerSetControlDetails(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_mixerSetControlDetails(_h: u32, from: u32, _flags: u32) -> i32 {
    let (id, channels, at): (u32, u32, u32) = (read(from + 4), read(from + 8), read(from + 20));
    if id >= 4 || !(1..=2).contains(&channels) {
        return NO_CONTROL;
    }
    let (l, which) = (lines(), id as usize / 2);
    if id & 1 != 0 {
        l.mute[which] = read::<u32>(at) != 0;
    } else {
        for c in 0..2 {
            l.volume[which][c] = read::<u32>(at + 4 * (c as u32).min(channels - 1)).min(0xffff);
        }
    }
    apply();
    0
}
