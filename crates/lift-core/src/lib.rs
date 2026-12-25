//! The contract between the parts of the lifter.
//!
//! * [`BinaryFormat`] turns a file into an [`Image`].
//! * [`Architecture`] turns guest instructions into [`ir`].
//! * [`Platform`] describes the machine around the CPU and its embedded data.
//!
//! Analyses and the LLVM backend only ever see these types, so adding an
//! instruction set or a file format means adding a crate, not editing them.

pub mod banking;
pub mod builder;
pub mod eval;
pub mod image;
pub mod ir;
pub mod program;
pub mod semantics;
pub mod traits;

pub use banking::{Banking, Switch, Window};
pub use builder::Builder;
pub use image::{Image, Isa, PlatformId, Segment, Symbol};
pub use ir::*;
pub use program::{Block, Function, Program};
pub use semantics::Flags;
pub use traits::*;
