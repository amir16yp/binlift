//! What versions after 1.3 added to the calls: blending by parts, many draws at
//! once, the raster position in the window, a second color, a coordinate for
//! fog, points that shrink and counting what is drawn.

use super::forms::Number;
use super::*;
use crate::host;
use std::collections::BTreeMap;

//= void glBlendFuncSeparate|glBlendFuncSeparateEXT(i32, i32, i32, i32) = x_glBlendFuncSeparate
#[no_mangle]
pub extern "C" fn x_glBlendFuncSeparate(source: u32, target: u32, source_alpha: u32, target_alpha: u32) {
    if later(move || x_glBlendFuncSeparate(source, target, source_alpha, target_alpha)) {
        return;
    }
    let s = set();
    (s.blend, s.blend_alpha) = ((source, target), (source_alpha, target_alpha));
}

//= void glBlendEquation|glBlendEquationEXT(i32) = x_glBlendEquation
#[no_mangle]
pub extern "C" fn x_glBlendEquation(how: u32) {
    if later(move || x_glBlendEquation(how)) {
        return;
    }
    if !matches!(how, 0x8006..=0x8008 | 0x800a | 0x800b) {
        return wrong(INVALID_ENUM);
    }
    set().equation = (how, how);
}

//= void glBlendEquationSeparate|glBlendEquationSeparateEXT(i32, i32) = x_glBlendEquationSeparate
#[no_mangle]
pub extern "C" fn x_glBlendEquationSeparate(color: u32, alpha: u32) {
    if later(move || x_glBlendEquationSeparate(color, alpha)) {
        return;
    }
    if !matches!(color, 0x8006..=0x8008 | 0x800a | 0x800b) {
        return wrong(INVALID_ENUM);
    }
    if !matches!(alpha, 0x8006..=0x8008 | 0x800a | 0x800b) {
        return wrong(INVALID_ENUM);
    }
    set().equation = (color, alpha);
}

//= void glBlendColor|glBlendColorEXT(float, float, float, float) = x_glBlendColor
#[no_mangle]
pub extern "C" fn x_glBlendColor(r: f32, g: f32, b: f32, a: f32) {
    if later(move || x_glBlendColor(r, g, b, a)) {
        return;
    }
    set().blend_color = [r, g, b, a].map(|v| v.clamp(0.0, 1.0));
}

//= void glMultiDrawArrays|glMultiDrawArraysEXT(i32, ptr, ptr, i32) = x_glMultiDrawArrays
#[no_mangle]
pub extern "C" fn x_glMultiDrawArrays(mode: u32, first: u32, count: u32, draws: i32) {
    for i in 0..draws.max(0) as u32 {
        let (first, count) = (read::<u32>(first + 4 * i), read::<u32>(count + 4 * i));
        x_glDrawArrays(mode, first, count);
    }
}

//= void glMultiDrawElements|glMultiDrawElementsEXT(i32, ptr, i32, ptr, i32) = x_glMultiDrawElements
#[no_mangle]
pub extern "C" fn x_glMultiDrawElements(mode: u32, count: u32, kind: u32, at: u32, draws: i32) {
    for i in 0..draws.max(0) as u32 {
        x_glDrawElements(mode, read::<u32>(count + 4 * i), kind, read::<u32>(at + 4 * i));
    }
}

//= void glSecondaryColorPointer|glSecondaryColorPointerEXT(i32, i32, i32, ptr) = x_glSecondaryColorPointer
#[no_mangle]
pub extern "C" fn x_glSecondaryColorPointer(size: u32, kind: u32, stride: u32, at: u32) {
    array(&mut gl().second, size, kind, stride, at);
}

fn second(v: [f32; 3]) {
    let [r, g, b] = v;
    lists::record(move || gl().now.second = packed([r, g, b, 0.0]));
}
fn window<const N: usize>(v: [f32; N]) {
    raster::put_window(v[0], v[1], v.get(2).copied().unwrap_or(0.0));
}

