//! The minifb backend.

use crate::host::{Backend, Config, Frame, Input};
use crate::menu::{Menu, Outcome};
use crate::settings::{Action, Bindings, Controller};
use crate::sound::{Sample, RATE};
use crate::speaker::{Speaker, TARGET};
use minifb::{Key, MouseButton, MouseMode, ScaleMode, WindowOptions};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Every key that can be bound.
#[rustfmt::skip]
const KEYS: [Key; 106] = {
    use Key::*;
    [
        Key0, Key1, Key2, Key3, Key4, Key5, Key6, Key7, Key8, Key9,
        A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
        F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12, F13, F14, F15,
        Down, Left, Right, Up, Apostrophe, Backquote, Backslash, Comma, Equal, LeftBracket, Minus, Period,
        RightBracket, Semicolon, Slash, Backspace, Delete, End, Enter, Escape, Home, Insert, Menu, PageDown, PageUp,
        Pause, Space, Tab, NumLock, CapsLock, ScrollLock, LeftShift, RightShift, LeftCtrl, RightCtrl,
        NumPad0, NumPad1, NumPad2, NumPad3, NumPad4, NumPad5, NumPad6, NumPad7, NumPad8, NumPad9,
        NumPadDot, NumPadSlash, NumPadAsterisk, NumPadMinus, NumPadPlus, NumPadEnter,
        LeftAlt, RightAlt, LeftSuper, RightSuper,
    ]
};

/// minifb's name of a key, except that digits are just that.
fn name(key: Key) -> String {
    format!("{key:?}").trim_start_matches("Key").into()
}

fn parse(s: &str) -> Option<Key> {
    KEYS.into_iter().find(|&k| name(k).eq_ignore_ascii_case(s))
}

pub struct Window {
    window: minifb::Window,
    controller: Controller,
    path: PathBuf,
    bindings: Bindings,
    /// The same, for looking up keys.
    keys: Vec<(Key, Action)>,
    /// Keys still held since the menu closed. They were meant for the menu.
    ignored: Vec<Key>,
    /// Open the menu at the next frame.
    configure: bool,
    speaker: Option<Speaker>,
    /// Seconds per frame, and when the next one is due.
    period: f64,
    due: Instant,
}

impl Window {
    /// `path` is the settings file.
    pub fn open(
        config: &Config,
        path: PathBuf,
        controller: Controller,
        width: usize,
        height: usize,
    ) -> Result<Window, String> {
        let bindings = Bindings::load(&path, &controller, |s| parse(s).map(name))?;
        let options =
            WindowOptions { resize: true, scale_mode: ScaleMode::AspectRatioStretch, ..WindowOptions::default() };
        // Not `Scale::FitScreen`: it can exceed the screen, and on Windows the
        // picture is then cut off until the window is resized.
        let scale = (960 / width).min(640 / height).max(1);
        let mut window = minifb::Window::new(&config.title, width * scale, height * scale, options)
            .map_err(|e| format!("cannot open a window: {e}"))?;
        // Frame rates are not whole numbers, so do the timing here.
        window.set_target_fps(0);
        let keys = lookup(&bindings);
        let speaker = if config.mute { None } else { Speaker::open().map_err(|e| eprintln!("{e}")).ok() };
        Ok(Window {
            window,
            controller,
            path,
            bindings,
            keys,
            ignored: vec![],
            configure: config.configure,
            speaker,
            period: 1.0 / config.fps.max(1.0),
            due: Instant::now(),
        })
    }

    /// Wait until the next frame is due. The sound card has a clock of its own,
    /// so follow it by up to one percent to keep the sound from running out or
    /// piling up.
    fn wait(&mut self) {
        let surplus = self.speaker.as_ref().map_or(0, |s| s.queued() as i64 - TARGET as i64);
        let correction = (0.2 * surplus as f64 / RATE as f64).clamp(-0.01, 0.01);
        self.due += Duration::from_secs_f64(self.period * (1.0 + correction));
        let now = Instant::now();
        if self.due + Duration::from_millis(100) < now {
            // Do not rush to make up for a pause.
            self.due = now;
        }
        std::thread::sleep(self.due.saturating_duration_since(now));
    }

    /// Show a picture and handle window events. `false` if the window is gone.
    fn show(&mut self, f: Frame) -> bool {
        if let Err(e) = self.window.update_with_buffer(f.pixels, f.width, f.height) {
            eprintln!("display error: {e}");
            return false;
        }
        self.window.is_open()
    }

