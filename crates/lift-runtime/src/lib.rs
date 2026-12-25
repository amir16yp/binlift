//! The host side of a recompiled program.
//!
//! Nothing here knows about a particular guest. A guest runtime (such as
//! `gba-runtime`) emulates its machine and talks to the outside through
//! [`Host`]: it hands over finished frames and gets [`Input`] back. A graphics
//! library is a [`Backend`]; minifb is the one provided, and another (wgpu,
//! say) only has to implement that trait.

pub mod abi;
mod host;
#[cfg(feature = "minifb")]
mod window;

pub use host::{Backend, Button, Config, Frame, Headless, Host, Input};
#[cfg(feature = "minifb")]
pub use window::Window;
