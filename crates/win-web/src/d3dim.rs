//! Direct3D 1 to 7, immediate mode on DirectDraw surfaces, as
//! `lift-winapi/src/macos/win32/d3dim.m` has it for macOS. It draws with the
//! device of Direct3D 9 in `d3d9.rs`.
//!
//! A surface that is drawn to keeps its pixels in two places, the memory the
//! program sees and a texture of the page. Whoever is about to use one side asks
//! for it to be brought up to date (`sync`).

use crate::core::{self, global, *};
use crate::d3d9::older::{self as nine, at};
use crate::ddraw::{self, Facts};
use crate::host;
use std::collections::BTreeMap;

const OK: u32 = 0;
const FAILED: u32 = 0x8000_4005;
const NOINTERFACE: u32 = 0x8000_4002;
const INVALID: u32 = 0x8007_0057;
const NOMEMORY: u32 = 0x8007_000e;

// Capabilities of surfaces.
const PRIMARY: u32 = 0x200;
const ZBUFFER: u32 = 0x2_0000;

const X8R8G8B8_SHAPE: u32 = 0x1c4; // transformed, two colors, one texture
const DXT: [u32; 5] = [0x3154_5844, 0x3254_5844, 0x3354_5844, 0x3454_5844, 0x3554_5844];

// ---- Objects ------------------------------------------------------------------

const METHODS_D3D: [(&str, &str); 4] = [
    ("IDirect3D", "QueryInterface AddRef Release Initialize EnumDevices CreateLight CreateMaterial CreateViewport FindDevice"),
    ("IDirect3D2", "QueryInterface AddRef Release EnumDevices CreateLight CreateMaterial CreateViewport FindDevice CreateDevice"),
    (
        "IDirect3D3",
        "QueryInterface AddRef Release EnumDevices CreateLight CreateMaterial CreateViewport FindDevice CreateDevice \
         CreateVertexBuffer EnumZBufferFormats EvictManagedTextures",
    ),
    (
        "IDirect3D7",
        "QueryInterface AddRef Release EnumDevices CreateDevice CreateVertexBuffer EnumZBufferFormats EvictManagedTextures",
    ),
];
const METHODS_DEVICE: [(&str, &str); 4] = [
    (
        "IDirect3DDevice",
        "QueryInterface AddRef Release Initialize GetCaps SwapTextureHandles CreateExecuteBuffer GetStats Execute \
         AddViewport DeleteViewport NextViewport Pick GetPickRecords EnumTextureFormats CreateMatrix SetMatrix GetMatrix \
         DeleteMatrix BeginScene EndScene GetDirect3D",
    ),
    (
        "IDirect3DDevice2",
        "QueryInterface AddRef Release GetCaps SwapTextureHandles GetStats AddViewport DeleteViewport NextViewport \
         EnumTextureFormats BeginScene EndScene GetDirect3D SetCurrentViewport GetCurrentViewport SetRenderTarget \
         GetRenderTarget Begin BeginIndexed Vertex Index End GetRenderState SetRenderState GetLightState SetLightState \
         SetTransform GetTransform MultiplyTransform DrawPrimitive DrawIndexedPrimitive SetClipStatus GetClipStatus",
    ),
    (
        "IDirect3DDevice3",
        "QueryInterface AddRef Release GetCaps GetStats AddViewport DeleteViewport NextViewport EnumTextureFormats \
         BeginScene EndScene GetDirect3D SetCurrentViewport GetCurrentViewport SetRenderTarget GetRenderTarget Begin \
         BeginIndexed Vertex Index End GetRenderState SetRenderState GetLightState SetLightState SetTransform GetTransform \
         MultiplyTransform DrawPrimitive DrawIndexedPrimitive SetClipStatus GetClipStatus DrawPrimitiveStrided \
         DrawIndexedPrimitiveStrided DrawPrimitiveVB DrawIndexedPrimitiveVB ComputeSphereVisibility GetTexture SetTexture \
         GetTextureStageState SetTextureStageState ValidateDevice",
    ),
    (
        "IDirect3DDevice7",
        "QueryInterface AddRef Release GetCaps EnumTextureFormats BeginScene EndScene GetDirect3D SetRenderTarget \
         GetRenderTarget Clear SetTransform GetTransform SetViewport MultiplyTransform GetViewport SetMaterial GetMaterial \
         SetLight GetLight SetRenderState GetRenderState BeginStateBlock EndStateBlock PreLoad DrawPrimitive \
         DrawIndexedPrimitive SetClipStatus GetClipStatus DrawPrimitiveStrided DrawIndexedPrimitiveStrided DrawPrimitiveVB \
         DrawIndexedPrimitiveVB ComputeSphereVisibility GetTexture SetTexture GetTextureStageState SetTextureStageState \
         ValidateDevice ApplyStateBlock CaptureStateBlock DeleteStateBlock CreateStateBlock Load LightEnable GetLightEnable \
         SetClipPlane GetClipPlane GetInfo",
    ),
];
const METHODS_VIEWPORT: [(&str, &str); 3] = [
    (
        "IDirect3DViewport",
        "QueryInterface AddRef Release Initialize GetViewport SetViewport TransformVertices LightElements SetBackground \
         GetBackground SetBackgroundDepth GetBackgroundDepth Clear AddLight DeleteLight NextLight",
    ),
    (
        "IDirect3DViewport2",
        "QueryInterface AddRef Release Initialize GetViewport SetViewport TransformVertices LightElements SetBackground \
         GetBackground SetBackgroundDepth GetBackgroundDepth Clear AddLight DeleteLight NextLight GetViewport2 SetViewport2",
    ),
    (
        "IDirect3DViewport3",
        "QueryInterface AddRef Release Initialize GetViewport SetViewport TransformVertices LightElements SetBackground \
         GetBackground SetBackgroundDepth GetBackgroundDepth Clear AddLight DeleteLight NextLight GetViewport2 SetViewport2 \
         SetBackgroundDepth2 GetBackgroundDepth2 Clear2",
    ),
];
const METHODS_MATERIAL: [(&str, &str); 3] = [
    ("IDirect3DMaterial", "QueryInterface AddRef Release Initialize SetMaterial GetMaterial GetHandle Reserve Unreserve"),
    ("IDirect3DMaterial2", "QueryInterface AddRef Release SetMaterial GetMaterial GetHandle"),
    ("IDirect3DMaterial3", "QueryInterface AddRef Release SetMaterial GetMaterial GetHandle"),
];
const METHODS_LIGHT: (&str, &str) = ("IDirect3DLight", "QueryInterface AddRef Release Initialize SetLight GetLight");
const METHODS_TEXTURE: [(&str, &str); 2] = [
    ("IDirect3DTexture", "QueryInterface AddRef Release Initialize GetHandle PaletteChanged Load Unload"),
    ("IDirect3DTexture2", "QueryInterface AddRef Release GetHandle PaletteChanged Load"),
];
const METHODS_EXECUTE: (&str, &str) =
    ("IDirect3DExecuteBuffer", "QueryInterface AddRef Release Initialize Lock Unlock SetExecuteData GetExecuteData Validate Optimize");
const METHODS_VERTICES: [(&str, &str); 2] = [
    ("IDirect3DVertexBuffer", "QueryInterface AddRef Release Lock Unlock ProcessVertices GetVertexBufferDesc Optimize"),
    (
        "IDirect3DVertexBuffer7",
        "QueryInterface AddRef Release Lock Unlock ProcessVertices GetVertexBufferDesc Optimize ProcessVerticesStrided",
    ),
];

#[derive(Default)]
struct Material {
    /// Diffuse, ambient, specular, emissive and power.
    values: [u32; 17],
    texture: u32,
    handle: u32,
}
#[derive(Default)]
struct Light {
    /// `D3DLIGHT9`.
    values: [u32; 26],
    flags: u32,
    set: bool,
}
#[derive(Default)]
struct Viewport {
    /// `D3DVIEWPORT2`.
    data: [u32; 11],
    background: u32,
    lights: [u32; 8],
    device: u32,
}
#[derive(Default)]
struct Execute {
    /// The memory of the program, and its length.
    bytes: u32,
    size: u32,
    /// `D3DEXECUTEDATA`.
    data: [u32; 12],
    /// The vertices after processing, in the program's memory.
    made: u32,
}
#[derive(Default)]
struct Vertices {
    caps: u32,
    fvf: u32,
    count: u32,
    bytes: u32,
}
#[derive(Default)]
struct Device {
    version: u32,
    /// The DirectDraw surface drawn to, and its DirectDraw.
    target: u32,
    draw: u32,
    holds: bool,
    scene: bool,
    viewport: u32,
    viewports: [u32; 8],
    /// State blocks of version 7.
    blocks: [u32; 32],
    /// What the program gave for the stages, and the surfaces of that.
    textures: [u32; 8],
    bound: [u32; 8],
    material: u32,
    texture_blend: u32,
    color_key: u32,
    // `Begin`, `Vertex`, `Index` and `End` gather what is drawn.
    kind: u32,
    fvf: u32,
    gathered: Vec<u8>,
    indices: Vec<u16>,
    indexed: bool,
}

enum Body {
    Factory { draw: u32 },
    Device(Box<Device>),
    Viewport(Viewport),
    Material(Material),
    Light(Light),
    Execute(Execute),
    Vertices(Vertices),
}

struct Object {
    refs: u32,
    faces: [u32; 4],
    body: Body,
}

/// What a DirectDraw surface has for Direct3D.
#[derive(Default)]
struct Extra {
    /// Drawn to, or the depth of it: a surface of version 9.
    target: u32,
    size: (u32, u32),
    /// The page has what the memory does not.
    newer: bool,
    /// Which state of the memory the page has.
    seen: Option<u32>,
    /// A fill of a depth buffer, not yet done.
    fill: Option<f32>,
    /// The copy that is sampled, what it was made from, and its shape.
    texture: u32,
    texture_seen: u32,
    shape: (u32, u32, u32, bool),
    keyed: bool,
    /// The handle of versions 1 to 3.
    handle: u32,
    faces: [u32; 2],
}

#[derive(Clone, Copy)]
enum Handled {
    Surface(u32),
    Material(u32),
}

#[derive(Default)]
struct All {
    objects: BTreeMap<u32, Object>,
    next: u32,
    surfaces: BTreeMap<u32, Extra>,
    tables: BTreeMap<&'static str, u32>,
    /// Handles of textures and materials, which are numbers of the program.
    handles: BTreeMap<u32, Handled>,
    matrices: BTreeMap<u32, [f32; 16]>,
    picks: Vec<(u32, f32)>,
    picking: Option<(i32, i32)>,
}

fn all() -> &'static mut All {
    global!(ALL: All = All::default())
}
fn extra(surface: u32) -> &'static mut Extra {
    all().surfaces.entry(surface).or_default()
}

fn add(body: Body) -> u32 {
    let a = all();
    a.next += 1;
    a.objects.insert(a.next, Object { refs: 1, faces: [0; 4], body });
    a.next
}
macro_rules! body {
    ($name:ident, $variant:ident, $type:ty) => {
        fn $name(id: u32) -> Option<&'static mut $type> {
            match all().objects.get_mut(&id) {
                Some(Object { body: Body::$variant(x), .. }) => Some(x),
                _ => None,
            }
        }
    };
}
body!(device, Device, Device);
body!(viewport, Viewport, Viewport);
body!(material, Material, Material);
body!(light, Light, Light);
body!(execute, Execute, Execute);
body!(vertices, Vertices, Vertices);

fn factory_draw(id: u32) -> u32 {
    match all().objects.get(&id) {
        Some(Object { body: Body::Factory { draw }, .. }) => *draw,
        _ => 0,
    }
}

/// The object behind what the program holds: a table and its number.
fn behind(face: u32) -> u32 {
    if face == 0 {
        0
    } else {
        read(face + 4)
    }
}
fn table((name, methods): (&'static str, &'static str)) -> u32 {
    if let Some(&t) = all().tables.get(name) {
        return t;
    }
    let t = alloc(4 * methods.split_whitespace().count() as u32);
    for (n, method) in methods.split_whitespace().enumerate() {
        let found = named(&format!("{name}_{method}"));
        if found == 0 {
            host::log(&format!("d3d: no entry for {name}_{method}"));
        }
        write(t + 4 * n as u32, found);
    }
    all().tables.insert(name, t);
    t
}
fn new_face(interface: (&'static str, &'static str), number: u32) -> u32 {
    let t = table(interface);
    let face = alloc(8);
    write(face, t);
    write(face + 4, number);
    face
}
fn face(id: u32, slot: usize, interface: (&'static str, &'static str)) -> u32 {
    let Some(old) = all().objects.get(&id).map(|o| o.faces[slot]) else { return 0 };
    if old != 0 {
        return old;
    }
    let new = new_face(interface, id);
    if let Some(o) = all().objects.get_mut(&id) {
        o.faces[slot] = new;
    }
    new
}
fn hold(id: u32) -> u32 {
    all().objects.get_mut(&id).map_or(0, |o| {
        o.refs += 1;
        o.refs
    })
}
/// Give up a reference of a viewport, material, light or buffer.
fn release(id: u32) -> u32 {
    let Some(o) = all().objects.get_mut(&id) else { return 0 };
    o.refs -= 1;
    if o.refs != 0 {
        return o.refs;
    }
    let Some(o) = all().objects.remove(&id) else { return 0 };
    o.faces.iter().filter(|&&f| f != 0).for_each(|&f| free(f));
    match o.body {
        Body::Vertices(v) => free(v.bytes),
        Body::Material(m) => {
            all().handles.remove(&m.handle);
        }
        Body::Execute(e) => {
            free(e.bytes);
            if e.made != 0 {
                free(e.made);
            }
        }
        _ => {}
    }
    0
}

fn new_handle(what: Handled) -> u32 {
    let h = (1..4096).find(|h| !all().handles.contains_key(h)).unwrap_or(0);
    if h != 0 {
        all().handles.insert(h, what);
    }
    h
}
fn handled_surface(h: u32) -> u32 {
    match all().handles.get(&h) {
        Some(Handled::Surface(s)) => *s,
        _ => 0,
    }
}
fn handled_material(h: u32) -> u32 {
    match all().handles.get(&h) {
        Some(Handled::Material(m)) => *m,
        _ => 0,
    }
}

// ---- Pixels -------------------------------------------------------------------

fn part(v: u32, mask: u32, none: u32) -> u32 {
    if mask == 0 {
        return none;
    }
    let shift = mask.trailing_zeros();
    (((v & mask) >> shift) as u64 * 255 / (mask >> shift) as u64) as u32
}
fn into(part: u32, mask: u32) -> u32 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    (((part as u64 * (mask >> shift) as u64 + 127) / 255) as u32) << shift
}
fn get(at: u32, size: u32) -> u32 {
    let mut b = [0; 4];
    b[..size as usize].copy_from_slice(bytes(at, size));
    u32::from_le_bytes(b)
}
/// A surface as A8R8G8B8 at `to`. The pixels of its color key come out clear.
fn read_pixels(s: &Facts, colors: Option<&[u32]>, to: u32, pitch: u32, key: Option<[u32; 2]>, keyed: &mut bool) {
    let size = s.depth.div_ceil(8);
    let [red, green, blue, alpha] = s.masks;
    for y in 0..s.height {
        for x in 0..s.width {
            let v = get(s.bits + y * s.pitch + x * size, size);
            let mut c = if s.depth == 8 {
                0xff00_0000 | colors.map_or(v * 0x01_0101, |c| c[v as usize])
            } else {
                part(v, if s.flags & 1 != 0 { alpha } else { 0 }, 255) << 24
                    | part(v, red, 0) << 16
                    | part(v, green, 0) << 8
                    | part(v, blue, 0)
            };
            if key.is_some_and(|k| v >= k[0] && v <= k[1]) {
                c &= 0xff_ffff;
                *keyed = true;
            }
            write(to + y * pitch + 4 * x, c);
        }
    }
}
fn write_pixels(s: &Facts, from: u32, pitch: u32) {
    if s.depth <= 8 {
        return;
    }
    let size = s.depth.div_ceil(8);
    let [red, green, blue, alpha] = s.masks;
    for y in 0..s.height {
        for x in 0..s.width {
            let c: u32 = read(from + y * pitch + 4 * x);
            let v = into(c >> 16 & 255, red)
                | into(c >> 8 & 255, green)
                | into(c & 255, blue)
                | if s.flags & 1 != 0 { into(c >> 24, alpha) } else { 0 };
            bytes(s.bits + y * s.pitch + x * size, size).copy_from_slice(&v.to_le_bytes()[..size as usize]);
        }
    }
}

