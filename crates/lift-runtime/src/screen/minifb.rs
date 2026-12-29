//! A window of minifb.

use super::Screen;
use crate::host::Frame;
use minifb::{Key, MouseButton, MouseMode, ScaleMode, WindowOptions};

#[rustfmt::skip]
const KEYS: [(Key, &str); 106] = {
    macro_rules! keys {
        ($($key:ident $name:literal),*) => { [$((Key::$key, $name)),*] };
    }
    keys!(
        Key0 "0", Key1 "1", Key2 "2", Key3 "3", Key4 "4", Key5 "5", Key6 "6", Key7 "7", Key8 "8", Key9 "9",
        A "A", B "B", C "C", D "D", E "E", F "F", G "G", H "H", I "I", J "J", K "K", L "L", M "M", N "N", O "O",
        P "P", Q "Q", R "R", S "S", T "T", U "U", V "V", W "W", X "X", Y "Y", Z "Z",
        F1 "F1", F2 "F2", F3 "F3", F4 "F4", F5 "F5", F6 "F6", F7 "F7", F8 "F8", F9 "F9", F10 "F10", F11 "F11",
        F12 "F12", F13 "F13", F14 "F14", F15 "F15",
        Down "Down", Left "Left", Right "Right", Up "Up", Apostrophe "Apostrophe", Backquote "Backquote",
        Backslash "Backslash", Comma "Comma", Equal "Equal", LeftBracket "LeftBracket", Minus "Minus",
        Period "Period", RightBracket "RightBracket", Semicolon "Semicolon", Slash "Slash",
        Backspace "Backspace", Delete "Delete", End "End", Enter "Enter", Escape "Escape", Home "Home",
        Insert "Insert", Menu "Menu", PageDown "PageDown", PageUp "PageUp", Pause "Pause", Space "Space",
        Tab "Tab", NumLock "NumLock", CapsLock "CapsLock", ScrollLock "ScrollLock", LeftShift "LeftShift",
        RightShift "RightShift", LeftCtrl "LeftCtrl", RightCtrl "RightCtrl",
        NumPad0 "NumPad0", NumPad1 "NumPad1", NumPad2 "NumPad2", NumPad3 "NumPad3", NumPad4 "NumPad4",
        NumPad5 "NumPad5", NumPad6 "NumPad6", NumPad7 "NumPad7", NumPad8 "NumPad8", NumPad9 "NumPad9",
        NumPadDot "NumPadDot", NumPadSlash "NumPadSlash", NumPadAsterisk "NumPadAsterisk",
        NumPadMinus "NumPadMinus", NumPadPlus "NumPadPlus", NumPadEnter "NumPadEnter",
        LeftAlt "LeftAlt", RightAlt "RightAlt", LeftSuper "LeftSuper", RightSuper "RightSuper"
    )
};

pub(crate) struct Window(minifb::Window);

impl Screen for Window {
    fn open(title: &str, width: usize, height: usize) -> Result<Window, String> {
        // Not `Scale::FitScreen`: it can exceed the screen, and on Windows the
        // picture is then cut off until the window is resized.
        let options =
            WindowOptions { resize: true, scale_mode: ScaleMode::AspectRatioStretch, ..WindowOptions::default() };
        let mut window =
            minifb::Window::new(title, width, height, options).map_err(|e| format!("cannot open a window: {e}"))?;
        // Frame rates are not whole numbers, so the timing is done elsewhere.
        window.set_target_fps(0);
        Ok(Window(window))
    }

    fn update(&mut self, f: Frame) -> bool {
        if let Err(e) = self.0.update_with_buffer(f.pixels, f.width, f.height) {
            eprintln!("display error: {e}");
            return false;
        }
        self.0.is_open()
    }

    fn keys(&self) -> Vec<&'static str> {
        let name = |key| KEYS.iter().find(|k| k.0 == key).map(|k| k.1);
        self.0.get_keys().into_iter().filter_map(name).collect()
    }

    fn mouse_buttons(&self) -> [bool; 2] {
        [MouseButton::Left, MouseButton::Right].map(|b| self.0.get_mouse_down(b))
    }

    fn show_mouse(&mut self, show: bool) {
        self.0.set_cursor_visibility(show);
    }

    fn mouse(&self) -> Option<(f32, f32)> {
        self.0.get_unscaled_mouse_pos(MouseMode::Discard)
    }

    fn size(&self) -> (usize, usize) {
        self.0.get_size()
    }
}
