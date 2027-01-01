//! OpenGL 2.1 and WGL. The state is kept here as OpenGL has it
//! and said in the words of Direct3D 9 before each draw, for `d3d9.js` to draw.
//!
//! What differs between the two: OpenGL counts rows from the bottom, its depth
//! goes from -1 to 1 in clip space, and its pixels are not half a pixel off.
//! Texture coordinates are generated and turned here, and vertices always go
//! with the draw.

use crate::core::{global, *};
use crate::d3d8::{command, flush};
use crate::host;
use lists::{keep, later};
use pixels::Store;
use std::collections::BTreeMap;

mod ask;
mod assemble;
mod buffers;
mod choose;
mod combine;
mod evaluate;
mod forms;
mod lists;
mod newer;
mod feedback;
mod framebuffers;
mod glsl;
mod shaders;
mod patches;
mod pixels;
mod program;
mod raster;
mod shade;

type Matrix = [f32; 16];

/// The commands that this uses, as `d3d9.rs` and `d3d9.js` number them.
mod op {
    pub const STATE: u32 = 7;
    pub const STAGE: u32 = 8;
    pub const TRANSFORM: u32 = 9;
    pub const VIEWPORT: u32 = 10;
    pub const MATERIAL: u32 = 11;
    pub const LIGHT: u32 = 12;
    pub const LIGHT_ENABLE: u32 = 13;
    pub const TEXTURE_AT: u32 = 14;
    pub const DEVICE: u32 = 32;
    pub const TEXTURE: u32 = 33;
    pub const UPLOAD: u32 = 34;
    pub const FREE: u32 = 35;
    pub const TARGETS: u32 = 36;
    pub const CLEAR: u32 = 37;
    pub const SCISSOR: u32 = 38;
    pub const CLIP: u32 = 39;
    pub const USE: u32 = 40;
    pub const DECLARATION: u32 = 41;
    pub const SHADER: u32 = 42;
    pub const CONSTANTS: u32 = 43;
    pub const DRAW: u32 = 45;
    pub const STRETCH: u32 = 46;
    pub const MIPMAPS: u32 = 48;
    pub const BEGIN_QUERY: u32 = 49;
    pub const END_QUERY: u32 = 50;
    /// A fill with four floating numbers.
    pub const FILL_FLOATS: u32 = 51;
    /// A copy of depths and stencils.
    pub const STRETCH_DEPTHS: u32 = 52;
    /// A texture of colors alone that is drawn to.
    pub const OPAQUE: u32 = 53;
}

/// The page shows the picture with the number 1; textures come after these.
const BACK: u32 = 1;
const DEPTH: u32 = 2;
/// What was drawn before, for the operations of `glLogicOp`.
const BEFORE: u32 = 3;
/// The pattern of `glPolygonStipple`.
const PATTERN: u32 = 4;
const FIRST_TEXTURE: u32 = 16;
const LEVELS: [f32; 4] = [-1000.0, 1000.0, 0.0, 1000.0];
const UNITS: usize = 8;
/// Matrices that only programs use.
const OTHERS: usize = 8;
const LIGHTS: usize = 8;
const LARGEST: u32 = 4096;
/// A state of its own: pixels are where they are, not half a pixel off, and
/// normals as long as they are unless state 143 says otherwise.
const EXACT: u32 = 300;
/// Which operation joins what is drawn with what was there, from 1, and
/// whether polygons have holes by the pattern.
const LOGIC: u32 = 301;
const STIPPLE: u32 = 302;
/// What fog goes by: 0 is the depth, 1 the distance, 2 what a program says.
const FOG_BY: u32 = 303;
/// Whether the other side of polygons has its own colors: 1 if that is what
/// WebGPU calls the front, 2 if not.
const TWO_SIDES: u32 = 304;
/// Whether a program says how large points are.
const SIZES: u32 = 305;
/// Whether the picture is drawn with its lowest row first.
const UPSIDE: u32 = 306;
/// The pictures that blend when the first does not, or the other way round.
const BLENDS: u32 = 307;

const INVALID_ENUM: u32 = 0x500;
const INVALID_VALUE: u32 = 0x501;
const INVALID_OPERATION: u32 = 0x502;
const OVERFLOW: u32 = 0x503;
const UNDERFLOW: u32 = 0x504;

const IDENTITY: Matrix = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

fn product(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|i| (0..4).map(|k| a[i % 4 + 4 * k] * b[k + i / 4 * 4]).sum())
}
fn turn(m: &Matrix, v: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|i| m[i] * v[0] + m[4 + i] * v[1] + m[8 + i] * v[2] + m[12 + i] * v[3])
}
/// The inverse, or the identity if there is none.
fn inverse(m: &Matrix) -> Matrix {
    let mut a: [[f64; 8]; 4] =
        std::array::from_fn(|r| std::array::from_fn(|c| if c < 4 { m[r + 4 * c] as f64 } else { (c - 4 == r) as u8 as f64 }));
    for i in 0..4 {
        let best = (i..4).max_by(|&x, &y| a[x][i].abs().total_cmp(&a[y][i].abs())).unwrap_or(i);
        a.swap(i, best);
        let by = a[i][i];
        if by == 0.0 {
            return IDENTITY;
        }
        a[i].iter_mut().for_each(|v| *v /= by);
        let row = a[i];
        for (r, other) in a.iter_mut().enumerate() {
            let by = other[i];
            if r != i {
                other.iter_mut().zip(row).for_each(|(v, w)| *v -= by * w);
            }
        }
    }
    std::array::from_fn(|i| a[i % 4][4 + i / 4] as f32)
}

#[derive(Clone, Copy, Default)]
struct Array {
    on: bool,
    size: u32,
    kind: u32,
    stride: u32,
    at: u32,
    /// The buffer that it is in, where `at` is counted from, and whether whole
    /// numbers are parts of 1, for those of programs.
    buffer: u32,
    part: bool,
    /// Of `glVertexAttribIPointer`: whole numbers that stay what they are.
    whole: bool,
}

/// One of the functions that generate a texture coordinate.
#[derive(Clone, Copy)]
struct Generator {
    on: bool,
    mode: u32,
    object: [f32; 4],
    eye: [f32; 4],
}

/// How a texture is combined, by the names of `glTexEnv`.
#[derive(Clone, Copy)]
struct Environment {
    mode: u32,
    color: u32,
    /// Of the color and of alpha: the function, sources, operands and scale.
    combine: [(u32, [u32; 3], [u32; 3], f32); 2],
    bias: f32,
}

#[derive(Clone, Copy)]
struct Unit {
    /// Textures of one dimension, of two, cubes and of three: whether they are on.
    /// The last is of `GL_TEXTURE_2D_ARRAY`, which only shaders read.
    on: [bool; 6],
    bound: [u32; 6],
    environment: Environment,
    generators: [Generator; 4],
}

#[derive(Clone, Copy)]
struct Light {
    on: bool,
    ambient: [f32; 4],
    diffuse: [f32; 4],
    specular: [f32; 4],
    /// In the space of the eye, with 0 last for a direction.
    position: [f32; 4],
    aim: [f32; 3],
    exponent: f32,
    cutoff: f32,
    fade: [f32; 3],
}

#[derive(Clone, Copy)]
struct Vertex {
    /// Divided by the fourth, unless that is 0.
    position: [f32; 3],
    w: f32,
    normal: [f32; 3],
    /// As Direct3D has colors: blue in the lowest byte.
    color: u32,
    uv: [[f32; 4]; UNITS],
    /// Whether an edge of the polygon's begins here.
    edge: bool,
    /// What is added after the textures.
    second: u32,
    /// The distance for fog, where the program says it.
    fog: f32,
    /// Which row of `program::rows` it is, for a program.
    row: u32,
}

/// What `glPushAttrib` keeps, but for the color.
#[derive(Clone)]
struct Settings {
    /// What `glEnable` turned on, but for what is counted.
    on: std::collections::BTreeSet<u32>,
    /// Source and target of the color and of alpha, the equations of both, and
    /// the constant color that they may use.
    blend: (u32, u32),
    blend_alpha: (u32, u32),
    equation: (u32, u32),
    blend_color: [f32; 4],
    /// What fog goes by: the depth, or the vertex's coordinate.
    fog_source: u32,
    /// How points shrink with distance, and the least and most that they are.
    attenuation: [f32; 3],
    point_range: (f32, f32),
    point_fade: f32,
    alpha: (u32, f32),
    depth: (u32, bool),
    range: (f32, f32),
    cull: u32,
    clockwise: bool,
    mask: u32,
    flat: bool,
    /// Whether polygons are filled, or their edges or corners drawn.
    polygon: u32,
    stipple: [u32; 32],
    logic: u32,
    accumulated: [f32; 4],
    clear_index: f32,
    index_mask: u32,
    list_base: u32,
    transfer: pixels::Transfer,
    grid: evaluate::Grid,
    offset: (f32, f32),
    stencil: [u32; 7],
    /// The same for the backs of polygons.
    stencil_back: [u32; 7],
    /// Whether points have coordinates across them for textures.
    point_replace: bool,
    clear: (u32, f32, u32),
    viewport: [i32; 4],
    scissor: [i32; 4],
    fog: (u32, f32, f32, f32, u32),
    fog_by: u32,
    ambient: u32,
    /// Of the front and of the back: diffuse, ambient, specular and emissive,
    /// then the power and the indices.
    materials: [[f32; 20]; 2],
    /// Which side's parts are the vertex's color, by their names.
    tracks: (u32, u32),
    /// Whether the eye is near, both sides are lit, and what shines is added
    /// after the textures.
    model: (bool, bool, bool),
    /// The width of lines, and their pattern with how long each bit is.
    line: (f32, u32, u16),
    /// Which buffers are drawn to and read.
    buffers: (u32, u32),
    hints: [u32; 7],
    coverage: (f32, bool),
    fog_index: f32,
    lights: [Light; LIGHTS],
    planes: [[f32; 4]; 6],
    point: f32,
    unit: usize,
    units: [Unit; UNITS],
}

#[derive(Default)]
struct Texture {
    id: u32,
    kind: u32,
    size: (u32, u32),
    depth: u32,
    levels: u32,
    /// Direct3D's format, and the one that was asked for.
    format: u32,
    asked: u32,
    color: bool,
    alpha: bool,
    /// Which levels there are, a bit each.
    there: u32,
    filter: (u32, u32),
    wrap: (u32, u32),
    deep: u32,
    border: u32,
    anisotropy: u32,
    automatic: bool,
    priority: f32,
    /// Whether it is of depths, how those are compared and by what, what the
    /// one number becomes, and what is added to how small it is drawn.
    depths: bool,
    /// Whether its numbers are made straight as they are read.
    srgb: bool,
    compare: (u32, u32),
    depth_mode: u32,
    bias: f32,
    /// The least and most detail, and the first and last level.
    levels_used: [f32; 4],
    /// Compressed levels that the page keeps as pixels, by level and face.
    kept: BTreeMap<(u32, u32), Vec<u8>>,
}

struct Context {
    window: u32,
    size: (u32, u32),
    current: u32,
    settings: Settings,
    /// What was pushed, by which groups.
    saved: Vec<(u32, Settings, Vertex, u32)>,
    textures: BTreeMap<u32, Texture>,
    next: u32,
    /// Whether the window has samples, and whether its pictures were made so.
    many: bool,
    made_many: bool,
    /// Of the model, of the projection, of each unit, and those for programs.
    stacks: [Vec<Matrix>; 2 + UNITS + OTHERS],
    mode: u32,
    position: Array,
    normal: Array,
    color: Array,
    second: Array,
    fog: Array,
    uv: [Array; UNITS],
    edge: Array,
    indices: Array,
    client: usize,
    now: Vertex,
    index: f32,
    error: u32,
    /// What `glBegin` began, and its vertices.
    begun: Option<u32>,
    vertices: Vec<Vertex>,
    /// Whether the vertices have the light in their colors.
    lit: bool,
    /// Their own colors, for the other side.
    unlit: Vec<u32>,
    /// How the program's pixels lie, those to here and those from here.
    unpack: Store,
    pack: Store,
    /// What the page was last told, by the command and its first words.
    told: BTreeMap<(u32, u32, u32), Vec<u32>>,
    states: Vec<Option<u32>>,
    strings: BTreeMap<u32, u32>,
}

fn settings() -> Settings {
    let generator = |s: usize| {
        let plane = std::array::from_fn(|i| if i == s && s < 2 { 1.0 } else { 0.0 });
        Generator { on: false, mode: 0x2400, object: plane, eye: plane }
    };
    let combine = |alpha: bool| (0x2100, [0x1702, 0x8578, 0x8576], [if alpha { 0x302 } else { 0x300 }, if alpha { 0x302 } else { 0x300 }, 0x302], 1.0);
    let unit = Unit {
        on: [false; 6],
        bound: [0; 6],
        environment: Environment { mode: 0x2100, color: 0, combine: [combine(false), combine(true)], bias: 0.0 },
        generators: std::array::from_fn(generator),
    };
    let light = Light {
        on: false,
        ambient: [0.0, 0.0, 0.0, 1.0],
        diffuse: [0.0, 0.0, 0.0, 1.0],
        specular: [0.0, 0.0, 0.0, 1.0],
        position: [0.0, 0.0, 1.0, 0.0],
        aim: [0.0, 0.0, -1.0],
        exponent: 0.0,
        cutoff: 180.0,
        fade: [1.0, 0.0, 0.0],
    };
    let mut lights = [light; LIGHTS];
    (lights[0].diffuse, lights[0].specular) = ([1.0; 4], [1.0; 4]);
    let mut material = [0.0; 20];
    material[..8].copy_from_slice(&[0.8, 0.8, 0.8, 1.0, 0.2, 0.2, 0.2, 1.0]);
    (material[11], material[15], material[18], material[19]) = (1.0, 1.0, 1.0, 1.0);
    Settings {
        // Dithering is on at first.
        on: [0xbd0].into(),
        blend: (1, 0),
        blend_alpha: (1, 0),
        equation: (0x8006, 0x8006),
        blend_color: [0.0; 4],
        fog_source: 0x8452,
        attenuation: [1.0, 0.0, 0.0],
        point_range: (0.0, 64.0),
        point_fade: 1.0,
        alpha: (0x207, 0.0),
        depth: (0x201, true),
        range: (0.0, 1.0),
        cull: 0x405,
        clockwise: false,
        mask: 15,
        flat: false,
        polygon: 0x1b02,
        stipple: [!0; 32],
        logic: 0x1503,
        accumulated: [0.0; 4],
        clear_index: 0.0,
        index_mask: !0,
        list_base: 0,
        transfer: pixels::NOTHING,
        grid: evaluate::GRID,
        offset: (0.0, 0.0),
        stencil: [0x207, 0, !0, !0, 0x1e00, 0x1e00, 0x1e00],
        stencil_back: [0x207, 0, !0, !0, 0x1e00, 0x1e00, 0x1e00],
        point_replace: false,
        clear: (0, 1.0, 0),
        viewport: [0; 4],
        scissor: [0; 4],
        fog: (0x800, 1.0, 0.0, 1.0, 0),
        fog_by: 0x855c,
        ambient: 0xff33_3333,
        materials: [material; 2],
        tracks: (0x408, 0x1602),
        model: (false, false, false),
        line: (1.0, 1, !0),
        buffers: (0x405, 0x405),
        hints: [0x1100; 7],
        coverage: (1.0, false),
        fog_index: 0.0,
        lights,
        planes: [[0.0; 4]; 6],
        point: 1.0,
        unit: 0,
        units: [unit; UNITS],
    }
}

fn gl() -> &'static mut Context {
    global!(GL: Context = Context {
        window: 0,
        size: (0, 0),
        current: 0,
        settings: settings(),
        saved: Vec::new(),
        textures: BTreeMap::new(),
        next: FIRST_TEXTURE,
        many: false,
        made_many: false,
        stacks: std::array::from_fn(|_| vec![IDENTITY]),
        mode: 0x1700,
        position: Array::default(),
        normal: Array::default(),
        color: Array::default(),
        second: Array::default(),
        fog: Array::default(),
        uv: [Array::default(); UNITS],
        edge: Array::default(),
        indices: Array::default(),
        index: 1.0,
        error: 0,
        client: 0,
        now: Vertex { position: [0.0; 3], w: 1.0, normal: [0.0, 0.0, 1.0], color: !0, uv: [[0.0, 0.0, 0.0, 1.0]; UNITS], edge: true, second: 0, fog: 0.0, row: 0 },
        begun: None,
        vertices: Vec::new(),
        lit: false,
        unlit: Vec::new(),
        unpack: pixels::STORE,
        pack: pixels::STORE,
        told: BTreeMap::new(),
        states: vec![None; 512],
        strings: BTreeMap::new(),
    })
}
/// Note an error, which the program can ask for.
fn wrong(error: u32) {
    let g = gl();
    if g.error == 0 {
        g.error = error;
    }
}
fn set() -> &'static mut Settings {
    &mut gl().settings
}
fn unit() -> &'static mut Unit {
    let s = set();
    &mut s.units[s.unit]
}

fn byte(v: f32) -> u32 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32
}
fn packed(c: [f32; 4]) -> u32 {
    byte(c[3]) << 24 | byte(c[0]) << 16 | byte(c[1]) << 8 | byte(c[2])
}
fn floats<const N: usize>(at: u32) -> [f32; N] {
    std::array::from_fn(|i| read(at + 4 * i as u32))
}

// ---- WGL and the window -------------------------------------------------------------


//= i32 ChoosePixelFormat|wglChoosePixelFormat(i32, ptr) => 1
// There is one format, of 32 bits of color, 24 of depth and 8 of stencil, and
// a second like it with four samples, which `wglChoosePixelFormatARB` gives.
//= i32 GetPixelFormat(i32)
//= i32 wglGetPixelFormat(i32) = x_GetPixelFormat
#[no_mangle]
pub extern "C" fn x_GetPixelFormat(_dc: u32) -> i32 {
    1 + gl().many as i32
}
//= i32 SetPixelFormat(i32, i32, ptr)
//= i32 wglSetPixelFormat(i32, i32, ptr) = x_SetPixelFormat
#[no_mangle]
pub extern "C" fn x_SetPixelFormat(_dc: u32, format: u32, _described: u32) -> i32 {
    gl().many = format == 2;
    1
}
//= i32 DescribePixelFormat(i32, i32, i32, ptr)
//= i32 wglDescribePixelFormat(i32, i32, i32, ptr) = x_DescribePixelFormat
#[no_mangle]
pub extern "C" fn x_DescribePixelFormat(_dc: u32, _format: u32, size: u32, to: u32) -> i32 {
    if to != 0 {
        let mut d = [0u8; 40];
        // Two buffers, for a window, for OpenGL.
        (d[0], d[2], d[4]) = (40, 1, 0x25);
        d[9..16].copy_from_slice(&[32, 8, 16, 8, 8, 8, 0]);
        (d[18], d[23], d[24]) = (64, 24, 8);
        d[19..23].fill(16);
        bytes(to, size.min(40)).copy_from_slice(&d[..size.min(40) as usize]);
    }
    1
}
//= i32 SwapBuffers(i32)
//= i32 wglSwapBuffers(i32) = x_SwapBuffers
#[no_mangle]
pub extern "C" fn x_SwapBuffers(_dc: u32) -> i32 {
    crate::d3d8::x_IDirect3DDevice8_Present(0, 0, 0, 0, 0);
    let (width, height) = area(gl().window);
    if gl().current != 0 && !framebuffers::flipped() && (width, height) != gl().size {
        surfaces(width, height);
    }
    1
}
/// The screen's ramp, which the page applies to the picture.
fn ramp() -> &'static mut [u16; 768] {
    global!(RAMP: [u16; 768] = std::array::from_fn(|i| (i % 256) as u16 * 257))
}
//= i32 SetDeviceGammaRamp(i32, ptr)
#[no_mangle]
pub extern "C" fn x_SetDeviceGammaRamp(_dc: u32, from: u32) -> i32 {
    for (i, v) in ramp().iter_mut().enumerate() {
        *v = read(from + 2 * i as u32);
    }
    unsafe { crate::host::blw_gamma(ramp().as_ptr()) };
    1
}
//= i32 GetDeviceGammaRamp(i32, ptr)
#[no_mangle]
pub extern "C" fn x_GetDeviceGammaRamp(_dc: u32, to: u32) -> i32 {
    for (i, v) in ramp().iter().enumerate() {
        write(to + 2 * i as u32, *v);
    }
    1
}

