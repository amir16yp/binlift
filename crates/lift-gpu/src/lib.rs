//! Drawing in compute shaders: a tiled rasterizer shared by the consoles that
//! draw 3D, and a compositor of lines ([`Lines`]) for those that draw 2D.
//!
//! # The rasterizer
//!
//! A console describes each primitive by a record of words and supplies a WGSL
//! function `shade(record, x, y)` that changes the variables `color` and `depth`
//! of one pixel, reading its record from `prims` and anything else from `data`.
//! Pixels are words in whatever form the console likes. See `common.wgsl`.
//!
//! Without the `wgpu` feature, and in a browser, there is no graphics card:
//! nothing can be made to draw with, and the consoles draw on the processor.

mod shared;
pub use shared::*;

#[cfg(all(feature = "wgpu", not(target_arch = "wasm32")))]
mod native;
#[cfg(all(feature = "wgpu", not(target_arch = "wasm32")))]
pub use native::*;
#[cfg(not(all(feature = "wgpu", not(target_arch = "wasm32"))))]
mod none;
#[cfg(not(all(feature = "wgpu", not(target_arch = "wasm32"))))]
pub use none::*;