/// A function of three or two numbers and the one that reads them instead.
macro_rules! forms {
    ($($one:ident $many:ident ($($v:ident)*: $t:ty) $how:ident => $f:expr;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $one($($v: $t),*) {
            $f([$($v.$how()),*]);
        }
        #[no_mangle]
        pub extern "C" fn $many(at: u32) {
            let [$($v),*] = read(at);
            $one($($v),*);
        }
    )*};
}
//= void glSecondaryColor3b|glSecondaryColor3bEXT(s8, s8, s8) = x_glSecondaryColor3b
//= void glSecondaryColor3bv|glSecondaryColor3bvEXT(ptr) = x_glSecondaryColor3bv
//= void glSecondaryColor3s|glSecondaryColor3sEXT(s16, s16, s16) = x_glSecondaryColor3s
//= void glSecondaryColor3sv|glSecondaryColor3svEXT(ptr) = x_glSecondaryColor3sv
//= void glSecondaryColor3i|glSecondaryColor3iEXT(i32, i32, i32) = x_glSecondaryColor3i
//= void glSecondaryColor3iv|glSecondaryColor3ivEXT(ptr) = x_glSecondaryColor3iv
//= void glSecondaryColor3f|glSecondaryColor3fEXT(float, float, float) = x_glSecondaryColor3f
//= void glSecondaryColor3fv|glSecondaryColor3fvEXT(ptr) = x_glSecondaryColor3fv
//= void glSecondaryColor3d|glSecondaryColor3dEXT(double, double, double) = x_glSecondaryColor3d
//= void glSecondaryColor3dv|glSecondaryColor3dvEXT(ptr) = x_glSecondaryColor3dv
//= void glSecondaryColor3ub|glSecondaryColor3ubEXT(i8, i8, i8) = x_glSecondaryColor3ub
//= void glSecondaryColor3ubv|glSecondaryColor3ubvEXT(ptr) = x_glSecondaryColor3ubv
//= void glSecondaryColor3us|glSecondaryColor3usEXT(i16, i16, i16) = x_glSecondaryColor3us
//= void glSecondaryColor3usv|glSecondaryColor3usvEXT(ptr) = x_glSecondaryColor3usv
//= void glSecondaryColor3ui|glSecondaryColor3uiEXT(i32, i32, i32) = x_glSecondaryColor3ui
//= void glSecondaryColor3uiv|glSecondaryColor3uivEXT(ptr) = x_glSecondaryColor3uiv
//= void glWindowPos2d|glWindowPos2dARB(double, double) = x_glWindowPos2d
//= void glWindowPos2dv|glWindowPos2dvARB(ptr) = x_glWindowPos2dv
//= void glWindowPos2f|glWindowPos2fARB(float, float) = x_glWindowPos2f
//= void glWindowPos2fv|glWindowPos2fvARB(ptr) = x_glWindowPos2fv
//= void glWindowPos2i|glWindowPos2iARB(i32, i32) = x_glWindowPos2i
//= void glWindowPos2iv|glWindowPos2ivARB(ptr) = x_glWindowPos2iv
//= void glWindowPos2s|glWindowPos2sARB(s16, s16) = x_glWindowPos2s
//= void glWindowPos2sv|glWindowPos2svARB(ptr) = x_glWindowPos2sv
//= void glWindowPos3d|glWindowPos3dARB(double, double, double) = x_glWindowPos3d
//= void glWindowPos3dv|glWindowPos3dvARB(ptr) = x_glWindowPos3dv
//= void glWindowPos3f|glWindowPos3fARB(float, float, float) = x_glWindowPos3f
//= void glWindowPos3fv|glWindowPos3fvARB(ptr) = x_glWindowPos3fv
//= void glWindowPos3i|glWindowPos3iARB(i32, i32, i32) = x_glWindowPos3i
//= void glWindowPos3iv|glWindowPos3ivARB(ptr) = x_glWindowPos3iv
//= void glWindowPos3s|glWindowPos3sARB(s16, s16, s16) = x_glWindowPos3s
//= void glWindowPos3sv|glWindowPos3svARB(ptr) = x_glWindowPos3sv
forms! {
    x_glSecondaryColor3b x_glSecondaryColor3bv (r g b: i8) part => second;
    x_glSecondaryColor3s x_glSecondaryColor3sv (r g b: i16) part => second;
    x_glSecondaryColor3i x_glSecondaryColor3iv (r g b: i32) part => second;
    x_glSecondaryColor3f x_glSecondaryColor3fv (r g b: f32) part => second;
    x_glSecondaryColor3d x_glSecondaryColor3dv (r g b: f64) part => second;
    x_glSecondaryColor3ub x_glSecondaryColor3ubv (r g b: u8) part => second;
    x_glSecondaryColor3us x_glSecondaryColor3usv (r g b: u16) part => second;
    x_glSecondaryColor3ui x_glSecondaryColor3uiv (r g b: u32) part => second;
    x_glWindowPos2d x_glWindowPos2dv (x y: f64) real => window;
    x_glWindowPos2f x_glWindowPos2fv (x y: f32) real => window;
    x_glWindowPos2i x_glWindowPos2iv (x y: i32) real => window;
    x_glWindowPos2s x_glWindowPos2sv (x y: i16) real => window;
    x_glWindowPos3d x_glWindowPos3dv (x y z: f64) real => window;
    x_glWindowPos3f x_glWindowPos3fv (x y z: f32) real => window;
    x_glWindowPos3i x_glWindowPos3iv (x y z: i32) real => window;
    x_glWindowPos3s x_glWindowPos3sv (x y z: i16) real => window;
}

