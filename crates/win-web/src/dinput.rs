//! DirectInput 1 to 8: the keyboard and the mouse. There are no game
//! controllers.

use crate::com;
use crate::core::{global, *};
use crate::{host, kernel, user};
use std::collections::{BTreeMap, BTreeSet};

//= i32 DirectInput8Create(i32, i32, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_DirectInput8Create(_instance: u32, _version: u32, _iid: u32, to: u32, _outer: u32) -> i32 {
    write(to, com::create("IDirectInput8"));
    0
}
// The interfaces before version 8 have the methods of its first ones, so they
// are the same functions. Only version 7 has one of its own.

/// Factories and devices of a version before 8, which number types otherwise.
fn older() -> &'static mut BTreeSet<u32> {
    global!(OLDER: BTreeSet<u32> = BTreeSet::new())
}
fn old_factory() -> u32 {
    let mut table: Vec<u32> = ["QueryInterface", "AddRef", "Release"].iter().map(|m| named(&format!("IUnknown_{m}"))).collect();
    table.extend(
        ["CreateDevice", "EnumDevices", "GetDeviceStatus", "RunControlPanel", "Initialize", "FindDevice"]
            .iter()
            .map(|m| named(&format!("IDirectInput8_{m}"))),
    );
    table.push(named("IDirectInput7_CreateDeviceEx"));
    let t = alloc(4 * table.len() as u32);
    table.iter().enumerate().for_each(|(i, f)| write(t + 4 * i as u32, *f));
    let object = alloc(8);
    write(object, t);
    com::add_ref(object);
    older().insert(object);
    object
}
//= i32 DirectInputCreateA(i32, i32, ptr, ptr)
//= i32 DirectInputCreateW(i32, i32, ptr, ptr) = x_DirectInputCreateA
#[no_mangle]
pub extern "C" fn x_DirectInputCreateA(_instance: u32, _version: u32, to: u32, _outer: u32) -> i32 {
    write(to, old_factory());
    0
}
//= i32 DirectInputCreateEx(i32, i32, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_DirectInputCreateEx(_instance: u32, _version: u32, _iid: u32, to: u32, _outer: u32) -> i32 {
    write(to, old_factory());
    0
}
//= i32 IDirectInput7_CreateDeviceEx(ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectInput7_CreateDeviceEx(this: u32, guid: u32, _iid: u32, to: u32, outer: u32) -> i32 {
    x_IDirectInput8_CreateDevice(this, guid, to, outer)
}

/// The type of the mouse or the keyboard, as the version numbers it.
fn kind_of(mouse: bool, old: bool) -> u32 {
    match (mouse, old) {
        (true, false) => 0x112,
        (false, false) => 0x113,
        (true, true) => 0x202,
        (false, true) => 0x403,
    }
}

/// `DIDEVICEINSTANCEA` of the mouse or the keyboard.
fn describe(mouse: bool, old: bool, to: u32, size: u32) {
    bytes(to, size).fill(0);
    write(to, size);
    for offset in [4, 20] {
        for (i, v) in [0x6f1d_2b61 - mouse as u32, 0x11cf_d5a0, 0x4544_c7bf, 0x0000_5453].iter().enumerate() {
            write(to + offset + 4 * i as u32, *v);
        }
    }
    write(to + 36, kind_of(mouse, old));
    let name: &[u8] = if mouse { b"Mouse" } else { b"Keyboard" };
    put_str(to + 40, 260, name);
    put_str(to + 300, 260, name);
}
//= i32 IDirectInput8_EnumDevices(ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirectInput8_EnumDevices(
    this: u32,
    class: u32,
    callback: u32,
    reference: u32,
    _flags: u32,
) -> i32 {
    let at = alloc(580);
    for (mouse, classes) in [(true, [2, 0x12]), (false, [3, 0x13])] {
        if class != 0 && !classes.contains(&class) {
            continue;
        }
        describe(mouse, older().contains(&this), at, 580);
        if call(callback, &[at, reference]) == 0 {
            break;
        }
    }
    free(at);
    0
}

// ---- Devices --------------------------------------------------------------------

#[derive(Clone)]
struct Device {
    mouse: bool,
    /// How far the mouse had gone when this was last asked.
    last: [i32; 3],
    /// What buttons and keys were last said to be, by where they are in the data.
    told: Vec<u8>,
    sequence: u32,
    buffered: u32,
    /// The event to set when something happens.
    event: i64,
}

fn devices() -> &'static mut BTreeMap<u32, Device> {
    global!(DEVICES: BTreeMap<u32, Device> = BTreeMap::new())
}
fn device(this: u32) -> &'static mut Device {
    devices().get_mut(&this).unwrap_or_else(|| die("binlift: not an input device"))
}

/// There was input: set the events of those who wait for it.
pub fn happened() {
    devices().values().filter(|d| d.event != 0).for_each(|d| {
        kernel::set_event(d.event, true);
    });
}