//= i32 wglCreateContext(i32) => 1
//= i32 wglCreateContextAttribsARB(i32, i32, ptr) => 1
//= i32 wglCreateLayerContext(i32, i32) => 1
//= i32 wglShareLists(i32, i32) => 1
//= i32 wglCopyContext(i32, i32, i32) => 0
//= i32 wglSwapIntervalEXT(i32) => 1
//= i32 wglGetSwapIntervalEXT() => 1
//= i32 wglDeleteContext(i32)
#[no_mangle]
pub extern "C" fn x_wglDeleteContext(_context: u32) -> i32 {
    let g = gl();
    g.current = 0;
    // The next one begins anew.
    let ids: Vec<u32> = std::mem::take(&mut g.textures).into_values().map(|t| t.id).collect();
    for id in ids.into_iter().filter(|id| *id != 0) {
        command(op::FREE, &[id]);
    }
    g.settings = settings();
    g.saved.clear();
    g.stacks = std::array::from_fn(|_| vec![IDENTITY]);
    g.size = (0, 0);
    (g.position.on, g.normal.on, g.color.on, g.second.on, g.fog.on) = (false, false, false, false, false);
    g.uv.iter_mut().for_each(|a| a.on = false);
    (g.edge.on, g.indices.on, g.error) = (false, false, 0);
    lists::reset();
    evaluate::reset();
    forms::reset();
    choose::reset();
    raster::reset();
    pixels::reset();
    buffers::reset();
    program::reset();
    shaders::reset();
    feedback::reset();
    framebuffers::reset();
    combine::reset();
    shade::reset();
    patches::reset();
    newer::reset();
    1
}
//= i32 wglMakeCurrent(i32, i32)
#[no_mangle]
pub extern "C" fn x_wglMakeCurrent(dc: u32, context: u32) -> i32 {
    let g = gl();
    g.current = context;
    if context != 0 {
        g.window = dc;
        let (width, height) = area(dc);
        if g.size != (width, height) || g.made_many != g.many {
            let first = g.size == (0, 0);
            surfaces(width, height);
            if first {
                let all = [0, 0, width as i32, height as i32];
                (set().viewport, set().scissor) = (all, all);
            }
        }
    }
    1
}
//= i32 wglGetCurrentContext()
#[no_mangle]
pub extern "C" fn x_wglGetCurrentContext() -> i32 {
    gl().current as i32
}
//= i32 wglGetCurrentDC()
#[no_mangle]
pub extern "C" fn x_wglGetCurrentDC() -> i32 {
    if gl().current != 0 {
        gl().window as i32
    } else {
        0
    }
}
//= i32 wglGetProcAddress(ptr)
//= i32 wglGetDefaultProcAddress(ptr) = x_wglGetProcAddress
#[no_mangle]
pub extern "C" fn x_wglGetProcAddress(name: u32) -> i32 {
    named(std::str::from_utf8(cstr(name)).unwrap_or("")) as i32
}

/// The size of a window's inside.
fn area(window: u32) -> (u32, u32) {
    let rect = alloc(16);
    crate::user::x_GetClientRect(window, rect);
    let size = (read::<u32>(rect + 8).max(1), read::<u32>(rect + 12).max(1));
    free(rect);
    size
}

fn surfaces(width: u32, height: u32) {
    let g = gl();
    g.size = (width, height);
    g.made_many = g.many;
    framebuffers::screen(width, height);
    g.told.clear();
    g.states.fill(None);
    command(op::DEVICE, &[width, height]);
    let many = if g.many { framebuffers::MANY } else { 0 };
    command(op::TEXTURE, &[BACK, 0, width, height, 1, 1, 22, 1 | many]);
    command(op::TEXTURE, &[DEPTH, 0, width, height, 1, 1, 75, 2 | many]);
    command(op::TARGETS, &[BACK, 0, 0, 0, 0, 0, 0, 0, DEPTH, 0]);
    command(op::VIEWPORT, &[0, 0, width, height, 0, 1f32.to_bits()]);
    command(op::CLEAR, &[7, 0xff00_0000, 1f32.to_bits(), 0]);
}

// ---- What is asked ----------------------------------------------------------------------

const EXTENSIONS: &str = "GL_ARB_fragment_program GL_ARB_multitexture GL_ARB_texture_compression GL_ARB_texture_cube_map GL_ARB_texture_env_add \
    GL_ARB_texture_env_combine GL_ARB_texture_env_dot3 GL_ARB_vertex_buffer_object GL_ARB_vertex_program GL_ATI_element_array \
    GL_ATI_fragment_shader GL_ATI_pn_triangles GL_ATI_vertex_array_object GL_EXT_abgr GL_EXT_bgra GL_EXT_compiled_vertex_array \
    GL_EXT_blend_color GL_EXT_blend_equation_separate GL_EXT_blend_func_separate GL_EXT_blend_minmax GL_EXT_blend_subtract \
    GL_EXT_multi_draw_arrays GL_EXT_secondary_color GL_EXT_stencil_wrap GL_ARB_texture_mirrored_repeat GL_ARB_window_pos \
    GL_ARB_depth_texture GL_ARB_shadow GL_EXT_shadow_funcs GL_ARB_occlusion_query GL_ARB_point_parameters GL_EXT_point_parameters GL_EXT_fog_coord \
    GL_ARB_texture_env_crossbar GL_EXT_texture_lod_bias \
    GL_EXT_draw_range_elements GL_EXT_rescale_normal GL_EXT_texture_compression_s3tc GL_EXT_texture_edge_clamp GL_EXT_texture_env_add \
    GL_EXT_texture3D GL_EXT_texture_env_combine GL_EXT_texture_filter_anisotropic GL_NV_fence GL_NV_fog_distance \
    GL_NV_register_combiners GL_NV_register_combiners2 GL_NV_vertex_array_range GL_NV_vertex_array_range2 GL_SGIS_generate_mipmap GL_SGIS_texture_edge_clamp \
    GL_ARB_shader_objects GL_ARB_vertex_shader GL_ARB_fragment_shader GL_ARB_shading_language_100 GL_ARB_point_sprite \
    GL_ARB_texture_non_power_of_two GL_ARB_draw_buffers GL_ARB_pixel_buffer_object GL_EXT_pixel_buffer_object GL_EXT_texture_sRGB \
    GL_EXT_texture_array GL_EXT_texture_integer GL_ARB_texture_float GL_ARB_texture_rg GL_ARB_half_float_pixel GL_ARB_color_buffer_float GL_ARB_vertex_array_object GL_ARB_map_buffer_range GL_ARB_framebuffer_object GL_EXT_framebuffer_object GL_EXT_framebuffer_blit GL_EXT_packed_depth_stencil \
    WGL_EXT_swap_control WGL_EXT_extensions_string ";

fn string(which: u32, text: &str) -> i32 {
    *gl().strings.entry(which).or_insert_with(|| {
        let at = alloc(text.len() as u32 + 1);
        put_str(at, text.len() as u32 + 1, text.as_bytes());
        at
    }) as i32
}
//= i32 glGetString(i32)
#[no_mangle]
pub extern "C" fn x_glGetString(which: u32) -> i32 {
    let text = match which {
        0x1f00 => "binlift",
        0x1f01 => "WebGPU",
        0x1f02 => "3.0.0",
        // `GL_SHADING_LANGUAGE_VERSION`.
        0x8b8c => "1.30",
        0x1f03 => EXTENSIONS,
        0x8874 => program::fault(),
        _ => return 0,
    };
    string(which, text)
}
//= i32 wglGetExtensionsStringARB(i32)
#[no_mangle]
pub extern "C" fn x_wglGetExtensionsStringARB(_dc: u32) -> i32 {
    x_wglGetExtensionsStringEXT()
}
/// The formats are two: 1 as ever, and 2 with four samples a pixel.
//= i32 wglChoosePixelFormatARB(i32, ptr, ptr, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_wglChoosePixelFormatARB(_dc: u32, wanted: u32, _floats: u32, most: u32, formats: u32, count: u32) -> i32 {
    let mut many = false;
    let mut at = wanted;
    while at != 0 && read::<u32>(at) != 0 {
        // `WGL_SAMPLE_BUFFERS_ARB` and `WGL_SAMPLES_ARB`.
        many |= matches!(read::<u32>(at), 0x2041 | 0x2042) && read::<u32>(at + 4) != 0;
        at += 8;
    }
    if most != 0 && formats != 0 {
        write(formats, if many { 2u32 } else { 1 });
    }
    write(count, most.min(1));
    1
}
//= i32 wglGetPixelFormatAttribivARB(i32, i32, i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_wglGetPixelFormatAttribivARB(_dc: u32, format: u32, _plane: u32, count: u32, which: u32, to: u32) -> i32 {
    for i in 0..count {
        let value = match read::<u32>(which + 4 * i) {
            0x2000 => 2,
            0x2001 | 0x2010 | 0x2011 => 1,
            0x2003 => 0x2027,
            0x2013 => 0x202b,
            0x2014 => 32,
            0x2015 | 0x2017 | 0x2019 | 0x201b => 8,
            0x2022 => 24,
            0x2023 => 8,
            0x2041 => (format == 2) as u32,
            0x2042 => 4 * (format == 2) as u32,
            _ => 0,
        };
        write(to + 4 * i, value);
    }
    1
}
//= i32 wglGetExtensionsStringEXT()
#[no_mangle]
pub extern "C" fn x_wglGetExtensionsStringEXT() -> i32 {
    string(0, "WGL_EXT_swap_control WGL_EXT_extensions_string WGL_ARB_extensions_string WGL_ARB_pixel_format WGL_ARB_multisample ")
}
//= i32 glGetError()
#[no_mangle]
pub extern "C" fn x_glGetError() -> i32 {
    std::mem::take(&mut gl().error) as i32
}

fn all(what: u32) -> Vec<f64> {
    let more = buffers::values(what).or_else(|| program::values(what)).or_else(|| combine::values(what)).or_else(|| patches::values(what)).or_else(|| shaders::values(what)).or_else(|| framebuffers::values(what));
    more.or_else(|| ask::values(what)).unwrap_or_else(|| values(what))
}
/// The values of a name, which each of the functions gives in its own type.
fn values(what: u32) -> Vec<f64> {
    // `GL_NUM_EXTENSIONS`.
    // `GL_MAJOR_VERSION`, `GL_MINOR_VERSION` and `GL_CONTEXT_FLAGS`.
    match what {
        0x821b => return vec![3.0],
        // `GL_SAMPLE_BUFFERS` and `GL_SAMPLES`.
        0x80a8 | 0x80a9 => {
            let window = if framebuffers::drawn().is_none() && gl().many { 4 } else { 0 };
            let samples = framebuffers::samples().max(window);
            return vec![if what == 0x80a8 { (samples != 0) as u32 } else { samples } as f64];
        }
        0x821c | 0x821e => return vec![0.0],
        _ => {}
    }
    if what == 0x821d {
        return vec![EXTENSIONS.split_whitespace().count() as f64];
    }
    let g = gl();
    let s = &g.settings;
    let whole = |v: &[i32]| v.iter().map(|v| *v as f64).collect();
    let real = |v: &[f32]| v.iter().map(|v| *v as f64).collect();
    let color = |c: u32| [16, 8, 0, 24].map(|shift| (c >> shift & 255) as f64 / 255.0).to_vec();
    match what {
        0x0b00 => color(g.now.color),
        0x0b11 => vec![s.point as f64],
        0x0b44 | 0x0b50 | 0x0b57 | 0x0b60 | 0x0b71 | 0x0b90 | 0x0ba1 | 0x0bc0 | 0x0be2 | 0x0c11 | 0x0de1 => {
            vec![x_glIsEnabled(what) as f64]
        }
        0x0b45 => vec![s.cull as f64],
        0x0b40 => vec![s.polygon as f64; 2],
        0x0b54 => vec![if s.flat { 0x1d00 } else { 0x1d01 } as f64],
        0x0b46 => vec![if s.clockwise { 0x900 } else { 0x901 } as f64],
        0x0b70 => vec![s.range.0 as f64, s.range.1 as f64],
        0x0b72 => vec![s.depth.1 as u8 as f64],
        0x0b73 => vec![s.clear.1 as f64],
        0x0b74 => vec![s.depth.0 as f64],
        0x0ba0 => vec![g.mode as f64],
        0x0ba2 => whole(&s.viewport),
        0x0ba6 => real(top(0x1700)),
        0x0ba7 => real(top(0x1701)),
        0x0ba8 => real(top(0x1702)),
        0x0bc1 => vec![s.alpha.0 as f64],
        0x0bc2 => vec![s.alpha.1 as f64],
        0x0be0 => vec![s.blend.1 as f64],
        0x0be1 => vec![s.blend.0 as f64],
        0x0c01 | 0x0c02 => vec![0x405 as f64],
        0x0c10 => whole(&s.scissor),
        0x0c22 => color(s.clear.0),
        0x0c23 => (0..4).map(|i| (s.mask >> i & 1) as f64).collect(),
        0x0d31 => vec![LIGHTS as f64],
        0x0d32 => vec![6.0],
        0x0d33 | 0x851c => vec![LARGEST as f64],
        0x0d36 | 0x0d38 | 0x0d39 | 0x0d35 => vec![32.0],
        0x0d3a => vec![LARGEST as f64; 2],
        0x0d52..=0x0d54 => vec![8.0],
        0x0d56 => vec![24.0],
        0x0d57 => vec![8.0],
        0x8c1c => vec![g.settings.units[s.unit].bound[5] as f64],
        0x8c1d => vec![g.settings.units[s.unit].bound[4] as f64],
        0x8069 | 0x8514 => vec![g.settings.units[s.unit].bound[if what == 0x8069 { 1 } else { 2 }] as f64],
        0x80e8 | 0x80e9 => vec![65536.0],
        0x84e0 => vec![(0x84c0 + s.unit) as f64],
        0x84e1 => vec![(0x84c0 + g.client) as f64],
        0x84e2 => vec![UNITS as f64],
        0x84ff => vec![16.0],
        0x86a2 => vec![4.0],
        0x86a3 => (0x83f0..0x83f4).map(f64::from).collect(),
        // Also what there is none of: accumulation, samples and buffers.
        _ => vec![0.0],
    }
}
//= void glGetIntegerv(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetIntegerv(what: u32, to: u32) {
    all(what).iter().enumerate().for_each(|(i, v)| write(to + 4 * i as u32, ask::to_whole(*v, ask::fraction(what))));
}
//= void glGetFloatv(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetFloatv(what: u32, to: u32) {
    all(what).iter().enumerate().for_each(|(i, v)| write(to + 4 * i as u32, *v as f32));
}
//= void glGetDoublev(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetDoublev(what: u32, to: u32) {
    all(what).iter().enumerate().for_each(|(i, v)| write(to + 8 * i as u32, *v));
}
//= void glGetBooleanv(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetBooleanv(what: u32, to: u32) {
    all(what).iter().enumerate().for_each(|(i, v)| write(to + i as u32, (*v != 0.0) as u8));
}

// ---- Settings ------------------------------------------------------------------------------

