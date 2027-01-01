//! Lifts PICO-8 carts to LLVM IR.
//!
//! A cart is a Lua program and 17 KiB of sprites, map and sound. The Lua is
//! translated to LLVM IR, which calls a runtime written in C for PICO-8's
//! values, tables, drawing and sound. No interpreter is in what comes out.

pub mod build;
pub mod cart;
mod emit;
#[path = "../../lift-n64/src/inflate.rs"]
#[allow(dead_code)]
mod inflate;
mod lex;
mod parse;

pub use cart::{is_cart, Cart};

/// The cart's program as an LLVM module; `index` is its place among the carts
/// of one program.
pub fn lift(cart: &Cart, index: usize) -> anyhow::Result<String> {
    let program = parse::parse(&cart.code)?;
    Ok(emit::module(&program, &cart.rom, index))
}