//= void glFogCoordf|glFogCoordfEXT(float) = x_glFogCoordf
#[no_mangle]
pub extern "C" fn x_glFogCoordf(v: f32) {
    lists::record(move || gl().now.fog = v);
}

//= void glFogCoordd|glFogCoorddEXT(double) = x_glFogCoordd
#[no_mangle]
pub extern "C" fn x_glFogCoordd(v: f64) {
    x_glFogCoordf(v as f32);
}

//= void glFogCoordfv|glFogCoordfvEXT(ptr) = x_glFogCoordfv
#[no_mangle]
pub extern "C" fn x_glFogCoordfv(at: u32) {
    x_glFogCoordf(read(at));
}

//= void glFogCoorddv|glFogCoorddvEXT(ptr) = x_glFogCoorddv
#[no_mangle]
pub extern "C" fn x_glFogCoorddv(at: u32) {
    x_glFogCoordd(read(at));
}

//= void glFogCoordPointer|glFogCoordPointerEXT(i32, i32, ptr) = x_glFogCoordPointer
#[no_mangle]
pub extern "C" fn x_glFogCoordPointer(kind: u32, stride: u32, at: u32) {
    array(&mut gl().fog, 1, kind, stride, at);
}

//= void glPointParameterf|glPointParameterfARB|glPointParameterfEXT(i32, float) = x_glPointParameterf
#[no_mangle]
pub extern "C" fn x_glPointParameterf(what: u32, v: f32) {
    if later(move || x_glPointParameterf(what, v)) {
        return;
    }
    point(what, [v; 3]);
}

//= void glPointParameteri(i32, i32)
#[no_mangle]
pub extern "C" fn x_glPointParameteri(what: u32, v: i32) {
    x_glPointParameterf(what, v as f32);
}

//= void glPointParameterfv|glPointParameterfvARB|glPointParameterfvEXT(i32, ptr) = x_glPointParameterfv
#[no_mangle]
pub extern "C" fn x_glPointParameterfv(what: u32, at: u32) {
    let v: [f32; 3] = std::array::from_fn(|i| {
        let a = at + 4 * if what == 0x8129 { i as u32 } else { 0 };
        read::<f32>(a)
    });
    lists::record(move || point(what, v));
}

//= void glPointParameteriv(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glPointParameteriv(what: u32, at: u32) {
    let v: [f32; 3] = std::array::from_fn(|i| {
        let a = at + 4 * if what == 0x8129 { i as u32 } else { 0 };
        read::<i32>(a) as f32
    });
    lists::record(move || point(what, v));
}

