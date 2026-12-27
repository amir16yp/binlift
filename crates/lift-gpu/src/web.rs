//! In a browser there is no graphics card to be had without asynchronous calls,
//! which a recompiled program cannot make: the processor draws everything.

/// Never made; see [`Lines::new`].
pub enum Lines {}

impl Lines {
    pub fn new(_source: &str, _width: usize) -> Result<Lines, String> {
        Err("not in a browser".into())
    }
    pub fn memory(&mut self, _words: &[u32]) {
        match *self {}
    }
    pub fn line(&mut self, _y: usize, _registers: &[u32]) {
        match *self {}
    }
    pub fn is_empty(&self) -> bool {
        match *self {}
    }
    pub fn draw(&mut self, _pixels: &mut [u32]) {
        match *self {}
    }
}

/// The rasterizer of the 3D consoles, which have no web build.
pub struct Rasterizer;

impl Rasterizer {
    pub fn adapter() -> Option<&'static str> {
        None
    }
}