//! Direct3D 9. As for version 8, the objects and the state are kept here and the
//! page draws; the commands go the same way, and `d3d9.js` runs them.
//!
//! All state is in one array of words, in units of what a program sets at once.
//! That makes a state block a copy of some units, and what a draw sends to the
//! page those units that have changed since the last one.

use crate::com;
use crate::core::{global, *};
use crate::d3d8::{command, flush};
use crate::host::{self, log};
use std::collections::BTreeMap;

/// The commands besides those of version 8, as `d3d9.js` numbers them.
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
    pub const BUFFER: u32 = 44;
    pub const DRAW: u32 = 45;
    pub const STRETCH: u32 = 46;
    pub const FILL: u32 = 47;
    pub const MIPMAPS: u32 = 48;
}

const INVALID: i32 = 0x8876_086cu32 as i32;
const NOT_AVAILABLE: i32 = 0x8876_086au32 as i32;
const NOT_FOUND: i32 = 0x8876_0866u32 as i32;

/// Where each kind of state begins in the array.
pub(crate) mod at {
    pub const RENDER: u32 = 0;
    pub const STAGE: u32 = 256;
    /// Sixteen samplers of pixels, then four of vertices, 14 words each.
    pub const SAMPLER: u32 = STAGE + 8 * 33;
    pub const TRANSFORM: u32 = SAMPLER + 20 * 14;
    pub const VIEWPORT: u32 = TRANSFORM + 512 * 16;
    pub const SCISSOR: u32 = VIEWPORT + 6;
    pub const MATERIAL: u32 = SCISSOR + 4;
    pub const LIGHT: u32 = MATERIAL + 17;
    pub const LIT: u32 = LIGHT + 32 * 26;
    pub const CLIP: u32 = LIT + 32;
    pub const FVF: u32 = CLIP + 6 * 4;
    pub const DECLARATION: u32 = FVF + 1;
    pub const VERTEX_SHADER: u32 = DECLARATION + 1;
    pub const PIXEL_SHADER: u32 = VERTEX_SHADER + 1;
    pub const TEXTURE: u32 = PIXEL_SHADER + 1;
    /// Buffer, offset, stride and frequency.
    pub const STREAM: u32 = TEXTURE + 20;
    pub const INDICES: u32 = STREAM + 16 * 4;
    pub const VERTEX_FLOATS: u32 = INDICES + 1;
    pub const PIXEL_FLOATS: u32 = VERTEX_FLOATS + 256 * 4;
    pub const VERTEX_INTEGERS: u32 = PIXEL_FLOATS + 224 * 4;
    pub const PIXEL_INTEGERS: u32 = VERTEX_INTEGERS + 16 * 4;
    pub const VERTEX_BOOLEANS: u32 = PIXEL_INTEGERS + 16 * 4;
    pub const PIXEL_BOOLEANS: u32 = VERTEX_BOOLEANS + 16;
    pub const END: u32 = PIXEL_BOOLEANS + 16;
}

/// Each kind of state with the size of its units.
const KINDS: [(u32, u32); 23] = [
    (at::RENDER, 1),
    (at::STAGE, 1),
    (at::SAMPLER, 1),
    (at::TRANSFORM, 16),
    (at::VIEWPORT, 6),
    (at::SCISSOR, 4),
    (at::MATERIAL, 17),
    (at::LIGHT, 26),
    (at::LIT, 1),
    (at::CLIP, 4),
    (at::FVF, 1),
    (at::DECLARATION, 1),
    (at::VERTEX_SHADER, 1),
    (at::PIXEL_SHADER, 1),
    (at::TEXTURE, 1),
    (at::STREAM, 4),
    (at::INDICES, 1),
    (at::VERTEX_FLOATS, 4),
    (at::PIXEL_FLOATS, 4),
    (at::VERTEX_INTEGERS, 4),
    (at::PIXEL_INTEGERS, 4),
    (at::VERTEX_BOOLEANS, 1),
    (at::PIXEL_BOOLEANS, 1),
];

/// The kind that a word belongs to: where it begins and the size of a unit.
fn kind(word: u32) -> (u32, u32) {
    KINDS[KINDS.partition_point(|k| k.0 <= word) - 1]
}

/// Whether the first word of a unit names an object.
fn is_object(unit: u32) -> bool {
    (at::DECLARATION..=at::INDICES).contains(&unit)
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Flat,
    Cube,
    Volume,
}

/// One picture: a surface, or a level of a face of a texture.
#[derive(Clone, Copy)]
struct Piece {
    /// What the page knows it as, or 0 if it is only memory.
    id: u32,
    level: u32,
    face: u32,
    width: u32,
    height: u32,
    depth: u32,
    format: u32,
    usage: u32,
    pool: u32,
    /// Its bytes in the program's memory, made when first needed.
    data: u32,
    /// The part that is locked to be written: x, y, z, width, height, depth.
    locked: Option<[u32; 6]>,
}

impl Piece {
    fn pitch(&self) -> u32 {
        pitch(self.format, self.width)
    }
    fn slice(&self) -> u32 {
        self.pitch() * rows(self.format, self.height)
    }
    /// The level and face as one number.
    fn part(&self) -> u32 {
        self.level | self.face << 8
    }
    fn bytes(&mut self) -> u32 {
        if self.data == 0 {
            self.data = alloc(self.slice() * self.depth);
        }
        self.data
    }
    fn all(&self) -> [u32; 6] {
        [0, 0, 0, self.width, self.height, self.depth]
    }
}

struct Texture {
    shape: Shape,
    levels: u32,
    usage: u32,
    pieces: Vec<Piece>,
    /// The surfaces and volumes of the pieces, as far as they were asked for.
    objects: Vec<u32>,
    lod: u32,
}

#[derive(Clone, Copy)]
enum Surface {
    Own(Piece),
    Of(u32, u32),
}

#[derive(Clone, Copy)]
struct Buffer {
    data: u32,
    length: u32,
    usage: u32,
    /// The format of vertices, or of indices.
    format: u32,
    pool: u32,
    indices: bool,
    /// The bytes to send when it is unlocked, and how it was locked.
    locked: Option<(u32, u32, u32)>,
}

/// Units with their values.
struct Block {
    values: Vec<u32>,
    set: Vec<bool>,
}

impl Block {
    fn new() -> Block {
        Block { values: vec![0; at::END as usize], set: vec![false; at::END as usize] }
    }
}

#[derive(Default)]
struct Device {
    object: u32,
    factory: u32,
    chain: u32,
    window: u32,
    /// `D3DPRESENT_PARAMETERS`.
    parameters: [u32; 14],
    size: (u32, u32),
    state: Vec<u32>,
    changed: Vec<bool>,
    changes: Vec<u32>,
    recording: Option<Block>,
    blocks: BTreeMap<u32, Block>,
    surfaces: BTreeMap<u32, Surface>,
    textures: BTreeMap<u32, Texture>,
    buffers: BTreeMap<u32, Buffer>,
    /// The tokens of shaders and the elements of declarations.
    codes: BTreeMap<u32, Vec<u32>>,
    queries: BTreeMap<u32, u32>,
    /// How often the device itself holds an object. The program does not see
    /// these references, but the object stays for them.
    held: BTreeMap<u32, u32>,
    back: u32,
    depth: u32,
    targets: [u32; 5],
}

fn device() -> &'static mut Device {
    global!(DEVICE: Device = Device::default())
}

const fn four(s: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*s)
}
const DXT: [u32; 5] = [four(b"DXT1"), four(b"DXT2"), four(b"DXT3"), four(b"DXT4"), four(b"DXT5")];

fn compressed(format: u32) -> bool {
    DXT.contains(&format)
}

/// Bytes of a pixel, or of a block of 4 by 4, or 0 if the format is not known.
fn unit(format: u32) -> u32 {
    match format {
        f if f == DXT[0] => 8,
        f if compressed(f) => 16,
        28 | 50 => 1,
        23..=26 | 30 | 51 | 60 | 81 | 111 => 2,
        20 => 3,
        21 | 22 | 31..=35 | 63 | 112 | 114 => 4,
        36 | 113 | 115 => 8,
        116 => 16,
        _ => 0,
    }
}
fn is_depth(format: u32) -> bool {
    matches!(format, 70 | 71 | 73 | 75 | 77 | 79 | 80 | 82 | 83)
}
/// Bytes of a row of pixels, or of blocks.
fn pitch(format: u32, width: u32) -> u32 {
    unit(format) * if compressed(format) { width.div_ceil(4) } else { width }
}
fn rows(format: u32, height: u32) -> u32 {
    if compressed(format) {
        height.div_ceil(4)
    } else {
        height
    }
}

// ---- Objects and who holds them ----------------------------------------------

/// The object that counts the references to this one: a level has its texture's.
pub fn counted(object: u32) -> u32 {
    match device().surfaces.get(&object) {
        Some(Surface::Of(texture, _)) => *texture,
        _ => object,
    }
}

fn hold(object: u32) {
    if object != 0 {
        *device().held.entry(counted(object)).or_insert(0) += 1;
    }
}

fn let_go(object: u32) {
    let object = counted(object);
    let Some(n) = device().held.get_mut(&object) else { return };
    *n -= 1;
    if *n == 0 {
        device().held.remove(&object);
        if com::references(object) == 0 {
            released(object);
        }
    }
}

/// The program has given up its last reference: free what the object had,
/// unless the device still uses it. Its address is not used again.
pub fn released(object: u32) {
    let d = device();
    if d.held.contains_key(&object) {
        return;
    }
    if let Some(t) = d.textures.remove(&object) {
        for p in t.pieces.iter().filter(|p| p.data != 0) {
            free(p.data);
        }
        for o in &t.objects {
            d.surfaces.remove(o);
        }
    } else if let Some(Surface::Own(p)) = d.surfaces.get(&object).copied() {
        // The back buffer and its depth are the device's until the next reset.
        if object == d.back || object == d.depth {
            return;
        }
        d.surfaces.remove(&object);
        if p.data != 0 {
            free(p.data);
        }
    } else if let Some(b) = d.buffers.remove(&object) {
        free(b.data);
    } else if let Some(b) = d.blocks.remove(&object) {
        for i in (at::DECLARATION..=at::INDICES).filter(|i| b.set[*i as usize]) {
            let_go(b.values[i as usize]);
        }
        return;
    } else if d.codes.remove(&object).is_none() {
        d.queries.remove(&object);
        return;
    }
    command(op::FREE, &[object]);
}

/// Whether an object of this interface is what an identifier asks for, of which
/// the first word is enough.
pub fn answers(interface: &str, id: u32) -> bool {
    let own = match interface {
        "IDirect3D9" => 0x81bd_cbca,
        "IDirect3DDevice9" => 0xd022_3b96,
        "IDirect3DSurface9" => 0x0cfb_af3a,
        "IDirect3DTexture9" => 0x85c3_1227,
        "IDirect3DCubeTexture9" => 0xfff3_2f81,
        "IDirect3DVolumeTexture9" => 0x2518_526c,
        "IDirect3DVolume9" => 0x24f4_16e6,
        "IDirect3DVertexBuffer9" => 0xb64b_b1b5,
        "IDirect3DIndexBuffer9" => 0x7c9d_d65e,
        "IDirect3DVertexDeclaration9" => 0xdd13_c59c,
        "IDirect3DVertexShader9" => 0xefc5_557e,
        "IDirect3DPixelShader9" => 0x6d3b_dbdc,
        "IDirect3DStateBlock9" => 0xb07c_4fe5,
        "IDirect3DQuery9" => 0xd977_1460,
        "IDirect3DSwapChain9" => 0x7949_50f2,
        _ => return false,
    };
    let texture = interface.ends_with("Texture9");
    let resource = texture || interface.ends_with("Buffer9") || interface == "IDirect3DSurface9";
    id == own || id == 0 || (id == 0x580c_a87e && texture) || (id == 0x05ee_c05d && resource)
}

// ---- State ---------------------------------------------------------------------

fn get(word: u32) -> u32 {
    device().state[word as usize]
}