    fn held(&self, action: Action) -> bool {
        self.keys.iter().any(|&(k, a)| a == action && self.window.is_key_down(k) && !self.ignored.contains(&k))
    }

    /// Run the settings menu until it is closed; the guest waits meanwhile.
    /// `false` if the window was closed instead.
    fn menu(&mut self) -> bool {
        let controller = self.controller;
        let mut menu = Menu::new(&controller, self.bindings.clone());
        let mut before = self.window.get_keys();
        let mut clicked = self.window.get_mouse_down(MouseButton::Left);
        loop {
            std::thread::sleep(Duration::from_millis(16));
            let frame = menu.draw();
            let size = (frame.width, frame.height);
            if !self.show(frame) {
                return false;
            }
            let mut outcome = Outcome::Stay;
            let down = self.window.get_keys();
            for &key in down.iter().filter(|k| !before.contains(k) && KEYS.contains(k)) {
                if outcome == Outcome::Stay {
                    outcome = menu.key(&name(key));
                }
            }
            before = down;
            let click = self.window.get_mouse_down(MouseButton::Left);
            if click && !clicked && outcome == Outcome::Stay {
                let mouse = self.window.get_unscaled_mouse_pos(MouseMode::Discard);
                if let Some((x, y)) = mouse.and_then(|at| unscale(at, self.window.get_size(), size)) {
                    outcome = menu.click(x, y);
                }
            }
            clicked = click;
            match outcome {
                Outcome::Stay => continue,
                Outcome::Save => {
                    if let Err(e) = menu.bindings.save(&self.path, &self.controller) {
                        menu.error = Some(e);
                        continue;
                    }
                    self.bindings = menu.bindings;
                    self.keys = lookup(&self.bindings);
                }
                Outcome::Cancel => {}
            }
            self.ignored = before;
            return true;
        }
    }
}

fn lookup(bindings: &Bindings) -> Vec<(Key, Action)> {
    bindings.0.iter().flat_map(|(a, keys)| keys.iter().filter_map(|k| Some((parse(k)?, *a)))).collect()
}

/// Where in a picture a point of the window is. The picture is scaled to fit
/// and centred.
fn unscale((x, y): (f32, f32), window: (usize, usize), picture: (usize, usize)) -> Option<(usize, usize)> {
    let (ww, wh, pw, ph) = (window.0 as f32, window.1 as f32, picture.0 as f32, picture.1 as f32);
    let scale = (ww / pw).min(wh / ph);
    let (x, y) = ((x - (ww - pw * scale) / 2.0) / scale, (y - (wh - ph * scale) / 2.0) / scale);
    ((0.0..pw).contains(&x) && (0.0..ph).contains(&y)).then_some((x as usize, y as usize))
}

impl Backend for Window {
    fn present(&mut self, f: Frame) -> Option<Input> {
        self.wait();
        if !self.show(f) {
            return None;
        }
        let window = &self.window;
        self.ignored.retain(|&k| window.is_key_down(k));
        if self.held(Action::Quit) {
            return None;
        }
        if (std::mem::take(&mut self.configure) || self.held(Action::Settings)) && !self.menu() {
            return None;
        }
        let mut input = Input::default();
        for &button in self.controller.buttons {
            if self.held(Action::Button(button)) {
                input.press(button);
            }
        }
        Some(input)
    }

    fn play(&mut self, samples: &[Sample]) {
        if let Some(s) = &mut self.speaker {
            s.play(samples);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Button;

    #[test]
    fn key_names() {
        for key in KEYS {
            assert_eq!(parse(&name(key)), Some(key));
        }
        assert_eq!(parse("0"), Some(Key::Key0));
        assert_eq!(parse("leftshift"), Some(Key::LeftShift));
        assert_eq!(parse("Unknown"), None);
        let all = Controller { id: "all", name: "All", buttons: &Button::ALL };
        let defaults = Bindings::defaults(&all);
        assert_eq!(lookup(&defaults).len(), defaults.0.iter().map(|(_, k)| k.len()).sum::<usize>());
    }

    #[test]
    fn mouse_position() {
        assert_eq!(unscale((400.0, 200.0), (800, 400), (300, 200)), Some((150, 100)));
        assert_eq!(unscale((50.0, 200.0), (800, 400), (300, 200)), None, "beside the picture");
    }
}
