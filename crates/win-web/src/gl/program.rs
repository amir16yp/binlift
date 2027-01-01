//! The programs of ARB_vertex_program and ARB_fragment_program, their attributes
//! and constants, and drawing with any stage that is not OpenGL's own.

use super::assemble::{Code, Slot, assemble};
use super::*;
use std::rc::Rc;

pub const VERTEX: u32 = 0x8620;
pub const FRAGMENT: u32 = 0x8804;

#[derive(Default)]
struct Program {
    text: Vec<u8>,
    /// Nothing if the text is wrong or not there.
    code: Option<Rc<Code>>,
    locals: BTreeMap<u32, [f32; 4]>,
    /// The page's number for its shader.
    shader: u32,
}

struct Programs {
    /// By whether they are for fragments, and the name.
    all: BTreeMap<(bool, u32), Program>,
    /// Names that are taken, without a program yet.
    names: std::collections::BTreeSet<u32>,
    bound: [u32; 2],
    environment: [BTreeMap<u32, [f32; 4]>; 2],
    /// Where the last text was wrong, from -1, and why.
    fault: (i32, String),
    /// The attributes as they were set by number, with what OpenGL's own were
    /// then: one that was set later counts.
    set: [([f32; 4], [f32; 4]); 16],
    /// The attributes that a program reads, for each vertex.
    rows: Vec<[f32; 4]>,
    wide: usize,
    /// Shaders by their text, and declarations by their attributes.
    shaders: BTreeMap<String, u32>,
    declarations: BTreeMap<(u32, u32), u32>,
    /// The attributes that were last set as whole numbers, a bit each.
    wholes: u32,
    /// Whether the program is left aside for the moment.
    aside: bool,
}

fn state() -> &'static mut Programs {
    global!(PROGRAMS: Programs = Programs {
        all: BTreeMap::new(),
        names: Default::default(),
        bound: [0; 2],
        environment: Default::default(),
        fault: (-1, String::new()),
        set: std::array::from_fn(|n| (common(n), common(n))),
        rows: Vec::new(),
        wide: 0,
        shaders: BTreeMap::new(),
        declarations: BTreeMap::new(),
        wholes: 0,
        aside: false,
    })
}
pub fn reset() {
    let s = state();
    s.all.clear();
    s.names.clear();
    (s.bound, s.fault) = ([0; 2], (-1, String::new()));
    s.environment = Default::default();
    s.set = std::array::from_fn(|n| (common(n), common(n)));
}

fn on(what: u32) -> bool {
    set().on.contains(&what)
}
fn bound(pixel: bool) -> Option<&'static mut Program> {
    let s = state();
    s.all.get_mut(&(pixel, s.bound[pixel as usize]))
}
/// The program for vertices, if it is used.
pub fn vertex_code() -> Option<Rc<Code>> {
    if state().aside {
        return None;
    }
    // A program of GLSL takes the place of those of the extensions.
    if let Some(code) = shaders::vertex_code() {
        return Some(code);
    }
    if !on(VERTEX) {
        return None;
    }
    bound(false)?.code.clone()
}
pub fn vertex_on() -> bool {
    vertex_code().is_some()
}
/// Whether something else than OpenGL's own stage makes the pixels.
pub fn pixels_on() -> bool {
    on(FRAGMENT) || on(shade::SHADER) || on(combine::COMBINERS) || shaders::pixel_code().is_some()
}
/// Whether nothing can be drawn, as a program that is used is wrong.
pub fn broken() -> bool {
    if shaders::on() {
        return false;
    }
    [(VERTEX, false), (FRAGMENT, true)].into_iter().any(|(what, pixel)| on(what) && bound(pixel).is_none_or(|p| p.code.is_none()))
}
/// Whether the stage for pixels has fog of its own.
pub fn fogs() -> bool {
    shaders::pixel_code().is_some() || on(FRAGMENT) || (on(combine::COMBINERS) && !on(shade::SHADER))
}
/// Whether the planes of `glClipPlane` cut what is drawn.
pub fn cuts() -> bool {
    vertex_code().is_none_or(|c| c.invariant)
}
/// Do something as if there were no program for vertices.
pub fn fixed<T>(call: impl FnOnce() -> T) -> T {
    let was = std::mem::replace(&mut state().aside, true);
    let out = call();
    state().aside = was;
    out
}

pub fn values(what: u32) -> Option<Vec<f64>> {
    let g = gl();
    let stack = |mode: u32| -> usize {
        match mode {
            0x1701 => 1,
            0x1702 => 2 + g.settings.unit,
            0x88c0..=0x88df => 2 + UNITS + (mode as usize - 0x88c0).min(OTHERS - 1),
            _ => 0,
        }
    };
    let turned = |m: &Matrix, across: bool| (0..16).map(|i| m[if across { i / 4 + i % 4 * 4 } else { i }] as f64).collect();
    Some(match what {
        0x864b => vec![state().fault.0 as f64],
        0x8869 => vec![16.0],
        0x8871 | 0x8872 => vec![UNITS as f64],
        0x862f => vec![OTHERS as f64],
        0x862e => vec![64.0],
        0x8640 => vec![g.stacks[stack(g.mode)].len() as f64],
        0x8641 => turned(top(g.mode), false),
        0x88b7 => turned(top(g.mode), true),
        _ => return None,
    })
}
/// What `glGetString` says of the last program's text.
pub fn fault() -> &'static str {
    &state().fault.1
}

// ---- Programs -------------------------------------------------------------------------------