fn kind_of(what: u32) -> usize {
    match what {
        0x0de0 => 0,
        0x0de1 => 1,
        0x8513 => 2,
        _ => 3,
    }
}
fn enable(what: u32, on: bool) {
    if what == 0xb57 && !on {
        settle();
    }
    let s = set();
    match what {
        0x0de0 | 0x0de1 | 0x8513 | 0x806f => unit().on[kind_of(what)] = on,
        0x0c60..=0x0c63 => unit().generators[(what - 0xc60) as usize].on = on,
        0x4000..=0x4007 => s.lights[(what - 0x4000) as usize].on = on,
        _ if on => {
            s.on.insert(what);
        }
        _ => {
            s.on.remove(&what);
        }
    }
}
//= void glEnable(i32)
#[no_mangle]
pub extern "C" fn x_glEnable(what: u32) {
    if later(move || x_glEnable(what)) {
        return;
    }
    switched(what, true);
}
//= void glDisable(i32)
#[no_mangle]
pub extern "C" fn x_glDisable(what: u32) {
    if later(move || x_glDisable(what)) {
        return;
    }
    switched(what, false);
}
fn switched(what: u32, on: bool) {
    // `GL_RASTERIZER_DISCARD`.
    if what == 0x8c89 {
        return feedback::discard(on);
    }
    if what == 0xbe2 {
        framebuffers::one_blend();
    }
    enable(what, on);
}
/// Make what is drawn be drawn upright, whatever is bound.
fn state_upright() {
    state(UPSIDE, 0);
    state(BLENDS, 0);
}
//= i8 glIsEnabled(i32)
#[no_mangle]
pub extern "C" fn x_glIsEnabled(what: u32) -> i8 {
    let s = set();
    (match what {
        0x0de0 | 0x0de1 | 0x8513 | 0x806f => unit().on[kind_of(what)],
        0x0c60..=0x0c63 => unit().generators[(what - 0xc60) as usize].on,
        0x4000..=0x4007 => s.lights[(what - 0x4000) as usize].on,
        _ => ask::array_on(what).unwrap_or_else(|| s.on.contains(&what)),
    }) as i8
}
//= void glBlendFunc(i32, i32)
#[no_mangle]
pub extern "C" fn x_glBlendFunc(source: u32, target: u32) {
    if later(move || x_glBlendFunc(source, target)) {
        return;
    }
    let s = set();
    (s.blend, s.blend_alpha) = ((source, target), (source, target));
}
//= void glAlphaFunc(i32, float)
#[no_mangle]
pub extern "C" fn x_glAlphaFunc(compare: u32, with: f32) {
    if later(move || x_glAlphaFunc(compare, with)) {
        return;
    }
    set().alpha = (compare, with);
}
//= void glDepthFunc(i32)
#[no_mangle]
pub extern "C" fn x_glDepthFunc(compare: u32) {
    if later(move || x_glDepthFunc(compare)) {
        return;
    }
    set().depth.0 = compare;
}
//= void glDepthMask(i8)
#[no_mangle]
pub extern "C" fn x_glDepthMask(on: u8) {
    if later(move || x_glDepthMask(on)) {
        return;
    }
    set().depth.1 = on != 0;
}
//= void glDepthRange(double, double)
#[no_mangle]
pub extern "C" fn x_glDepthRange(near: f64, far: f64) {
    if later(move || x_glDepthRange(near, far)) {
        return;
    }
    set().range = (near.clamp(0.0, 1.0) as f32, far.clamp(0.0, 1.0) as f32);
}
//= void glCullFace(i32)
#[no_mangle]
pub extern "C" fn x_glCullFace(face: u32) {
    if later(move || x_glCullFace(face)) {
        return;
    }
    set().cull = face;
}
//= void glFrontFace(i32)
#[no_mangle]
pub extern "C" fn x_glFrontFace(way: u32) {
    if later(move || x_glFrontFace(way)) {
        return;
    }
    set().clockwise = way == 0x900;
}
//= void glColorMask(i8, i8, i8, i8)
#[no_mangle]
pub extern "C" fn x_glColorMask(r: u8, g: u8, b: u8, a: u8) {
    if later(move || x_glColorMask(r, g, b, a)) {
        return;
    }
    framebuffers::one_mask();
    set().mask = [r, g, b, a].iter().enumerate().map(|(i, v)| ((*v != 0) as u32) << i).sum();
}
//= void glShadeModel(i32)
#[no_mangle]
pub extern "C" fn x_glShadeModel(model: u32) {
    if later(move || x_glShadeModel(model)) {
        return;
    }
    set().flat = model == 0x1d00;
}
//= void glPolygonMode(i32, i32)
#[no_mangle]
pub extern "C" fn x_glPolygonMode(face: u32, mode: u32) {
    if later(move || x_glPolygonMode(face, mode)) {
        return;
    }
    if face != 0x405 {
        set().polygon = mode;
    }
}
//= void glPolygonOffset(float, float)
#[no_mangle]
pub extern "C" fn x_glPolygonOffset(slope: f32, units: f32) {
    if later(move || x_glPolygonOffset(slope, units)) {
        return;
    }
    set().offset = (slope, units);
}
//= void glStencilFunc(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glStencilFunc(compare: u32, with: u32, mask: u32) {
    if later(move || x_glStencilFunc(compare, with, mask)) {
        return;
    }
    let s = set();
    for side in [&mut s.stencil, &mut s.stencil_back] {
        side[..3].copy_from_slice(&[compare, with, mask]);
    }
}
//= void glStencilMask(i32)
#[no_mangle]
pub extern "C" fn x_glStencilMask(mask: u32) {
    if later(move || x_glStencilMask(mask)) {
        return;
    }
    let s = set();
    (s.stencil[3], s.stencil_back[3]) = (mask, mask);
}
//= void glStencilOp(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glStencilOp(fail: u32, behind: u32, pass: u32) {
    if later(move || x_glStencilOp(fail, behind, pass)) {
        return;
    }
    let s = set();
    for side in [&mut s.stencil, &mut s.stencil_back] {
        side[4..].copy_from_slice(&[fail, behind, pass]);
    }
}
//= void glPointSize(float)
#[no_mangle]
pub extern "C" fn x_glPointSize(size: f32) {
    if later(move || x_glPointSize(size)) {
        return;
    }
    set().point = size;
}
//= void glLineWidth(float)
#[no_mangle]
pub extern "C" fn x_glLineWidth(width: f32) {
    if later(move || x_glLineWidth(width)) {
        return;
    }
    if width <= 0.0 {
        return wrong(INVALID_VALUE);
    }
    set().line.0 = width;
}
//= void glLineStipple(i32, i16)
#[no_mangle]
pub extern "C" fn x_glLineStipple(factor: i32, pattern: u16) {
    if later(move || x_glLineStipple(factor, pattern)) {
        return;
    }
    let s = set();
    (s.line.1, s.line.2) = (factor.clamp(1, 256) as u32, pattern);
}
//= void glPolygonStipple(ptr)
#[no_mangle]
pub extern "C" fn x_glPolygonStipple(from: u32) {
    if later(move || x_glPolygonStipple(from)) {
        return;
    }
    let bits = pixels::bits(buffers::unpacked(from), 32, 32, &gl().unpack);
    let rows = std::array::from_fn(|y| (0..32).map(|x| (bits[32 * y + x] as u32) << (31 - x)).sum());
    lists::record(move || set().stipple = rows);
}
//= void glLogicOp(i32)
#[no_mangle]
pub extern "C" fn x_glLogicOp(operation: u32) {
    if later(move || x_glLogicOp(operation)) {
        return;
    }
    if !(0x1500..=0x150f).contains(&operation) {
        return wrong(INVALID_ENUM);
    }
    set().logic = operation;
}
//= void glClearIndex(float)
#[no_mangle]
pub extern "C" fn x_glClearIndex(v: f32) {
    if later(move || x_glClearIndex(v)) {
        return;
    }
    set().clear_index = v;
}
//= void glIndexMask(i32)
#[no_mangle]
pub extern "C" fn x_glIndexMask(mask: u32) {
    if later(move || x_glIndexMask(mask)) {
        return;
    }
    set().index_mask = mask;
}
//= void glLockArraysEXT(i32, i32) => 0
//= void glHint(i32, i32)
#[no_mangle]
pub extern "C" fn x_glHint(what: u32, how: u32) {
    if later(move || x_glHint(what, how)) {
        return;
    }
    let n = match what {
        0xc50..=0xc54 => what - 0xc50,
        0x8192 => 5,
        0x84ef => 6,
        _ => return wrong(INVALID_ENUM),
    };
    set().hints[n as usize] = how;
}
//= void glFinish()
//= void glFlush() = x_glFinish
//= void glUnlockArraysEXT() = x_glFinish
#[no_mangle]
pub extern "C" fn x_glFinish() {}
// There is one picture, which is all of the buffers; none can be drawn to too.
//= void glDrawBuffer(i32)
#[no_mangle]
pub extern "C" fn x_glDrawBuffer(which: u32) {
    if later(move || x_glDrawBuffer(which)) {
        return;
    }
    if framebuffers::choose(&[which]) {
        return;
    }
    set().buffers.0 = which;
}
//= void glReadBuffer(i32)
#[no_mangle]
pub extern "C" fn x_glReadBuffer(which: u32) {
    if later(move || x_glReadBuffer(which)) {
        return;
    }
    if framebuffers::choose_read(which) {
        return;
    }
    set().buffers.1 = which;
}

//= void glClearColor(float, float, float, float)
#[no_mangle]
pub extern "C" fn x_glClearColor(r: f32, g: f32, b: f32, a: f32) {
    if later(move || x_glClearColor(r, g, b, a)) {
        return;
    }
    set().clear.0 = packed([r, g, b, a]);
}
//= void glClearDepth(double)
#[no_mangle]
pub extern "C" fn x_glClearDepth(depth: f64) {
    if later(move || x_glClearDepth(depth)) {
        return;
    }
    set().clear.1 = depth.clamp(0.0, 1.0) as f32;
}
//= void glClearStencil(i32)
#[no_mangle]
pub extern "C" fn x_glClearStencil(value: u32) {
    if later(move || x_glClearStencil(value)) {
        return;
    }
    set().clear.2 = value;
}
//= void glViewport(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glViewport(x: i32, y: i32, width: i32, height: i32) {
    if later(move || x_glViewport(x, y, width, height)) {
        return;
    }
    set().viewport = [x, y, width, height];
}
//= void glScissor(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glScissor(x: i32, y: i32, width: i32, height: i32) {
    if later(move || x_glScissor(x, y, width, height)) {
        return;
    }
    set().scissor = [x, y, width, height];
}

fn fog(what: u32, v: [f32; 4]) {
    let f = &mut set().fog;
    match what {
        0x0b62 => f.1 = v[0],
        0x0b63 => f.2 = v[0],
        0x0b64 => f.3 = v[0],
        0x0b65 => f.0 = v[0] as u32,
        0x0b66 => f.4 = packed(v),
        0x0b61 => set().fog_index = v[0],
        0x855a if matches!(v[0] as u32, 0x2502 | 0x855b | 0x855c) => set().fog_by = v[0] as u32,
        0x8450 if matches!(v[0] as u32, 0x8451 | 0x8452) => set().fog_source = v[0] as u32,
        _ => wrong(INVALID_ENUM)
    }
}
//= void glFogf(i32, float)
#[no_mangle]
pub extern "C" fn x_glFogf(what: u32, v: f32) {
    if later(move || x_glFogf(what, v)) {
        return;
    }
    fog(what, [v; 4]);
}
//= void glFogi(i32, i32)
#[no_mangle]
pub extern "C" fn x_glFogi(what: u32, v: i32) {
    if later(move || x_glFogi(what, v)) {
        return;
    }
    fog(what, [v as f32; 4]);
}
//= void glFogfv(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glFogfv(what: u32, at: u32) {
    let at = keep(at, 128);
    if later(move || x_glFogfv(what, at)) {
        return;
    }
    fog(what, if what == 0xb66 { floats(at) } else { [read(at); 4] });
}

//= void glPushAttrib(i32)
#[no_mangle]
pub extern "C" fn x_glPushAttrib(which: u32) {
    if later(move || x_glPushAttrib(which)) {
        return;
    }
    let g = gl();
    if g.saved.len() < 16 {
        g.saved.push((which, g.settings.clone(), g.now, g.mode));
    } else {
        wrong(OVERFLOW);
    }
}
//= void glPopAttrib()
#[no_mangle]
pub extern "C" fn x_glPopAttrib() {
    if later(move || x_glPopAttrib()) {
        return;
    }
    let g = gl();
    let Some((which, old, now, mode)) = g.saved.pop() else { return wrong(UNDERFLOW) };
    let s = &mut g.settings;
    let has = |group: u32| which & group != 0;
    // The groups that what is turned on belongs to, besides that of all.
    let group = |what: u32| match what {
        0xb10 => 2,
        0xb20 | 0xb24 => 4,
        0xb41..=0xb44 | 0x2a01 | 0x2a02 | 0x8037 => 8,
        0xb50 | 0xb57 => 0x40,
        0xb60 => 0x80,
        0xb71 => 0x100,
        0xb90 => 0x400,
        0xba1 | 0x803a | 0x3000..=0x3005 => 0x1000,
        0xbc0 | 0xbd0 | 0xbe2 | 0xbf1 | 0xbf2 => 0x4000,
        0xc11 => 0x8_0000,
        0xd80 | 0xd90..=0xd98 | 0xdb0..=0xdb8 => 0x1_0000,
        _ => 0,
    };
    s.on.retain(|what| !has(0x2000 | group(*what)));
    s.on.extend(old.on.iter().filter(|what| has(0x2000 | group(**what))));
    if has(1) {
        g.now = now;
    }
    if has(2) {
        s.point = old.point;
        (s.attenuation, s.point_range, s.point_fade) = (old.attenuation, old.point_range, old.point_fade);
    }
    if has(4) {
        s.line = old.line;
    }
    if has(0x8000) {
        s.hints = old.hints;
    }
    if has(8) {
        (s.cull, s.clockwise, s.polygon, s.offset) = (old.cull, old.clockwise, old.polygon, old.offset);
    }
    if has(0x40) {
        (s.flat, s.ambient, s.lights) = (old.flat, old.ambient, old.lights);
        (s.materials, s.tracks, s.model) = (old.materials, old.tracks, old.model);
    } else if has(0x2000) {
        s.lights.iter_mut().zip(old.lights).for_each(|(l, o)| l.on = o.on);
    }
    if has(0x80) {
        (s.fog, s.fog_index, s.fog_by) = (old.fog, old.fog_index, old.fog_by);
        s.fog_source = old.fog_source;
    }
    if has(0x100) {
        (s.depth, s.clear.1) = (old.depth, old.clear.1);
    }
    if has(0x400) {
        (s.stencil, s.stencil_back, s.clear.2) = (old.stencil, old.stencil_back, old.clear.2);
    }
    if has(0x800) {
        (s.viewport, s.range) = (old.viewport, old.range);
    }
    if has(0x1000) {
        (g.mode, s.planes) = (mode, old.planes);
    }
    if has(0x4000) {
        (s.blend, s.alpha, s.mask, s.clear.0) = (old.blend, old.alpha, old.mask, old.clear.0);
        (s.blend_alpha, s.equation, s.blend_color) = (old.blend_alpha, old.equation, old.blend_color);
        s.buffers.0 = old.buffers.0;
        (s.logic, s.index_mask, s.clear_index) = (old.logic, old.index_mask, old.clear_index);
    }
    if has(0x10) {
        s.stipple = old.stipple;
    }
    if has(0x20) {
        (s.transfer, s.buffers.1) = (old.transfer, old.buffers.1);
    }
    if has(0x200) {
        s.accumulated = old.accumulated;
    }
    if has(0x1_0000) {
        s.grid = old.grid;
    }
    if has(0x2_0000) {
        s.list_base = old.list_base;
    }
    if has(0x4_0000) {
        (s.units, s.unit) = (old.units, old.unit);
    } else if has(0x2000) {
        for (u, o) in s.units.iter_mut().zip(old.units) {
            u.on = o.on;
            u.generators.iter_mut().zip(o.generators).for_each(|(g, o)| g.on = o.on);
        }
    }
    if has(0x8_0000) {
        s.scissor = old.scissor;
    }
}

// ---- Lights --------------------------------------------------------------------------------------

fn light(n: u32, what: u32, v: [f32; 4]) {
    let model = *top(0x1700);
    let Some(l) = set().lights.get_mut(n.wrapping_sub(0x4000) as usize) else { return };
    match what {
        0x1200 => l.ambient = v,
        0x1201 => l.diffuse = v,
        0x1202 => l.specular = v,
        0x1203 => l.position = turn(&model, v),
        0x1204 => l.aim = turn(&model, [v[0], v[1], v[2], 0.0])[..3].try_into().unwrap_or_default(),
        0x1205 => l.exponent = v[0],
        0x1206 => l.cutoff = v[0],
        0x1207..=0x1209 => l.fade[(what - 0x1207) as usize] = v[0],
        _ => {}
    }
}
//= void glLightf(i32, i32, float)
#[no_mangle]
pub extern "C" fn x_glLightf(n: u32, what: u32, v: f32) {
    if later(move || x_glLightf(n, what, v)) {
        return;
    }
    light(n, what, [v; 4]);
}
//= void glLighti(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glLighti(n: u32, what: u32, v: i32) {
    if later(move || x_glLighti(n, what, v)) {
        return;
    }
    light(n, what, [v as f32; 4]);
}
//= void glLightfv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glLightfv(n: u32, what: u32, at: u32) {
    let at = keep(at, 128);
    if later(move || x_glLightfv(n, what, at)) {
        return;
    }
    let count = if what < 0x1204 { 4 } else if what == 0x1204 { 3 } else { 1 };
    light(n, what, std::array::from_fn(|i| if i < count { read(at + 4 * i as u32) } else { 0.0 }));
}
fn light_model(what: u32, v: [f32; 4]) {
    let s = set();
    match what {
        0xb51 => s.model.0 = v[0] != 0.0,
        0xb52 => s.model.1 = v[0] != 0.0,
        0x81f8 => s.model.2 = v[0] == 0x81fa as f32,
        0xb53 => s.ambient = packed(v),
        _ => wrong(INVALID_ENUM),
    }
}
//= void glLightModelfv(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glLightModelfv(what: u32, at: u32) {
    let at = keep(at, 128);
    if later(move || x_glLightModelfv(what, at)) {
        return;
    }
    light_model(what, if what == 0xb53 { floats(at) } else { [read(at); 4] });
}
//= void glLightModeli(i32, i32)
#[no_mangle]
pub extern "C" fn x_glLightModeli(what: u32, v: i32) {
    if later(move || x_glLightModeli(what, v)) {
        return;
    }
    light_model(what, [v as f32; 4]);
}
//= void glLightModelf(i32, float)
#[no_mangle]
pub extern "C" fn x_glLightModelf(what: u32, v: f32) {
    if later(move || x_glLightModelf(what, v)) {
        return;
    }
    light_model(what, [v; 4]);
}

/// Which parts of the material a name stands for, a bit each.
fn parts(what: u32) -> u32 {
    match what {
        0x1201 => 1,
        0x1200 => 2,
        0x1202 => 4,
        0x1600 => 8,
        0x1602 => 3,
        _ => 0,
    }
}
/// The sides that a name stands for.
fn faces(face: u32) -> &'static [usize] {
    match face {
        0x404 => &[0],
        0x405 => &[1],
        0x408 => &[0, 1],
        _ => &[],
    }
}
/// Which parts of a side are the vertex's color, a bit each.
fn tracked(side: usize) -> u32 {
    let s = set();
    if s.on.contains(&0xb57) && faces(s.tracks.0).contains(&side) { parts(s.tracks.1) } else { 0 }
}
/// The material has the current color where it goes by that.
fn settle() {
    let color = [16, 8, 0, 24].map(|shift| (gl().now.color >> shift & 255) as f32 / 255.0);
    for side in 0..2 {
        let parts = tracked(side);
        for i in (0..4).filter(|i| parts >> i & 1 != 0) {
            set().materials[side][4 * i..4 * i + 4].copy_from_slice(&color);
        }
    }
}
fn material(face: u32, what: u32, v: [f32; 4]) {
    if faces(face).is_empty() || !matches!(what, 0x1200..=0x1202 | 0x1600..=0x1603) {
        return wrong(INVALID_ENUM);
    }
    for side in faces(face) {
        let m = &mut set().materials[*side];
        match what {
            0x1601 => m[16] = v[0],
            0x1603 => m[17..20].copy_from_slice(&v[..3]),
            _ => (0..4).filter(|i| parts(what) >> i & 1 != 0).for_each(|i| m[4 * i..4 * i + 4].copy_from_slice(&v)),
        }
    }
}
//= void glMaterialfv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glMaterialfv(face: u32, what: u32, at: u32) {
    let at = keep(at, 128);
    if later(move || x_glMaterialfv(face, what, at)) {
        return;
    }
    material(face, what, if what == 0x1601 { [read(at); 4] } else { floats(at) });
}
//= void glMaterialf(i32, i32, float)
#[no_mangle]
pub extern "C" fn x_glMaterialf(face: u32, what: u32, v: f32) {
    if later(move || x_glMaterialf(face, what, v)) {
        return;
    }
    material(face, if what == 0x1601 { what } else { 0 }, [v; 4]);
}
//= void glColorMaterial(i32, i32)
#[no_mangle]
pub extern "C" fn x_glColorMaterial(face: u32, what: u32) {
    if later(move || x_glColorMaterial(face, what)) {
        return;
    }
    if faces(face).is_empty() || parts(what) == 0 {
        return wrong(INVALID_ENUM);
    }
    settle();
    set().tracks = (face, what);
}
//= void glClipPlane(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glClipPlane(n: u32, at: u32) {
    let at = keep(at, 128);
    if later(move || x_glClipPlane(n, at)) {
        return;
    }
    let given: [f64; 4] = read(at);
    let back = inverse(top(0x1700));
    if let Some(p) = set().planes.get_mut(n.wrapping_sub(0x3000) as usize) {
        *p = in_eye(&back, given.map(|v| v as f32));
    }
}
/// What turns normals, which is the inverse of what turns points, unless both
/// are the same.
fn normals() -> Option<Matrix> {
    let m = top(0x1700);
    let dot = |a: usize, b: usize| (0..3).map(|i| m[4 * a + i] * m[4 * b + i]).sum::<f32>();
    let same = (0..3).all(|a| (a..3).all(|b| (dot(a, b) - (a == b) as u8 as f32).abs() < 1e-4));
    (!same).then(|| {
        let back = inverse(m);
        if !set().on.contains(&0x803a) {
            return back;
        }
        // As long as they were, if all is scaled alike.
        let by = [2, 6, 10].iter().map(|&i| back[i] * back[i]).sum::<f32>().sqrt().max(1e-20);
        back.map(|v| v / by)
    })
}
fn normal_in_eye(back: &Option<Matrix>, n: [f32; 3]) -> [f32; 3] {
    let n = [n[0], n[1], n[2], 0.0];
    let [x, y, z, _] = match back {
        Some(back) => in_eye(back, n),
        None => turn(top(0x1700), n),
    };
    [x, y, z]
}
/// A plane, by the inverse of what turned its points.
fn in_eye(back: &Matrix, p: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|i| (0..4).map(|k| p[k] * back[k + 4 * i]).sum())
}

