//! Pictures without vertices: the raster position, bitmaps, pixels, copies of
//! them, and the accumulation buffer.

use super::*;

/// Where the next picture goes, with what a vertex there would have had.
#[derive(Clone, Copy)]
struct Raster {
    /// In the window, but for the last, which is that of clip space.
    at: [f32; 4],
    color: [f32; 4],
    uv: [[f32; 4]; UNITS],
    index: f32,
    distance: f32,
    valid: bool,
}
const START: Raster =
    Raster { at: [0.0, 0.0, 0.0, 1.0], color: [1.0; 4], uv: [[0.0, 0.0, 0.0, 1.0]; UNITS], index: 1.0, distance: 0.0, valid: true };

fn raster() -> &'static mut Raster {
    global!(RASTER: Raster = START)
}
/// Red, green, blue and alpha of each pixel, from the lowest row.
fn accumulated() -> &'static mut Vec<[f32; 4]> {
    global!(ACCUMULATED: Vec<[f32; 4]> = Vec::new())
}
pub fn reset() {
    *raster() = START;
    accumulated().clear();
}

pub fn values(what: u32) -> Option<Vec<f64>> {
    let r = raster();
    let real = |v: &[f32]| v.iter().map(|v| *v as f64).collect();
    Some(match what {
        0x0b04 => real(&r.color),
        0x0b05 => vec![r.index as f64],
        0x0b06 => real(&r.uv[gl().settings.unit]),
        0x0b07 => real(&r.at),
        0x0b08 => vec![r.valid as u8 as f64],
        0x0b09 => vec![r.distance as f64],
        _ => return None,
    })
}

pub fn put_raster([x, y, z, w]: [f32; 4]) {
    if later(move || put_raster([x, y, z, w])) {
        return;
    }
    let g = gl();
    let mut v = [Vertex { position: [x, y, z].map(|v| if w == 0.0 { v } else { v / w }), ..g.now }];
    let eye = turn(top(0x1700), [x, y, z, w]);
    let place = choose::clip([x, y, z, w]);
    let r = raster();
    r.valid = choose::inside(place, eye);
    if !r.valid {
        return;
    }
    let [wx, wy, wz] = choose::window(place);
    (r.at, r.color, r.index) = ([wx, wy, wz, place[3]], choose::lit(&v[0], 0, &normals())[0], g.index);
    r.distance = if set().fog_source == 0x8451 { g.now.fog } else { eye[2].abs() };
    for unit in 0..UNITS {
        coordinates(&g.settings.units[unit], g.stacks[2 + unit].last().unwrap_or(&IDENTITY), unit, &mut v);
        r.uv[unit] = v[0].uv[unit];
    }
}

/// Put the raster position in the window itself, with the current color.
pub fn put_window(x: f32, y: f32, z: f32) {
    if later(move || put_window(x, y, z)) {
        return;
    }
    let g = gl();
    let (near, far) = g.settings.range;
    let r = raster();
    let color = [16, 8, 0, 24].map(|shift| (g.now.color >> shift & 255) as f32 / 255.0);
    (r.at, r.color, r.index) = ([x, y, near + z.clamp(0.0, 1.0) * (far - near), 1.0], color, g.index);
    (r.uv, r.distance, r.valid) = (g.now.uv, 0.0, true);
}

/// A color with the fog that the raster position has.
fn fogged(c: [f32; 4]) -> [f32; 4] {
    let s = set();
    if !s.on.contains(&0xb60) {
        return c;
    }
    let (mode, density, start, end, color) = s.fog;
    let far = raster().distance;
    let left = match mode {
        0x2601 => (end - far) / (end - start),
        0x801 => (-(density * far).powi(2)).exp(),
        _ => (-density * far).exp(),
    }
    .clamp(0.0, 1.0);
    let fog = [16, 8, 0].map(|shift| (color >> shift & 255) as f32 / 255.0);
    std::array::from_fn(|i| if i < 3 { fog[i] + (c[i] - fog[i]) * left } else { c[3] })
}

/// A rectangle of the window: its corners, depth and color.
struct Piece {
    area: [f32; 4],
    depth: f32,
    color: u32,
}

