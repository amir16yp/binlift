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
    /// Run the guest thread `id` in a worker of its own.
    pub fn blw_spawn(id: u32, stack_top: *mut u8);
    /// The next input event, four words, if there is one.
    pub fn blw_event(to: *mut u32) -> u32;
    /// The size of a bundled or saved file, or -1. The name is in small letters.
    pub fn blw_file_size(name: *const u8, len: usize) -> i32;
    pub fn blw_file_read(name: *const u8, len: usize, to: *mut u8);
    /// Keep a file the program wrote, or forget it if `size` is -1.
    pub fn blw_file_save(name: *const u8, len: usize, data: *const u8, size: i32);
    /// All names, one a line. Returns the length, and copies if it fits.
    pub fn blw_file_list(to: *mut u8, capacity: usize) -> usize;
    /// Commands for the graphics card, in words; see `gpu.js`.
    pub fn blw_gpu(words: *const u32, count: usize);
    /// Show what was drawn, and wait until the page keeps up.
    pub fn blw_present();
    /// The words that describe the sound voices, which the audio thread reads.
    pub fn blw_audio(voices: *const u32, count: usize);
}

pub fn log(text: &str) {
    unsafe { blw_log(text.as_ptr(), text.len()) }
}
