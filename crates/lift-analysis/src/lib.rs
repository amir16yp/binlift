//! Architecture-neutral analysis.
//!
//! [`discover`] always runs: it finds code and recovers indirect control flow.
//! It never has to be complete, because the runtime interprets whatever was
//! missed. [`transform`]s are optional rewrites that undo compiler idioms to
//! make the output easier to read and to decompile further; a program behaves
//! the same with or without them.

mod discover;
mod headless;
mod likeness;
pub mod orphans;
mod symbolic;
mod toolchain;
pub mod transform;

pub use discover::{discover, Options};
pub use toolchain::{identify, Guess};
pub use transform::{Transform, TRANSFORMS};

pub mod pointers;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_6502;
