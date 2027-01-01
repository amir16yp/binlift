//! Lifts Java bytecode to LLVM IR.
//!
//! The classes of a jar, or a class file and those beside it, are translated
//! together with the library in `java/`, which stands in for the JDK's. Its
//! native methods are written in C over a small host interface, which is met by
//! Metal and Core Text on macOS and by WebGPU in a browser. No JVM and none of
//! the JDK's classes are in what comes out.

pub mod build;
pub mod class;
mod emit;
#[path = "../../lift-n64/src/inflate.rs"]
#[allow(dead_code)]
mod inflate;
pub mod jar;
mod ops;
mod program;
mod synth;

pub use program::{lift, Lifted};
pub(crate) use program::Program;

/// Whether `bytes` are a class file. Mach-O's files for several processors
/// begin alike, but count those where a class file has its version.
pub fn is_class(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xca, 0xfe, 0xba, 0xbe]) && bytes.get(6..8).is_some_and(|v| u16::from_be_bytes([v[0], v[1]]) >= 45)
}

/// Whether `bytes` are a jar: a zip archive with classes in it.
pub fn is_jar(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04") && bytes.windows(6).any(|w| w == b".class")
}
