//! Transform feedback, conditional rendering and discarding, of OpenGL 3.0.
//!
//! What vertices come to is found by drawing each as a point into a picture of
//! floating numbers, once for each register that is kept, each in rows of its own, and reading that.

use super::*;
use crate::host;

const WIDE: u32 = 1024;
/// Room below one another for the registers that are read at once.
const TALL: u32 = 2048;
const TARGET: u32 = 0x8c8e;
const SPOTS: usize = 4;

#[derive(Clone, Copy, Default)]
struct Bound {
    buffer: u32,
    at: u32,
    /// The bytes of a range, or 0 for all of the buffer.
    size: u32,
}

#[derive(Default)]
struct Feedback {
    /// The buffer of `glBindBuffer`, and those by number.
    plain: u32,
    spots: [Bound; SPOTS],
    /// The kind of primitives while it is on, and the bytes that each has.
    active: Option<u32>,
    paused: bool,
    written: [u32; SPOTS],
    /// Primitives that were made and that were kept, ever.
    made: u32,
    kept: u32,
    /// The counts of queries that are open, as they were, and their results.
    open: BTreeMap<u32, (u32, u32)>,
    results: BTreeMap<u32, u32>,
    picture: u32,
    /// Whether rasterizing is off, and whether a condition failed.
    discard: bool,
    failed: bool,
}

fn state() -> &'static mut Feedback {
    global!(FEEDBACK: Feedback = Feedback::default())
}
pub fn reset() {
    *state() = Feedback::default();
}
/// Whether draws and clears leave the pictures alone.
pub fn skipping() -> bool {
    state().discard || state().failed
}
pub fn discard(on: bool) {
    state().discard = on;
}
pub fn plain() -> &'static mut u32 {
    &mut state().plain
}

//= void glBindBufferRange(i32, i32, i32, i32, i32)
//= void glBindBufferRangeEXT(i32, i32, i32, i32, i32) = x_glBindBufferRange
#[no_mangle]
pub extern "C" fn x_glBindBufferRange(target: u32, index: u32, buffer: u32, at: u32, size: u32) {
    if target != TARGET {
        return wrong(INVALID_ENUM);
    }
    if index as usize >= SPOTS || !at.is_multiple_of(4) {
        return wrong(INVALID_VALUE);
    }
    buffers::x_glBindBuffer(target, buffer);
    let s = state();
    s.spots[index as usize] = Bound { buffer, at, size };
}
//= void glBindBufferBase(i32, i32, i32)
//= void glBindBufferBaseEXT(i32, i32, i32) = x_glBindBufferBase
#[no_mangle]
pub extern "C" fn x_glBindBufferBase(target: u32, index: u32, buffer: u32) {
    x_glBindBufferRange(target, index, buffer, 0, 0);
}
//= void glBeginTransformFeedback(i32)
//= void glBeginTransformFeedbackEXT(i32) = x_glBeginTransformFeedback
#[no_mangle]
pub extern "C" fn x_glBeginTransformFeedback(mode: u32) {
    if !matches!(mode, 0 | 1 | 4) {
        return wrong(INVALID_ENUM);
    }
    let s = state();
    if s.active.is_some() || shaders::captured().is_none() {
        return wrong(INVALID_OPERATION);
    }
    (s.active, s.paused, s.written) = (Some(mode), false, [0; SPOTS]);
}
//= void glEndTransformFeedback()
//= void glEndTransformFeedbackEXT() = x_glEndTransformFeedback
#[no_mangle]
pub extern "C" fn x_glEndTransformFeedback() {
    if state().active.take().is_none() {
        wrong(INVALID_OPERATION);
    }
}

/// What is bound for transform feedback by a number.
pub fn indexed(what: u32, n: u32) -> Option<u32> {
    let b = state().spots.get(n as usize)?;
    match what {
        0x8c8f => Some(b.buffer),
        0x8c84 => Some(b.at),
        0x8c85 => Some(b.size),
        _ => None,
    }
}

/// The corners of the primitives of a draw, one after another, as the kind that
/// is kept has them.
fn expanded(mode: u32, order: &[u32]) -> Vec<u32> {
    let n = order.len();
    let at = |i: &[usize]| i.iter().map(|&i| order[i]).collect::<Vec<_>>();
    match mode {
        1 => order[..n - n % 2].to_vec(),
        2 | 3 => {
            let mut out: Vec<u32> = order.windows(2).flatten().copied().collect();
            if mode == 2 && n > 1 {
                out.extend([order[n - 1], order[0]]);
            }
            out
        }
        4 => order[..n - n % 3].to_vec(),
        5 => (2..n).flat_map(|i| at(&if i % 2 == 0 { [i - 2, i - 1, i] } else { [i - 1, i - 2, i] })).collect(),
        6 | 9 => (2..n).flat_map(|i| at(&[0, i - 1, i])).collect(),
        7 => (0..n / 4).flat_map(|q| at(&[0, 1, 2, 0, 2, 3].map(|k| 4 * q + k))).collect(),
        8 => (1..n / 2).flat_map(|q| at(&[0, 1, 3, 0, 3, 2].map(|k| 2 * q - 2 + k))).collect(),
        _ => order.to_vec(),
    }
}