/// The pixels of a target, from the page to the memory of its surface.
pub fn sync(surface: u32) {
    let Some(m) = all().surfaces.get_mut(&surface).filter(|m| m.newer) else { return };
    m.newer = false;
    let target = m.target;
    let Some(s) = ddraw::facts(surface) else { return };
    extra(surface).seen = Some(s.uniqueness);
    if let Some((data, pitch)) = nine::fetch(target) {
        write_pixels(&s, data, pitch);
    }
}
/// What the program wrote since, to the page.
fn upload(surface: u32) {
    let Some(s) = ddraw::facts(surface) else { return };
    let m = extra(surface);
    if m.newer || m.seen == Some(s.uniqueness) || s.depth < 8 || m.target == 0 {
        return;
    }
    m.seen = Some(s.uniqueness);
    let target = m.target;
    if let Some((data, pitch)) = nine::memory_of(target) {
        read_pixels(&s, s.colors.as_deref(), data, pitch, None, &mut false);
        nine::push(target);
    }
}
pub fn fill_depth(surface: u32, value: u32) {
    let Some(s) = ddraw::facts(surface) else { return };
    if s.caps & ZBUFFER == 0 {
        return;
    }
    let most = if s.depth >= 32 {
        u32::MAX
    } else if s.masks[1] != 0 {
        s.masks[1]
    } else {
        (1u32 << if s.depth != 0 { s.depth } else { 16 }) - 1
    };
    extra(surface).fill = Some(((value & most) as f64 / most as f64) as f32);
}
/// A surface is no more.
pub fn gone(surface: u32) {
    let Some(m) = all().surfaces.remove(&surface) else { return };
    all().handles.remove(&m.handle);
    m.faces.iter().filter(|&&f| f != 0).for_each(|&f| free(f));
    let devices: Vec<u32> = all().objects.keys().copied().collect();
    for d in devices.into_iter().filter_map(device) {
        for i in 0..8 {
            if d.bound[i] == surface {
                (d.bound[i], d.textures[i]) = (0, 0);
                nine::change(at::TEXTURE + i as u32, &[0]);
            }
        }
        if d.target == surface {
            d.target = 0;
        }
    }
    nine::drop_object(m.target);
    nine::drop_object(m.texture);
}

// ---- Targets ------------------------------------------------------------------

fn target_of(surface: u32, depth: bool) -> u32 {
    let Some(s) = ddraw::facts(surface) else { return 0 };
    let size = (s.width, s.height);
    let m = extra(surface);
    if m.target != 0 && m.size != size {
        sync(surface);
        nine::drop_object(std::mem::take(&mut extra(surface).target));
    }
    let m = extra(surface);
    if m.target == 0 {
        m.target = nine::target(s.width, s.height, depth);
        (m.size, m.seen) = (size, None);
        if depth && m.fill.is_none() {
            m.fill = Some(1.0);
        }
    }
    m.target
}
/// Draw to the surface of the device.
fn bind_target(id: u32) -> bool {
    let Some(surface) = device(id).map(|d| d.target).filter(|&t| t != 0) else { return false };
    let color = target_of(surface, false);
    let depth = match ddraw::depth_of(surface) {
        0 => 0,
        z => target_of(z, true),
    };
    nine::draw_to(color, depth);
    color != 0
}
fn full_view(width: u32, height: u32) -> [u32; 6] {
    [0, 0, width, height, 0, 1f32.to_bits()]
}
/// The viewport, set for one thing and then as it was.
fn viewed<T>(view: [u32; 6], what: impl FnOnce() -> T) -> T {
    let was: [u32; 6] = std::array::from_fn(|i| nine::state(at::VIEWPORT + i as u32));
    nine::change(at::VIEWPORT, &view);
    let result = what();
    nine::change(at::VIEWPORT, &was);
    result
}
fn clear(count: u32, rects: u32, flags: u32, color: u32, z: f32, stencil: u32) {
    crate::d3d9::x_IDirect3DDevice9_Clear(0, count, rects, flags, color, z, stencil);
}
/// Before anything is drawn.
fn ready(id: u32) -> bool {
    if !bind_target(id) {
        return false;
    }
    let Some(surface) = device(id).map(|d| d.target) else { return false };
    upload(surface);
    let z = ddraw::depth_of(surface);
    if z != 0 {
        if let Some(fill) = extra(z).fill.take() {
            let (w, h) = extra(z).size;
            viewed(full_view(w, h), || clear(0, 0, 2, 0, fill, 0));
        }
    }
    true
}
fn drew(id: u32) {
    if let Some(surface) = device(id).map(|d| d.target) {
        extra(surface).newer = true;
    }
}
/// Outside a scene, what was drawn to the screen is on it at once.
fn scene_end(id: u32) {
    let Some(d) = device(id) else { return };
    d.scene = false;
    let target = d.target;
    if ddraw::facts(target).is_some_and(|s| s.caps & PRIMARY != 0) {
        ddraw::wrote(target);
    }
}

// ---- Textures -----------------------------------------------------------------

/// The texture of version 9 for a surface and the smaller ones that follow it.
fn texture_of(surface: u32) -> u32 {
    sync(surface);
    let Some(s) = ddraw::facts(surface) else { return 0 };
    let dxt = s.flags & 4 != 0 && DXT.contains(&s.fourcc);
    if !dxt && s.depth < 8 {
        return 0;
    }
    // Of a cube map there are six faces, of anything else one.
    let cube = ddraw::cube_face(surface, 0) != 0 || ddraw::cube_face(surface, 1) != 0;
    let mut levels: Vec<Vec<u32>> = Vec::new();
    let mut seen = s.colors.as_deref().map_or(0u32, |c| c.iter().fold(0, |sum, &v| sum.wrapping_mul(31).wrapping_add(v)));
    if let Some(k) = s.key {
        seen = seen.wrapping_add(k[0].wrapping_mul(7).wrapping_add(k[1]).wrapping_add(1));
    }
    for f in 0..if cube { 6 } else { 1 } {
        let mut one = if cube { ddraw::cube_face(surface, f) } else { surface };
        let mut list = Vec::new();
        while one != 0 && list.len() < 16 {
            // What was drawn to is brought back first.
            sync(one);
            seen = seen.wrapping_mul(31).wrapping_add(ddraw::facts(one).map_or(0, |x| x.uniqueness));
            list.push(one);
            one = ddraw::smaller(one);
        }
        levels.push(list);
    }
    let count = levels.iter().map(Vec::len).max().unwrap_or(1) as u32;
    let shape = (s.width, s.height, count, cube);
    let m = extra(surface);
    if m.texture != 0 && m.texture_seen == seen && m.shape == shape {
        return m.texture;
    }
    if m.texture != 0 && m.shape != shape {
        nine::drop_object(std::mem::take(&mut m.texture));
    }
    if m.texture == 0 {
        m.texture = nine::texture(s.width, s.height, count, cube, if dxt { s.fourcc } else { 21 });
        m.shape = shape;
    }
    let texture = m.texture;
    let mut keyed = false;
    for (f, list) in levels.iter().enumerate() {
        for (l, &one) in list.iter().enumerate() {
            let Some(mut n) = ddraw::facts(one) else { continue };
            let Some((data, pitch, w, h)) = nine::level(texture, f as u32, l as u32) else { continue };
            if dxt {
                let block = if s.fourcc == DXT[0] { 8 } else { 16 };
                let size = w.div_ceil(4) * h.div_ceil(4) * block;
                let from = bytes(n.bits, size).to_vec();
                bytes(data, size).copy_from_slice(&from);
            } else if (n.width, n.height) == (w, h) {
                n.key = s.key;
                read_pixels(&n, n.colors.as_deref().or(s.colors.as_deref()), data, pitch, s.key, &mut keyed);
            }
        }
    }
    nine::push_texture(texture);
    let m = extra(surface);
    (m.texture_seen, m.keyed) = (seen, keyed);
    texture
}
fn stage(n: u32, what: u32) -> u32 {
    at::STAGE + 33 * n + what
}
/// `D3DTBLEND`, which versions 2 and 3 say how a texture is put on with.
fn blend_mode(id: u32) {
    let Some(d) = device(id) else { return };
    let (mode, bound) = (d.texture_blend, d.bound[0]);
    let alpha = ddraw::facts(bound).is_some_and(|s| s.flags & 1 != 0 || s.flags & 4 != 0);
    const DIFFUSE: u32 = 0;
    const CURRENT: u32 = 1;
    const TEXTURE: u32 = 2;
    const TAKE1: u32 = 2;
    const TAKE2: u32 = 3;
    const MODULATE: u32 = 4;
    const ADD: u32 = 7;
    const BY_ALPHA: u32 = 13;
    let set = match mode {
        1 | 7 => [TAKE1, TEXTURE, CURRENT, TAKE1, TEXTURE, CURRENT], // decal, copy
        3 => [BY_ALPHA, TEXTURE, DIFFUSE, TAKE2, TEXTURE, DIFFUSE],  // decal by alpha
        4 | 6 => [MODULATE, TEXTURE, CURRENT, MODULATE, TEXTURE, CURRENT], // modulate alpha
        8 => [ADD, TEXTURE, CURRENT, TAKE2, TEXTURE, DIFFUSE],
        _ => [MODULATE, TEXTURE, CURRENT, if alpha { TAKE1 } else { TAKE2 }, TEXTURE, DIFFUSE],
    };
    for (i, v) in set.into_iter().enumerate() {
        nine::change(stage(0, 1 + i as u32), &[v]);
    }
}
/// Bring the textures of the stages up to date; say whether any has keyed pixels.
fn textures(id: u32) -> bool {
    let Some(d) = device(id) else { return false };
    let (bound, version, mode) = (d.bound, d.version, d.texture_blend);
    let mut keyed = false;
    for (i, surface) in bound.into_iter().enumerate() {
        if surface == 0 {
            continue;
        }
        let t = texture_of(surface);
        nine::change(at::TEXTURE + i as u32, &[t]);
        keyed |= t != 0 && extra(surface).keyed;
    }
    if version < 7 && mode != 0 {
        blend_mode(id);
    }
    keyed
}
fn set_texture(id: u32, n: u32, surface: u32) {
    if let Some(d) = device(id) {
        d.bound[n as usize] = surface;
    }
    if surface == 0 {
        nine::change(at::TEXTURE + n, &[0]);
    }
}

// ---- Drawing ------------------------------------------------------------------

fn stride(fvf: u32) -> u32 {
    let position = fvf & 0x400e;
    let mut n = match position {
        4 | 0x4002 => 16,
        6.. => 12 + 4 * ((position - 4) / 2),
        0 => 0,
        _ => 12,
    };
    n += if fvf & 0x10 != 0 { 12 } else { 0 };
    n += 4 * [0x20, 0x40, 0x80].iter().filter(|&&b| fvf & b != 0).count() as u32;
    for i in 0..(fvf >> 8 & 15).min(8) {
        n += [8, 12, 16, 4][(fvf >> (16 + 2 * i) & 3) as usize];
    }
    n
}
/// `D3DVERTEXTYPE` of versions 2 and 3, or a format of vertices.
fn format_of(kind: u32) -> u32 {
    match kind {
        1 => 0x112,
        2 => 0x1e2,
        3 => 0x1c4,
        f => f,
    }
}
fn primitives(kind: u32, n: u32) -> u32 {
    match kind {
        1 => n,
        2 => n / 2,
        3 => n.saturating_sub(1),
        4 => n / 3,
        _ => n.saturating_sub(2),
    }
}
/// Draw vertices of the program's memory. `indices` is where they are and how
/// many.
fn draw(id: u32, kind: u32, fvf: u32, data: u32, count: u32, indices: Option<(u32, u32)>) -> u32 {
    let n = primitives(kind, indices.map_or(count, |i| i.1));
    if data == 0 || n == 0 || !(1..=6).contains(&kind) || !ready(id) {
        return OK;
    }
    let keyed = textures(id);
    let Some(d) = device(id) else { return OK };
    let (version, lit, color_key) = (d.version, d.material, d.color_key);
    let states = [15, 24, 25, 137];
    let was = states.map(|s| nine::state(at::RENDER + s));
    // Keyed pixels were made clear, and are left out by the alpha test.
    if keyed && color_key != 0 && was[0] == 0 {
        nine::change(at::RENDER + 15, &[1]);
        nine::change(at::RENDER + 24, &[0]);
        nine::change(at::RENDER + 25, &[5]);
    }
    // Only vertices with a normal can be lit; before version 7 a material says
    // that they are to be.
    if fvf & 0x10 == 0 || (version < 7 && lit == 0) {
        nine::change(at::RENDER + 137, &[0]);
    }
    crate::d3d9::x_IDirect3DDevice9_SetFVF(0, fvf);
    let size = stride(fvf);
    match indices {
        Some((at, _)) => {
            crate::d3d9::x_IDirect3DDevice9_DrawIndexedPrimitiveUP(0, kind, 0, count, n, at, 101, data, size)
        }
        None => crate::d3d9::x_IDirect3DDevice9_DrawPrimitiveUP(0, kind, n, data, size),
    };
    for (s, v) in states.into_iter().zip(was) {
        nine::change(at::RENDER + s, &[v]);
    }
    drew(id);
    OK
}

// ---- Transforming by the processor --------------------------------------------

