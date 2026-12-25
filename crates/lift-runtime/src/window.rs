//! The minifb backend.

use crate::host::{Backend, Button, Frame, Input};
use minifb::{Key, Scale, ScaleMode, WindowOptions};

const KEYS: [(Key, Button); 13] = [
    (Key::Up, Button::Up),
    (Key::Down, Button::Down),
    (Key::Left, Button::Left),
    (Key::Right, Button::Right),
    (Key::X, Button::A),
    (Key::Z, Button::B),
    (Key::S, Button::X),
    (Key::C, Button::Y),
    (Key::A, Button::L),
    (Key::D, Button::R),
    (Key::Enter, Button::Start),
    (Key::Backspace, Button::Select),
    (Key::RightShift, Button::Select),
];

pub struct Window(minifb::Window);

impl Window {
    pub fn open(title: &str, width: usize, height: usize, fps: f64) -> Result<Window, String> {
        let options = WindowOptions {
            resize: true,
            scale: Scale::FitScreen,
            scale_mode: ScaleMode::AspectRatioStretch,
            ..WindowOptions::default()
        };
        let mut w =
            minifb::Window::new(title, width, height, options).map_err(|e| format!("cannot open a window: {e}"))?;
        w.set_target_fps(fps.round() as usize);
        Ok(Window(w))
    }
}

impl Backend for Window {
    fn present(&mut self, f: Frame) -> Option<Input> {
        if let Err(e) = self.0.update_with_buffer(f.pixels, f.width, f.height) {
            eprintln!("display error: {e}");
            return None;
        }
        if !self.0.is_open() || self.0.is_key_down(Key::Escape) {
            return None;
        }
        let mut input = Input::default();
        for (key, button) in KEYS {
            if self.0.is_key_down(key) {
                input.press(button);
            }
        }
        Some(input)
    }
}