//= void glGenQueries|glGenQueriesARB(i32, ptr) = x_glGenQueries
#[no_mangle]
pub extern "C" fn x_glGenQueries(count: u32, to: u32) {
    let mut name = 1;
    for i in 0..count {
        while queries().all.contains_key(&name) {
            name += 1;
        }
        queries().all.insert(name, false);
        write(to + 4 * i, name);
    }
}

//= void glDeleteQueries|glDeleteQueriesARB(i32, ptr) = x_glDeleteQueries
#[no_mangle]
pub extern "C" fn x_glDeleteQueries(count: u32, names: u32) {
    for i in 0..count {
        let name: u32 = read(names + 4 * i);
        if queries().active != name {
            queries().all.remove(&name);
        }
    }
}

//= i8 glIsQuery|glIsQueryARB(i32) = x_glIsQuery
#[no_mangle]
pub extern "C" fn x_glIsQuery(name: u32) -> i8 {
    queries().all.get(&name).is_some_and(|made| *made) as i8
}

//= void glBeginQuery|glBeginQueryARB(i32, i32) = x_glBeginQuery
#[no_mangle]
pub extern "C" fn x_glBeginQuery(target: u32, name: u32) {
    if later(move || x_glBeginQuery(target, name)) {
        return;
    }
    if feedback::counts(target) {
        return feedback::begin_count(target, name);
    }
    if target != 0x8914 {
        return wrong(INVALID_ENUM);
    }
    let q = queries();
    if name == 0 || q.active != 0 {
        return wrong(INVALID_OPERATION);
    }
    q.active = name;
    q.all.insert(name, true);
    flush();
    command(op::BEGIN_QUERY, &[name]);
}

//= void glEndQuery|glEndQueryARB(i32) = x_glEndQuery
#[no_mangle]
pub extern "C" fn x_glEndQuery(target: u32) {
    if later(move || x_glEndQuery(target)) {
        return;
    }
    if feedback::counts(target) {
        return feedback::end_count(target);
    }
    if target != 0x8914 {
        return wrong(INVALID_ENUM);
    }
    if std::mem::take(&mut queries().active) == 0 {
        return wrong(INVALID_OPERATION);
    }
    command(op::END_QUERY, &[0]);
}

//= void glGetQueryiv|glGetQueryivARB(i32, i32, ptr) = x_glGetQueryiv
#[no_mangle]
pub extern "C" fn x_glGetQueryiv(target: u32, what: u32, to: u32) {
    if target != 0x8914 {
        return wrong(INVALID_ENUM);
    }
    match what {
        0x8864 => write(to, 32u32),
        0x8865 => write(to, queries().active),
        _ => wrong(INVALID_ENUM),
    }
}

//= void glGetQueryObjectuiv|glGetQueryObjectuivARB(i32, i32, ptr) = x_glGetQueryObjectuiv
#[no_mangle]
pub extern "C" fn x_glGetQueryObjectuiv(name: u32, what: u32, to: u32) {
    if let Some(count) = feedback::count_of(name) {
        return write(to, if what == 0x8867 { 1 } else { count });
    }
    let q = queries();
    if q.active == name || !q.all.get(&name).is_some_and(|made| *made) {
        return wrong(INVALID_OPERATION);
    }
    match what {
        // The result is waited for when it is asked, so that it is there.
        0x8867 => write(to, 1u32),
        0x8866 => {
            let mut total = 0u32;
            flush();
            unsafe { host::blw_gpu_read(name, 0, 0, 0, 1, 1, QUERY, &mut total as *mut u32 as u32, 4) };
            write(to, total);
        }
        _ => wrong(INVALID_ENUM),
    }
}

//= void glGetQueryObjectiv|glGetQueryObjectivARB(i32, i32, ptr) = x_glGetQueryObjectiv
#[no_mangle]
pub extern "C" fn x_glGetQueryObjectiv(name: u32, what: u32, to: u32) {
    x_glGetQueryObjectuiv(name, what, to);
}

