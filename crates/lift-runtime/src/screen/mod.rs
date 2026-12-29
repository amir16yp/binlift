//! The window of the system, made with the library the build chose. If several
//! are built in, SDL comes before minifb and minifb before wgpu, so that asking
//! for one of them is enough.

use crate::host::Frame;

/// What [`crate::Window`] needs of a window.
pub(crate) trait Screen: Sized {
    /// A window that can be resized, `width` by `height` to begin with.
    fn open(title: &str, width: usize, height: usize) -> Result<Self, String>;
    /// Show a picture, scaled to fit with its shape kept, and handle the
    /// window's events. `false` if the window is gone.
    fn update(&mut self, frame: Frame) -> bool;
    /// The keys held down, by their names in the settings file.
    fn keys(&self) -> Vec<&'static str>;
    /// Whether the left and the right mouse button are held down.
    fn mouse_buttons(&self) -> [bool; 2];
    /// Show the system's mouse pointer over the window, or do not.
    fn show_mouse(&mut self, show: bool);
    /// Where the mouse is, if it is over the window, in the units of
    /// [`Screen::size`].
    fn mouse(&self) -> Option<(f32, f32)>;
    fn size(&self) -> (usize, usize);
}

#[cfg(feature = "sdl")]
mod sdl;
#[cfg(feature = "sdl")]
pub(crate) use sdl::Window;

#[cfg(all(feature = "minifb", not(feature = "sdl")))]
mod minifb;
#[cfg(all(feature = "minifb", not(feature = "sdl")))]
pub(crate) use self::minifb::Window;

#[cfg(all(feature = "wgpu", not(any(feature = "minifb", feature = "sdl"))))]
mod winit;
#[cfg(all(feature = "wgpu", not(any(feature = "minifb", feature = "sdl"))))]
pub(crate) use self::winit::Window;
