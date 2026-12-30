//! Direct3D 8. The device's state and the objects are kept here; what is drawn
//! goes to the page as commands, and `gpu.js` draws it with WebGPU.
//!
//! A command is its number, the count of words that follow, and those words.
//! Vertices and indices go along with each draw, so buffers are only memory.

use crate::com;
use crate::core::{global, *};
use crate::host::{self, log};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

/// The commands, as `gpu.js` numbers them.
pub(crate) mod op {
    pub const DEVICE: u32 = 1;
    pub const TEXTURE: u32 = 2;
    pub const UPLOAD: u32 = 3;
    pub const TARGET: u32 = 4;
    pub const SET_TARGET: u32 = 5;
    pub const CLEAR: u32 = 6;
    pub const STATE: u32 = 7;
    pub const STAGE: u32 = 8;
    pub const TRANSFORM: u32 = 9;
    pub const VIEWPORT: u32 = 10;
    pub const MATERIAL: u32 = 11;
    pub const LIGHT: u32 = 12;
    pub const LIGHT_ENABLE: u32 = 13;
    pub const TEXTURE_AT: u32 = 14;
    pub const DRAW: u32 = 15;
    pub const SHADER: u32 = 16;
    pub const NEW_SHADER: u32 = 17;
    pub const CONSTANTS: u32 = 18;
    pub const PRESENT: u32 = 19;
    pub const COPY: u32 = 20;
}

const INVALID: i32 = 0x8876_086cu32 as i32;
const NOT_AVAILABLE: i32 = 0x8876_086au32 as i32;

#[derive(Clone, Copy)]
struct Surface {
    width: u32,
    height: u32,
    format: u32,
    usage: u32,
    /// What the page knows it as: a texture and its level, or a target.
    id: u32,
    level: u32,
    target: bool,
    /// Its bytes in the program's memory, made when first locked.
    data: u32,
}

struct Texture {
    levels: Vec<u32>,
}

#[derive(Clone, Copy)]
struct Buffer {
    data: u32,
    length: u32,
    format: u32,
}

#[derive(Default)]
struct Device {
    object: u32,
    factory: u32,
    size: (u32, u32),
    surfaces: BTreeMap<u32, Surface>,
    textures: BTreeMap<u32, Texture>,
    buffers: BTreeMap<u32, Buffer>,
    states: BTreeMap<u32, u32>,
    stages: BTreeMap<(u32, u32), u32>,
    transforms: BTreeMap<u32, [u32; 16]>,
    viewport: [u32; 6],
    material: [u32; 17],
    bound: [u32; 8],
    stream: (u32, u32),
    indices: (u32, u32),
    back: u32,
    depth: u32,
    targets: (u32, u32),
    shader: u32,
    shaders: u32,
    commands: Vec<u32>,
    /// State blocks: recorded commands.
    recording: Option<Vec<u32>>,
    blocks: BTreeMap<u32, Vec<u32>>,
    next_block: u32,
}

fn device() -> &'static mut Device {
    global!(DEVICE: Device = Device::default())
}

/// Add a command. Those that change state are also what a state block records.
pub fn command(op: u32, words: &[u32]) {
    let d = device();
    let out = d.recording.as_mut().unwrap_or(&mut d.commands);
    out.extend([op, words.len() as u32]);
    out.extend_from_slice(words);
}

/// How many words wait to be sent.
pub fn waiting() -> usize {
    device().commands.len()
}

pub fn flush() {
    let d = device();
    if !d.commands.is_empty() {
        unsafe { host::blw_gpu(d.commands.as_ptr(), d.commands.len()) };
        d.commands.clear();
    }
}

fn words(a: u32, n: u32) -> Vec<u32> {
    (0..n).map(|i| read(a + 4 * i)).collect()
}

/// Append `length` bytes, padded to words.
pub fn append(out: &mut Vec<u32>, data: u32, length: u32) {
    let from = bytes(data, length);
    out.extend(from.chunks(4).map(|c| {
        let mut w = [0; 4];
        w[..c.len()].copy_from_slice(c);
        u32::from_le_bytes(w)
    }));
}

const fn four(s: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*s)
}
const DXT1: u32 = four(b"DXT1");
const DXT2: u32 = four(b"DXT2");
const DXT3: u32 = four(b"DXT3");
const DXT4: u32 = four(b"DXT4");
const DXT5: u32 = four(b"DXT5");

fn compressed(format: u32) -> bool {
    matches!(format, DXT1 | DXT2 | DXT3 | DXT4 | DXT5)
}

/// Bytes of one row of pixels, or of blocks.
fn pitch(format: u32, width: u32) -> u32 {
    match format {
        DXT1 => width.div_ceil(4) * 8,
        DXT2 | DXT3 | DXT4 | DXT5 => width.div_ceil(4) * 16,
        20 => width * 3,
        23..=26 | 30 | 51 | 80 => width * 2,
        28 | 41 | 50 | 52 => width,
        _ => width * 4,
    }
}

fn rows(format: u32, height: u32) -> u32 {
    if compressed(format) {
        height.div_ceil(4)
    } else {
        height
    }
}

fn surface(object: u32) -> &'static mut Surface {
    device().surfaces.get_mut(&object).unwrap_or_else(|| die("binlift: not a surface"))
}