/// The samples of an occlusion query that has ended.
pub fn samples(name: u32) -> Option<u32> {
    let q = queries();
    if q.active == name || !q.all.get(&name).is_some_and(|made| *made) {
        wrong(INVALID_OPERATION);
        return None;
    }
    let mut total = 0u32;
    flush();
    unsafe { host::blw_gpu_read(name, 0, 0, 0, 1, 1, QUERY, &mut total as *mut u32 as u32, 4) };
    Some(total)
}

/// What the page is asked for the result of a query as.
const QUERY: u32 = 0xffff;

#[derive(Default)]
struct Queries {
    /// By name, whether one was begun.
    all: BTreeMap<u32, bool>,
    active: u32,
}
fn queries() -> &'static mut Queries {
    global!(QUERIES: Queries = Queries::default())
}
pub fn reset() {
    *queries() = Queries::default();
}

fn point(what: u32, v: [f32; 3]) {
    let s = set();
    match what {
        0x8126 if v[0] >= 0.0 => s.point_range.0 = v[0],
        0x8127 if v[0] >= 0.0 => s.point_range.1 = v[0],
        0x8128 if v[0] >= 0.0 => s.point_fade = v[0],
        0x8129 => s.attenuation = v,
        0x8126..=0x8128 => wrong(INVALID_VALUE),
        _ => wrong(INVALID_ENUM),
    }
}

// ---- OpenGL 2.0 besides its shaders ---------------------------------------------------------

/// Change the stencil of the faces that are named.
fn faces(face: u32, change: impl Fn(&mut [u32; 7])) {
    if !matches!(face, 0x404 | 0x405 | 0x408) {
        return wrong(INVALID_ENUM);
    }
    let s = set();
    if face != 0x405 {
        change(&mut s.stencil);
    }
    if face != 0x404 {
        change(&mut s.stencil_back);
    }
}
//= void glStencilFuncSeparate(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glStencilFuncSeparate(face: u32, compare: u32, with: u32, mask: u32) {
    if later(move || x_glStencilFuncSeparate(face, compare, with, mask)) {
        return;
    }
    faces(face, |side| side[..3].copy_from_slice(&[compare, with, mask]));
}
//= void glStencilMaskSeparate(i32, i32)
#[no_mangle]
pub extern "C" fn x_glStencilMaskSeparate(face: u32, mask: u32) {
    if later(move || x_glStencilMaskSeparate(face, mask)) {
        return;
    }
    faces(face, |side| side[3] = mask);
}
//= void glStencilOpSeparate(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glStencilOpSeparate(face: u32, fail: u32, behind: u32, pass: u32) {
    if later(move || x_glStencilOpSeparate(face, fail, behind, pass)) {
        return;
    }
    faces(face, |side| side[4..].copy_from_slice(&[fail, behind, pass]));
}
/// There is one picture to draw to.
//= void glDrawBuffers(i32, ptr)
//= void glDrawBuffersARB(i32, ptr) = x_glDrawBuffers
#[no_mangle]
pub extern "C" fn x_glDrawBuffers(count: i32, which: u32) {
    let all: Vec<u32> = (0..count.clamp(0, 8) as u32).map(|i| read(which + 4 * i)).collect();
    if count <= 8 && framebuffers::choose(&all) {
        return;
    }
    match count {
        0 => x_glDrawBuffer(0),
        1 => x_glDrawBuffer(read(which)),
        _ => wrong(INVALID_VALUE),
    }
}

// ---- OpenGL 3.0 -----------------------------------------------------------------------------

//= void glColorMaski(i32, i8, i8, i8, i8)
#[no_mangle]
pub extern "C" fn x_glColorMaski(n: u32, r: u8, g: u8, b: u8, a: u8) {
    if later(move || x_glColorMaski(n, r, g, b, a)) {
        return;
    }
    let mask = [r, g, b, a].iter().enumerate().map(|(i, v)| ((*v != 0) as u32) << i).sum();
    match n {
        0 => set().mask = mask,
        1..=7 => framebuffers::set_mask(n as usize, mask),
        _ => wrong(INVALID_VALUE),
    }
}