// ---- Matrices ------------------------------------------------------------------------------------

fn stack(mode: u32) -> &'static mut Vec<Matrix> {
    let g = gl();
    let i = match mode {
        0x1701 => 1,
        0x1702 => 2 + g.settings.unit,
        0x88c0..=0x88df => 2 + UNITS + (mode as usize - 0x88c0).min(OTHERS - 1),
        _ => 0,
    };
    &mut g.stacks[i]
}
fn top(mode: u32) -> &'static mut Matrix {
    let s = stack(mode);
    if s.is_empty() {
        s.push(IDENTITY);
    }
    let last = s.len() - 1;
    &mut s[last]
}
fn multiply(by: Matrix) {
    let m = top(gl().mode);
    *m = product(m, &by);
}
//= void glMatrixMode(i32)
#[no_mangle]
pub extern "C" fn x_glMatrixMode(mode: u32) {
    if later(move || x_glMatrixMode(mode)) {
        return;
    }
    gl().mode = mode;
}
//= void glLoadIdentity()
#[no_mangle]
pub extern "C" fn x_glLoadIdentity() {
    if later(move || x_glLoadIdentity()) {
        return;
    }
    *top(gl().mode) = IDENTITY;
}
//= void glLoadMatrixf(ptr)
#[no_mangle]
pub extern "C" fn x_glLoadMatrixf(at: u32) {
    let at = keep(at, 128);
    if later(move || x_glLoadMatrixf(at)) {
        return;
    }
    *top(gl().mode) = floats(at);
}
//= void glLoadMatrixd(ptr)
#[no_mangle]
pub extern "C" fn x_glLoadMatrixd(at: u32) {
    let at = keep(at, 128);
    if later(move || x_glLoadMatrixd(at)) {
        return;
    }
    *top(gl().mode) = read::<[f64; 16]>(at).map(|v| v as f32);
}
//= void glMultMatrixf(ptr)
#[no_mangle]
pub extern "C" fn x_glMultMatrixf(at: u32) {
    let at = keep(at, 128);
    if later(move || x_glMultMatrixf(at)) {
        return;
    }
    multiply(floats(at));
}
//= void glMultMatrixd(ptr)
#[no_mangle]
pub extern "C" fn x_glMultMatrixd(at: u32) {
    let at = keep(at, 128);
    if later(move || x_glMultMatrixd(at)) {
        return;
    }
    multiply(read::<[f64; 16]>(at).map(|v| v as f32));
}
//= void glPushMatrix()
#[no_mangle]
pub extern "C" fn x_glPushMatrix() {
    if later(move || x_glPushMatrix()) {
        return;
    }
    let m = *top(gl().mode);
    let s = stack(gl().mode);
    if s.len() < 64 {
        s.push(m);
    } else {
        wrong(OVERFLOW);
    }
}
//= void glPopMatrix()
#[no_mangle]
pub extern "C" fn x_glPopMatrix() {
    if later(move || x_glPopMatrix()) {
        return;
    }
    let s = stack(gl().mode);
    if s.len() > 1 {
        s.pop();
    } else {
        wrong(UNDERFLOW);
    }
}
//= void glTranslatef(float, float, float)
#[no_mangle]
pub extern "C" fn x_glTranslatef(x: f32, y: f32, z: f32) {
    if later(move || x_glTranslatef(x, y, z)) {
        return;
    }
    let mut m = IDENTITY;
    (m[12], m[13], m[14]) = (x, y, z);
    multiply(m);
}
//= void glTranslated(double, double, double)
#[no_mangle]
pub extern "C" fn x_glTranslated(x: f64, y: f64, z: f64) {
    x_glTranslatef(x as f32, y as f32, z as f32);
}
//= void glScalef(float, float, float)
#[no_mangle]
pub extern "C" fn x_glScalef(x: f32, y: f32, z: f32) {
    if later(move || x_glScalef(x, y, z)) {
        return;
    }
    let mut m = IDENTITY;
    (m[0], m[5], m[10]) = (x, y, z);
    multiply(m);
}
//= void glScaled(double, double, double)
#[no_mangle]
pub extern "C" fn x_glScaled(x: f64, y: f64, z: f64) {
    x_glScalef(x as f32, y as f32, z as f32);
}
//= void glRotatef(float, float, float, float)
#[no_mangle]
pub extern "C" fn x_glRotatef(angle: f32, x: f32, y: f32, z: f32) {
    if later(move || x_glRotatef(angle, x, y, z)) {
        return;
    }
    let length = (x * x + y * y + z * z).sqrt();
    if length == 0.0 {
        return;
    }
    let a = [x / length, y / length, z / length];
    let (s, c) = angle.to_radians().sin_cos();
    let mut m = IDENTITY;
    for column in 0..3 {
        for row in 0..3 {
            let other = 3 - column - row;
            let turned = match (row + 3 - column) % 3 {
                0 => c,
                1 => a[other] * s,
                _ => -a[other] * s,
            };
            m[4 * column + row] = a[row] * a[column] * (1.0 - c) + turned;
        }
    }
    multiply(m);
}
//= void glRotated(double, double, double, double)
#[no_mangle]
pub extern "C" fn x_glRotated(angle: f64, x: f64, y: f64, z: f64) {
    x_glRotatef(angle as f32, x as f32, y as f32, z as f32);
}
//= void glOrtho(double, double, double, double, double, double)
#[no_mangle]
pub extern "C" fn x_glOrtho(left: f64, right: f64, bottom: f64, up: f64, near: f64, far: f64) {
    if later(move || x_glOrtho(left, right, bottom, up, near, far)) {
        return;
    }
    let mut m = IDENTITY;
    for (i, (a, b)) in [(left, right), (bottom, up), (-near, -far)].into_iter().enumerate() {
        m[5 * i] = (2.0 / (b - a)) as f32;
        m[12 + i] = (-(b + a) / (b - a)) as f32;
    }
    multiply(m);
}
//= void glFrustum(double, double, double, double, double, double)
#[no_mangle]
pub extern "C" fn x_glFrustum(left: f64, right: f64, bottom: f64, up: f64, near: f64, far: f64) {
    if later(move || x_glFrustum(left, right, bottom, up, near, far)) {
        return;
    }
    let mut m = [0.0; 16];
    m[0] = (2.0 * near / (right - left)) as f32;
    m[5] = (2.0 * near / (up - bottom)) as f32;
    m[8] = ((right + left) / (right - left)) as f32;
    m[9] = ((up + bottom) / (up - bottom)) as f32;
    m[10] = (-(far + near) / (far - near)) as f32;
    m[11] = -1.0;
    m[14] = (-2.0 * far * near / (far - near)) as f32;
    multiply(m);
}

// ---- Units and how textures are combined -------------------------------------------------------------

//= void glActiveTexture|glActiveTextureARB(i32) = x_glActiveTexture
#[no_mangle]
pub extern "C" fn x_glActiveTexture(n: u32) {
    if later(move || x_glActiveTexture(n)) {
        return;
    }
    set().unit = (n.wrapping_sub(0x84c0) as usize).min(UNITS - 1);
}
//= void glClientActiveTexture|glClientActiveTextureARB(i32) = x_glClientActiveTexture
#[no_mangle]
pub extern "C" fn x_glClientActiveTexture(n: u32) {
    gl().client = (n.wrapping_sub(0x84c0) as usize).min(UNITS - 1);
}

fn environment(target: u32, what: u32, v: [f32; 4]) {
    let whole = v[0] as u32;
    if (target, what) == (0x8861, 0x8862) {
        set().point_replace = whole != 0;
        return;
    }
    let e = &mut unit().environment;
    match (target, what) {
        (0x8500, 0x8501) => e.bias = v[0],
        (_, 0x2200) => e.mode = whole,
        (_, 0x2201) => e.color = packed(v),
        (_, 0x8571 | 0x8572) => e.combine[(what - 0x8571) as usize].0 = whole,
        (_, 0x8580..=0x8582) => e.combine[0].1[(what - 0x8580) as usize] = whole,
        (_, 0x8588..=0x858a) => e.combine[1].1[(what - 0x8588) as usize] = whole,
        (_, 0x8590..=0x8592) => e.combine[0].2[(what - 0x8590) as usize] = whole,
        (_, 0x8598..=0x859a) => e.combine[1].2[(what - 0x8598) as usize] = whole,
        (_, 0x8573) => e.combine[0].3 = v[0],
        (_, 0x0d1c) => e.combine[1].3 = v[0],
        _ => {}
    }
}
//= void glTexEnvf(i32, i32, float)
#[no_mangle]
pub extern "C" fn x_glTexEnvf(target: u32, what: u32, v: f32) {
    if later(move || x_glTexEnvf(target, what, v)) {
        return;
    }
    environment(target, what, [v; 4]);
}
//= void glTexEnvi(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glTexEnvi(target: u32, what: u32, v: i32) {
    if later(move || x_glTexEnvi(target, what, v)) {
        return;
    }
    environment(target, what, [v as f32; 4]);
}
//= void glTexEnvfv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glTexEnvfv(target: u32, what: u32, at: u32) {
    let at = keep(at, 128);
    if later(move || x_glTexEnvfv(target, what, at)) {
        return;
    }
    environment(target, what, if what == 0x2201 { floats(at) } else { [read(at); 4] });
}

fn generator(coordinate: u32, what: u32, v: [f32; 4]) {
    let back = inverse(top(0x1700));
    let Some(g) = unit().generators.get_mut(coordinate.wrapping_sub(0x2000) as usize) else { return };
    match what {
        0x2500 => g.mode = v[0] as u32,
        0x2501 => g.object = v,
        0x2502 => g.eye = in_eye(&back, v),
        _ => {}
    }
}
//= void glTexGeni(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glTexGeni(coordinate: u32, what: u32, v: i32) {
    if later(move || x_glTexGeni(coordinate, what, v)) {
        return;
    }
    generator(coordinate, what, [v as f32; 4]);
}
//= void glTexGenf(i32, i32, float)
#[no_mangle]
pub extern "C" fn x_glTexGenf(coordinate: u32, what: u32, v: f32) {
    if later(move || x_glTexGenf(coordinate, what, v)) {
        return;
    }
    generator(coordinate, what, [v; 4]);
}
//= void glTexGenfv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glTexGenfv(coordinate: u32, what: u32, at: u32) {
    let at = keep(at, 128);
    if later(move || x_glTexGenfv(coordinate, what, at)) {
        return;
    }
    generator(coordinate, what, if what == 0x2500 { [read(at); 4] } else { floats(at) });
}

// ---- Textures ------------------------------------------------------------------------------------------

/// The kind of a target, of 1 for a line, a picture, a cube or a block, and the
/// face.
fn target(name: u32) -> Option<(usize, u32)> {
    match name {
        0x0de0 => Some((0, 0)),
        0x0de1 => Some((1, 0)),
        0x8513 => Some((2, 0)),
        0x8515..=0x851a => Some((2, name - 0x8515)),
        0x806f => Some((3, 0)),
        0x8c1a => Some((4, 0)),
        0x8c18 => Some((5, 0)),
        _ => None,
    }
}
/// The page's number for a kind.
const fn shape(kind: usize) -> u32 {
    [0, 0, 1, 2, 3, 3][kind]
}
/// The texture that is bound to a target, which it makes if it is new.
fn bound(kind: usize) -> &'static mut Texture {
    let name = unit().bound[kind];
    // Each kind has a texture 0 of its own.
    let key = if name == 0 { u32::MAX - kind as u32 } else { name };
    gl().textures.entry(key).or_insert_with(|| Texture { filter: (0x2702, 0x2601), wrap: (0x2901, 0x2901), deep: 0x2901, priority: 1.0, levels_used: LEVELS, anisotropy: 1, ..Default::default() })
}
//= void glGenTextures(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGenTextures(count: u32, to: u32) {
    let mut name = 1;
    for i in 0..count {
        while gl().textures.contains_key(&name) {
            name += 1;
        }
        write(to + 4 * i, name);
        let filter = (0x2702, 0x2601);
        gl().textures.insert(name, Texture { filter, wrap: (0x2901, 0x2901), deep: 0x2901, priority: 1.0, levels_used: LEVELS, anisotropy: 1, ..Default::default() });
    }
}
//= void glDeleteTextures(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glDeleteTextures(count: u32, names: u32) {
    for i in 0..count {
        let name: u32 = read(names + 4 * i);
        if name == 0 {
            continue;
        }
        if let Some(t) = gl().textures.remove(&name).filter(|t| t.id != 0) {
            command(op::FREE, &[t.id]);
        }
        set().units.iter_mut().flat_map(|u| &mut u.bound).filter(|b| **b == name).for_each(|b| *b = 0);
    }
}
//= void glBindTexture(i32, i32)
#[no_mangle]
pub extern "C" fn x_glBindTexture(name: u32, texture: u32) {
    if later(move || x_glBindTexture(name, texture)) {
        return;
    }
    if let Some((kind, _)) = target(name) {
        unit().bound[kind] = texture;
    }
}
//= i8 glIsTexture(i32)
#[no_mangle]
pub extern "C" fn x_glIsTexture(name: u32) -> i8 {
    gl().textures.contains_key(&name) as i8
}

fn parameter(name: u32, what: u32, v: [f32; 4]) {
    let Some((kind, _)) = target(name) else { return };
    let t = bound(kind);
    let whole = v[0] as u32;
    match what {
        0x2800 => t.filter.1 = whole,
        0x2801 => t.filter.0 = whole,
        0x2802 => t.wrap.0 = whole,
        0x2803 => t.wrap.1 = whole,
        0x8072 => t.deep = whole,
        0x1004 => t.border = packed(v),
        0x84fe => t.anisotropy = (v[0] as u32).clamp(1, 16),
        0x884b => t.depth_mode = whole,
        0x884c => t.compare.0 = whole,
        0x884d => t.compare.1 = whole,
        0x8501 => t.bias = v[0],
        0x8191 => t.automatic = whole != 0,
        0x8066 => t.priority = v[0].clamp(0.0, 1.0),
        0x813a..=0x813d => t.levels_used[(what - 0x813a) as usize] = v[0],
        _ => {}
    }
}
//= void glTexParameterf(i32, i32, float)
#[no_mangle]
pub extern "C" fn x_glTexParameterf(target: u32, what: u32, v: f32) {
    if later(move || x_glTexParameterf(target, what, v)) {
        return;
    }
    parameter(target, what, [v; 4]);
}
//= void glTexParameteri(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glTexParameteri(target: u32, what: u32, v: i32) {
    if later(move || x_glTexParameteri(target, what, v)) {
        return;
    }
    parameter(target, what, [v as f32; 4]);
}
//= void glTexParameterfv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glTexParameterfv(target: u32, what: u32, at: u32) {
    let at = keep(at, 128);
    if later(move || x_glTexParameterfv(target, what, at)) {
        return;
    }
    parameter(target, what, if what == 0x1004 { floats(at) } else { [read(at); 4] });
}
//= void glTexParameteriv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glTexParameteriv(target: u32, what: u32, at: u32) {
    let at = keep(at, 128);
    if later(move || x_glTexParameteriv(target, what, at)) {
        return;
    }
    let v = if what == 0x1004 { forms::parts::<i32, 4>(at) } else { [read::<i32>(at) as f32; 4] };
    parameter(target, what, v);
}
//= void glPrioritizeTextures(i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_glPrioritizeTextures(count: u32, names: u32, priorities: u32) {
    for i in 0..count {
        if let Some(t) = gl().textures.get_mut(&read(names + 4 * i)) {
            t.priority = read::<f32>(priorities + 4 * i).clamp(0.0, 1.0);
        }
    }
}

/// What a format of textures has: color and alpha.
fn has(format: u32) -> (bool, bool) {
    match format {
        1 | 3 | 0x1903 | 0x1907 | 0x1909 | 0x2a10 | 0x803f..=0x8042 | 0x804f..=0x8054 | 0x8229 | 0x822b | 0x822d..=0x8230 | 0x8815 | 0x881b | 0x8c3a | 0x8c3d | 0x8231..=0x823c | 0x8d71 | 0x8d77 | 0x8d7d | 0x8d83 | 0x8d89 | 0x8d8f | 0x83f0 | 0x84ea | 0x84ed | 0x8c40 | 0x8c41 | 0x8c46..=0x8c49 | 0x8c4c => (true, false),
        0x1906 | 0x803b..=0x803e | 0x84e9 => (false, true),
        _ => (true, true),
    }
}

/// Make the texture what its first level is, unless it is that already.
fn define(kind: usize, level: u32, asked: u32, format: u32, size: [u32; 3]) -> Option<&'static mut Texture> {
    let t = bound(kind);
    let [width, height, depth] = size;
    if level == 0 && (t.id == 0 || t.size != (width, height) || t.depth != depth || t.format != format || t.kind != shape(kind)) {
        if width == 0 || height == 0 || depth == 0 {
            // It is as if it were not there.
            t.there = 0;
            return None;
        }
        if width > LARGEST || height > LARGEST || depth > DEEPEST {
            wrong(INVALID_VALUE);
            return None;
        }
        if t.id == 0 {
            gl().next += 1;
            t.id = gl().next;
        }
        t.kind = shape(kind);
        (t.size, t.depth, t.format, t.there) = ((width, height), depth, format, 0);
        t.kept.clear();
        // Layers stay as many at all levels.
        t.levels = 32 - width.max(height).max(if kind >= 4 { 1 } else { depth }).leading_zeros();
        command(op::TEXTURE, &[t.id, t.kind, width, height, depth, t.levels, format, 0]);
    }
    if t.id == 0 || level >= t.levels || t.format != format {
        return None;
    }
    if level == 0 {
        t.asked = asked;
        (t.color, t.alpha) = has(asked);
        t.depths = format == DEPTH_F;
        t.srgb = (0x8c40..=0x8c4f).contains(&asked);
    }
    t.there |= 1 << level;
    Some(t)
}

/// Put pixels into a part of a level, which begins at `at`; the third of that is
/// the face of a cube.
fn upload(t: &Texture, level: u32, at: [u32; 3], size: [u32; 3], all: &[[u8; 4]]) {
    let [width, height, depth] = size;
    if all.is_empty() {
        return;
    }
    let mut w = Vec::with_capacity(9 + all.len());
    w.extend([t.id, level, at[0], at[1], at[2], width, height, depth, 4 * width]);
    w.extend(all.iter().map(|p| {
        let [r, g, b, a] = if t.color { *p } else { [255, 255, 255, p[3]] };
        u32::from_le_bytes([r, g, b, if t.alpha { a } else { 255 }])
    }));
    command(op::UPLOAD, &w);
    if t.automatic && level == 0 {
        command(op::MIPMAPS, &[t.id]);
    }
    crate::d3d9::flush_much();
}