/// Draw rectangles of the window. With `picture`, they show that texture,
/// which comes before those of the program.
fn pieces(all: &[Piece], picture: bool) {
    let g = gl();
    let (width, height) = g.size;
    if all.is_empty() || width == 0 {
        return;
    }
    let settings = g.settings.clone();
    let stacks = std::mem::replace(&mut g.stacks, std::array::from_fn(|_| vec![IDENTITY]));
    let s = &mut g.settings;
    // They are no polygons, have their light and fog, and lie in the window.
    // Programs do not work on them.
    for what in [0xb44, 0xb50, 0xb60, 0xb42, 0x8037, 0x8522, 0x8620, 0x8804, 0x8920].into_iter().chain(0x3000..0x3006) {
        s.on.remove(&what);
    }
    (s.viewport, s.range, s.flat, s.polygon) = ([0, 0, width as i32, height as i32], (0.0, 1.0), false, 0x1b02);
    s.units.iter_mut().flat_map(|u| &mut u.generators).for_each(|g| g.on = false);
    let mut uv = raster().uv;
    if picture {
        s.units.rotate_right(1);
        uv.rotate_right(1);
        let old = settings.units[0];
        s.units[0] = Unit { on: [false, true, false, false, false, false], bound: [0, PICTURE, 0, 0, 0, 0], environment: Environment { mode: 0x1e01, ..old.environment }, ..old };
        s.units[0].environment.bias = 0.0;
    }
    let mut p = IDENTITY;
    (p[0], p[5], p[10]) = (2.0 / width as f32, 2.0 / height as f32, 2.0);
    (p[12], p[13], p[14]) = (-1.0, -1.0, -1.0);
    g.stacks[1] = vec![p];
    let (mut vertices, mut order) = (Vec::with_capacity(4 * all.len()), Vec::with_capacity(6 * all.len()));
    for piece in all {
        let n = vertices.len() as u32;
        let [x0, y0, x1, y1] = piece.area;
        for (x, y, u, v) in [(x0, y0, 0.0, 0.0), (x1, y0, 1.0, 0.0), (x1, y1, 1.0, 1.0), (x0, y1, 0.0, 1.0)] {
            if picture {
                uv[0] = [u, v, 0.0, 1.0];
            }
            vertices.push(Vertex { position: [x, y, piece.depth], normal: [0.0, 0.0, 1.0], color: piece.color, uv, w: 1.0, edge: true, second: 0, fog: 0.0, row: 0 });
        }
        order.extend([0, 1, 2, 0, 2, 3].map(|i| n + i));
    }
    draw(4, vertices, order);
    let g = gl();
    (g.settings, g.stacks) = (settings, stacks);
}

/// Clear what the mask of the colors leaves, or that of the stencil.
pub fn fill_color() {
    let (width, height) = gl().size;
    let old = gl().settings.clone();
    let s = set();
    for what in [0xbc0, 0xb71, 0xb90, 0xbe2, 0xbf2] {
        s.on.remove(&what);
    }
    s.units.iter_mut().for_each(|u| u.on = [false; 6]);
    let color = s.clear.0;
    pieces(&[Piece { area: [0.0, 0.0, width as f32, height as f32], depth: 0.0, color }], false);
    gl().settings = old;
}
pub fn fill_stencil() {
    let (width, height) = gl().size;
    let old = (gl().settings.clone(), *raster());
    set().transfer.zoom = [width as f32, height as f32];
    *raster() = START;
    show_stencils(&[set().clear.2], 1);
    (gl().settings, *raster()) = old;
}

/// The name of the texture that pictures go by.
const PICTURE: u32 = u32::MAX - 8;

/// Draw a picture with its lowest left corner there, as wide as the zoom says.
fn show(all: &[[u8; 4]], width: u32, height: u32) {
    let g = gl();
    let [zoom_x, zoom_y] = g.settings.transfer.zoom;
    let [x, y, z, _] = raster().at;
    let id = PICTURE_ID;
    // One that is too large goes in parts.
    for (row, rows) in (0..height).step_by(LARGEST as usize).map(|r| (r, (height - r).min(LARGEST))) {
        for (column, columns) in (0..width).step_by(LARGEST as usize).map(|c| (c, (width - c).min(LARGEST))) {
            let t = Texture {
                id,
                kind: 0,
                size: (columns, rows),
                depth: 1,
                levels: 1,
                format: PLAIN,
                asked: 4,
                color: true,
                alpha: true,
                there: 1,
                filter: (0x2600, 0x2600),
                wrap: (0x812f, 0x812f),
                deep: 0x812f,
                anisotropy: 1,
                ..Default::default()
            };
            command(op::TEXTURE, &[id, 0, columns, rows, 1, 1, PLAIN, 0]);
            let part: Vec<[u8; 4]> = (row..row + rows)
                .flat_map(|r| all[(r * width + column) as usize..][..columns as usize].iter())
                .map(|p| if set().on.contains(&0xb60) { pixels::to_bytes(fogged(p.map(|v| v as f32 / 255.0))) } else { *p })
                .collect();
            upload(&t, 0, [0; 3], [columns, rows, 1], &part);
            gl().textures.insert(PICTURE, t);
            let (left, low) = (x + column as f32 * zoom_x, y + row as f32 * zoom_y);
            let area = [left, low, left + columns as f32 * zoom_x, low + rows as f32 * zoom_y];
            pieces(&[Piece { area, depth: z, color: !0 }], true);
            gl().textures.remove(&PICTURE);
        }
    }
}
const PICTURE_ID: u32 = 5;