/// Whether a target is that of fragments, or nothing with the error noted.
fn target(target: u32) -> Option<bool> {
    match target {
        VERTEX => Some(false),
        FRAGMENT => Some(true),
        _ => {
            wrong(INVALID_ENUM);
            None
        }
    }
}
//= void glProgramStringARB(i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glProgramStringARB(which: u32, format: u32, length: u32, at: u32) {
    let Some(pixel) = target(which) else { return };
    if format != 0x8875 {
        return wrong(INVALID_ENUM);
    }
    let text = bytes(at, length).to_vec();
    let s = state();
    let made = match std::str::from_utf8(&text) {
        Ok(text) => assemble(text, pixel),
        Err(e) => Err((e.valid_up_to(), "a character that means nothing".into())),
    };
    let name = s.bound[pixel as usize];
    let p = s.all.entry((pixel, name)).or_default();
    (p.text, p.shader) = (text, 0);
    match made {
        Ok(code) => {
            s.fault = (-1, String::new());
            p.code = Some(Rc::new(code));
        }
        Err((at, why)) => {
            host::log(&format!("binlift: a program of OpenGL's is wrong at {at}: {why}"));
            s.fault = (at as i32, why);
            p.code = None;
            wrong(INVALID_OPERATION);
        }
    }
    gl().strings.remove(&0x8874);
}
//= void glBindProgramARB(i32, i32)
#[no_mangle]
pub extern "C" fn x_glBindProgramARB(which: u32, name: u32) {
    if later(move || x_glBindProgramARB(which, name)) {
        return;
    }
    let Some(pixel) = target(which) else { return };
    let s = state();
    if s.all.contains_key(&(!pixel, name)) && name != 0 {
        return wrong(INVALID_OPERATION);
    }
    s.names.insert(name);
    s.bound[pixel as usize] = name;
    s.all.entry((pixel, name)).or_default();
}
//= void glDeleteProgramsARB(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glDeleteProgramsARB(count: i32, names: u32) {
    if count < 0 {
        return wrong(INVALID_VALUE);
    }
    let s = state();
    for name in (0..count as u32).map(|i| read::<u32>(names + 4 * i)).filter(|n| *n != 0) {
        s.names.remove(&name);
        for pixel in [false, true] {
            if s.all.remove(&(pixel, name)).is_some() && s.bound[pixel as usize] == name {
                s.bound[pixel as usize] = 0;
            }
        }
    }
}
//= void glGenProgramsARB(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGenProgramsARB(count: i32, to: u32) {
    if count < 0 {
        return wrong(INVALID_VALUE);
    }
    let mut name = 1;
    for i in 0..count as u32 {
        while !state().names.insert(name) {
            name += 1;
        }
        write(to + 4 * i, name);
    }
}
//= i8 glIsProgramARB(i32)
#[no_mangle]
pub extern "C" fn x_glIsProgramARB(name: u32) -> i8 {
    (name != 0 && [false, true].iter().any(|p| state().all.contains_key(&(*p, name)))) as i8
}
//= void glGetProgramivARB(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetProgramivARB(which: u32, what: u32, to: u32) {
    let Some(pixel) = target(which) else { return };
    let p = bound(pixel);
    let counts = p.as_ref().and_then(|p| p.code.as_ref()).map_or([0; 8], |c| c.counts);
    let v = match what {
        0x8627 => p.map_or(0, |p| p.text.len() as u32),
        0x8876 => 0x8875,
        0x8677 => state().bound[pixel as usize],
        0x88a0 | 0x88a2 => counts[0],
        0x88a4 | 0x88a6 => counts[4],
        0x88a8 | 0x88aa => counts[5],
        0x88ac | 0x88ae => counts[6],
        0x88b0 | 0x88b2 if !pixel => counts[7],
        0x8805 | 0x8808 if pixel => counts[1],
        0x8806 | 0x8809 if pixel => counts[2],
        0x8807 | 0x880a if pixel => counts[3],
        0x88a1 | 0x88a3 => 65536,
        0x880b..=0x8810 if pixel => 65536,
        0x88a5 | 0x88a7 => super::assemble::TEMPORARIES,
        0x88a9 | 0x88ab => super::assemble::CONSTANTS[pixel as usize] as u32,
        0x88ad | 0x88af => 16,
        0x88b1 | 0x88b3 if !pixel => 2,
        0x88b4 | 0x88b5 => super::assemble::PARAMETERS,
        0x88b6 => 1,
        _ => return wrong(INVALID_ENUM),
    };
    write(to, v);
}
//= void glGetProgramStringARB(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetProgramStringARB(which: u32, what: u32, to: u32) {
    let Some(pixel) = target(which) else { return };
    if what != 0x8628 {
        return wrong(INVALID_ENUM);
    }
    if let Some(p) = bound(pixel) {
        bytes(to, p.text.len() as u32).copy_from_slice(&p.text);
    }
}

// ---- Constants --------------------------------------------------------------------------------