fn new_surface(width: u32, height: u32, format: u32, usage: u32, id: u32, level: u32) -> u32 {
    let object = com::create("IDirect3DSurface8");
    let s = Surface {
        width,
        height,
        format,
        usage,
        id: if id == 0 { object } else { id },
        level,
        target: id == 0,
        data: 0,
    };
    device().surfaces.insert(object, s);
    object
}

/// A surface that is drawn to, which the page keeps.
fn new_target(width: u32, height: u32, format: u32, usage: u32) -> u32 {
    let object = new_surface(width, height, format, usage, 0, 0);
    command(op::TARGET, &[object, width, height, (usage == 2) as u32]);
    object
}

fn data_of(object: u32) -> u32 {
    let s = *surface(object);
    if s.data == 0 {
        surface(object).data = alloc(pitch(s.format, s.width) * rows(s.format, s.height));
    }
    surface(object).data
}

fn upload(object: u32) {
    let s = *surface(object);
    if s.target || s.id == 0 || s.data == 0 {
        return;
    }
    let length = pitch(s.format, s.width) * rows(s.format, s.height);
    let mut w = vec![s.id, s.level, pitch(s.format, s.width)];
    append(&mut w, s.data, length);
    // Uploads are not part of a state block.
    let recording = device().recording.take();
    command(op::UPLOAD, &w);
    device().recording = recording;
    if device().commands.len() > 1 << 20 {
        flush();
    }
}

// ---- The factory --------------------------------------------------------------

//= i32 Direct3DCreate8(i32)
#[no_mangle]
pub extern "C" fn x_Direct3DCreate8(_version: u32) -> i32 {
    if device().factory == 0 {
        device().factory = com::create("IDirect3D8");
    }
    device().factory as i32
}

const MODES: [(u32, u32); 3] = [(640, 480), (800, 600), (1024, 768)];

fn mode(to: u32, (width, height): (u32, u32), format: u32) {
    for (i, v) in [width, height, 60, format].iter().enumerate() {
        write(to + 4 * i as u32, *v);
    }
}

//= i32 IDirect3D8_GetAdapterCount(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D8_GetAdapterCount(_this: u32) -> i32 {
    1
}
//= i32 IDirect3D8_GetAdapterDisplayMode(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D8_GetAdapterDisplayMode(_this: u32, _adapter: u32, to: u32) -> i32 {
    mode(to, (crate::user::SCREEN.0 as u32, crate::user::SCREEN.1 as u32), 22);
    0
}
//= i32 IDirect3D8_GetAdapterModeCount(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3D8_GetAdapterModeCount(_this: u32, _adapter: u32) -> i32 {
    MODES.len() as i32 * 2
}
//= i32 IDirect3D8_EnumAdapterModes(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D8_EnumAdapterModes(_this: u32, _adapter: u32, n: u32, to: u32) -> i32 {
    if n as usize >= MODES.len() * 2 {
        return INVALID;
    }
    mode(to, MODES[n as usize / 2], if n & 1 == 0 { 22 } else { 23 });
    0
}
//= i32 IDirect3D8_CheckDeviceType(ptr, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3D8_CheckDeviceType(
    _t: u32,
    _a: u32,
    _k: u32,
    _display: u32,
    _back: u32,
    _windowed: u32,
) -> i32 {
    0
}
//= i32 IDirect3D8_CheckDeviceFormat(ptr, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3D8_CheckDeviceFormat(
    _t: u32,
    _a: u32,
    _k: u32,
    _adapter: u32,
    _usage: u32,
    kind: u32,
    format: u32,
) -> i32 {
    // No volume or cube textures, and no bumps.
    if kind == 4 || kind == 5 || matches!(format, 40 | 60..=67) {
        NOT_AVAILABLE
    } else {
        0
    }
}
//= i32 IDirect3D8_CheckDeviceMultiSampleType(ptr, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3D8_CheckDeviceMultiSampleType(
    _t: u32,
    _a: u32,
    _k: u32,
    _format: u32,
    _windowed: u32,
    samples: u32,
) -> i32 {
    if samples == 0 {
        0
    } else {
        NOT_AVAILABLE
    }
}
//= i32 IDirect3D8_CheckDepthStencilMatch(ptr, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3D8_CheckDepthStencilMatch(
    _t: u32,
    _a: u32,
    _k: u32,
    _adapter: u32,
    _target: u32,
    _depth: u32,
) -> i32 {
    0
}
//= i32 IDirect3D8_GetAdapterIdentifier(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D8_GetAdapterIdentifier(_this: u32, _adapter: u32, _flags: u32, to: u32) -> i32 {
    bytes(to, 1068).fill(0);
    put_str(to, 512, b"display");
    put_str(to + 512, 512, b"WebGPU");
    write(to + 1032, 0x10deu32);
    write(to + 1036, 0x0250u32);
    0
}