/// Clear one picture to a value, and leave what `glClear` uses as it was.
fn clear_one(what: u32, buffer: u32, color: [f32; 4], depth: f64, stencil: u32) {
    if later(move || clear_one(what, buffer, color, depth, stencil)) {
        return;
    }
    let before = set().clear;
    if what & 0x4000 != 0 {
        x_glClearColor(color[0], color[1], color[2], color[3]);
    }
    if what & 0x100 != 0 {
        x_glClearDepth(depth);
    }
    if what & 0x400 != 0 {
        x_glClearStencil(stencil);
    }
    let chosen = if what & 0x4000 != 0 { framebuffers::only(buffer as usize) } else { None };
    x_glClear(what);
    if let Some(chosen) = chosen {
        framebuffers::again(chosen);
    }
    set().clear = before;
}
/// `GL_COLOR`, `GL_DEPTH` and `GL_STENCIL`.
fn clear_buffer(what: u32, buffer: u32, color: [f32; 4], depth: f64, stencil: u32) {
    let bits = match what {
        0x1800 if buffer < 8 => 0x4000,
        0x1801 if buffer == 0 => 0x100,
        0x1802 if buffer == 0 => 0x400,
        0x84f9 if buffer == 0 => 0x500,
        0x1800..=0x1802 | 0x84f9 => return wrong(INVALID_VALUE),
        _ => return wrong(INVALID_ENUM),
    };
    // Floating numbers, which are what whole ones are kept as too, are cleared
    // to what is given, not to bytes.
    if bits == 0x4000 {
        if let Some((id, part, size)) = framebuffers::floating_target(buffer as usize) {
            return fill_floats(id, part, size, color);
        }
    }
    clear_one(bits, buffer, color, depth, stencil);
}
fn fill_floats(id: u32, part: u32, size: (u32, u32), color: [f32; 4]) {
    let (mut x0, mut y0, mut x1, mut y1) = (0, 0, size.0 as i32, size.1 as i32);
    let s = set();
    if s.on.contains(&0xc11) {
        // A framebuffer has its rows as OpenGL counts them.
        let [x, y, w, h] = s.scissor;
        (x0, y0, x1, y1) = (x0.max(x), y0.max(y), x1.min(x.saturating_add(w)), y1.min(y.saturating_add(h)));
    }
    if x0 < x1 && y0 < y1 {
        let [r, g, b, a] = color.map(f32::to_bits);
        command(op::FILL_FLOATS, &[id, part, x0 as u32, y0 as u32, x1 as u32, y1 as u32, r, g, b, a]);
    }
}
//= void glClearBufferfv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glClearBufferfv(what: u32, buffer: u32, from: u32) {
    let color = if what == 0x1800 { std::array::from_fn(|i| read::<f32>(from + 4 * i as u32)) } else { [0.0; 4] };
    clear_buffer(what, buffer, color, read::<f32>(from) as f64, 0);
}
//= void glClearBufferiv(i32, i32, ptr)
//= void glClearBufferuiv(i32, i32, ptr) = x_glClearBufferiv
#[no_mangle]
pub extern "C" fn x_glClearBufferiv(what: u32, buffer: u32, from: u32) {
    // A buffer of whole numbers is cleared to the bits that are given.
    let exact = what == 0x1800 && framebuffers::integer_target(buffer as usize);
    let color = match what {
        0x1800 if exact => std::array::from_fn(|i| f32::from_bits(read::<u32>(from + 4 * i as u32))),
        0x1800 => std::array::from_fn(|i| read::<i32>(from + 4 * i as u32) as f32),
        _ => [0.0; 4],
    };
    clear_buffer(what, buffer, color, 1.0, read::<u32>(from));
}
//= void glClearBufferfi(i32, i32, float, i32)
#[no_mangle]
pub extern "C" fn x_glClearBufferfi(what: u32, buffer: u32, depth: f32, stencil: u32) {
    if what != 0x84f9 {
        return wrong(INVALID_ENUM);
    }
    clear_buffer(what, buffer, [0.0; 4], depth as f64, stencil);
}