/// Set a constant of the program that is bound, or of all of its kind.
fn parameter(which: u32, own: bool, n: u32, v: [f32; 4]) {
    lists::record(move || {
        let Some(pixel) = target(which) else { return };
        if n >= super::assemble::PARAMETERS {
            return wrong(INVALID_VALUE);
        }
        if own {
            state().all.entry((pixel, state().bound[pixel as usize])).or_default().locals.insert(n, v);
        } else {
            state().environment[pixel as usize].insert(n, v);
        }
    });
}
fn parameter_of(which: u32, own: bool, n: u32) -> Option<[f32; 4]> {
    let pixel = target(which)?;
    if n >= super::assemble::PARAMETERS {
        wrong(INVALID_VALUE);
        return None;
    }
    let all = if own { bound(pixel).map(|p| &p.locals) } else { Some(&state().environment[pixel as usize]) };
    Some(all.and_then(|all| all.get(&n)).copied().unwrap_or_default())
}
macro_rules! parameters {
    ($($own:literal: $f:ident $fv:ident $d:ident $dv:ident $get_f:ident $get_d:ident;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $f(which: u32, n: u32, x: f32, y: f32, z: f32, w: f32) {
            parameter(which, $own, n, [x, y, z, w]);
        }
        #[no_mangle]
        pub extern "C" fn $fv(which: u32, n: u32, at: u32) {
            parameter(which, $own, n, floats(at));
        }
        #[no_mangle]
        pub extern "C" fn $d(which: u32, n: u32, x: f64, y: f64, z: f64, w: f64) {
            parameter(which, $own, n, [x, y, z, w].map(|v| v as f32));
        }
        #[no_mangle]
        pub extern "C" fn $dv(which: u32, n: u32, at: u32) {
            parameter(which, $own, n, forms::reals::<f64, 4>(at));
        }
        #[no_mangle]
        pub extern "C" fn $get_f(which: u32, n: u32, to: u32) {
            if let Some(v) = parameter_of(which, $own, n) {
                write(to, v);
            }
        }
        #[no_mangle]
        pub extern "C" fn $get_d(which: u32, n: u32, to: u32) {
            if let Some(v) = parameter_of(which, $own, n) {
                write(to, v.map(|v| v as f64));
            }
        }
    )*};
}
//= void glProgramEnvParameter4fARB(i32, i32, float, float, float, float)
//= void glProgramEnvParameter4fvARB(i32, i32, ptr)
//= void glProgramEnvParameter4dARB(i32, i32, double, double, double, double)
//= void glProgramEnvParameter4dvARB(i32, i32, ptr)
//= void glGetProgramEnvParameterfvARB(i32, i32, ptr)
//= void glGetProgramEnvParameterdvARB(i32, i32, ptr)
//= void glProgramLocalParameter4fARB(i32, i32, float, float, float, float)
//= void glProgramLocalParameter4fvARB(i32, i32, ptr)
//= void glProgramLocalParameter4dARB(i32, i32, double, double, double, double)
//= void glProgramLocalParameter4dvARB(i32, i32, ptr)
//= void glGetProgramLocalParameterfvARB(i32, i32, ptr)
//= void glGetProgramLocalParameterdvARB(i32, i32, ptr)
parameters! {
    false: x_glProgramEnvParameter4fARB x_glProgramEnvParameter4fvARB x_glProgramEnvParameter4dARB x_glProgramEnvParameter4dvARB
        x_glGetProgramEnvParameterfvARB x_glGetProgramEnvParameterdvARB;
    true: x_glProgramLocalParameter4fARB x_glProgramLocalParameter4fvARB x_glProgramLocalParameter4dARB x_glProgramLocalParameter4dvARB
        x_glGetProgramLocalParameterfvARB x_glGetProgramLocalParameterdvARB;
}

fn color(c: u32) -> [f32; 4] {
    [16, 8, 0, 24].map(|shift| (c >> shift & 255) as f32 / 255.0)
}
fn row_of(m: &Matrix, row: usize) -> [f32; 4] {
    std::array::from_fn(|c| m[row + 4 * c])
}

/// What a constant is now.
pub(super) fn constant(slot: &Slot, pixel: bool, own: Option<&BTreeMap<u32, [f32; 4]>>) -> [f32; 4] {
    let s = set();
    let four = |v: &[f32]| -> [f32; 4] { std::array::from_fn(|i| v.get(i).copied().unwrap_or((i == 3) as u8 as f32)) };
    // Diffuse, ambient, specular and emission lie in this order.
    let material = |side: usize, n: usize| four(&s.materials[side][4 * n..4 * n + 4]);
    match *slot {
        Slot::Environment(n) => state().environment[pixel as usize].get(&n).copied().unwrap_or_default(),
        Slot::Local(n) => own.and_then(|all| all.get(&n)).copied().unwrap_or_default(),
        Slot::Given(v) => v,
        Slot::Material(side, 4) => [s.materials[side][16], 0.0, 0.0, 1.0],
        Slot::Material(side, n) => material(side, n),
        Slot::Light(n, what) => {
            let l = &s.lights[n];
            match what {
                0 => l.ambient,
                1 => l.diffuse,
                2 => l.specular,
                3 => l.position,
                4 => [l.fade[0], l.fade[1], l.fade[2], l.exponent],
                5 => [l.aim[0], l.aim[1], l.aim[2], l.cutoff.to_radians().cos()],
                _ => {
                    let unit = |v: [f32; 3]| {
                        let length = v.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-20);
                        v.map(|v| v / length)
                    };
                    let to = unit([l.position[0], l.position[1], l.position[2]]);
                    let half = unit([to[0], to[1], to[2] + 1.0]);
                    four(&half)
                }
            }
        }
        Slot::Ambient => color(s.ambient),
        Slot::Scene(side) => {
            let (diffuse, ambient, emission, all) = (material(side, 0), material(side, 1), material(side, 3), color(s.ambient));
            std::array::from_fn(|i| if i < 3 { emission[i] + ambient[i] * all[i] } else { diffuse[3] })
        }
        Slot::Product(n, side, what) => {
            let l = &s.lights[n];
            let (light, own) = match what {
                0 => (l.ambient, material(side, 1)),
                1 => (l.diffuse, material(side, 0)),
                _ => (l.specular, material(side, 2)),
            };
            std::array::from_fn(|i| if i < 3 { light[i] * own[i] } else { own[3] })
        }
        Slot::Generated(unit, object, n) => {
            let g = &s.units[unit].generators[n];
            if object { g.object } else { g.eye }
        }
        Slot::Combined(unit) => color(s.units[unit].environment.color),
        Slot::FogColor => color(s.fog.4),
        Slot::Fog => [s.fog.1, s.fog.2, s.fog.3, 1.0 / (s.fog.3 - s.fog.2)],
        Slot::Plane(n) => s.planes[n],
        Slot::PointSize => [s.point, 1.0, 64.0, 1.0],
        Slot::PointFade => [1.0, 0.0, 0.0, 1.0],
        Slot::Range => [s.range.0, s.range.1, s.range.1 - s.range.0, 1.0],
        Slot::Row(which, inverted, across, row) => {
            use super::assemble::Matrix as M;
            let g = gl();
            let last = |n: usize| g.stacks[n].last().copied().unwrap_or(IDENTITY);
            let mut m = match which {
                M::Model => last(0),
                M::Projection => last(1),
                M::Both => product(&last(1), &last(0)),
                M::Texture(n) => last(2 + n),
                M::Other(n) => last(2 + UNITS + n),
            };
            if inverted {
                m = inverse(&m);
            }
            if across { std::array::from_fn(|i| m[4 * row + i]) } else { row_of(&m, row) }
        }
    }
}
fn constants(code: &Code, pixel: bool) -> Vec<[f32; 4]> {
    if on(0xb57) {
        settle();
    }
    let own = bound(pixel).map(|p| &p.locals);
    code.slots.iter().map(|s| constant(s, pixel, own)).collect()
}