/// `D3DCAPS8`: shaders of vertices 1.1 and no shaders of pixels.
fn capabilities(to: u32) {
    let mut c = [0u32; 53];
    for (at, v) in [
        (0, 1),
        (5, 0x8000_000f),
        (7, 0x0019_aff0),
        (8, 0x002f_cef2),
        (9, 0x0773_2191),
        (10, 0xff),
        (11, 0x3fff),
        (12, 0x3fff),
        (13, 0xff),
        (14, 0x0008_4208),
        (15, 0x0001_e85f),
        (16, 0x0303_0700),
        (19, 0x3f),
        (22, 4096),
        (23, 4096),
        (25, 8192),
        (26, 8192),
        (27, 16),
        (35, 0x001f_ffff),
        (36, 0x03ff_ffff),
        (37, 8),
        (38, 8),
        (40, 8),
        (41, 6),
        (44, 64f32.to_bits()),
        (45, 0x0055_5555),
        (46, 0x00ff_ffff),
        (47, 1),
        (48, 255),
        (49, 0xfffe_0101),
        (50, 96),
        (51, 0),
    ] {
        c[at] = v;
    }
    for (i, v) in c.iter().enumerate() {
        write(to + 4 * i as u32, *v);
    }
}

//= i32 IDirect3D8_GetDeviceCaps(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D8_GetDeviceCaps(_this: u32, _adapter: u32, _kind: u32, to: u32) -> i32 {
    capabilities(to);
    0
}

/// The back and depth buffers, as `D3DPRESENT_PARAMETERS` asks for them.
fn buffers(window: u32, parameters: u32) {
    let p = words(parameters, 13);
    let window = if p[6] != 0 { p[6] } else { window };
    let (mut width, mut height) = (p[0], p[1]);
    let d = device();
    if width == 0 || height == 0 {
        let rect = alloc(16);
        crate::user::x_GetClientRect(window, rect);
        (width, height) = (read(rect + 8), read(rect + 12));
        free(rect);
    }
    d.size = (width, height);
    write(parameters, width);
    write(parameters + 4, height);
    command(op::DEVICE, &[width, height]);
    d.back = new_surface(width, height, if p[2] == 0 { 22 } else { p[2] }, 1, 0, 0);
    // The page's own picture.
    device().surfaces.get_mut(&device().back).unwrap().id = 1;
    command(op::TARGET, &[1, width, height, 0]);
    let d = device();
    d.depth = new_target(width, height, 75, 2);
    d.targets = (1, d.depth);
    d.viewport = [0, 0, width, height, 0, 1f32.to_bits()];
    command(op::VIEWPORT, &d.viewport);
    command(op::SET_TARGET, &[1, d.depth]);
    // A full screen covers the window.
    if p[7] == 0 {
        crate::user::resize(window, width as i32, height as i32);
    }
}

//= i32 IDirect3D8_CreateDevice(ptr, i32, i32, i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D8_CreateDevice(
    _this: u32,
    _adapter: u32,
    _kind: u32,
    window: u32,
    _flags: u32,
    p: u32,
    to: u32,
) -> i32 {
    let object = com::create("IDirect3DDevice8");
    device().object = object;
    buffers(window, p);
    write(to, object);
    0
}

// ---- The device ---------------------------------------------------------------

//= i32 IDirect3DDevice8_TestCooperativeLevel(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_TestCooperativeLevel(_this: u32) -> i32 {
    0
}
//= i32 IDirect3DDevice8_GetAvailableTextureMem(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_GetAvailableTextureMem(_this: u32) -> i32 {
    256 << 20
}
//= i32 IDirect3DDevice8_ResourceManagerDiscardBytes(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_ResourceManagerDiscardBytes(_this: u32, _bytes: u32) -> i32 {
    0
}
//= i32 IDirect3DDevice8_GetDirect3D(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_GetDirect3D(_this: u32, to: u32) -> i32 {
    com::give(to, device().factory);
    0
}
//= i32 IDirect3DDevice8_GetDeviceCaps(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_GetDeviceCaps(_this: u32, to: u32) -> i32 {
    capabilities(to);
    0
}
//= i32 IDirect3DDevice8_GetDisplayMode(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_GetDisplayMode(_this: u32, to: u32) -> i32 {
    mode(to, device().size, 22);
    0
}
//= i32 IDirect3DDevice8_SetCursorProperties(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_SetCursorProperties(_this: u32, _x: u32, _y: u32, _surface: u32) -> i32 {
    0
}
//= void IDirect3DDevice8_SetCursorPosition(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_SetCursorPosition(_this: u32, _x: i32, _y: i32, _flags: u32) {}
//= i32 IDirect3DDevice8_ShowCursor(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_ShowCursor(_this: u32, _show: i32) -> i32 {
    0
}
//= void IDirect3DDevice8_SetGammaRamp(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_SetGammaRamp(_this: u32, _flags: u32, _ramp: u32) {}
//= i32 IDirect3DDevice8_Reset(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_Reset(_this: u32, p: u32) -> i32 {
    buffers(crate::user::main_window(), p);
    0
}
//= i32 IDirect3DDevice8_Present(ptr, ptr, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_Present(_this: u32, _from: u32, _to: u32, _window: u32, _dirty: u32) -> i32 {
    command(op::PRESENT, &[]);
    flush();
    crate::gdi::gdi().taken = true;
    // Other threads run while the page draws.
    crate::core::leave();
    unsafe { host::blw_present() };
    crate::core::enter();
    0
}
//= i32 IDirect3DDevice8_BeginScene(ptr)
//= i32 IDirect3DDevice8_EndScene(ptr) = x_IDirect3DDevice8_BeginScene
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_BeginScene(_this: u32) -> i32 {
    0
}
//= i32 IDirect3DDevice8_ValidateDevice(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_ValidateDevice(_this: u32, passes: u32) -> i32 {
    put(passes, 1u32);
    0
}

