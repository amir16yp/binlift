//! The host side of a recompiled program.
//!
//! Nothing here knows about a particular guest. A guest runtime (such as
//! `gba-runtime`) emulates its machine and talks to the outside through
//! [`Host`]: it hands over finished frames and [sound] and gets [`Input`] back. A
//! graphics
//! library is a [`Backend`]; minifb is the one provided, and another (wgpu,
//! say) only has to implement that trait. The [Bindings] of keys and gamepads
//! and the [menu] to change them are shared by all backends.

pub mod abi;
pub mod chip;
mod explorer;
mod font;
#[cfg(all(feature = "minifb", not(target_arch = "wasm32")))]
mod gamepads;
mod host;
#[cfg(all(feature = "minifb", not(target_arch = "wasm32")))]
mod hud;
pub mod menu;
mod pad;
mod settings;
pub mod sound;
pub mod system;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(all(feature = "minifb", not(target_arch = "wasm32")))]
mod speaker;
#[cfg(all(feature = "minifb", not(target_arch = "wasm32")))]
mod window;

pub use explorer::{Arrivals, Explorer, RamCode, Stays};
pub use host::{Backend, Button, Config, Frame, Headless, Host, Input, Inputs, MAX_PLAYERS};
pub use pad::PadInput;
pub use settings::{Action, Binding, Bindings, Controller};
#[cfg(all(feature = "minifb", not(target_arch = "wasm32")))]
pub use window::Window;