/// Set whole units, beginning at `word`.
fn set(word: u32, values: &[u32]) {
    let size = kind(word).1;
    for (i, new) in values.chunks_exact(size as usize).enumerate() {
        let unit = word + i as u32 * size;
        let range = unit as usize..(unit + size) as usize;
        let d = device();
        let object = is_object(unit);
        if let Some(b) = &mut d.recording {
            let old = if object && b.set[unit as usize] { b.values[unit as usize] } else { 0 };
            b.values[range].copy_from_slice(new);
            b.set[unit as usize] = true;
            if object {
                hold(new[0]);
                let_go(old);
            }
            continue;
        }
        if d.state[range.clone()] == *new {
            continue;
        }
        let old = d.state[unit as usize];
        d.state[range].copy_from_slice(new);
        if !std::mem::replace(&mut d.changed[unit as usize], true) {
            d.changes.push(unit);
        }
        if object {
            hold(new[0]);
            let_go(old);
        }
    }
}

/// Copy the units that a block has from the state.
fn capture(b: &mut Block) {
    for &(start, size) in &KINDS {
        let end = KINDS.iter().map(|k| k.0).find(|&s| s > start).unwrap_or(at::END);
        for unit in (start..end).step_by(size as usize).filter(|u| b.set[*u as usize]) {
            let range = unit as usize..(unit + size) as usize;
            let old = b.values[unit as usize];
            b.values[range.clone()].copy_from_slice(&device().state[range]);
            if is_object(unit) {
                hold(b.values[unit as usize]);
                let_go(old);
            }
        }
    }
}

/// Tell the page what has changed.
fn send_state() {
    let d = device();
    if d.changes.is_empty() {
        return;
    }
    let mut changes = std::mem::take(&mut d.changes);
    changes.sort_unstable();
    let mut i = 0;
    while i < changes.len() {
        let unit = changes[i];
        let (start, size) = kind(unit);
        d.changed[unit as usize] = false;
        let (n, values) = ((unit - start) / size, &d.state[unit as usize..(unit + size) as usize]);
        let with = |first: u32| [&[first], values].concat();
        i += 1;
        match start {
            at::RENDER => command(op::STATE, &[n, values[0]]),
            at::STAGE => command(op::STAGE, &[n / 33, n % 33, values[0]]),
            at::SAMPLER => {
                // Version 8 has these among the states of stages; 40 is new.
                const AS: [u32; 14] = [0, 13, 14, 25, 15, 16, 17, 18, 19, 20, 21, 40, 0, 0];
                if AS[n as usize % 14] != 0 {
                    command(op::STAGE, &[n / 14, AS[n as usize % 14], values[0]]);
                }
            }
            at::TRANSFORM => command(op::TRANSFORM, &with(n)),
            at::VIEWPORT => command(op::VIEWPORT, values),
            at::SCISSOR => command(op::SCISSOR, values),
            at::MATERIAL => command(op::MATERIAL, values),
            at::LIGHT => command(op::LIGHT, &with(n)),
            at::LIT => command(op::LIGHT_ENABLE, &[n, values[0]]),
            at::CLIP => command(op::CLIP, &with(n)),
            at::FVF | at::DECLARATION | at::VERTEX_SHADER | at::PIXEL_SHADER => {
                command(op::USE, &[start - at::FVF, values[0]])
            }
            at::TEXTURE => command(op::TEXTURE_AT, &[n, values[0]]),
            // Draws name these.
            at::STREAM | at::INDICES => {}
            _ => {
                // Constants, in runs.
                let mut end = unit + size;
                while i < changes.len() && changes[i] == end && kind(end).0 == start {
                    d.changed[end as usize] = false;
                    end += size;
                    i += 1;
                }
                let which = KINDS.iter().position(|k| k.0 == start).unwrap() - 17;
                let mut w = vec![which as u32, n];
                w.extend_from_slice(&d.state[unit as usize..end as usize]);
                command(op::CONSTANTS, &w);
            }
        }
    }
    changes.clear();
    d.changes = changes;
}

/// The state of a new device, or one that was reset.
fn defaults() {
    let d = device();
    let objects: Vec<u32> = if d.state.is_empty() {
        vec![]
    } else {
        (at::DECLARATION..=at::INDICES).filter(|&i| kind(i).0 != at::STREAM || (i - at::STREAM) % 4 == 0).map(get).collect()
    };
    let one = 1f32.to_bits();
    let mut s = vec![0u32; at::END as usize];
    #[rustfmt::skip]
    let states = [
        (7, (d.parameters[9] != 0) as u32), (8, 3), (9, 2), (14, 1), (16, 1), (19, 2), (20, 1), (22, 3), (23, 4), (25, 8), (37, one),
        (38, one), (53, 1), (54, 1), (55, 1), (56, 8), (58, !0), (59, !0), (60, !0), (136, 1), (137, 1), (141, 1), (142, 1),
        (145, 1), (146, 2), (154, one), (155, one), (158, one), (161, 1), (162, !0), (165, 0xbaad_cafe), (166, 64f32.to_bits()),
        (168, 15), (171, 1), (172, 3), (173, 1), (178, one), (179, one), (182, one), (186, 1), (187, 1), (188, 1), (189, 8), (190, 15),
        (191, 15), (192, 15), (193, !0), (207, 2), (208, 1), (209, 1),
    ];
    for (n, v) in states {
        s[(at::RENDER + n) as usize] = v;
    }
    for stage in 0..8u32 {
        let first = (stage == 0) as u32;
        let values =
            [(1, 1 + 3 * first), (2, 2), (3, 1), (4, 1 + first), (5, 2), (6, 1), (11, stage), (26, 1), (27, 1), (28, 1)];
        for (n, v) in values {
            s[(at::STAGE + 33 * stage + n) as usize] = v;
        }
    }
    for sampler in 0..20 {
        for n in [1, 2, 3, 5, 6, 10] {
            s[(at::SAMPLER + 14 * sampler + n) as usize] = 1;
        }
    }
    for matrix in 0..512 {
        for i in 0..4 {
            s[(at::TRANSFORM + 16 * matrix + 5 * i) as usize] = one;
        }
    }
    for i in 0..16 {
        s[(at::STREAM + 4 * i + 3) as usize] = 1;
    }
    let (width, height) = d.size;
    s[at::VIEWPORT as usize..][..6].copy_from_slice(&[0, 0, width, height, 0, one]);
    s[at::SCISSOR as usize..][..4].copy_from_slice(&[0, 0, width, height]);
    d.state = s;
    d.changed = vec![true; at::END as usize];
    d.changes.clear();
    d.recording = None;
    for &(start, size) in &KINDS {
        let end = KINDS.iter().map(|k| k.0).find(|&s| s > start).unwrap_or(at::END);
        // The page knows matrices that were never set as identities.
        let end = if start == at::TRANSFORM && d.object == 0 { start } else { end };
        d.changes.extend((start..end).step_by(size as usize));
    }
    if d.object == 0 {
        d.changed[at::TRANSFORM as usize..at::VIEWPORT as usize].fill(false);
    }
    for o in objects.into_iter().filter(|o| *o != 0) {
        let_go(o);
    }
}

// ---- The factory ------------------------------------------------------------------

//= i32 Direct3DCreate9(i32)
//= i32 D3DPERF_BeginEvent(i32, ptr) => 0
//= i32 D3DPERF_EndEvent() => 0
//= i32 D3DPERF_GetStatus() => 0
//= void D3DPERF_SetMarker(i32, ptr) => 0
//= void D3DPERF_SetOptions(i32) => 0
#[no_mangle]
pub extern "C" fn x_Direct3DCreate9(_version: u32) -> i32 {
    let d = device();
    if d.factory == 0 {
        d.factory = com::create("IDirect3D9");
    } else {
        com::add_ref(d.factory);
    }
    d.factory as i32
}

const MODES: [(u32, u32); 6] = [(640, 480), (800, 600), (1024, 768), (1280, 720), (1280, 1024), (1920, 1080)];

fn mode(to: u32, (width, height): (u32, u32), format: u32) {
    write(to, [width, height, 60, format]);
}
fn screen() -> (u32, u32) {
    (crate::user::SCREEN.0 as u32, crate::user::SCREEN.1 as u32)
}

//= i32 IDirect3D9_RegisterSoftwareDevice(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D9_RegisterSoftwareDevice(_this: u32, _initialize: u32) -> i32 {
    NOT_AVAILABLE
}
//= i32 IDirect3D9_GetAdapterCount(ptr)
//= i32 IDirect3D9_GetAdapterMonitor(ptr, i32) = x_IDirect3D9_GetAdapterMonitor
#[no_mangle]
pub extern "C" fn x_IDirect3D9_GetAdapterCount(_this: u32) -> i32 {
    1
}
#[no_mangle]
pub extern "C" fn x_IDirect3D9_GetAdapterMonitor(_this: u32, _adapter: u32) -> i32 {
    1
}
//= i32 IDirect3D9_GetAdapterIdentifier(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D9_GetAdapterIdentifier(_this: u32, _adapter: u32, _flags: u32, to: u32) -> i32 {
    bytes(to, 1100).fill(0);
    put_str(to, 512, b"d3d9.dll");
    put_str(to + 512, 512, b"WebGPU");
    put_str(to + 1024, 32, b"\\\\.\\DISPLAY1");
    write(to + 1064, [0x10deu32, 0x0250]);
    0
}
fn has_modes(format: u32) -> bool {
    format == 22 || format == 23
}
//= i32 IDirect3D9_GetAdapterModeCount(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3D9_GetAdapterModeCount(_this: u32, _adapter: u32, format: u32) -> i32 {
    if has_modes(format) {
        MODES.len() as i32
    } else {
        0
    }
}
//= i32 IDirect3D9_EnumAdapterModes(ptr, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D9_EnumAdapterModes(_this: u32, _adapter: u32, format: u32, n: u32, to: u32) -> i32 {
    match MODES.get(n as usize) {
        Some(&size) if has_modes(format) => {
            mode(to, size, format);
            0
        }
        _ => INVALID,
    }
}
//= i32 IDirect3D9_GetAdapterDisplayMode(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D9_GetAdapterDisplayMode(_this: u32, _adapter: u32, to: u32) -> i32 {
    mode(to, screen(), 22);
    0
}
//= i32 IDirect3D9_CheckDeviceType(ptr, i32, i32, i32, i32, i32)
//= i32 IDirect3D9_CheckDepthStencilMatch(ptr, i32, i32, i32, i32, i32) = x_IDirect3D9_CheckDeviceType
#[no_mangle]
pub extern "C" fn x_IDirect3D9_CheckDeviceType(_t: u32, _a: u32, _k: u32, _d: u32, _b: u32, _w: u32) -> i32 {
    0
}
//= i32 IDirect3D9_CheckDeviceFormat(ptr, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3D9_CheckDeviceFormat(
    _this: u32,
    _adapter: u32,
    _kind: u32,
    _display: u32,
    usage: u32,
    resource: u32,
    format: u32,
) -> i32 {
    let there = if usage & 2 != 0 {
        // Depth can be drawn to, but not read as a texture.
        is_depth(format) && resource == 1
    } else if usage & 1 != 0 {
        resource != 4 && drawable(format)
    } else if matches!(resource, 6 | 7) {
        matches!(format, 101 | 102)
    } else {
        unit(format) != 0 && !(resource == 4 && compressed(format))
    };
    if there {
        0
    } else {
        NOT_AVAILABLE
    }
}
/// The formats that can be drawn to.
fn drawable(format: u32) -> bool {
    matches!(format, 21..=25 | 31..=36 | 111..=116)
}
//= i32 IDirect3D9_CheckDeviceMultiSampleType(ptr, i32, i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D9_CheckDeviceMultiSampleType(
    _this: u32,
    _adapter: u32,
    _kind: u32,
    _format: u32,
    _windowed: u32,
    samples: u32,
    levels: u32,
) -> i32 {
    put(levels, 1u32);
    if samples == 0 {
        0
    } else {
        NOT_AVAILABLE
    }
}
//= i32 IDirect3D9_CheckDeviceFormatConversion(ptr, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3D9_CheckDeviceFormatConversion(_t: u32, _a: u32, _k: u32, from: u32, to: u32) -> i32 {
    if unit(from) != 0 && drawable(to) {
        0
    } else {
        NOT_AVAILABLE
    }
}