// ---- Surfaces and textures ----------------------------------------------------

//= i32 IDirect3DDevice8_GetBackBuffer(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_GetBackBuffer(_this: u32, _n: u32, _kind: u32, to: u32) -> i32 {
    com::give(to, device().back);
    0
}
/// The object of a target's id.
fn target_object(id: u32) -> u32 {
    if id == 1 {
        device().back
    } else {
        id
    }
}
//= i32 IDirect3DDevice8_GetRenderTarget(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_GetRenderTarget(_this: u32, to: u32) -> i32 {
    com::give(to, target_object(device().targets.0));
    0
}
//= i32 IDirect3DDevice8_GetDepthStencilSurface(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_GetDepthStencilSurface(_this: u32, to: u32) -> i32 {
    let depth = device().targets.1;
    if depth == 0 {
        write(to, 0u32);
        return 0x8876_0866u32 as i32;
    }
    com::give(to, depth);
    0
}
//= i32 IDirect3DDevice8_SetRenderTarget(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_SetRenderTarget(_this: u32, color: u32, depth: u32) -> i32 {
    let d = device();
    if color != 0 {
        let s = *surface(color);
        d.targets.0 = if s.target {
            s.id
        } else if color == d.back {
            1
        } else {
            s.id | (s.level << 24)
        };
        d.viewport = [0, 0, s.width, s.height, 0, 1f32.to_bits()];
        command(op::VIEWPORT, &d.viewport);
    }
    let d = device();
    d.targets.1 = depth;
    command(op::SET_TARGET, &[d.targets.0, depth]);
    0
}

fn create_texture(width: u32, height: u32, levels: u32, usage: u32, format: u32, to: u32) -> i32 {
    let full = 32 - width.max(height).max(1).leading_zeros();
    let levels = if levels == 0 { full } else { levels.min(full) };
    let object = com::create("IDirect3DTexture8");
    command(op::TEXTURE, &[object, width, height, levels, format, usage & 1]);
    let surfaces = (0..levels)
        .map(|l| {
            let s = new_surface((width >> l).max(1), (height >> l).max(1), format, usage, object, l);
            // What is drawn to is the page's.
            surface(s).target = usage & 1 != 0;
            s
        })
        .collect();
    device().textures.insert(object, Texture { levels: surfaces });
    write(to, object);
    0
}
//= i32 IDirect3DDevice8_CreateTexture(ptr, i32, i32, i32, i32, i32, i32, ptr)
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn x_IDirect3DDevice8_CreateTexture(
    _this: u32,
    width: u32,
    height: u32,
    levels: u32,
    usage: u32,
    format: u32,
    _pool: u32,
    to: u32,
) -> i32 {
    create_texture(width, height, levels, usage, format, to)
}
//= i32 IDirect3DDevice8_CreateRenderTarget(ptr, i32, i32, i32, i32, i32, ptr)
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn x_IDirect3DDevice8_CreateRenderTarget(
    _this: u32,
    width: u32,
    height: u32,
    format: u32,
    _samples: u32,
    _lockable: u32,
    to: u32,
) -> i32 {
    write(to, new_target(width, height, format, 1));
    0
}
//= i32 IDirect3DDevice8_CreateDepthStencilSurface(ptr, i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_CreateDepthStencilSurface(
    _this: u32,
    width: u32,
    height: u32,
    format: u32,
    _samples: u32,
    to: u32,
) -> i32 {
    write(to, new_target(width, height, format, 2));
    0
}
//= i32 IDirect3DDevice8_CreateImageSurface(ptr, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_CreateImageSurface(
    _this: u32,
    width: u32,
    height: u32,
    format: u32,
    to: u32,
) -> i32 {
    let s = new_surface(width, height, format, 0, 0, 0);
    let s_ = surface(s);
    (s_.id, s_.target) = (0, false);
    write(to, s);
    0
}

fn level(texture: u32, n: u32) -> Option<u32> {
    device().textures.get(&texture)?.levels.get(n as usize).copied()
}
//= i32 IDirect3DTexture8_GetLevelCount(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture8_GetLevelCount(this: u32) -> i32 {
    device().textures.get(&this).map_or(0, |t| t.levels.len() as i32)
}
//= i32 IDirect3DTexture8_GetSurfaceLevel(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture8_GetSurfaceLevel(this: u32, n: u32, to: u32) -> i32 {
    match level(this, n) {
        Some(s) => {
            com::give(to, s);
            0
        }
        None => INVALID,
    }
}

