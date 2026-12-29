//! A window of SDL 2. The system's SDL is used: programs need it installed.

use super::Screen;
use crate::host::Frame;
use sdl2::event::Event;
use sdl2::keyboard::Scancode;
use sdl2::pixels::{Color, PixelFormatEnum};
use sdl2::rect::Rect;
use sdl2::render::{Texture, TextureCreator, WindowCanvas};
use sdl2::video::WindowContext;
use sdl2::EventPump;

#[rustfmt::skip]
const KEYS: [(Scancode, &str); 106] = {
    macro_rules! keys {
        ($($key:ident $name:literal),*) => { [$((Scancode::$key, $name)),*] };
    }
    keys!(
        Num0 "0", Num1 "1", Num2 "2", Num3 "3", Num4 "4", Num5 "5", Num6 "6", Num7 "7", Num8 "8", Num9 "9",
        A "A", B "B", C "C", D "D", E "E", F "F", G "G", H "H", I "I", J "J", K "K", L "L", M "M", N "N", O "O",
        P "P", Q "Q", R "R", S "S", T "T", U "U", V "V", W "W", X "X", Y "Y", Z "Z",
        F1 "F1", F2 "F2", F3 "F3", F4 "F4", F5 "F5", F6 "F6", F7 "F7", F8 "F8", F9 "F9", F10 "F10", F11 "F11",
        F12 "F12", F13 "F13", F14 "F14", F15 "F15",
        Down "Down", Left "Left", Right "Right", Up "Up", Apostrophe "Apostrophe", Grave "Backquote",
        Backslash "Backslash", Comma "Comma", Equals "Equal", LeftBracket "LeftBracket", Minus "Minus",
        Period "Period", RightBracket "RightBracket", Semicolon "Semicolon", Slash "Slash",
        Backspace "Backspace", Delete "Delete", End "End", Return "Enter", Escape "Escape", Home "Home",
        Insert "Insert", Application "Menu", PageDown "PageDown", PageUp "PageUp", Pause "Pause", Space "Space",
        Tab "Tab", NumLockClear "NumLock", CapsLock "CapsLock", ScrollLock "ScrollLock", LShift "LeftShift",
        RShift "RightShift", LCtrl "LeftCtrl", RCtrl "RightCtrl",
        Kp0 "NumPad0", Kp1 "NumPad1", Kp2 "NumPad2", Kp3 "NumPad3", Kp4 "NumPad4", Kp5 "NumPad5", Kp6 "NumPad6",
        Kp7 "NumPad7", Kp8 "NumPad8", Kp9 "NumPad9", KpPeriod "NumPadDot", KpDivide "NumPadSlash",
        KpMultiply "NumPadAsterisk", KpMinus "NumPadMinus", KpPlus "NumPadPlus", KpEnter "NumPadEnter",
        LAlt "LeftAlt", RAlt "RightAlt", LGui "LeftSuper", RGui "RightSuper"
    )
};

pub(crate) struct Window {
    /// The texture of the last picture and its size. It is never dropped
    /// before the canvas is gone, which destroys it.
    picture: Option<(Texture, (u32, u32))>,
    textures: TextureCreator<WindowContext>,
    canvas: WindowCanvas,
    events: EventPump,
    closed: bool,
}

impl Screen for Window {
    fn open(title: &str, width: usize, height: usize) -> Result<Window, String> {
        let fail = |e: String| format!("cannot open a window: {e}");
        let sdl = sdl2::init().map_err(fail)?;
        let video = sdl.video().map_err(fail)?;
        let mut window = video.window(title, width as u32, height as u32);
        let window = window.position_centered().resizable().build().map_err(|e| fail(e.to_string()))?;
        let canvas = window.into_canvas().build().map_err(|e| fail(e.to_string()))?;
        let textures = canvas.texture_creator();
        let events = sdl.event_pump().map_err(fail)?;
        Ok(Window { picture: None, textures, canvas, events, closed: false })
    }

    fn update(&mut self, f: Frame) -> bool {
        for event in self.events.poll_iter() {
            self.closed |= matches!(event, Event::Quit { .. });
        }
        if self.closed {
            return false;
        }
        match self.draw(f) {
            Ok(()) => true,
            Err(e) => {
                eprintln!("display error: {e}");
                false
            }
        }
    }

    fn keys(&self) -> Vec<&'static str> {
        let state = self.events.keyboard_state();
        KEYS.iter().filter(|k| state.is_scancode_pressed(k.0)).map(|k| k.1).collect()
    }

    fn mouse_buttons(&self) -> [bool; 2] {
        let mouse = self.events.mouse_state();
        [mouse.left(), mouse.right()]
    }

    fn show_mouse(&mut self, show: bool) {
        self.canvas.window().subsystem().sdl().mouse().show_cursor(show);
    }

    fn mouse(&self) -> Option<(f32, f32)> {
        let mouse = self.events.mouse_state();
        Some((mouse.x() as f32, mouse.y() as f32))
    }

    fn size(&self) -> (usize, usize) {
        let (width, height) = self.canvas.window().size();
        (width as usize, height as usize)
    }
}

impl Window {
    fn draw(&mut self, f: Frame) -> Result<(), String> {
        let size = (f.width as u32, f.height as u32);
        if self.picture.as_ref().is_none_or(|p| p.1 != size) {
            if let Some((old, _)) = self.picture.take() {
                // SAFETY: the canvas that made it is still there.
                unsafe { old.destroy() };
            }
            // `0x00RRGGBB`, as frames are.
            let texture = self.textures.create_texture_streaming(PixelFormatEnum::RGB888, size.0, size.1);
            self.picture = Some((texture.map_err(|e| e.to_string())?, size));
        }
        let (texture, _) = self.picture.as_mut().expect("just made");
        let bytes: Vec<u8> = f.pixels.iter().flat_map(|p| p.to_ne_bytes()).collect();
        texture.update(None, &bytes, f.width * 4).map_err(|e| e.to_string())?;
        let (width, height) = self.canvas.output_size()?;
        let scale = (width as f64 / f.width as f64).min(height as f64 / f.height as f64);
        let (w, h) = ((f.width as f64 * scale) as u32, (f.height as f64 * scale) as u32);
        let at = Rect::new((width - w.min(width)) as i32 / 2, (height - h.min(height)) as i32 / 2, w, h);
        self.canvas.set_draw_color(Color::BLACK);
        self.canvas.clear();
        self.canvas.copy(texture, None, at)?;
        self.canvas.present();
        Ok(())
    }
}
