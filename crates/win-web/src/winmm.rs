//! winmm: its timers, whose thread also plays the notes of `midi.rs`. There are
//! no waves, mixers or joysticks, so that programs play by DirectSound. The time
//! is in `kernel.rs`, and files in chunks in `mmio.rs`.

use crate::core::{global, *};
use crate::host;
use crate::{kernel, midi};
use std::collections::BTreeMap;

// `MMSYSERR_BADDEVICEID` is 2, and what a mixer has none of is 1024.
//= i32 waveOutGetNumDevs|waveInGetNumDevs|midiInGetNumDevs|mixerGetNumDevs|auxGetNumDevs|joyGetNumDevs() => 0
//= i32 waveOutGetDevCapsA|waveInGetDevCapsA|midiInGetDevCapsA|auxGetDevCapsA|joyGetDevCapsA(i32, ptr, i32) => 2
//= i32 waveOutOpen|waveInOpen(ptr, i32, ptr, i32, i32, i32) => 2
//= i32 midiInOpen(ptr, i32, i32, i32, i32) => 2
//= i32 mixerOpen(ptr, i32, i32, i32, i32) => 2
//= i32 waveOutClose|waveOutReset|waveOutPause|waveOutRestart|waveInClose|waveInReset|waveInStart|waveInStop(i32) => 5
//= i32 waveOutPrepareHeader|waveOutUnprepareHeader|waveOutWrite(i32, ptr, i32) => 5
//= i32 waveInPrepareHeader|waveInUnprepareHeader|waveInAddBuffer(i32, ptr, i32) => 5
//= i32 waveOutGetID|waveInGetID(i32, ptr) => 5
//= i32 waveOutGetPosition(i32, ptr, i32) => 5
//= i32 waveOutSetVolume|auxSetVolume(i32, i32) => 2
//= i32 waveOutGetVolume|auxGetVolume(i32, ptr) => 2
//= i32 midiInClose|midiInStart|midiInStop|midiInReset(i32) => 5
//= i32 mixerClose(i32) => 5
//= i32 mixerGetLineInfoA|mixerGetLineControlsA|mixerGetControlDetailsA|mixerSetControlDetails(i32, ptr, i32) => 1024
//= i32 joyGetPosEx|joyGetPos(i32, ptr) => 167
//= i32 mciSendCommandA(i32, i32, i32, i32) => 266
//= i32 mciSendStringA(ptr, ptr, i32, i32) => 266

/// `TIMERR_NOCANDO`.
const NO_TIMER: i32 = 97;

#[derive(Clone, Copy)]
struct Timer {
    due: f64,
    /// 0 for one that goes off once.
    every: f64,
    callback: u32,
    user: u32,
    flags: u32,
}

#[derive(Default)]
struct Timers {
    all: BTreeMap<u32, Timer>,
    next: u32,
    /// The thread, once there is one, and whose callback runs in it.
    thread: u32,
    running: u32,
}

fn timers() -> &'static mut Timers {
    global!(TIMERS: Timers = Timers::default())
}
pub fn now() -> f64 {
    unsafe { host::blw_now() }
}

/// Have the thread look at what there is to do, which it begins if need be.
pub fn work() {
    if timers().thread == 0 {
        let id = spawn(named("binlift_media"), 0, false);
        timers().thread = id;
        // The program does not wait for its end.
        core().threads.iter_mut().filter(|t| t.id == id).for_each(|t| t.own = false);
    }
    changed();
}

// The thread is one of the program's to it, as that of winmm is.
//= i32 binlift_media(i32)
#[no_mangle]
pub extern "C" fn x_binlift_media(_: u32) -> i32 {
    loop {
        let next = go_off().min(midi::play());
        wait(if next.is_finite() { next.max(0.5) } else { -1.0 });
    }
}

/// Call for the timers whose time has come; returns how long the next has.
fn go_off() -> f64 {
    let ids: Vec<u32> = timers().all.keys().copied().collect();
    for id in ids {
        // What was called before may have ended this one.
        let Some(t) = timers().all.get_mut(&id).filter(|t| t.due <= now()) else { continue };
        let timer = *t;
        t.due = if t.every != 0.0 { (t.due + t.every).max(now() - 4.0 * t.every) } else { f64::INFINITY };
        if timer.flags & 0x30 != 0 {
            kernel::set_event(timer.callback as i32 as i64, true);
            if timer.flags & 0x20 != 0 {
                yield_now();
                kernel::set_event(timer.callback as i32 as i64, false);
            }
        } else {
            timers().running = id;
            call(timer.callback, &[id, 0, timer.user, 0, 0]);
            timers().running = 0;
            changed();
        }
        if timer.every == 0.0 {
            timers().all.remove(&id);
        }
    }
    timers().all.values().map(|t| t.due - now()).fold(f64::INFINITY, f64::min)
}

//= i32 timeSetEvent(i32, i32, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_timeSetEvent(delay: u32, _resolution: u32, callback: u32, user: u32, flags: u32) -> i32 {
    if !(1..=1_000_000).contains(&delay) || callback == 0 {
        return 0;
    }
    let t = timers();
    // A number is not used again soon, as its owner may still end it.
    t.next = t.next % 0xffff + 1;
    while t.all.contains_key(&(t.next + 0x10)) {
        t.next = t.next % 0xffff + 1;
    }
    let (id, delay) = (t.next + 0x10, delay as f64);
    let every = if flags & 1 != 0 { delay } else { 0.0 };
    t.all.insert(id, Timer { due: now() + delay, every, callback, user, flags });
    work();
    id as i32
}
//= i32 timeKillEvent(i32)
#[no_mangle]
pub extern "C" fn x_timeKillEvent(id: u32) -> i32 {
    let Some(t) = timers().all.remove(&id) else { return NO_TIMER };
    // Some are to be over when this returns.
    while t.flags & 0x100 != 0 && timers().running == id && current().id != timers().thread {
        wait(-1.0);
    }
    0
}

/// Tell the program of something with a device in the way that it asked for.
pub fn notify(flags: u32, callback: u32, instance: u32, device: u32, message: u32, about: u32) {
    match flags & 0x7_0000 {
        0x1_0000 => {
            crate::user::x_PostMessageA(callback, message, device, about);
        }
        0x2_0000 => {
            crate::user::x_PostThreadMessageA(callback, message, device, about);
        }
        0x3_0000 => {
            call(callback, &[device, message, instance, about, 0]);
        }
        0x5_0000 => {
            kernel::set_event(callback as i32 as i64, true);
        }
        _ => {}
    }
}
