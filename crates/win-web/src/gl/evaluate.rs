//! Evaluators: curves and surfaces of Bezier's, whose points make vertices.

use super::*;

/// Where the points of `glEvalMesh` are: how many steps there are, from where
/// and to where, for one and for two directions.
#[derive(Clone, Copy)]
pub struct Grid {
    pub one: (i32, f32, f32),
    pub two: [(i32, f32, f32); 2],
}
pub const GRID: Grid = Grid { one: (1, 0.0, 1.0), two: [(1, 0.0, 1.0); 2] };

#[derive(Clone, Default)]
pub struct Map {
    /// Points in each direction, and where these begin and end.
    pub order: [usize; 2],
    pub domain: [[f32; 2]; 2],
    /// The numbers of a point, one point after another, the second direction
    /// first.
    pub points: Vec<f32>,
}

/// What each map gives has so many numbers: colors, an index, normals, four
/// kinds of texture coordinates and two of vertices.
const SIZES: [usize; 9] = [4, 1, 3, 1, 2, 3, 4, 3, 4];

fn maps() -> &'static mut [Vec<Map>; 2] {
    global!(MAPS: [Vec<Map>; 2] = first())
}
fn first() -> [Vec<Map>; 2] {
    // At first each has one point.
    let points = [&[1.0; 4][..], &[1.0], &[0.0, 0.0, 1.0], &[0.0], &[0.0; 2], &[0.0; 3], &[0.0, 0.0, 0.0, 1.0], &[0.0; 3], &[0.0, 0.0, 0.0, 1.0]];
    let map = |p: &&[f32]| Map { order: [1, 1], domain: [[0.0, 1.0]; 2], points: p.to_vec() };
    std::array::from_fn(|_| points.iter().map(map).collect())
}
pub fn reset() {
    *maps() = first();
}
/// The map of a name, whether it has two directions, and its numbers a point.
fn of(target: u32) -> Option<(&'static mut Map, bool, usize)> {
    let (two, n) = match target {
        0xd90..=0xd98 => (false, target - 0xd90),
        0xdb0..=0xdb8 => (true, target - 0xdb0),
        _ => {
            wrong(INVALID_ENUM);
            return None;
        }
    };
    Some((&mut maps()[two as usize][n as usize], two, SIZES[n as usize]))
}

fn define(target: u32, domain: [[f32; 2]; 2], stride: [i32; 2], order: [i32; 2], read: impl Fn(u32) -> f32) {
    let Some((_, _, size)) = of(target) else { return };
    let bad = |i: usize| !(1..=30).contains(&order[i]) || stride[i] < size as i32 || domain[i][0] == domain[i][1];
    if bad(0) || (target >= 0xdb0 && bad(1)) {
        return wrong(INVALID_VALUE);
    }
    let points = (0..order[0])
        .flat_map(|i| (0..order[1]).map(move |j| i * stride[0] + j * stride[1]))
        .flat_map(|at| (0..size as i32).map(move |k| (at + k) as u32))
        .map(read)
        .collect();
    let map = Map { order: order.map(|v| v as usize), domain, points };
    let copy = map.clone();
    let put = move || {
        if let Some((m, ..)) = of(target) {
            *m = copy.clone();
        }
    };
    if !later(put) {
        of(target).into_iter().for_each(|(m, ..)| *m = map.clone());
    }
}
//= void glMap1f(i32, float, float, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glMap1f(target: u32, from: f32, to: f32, stride: i32, order: i32, at: u32) {
    define(target, [[from, to], [0.0, 1.0]], [stride, 1 << 20], [order, 1], |i| read(at + 4 * i));
}
//= void glMap1d(i32, double, double, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glMap1d(target: u32, from: f64, to: f64, stride: i32, order: i32, at: u32) {
    let domain = [[from as f32, to as f32], [0.0, 1.0]];
    define(target, domain, [stride, 1 << 20], [order, 1], |i| read::<f64>(at + 8 * i) as f32);
}
//= void glMap2f(i32, float, float, i32, i32, float, float, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glMap2f(
    target: u32,
    u0: f32,
    u1: f32,
    u_stride: i32,
    u_order: i32,
    v0: f32,
    v1: f32,
    v_stride: i32,
    v_order: i32,
    at: u32,
) {
    define(target, [[u0, u1], [v0, v1]], [u_stride, v_stride], [u_order, v_order], |i| read(at + 4 * i));
}
//= void glMap2d(i32, double, double, i32, i32, double, double, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glMap2d(
    target: u32,
    u0: f64,
    u1: f64,
    u_stride: i32,
    u_order: i32,
    v0: f64,
    v1: f64,
    v_stride: i32,
    v_order: i32,
    at: u32,
) {
    let domain = [[u0 as f32, u1 as f32], [v0 as f32, v1 as f32]];
    define(target, domain, [u_stride, v_stride], [u_order, v_order], |i| read::<f64>(at + 8 * i) as f32);
}

