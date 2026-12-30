//! Threads and what they wait with, timers and atomics. One thread at a time
//! runs, so to wait is to let the others run until something changes.

use super::fail;
use crate::core::{global, *};
use crate::host;
use std::collections::BTreeMap;

const TIMED_OUT: i32 = 1;
const FOREVER: u32 = u32::MAX;

#[derive(Default)]
struct Threads {
    /// By handle: the thread's number and name.
    all: BTreeMap<u32, (u32, u32)>,
    mutexes: BTreeMap<u32, (u32, u32)>,
    semaphores: BTreeMap<u32, u32>,
    /// How many wait on a condition, and how many of those may go.
    conditions: BTreeMap<u32, (u32, u32)>,
    /// The values of the threads: by thread and number, with a destructor.
    local: BTreeMap<(u32, u32), (u32, u32)>,
    keys: u32,
    timers: BTreeMap<u32, Timer>,
    next_timer: u32,
}

#[derive(Clone, Copy)]
struct Timer {
    due: f64,
    interval: u32,
    callback: u32,
    parameter: u32,
}

fn threads() -> &'static mut Threads {
    global!(THREADS: Threads = Threads::default())
}

fn now() -> f64 {
    unsafe { host::blw_now() }
}

/// Wait until `done` says so, for at most so many milliseconds.
fn until(milliseconds: u32, mut done: impl FnMut() -> bool) -> i32 {
    let end = now() + milliseconds as f64;
    loop {
        if done() {
            return 0;
        }
        if milliseconds != FOREVER && now() >= end {
            return TIMED_OUT;
        }
        wait(if milliseconds == FOREVER { -1.0 } else { end - now() });
    }
}

// ---- Threads -----------------------------------------------------------------

/// The last two are the C library's way to begin and end a thread, which this
/// has no need of.
//= ptr SDL_CreateThread(i32, ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_CreateThread(function: u32, name: u32, data: u32, _begin: u32, _end: u32) -> u32 {
    let handle = alloc(4);
    let id = spawn(function, data, false, 0);
    let name = super::copy(cstr(name));
    threads().all.insert(handle, (id, name));
    handle
}

fn of(thread: u32) -> Option<(u32, u32)> {
    threads().all.get(&thread).copied()
}

//= i32 SDL_ThreadID()
#[no_mangle]
pub extern "C" fn x_SDL_ThreadID() -> i32 {
    current().id as i32
}
//= i32 SDL_GetThreadID(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetThreadID(thread: u32) -> i32 {
    of(thread).map_or(current().id, |t| t.0) as i32
}
//= ptr SDL_GetThreadName(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_GetThreadName(thread: u32) -> u32 {
    of(thread).map_or(0, |t| t.1)
}
//= i32 SDL_SetThreadPriority(i32) => 0

fn forget(thread: u32) {
    if let Some((_, name)) = threads().all.remove(&thread) {
        free(name);
        free(thread);
    }
}

//= void SDL_WaitThread(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_WaitThread(thread: u32, status: u32) {
    let Some((id, _)) = of(thread) else { return };
    let ended = || core().threads.iter().find(|t| t.id == id).is_none_or(|t| t.done);
    until(FOREVER, ended);
    put(status, core().threads.iter().find(|t| t.id == id).map_or(0, |t| t.code));
    forget(thread);
}

//= void SDL_DetachThread(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_DetachThread(thread: u32) {
    forget(thread);
}

//= i32 SDL_TLSCreate()
#[no_mangle]
pub extern "C" fn x_SDL_TLSCreate() -> i32 {
    threads().keys += 1;
    threads().keys as i32
}
//= i32 SDL_TLSSet(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_TLSSet(key: u32, value: u32, destructor: u32) -> i32 {
    if key == 0 || key > threads().keys {
        return fail("there is no such thread-local value");
    }
    threads().local.insert((current().id, key), (value, destructor));
    0
}
//= i32 SDL_TLSGet(i32)
#[no_mangle]
pub extern "C" fn x_SDL_TLSGet(key: u32) -> i32 {
    threads().local.get(&(current().id, key)).map_or(0, |v| v.0 as i32)
}

// ---- Mutexes, semaphores and conditions --------------------------------------

