//! What runtimes need from the system around them, which in a browser (the
//! `wasm32` build) is the page that runs the program.

use std::path::{Path, PathBuf};

/// Report a line of text: to standard error, or to the browser's console.
#[macro_export]
macro_rules! report {
    ($($arg:tt)*) => {
        $crate::system::report_line(format_args!($($arg)*))
    };
}

pub fn report_line(line: std::fmt::Arguments) {
    #[cfg(not(target_arch = "wasm32"))]
    eprintln!("{line}");
    #[cfg(target_arch = "wasm32")]
    crate::web::log(&line.to_string());
}

/// The options the program was started with, without its name.
pub fn arguments() -> Vec<String> {
    #[cfg(not(target_arch = "wasm32"))]
    return std::env::args().skip(1).collect();
    #[cfg(target_arch = "wasm32")]
    crate::web::arguments()
}

/// Where the program is. Files that go with it are named after it.
pub fn program_path() -> PathBuf {
    #[cfg(not(target_arch = "wasm32"))]
    return std::env::current_exe().unwrap_or_default();
    #[cfg(target_arch = "wasm32")]
    PathBuf::from("game")
}

/// The contents of a file, such as saved data; `None` if it cannot be read.
pub fn read_file(path: &Path) -> Option<Vec<u8>> {
    #[cfg(not(target_arch = "wasm32"))]
    return std::fs::read(path).ok();
    #[cfg(target_arch = "wasm32")]
    crate::web::read_file(path)
}

pub fn write_file(path: &Path, data: &[u8]) -> std::io::Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    return std::fs::write(path, data);
    #[cfg(target_arch = "wasm32")]
    {
        crate::web::write_file(path, data);
        Ok(())
    }
}

/// Seconds since 1970.
pub fn unix_time() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    return std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    #[cfg(target_arch = "wasm32")]
    crate::web::unix_time()
}

/// Whether to write saved data after this frame, and not only at the end. A
/// page can be closed at any time, without the program getting to its end.
pub fn autosave_due(frame: u64) -> bool {
    cfg!(target_arch = "wasm32") && frame % 120 == 0
}

/// Run a recompiled program and return its exit status. Guest calls nest on the
/// host stack, so it gets a generous one: a thread of its own, except on macOS,
/// where only the first thread may have a window, so the build script gives
/// that one the stack. (In a browser the stack is what it is, and there are no
/// threads to give it another.)
pub fn launch(run: impl FnOnce() -> Result<(), String> + Send + 'static) -> i32 {
    #[cfg(target_os = "macos")]
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
        .unwrap_or_else(|_| Err("the runtime panicked".into()));
    #[cfg(not(any(target_os = "macos", target_arch = "wasm32")))]
    let result = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(run)
        .map_err(|e| e.to_string())
        .and_then(|t| t.join().unwrap_or_else(|_| Err("the runtime panicked".into())));
    #[cfg(target_arch = "wasm32")]
    let result = {
        std::panic::set_hook(Box::new(|p| crate::web::log(&p.to_string())));
        run()
    };
    match result {
        Ok(()) => 0,
        Err(e) => {
            report_line(format_args!("{e}"));
            1
        }
    }
}