type Matrix = [f32; 16];
const IDENTITY: Matrix = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
fn times(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|i| (0..4).map(|k| a[i / 4 * 4 + k] * b[k * 4 + i % 4]).sum())
}
fn transform(which: u32) -> Matrix {
    std::array::from_fn(|i| f32::from_bits(nine::state(at::TRANSFORM + 16 * which + i as u32)))
}
fn set_matrix(which: u32, m: &Matrix) {
    if which < 512 {
        nine::change(at::TRANSFORM + 16 * which, &m.map(f32::to_bits));
    }
}
fn normalize(v: &mut [f32; 3]) {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n > 0.0 {
        v.iter_mut().for_each(|x| *x /= n);
    }
}
fn dot(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}
fn argb(c: &[f32; 4]) -> u32 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    byte(c[3]) << 24 | byte(c[0]) << 16 | byte(c[1]) << 8 | byte(c[2])
}
/// A row vector, with 1 as its fourth part if `w`, times a matrix.
fn through(p: [f32; 3], w: f32, m: &Matrix) -> [f32; 4] {
    std::array::from_fn(|i| p[0] * m[i] + p[1] * m[4 + i] + p[2] * m[8 + i] + w * m[12 + i])
}
/// The color and the shine of a vertex with a normal, at a place of the world.
fn lit(at_point: [f32; 3], normal: [f32; 3]) -> (u32, u32) {
    let material: [f32; 17] = std::array::from_fn(|i| f32::from_bits(nine::state(at::MATERIAL + i as u32)));
    let ambient = nine::state(at::RENDER + 139);
    let global = |i: u32| (ambient >> (16 - 8 * i) & 255) as f32 / 255.0;
    let mut sum = [0.0; 4];
    let mut shine = [0.0f32; 4];
    for i in 0..3 {
        sum[i] = material[12 + i] + material[4 + i] * global(i as u32);
    }
    sum[3] = material[3];
    let specular = nine::state(at::RENDER + 29) != 0;
    for n in 0..32 {
        if nine::state(at::LIT + n) == 0 {
            continue;
        }
        let word = |i: u32| nine::state(at::LIGHT + 26 * n + i);
        let value = |i: u32| f32::from_bits(word(i));
        let three = |i: u32| [value(i), value(i + 1), value(i + 2)];
        let (kind, position, direction) = (word(0), three(13), three(16));
        let mut to = [0.0; 3];
        let mut reach = 1.0;
        if kind == 3 {
            to = direction.map(|x| -x);
        } else {
            for i in 0..3 {
                to[i] = position[i] - at_point[i];
            }
            let far = dot(&to, &to).sqrt();
            if value(19) > 0.0 && far > value(19) {
                continue;
            }
            let by = value(21) + value(22) * far + value(23) * far * far;
            reach = if by > 0.0 { 1.0 / by } else { 1.0 };
        }
        normalize(&mut to);
        if kind == 2 {
            let mut axis = direction;
            normalize(&mut axis);
            let (cone, inner, outer) = (-dot(&to, &axis), (value(24) / 2.0).cos(), (value(25) / 2.0).cos());
            if cone <= outer {
                continue;
            }
            if cone < inner {
                let falloff = if value(20) != 0.0 { value(20) } else { 1.0 };
                reach *= ((cone - outer) / (inner - outer)).powf(falloff);
            }
        }
        let facing = dot(&normal, &to).max(0.0);
        for i in 0..3 {
            sum[i] += reach * (material[4 + i] * value(9 + i as u32) + facing * material[i] * value(1 + i as u32));
        }
        if specular && facing > 0.0 && material[16] > 0.0 {
            let mut half = [to[0], to[1], to[2] - 1.0];
            normalize(&mut half);
            let h = dot(&normal, &half);
            if h > 0.0 {
                for i in 0..3 {
                    shine[i] += reach * h.powf(material[16]) * material[8 + i] * value(5 + i as u32);
                }
            }
        }
    }
    (argb(&sum), argb(&shine))
}
/// Vertices of one format made into those of another, transformed and lit as
/// asked, or copied.
#[allow(clippy::too_many_arguments)]
fn process(from: u32, from_fvf: u32, from_stride: u32, to: u32, to_fvf: u32, count: u32, transforms: bool, lights: bool) {
    let to_stride = stride(to_fvf);
    let (world, view, projection) = (transform(256), transform(2), transform(3));
    let all = times(&times(&world, &view), &projection);
    let port: [u32; 6] = std::array::from_fn(|i| nine::state(at::VIEWPORT + i as u32));
    let (x0, y0, width, height) = (port[0] as f32, port[1] as f32, port[2] as f32, port[3] as f32);
    let (near, far) = (f32::from_bits(port[4]), f32::from_bits(port[5]));
    let transformed = from_fvf & 0x400e == 4;
    for n in 0..count {
        let (from, to) = (from + n * from_stride, to + n * to_stride);
        let p: [f32; 3] = read(from);
        let mut at = if transformed { 16 } else { 12 };
        let mut normal: Option<[f32; 3]> = None;
        if from_fvf & 0x10 != 0 {
            normal = Some(read(from + at));
            at += 12;
        }
        at += if from_fvf & 0x20 != 0 { 4 } else { 0 };
        let (mut diffuse, mut specular) = (0xffff_ffffu32, 0u32);
        if from_fvf & 0x40 != 0 {
            diffuse = read(from + at);
            at += 4;
        }
        if from_fvf & 0x80 != 0 {
            specular = read(from + at);
            at += 4;
        }
        let mut out = [p[0], p[1], p[2], if transformed { read(from + 12) } else { 1.0 }];
        if transforms && !transformed {
            let [x, y, z, w] = through(p, 1.0, &all);
            let r = if w != 0.0 { 1.0 / w } else { 1.0 };
            out = [x0 + (x * r + 1.0) * width / 2.0, y0 + (1.0 - y * r) * height / 2.0, near + z * r * (far - near), r];
        }
        if let (true, Some(normal)) = (lights, normal) {
            let there = through(p, 1.0, &world);
            let turned = through(normal, 0.0, &world);
            let mut facing = [turned[0], turned[1], turned[2]];
            normalize(&mut facing);
            (diffuse, specular) = lit([there[0], there[1], there[2]], facing);
        }
        let size = if to_fvf & 0x400e == 4 { 16 } else { 12 };
        for i in 0..size / 4 {
            write(to + 4 * i, out[i as usize]);
        }
        let mut put_at = size;
        if to_fvf & 0x10 != 0 {
            write(to + put_at, normal.unwrap_or_default());
            put_at += 12;
        }
        if to_fvf & 0x20 != 0 {
            write(to + put_at, 0u32);
            put_at += 4;
        }
        if to_fvf & 0x40 != 0 {
            write(to + put_at, diffuse);
            put_at += 4;
        }
        if to_fvf & 0x80 != 0 {
            write(to + put_at, specular);
            put_at += 4;
        }
        if to_stride > put_at {
            let want = to_stride - put_at;
            let have = from_stride.saturating_sub(at).min(want);
            let rest = bytes(from + at, have).to_vec();
            let out = bytes(to + put_at, want);
            out.fill(0);
            out[..have as usize].copy_from_slice(&rest);
        }
    }
}

// ---- IDirect3D ----------------------------------------------------------------

fn is_device(first: u32) -> bool {
    // RGB, HAL, ramp, MMX, reference, with transforming and lighting.
    matches!(first, 0xa466_5c60 | 0x84e6_3de0 | 0xf208_6b20 | 0x8819_49a1 | 0x5093_6643 | 0xf504_9e78)
}
fn factory(draw: u32, version: usize) -> u32 {
    let old = all().objects.iter().find(|(_, o)| matches!(o.body, Body::Factory { draw: d } if d == draw)).map(|(&id, _)| id);
    let id = old.unwrap_or_else(|| add(Body::Factory { draw }));
    // It lives as long as the DirectDraw that it is part of.
    ddraw::keep(draw);
    face(id, version, METHODS_D3D[version])
}
fn device_face(id: u32, version: u32) -> u32 {
    let i = if version == 7 { 3 } else { version.clamp(1, 3) as usize - 1 };
    face(id, i, METHODS_DEVICE[i])
}
fn devices() -> Vec<u32> {
    all().objects.iter().filter(|(_, o)| matches!(o.body, Body::Device(_))).map(|(&id, _)| id).collect()
}
fn new_device(target: u32, draw: u32, version: u32) -> u32 {
    let Some(s) = ddraw::facts(target) else { return 0 };
    nine::device_without_window(s.width, s.height);
    let mut d = Device { version, target, draw, ..Device::default() };
    nine::change(at::RENDER + 7, &[(ddraw::depth_of(target) != 0) as u32]);
    nine::change(at::RENDER + 137, &[(version == 7) as u32]);
    nine::change(at::VIEWPORT, &full_view(s.width, s.height));
    nine::change(at::SCISSOR, &[0, 0, s.width, s.height]);
    if version < 7 {
        d.texture_blend = 2;
    }
    let id = add(Body::Device(Box::new(d)));
    bind_target(id);
    id
}
/// What `QueryInterface` of a DirectDraw or of a surface of it gives for
/// Direct3D, or `None` if that is not asked for.
pub fn query(object: u32, is_surface: bool, first: u32, to: u32) -> Option<u32> {
    if !is_surface {
        let version = match first {
            0x3bba_0080 => 0,
            0x6aae_1ec1 => 1,
            0xbb22_3240 => 2,
            0xf504_9e77 => 3,
            _ => return None,
        };
        write(to, factory(object, version));
        return Some(OK);
    }
    if first == 0x2cdc_d9e0 || first == 0x9328_1502 {
        let two = (first == 0x9328_1502) as usize;
        ddraw::keep(object);
        let mut f = extra(object).faces[two];
        if f == 0 {
            f = new_face(METHODS_TEXTURE[two], object);
            extra(object).faces[two] = f;
        }
        write(to, f);
        return Some(OK);
    }
    if !is_device(first) {
        return None;
    }
    // A device of version 1 is an interface of the surface that it draws to.
    let old = devices().into_iter().find(|&id| device(id).is_some_and(|d| d.version == 1 && d.target == object));
    let id = match old {
        Some(id) => {
            hold(id);
            id
        }
        None => new_device(object, 0, 1),
    };
    if id == 0 {
        return Some(NOINTERFACE);
    }
    ddraw::keep(object);
    write(to, device_face(id, 1));
    Some(OK)
}

//= i32 IDirect3D_QueryInterface|IDirect3D2_QueryInterface|IDirect3D3_QueryInterface|IDirect3D7_QueryInterface(ptr, ptr, ptr) = x_d3dim_QueryInterface
#[no_mangle]
pub extern "C" fn x_d3dim_QueryInterface(this: u32, iid: u32, to: u32) -> u32 {
    let draw = factory_draw(behind(this));
    match query(draw, false, read(iid), to) {
        Some(r) => r,
        None => ddraw::ask(draw, iid, to),
    }
}
//= i32 IDirect3D_AddRef|IDirect3D2_AddRef|IDirect3D3_AddRef|IDirect3D7_AddRef(ptr) = x_d3dim_AddRef
#[no_mangle]
pub extern "C" fn x_d3dim_AddRef(this: u32) -> u32 {
    let id = behind(this);
    ddraw::keep(factory_draw(id));
    hold(id)
}
//= i32 IDirect3D_Release|IDirect3D2_Release|IDirect3D3_Release|IDirect3D7_Release(ptr) = x_d3dim_Release
#[no_mangle]
pub extern "C" fn x_d3dim_Release(this: u32) -> u32 {
    let id = behind(this);
    ddraw::drop_kept(factory_draw(id));
    all().objects.get_mut(&id).map_or(0, |o| {
        o.refs = o.refs.saturating_sub(1);
        o.refs
    })
}
//= i32 IDirect3D_Initialize(ptr, ptr) = x_d3dim_already
#[no_mangle]
pub extern "C" fn x_d3dim_already(_this: u32, _a: u32) -> u32 {
    0x8876_0005
}

/// Memory of the program, cleared.
fn zeroed(size: u32) -> u32 {
    let at = alloc(size);
    bytes(at, size).fill(0);
    at
}
fn string(s: &str) -> u32 {
    let at = zeroed(s.len() as u32 + 1);
    bytes(at, s.len() as u32).copy_from_slice(s.as_bytes());
    at
}
fn put_words(at: u32, words: &[u32]) {
    for (i, w) in words.iter().enumerate() {
        write(at + 4 * i as u32, *w);
    }
}
/// `D3DPRIMCAPS`.
const PRIMITIVE_CAPS: [u32; 14] =
    [56, 0x72, 0x1ff1f1, 0xff, 0x1fff, 0x1fff, 0xff, 0x0f_ffff, 0x83f, 0x3f, 0xff, 0x1f, 0, 0];
/// `D3DDEVICEDESC`, as long as the caller's says, up to that of version 6.
fn describe_device(to: u32) {
    let asked: u32 = read(to);
    let size = if (172..=252).contains(&asked) { asked } else { 252 };
    let mut c = [0u32; 63];
    c[..11].copy_from_slice(&[size, 0x7ff, 2, 0x000f_bff1, 8, 1, 1, 16, 0x1f, 1, 8]);
    c[11..25].copy_from_slice(&PRIMITIVE_CAPS);
    c[25..39].copy_from_slice(&PRIMITIVE_CAPS);
    // 16, 24 and 32 bits to draw to, and depths of 16, 24 and 32.
    c[39..54].copy_from_slice(&[0x500, 0x700, 0, 65535, 1, 1, 4096, 4096, 1, 1, 32, 32, 8192, 4096, 16]);
    for (i, v) in [-16384.0f32, -16384.0, 16384.0, 16384.0].into_iter().enumerate() {
        c[54 + i] = v.to_bits();
    }
    c[59..63].copy_from_slice(&[0xff, 8, 0x03ff_ffff, 8 | 8 << 16]);
    put_words(to, &c[..size as usize / 4]);
}
/// `D3DDEVICEDESC7`.
fn describe_device7(to: u32, guid: [u32; 4]) {
    let mut c = [0u32; 59];
    c[0] = 0x000f_bff1 | 0x0001_0000;
    c[1..15].copy_from_slice(&PRIMITIVE_CAPS);
    c[15..29].copy_from_slice(&PRIMITIVE_CAPS);
    c[29..38].copy_from_slice(&[0x500, 0x700, 1, 1, 4096, 4096, 8192, 4096, 16]);
    for (i, v) in [-16384.0f32, -16384.0, 16384.0, 16384.0].into_iter().enumerate() {
        c[38 + i] = v.to_bits();
    }
    c[43..49].copy_from_slice(&[0xff, 8, 0x03ff_ffff, 8 | 8 << 16, 16, 1e10f32.to_bits()]);
    c[49..53].copy_from_slice(&guid);
    c[53..55].copy_from_slice(&[0, 0x7b]);
    put_words(to, &c);
}
const HAL: [u32; 4] = [0x84e6_3de0, 0x11cf_46aa, 0x0000_6f81, 0x6e15_20c0];
const RGB: [u32; 4] = [0xa466_5c60, 0x11cf_2673, 0xaa00_1aa3, 0x5633_5500];
const HAL_TNL: [u32; 4] = [0xf504_9e78, 0x11d2_4861, 0xa000_07a4, 0xa829_06c9];

//= i32 IDirect3D_EnumDevices|IDirect3D2_EnumDevices|IDirect3D3_EnumDevices(ptr, i32, i32) = x_d3dim_EnumDevices
#[no_mangle]
pub extern "C" fn x_d3dim_EnumDevices(_this: u32, callback: u32, context: u32) -> u32 {
    for (hardware, guid, name) in [(false, RGB, "RGB Emulation"), (true, HAL, "Direct3D HAL")] {
        let (id, hal, hel) = (zeroed(16), zeroed(252), zeroed(252));
        let (description, name) = (string(name), string(name));
        put_words(id, &guid);
        write(hal, 252u32);
        write(hel, 252u32);
        // The one in hardware fills the first description, the other the second.
        describe_device(if hardware { hal } else { hel });
        let more = core::call(callback, &[id, description, name, hal, hel, context]);
        [id, hal, hel, description, name].into_iter().for_each(free);
        if more == 0 {
            break;
        }
    }
    OK
}
//= i32 IDirect3D7_EnumDevices(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3D7_EnumDevices(_this: u32, callback: u32, context: u32) -> u32 {
    for (guid, name) in [(HAL, "Direct3D HAL"), (HAL_TNL, "Direct3D T&L HAL")] {
        let c = zeroed(236);
        let (description, name) = (string(name), string(name));
        describe_device7(c, guid);
        let more = core::call(callback, &[description, name, c, context]);
        [c, description, name].into_iter().for_each(free);
        if more == 0 {
            break;
        }
    }
    OK
}
/// `D3DFINDDEVICERESULT`: size, GUID, and two descriptions.
//= i32 IDirect3D_FindDevice|IDirect3D2_FindDevice|IDirect3D3_FindDevice(ptr, ptr, ptr) = x_d3dim_FindDevice
#[no_mangle]
pub extern "C" fn x_d3dim_FindDevice(_this: u32, search: u32, result: u32) -> u32 {
    if search == 0 || result == 0 {
        return INVALID;
    }
    let size: u32 = read(result);
    if !(364..=524).contains(&size) {
        return INVALID;
    }
    let each = if size >= 524 { 252 } else { (size - 20) / 2 };
    bytes(result + 4, size - 4).fill(0);
    put_words(result + 4, &HAL);
    write(result + 20, each);
    describe_device(result + 20);
    OK
}