//= ptr SDL_CreateMutex()
#[no_mangle]
pub extern "C" fn x_SDL_CreateMutex() -> u32 {
    let handle = alloc(4);
    threads().mutexes.insert(handle, (0, 0));
    handle
}
//= void SDL_DestroyMutex(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_DestroyMutex(mutex: u32) {
    if threads().mutexes.remove(&mutex).is_some() {
        free(mutex);
    }
}
fn take(mutex: u32) -> bool {
    let me = current().id;
    let Some(m) = threads().mutexes.get_mut(&mutex) else { return true };
    let free = m.1 == 0 || m.0 == me;
    if free {
        *m = (me, m.1 + 1);
    }
    free
}
//= i32 SDL_LockMutex(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_LockMutex(mutex: u32) -> i32 {
    if !threads().mutexes.contains_key(&mutex) {
        return fail("that is no mutex");
    }
    until(FOREVER, || take(mutex));
    0
}
//= i32 SDL_TryLockMutex(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_TryLockMutex(mutex: u32) -> i32 {
    if !threads().mutexes.contains_key(&mutex) {
        return fail("that is no mutex");
    }
    if take(mutex) {
        0
    } else {
        TIMED_OUT
    }
}
//= i32 SDL_UnlockMutex(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_UnlockMutex(mutex: u32) -> i32 {
    let me = current().id;
    match threads().mutexes.get_mut(&mutex) {
        Some(m) if m.0 == me && m.1 > 0 => {
            m.1 -= 1;
            changed();
            0
        }
        _ => fail("the mutex is not this thread's"),
    }
}

//= ptr SDL_CreateSemaphore(i32)
#[no_mangle]
pub extern "C" fn x_SDL_CreateSemaphore(value: u32) -> u32 {
    let handle = alloc(4);
    threads().semaphores.insert(handle, value);
    handle
}
//= void SDL_DestroySemaphore(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_DestroySemaphore(semaphore: u32) {
    if threads().semaphores.remove(&semaphore).is_some() {
        free(semaphore);
    }
}
fn down(semaphore: u32) -> bool {
    match threads().semaphores.get_mut(&semaphore) {
        Some(0) => false,
        Some(v) => {
            *v -= 1;
            true
        }
        None => true,
    }
}
//= i32 SDL_SemWaitTimeout(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_SemWaitTimeout(semaphore: u32, milliseconds: u32) -> i32 {
    if !threads().semaphores.contains_key(&semaphore) {
        return fail("that is no semaphore");
    }
    until(milliseconds, || down(semaphore))
}
//= i32 SDL_SemWait(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SemWait(semaphore: u32) -> i32 {
    x_SDL_SemWaitTimeout(semaphore, FOREVER)
}
//= i32 SDL_SemTryWait(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SemTryWait(semaphore: u32) -> i32 {
    x_SDL_SemWaitTimeout(semaphore, 0)
}
//= i32 SDL_SemPost(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SemPost(semaphore: u32) -> i32 {
    let Some(v) = threads().semaphores.get_mut(&semaphore) else { return fail("that is no semaphore") };
    *v += 1;
    changed();
    0
}
//= i32 SDL_SemValue(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_SemValue(semaphore: u32) -> i32 {
    threads().semaphores.get(&semaphore).map_or(0, |&v| v as i32)
}

//= ptr SDL_CreateCond()
#[no_mangle]
pub extern "C" fn x_SDL_CreateCond() -> u32 {
    let handle = alloc(4);
    threads().conditions.insert(handle, (0, 0));
    handle
}
//= void SDL_DestroyCond(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_DestroyCond(condition: u32) {
    if threads().conditions.remove(&condition).is_some() {
        free(condition);
    }
}
//= i32 SDL_CondSignal(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_CondSignal(condition: u32) -> i32 {
    let Some(c) = threads().conditions.get_mut(&condition) else { return fail("that is no condition") };
    c.1 = (c.1 + 1).min(c.0);
    changed();
    0
}
//= i32 SDL_CondBroadcast(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_CondBroadcast(condition: u32) -> i32 {
    let Some(c) = threads().conditions.get_mut(&condition) else { return fail("that is no condition") };
    c.1 = c.0;
    changed();
    0
}
//= i32 SDL_CondWaitTimeout(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_CondWaitTimeout(condition: u32, mutex: u32, milliseconds: u32) -> i32 {
    let Some(c) = threads().conditions.get_mut(&condition) else { return fail("that is no condition") };
    c.0 += 1;
    x_SDL_UnlockMutex(mutex);
    let result = until(milliseconds, || match threads().conditions.get_mut(&condition) {
        Some(c) if c.1 > 0 => {
            c.1 -= 1;
            true
        }
        Some(_) => false,
        None => true,
    });
    if let Some(c) = threads().conditions.get_mut(&condition) {
        c.0 = c.0.saturating_sub(1);
    }
    x_SDL_LockMutex(mutex);
    result
}
//= i32 SDL_CondWait(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_SDL_CondWait(condition: u32, mutex: u32) -> i32 {
    x_SDL_CondWaitTimeout(condition, mutex, FOREVER)
}