/// `D3DCAPS9`: shaders of version 3.
fn capabilities(to: u32) {
    let mut c = [0u32; 76];
    const FILTERS: u32 = 0x0303_0700;
    #[rustfmt::skip]
    let known = [
        (0, 1),
        (3, 0x6000_0000),               // dynamic textures, and making mipmaps
        (5, 0x8000_000f),
        (7, 0x0019_aff0),
        (8, 0x002f_cef2),
        (9, 0x0773_2191),
        (10, 0xff), (11, 0x3fff), (12, 0x3fff), (13, 0xff),
        (14, 0x0008_4208),
        (15, 0x0001_ec05),              // of any size, cubes and volumes, with mipmaps
        (16, FILTERS), (17, FILTERS), (18, FILTERS),
        (19, 0x3f), (20, 0x3f),
        (21, 0x1f),
        (22, 8192), (23, 8192), (24, 2048), (25, 8192), (26, 8192), (27, 16),
        (28, 1e10f32.to_bits()),
        (34, 0x1ff),
        (35, 0x0018_0008),
        (36, 0x03fe_ffff & !(3 << 21)), // no bumps in stages
        (37, 4), (38, 4),
        (39, 0x3b),
        (40, 8),
        (41, 4),
        (44, 64f32.to_bits()),
        (45, 0x0055_5555), (46, 0x00ff_ffff), (47, 8), (48, 508),
        (49, 0xfffe_0300), (50, 256), (51, 0xffff_0300), (52, 65504f32.to_bits()),
        (53, 0x11),                     // offsets of streams
        (58, 1),
        (59, 0x3ff),
        (60, 4),
        (61, FILTERS & 0x0300_0300),
        (62, 1), (63, 24), (64, 32), (65, 4),
        (66, 0x1f), (67, 24), (68, 32), (69, 4), (70, 512),
        (71, 0x0100_0100),
        (72, 65535), (73, 65535), (74, 4096), (75, 4096),
    ];
    for (n, v) in known {
        c[n] = v;
    }
    write(to, c);
}
//= i32 IDirect3D9_GetDeviceCaps(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D9_GetDeviceCaps(_this: u32, _adapter: u32, _kind: u32, to: u32) -> i32 {
    capabilities(to);
    0
}

/// The back and depth buffers, as `D3DPRESENT_PARAMETERS` asks for them.
fn buffers(at: u32) {
    let mut p: [u32; 14] = read(at);
    let d = device();
    let window = if p[7] != 0 { p[7] } else { d.window };
    if p[0] == 0 || p[1] == 0 {
        let rect = alloc(16);
        crate::user::x_GetClientRect(window, rect);
        (p[0], p[1]) = (read(rect + 8), read(rect + 12));
        free(rect);
    }
    if p[2] == 0 {
        p[2] = 22;
    }
    p[3] = p[3].max(1);
    write(at, p);
    d.parameters = p;
    let (width, height) = (p[0], p[1]);
    d.size = (width, height);
    command(op::DEVICE, &[width, height]);
    let old = (d.back, d.depth, d.targets);
    // The page shows what has the number 1.
    let back = new_surface(1, width, height, p[2], 1, 0);
    let depth = if p[9] != 0 { new_surface(0, width, height, p[10], 2, 0) } else { 0 };
    let d = device();
    (d.back, d.depth) = (back, depth);
    d.targets = [back, 0, 0, 0, depth];
    d.targets.into_iter().for_each(hold);
    old.2.into_iter().filter(|o| *o != 0).for_each(let_go);
    for o in [old.0, old.1] {
        if o != 0 && com::references(o) == 0 {
            released(o);
        }
    }
    for o in [back, depth] {
        if o != 0 {
            // They are the device's own, not references of the program.
            com::x_IUnknown_Release(o);
        }
    }
    send_targets();
    command(op::CLEAR, &[if depth != 0 { 7 } else { 1 }, 0xff00_0000, 1f32.to_bits(), 0]);
    // A full screen covers the window.
    if p[8] == 0 {
        crate::user::resize(window, width as i32, height as i32);
    }
}

//= i32 IDirect3D9_CreateDevice(ptr, i32, i32, i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D9_CreateDevice(
    _this: u32,
    _adapter: u32,
    _kind: u32,
    window: u32,
    _flags: u32,
    parameters: u32,
    to: u32,
) -> i32 {
    device().window = window;
    buffers(parameters);
    defaults();
    let object = com::create("IDirect3DDevice9");
    device().object = object;
    write(to, object);
    0
}

// ---- The device --------------------------------------------------------------------

//= i32 IDirect3DDevice9_TestCooperativeLevel(ptr)
//= i32 IDirect3DDevice9_EvictManagedResources(ptr) = x_IDirect3DDevice9_TestCooperativeLevel
//= i32 IDirect3DDevice9_BeginScene(ptr) = x_IDirect3DDevice9_TestCooperativeLevel
//= i32 IDirect3DDevice9_EndScene(ptr) = x_IDirect3DDevice9_TestCooperativeLevel
//= i32 IDirect3DDevice9_GetSoftwareVertexProcessing(ptr) = x_IDirect3DDevice9_TestCooperativeLevel
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_TestCooperativeLevel(_this: u32) -> i32 {
    0
}
//= i32 IDirect3DDevice9_GetNumberOfSwapChains(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetNumberOfSwapChains(_this: u32) -> i32 {
    1
}
//= i32 IDirect3DDevice9_GetAvailableTextureMem(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetAvailableTextureMem(_this: u32) -> i32 {
    256 << 20
}
//= i32 IDirect3DDevice9_GetDirect3D(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetDirect3D(_this: u32, to: u32) -> i32 {
    com::give(to, device().factory);
    0
}
//= i32 IDirect3DDevice9_GetDeviceCaps(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetDeviceCaps(_this: u32, to: u32) -> i32 {
    capabilities(to);
    0
}
//= i32 IDirect3DDevice9_GetDisplayMode(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetDisplayMode(_this: u32, _chain: u32, to: u32) -> i32 {
    let d = device();
    mode(to, if d.parameters[8] == 0 { d.size } else { screen() }, 22);
    0
}
//= i32 IDirect3DDevice9_GetCreationParameters(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetCreationParameters(_this: u32, to: u32) -> i32 {
    write(to, [0, 1, device().window, 0x40]);
    0
}
//= i32 IDirect3DDevice9_SetCursorProperties(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetCursorProperties(_this: u32, _x: u32, _y: u32, _surface: u32) -> i32 {
    0
}
//= void IDirect3DDevice9_SetCursorPosition(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetCursorPosition(_this: u32, _x: u32, _y: u32, _flags: u32) {}
//= i32 IDirect3DDevice9_ShowCursor(ptr, i32)
//= i32 IDirect3DDevice9_SetDialogBoxMode(ptr, i32) = x_IDirect3DDevice9_ShowCursor
//= i32 IDirect3DDevice9_SetSoftwareVertexProcessing(ptr, i32) = x_IDirect3DDevice9_ShowCursor
//= i32 IDirect3DDevice9_SetCurrentTexturePalette(ptr, i32) = x_IDirect3DDevice9_ShowCursor
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_ShowCursor(_this: u32, _v: u32) -> i32 {
    0
}
//= i32 IDirect3DDevice9_SetPaletteEntries(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetPaletteEntries(_this: u32, _n: u32, _entries: u32) -> i32 {
    0
}
//= void IDirect3DDevice9_SetGammaRamp(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetGammaRamp(_this: u32, _chain: u32, _flags: u32, _ramp: u32) {}
//= void IDirect3DDevice9_GetGammaRamp(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetGammaRamp(_this: u32, _chain: u32, ramp: u32) {
    for i in 0..768 {
        write(ramp + 2 * i, ((i & 255) * 257) as u16);
    }
}
//= i32 IDirect3DDevice9_SetNPatchMode(ptr, float)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetNPatchMode(_this: u32, _segments: f32) -> i32 {
    0
}
//= i32 IDirect3DDevice9_GetRasterStatus(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetRasterStatus(_this: u32, _chain: u32, to: u32) -> i32 {
    write(to, [1u32, 0]);
    0
}
//= i32 IDirect3DDevice9_ValidateDevice(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_ValidateDevice(_this: u32, passes: u32) -> i32 {
    put(passes, 1u32);
    0
}
//= i32 IDirect3DDevice9_DrawRectPatch|IDirect3DDevice9_DrawTriPatch(ptr, i32, ptr, ptr) = x_IDirect3DDevice9_DrawRectPatch
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_DrawRectPatch(_this: u32, _n: u32, _segments: u32, _info: u32) -> i32 {
    INVALID
}
//= i32 IDirect3DDevice9_Reset(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_Reset(_this: u32, parameters: u32) -> i32 {
    buffers(parameters);
    defaults();
    0
}
//= i32 IDirect3DDevice9_Present(ptr, ptr, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_Present(this: u32, from: u32, to: u32, window: u32, dirty: u32) -> i32 {
    crate::d3d8::x_IDirect3DDevice8_Present(this, from, to, window, dirty)
}

// The one swap chain.
//= i32 IDirect3DDevice9_GetSwapChain(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetSwapChain(_this: u32, n: u32, to: u32) -> i32 {
    if n != 0 {
        return INVALID;
    }
    if device().chain == 0 {
        device().chain = com::create("IDirect3DSwapChain9");
    }
    com::give(to, device().chain);
    0
}
//= i32 IDirect3DDevice9_CreateAdditionalSwapChain(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_CreateAdditionalSwapChain(_this: u32, _parameters: u32, _to: u32) -> i32 {
    NOT_AVAILABLE
}
//= i32 IDirect3DSwapChain9_Present(ptr, ptr, ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DSwapChain9_Present(t: u32, from: u32, to: u32, window: u32, dirty: u32, _f: u32) -> i32 {
    x_IDirect3DDevice9_Present(t, from, to, window, dirty)
}
//= i32 IDirect3DSwapChain9_GetFrontBufferData(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DSwapChain9_GetFrontBufferData(_this: u32, to: u32) -> i32 {
    read_back(device().back, to)
}
//= i32 IDirect3DSwapChain9_GetBackBuffer(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DSwapChain9_GetBackBuffer(_this: u32, _n: u32, _kind: u32, to: u32) -> i32 {
    com::give(to, device().back);
    0
}
//= i32 IDirect3DSwapChain9_GetRasterStatus(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DSwapChain9_GetRasterStatus(t: u32, to: u32) -> i32 {
    x_IDirect3DDevice9_GetRasterStatus(t, 0, to)
}
//= i32 IDirect3DSwapChain9_GetDisplayMode(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DSwapChain9_GetDisplayMode(t: u32, to: u32) -> i32 {
    x_IDirect3DDevice9_GetDisplayMode(t, 0, to)
}
//= i32 IDirect3DSwapChain9_GetPresentParameters(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DSwapChain9_GetPresentParameters(_this: u32, to: u32) -> i32 {
    write(to, device().parameters);
    0
}

// ---- Surfaces -----------------------------------------------------------------------

fn piece(surface: u32) -> Option<&'static mut Piece> {
    let d = device();
    match d.surfaces.get_mut(&surface)? {
        Surface::Own(p) => Some(p),
        Surface::Of(texture, n) => d.textures.get_mut(texture)?.pieces.get_mut(*n as usize),
    }
}

/// A surface by itself. The page has it too, unless it is in system memory;
/// `id` names it there, by default as its object.
fn new_surface(id: u32, width: u32, height: u32, format: u32, usage: u32, pool: u32) -> u32 {
    let object = com::create("IDirect3DSurface9");
    let id = match pool {
        2 | 3 => 0,
        _ if id != 0 => id,
        _ => object,
    };
    let p = Piece { id, level: 0, face: 0, width, height, depth: 1, format, usage, pool, data: 0, locked: None };
    device().surfaces.insert(object, Surface::Own(p));
    if id != 0 {
        command(op::TEXTURE, &[id, 0, width, height, 1, 1, format, usage]);
    }
    object
}

