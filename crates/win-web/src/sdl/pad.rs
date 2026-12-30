//! The first gamepad, as SDL's joystick and game controller.

use super::events::push;
use crate::core::{global, *};

#[derive(Default)]
struct Pad {
    there: bool,
    buttons: [bool; 15],
    axes: [i16; 6],
    handle: u32,
}

fn pad() -> &'static mut Pad {
    global!(PAD: Pad = Pad::default())
}

/// The browser's buttons of SDL's, in SDL's order.
const BUTTONS: [u32; 15] = [0, 1, 2, 3, 8, 16, 9, 10, 11, 4, 5, 12, 13, 14, 15];

/// What the page says of the gamepad: its buttons, with the last bit set if
/// there is one, and its two sticks.
pub fn seen(buttons: u32, left: u32, right: u32) {
    let there = buttons >> 31 != 0;
    let was = pad().there;
    pad().there = there;
    if there && !was {
        // Both a joystick and a controller were added.
        push(0x605, &[0]);
        push(0x653, &[0]);
    }
    for (n, &b) in BUTTONS.iter().enumerate() {
        let down = there && buttons >> b & 1 != 0;
        if pad().buttons[n] != down {
            pad().buttons[n] = down;
            push(if down { 0x651 } else { 0x652 }, &[0, n as u32 | (down as u32) << 8]);
        }
    }
    let axis = |v: u32| if there { (v as i32 - 32768).clamp(-32768, 32767) as i16 } else { 0 };
    let trigger = |b: u32| if there && buttons >> b & 1 != 0 { 32767 } else { 0 };
    let now = [axis(left & 0xffff), axis(left >> 16), axis(right & 0xffff), axis(right >> 16), trigger(6), trigger(7)];
    for (n, &v) in now.iter().enumerate() {
        if pad().axes[n] != v {
            pad().axes[n] = v;
            push(0x650, &[0, n as u32, v as u16 as u32]);
        }
    }
    if !there && was {
        push(0x654, &[0]);
        push(0x606, &[0]);
    }
}

//= i32 SDL_NumJoysticks()
#[no_mangle]
pub extern "C" fn x_SDL_NumJoysticks() -> i32 {
    super::events::pump();
    pad().there as i32
}

//= i32 SDL_IsGameController(i32)
#[no_mangle]
pub extern "C" fn x_SDL_IsGameController(index: i32) -> i32 {
    (index == 0 && pad().there) as i32
}

//= ptr SDL_GameControllerOpen(i32)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerOpen(index: i32) -> u32 {
    if x_SDL_IsGameController(index) == 0 {
        super::fail("there is no such controller");
        return 0;
    }
    if pad().handle == 0 {
        pad().handle = alloc(4);
    }
    pad().handle
}

//= void SDL_GameControllerClose(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerClose(_controller: u32) {}

//= i32 SDL_GameControllerGetAttached(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerGetAttached(controller: u32) -> i32 {
    (controller != 0 && pad().there) as i32
}

//= void SDL_GameControllerUpdate()
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerUpdate() {
    super::events::pump();
}

//= i32 SDL_GameControllerEventState(i32)
//= i32 SDL_JoystickEventState(i32) = x_SDL_GameControllerEventState
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerEventState(_state: i32) -> i32 {
    1
}

//= i32 SDL_GameControllerGetButton(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerGetButton(_controller: u32, button: i32) -> i32 {
    pad().buttons.get(button as usize).is_some_and(|&b| b) as i32
}

//= i32 SDL_GameControllerGetAxis(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerGetAxis(_controller: u32, axis: i32) -> i32 {
    pad().axes.get(axis as usize).map_or(0, |&v| v as i32)
}

// ---- As a joystick -----------------------------------------------------------

const NAME: &str = "Browser gamepad";

/// The identity of every gamepad here: "browser gamepad" and no more.
const GUID: [u8; 16] = *b"browsergamepad\0\0";

