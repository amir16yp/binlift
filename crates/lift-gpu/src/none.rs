//! No graphics card: the processor draws everything.

use crate::{Batch, Surface};

const WHY: &str = "built without wgpu";

/// Never made; see [`Lines::new`].
pub enum Lines {}

impl Lines {
    pub fn new(_source: &str, _width: usize) -> Result<Lines, String> {
        Err(WHY.into())
    }
    pub fn memory(&mut self, _words: &[u32]) {
        match *self {}
    }
    pub fn line(&mut self, _y: usize, _registers: &[u32]) {
        match *self {}
    }
    pub fn part(&mut self, _y: usize, _columns: std::ops::Range<usize>, _registers: &[u32]) {
        match *self {}
    }
    pub fn is_empty(&self) -> bool {
        match *self {}
    }
    pub fn draw(&mut self, _pixels: &mut [u32]) {
        match *self {}
    }
}

/// Never made; see [`Rasterizer::new`].
pub enum Rasterizer {}

impl Rasterizer {
    pub fn new(_source: &str) -> Result<Rasterizer, String> {
        Err(WHY.into())
    }
    pub fn adapter() -> Option<&'static str> {
        None
    }
    pub fn draw(&mut self, _batch: &mut Batch, _surface: Surface) {
        match *self {}
    }
}