/// Pixels with equal values next to each other, as (value, column, row, count).
fn runs<T: PartialEq + Copy>(all: &[T], width: u32) -> Vec<(T, u32, u32, u32)> {
    let mut out: Vec<(T, u32, u32, u32)> = Vec::new();
    for (i, v) in all.iter().enumerate() {
        let (x, y) = (i as u32 % width, i as u32 / width);
        match out.last_mut() {
            Some((w, _, row, count)) if w == v && *row == y => *count += 1,
            _ => out.push((*v, x, y, 1)),
        }
    }
    out
}
fn show_depths(all: &[f32], width: u32) {
    let [x, y, ..] = raster().at;
    let [zoom_x, zoom_y] = set().transfer.zoom;
    let color = packed(fogged(raster().color));
    let all: Vec<Piece> = runs(all, width)
        .into_iter()
        .map(|(depth, column, row, count)| {
            let (left, low) = (x + column as f32 * zoom_x, y + row as f32 * zoom_y);
            Piece { area: [left, low, left + count as f32 * zoom_x, low + zoom_y], depth, color }
        })
        .collect();
    pieces(&all, false);
}
fn show_stencils(all: &[u32], width: u32) {
    let [x, y, ..] = raster().at;
    let [zoom_x, zoom_y] = set().transfer.zoom;
    let mut by: BTreeMap<u32, Vec<Piece>> = BTreeMap::new();
    for (value, column, row, count) in runs(all, width) {
        let (left, low) = (x + column as f32 * zoom_x, y + row as f32 * zoom_y);
        let area = [left, low, left + count as f32 * zoom_x, low + zoom_y];
        by.entry(value & 255).or_default().push(Piece { area, depth: 0.0, color: 0 });
    }
    // Only the scissor and the mask of the stencil count.
    let old = gl().settings.clone();
    for (value, pieces_) in by {
        let s = set();
        for what in [0xbc0, 0xb71, 0xbe2, 0xbf2] {
            s.on.remove(&what);
        }
        s.on.insert(0xb90);
        s.mask = 0;
        s.stencil = [0x207, value, !0, old.stencil[3], 0x1e01, 0x1e01, 0x1e01];
        s.stencil_back = s.stencil;
        pieces(&pieces_, false);
    }
    gl().settings = old;
}

//= void glDrawPixels(i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glDrawPixels(width: u32, height: u32, format: u32, kind: u32, from: u32) {
    let (from, unpack) = pixels::keep_image(from, [width, height, 1], format, kind);
    let call = move || pixels::with(unpack, || picture(width, height, format, kind, from));
    if !later(call) {
        call();
    }
}
fn picture(width: u32, height: u32, format: u32, kind: u32, from: u32) {
    let r = *raster();
    if width == 0 || height == 0 || !r.valid || choose::raster(0x705, r.at, r.color, r.uv[0]) {
        return;
    }
    let store = gl().unpack;
    match format {
        0x1901 => {
            let all = pixels::plain(from, width, height, format, kind, &store, false);
            show_stencils(&all.into_iter().map(|v| pixels::stencil(v as i32)).collect::<Vec<_>>(), width);
        }
        0x1902 => {
            let all = pixels::plain(from, width, height, format, kind, &store, true);
            show_depths(&all.into_iter().map(|v| pixels::depth(v as f32)).collect::<Vec<_>>(), width);
        }
        0x1900 | 0x1903..=0x190a | 0x80e0 | 0x80e1 | 0x8000 => {
            show(&pixels::image(from, [width, height, 1], format, kind, &store), width, height);
        }
        _ => wrong(INVALID_ENUM),
    }
}
//= void glCopyPixels(i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glCopyPixels(x: i32, y: i32, width: u32, height: u32, what: u32) {
    if later(move || x_glCopyPixels(x, y, width, height, what)) {
        return;
    }
    let r = *raster();
    if width == 0 || height == 0 || !r.valid || choose::raster(0x706, r.at, r.color, r.uv[0]) {
        return;
    }
    match what {
        0x1800 => {
            let mut all = pixels::drawn(x, y, width, height);
            pixels::transfer(&mut all);
            show(&all, width, height);
        }
        0x1801 => show_depths(&pixels::depths(x, y, width, height).into_iter().map(pixels::depth).collect::<Vec<_>>(), width),
        0x1802 => {
            let all = pixels::stencils(x, y, width, height);
            show_stencils(&all.into_iter().map(|v| pixels::stencil(v as i32)).collect::<Vec<_>>(), width);
        }
        _ => wrong(INVALID_ENUM),
    }
}
//= void glBitmap(i32, i32, float, float, float, float, ptr)
#[no_mangle]
pub extern "C" fn x_glBitmap(width: u32, height: u32, x: f32, y: f32, by_x: f32, by_y: f32, from: u32) {
    let (from, unpack) = pixels::keep_image(from, [width, height, 1], 0x1900, pixels::BITMAP);
    let call = move || pixels::with(unpack, || bitmap(width, height, [x, y], [by_x, by_y], from));
    if !later(call) {
        call();
    }
}
fn bitmap(width: u32, height: u32, origin: [f32; 2], by: [f32; 2], from: u32) {
    let r = *raster();
    if !r.valid {
        return;
    }
    if !choose::raster(0x704, r.at, r.color, r.uv[0]) && from != 0 && width != 0 {
        let color = packed(fogged(r.color));
        // Its pixels are whole ones of the window.
        let (left, low) = ((r.at[0] - origin[0]).floor(), (r.at[1] - origin[1]).floor());
        let all: Vec<Piece> = runs(&pixels::bits(from, width, height, &gl().unpack), width)
            .into_iter()
            .filter(|run| run.0)
            .map(|(_, column, row, count)| {
                let (x, y) = (left + column as f32, low + row as f32);
                Piece { area: [x, y, x + count as f32, y + 1.0], depth: r.at[2], color }
            })
            .collect();
        pieces(&all, false);
    }
    let r = raster();
    (r.at[0], r.at[1]) = (r.at[0] + by[0], r.at[1] + by[1]);
}