/// `DDPIXELFORMAT`: flags, FourCC, bits and masks.
fn pixel_format(to: u32, f: [u32; 7]) {
    write(to, 32u32);
    put_words(to + 4, &f);
}
//= i32 IDirect3D3_EnumZBufferFormats|IDirect3D7_EnumZBufferFormats(ptr, ptr, i32, i32) = x_d3dim_EnumZBufferFormats
#[no_mangle]
pub extern "C" fn x_d3dim_EnumZBufferFormats(_this: u32, _guid: u32, callback: u32, context: u32) -> u32 {
    let formats = [
        [0x400, 0, 16, 0, 0xffff, 0, 0],
        [0x400, 0, 32, 0, 0xff_ffff, 0, 0],
        [0x4400, 0, 32, 8, 0xff_ffff, 0xff00_0000, 0],
        [0x400, 0, 32, 0, 0xffff_ffff, 0, 0],
    ];
    let p = zeroed(32);
    for f in formats {
        pixel_format(p, f);
        if core::call(callback, &[p, context]) == 0 {
            break;
        }
    }
    free(p);
    OK
}
//= i32 IDirect3D3_EvictManagedTextures|IDirect3D7_EvictManagedTextures(ptr) = x_d3dim_nothing
//= i32 IDirect3DDevice_Initialize(ptr, ptr, ptr, ptr) = x_d3dim_nothing4
//= i32 IDirect3DVertexBuffer_Unlock|IDirect3DVertexBuffer7_Unlock(ptr) = x_d3dim_nothing
//= i32 IDirect3DVertexBuffer_Optimize|IDirect3DVertexBuffer7_Optimize(ptr, ptr, i32) = x_d3dim_nothing3
//= i32 IDirect3DDevice2_SetClipStatus|IDirect3DDevice3_SetClipStatus|IDirect3DDevice7_SetClipStatus(ptr, ptr) = x_d3dim_nothing2
//= i32 IDirect3DDevice7_PreLoad(ptr, ptr) = x_d3dim_nothing2
//= i32 IDirect3DTexture_Initialize(ptr, ptr, ptr) = x_d3dim_nothing3
//= i32 IDirect3DTexture_Unload(ptr) = x_d3dim_nothing
//= i32 IDirect3DTexture_PaletteChanged|IDirect3DTexture2_PaletteChanged(ptr, i32, i32) = x_d3dim_nothing3
//= i32 IDirect3DMaterial_Initialize(ptr, ptr) = x_d3dim_nothing2
//= i32 IDirect3DMaterial_Reserve|IDirect3DMaterial_Unreserve(ptr) = x_d3dim_nothing
//= i32 IDirect3DLight_Initialize(ptr, ptr) = x_d3dim_nothing2
//= i32 IDirect3DViewport_Initialize|IDirect3DViewport2_Initialize|IDirect3DViewport3_Initialize(ptr, ptr) = x_d3dim_nothing2
//= i32 IDirect3DViewport_SetBackgroundDepth|IDirect3DViewport2_SetBackgroundDepth|IDirect3DViewport3_SetBackgroundDepth|IDirect3DViewport3_SetBackgroundDepth2(ptr, ptr) = x_d3dim_nothing2
//= i32 IDirect3DExecuteBuffer_Initialize(ptr, ptr, ptr) = x_d3dim_nothing3
//= i32 IDirect3DExecuteBuffer_Unlock(ptr) = x_d3dim_nothing
//= i32 IDirect3DExecuteBuffer_Optimize(ptr, i32) = x_d3dim_nothing2
#[no_mangle]
pub extern "C" fn x_d3dim_nothing(_this: u32) -> u32 {
    OK
}
#[no_mangle]
pub extern "C" fn x_d3dim_nothing2(_this: u32, _a: u32) -> u32 {
    OK
}
#[no_mangle]
pub extern "C" fn x_d3dim_nothing3(_this: u32, _a: u32, _b: u32) -> u32 {
    OK
}
#[no_mangle]
pub extern "C" fn x_d3dim_nothing4(_this: u32, _a: u32, _b: u32, _c: u32) -> u32 {
    OK
}

fn give(to: u32, value: u32) -> u32 {
    write(to, value);
    OK
}
fn new_light() -> u32 {
    let id = add(Body::Light(Light::default()));
    face(id, 0, METHODS_LIGHT)
}
fn new_material(version: usize) -> u32 {
    let id = add(Body::Material(Material::default()));
    face(id, version, METHODS_MATERIAL[version])
}
fn new_viewport(version: usize) -> u32 {
    let id = add(Body::Viewport(Viewport::default()));
    face(id, version, METHODS_VIEWPORT[version])
}
//= i32 IDirect3D_CreateLight|IDirect3D2_CreateLight|IDirect3D3_CreateLight(ptr, ptr, ptr) = x_d3dim_CreateLight
#[no_mangle]
pub extern "C" fn x_d3dim_CreateLight(_this: u32, to: u32, _outer: u32) -> u32 {
    give(to, new_light())
}
//= i32 IDirect3D_CreateMaterial(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D_CreateMaterial(_this: u32, to: u32, _outer: u32) -> u32 {
    give(to, new_material(0))
}
//= i32 IDirect3D2_CreateMaterial(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D2_CreateMaterial(_this: u32, to: u32, _outer: u32) -> u32 {
    give(to, new_material(1))
}
//= i32 IDirect3D3_CreateMaterial(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D3_CreateMaterial(_this: u32, to: u32, _outer: u32) -> u32 {
    give(to, new_material(2))
}
//= i32 IDirect3D_CreateViewport(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D_CreateViewport(_this: u32, to: u32, _outer: u32) -> u32 {
    give(to, new_viewport(0))
}
//= i32 IDirect3D2_CreateViewport(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D2_CreateViewport(_this: u32, to: u32, _outer: u32) -> u32 {
    give(to, new_viewport(1))
}
//= i32 IDirect3D3_CreateViewport(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D3_CreateViewport(_this: u32, to: u32, _outer: u32) -> u32 {
    give(to, new_viewport(2))
}

fn create_device(this: u32, surface: u32, to: u32, version: u32) -> u32 {
    let draw = factory_draw(behind(this));
    let target = ddraw::surface_of(surface);
    write(to, 0u32);
    let id = if target != 0 { new_device(target, draw, version) } else { 0 };
    if id == 0 {
        return INVALID;
    }
    ddraw::keep(target);
    if let Some(d) = device(id) {
        d.holds = true;
    }
    write(to, device_face(id, version));
    OK
}
//= i32 IDirect3D2_CreateDevice(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D2_CreateDevice(this: u32, _guid: u32, surface: u32, to: u32) -> u32 {
    create_device(this, surface, to, 2)
}
//= i32 IDirect3D3_CreateDevice(ptr, ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D3_CreateDevice(this: u32, _guid: u32, surface: u32, to: u32, _outer: u32) -> u32 {
    create_device(this, surface, to, 3)
}
//= i32 IDirect3D7_CreateDevice(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D7_CreateDevice(this: u32, _guid: u32, surface: u32, to: u32) -> u32 {
    create_device(this, surface, to, 7)
}

// ---- Vertex buffers -----------------------------------------------------------

/// `D3DVERTEXBUFFERDESC`: size, capabilities, format, count.
fn new_vertices(desc: u32, version: usize) -> u32 {
    let [_, caps, fvf, count]: [u32; 4] = read(desc);
    let bytes = zeroed(count.max(1) * stride(fvf).max(4));
    let id = add(Body::Vertices(Vertices { caps, fvf, count, bytes }));
    face(id, version, METHODS_VERTICES[version])
}
//= i32 IDirect3D3_CreateVertexBuffer(ptr, ptr, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3D3_CreateVertexBuffer(_this: u32, desc: u32, to: u32, _flags: u32, _outer: u32) -> u32 {
    give(to, new_vertices(desc, 0))
}
//= i32 IDirect3D7_CreateVertexBuffer(ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3D7_CreateVertexBuffer(_this: u32, desc: u32, to: u32, _flags: u32) -> u32 {
    give(to, new_vertices(desc, 1))
}
//= i32 IDirect3DVertexBuffer_QueryInterface|IDirect3DVertexBuffer7_QueryInterface|IDirect3DLight_QueryInterface|IDirect3DExecuteBuffer_QueryInterface(ptr, ptr, ptr) = x_d3dim_self
//= i32 IDirect3DMaterial_QueryInterface|IDirect3DMaterial2_QueryInterface|IDirect3DMaterial3_QueryInterface(ptr, ptr, ptr) = x_d3dim_self
//= i32 IDirect3DViewport_QueryInterface|IDirect3DViewport2_QueryInterface|IDirect3DViewport3_QueryInterface(ptr, ptr, ptr) = x_d3dim_self
#[no_mangle]
pub extern "C" fn x_d3dim_self(this: u32, _iid: u32, to: u32) -> u32 {
    hold(behind(this));
    give(to, this)
}
//= i32 IDirect3DVertexBuffer_AddRef|IDirect3DVertexBuffer7_AddRef|IDirect3DLight_AddRef|IDirect3DExecuteBuffer_AddRef(ptr) = x_d3dim_addref
//= i32 IDirect3DMaterial_AddRef|IDirect3DMaterial2_AddRef|IDirect3DMaterial3_AddRef(ptr) = x_d3dim_addref
//= i32 IDirect3DViewport_AddRef|IDirect3DViewport2_AddRef|IDirect3DViewport3_AddRef(ptr) = x_d3dim_addref
#[no_mangle]
pub extern "C" fn x_d3dim_addref(this: u32) -> u32 {
    hold(behind(this))
}
//= i32 IDirect3DVertexBuffer_Release|IDirect3DVertexBuffer7_Release|IDirect3DLight_Release|IDirect3DExecuteBuffer_Release(ptr) = x_d3dim_release
//= i32 IDirect3DMaterial_Release|IDirect3DMaterial2_Release|IDirect3DMaterial3_Release(ptr) = x_d3dim_release
//= i32 IDirect3DViewport_Release|IDirect3DViewport2_Release|IDirect3DViewport3_Release(ptr) = x_d3dim_release
#[no_mangle]
pub extern "C" fn x_d3dim_release(this: u32) -> u32 {
    release(behind(this))
}
//= i32 IDirect3DVertexBuffer_Lock|IDirect3DVertexBuffer7_Lock(ptr, i32, ptr, ptr) = x_d3dim_VertexLock
#[no_mangle]
pub extern "C" fn x_d3dim_VertexLock(this: u32, _flags: u32, to: u32, size: u32) -> u32 {
    let Some(v) = vertices(behind(this)) else { return INVALID };
    write(to, v.bytes);
    put(size, v.count * stride(v.fvf));
    OK
}
//= i32 IDirect3DVertexBuffer_GetVertexBufferDesc|IDirect3DVertexBuffer7_GetVertexBufferDesc(ptr, ptr) = x_d3dim_VertexDesc
#[no_mangle]
pub extern "C" fn x_d3dim_VertexDesc(this: u32, to: u32) -> u32 {
    let Some(v) = vertices(behind(this)) else { return INVALID };
    put_words(to + 4, &[v.caps, v.fvf, v.count]);
    OK
}
// `D3DVOP_TRANSFORM` 1, `LIGHT` 0x400.
//= i32 IDirect3DVertexBuffer_ProcessVertices|IDirect3DVertexBuffer7_ProcessVertices(ptr, i32, i32, i32, ptr, i32, ptr, i32) = x_d3dim_ProcessVertices
#[no_mangle]
pub extern "C" fn x_d3dim_ProcessVertices(
    this: u32,
    op: u32,
    at: u32,
    count: u32,
    source: u32,
    from: u32,
    device_face: u32,
    _flags: u32,
) -> u32 {
    let (Some(to), Some(v)) = (vertices(behind(this)), vertices(behind(source))) else { return INVALID };
    if device(behind(device_face)).is_none() || at + count > to.count || from + count > v.count {
        return INVALID;
    }
    let (a, b) = (stride(v.fvf), stride(to.fvf));
    process(v.bytes + from * a, v.fvf, a, to.bytes + at * b, to.fvf, count, op & 1 != 0, op & 0x400 != 0);
    OK
}
/// `D3DDRAWPRIMITIVESTRIDEDDATA`: where each part of a vertex is, and how far
/// apart. The vertices as one run of them, in memory that the caller frees.
fn gather_strided(data: u32, fvf: u32, count: u32) -> u32 {
    let size = stride(fvf);
    let out = zeroed(count.max(1) * size.max(4));
    let mut parts = vec![(0, if fvf & 0x400e == 4 { 16 } else { 12 })];
    parts.extend([(0x10, 1, 12), (0x40, 2, 4), (0x80, 3, 4)].iter().filter(|p| fvf & p.0 != 0).map(|p| (p.1, p.2)));
    for i in 0..(fvf >> 8 & 15).min(8) {
        parts.push((4 + i, [8, 12, 16, 4][(fvf >> (16 + 2 * i) & 3) as usize]));
    }
    let mut at = 0;
    for (which, length) in parts {
        let [address, step]: [u32; 2] = read(data + 8 * which);
        for i in 0..if address != 0 { count } else { 0 } {
            let from = bytes(address + i * step, length).to_vec();
            bytes(out + i * size + at, length).copy_from_slice(&from);
        }
        at += length;
    }
    out
}
//= i32 IDirect3DVertexBuffer7_ProcessVerticesStrided(ptr, i32, i32, i32, ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DVertexBuffer7_ProcessVerticesStrided(
    this: u32,
    op: u32,
    at: u32,
    count: u32,
    data: u32,
    fvf: u32,
    device_face: u32,
    _flags: u32,
) -> u32 {
    let Some(to) = vertices(behind(this)) else { return INVALID };
    if data == 0 || device(behind(device_face)).is_none() || at + count > to.count {
        return INVALID;
    }
    let from = gather_strided(data, fvf, count);
    process(from, fvf, stride(fvf), to.bytes + at * stride(to.fvf), to.fvf, count, op & 1 != 0, op & 0x400 != 0);
    free(from);
    OK
}

// ---- Devices ------------------------------------------------------------------

