//! The window backend: timing, keys, gamepads and the settings menu. The window
//! itself is a [`Screen`], made with whichever library the build chose.

use crate::gamepads::Gamepads;
use crate::host::{Backend, Config, Frame, Inputs, Pointer};
use crate::hud::{Hud, Sample as Timing};
use crate::menu::{Menu, Outcome};
use crate::pad::PadInput;
use crate::screen::{self, Screen};
use crate::settings::{load_hud, save_hud, Action, Bindings, Controller};
use crate::sound::{Sample, RATE};
use crate::speaker::{Speaker, TARGET};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Every key that can be bound, by the name it has in the settings file.
#[rustfmt::skip]
const KEYS: [Key; 106] = [
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V",
    "W", "X", "Y", "Z",
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "F13", "F14", "F15",
    "Down", "Left", "Right", "Up", "Apostrophe", "Backquote", "Backslash", "Comma", "Equal", "LeftBracket", "Minus",
    "Period", "RightBracket", "Semicolon", "Slash", "Backspace", "Delete", "End", "Enter", "Escape", "Home", "Insert",
    "Menu", "PageDown", "PageUp", "Pause", "Space", "Tab", "NumLock", "CapsLock", "ScrollLock", "LeftShift",
    "RightShift", "LeftCtrl", "RightCtrl",
    "NumPad0", "NumPad1", "NumPad2", "NumPad3", "NumPad4", "NumPad5", "NumPad6", "NumPad7", "NumPad8", "NumPad9",
    "NumPadDot", "NumPadSlash", "NumPadAsterisk", "NumPadMinus", "NumPadPlus", "NumPadEnter",
    "LeftAlt", "RightAlt", "LeftSuper", "RightSuper",
];

/// A key, by its name in [`KEYS`].
type Key = &'static str;

fn parse(s: &str) -> Option<Key> {
    KEYS.into_iter().find(|k| k.eq_ignore_ascii_case(s))
}