// ---- The accumulation buffer --------------------------------------------------------------

/// The buffer, which is as large as the picture.
fn whole() -> &'static mut Vec<[f32; 4]> {
    let (width, height) = gl().size;
    let a = accumulated();
    a.resize((width * height) as usize, [0.0; 4]);
    a
}
/// The rows and columns that the scissor leaves.
fn area() -> (std::ops::Range<usize>, std::ops::Range<usize>) {
    let (width, height) = gl().size;
    let s = set();
    if !s.on.contains(&0xc11) {
        return (0..height as usize, 0..width as usize);
    }
    let [x, y, w, h] = s.scissor;
    let within = |v: i32, most: u32| v.clamp(0, most as i32) as usize;
    (within(y, height)..within(y + h, height), within(x, width)..within(x + w, width))
}
pub fn clear() {
    let (rows, columns) = area();
    let width = gl().size.0 as usize;
    let all = whole();
    for row in rows {
        all[row * width..][columns.clone()].fill(set().accumulated);
    }
}
//= void glClearAccum(float, float, float, float)
#[no_mangle]
pub extern "C" fn x_glClearAccum(r: f32, g: f32, b: f32, a: f32) {
    if later(move || x_glClearAccum(r, g, b, a)) {
        return;
    }
    set().accumulated = [r, g, b, a].map(|v| v.clamp(-1.0, 1.0));
}
//= void glAccum(i32, float)
#[no_mangle]
pub extern "C" fn x_glAccum(what: u32, by: f32) {
    if later(move || x_glAccum(what, by)) {
        return;
    }
    let (width, height) = gl().size;
    let (rows, columns) = area();
    if rows.is_empty() || columns.is_empty() {
        return;
    }
    let each = || rows.clone().flat_map(|row| columns.clone().map(move |x| row * width as usize + x));
    match what {
        0x100 | 0x101 => {
            let now = pixels::drawn(0, 0, width, height);
            let all = whole();
            for i in each() {
                let old = if what == 0x100 { all[i] } else { [0.0; 4] };
                all[i] = std::array::from_fn(|k| old[k] + now[i][k] as f32 / 255.0 * by);
            }
        }
        0x103 => each().for_each(|i| whole()[i] = whole()[i].map(|v| v * by)),
        0x104 => each().for_each(|i| whole()[i] = whole()[i].map(|v| v + by)),
        0x102 => {
            let now: Vec<[u8; 4]> = whole().iter().map(|p| pixels::to_bytes(p.map(|v| v * by))).collect();
            // It goes there as it is, but for the scissor and the mask.
            let (old, was) = (gl().settings.clone(), *raster());
            let s = set();
            for on in [0xbc0, 0xb71, 0xb90, 0xbe2, 0xbf2, 0xb60] {
                s.on.remove(&on);
            }
            s.units.iter_mut().for_each(|u| u.on = [false; 6]);
            s.transfer.zoom = [1.0; 2];
            *raster() = START;
            show(&now, width, height);
            (gl().settings, *raster()) = (old, was);
        }
        _ => wrong(INVALID_ENUM),
    }
}