/// `D3DSURFACE_DESC`.
fn describe(object: u32, to: u32) {
    let s = *surface(object);
    let size = pitch(s.format, s.width) * rows(s.format, s.height);
    for (i, v) in [s.format, 1, s.usage, 1, size, 0, s.width, s.height].iter().enumerate() {
        write(to + 4 * i as u32, *v);
    }
}
//= i32 IDirect3DSurface8_GetDesc(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DSurface8_GetDesc(this: u32, to: u32) -> i32 {
    describe(this, to);
    0
}
//= i32 IDirect3DTexture8_GetLevelDesc(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture8_GetLevelDesc(this: u32, n: u32, to: u32) -> i32 {
    match level(this, n) {
        Some(s) => {
            describe(s, to);
            0
        }
        None => INVALID,
    }
}
//= i32 IDirect3DSurface8_LockRect(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DSurface8_LockRect(this: u32, locked: u32, rect: u32, _flags: u32) -> i32 {
    let s = *surface(this);
    if s.target {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Ordering::Relaxed) {
            log("binlift: what is drawn cannot be read back yet; a locked target reads as black");
        }
    }
    let mut at = data_of(this);
    if rect != 0 {
        let (x, y) = (read::<u32>(rect), read::<u32>(rect + 4));
        let across = if compressed(s.format) { pitch(s.format, x) } else { x * pitch(s.format, 1) };
        at += rows(s.format, y) * pitch(s.format, s.width) + across;
    }
    write(locked, pitch(s.format, s.width));
    write(locked + 4, at);
    0
}
//= i32 IDirect3DSurface8_UnlockRect(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DSurface8_UnlockRect(this: u32) -> i32 {
    upload(this);
    0
}
//= i32 IDirect3DTexture8_LockRect(ptr, i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture8_LockRect(this: u32, n: u32, locked: u32, rect: u32, flags: u32) -> i32 {
    match level(this, n) {
        Some(s) => x_IDirect3DSurface8_LockRect(s, locked, rect, flags),
        None => INVALID,
    }
}
//= i32 IDirect3DTexture8_UnlockRect(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture8_UnlockRect(this: u32, n: u32) -> i32 {
    if let Some(s) = level(this, n) {
        upload(s);
    }
    0
}
//= i32 IDirect3DDevice8_CopyRects(ptr, ptr, ptr, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_CopyRects(
    _this: u32,
    from: u32,
    rects: u32,
    count: u32,
    to: u32,
    points: u32,
) -> i32 {
    let (source, target) = (*surface(from), *surface(to));
    let all = [0, 0, source.width, source.height];
    for i in 0..count.max(1) {
        let r: [u32; 4] = if count == 0 { all } else { read(rects + 16 * i) };
        let at: [u32; 2] = if count == 0 || points == 0 { [r[0], r[1]] } else { read(points + 8 * i) };
        if source.target || target.target {
            // Between what the page has.
            let id = |s: &Surface| if s.usage & 1 != 0 && !s.target { s.id | (s.level << 24) } else { s.id };
            command(op::COPY, &[id(&source), id(&target), r[0], r[1], at[0], at[1], r[2] - r[0], r[3] - r[1]]);
            continue;
        }
        let (from_at, to_at) = (data_of(from), data_of(to));
        let step = if compressed(source.format) { 4 } else { 1 };
        let x = |v: u32| if step == 4 { pitch(source.format, v) } else { v * pitch(source.format, 1) };
        let width = pitch(source.format, r[2] - r[0]);
        for y in (0..r[3] - r[1]).step_by(step) {
            let a = from_at + rows(source.format, r[1] + y) * pitch(source.format, source.width) + x(r[0]);
            let b = to_at + rows(target.format, at[1] + y) * pitch(target.format, target.width) + x(at[0]);
            let row = bytes(a, width).to_vec();
            bytes(b, width).copy_from_slice(&row);
        }
    }
    if !target.target {
        upload(to);
    }
    0
}
//= i32 IDirect3DDevice8_UpdateTexture(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_UpdateTexture(this: u32, from: u32, to: u32) -> i32 {
    for n in 0.. {
        let (Some(a), Some(b)) = (level(from, n), level(to, n)) else { break };
        x_IDirect3DDevice8_CopyRects(this, a, 0, 0, b, 0);
    }
    0
}

// ---- Buffers --------------------------------------------------------------------

fn new_buffer(interface: &str, length: u32, format: u32, to: u32) -> i32 {
    let object = com::create(interface);
    device().buffers.insert(object, Buffer { data: alloc(length), length, format });
    write(to, object);
    0
}
//= i32 IDirect3DDevice8_CreateVertexBuffer(ptr, i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_CreateVertexBuffer(
    _this: u32,
    length: u32,
    _usage: u32,
    fvf: u32,
    _pool: u32,
    to: u32,
) -> i32 {
    new_buffer("IDirect3DVertexBuffer8", length, fvf, to)
}
//= i32 IDirect3DDevice8_CreateIndexBuffer(ptr, i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_CreateIndexBuffer(
    _this: u32,
    length: u32,
    _usage: u32,
    format: u32,
    _pool: u32,
    to: u32,
) -> i32 {
    new_buffer("IDirect3DIndexBuffer8", length, format, to)
}
//= i32 IDirect3DVertexBuffer8_Lock(ptr, i32, i32, ptr, i32)
//= i32 IDirect3DIndexBuffer8_Lock(ptr, i32, i32, ptr, i32) = x_IDirect3DVertexBuffer8_Lock
#[no_mangle]
pub extern "C" fn x_IDirect3DVertexBuffer8_Lock(this: u32, offset: u32, _size: u32, to: u32, _flags: u32) -> i32 {
    let Some(b) = device().buffers.get(&this) else { return INVALID };
    write(to, b.data + offset);
    0
}
//= i32 IDirect3DVertexBuffer8_Unlock(ptr)
//= i32 IDirect3DIndexBuffer8_Unlock(ptr) = x_IDirect3DVertexBuffer8_Unlock
#[no_mangle]
pub extern "C" fn x_IDirect3DVertexBuffer8_Unlock(_this: u32) -> i32 {
    0
}