//= i32 IDirect3DDevice_QueryInterface|IDirect3DDevice2_QueryInterface|IDirect3DDevice3_QueryInterface|IDirect3DDevice7_QueryInterface(ptr, ptr, ptr) = x_d3ddev_QueryInterface
#[no_mangle]
pub extern "C" fn x_d3ddev_QueryInterface(this: u32, iid: u32, to: u32) -> u32 {
    let id = behind(this);
    let first: u32 = read(iid);
    // `IDirect3DDevice`, 2 and 3.
    let version = match first {
        0x6410_8800 => 1,
        0x9328_1501 => 2,
        0xb0ab_3b60 => 3,
        _ => 0,
    };
    let Some(d) = device(id) else { return INVALID };
    if version == 0 && d.version == 1 && d.target != 0 {
        return ddraw::ask(d.target, iid, to);
    }
    write(to, 0u32);
    if version == 0 && first != 0 {
        return NOINTERFACE;
    }
    if version != 0 && d.version < 7 && d.version < version {
        d.version = version;
    }
    hold(id);
    give(to, if version != 0 { device_face(id, version) } else { this })
}
//= i32 IDirect3DDevice_AddRef|IDirect3DDevice2_AddRef|IDirect3DDevice3_AddRef|IDirect3DDevice7_AddRef(ptr) = x_d3ddev_AddRef
#[no_mangle]
pub extern "C" fn x_d3ddev_AddRef(this: u32) -> u32 {
    let id = behind(this);
    let Some(d) = device(id) else { return 0 };
    if d.version == 1 && !d.holds && d.target != 0 {
        ddraw::keep(d.target);
    }
    hold(id)
}
//= i32 IDirect3DDevice_Release|IDirect3DDevice2_Release|IDirect3DDevice3_Release|IDirect3DDevice7_Release(ptr) = x_d3ddev_Release
#[no_mangle]
pub extern "C" fn x_d3ddev_Release(this: u32) -> u32 {
    let id = behind(this);
    let Some(d) = device(id) else { return 0 };
    let (target, holds) = (d.target, d.holds);
    let shared = d.version == 1 && !holds && target != 0;
    let Some(o) = all().objects.get_mut(&id) else { return 0 };
    o.refs -= 1;
    let left = o.refs;
    if left != 0 {
        if shared {
            ddraw::drop_kept(target);
        }
        return left;
    }
    sync(target);
    if let Some(o) = all().objects.remove(&id) {
        o.faces.iter().filter(|&&f| f != 0).for_each(|&f| free(f));
    }
    if target != 0 && (shared || holds) {
        ddraw::drop_kept(target);
    }
    0
}
//= i32 IDirect3DDevice_GetCaps|IDirect3DDevice2_GetCaps|IDirect3DDevice3_GetCaps(ptr, ptr, ptr) = x_d3ddev_GetCaps
#[no_mangle]
pub extern "C" fn x_d3ddev_GetCaps(_this: u32, hardware: u32, software: u32) -> u32 {
    [hardware, software].into_iter().filter(|&p| p != 0).for_each(describe_device);
    OK
}
//= i32 IDirect3DDevice7_GetCaps(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_GetCaps(_this: u32, to: u32) -> u32 {
    describe_device7(to, HAL_TNL);
    OK
}
/// The formats a texture may have: flags, FourCC, bits and masks.
const TEXTURE_FORMATS: [[u32; 7]; 10] = [
    [0x40, 0, 16, 0xf800, 0x7e0, 0x1f, 0],
    [0x41, 0, 16, 0x7c00, 0x3e0, 0x1f, 0x8000],
    [0x41, 0, 16, 0xf00, 0xf0, 0xf, 0xf000],
    [0x40, 0, 16, 0x7c00, 0x3e0, 0x1f, 0],
    [0x40, 0, 32, 0xff_0000, 0xff00, 0xff, 0],
    [0x41, 0, 32, 0xff_0000, 0xff00, 0xff, 0xff00_0000],
    [0x60, 0, 8, 0, 0, 0, 0],
    [4, DXT[0], 0, 0, 0, 0, 0],
    [4, DXT[2], 0, 0, 0, 0, 0],
    [4, DXT[4], 0, 0, 0, 0, 0],
];
/// Call back with a `DDSURFACEDESC`, or only with the format in it, at 72.
fn enumerate_formats(callback: u32, context: u32, described: bool) -> u32 {
    let d = zeroed(108);
    for f in TEXTURE_FORMATS {
        bytes(d, 108).fill(0);
        write(d, 108u32);
        write(d + 4, 0x1001u32);
        write(d + 104, 0x1000u32);
        pixel_format(d + 72, f);
        if core::call(callback, &[if described { d } else { d + 72 }, context]) == 0 {
            break;
        }
    }
    free(d);
    OK
}
//= i32 IDirect3DDevice_EnumTextureFormats|IDirect3DDevice2_EnumTextureFormats(ptr, i32, i32) = x_d3ddev_EnumDescribed
#[no_mangle]
pub extern "C" fn x_d3ddev_EnumDescribed(_this: u32, callback: u32, context: u32) -> u32 {
    enumerate_formats(callback, context, true)
}
//= i32 IDirect3DDevice3_EnumTextureFormats|IDirect3DDevice7_EnumTextureFormats(ptr, i32, i32) = x_d3ddev_EnumFormats
#[no_mangle]
pub extern "C" fn x_d3ddev_EnumFormats(_this: u32, callback: u32, context: u32) -> u32 {
    enumerate_formats(callback, context, false)
}
//= i32 IDirect3DDevice_BeginScene|IDirect3DDevice2_BeginScene|IDirect3DDevice3_BeginScene|IDirect3DDevice7_BeginScene(ptr) = x_d3ddev_BeginScene
#[no_mangle]
pub extern "C" fn x_d3ddev_BeginScene(this: u32) -> u32 {
    if let Some(d) = device(behind(this)) {
        d.scene = true;
    }
    OK
}
//= i32 IDirect3DDevice_EndScene|IDirect3DDevice2_EndScene|IDirect3DDevice3_EndScene|IDirect3DDevice7_EndScene(ptr) = x_d3ddev_EndScene
#[no_mangle]
pub extern "C" fn x_d3ddev_EndScene(this: u32) -> u32 {
    scene_end(behind(this));
    OK
}
fn give_factory(this: u32, to: u32, version: usize) -> u32 {
    let draw = device(behind(this)).map_or(0, |d| d.draw);
    if draw == 0 {
        write(to, 0u32);
        return INVALID;
    }
    give(to, factory(draw, version))
}
//= i32 IDirect3DDevice_GetDirect3D(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice_GetDirect3D(this: u32, to: u32) -> u32 {
    give_factory(this, to, 0)
}
//= i32 IDirect3DDevice2_GetDirect3D(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice2_GetDirect3D(this: u32, to: u32) -> u32 {
    give_factory(this, to, 1)
}
//= i32 IDirect3DDevice3_GetDirect3D(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice3_GetDirect3D(this: u32, to: u32) -> u32 {
    give_factory(this, to, 2)
}
//= i32 IDirect3DDevice7_GetDirect3D(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_GetDirect3D(this: u32, to: u32) -> u32 {
    give_factory(this, to, 3)
}
//= i32 IDirect3DDevice2_SetRenderTarget|IDirect3DDevice3_SetRenderTarget|IDirect3DDevice7_SetRenderTarget(ptr, i32, i32) = x_d3ddev_SetRenderTarget
#[no_mangle]
pub extern "C" fn x_d3ddev_SetRenderTarget(this: u32, surface: u32, _flags: u32) -> u32 {
    let id = behind(this);
    let target = ddraw::surface_of(surface);
    let Some(d) = device(id).filter(|_| target != 0) else { return INVALID };
    ddraw::keep(target);
    let (old, holds) = (d.target, d.holds);
    sync(old);
    if old != 0 && holds {
        ddraw::drop_kept(old);
    }
    if let Some(d) = device(id) {
        (d.target, d.holds) = (target, true);
    }
    bind_target(id);
    if let Some(s) = ddraw::facts(target) {
        nine::change(at::VIEWPORT, &full_view(s.width, s.height));
        nine::change(at::SCISSOR, &[0, 0, s.width, s.height]);
    }
    OK
}
//= i32 IDirect3DDevice2_GetRenderTarget|IDirect3DDevice3_GetRenderTarget|IDirect3DDevice7_GetRenderTarget(ptr, ptr) = x_d3ddev_GetRenderTarget
#[no_mangle]
pub extern "C" fn x_d3ddev_GetRenderTarget(this: u32, to: u32) -> u32 {
    write(to, 0u32);
    let Some(d) = device(behind(this)).filter(|d| d.target != 0) else { return INVALID };
    // Version 7 gives the surface of its own version.
    let iid = zeroed(16);
    write(iid, match d.version {
        7 => 0x0667_5a80u32,
        3 => 0x0b2b_8630,
        _ => 0x6c14_db81,
    });
    let result = ddraw::ask(d.target, iid, to);
    free(iid);
    result
}

/// The state of the older versions, much of it now that of the stages.
fn render_state(id: u32, n: u32, v: u32) {
    let Some(d) = device(id) else { return };
    if n == 41 {
        d.color_key = v;
    }
    let version = d.version;
    if n < 256 {
        nine::change(at::RENDER + n, &[v]);
    }
    if version == 7 {
        return;
    }
    let sampler = |what: u32, v: u32| nine::change(at::SAMPLER + what, &[v]);
    match n {
        1 => set_texture(id, 0, handled_surface(v)), // texture by handle
        3 => {
            let v = if v != 0 { v } else { 1 }; // addressing
            sampler(1, v);
            sampler(2, v);
        }
        17 => sampler(5, if v == 2 || v == 6 { 2 } else { 1 }),
        18 => {
            // Smaller: how one is filtered, and between sizes.
            sampler(6, if matches!(v, 2 | 4 | 6) { 2 } else { 1 });
            sampler(7, match v {
                3 | 4 => 1,
                5.. => 2,
                _ => 0,
            });
        }
        21 => {
            if let Some(d) = device(id) {
                d.texture_blend = v;
            }
        }
        44 => sampler(1, v),
        45 => sampler(2, v),
        _ => {}
    }
}
//= i32 IDirect3DDevice2_SetRenderState|IDirect3DDevice3_SetRenderState|IDirect3DDevice7_SetRenderState(ptr, i32, i32) = x_d3ddev_SetRenderState
#[no_mangle]
pub extern "C" fn x_d3ddev_SetRenderState(this: u32, n: u32, v: u32) -> u32 {
    render_state(behind(this), n, v);
    OK
}
//= i32 IDirect3DDevice2_GetRenderState|IDirect3DDevice3_GetRenderState|IDirect3DDevice7_GetRenderState(ptr, i32, ptr) = x_d3ddev_GetRenderState
#[no_mangle]
pub extern "C" fn x_d3ddev_GetRenderState(this: u32, n: u32, to: u32) -> u32 {
    let Some(d) = device(behind(this)) else { return INVALID };
    give(to, if n == 41 { d.color_key } else if n < 256 { nine::state(at::RENDER + n) } else { 0 })
}
/// The first world matrix, and the three that vertices are blended with.
fn which_transform(which: u32) -> u32 {
    match which {
        1 => 256,
        4..=6 => 253 + which,
        _ => which,
    }
}
//= i32 IDirect3DDevice2_SetTransform|IDirect3DDevice3_SetTransform|IDirect3DDevice7_SetTransform(ptr, i32, ptr) = x_d3ddev_SetTransform
#[no_mangle]
pub extern "C" fn x_d3ddev_SetTransform(_this: u32, which: u32, m: u32) -> i32 {
    crate::d3d9::x_IDirect3DDevice9_SetTransform(0, which_transform(which), m)
}
//= i32 IDirect3DDevice2_GetTransform|IDirect3DDevice3_GetTransform|IDirect3DDevice7_GetTransform(ptr, i32, ptr) = x_d3ddev_GetTransform
#[no_mangle]
pub extern "C" fn x_d3ddev_GetTransform(_this: u32, which: u32, m: u32) -> i32 {
    crate::d3d9::x_IDirect3DDevice9_GetTransform(0, which_transform(which), m)
}
//= i32 IDirect3DDevice2_MultiplyTransform|IDirect3DDevice3_MultiplyTransform|IDirect3DDevice7_MultiplyTransform(ptr, i32, ptr) = x_d3ddev_MultiplyTransform
#[no_mangle]
pub extern "C" fn x_d3ddev_MultiplyTransform(_this: u32, which: u32, m: u32) -> i32 {
    crate::d3d9::x_IDirect3DDevice9_MultiplyTransform(0, which_transform(which), m)
}

fn apply_material(id: u32, handle: u32) {
    if let Some(d) = device(id) {
        d.material = handle;
    }
    if let Some(m) = material(handled_material(handle)) {
        nine::change(at::MATERIAL, &m.values);
    }
}
/// `D3DLIGHTSTATE`: 1 material, 2 ambient, 4 fog mode, 5 to 7 its range.
fn light_state(id: u32, n: u32, v: u32) {
    let state = |which: u32| nine::change(at::RENDER + which, &[v]);
    match n {
        1 => apply_material(id, v),
        2 => state(139),
        4 => state(140),
        5..=7 => state(36 + n - 5),
        8 => state(141),
        _ => {}
    }
}
//= i32 IDirect3DDevice2_SetLightState|IDirect3DDevice3_SetLightState(ptr, i32, i32) = x_d3ddev_SetLightState
#[no_mangle]
pub extern "C" fn x_d3ddev_SetLightState(this: u32, n: u32, v: u32) -> u32 {
    light_state(behind(this), n, v);
    OK
}
//= i32 IDirect3DDevice2_GetLightState|IDirect3DDevice3_GetLightState(ptr, i32, ptr) = x_d3ddev_GetLightState
#[no_mangle]
pub extern "C" fn x_d3ddev_GetLightState(this: u32, n: u32, to: u32) -> u32 {
    let Some(d) = device(behind(this)) else { return INVALID };
    let state = |which: u32| nine::state(at::RENDER + which);
    give(to, match n {
        1 => d.material,
        2 => state(139),
        3 => 2,
        4 => state(140),
        5..=7 => state(36 + n - 5),
        8 => state(141),
        _ => 0,
    })
}

//= i32 IDirect3DDevice2_DrawPrimitive(ptr, i32, i32, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice2_DrawPrimitive(this: u32, kind: u32, vertex: u32, data: u32, count: u32, _flags: u32) -> u32 {
    draw(behind(this), kind, format_of(vertex), data, count, None)
}
//= i32 IDirect3DDevice2_DrawIndexedPrimitive(ptr, i32, i32, ptr, i32, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice2_DrawIndexedPrimitive(
    this: u32,
    kind: u32,
    vertex: u32,
    data: u32,
    count: u32,
    indices: u32,
    n: u32,
    _flags: u32,
) -> u32 {
    draw(behind(this), kind, format_of(vertex), data, count, Some((indices, n)))
}
//= i32 IDirect3DDevice3_DrawPrimitive|IDirect3DDevice7_DrawPrimitive(ptr, i32, i32, ptr, i32, i32) = x_d3ddev_DrawPrimitive
#[no_mangle]
pub extern "C" fn x_d3ddev_DrawPrimitive(this: u32, kind: u32, fvf: u32, data: u32, count: u32, _flags: u32) -> u32 {
    draw(behind(this), kind, fvf, data, count, None)
}
//= i32 IDirect3DDevice3_DrawIndexedPrimitive|IDirect3DDevice7_DrawIndexedPrimitive(ptr, i32, i32, ptr, i32, ptr, i32, i32) = x_d3ddev_DrawIndexed
#[no_mangle]
pub extern "C" fn x_d3ddev_DrawIndexed(
    this: u32,
    kind: u32,
    fvf: u32,
    data: u32,
    count: u32,
    indices: u32,
    n: u32,
    _flags: u32,
) -> u32 {
    draw(behind(this), kind, fvf, data, count, Some((indices, n)))
}
//= i32 IDirect3DDevice3_DrawPrimitiveStrided|IDirect3DDevice7_DrawPrimitiveStrided(ptr, i32, i32, ptr, i32, i32) = x_d3ddev_Strided
#[no_mangle]
pub extern "C" fn x_d3ddev_Strided(this: u32, kind: u32, fvf: u32, data: u32, count: u32, _flags: u32) -> u32 {
    let v = gather_strided(data, fvf, count);
    let result = draw(behind(this), kind, fvf, v, count, None);
    free(v);
    result
}
//= i32 IDirect3DDevice3_DrawIndexedPrimitiveStrided|IDirect3DDevice7_DrawIndexedPrimitiveStrided(ptr, i32, i32, ptr, i32, ptr, i32, i32) = x_d3ddev_IndexedStrided
#[no_mangle]
pub extern "C" fn x_d3ddev_IndexedStrided(
    this: u32,
    kind: u32,
    fvf: u32,
    data: u32,
    count: u32,
    indices: u32,
    n: u32,
    _flags: u32,
) -> u32 {
    let v = gather_strided(data, fvf, count);
    let result = draw(behind(this), kind, fvf, v, count, Some((indices, n)));
    free(v);
    result
}
//= i32 IDirect3DDevice3_DrawPrimitiveVB(ptr, i32, ptr, i32, i32, i32)
//= i32 IDirect3DDevice7_DrawPrimitiveVB(ptr, i32, ptr, i32, i32, i32) = x_IDirect3DDevice3_DrawPrimitiveVB
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice3_DrawPrimitiveVB(this: u32, kind: u32, buffer: u32, start: u32, count: u32, _flags: u32) -> u32 {
    let Some(v) = vertices(behind(buffer)).filter(|v| start + count <= v.count) else { return INVALID };
    draw(behind(this), kind, v.fvf, v.bytes + start * stride(v.fvf), count, None)
}
//= i32 IDirect3DDevice3_DrawIndexedPrimitiveVB(ptr, i32, ptr, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice3_DrawIndexedPrimitiveVB(
    this: u32,
    kind: u32,
    buffer: u32,
    indices: u32,
    n: u32,
    _flags: u32,
) -> u32 {
    let Some(v) = vertices(behind(buffer)) else { return INVALID };
    draw(behind(this), kind, v.fvf, v.bytes, v.count, Some((indices, n)))
}
//= i32 IDirect3DDevice7_DrawIndexedPrimitiveVB(ptr, i32, ptr, i32, i32, ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_DrawIndexedPrimitiveVB(
    this: u32,
    kind: u32,
    buffer: u32,
    start: u32,
    count: u32,
    indices: u32,
    n: u32,
    _flags: u32,
) -> u32 {
    let Some(v) = vertices(behind(buffer)).filter(|v| start + count <= v.count) else { return INVALID };
    draw(behind(this), kind, v.fvf, v.bytes + start * stride(v.fvf), count, Some((indices, n)))
}

