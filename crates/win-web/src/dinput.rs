//! DirectInput 8, as far as asking which devices there are. Input itself comes
//! as window messages.

use crate::com;
use crate::core::*;

//= i32 DirectInput8Create(i32, i32, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_DirectInput8Create(_instance: u32, _version: u32, _iid: u32, to: u32, _outer: u32) -> i32 {
    write(to, com::create("IDirectInput8"));
    0
}
//= i32 IDirectInput8_EnumDevices(ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirectInput8_EnumDevices(
    _this: u32,
    class: u32,
    callback: u32,
    reference: u32,
    _flags: u32,
) -> i32 {
    // `DIDEVICEINSTANCEA` of the mouse and the keyboard.
    let at = alloc(580);
    for (kind, guid, name, classes) in
        [(0x112u32, 0x6f1d_2b60u32, "Mouse", [2, 0x12]), (0x113, 0x6f1d_2b61, "Keyboard", [3, 0x13])]
    {
        if class != 0 && !classes.contains(&class) {
            continue;
        }
        bytes(at, 580).fill(0);
        write(at, 580u32);
        for offset in [4, 20] {
            for (i, v) in [guid, 0x11cf_d5a0, 0x4544_c7bf, 0x0000_5453].iter().enumerate() {
                write(at + offset + 4 * i as u32, *v);
            }
        }
        write(at + 36, kind);
        put_str(at + 40, 260, name.as_bytes());
        put_str(at + 300, 260, name.as_bytes());
        if call(callback, &[at, reference]) == 0 {
            break;
        }
    }
    free(at);
    0
}