/// Direct3D's format of one number, which textures of depths are kept in.
const DEPTH_F: u32 = 114;
fn of_depths(asked: u32) -> bool {
    matches!(asked, 0x1902 | 0x81a5..=0x81a7 | 0x84f9 | 0x88f0 | 0x8cac | 0x8cad)
}
/// Direct3D's formats of four floating numbers, of 16 and of 32 bits.
const RGBA16F: u32 = 113;
const RGBA32F: u32 = 116;
/// The page's formats of four whole numbers of 32 bits, without and with signs.
const UINTS: u32 = 0x7001;
const SINTS: u32 = 0x7002;
fn integers(format: u32) -> bool {
    matches!(format, UINTS | SINTS)
}
/// Whether a picture of a format is drawn to besides the ordinary one.
fn holds_numbers(format: u32) -> bool {
    floating(format) || integers(format)
}
fn floating(format: u32) -> bool {
    matches!(format, RGBA16F | RGBA32F)
}
/// What a texture or a renderbuffer of an internal format is kept as.
fn stored_as(asked: u32) -> u32 {
    match asked {
        _ if of_depths(asked) => DEPTH_F,
        0x8814 | 0x8815 | 0x822e | 0x8230 => RGBA32F,
        _ if integral(asked) => match asked {
            0x8232 | 0x8234 | 0x8236 | 0x8238 | 0x823a | 0x823c | 0x8d70 | 0x8d71 | 0x8d76 | 0x8d77 | 0x8d7c | 0x8d7d => UINTS,
            _ => SINTS,
        },
        0x881a | 0x881b | 0x822d | 0x822f | 0x8c3a | 0x8c3d => RGBA16F,
        _ => PLAIN,
    }
}
/// The internal formats of whole numbers.
fn integral(asked: u32) -> bool {
    matches!(asked, 0x8231..=0x823c | 0x8d70 | 0x8d71 | 0x8d76 | 0x8d77 | 0x8d7c | 0x8d7d | 0x8d82 | 0x8d83 | 0x8d88 | 0x8d89 | 0x8d8e | 0x8d8f)
}
/// As `upload`, of floating numbers.
fn upload_floats(t: &Texture, level: u32, at: [u32; 3], size: [u32; 3], from: u32, format: u32, kind: u32) {
    let [width, height, depth] = size;
    if from == 0 || width == 0 || height == 0 || depth == 0 {
        return;
    }
    // What the internal format does not have.
    let parts = match t.asked {
        0x822d | 0x822e | 0x8231..=0x8236 => 1,
        0x822f | 0x8230 | 0x8237..=0x823c => 2,
        _ => 4,
    };
    let half = t.format == RGBA16F;
    let mut w = vec![t.id, level, at[0], at[1], at[2], width, height, depth, if half { 8 } else { 16 } * width];
    for mut p in pixels::floats(from, size, format, kind, &gl().unpack) {
        if parts < 4 {
            p[parts..3].fill(0.0);
        }
        if !t.alpha {
            p[3] = 1.0;
        }
        if half {
            let h = p.map(|v| pixels::to_half(v) as u32);
            w.extend([h[0] | h[1] << 16, h[2] | h[3] << 16]);
        } else {
            w.extend(p.map(f32::to_bits));
        }
    }
    command(op::UPLOAD, &w);
    if t.automatic && level == 0 {
        command(op::MIPMAPS, &[t.id]);
    }
    crate::d3d9::flush_much();
}

/// As `upload`, of whole numbers.
fn upload_integers(t: &Texture, level: u32, at: [u32; 3], size: [u32; 3], from: u32, format: u32, kind: u32) {
    let [width, height, depth] = size;
    if from == 0 || width == 0 || height == 0 || depth == 0 {
        return;
    }
    let mut w = vec![t.id, level, at[0], at[1], at[2], width, height, depth, 16 * width];
    w.extend(pixels::integers(from, size, format, kind, &gl().unpack).into_iter().flatten());
    command(op::UPLOAD, &w);
    crate::d3d9::flush_much();
}

/// As `upload`, of depths.
fn upload_depths(t: &Texture, level: u32, at: [u32; 2], size: [u32; 3], from: u32, format: u32, kind: u32) {
    let [width, height, _] = size;
    if from == 0 || format != 0x1902 {
        return;
    }
    let mut w = vec![t.id, level, at[0], at[1], 0, width, height, 1, 4 * width];
    w.extend(pixels::plain(from, width, height, format, kind, &gl().unpack, true).into_iter().map(|v| (v as f32).clamp(0.0, 1.0).to_bits()));
    command(op::UPLOAD, &w);
    crate::d3d9::flush_much();
}

/// Textures that are not compressed are kept as red, green, blue and alpha.
const PLAIN: u32 = 32;
/// The most that a texture of three dimensions has of the third.
const DEEPEST: u32 = 512;

/// All that defines a level comes here. `border` texels are around it, which
/// are left out.
fn image(name: u32, level: u32, asked: u32, mut size: [u32; 3], border: u32, format: u32, kind: u32, from: u32) {
    let Some((shape, face)) = target(name) else {
        // A proxy is only asked for whether there is room.
        if !(0x8063..=0x8070).contains(&name) && name != 0x851b {
            wrong(INVALID_ENUM);
        }
        return;
    };
    // The rows of an array of one dimension are its layers.
    if shape == 5 {
        (size[1], size[2]) = (1, size[1]);
    }
    let g = gl();
    let unpack = g.unpack;
    if border != 0 {
        g.unpack.around(size, border, [true, shape != 0, shape == 3]);
        (0..3).filter(|i| [true, shape != 0, shape == 3][*i]).for_each(|i| size[i] = size[i].saturating_sub(2 * border));
    }
    if let Some(t) = define(shape, level, asked, stored_as(asked), size) {
        if t.automatic {
            t.there = !0;
        }
        if t.depths {
            upload_depths(t, level, [0, 0], size, from, format, kind);
        } else if floating(t.format) {
            upload_floats(t, level, [0, 0, face], size, from, format, kind);
        } else if integers(t.format) {
            upload_integers(t, level, [0, 0, face], size, from, format, kind);
        } else if from != 0 {
            upload(t, level, [0, 0, face], size, &pixels::image(from, size, format, kind, &g.unpack));
        }
    }
    g.unpack = unpack;
}
fn part(name: u32, level: u32, mut at: [u32; 3], mut size: [u32; 3], format: u32, kind: u32, from: u32) {
    let Some((shape, face)) = target(name) else { return wrong(INVALID_ENUM) };
    if shape == 5 {
        (at[1], at[2], size[1], size[2]) = (0, at[1], 1, size[1]);
    }
    let t = bound(shape);
    let mut most = [t.size.0, t.size.1, if shape == 3 { t.depth } else { 1 }].map(|v| (v >> level.min(31)).max(1));
    if shape >= 4 {
        most[2] = t.depth;
    }
    if t.id == 0 || !(t.format == PLAIN || holds_numbers(t.format) || t.depths) || level >= t.levels {
        return wrong(INVALID_OPERATION);
    }
    if (0..3).any(|i| at[i].saturating_add(size[i]) > most[i]) {
        return wrong(INVALID_VALUE);
    }
    let at = if shape >= 3 { at } else { [at[0], at[1], face] };
    if t.depths {
        return upload_depths(t, level, [at[0], at[1]], size, from, format, kind);
    }
    if floating(t.format) {
        return upload_floats(t, level, at, size, from, format, kind);
    }
    if integers(t.format) {
        return upload_integers(t, level, at, size, from, format, kind);
    }
    upload(t, level, at, size, &pixels::image(from, size, format, kind, &gl().unpack));
}

//= void glTexImage3D|glTexImage3DEXT(i32, i32, i32, i32, i32, i32, i32, i32, i32, ptr) = x_glTexImage3D
#[no_mangle]
pub extern "C" fn x_glTexImage3D(
    name: u32,
    level: u32,
    asked: u32,
    width: u32,
    height: u32,
    depth: u32,
    border: u32,
    format: u32,
    kind: u32,
    from: u32,
) {
    let (from, unpack) = pixels::keep_image(from, [width, height, depth], format, kind);
    let call = move || pixels::with(unpack, || image(name, level, asked, [width, height, depth], border, format, kind, from));
    if !later(call) {
        call();
    }
}
//= void glTexImage2D(i32, i32, i32, i32, i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glTexImage2D(
    name: u32,
    level: u32,
    asked: u32,
    width: u32,
    height: u32,
    border: u32,
    format: u32,
    kind: u32,
    from: u32,
) {
    x_glTexImage3D(name, level, asked, width, height, 1, border, format, kind, from);
}
//= void glTexImage1D(i32, i32, i32, i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glTexImage1D(t: u32, level: u32, asked: u32, width: u32, border: u32, format: u32, kind: u32, from: u32) {
    x_glTexImage3D(t, level, asked, width, 1, 1, border, format, kind, from);
}
//= void glTexSubImage3D|glTexSubImage3DEXT(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, ptr) = x_glTexSubImage3D
#[no_mangle]
pub extern "C" fn x_glTexSubImage3D(
    name: u32,
    level: u32,
    x: u32,
    y: u32,
    z: u32,
    width: u32,
    height: u32,
    depth: u32,
    format: u32,
    kind: u32,
    from: u32,
) {
    let (from, unpack) = pixels::keep_image(from, [width, height, depth], format, kind);
    let call = move || pixels::with(unpack, || part(name, level, [x, y, z], [width, height, depth], format, kind, from));
    if !later(call) {
        call();
    }
}
//= void glTexSubImage2D(i32, i32, i32, i32, i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glTexSubImage2D(
    name: u32,
    level: u32,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    format: u32,
    kind: u32,
    from: u32,
) {
    x_glTexSubImage3D(name, level, x, y, 0, width, height, 1, format, kind, from);
}
//= void glTexSubImage1D(i32, i32, i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glTexSubImage1D(t: u32, level: u32, x: u32, width: u32, format: u32, kind: u32, from: u32) {
    x_glTexSubImage3D(t, level, x, 0, 0, width, 1, 1, format, kind, from);
}

/// Direct3D's name of a compressed format, and the bytes of its blocks.
fn blocks(format: u32) -> Option<(u32, u32)> {
    match format {
        0x8c4c | 0x8c4d => Some((u32::from_le_bytes(*b"DXT1"), 8)),
        0x8c4e => Some((u32::from_le_bytes(*b"DXT3"), 16)),
        0x8c4f => Some((u32::from_le_bytes(*b"DXT5"), 16)),
        0x83f0 | 0x83f1 => Some((u32::from_le_bytes(*b"DXT1"), 8)),
        0x83f2 => Some((u32::from_le_bytes(*b"DXT3"), 16)),
        0x83f3 => Some((u32::from_le_bytes(*b"DXT5"), 16)),
        _ => None,
    }
}
fn upload_blocks(t: &mut Texture, face: u32, level: u32, at: (u32, u32), size: (u32, u32), length: u32, from: u32) {
    let Some((_, block)) = blocks(t.asked) else { return };
    let row = size.0.div_ceil(4) * block;
    let whole = row * size.1.div_ceil(4);
    if from == 0 {
        return;
    }
    if length != whole {
        return wrong(INVALID_VALUE);
    }
    // The page keeps blocks as they are only if the first level is of whole ones.
    if (t.size.0 | t.size.1) % 4 != 0 && at == (0, 0) {
        t.kept.insert((level, face), bytes(from, whole).to_vec());
    }
    let mut w = vec![t.id, level, at.0, at.1, face, size.0, size.1, 1, row];
    crate::d3d8::append(&mut w, from, whole);
    command(op::UPLOAD, &w);
    crate::d3d9::flush_much();
}
//= void glCompressedTexImage2D|glCompressedTexImage2DARB(i32, i32, i32, i32, i32, i32, i32, ptr) = x_glCompressedTexImage2D
#[no_mangle]
pub extern "C" fn x_glCompressedTexImage2D(
    name: u32,
    level: u32,
    asked: u32,
    width: u32,
    height: u32,
    border: u32,
    size: u32,
    from: u32,
) {
    let from = keep(buffers::unpacked(from), size);
    if later(move || x_glCompressedTexImage2D(name, level, asked, width, height, border, size, from)) {
        return;
    }
    let (Some((shape, face)), Some((format, _))) = (target(name), blocks(asked)) else { return wrong(INVALID_ENUM) };
    if !matches!(shape, 1 | 2) {
        return wrong(INVALID_ENUM);
    }
    if border != 0 {
        return wrong(INVALID_VALUE);
    }
    if let Some(t) = define(shape, level, asked, format, [width, height, 1]) {
        upload_blocks(t, face, level, (0, 0), (width, height), size, from);
    }
}
//= void glCompressedTexSubImage2D|glCompressedTexSubImage2DARB(i32, i32, i32, i32, i32, i32, i32, i32, ptr) = x_glCompressedTexSubImage2D
#[no_mangle]
pub extern "C" fn x_glCompressedTexSubImage2D(
    name: u32,
    level: u32,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    format: u32,
    size: u32,
    from: u32,
) {
    let from = keep(buffers::unpacked(from), size);
    if later(move || x_glCompressedTexSubImage2D(name, level, x, y, width, height, format, size, from)) {
        return;
    }
    let Some((shape, face)) = target(name) else { return wrong(INVALID_ENUM) };
    let t = bound(shape);
    if t.id == 0 || level >= t.levels || blocks(t.asked).is_none() || (x | y) % 4 != 0 {
        return wrong(INVALID_OPERATION);
    }
    upload_blocks(t, face, level, (x, y), (width, height), size, from);
}
// Blocks are of pictures only: S3TC has none for lines and for three
// dimensions, which OpenGL says so.
//= void glCompressedTexImage1D|glCompressedTexImage1DARB(i32, i32, i32, i32, i32, i32, ptr) = x_glCompressedTexImage1D
#[no_mangle]
pub extern "C" fn x_glCompressedTexImage1D(_t: u32, _l: u32, _format: u32, _w: u32, _b: u32, _size: u32, _from: u32) {
    wrong(INVALID_ENUM);
}
//= void glCompressedTexImage3D|glCompressedTexImage3DARB(i32, i32, i32, i32, i32, i32, i32, i32, ptr) = x_glCompressedTexImage3D
#[no_mangle]
pub extern "C" fn x_glCompressedTexImage3D(_t: u32, _l: u32, _f: u32, _w: u32, _h: u32, _d: u32, _b: u32, _s: u32, _from: u32) {
    wrong(INVALID_ENUM);
}
//= void glCompressedTexSubImage1D|glCompressedTexSubImage1DARB(i32, i32, i32, i32, i32, i32, ptr) = x_glCompressedTexSubImage1D
#[no_mangle]
pub extern "C" fn x_glCompressedTexSubImage1D(_t: u32, _l: u32, _x: u32, _w: u32, _f: u32, _s: u32, _from: u32) {
    wrong(INVALID_ENUM);
}
//= void glCompressedTexSubImage3D|glCompressedTexSubImage3DARB(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, ptr) = x_glCompressedTexSubImage3D
#[no_mangle]
pub extern "C" fn x_glCompressedTexSubImage3D(
    _t: u32,
    _l: u32,
    _x: u32,
    _y: u32,
    _z: u32,
    _w: u32,
    _h: u32,
    _d: u32,
    _f: u32,
    _s: u32,
    _from: u32,
) {
    wrong(INVALID_ENUM);
}
//= void glCopyTexSubImage2D(i32, i32, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glCopyTexSubImage2D(name: u32, level: u32, to_x: u32, to_y: u32, x: i32, y: i32, width: i32, height: i32) {
    if later(move || x_glCopyTexSubImage2D(name, level, to_x, to_y, x, y, width, height)) {
        return;
    }
    let Some((shape, face)) = target(name) else { return };
    let t = bound(shape);
    let read = framebuffers::reading();
    let (wide, high) = (read.size.0 as i32, read.size.1 as i32);
    // What is outside of the picture is left alone.
    let (left, right) = (x.max(0), (x + width).min(wide));
    let (low, up) = (y.max(0), (y + height).min(high));
    if t.id == 0 || !(t.format == PLAIN || holds_numbers(t.format) || t.depths) || left >= right || low >= up {
        return;
    }
    let (to_x, to_y) = (to_x + (left - x) as u32, to_y + (low - y) as u32);
    // Their first row is the lowest.
    let from = if read.flipped { [left, low, right, up] } else { [left, high - low, right, high - up] }.map(|v| v as u32);
    let part = level | face << 8;
    let source = if t.depths { read.depth } else { read.color };
    let mut w = vec![source.0, source.1];
    w.extend(from);
    w.extend([t.id, part, to_x, to_y, to_x + (right - left) as u32, to_y + (up - low) as u32, 0]);
    command(op::STRETCH, &w);
    if t.automatic && level == 0 {
        command(op::MIPMAPS, &[t.id]);
    }
}
//= void glCopyTexImage2D(i32, i32, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glCopyTexImage2D(name: u32, level: u32, asked: u32, x: i32, y: i32, width: u32, height: u32, border: u32) {
    if later(move || x_glCopyTexImage2D(name, level, asked, x, y, width, height, border)) {
        return;
    }
    if border > 1 {
        return wrong(INVALID_VALUE);
    }
    let Some((shape, _)) = target(name) else { return };
    if define(shape, level, asked, stored_as(asked), [width, height, 1]).is_some() {
        x_glCopyTexSubImage2D(name, level, 0, 0, x, y, width as i32, height as i32);
    }
}
//= void glCopyTexImage1D(i32, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glCopyTexImage1D(name: u32, level: u32, asked: u32, x: i32, y: i32, width: u32, border: u32) {
    x_glCopyTexImage2D(name, level, asked, x, y, width, 1, border);
}
//= void glCopyTexSubImage1D(i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glCopyTexSubImage1D(name: u32, level: u32, to: u32, x: i32, y: i32, width: i32) {
    x_glCopyTexSubImage2D(name, level, to, 0, x, y, width, 1);
}
//= void glCopyTexSubImage3D|glCopyTexSubImage3DEXT(i32, i32, i32, i32, i32, i32, i32, i32, i32) = x_glCopyTexSubImage3D
#[no_mangle]
pub extern "C" fn x_glCopyTexSubImage3D(
    name: u32,
    level: u32,
    to_x: u32,
    to_y: u32,
    to_z: u32,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) {
    if later(move || x_glCopyTexSubImage3D(name, level, to_x, to_y, to_z, x, y, width, height)) {
        return;
    }
    // The page cannot draw to one of these.
    let t = bound(3);
    if name == 0x806f && t.id != 0 && level < t.levels {
        let all = pixels::drawn(x, y, width, height);
        upload(t, level, [to_x, to_y, to_z], [width, height, 1], &all);
    } else {
        wrong(INVALID_OPERATION);
    }
}
//= void glGetTexLevelParameteriv(i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetTexLevelParameteriv(name: u32, level: u32, what: u32, to: u32) {
    let Some((kind, _)) = target(name) else { return write(to, 0u32) };
    let t = bound(kind);
    let there = t.there >> level.min(31) & 1 != 0;
    let packed = blocks(t.asked);
    let value = match what {
        _ if !there => 0,
        0x1000 => (t.size.0 >> level).max(1),
        0x1001 => (t.size.1 >> level).max(1),
        0x1003 => t.asked,
        0x8071 => (t.depth >> if kind == 3 { level } else { 0 }).max(1),
        0x805c..=0x805e if t.color && !t.depths => 8,
        0x805f if t.alpha => 8,
        0x884a if t.depths => 24,
        0x86a1 => packed.is_some() as u32,
        0x86a0 => packed.map_or(0, |(_, b)| (t.size.0 >> level).max(1).div_ceil(4) * (t.size.1 >> level).max(1).div_ceil(4) * b),
        _ => 0,
    };
    write(to, value);
}