/// Send a part of a piece to `target`, whose place for it is `at`.
fn upload(p: &Piece, from: [u32; 6], target: &Piece, at: [u32; 3]) {
    let [x, y, z, width, height, depth] = from;
    if target.id == 0 || p.data == 0 || width == 0 || height == 0 {
        return;
    }
    let (row, lines) = (pitch(p.format, width), rows(p.format, height));
    let place = if target.face != 0 { target.face } else { at[2] };
    let mut w = vec![target.id, target.level, at[0], at[1], place, width, height, depth, row];
    let first = p.data + rows(p.format, y) * p.pitch() + pitch(p.format, x);
    let mut all = Vec::with_capacity((row * lines * depth) as usize + 3);
    for slice in z..z + depth {
        for line in 0..lines {
            all.extend_from_slice(bytes(first + slice * p.slice() + line * p.pitch(), row));
        }
    }
    all.resize(all.len().next_multiple_of(4), 0);
    w.extend(all.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])));
    command(op::UPLOAD, &w);
    flush_much();
}

pub fn flush_much() {
    if crate::d3d8::waiting() > 1 << 20 {
        flush();
    }
}

/// Copy what the page has drawn into a surface's memory.
fn read_into(from: &Piece, to: &mut Piece) {
    let data = to.bytes();
    let (width, height) = (from.width.min(to.width), from.height.min(to.height));
    flush();
    unsafe { host::blw_gpu_read(from.id, from.part(), 0, 0, width, height, to.format, data, to.pitch()) };
}
fn read_back(from: u32, to: u32) -> i32 {
    let (Some(a), Some(b)) = (piece(from).copied(), piece(to)) else { return INVALID };
    if a.id == 0 || compressed(b.format) || unit(b.format) == 0 {
        return INVALID;
    }
    read_into(&a, b);
    0
}

/// Lock a part for the program: the bytes of a row and of a slice, and where the
/// part begins. `flags` as Windows has them: 0x10 is to read only.
fn lock(p: &mut Piece, part: [u32; 6], flags: u32) -> Option<(u32, u32, u32)> {
    if unit(p.format) == 0 {
        return None;
    }
    if p.usage & 1 != 0 && p.id != 0 {
        // What was drawn is with the page.
        let from = *p;
        read_into(&from, p);
    }
    let data = p.bytes();
    let [x, y, z, ..] = part;
    if flags & 0x10 == 0 {
        // Blocks are sent whole.
        let mut whole = part;
        if compressed(p.format) {
            whole[3] = (x % 4 + part[3]).next_multiple_of(4).min(p.width - (x & !3));
            whole[4] = (y % 4 + part[4]).next_multiple_of(4).min(p.height - (y & !3));
            (whole[0], whole[1]) = (x & !3, y & !3);
        }
        p.locked = Some(whole);
    }
    let across = if compressed(p.format) { x / 4 * unit(p.format) } else { x * unit(p.format) };
    let down = if compressed(p.format) { y / 4 } else { y };
    Some((p.pitch(), p.slice(), data + z * p.slice() + down * p.pitch() + across))
}
fn unlock(p: &mut Piece) {
    if let Some(part) = p.locked.take() {
        let p = *p;
        upload(&p, part, &p, [part[0], part[1], part[2]]);
    }
}

/// A `RECT` as x, y, 0, width, height, 1, or all of the piece. None if it is not
/// inside it.
fn part_of(p: &Piece, rect: u32) -> Option<[u32; 6]> {
    if rect == 0 {
        return Some(p.all());
    }
    let r: [u32; 4] = read(rect);
    let inside = r[0] < r[2] && r[1] < r[3] && r[2] <= p.width && r[3] <= p.height;
    inside.then(|| [r[0], r[1], 0, r[2] - r[0], r[3] - r[1], 1])
}
fn lock_rect(p: Option<&mut Piece>, to: u32, rect: u32, flags: u32) -> i32 {
    let Some(p) = p else { return INVALID };
    let Some(part) = part_of(p, rect) else { return INVALID };
    let Some((pitch, _, at)) = lock(p, part, flags) else { return INVALID };
    write(to, [pitch, at]);
    0
}

/// `D3DSURFACE_DESC`.
fn describe(p: &Piece, to: u32) {
    write(to, [p.format, 1, p.usage, p.pool, 0, 0, p.width, p.height]);
}

//= i32 IDirect3DSurface9_GetDesc(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DSurface9_GetDesc(this: u32, to: u32) -> i32 {
    let Some(p) = piece(this) else { return INVALID };
    describe(p, to);
    0
}
//= i32 IDirect3DSurface9_LockRect(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DSurface9_LockRect(this: u32, to: u32, rect: u32, flags: u32) -> i32 {
    lock_rect(piece(this), to, rect, flags)
}
//= i32 IDirect3DSurface9_UnlockRect(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DSurface9_UnlockRect(this: u32) -> i32 {
    piece(this).map(unlock);
    0
}
//= i32 IDirect3DSurface9_GetContainer(ptr, ptr, ptr)
//= i32 IDirect3DVolume9_GetContainer(ptr, ptr, ptr) = x_IDirect3DSurface9_GetContainer
#[no_mangle]
pub extern "C" fn x_IDirect3DSurface9_GetContainer(this: u32, id: u32, to: u32) -> i32 {
    let container = match counted(this) {
        own if own == this => device().object,
        texture => texture,
    };
    com::x_IUnknown_QueryInterface(container, id, to)
}

//= i32 IDirect3DDevice9_CreateRenderTarget(ptr, i32, i32, i32, i32, i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_CreateRenderTarget(
    _this: u32,
    width: u32,
    height: u32,
    format: u32,
    _samples: u32,
    _quality: u32,
    _lockable: u32,
    to: u32,
    _share: u32,
) -> i32 {
    if !drawable(format) {
        return INVALID;
    }
    write(to, new_surface(0, width, height, format, 1, 0));
    0
}
//= i32 IDirect3DDevice9_CreateDepthStencilSurface(ptr, i32, i32, i32, i32, i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_CreateDepthStencilSurface(
    _this: u32,
    width: u32,
    height: u32,
    format: u32,
    _samples: u32,
    _quality: u32,
    _discard: u32,
    to: u32,
    _share: u32,
) -> i32 {
    if !is_depth(format) {
        return INVALID;
    }
    write(to, new_surface(0, width, height, format, 2, 0));
    0
}
//= i32 IDirect3DDevice9_CreateOffscreenPlainSurface(ptr, i32, i32, i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_CreateOffscreenPlainSurface(
    _this: u32,
    width: u32,
    height: u32,
    format: u32,
    pool: u32,
    to: u32,
    _share: u32,
) -> i32 {
    if unit(format) == 0 {
        return INVALID;
    }
    write(to, new_surface(0, width, height, format, 0, pool));
    0
}

// ---- Copies between surfaces --------------------------------------------------------

/// A `RECT` as it is, or all of the piece.
fn rect_of(p: &Piece, rect: u32) -> [u32; 4] {
    if rect == 0 {
        [0, 0, p.width, p.height]
    } else {
        read(rect)
    }
}
//= i32 IDirect3DDevice9_StretchRect(ptr, ptr, ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_StretchRect(
    _this: u32,
    from: u32,
    from_rect: u32,
    to: u32,
    to_rect: u32,
    filter: u32,
) -> i32 {
    let (Some(a), Some(b)) = (piece(from).copied(), piece(to).copied()) else { return INVALID };
    if a.id == 0 || b.id == 0 || (a.usage | b.usage) & 2 != 0 {
        return INVALID;
    }
    let mut w = vec![a.id, a.part()];
    w.extend(rect_of(&a, from_rect));
    w.extend([b.id, b.part()]);
    w.extend(rect_of(&b, to_rect));
    w.push(filter);
    command(op::STRETCH, &w);
    0
}
//= i32 IDirect3DDevice9_ColorFill(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_ColorFill(_this: u32, surface: u32, rect: u32, color: u32) -> i32 {
    let Some(p) = piece(surface).filter(|p| p.id != 0 && p.usage & 2 == 0) else { return INVALID };
    let r = rect_of(p, rect);
    command(op::FILL, &[p.id, p.part(), r[0], r[1], r[2], r[3], color]);
    0
}
//= i32 IDirect3DDevice9_UpdateSurface(ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_UpdateSurface(_this: u32, from: u32, rect: u32, to: u32, point: u32) -> i32 {
    let (Some(a), Some(b)) = (piece(from), piece(to).copied()) else { return INVALID };
    let Some(part) = part_of(a, rect).filter(|_| a.format == b.format) else { return INVALID };
    let at: [u32; 2] = if point == 0 { [0, 0] } else { read(point) };
    a.bytes();
    upload(a, part, &b, [at[0], at[1], 0]);
    0
}
//= i32 IDirect3DDevice9_UpdateTexture(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_UpdateTexture(_this: u32, from: u32, to: u32) -> i32 {
    let d = device();
    let (Some(a), Some(b)) = (d.textures.get(&from), d.textures.get(&to)) else { return INVALID };
    if a.shape != b.shape || a.pieces[0].format != b.pieces[0].format {
        return INVALID;
    }
    // The levels of the source that are as large as those of the target.
    let skip = a.levels.saturating_sub(b.levels);
    for p in &b.pieces {
        let same = a.pieces.iter().find(|q| q.face == p.face && q.level == p.level + skip);
        if let Some(q) = same.filter(|q| (q.width, q.height) == (p.width, p.height)) {
            upload(q, q.all(), p, [0; 3]);
        }
    }
    if b.usage & 0x400 != 0 {
        command(op::MIPMAPS, &[to]);
    }
    0
}
//= i32 IDirect3DDevice9_GetRenderTargetData(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetRenderTargetData(_this: u32, from: u32, to: u32) -> i32 {
    read_back(from, to)
}
//= i32 IDirect3DDevice9_GetFrontBufferData(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetFrontBufferData(_this: u32, _chain: u32, to: u32) -> i32 {
    read_back(device().back, to)
}

// ---- What is drawn to ----------------------------------------------------------------

fn send_targets() {
    let mut w = Vec::with_capacity(10);
    for t in device().targets {
        let p = piece(t).copied();
        w.extend(p.map_or([0, 0], |p| [p.id, p.part()]));
    }
    command(op::TARGETS, &w);
}
fn set_target(n: usize, surface: u32) {
    let old = std::mem::replace(&mut device().targets[n], surface);
    if old != surface {
        hold(surface);
        // Before the old one may go.
        send_targets();
        let_go(old);
    }
}
//= i32 IDirect3DDevice9_GetBackBuffer(ptr, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetBackBuffer(_this: u32, _chain: u32, _n: u32, _kind: u32, to: u32) -> i32 {
    com::give(to, device().back);
    0
}
//= i32 IDirect3DDevice9_SetRenderTarget(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetRenderTarget(_this: u32, n: u32, surface: u32) -> i32 {
    if n >= 4 || (n == 0 && surface == 0) {
        return INVALID;
    }
    let size = match piece(surface) {
        Some(p) if p.usage & 1 != 0 => (p.width, p.height),
        None if surface == 0 => (0, 0),
        _ => return INVALID,
    };
    set_target(n as usize, surface);
    if n == 0 {
        // Not a part of a state block that is being recorded.
        let recording = device().recording.take();
        set(at::VIEWPORT, &[0, 0, size.0, size.1, 0, 1f32.to_bits()]);
        set(at::SCISSOR, &[0, 0, size.0, size.1]);
        device().recording = recording;
    }
    0
}
fn give_target(n: usize, to: u32) -> i32 {
    match device().targets.get(n) {
        Some(&s) if s != 0 => {
            com::give(to, s);
            0
        }
        _ => {
            put(to, 0u32);
            NOT_FOUND
        }
    }
}
//= i32 IDirect3DDevice9_GetRenderTarget(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetRenderTarget(_this: u32, n: u32, to: u32) -> i32 {
    if n >= 4 {
        return INVALID;
    }
    give_target(n as usize, to)
}
//= i32 IDirect3DDevice9_SetDepthStencilSurface(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetDepthStencilSurface(_this: u32, surface: u32) -> i32 {
    if surface != 0 && piece(surface).is_none_or(|p| p.usage & 2 == 0) {
        return INVALID;
    }
    set_target(4, surface);
    0
}
//= i32 IDirect3DDevice9_GetDepthStencilSurface(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetDepthStencilSurface(_this: u32, to: u32) -> i32 {
    give_target(4, to)
}
//= i32 IDirect3DDevice9_Clear(ptr, i32, ptr, i32, i32, float, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_Clear(
    _this: u32,
    count: u32,
    rects: u32,
    flags: u32,
    color: u32,
    z: f32,
    stencil: u32,
) -> i32 {
    // The viewport and the scissor limit it.
    send_state();
    let mut w = vec![flags, color, z.to_bits(), stencil];
    if rects != 0 {
        w.extend((0..4 * count).map(|i| read::<u32>(rects + 4 * i)));
    }
    command(op::CLEAR, &w);
    0
}