/// A point of a curve and how it goes on there, by de Casteljau.
fn curve(mut points: Vec<[f32; 4]>, t: f32) -> ([f32; 4], [f32; 4]) {
    let degree = points.len() - 1;
    let mut along = [0.0; 4];
    while points.len() > 1 {
        if points.len() == 2 {
            along = std::array::from_fn(|k| (points[1][k] - points[0][k]) * degree as f32);
        }
        points = points.windows(2).map(|p| std::array::from_fn(|k| p[0][k] + (p[1][k] - p[0][k]) * t)).collect();
    }
    (points[0], along)
}
/// What a map gives at a place, and how that goes on in both directions.
fn at(m: &Map, size: usize, place: [f32; 2]) -> [[f32; 4]; 3] {
    let t = [0, 1].map(|i| (place[i] - m.domain[i][0]) / (m.domain[i][1] - m.domain[i][0]));
    let point = |i: usize, j: usize| {
        let p = &m.points[(i * m.order[1] + j) * size..];
        std::array::from_fn(|k| if k < size { p[k] } else if k == 3 { 1.0 } else { 0.0 })
    };
    let rows: Vec<_> = (0..m.order[0]).map(|i| curve((0..m.order[1]).map(|j| point(i, j)).collect(), t[1])).collect();
    let (value, by_u) = curve(rows.iter().map(|r| r.0).collect(), t[0]);
    let (by_v, _) = curve(rows.iter().map(|r| r.1).collect(), t[0]);
    // The way that it goes is by the program's own measure.
    let measure = |v: [f32; 4], i: usize| v.map(|v| v / (m.domain[i][1] - m.domain[i][0]));
    [value, measure(by_u, 0), measure(by_v, 1)]
}

/// Make a vertex of the maps that are on. What is current stays so.
fn vertex_at(two: bool, place: [f32; 2]) {
    let base = if two { 0xdb0 } else { 0xd90 };
    let g = gl();
    let on = |n: u32| g.settings.on.contains(&(base + n));
    let give = |n: u32| at(&maps()[two as usize][n as usize], SIZES[n as usize], place);
    let mut v = g.now;
    if on(0) {
        v.color = packed(give(0)[0]);
    }
    if on(2) {
        v.normal = give(2)[0][..3].try_into().unwrap_or_default();
    }
    // Of those that are alike, the one with the most numbers counts.
    if let Some(n) = [6, 5, 4, 3].into_iter().find(|n| on(*n)) {
        v.uv[0] = give(n)[0];
    }
    let Some(n) = [8, 7].into_iter().find(|n| on(*n)) else { return };
    let [p, u, w] = give(n);
    if two && g.settings.on.contains(&0xd80) {
        // The way of a place that is divided goes by both of its parts.
        let way = |d: [f32; 4]| -> [f32; 3] { std::array::from_fn(|k| d[k] * p[3] - p[k] * d[3] * (n == 8) as u8 as f32) };
        let (a, b) = (way(u), way(w));
        let across = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let length = across.iter().map(|v| v * v).sum::<f32>().sqrt();
        if length > 0.0 {
            v.normal = across.map(|v| v / length);
        }
    }
    let by = if p[3] == 0.0 { 1.0 } else { p[3] };
    v.position = [p[0] / by, p[1] / by, p[2] / by];
    g.vertices.push(v);
}

macro_rules! coordinates {
    ($($name:ident($($v:ident: $t:ty),*) $two:literal $place:expr;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $name($($v: $t),*) {
            if later(move || $name($($v),*)) {
                return;
            }
            vertex_at($two, $place);
        }
    )*};
}
//= void glEvalCoord1f(float)
//= void glEvalCoord2f(float, float)
coordinates! {
    x_glEvalCoord1f(u: f32) false [u, 0.0];
    x_glEvalCoord2f(u: f32, v: f32) true [u, v];
}
//= void glEvalCoord1d(double)
#[no_mangle]
pub extern "C" fn x_glEvalCoord1d(u: f64) {
    x_glEvalCoord1f(u as f32);
}
//= void glEvalCoord2d(double, double)
#[no_mangle]
pub extern "C" fn x_glEvalCoord2d(u: f64, v: f64) {
    x_glEvalCoord2f(u as f32, v as f32);
}
//= void glEvalCoord1fv(ptr)
#[no_mangle]
pub extern "C" fn x_glEvalCoord1fv(at: u32) {
    x_glEvalCoord1f(read(at));
}
//= void glEvalCoord1dv(ptr)
#[no_mangle]
pub extern "C" fn x_glEvalCoord1dv(at: u32) {
    x_glEvalCoord1d(read(at));
}
//= void glEvalCoord2fv(ptr)
#[no_mangle]
pub extern "C" fn x_glEvalCoord2fv(at: u32) {
    x_glEvalCoord2f(read(at), read(at + 4));
}
//= void glEvalCoord2dv(ptr)
#[no_mangle]
pub extern "C" fn x_glEvalCoord2dv(at: u32) {
    x_glEvalCoord2d(read(at), read(at + 8));
}

