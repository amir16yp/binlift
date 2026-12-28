//! What the consoles describe their drawing with, with or without a graphics
//! card to draw it.

use std::ops::Range;

/// The rows and columns a primitive may change, the upper ends not included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

impl Bounds {
    pub fn is_empty(self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }

    pub fn union(self, other: Bounds) -> Bounds {
        match (self.is_empty(), other.is_empty()) {
            (true, _) => other,
            (_, true) => self,
            _ => Bounds {
                left: self.left.min(other.left),
                top: self.top.min(other.top),
                right: self.right.max(other.right),
                bottom: self.bottom.max(other.bottom),
            },
        }
    }

    pub fn overlaps(self, other: Bounds) -> bool {
        !self.is_empty()
            && !other.is_empty()
            && self.left < other.right
            && other.left < self.right
            && self.top < other.bottom
            && other.top < self.bottom
    }
}

pub const NOTHING: Bounds = Bounds { left: 0, top: 0, right: 0, bottom: 0 };

/// Primitives waiting to be drawn, all to one surface.
#[derive(Default)]
pub struct Batch {
    /// Words of one record.
    pub(crate) stride: usize,
    pub(crate) records: Vec<u32>,
    pub(crate) bounds: Vec<Bounds>,
    /// What the records refer to.
    pub data: Vec<u32>,
    /// The rows and columns that any of them may change.
    pub(crate) area: Bounds,
}

impl Default for Bounds {
    fn default() -> Self {
        NOTHING
    }
}

/// More than this and the lists of the tiles grow large.
const MOST: usize = 4096;

impl Batch {
    pub fn new(stride: usize) -> Batch {
        Batch { stride, ..Batch::default() }
    }

    pub fn is_empty(&self) -> bool {
        self.bounds.is_empty()
    }

    /// Whether it should be drawn before more is added.
    pub fn is_full(&self) -> bool {
        self.bounds.len() >= MOST || self.data.len() >= 1 << 22
    }

    pub fn area(&self) -> Bounds {
        self.area
    }

    pub fn push(&mut self, record: &[u32], bounds: Bounds) {
        assert_eq!(record.len(), self.stride);
        if !bounds.is_empty() {
            self.records.extend_from_slice(record);
            self.bounds.push(bounds);
            self.area = self.area.union(bounds);
        }
    }

    pub fn clear(&mut self) {
        self.records.clear();
        self.bounds.clear();
        self.data.clear();
        self.area = NOTHING;
    }
}

/// The pixels being drawn to, a word each, `width` to a row.
pub struct Surface<'a> {
    pub width: u32,
    pub height: u32,
    pub color: &'a mut [u32],
    /// Empty without a depth buffer.
    pub depth: &'a mut [u32],
    /// The rows that changed since the last drawing. Others are still there.
    pub changed: Range<u32>,
}
