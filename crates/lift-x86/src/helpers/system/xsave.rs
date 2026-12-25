//! The XSAVE area: the `FXSAVE` image, a 64-byte header, and the upper halves of
//! the YMM registers. The components are x87 (1), SSE (2) and AVX (4).

use super::{fxrstor_quad, fxsave_quad};
use crate::state::State;

const HEADER: u32 = 64;
const AVX: u32 = 72;

/// The component a quadword of the area belongs to.
fn component(n: u32) -> u64 {
    match n {
        // MXCSR goes with SSE.
        3 => 2,
        0..=19 => 1,
        20..=51 => 2,
        AVX.. => 4,
        _ => 0,
    }
}

/// What `XSAVE` writes to quadword `n`, if anything.
pub(super) fn quad(s: &State, n: u32, requested: u64) -> Option<u64> {
    let requested = requested & 7;
    if n == HEADER {
        // Everything saved is in use as far as we know.
        return Some(requested);
    }
    if requested & component(n) == 0 {
        return None;
    }
    Some(match n {
        AVX.. => s.ymm[((n - AVX) / 2) as usize][2 + (n % 2) as usize],
        _ => fxsave_quad(s, n),
    })
}

/// Restore from quadword `n`. A requested component that the header says is
/// absent is initialized instead.
pub(super) fn restore(s: &mut State, n: u32, value: u64, requested: u64) {
    if n == HEADER {
        s.system.restoring = value;
        return;
    }
    let component = component(n);
    if requested & component == 0 {
        return;
    }
    let present = s.system.restoring & component != 0;
    let value = match (present, n) {
        (true, _) => value,
        (false, 0) => 0x037f,
        (false, 3) => 0x1f80,
        (false, _) => 0,
    };
    match n {
        AVX.. => s.ymm[((n - AVX) / 2) as usize][2 + (n % 2) as usize] = value,
        _ => fxrstor_quad(s, n, value),
    }
}