// ---- Attributes ------------------------------------------------------------------------------------

/// What OpenGL's own attribute of a number is now.
fn common(n: usize) -> [f32; 4] {
    let now = &gl().now;
    match n {
        1 => [1.0, 0.0, 0.0, 0.0],
        2 => [now.normal[0], now.normal[1], now.normal[2], 1.0],
        3 => color(now.color),
        5 => [now.fog, 0.0, 0.0, 1.0],
        4 => {
            let [r, g, b, _] = color(now.second);
            [r, g, b, 1.0]
        }
        8..=15 => now.uv[n - 8],
        _ => [0.0, 0.0, 0.0, 1.0],
    }
}
/// What an attribute is now, for a shader that takes whole numbers there or not:
/// one that was never set so is 0, 0, 0 and 1.
fn for_slot(whole: u32, n: usize) -> [f32; 4] {
    if whole >> n & 1 != 0 && state().wholes >> n & 1 == 0 {
        return [0, 0, 0, 1].map(f32::from_bits);
    }
    current(n)
}
fn current(n: usize) -> [f32; 4] {
    let (value, then) = state().set[n];
    let now = common(n);
    if now == then { value } else { now }
}
/// Set the attribute of a number; the first makes a vertex.
/// `glVertexAttribI*`: the numbers are kept as their bits.
pub fn whole(n: u32, v: [u32; 4]) {
    attribute(n, v.map(f32::from_bits));
    if n < 16 {
        lists::record(move || state().wholes |= 1 << n);
    }
}
fn attribute(n: u32, v: [f32; 4]) {
    if n >= 16 {
        return wrong(INVALID_VALUE);
    }
    lists::record(move || {
        state().wholes &= !(1 << n);
        if n == 0 {
            corner(v);
        } else {
            state().set[n as usize] = (v, common(n as usize));
        }
    });
}
/// The array that the attribute of a number comes from.
fn source(n: usize) -> Option<Array> {
    let own = &buffers::arrays()[n];
    if own.on {
        return Some(there(own));
    }
    let g = gl();
    let a = match n {
        0 => &g.position,
        2 => &g.normal,
        3 => &g.color,
        5 => &g.fog,
        8..=15 => &g.uv[n - 8],
        _ => return None,
    };
    a.on.then(|| Array { part: n < 8 && n != 0, ..there(a) })
}
/// The array of the places of vertices.
pub fn positions() -> &'static Array {
    let own = &buffers::arrays()[0];
    if own.on { own } else { &gl().position }
}