// ---- State ----------------------------------------------------------------------

//= i32 IDirect3DDevice8_SetRenderState(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_SetRenderState(_this: u32, what: u32, value: u32) -> i32 {
    device().states.insert(what, value);
    command(op::STATE, &[what, value]);
    0
}
//= i32 IDirect3DDevice8_GetRenderState(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_GetRenderState(_this: u32, what: u32, to: u32) -> i32 {
    write(to, device().states.get(&what).copied().unwrap_or(0));
    0
}
//= i32 IDirect3DDevice8_SetTextureStageState(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_SetTextureStageState(_this: u32, stage: u32, what: u32, value: u32) -> i32 {
    device().stages.insert((stage, what), value);
    command(op::STAGE, &[stage, what, value]);
    0
}
//= i32 IDirect3DDevice8_GetTextureStageState(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_GetTextureStageState(_this: u32, stage: u32, what: u32, to: u32) -> i32 {
    write(to, device().stages.get(&(stage, what)).copied().unwrap_or(0));
    0
}
//= i32 IDirect3DDevice8_SetTransform(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_SetTransform(_this: u32, which: u32, matrix: u32) -> i32 {
    let m: [u32; 16] = read(matrix);
    device().transforms.insert(which, m);
    let mut w = vec![which];
    w.extend(m);
    command(op::TRANSFORM, &w);
    0
}
//= i32 IDirect3DDevice8_GetTransform(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_GetTransform(_this: u32, which: u32, to: u32) -> i32 {
    let one = 1f32.to_bits();
    let identity = std::array::from_fn(|i| if i % 5 == 0 { one } else { 0 });
    write::<[u32; 16]>(to, device().transforms.get(&which).copied().unwrap_or(identity));
    0
}
//= i32 IDirect3DDevice8_MultiplyTransform(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_MultiplyTransform(this: u32, which: u32, matrix: u32) -> i32 {
    let m = alloc(128);
    x_IDirect3DDevice8_GetTransform(this, which, m);
    let (a, b): ([f32; 16], [f32; 16]) = (read(matrix), read(m));
    let product: [f32; 16] = std::array::from_fn(|i| (0..4).map(|k| a[i / 4 * 4 + k] * b[k * 4 + i % 4]).sum());
    write(m + 64, product);
    x_IDirect3DDevice8_SetTransform(this, which, m + 64);
    free(m);
    0
}
//= i32 IDirect3DDevice8_SetViewport(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_SetViewport(_this: u32, at: u32) -> i32 {
    let v: [u32; 6] = read(at);
    device().viewport = v;
    command(op::VIEWPORT, &v);
    0
}
//= i32 IDirect3DDevice8_GetViewport(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_GetViewport(_this: u32, to: u32) -> i32 {
    write(to, device().viewport);
    0
}
//= i32 IDirect3DDevice8_SetMaterial(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_SetMaterial(_this: u32, at: u32) -> i32 {
    let m: [u32; 17] = read(at);
    device().material = m;
    command(op::MATERIAL, &m);
    0
}
//= i32 IDirect3DDevice8_GetMaterial(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_GetMaterial(_this: u32, to: u32) -> i32 {
    write(to, device().material);
    0
}
//= i32 IDirect3DDevice8_SetLight(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_SetLight(_this: u32, n: u32, at: u32) -> i32 {
    let mut w = vec![n];
    w.extend(words(at, 26));
    command(op::LIGHT, &w);
    0
}
//= i32 IDirect3DDevice8_LightEnable(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_LightEnable(_this: u32, n: u32, on: u32) -> i32 {
    command(op::LIGHT_ENABLE, &[n, on]);
    0
}
//= i32 IDirect3DDevice8_SetClipPlane(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_SetClipPlane(_this: u32, _n: u32, _plane: u32) -> i32 {
    0
}
//= i32 IDirect3DDevice8_SetTexture(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_SetTexture(_this: u32, stage: u32, texture: u32) -> i32 {
    if let Some(b) = device().bound.get_mut(stage as usize) {
        *b = texture;
        command(op::TEXTURE_AT, &[stage, texture]);
    }
    0
}
//= i32 IDirect3DDevice8_GetTexture(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_GetTexture(_this: u32, stage: u32, to: u32) -> i32 {
    match device().bound.get(stage as usize) {
        Some(&t) if t != 0 => com::give(to, t),
        _ => write(to, 0u32),
    }
    0
}

//= i32 IDirect3DDevice8_BeginStateBlock(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_BeginStateBlock(_this: u32) -> i32 {
    device().recording = Some(Vec::new());
    0
}
//= i32 IDirect3DDevice8_EndStateBlock(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_EndStateBlock(_this: u32, to: u32) -> i32 {
    let d = device();
    let Some(block) = d.recording.take() else { return INVALID };
    d.next_block += 1;
    d.blocks.insert(d.next_block, block);
    write(to, d.next_block);
    0
}
//= i32 IDirect3DDevice8_ApplyStateBlock(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_ApplyStateBlock(_this: u32, block: u32) -> i32 {
    let d = device();
    let Some(b) = d.blocks.get(&block) else { return INVALID };
    d.commands.extend_from_slice(b);
    0
}
//= i32 IDirect3DDevice8_DeleteStateBlock(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_DeleteStateBlock(_this: u32, block: u32) -> i32 {
    device().blocks.remove(&block);
    0
}