/// Keep what a draw comes to, before it is drawn.
pub fn capture(mode: u32, vertices: &[Vertex], order: &[u32]) {
    let s = state();
    let counting = !s.open.is_empty();
    let active = s.active.filter(|_| !s.paused);
    if active.is_none() && !counting {
        return;
    }
    let mut corners = expanded(mode, order);
    let size = match mode {
        0 => 1,
        1..=3 => 2,
        _ => 3,
    };
    corners.truncate(corners.len().min((WIDE * WIDE) as usize) / size * size);
    let primitives = (corners.len() / size) as u32;
    s.made += primitives;
    let Some(kind) = active else { return };
    if (kind == 0 && size != 1) || (kind == 1 && size != 2) || (kind == 4 && size != 3) {
        return wrong(INVALID_OPERATION);
    }
    let Some(captured) = shaders::captured() else { return };
    // Only whole primitives that every buffer has room for are kept.
    let separate = captured.separate;
    let stride = |spot: usize| -> u32 {
        let of = captured.registers.iter().filter(|r| !separate || r.varying == spot);
        4 * of.map(|r| r.parts).sum::<u32>()
    };
    let spots = if separate { captured.registers.last().map_or(0, |r| r.varying + 1) } else { 1 };
    let mut fit = primitives;
    for spot in 0..spots.min(SPOTS) {
        let b = s.spots[spot];
        let all = buffers::size(b.buffer);
        let room = if b.size != 0 { b.size.min(all.saturating_sub(b.at)) } else { all.saturating_sub(b.at) };
        fit = fit.min(room.saturating_sub(s.written[spot]) / (stride(spot) * size as u32).max(1));
    }
    if fit == 0 {
        return;
    }
    corners.truncate(fit as usize * size);
    let count = corners.len() as u32;
    let list = program::renumbered(vertices, &corners);
    let indices: Vec<u32> = (0..count).collect();
    if s.picture == 0 {
        gl().next += 1;
        s.picture = gl().next;
        command(op::TEXTURE, &[s.picture, 0, WIDE, TALL, 1, 1, UINTS, 0]);
    }
    // Draw with nothing on that a program set, and put it back after.
    let before = set().clone();
    let size_before = gl().size;
    gl().size = (WIDE, TALL);
    let mut results = Vec::new();
    let rows = count.div_ceil(WIDE);
    let together = ((TALL - WIDE) / rows.max(1) + 1) as usize;
    for group in captured.registers.chunks(together) {
        for (i, register) in group.iter().enumerate() {
        command(op::TARGETS, &[s.picture, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        {
            let plain = set();
            plain.on.clear();
            plain.mask = 15;
            plain.depth.1 = false;
            plain.viewport = [0, (TALL - WIDE - i as u32 * rows) as i32, WIDE as i32, WIDE as i32];
            plain.range = (0.0, 1.0);
        }
        gl().states.iter_mut().for_each(|v| *v = None);
        gl().told.clear();
        say(false, 1);
        state_upright();
        program::say_sides(None, 1);
        let pixel = program::shader(&captured.pixel[(register.whole != 0) as usize], true);
        tell(op::USE, 1, &[3, pixel]);
        program::draw(&register.code, 1, &list, &indices);
        flush();
        }
        let high = rows * group.len() as u32;
        let mut out = vec![[0u32; 4]; (WIDE * high) as usize];
        unsafe { host::blw_gpu_read(s.picture, 0, 0, 0, WIDE, high, UINTS, out.as_mut_ptr() as u32, 16 * WIDE) };
        results.extend(out.chunks((WIDE * rows) as usize).map(|of| of[..count as usize].to_vec()));
    }
    *set() = before;
    gl().size = size_before;
    gl().states.iter_mut().for_each(|v| *v = None);
    gl().told.clear();
    framebuffers::retarget();

    for spot in 0..spots.min(SPOTS) {
        let b = s.spots[spot];
        let mut to = buffers::place(b.buffer, b.at + s.written[spot]);
        for v in 0..count as usize {
            for (register, values) in captured.registers.iter().zip(&results) {
                if separate && register.varying != spot {
                    continue;
                }
                for k in 0..register.parts as usize {
                    let value = values[v][k];
                    // The bits are the number's own, of either kind.
                    write(to, value);
                    to += 4;
                }
            }
        }
        s.written[spot] += count * stride(spot);
    }
    s.kept += fit;
}

/// `GL_PRIMITIVES_GENERATED` and `GL_TRANSFORM_FEEDBACK_PRIMITIVES_WRITTEN`.
pub fn counts(target: u32) -> bool {
    matches!(target, 0x8c87 | 0x8c88)
}
fn counted(target: u32) -> u32 {
    if target == 0x8c87 { state().made } else { state().kept }
}
pub fn begin_count(target: u32, name: u32) {
    let now = counted(target);
    state().open.insert(target, (name, now));
}
pub fn end_count(target: u32) {
    let now = counted(target);
    match state().open.remove(&target) {
        Some((name, before)) => {
            state().results.insert(name, now - before);
        }
        None => wrong(INVALID_OPERATION),
    }
}
pub fn count_of(name: u32) -> Option<u32> {
    state().results.get(&name).copied()
}

//= void glBeginConditionalRender(i32, i32)
//= void glBeginConditionalRenderNV(i32, i32) = x_glBeginConditionalRender
#[no_mangle]
pub extern "C" fn x_glBeginConditionalRender(name: u32, mode: u32) {
    if later(move || x_glBeginConditionalRender(name, mode)) {
        return;
    }
    if !(0x8e13..=0x8e16).contains(&mode) {
        return wrong(INVALID_ENUM);
    }
    state().failed = newer::samples(name) == Some(0);
}
//= void glEndConditionalRender()
//= void glEndConditionalRenderNV() = x_glEndConditionalRender
#[no_mangle]
pub extern "C" fn x_glEndConditionalRender() {
    if later(|| x_glEndConditionalRender()) {
        return;
    }
    state().failed = false;
}