/// Look for input, if a thread may be waiting for it.
pub fn watch() {
    if devices().values().any(|d| d.event != 0) {
        user::pump();
    }
}

//= i32 IDirectInput8_CreateDevice(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectInput8_CreateDevice(this: u32, guid: u32, to: u32, _outer: u32) -> i32 {
    let mouse = match read::<u32>(guid) {
        0x6f1d_2b60 => true,
        0x6f1d_2b61 => false,
        _ => {
            put(to, 0u32);
            return 0x8004_0154u32 as i32;
        }
    };
    let object = com::create("IDirectInputDevice8");
    if older().contains(&this) {
        older().insert(object);
    }
    let told = vec![0; 256];
    devices().insert(object, Device { mouse, last: user::moved(), told, sequence: 0, buffered: 0, event: 0 });
    write(to, object);
    0
}
//= i32 IDirectInput8_GetDeviceStatus(ptr, ptr) => 0
//= i32 IDirectInput8_RunControlPanel(ptr, i32, i32) => 0
//= i32 IDirectInput8_Initialize(ptr, i32, i32) => 0
//= i32 IDirectInput8_FindDevice(ptr, ptr, ptr, ptr) => -2147221164
//= i32 IDirectInputDevice8_RunControlPanel(ptr, i32, i32) => 0
//= i32 IDirectInputDevice8_Initialize(ptr, i32, i32, ptr) => 0
//= i32 IDirectInputDevice8_SetDataFormat(ptr, ptr) => 0
//= i32 IDirectInputDevice8_SetCooperativeLevel(ptr, i32, i32) => 0
//= i32 IDirectInputDevice8_Poll(ptr) => 0
// Nothing pushes back.
//= i32 IDirectInputDevice8_CreateEffect(ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IDirectInputDevice8_EnumEffects(ptr, i32, i32, i32) => 0
//= i32 IDirectInputDevice8_SendForceFeedbackCommand(ptr, i32) => -2147467263
//= i32 IDirectInputDevice8_EnumCreatedEffectObjects(ptr, i32, i32, i32) => 0

//= i32 IDirectInputDevice8_SetProperty(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectInputDevice8_SetProperty(this: u32, what: u32, value: u32) -> i32 {
    // The size of the buffer is the number 1 in place of an identifier.
    if what == 1 {
        device(this).buffered = read(value + 16);
    }
    0
}
//= i32 IDirectInputDevice8_GetProperty(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectInputDevice8_GetProperty(this: u32, what: u32, to: u32) -> i32 {
    let d = device(this);
    let value = match what {
        1 => d.buffered,
        // Axes say how far they moved.
        2 => 1,
        // How finely: a notch of the wheel is 120.
        3 => if d.mouse && read::<u32>(to + 8) == 8 { 120 } else { 1 },
        4 => {
            write(to + 20, i32::MAX);
            i32::MIN as u32
        }
        8 => 0,
        _ => return 0x8000_4001u32 as i32,
    };
    write(to + 16, value);
    0
}
// The page holds the mouse while the program has it, since on the screen it
// would come to an edge.
//= i32 IDirectInputDevice8_Acquire(ptr)
#[no_mangle]
pub extern "C" fn x_IDirectInputDevice8_Acquire(this: u32) -> i32 {
    let d = device(this);
    d.last = user::moved();
    if d.mouse {
        unsafe { host::blw_mouse(1) };
    }
    0
}
//= i32 IDirectInputDevice8_Unacquire(ptr)
#[no_mangle]
pub extern "C" fn x_IDirectInputDevice8_Unacquire(this: u32) -> i32 {
    if device(this).mouse {
        unsafe { host::blw_mouse(0) };
    }
    0
}
//= i32 IDirectInputDevice8_SetEventNotification(ptr, i64)
#[no_mangle]
pub extern "C" fn x_IDirectInputDevice8_SetEventNotification(this: u32, event: i64) -> i32 {
    device(this).event = event;
    0
}

/// Whether what is at `at` in the data is down: a scan code, or a button of the
/// mouse after its three axes.
fn down(mouse: bool, at: u32) -> u8 {
    let is = if mouse {
        [1, 2, 4, 5, 6].get(at.wrapping_sub(12) as usize).is_some_and(|k| user::key_down(*k))
    } else {
        user::scan_down(at as u8)
    };
    (is as u8) << 7
}