/// Forget the vertices of before.
pub fn begin() {
    let s = state();
    s.rows.clear();
    s.wide = vertex_code().map_or(0, |c| c.attributes.len());
}
/// Keep the attributes of a vertex that is made now, and say which it is.
pub fn row(at: [f32; 4]) -> u32 {
    let Some(code) = vertex_code() else { return 0 };
    let s = state();
    s.wide = code.attributes.len();
    let n = s.rows.len() / s.wide.max(1);
    for &a in &code.attributes {
        s.rows.push(match a {
            0 => at,
            // `gl_VertexID`, which is no attribute of OpenGL's.
            16 => [n as f32, 0.0, 0.0, 0.0],
            // Where transform feedback puts it.
            17 => [0.0; 4],
            _ => for_slot(code.whole, a),
        });
    }
    n as u32
}
/// Keep those of vertices from the arrays, and say which the first is.
pub fn rows(first: u32, count: u32) -> u32 {
    begin();
    let Some(code) = vertex_code() else { return 0 };
    let s = state();
    s.rows.resize(s.wide * count as usize, [0.0; 4]);
    for (k, &a) in code.attributes.iter().enumerate() {
        let values = s.rows.iter_mut().skip(k).step_by(s.wide);
        if a == 17 {
            values.for_each(|v| *v = [0.0; 4]);
            continue;
        }
        if a == 16 {
            values.zip(first..).for_each(|(v, i)| *v = [i as f32, 0.0, 0.0, 0.0]);
            continue;
        }
        match source(a) {
            Some(from) => values.zip(first..).for_each(|(v, i)| *v = numbers(&from, i, from.part)),
            None => {
                let now = for_slot(code.whole, a);
                values.for_each(|v| *v = now);
            }
        }
    }
    0
}
/// `glArrayElement` for a program: its attributes are the current ones from now on.
pub fn element(i: u32) {
    for n in (1..16).chain([0]) {
        if let Some(a) = source(n) {
            attribute(n as u32, numbers(&a, i, a.part));
        }
    }
}
/// The arrays of attributes for a list, but for that of places.
pub fn list_element(i: u32) {
    for n in 1..16 {
        let a = buffers::arrays()[n];
        if a.on {
            attribute(n as u32, numbers(&there(&a), i, a.part));
        }
    }
}

