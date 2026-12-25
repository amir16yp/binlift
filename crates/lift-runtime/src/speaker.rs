//! Sound output through the system. So far this exists for Windows only.

use crate::sound::Sample;

/// How much sound to keep waiting, in samples. Less is played sooner; more
/// bridges longer delays.
pub const TARGET: usize = 48 * 60;
/// With this much waiting, something is wrong with the timing. Drop the rest.
#[cfg(windows)]
const LIMIT: usize = 48 * 250;

#[cfg(not(windows))]
pub struct Speaker;

#[cfg(not(windows))]
impl Speaker {
    pub fn open() -> Result<Speaker, String> {
        Err("sound is only played on Windows so far; --wav FILE records it".into())
    }
    pub fn queued(&self) -> usize {
        TARGET
    }
    pub fn play(&mut self, _: &[Sample]) {}
}

#[cfg(windows)]
pub use windows::Speaker;

#[cfg(windows)]
mod windows {
    use super::*;
    use crate::sound::RATE;
    use std::collections::VecDeque;
    use std::ffi::c_void;
    use std::mem::size_of;

    #[repr(C, packed)]
    struct Format {
        tag: u16,
        channels: u16,
        rate: u32,
        bytes_per_second: u32,
        block: u16,
        bits: u16,
        extra: u16,
    }

    /// `WAVEHDR`.
    #[repr(C)]
    struct Header {
        data: *const Sample,
        bytes: u32,
        recorded: u32,
        user: usize,
        flags: u32,
        loops: u32,
        next: *mut Header,
        reserved: usize,
    }

    /// `MMTIME`.
    #[repr(C)]
    struct Time {
        kind: u32,
        value: [u32; 2],
    }

    const DEFAULT_DEVICE: u32 = u32::MAX;
    const DONE: u32 = 1;
    const TIME_SAMPLES: u32 = 2;

    #[link(name = "winmm")]
    extern "system" {
        fn waveOutOpen(out: *mut *mut c_void, id: u32, f: *const Format, cb: usize, user: usize, flags: u32) -> u32;
        fn waveOutPrepareHeader(device: *mut c_void, h: *mut Header, size: u32) -> u32;
        fn waveOutUnprepareHeader(device: *mut c_void, h: *mut Header, size: u32) -> u32;
        fn waveOutWrite(device: *mut c_void, h: *mut Header, size: u32) -> u32;
        fn waveOutGetPosition(device: *mut c_void, t: *mut Time, size: u32) -> u32;
        fn waveOutReset(device: *mut c_void) -> u32;
        fn waveOutClose(device: *mut c_void) -> u32;
    }

    /// Sound the system has been given. It writes to the header until it is
    /// done, so that is only ever touched through the pointer.
    struct Block {
        header: *mut Header,
        _data: Box<[Sample]>,
    }

    pub struct Speaker {
        device: *mut c_void,
        blocks: VecDeque<Block>,
        /// Samples handed over; the system's counter wraps around, too.
        written: u32,
    }

    impl Speaker {
        pub fn open() -> Result<Speaker, String> {
            let block = size_of::<Sample>() as u16;
            let bytes_per_second = RATE * block as u32;
            let f = Format { tag: 1, channels: 2, rate: RATE, bytes_per_second, block, bits: 16, extra: 0 };
            let mut device = std::ptr::null_mut();
            // SAFETY: both pointers are valid during the call, and there is no
            // callback.
            match unsafe { waveOutOpen(&mut device, DEFAULT_DEVICE, &f, 0, 0, 0) } {
                0 => Ok(Speaker { device, blocks: VecDeque::new(), written: 0 }),
                e => Err(format!("cannot play sound: Windows error {e}")),
            }
        }

        /// Samples that have not been heard yet.
        pub fn queued(&self) -> usize {
            let mut t = Time { kind: TIME_SAMPLES, value: [0; 2] };
            // SAFETY: the device is open and `t` has the size given.
            let e = unsafe { waveOutGetPosition(self.device, &mut t, size_of::<Time>() as u32) };
            if e != 0 || t.kind != TIME_SAMPLES {
                return TARGET;
            }
            (self.written.wrapping_sub(t.value[0]) as i32).max(0) as usize
        }

        fn free(&mut self, all: bool) {
            while let Some(b) = self.blocks.front() {
                // SAFETY: the header came from `Box::into_raw` and is freed
                // only here. The system sets the flag last.
                unsafe {
                    if !all && std::ptr::read_volatile(&(*b.header).flags) & DONE == 0 {
                        break;
                    }
                    waveOutUnprepareHeader(self.device, b.header, size_of::<Header>() as u32);
                    drop(Box::from_raw(b.header));
                }
                self.blocks.pop_front();
            }
        }

        fn write(&mut self, samples: &[Sample]) {
            let data: Box<[Sample]> = samples.into();
            let bytes = size_of_val(&*data) as u32;
            let header = Box::into_raw(Box::new(Header {
                data: data.as_ptr(),
                bytes,
                recorded: 0,
                user: 0,
                flags: 0,
                loops: 0,
                next: std::ptr::null_mut(),
                reserved: 0,
            }));
            let size = size_of::<Header>() as u32;
            // SAFETY: header and samples stay where they are until `free`.
            unsafe {
                if waveOutPrepareHeader(self.device, header, size) == 0 && waveOutWrite(self.device, header, size) == 0
                {
                    self.written = self.written.wrapping_add(samples.len() as u32);
                    self.blocks.push_back(Block { header, _data: data });
                } else {
                    // For example when the device was unplugged.
                    waveOutUnprepareHeader(self.device, header, size);
                    drop(Box::from_raw(header));
                }
            }
        }

        pub fn play(&mut self, samples: &[Sample]) {
            self.free(false);
            if samples.is_empty() {
                return;
            }
            if self.blocks.is_empty() {
                // At the start, or after a pause: build up a reserve.
                self.write(&[[0; 2]; TARGET]);
            }
            if self.queued() < LIMIT {
                self.write(samples);
            }
        }
    }

    impl Drop for Speaker {
        fn drop(&mut self) {
            // SAFETY: the reset returns all blocks, so they can be freed.
            unsafe { waveOutReset(self.device) };
            self.free(true);
            // SAFETY: nothing uses the device after this.
            unsafe { waveOutClose(self.device) };
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Plays silence, if there is a device at all.
        #[test]
        fn keeps_time() {
            let mut s = match Speaker::open() {
                Ok(s) => s,
                Err(e) => return eprintln!("skipped: {e}"),
            };
            s.play(&[[0; 2]; 4800]);
            assert_eq!(s.written as usize, TARGET + 4800);
            assert!(s.queued() <= TARGET + 4800);
            std::thread::sleep(std::time::Duration::from_millis(400));
            assert_eq!(s.queued(), 0, "played in real time");
            s.play(&[[0; 2]; 480]);
            assert!(s.blocks.len() <= 2, "finished blocks are freed");
        }
    }
}