// ---- Vertices ----------------------------------------------------------------------------------------------

fn client(what: u32, on: bool) {
    let g = gl();
    match what {
        0x8074 => g.position.on = on,
        0x8075 => g.normal.on = on,
        0x8076 => g.color.on = on,
        0x845e => g.second.on = on,
        0x8457 => g.fog.on = on,
        0x8077 => g.indices.on = on,
        0x8079 => g.edge.on = on,
        0x8078 => g.uv[g.client].on = on,
        _ => buffers::client(what, on),
    }
}
//= void glEnableClientState(i32)
#[no_mangle]
pub extern "C" fn x_glEnableClientState(what: u32) {
    client(what, true);
}
//= void glDisableClientState(i32)
#[no_mangle]
pub extern "C" fn x_glDisableClientState(what: u32) {
    client(what, false);
}

/// The bytes of one number of a type.
fn width(kind: u32) -> u32 {
    match kind {
        0x1400 | 0x1401 => 1,
        0x1402 | 0x1403 => 2,
        0x140a => 8,
        0x140b => 2,
        _ => 4,
    }
}
fn array(a: &mut Array, size: u32, kind: u32, stride: u32, at: u32) {
    let stride = if stride == 0 { size * width(kind) } else { stride };
    *a = Array { on: a.on, size, kind, stride, at, buffer: buffers::bound(), part: false, whole: false };
}
/// An array with where it is in memory.
fn there(a: &Array) -> Array {
    Array { at: buffers::place(a.buffer, a.at), ..*a }
}
//= void glVertexPointer(i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glVertexPointer(size: u32, kind: u32, stride: u32, at: u32) {
    array(&mut gl().position, size, kind, stride, at);
}
//= void glColorPointer(i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glColorPointer(size: u32, kind: u32, stride: u32, at: u32) {
    array(&mut gl().color, size, kind, stride, at);
}
//= void glTexCoordPointer(i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glTexCoordPointer(size: u32, kind: u32, stride: u32, at: u32) {
    let g = gl();
    array(&mut g.uv[g.client], size, kind, stride, at);
}
//= void glNormalPointer(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glNormalPointer(kind: u32, stride: u32, at: u32) {
    array(&mut gl().normal, 3, kind, stride, at);
}

//= void glEdgeFlagPointer(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glEdgeFlagPointer(stride: u32, at: u32) {
    array(&mut gl().edge, 1, 0x1401, stride, at);
}
//= void glIndexPointer(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glIndexPointer(kind: u32, stride: u32, at: u32) {
    array(&mut gl().indices, 1, kind, stride, at);
}

/// Up to four numbers of vertex `i`; whole ones are parts of 1 if `part`.
fn numbers(a: &Array, i: u32, part: bool) -> [f32; 4] {
    let at = a.at.wrapping_add(i.wrapping_mul(a.stride));
    if a.whole {
        // The bits of each, in the places of floating numbers.
        let mut out = [0, 0, 0, 1_u32];
        for (k, v) in out.iter_mut().enumerate().take(a.size as usize) {
            let p = at + k as u32 * width(a.kind);
            *v = match a.kind {
                0x1400 => read::<i8>(p) as u32,
                0x1401 => read::<u8>(p) as u32,
                0x1402 => read::<i16>(p) as u32,
                0x1403 => read::<u16>(p) as u32,
                _ => read::<u32>(p),
            };
        }
        return out.map(f32::from_bits);
    }
    let mut out = [0.0, 0.0, 0.0, 1.0];
    let scale = |v: f64, most: f64| (if part { v / most } else { v }) as f32;
    for (k, v) in out.iter_mut().enumerate().take(a.size as usize) {
        let p = at + k as u32 * width(a.kind);
        *v = match a.kind {
            0x1406 => read(p),
            0x1400 => scale(read::<i8>(p) as f64, 127.0),
            0x1401 => scale(read::<u8>(p) as f64, 255.0),
            0x1402 => scale(read::<i16>(p) as f64, 32767.0),
            0x1403 => scale(read::<u16>(p) as f64, 65535.0),
            0x1404 => scale(read::<i32>(p) as f64, 2147483647.0),
            0x1405 => scale(read::<u32>(p) as f64, 4294967295.0),
            0x140a => read::<f64>(p) as f32,
            0x140b => pixels::half(read::<u16>(p)),
            _ => 0.0,
        };
    }
    out
}

/// The vertices `first..first + count` of the program's arrays.
fn fetch(first: u32, count: u32) -> Vec<Vertex> {
    let g = gl();
    let mut out = vec![g.now; count as usize];
    let each = first..first + count;
    let a = there(&g.edge);
    if a.on {
        out.iter_mut().zip(each.clone()).for_each(|(v, i)| v.edge = read::<u8>(a.at.wrapping_add(i.wrapping_mul(a.stride))) != 0);
    }
    if program::vertex_on() {
        // The program reads what it needs by itself.
        let from = program::rows(first, count);
        out.iter_mut().enumerate().for_each(|(i, v)| v.row = from + i as u32);
        return out;
    }
    let a = there(program::positions());
    if a.size == 3 && a.kind == 0x1406 {
        out.iter_mut().zip(each.clone()).for_each(|(v, i)| v.position = read(a.at.wrapping_add(i.wrapping_mul(a.stride))));
    } else {
        for (v, i) in out.iter_mut().zip(each.clone()) {
            let [x, y, z, w] = numbers(&a, i, false);
            (v.position, v.w) = (if w == 0.0 { [x, y, z] } else { [x / w, y / w, z / w] }, w);
        }
    }
    let a = there(&g.color);
    if a.on && a.size == 4 && a.kind == 0x1401 {
        for (v, i) in out.iter_mut().zip(each.clone()) {
            let c: u32 = read(a.at.wrapping_add(i.wrapping_mul(a.stride)));
            v.color = c & 0xff00_ff00 | c >> 16 & 255 | (c & 255) << 16;
        }
    } else if a.on {
        out.iter_mut().zip(each.clone()).for_each(|(v, i)| v.color = packed(numbers(&a, i, true)));
    }
    let a = there(&g.second);
    if a.on {
        // Its alpha is not added.
        out.iter_mut().zip(each.clone()).for_each(|(v, i)| v.second = packed(numbers(&a, i, true)) & 0xff_ffff);
    }
    let a = there(&g.fog);
    if a.on {
        out.iter_mut().zip(each.clone()).for_each(|(v, i)| v.fog = numbers(&a, i, false)[0]);
    }
    let a = there(&g.normal);
    if a.on {
        for (v, i) in out.iter_mut().zip(each.clone()) {
            let [x, y, z, _] = numbers(&a, i, true);
            v.normal = [x, y, z];
        }
    }
    for (n, a) in g.uv.iter().map(there).enumerate().filter(|(_, a)| a.on) {
        if a.size == 2 && a.kind == 0x1406 {
            for (v, i) in out.iter_mut().zip(each.clone()) {
                let [s, t]: [f32; 2] = read(a.at.wrapping_add(i.wrapping_mul(a.stride)));
                v.uv[n] = [s, t, 0.0, 1.0];
            }
        } else {
            out.iter_mut().zip(each.clone()).for_each(|(v, i)| v.uv[n] = numbers(&a, i, false));
        }
    }
    out
}

/// Draw the primitives of a mode from vertices in this order: as points, lines
/// or triangles, which are all that the page draws.
fn shapes(mut mode: u32, mut vertices: Vec<Vertex>, order: &[u32]) {
    if mode > 9 {
        return wrong(INVALID_ENUM);
    }
    if program::broken() {
        return wrong(INVALID_OPERATION);
    }
    if !framebuffers::complete() {
        return wrong(framebuffers::INVALID);
    }
    feedback::capture(mode, &vertices, order);
    if feedback::skipping() {
        return;
    }
    let (rounded, mut order) = (std::cell::OnceCell::new(), order);
    if let Some((more, list)) = patches::round(mode, &vertices, order) {
        (mode, vertices, order) = (4, more, rounded.get_or_init(|| list));
    }
    let n = order.len();
    let s = set();
    let programmed = program::vertex_on();
    let on = |what: u32| s.on.contains(&what);
    // Where a program puts lines is not known here, so that it has thin ones.
    let stroked = !programmed && (mode != 0 && (mode < 4 || s.polygon == 0x1b01)) && (s.line.0.round() > 1.0 || on(0xb24));
    // What the page cannot do of the lights is done here.
    let shines = s.materials[0][8..11].iter().any(|v| *v > 0.0) && (!units().is_empty() || program::pixels_on());
    let by_hand = on(0xb50)
        && !programmed
        && (s.model.0 || (s.model.1 && mode > 3) || (shines && !s.model.2) || stroked || (mode > 3 && s.polygon != 0x1b02) || !choose::drawing());
    if by_hand {
        gl().unlit = vertices.iter().map(|v| v.color).collect();
        // Those that are not drawn cost nothing.
        let mut used = vec![false; vertices.len()];
        order.iter().for_each(|i| used[*i as usize] = true);
        let back = normals();
        for (v, _) in vertices.iter_mut().zip(used).filter(|(_, used)| *used) {
            let [first, second] = choose::lit(v, 0, &back);
            *v = Vertex { color: packed(first), second: packed(second), ..*v };
        }
    }
    gl().lit = by_hand;
    primitives(mode, vertices, order, n, stroked);
    gl().lit = false;
}
fn primitives(mode: u32, mut vertices: Vec<Vertex>, order: &[u32], n: usize, stroked: bool) {
    let s = set();
    // Lines, with whether their pattern begins anew.
    let mut lines: Vec<(u32, u32, bool)> = Vec::new();
    let two_sided = gl().lit && s.model.1 && mode > 3;
    if mode > 3 && s.polygon == 0x1b02 && !s.flat && !two_sided {
        let mut out = Vec::with_capacity(3 * n);
        match mode {
            4 => out.extend(&order[..n - n % 3]),
            5 => out.extend((2..n).flat_map(|i| if i % 2 == 0 { [i - 2, i - 1, i] } else { [i - 1, i - 2, i] }).map(|i| order[i])),
            7 => out.extend((0..n / 4).flat_map(|q| [0, 1, 2, 0, 2, 3].map(|k| order[4 * q + k]))),
            8 => out.extend((1..n / 2).flat_map(|q| [0, 1, 3, 0, 3, 2].map(|k| order[2 * q - 2 + k]))),
            _ => out.extend((2..n).flat_map(|i| [0, i - 1, i].map(|k| order[k]))),
        }
        return draw(4, vertices, out);
    }
    match mode {
        0 => return draw(1, vertices, order.to_vec()),
        1 => lines.extend(order.chunks_exact(2).map(|l| (l[0], l[1], true))),
        2 | 3 => {
            lines.extend(order.windows(2).enumerate().map(|(i, l)| (l[0], l[1], i == 0)));
            if mode == 2 && n > 1 {
                lines.push((order[n - 1], order[0], false));
            }
        }
        _ => {}
    }
    // Corners of each polygon, which of them has the color if there is only
    // one, and whether its edges have flags.
    let mut polygons: Vec<(Vec<u32>, usize, bool)> = Vec::new();
    let at = |all: &[usize]| all.iter().map(|i| order[*i]).collect::<Vec<u32>>();
    match mode {
        4 => polygons.extend(order.chunks_exact(3).map(|c| (c.to_vec(), 2, true))),
        5 => polygons.extend((2..n).map(|i| (at(&if i % 2 == 0 { [i - 2, i - 1, i] } else { [i - 1, i - 2, i] }), 2, false))),
        6 => polygons.extend((2..n).map(|i| (at(&[0, i - 1, i]), 2, false))),
        7 => polygons.extend(order.chunks_exact(4).map(|c| (c.to_vec(), 3, true))),
        8 => polygons.extend((1..n / 2).map(|q| (at(&[2 * q - 2, 2 * q - 1, 2 * q + 1, 2 * q]), 2, false))),
        9 if n > 2 => polygons.push((order.to_vec(), 0, true)),
        _ => {}
    }
    if two_sided {
        // The other side's light is that of its own material.
        let (own, back) = (vertices.clone(), normals());
        for (corners, ..) in &mut polygons {
            if choose::front(corners.iter().map(|c| own[*c as usize].position)) {
                continue;
            }
            for c in corners {
                let mut v = own[*c as usize];
                v.color = gl().unlit.get(*c as usize).copied().unwrap_or(v.color);
                let [first, second] = choose::lit(&v, 1, &back);
                *c = vertices.len() as u32;
                vertices.push(Vertex { color: packed(first), second: packed(second), ..v });
            }
        }
    }
    let mut out = Vec::new();
    if mode > 3 && s.polygon == 0x1b02 {
        for (corners, last, _) in &polygons {
            let from = if s.flat { *last } else { 0 };
            let at = |i: usize| corners[(from + i) % corners.len()];
            out.extend((2..corners.len()).flat_map(|i| [at(0), at(i - 1), at(i)]));
        }
        return draw(4, vertices, out);
    }
    // Their edges or corners, if the side that is seen is not left out.
    let culled = s.on.contains(&0xb44) && !program::vertex_on();
    for (corners, last, flags) in &polygons {
        if culled && !choose::seen(corners.iter().map(|c| vertices[*c as usize].position)) {
            continue;
        }
        let provoking = vertices[corners[*last] as usize];
        let mut fresh = true;
        for (i, c) in corners.iter().enumerate() {
            if *flags && !vertices[*c as usize].edge {
                continue;
            }
            let mut ends = [*c, corners[(i + 1) % corners.len()]];
            if s.flat {
                for end in &mut ends {
                    vertices.push(Vertex { color: provoking.color, second: provoking.second, ..vertices[*end as usize] });
                    *end = vertices.len() as u32 - 1;
                }
            }
            if s.polygon == 0x1b01 {
                lines.push((ends[0], ends[1], std::mem::take(&mut fresh)));
            } else {
                out.push(ends[0]);
            }
        }
    }
    if mode > 3 && s.polygon == 0x1b00 {
        return draw(1, vertices, out);
    }
    if stroked && choose::drawing() {
        return strokes(&vertices, &lines);
    }
    // The color of a flat line is that of its end, here that of its beginning.
    out.extend(lines.iter().flat_map(|l| if s.flat && mode < 4 { [l.1, l.0] } else { [l.0, l.1] }));
    draw(2, vertices, out);
}

/// Lines that are wide or have a pattern, as rectangles of the window: they go
/// over the pixels of the longer way, each as many across as the line is wide.
fn strokes(vertices: &[Vertex], lines: &[(u32, u32, bool)]) {
    let g = gl();
    let (width, factor, pattern) = g.settings.line;
    let width = width.round().clamp(1.0, 64.0);
    let pattern = if g.settings.on.contains(&0xb24) { pattern } else { !0 };
    let back = inverse(&product(top(0x1701), top(0x1700)));
    let [_, _, wide, high] = g.settings.viewport.map(|v| v as f32);
    let (mut out, mut order, mut passed) = (Vec::new(), Vec::new(), 0u32);
    for &(a, b, fresh) in lines {
        let (mut a, mut b) = (vertices[a as usize], vertices[b as usize]);
        if g.settings.flat {
            (a.color, a.second) = (b.color, b.second);
        }
        let place = |v: &Vertex| choose::clip([v.position[0], v.position[1], v.position[2], 1.0]);
        // Nothing behind the eye has a place in the window.
        let near = |v: &Vertex| {
            let p = place(v);
            p[2] + p[3]
        };
        let (from, to) = (near(&a), near(&b));
        if from <= 0.0 && to <= 0.0 {
            continue;
        }
        if from < 0.0 {
            a = between(&a, &b, from / (from - to) * 1.0001);
        } else if to < 0.0 {
            b = between(&b, &a, to / (to - from) * 1.0001);
        }
        let ends = [place(&a), place(&b)];
        let [p, q] = ends.map(choose::window);
        let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
        let length = dx.abs().max(dy.abs());
        let aside = if dx.abs() >= dy.abs() { [0.0, width / 2.0] } else { [width / 2.0, 0.0] };
        if fresh {
            passed = 0;
        }
        let count = length.round() as u32;
        let shown = |i: u32| pattern >> ((passed + i) / factor % 16) & 1 != 0;
        let mut i = 0;
        while i < count {
            let first = i;
            while i < count && shown(i) == shown(first) {
                i += 1;
            }
            if !shown(first) {
                continue;
            }
            let corner = |by: f32, side: f32| {
                // How far that is between the ends, which may be nearer or further.
                let by = by * ends[0][3] / (ends[1][3] + by * (ends[0][3] - ends[1][3]));
                let mut v = between(&a, &b, by);
                let mut c: [f32; 4] = std::array::from_fn(|k| ends[0][k] + (ends[1][k] - ends[0][k]) * by);
                // The first pixel is the line's, the last is not, and what is
                // between two rows or columns is of the lower one.
                let behind = [0.02 * dx / length + 0.004, 0.02 * dy / length + 0.004];
                c[0] += (side * aside[0] - behind[0]) * 2.0 / wide * c[3];
                c[1] += (side * aside[1] - behind[1]) * 2.0 / high * c[3];
                let [x, y, z, w] = turn(&back, c);
                (v.position, v.w) = ([x / w, y / w, z / w], 1.0);
                v
            };
            let (start, end) = (first as f32 / count as f32, i as f32 / count as f32);
            let n = out.len() as u32;
            out.extend([corner(start, -1.0), corner(end, -1.0), corner(end, 1.0), corner(start, 1.0)]);
            order.extend([0, 1, 2, 0, 2, 3].map(|k| n + k));
        }
        passed = passed.wrapping_add(count);
    }
    // They are no polygons, though they are drawn as such.
    let had: Vec<u32> = [0xb44, 0xb42, 0x8037].into_iter().filter(|what| set().on.remove(what)).collect();
    draw(4, out, order);
    set().on.extend(had);
}
fn between(a: &Vertex, b: &Vertex, by: f32) -> Vertex {
    let mix = |a: f32, b: f32| a + (b - a) * by;
    let color = |a: u32, b: u32| {
        [0, 8, 16, 24].iter().map(|shift| (mix((a >> shift & 255) as f32, (b >> shift & 255) as f32).round() as u32) << shift).sum()
    };
    Vertex {
        position: std::array::from_fn(|i| mix(a.position[i], b.position[i])),
        w: 1.0,
        row: 0,
        normal: std::array::from_fn(|i| mix(a.normal[i], b.normal[i])),
        color: color(a.color, b.color),
        uv: std::array::from_fn(|u| std::array::from_fn(|i| mix(a.uv[u][i], b.uv[u][i]))),
        edge: true,
        second: color(a.second, b.second),
        fog: mix(a.fog, b.fog),
    }
}