//= ptr SDL_JoystickOpen(i32)
#[no_mangle]
pub extern "C" fn x_SDL_JoystickOpen(index: i32) -> u32 {
    x_SDL_GameControllerOpen(index)
}
//= void SDL_JoystickClose(ptr) => 0
//= void SDL_JoystickUpdate() = x_SDL_GameControllerUpdate
//= i32 SDL_JoystickGetAttached(ptr) = x_SDL_GameControllerGetAttached
//= ptr SDL_JoystickName(ptr)
//= ptr SDL_GameControllerName(ptr) = x_SDL_JoystickName
#[no_mangle]
pub extern "C" fn x_SDL_JoystickName(joystick: u32) -> u32 {
    if joystick == 0 {
        0
    } else {
        super::constant(NAME)
    }
}
//= ptr SDL_JoystickNameForIndex(i32)
//= ptr SDL_GameControllerNameForIndex(i32) = x_SDL_JoystickNameForIndex
#[no_mangle]
pub extern "C" fn x_SDL_JoystickNameForIndex(index: i32) -> u32 {
    if x_SDL_IsGameController(index) == 0 {
        0
    } else {
        super::constant(NAME)
    }
}
//= i32 SDL_JoystickInstanceID(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_JoystickInstanceID(joystick: u32) -> i32 {
    if joystick == 0 {
        -1
    } else {
        0
    }
}
//= ptr SDL_JoystickFromInstanceID(i32)
//= ptr SDL_GameControllerFromInstanceID(i32) = x_SDL_JoystickFromInstanceID
#[no_mangle]
pub extern "C" fn x_SDL_JoystickFromInstanceID(id: i32) -> u32 {
    if id == 0 {
        pad().handle
    } else {
        0
    }
}
//= ptr SDL_GameControllerGetJoystick(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerGetJoystick(controller: u32) -> u32 {
    controller
}
//= i32 SDL_JoystickNumAxes(ptr) => 6
//= i32 SDL_JoystickNumButtons(ptr) => 15
//= i32 SDL_JoystickNumHats(ptr) => 0
//= i32 SDL_JoystickNumBalls(ptr) => 0
//= i32 SDL_JoystickGetAxis(ptr, i32) = x_SDL_GameControllerGetAxis
//= i32 SDL_JoystickGetButton(ptr, i32) = x_SDL_GameControllerGetButton
//= i32 SDL_JoystickGetHat(ptr, i32) => 0
//= i32 SDL_JoystickGetBall(ptr, i32, ptr, ptr) => -1
//= i32 SDL_JoystickCurrentPowerLevel(ptr) => -1
//= i32 SDL_JoystickIsHaptic(ptr) => 0

// An `SDL_JoystickGUID` is returned where the first argument says.
//= ptr SDL_JoystickGetGUID(ptr, ptr)
//= ptr SDL_JoystickGetDeviceGUID(ptr, i32) = x_SDL_JoystickGetGUID
#[no_mangle]
pub extern "C" fn x_SDL_JoystickGetGUID(to: u32, _joystick: u32) -> u32 {
    write(to, GUID);
    to
}
//= void SDL_JoystickGetGUIDString(i32, i32, i32, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_JoystickGetGUIDString(a: u32, b: u32, c: u32, d: u32, to: u32, room: u32) {
    let text: String = [a, b, c, d].iter().flat_map(|w| w.to_le_bytes()).map(|b| format!("{b:02x}")).collect();
    put_str(to, room, text.as_bytes());
}
//= ptr SDL_JoystickGetGUIDFromString(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_JoystickGetGUIDFromString(to: u32, text: u32) -> u32 {
    let text = cstr(text);
    let guid: [u8; 16] = std::array::from_fn(|i| {
        let pair = text.get(2 * i..2 * i + 2).and_then(|p| std::str::from_utf8(p).ok());
        pair.and_then(|p| u8::from_str_radix(p, 16).ok()).unwrap_or(0)
    });
    write(to, guid);
    to
}

// ---- Mappings, which the browser has done already ----------------------------

const MAPPING: &str = "62726f7773657267616d657061640000,Browser gamepad,a:b0,b:b1,x:b2,y:b3,back:b4,guide:b5,start:b6,\
leftstick:b7,rightstick:b8,leftshoulder:b9,rightshoulder:b10,dpup:b11,dpdown:b12,dpleft:b13,dpright:b14,leftx:a0,\
lefty:a1,rightx:a2,righty:a3,lefttrigger:a4,righttrigger:a5,platform:Windows,";

