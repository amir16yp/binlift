//! What is being done, for whoever is waiting. Silent unless [enable] is
//! called, so that users of the library print nothing.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// A step that takes longer than this says how far it is.
const QUIET: Duration = Duration::from_secs(2);
/// The same while something else reports, such as a build script.
const BESIDE: Duration = Duration::from_secs(10);

struct State {
    start: Instant,
    /// When something was last printed, and the step that is running.
    printed: Instant,
    step: String,
    /// How far the step is: see [lift_core::Watch].
    detail: Option<(&'static str, usize, usize)>,
    quiet: Duration,
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

impl State {
    fn print(&mut self, what: &str) {
        self.printed = Instant::now();
        eprintln!("[{:6.1}s] {what}", self.start.elapsed().as_secs_f32());
    }
}

/// Report steps on standard error from now on.
pub fn enable() {
    let start = Instant::now();
    if STATE.set(Mutex::new(State { start, printed: start, step: String::new(), detail: None, quiet: QUIET })).is_err() {
        return;
    }
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_millis(250));
        let Some(Ok(mut state)) = STATE.get().map(Mutex::lock) else { return };
        if !state.step.is_empty() && state.printed.elapsed() >= state.quiet {
            let what = match state.detail {
                Some((what, done, 0)) => format!("  still {}: {done} {what}", state.step),
                Some((what, done, total)) => format!("  still {}: {done} of {total} {what}", state.step),
                None => format!("  still {}", state.step),
            };
            state.print(&what);
        }
    });
}

/// Announce a step, with the time since [enable].
pub(crate) fn step(what: impl std::fmt::Display) {
    if let Some(Ok(mut state)) = STATE.get().map(Mutex::lock) {
        state.step = what.to_string();
        state.detail = None;
        state.quiet = QUIET;
        let what = state.step.clone();
        state.print(&what);
    }
}

/// [step], for one during which something else reports too.
pub(crate) fn step_beside(what: impl std::fmt::Display) {
    step(what);
    if let Some(Ok(mut state)) = STATE.get().map(Mutex::lock) {
        state.quiet = BESIDE;
    }
}

/// Say something about the step that is running.
pub(crate) fn note(what: &str) {
    if let Some(Ok(mut state)) = STATE.get().map(Mutex::lock) {
        state.print(&format!("  {what}"));
    }
}

/// How far the step is, to say if it takes long.
pub(crate) fn detail(what: &'static str, done: usize, total: usize) {
    if let Some(Ok(mut state)) = STATE.get().map(Mutex::lock) {
        state.detail = Some((what, done, total));
    }
}