fn gather(d: &mut Device, vertex: u32) {
    d.gathered.extend_from_slice(bytes(vertex, stride(d.fvf)));
}
//= i32 IDirect3DDevice2_Begin|IDirect3DDevice3_Begin(ptr, i32, i32, i32) = x_d3ddev_Begin
#[no_mangle]
pub extern "C" fn x_d3ddev_Begin(this: u32, kind: u32, vertex: u32, _flags: u32) -> u32 {
    let Some(d) = device(behind(this)) else { return INVALID };
    (d.kind, d.fvf, d.indexed) = (kind, format_of(vertex), false);
    d.gathered.clear();
    d.indices.clear();
    OK
}
//= i32 IDirect3DDevice2_BeginIndexed|IDirect3DDevice3_BeginIndexed(ptr, i32, i32, ptr, i32, i32) = x_d3ddev_BeginIndexed
#[no_mangle]
pub extern "C" fn x_d3ddev_BeginIndexed(this: u32, kind: u32, vertex: u32, data: u32, count: u32, flags: u32) -> u32 {
    x_d3ddev_Begin(this, kind, vertex, flags);
    let Some(d) = device(behind(this)) else { return INVALID };
    for i in 0..if data != 0 { count } else { 0 } {
        gather(d, data + i * stride(d.fvf));
    }
    d.indexed = true;
    OK
}
//= i32 IDirect3DDevice2_Vertex|IDirect3DDevice3_Vertex(ptr, ptr) = x_d3ddev_Vertex
#[no_mangle]
pub extern "C" fn x_d3ddev_Vertex(this: u32, vertex: u32) -> u32 {
    let Some(d) = device(behind(this)) else { return INVALID };
    gather(d, vertex);
    OK
}
//= i32 IDirect3DDevice2_Index|IDirect3DDevice3_Index(ptr, i32) = x_d3ddev_Index
#[no_mangle]
pub extern "C" fn x_d3ddev_Index(this: u32, i: u32) -> u32 {
    let Some(d) = device(behind(this)) else { return INVALID };
    d.indices.push(i as u16);
    OK
}
/// Bytes of the runtime, in memory of the program that the caller frees.
fn lend(data: &[u8]) -> u32 {
    let at = zeroed(data.len().max(1) as u32);
    bytes(at, data.len() as u32).copy_from_slice(data);
    at
}
//= i32 IDirect3DDevice2_End|IDirect3DDevice3_End(ptr, i32) = x_d3ddev_End
#[no_mangle]
pub extern "C" fn x_d3ddev_End(this: u32, _flags: u32) -> u32 {
    let id = behind(this);
    let Some(d) = device(id) else { return INVALID };
    let (kind, fvf, indexed) = (d.kind, d.fvf, d.indexed);
    let gathered = std::mem::take(&mut d.gathered);
    let list: Vec<u8> = std::mem::take(&mut d.indices).iter().flat_map(|i| i.to_le_bytes()).collect();
    let count = gathered.len() as u32 / stride(fvf).max(1);
    let (v, i) = (lend(&gathered), lend(&list));
    draw(id, kind, fvf, v, count, indexed.then_some((i, list.len() as u32 / 2)));
    free(v);
    free(i);
    OK
}

// `D3DCLIPSTATUS`: everything is within the screen.
//= i32 IDirect3DDevice2_GetClipStatus|IDirect3DDevice3_GetClipStatus|IDirect3DDevice7_GetClipStatus(ptr, ptr) = x_d3ddev_GetClipStatus
#[no_mangle]
pub extern "C" fn x_d3ddev_GetClipStatus(_this: u32, to: u32) -> u32 {
    bytes(to, 32).fill(0);
    OK
}
//= i32 IDirect3DDevice3_ComputeSphereVisibility|IDirect3DDevice7_ComputeSphereVisibility(ptr, ptr, ptr, i32, i32, ptr) = x_d3ddev_Visibility
#[no_mangle]
pub extern "C" fn x_d3ddev_Visibility(_this: u32, _centers: u32, _radii: u32, count: u32, _flags: u32, to: u32) -> u32 {
    bytes(to, 4 * count).fill(0);
    OK
}
//= i32 IDirect3DDevice_GetStats|IDirect3DDevice2_GetStats|IDirect3DDevice3_GetStats(ptr, ptr) = x_d3ddev_GetStats
#[no_mangle]
pub extern "C" fn x_d3ddev_GetStats(_this: u32, to: u32) -> u32 {
    bytes(to + 4, 20).fill(0);
    OK
}
//= i32 IDirect3DDevice3_ValidateDevice|IDirect3DDevice7_ValidateDevice(ptr, ptr) = x_d3ddev_Validate
#[no_mangle]
pub extern "C" fn x_d3ddev_Validate(_this: u32, passes: u32) -> u32 {
    put(passes, 1u32);
    OK
}

fn stage_texture(this: u32, n: u32, given: u32, surface: u32) -> u32 {
    let id = behind(this);
    let Some(d) = device(id).filter(|_| n < 8) else { return INVALID };
    d.textures[n as usize] = given;
    set_texture(id, n, surface);
    OK
}
//= i32 IDirect3DDevice7_SetTexture(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_SetTexture(this: u32, n: u32, surface: u32) -> u32 {
    stage_texture(this, n, surface, ddraw::surface_of(surface))
}
// Version 3 names a texture by its `IDirect3DTexture2`, which is the surface too.
//= i32 IDirect3DDevice3_SetTexture(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice3_SetTexture(this: u32, n: u32, texture: u32) -> u32 {
    stage_texture(this, n, texture, behind(texture))
}
//= i32 IDirect3DDevice3_GetTexture|IDirect3DDevice7_GetTexture(ptr, i32, ptr) = x_d3ddev_GetTexture
#[no_mangle]
pub extern "C" fn x_d3ddev_GetTexture(this: u32, n: u32, to: u32) -> u32 {
    write(to, 0u32);
    let Some(d) = device(behind(this)) else { return INVALID };
    if n < 8 && d.bound[n as usize] != 0 {
        ddraw::keep(d.bound[n as usize]);
        write(to, d.textures[n as usize]);
    }
    OK
}
/// Versions 3 and 7 keep the sampler's settings with the stage. Their filters
/// are numbered otherwise than those of version 9.
fn sampler_of(what: u32) -> Option<u32> {
    match what {
        13 => Some(1),
        14 => Some(2),
        15 => Some(4),
        16..=21 => Some(what - 11),
        _ => None,
    }
}
//= i32 IDirect3DDevice3_SetTextureStageState|IDirect3DDevice7_SetTextureStageState(ptr, i32, i32, i32) = x_d3ddev_SetStage
#[no_mangle]
pub extern "C" fn x_d3ddev_SetStage(this: u32, n: u32, what: u32, mut value: u32) -> u32 {
    let Some(d) = device(behind(this)).filter(|_| n < 8 && what < 33) else { return INVALID };
    let sampler = |which: u32, v: u32| nine::change(at::SAMPLER + 14 * n + which, &[v]);
    if what == 12 {
        sampler(1, value);
        sampler(2, value);
        return OK;
    }
    // A program that sets the stages itself has no use for the older way.
    if (1..=6).contains(&what) {
        d.texture_blend = 0;
    }
    if what == 16 {
        value = match value {
            2 => 2,
            5 => 3,
            _ => 1,
        };
    }
    if what == 18 {
        value = value.saturating_sub(1);
    }
    match sampler_of(what) {
        Some(s) => sampler(s, value),
        None => nine::change(stage(n, what), &[value]),
    }
    OK
}
//= i32 IDirect3DDevice3_GetTextureStageState|IDirect3DDevice7_GetTextureStageState(ptr, i32, i32, ptr) = x_d3ddev_GetStage
#[no_mangle]
pub extern "C" fn x_d3ddev_GetStage(_this: u32, n: u32, what: u32, to: u32) -> u32 {
    if n >= 8 || what >= 33 {
        return INVALID;
    }
    let from = if what == 12 { Some(1) } else { sampler_of(what) };
    let mut value = match from {
        Some(s) => nine::state(at::SAMPLER + 14 * n + s),
        None => nine::state(stage(n, what)),
    };
    if what == 16 && value == 3 {
        value = 5;
    }
    if what == 18 {
        value += 1;
    }
    give(to, value)
}

// ---- Version 7 ----------------------------------------------------------------

//= i32 IDirect3DDevice7_Clear(ptr, i32, ptr, i32, i32, float, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_Clear(this: u32, count: u32, rects: u32, flags: u32, color: u32, z: f32, stencil: u32) -> u32 {
    let id = behind(this);
    if !ready(id) {
        return OK;
    }
    clear(count, rects, flags, color, z, stencil);
    if flags & 1 != 0 {
        drew(id);
    }
    if device(id).is_some_and(|d| !d.scene) {
        scene_end(id);
    }
    OK
}
// `D3DVIEWPORT7` is `D3DVIEWPORT9`.
//= i32 IDirect3DDevice7_SetViewport(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_SetViewport(_this: u32, from: u32) -> i32 {
    crate::d3d9::x_IDirect3DDevice9_SetViewport(0, from)
}
//= i32 IDirect3DDevice7_GetViewport(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_GetViewport(_this: u32, to: u32) -> i32 {
    crate::d3d9::x_IDirect3DDevice9_GetViewport(0, to)
}
//= i32 IDirect3DDevice7_SetMaterial(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_SetMaterial(_this: u32, from: u32) -> i32 {
    crate::d3d9::x_IDirect3DDevice9_SetMaterial(0, from)
}
//= i32 IDirect3DDevice7_GetMaterial(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_GetMaterial(_this: u32, to: u32) -> i32 {
    crate::d3d9::x_IDirect3DDevice9_GetMaterial(0, to)
}
//= i32 IDirect3DDevice7_SetLight(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_SetLight(_this: u32, n: u32, from: u32) -> i32 {
    crate::d3d9::x_IDirect3DDevice9_SetLight(0, n, from)
}
//= i32 IDirect3DDevice7_GetLight(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_GetLight(_this: u32, n: u32, to: u32) -> i32 {
    crate::d3d9::x_IDirect3DDevice9_GetLight(0, n, to)
}
//= i32 IDirect3DDevice7_LightEnable(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_LightEnable(_this: u32, n: u32, on: u32) -> i32 {
    crate::d3d9::x_IDirect3DDevice9_LightEnable(0, n, on)
}
//= i32 IDirect3DDevice7_GetLightEnable(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_GetLightEnable(_this: u32, n: u32, to: u32) -> i32 {
    crate::d3d9::x_IDirect3DDevice9_GetLightEnable(0, n, to)
}
//= i32 IDirect3DDevice7_SetClipPlane(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_SetClipPlane(_this: u32, n: u32, from: u32) -> i32 {
    crate::d3d9::x_IDirect3DDevice9_SetClipPlane(0, n, from)
}
//= i32 IDirect3DDevice7_GetClipPlane(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_GetClipPlane(_this: u32, n: u32, to: u32) -> i32 {
    crate::d3d9::x_IDirect3DDevice9_GetClipPlane(0, n, to)
}

// State blocks have numbers for the program.
fn keep_block(id: u32, make: impl FnOnce(u32) -> i32, to: u32) -> i32 {
    write(to, 0u32);
    let at = zeroed(4);
    let result = make(at);
    let block: u32 = read(at);
    free(at);
    if result == 0 {
        if let Some(d) = device(id) {
            if let Some(i) = d.blocks.iter().position(|&b| b == 0) {
                d.blocks[i] = block;
                write(to, i as u32 + 1);
            }
        }
    }
    result
}
fn kept_block(this: u32, h: u32) -> u32 {
    device(behind(this)).and_then(|d| d.blocks.get(h.wrapping_sub(1) as usize).copied()).unwrap_or(0)
}
//= i32 IDirect3DDevice7_BeginStateBlock(ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_BeginStateBlock(_this: u32) -> i32 {
    crate::d3d9::x_IDirect3DDevice9_BeginStateBlock(0)
}
//= i32 IDirect3DDevice7_EndStateBlock(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_EndStateBlock(this: u32, to: u32) -> i32 {
    keep_block(behind(this), |at| crate::d3d9::x_IDirect3DDevice9_EndStateBlock(0, at), to)
}
//= i32 IDirect3DDevice7_CreateStateBlock(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_CreateStateBlock(this: u32, kind: u32, to: u32) -> i32 {
    keep_block(behind(this), |at| crate::d3d9::x_IDirect3DDevice9_CreateStateBlock(0, kind, at), to)
}
//= i32 IDirect3DDevice7_ApplyStateBlock(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_ApplyStateBlock(this: u32, h: u32) -> i32 {
    match kept_block(this, h) {
        0 => INVALID as i32,
        b => crate::d3d9::x_IDirect3DStateBlock9_Apply(b),
    }
}
//= i32 IDirect3DDevice7_CaptureStateBlock(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_CaptureStateBlock(this: u32, h: u32) -> i32 {
    match kept_block(this, h) {
        0 => INVALID as i32,
        b => crate::d3d9::x_IDirect3DStateBlock9_Capture(b),
    }
}
//= i32 IDirect3DDevice7_DeleteStateBlock(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_DeleteStateBlock(this: u32, h: u32) -> u32 {
    let b = kept_block(this, h);
    if b == 0 {
        return INVALID;
    }
    nine::drop_object(b);
    if let Some(d) = device(behind(this)) {
        d.blocks[h as usize - 1] = 0;
    }
    OK
}
/// Copy a texture, with its smaller ones, into another.
fn copy_texture(mut to: u32, at_point: u32, mut from: u32, rect: u32) {
    let (mut x, mut y): (i32, i32) = if at_point != 0 { read(at_point) } else { (0, 0) };
    let mut part: Option<[i32; 4]> = (rect != 0).then(|| read(rect));
    for _ in 0..16 {
        if to == 0 || from == 0 {
            break;
        }
        sync(from);
        sync(to);
        let (Some(d), Some(s)) = (ddraw::facts(to), ddraw::facts(from)) else { break };
        let r = part.take().unwrap_or([0, 0, s.width as i32, s.height as i32]);
        let dxt = s.flags & 4 != 0;
        if dxt && s.fourcc == d.fourcc && (s.width, s.height) == (d.width, d.height) {
            let block = if s.fourcc == DXT[0] { 8 } else { 16 };
            let size = s.width.div_ceil(4) * s.height.div_ceil(4) * block;
            let data = bytes(s.bits, size).to_vec();
            bytes(d.bits, size).copy_from_slice(&data);
        } else if !dxt && s.depth >= 8 && s.depth == d.depth {
            let size = s.depth.div_ceil(8) as i32;
            for row in 0..r[3] - r[1] {
                let (sy, dy) = (r[1] + row, y + row);
                let width = (r[2] - r[0]).min(d.width as i32 - x).min(s.width as i32 - r[0]);
                if sy < 0 || sy >= s.height as i32 || dy < 0 || dy >= d.height as i32 || width <= 0 || x < 0 || r[0] < 0 {
                    continue;
                }
                let line = bytes(s.bits + (sy * s.pitch as i32 + r[0] * size) as u32, (width * size) as u32).to_vec();
                bytes(d.bits + (dy * d.pitch as i32 + x * size) as u32, line.len() as u32).copy_from_slice(&line);
            }
        }
        ddraw::wrote(to);
        (to, from) = (ddraw::smaller(to), ddraw::smaller(from));
        (x, y) = (x / 2, y / 2);
    }
}
//= i32 IDirect3DDevice7_Load(ptr, i32, ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_Load(_this: u32, to: u32, at_point: u32, from: u32, rect: u32, _flags: u32) -> u32 {
    copy_texture(ddraw::surface_of(to), at_point, ddraw::surface_of(from), rect);
    OK
}
//= i32 IDirect3DDevice7_GetInfo(ptr, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice7_GetInfo(_this: u32, _what: u32, _to: u32, _size: u32) -> u32 {
    1
}