// ---- Atomics -----------------------------------------------------------------

//= i32 SDL_AtomicGet(ptr)
//= i32 SDL_AtomicGetPtr(ptr) = x_SDL_AtomicGet
#[no_mangle]
pub extern "C" fn x_SDL_AtomicGet(at: u32) -> i32 {
    read(at)
}
//= i32 SDL_AtomicSet(ptr, i32)
//= i32 SDL_AtomicSetPtr(ptr, i32) = x_SDL_AtomicSet
#[no_mangle]
pub extern "C" fn x_SDL_AtomicSet(at: u32, value: i32) -> i32 {
    let was = read(at);
    write(at, value);
    was
}
//= i32 SDL_AtomicAdd(ptr, i32)
#[no_mangle]
pub extern "C" fn x_SDL_AtomicAdd(at: u32, value: i32) -> i32 {
    let was: i32 = read(at);
    write(at, was.wrapping_add(value));
    was
}
//= i32 SDL_AtomicCAS(ptr, i32, i32)
//= i32 SDL_AtomicCASPtr(ptr, i32, i32) = x_SDL_AtomicCAS
#[no_mangle]
pub extern "C" fn x_SDL_AtomicCAS(at: u32, old: i32, new: i32) -> i32 {
    let same = read::<i32>(at) == old;
    if same {
        write(at, new);
    }
    same as i32
}
//= i32 SDL_AtomicTryLock(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_AtomicTryLock(at: u32) -> i32 {
    x_SDL_AtomicCAS(at, 0, 1)
}
//= void SDL_AtomicLock(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_AtomicLock(at: u32) {
    until(FOREVER, || x_SDL_AtomicTryLock(at) != 0);
}
//= void SDL_AtomicUnlock(ptr)
#[no_mangle]
pub extern "C" fn x_SDL_AtomicUnlock(at: u32) {
    write(at, 0i32);
    changed();
}

// ---- Timers ------------------------------------------------------------------

//= i32 SDL_AddTimer(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_AddTimer(interval: u32, callback: u32, parameter: u32) -> i32 {
    if callback == 0 {
        fail("a timer needs a function");
        return 0;
    }
    let t = threads();
    t.next_timer += 1;
    let id = t.next_timer;
    t.timers.insert(id, Timer { due: now() + interval as f64, interval, callback, parameter });
    crate::winmm::work();
    id as i32
}
//= i32 SDL_RemoveTimer(i32)
#[no_mangle]
pub extern "C" fn x_SDL_RemoveTimer(id: u32) -> i32 {
    threads().timers.remove(&id).is_some() as i32
}

/// Call for the timers whose time has come; returns how long the next has.
pub fn timers() -> f64 {
    for id in threads().timers.keys().copied().collect::<Vec<_>>() {
        let Some(t) = threads().timers.get(&id).copied().filter(|t| t.due <= now()) else { continue };
        let next = call(t.callback, &[t.interval, t.parameter]);
        // The function may have removed it.
        let Some(t) = threads().timers.get_mut(&id) else { continue };
        if next == 0 {
            threads().timers.remove(&id);
        } else {
            t.interval = next;
            t.due = (t.due + next as f64).max(now());
        }
    }
    threads().timers.values().map(|t| t.due - now()).fold(f64::INFINITY, f64::min)
}

// ---- Later additions ---------------------------------------------------------

//= ptr SDL_CreateThreadWithStackSize(i32, ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SDL_CreateThreadWithStackSize(
    function: u32,
    name: u32,
    _stack: u32,
    data: u32,
    begin: u32,
    end: u32,
) -> u32 {
    x_SDL_CreateThread(function, name, data, begin, end)
}
//= void SDL_TLSCleanup()
#[no_mangle]
pub extern "C" fn x_SDL_TLSCleanup() {
    let me = current().id;
    threads().local.retain(|k, _| k.0 != me);
}
// One thread runs at a time, so what is written is seen.
//= void SDL_MemoryBarrierReleaseFunction() => 0
//= void SDL_MemoryBarrierAcquireFunction() => 0
