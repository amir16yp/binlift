//! ATI's rounded triangles: each becomes a curved one that goes by the normals of
//! its corners, and that many small ones.

use super::*;

#[derive(Clone, Copy)]
struct Patches {
    level: u32,
    /// Whether places and normals are on curves, or as flat as without this.
    points: u32,
    normals: u32,
}
const START: Patches = Patches { level: 0, points: 0x87f6, normals: 0x87f8 };
const MOST: u32 = 7;

fn state() -> &'static mut Patches {
    global!(PATCHES: Patches = START)
}
pub fn reset() {
    *state() = START;
}
pub fn values(what: u32) -> Option<Vec<f64>> {
    let s = state();
    Some(vec![match what {
        0x87f0 => set().on.contains(&what) as u32,
        0x87f1 => MOST,
        0x87f2 => s.points,
        0x87f3 => s.normals,
        0x87f4 => s.level,
        _ => return None,
    } as f64])
}

//= void glPNTrianglesiATI(i32, i32)
#[no_mangle]
pub extern "C" fn x_glPNTrianglesiATI(what: u32, v: i32) {
    if later(move || x_glPNTrianglesiATI(what, v)) {
        return;
    }
    let s = state();
    match (what, v as u32) {
        (0x87f4, level) if level <= MOST => s.level = level,
        (0x87f4, _) => wrong(INVALID_VALUE),
        (0x87f2, mode @ (0x87f5 | 0x87f6)) => s.points = mode,
        (0x87f3, mode @ (0x87f7 | 0x87f8)) => s.normals = mode,
        _ => wrong(INVALID_ENUM),
    }
}
//= void glPNTrianglesfATI(i32, float)
#[no_mangle]
pub extern "C" fn x_glPNTrianglesfATI(what: u32, v: f32) {
    x_glPNTrianglesiATI(what, v as i32);
}

type Point = [f32; 3];
fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn sum(parts: &[(f32, Point)]) -> Point {
    std::array::from_fn(|i| parts.iter().map(|(by, p)| by * p[i]).sum())
}

/// The triangles that a draw's become, if that is asked for. A program for
/// vertices would have to come after this, so that it has none.
pub fn round(mode: u32, vertices: &[Vertex], order: &[u32]) -> Option<(Vec<Vertex>, Vec<u32>)> {
    let s = *state();
    if mode < 4 || s.level == 0 || !set().on.contains(&0x87f0) || program::vertex_on() {
        return None;
    }
    let n = order.len();
    let corners: Vec<[usize; 3]> = match mode {
        4 => (0..n / 3).map(|t| [3 * t, 3 * t + 1, 3 * t + 2]).collect(),
        5 => (2..n).map(|i| if i % 2 == 0 { [i - 2, i - 1, i] } else { [i - 1, i - 2, i] }).collect(),
        7 => (0..n / 4).flat_map(|q| [[4 * q, 4 * q + 1, 4 * q + 2], [4 * q, 4 * q + 2, 4 * q + 3]]).collect(),
        8 => (1..n / 2).flat_map(|q| [[2 * q - 2, 2 * q - 1, 2 * q + 1], [2 * q - 2, 2 * q + 1, 2 * q]]).collect(),
        _ => (2..n).map(|i| [0, i - 1, i]).collect(),
    };
    let (mut out, mut list) = (Vec::new(), Vec::new());
    let steps = s.level + 1;
    for t in corners {
        let v = t.map(|i| vertices[order[i] as usize]);
        let (p, m) = (v.map(|v| v.position), v.map(|v| v.normal));
        // How far a point on an edge, a third of the way from `i`, is from there
        // to the plane of the corner.
        let edge = |i: usize, j: usize| {
            let off = dot(sum(&[(1.0, p[j]), (-1.0, p[i])]), m[i]);
            sum(&[(2.0 / 3.0, p[i]), (1.0 / 3.0, p[j]), (-off / 3.0, m[i])])
        };
        let edges = [(0, 1), (1, 0), (1, 2), (2, 1), (2, 0), (0, 2)].map(|(i, j)| (i, j, edge(i, j)));
        let around: Point = sum(&edges.map(|(_, _, e)| (1.0 / 6.0, e)));
        let middle = sum(&[(1.5, around), (-0.5 / 3.0, p[0]), (-0.5 / 3.0, p[1]), (-0.5 / 3.0, p[2])]);
        let between_normals = |i: usize, j: usize| {
            let (way, both) = (sum(&[(1.0, p[j]), (-1.0, p[i])]), sum(&[(1.0, m[i]), (1.0, m[j])]));
            let by = 2.0 * dot(way, both) / dot(way, way).max(1e-20);
            let h = sum(&[(1.0, both), (-by, way)]);
            let length = dot(h, h).sqrt().max(1e-20);
            h.map(|v| v / length)
        };
        let halves = [(0, 1), (1, 2), (2, 0)].map(|(i, j)| (i, j, between_normals(i, j)));
        let first = out.len() as u32;
        for row in 0..=steps {
            for column in 0..=steps - row {
                let b = [(steps - row - column) as f32, column as f32, row as f32].map(|v| v / steps as f32);
                let mut mixed = if row == steps { v[2] } else { between(&between(&v[0], &v[1], b[1] / (b[0] + b[1])), &v[2], b[2]) };
                if s.points == 0x87f6 {
                    let mut parts: Vec<(f32, Point)> = (0..3).map(|i| (b[i].powi(3), p[i])).collect();
                    parts.extend(edges.map(|(i, j, e)| (3.0 * b[i] * b[i] * b[j], e)));
                    parts.push((6.0 * b[0] * b[1] * b[2], middle));
                    mixed.position = sum(&parts);
                }
                if s.normals == 0x87f8 {
                    let mut parts: Vec<(f32, Point)> = (0..3).map(|i| (b[i] * b[i], m[i])).collect();
                    parts.extend(halves.map(|(i, j, h)| (b[i] * b[j], h)));
                    mixed.normal = sum(&parts);
                }
                let length = dot(mixed.normal, mixed.normal).sqrt();
                if length > 0.0 {
                    mixed.normal = mixed.normal.map(|v| v / length);
                }
                out.push(mixed);
            }
        }
        // Where a row begins: those before it are each one shorter than the last.
        let at = |row: u32, column: u32| first + row * (2 * steps + 3 - row) / 2 + column;
        for row in 0..steps {
            for column in 0..steps - row {
                list.extend([at(row, column), at(row, column + 1), at(row + 1, column)]);
                if column + 1 < steps - row {
                    list.extend([at(row, column + 1), at(row + 1, column + 1), at(row + 1, column)]);
                }
            }
        }
    }
    Some((out, list))
}
