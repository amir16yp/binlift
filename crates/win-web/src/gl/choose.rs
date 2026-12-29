//! Selection and feedback: what would be drawn is told to the program instead.
//! Also what else has to be worked out here of where vertices go and how they
//! are lit.

use super::*;

const RENDER: u32 = 0x1c00;
const FEEDBACK: u32 = 0x1c01;
const SELECT: u32 = 0x1c02;

#[derive(Default)]
struct Choice {
    mode: u32,
    /// The buffers: where they are, how many words they have, and how many are
    /// used, which may be more.
    select: (u32, u32, u32),
    feedback: (u32, u32, u32),
    /// What the numbers of a vertex are.
    kind: u32,
    names: Vec<u32>,
    hits: u32,
    /// The nearest and the furthest of what was hit since the names changed.
    hit: Option<(f32, f32)>,
    /// Whether the next line begins a row of them.
    fresh: bool,
}

fn choice() -> &'static mut Choice {
    global!(CHOICE: Choice = Choice { mode: RENDER, ..Default::default() })
}
pub fn reset() {
    *choice() = Choice { mode: RENDER, ..Default::default() };
}

pub fn values(what: u32) -> Option<Vec<f64>> {
    let c = choice();
    Some(match what {
        0x0c40 => vec![c.mode as f64],
        0x0d70 => vec![c.names.len() as f64],
        0x0df1 => vec![c.feedback.1 as f64],
        0x0df2 => vec![c.kind as f64],
        0x0df4 => vec![c.select.1 as f64],
        _ => return None,
    })
}
/// Where the buffers are.
pub fn buffers() -> (u32, u32) {
    (choice().feedback.0, choice().select.0)
}

// ---- Where vertices go -------------------------------------------------------------