// ---- Textures --------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn create_texture(shape: Shape, size: [u32; 3], levels: u32, usage: u32, format: u32, pool: u32, to: u32) -> i32 {
    let [width, height, depth] = size;
    let refused = usage & 2 != 0
        || (usage & 1 != 0 && (!drawable(format) || shape == Shape::Volume))
        || (shape == Shape::Volume && compressed(format));
    if size.contains(&0) || unit(format) == 0 || refused {
        return INVALID;
    }
    let full = 32 - width.max(height).max(depth).leading_zeros();
    let levels = if levels == 0 { full } else { levels.min(full) };
    let name = match shape {
        Shape::Flat => "IDirect3DTexture9",
        Shape::Cube => "IDirect3DCubeTexture9",
        Shape::Volume => "IDirect3DVolumeTexture9",
    };
    let object = com::create(name);
    let id = if pool >= 2 { 0 } else { object };
    if id != 0 {
        command(op::TEXTURE, &[id, shape as u32, width, height, depth, levels, format, usage]);
    }
    // Those the page makes the smaller levels of show only the first.
    let levels = if usage & 0x400 != 0 { 1 } else { levels };
    let faces = if shape == Shape::Cube { 6 } else { 1 };
    let pieces: Vec<Piece> = (0..faces * levels)
        .map(|n| {
            let (face, level) = (n / levels, n % levels);
            let [width, height, depth] = size.map(|v| (v >> level).max(1));
            Piece { id, level, face, width, height, depth, format, usage, pool, data: 0, locked: None }
        })
        .collect();
    let objects = vec![0; pieces.len()];
    device().textures.insert(object, Texture { shape, levels, usage, pieces, objects, lod: 0 });
    write(to, object);
    0
}
//= i32 IDirect3DDevice9_CreateTexture(ptr, i32, i32, i32, i32, i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_CreateTexture(
    _this: u32,
    width: u32,
    height: u32,
    levels: u32,
    usage: u32,
    format: u32,
    pool: u32,
    to: u32,
    _share: u32,
) -> i32 {
    create_texture(Shape::Flat, [width, height, 1], levels, usage, format, pool, to)
}
//= i32 IDirect3DDevice9_CreateCubeTexture(ptr, i32, i32, i32, i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_CreateCubeTexture(
    _this: u32,
    edge: u32,
    levels: u32,
    usage: u32,
    format: u32,
    pool: u32,
    to: u32,
    _share: u32,
) -> i32 {
    create_texture(Shape::Cube, [edge, edge, 1], levels, usage, format, pool, to)
}
//= i32 IDirect3DDevice9_CreateVolumeTexture(ptr, i32, i32, i32, i32, i32, i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_CreateVolumeTexture(
    _this: u32,
    width: u32,
    height: u32,
    depth: u32,
    levels: u32,
    usage: u32,
    format: u32,
    pool: u32,
    to: u32,
    _share: u32,
) -> i32 {
    create_texture(Shape::Volume, [width, height, depth], levels, usage, format, pool, to)
}

fn level(texture: u32, face: u32, n: u32) -> Option<&'static mut Piece> {
    let t = device().textures.get_mut(&texture)?;
    t.pieces.iter_mut().find(|p| p.face == face && p.level == n)
}
/// The object for a level: a surface, or a volume.
fn give_level(texture: u32, face: u32, n: u32, interface: &str, to: u32) -> i32 {
    let Some(t) = device().textures.get(&texture) else { return INVALID };
    let Some(i) = t.pieces.iter().position(|p| p.face == face && p.level == n) else { return INVALID };
    if t.objects[i] == 0 {
        let object = com::create(interface);
        let d = device();
        d.surfaces.insert(object, Surface::Of(texture, i as u32));
        d.textures.get_mut(&texture).unwrap().objects[i] = object;
    }
    com::give(to, device().textures[&texture].objects[i]);
    0
}
/// After its first level was written, the page makes the others.
fn unlock_level(texture: u32, face: u32, n: u32) {
    level(texture, face, n).map(unlock);
    if device().textures.get(&texture).is_some_and(|t| t.usage & 0x400 != 0 && t.pieces[0].id != 0) {
        command(op::MIPMAPS, &[texture]);
    }
}

//= i32 IDirect3DTexture9_GetLevelCount|IDirect3DCubeTexture9_GetLevelCount|IDirect3DVolumeTexture9_GetLevelCount(ptr) = x_IDirect3DTexture9_GetLevelCount
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture9_GetLevelCount(this: u32) -> i32 {
    device().textures.get(&this).map_or(0, |t| t.levels as i32)
}
//= i32 IDirect3DTexture9_SetLOD|IDirect3DCubeTexture9_SetLOD|IDirect3DVolumeTexture9_SetLOD(ptr, i32) = x_IDirect3DTexture9_SetLOD
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture9_SetLOD(this: u32, lod: u32) -> i32 {
    device().textures.get_mut(&this).map_or(0, |t| std::mem::replace(&mut t.lod, lod) as i32)
}
//= i32 IDirect3DTexture9_GetLOD|IDirect3DCubeTexture9_GetLOD|IDirect3DVolumeTexture9_GetLOD(ptr) = x_IDirect3DTexture9_GetLOD
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture9_GetLOD(this: u32) -> i32 {
    device().textures.get(&this).map_or(0, |t| t.lod as i32)
}
//= i32 IDirect3DTexture9_SetAutoGenFilterType|IDirect3DCubeTexture9_SetAutoGenFilterType|IDirect3DVolumeTexture9_SetAutoGenFilterType(ptr, i32) = x_IDirect3DTexture9_SetAutoGenFilterType
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture9_SetAutoGenFilterType(_this: u32, _filter: u32) -> i32 {
    0
}
//= i32 IDirect3DTexture9_GetAutoGenFilterType|IDirect3DCubeTexture9_GetAutoGenFilterType|IDirect3DVolumeTexture9_GetAutoGenFilterType(ptr) = x_IDirect3DTexture9_GetAutoGenFilterType
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture9_GetAutoGenFilterType(_this: u32) -> i32 {
    2
}
//= void IDirect3DTexture9_GenerateMipSubLevels|IDirect3DCubeTexture9_GenerateMipSubLevels|IDirect3DVolumeTexture9_GenerateMipSubLevels(ptr) = x_IDirect3DTexture9_GenerateMipSubLevels
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture9_GenerateMipSubLevels(this: u32) {
    if device().textures.get(&this).is_some_and(|t| t.usage & 0x400 != 0) {
        command(op::MIPMAPS, &[this]);
    }
}
//= i32 IDirect3DTexture9_GetLevelDesc|IDirect3DCubeTexture9_GetLevelDesc(ptr, i32, ptr) = x_IDirect3DTexture9_GetLevelDesc
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture9_GetLevelDesc(this: u32, n: u32, to: u32) -> i32 {
    let Some(p) = level(this, 0, n) else { return INVALID };
    describe(p, to);
    0
}
//= i32 IDirect3DTexture9_GetSurfaceLevel(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture9_GetSurfaceLevel(this: u32, n: u32, to: u32) -> i32 {
    give_level(this, 0, n, "IDirect3DSurface9", to)
}
//= i32 IDirect3DTexture9_LockRect(ptr, i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture9_LockRect(this: u32, n: u32, to: u32, rect: u32, flags: u32) -> i32 {
    lock_rect(level(this, 0, n), to, rect, flags)
}
//= i32 IDirect3DTexture9_UnlockRect(ptr, i32)
//= i32 IDirect3DVolumeTexture9_UnlockBox(ptr, i32) = x_IDirect3DTexture9_UnlockRect
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture9_UnlockRect(this: u32, n: u32) -> i32 {
    unlock_level(this, 0, n);
    0
}
// All of a level goes to the page whenever it does.
//= i32 IDirect3DTexture9_AddDirtyRect|IDirect3DVolumeTexture9_AddDirtyBox(ptr, ptr) = x_IDirect3DTexture9_AddDirtyRect
#[no_mangle]
pub extern "C" fn x_IDirect3DTexture9_AddDirtyRect(_this: u32, _part: u32) -> i32 {
    0
}
//= i32 IDirect3DCubeTexture9_AddDirtyRect(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DCubeTexture9_AddDirtyRect(_this: u32, _face: u32, _rect: u32) -> i32 {
    0
}
//= i32 IDirect3DCubeTexture9_GetCubeMapSurface(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DCubeTexture9_GetCubeMapSurface(this: u32, face: u32, n: u32, to: u32) -> i32 {
    give_level(this, face, n, "IDirect3DSurface9", to)
}
//= i32 IDirect3DCubeTexture9_LockRect(ptr, i32, i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DCubeTexture9_LockRect(this: u32, face: u32, n: u32, to: u32, rect: u32, flags: u32) -> i32 {
    lock_rect(level(this, face, n), to, rect, flags)
}
//= i32 IDirect3DCubeTexture9_UnlockRect(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DCubeTexture9_UnlockRect(this: u32, face: u32, n: u32) -> i32 {
    unlock_level(this, face, n);
    0
}

/// `D3DVOLUME_DESC`.
fn describe_volume(p: Option<&mut Piece>, to: u32) -> i32 {
    let Some(p) = p else { return INVALID };
    write(to, [p.format, 2, p.usage, p.pool, p.width, p.height, p.depth]);
    0
}
/// `D3DLOCKED_BOX`, of a `D3DBOX`: left, top, right, bottom, front and back.
fn lock_box(p: Option<&mut Piece>, to: u32, part: u32, flags: u32) -> i32 {
    let Some(p) = p else { return INVALID };
    let part = if part == 0 {
        p.all()
    } else {
        let b: [u32; 6] = read(part);
        if b[0] >= b[2] || b[1] >= b[3] || b[4] >= b[5] || b[2] > p.width || b[3] > p.height || b[5] > p.depth {
            return INVALID;
        }
        [b[0], b[1], b[4], b[2] - b[0], b[3] - b[1], b[5] - b[4]]
    };
    let Some((pitch, slice, at)) = lock(p, part, flags) else { return INVALID };
    write(to, [pitch, slice, at]);
    0
}
//= i32 IDirect3DVolumeTexture9_GetLevelDesc(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DVolumeTexture9_GetLevelDesc(this: u32, n: u32, to: u32) -> i32 {
    describe_volume(level(this, 0, n), to)
}
//= i32 IDirect3DVolumeTexture9_GetVolumeLevel(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DVolumeTexture9_GetVolumeLevel(this: u32, n: u32, to: u32) -> i32 {
    give_level(this, 0, n, "IDirect3DVolume9", to)
}
//= i32 IDirect3DVolumeTexture9_LockBox(ptr, i32, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DVolumeTexture9_LockBox(this: u32, n: u32, to: u32, part: u32, flags: u32) -> i32 {
    lock_box(level(this, 0, n), to, part, flags)
}
//= i32 IDirect3DVolume9_GetDesc(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DVolume9_GetDesc(this: u32, to: u32) -> i32 {
    describe_volume(piece(this), to)
}
//= i32 IDirect3DVolume9_LockBox(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DVolume9_LockBox(this: u32, to: u32, part: u32, flags: u32) -> i32 {
    lock_box(piece(this), to, part, flags)
}
//= i32 IDirect3DVolume9_UnlockBox(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DVolume9_UnlockBox(this: u32) -> i32 {
    piece(this).map(unlock);
    0
}

