//! The browser as a [`Backend`]. A recompiled program runs in a Web Worker and
//! never returns from its main loop, so everything here is a call that is done
//! when it returns; the page's side is in `binlift`'s `templates/web`.

use crate::sound::Sample;
use crate::{Action, Backend, Bindings, Button, Controller, Frame, Input, Inputs, Pointer, MAX_PLAYERS};
use std::fmt::Write;
use std::path::Path;

#[link(wasm_import_module = "env")]
extern "C" {
    fn blweb_log(text: *const u8, len: usize);
    /// The size of the options, separated by zero bytes.
    fn blweb_arguments(to: *mut u8, capacity: usize) -> usize;
    /// `bindings` is a line for each button of each player: the player, the
    /// button's number, and the names of its keys and gamepad buttons.
    fn blweb_open(fps: f64, bindings: *const u8, len: usize);
    /// Show a picture, wait for the next one to be due, and write the buttons
    /// each player holds. False to quit.
    fn blweb_present(pixels: *const u32, width: usize, height: usize, held: *mut u32) -> u32;
    fn blweb_audio(samples: *const Sample, count: usize);
    /// The program has a mouse: the page hides its own pointer.
    fn blweb_use_pointer();
    /// Write how far across the picture and down it the pointer is, from 0 to
    /// 1. Bit 0 is the left button, bit 1 the right one, and bit 2 is set once
    /// the pointer has been seen.
    fn blweb_pointer(at: *mut f32) -> u32;
    fn blweb_time() -> f64;
    /// The size of a stored file, or -1. Copies it if `capacity` suffices.
    fn blweb_read(name: *const u8, len: usize, to: *mut u8, capacity: usize) -> isize;
    fn blweb_write(name: *const u8, len: usize, data: *const u8, size: usize);
}

pub(crate) fn log(text: &str) {
    // SAFETY: the page only reads what it is given.
    unsafe { blweb_log(text.as_ptr(), text.len()) }
}

pub(crate) fn arguments() -> Vec<String> {
    // SAFETY: nothing is written beyond the capacity.
    let size = unsafe { blweb_arguments(std::ptr::null_mut(), 0) };
    let mut bytes = vec![0; size];
    // SAFETY: as above.
    unsafe { blweb_arguments(bytes.as_mut_ptr(), size) };
    let parts = bytes.split(|b| *b == 0).filter(|p| !p.is_empty());
    parts.map(|p| String::from_utf8_lossy(p).into_owned()).collect()
}

pub(crate) fn read_file(path: &Path) -> Option<Vec<u8>> {
    let name = path.to_string_lossy();
    // SAFETY: nothing is written beyond the capacity.
    let size = unsafe { blweb_read(name.as_ptr(), name.len(), std::ptr::null_mut(), 0) };
    let mut bytes = vec![0; usize::try_from(size).ok()?];
    // SAFETY: as above.
    unsafe { blweb_read(name.as_ptr(), name.len(), bytes.as_mut_ptr(), bytes.len()) };
    Some(bytes)
}

pub(crate) fn write_file(path: &Path, data: &[u8]) {
    let name = path.to_string_lossy();
    // SAFETY: the page only reads what it is given.
    unsafe { blweb_write(name.as_ptr(), name.len(), data.as_ptr(), data.len()) }
}

pub(crate) fn unix_time() -> u64 {
    // SAFETY: takes and returns a number.
    unsafe { blweb_time() as u64 }
}

pub(crate) struct Web;

impl Web {
    pub(crate) fn open(fps: f64, controller: &Controller) -> Web {
        let mut text = String::new();
        for b in Bindings::defaults(controller).0 {
            let Action::Button(button) = b.action else { continue };
            let pad: Vec<String> = b.pad.iter().map(|p| format!("{p:?}")).collect();
            let _ = writeln!(text, "{}\t{}\t{}\t{}", b.player, button as u8, b.keys.join(","), pad.join(","));
        }
        // SAFETY: the page only reads what it is given.
        unsafe { blweb_open(fps, text.as_ptr(), text.len()) };
        Web
    }
}

impl Backend for Web {
    fn present(&mut self, frame: Frame) -> Option<Inputs> {
        assert!(frame.pixels.len() >= frame.width * frame.height);
        let mut held = [0u32; MAX_PLAYERS];
        // SAFETY: the picture has this size, and there is a word per player.
        let go = unsafe { blweb_present(frame.pixels.as_ptr(), frame.width, frame.height, held.as_mut_ptr()) };
        (go != 0).then(|| {
            held.map(|bits| {
                let mut input = Input::default();
                for (n, b) in Button::ALL.into_iter().enumerate() {
                    if bits >> n & 1 != 0 {
                        input.press(b);
                    }
                }
                input
            })
        })
    }

    fn use_pointer(&mut self) {
        // SAFETY: takes and returns nothing.
        unsafe { blweb_use_pointer() }
    }

    fn pointer(&mut self) -> Option<Pointer> {
        let mut at = [0f32; 2];
        // SAFETY: there is room for two numbers.
        let bits = unsafe { blweb_pointer(at.as_mut_ptr()) };
        (bits & 4 != 0).then_some(Pointer { x: at[0], y: at[1], left: bits & 1 != 0, right: bits & 2 != 0 })
    }

    fn play(&mut self, samples: &[Sample]) {
        // SAFETY: the page only reads what it is given.
        unsafe { blweb_audio(samples.as_ptr(), samples.len()) }
    }
}