/// The place of a vertex in clip space.
pub fn clip(at: [f32; 4]) -> [f32; 4] {
    turn(top(0x1701), turn(top(0x1700), at))
}
/// The place in the window, and 1 over the last coordinate.
pub fn window([x, y, z, w]: [f32; 4]) -> [f32; 3] {
    let s = set();
    let [left, low, width, height] = s.viewport.map(|v| v as f32);
    let w = if w == 0.0 { 1.0 } else { w };
    [
        left + (x / w + 1.0) * width / 2.0,
        low + (y / w + 1.0) * height / 2.0,
        s.range.0 + (z / w + 1.0) * (s.range.1 - s.range.0) / 2.0,
    ]
}
fn unpacked(c: u32) -> [f32; 4] {
    [16, 8, 0, 24].map(|shift| (c >> shift & 255) as f32 / 255.0)
}
/// Whether things are drawn, not told.
pub fn drawing() -> bool {
    choice().mode == RENDER
}
/// Whether the side of a polygon that is seen is one that is drawn.
pub fn seen(corners: impl Iterator<Item = [f32; 3]>) -> bool {
    let front = front(corners);
    match set().cull {
        0x404 => !front,
        0x405 => front,
        _ => false,
    }
}
/// Whether that is its front.
pub fn front(corners: impl Iterator<Item = [f32; 3]>) -> bool {
    let at: Vec<_> = corners.map(|[x, y, z]| window(clip([x, y, z, 1.0]))).collect();
    let area: f32 = (0..at.len())
        .map(|i| {
            let (a, b) = (at[i], at[(i + 1) % at.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    (area > 0.0) != set().clockwise
}
/// Whether a place is in what is seen, and on the right side of the program's
/// planes.
pub fn inside(place: [f32; 4], eye: [f32; 4]) -> bool {
    distances(place, eye).iter().all(|d| *d >= 0.0)
}
fn distances([x, y, z, w]: [f32; 4], eye: [f32; 4]) -> Vec<f32> {
    let s = set();
    let mut out = vec![w + x, w - x, w + y, w - y, w + z, w - z];
    out.extend((0..6).filter(|i| s.on.contains(&(0x3000 + i))).map(|i| {
        s.planes[i as usize].iter().zip(eye).map(|(p, v)| p * v).sum::<f32>()
    }));
    out
}

/// The color of a side of a vertex after the lights, and what of it comes
/// after the textures.
pub fn lit(v: &Vertex, side: usize, back: &Option<Matrix>) -> [[f32; 4]; 2] {
    let own = unpacked(v.color);
    let s = set();
    if !s.on.contains(&0xb50) {
        return [own, [0.0; 4]];
    }
    let (tracked, material) = (tracked(side), &s.materials[side]);
    let part = |i: usize| if tracked >> i & 1 != 0 { own } else { std::array::from_fn(|k| material[4 * i + k]) };
    let (diffuse, ambient, specular, emissive) = (part(0), part(1), part(2), part(3));
    let unit = |v: [f32; 3]| {
        let n = v.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-20);
        v.map(|v| v / n)
    };
    let dot = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
    let eye = turn(top(0x1700), [v.position[0], v.position[1], v.position[2], 1.0]);
    let mut n = normal_in_eye(back, v.normal);
    if s.on.contains(&0xba1) || s.on.contains(&0x803a) {
        n = unit(n);
    }
    if side == 1 {
        n = n.map(|v| -v);
    }
    let view = if s.model.0 { unit([-eye[0], -eye[1], -eye[2]]) } else { [0.0, 0.0, 1.0] };
    let mut second = [0.0; 4];
    let base = [16, 8, 0].map(|shift| (s.ambient >> shift & 255) as f32 / 255.0);
    let mut out: [f32; 4] = std::array::from_fn(|k| if k < 3 { emissive[k] + ambient[k] * base[k] } else { diffuse[3] });
    for l in s.lights.iter().filter(|l| l.on) {
        let p = l.position;
        let to: [f32; 3] = if p[3] == 0.0 { [p[0], p[1], p[2]] } else { std::array::from_fn(|k| p[k] / p[3] - eye[k]) };
        let far = dot(to, to).sqrt();
        let to = unit(to);
        let mut fade = if p[3] == 0.0 { 1.0 } else { 1.0 / (l.fade[0] + l.fade[1] * far + l.fade[2] * far * far).max(1e-6) };
        if l.cutoff < 180.0 {
            let rho = dot(to.map(|v| -v), unit(l.aim));
            fade *= if rho < l.cutoff.to_radians().cos() { 0.0 } else { rho.max(0.0).powf(l.exponent) };
        }
        let facing = dot(n, to);
        let half = unit(std::array::from_fn(|k| to[k] + view[k]));
        let shine = if facing > 0.0 { dot(n, half).max(0.0).powf(material[16]) } else { 0.0 };
        for k in 0..3 {
            out[k] += fade * (l.ambient[k] * ambient[k] + facing.max(0.0) * l.diffuse[k] * diffuse[k]);
            [&mut out, &mut second][s.model.2 as usize][k] += fade * shine * l.specular[k] * specular[k];
        }
    }
    [out, second].map(|c| c.map(|v| v.clamp(0.0, 1.0)))
}

// ---- What is told ---------------------------------------------------------------------

/// A corner: its place in clip space, the color, the coordinates of the texture
/// and the place before the projection.
type Corner = [f32; 16];

fn corner(v: &Vertex) -> Corner {
    let at = [v.position[0], v.position[1], v.position[2], 1.0];
    let (eye, place) = (turn(top(0x1700), at), clip(at));
    let mut alone = [*v];
    if choice().mode == FEEDBACK {
        let u = set().units[0];
        coordinates(&u, gl().stacks[2].last().unwrap_or(&IDENTITY), 0, &mut alone);
    }
    // The light is in it already.
    let color = unpacked(v.color);
    let mut out = [0.0; 16];
    out[..4].copy_from_slice(&place);
    out[4..8].copy_from_slice(&color);
    out[8..12].copy_from_slice(&alone[0].uv[0]);
    out[12..].copy_from_slice(&eye);
    out
}
fn sides(c: &Corner) -> Vec<f32> {
    distances([c[0], c[1], c[2], c[3]], [c[12], c[13], c[14], c[15]])
}
fn between(a: &Corner, b: &Corner, by: f32) -> Corner {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * by)
}
/// What is left of a polygon, or of a line if there are two corners.
fn cut(mut corners: Vec<Corner>) -> Vec<Corner> {
    let count = sides(&corners[0]).len();
    for side in 0..count {
        let far: Vec<f32> = corners.iter().map(|c| sides(c)[side]).collect();
        let n = corners.len();
        let mut left = Vec::new();
        for i in 0..n {
            if far[i] >= 0.0 {
                left.push(corners[i]);
            }
            let next = (i + 1) % n;
            // The line back of a line is itself.
            if (n > 2 || i == 0) && (far[i] < 0.0) != (far[next] < 0.0) {
                left.push(between(&corners[i], &corners[next], far[i] / (far[i] - far[next])));
            }
        }
        corners = left;
        if corners.is_empty() {
            break;
        }
    }
    corners
}

fn tell(words: &[f32]) {
    let (at, size, used) = &mut choice().feedback;
    for v in words {
        if *used < *size {
            write(*at + 4 * *used, *v);
        }
        *used += 1;
    }
}
fn tell_corner(c: &Corner) {
    let [x, y, z] = window([c[0], c[1], c[2], c[3]]);
    match choice().kind {
        0x600 => tell(&[x, y]),
        0x601 => tell(&[x, y, z]),
        kind => {
            tell(&[x, y, z]);
            if kind == 0x604 {
                tell(&[c[3]]);
            }
            tell(&c[4..8]);
            if kind != 0x602 {
                tell(&c[8..12]);
            }
        }
    }
}
fn hit(depth: f32) {
    let hit = &mut choice().hit;
    let (near, far) = hit.unwrap_or((depth, depth));
    *hit = Some((near.min(depth), far.max(depth)));
}

/// Whether nothing is drawn, as the program wants to be told.
pub fn chosen(primitive: u32, vertices: &[Vertex], indices: &[u32]) -> bool {
    let mode = choice().mode;
    if mode == RENDER {
        return false;
    }
    let size = match primitive {
        1 => 1,
        2 => 2,
        _ => 3,
    };
    choice().fresh = true;
    for part in indices.chunks_exact(size) {
        let all: Vec<&Vertex> = part.iter().map(|i| &vertices[*i as usize]).collect();
        if size == 3 && set().on.contains(&0xb44) && !seen(all.iter().map(|v| v.position)) {
            continue;
        }
        let left = cut(all.into_iter().map(corner).collect());
        if left.is_empty() {
            continue;
        }
        if mode == SELECT {
            left.iter().for_each(|c| hit(window([c[0], c[1], c[2], c[3]])[2]));
            continue;
        }
        match size {
            1 => tell(&[0x701 as f32]),
            2 => tell(&[if std::mem::replace(&mut choice().fresh, false) { 0x707 } else { 0x702 } as f32]),
            _ => tell(&[0x703 as f32, left.len() as f32]),
        }
        left.iter().for_each(tell_corner);
    }
    true
}
/// The same for pixels at the raster position, which are of a kind of their own.
pub fn raster(kind: u32, at: [f32; 4], color: [f32; 4], uv: [f32; 4]) -> bool {
    match choice().mode {
        RENDER => return false,
        SELECT => hit(at[2]),
        _ => {
            tell(&[kind as f32]);
            let all: &[f32] = match choice().kind {
                0x600 => &at[..2],
                0x604 => &at,
                _ => &at[..3],
            };
            tell(all);
            if choice().kind >= 0x602 {
                tell(&color);
            }
            if choice().kind >= 0x603 {
                tell(&uv);
            }
        }
    }
    true
}

/// Write down what was hit with the names as they are.
fn record() {
    let c = choice();
    let Some((near, far)) = c.hit.take() else { return };
    let depth = |v: f32| (v as f64 * 4294967295.0) as u32;
    let mut words = vec![c.names.len() as u32, depth(near), depth(far)];
    words.extend(&c.names);
    for v in words {
        if c.select.2 < c.select.1 {
            write(c.select.0 + 4 * c.select.2, v);
        }
        c.select.2 += 1;
    }
    c.hits += 1;
}

//= i32 glRenderMode(i32)
#[no_mangle]
pub extern "C" fn x_glRenderMode(mode: u32) -> i32 {
    if !(RENDER..=SELECT).contains(&mode) {
        wrong(INVALID_ENUM);
        return 0;
    }
    if (mode == FEEDBACK && choice().feedback.0 == 0) || (mode == SELECT && choice().select.0 == 0) {
        wrong(INVALID_OPERATION);
        return 0;
    }
    let count = |(_, size, used): (u32, u32, u32), n: u32| if used > size { -1 } else { n as i32 };
    let result = match choice().mode {
        SELECT => {
            record();
            count(choice().select, choice().hits)
        }
        FEEDBACK => count(choice().feedback, choice().feedback.2),
        _ => 0,
    };
    let c = choice();
    c.mode = mode;
    (c.select.2, c.feedback.2, c.hits, c.hit) = (0, 0, 0, None);
    c.names.clear();
    result
}
//= void glSelectBuffer(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glSelectBuffer(size: u32, at: u32) {
    if choice().mode == SELECT {
        return wrong(INVALID_OPERATION);
    }
    choice().select = (at, size, 0);
}
//= void glFeedbackBuffer(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glFeedbackBuffer(size: u32, kind: u32, at: u32) {
    if choice().mode == FEEDBACK {
        return wrong(INVALID_OPERATION);
    }
    if !(0x600..=0x604).contains(&kind) {
        return wrong(INVALID_ENUM);
    }
    choice().feedback = (at, size, 0);
    choice().kind = kind;
}
//= void glPassThrough(float)
#[no_mangle]
pub extern "C" fn x_glPassThrough(v: f32) {
    if later(move || x_glPassThrough(v)) {
        return;
    }
    if choice().mode == FEEDBACK {
        tell(&[0x700 as f32, v]);
    }
}
/// Change the names, if they count.
fn rename(f: impl FnOnce(&mut Vec<u32>)) {
    if choice().mode == SELECT {
        record();
        f(&mut choice().names);
    }
}
//= void glInitNames()
#[no_mangle]
pub extern "C" fn x_glInitNames() {
    if later(move || x_glInitNames()) {
        return;
    }
    rename(Vec::clear);
}
//= void glPushName(i32)
#[no_mangle]
pub extern "C" fn x_glPushName(name: u32) {
    if later(move || x_glPushName(name)) {
        return;
    }
    rename(|n| if n.len() < 128 { n.push(name) } else { wrong(0x503) });
}
//= void glPopName()
#[no_mangle]
pub extern "C" fn x_glPopName() {
    if later(move || x_glPopName()) {
        return;
    }
    rename(|n| {
        if n.pop().is_none() {
            wrong(0x504);
        }
    });
}
//= void glLoadName(i32)
#[no_mangle]
pub extern "C" fn x_glLoadName(name: u32) {
    if later(move || x_glLoadName(name)) {
        return;
    }
    rename(|n| match n.last_mut() {
        Some(last) => *last = name,
        None => wrong(INVALID_OPERATION),
    });
}