//= i32 IDirectInputDevice8_GetDeviceState(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectInputDevice8_GetDeviceState(this: u32, size: u32, to: u32) -> i32 {
    let now = user::moved();
    let d = device(this);
    bytes(to, size).fill(0);
    if d.mouse && size >= 16 {
        for i in 0..3 {
            write(to + 4 * i as u32, now[i] - d.last[i]);
        }
        d.last = now;
    }
    for at in if d.mouse { 12 } else { 0 }..size.min(256) {
        write(to + at, down(d.mouse, at));
    }
    0
}
//= i32 IDirectInputDevice8_GetDeviceData(ptr, i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirectInputDevice8_GetDeviceData(this: u32, size: u32, to: u32, count: u32, flags: u32) -> i32 {
    let now = user::moved();
    let room = read::<u32>(count);
    let peek = flags & 1 != 0;
    let mut d = device(this).clone();
    let mut changes = Vec::new();
    if d.mouse {
        for i in 0..3 {
            if now[i] != d.last[i] && (changes.len() as u32) < room {
                changes.push((4 * i as u32, (now[i] - d.last[i]) as u32));
                d.last[i] = now[i];
            }
        }
    }
    for at in if d.mouse { 12..20 } else { 0..256 } {
        let v = down(d.mouse, at);
        if v != d.told[at as usize] && (changes.len() as u32) < room {
            changes.push((at, v as u32));
            d.told[at as usize] = v;
        }
    }
    for (i, (at, v)) in changes.iter().enumerate() {
        d.sequence += 1;
        if to != 0 {
            let entry = to + size * i as u32;
            bytes(entry, size).fill(0);
            for (n, v) in [*at, *v, kernel::x_GetTickCount() as u32, d.sequence].iter().enumerate() {
                write(entry + 4 * n as u32, *v);
            }
        }
    }
    write(count, changes.len() as u32);
    if !peek {
        *device(this) = d;
    }
    0
}
//= i32 IDirectInputDevice8_GetCapabilities(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectInputDevice8_GetCapabilities(this: u32, to: u32) -> i32 {
    let size = read::<u32>(to);
    bytes(to + 4, size.saturating_sub(4)).fill(0);
    let mouse = device(this).mouse;
    let kind = kind_of(mouse, older().contains(&this));
    let values = if mouse { [1, kind, 3, 8] } else { [1, kind, 0, 256u32] };
    for (i, v) in values.iter().enumerate() {
        write(to + 4 + 4 * i as u32, *v);
    }
    0
}

// ---- What the devices are made of -----------------------------------------------

/// `DIDEVICEOBJECTINSTANCEA`.
const OBJECT: u32 = 316;

/// Describe object `n` at `to`, unless there is none. The keyboard's are its
/// keys, at their scan codes; the mouse has three axes and eight buttons.
fn object(mouse: bool, n: u32, to: u32, size: u32) -> Option<(u32, u32)> {
    let (id, at, kind, name) = if !mouse {
        let key = user::key_of(u8::try_from(n).ok()?);
        if key == 0 {
            return None;
        }
        let name = if key.is_ascii_alphanumeric() && key < 0x60 { (key as char).to_string() } else { format!("Key {n}") };
        (0x5572_8220, n, 4 | n << 8, name)
    } else if n < 3 {
        (0xa36d_02e0 + n, 4 * n, 1 | n << 8, ["X-axis", "Y-axis", "Wheel"][n as usize].to_string())
    } else if n < 11 {
        (0xa36d_02f0, 9 + n, 4 | n << 8, format!("Button {}", n - 3))
    } else {
        return None;
    };
    if to != 0 {
        bytes(to, size).fill(0);
        for (i, v) in [size, id, 0x11cf_c9f3, 0x4544_c7bf, 0x0000_5453, at, kind].iter().enumerate() {
            write(to + 4 * i as u32, *v);
        }
        put_str(to + 32, 260.min(size - 32), name.as_bytes());
    }
    Some((at, kind))
}
//= i32 IDirectInputDevice8_EnumObjects(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirectInputDevice8_EnumObjects(this: u32, callback: u32, reference: u32, flags: u32) -> i32 {
    let mouse = device(this).mouse;
    let at = alloc(OBJECT);
    for n in 0..256 {
        let Some((_, kind)) = object(mouse, n, at, OBJECT) else { continue };
        if flags & 0xff != 0 && flags & kind & 0xff == 0 {
            continue;
        }
        if call(callback, &[at, reference]) == 0 {
            break;
        }
    }
    free(at);
    0
}
// `how` 1 names an object by where it is in the data, 2 by its number.
//= i32 IDirectInputDevice8_GetObjectInfo(ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirectInputDevice8_GetObjectInfo(this: u32, to: u32, what: u32, how: u32) -> i32 {
    let mouse = device(this).mouse;
    let is = |(at, kind): (u32, u32)| how == 1 && at == what || how == 2 && kind == what & 0x00ff_ff0f;
    match (0..256).find(|&n| object(mouse, n, 0, 0).is_some_and(is)) {
        Some(n) => {
            object(mouse, n, to, read::<u32>(to).clamp(36, OBJECT));
            0
        }
        None => 0x8007_0002u32 as i32,
    }
}
//= i32 IDirectInputDevice8_GetDeviceInfo(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectInputDevice8_GetDeviceInfo(this: u32, to: u32) -> i32 {
    // The structure of version 3 ends after the names.
    describe(device(this).mouse, older().contains(&this), to, read::<u32>(to).clamp(560, 1100));
    0
}
