//! Drawing in compute shaders: a tiled rasterizer shared by the consoles that
//! draw 3D, and a compositor of lines ([`Lines`]) for those that draw 2D.
//!
//! # The rasterizer
//!
//! A console describes each primitive by a record of words and supplies a WGSL
//! function `shade(record, x, y)` that changes the variables `color` and `depth`
//! of one pixel, reading its record from `prims` and anything else from `data`.
//! Pixels are words in whatever form the console likes. See `common.wgsl`.

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
pub use native::*;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
pub use web::*;