// ---- Buffers -----------------------------------------------------------------------------

fn new_buffer(length: u32, usage: u32, format: u32, pool: u32, indices: bool, to: u32) -> i32 {
    if length == 0 {
        return INVALID;
    }
    let object = com::create(if indices { "IDirect3DIndexBuffer9" } else { "IDirect3DVertexBuffer9" });
    let length = length.next_multiple_of(4);
    let b = Buffer { data: alloc(length), length, usage, format, pool, indices, locked: None };
    device().buffers.insert(object, b);
    command(op::BUFFER, &[object, length, 0, 0]);
    write(to, object);
    0
}
//= i32 IDirect3DDevice9_CreateVertexBuffer(ptr, i32, i32, i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_CreateVertexBuffer(
    _this: u32,
    length: u32,
    usage: u32,
    fvf: u32,
    pool: u32,
    to: u32,
    _share: u32,
) -> i32 {
    new_buffer(length, usage, fvf, pool, false, to)
}
//= i32 IDirect3DDevice9_CreateIndexBuffer(ptr, i32, i32, i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_CreateIndexBuffer(
    _this: u32,
    length: u32,
    usage: u32,
    format: u32,
    pool: u32,
    to: u32,
    _share: u32,
) -> i32 {
    new_buffer(length, usage, format, pool, true, to)
}
//= i32 IDirect3DVertexBuffer9_Lock|IDirect3DIndexBuffer9_Lock(ptr, i32, i32, ptr, i32) = x_IDirect3DVertexBuffer9_Lock
#[no_mangle]
pub extern "C" fn x_IDirect3DVertexBuffer9_Lock(this: u32, offset: u32, size: u32, to: u32, flags: u32) -> i32 {
    let Some(b) = device().buffers.get_mut(&this) else { return INVALID };
    if offset >= b.length {
        return INVALID;
    }
    let end = if size == 0 { b.length } else { offset.saturating_add(size).min(b.length) };
    if flags & 0x10 == 0 {
        // The page takes whole words. If it is locked twice, both are sent.
        let (from, end) = (offset & !3, end.next_multiple_of(4));
        let how = flags & 0x3000;
        b.locked = Some(b.locked.map_or((from, end, how), |l| (l.0.min(from), l.1.max(end), l.2 | how)));
    }
    write(to, b.data + offset);
    0
}
//= i32 IDirect3DVertexBuffer9_Unlock|IDirect3DIndexBuffer9_Unlock(ptr) = x_IDirect3DVertexBuffer9_Unlock
#[no_mangle]
pub extern "C" fn x_IDirect3DVertexBuffer9_Unlock(this: u32) -> i32 {
    let Some(b) = device().buffers.get_mut(&this) else { return INVALID };
    if let Some((from, end, how)) = b.locked.take() {
        let mut w = vec![this, b.length, from, how];
        crate::d3d8::append(&mut w, b.data + from, end - from);
        command(op::BUFFER, &w);
        flush_much();
    }
    0
}
//= i32 IDirect3DVertexBuffer9_GetDesc|IDirect3DIndexBuffer9_GetDesc(ptr, ptr) = x_IDirect3DVertexBuffer9_GetDesc
#[no_mangle]
pub extern "C" fn x_IDirect3DVertexBuffer9_GetDesc(this: u32, to: u32) -> i32 {
    let Some(b) = device().buffers.get(&this) else { return INVALID };
    if b.indices {
        write(to, [b.format, 7, b.usage, b.pool, b.length]);
    } else {
        write(to, [100, 6, b.usage, b.pool, b.length, b.format]);
    }
    0
}

// ---- State that is set -------------------------------------------------------------------

/// The first word of the `n`th unit after `start`, if there are that many.
fn slot(start: u32, n: u32, count: u32) -> Option<u32> {
    (n < count).then(|| start + n * kind(start).1)
}
fn set_from(word: Option<u32>, from: u32) -> i32 {
    let Some(word) = word.filter(|_| from != 0) else { return INVALID };
    let values: Vec<u32> = (0..kind(word).1).map(|i| read(from + 4 * i)).collect();
    set(word, &values);
    0
}
fn get_to(word: Option<u32>, to: u32) -> i32 {
    let Some(word) = word.filter(|_| to != 0) else { return INVALID };
    for i in 0..kind(word).1 {
        write(to + 4 * i, get(word + i));
    }
    0
}
fn set_one(word: Option<u32>, value: u32) -> i32 {
    // What does not exist is ignored, as drivers do.
    if let Some(word) = word {
        set(word, &[value]);
    }
    0
}
fn give_object(word: Option<u32>, to: u32) -> i32 {
    let Some(word) = word.filter(|_| to != 0) else { return INVALID };
    match get(word) {
        0 => write(to, 0u32),
        o => com::give(to, o),
    }
    0
}

fn stage(stage: u32, what: u32) -> Option<u32> {
    (stage < 8 && what < 33).then(|| at::STAGE + 33 * stage + what)
}
/// The samplers of vertex shaders are numbered from 257.
fn sampler(n: u32) -> Option<u32> {
    match n {
        0..=15 => Some(n),
        257..=260 => Some(n - 257 + 16),
        _ => None,
    }
}
fn sampler_state(n: u32, what: u32) -> Option<u32> {
    sampler(n).filter(|_| what < 14).map(|n| at::SAMPLER + 14 * n + what)
}

//= i32 IDirect3DDevice9_SetRenderState(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetRenderState(_this: u32, what: u32, value: u32) -> i32 {
    set_one(slot(at::RENDER, what, 256), value)
}
//= i32 IDirect3DDevice9_GetRenderState(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetRenderState(_this: u32, what: u32, to: u32) -> i32 {
    get_to(slot(at::RENDER, what, 256), to)
}
//= i32 IDirect3DDevice9_SetTextureStageState(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetTextureStageState(_this: u32, n: u32, what: u32, value: u32) -> i32 {
    set_one(stage(n, what), value)
}
//= i32 IDirect3DDevice9_GetTextureStageState(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetTextureStageState(_this: u32, n: u32, what: u32, to: u32) -> i32 {
    get_to(stage(n, what), to)
}
//= i32 IDirect3DDevice9_SetSamplerState(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetSamplerState(_this: u32, n: u32, what: u32, value: u32) -> i32 {
    set_one(sampler_state(n, what), value)
}
//= i32 IDirect3DDevice9_GetSamplerState(ptr, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetSamplerState(_this: u32, n: u32, what: u32, to: u32) -> i32 {
    get_to(sampler_state(n, what), to)
}
//= i32 IDirect3DDevice9_SetTransform(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetTransform(_this: u32, which: u32, matrix: u32) -> i32 {
    set_from(slot(at::TRANSFORM, which, 512), matrix)
}
//= i32 IDirect3DDevice9_GetTransform(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetTransform(_this: u32, which: u32, to: u32) -> i32 {
    get_to(slot(at::TRANSFORM, which, 512), to)
}
//= i32 IDirect3DDevice9_MultiplyTransform(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_MultiplyTransform(_this: u32, which: u32, matrix: u32) -> i32 {
    let Some(word) = slot(at::TRANSFORM, which, 512) else { return INVALID };
    let a: [f32; 16] = read(matrix);
    let b = |i: usize| f32::from_bits(get(word + i as u32));
    let product: [u32; 16] =
        std::array::from_fn(|i| (0..4).map(|k| a[i / 4 * 4 + k] * b(k * 4 + i % 4)).sum::<f32>().to_bits());
    set(word, &product);
    0
}
//= i32 IDirect3DDevice9_SetViewport(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetViewport(_this: u32, from: u32) -> i32 {
    set_from(Some(at::VIEWPORT), from)
}
//= i32 IDirect3DDevice9_GetViewport(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetViewport(_this: u32, to: u32) -> i32 {
    get_to(Some(at::VIEWPORT), to)
}
//= i32 IDirect3DDevice9_SetScissorRect(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetScissorRect(_this: u32, from: u32) -> i32 {
    set_from(Some(at::SCISSOR), from)
}
//= i32 IDirect3DDevice9_GetScissorRect(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetScissorRect(_this: u32, to: u32) -> i32 {
    get_to(Some(at::SCISSOR), to)
}
//= i32 IDirect3DDevice9_SetMaterial(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetMaterial(_this: u32, from: u32) -> i32 {
    set_from(Some(at::MATERIAL), from)
}
//= i32 IDirect3DDevice9_GetMaterial(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetMaterial(_this: u32, to: u32) -> i32 {
    get_to(Some(at::MATERIAL), to)
}
//= i32 IDirect3DDevice9_SetLight(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetLight(_this: u32, n: u32, from: u32) -> i32 {
    set_from(slot(at::LIGHT, n, 32), from)
}
//= i32 IDirect3DDevice9_GetLight(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetLight(_this: u32, n: u32, to: u32) -> i32 {
    get_to(slot(at::LIGHT, n, 32).filter(|w| get(*w) != 0), to)
}
//= i32 IDirect3DDevice9_LightEnable(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_LightEnable(_this: u32, n: u32, on: u32) -> i32 {
    let Some(light) = slot(at::LIGHT, n, 32) else { return INVALID };
    if get(light) == 0 {
        // One that was never set is white and shines along z.
        let mut white = [0u32; 26];
        white[0] = 3;
        for i in [1, 2, 3, 18] {
            white[i] = 1f32.to_bits();
        }
        set(light, &white);
    }
    set(at::LIT + n, &[(on != 0) as u32]);
    0
}
//= i32 IDirect3DDevice9_GetLightEnable(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetLightEnable(_this: u32, n: u32, to: u32) -> i32 {
    get_to(slot(at::LIT, n, 32), to)
}
//= i32 IDirect3DDevice9_SetClipPlane(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetClipPlane(_this: u32, n: u32, from: u32) -> i32 {
    set_from(slot(at::CLIP, n, 6), from)
}
//= i32 IDirect3DDevice9_GetClipPlane(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetClipPlane(_this: u32, n: u32, to: u32) -> i32 {
    get_to(slot(at::CLIP, n, 6), to)
}
//= i32 IDirect3DDevice9_SetTexture(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetTexture(_this: u32, n: u32, texture: u32) -> i32 {
    set_one(sampler(n).map(|n| at::TEXTURE + n), texture)
}
//= i32 IDirect3DDevice9_GetTexture(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetTexture(_this: u32, n: u32, to: u32) -> i32 {
    give_object(sampler(n).map(|n| at::TEXTURE + n), to)
}
//= i32 IDirect3DDevice9_SetFVF(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetFVF(_this: u32, fvf: u32) -> i32 {
    set(at::FVF, &[fvf]);
    if fvf != 0 {
        set(at::DECLARATION, &[0]);
    }
    0
}
//= i32 IDirect3DDevice9_GetFVF(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetFVF(_this: u32, to: u32) -> i32 {
    get_to(Some(at::FVF), to)
}
//= i32 IDirect3DDevice9_SetVertexDeclaration(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetVertexDeclaration(_this: u32, declaration: u32) -> i32 {
    set(at::DECLARATION, &[declaration]);
    if declaration != 0 {
        set(at::FVF, &[0]);
    }
    0
}
//= i32 IDirect3DDevice9_GetVertexDeclaration(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetVertexDeclaration(_this: u32, to: u32) -> i32 {
    give_object(Some(at::DECLARATION), to)
}
//= i32 IDirect3DDevice9_SetVertexShader(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetVertexShader(_this: u32, shader: u32) -> i32 {
    set_one(Some(at::VERTEX_SHADER), shader)
}
//= i32 IDirect3DDevice9_GetVertexShader(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetVertexShader(_this: u32, to: u32) -> i32 {
    give_object(Some(at::VERTEX_SHADER), to)
}
//= i32 IDirect3DDevice9_SetPixelShader(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetPixelShader(_this: u32, shader: u32) -> i32 {
    set_one(Some(at::PIXEL_SHADER), shader)
}
//= i32 IDirect3DDevice9_GetPixelShader(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetPixelShader(_this: u32, to: u32) -> i32 {
    give_object(Some(at::PIXEL_SHADER), to)
}
//= i32 IDirect3DDevice9_SetStreamSource(ptr, i32, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetStreamSource(_this: u32, n: u32, buffer: u32, offset: u32, stride: u32) -> i32 {
    let Some(word) = slot(at::STREAM, n, 16) else { return INVALID };
    let frequency = get(word + 3);
    set(word, &[buffer, offset, stride, frequency]);
    0
}
//= i32 IDirect3DDevice9_GetStreamSource(ptr, i32, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetStreamSource(_this: u32, n: u32, to: u32, offset: u32, stride: u32) -> i32 {
    let Some(word) = slot(at::STREAM, n, 16) else { return INVALID };
    put(offset, get(word + 1));
    put(stride, get(word + 2));
    give_object(Some(word), to)
}
//= i32 IDirect3DDevice9_SetStreamSourceFreq(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetStreamSourceFreq(_this: u32, n: u32, frequency: u32) -> i32 {
    let Some(word) = slot(at::STREAM, n, 16) else { return INVALID };
    set(word, &[get(word), get(word + 1), get(word + 2), frequency]);
    0
}
//= i32 IDirect3DDevice9_GetStreamSourceFreq(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetStreamSourceFreq(_this: u32, n: u32, to: u32) -> i32 {
    let Some(word) = slot(at::STREAM, n, 16) else { return INVALID };
    write(to, get(word + 3));
    0
}
//= i32 IDirect3DDevice9_SetIndices(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_SetIndices(_this: u32, buffer: u32) -> i32 {
    set_one(Some(at::INDICES), buffer)
}
//= i32 IDirect3DDevice9_GetIndices(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_GetIndices(_this: u32, to: u32) -> i32 {
    give_object(Some(at::INDICES), to)
}

