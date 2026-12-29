//! DirectDraw 7, as far as programs ask it how much video memory there is and
//! whether it is there at all. It draws nothing.

use crate::com;
use crate::core::*;

/// The video memory that programs are told of.
const VIDEO: u32 = 256 << 20;

//= i32 DirectDrawCreateEx(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_DirectDrawCreateEx(_device: u32, to: u32, _iid: u32, _outer: u32) -> i32 {
    write(to, com::create("IDirectDraw7"));
    0
}
//= i32 IDirectDraw7_SetCooperativeLevel(ptr, i32, i32) => 0
//= i32 IDirectDraw7_TestCooperativeLevel(ptr) => 0
//= i32 IDirectDraw7_RestoreDisplayMode(ptr) => 0
//= i32 IDirectDraw7_Compact(ptr) => 0
//= i32 IDirectDraw7_GetAvailableVidMem(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectDraw7_GetAvailableVidMem(_this: u32, _kind: u32, all: u32, free: u32) -> i32 {
    put(all, VIDEO);
    put(free, VIDEO);
    0
}
// `DDCAPS`, for the driver and for what is emulated.
//= i32 IDirectDraw7_GetCaps(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirectDraw7_GetCaps(_this: u32, driver: u32, emulated: u32) -> i32 {
    for to in [driver, emulated] {
        if to != 0 {
            let size = read::<u32>(to);
            bytes(to + 4, size.saturating_sub(4)).fill(0);
            if size >= 68 {
                write(to + 60, VIDEO);
                write(to + 64, VIDEO);
            }
        }
    }
    0
}