// ---- Textures of versions 1 to 3 ----------------------------------------------

//= i32 IDirect3DTexture_QueryInterface|IDirect3DTexture2_QueryInterface(ptr, ptr, ptr) = x_d3dtex_QueryInterface
#[no_mangle]
pub extern "C" fn x_d3dtex_QueryInterface(this: u32, iid: u32, to: u32) -> u32 {
    let surface = behind(this);
    match query(surface, true, read(iid), to) {
        Some(r) => r,
        None => ddraw::ask(surface, iid, to),
    }
}
//= i32 IDirect3DTexture_AddRef|IDirect3DTexture2_AddRef(ptr) = x_d3dtex_AddRef
#[no_mangle]
pub extern "C" fn x_d3dtex_AddRef(this: u32) -> u32 {
    ddraw::keep(behind(this));
    2
}
//= i32 IDirect3DTexture_Release|IDirect3DTexture2_Release(ptr) = x_d3dtex_Release
#[no_mangle]
pub extern "C" fn x_d3dtex_Release(this: u32) -> u32 {
    ddraw::drop_kept(behind(this));
    0
}
//= i32 IDirect3DTexture_GetHandle|IDirect3DTexture2_GetHandle(ptr, ptr, ptr) = x_d3dtex_GetHandle
#[no_mangle]
pub extern "C" fn x_d3dtex_GetHandle(this: u32, _device: u32, to: u32) -> u32 {
    let surface = behind(this);
    if extra(surface).handle == 0 {
        let h = new_handle(Handled::Surface(surface));
        extra(surface).handle = h;
    }
    give(to, extra(surface).handle)
}
//= i32 IDirect3DTexture_Load|IDirect3DTexture2_Load(ptr, ptr) = x_d3dtex_Load
#[no_mangle]
pub extern "C" fn x_d3dtex_Load(this: u32, from: u32) -> u32 {
    copy_texture(behind(this), 0, behind(from), 0);
    OK
}

// ---- Materials and lights -----------------------------------------------------

// `D3DMATERIAL`: size, four colors, power, a texture and a ramp.
//= i32 IDirect3DMaterial_SetMaterial|IDirect3DMaterial2_SetMaterial|IDirect3DMaterial3_SetMaterial(ptr, ptr) = x_d3dmat_Set
#[no_mangle]
pub extern "C" fn x_d3dmat_Set(this: u32, from: u32) -> u32 {
    let Some(m) = material(behind(this)) else { return INVALID };
    m.values = read(from + 4);
    m.texture = if read::<u32>(from) >= 76 { read(from + 72) } else { 0 };
    let handle = m.handle;
    for id in devices() {
        if handle != 0 && device(id).is_some_and(|d| d.material == handle) {
            apply_material(id, handle);
        }
    }
    OK
}
//= i32 IDirect3DMaterial_GetMaterial|IDirect3DMaterial2_GetMaterial|IDirect3DMaterial3_GetMaterial(ptr, ptr) = x_d3dmat_Get
#[no_mangle]
pub extern "C" fn x_d3dmat_Get(this: u32, to: u32) -> u32 {
    let Some(m) = material(behind(this)) else { return INVALID };
    write(to + 4, m.values);
    if read::<u32>(to) >= 76 {
        write(to + 72, m.texture);
    }
    OK
}
//= i32 IDirect3DMaterial_GetHandle|IDirect3DMaterial2_GetHandle|IDirect3DMaterial3_GetHandle(ptr, ptr, ptr) = x_d3dmat_Handle
#[no_mangle]
pub extern "C" fn x_d3dmat_Handle(this: u32, _device: u32, to: u32) -> u32 {
    let id = behind(this);
    let Some(m) = material(id) else { return INVALID };
    if m.handle == 0 {
        m.handle = new_handle(Handled::Material(id));
    }
    give(to, m.handle)
}
// `D3DLIGHT`: size, type, color, position, direction, range, falloff, three of
// attenuation, theta, phi; `D3DLIGHT2` adds flags.
//= i32 IDirect3DLight_SetLight(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DLight_SetLight(this: u32, from: u32) -> u32 {
    let Some(l) = light(behind(this)) else { return INVALID };
    let v = |n: u32| read::<u32>(from + 4 * n);
    let mut out = [0u32; 26];
    out[0] = if v(1) == 4 { 3 } else { v(1) }; // parallel points are directional
    for i in 0..4 {
        out[1 + i] = v(2 + i as u32);
        out[5 + i] = v(2 + i as u32);
    }
    for i in 0..3 {
        out[13 + i] = v(6 + i as u32);
        out[16 + i] = v(9 + i as u32);
        out[21 + i] = v(14 + i as u32);
    }
    (out[19], out[20], out[24], out[25]) = (v(12), v(13), v(17), v(18));
    l.values = out;
    l.flags = if v(0) >= 80 { v(19) } else { 1 };
    l.set = true;
    OK
}
//= i32 IDirect3DLight_GetLight(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DLight_GetLight(this: u32, to: u32) -> u32 {
    let Some(l) = light(behind(this)) else { return INVALID };
    let put_at = |n: u32, v: u32| write(to + 4 * n, v);
    let from = &l.values;
    put_at(1, from[0]);
    for i in 0..4 {
        put_at(2 + i as u32, from[1 + i]);
    }
    for i in 0..3 {
        put_at(6 + i as u32, from[13 + i]);
        put_at(9 + i as u32, from[16 + i]);
        put_at(14 + i as u32, from[21 + i]);
    }
    for (n, i) in [(12, 19), (13, 20), (17, 24), (18, 25)] {
        put_at(n, from[i]);
    }
    if read::<u32>(to) >= 80 {
        put_at(19, l.flags);
    }
    OK
}

// ---- Viewports ----------------------------------------------------------------

/// Put a viewport and its lights into force.
fn apply_viewport(id: u32) {
    let Some(v) = viewport(id) else { return };
    let (mut near, mut far) = (f32::from_bits(v.data[9]), f32::from_bits(v.data[10]));
    if !(far > near) {
        (near, far) = (0.0, 1.0);
    }
    let [_, x, y, w, h, ..] = v.data;
    if w != 0 && h != 0 {
        nine::change(at::VIEWPORT, &[x, y, w, h, near.to_bits(), far.to_bits()]);
    }
    for i in 0..8 {
        let found = light(behind(v.lights[i])).filter(|l| l.set);
        let on = found.as_ref().is_some_and(|l| l.flags & 1 != 0);
        if let Some(l) = found {
            nine::change(at::LIGHT + 26 * i as u32, &l.values);
        }
        nine::change(at::LIT + i as u32, &[on as u32]);
    }
}
fn refresh(id: u32) {
    let current = viewport(id).and_then(|v| device(v.device)).map_or(0, |d| behind(d.viewport));
    if current == id {
        apply_viewport(id);
    }
}
//= i32 IDirect3DDevice_AddViewport|IDirect3DDevice2_AddViewport|IDirect3DDevice3_AddViewport(ptr, i32) = x_d3ddev_AddViewport
#[no_mangle]
pub extern "C" fn x_d3ddev_AddViewport(this: u32, face: u32) -> u32 {
    let (id, view) = (behind(this), behind(face));
    let (Some(d), Some(v)) = (device(id), viewport(view)) else { return INVALID };
    let Some(free_at) = d.viewports.iter().position(|&x| x == 0) else { return FAILED };
    d.viewports[free_at] = face;
    v.device = id;
    if d.viewport == 0 {
        d.viewport = face;
    }
    hold(view);
    OK
}
//= i32 IDirect3DDevice_DeleteViewport|IDirect3DDevice2_DeleteViewport|IDirect3DDevice3_DeleteViewport(ptr, i32) = x_d3ddev_DeleteViewport
#[no_mangle]
pub extern "C" fn x_d3ddev_DeleteViewport(this: u32, face: u32) -> u32 {
    let Some(d) = device(behind(this)) else { return INVALID };
    let Some(i) = d.viewports.iter().position(|&x| x == face && x != 0) else { return INVALID };
    d.viewports[i] = 0;
    if d.viewport == face {
        d.viewport = 0;
    }
    let view = behind(face);
    if let Some(v) = viewport(view) {
        v.device = 0;
    }
    release(view);
    OK
}
//= i32 IDirect3DDevice_NextViewport|IDirect3DDevice2_NextViewport|IDirect3DDevice3_NextViewport(ptr, i32, ptr, i32) = x_d3ddev_NextViewport
#[no_mangle]
pub extern "C" fn x_d3ddev_NextViewport(this: u32, after: u32, to: u32, flags: u32) -> u32 {
    write(to, 0u32);
    let Some(d) = device(behind(this)) else { return INVALID };
    let held: Vec<u32> = d.viewports.into_iter().filter(|&v| v != 0).collect();
    let next = match flags {
        2 => held.first(),
        4 => held.last(),
        _ => held.iter().skip_while(|&&v| v != after).nth(1),
    };
    let Some(&next) = next else { return INVALID };
    hold(behind(next));
    give(to, next)
}
//= i32 IDirect3DDevice2_SetCurrentViewport|IDirect3DDevice3_SetCurrentViewport(ptr, i32) = x_d3ddev_SetViewport
#[no_mangle]
pub extern "C" fn x_d3ddev_SetViewport(this: u32, face: u32) -> u32 {
    let (id, view) = (behind(this), behind(face));
    let (Some(d), Some(v)) = (device(id), viewport(view)) else { return INVALID };
    d.viewport = face;
    v.device = id;
    apply_viewport(view);
    OK
}
//= i32 IDirect3DDevice2_GetCurrentViewport|IDirect3DDevice3_GetCurrentViewport(ptr, ptr) = x_d3ddev_GetViewport
#[no_mangle]
pub extern "C" fn x_d3ddev_GetViewport(this: u32, to: u32) -> u32 {
    let Some(d) = device(behind(this)) else { return INVALID };
    write(to, d.viewport);
    if d.viewport == 0 {
        return INVALID;
    }
    hold(behind(d.viewport));
    OK
}
// `D3DVIEWPORT`: size, x, y, width, height, two scales, two maxima, two depths.
//= i32 IDirect3DViewport_SetViewport|IDirect3DViewport2_SetViewport|IDirect3DViewport3_SetViewport(ptr, ptr) = x_d3dview_Set
#[no_mangle]
pub extern "C" fn x_d3dview_Set(this: u32, from: u32) -> u32 {
    let id = behind(this);
    let Some(v) = viewport(id) else { return INVALID };
    let d: [u32; 11] = read(from);
    v.data[..5].copy_from_slice(&d[..5]);
    (v.data[9], v.data[10]) = (d[9], d[10]);
    refresh(id);
    OK
}
//= i32 IDirect3DViewport_GetViewport|IDirect3DViewport2_GetViewport|IDirect3DViewport3_GetViewport(ptr, ptr) = x_d3dview_Get
#[no_mangle]
pub extern "C" fn x_d3dview_Get(this: u32, to: u32) -> u32 {
    let Some(v) = viewport(behind(this)) else { return INVALID };
    let scale = [v.data[3] as f32 / 2.0, v.data[4] as f32 / 2.0, 1.0, 1.0];
    put_words(to + 4, &v.data[1..5]);
    write(to + 20, scale);
    put_words(to + 36, &v.data[9..11]);
    OK
}
//= i32 IDirect3DViewport2_SetViewport2|IDirect3DViewport3_SetViewport2(ptr, ptr) = x_d3dview_Set2
#[no_mangle]
pub extern "C" fn x_d3dview_Set2(this: u32, from: u32) -> u32 {
    let id = behind(this);
    let Some(v) = viewport(id) else { return INVALID };
    v.data = read(from);
    refresh(id);
    OK
}
//= i32 IDirect3DViewport2_GetViewport2|IDirect3DViewport3_GetViewport2(ptr, ptr) = x_d3dview_Get2
#[no_mangle]
pub extern "C" fn x_d3dview_Get2(this: u32, to: u32) -> u32 {
    let Some(v) = viewport(behind(this)) else { return INVALID };
    put_words(to + 4, &v.data[1..]);
    OK
}
// `D3DTRANSFORMDATA`: size, input and its stride, output and its stride.
//= i32 IDirect3DViewport_TransformVertices|IDirect3DViewport2_TransformVertices|IDirect3DViewport3_TransformVertices(ptr, i32, ptr, i32, ptr) = x_d3dview_Transform
#[no_mangle]
pub extern "C" fn x_d3dview_Transform(this: u32, count: u32, data: u32, _flags: u32, offscreen: u32) -> u32 {
    let id = behind(this);
    if viewport(id).is_none_or(|v| v.device == 0) || data == 0 {
        return INVALID;
    }
    apply_viewport(id);
    let [_, input, in_stride, out, out_stride]: [u32; 5] = read(data);
    for i in 0..count {
        process(input + i * in_stride, 2, 12, out + i * out_stride, 4, 1, true, false);
    }
    put(offscreen, 0u32);
    OK
}
// `D3DLIGHTDATA`: size, elements and their stride, vertices with transformed
// positions and their stride. An element is a position and a normal of the
// model, and the vertex's two colors are written.
//= i32 IDirect3DViewport_LightElements|IDirect3DViewport2_LightElements|IDirect3DViewport3_LightElements(ptr, i32, ptr) = x_d3dview_LightElements
#[no_mangle]
pub extern "C" fn x_d3dview_LightElements(this: u32, count: u32, data: u32) -> u32 {
    let id = behind(this);
    if viewport(id).is_none_or(|v| v.device == 0) || data == 0 {
        return INVALID;
    }
    let [_, input, in_stride, out, out_stride]: [u32; 5] = read(data);
    if input == 0 || out == 0 {
        return INVALID;
    }
    apply_viewport(id);
    let world = transform(256);
    for n in 0..count {
        let p: [f32; 6] = read(input + n * in_stride);
        let there = through([p[0], p[1], p[2]], 1.0, &world);
        let turned = through([p[3], p[4], p[5]], 0.0, &world);
        let mut facing = [turned[0], turned[1], turned[2]];
        normalize(&mut facing);
        let (color, shine) = lit([there[0], there[1], there[2]], facing);
        write(out + n * out_stride + 16, [color, shine]);
    }
    OK
}
//= i32 IDirect3DViewport_SetBackground|IDirect3DViewport2_SetBackground|IDirect3DViewport3_SetBackground(ptr, i32) = x_d3dview_SetBackground
#[no_mangle]
pub extern "C" fn x_d3dview_SetBackground(this: u32, material: u32) -> u32 {
    let Some(v) = viewport(behind(this)) else { return INVALID };
    v.background = material;
    OK
}
//= i32 IDirect3DViewport_GetBackground|IDirect3DViewport2_GetBackground|IDirect3DViewport3_GetBackground(ptr, ptr, ptr) = x_d3dview_GetBackground
#[no_mangle]
pub extern "C" fn x_d3dview_GetBackground(this: u32, to: u32, valid: u32) -> u32 {
    let Some(v) = viewport(behind(this)) else { return INVALID };
    write(to, v.background);
    put(valid, (v.background != 0) as u32);
    OK
}
//= i32 IDirect3DViewport_GetBackgroundDepth|IDirect3DViewport2_GetBackgroundDepth|IDirect3DViewport3_GetBackgroundDepth|IDirect3DViewport3_GetBackgroundDepth2(ptr, ptr, ptr) = x_d3dview_GetDepth
#[no_mangle]
pub extern "C" fn x_d3dview_GetDepth(_this: u32, surface: u32, valid: u32) -> u32 {
    write(surface, 0u32);
    put(valid, 0u32);
    OK
}
fn clear_view(view: u32, count: u32, rects: u32, flags: u32, color: u32, z: f32, stencil: u32) -> u32 {
    let Some(v) = viewport(view) else { return INVALID };
    let (id, [_, x, y, w, h, ..]) = (v.device, v.data);
    if id == 0 {
        return INVALID;
    }
    if !ready(id) {
        return OK;
    }
    if w != 0 && h != 0 {
        viewed([x, y, w, h, 0, 1f32.to_bits()], || clear(count, rects, flags, color, z, stencil));
    } else {
        clear(count, rects, flags, color, z, stencil);
    }
    if flags & 1 != 0 {
        drew(id);
    }
    if device(id).is_some_and(|d| !d.scene) {
        scene_end(id);
    }
    OK
}
// The color of the background is that of its material.
//= i32 IDirect3DViewport_Clear|IDirect3DViewport2_Clear|IDirect3DViewport3_Clear(ptr, i32, ptr, i32) = x_d3dview_Clear
#[no_mangle]
pub extern "C" fn x_d3dview_Clear(this: u32, count: u32, rects: u32, flags: u32) -> u32 {
    let view = behind(this);
    let Some(background) = viewport(view).map(|v| v.background) else { return INVALID };
    let color = material(handled_material(background))
        .map_or(0xff00_0000, |m| argb(&std::array::from_fn(|i| f32::from_bits(m.values[i]))));
    clear_view(view, count, rects, flags, color, 1.0, 0)
}
//= i32 IDirect3DViewport3_Clear2(ptr, i32, ptr, i32, i32, float, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DViewport3_Clear2(
    this: u32,
    count: u32,
    rects: u32,
    flags: u32,
    color: u32,
    z: f32,
    stencil: u32,
) -> u32 {
    clear_view(behind(this), count, rects, flags, color, z, stencil)
}
//= i32 IDirect3DViewport_AddLight|IDirect3DViewport2_AddLight|IDirect3DViewport3_AddLight(ptr, i32) = x_d3dview_AddLight
#[no_mangle]
pub extern "C" fn x_d3dview_AddLight(this: u32, face: u32) -> u32 {
    let (view, lamp) = (behind(this), behind(face));
    let Some(v) = viewport(view).filter(|_| light(lamp).is_some()) else { return INVALID };
    let Some(i) = v.lights.iter().position(|&l| l == 0) else { return INVALID };
    v.lights[i] = face;
    hold(lamp);
    refresh(view);
    OK
}
//= i32 IDirect3DViewport_DeleteLight|IDirect3DViewport2_DeleteLight|IDirect3DViewport3_DeleteLight(ptr, i32) = x_d3dview_DeleteLight
#[no_mangle]
pub extern "C" fn x_d3dview_DeleteLight(this: u32, face: u32) -> u32 {
    let view = behind(this);
    let Some(v) = viewport(view) else { return INVALID };
    let Some(i) = v.lights.iter().position(|&l| l == face && l != 0) else { return INVALID };
    v.lights[i] = 0;
    release(behind(face));
    refresh(view);
    OK
}
//= i32 IDirect3DViewport_NextLight|IDirect3DViewport2_NextLight|IDirect3DViewport3_NextLight(ptr, i32, ptr, i32) = x_d3dview_NextLight
#[no_mangle]
pub extern "C" fn x_d3dview_NextLight(this: u32, after: u32, to: u32, flags: u32) -> u32 {
    write(to, 0u32);
    let Some(v) = viewport(behind(this)) else { return INVALID };
    let held: Vec<u32> = v.lights.into_iter().filter(|&l| l != 0).collect();
    let next = match flags {
        2 => held.first(),
        4 => held.last(),
        _ => held.iter().skip_while(|&&l| l != after).nth(1),
    };
    let Some(&next) = next else { return INVALID };
    hold(behind(next));
    give(to, next)
}

