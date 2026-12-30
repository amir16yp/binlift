//! Regions: rectangles that do not overlap, in bands from top to bottom.

/// Left, top, right and bottom; the last two are not in it.
pub type Rect = [i32; 4];
pub type Region = Vec<Rect>;

pub const AND: i32 = 1;
pub const OR: i32 = 2;
pub const XOR: i32 = 3;
pub const DIFF: i32 = 4;

pub fn rect(r: Rect) -> Region {
    let r = [r[0].min(r[2]), r[1].min(r[3]), r[0].max(r[2]), r[1].max(r[3])];
    if r[0] < r[2] && r[1] < r[3] {
        vec![r]
    } else {
        Vec::new()
    }
}

/// The parts of a row that are in `a` and `b` as `how` says.
fn spans(a: &[(i32, i32)], b: &[(i32, i32)], how: i32) -> Vec<(i32, i32)> {
    let mut edges: Vec<i32> = a.iter().chain(b).flat_map(|s| [s.0, s.1]).collect();
    edges.sort_unstable();
    edges.dedup();
    let mut out: Vec<(i32, i32)> = Vec::new();
    for w in edges.windows(2) {
        let within = |s: &[(i32, i32)]| s.iter().any(|s| s.0 <= w[0] && w[1] <= s.1);
        let (p, q) = (within(a), within(b));
        let keep = match how {
            AND => p && q,
            OR => p || q,
            XOR => p != q,
            _ => p && !q,
        };
        if keep {
            match out.last_mut() {
                Some(last) if last.1 == w[0] => last.1 = w[1],
                _ => out.push((w[0], w[1])),
            }
        }
    }
    out
}

pub fn combine(a: &[Rect], b: &[Rect], how: i32) -> Region {
    let mut edges: Vec<i32> = a.iter().chain(b).flat_map(|r| [r[1], r[3]]).collect();
    edges.sort_unstable();
    edges.dedup();
    let mut out = Region::new();
    // Where the last band begins in `out`.
    let mut band = 0;
    for w in edges.windows(2) {
        let row = |r: &[Rect]| -> Vec<(i32, i32)> {
            r.iter().filter(|r| r[1] <= w[0] && w[1] <= r[3]).map(|r| (r[0], r[2])).collect()
        };
        let new = spans(&row(a), &row(b), how);
        let last = &out[band..];
        let same = !new.is_empty()
            && last.len() == new.len()
            && last.iter().zip(&new).all(|(r, s)| r[3] == w[0] && (r[0], r[2]) == *s);
        if same {
            out[band..].iter_mut().for_each(|r| r[3] = w[1]);
        } else if !new.is_empty() {
            band = out.len();
            out.extend(new.iter().map(|s| [s.0, w[0], s.1, w[1]]));
        }
    }
    out
}

/// One made of rows, each with its own parts.
pub fn from_spans(rows: &[(i32, i32, i32)]) -> Region {
    let parts: Vec<Rect> = rows.iter().map(|&(y, l, r)| [l, y, r, y + 1]).collect();
    combine(&parts, &[], OR)
}

pub fn bounds(r: &[Rect]) -> Rect {
    r.iter()
        .copied()
        .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
        .unwrap_or([0; 4])
}

/// What `GetRegionData` and the functions that make a region answer.
pub fn kind(r: &[Rect]) -> i32 {
    match r.len() {
        0 => 1,
        1 => 2,
        _ => 3,
    }
}