/// Whole numbers of attributes are kept as their bits.
//= void glVertexAttribIPointer(i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glVertexAttribIPointer(n: u32, size: u32, kind: u32, stride: i32, at: u32) {
    super::program::x_glVertexAttribPointerARB(n, size, kind, 0, stride, at);
    if let Some(a) = buffers::arrays().get_mut(n as usize) {
        a.whole = true;
    }
}
//= void glVertexAttribI4i(i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glVertexAttribI4i(n: u32, x: i32, y: i32, z: i32, w: i32) {
    super::program::whole(n, [x as u32, y as u32, z as u32, w as u32]);
}
//= void glVertexAttribI4ui(i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glVertexAttribI4ui(n: u32, x: u32, y: u32, z: u32, w: u32) {
    super::program::whole(n, [x, y, z, w]);
}

//= i32 glGetStringi(i32, i32)
#[no_mangle]
pub extern "C" fn x_glGetStringi(which: u32, n: u32) -> i32 {
    if which != 0x1f03 {
        wrong(INVALID_ENUM);
        return 0;
    }
    match EXTENSIONS.split_whitespace().nth(n as usize) {
        Some(name) => string(0x1_0000 + n, name),
        None => {
            wrong(INVALID_VALUE);
            0
        }
    }
}

// Nothing of floating numbers is clamped where that would show.
//= void glClampColor(i32, i32) => 0
//= void glClampColorARB(i32, i32) => 0

