//! A window of winit, with the picture put on it by the graphics card.
//!
//! The guest owns the main loop, so the window's events are taken once a frame.

use super::Screen;
use crate::host::Frame;
use lift_gpu::Presenter;
use std::sync::Arc;
use std::time::Duration;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::platform::pump_events::{EventLoopExtPumpEvents, PumpStatus};
use winit::window::WindowId;

#[rustfmt::skip]
const KEYS: [(KeyCode, &str); 106] = {
    macro_rules! keys {
        ($($key:ident $name:literal),*) => { [$((KeyCode::$key, $name)),*] };
    }
    keys!(
        Digit0 "0", Digit1 "1", Digit2 "2", Digit3 "3", Digit4 "4", Digit5 "5", Digit6 "6", Digit7 "7",
        Digit8 "8", Digit9 "9",
        KeyA "A", KeyB "B", KeyC "C", KeyD "D", KeyE "E", KeyF "F", KeyG "G", KeyH "H", KeyI "I", KeyJ "J",
        KeyK "K", KeyL "L", KeyM "M", KeyN "N", KeyO "O", KeyP "P", KeyQ "Q", KeyR "R", KeyS "S", KeyT "T",
        KeyU "U", KeyV "V", KeyW "W", KeyX "X", KeyY "Y", KeyZ "Z",
        F1 "F1", F2 "F2", F3 "F3", F4 "F4", F5 "F5", F6 "F6", F7 "F7", F8 "F8", F9 "F9", F10 "F10", F11 "F11",
        F12 "F12", F13 "F13", F14 "F14", F15 "F15",
        ArrowDown "Down", ArrowLeft "Left", ArrowRight "Right", ArrowUp "Up", Quote "Apostrophe",
        Backquote "Backquote", Backslash "Backslash", Comma "Comma", Equal "Equal", BracketLeft "LeftBracket",
        Minus "Minus", Period "Period", BracketRight "RightBracket", Semicolon "Semicolon", Slash "Slash",
        Backspace "Backspace", Delete "Delete", End "End", Enter "Enter", Escape "Escape", Home "Home",
        Insert "Insert", ContextMenu "Menu", PageDown "PageDown", PageUp "PageUp", Pause "Pause", Space "Space",
        Tab "Tab", NumLock "NumLock", CapsLock "CapsLock", ScrollLock "ScrollLock", ShiftLeft "LeftShift",
        ShiftRight "RightShift", ControlLeft "LeftCtrl", ControlRight "RightCtrl",
        Numpad0 "NumPad0", Numpad1 "NumPad1", Numpad2 "NumPad2", Numpad3 "NumPad3", Numpad4 "NumPad4",
        Numpad5 "NumPad5", Numpad6 "NumPad6", Numpad7 "NumPad7", Numpad8 "NumPad8", Numpad9 "NumPad9",
        NumpadDecimal "NumPadDot", NumpadDivide "NumPadSlash", NumpadMultiply "NumPadAsterisk",
        NumpadSubtract "NumPadMinus", NumpadAdd "NumPadPlus", NumpadEnter "NumPadEnter",
        AltLeft "LeftAlt", AltRight "RightAlt", SuperLeft "LeftSuper", SuperRight "RightSuper"
    )
};

/// What the events have told so far.
#[derive(Default)]
struct State {
    /// The window and its size to be, until it has been made.
    wanted: Option<(String, LogicalSize<f64>)>,
    window: Option<Arc<winit::window::Window>>,
    keys: Vec<&'static str>,
    mouse: Option<(f32, f32)>,
    mouse_buttons: [bool; 2],
    /// Buttons that were pressed since the last picture, if only for a moment.
    clicked: [bool; 2],
    closed: bool,
    error: Option<String>,
}

impl ApplicationHandler for State {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        let Some((title, size)) = self.wanted.take() else { return };
        let attributes = winit::window::Window::default_attributes().with_title(title).with_inner_size(size);
        match events.create_window(attributes) {
            Ok(window) => self.window = Some(Arc::new(window)),
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => self.closed = true,
            // Releases that happen elsewhere are not told.
            WindowEvent::Focused(false) => {
                self.keys.clear();
                self.mouse_buttons = [false; 2];
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(code) = event.physical_key else { return };
                let Some(&(_, name)) = KEYS.iter().find(|k| k.0 == code) else { return };
                self.keys.retain(|&k| k != name);
                if event.state == ElementState::Pressed {
                    self.keys.push(name);
                }
            }
            WindowEvent::CursorMoved { position, .. } => self.mouse = Some((position.x as f32, position.y as f32)),
            WindowEvent::CursorLeft { .. } => self.mouse = None,
            WindowEvent::MouseInput { state, button: button @ (MouseButton::Left | MouseButton::Right), .. } => {
                let (n, down) = ((button == MouseButton::Right) as usize, state == ElementState::Pressed);
                self.mouse_buttons[n] = down;
                self.clicked[n] |= down;
            }
            _ => {}
        }
    }
}

pub(crate) struct Window {
    /// Made before the window, which must outlive what draws to it.
    presenter: Presenter,
    state: State,
    events: EventLoop<()>,
}

impl Screen for Window {
    fn open(title: &str, width: usize, height: usize) -> Result<Window, String> {
        let fail = |e: String| format!("cannot open a window: {e}");
        let mut events = EventLoop::new().map_err(|e| fail(e.to_string()))?;
        let size = LogicalSize::new(width as f64, height as f64);
        let mut state = State { wanted: Some((title.into(), size)), ..State::default() };
        // The window is made once the loop has started.
        for _ in 0..100 {
            events.pump_app_events(Some(Duration::from_millis(10)), &mut state);
            if state.window.is_some() || state.error.is_some() {
                break;
            }
        }
        let window = state.window.clone();
        let window = window.ok_or_else(|| fail(state.error.take().unwrap_or("the system made none".into())))?;
        let size = window.inner_size();
        let presenter = Presenter::new(window, size.width, size.height).map_err(fail)?;
        Ok(Window { presenter, state, events })
    }

    fn update(&mut self, f: Frame) -> bool {
        self.state.clicked = [false; 2];
        let status = self.events.pump_app_events(Some(Duration::ZERO), &mut self.state);
        let Some(window) = &self.state.window else { return false };
        if self.state.closed || matches!(status, PumpStatus::Exit(_)) {
            return false;
        }
        let size = window.inner_size();
        if let Err(e) = self.presenter.show(f.pixels, f.width, f.height, (size.width, size.height)) {
            eprintln!("display error: {e}");
            return false;
        }
        true
    }

    fn keys(&self) -> Vec<&'static str> {
        self.state.keys.clone()
    }

    fn mouse_buttons(&self) -> [bool; 2] {
        [0, 1].map(|n| self.state.mouse_buttons[n] || self.state.clicked[n])
    }

    fn show_mouse(&mut self, show: bool) {
        if let Some(window) = &self.state.window {
            window.set_cursor_visible(show);
        }
    }

    fn mouse(&self) -> Option<(f32, f32)> {
        self.state.mouse
    }

    fn size(&self) -> (usize, usize) {
        let size = self.state.window.as_ref().map(|w| w.inner_size()).unwrap_or_default();
        (size.width as usize, size.height as usize)
    }
}
