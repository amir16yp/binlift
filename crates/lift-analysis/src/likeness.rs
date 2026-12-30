//! Whether bytes read more like a program's code or like its data, learned from
//! the program itself: how often each way an instruction begins occurs in the
//! functions that are reached, and in what is decoded out of its data.

use lift_core::*;
use std::collections::HashMap;

/// Instructions of each kind that are needed before the answer means anything.
const ENOUGH: u64 = 500;
/// How much the first byte alone says about a pair not seen before.
const BACKOFF: f64 = 8.0;

/// How an instruction begins: its first two bytes, or one.
pub type Key = (u8, Option<u8>);

pub fn key(image: &Image, i: &Lifted) -> Key {
    let byte = |n: u64| image.read(i.at.addr + n, Ty::I8).unwrap_or(0) as u8;
    (byte(0), (i.size > 1).then(|| byte(1)))
}

#[derive(Default, Clone)]
struct Counts {
    pairs: HashMap<Key, u64>,
    firsts: HashMap<u8, u64>,
    all: u64,
}

impl Counts {
    fn add(&mut self, k: Key) {
        *self.pairs.entry(k).or_default() += 1;
        *self.firsts.entry(k.0).or_default() += 1;
        self.all += 1;
    }
    fn chance(&self, k: Key) -> f64 {
        let first = (self.firsts.get(&k.0).copied().unwrap_or(0) as f64 + 0.5) / (self.all as f64 + 128.0);
        let pair = self.pairs.get(&k).copied().unwrap_or(0) as f64;
        (pair + BACKOFF * first / 64.0) / (self.all as f64 + BACKOFF)
    }
}

#[derive(Default, Clone)]
pub struct Model {
    code: Counts,
    data: Counts,
}

impl Model {
    pub fn code(&mut self, k: Key) {
        self.code.add(k);
    }
    pub fn data(&mut self, k: Key) {
        self.data.add(k);
    }
    /// Whether there was enough of both to learn from.
    pub fn taught(&self) -> bool {
        self.code.all >= ENOUGH && self.data.all >= ENOUGH
    }
    /// Above zero, the instructions are more likely code; 0 if it was not
    /// taught.
    pub fn score(&self, keys: impl Iterator<Item = Key>) -> f64 {
        if !self.taught() {
            return 0.0;
        }
        keys.map(|k| (self.code.chance(k) / self.data.chance(k)).ln()).sum()
    }
}