/// The constants of shaders, `room` units of them after `start`.
fn constants(start: u32, room: u32, first: u32, at: u32, count: u32, reading: bool) -> i32 {
    if at == 0 || first >= room || count > room - first {
        return INVALID;
    }
    let size = kind(start).1;
    let (word, length) = (start + first * size, count * size);
    if reading {
        (0..length).for_each(|i| write(at + 4 * i, get(word + i)));
    } else {
        let values: Vec<u32> = (0..length).map(|i| read(at + 4 * i)).collect();
        set(word, &values);
    }
    0
}
macro_rules! constants {
    ($($set:ident $get:ident $start:ident $room:literal;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $set(_this: u32, first: u32, from: u32, count: u32) -> i32 {
            constants(at::$start, $room, first, from, count, false)
        }
        #[no_mangle]
        pub extern "C" fn $get(_this: u32, first: u32, to: u32, count: u32) -> i32 {
            constants(at::$start, $room, first, to, count, true)
        }
    )*};
}
//= i32 IDirect3DDevice9_SetVertexShaderConstantF(ptr, i32, ptr, i32)
//= i32 IDirect3DDevice9_GetVertexShaderConstantF(ptr, i32, ptr, i32)
//= i32 IDirect3DDevice9_SetVertexShaderConstantI(ptr, i32, ptr, i32)
//= i32 IDirect3DDevice9_GetVertexShaderConstantI(ptr, i32, ptr, i32)
//= i32 IDirect3DDevice9_SetVertexShaderConstantB(ptr, i32, ptr, i32)
//= i32 IDirect3DDevice9_GetVertexShaderConstantB(ptr, i32, ptr, i32)
//= i32 IDirect3DDevice9_SetPixelShaderConstantF(ptr, i32, ptr, i32)
//= i32 IDirect3DDevice9_GetPixelShaderConstantF(ptr, i32, ptr, i32)
//= i32 IDirect3DDevice9_SetPixelShaderConstantI(ptr, i32, ptr, i32)
//= i32 IDirect3DDevice9_GetPixelShaderConstantI(ptr, i32, ptr, i32)
//= i32 IDirect3DDevice9_SetPixelShaderConstantB(ptr, i32, ptr, i32)
//= i32 IDirect3DDevice9_GetPixelShaderConstantB(ptr, i32, ptr, i32)
constants! {
    x_IDirect3DDevice9_SetVertexShaderConstantF x_IDirect3DDevice9_GetVertexShaderConstantF VERTEX_FLOATS 256;
    x_IDirect3DDevice9_SetPixelShaderConstantF x_IDirect3DDevice9_GetPixelShaderConstantF PIXEL_FLOATS 224;
    x_IDirect3DDevice9_SetVertexShaderConstantI x_IDirect3DDevice9_GetVertexShaderConstantI VERTEX_INTEGERS 16;
    x_IDirect3DDevice9_SetPixelShaderConstantI x_IDirect3DDevice9_GetPixelShaderConstantI PIXEL_INTEGERS 16;
    x_IDirect3DDevice9_SetVertexShaderConstantB x_IDirect3DDevice9_GetVertexShaderConstantB VERTEX_BOOLEANS 16;
    x_IDirect3DDevice9_SetPixelShaderConstantB x_IDirect3DDevice9_GetPixelShaderConstantB PIXEL_BOOLEANS 16;
}

// ---- State blocks --------------------------------------------------------------------------

fn give_block(b: Block, to: u32) {
    let object = com::create("IDirect3DStateBlock9");
    device().blocks.insert(object, b);
    write(to, object);
}
//= i32 IDirect3DDevice9_CreateStateBlock(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_CreateStateBlock(_this: u32, which: u32, to: u32) -> i32 {
    if !(1..=3).contains(&which) {
        return INVALID;
    }
    let mut b = Block::new();
    for &(start, _) in &KINDS {
        let taken = match start {
            at::RENDER | at::STAGE | at::SAMPLER => true,
            at::PIXEL_SHADER | at::PIXEL_FLOATS | at::PIXEL_INTEGERS | at::PIXEL_BOOLEANS => which != 3,
            at::LIGHT | at::LIT | at::FVF | at::DECLARATION | at::VERTEX_SHADER => which != 2,
            at::VERTEX_FLOATS | at::VERTEX_INTEGERS | at::VERTEX_BOOLEANS => which != 2,
            _ => which == 1,
        };
        let end = KINDS.iter().map(|k| k.0).find(|&s| s > start).unwrap_or(at::END);
        b.set[start as usize..end as usize].fill(taken);
    }
    // Words inside a unit are not units.
    for i in (0..at::END).filter(|i| (i - kind(*i).0) % kind(*i).1 != 0) {
        b.set[i as usize] = false;
    }
    capture(&mut b);
    give_block(b, to);
    0
}
//= i32 IDirect3DDevice9_BeginStateBlock(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_BeginStateBlock(_this: u32) -> i32 {
    if device().recording.is_some() {
        return INVALID;
    }
    device().recording = Some(Block::new());
    0
}
//= i32 IDirect3DDevice9_EndStateBlock(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_EndStateBlock(_this: u32, to: u32) -> i32 {
    let Some(b) = device().recording.take() else { return INVALID };
    give_block(b, to);
    0
}
//= i32 IDirect3DStateBlock9_Capture(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DStateBlock9_Capture(this: u32) -> i32 {
    let Some(b) = device().blocks.get_mut(&this) else { return INVALID };
    capture(b);
    0
}
//= i32 IDirect3DStateBlock9_Apply(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DStateBlock9_Apply(this: u32) -> i32 {
    // Setting may release objects, but never this block, which the program has.
    let Some(b) = device().blocks.remove(&this) else { return INVALID };
    for unit in (0..at::END).filter(|u| b.set[*u as usize]) {
        set(unit, &b.values[unit as usize..(unit + kind(unit).1) as usize]);
    }
    device().blocks.insert(this, b);
    0
}

// ---- Declarations, shaders and queries --------------------------------------------------------

fn new_code(interface: &str, op: u32, head: &[u32], code: Vec<u32>, to: u32) -> i32 {
    let object = com::create(interface);
    command(op, &[&[object], head, &code].concat());
    device().codes.insert(object, code);
    write(to, object);
    0
}
//= i32 IDirect3DDevice9_CreateVertexDeclaration(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_CreateVertexDeclaration(_this: u32, elements: u32, to: u32) -> i32 {
    if elements == 0 {
        return INVALID;
    }
    // Elements of eight bytes, up to one of stream 255.
    let n = (0..64).take_while(|i| read::<u16>(elements + 8 * i) & 0xff != 0xff).count() as u32;
    let code = (0..2 * n).map(|i| read(elements + 4 * i)).collect();
    new_code("IDirect3DVertexDeclaration9", op::DECLARATION, &[], code, to)
}
//= i32 IDirect3DVertexDeclaration9_GetDeclaration(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DVertexDeclaration9_GetDeclaration(this: u32, to: u32, count: u32) -> i32 {
    let Some(code) = device().codes.get(&this) else { return INVALID };
    put(count, code.len() as u32 / 2 + 1);
    if to != 0 {
        // The last one: stream 255, of the type 17.
        for (i, w) in code.iter().chain(&[0xff, 17]).enumerate() {
            write(to + 4 * i as u32, *w);
        }
    }
    0
}

fn new_shader(interface: &str, kind: u32, code: u32, to: u32) -> i32 {
    if code == 0 || read::<u32>(code) >> 16 != kind {
        return INVALID;
    }
    let mut n = 1;
    loop {
        let token: u32 = read(code + 4 * n);
        n += 1;
        match token & 0xffff {
            0xffff if token == 0xffff => break,
            // A comment, which may have anything in it.
            0xfffe => n += token >> 16 & 0x7fff,
            _ => {}
        }
        if n > 1 << 16 {
            log("binlift: a shader has no end");
            return INVALID;
        }
    }
    let code = (0..n).map(|i| read(code + 4 * i)).collect();
    new_code(interface, op::SHADER, &[], code, to)
}
//= i32 IDirect3DDevice9_CreateVertexShader(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_CreateVertexShader(_this: u32, code: u32, to: u32) -> i32 {
    new_shader("IDirect3DVertexShader9", 0xfffe, code, to)
}
//= i32 IDirect3DDevice9_CreatePixelShader(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_CreatePixelShader(_this: u32, code: u32, to: u32) -> i32 {
    new_shader("IDirect3DPixelShader9", 0xffff, code, to)
}
//= i32 IDirect3DVertexShader9_GetFunction|IDirect3DPixelShader9_GetFunction(ptr, ptr, ptr) = x_IDirect3DVertexShader9_GetFunction
#[no_mangle]
pub extern "C" fn x_IDirect3DVertexShader9_GetFunction(this: u32, to: u32, size: u32) -> i32 {
    let Some(code) = device().codes.get(&this) else { return INVALID };
    put(size, 4 * code.len() as u32);
    if to != 0 {
        for (i, w) in code.iter().enumerate() {
            write(to + 4 * i as u32, *w);
        }
    }
    0
}

// Queries of events, which have always passed. Others are not offered.
//= i32 IDirect3DDevice9_CreateQuery(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_CreateQuery(_this: u32, what: u32, to: u32) -> i32 {
    if what != 8 {
        return NOT_AVAILABLE;
    }
    if to != 0 {
        let object = com::create("IDirect3DQuery9");
        device().queries.insert(object, what);
        write(to, object);
    }
    0
}
//= i32 IDirect3DQuery9_GetType(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DQuery9_GetType(this: u32) -> i32 {
    device().queries.get(&this).map_or(0, |q| *q as i32)
}
//= i32 IDirect3DQuery9_GetDataSize(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DQuery9_GetDataSize(_this: u32) -> i32 {
    4
}
//= i32 IDirect3DQuery9_Issue(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DQuery9_Issue(_this: u32, _flags: u32) -> i32 {
    0
}
//= i32 IDirect3DQuery9_GetData(ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DQuery9_GetData(_this: u32, to: u32, size: u32, _flags: u32) -> i32 {
    if size >= 4 {
        put(to, 1u32);
    }
    0
}