//= ptr SDL_GameControllerMapping(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerMapping(_controller: u32) -> u32 {
    super::copy(MAPPING.as_bytes())
}
//= ptr SDL_GameControllerMappingForGUID(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerMappingForGUID(_a: u32, _b: u32, _c: u32, _d: u32) -> u32 {
    x_SDL_GameControllerMapping(0)
}
//= i32 SDL_GameControllerAddMapping(ptr) => 1
//= i32 SDL_GameControllerAddMappingsFromRW(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerAddMappingsFromRW(rw: u32, close: i32) -> i32 {
    if rw == 0 {
        return -1;
    }
    let file = super::rwops::rest(rw);
    if close != 0 {
        super::rwops::rw_close(rw);
    }
    file.split(|&b| b == b'\n').filter(|l| l.first().is_some_and(|c| c.is_ascii_hexdigit())).count() as i32
}
//= i32 SDL_GameControllerNumMappings() => 1
//= ptr SDL_GameControllerMappingForIndex(i32)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerMappingForIndex(index: i32) -> u32 {
    if index == 0 {
        x_SDL_GameControllerMapping(0)
    } else {
        0
    }
}

const AXIS_NAMES: [&str; 6] = ["leftx", "lefty", "rightx", "righty", "lefttrigger", "righttrigger"];
const BUTTON_NAMES: [&str; 15] = [
    "a", "b", "x", "y", "back", "guide", "start", "leftstick", "rightstick", "leftshoulder", "rightshoulder", "dpup",
    "dpdown", "dpleft", "dpright",
];

fn name_in(names: &[&str], i: i32) -> u32 {
    names.get(i as usize).map_or(0, |n| super::constant(n))
}
fn number_in(names: &[&str], name: u32) -> i32 {
    names.iter().position(|n| n.as_bytes().eq_ignore_ascii_case(cstr(name))).map_or(-1, |i| i as i32)
}
//= ptr SDL_GameControllerGetStringForAxis(i32)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerGetStringForAxis(axis: i32) -> u32 {
    name_in(&AXIS_NAMES, axis)
}
//= ptr SDL_GameControllerGetStringForButton(i32)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerGetStringForButton(button: i32) -> u32 {
    name_in(&BUTTON_NAMES, button)
}
//= i32 SDL_GameControllerGetAxisFromString(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerGetAxisFromString(name: u32) -> i32 {
    number_in(&AXIS_NAMES, name)
}
//= i32 SDL_GameControllerGetButtonFromString(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerGetButtonFromString(name: u32) -> i32 {
    number_in(&BUTTON_NAMES, name)
}

/// An `SDL_GameControllerButtonBind`: its kind, a button or an axis, and which.
fn bind(to: u32, kind: i32, which: i32) -> u32 {
    write(to, [kind, which, 0]);
    to
}
//= ptr SDL_GameControllerGetBindForAxis(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerGetBindForAxis(to: u32, _controller: u32, axis: i32) -> u32 {
    if (0..6).contains(&axis) {
        bind(to, 2, axis)
    } else {
        bind(to, 0, 0)
    }
}
//= ptr SDL_GameControllerGetBindForButton(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerGetBindForButton(to: u32, _controller: u32, button: i32) -> u32 {
    if (0..15).contains(&button) {
        bind(to, 1, button)
    } else {
        bind(to, 0, 0)
    }
}
// ---- Later additions ---------------------------------------------------------

fn player() -> &'static mut i32 {
    global!(PLAYER: i32 = 0)
}

// The browser says nothing of who made a gamepad.
//= i32 SDL_JoystickGetDeviceVendor(i32) => 0
//= i32 SDL_JoystickGetDeviceProduct(i32) => 0
//= i32 SDL_JoystickGetDeviceProductVersion(i32) => 0
//= i32 SDL_JoystickGetVendor(ptr) => 0
//= i32 SDL_JoystickGetProduct(ptr) => 0
//= i32 SDL_JoystickGetProductVersion(ptr) => 0
//= i32 SDL_GameControllerGetVendor(ptr) => 0
//= i32 SDL_GameControllerGetProduct(ptr) => 0
//= i32 SDL_GameControllerGetProductVersion(ptr) => 0
//= i32 SDL_JoystickGetFirmwareVersion(ptr) => 0
//= i32 SDL_GameControllerGetFirmwareVersion(ptr) => 0
//= ptr SDL_JoystickGetSerial(ptr) => 0
//= ptr SDL_GameControllerGetSerial(ptr) => 0
//= ptr SDL_JoystickPathForIndex(i32) => 0
//= ptr SDL_JoystickPath(ptr) => 0
//= ptr SDL_GameControllerPathForIndex(i32) => 0
//= ptr SDL_GameControllerPath(ptr) => 0
//= q64 SDL_GameControllerGetSteamHandle(ptr) => 0
//= ptr SDL_GameControllerGetAppleSFSymbolsNameForButton(ptr, i32) => 0
//= ptr SDL_GameControllerGetAppleSFSymbolsNameForAxis(ptr, i32) => 0
//= void SDL_LockJoysticks() => 0
//= void SDL_UnlockJoysticks() => 0