macro_rules! attributes {
    ($($one:ident $many:ident ($($v:ident)*: $t:ty);)*) => {$(
        #[no_mangle]
        pub extern "C" fn $one(n: u32, $($v: $t),*) {
            let v: &[f32] = &[$($v as f32),*];
            attribute(n, std::array::from_fn(|i| v.get(i).copied().unwrap_or((i == 3) as u8 as f32)));
        }
        #[no_mangle]
        pub extern "C" fn $many(n: u32, at: u32) {
            let [$($v),*] = read(at);
            $one(n, $($v),*);
        }
    )*};
}
/// Those that only come from memory, as they are or as parts of 1.
macro_rules! vectors {
    ($($name:ident: $t:ty, $how:ident;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $name(n: u32, at: u32) {
            attribute(n, forms::$how::<$t, 4>(at));
        }
    )*};
}
//= void glVertexAttrib1fARB(i32, float)
//= void glVertexAttrib1f(i32, float) = x_glVertexAttrib1fARB
//= void glVertexAttrib1fvARB(i32, ptr)
//= void glVertexAttrib1fv(i32, ptr) = x_glVertexAttrib1fvARB
//= void glVertexAttrib1dARB(i32, double)
//= void glVertexAttrib1d(i32, double) = x_glVertexAttrib1dARB
//= void glVertexAttrib1dvARB(i32, ptr)
//= void glVertexAttrib1dv(i32, ptr) = x_glVertexAttrib1dvARB
//= void glVertexAttrib1sARB(i32, s16)
//= void glVertexAttrib1s(i32, s16) = x_glVertexAttrib1sARB
//= void glVertexAttrib1svARB(i32, ptr)
//= void glVertexAttrib1sv(i32, ptr) = x_glVertexAttrib1svARB
//= void glVertexAttrib2fARB(i32, float, float)
//= void glVertexAttrib2f(i32, float, float) = x_glVertexAttrib2fARB
//= void glVertexAttrib2fvARB(i32, ptr)
//= void glVertexAttrib2fv(i32, ptr) = x_glVertexAttrib2fvARB
//= void glVertexAttrib2dARB(i32, double, double)
//= void glVertexAttrib2d(i32, double, double) = x_glVertexAttrib2dARB
//= void glVertexAttrib2dvARB(i32, ptr)
//= void glVertexAttrib2dv(i32, ptr) = x_glVertexAttrib2dvARB
//= void glVertexAttrib2sARB(i32, s16, s16)
//= void glVertexAttrib2s(i32, s16, s16) = x_glVertexAttrib2sARB
//= void glVertexAttrib2svARB(i32, ptr)
//= void glVertexAttrib2sv(i32, ptr) = x_glVertexAttrib2svARB
//= void glVertexAttrib3fARB(i32, float, float, float)
//= void glVertexAttrib3f(i32, float, float, float) = x_glVertexAttrib3fARB
//= void glVertexAttrib3fvARB(i32, ptr)
//= void glVertexAttrib3fv(i32, ptr) = x_glVertexAttrib3fvARB
//= void glVertexAttrib3dARB(i32, double, double, double)
//= void glVertexAttrib3d(i32, double, double, double) = x_glVertexAttrib3dARB
//= void glVertexAttrib3dvARB(i32, ptr)
//= void glVertexAttrib3dv(i32, ptr) = x_glVertexAttrib3dvARB
//= void glVertexAttrib3sARB(i32, s16, s16, s16)
//= void glVertexAttrib3s(i32, s16, s16, s16) = x_glVertexAttrib3sARB
//= void glVertexAttrib3svARB(i32, ptr)
//= void glVertexAttrib3sv(i32, ptr) = x_glVertexAttrib3svARB
//= void glVertexAttrib4fARB(i32, float, float, float, float)
//= void glVertexAttrib4f(i32, float, float, float, float) = x_glVertexAttrib4fARB
//= void glVertexAttrib4fvARB(i32, ptr)
//= void glVertexAttrib4fv(i32, ptr) = x_glVertexAttrib4fvARB
//= void glVertexAttrib4dARB(i32, double, double, double, double)
//= void glVertexAttrib4d(i32, double, double, double, double) = x_glVertexAttrib4dARB
//= void glVertexAttrib4dvARB(i32, ptr)
//= void glVertexAttrib4dv(i32, ptr) = x_glVertexAttrib4dvARB
//= void glVertexAttrib4sARB(i32, s16, s16, s16, s16)
//= void glVertexAttrib4s(i32, s16, s16, s16, s16) = x_glVertexAttrib4sARB
//= void glVertexAttrib4svARB(i32, ptr)
//= void glVertexAttrib4sv(i32, ptr) = x_glVertexAttrib4svARB
//= void glVertexAttrib4bvARB(i32, ptr)
//= void glVertexAttrib4bv(i32, ptr) = x_glVertexAttrib4bvARB
//= void glVertexAttrib4ivARB(i32, ptr)
//= void glVertexAttrib4iv(i32, ptr) = x_glVertexAttrib4ivARB
//= void glVertexAttrib4ubvARB(i32, ptr)
//= void glVertexAttrib4ubv(i32, ptr) = x_glVertexAttrib4ubvARB
//= void glVertexAttrib4uivARB(i32, ptr)
//= void glVertexAttrib4uiv(i32, ptr) = x_glVertexAttrib4uivARB
//= void glVertexAttrib4usvARB(i32, ptr)
//= void glVertexAttrib4usv(i32, ptr) = x_glVertexAttrib4usvARB
//= void glVertexAttrib4NbvARB(i32, ptr)
//= void glVertexAttrib4Nbv(i32, ptr) = x_glVertexAttrib4NbvARB
//= void glVertexAttrib4NivARB(i32, ptr)
//= void glVertexAttrib4Niv(i32, ptr) = x_glVertexAttrib4NivARB
//= void glVertexAttrib4NsvARB(i32, ptr)
//= void glVertexAttrib4Nsv(i32, ptr) = x_glVertexAttrib4NsvARB
//= void glVertexAttrib4NubvARB(i32, ptr)
//= void glVertexAttrib4Nubv(i32, ptr) = x_glVertexAttrib4NubvARB
//= void glVertexAttrib4NuivARB(i32, ptr)
//= void glVertexAttrib4Nuiv(i32, ptr) = x_glVertexAttrib4NuivARB
//= void glVertexAttrib4NusvARB(i32, ptr)
//= void glVertexAttrib4Nusv(i32, ptr) = x_glVertexAttrib4NusvARB
attributes! {
    x_glVertexAttrib1fARB x_glVertexAttrib1fvARB (x: f32);
    x_glVertexAttrib1dARB x_glVertexAttrib1dvARB (x: f64);
    x_glVertexAttrib1sARB x_glVertexAttrib1svARB (x: i16);
    x_glVertexAttrib2fARB x_glVertexAttrib2fvARB (x y: f32);
    x_glVertexAttrib2dARB x_glVertexAttrib2dvARB (x y: f64);
    x_glVertexAttrib2sARB x_glVertexAttrib2svARB (x y: i16);
    x_glVertexAttrib3fARB x_glVertexAttrib3fvARB (x y z: f32);
    x_glVertexAttrib3dARB x_glVertexAttrib3dvARB (x y z: f64);
    x_glVertexAttrib3sARB x_glVertexAttrib3svARB (x y z: i16);
    x_glVertexAttrib4fARB x_glVertexAttrib4fvARB (x y z w: f32);
    x_glVertexAttrib4dARB x_glVertexAttrib4dvARB (x y z w: f64);
    x_glVertexAttrib4sARB x_glVertexAttrib4svARB (x y z w: i16);
}
vectors! {
    x_glVertexAttrib4bvARB: i8, reals;
    x_glVertexAttrib4ivARB: i32, reals;
    x_glVertexAttrib4ubvARB: u8, reals;
    x_glVertexAttrib4uivARB: u32, reals;
    x_glVertexAttrib4usvARB: u16, reals;
    x_glVertexAttrib4NbvARB: i8, parts;
    x_glVertexAttrib4NivARB: i32, parts;
    x_glVertexAttrib4NsvARB: i16, parts;
    x_glVertexAttrib4NubvARB: u8, parts;
    x_glVertexAttrib4NuivARB: u32, parts;
    x_glVertexAttrib4NusvARB: u16, parts;
}
//= void glVertexAttrib4NubARB(i32, i8, i8, i8, i8)
//= void glVertexAttrib4Nub(i32, i8, i8, i8, i8) = x_glVertexAttrib4NubARB
#[no_mangle]
pub extern "C" fn x_glVertexAttrib4NubARB(n: u32, x: u8, y: u8, z: u8, w: u8) {
    attribute(n, [x, y, z, w].map(|v| v as f32 / 255.0));
}