fn index(kind: u32, at: u32, i: u32) -> u32 {
    match kind {
        0x1401 => read::<u8>(at + i) as u32,
        0x1403 => read::<u16>(at + 2 * i) as u32,
        _ => read(at + 4 * i),
    }
}

//= void glDrawElements(i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glDrawElements(mode: u32, count: u32, kind: u32, at: u32) {
    elements(mode, count, kind, buffers::elements_at(at));
}
fn elements(mode: u32, count: u32, kind: u32, at: u32) {
    let (mut low, mut high) = (u32::MAX, 0);
    for i in 0..count {
        let v = index(kind, at, i);
        (low, high) = (low.min(v), high.max(v));
    }
    if low > high || !program::positions().on {
        return;
    }
    let order: Vec<u32> = (0..count).map(|i| index(kind, at, i)).collect();
    if lists::building() {
        return lists::elements(mode, &order);
    }
    shapes(mode, fetch(low, high - low + 1), &order.iter().map(|i| i - low).collect::<Vec<_>>());
}
//= void glDrawRangeElements|glDrawRangeElementsEXT(i32, i32, i32, i32, i32, ptr) = x_glDrawRangeElements
#[no_mangle]
pub extern "C" fn x_glDrawRangeElements(mode: u32, _low: u32, _high: u32, count: u32, kind: u32, at: u32) {
    x_glDrawElements(mode, count, kind, at);
}
//= void glDrawArrays(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glDrawArrays(mode: u32, first: u32, count: u32) {
    if program::positions().on && count != 0 {
        let order: Vec<u32> = (0..count).collect();
        if lists::building() {
            return lists::elements(mode, &order.iter().map(|i| i + first).collect::<Vec<_>>());
        }
        shapes(mode, fetch(first, count), &order);
    }
}

//= void glBegin(i32)
#[no_mangle]
pub extern "C" fn x_glBegin(mode: u32) {
    if later(move || x_glBegin(mode)) {
        return;
    }
    if mode > 9 {
        return wrong(INVALID_ENUM);
    }
    if program::broken() {
        return wrong(INVALID_OPERATION);
    }
    let g = gl();
    g.begun = Some(mode);
    g.vertices.clear();
    program::begin();
}
//= void glEnd()
#[no_mangle]
pub extern "C" fn x_glEnd() {
    if later(move || x_glEnd()) {
        return;
    }
    let g = gl();
    let Some(mode) = g.begun.take() else { return };
    let vertices = std::mem::take(&mut g.vertices);
    let order: Vec<u32> = (0..vertices.len() as u32).collect();
    shapes(mode, vertices, &order);
}
//= void glArrayElement(i32)
#[no_mangle]
pub extern "C" fn x_glArrayElement(i: u32) {
    if lists::building() {
        return lists::element(i);
    }
    if program::vertex_on() {
        return program::element(i);
    }
    let mut v = fetch(i, 1)[0];
    let g = gl();
    if program::positions().on {
        g.vertices.push(v);
        // Its other parts are the current ones from now on.
        v.position = g.now.position;
        g.now = v;
    }
}
fn vertex(x: f32, y: f32, z: f32) {
    corner([x, y, z, 1.0]);
}
fn corner(at: [f32; 4]) {
    let g = gl();
    let [x, y, z, w] = at;
    let position = if w == 0.0 || w == 1.0 { [x, y, z] } else { [x / w, y / w, z / w] };
    let row = if program::vertex_on() { program::row(at) } else { 0 };
    g.vertices.push(Vertex { position, w, row, ..g.now });
}
//= void glVertex2f(float, float)
#[no_mangle]
pub extern "C" fn x_glVertex2f(x: f32, y: f32) {
    if later(move || x_glVertex2f(x, y)) {
        return;
    }
    vertex(x, y, 0.0);
}
//= void glVertex2d(double, double)
#[no_mangle]
pub extern "C" fn x_glVertex2d(x: f64, y: f64) {
    if later(move || x_glVertex2d(x, y)) {
        return;
    }
    vertex(x as f32, y as f32, 0.0);
}
//= void glVertex2i(i32, i32)
#[no_mangle]
pub extern "C" fn x_glVertex2i(x: i32, y: i32) {
    if later(move || x_glVertex2i(x, y)) {
        return;
    }
    vertex(x as f32, y as f32, 0.0);
}
//= void glVertex2fv(ptr)
#[no_mangle]
pub extern "C" fn x_glVertex2fv(at: u32) {
    let at = keep(at, 128);
    if later(move || x_glVertex2fv(at)) {
        return;
    }
    vertex(read(at), read(at + 4), 0.0);
}
//= void glVertex3f(float, float, float)
#[no_mangle]
pub extern "C" fn x_glVertex3f(x: f32, y: f32, z: f32) {
    if later(move || x_glVertex3f(x, y, z)) {
        return;
    }
    vertex(x, y, z);
}
//= void glVertex3d(double, double, double)
#[no_mangle]
pub extern "C" fn x_glVertex3d(x: f64, y: f64, z: f64) {
    if later(move || x_glVertex3d(x, y, z)) {
        return;
    }
    vertex(x as f32, y as f32, z as f32);
}
//= void glVertex3fv(ptr)
#[no_mangle]
pub extern "C" fn x_glVertex3fv(at: u32) {
    let at = keep(at, 128);
    if later(move || x_glVertex3fv(at)) {
        return;
    }
    vertex(read(at), read(at + 4), read(at + 8));
}
//= void glVertex4f(float, float, float, float)
#[no_mangle]
pub extern "C" fn x_glVertex4f(x: f32, y: f32, z: f32, w: f32) {
    if later(move || x_glVertex4f(x, y, z, w)) {
        return;
    }
    corner([x, y, z, w]);
}
//= void glColor3f(float, float, float)
#[no_mangle]
pub extern "C" fn x_glColor3f(r: f32, g: f32, b: f32) {
    if later(move || x_glColor3f(r, g, b)) {
        return;
    }
    gl().now.color = packed([r, g, b, 1.0]);
}
//= void glColor4f(float, float, float, float)
#[no_mangle]
pub extern "C" fn x_glColor4f(r: f32, g: f32, b: f32, a: f32) {
    if later(move || x_glColor4f(r, g, b, a)) {
        return;
    }
    gl().now.color = packed([r, g, b, a]);
}
//= void glColor3fv(ptr)
#[no_mangle]
pub extern "C" fn x_glColor3fv(at: u32) {
    let at = keep(at, 128);
    if later(move || x_glColor3fv(at)) {
        return;
    }
    x_glColor3f(read(at), read(at + 4), read(at + 8));
}
//= void glColor4fv(ptr)
#[no_mangle]
pub extern "C" fn x_glColor4fv(at: u32) {
    let at = keep(at, 128);
    if later(move || x_glColor4fv(at)) {
        return;
    }
    gl().now.color = packed(floats(at));
}
//= void glColor3ub(i8, i8, i8)
#[no_mangle]
pub extern "C" fn x_glColor3ub(r: u8, g: u8, b: u8) {
    x_glColor4ub(r, g, b, 255);
}
//= void glColor4ub(i8, i8, i8, i8)
#[no_mangle]
pub extern "C" fn x_glColor4ub(r: u8, g: u8, b: u8, a: u8) {
    if later(move || x_glColor4ub(r, g, b, a)) {
        return;
    }
    gl().now.color = u32::from_le_bytes([b, g, r, a]);
}
//= void glColor3ubv(ptr)
#[no_mangle]
pub extern "C" fn x_glColor3ubv(at: u32) {
    let at = keep(at, 128);
    if later(move || x_glColor3ubv(at)) {
        return;
    }
    x_glColor4ub(read(at), read(at + 1), read(at + 2), 255);
}
//= void glColor4ubv(ptr)
#[no_mangle]
pub extern "C" fn x_glColor4ubv(at: u32) {
    let at = keep(at, 128);
    if later(move || x_glColor4ubv(at)) {
        return;
    }
    x_glColor4ub(read(at), read(at + 1), read(at + 2), read(at + 3));
}
//= void glNormal3f(float, float, float)
#[no_mangle]
pub extern "C" fn x_glNormal3f(x: f32, y: f32, z: f32) {
    if later(move || x_glNormal3f(x, y, z)) {
        return;
    }
    gl().now.normal = [x, y, z];
}
//= void glNormal3fv(ptr)
#[no_mangle]
pub extern "C" fn x_glNormal3fv(at: u32) {
    let at = keep(at, 128);
    if later(move || x_glNormal3fv(at)) {
        return;
    }
    gl().now.normal = read(at);
}
//= void glTexCoord2f(float, float)
#[no_mangle]
pub extern "C" fn x_glTexCoord2f(s: f32, t: f32) {
    if later(move || x_glTexCoord2f(s, t)) {
        return;
    }
    gl().now.uv[0] = [s, t, 0.0, 1.0];
}
//= void glTexCoord2fv(ptr)
#[no_mangle]
pub extern "C" fn x_glTexCoord2fv(at: u32) {
    let at = keep(at, 128);
    if later(move || x_glTexCoord2fv(at)) {
        return;
    }
    x_glTexCoord2f(read(at), read(at + 4));
}
//= void glTexCoord3f(float, float, float)
#[no_mangle]
pub extern "C" fn x_glTexCoord3f(s: f32, t: f32, r: f32) {
    if later(move || x_glTexCoord3f(s, t, r)) {
        return;
    }
    gl().now.uv[0] = [s, t, r, 1.0];
}
//= void glTexCoord4f(float, float, float, float)
#[no_mangle]
pub extern "C" fn x_glTexCoord4f(s: f32, t: f32, r: f32, q: f32) {
    if later(move || x_glTexCoord4f(s, t, r, q)) {
        return;
    }
    gl().now.uv[0] = [s, t, r, q];
}
//= void glMultiTexCoord2f|glMultiTexCoord2fARB(i32, float, float) = x_glMultiTexCoord2f
#[no_mangle]
pub extern "C" fn x_glMultiTexCoord2f(n: u32, s: f32, t: f32) {
    if later(move || x_glMultiTexCoord2f(n, s, t)) {
        return;
    }
    gl().now.uv[(n.wrapping_sub(0x84c0) as usize).min(UNITS - 1)] = [s, t, 0.0, 1.0];
}
//= void glRectf(float, float, float, float)
#[no_mangle]
pub extern "C" fn x_glRectf(x0: f32, y0: f32, x1: f32, y1: f32) {
    if later(move || x_glRectf(x0, y0, x1, y1)) {
        return;
    }
    x_glBegin(7);
    [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].into_iter().for_each(|(x, y)| vertex(x, y, 0.0));
    x_glEnd();
}

// ---- What the page is told -----------------------------------------------------------------------------------

/// Tell the page a state, if it is new.
fn state(what: u32, value: u32) {
    let seen = &mut gl().states[what as usize];
    if *seen != Some(value) {
        *seen = Some(value);
        command(op::STATE, &[what, value]);
    }
}
/// Send a command whose first `names` words say what it sets, if it is new.
fn tell(op: u32, names: usize, words: &[u32]) {
    let name = |i: usize| if i < names { words[i] } else { 0 };
    let key = (op, name(0), name(1));
    let told = &mut gl().told;
    if told.get(&key).is_none_or(|w| w != words) {
        told.insert(key, words.to_vec());
        command(op, words);
    }
}
fn tell_matrix(which: u32, m: &Matrix) {
    let mut w = vec![which];
    w.extend(m.map(f32::to_bits));
    tell(op::TRANSFORM, 1, &w);
}

fn factor(f: u32) -> u32 {
    match f {
        0 => 1,
        1 => 2,
        0x300..=0x308 => f - 0x300 + 3,
        // The constant color, and its alpha, which is said as a color.
        0x8001 | 0x8003 => 14,
        0x8002 | 0x8004 => 15,
        _ => 2,
    }
}
fn equation(how: u32) -> u32 {
    match how {
        0x800a => 2,
        0x800b => 3,
        0x8007 => 4,
        0x8008 => 5,
        _ => 1,
    }
}
fn stencil(operation: u32) -> u32 {
    match operation {
        0 => 2,
        0x1e01 => 3,
        0x1e02 => 4,
        0x1e03 => 5,
        0x150a => 6,
        0x8507 => 7,
        0x8508 => 8,
        _ => 1,
    }
}

/// The area as Direct3D has it: from the top, and inside of the picture.
fn from_top([x, y, width, height]: [i32; 4]) -> [u32; 4] {
    let (wide, high) = (gl().size.0 as i32, gl().size.1 as i32);
    let (left, right) = (x.clamp(0, wide), (x + width).clamp(0, wide));
    // A framebuffer's first row is the lowest.
    let (top, bottom) = if framebuffers::flipped() { (y, y + height) } else { (high - y - height, high - y) };
    let (top, bottom) = (top.clamp(0, high), bottom.clamp(0, high));
    [left, top, right, bottom].map(|v| v as u32)
}
fn tell_scissor() {
    let on = set().on.contains(&0xc11);
    state(174, on as u32);
    if on {
        tell(op::SCISSOR, 0, &from_top(set().scissor));
    }
}

//= void glClear(i32)
#[no_mangle]
pub extern "C" fn x_glClear(what: u32) {
    if later(move || x_glClear(what)) {
        return;
    }
    if !framebuffers::complete() {
        return wrong(framebuffers::INVALID);
    }
    if feedback::skipping() {
        return;
    }
    let (wide, high) = gl().size;
    let s = set();
    let mut flags = 0;
    if what & 0x4000 != 0 && s.mask != 0 && (s.buffers.0 != 0 || framebuffers::flipped()) {
        // The page clears all of a color or nothing.
        if s.mask == 15 {
            flags |= 1;
        } else {
            raster::fill_color();
        }
    }
    if what & 0x100 != 0 && s.depth.1 {
        flags |= 2;
    }
    if what & 0x400 != 0 && s.stencil[3] & 255 != 0 {
        if s.stencil[3] & 255 == 255 {
            flags |= 4;
        } else {
            raster::fill_stencil();
        }
    }
    if what & 0x200 != 0 {
        raster::clear();
    }
    if flags == 0 {
        return;
    }
    tell_scissor();
    // The viewport does not count.
    tell(op::VIEWPORT, 0, &[0, 0, wide, high, 0, 1f32.to_bits()]);
    command(op::CLEAR, &[flags, s.clear.0, s.clear.1.to_bits(), s.clear.2]);
}

/// The units that a draw has textures for, with the kind.
fn units() -> Vec<(usize, usize)> {
    let s = set();
    let there = |unit: usize, kind: usize| {
        let name = s.units[unit].bound[kind];
        let key = if name == 0 { u32::MAX - kind as u32 } else { name };
        s.units[unit].on[kind] && gl().textures.get(&key).is_some_and(|t| t.there & 1 != 0)
    };
    (0..UNITS).filter_map(|u| [2, 3, 1, 0].into_iter().find(|&k| there(u, k)).map(|k| (u, k))).collect()
}

const DIFFUSE: u32 = 0;
const CURRENT: u32 = 1;
const TEXTURE: u32 = 2;
const CONSTANT: u32 = 6;

/// What a stage does, for the color and for alpha: the operation of Direct3D and
/// its arguments, the third of which it calls 0. From the ninth bit the
/// operation has by how many bits the result is moved, and 4 for a dot product
/// that leaves alpha alone.
fn stage(e: &Environment, t: &Texture, stages: &[Option<u32>; UNITS]) -> [[u32; 4]; 2] {
    let leave = [2, CURRENT, CURRENT, CURRENT];
    let two = |op: u32| [op, TEXTURE, CURRENT, CURRENT];
    let (colored, opaque) = match t.depth_mode {
        0x1906 if t.depths => (false, true),
        0x8049 if t.depths => (true, true),
        _ => (t.color, t.alpha),
    };
    let color = |c: [u32; 4]| if colored { c } else { leave };
    let alpha = |a: [u32; 4]| if opaque { a } else { leave };
    match e.mode {
        0x1e01 => [color(two(2)), alpha(two(2))],
        0x2101 => [color(two(if opaque { 13 } else { 2 })), leave],
        0x0be2 => [color([26, CONSTANT, CURRENT, TEXTURE]), alpha(two(4))],
        0x0104 => [color(two(7)), alpha(two(4))],
        0x8570 => std::array::from_fn(|i| {
            let (function, sources, operands, scale) = e.combine[i];
            let argument = |k: usize| {
                let source = match sources[k] {
                    0x1702 => TEXTURE,
                    n @ 0x84c0..=0x84c7 => stages[(n - 0x84c0) as usize].map_or(CURRENT, |n| 7 + n),
                    0x8576 => CONSTANT,
                    0x8577 => DIFFUSE,
                    _ => CURRENT,
                };
                source
                    + match operands[k] {
                        0x301 => 16,
                        0x302 if i == 0 => 32,
                        0x303 if i == 0 => 48,
                        0x303 => 16,
                        _ => 0,
                    }
            };
            let [a, b, c] = std::array::from_fn(argument);
            let moved = if scale >= 4.0 { 2 } else { (scale >= 2.0) as u32 };
            let (op, third) = match function {
                0x1e01 => (2, CURRENT),
                0x0104 => (7, CURRENT),
                0x8574 => (8, CURRENT),
                0x8575 => (26, c),
                0x84e7 => (10, CURRENT),
                0x86ae => (24 | 4 << 8, CURRENT),
                0x86af => (24, CURRENT),
                _ => (4, CURRENT),
            };
            [op | moved << 8, a, if op == 2 { CURRENT } else { b }, third]
        }),
        _ => [color(two(4)), alpha(two(4))],
    }
}

fn wrap(how: u32) -> u32 {
    match how {
        0x2900 | 0x812f => 3,
        0x812d => 4,
        0x8370 => 2,
        _ => 1,
    }
}

