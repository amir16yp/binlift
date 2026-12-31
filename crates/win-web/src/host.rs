//! What the worker that runs a thread provides (`worker.js`).

#[link(wasm_import_module = "env")]
extern "C" {
    /// Take the lock that lets one thread run, and say which thread this is.
    pub fn blw_lock() -> u32;
    pub fn blw_unlock();
    /// Give up the lock until something changes or so long has passed (for ever
    /// if negative), and take it again.
    pub fn blw_wait(milliseconds: f64) -> u32;
    pub fn blw_signal();
    /// Milliseconds since the program started.
    pub fn blw_now() -> f64;
    /// Seconds since 1970, and how far east of Greenwich in minutes.
    pub fn blw_time() -> f64;
    pub fn blw_zone() -> i32;
    pub fn blw_log(text: *const u8, len: usize);
    /// A message for the person playing.
    pub fn blw_alert(text: *const u8, len: usize);
    /// The program has ended. Does not return.
    pub fn blw_exit(code: i32);
    /// End this worker, whose thread is over. Does not return.
    pub fn blw_halt();
    /// Run the guest thread `id` in a worker of its own.
    pub fn blw_spawn(id: u32, stack_top: *mut u8);
    /// The next input event, four words, if there is one.
    pub fn blw_event(to: *mut u32) -> u32;
    /// Whether the program wants to know how the mouse moves, not where it is.
    pub fn blw_mouse(held: u32);
    /// Whether the cursor is seen over the picture.
    pub fn blw_cursor(shown: u32);
    /// The size of a bundled or saved file, or -1. The name is in small letters.
    pub fn blw_file_size(name: *const u8, len: usize) -> i32;
    /// Copy `count` bytes at `at` of a file, which has as many.
    pub fn blw_file_read(name: *const u8, len: usize, at: f64, to: *mut u8, count: usize);
    /// Keep a file the program wrote, or forget it if `size` is -1.
    pub fn blw_file_save(name: *const u8, len: usize, data: *const u8, size: i32);
    /// All names, one a line. Returns the length, and copies if it fits.
    pub fn blw_file_list(to: *mut u8, capacity: usize) -> usize;
    /// Commands for the graphics card, in words; see `gpu.js`.
    pub fn blw_gpu(words: *const u32, count: usize);
    /// Copy what was drawn to the memory at `to`, as pixels of `format`, and wait
    /// for it. `part` is the level and, from the ninth bit, the face or slice.
    /// Of a depth buffer, it is 0 for depth as floats and 1 for stencil as bytes.
    #[allow(clippy::too_many_arguments)]
    pub fn blw_gpu_read(id: u32, part: u32, x: u32, y: u32, width: u32, height: u32, format: u32, to: u32, pitch: u32);
    /// Show what was drawn, and wait until the page keeps up.
    pub fn blw_present();
    /// The words that describe the sound voices, which the audio thread reads.
    pub fn blw_audio(voices: *const u32, count: usize);
    /// How loud all the sound is on each side, at most 1.
    pub fn blw_volume(left: f32, right: f32);
    /// Ascent, descent, average and widest advance of a CSS font, in pixels.
    pub fn blw_font(css: *const u8, len: usize, metrics: *mut i32);
    /// A character of such a font: its advance, where its box is left of and
    /// above where it is set, the box's width and height, and in `coverage` how
    /// much of each pixel of it is covered.
    pub fn blw_glyph(css: *const u8, len: usize, code: u32, head: *mut i32, coverage: *mut u8, capacity: usize);
    /// Read a PNG, JPEG or GIF of `len` bytes into `width` by `height` pixels of
    /// `0xAARRGGBB` at `to`, and wait for it.
    pub fn blw_decode(data: u32, len: u32, to: u32, width: u32, height: u32);
    /// Show the dialog that this JSON describes, or none if it is empty.
    pub fn blw_dialog(json: *const u8, len: usize);
    /// The ramp of the screen: 256 words for red, for green and for blue.
    pub fn blw_gamma(ramp: *const u16);
}

pub fn log(text: &str) {
    unsafe { blw_log(text.as_ptr(), text.len()) }
}