//= void glVertexAttribPointerARB(i32, i32, i32, i8, i32, ptr)
//= void glVertexAttribPointer(i32, i32, i32, i8, i32, ptr) = x_glVertexAttribPointerARB
#[no_mangle]
pub extern "C" fn x_glVertexAttribPointerARB(n: u32, size: u32, kind: u32, part: u8, stride: i32, at: u32) {
    if n >= 16 || !(1..=4).contains(&size) || stride < 0 {
        return wrong(INVALID_VALUE);
    }
    if !matches!(kind, 0x1400..=0x1406 | 0x140a | 0x140b) {
        return wrong(INVALID_ENUM);
    }
    let a = &mut buffers::arrays()[n as usize];
    array(a, size, kind, stride as u32, at);
    a.part = part != 0;
}
fn enable(n: u32, on: bool) {
    match buffers::arrays().get_mut(n as usize) {
        Some(a) => a.on = on,
        None => wrong(INVALID_VALUE),
    }
}
//= void glEnableVertexAttribArrayARB(i32)
//= void glEnableVertexAttribArray(i32) = x_glEnableVertexAttribArrayARB
#[no_mangle]
pub extern "C" fn x_glEnableVertexAttribArrayARB(n: u32) {
    enable(n, true);
}
//= void glDisableVertexAttribArrayARB(i32)
//= void glDisableVertexAttribArray(i32) = x_glDisableVertexAttribArrayARB
#[no_mangle]
pub extern "C" fn x_glDisableVertexAttribArrayARB(n: u32) {
    enable(n, false);
}
fn asked(n: u32, what: u32) -> Option<Vec<f64>> {
    let Some(a) = buffers::arrays().get(n as usize) else {
        wrong(INVALID_VALUE);
        return None;
    };
    Some(match what {
        0x8622 => vec![a.on as u8 as f64],
        0x8623 => vec![if a.size == 0 { 4 } else { a.size } as f64],
        // The one that was asked for, which is 0 if they lie close together.
        0x8624 => vec![if a.stride == a.size * width(a.kind) { 0 } else { a.stride } as f64],
        0x8625 => vec![if a.kind == 0 { 0x1406 } else { a.kind } as f64],
        0x886a => vec![a.part as u8 as f64],
        0x889f => vec![a.buffer as f64],
        0x8626 if n == 0 => {
            wrong(INVALID_OPERATION);
            return None;
        }
        // Those that were set as whole numbers are read as the numbers.
        0x8626 if state().wholes >> n & 1 != 0 => current(n as usize).map(|v| v.to_bits() as i32 as f64).to_vec(),
        0x8626 => current(n as usize).map(f64::from).to_vec(),
        _ => {
            wrong(INVALID_ENUM);
            return None;
        }
    })
}
//= void glGetVertexAttribdvARB(i32, i32, ptr)
//= void glGetVertexAttribdv(i32, i32, ptr) = x_glGetVertexAttribdvARB
#[no_mangle]
pub extern "C" fn x_glGetVertexAttribdvARB(n: u32, what: u32, to: u32) {
    asked(n, what).into_iter().flatten().enumerate().for_each(|(i, v)| write(to + 8 * i as u32, v));
}
//= void glGetVertexAttribfvARB(i32, i32, ptr)
//= void glGetVertexAttribfv(i32, i32, ptr) = x_glGetVertexAttribfvARB
#[no_mangle]
pub extern "C" fn x_glGetVertexAttribfvARB(n: u32, what: u32, to: u32) {
    asked(n, what).into_iter().flatten().enumerate().for_each(|(i, v)| write(to + 4 * i as u32, v as f32));
}
//= void glGetVertexAttribivARB(i32, i32, ptr)
//= void glGetVertexAttribiv(i32, i32, ptr) = x_glGetVertexAttribivARB
#[no_mangle]
pub extern "C" fn x_glGetVertexAttribivARB(n: u32, what: u32, to: u32) {
    asked(n, what).into_iter().flatten().enumerate().for_each(|(i, v)| write(to + 4 * i as u32, v.round() as i32));
}
//= void glGetVertexAttribPointervARB(i32, i32, ptr)
//= void glGetVertexAttribPointerv(i32, i32, ptr) = x_glGetVertexAttribPointervARB
#[no_mangle]
pub extern "C" fn x_glGetVertexAttribPointervARB(n: u32, what: u32, to: u32) {
    match buffers::arrays().get(n as usize) {
        Some(a) if what == 0x8645 => write(to, a.at),
        Some(_) => wrong(INVALID_ENUM),
        None => wrong(INVALID_VALUE),
    }
}

// ---- Drawing -----------------------------------------------------------------------------------------

/// A stage for pixels that is not OpenGL's own, with its constants.
pub struct Pixels {
    pub code: Rc<Code>,
    pub constants: Vec<[f32; 4]>,
    pub shader: u32,
}

/// The page's number for a stage, which is sent if it is new.
pub fn shader(code: &Code, pixel: bool) -> u32 {
    // The same text always comes with the same needs, but for what it adds.
    let key = format!("{pixel} {}\n{}", code.sum, code.text);
    if let Some(id) = state().shaders.get(&key) {
        return *id;
    }
    gl().next += 1;
    let id = gl().next;
    let flags = code.depth as u32 | (code.sum as u32) << 1 | (code.invariant as u32) << 2 | (code.colors as u32) << 3;
    let mut w = vec![id, u32::from_le_bytes(*b"WGSL"), pixel as u32, flags, code.needs.len() as u32];
    w.extend(code.needs.iter().map(|(usage, index)| usage << 8 | index));
    w.push(code.samples.len() as u32);
    w.extend(code.samples.iter().map(|&(unit, kind, bias)| unit as u32 | shape(kind) << 8 | (bias as u32) << 16));
    w.push(code.text.len() as u32);
    w.extend(code.text.as_bytes().chunks(4).map(|c| u32::from_le_bytes(std::array::from_fn(|i| c.get(i).copied().unwrap_or(0)))));
    command(op::SHADER, &w);
    state().shaders.insert(key, id);
    id
}
/// The stage for pixels, if OpenGL's own is not used.
pub fn pixels() -> Option<Pixels> {
    if let Some(code) = shaders::pixel_code() {
        let (shader, constants) = (shader(&code, true), shaders::constants(1));
        return Some(Pixels { code, constants, shader });
    }
    if on(FRAGMENT) {
        let p = bound(true)?;
        let code = p.code.clone()?;
        if p.shader == 0 {
            p.shader = shader(&code, true);
        }
        let constants = constants(&code, true);
        return Some(Pixels { code, constants, shader: p.shader });
    }
    if on(shade::SHADER) {
        return shade::pixels();
    }
    on(combine::COMBINERS).then(combine::pixels)
}