/// Say everything that a draw depends on, but for its textures and shaders.
fn say(lit: bool, primitive: u32) {
    let g = gl();
    let s = &g.settings;
    let on = |what: u32| s.on.contains(&what);
    let flag = |what: u32| on(what) as u32;

    tell_matrix(256, top(0x1700));
    tell_matrix(2, &IDENTITY);
    // Depth goes from 0 to 1 there.
    let mut p = *top(0x1701);
    for c in 0..4 {
        p[2 + 4 * c] = (p[2 + 4 * c] + p[3 + 4 * c]) / 2.0;
    }
    if primitive == 2 {
        // Lines between two rows or columns of pixels are of the lower one.
        for c in 0..4 {
            p[4 * c] -= p[3 + 4 * c] * 0.008 / s.viewport[2].max(1) as f32;
            p[1 + 4 * c] -= p[3 + 4 * c] * 0.008 / s.viewport[3].max(1) as f32;
        }
    }
    tell_matrix(3, &p);
    let [x0, y0, x1, y1] = from_top(s.viewport);
    tell(op::VIEWPORT, 0, &[x0, y0, x1 - x0, y1 - y0, s.range.0.to_bits(), s.range.1.to_bits()]);
    tell_scissor();

    state(EXACT, 1);
    state(UPSIDE, framebuffers::flipped() as u32);
    for (n, mask) in (190..193).chain(308..312).enumerate() {
        state(mask, framebuffers::mask(n + 1));
    }
    let dotted = primitive == 4 && on(0xb42);
    state(STIPPLE, dotted as u32);
    if dotted {
        // Its first row is the lowest, wherever that is in the picture.
        let mut w = vec![PATTERN, 0, 0, 0, 0, 32, 32, 1, 128];
        for y in 0..32 {
            let row = s.stipple[if framebuffers::flipped() { y } else { (g.size.1 as usize + 31 - y) % 32 }];
            w.extend((0..32).map(|x| if row << x >> 31 != 0 { !0 } else { 0 }));
        }
        if g.told.get(&(op::UPLOAD, PATTERN, 0)) != Some(&w) {
            command(op::TEXTURE, &[PATTERN, 0, 32, 32, 1, 1, PLAIN, 0]);
            command(op::UPLOAD, &w);
            g.told.insert((op::UPLOAD, PATTERN, 0), w);
        }
        tell(op::TEXTURE_AT, 1, &[14, PATTERN]);
    }
    let logic = if on(0xbf2) && s.logic != 0x1503 { s.logic - 0x1500 + 1 } else { 0 };
    state(LOGIC, logic);
    if logic != 0 {
        let (width, height) = g.size;
        tell(op::TEXTURE, 1, &[BEFORE, 0, width, height, 1, 1, 22, 0]);
        let (from, part) = framebuffers::drawn().unwrap_or((BACK, 0));
        command(op::STRETCH, &[from, part, 0, 0, width, height, BEFORE, 0, 0, 0, width, height, 0]);
        tell(op::TEXTURE_AT, 1, &[15, BEFORE]);
    }
    state(7, flag(0xb71));
    state(14, s.depth.1 as u32);
    state(23, s.depth.0.wrapping_sub(0x1ff));
    state(15, flag(0xbc0));
    state(24, byte(s.alpha.1));
    state(25, s.alpha.0.wrapping_sub(0x1ff));
    state(27, flag(0xbe2));
    state(BLENDS, framebuffers::blends(on(0xbe2)));
    // `GL_FRAMEBUFFER_SRGB`.
    state(194, (on(0x8db9) && framebuffers::srgb()) as u32);
    // `GL_SAMPLE_ALPHA_TO_COVERAGE`.
    state(312, on(0x809e) as u32);
    state(19, factor(s.blend.0));
    state(20, factor(s.blend.1));
    state(171, equation(s.equation.0));
    state(206, 1);
    state(207, factor(s.blend_alpha.0));
    state(208, factor(s.blend_alpha.1));
    state(209, equation(s.equation.1));
    // There is one constant: where the color takes its alpha, that is all of it.
    let constant = s.blend_color;
    let alone = [s.blend.0, s.blend.1].iter().any(|f| matches!(f, 0x8003 | 0x8004));
    state(193, packed(if alone { [constant[3]; 4] } else { constant }));
    state(168, if s.buffers.0 == 0 { 0 } else { s.mask });
    // 2 leaves out what is clockwise, 3 the others.
    state(22, if on(0xb44) { if (s.cull == 0x405) != s.clockwise { 2 } else { 3 } } else { 1 });
    state(9, if s.flat { 1 } else { 2 });
    let moved = on(0x8037);
    state(175, if moved { s.offset.0 } else { 0.0 }.to_bits());
    state(195, if moved { s.offset.1 / 16_777_216.0 } else { 0.0 }.to_bits());
    state(52, flag(0xb90));
    if on(0xb90) {
        // What the page calls the front is what turns with the clock.
        let (front, back) = if s.clockwise { (s.stencil, s.stencil_back) } else { (s.stencil_back, s.stencil) };
        let two = (front[0], &front[4..]) != (back[0], &back[4..]);
        state(185, two as u32);
        for (first, [compare, _, _, _, fail, behind, pass]) in [(53, front), (186, back)] {
            let all = [stencil(fail), stencil(behind), stencil(pass), compare.wrapping_sub(0x1ff)];
            (first..).zip(all).for_each(|(what, v)| state(what, v));
        }
        // There is one value and one pair of masks for both.
        let [_, with, mask, writes, ..] = s.stencil;
        for (what, v) in [(57, with), (58, mask), (59, writes)] {
            state(what, v);
        }
    }
    // Some programs for pixels have fog of their own.
    state(28, flag(0xb60) & !program::fogs() as u32);
    state(FOG_BY, if program::vertex_on() { 2 } else { (s.fog_by == 0x855b) as u32 });
    if on(0xb60) {
        let (mode, density, start, end, color) = s.fog;
        state(34, color);
        state(35, match mode { 0x2601 => 3, 0x801 => 2, _ => 1 });
        for (what, v) in [(36, start), (37, end), (38, density)] {
            state(what, v.to_bits());
        }
    }
    let shrinks = s.attenuation != [1.0, 0.0, 0.0];
    let (least, most) = (s.point_range.0.max(1.0), s.point_range.1.min(64.0));
    let size = if shrinks { s.point } else { s.point.clamp(least, most.max(least)).round() };
    for (what, v) in [(154, size), (155, least), (166, most)] {
        state(what, v.to_bits());
    }
    // The page's shrink is by the height of the viewport, which OpenGL's is not.
    state(157, shrinks as u32);
    state(156, (s.point_replace && on(0x8861)) as u32);
    if shrinks {
        let high = s.viewport[3].max(1) as f32;
        for (what, v) in [158, 159, 160].into_iter().zip(s.attenuation) {
            state(what, (v * high * high).to_bits());
        }
    }
    let planes: u32 = if program::cuts() { (0..6).map(|i| flag(0x3000 + i) << i).sum() } else { 0 };
    state(152, planes);
    for i in (0..6).filter(|i| planes >> i & 1 != 0) {
        let mut w = vec![i];
        w.extend(s.planes[i as usize].map(f32::to_bits));
        tell(op::CLIP, 1, &w);
    }

    state(137, lit as u32);
    if lit {
        state(143, flag(0xba1));
        state(139, s.ambient);
        state(141, 1);
        state(29, s.materials[0][8..11].iter().any(|v| *v > 0.0) as u32);
        let tracked = tracked(0);
        for (what, part) in [(145, 1), (147, 2), (146, 4), (148, 8)] {
            state(what, (tracked & part != 0) as u32);
        }
        let material: Vec<u32> = s.materials[0][..17].iter().map(|v| v.to_bits()).collect();
        tell(op::MATERIAL, 0, &material);
        for (n, l) in s.lights.iter().enumerate() {
            tell(op::LIGHT_ENABLE, 1, &[n as u32, l.on as u32]);
            if l.on {
                tell(op::LIGHT, 1, &said(n as u32, l));
            }
        }
    } else {
        state(29, (program::vertex_on() && on(0x8458)) as u32);
    }
}

/// The texture that a unit has of a kind.
fn texture_of(unit: usize, kind: usize) -> Option<&'static Texture> {
    let g = gl();
    let name = g.settings.units[unit].bound[kind];
    g.textures.get(&if name == 0 { u32::MAX - kind as u32 } else { name }).filter(|t| t.there & 1 != 0)
}

/// How a sampler reads a texture of a unit.
fn sampled(i: u32, unit: usize, t: &Texture) {
    let u = &gl().settings.units[unit];
    {
        let (least, most) = t.filter;
        let smooth = matches!(least, 0x2601 | 0x2701 | 0x2703);
        let level = match least {
            0x2700 | 0x2701 => 1,
            0x2702 | 0x2703 => 2,
            _ => 0,
        };
        // Levels that are not there are not read.
        let level = if t.there & 2 != 0 || t.levels == 1 { level } else { 0 };
        // Depths are compared one at a time.
        let compared = t.depths && t.compare.0 == 0x884e;
        let smooth = smooth && !compared && !integers(t.format);
        let sharp = t.anisotropy > 1 && smooth;
        let shadow = if t.depths {
            let how = if compared { if t.compare.1 == 0 { 4 } else { t.compare.1.wrapping_sub(0x1ff) } } else { 0 };
            let layout = match t.depth_mode {
                0x8049 => 1,
                0x1906 => 2,
                _ => 0,
            };
            // Four are compared and mixed where the program asks for smooth ones.
            64 | how | layout << 4 | if compared && most == 0x2601 { 128 } else { 0 }
        } else {
            0
        };
        tell(op::STAGE, 2, &[i, 40, t.srgb as u32]);
        tell(op::STAGE, 2, &[i, 41, shadow]);
        for (what, v) in [
            (13, wrap(t.wrap.0)), (14, wrap(t.wrap.1)), (25, wrap(t.deep)), (15, t.border),
            (16, if most == 0x2601 && !compared { 2 } else { 1 }),
            (17, if sharp { 3 } else if smooth { 2 } else { 1 }),
            (18, level), (19, (u.environment.bias + t.bias).to_bits()), (20, t.levels_used[2].max(t.levels_used[0]).clamp(0.0, 15.0) as u32), (21, t.anisotropy),
        ] {
            tell(op::STAGE, 2, &[i, what, v]);
        }
        tell(op::TEXTURE_AT, 1, &[i, t.id]);
    }
}

/// Say how textures are combined where no program does that. With `apart` each
/// unit has the stage of its own number, as a program's coordinates do.
fn textures(units: &[(usize, usize)], apart: bool) {
    let mut stages = [None; UNITS];
    let there = units.iter().filter(|&&(unit, kind)| texture_of(unit, kind).is_some());
    for (n, &(unit, _)) in there.enumerate() {
        stages[unit] = Some(if apart { unit } else { n } as u32);
    }
    let mut n = 0;
    for &(unit, kind) in units {
        let Some(t) = texture_of(unit, kind) else { continue };
        while apart && n < unit as u32 {
            // This one leaves the color as it was.
            for (what, v) in [(1, 2), (2, CURRENT), (3, CURRENT), (26, CURRENT), (4, 2), (5, CURRENT), (6, CURRENT), (27, CURRENT), (28, 1)] {
                tell(op::STAGE, 2, &[n, what, v]);
            }
            n += 1;
        }
        let e = &gl().settings.units[unit].environment;
        let [color, alpha] = stage(e, t, &stages);
        for (what, v) in [
            (1, color[0]), (2, color[1]), (3, color[2]), (26, color[3]),
            (4, alpha[0]), (5, alpha[1]), (6, alpha[2]), (27, alpha[3]),
            (28, 1), (11, n), (24, if apart && kind != 2 { 4 | 256 } else { 0 }), (32, e.color),
        ] {
            tell(op::STAGE, 2, &[n, what, v]);
        }
        sampled(n, unit, t);
        n += 1;
    }
    // The first that does nothing ends them.
    tell(op::STAGE, 2, &[n, 1, 1]);
    tell(op::USE, 1, &[3, 0]);
}

/// A light as `D3DLIGHT9`.
fn said(n: u32, l: &Light) -> [u32; 27] {
    let mut w = [0f32; 27];
    w[2..6].copy_from_slice(&l.diffuse);
    w[6..10].copy_from_slice(&l.specular);
    w[10..14].copy_from_slice(&l.ambient);
    let at = l.position;
    let far = at[3] == 0.0;
    if far {
        (w[17], w[18], w[19]) = (-at[0], -at[1], -at[2]);
    } else {
        (w[14], w[15], w[16]) = (at[0] / at[3], at[1] / at[3], at[2] / at[3]);
        w[17..20].copy_from_slice(&l.aim);
    }
    w[20] = 1e18;
    w[21] = l.exponent;
    w[22..25].copy_from_slice(&l.fade);
    w[26] = (2.0 * l.cutoff).to_radians();
    let mut out = w.map(f32::to_bits);
    // 1 is a point, 2 a cone and 3 a direction.
    (out[0], out[1]) = (n, if far { 3 } else if l.cutoff < 180.0 { 2 } else { 1 });
    out
}

/// The texture coordinates of a unit as they are used.
fn coordinates(u: &Unit, m: &Matrix, unit: usize, vertices: &mut [Vertex]) {
    let (model, around) = (*top(0x1700), normals());
    let generated = u.generators.iter().any(|g| g.on);
    let turned = *m != IDENTITY;
    if !generated && !turned {
        return;
    }
    for v in vertices {
        if generated {
            let at = [v.position[0], v.position[1], v.position[2], 1.0];
            let eye = turn(&model, at);
            let unit_length = |v: [f32; 3]| {
                let n = v.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-20);
                v.map(|v| v / n)
            };
            let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
            // Both are only needed by the maps.
            let maps = u.generators.iter().any(|g| g.on && matches!(g.mode, 0x2402 | 0x8511 | 0x8512));
            let (mut normal, mut back) = ([0.0; 3], [0.0; 3]);
            if maps {
                normal = unit_length(normal_in_eye(&around, v.normal));
                let to = unit_length([eye[0], eye[1], eye[2]]);
                let twice = 2.0 * dot(&normal, &to);
                back = std::array::from_fn(|i| to[i] - normal[i] * twice);
            }
            for (i, g) in u.generators.iter().enumerate().filter(|(_, g)| g.on) {
                v.uv[unit][i] = match g.mode {
                    0x2401 => dot(&g.object, &at),
                    0x2400 => dot(&g.eye, &eye),
                    0x2402 => {
                        let m = 2.0 * (back[0].powi(2) + back[1].powi(2) + (back[2] + 1.0).powi(2)).sqrt().max(1e-20);
                        back.get(i).map_or(0.0, |r| r / m + 0.5)
                    }
                    0x8511 => normal.get(i).copied().unwrap_or(1.0),
                    0x8512 => back.get(i).copied().unwrap_or(1.0),
                    _ => 0.0,
                };
            }
        }
        if turned {
            v.uv[unit] = turn(m, v.uv[unit]);
        }
    }
}

/// The beginning of a draw whose vertices, `total` of `words` each, and list
/// follow.
fn head(primitive: u32, count: usize, list: usize, total: usize, words: usize) -> Vec<u32> {
    let mut w = Vec::with_capacity(15 + total * words + list);
    w.extend([primitive, count as u32, 0, 0, 1, 0, 4, list as u32]);
    w.extend([(4 * total * words) as u32, 1, 0, 0, 0, 4 * words as u32, 0]);
    w
}

fn draw(primitive: u32, mut vertices: Vec<Vertex>, indices: Vec<u32>) {
    if choose::chosen(primitive, &vertices, &indices) {
        return;
    }
    let g = gl();
    if indices.is_empty() || g.size == (0, 0) || (set().on.contains(&0xb44) && set().cull == 0x408 && primitive == 4) {
        return;
    }
    let own = program::vertex_code();
    let given = program::pixels();
    let units = if given.is_some() { Vec::new() } else { units() };
    let lit = set().on.contains(&0xb50) && !g.lit && own.is_none();
    // Lights make their own second color; without them it is the program's.
    let summed = g.lit || (!set().on.contains(&0xb50) && set().on.contains(&0x8458));
    let second = summed && vertices.iter().any(|v| v.second & 0xff_ffff != 0);
    say(lit, primitive);
    match &given {
        Some(p) => program::say_pixels(p),
        None => textures(&units, own.is_some()),
    }
    program::say_sides(own.as_deref(), primitive);
    // The coordinate goes as one more set of texture coordinates.
    let coordinate = own.is_none() && set().on.contains(&0xb60) && set().fog_source == 0x8451;
    if let Some(code) = own {
        return program::draw(&code, primitive, &vertices, &indices);
    }
    tell(op::USE, 1, &[1, 0]);
    tell(op::USE, 1, &[2, 0]);
    // A program for pixels gets the coordinates that it reads as they are.
    let units = given.as_ref().map_or(units, |p| p.code.coordinates().map(|unit| (unit, usize::MAX)).collect());

    // The format: a position, a normal, a color and coordinates.
    // Points that are infinitely far, as those of skies and of shadows, keep
    // their fourth part: the place of the matrix must not move them.
    let far = vertices.iter().any(|v| v.w == 0.0);
    let (mut format, mut words) = if far { (0x4002 | 0x40, 5) } else { (2 | 0x40, 4) };
    if lit {
        (format, words) = (format | 0x10, words + 3);
    }
    if let Some(back) = normals().filter(|_| lit) {
        // The page turns them as it does points.
        let undo = inverse(top(0x1700));
        for v in &mut vertices {
            let [x, y, z] = normal_in_eye(&Some(back), v.normal);
            let [x, y, z, _] = turn(&undo, [x, y, z, 0.0]);
            v.normal = [x, y, z];
        }
    }
    if second {
        (format, words) = (format | 0x80, words + 1);
        state(29, 1);
    }
    let mut parts = Vec::new();
    for (i, &(unit, kind)) in units.iter().enumerate() {
        let m = *g.stacks[2 + unit].last().unwrap_or(&IDENTITY);
        coordinates(&g.settings.units[unit], &m, unit, &mut vertices);
        if kind == 3 {
            for uv in vertices.iter_mut().map(|v| &mut v.uv[unit]).filter(|uv| uv[3] != 1.0 && uv[3] != 0.0) {
                *uv = [uv[0] / uv[3], uv[1] / uv[3], uv[2] / uv[3], 1.0];
            }
        }
        let whole = kind == usize::MAX;
        // A comparison takes the third.
        let compared = kind < 2 && texture_of(unit, kind).is_some_and(|t| t.depths);
        let divided = compared || kind < 2 && vertices.iter().any(|v| v.uv[unit][3] != 1.0);
        let (count, name) = if whole { (4, 2) } else if kind >= 2 { (3, 1) } else if divided { (4, 2) } else { (2, 0) };
        format |= name << (16 + 2 * i);
        // 4 with 256: all are divided by the last, for each pixel.
        tell(op::STAGE, 2, &[if whole { unit as u32 } else { i as u32 }, 24, if divided { 4 | 256 } else { 0 }]);
        if whole {
            tell(op::STAGE, 2, &[unit as u32, 11, i as u32]);
        }
        parts.push((unit, count));
        words += count;
    }
    let coordinate = coordinate && units.len() < UNITS;
    if coordinate {
        // The page takes it from there, and not from the distance.
        state(FOG_BY, 16 + units.len() as u32);
        words += 2;
    }
    format |= (units.len() as u32 + coordinate as u32) << 8;
    tell(op::USE, 1, &[0, format]);
    for (which, m) in (16..16 + units.len() as u32).map(|n| (n, IDENTITY)) {
        tell_matrix(which, &m);
    }

    // Points come without a list, as the page may make squares of them.
    let each: Box<dyn Iterator<Item = &Vertex>> =
        if primitive == 1 { Box::new(indices.iter().map(|i| &vertices[*i as usize])) } else { Box::new(vertices.iter()) };
    let (total, list) = if primitive == 1 { (indices.len(), &[][..]) } else { (vertices.len(), &indices[..]) };
    let mut w = head(primitive, indices.len(), list.len(), total, words);
    for v in each {
        w.extend(v.position.map(f32::to_bits));
        if far {
            // The others were divided by it already.
            w.push(if v.w == 0.0 { 0 } else { 1f32.to_bits() });
        }
        if lit {
            w.extend(v.normal.map(f32::to_bits));
        }
        w.push(v.color);
        if second {
            w.push(v.second);
        }
        for &(unit, count) in &parts {
            w.extend(v.uv[unit][..count].iter().map(|v| v.to_bits()));
        }
        if coordinate {
            w.extend([v.fog.to_bits(), 0]);
        }
    }
    w.extend(list);
    command(op::DRAW, &w);
    crate::d3d9::flush_much();
}