// A joystick that is a game controller.
//= i32 SDL_JoystickGetDeviceType(i32) => 1
//= i32 SDL_JoystickGetType(ptr) => 1
//= i32 SDL_JoystickGetDeviceInstanceID(i32) => 0
// Of the kind of the Xbox 360's, whose layout the browser's is.
//= i32 SDL_GameControllerTypeForIndex(i32) => 1
//= i32 SDL_GameControllerGetType(ptr) => 1

//= i32 SDL_JoystickGetAxisInitialState(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_JoystickGetAxisInitialState(_joystick: u32, axis: i32, to: u32) -> i32 {
    put(to, 0u16);
    (0..6).contains(&axis) as i32
}
//= ptr SDL_GameControllerMappingForDeviceIndex(i32)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerMappingForDeviceIndex(index: i32) -> u32 {
    if x_SDL_IsGameController(index) == 0 {
        0
    } else {
        x_SDL_GameControllerMapping(0)
    }
}
//= i32 SDL_JoystickGetDevicePlayerIndex(i32)
#[no_mangle]
pub extern "C" fn x_SDL_JoystickGetDevicePlayerIndex(_index: i32) -> i32 {
    *player()
}
//= i32 SDL_JoystickGetPlayerIndex(ptr)
//= i32 SDL_GameControllerGetPlayerIndex(ptr) = x_SDL_JoystickGetPlayerIndex
#[no_mangle]
pub extern "C" fn x_SDL_JoystickGetPlayerIndex(_joystick: u32) -> i32 {
    *player()
}
//= void SDL_JoystickSetPlayerIndex(ptr, i32)
//= void SDL_GameControllerSetPlayerIndex(ptr, i32) = x_SDL_JoystickSetPlayerIndex
#[no_mangle]
pub extern "C" fn x_SDL_JoystickSetPlayerIndex(_joystick: u32, index: i32) {
    *player() = index;
}
//= ptr SDL_JoystickFromPlayerIndex(i32)
//= ptr SDL_GameControllerFromPlayerIndex(i32) = x_SDL_JoystickFromPlayerIndex
#[no_mangle]
pub extern "C" fn x_SDL_JoystickFromPlayerIndex(index: i32) -> u32 {
    if index == *player() {
        pad().handle
    } else {
        0
    }
}
//= i32 SDL_GameControllerHasAxis(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerHasAxis(_controller: u32, axis: i32) -> i32 {
    (0..6).contains(&axis) as i32
}
//= i32 SDL_GameControllerHasButton(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerHasButton(_controller: u32, button: i32) -> i32 {
    (0..15).contains(&button) as i32
}

//= ptr SDL_GUIDFromString(ptr, ptr) = x_SDL_JoystickGetGUIDFromString
//= void SDL_GUIDToString(i32, i32, i32, i32, ptr, i32) = x_SDL_JoystickGetGUIDString
//= void SDL_GetJoystickGUIDInfo(i32, i32, i32, i32, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetJoystickGUIDInfo(
    _a: u32,
    _b: u32,
    _c: u32,
    _d: u32,
    vendor: u32,
    product: u32,
    version: u32,
    check: u32,
) {
    for to in [vendor, product, version, check] {
        put(to, 0u16);
    }
}