/// Attributes of whole numbers, by their count and their type.
macro_rules! whole_attributes {
    ($($one:ident $of:ty, $parts:literal;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $one(n: u32, from: u32) {
            let v: [u32; 4] = std::array::from_fn(|i| {
                let missing = if i == 3 { 1 } else { 0 };
                if i < $parts { read::<$of>(from + (i * std::mem::size_of::<$of>()) as u32) as u32 } else { missing }
            });
            super::program::whole(n, v);
        }
    )*};
}
//= void glVertexAttribI1iv(i32, ptr)
//= void glVertexAttribI1ivEXT(i32, ptr) = x_glVertexAttribI1iv
//= void glVertexAttribI2iv(i32, ptr)
//= void glVertexAttribI2ivEXT(i32, ptr) = x_glVertexAttribI2iv
//= void glVertexAttribI3iv(i32, ptr)
//= void glVertexAttribI3ivEXT(i32, ptr) = x_glVertexAttribI3iv
//= void glVertexAttribI4iv(i32, ptr)
//= void glVertexAttribI4ivEXT(i32, ptr) = x_glVertexAttribI4iv
//= void glVertexAttribI1uiv(i32, ptr)
//= void glVertexAttribI1uivEXT(i32, ptr) = x_glVertexAttribI1uiv
//= void glVertexAttribI2uiv(i32, ptr)
//= void glVertexAttribI2uivEXT(i32, ptr) = x_glVertexAttribI2uiv
//= void glVertexAttribI3uiv(i32, ptr)
//= void glVertexAttribI3uivEXT(i32, ptr) = x_glVertexAttribI3uiv
//= void glVertexAttribI4uiv(i32, ptr)
//= void glVertexAttribI4uivEXT(i32, ptr) = x_glVertexAttribI4uiv
//= void glVertexAttribI4bv(i32, ptr)
//= void glVertexAttribI4bvEXT(i32, ptr) = x_glVertexAttribI4bv
//= void glVertexAttribI4ubv(i32, ptr)
//= void glVertexAttribI4ubvEXT(i32, ptr) = x_glVertexAttribI4ubv
//= void glVertexAttribI4sv(i32, ptr)
//= void glVertexAttribI4svEXT(i32, ptr) = x_glVertexAttribI4sv
//= void glVertexAttribI4usv(i32, ptr)
//= void glVertexAttribI4usvEXT(i32, ptr) = x_glVertexAttribI4usv
whole_attributes! {
    x_glVertexAttribI1iv i32, 1;
    x_glVertexAttribI2iv i32, 2;
    x_glVertexAttribI3iv i32, 3;
    x_glVertexAttribI4iv i32, 4;
    x_glVertexAttribI1uiv u32, 1;
    x_glVertexAttribI2uiv u32, 2;
    x_glVertexAttribI3uiv u32, 3;
    x_glVertexAttribI4uiv u32, 4;
    x_glVertexAttribI4bv i8, 4;
    x_glVertexAttribI4ubv u8, 4;
    x_glVertexAttribI4sv i16, 4;
    x_glVertexAttribI4usv u16, 4;
}
//= void glVertexAttribI1i(i32, i32)
#[no_mangle]
pub extern "C" fn x_glVertexAttribI1i(n: u32, x: i32) {
    super::program::whole(n, [x as u32, 0, 0, 1]);
}
//= void glVertexAttribI1ui(i32, i32)
#[no_mangle]
pub extern "C" fn x_glVertexAttribI1ui(n: u32, x: u32) {
    super::program::whole(n, [x as u32, 0, 0, 1]);
}
//= void glVertexAttribI2i(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glVertexAttribI2i(n: u32, x: i32, y: i32) {
    super::program::whole(n, [x as u32, y as u32, 0, 1]);
}
//= void glVertexAttribI2ui(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glVertexAttribI2ui(n: u32, x: u32, y: u32) {
    super::program::whole(n, [x as u32, y as u32, 0, 1]);
}
//= void glVertexAttribI3i(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glVertexAttribI3i(n: u32, x: i32, y: i32, z: i32) {
    super::program::whole(n, [x as u32, y as u32, z as u32, 1]);
}
//= void glVertexAttribI3ui(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glVertexAttribI3ui(n: u32, x: u32, y: u32, z: u32) {
    super::program::whole(n, [x as u32, y as u32, z as u32, 1]);
}
//= void glGetVertexAttribIiv(i32, i32, ptr)
//= void glGetVertexAttribIuiv(i32, i32, ptr) = x_glGetVertexAttribIiv
#[no_mangle]
pub extern "C" fn x_glGetVertexAttribIiv(n: u32, what: u32, to: u32) {
    super::program::x_glGetVertexAttribivARB(n, what, to);
}
//= void glTexParameterIiv(i32, i32, ptr)
//= void glTexParameterIuiv(i32, i32, ptr) = x_glTexParameterIiv
#[no_mangle]
pub extern "C" fn x_glTexParameterIiv(target: u32, what: u32, at: u32) {
    x_glTexParameteriv(target, what, at);
}
//= void glGetTexParameterIiv(i32, i32, ptr)
//= void glGetTexParameterIuiv(i32, i32, ptr) = x_glGetTexParameterIiv
#[no_mangle]
pub extern "C" fn x_glGetTexParameterIiv(target: u32, what: u32, to: u32) {
    super::ask::x_glGetTexParameteriv(target, what, to);
}
//= void glGetIntegeri_v(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetIntegeri_v(what: u32, n: u32, to: u32) {
    match feedback::indexed(what, n) {
        Some(v) => write(to, v),
        None => wrong(INVALID_ENUM),
    }
}
//= void glGetBooleani_v(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetBooleani_v(what: u32, n: u32, to: u32) {
    // `GL_COLOR_WRITEMASK` and `GL_BLEND`.
    match what {
        0x0c23 if n < 8 => {
            let mask = if n == 0 { set().mask } else { framebuffers::mask(n as usize) };
            (0..4).for_each(|i| write(to + i, (mask >> i & 1) as u8));
        }
        0x0be2 => write(to, framebuffers::x_glIsEnabledi(what, n) as u8),
        _ => wrong(INVALID_ENUM),
    }
}