pub struct Window {
    screen: screen::Window,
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
    /// The size of the last picture of the guest.
    picture: (usize, usize),
    /// Set if the guest has a mouse, and where it is.
    has_pointer: bool,
    pointer: Option<Pointer>,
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
        let bindings = Bindings::load(&path, &controller, |s| parse(s).map(String::from))?;
        let scale = (960 / width).min(640 / height).max(1);
        let screen = screen::Window::open(&config.title, width * scale, height * scale)?;
        let keys = lookup(&bindings);
        let hud = load_hud(&path)?.then(|| Hud::new(config.fps.max(1.0), Instant::now()));
        let speaker = if config.mute { None } else { Speaker::open().map_err(|e| eprintln!("{e}")).ok() };
        Ok(Window {
            screen,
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
            picture: (width, height),
            has_pointer: false,
            pointer: None,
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
        self.screen.update(f)
    }

    fn held(&self, down: &[Key], player: usize, action: Action) -> bool {
        let key = |&(k, p, a): &(Key, usize, Action)| {
            (p, a) == (player, action) && down.contains(&k) && !self.ignored.contains(&k)
        };
        self.keys.iter().any(key) || pad_held(&self.pads, &self.bindings, self.controller.players.len(), player, action)
    }

    /// Run the settings menu until it is closed; the guest waits meanwhile.
    /// `false` if the window was closed instead.
    fn menu(&mut self) -> bool {
        self.screen.show_mouse(true);
        let open = self.run_menu();
        self.screen.show_mouse(!self.has_pointer);
        open
    }

    fn run_menu(&mut self) -> bool {
        let controller = self.controller;
        let mut menu = Menu::new(&controller, self.bindings.clone(), self.hud.is_some());
        let mut before = self.screen.keys();
        let mut pads_before = std::mem::take(&mut self.pads);
        let mut clicked = self.screen.mouse_buttons()[0];
        loop {
            std::thread::sleep(Duration::from_millis(16));
            let frame = menu.draw();
            let size = (frame.width, frame.height);
            if !self.show(frame) {
                return false;
            }
            let mut outcome = Outcome::Stay;
            let down = self.screen.keys();
            for &key in down.iter().filter(|k| !before.contains(k)) {
                if outcome == Outcome::Stay {
                    outcome = menu.key(key);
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
            let click = self.screen.mouse_buttons()[0];
            if click && !clicked && outcome == Outcome::Stay {
                let mouse = self.screen.mouse();
                if let Some((x, y)) = mouse.and_then(|at| unscale(at, self.screen.size(), size)) {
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
fn unscale(at: (f32, f32), window: (usize, usize), picture: (usize, usize)) -> Option<(usize, usize)> {
    let (x, y) = across(at, window, picture);
    let inside = (0.0..1.0).contains(&x) && (0.0..1.0).contains(&y);
    inside.then_some(((x * picture.0 as f32) as usize, (y * picture.1 as f32) as usize))
}

/// How far across and down the picture a point of the window is: from 0 to 1,
/// or beyond that if it is beside the picture.
fn across((x, y): (f32, f32), window: (usize, usize), picture: (usize, usize)) -> (f32, f32) {
    let (ww, wh, pw, ph) = (window.0 as f32, window.1 as f32, picture.0 as f32, picture.1 as f32);
    let scale = (ww / pw).min(wh / ph);
    ((x - (ww - pw * scale) / 2.0) / (pw * scale), (y - (wh - ph * scale) / 2.0) / (ph * scale))
}

impl Backend for Window {
    fn present(&mut self, f: Frame) -> Option<Inputs> {
        let emulation = self.resumed.elapsed();
        let interpreted = self.interpreted - self.counted;
        self.counted = self.interpreted;
        self.wait();
        self.picture = (f.width, f.height);
        let start = Instant::now();
        let open = match &mut self.hud {
            Some(hud) => {
                let sound = self.speaker.as_ref().map(|s| Duration::from_secs_f64(s.queued() as f64 / RATE as f64));
                hud.add(start, Timing { emulation, display: self.displayed, sound, interpreted });
                self.screen.update(hud.draw(f))
            }
            None => self.screen.update(f),
        };
        self.displayed = start.elapsed();
        if !open {
            return None;
        }
        let down = self.screen.keys();
        self.ignored.retain(|k| down.contains(k));
        self.gamepads.update();
        self.pads = self.gamepads.pressed();
        self.ignored_pads.retain(|p| self.pads.contains(p));
        self.pads.retain(|p| !self.ignored_pads.contains(p));
        if self.held(&down, 0, Action::Quit) {
            return None;
        }
        if (std::mem::take(&mut self.configure) || self.held(&down, 0, Action::Settings)) && !self.menu() {
            return None;
        }
        let mut inputs = Inputs::default();
        for (player, buttons) in self.controller.players.iter().enumerate() {
            for &button in buttons.iter() {
                if self.held(&down, player, Action::Button(button)) {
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

    fn use_pointer(&mut self) {
        self.has_pointer = true;
        self.screen.show_mouse(false);
    }

    fn pointer(&mut self) -> Option<Pointer> {
        let window = self.screen.size();
        if let Some(at) = self.screen.mouse().filter(|_| window.0 > 0 && window.1 > 0) {
            let (x, y) = across(at, window, self.picture);
            self.pointer = Some(Pointer { x: x.clamp(0.0, 1.0), y: y.clamp(0.0, 1.0), ..Pointer::default() });
        }
        // Outside of the window it stays where it left.
        let [left, right] = self.screen.mouse_buttons();
        self.pointer.map(|p| Pointer { left, right, ..p })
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
            assert_eq!(parse(key), Some(key));
        }
        assert_eq!(parse("leftshift"), Some("LeftShift"));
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
        assert_eq!(across((400.0, 100.0), (800, 400), (300, 200)), (0.5, 0.25));
        assert!(across((50.0, 200.0), (800, 400), (300, 200)).0 < 0.0);
    }
}
