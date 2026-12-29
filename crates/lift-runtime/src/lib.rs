//! The host side of a recompiled program.
//!
//! Nothing here knows about a particular guest. A guest runtime (such as
//! `gba-runtime`) emulates its machine and talks to the outside through
//! [`Host`]: it hands over finished frames and [sound] and gets [`Input`] back. A
//! graphics library is a [`Backend`]. The one for a window works with winit and
//! wgpu (the `wgpu` feature), minifb (`minifb`) or SDL (`sdl`); a build takes
//! one of these. The [Bindings] of keys and gamepads and the [menu] to change
//! them are shared by all.

pub mod abi;
pub mod chip;
mod explorer;
mod font;
#[cfg(all(feature = "windowed", not(target_arch = "wasm32")))]
mod gamepads;
mod host;
#[cfg(all(feature = "windowed", not(target_arch = "wasm32")))]
mod hud;
pub mod menu;
mod pad;
#[cfg(all(feature = "windowed", not(target_arch = "wasm32")))]
mod screen;
mod settings;
pub mod sound;
pub mod system;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(all(feature = "windowed", not(target_arch = "wasm32")))]
mod speaker;
#[cfg(all(feature = "windowed", not(target_arch = "wasm32")))]
mod window;

pub use explorer::{Arrivals, Explorer, RamCode, Stays};
pub use host::{Backend, Button, Config, Frame, Headless, Host, Input, Inputs, Pointer, MAX_PLAYERS};
pub use pad::PadInput;
pub use settings::{Action, Binding, Bindings, Controller};
#[cfg(all(feature = "windowed", not(target_arch = "wasm32")))]
pub use window::Window;
