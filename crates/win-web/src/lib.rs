//! What a lifted 32-bit Windows program needs in a browser: the program's
//! memory, a CPU state and a stack per thread, computed calls, and the Windows
//! functions it imports.
//!
//! A guest address is an address of the WebAssembly memory. The program has the
//! first [`GUEST_END`] bytes; the runtime's own data, stack and heap are above,
//! where the link puts them. The page and its workers are in
//! `binlift/templates/winweb/`.
//!
//! One thread at a time runs lifted code, as on macOS, so the runtime's state
//! needs no locks of its own. Each guest thread is a web worker with its own
//! instance of the module on the same memory.
#![cfg(target_arch = "wasm32")]
// These are what lifted code calls: the signatures are Windows', and addresses
// are the program's.
#![allow(clippy::missing_safety_doc, clippy::not_unsafe_ptr_arg_deref, clippy::too_many_arguments)]

mod acm;
mod cabinet;
mod com;
mod crt;
pub mod core;
mod d3d8;
mod d3d9;
mod d3dim;
mod ddraw;
mod dinput;
mod dialog;
mod dsound;
mod eh;
mod files;
mod gdi;
mod gl;
mod host;
mod joystick;
mod kernel;
mod midi;
mod mixer;
mod mmio;
mod net;
mod quartz;
mod sdl;
mod text;
mod user;
mod vista;
mod wmv;
mod waveout;
mod winmm;

pub use crate::core::GUEST_END;