// ---- Vertex shaders -------------------------------------------------------------

//= i32 IDirect3DDevice8_CreateVertexShader(ptr, ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_CreateVertexShader(
    _this: u32,
    declaration: u32,
    function: u32,
    to: u32,
    _usage: u32,
) -> i32 {
    let until = |at: u32, end: u32| {
        let mut n = 0;
        while at != 0 && read::<u32>(at + 4 * n) != end {
            n += 1;
        }
        words(at, n)
    };
    let tokens = until(declaration, 0xffff_ffff);
    let code = until(function, 0x0000_ffff);
    device().shaders += 1;
    // The top bit and the lowest, which no format of vertices has.
    let handle = 0x8000_0001 + 2 * device().shaders;
    let mut w = vec![handle, tokens.len() as u32];
    w.extend(tokens);
    w.extend(code);
    command(op::NEW_SHADER, &w);
    write(to, handle);
    0
}
//= i32 IDirect3DDevice8_SetVertexShader(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_SetVertexShader(_this: u32, handle: u32) -> i32 {
    device().shader = handle;
    command(op::SHADER, &[handle]);
    0
}
//= i32 IDirect3DDevice8_DeleteVertexShader(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_DeleteVertexShader(_this: u32, _handle: u32) -> i32 {
    0
}
//= i32 IDirect3DDevice8_SetVertexShaderConstant(ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_SetVertexShaderConstant(_this: u32, start: u32, at: u32, count: u32) -> i32 {
    let mut w = vec![start];
    w.extend(words(at, 4 * count));
    command(op::CONSTANTS, &w);
    0
}

// ---- Drawing --------------------------------------------------------------------

fn vertices(primitive: u32, primitives: u32) -> u32 {
    match primitive {
        1 => primitives,
        2 => primitives * 2,
        3 => primitives + 1,
        4 => primitives * 3,
        _ => primitives + 2,
    }
}

/// `count` vertices at `data`, and `indices` of them, `wide` bytes each and
/// less `base`, or all in order if `indices` is 0.
fn draw(primitive: u32, data: u32, count: u32, stride: u32, indices: u32, index_count: u32, wide: u32, base: u32) {
    let mut w = vec![primitive, count, stride, if indices == 0 { 0 } else { index_count }];
    append(&mut w, data, count * stride);
    if indices != 0 {
        w.extend((0..index_count).map(|i| {
            let n = if wide == 2 { read::<u16>(indices + 2 * i) as u32 } else { read::<u32>(indices + 4 * i) };
            n.wrapping_sub(base)
        }));
    }
    command(op::DRAW, &w);
    if device().commands.len() > 1 << 20 {
        flush();
    }
}

//= i32 IDirect3DDevice8_SetStreamSource(ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_SetStreamSource(_this: u32, n: u32, buffer: u32, stride: u32) -> i32 {
    if n == 0 {
        device().stream = (buffer, stride);
    }
    0
}
//= i32 IDirect3DDevice8_SetIndices(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_SetIndices(_this: u32, buffer: u32, base: u32) -> i32 {
    device().indices = (buffer, base);
    0
}
//= i32 IDirect3DDevice8_DrawPrimitive(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_DrawPrimitive(_this: u32, primitive: u32, start: u32, primitives: u32) -> i32 {
    let (buffer, stride) = device().stream;
    let Some(&b) = device().buffers.get(&buffer) else { return INVALID };
    let count = vertices(primitive, primitives);
    if (start + count) * stride > b.length {
        return INVALID;
    }
    draw(primitive, b.data + start * stride, count, stride, 0, 0, 0, 0);
    0
}
//= i32 IDirect3DDevice8_DrawIndexedPrimitive(ptr, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_DrawIndexedPrimitive(
    _this: u32,
    primitive: u32,
    least: u32,
    count: u32,
    start: u32,
    primitives: u32,
) -> i32 {
    let (buffer, stride) = device().stream;
    let (index_buffer, base) = device().indices;
    let (Some(&v), Some(&i)) = (device().buffers.get(&buffer), device().buffers.get(&index_buffer)) else {
        return INVALID;
    };
    let wide = if i.format == 101 { 2 } else { 4 };
    let n = vertices(primitive, primitives);
    if (base + least + count) * stride > v.length || (start + n) * wide > i.length {
        return INVALID;
    }
    draw(primitive, v.data + (base + least) * stride, count, stride, i.data + start * wide, n, wide, least);
    0
}
//= i32 IDirect3DDevice8_DrawPrimitiveUP(ptr, i32, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice8_DrawPrimitiveUP(
    _this: u32,
    primitive: u32,
    primitives: u32,
    data: u32,
    stride: u32,
) -> i32 {
    draw(primitive, data, vertices(primitive, primitives), stride, 0, 0, 0, 0);
    0
}
//= i32 IDirect3DDevice8_DrawIndexedPrimitiveUP(ptr, i32, i32, i32, i32, ptr, i32, ptr, i32)
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn x_IDirect3DDevice8_DrawIndexedPrimitiveUP(
    _this: u32,
    primitive: u32,
    least: u32,
    count: u32,
    primitives: u32,
    indices: u32,
    format: u32,
    data: u32,
    stride: u32,
) -> i32 {
    let wide = if format == 101 { 2 } else { 4 };
    draw(primitive, data + least * stride, count, stride, indices, vertices(primitive, primitives), wide, least);
    0
}
//= i32 IDirect3DDevice8_Clear(ptr, i32, ptr, i32, i32, float, i32)
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn x_IDirect3DDevice8_Clear(
    _this: u32,
    count: u32,
    rects: u32,
    flags: u32,
    color: u32,
    z: f32,
    stencil: u32,
) -> i32 {
    let mut w = vec![flags, color, z.to_bits(), stencil];
    w.extend(words(rects, 4 * count.min(if rects == 0 { 0 } else { count })));
    command(op::CLEAR, &w);
    0
}