// Rumble, lights, touch pads, motion and joysticks that programs make up are
// not passed to the page.
//= i32 SDL_JoystickRumble(ptr, i32, i32, i32) => -1
//= i32 SDL_JoystickRumbleTriggers(ptr, i32, i32, i32) => -1
//= i32 SDL_GameControllerRumble(ptr, i32, i32, i32) => -1
//= i32 SDL_GameControllerRumbleTriggers(ptr, i32, i32, i32) => -1
//= i32 SDL_JoystickHasRumble(ptr) => 0
//= i32 SDL_JoystickHasRumbleTriggers(ptr) => 0
//= i32 SDL_GameControllerHasRumble(ptr) => 0
//= i32 SDL_GameControllerHasRumbleTriggers(ptr) => 0
//= i32 SDL_JoystickHasLED(ptr) => 0
//= i32 SDL_JoystickSetLED(ptr, i32, i32, i32) => -1
//= i32 SDL_GameControllerHasLED(ptr) => 0
//= i32 SDL_GameControllerSetLED(ptr, i32, i32, i32) => -1
//= i32 SDL_JoystickSendEffect(ptr, ptr, i32) => -1
//= i32 SDL_GameControllerSendEffect(ptr, ptr, i32) => -1
//= i32 SDL_GameControllerGetNumTouchpads(ptr) => 0
//= i32 SDL_GameControllerGetNumTouchpadFingers(ptr, i32) => 0
//= i32 SDL_GameControllerGetTouchpadFinger(ptr, i32, i32, ptr, ptr, ptr, ptr) => -1
//= i32 SDL_GameControllerHasSensor(ptr, i32) => 0
//= i32 SDL_GameControllerSetSensorEnabled(ptr, i32, i32) => -1
//= i32 SDL_GameControllerIsSensorEnabled(ptr, i32) => 0
//= i32 SDL_GameControllerGetSensorData(ptr, i32, ptr, i32) => -1
//= i32 SDL_GameControllerGetSensorDataWithTimestamp(ptr, i32, ptr, ptr, i32) => -1
//= float SDL_GameControllerGetSensorDataRate(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_GameControllerGetSensorDataRate(_controller: u32, _sensor: i32) -> f32 {
    0.0
}
//= i32 SDL_JoystickAttachVirtual(i32, i32, i32, i32) => -1
//= i32 SDL_JoystickAttachVirtualEx(ptr) => -1
//= i32 SDL_JoystickDetachVirtual(i32) => -1
//= i32 SDL_JoystickIsVirtual(i32) => 0
//= i32 SDL_JoystickSetVirtualAxis(ptr, i32, i32) => -1
//= i32 SDL_JoystickSetVirtualButton(ptr, i32, i32) => -1
//= i32 SDL_JoystickSetVirtualHat(ptr, i32, i32) => -1

// ---- Sensors, of which there are none ----------------------------------------

//= i32 SDL_NumSensors() => 0
//= ptr SDL_SensorGetDeviceName(i32) => 0
//= i32 SDL_SensorGetDeviceType(i32) => -1
//= i32 SDL_SensorGetDeviceNonPortableType(i32) => -1
//= i32 SDL_SensorGetDeviceInstanceID(i32) => -1
//= ptr SDL_SensorOpen(i32) => 0
//= ptr SDL_SensorFromInstanceID(i32) => 0
//= ptr SDL_SensorGetName(ptr) => 0
//= i32 SDL_SensorGetType(ptr) => -1
//= i32 SDL_SensorGetNonPortableType(ptr) => -1
//= i32 SDL_SensorGetInstanceID(ptr) => -1
//= i32 SDL_SensorGetData(ptr, ptr, i32) => -1
//= i32 SDL_SensorGetDataWithTimestamp(ptr, ptr, ptr, i32) => -1
//= void SDL_SensorClose(ptr) => 0
//= void SDL_SensorUpdate() => 0
//= void SDL_LockSensors() => 0
//= void SDL_UnlockSensors() => 0

// ---- HID devices, which a page reaches only if the player picks them ---------

//= i32 SDL_hid_init() => 0
//= i32 SDL_hid_exit() => 0
//= i32 SDL_hid_device_change_count() => 0
//= ptr SDL_hid_enumerate(i32, i32) => 0
//= void SDL_hid_free_enumeration(ptr) => 0
//= ptr SDL_hid_open(i32, i32, ptr) => 0
//= ptr SDL_hid_open_path(ptr, i32) => 0
//= i32 SDL_hid_write(ptr, ptr, i32) => -1
//= i32 SDL_hid_read_timeout(ptr, ptr, i32, i32) => -1
//= i32 SDL_hid_read(ptr, ptr, i32) => -1
//= i32 SDL_hid_set_nonblocking(ptr, i32) => -1
//= i32 SDL_hid_send_feature_report(ptr, ptr, i32) => -1
//= i32 SDL_hid_get_feature_report(ptr, ptr, i32) => -1
//= void SDL_hid_close(ptr) => 0
//= i32 SDL_hid_get_manufacturer_string(ptr, ptr, i32) => -1
//= i32 SDL_hid_get_product_string(ptr, ptr, i32) => -1
//= i32 SDL_hid_get_serial_number_string(ptr, ptr, i32) => -1
//= i32 SDL_hid_get_indexed_string(ptr, i32, ptr, i32) => -1
//= void SDL_hid_ble_scan(i32) => 0
