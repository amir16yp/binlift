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
mod explorer;
mod font;
#[cfg(feature = "minifb")]
mod gamepads;
mod host;
pub mod menu;
mod pad;
mod settings;
pub mod sound;
#[cfg(feature = "minifb")]
mod speaker;
#[cfg(feature = "minifb")]
mod window;

pub use explorer::{Arrivals, Explorer};
pub use host::{Backend, Button, Config, Frame, Headless, Host, Input, Inputs, MAX_PLAYERS};
pub use pad::PadInput;
pub use settings::{Action, Binding, Bindings, Controller};
#[cfg(feature = "minifb")]
pub use window::Window;