// ---- Drawing -----------------------------------------------------------------------------------

fn vertices(primitive: u32, primitives: u32) -> u32 {
    match primitive {
        1 => primitives,
        2 => primitives * 2,
        3 => primitives + 1,
        4 => primitives * 3,
        _ => primitives + 2,
    }
}

/// Where a draw has its indices.
enum Indices {
    None,
    /// A buffer and the first of them in it.
    Buffer(u32, u32),
    /// The program's memory and the bytes of each.
    Memory(u32, u32),
}

/// `first` is of the vertices, or what is added to each index. `memory` has the
/// vertices of draws without buffers: where, how many bytes and the stride.
fn draw(primitive: u32, primitives: u32, first: u32, indices: Indices, memory: Option<(u32, u32, u32)>) -> i32 {
    if !(1..=6).contains(&primitive) || primitives == 0 {
        return INVALID;
    }
    let count = vertices(primitive, primitives);
    // Indices in memory, or those that are made here: WebGPU has no fans.
    let index = |at: u32, wide: u32, i: u32| {
        if wide == 2 {
            read::<u16>(at + 2 * i) as u32
        } else {
            read::<u32>(at + 4 * i)
        }
    };
    let (mut buffer, mut start, mut wide) = (0, 0, 4);
    let mut list: Vec<u32> = Vec::new();
    let mut source = None;
    match indices {
        Indices::None => {}
        Indices::Memory(at, wide) => source = Some((at, wide)),
        Indices::Buffer(object, first) => {
            let Some(b) = device().buffers.get(&object) else { return INVALID };
            wide = if b.format == 101 { 2 } else { 4 };
            if (first as u64 + count as u64) * wide as u64 > b.length as u64 {
                return INVALID;
            }
            (buffer, start) = (object, first);
            source = Some((b.data + first * wide, wide));
        }
    }
    let fan = primitive == 6;
    if fan {
        let one = |i: u32| source.map_or(i, |(at, wide)| index(at, wide, i));
        // In this order as flat colors are those of the first corner.
        list.extend((0..primitives).flat_map(|i| [one(i + 1), one(i + 2), one(0)]));
        (buffer, start) = (0, 0);
    } else if let (0, Some((at, wide))) = (buffer, source) {
        list.extend((0..count).map(|i| index(at, wide, i)));
    }
    if buffer == 0 {
        wide = 4;
    }
    let count = if fan { primitives * 3 } else { count };
    let instanced = get(at::STREAM + 3) & 0x4000_0000 != 0;
    let instances = if instanced { get(at::STREAM + 3) & 0x3fff_ffff } else { 1 };
    send_state();
    let mut w = vec![if fan { 4 } else { primitive }, count, start, first, instances, buffer, wide, list.len() as u32];
    match memory {
        Some((at, length, stride)) => {
            let length = length.next_multiple_of(4);
            w.extend([length, 1, 0, 0, 0, stride, 0]);
            crate::d3d8::append(&mut w, at, length);
        }
        None => {
            w.extend([0, 0]);
            let mut n = 0;
            for i in 0..16 {
                let [object, offset, stride, frequency]: [u32; 4] =
                    std::array::from_fn(|k| get(at::STREAM + 4 * i + k as u32));
                if object != 0 {
                    // How many instances each vertex is for, or 0.
                    let step = if instanced && frequency & 0x8000_0000 != 0 { frequency & 0x3fff_ffff } else { 0 };
                    w.extend([i, object, offset, stride, step]);
                    n += 1;
                }
            }
            w[9] = n;
        }
    }
    w.extend(list);
    command(op::DRAW, &w);
    flush_much();
    0
}

//= i32 IDirect3DDevice9_DrawPrimitive(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_DrawPrimitive(_this: u32, primitive: u32, start: u32, primitives: u32) -> i32 {
    draw(primitive, primitives, start, Indices::None, None)
}
//= i32 IDirect3DDevice9_DrawIndexedPrimitive(ptr, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_DrawIndexedPrimitive(
    _this: u32,
    primitive: u32,
    base: u32,
    _least: u32,
    _count: u32,
    start: u32,
    primitives: u32,
) -> i32 {
    draw(primitive, primitives, base, Indices::Buffer(get(at::INDICES), start), None)
}
/// Draws from memory leave the first stream unset.
fn forget_stream() {
    let frequency = get(at::STREAM + 3);
    set(at::STREAM, &[0, 0, 0, frequency]);
}
//= i32 IDirect3DDevice9_DrawPrimitiveUP(ptr, i32, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_DrawPrimitiveUP(
    _this: u32,
    primitive: u32,
    primitives: u32,
    data: u32,
    stride: u32,
) -> i32 {
    let length = vertices(primitive, primitives) * stride;
    let result = draw(primitive, primitives, 0, Indices::None, Some((data, length, stride)));
    forget_stream();
    result
}
//= i32 IDirect3DDevice9_DrawIndexedPrimitiveUP(ptr, i32, i32, i32, i32, ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice9_DrawIndexedPrimitiveUP(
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
    let memory = Some((data, (least + count) * stride, stride));
    let result = draw(primitive, primitives, 0, Indices::Memory(indices, wide), memory);
    forget_stream();
    set(at::INDICES, &[0]);
    result
}

// ---- What every resource has ------------------------------------------------------------------

//= i32 IDirect3DSurface9_GetDevice|IDirect3DVolume9_GetDevice|IDirect3DTexture9_GetDevice|IDirect3DCubeTexture9_GetDevice|IDirect3DVolumeTexture9_GetDevice|IDirect3DVertexBuffer9_GetDevice|IDirect3DIndexBuffer9_GetDevice(ptr, ptr) = x_IDirect3DSurface9_GetDevice
//= i32 IDirect3DVertexDeclaration9_GetDevice|IDirect3DVertexShader9_GetDevice|IDirect3DPixelShader9_GetDevice|IDirect3DStateBlock9_GetDevice|IDirect3DQuery9_GetDevice|IDirect3DSwapChain9_GetDevice(ptr, ptr) = x_IDirect3DSurface9_GetDevice
#[no_mangle]
pub extern "C" fn x_IDirect3DSurface9_GetDevice(_this: u32, to: u32) -> i32 {
    com::give(to, device().object);
    0
}
//= i32 IDirect3DSurface9_GetType|IDirect3DTexture9_GetType|IDirect3DCubeTexture9_GetType|IDirect3DVolumeTexture9_GetType|IDirect3DVertexBuffer9_GetType|IDirect3DIndexBuffer9_GetType(ptr) = x_IDirect3DSurface9_GetType
#[no_mangle]
pub extern "C" fn x_IDirect3DSurface9_GetType(this: u32) -> i32 {
    let d = device();
    if let Some(t) = d.textures.get(&this) {
        return match t.shape {
            Shape::Flat => 3,
            Shape::Volume => 4,
            Shape::Cube => 5,
        };
    }
    d.buffers.get(&this).map_or(1, |b| 6 + b.indices as i32)
}
//= i32 IDirect3DSurface9_SetPriority|IDirect3DTexture9_SetPriority|IDirect3DCubeTexture9_SetPriority|IDirect3DVolumeTexture9_SetPriority|IDirect3DVertexBuffer9_SetPriority|IDirect3DIndexBuffer9_SetPriority(ptr, i32) = x_IDirect3DSurface9_SetPriority
//= i32 IDirect3DSurface9_FreePrivateData|IDirect3DVolume9_FreePrivateData|IDirect3DTexture9_FreePrivateData|IDirect3DCubeTexture9_FreePrivateData|IDirect3DVolumeTexture9_FreePrivateData|IDirect3DVertexBuffer9_FreePrivateData|IDirect3DIndexBuffer9_FreePrivateData(ptr, ptr) = x_IDirect3DSurface9_SetPriority
#[no_mangle]
pub extern "C" fn x_IDirect3DSurface9_SetPriority(_this: u32, _v: u32) -> i32 {
    0
}
//= i32 IDirect3DSurface9_GetPriority|IDirect3DTexture9_GetPriority|IDirect3DCubeTexture9_GetPriority|IDirect3DVolumeTexture9_GetPriority|IDirect3DVertexBuffer9_GetPriority|IDirect3DIndexBuffer9_GetPriority(ptr) = x_IDirect3DSurface9_GetPriority
//= void IDirect3DSurface9_PreLoad|IDirect3DTexture9_PreLoad|IDirect3DCubeTexture9_PreLoad|IDirect3DVolumeTexture9_PreLoad|IDirect3DVertexBuffer9_PreLoad|IDirect3DIndexBuffer9_PreLoad(ptr) = x_IDirect3DSurface9_PreLoad
#[no_mangle]
pub extern "C" fn x_IDirect3DSurface9_GetPriority(_this: u32) -> i32 {
    0
}
#[no_mangle]
pub extern "C" fn x_IDirect3DSurface9_PreLoad(_this: u32) {}

// ---- For Direct3D 1 to 7, which draws with this device ---------------------------

/// A state's first word, as `at` numbers them, and what is there.
pub(crate) mod older {
    use super::*;

    pub(crate) use super::at;

    /// A device with no window of its own: what it draws to is read back.
    pub(crate) fn device_without_window(width: u32, height: u32) {
        if device().object == 0 {
            device().object = com::create("IDirect3DDevice9");
        }
        command(op::DEVICE, &[width, height]);
        // The page has made its canvas this large.
        crate::sdl::render::redraw();
        defaults();
    }
    pub(crate) fn state(word: u32) -> u32 {
        get(word)
    }
    pub(crate) fn change(word: u32, values: &[u32]) {
        set(word, values);
    }
    /// Colors to draw to, or a depth and stencil.
    pub(crate) fn target(width: u32, height: u32, depth: bool) -> u32 {
        let (format, usage) = if depth { (75, 2) } else { (22, 1) };
        new_surface(0, width, height, format, usage, 0)
    }
    pub(crate) fn draw_to(color: u32, depth: u32) {
        set_target(0, color);
        set_target(4, depth);
    }
    /// What was drawn, brought to memory: where it is, and the bytes of a row.
    pub(crate) fn fetch(surface: u32) -> Option<(u32, u32)> {
        let p = piece(surface)?;
        let from = *p;
        read_into(&from, p);
        Some((p.bytes(), p.pitch()))
    }
    pub(crate) fn memory_of(surface: u32) -> Option<(u32, u32)> {
        piece(surface).map(|p| (p.bytes(), p.pitch()))
    }
    /// Send all of a surface's memory to the page.
    pub(crate) fn push(surface: u32) {
        let Some(p) = piece(surface).map(|p| *p) else { return };
        upload(&p, p.all(), &p, [0, 0, 0]);
    }
    /// A texture of `levels` sizes, a cube of six faces or flat.
    pub(crate) fn texture(width: u32, height: u32, levels: u32, cube: bool, format: u32) -> u32 {
        let to = alloc(4);
        let shape = if cube { Shape::Cube } else { Shape::Flat };
        let made = create_texture(shape, [width, height, 1], levels, 0, format, 1, to);
        let texture = if made == 0 { read(to) } else { 0 };
        free(to);
        texture
    }
    /// Where a level of a face is, the bytes of a row, and its size.
    pub(crate) fn level(texture: u32, face: u32, level: u32) -> Option<(u32, u32, u32, u32)> {
        let t = device().textures.get_mut(&texture)?;
        let p = t.pieces.iter_mut().find(|p| p.face == face && p.level == level)?;
        Some((p.bytes(), p.pitch(), p.width, p.height))
    }
    pub(crate) fn push_texture(texture: u32) {
        let Some(pieces) = device().textures.get(&texture).map(|t| t.pieces.clone()) else { return };
        for p in pieces.iter().filter(|p| p.data != 0) {
            upload(p, p.all(), p, [0, 0, 0]);
        }
    }
    pub(crate) fn drop_object(object: u32) {
        if object != 0 {
            com::x_IUnknown_Release(object);
        }
    }
}