fn tell_constants(kind: u32, values: impl Iterator<Item = f32>) {
    let mut w = vec![kind, 0];
    w.extend(values.map(f32::to_bits));
    if w.len() > 2 {
        tell(op::CONSTANTS, 2, &w);
    }
}
/// Say what a stage for pixels reads.
pub fn say_pixels(p: &Pixels) {
    let mut colored = [1.0f32; 8];
    // The planes of `glClipPlane` that are on, for `gl_ClipDistance`.
    let planes = (0..8).filter(|i| on(0x3000 + i)).map(|i| 1 << i).sum::<u32>() as f32;
    for &(unit, kind, _) in &p.code.samples {
        match texture_of(unit, kind) {
            Some(t) => {
                colored[unit] = t.color as u8 as f32;
                sampled(unit as u32, unit, t);
            }
            None => tell(op::TEXTURE_AT, 1, &[unit as u32, 0]),
        }
    }
    let high = gl().size.1 as f32;
    tell_constants(1, p.constants.iter().flatten().copied());
    // GLSL asks which side of a polygon it is on.
    let turned = !set().clockwise as u32 as f32;
    // Which way the rows are, for derivatives.
    let rows = if super::framebuffers::flipped() { 1.0 } else { -1.0 };
    tell_constants(3, [high, turned, rows, planes].into_iter().chain(colored));
    if on(0xb60) {
        // Also where the fog of the page is off.
        super::state(34, set().fog.4);
    }
    tell(op::USE, 1, &[3, p.shader]);
}
/// Say whether a program for vertices has colors for both sides, and sizes.
pub fn say_sides(own: Option<&Code>, primitive: u32) {
    let two = own.is_some() && primitive == 4 && on(0x8643);
    super::state(TWO_SIDES, if !two { 0 } else if set().clockwise { 2 } else { 1 });
    super::state(SIZES, (own.is_some() && on(0x8642)) as u32);
}

/// Vertices again in an order, each knowing its place in that.
pub fn renumbered(vertices: &[Vertex], order: &[u32]) -> Vec<Vertex> {
    let attributes = vertex_code().map_or_else(Vec::new, |c| c.attributes.clone());
    let s = state();
    let wide = attributes.len().max(1);
    let out = order.iter().enumerate().map(|(k, &i)| {
        let mut v = vertices[i as usize];
        let from = v.row as usize * wide;
        let mut row = s.rows[from..from + wide].to_vec();
        if let Some(at) = attributes.iter().position(|&a| a == 17) {
            row[at] = [k as f32, 0.0, 0.0, 0.0];
        }
        v.row = (s.rows.len() / wide) as u32;
        s.rows.extend(row);
        v
    });
    out.collect()
}

/// Draw with a program for vertices, whose attributes are kept in rows.
pub fn draw(code: &Code, primitive: u32, vertices: &[Vertex], indices: &[u32]) {
    let own = shaders::vertex_code().is_some();
    let constant_values = if own { shaders::constants(0) } else { constants(code, false) };
    let shader = match bound(false) {
        _ if own => shader(code, false),
        Some(p) => {
            if p.shader == 0 {
                p.shader = shader(code, false);
            }
            p.shader
        }
        None => return,
    };
    let s = state();
    let mask: u32 = code.attributes.iter().map(|a| 1 << a).sum();
    let declaration = *s.declarations.entry((mask, code.whole)).or_insert_with(|| {
        gl().next += 1;
        let mut w = vec![gl().next];
        for (k, a) in code.attributes.iter().enumerate() {
            // Four numbers of the first stream, for a use that is no other's.
            // Type 17 is the page's, of four whole numbers.
            let kind = if code.whole >> a & 1 != 0 { 17 } else { 3 };
            w.extend([(16 * k as u32) << 16, kind | 13 << 16 | (*a as u32) << 24]);
        }
        command(op::DECLARATION, &w);
        gl().next
    });
    tell(op::USE, 1, &[0, 0]);
    tell(op::USE, 1, &[1, declaration]);
    tell(op::USE, 1, &[2, shader]);
    tell_constants(0, constant_values.into_iter().flatten());
    if own {
        for &(unit, kind, _) in &code.samples {
            match texture_of(unit, kind) {
                Some(t) => sampled(16 + unit as u32, unit, t),
                None => tell(op::TEXTURE_AT, 1, &[16 + unit as u32, 0]),
            }
        }
    }
    // Lines between two rows or columns of pixels are of the lower one.
    let [_, _, width, height] = set().viewport.map(|v| if primitive == 2 { 0.008 / v.max(1) as f32 } else { 0.0 });
    tell_constants(2, [width, height, 0.0, 0.0].into_iter());

    let wide = code.attributes.len();
    let points: Vec<u32> = if primitive == 1 { indices.to_vec() } else { (0..vertices.len() as u32).collect() };
    let list = if primitive == 1 { &[][..] } else { indices };
    let mut w = head(primitive, indices.len(), list.len(), points.len(), 4 * wide);
    for i in points {
        let from = vertices[i as usize].row as usize * wide;
        w.extend(s.rows[from..from + wide].iter().flatten().map(|v| v.to_bits()));
    }
    w.extend(list);
    command(op::DRAW, &w);
    crate::d3d9::flush_much();
}