// ---- What every resource has ----------------------------------------------------

//= i32 IDirect3DSurface8_GetType(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DSurface8_GetType(_this: u32) -> i32 {
    1
}
//= i32 IDirect3DTexture8_GetType(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture8_GetType(_this: u32) -> i32 {
    3
}
//= i32 IDirect3DVertexBuffer8_GetType(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DVertexBuffer8_GetType(_this: u32) -> i32 {
    6
}
//= i32 IDirect3DIndexBuffer8_GetType(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DIndexBuffer8_GetType(_this: u32) -> i32 {
    7
}
//= i32 IDirect3DSurface8_GetDevice(ptr, ptr)
//= i32 IDirect3DTexture8_GetDevice(ptr, ptr) = x_IDirect3DSurface8_GetDevice
//= i32 IDirect3DVertexBuffer8_GetDevice(ptr, ptr) = x_IDirect3DSurface8_GetDevice
//= i32 IDirect3DIndexBuffer8_GetDevice(ptr, ptr) = x_IDirect3DSurface8_GetDevice
#[no_mangle]
pub extern "C" fn x_IDirect3DSurface8_GetDevice(_this: u32, to: u32) -> i32 {
    com::give(to, device().object);
    0
}

//= i32 IDirect3DSurface8_SetPriority(ptr, i32)
//= i32 IDirect3DTexture8_SetPriority(ptr, i32) = x_IDirect3DSurface8_SetPriority
//= i32 IDirect3DVertexBuffer8_SetPriority(ptr, i32) = x_IDirect3DSurface8_SetPriority
//= i32 IDirect3DIndexBuffer8_SetPriority(ptr, i32) = x_IDirect3DSurface8_SetPriority
#[no_mangle]
pub extern "C" fn x_IDirect3DSurface8_SetPriority(_this: u32, _priority: u32) -> i32 {
    0
}

//= i32 IDirect3DSurface8_GetPriority(ptr)
//= i32 IDirect3DTexture8_GetPriority(ptr) = x_IDirect3DSurface8_GetPriority
//= i32 IDirect3DVertexBuffer8_GetPriority(ptr) = x_IDirect3DSurface8_GetPriority
//= i32 IDirect3DIndexBuffer8_GetPriority(ptr) = x_IDirect3DSurface8_GetPriority
#[no_mangle]
pub extern "C" fn x_IDirect3DSurface8_GetPriority(_this: u32) -> i32 {
    0
}

//= i32 IDirect3DSurface8_PreLoad(ptr)
//= i32 IDirect3DTexture8_PreLoad(ptr) = x_IDirect3DSurface8_PreLoad
//= i32 IDirect3DVertexBuffer8_PreLoad(ptr) = x_IDirect3DSurface8_PreLoad
//= i32 IDirect3DIndexBuffer8_PreLoad(ptr) = x_IDirect3DSurface8_PreLoad
#[no_mangle]
pub extern "C" fn x_IDirect3DSurface8_PreLoad(_this: u32) -> i32 {
    0
}

/// `D3DVERTEXBUFFER_DESC` and, without its last word, `D3DINDEXBUFFER_DESC`.
fn describe_buffer(object: u32, to: u32, vertices: bool) -> i32 {
    let Some(b) = device().buffers.get(&object) else { return INVALID };
    let head = [if vertices { 100 } else { b.format }, if vertices { 6 } else { 7 }, 0, 0, b.length];
    for (i, v) in head.iter().enumerate() {
        write(to + 4 * i as u32, *v);
    }
    if vertices {
        write(to + 20, b.format);
    }
    0
}
//= i32 IDirect3DVertexBuffer8_GetDesc(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DVertexBuffer8_GetDesc(this: u32, to: u32) -> i32 {
    describe_buffer(this, to, true)
}
//= i32 IDirect3DIndexBuffer8_GetDesc(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DIndexBuffer8_GetDesc(this: u32, to: u32) -> i32 {
    describe_buffer(this, to, false)
}
//= i32 IDirect3DTexture8_SetLOD(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture8_SetLOD(_this: u32, _lod: u32) -> i32 {
    0
}
//= i32 IDirect3DTexture8_GetLOD(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture8_GetLOD(_this: u32) -> i32 {
    0
}
//= i32 IDirect3DTexture8_AddDirtyRect(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture8_AddDirtyRect(_this: u32, _rect: u32) -> i32 {
    0
}