// ---- Execute buffers and matrices (version 1) ---------------------------------

// `D3DEXECUTEBUFFERDESC`: size, flags, capabilities, length, address.
//= i32 IDirect3DDevice_CreateExecuteBuffer(ptr, ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice_CreateExecuteBuffer(_this: u32, desc: u32, to: u32, _outer: u32) -> u32 {
    let size: u32 = read(desc + 12);
    if size > 64 << 20 {
        return NOMEMORY;
    }
    let id = add(Body::Execute(Execute { bytes: zeroed(size.max(1)), size, ..Execute::default() }));
    give(to, face(id, 0, METHODS_EXECUTE))
}
//= i32 IDirect3DExecuteBuffer_Lock(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DExecuteBuffer_Lock(this: u32, desc: u32) -> u32 {
    let Some(e) = execute(behind(this)) else { return INVALID };
    put_words(desc + 4, &[1 | 2 | 4, 0, e.size, e.bytes]);
    OK
}
// `D3DEXECUTEDATA`: size, vertex offset and count, instruction offset and
// length, offset of what is transformed, and a status.
//= i32 IDirect3DExecuteBuffer_SetExecuteData(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DExecuteBuffer_SetExecuteData(this: u32, data: u32) -> u32 {
    let Some(e) = execute(behind(this)) else { return INVALID };
    e.data = read(data);
    OK
}
//= i32 IDirect3DExecuteBuffer_GetExecuteData(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DExecuteBuffer_GetExecuteData(this: u32, to: u32) -> u32 {
    let Some(e) = execute(behind(this)) else { return INVALID };
    write(to, e.data);
    OK
}
// Goes through the instructions, and tells of the first that is none or that
// reaches past the end.
//= i32 IDirect3DExecuteBuffer_Validate(ptr, ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DExecuteBuffer_Validate(this: u32, offset: u32, callback: u32, context: u32, _flags: u32) -> u32 {
    let Some(e) = execute(behind(this)) else { return INVALID };
    const SIZES: [u8; 15] = [0, 4, 4, 8, 8, 12, 8, 8, 8, 16, 8, 0, 16, 4, 24];
    let (mut at, length, base) = (e.data[3], e.data[4], e.bytes);
    let end = at.checked_add(length).filter(|&end| end <= e.size);
    let mut bad = end.is_none().then_some(at);
    while let (None, Some(end)) = (bad, end) {
        if at + 4 > end {
            break;
        }
        let [op, size, low, high]: [u8; 4] = read(base + at);
        if op == 11 {
            break; // the end
        }
        let total = size as u32 * u16::from_le_bytes([low, high]) as u32;
        if op == 0 || op > 14 || size != SIZES[op as usize] || at + 4 + total > end {
            bad = Some(at);
        } else {
            at += 4 + total;
        }
    }
    let Some(bad) = bad else { return OK };
    put(offset, bad);
    if callback != 0 {
        core::call(callback, &[context, bad]);
    }
    FAILED
}

//= i32 IDirect3DDevice_CreateMatrix(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice_CreateMatrix(_this: u32, to: u32) -> u32 {
    let Some(h) = (1..256).find(|h| !all().matrices.contains_key(h)) else {
        write(to, 0u32);
        return NOMEMORY;
    };
    all().matrices.insert(h, IDENTITY);
    give(to, h)
}
//= i32 IDirect3DDevice_SetMatrix(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice_SetMatrix(_this: u32, h: u32, from: u32) -> u32 {
    let Some(m) = all().matrices.get_mut(&h) else { return INVALID };
    *m = read(from);
    OK
}
//= i32 IDirect3DDevice_GetMatrix(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice_GetMatrix(_this: u32, h: u32, to: u32) -> u32 {
    let Some(m) = all().matrices.get(&h) else { return INVALID };
    write(to, *m);
    OK
}
//= i32 IDirect3DDevice_DeleteMatrix(ptr, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice_DeleteMatrix(_this: u32, h: u32) -> u32 {
    if all().matrices.remove(&h).is_some() {
        OK
    } else {
        INVALID
    }
}
//= i32 IDirect3DDevice_SwapTextureHandles|IDirect3DDevice2_SwapTextureHandles(ptr, ptr, ptr) = x_d3ddev_Swap
#[no_mangle]
pub extern "C" fn x_d3ddev_Swap(_this: u32, a: u32, b: u32) -> u32 {
    let (a, b) = (behind(a), behind(b));
    let (one, two) = (extra(a).handle, extra(b).handle);
    extra(a).handle = two;
    extra(b).handle = one;
    if two != 0 {
        all().handles.insert(two, Handled::Surface(a));
    }
    if one != 0 {
        all().handles.insert(one, Handled::Surface(b));
    }
    OK
}

// Picking runs an execute buffer, and instead of drawing notes the triangles
// that cover a point: `D3DPICKRECORD`, with where in the instructions it is and
// how deep.
fn pick_triangle(vertices: u32, corners: [u16; 3], offset: u32) {
    let Some((px, py)) = all().picking else { return };
    let p: [[f32; 3]; 3] = corners.map(|c| read(vertices + c as u32 * 32));
    let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
    let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
    if area == 0.0 {
        return;
    }
    let mut z = 0.0;
    for i in 0..3 {
        let (a, b) = (p[(i + 1) % 3], p[(i + 2) % 3]);
        let weight = ((a[0] - x) * (b[1] - y) - (b[0] - x) * (a[1] - y)) / area;
        if weight < 0.0 {
            return;
        }
        z += weight * p[i][2];
    }
    if all().picks.len() < 256 {
        all().picks.push((offset, z));
    }
}
//= i32 IDirect3DDevice_Pick(ptr, i32, i32, i32, ptr) = x_d3ddev_Pick
#[no_mangle]
pub extern "C" fn x_d3ddev_Pick(this: u32, buffer: u32, viewport_face: u32, flags: u32, area: u32) -> u32 {
    if area == 0 {
        return INVALID;
    }
    all().picks.clear();
    all().picking = Some(read(area));
    let result = x_IDirect3DDevice_Execute(this, buffer, viewport_face, flags);
    all().picking = None;
    result
}
//= i32 IDirect3DDevice_GetPickRecords(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice_GetPickRecords(_this: u32, count: u32, to: u32) -> u32 {
    let picks = &all().picks;
    for (i, &(offset, z)) in picks.iter().enumerate().filter(|_| to != 0) {
        let at = to + 12 * i as u32;
        put_words(at, &[3, offset, z.to_bits()]);
    }
    write(count, picks.len() as u32);
    OK
}

// The instructions of an execute buffer. Each begins with an operation, the
// size of one of its items, and their number.
//= i32 IDirect3DDevice_Execute(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IDirect3DDevice_Execute(this: u32, buffer: u32, viewport_face: u32, _flags: u32) -> u32 {
    let id = behind(this);
    let view = behind(viewport_face);
    let (Some(d), Some(e)) = (device(id), execute(behind(buffer))) else { return INVALID };
    d.version = 1;
    if let Some(v) = viewport(view) {
        d.viewport = viewport_face;
        v.device = id;
        apply_viewport(view);
    }
    let (base, data, size) = (e.bytes, e.data, e.size);
    let [_, vertex_at, count, at, length, _, ..] = data;
    let fits = |from: u32, n: u64| from as u64 + n <= size as u64;
    if !fits(at, length as u64) || !fits(vertex_at, count as u64 * 32) {
        return INVALID;
    }
    // The vertices as they are drawn: transformed, 32 bytes each.
    let room = count.max(1);
    if e.made != 0 {
        free(e.made);
    }
    e.made = zeroed(room * 32);
    let made = e.made;
    let copied = bytes(base + vertex_at, count * 32).to_vec();
    bytes(made, count * 32).copy_from_slice(&copied);
    let (start, end) = (base + at, base + at + length);
    let mut p = start;
    let mut steps = 0;
    while p + 4 <= end && steps < 100_000 {
        steps += 1;
        let [op, each, low, high]: [u8; 4] = read(p);
        let (op, each, n) = (op as u32, each as u32, u16::from_le_bytes([low, high]) as u32);
        let mut item = p + 4;
        if op == 11 {
            break; // exit
        }
        p = item + each * n;
        if p > end {
            break;
        }
        if (1..=3).contains(&op) {
            let mut list: Vec<u16> = Vec::new();
            for _ in 0..n {
                let [a, b]: [u16; 2] = read(item);
                match op {
                    3 => list.extend([a, b, read::<u16>(item + 4)]),
                    2 => list.extend([a, b]),
                    // A run of points: how many and from which.
                    _ => list.extend((0..a as u32).map(|k| (b as u32 + k) as u16)),
                }
                item += each;
            }
            let in_range = list.iter().all(|&i| (i as u32) < room);
            if all().picking.is_some() {
                // The offset is that of the triangle from the first instruction.
                if op == 3 && in_range {
                    for (i, t) in list.chunks_exact(3).enumerate() {
                        pick_triangle(made, [t[0], t[1], t[2]], p - each * n - start + i as u32 * each);
                    }
                }
                continue;
            }
            if !list.is_empty() && in_range {
                let data: Vec<u8> = list.iter().flat_map(|i| i.to_le_bytes()).collect();
                let indices = lend(&data);
                let kind = match op {
                    3 => 4,
                    2 => 2,
                    _ => 1,
                };
                draw(id, kind, X8R8G8B8_SHAPE, made, room, Some((indices, list.len() as u32)));
                free(indices);
            }
            continue;
        }
        for _ in 0..n {
            let mut a = [0u32; 4];
            for (i, word) in a.iter_mut().enumerate().take(each as usize / 4) {
                *word = read(item + 4 * i as u32);
            }
            let matrix = |h: u32| all().matrices.get(&h).copied();
            match op {
                // Load a matrix into another.
                4 => {
                    if let Some(m) = matrix(a[1]).filter(|_| a[0] < 256) {
                        all().matrices.insert(a[0], m);
                    }
                }
                // Multiply two into a third.
                5 => {
                    if let (Some(x), Some(y), true) = (matrix(a[1]), matrix(a[2]), a[0] < 256) {
                        all().matrices.insert(a[0], times(&x, &y));
                    }
                }
                // Which matrix a transform is.
                6 => {
                    if let Some(m) = matrix(a[1]) {
                        set_matrix(which_transform(a[0]), &m);
                    }
                }
                7 => light_state(id, a[0], a[1]),
                8 => render_state(id, a[0], a[1]),
                // Process vertices: how, from, to, how many.
                9 => {
                    let [from, to]: [u16; 2] = read(item + 4);
                    let (from, to, many) = (from as u32, to as u32, a[2]);
                    if from as u64 + many as u64 <= count as u64 && to as u64 + many as u64 <= room as u64 {
                        let how = a[0] & 7; // 0 light and transform, 1 transform, 2 copy
                        let (source, out) = (base + vertex_at + from * 32, made + to * 32);
                        if how == 2 {
                            let copied = bytes(source, many * 32).to_vec();
                            bytes(out, many * 32).copy_from_slice(&copied);
                        } else {
                            let from_fvf = if how == 0 { 0x112 } else { 0x1e2 };
                            process(source, from_fvf, 32, out, X8R8G8B8_SHAPE, many, true, how == 0);
                        }
                    }
                }
                // Load a texture by handle.
                10 => copy_texture(handled_surface(a[0]), 0, handled_surface(a[1]), 0),
                // Branch: mask, value, negate, offset.
                12 => {
                    let take = (data[11] & a[0] == a[1]) != (a[2] != 0);
                    if take {
                        p = if a[3] == 0 { end } else { item - 4 + a[3] };
                        break;
                    }
                }
                _ => {}
            }
            item += each;
        }
    }
    OK
}