//= void glMapGrid1f(i32, float, float)
#[no_mangle]
pub extern "C" fn x_glMapGrid1f(steps: i32, from: f32, to: f32) {
    if later(move || x_glMapGrid1f(steps, from, to)) {
        return;
    }
    if steps < 1 {
        return wrong(INVALID_VALUE);
    }
    set().grid.one = (steps, from, to);
}
//= void glMapGrid1d(i32, double, double)
#[no_mangle]
pub extern "C" fn x_glMapGrid1d(steps: i32, from: f64, to: f64) {
    x_glMapGrid1f(steps, from as f32, to as f32);
}
//= void glMapGrid2f(i32, float, float, i32, float, float)
#[no_mangle]
pub extern "C" fn x_glMapGrid2f(u_steps: i32, u0: f32, u1: f32, v_steps: i32, v0: f32, v1: f32) {
    if later(move || x_glMapGrid2f(u_steps, u0, u1, v_steps, v0, v1)) {
        return;
    }
    if u_steps < 1 || v_steps < 1 {
        return wrong(INVALID_VALUE);
    }
    set().grid.two = [(u_steps, u0, u1), (v_steps, v0, v1)];
}
//= void glMapGrid2d(i32, double, double, i32, double, double)
#[no_mangle]
pub extern "C" fn x_glMapGrid2d(u_steps: i32, u0: f64, u1: f64, v_steps: i32, v0: f64, v1: f64) {
    x_glMapGrid2f(u_steps, u0 as f32, u1 as f32, v_steps, v0 as f32, v1 as f32);
}

/// Where a step of the grid is.
fn step((steps, from, to): (i32, f32, f32), i: i32) -> f32 {
    if i == steps {
        to
    } else {
        from + (to - from) * i as f32 / steps as f32
    }
}
fn grid_point(i: i32, j: i32) {
    let [u, v] = set().grid.two;
    vertex_at(true, [step(u, i), step(v, j)]);
}
//= void glEvalPoint1(i32)
#[no_mangle]
pub extern "C" fn x_glEvalPoint1(i: i32) {
    if later(move || x_glEvalPoint1(i)) {
        return;
    }
    vertex_at(false, [step(set().grid.one, i), 0.0]);
}
//= void glEvalPoint2(i32, i32)
#[no_mangle]
pub extern "C" fn x_glEvalPoint2(i: i32, j: i32) {
    if later(move || x_glEvalPoint2(i, j)) {
        return;
    }
    grid_point(i, j);
}
//= void glEvalMesh1(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glEvalMesh1(mode: u32, from: i32, to: i32) {
    if later(move || x_glEvalMesh1(mode, from, to)) {
        return;
    }
    if !matches!(mode, 0x1b00 | 0x1b01) {
        return wrong(INVALID_ENUM);
    }
    x_glBegin(if mode == 0x1b00 { 0 } else { 3 });
    (from..=to).for_each(|i| x_glEvalPoint1(i));
    x_glEnd();
}
//= void glEvalMesh2(i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glEvalMesh2(mode: u32, u0: i32, u1: i32, v0: i32, v1: i32) {
    if later(move || x_glEvalMesh2(mode, u0, u1, v0, v1)) {
        return;
    }
    let row = |mode: u32, points: &mut dyn Iterator<Item = (i32, i32)>| {
        x_glBegin(mode);
        points.for_each(|(i, j)| grid_point(i, j));
        x_glEnd();
    };
    match mode {
        0x1b00 => row(0, &mut (u0..=u1).flat_map(|i| (v0..=v1).map(move |j| (i, j)))),
        0x1b01 => {
            (v0..=v1).for_each(|j| row(3, &mut (u0..=u1).map(|i| (i, j))));
            (u0..=u1).for_each(|i| row(3, &mut (v0..=v1).map(|j| (i, j))));
        }
        0x1b02 => (v0..v1).for_each(|j| row(8, &mut (u0..=u1).flat_map(|i| [(i, j), (i, j + 1)]))),
        _ => wrong(INVALID_ENUM),
    }
}

/// What a map is asked for: its points, how many there are, or where it goes.
fn get(target: u32, what: u32) -> Vec<f32> {
    let Some((m, two, _)) = of(target) else { return Vec::new() };
    let ways = 1 + two as usize;
    match what {
        0xa00 => m.points.clone(),
        0xa01 => m.order[..ways].iter().map(|v| *v as f32).collect(),
        0xa02 => m.domain[..ways].iter().flatten().copied().collect(),
        _ => {
            wrong(INVALID_ENUM);
            Vec::new()
        }
    }
}
//= void glGetMapfv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetMapfv(target: u32, what: u32, to: u32) {
    get(target, what).iter().enumerate().for_each(|(i, v)| write(to + 4 * i as u32, *v));
}
//= void glGetMapdv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetMapdv(target: u32, what: u32, to: u32) {
    get(target, what).iter().enumerate().for_each(|(i, v)| write(to + 8 * i as u32, *v as f64));
}
//= void glGetMapiv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetMapiv(target: u32, what: u32, to: u32) {
    get(target, what).iter().enumerate().for_each(|(i, v)| write(to + 4 * i as u32, v.round() as i32));
}
