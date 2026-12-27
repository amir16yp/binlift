//! The minifb backend.

use crate::gamepads::Gamepads;
use crate::host::{Backend, Config, Frame, Inputs};
use crate::hud::{Hud, Sample as Timing};
use crate::menu::{Menu, Outcome};
use crate::pad::PadInput;
use crate::settings::{load_hud, save_hud, Action, Bindings, Controller};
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
    keys: Vec<(Key, usize, Action)>,
    gamepads: Gamepads,
    /// Pressed at the moment: the number of the gamepad, and what on it.
    pads: Vec<(usize, PadInput)>,
    /// Held since the menu closed. They were meant for the menu.
    ignored: Vec<Key>,
    ignored_pads: Vec<(usize, PadInput)>,
    /// Open the menu at the next frame.
    configure: bool,
    speaker: Option<Speaker>,
    /// Seconds per frame, and when the next one is due.
    period: f64,
    due: Instant,
    /// The performance display, if it is on.
    hud: Option<Hud>,
    /// When the guest was last let go on, and how long showing took.
    resumed: Instant,
    displayed: Duration,
    /// Instructions the guest has interpreted, and how many of them earlier
    /// frames account for.
    interpreted: u64,
    counted: u64,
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
        let hud = load_hud(&path)?.then(|| Hud::new(config.fps.max(1.0), Instant::now()));
        let speaker = if config.mute { None } else { Speaker::open().map_err(|e| eprintln!("{e}")).ok() };
        Ok(Window {
            window,
            controller,
            path,
            bindings,
            keys,
            gamepads: Gamepads::open(),
            pads: vec![],
            ignored: vec![],
            ignored_pads: vec![],
            configure: config.configure,
            speaker,
            period: 1.0 / config.fps.max(1.0),
            due: Instant::now(),
            hud,
            resumed: Instant::now(),
            displayed: Duration::ZERO,
            interpreted: 0,
            counted: 0,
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
        update(&mut self.window, f)
    }

    fn held(&self, player: usize, action: Action) -> bool {
        let key = |&(k, p, a): &(Key, usize, Action)| {
            (p, a) == (player, action) && self.window.is_key_down(k) && !self.ignored.contains(&k)
        };
        self.keys.iter().any(key) || pad_held(&self.pads, &self.bindings, self.controller.players.len(), player, action)
    }

    /// Run the settings menu until it is closed; the guest waits meanwhile.
    /// `false` if the window was closed instead.
    fn menu(&mut self) -> bool {
        let controller = self.controller;
        let mut menu = Menu::new(&controller, self.bindings.clone(), self.hud.is_some());
        let mut before = self.window.get_keys();
        let mut pads_before = std::mem::take(&mut self.pads);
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
            self.gamepads.update();
            let pads = self.gamepads.pressed();
            for &(_, input) in pads.iter().filter(|p| !pads_before.contains(p)) {
                if outcome == Outcome::Stay {
                    outcome = menu.pad(input);
                }
            }
            pads_before = pads;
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
                    let saved = menu.bindings.save(&self.path, &self.controller);
                    if let Err(e) = saved.and_then(|()| save_hud(&self.path, menu.hud)) {
                        menu.error = Some(e);
                        continue;
                    }
                    if menu.hud != self.hud.is_some() {
                        self.hud = menu.hud.then(|| Hud::new(1.0 / self.period, Instant::now()));
                    }
                    self.bindings = menu.bindings;
                    self.keys = lookup(&self.bindings);
                }
                Outcome::Cancel => {}
            }
            self.ignored = before;
            self.ignored_pads = pads_before;
            // The time spent here says nothing about performance.
            if let Some(hud) = &mut self.hud {
                hud.restart(Instant::now());
            }
            return true;
        }
    }
}

/// Put a picture in the window and handle its events. `false` if it is gone.
fn update(window: &mut minifb::Window, f: Frame) -> bool {
    if let Err(e) = window.update_with_buffer(f.pixels, f.width, f.height) {
        eprintln!("display error: {e}");
        return false;
    }
    window.is_open()
}

fn lookup(bindings: &Bindings) -> Vec<(Key, usize, Action)> {
    bindings.0.iter().flat_map(|b| b.keys.iter().filter_map(|k| Some((parse(k)?, b.player, b.action)))).collect()
}

/// Whether a player triggers an action with a gamepad. The first gamepad is for
/// the first player and so on; if there are more, they start over.
fn pad_held(pads: &[(usize, PadInput)], bindings: &Bindings, players: usize, player: usize, action: Action) -> bool {
    let binding = bindings.0.iter().find(|b| (b.player, b.action) == (player, action));
    binding.is_some_and(|b| pads.iter().any(|(n, input)| n % players == player && b.pad.contains(input)))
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
    fn present(&mut self, f: Frame) -> Option<Inputs> {
        let emulation = self.resumed.elapsed();
        let interpreted = self.interpreted - self.counted;
        self.counted = self.interpreted;
        self.wait();
        let start = Instant::now();
        let open = match &mut self.hud {
            Some(hud) => {
                let sound = self.speaker.as_ref().map(|s| Duration::from_secs_f64(s.queued() as f64 / RATE as f64));
                hud.add(start, Timing { emulation, display: self.displayed, sound, interpreted });
                update(&mut self.window, hud.draw(f))
            }
            None => update(&mut self.window, f),
        };
        self.displayed = start.elapsed();
        if !open {
            return None;
        }
        let window = &self.window;
        self.ignored.retain(|&k| window.is_key_down(k));
        self.gamepads.update();
        self.pads = self.gamepads.pressed();
        self.ignored_pads.retain(|p| self.pads.contains(p));
        self.pads.retain(|p| !self.ignored_pads.contains(p));
        if self.held(0, Action::Quit) {
            return None;
        }
        if (std::mem::take(&mut self.configure) || self.held(0, Action::Settings)) && !self.menu() {
            return None;
        }
        let mut inputs = Inputs::default();
        for (player, buttons) in self.controller.players.iter().enumerate() {
            for &button in buttons.iter() {
                if self.held(player, Action::Button(button)) {
                    inputs[player].press(button);
                }
            }
        }
        self.resumed = Instant::now();
        Some(inputs)
    }

    fn interpreted(&mut self, total: u64) {
        self.interpreted = total;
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
        let all = Controller { id: "all", name: "All", players: &[&Button::ALL] };
        let defaults = Bindings::defaults(&all);
        assert_eq!(lookup(&defaults).len(), defaults.0.iter().map(|b| b.keys.len()).sum::<usize>());
    }

    #[test]
    fn gamepads_go_to_players_in_turn() {
        const EACH: &[Button] = &[Button::A, Button::B];
        let c = Controller { id: "two", name: "Two", players: &[EACH; 2] };
        let bindings = Bindings::defaults(&c);
        let held = |n, player| pad_held(&[(n, PadInput::East)], &bindings, 2, player, Action::Button(Button::A));
        assert_eq!([held(0, 0), held(0, 1)], [true, false]);
        assert_eq!([held(1, 0), held(1, 1)], [false, true]);
        assert_eq!([held(2, 0), held(2, 1)], [true, false], "a third one helps the first player");
        assert!(!pad_held(&[(0, PadInput::East)], &bindings, 2, 0, Action::Button(Button::B)));
    }

    #[test]
    fn mouse_position() {
        assert_eq!(unscale((400.0, 200.0), (800, 400), (300, 200)), Some((150, 100)));
        assert_eq!(unscale((50.0, 200.0), (800, 400), (300, 200)), None, "beside the picture");
    }
}
