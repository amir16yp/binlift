//! Framebuffer objects, by the names of OpenGL 3.0 and of EXT. What is drawn to
//! one has its lowest row first, as textures do, so that it is read as it is.

use super::*;

pub const INVALID: u32 = 0x506;
const COMPLETE: u32 = 0x8cd5;
/// Of a texture of the page: it is drawn to with four samples.
pub const MANY: u32 = 4;
const COLORS: usize = 8;
const DEPTH_AT: usize = 8;
const STENCIL_AT: usize = 9;

#[derive(Clone, Copy, Default, PartialEq)]
enum Attached {
    #[default]
    Nothing,
    /// A texture by name, with the level and the face of a cube or the layer.
    Texture(u32, u32, u32),
    Renderbuffer(u32),
}

#[derive(Clone, Copy)]
struct Framebuffer {
    /// The colors, the depth and the stencil.
    attached: [Attached; COLORS + 2],
    draw: [u32; COLORS],
    read: u32,
}
impl Default for Framebuffer {
    fn default() -> Self {
        Self { attached: Default::default(), draw: std::array::from_fn(|n| if n == 0 { 0x8ce0 } else { 0 }), read: 0x8ce0 }
    }
}

#[derive(Clone, Copy, Default)]
struct Renderbuffer {
    /// The page's number for it.
    id: u32,
    size: (u32, u32),
    format: u32,
    samples: u32,
}

/// An attachment as the page has it.
#[derive(Clone, Copy)]
struct Surface {
    id: u32,
    part: u32,
    size: (u32, u32),
    /// A texture of depths, which is drawn to by way of a depth buffer.
    depths: bool,
    color: bool,
}

#[derive(Default)]
struct Objects {
    all: BTreeMap<u32, Framebuffer>,
    renderbuffers: BTreeMap<u32, Renderbuffer>,
    /// Bound to draw to, to read from, and the renderbuffer.
    draw: u32,
    read: u32,
    renderbuffer: u32,
    /// The colors that `glColorMaski` set for the pictures after the first.
    masks: [Option<u32>; COLORS],
    /// Whether each blends, where `glEnablei` said so.
    blends: [Option<bool>; COLORS],
    /// The size of the window's picture.
    screen: (u32, u32),
    /// The targets that the page was told, if not the window's.
    told: Option<[u32; 2 * COLORS + 2]>,
    /// Colors that nothing looks at, by size, and depth buffers that stand for
    /// textures of depths, by the texture and its level.
    spare: BTreeMap<((u32, u32), bool), u32>,
    stand_ins: BTreeMap<(u32, u32), (u32, (u32, u32))>,
    /// What is copied from a stand-in when drawing goes elsewhere, and the
    /// textures whose smaller levels are made then.
    copy: Option<(u32, Surface)>,
    smaller: Vec<u32>,
}

fn state() -> &'static mut Objects {
    global!(OBJECTS: Objects = Objects::default())
}
pub fn reset() {
    let screen = state().screen;
    *state() = Objects { screen, ..Default::default() };
}
/// The window's picture was made anew, and is what is drawn to.
pub fn screen(width: u32, height: u32) {
    let s = state();
    (s.screen, s.draw, s.read, s.told) = ((width, height), 0, 0, None);
}
/// Whether drawing goes to a framebuffer, whose lowest row is first.
pub fn flipped() -> bool {
    state().draw != 0
}
/// Which of the colors of the pictures after the first are written.
pub fn mask(n: usize) -> u32 {
    let s = state();
    match s.all.get(&s.draw) {
        Some(f) if f.draw[n] == 0 => 0,
        _ => s.masks[n].unwrap_or(set().mask),
    }
}

fn new_id() -> u32 {
    gl().next += 1;
    gl().next
}

fn surface(what: Attached) -> Option<Surface> {
    match what {
        Attached::Nothing => None,
        Attached::Renderbuffer(name) => {
            let r = state().renderbuffers.get(&name).filter(|r| r.id != 0)?;
            Some(Surface { id: r.id, part: 0, size: r.size, depths: false, color: !is_depth(r.format) })
        }
        Attached::Texture(name, level, face) => {
            let t = gl().textures.get(&name).filter(|t| t.id != 0 && level < t.levels && t.there >> level & 1 != 0)?;
            let size = ((t.size.0 >> level).max(1), (t.size.1 >> level).max(1));
            // Pictures of two dimensions and cubes are drawn to, not blocks.
            let drawable = t.depths || (t.format == PLAIN || holds_numbers(t.format));
            drawable.then_some(Surface { id: t.id, part: level | face << 8, size, depths: t.depths, color: !t.depths })
        }
    }
}

fn samples_of(what: Attached) -> u32 {
    match what {
        Attached::Renderbuffer(name) => state().renderbuffers.get(&name).map_or(0, |r| r.samples),
        _ => 0,
    }
}

/// The samples of what is drawn to.
pub fn samples() -> u32 {
    let s = state();
    s.all.get(&s.draw).and_then(|f| f.attached.iter().find(|&&a| a != Attached::Nothing)).map_or(0, |&a| samples_of(a))
}

fn status(f: &Framebuffer) -> u32 {
    let (mut size, mut samples) = (None, None);
    for (n, &what) in f.attached.iter().enumerate() {
        if what == Attached::Nothing {
            continue;
        }
        let Some(s) = surface(what).filter(|s| s.color == (n < COLORS)) else { return 0x8cd6 };
        if size.replace(s.size).is_some_and(|before| before != s.size) {
            return 0x8cd9;
        }
        if samples.replace(samples_of(what)).is_some_and(|before| before != samples_of(what)) {
            return 0x8d56;
        }
    }
    if size.is_none() { 0x8cd7 } else { COMPLETE }
}

/// Copy and make what follows from what was drawn.
fn leave() {
    let s = state();
    if let Some((from, to)) = s.copy.take() {
        let (w, h) = to.size;
        command(op::STRETCH, &[from, 0, 0, 0, w, h, to.id, to.part, 0, 0, w, h, 0]);
    }
    for id in std::mem::take(&mut s.smaller) {
        command(op::MIPMAPS, &[id]);
    }
}

/// Tell the page what is drawn to.
fn apply() {
    let s = state();
    let Some(f) = s.all.get(&s.draw).copied() else {
        if s.told.take().is_some() {
            leave();
            gl().size = s.screen;
            command(op::TARGETS, &[BACK, 0, 0, 0, 0, 0, 0, 0, DEPTH, 0]);
        }
        return;
    };
    if status(&f) != COMPLETE {
        return;
    }
    let Some(size) = f.attached.iter().find_map(|&a| surface(a)).map(|s| s.size) else { return };
    let (width, height) = size;
    let mut words = [0u32; 2 * COLORS + 2];
    let mut smaller = Vec::new();
    for (n, &from) in f.draw.iter().enumerate() {
        let what = (from.wrapping_sub(0x8ce0) as usize) < COLORS;
        if let Some(c) = what.then(|| f.attached[(from - 0x8ce0) as usize]).and_then(surface) {
            (words[2 * n], words[2 * n + 1]) = (c.id, c.part);
            if gl().textures.values().any(|t| t.id == c.id && t.color && !t.alpha) {
                command(op::OPAQUE, &[c.id]);
            }
            if gl().textures.values().any(|t| t.id == c.id && t.automatic) {
                smaller.push(c.id);
            }
        }
    }
    if words[0] == 0 {
        // The page draws colors somewhere.
        let many = f.attached.iter().any(|&a| samples_of(a) != 0);
        words[0] = *s.spare.entry((size, many)).or_insert_with(|| {
            let id = new_id();
            command(op::TEXTURE, &[id, 0, width, height, 1, 1, PLAIN, if many { MANY } else { 0 }]);
            id
        });
        words[1] = 0;
    }
    // Depth and stencil are one buffer.
    let mut copy = None;
    if let Some((n, d)) = [DEPTH_AT, STENCIL_AT].into_iter().find_map(|n| Some((n, surface(f.attached[n])?))) {
        words[2 * COLORS] = match f.attached[n] {
            Attached::Texture(name, ..) => {
                let (id, made) = s.stand_ins.entry((name, d.part)).or_insert_with(|| (new_id(), (0, 0)));
                if *made != size {
                    *made = size;
                    command(op::TEXTURE, &[*id, 0, width, height, 1, 1, 75, 2]);
                }
                if d.depths {
                    copy = Some((*id, d));
                }
                *id
            }
            _ => d.id,
        };
    }
    if s.told != Some(words) {
        leave();
        s.told = Some(words);
        command(op::TARGETS, &words);
    }
    gl().size = size;
    (s.copy, s.smaller) = (copy, smaller);
}

/// Whether what is bound can be drawn to, which it is then.
pub fn complete() -> bool {
    let s = state();
    let Some(f) = s.all.get(&s.draw) else { return true };
    let whole = status(f) == COMPLETE;
    // A texture may have been made anew since it was attached.
    apply();
    whole
}

/// What `glReadPixels` and copies read.
pub struct Reading {
    pub color: (u32, u32),
    pub depth: (u32, u32),
    pub size: (u32, u32),
    pub flipped: bool,
}
pub fn reading() -> Reading {
    let s = state();
    let Some(f) = s.all.get(&s.read).copied() else {
        let size = if s.told.is_some() { s.screen } else { gl().size };
        return Reading { color: (BACK, 0), depth: (DEPTH, 0), size, flipped: false };
    };
    let which = f.read.wrapping_sub(0x8ce0) as usize;
    let color = (which < COLORS).then(|| surface(f.attached[which])).flatten();
    let deep = [DEPTH_AT, STENCIL_AT].into_iter().find_map(|n| match (f.attached[n], surface(f.attached[n])?) {
        (Attached::Texture(name, ..), d) => Some((s.stand_ins.get(&(name, d.part))?.0, d.size)),
        (_, d) => Some((d.id, d.size)),
    });
    let size = color.map(|c| c.size).or(deep.map(|d| d.1)).unwrap_or((0, 0));
    Reading {
        color: color.map_or((0, 0), |c| (c.id, c.part)),
        depth: (deep.map_or(0, |d| d.0), 0),
        size,
        flipped: true,
    }
}

/// `glDrawBuffer` and `glDrawBuffers` of a framebuffer, if one is bound.
pub fn choose(which: &[u32]) -> bool {
    let s = state();
    let Some(f) = s.all.get_mut(&s.draw) else { return false };
    if which.iter().any(|&b| b != 0 && (b.wrapping_sub(0x8ce0) as usize) >= COLORS) {
        wrong(INVALID_ENUM);
    } else {
        f.draw = std::array::from_fn(|n| which.get(n).copied().unwrap_or(0));
        apply();
    }
    true
}
pub fn choose_read(which: u32) -> bool {
    let s = state();
    let Some(f) = s.all.get_mut(&s.read) else { return false };
    f.read = which;
    true
}

/// `glColorMask` is for all the pictures again.
pub fn one_mask() {
    state().masks = [None; COLORS];
}
pub fn set_mask(n: usize, mask: u32) {
    state().masks[n] = Some(mask);
}
pub fn one_blend() {
    state().blends = [None; COLORS];
}
/// The pictures that differ from what `GL_BLEND` is, a bit each.
pub fn blends(all: bool) -> u32 {
    (0..COLORS).filter(|&n| state().blends[n].is_some_and(|b| b != all)).map(|n| 1 << n).sum()
}
fn set_blend(what: u32, n: u32, on: bool) {
    if later(move || set_blend(what, n, on)) {
        return;
    }
    if what != 0xbe2 {
        return wrong(INVALID_ENUM);
    }
    match state().blends.get_mut(n as usize) {
        Some(b) => *b = Some(on),
        None => wrong(INVALID_VALUE),
    }
}
//= void glEnablei(i32, i32)
//= void glEnableIndexedEXT(i32, i32) = x_glEnablei
#[no_mangle]
pub extern "C" fn x_glEnablei(what: u32, n: u32) {
    set_blend(what, n, true);
}
//= void glDisablei(i32, i32)
//= void glDisableIndexedEXT(i32, i32) = x_glDisablei
#[no_mangle]
pub extern "C" fn x_glDisablei(what: u32, n: u32) {
    set_blend(what, n, false);
}
//= i8 glIsEnabledi(i32, i32)
//= i8 glIsEnabledIndexedEXT(i32, i32) = x_glIsEnabledi
#[no_mangle]
pub extern "C" fn x_glIsEnabledi(what: u32, n: u32) -> i8 {
    match state().blends.get(n as usize) {
        Some(b) => b.unwrap_or(x_glIsEnabled(what) != 0) as i8,
        None => {
            wrong(INVALID_VALUE);
            0
        }
    }
}
/// Tell the page again what is drawn to, after other targets.
pub fn retarget() {
    let s = state();
    if s.told.take().is_some() && s.draw != 0 {
        apply();
    } else {
        s.told = None;
        command(op::TARGETS, &[BACK, 0, 0, 0, 0, 0, 0, 0, DEPTH, 0]);
    }
}

/// The texture or renderbuffer of floating numbers that a draw buffer names,
/// with its size.
pub fn floating_target(n: usize) -> Option<(u32, u32, (u32, u32))> {
    let s = state();
    let f = s.all.get(&s.draw)?;
    let what = *f.attached.get(f.draw.get(n)?.wrapping_sub(0x8ce0) as usize)?;
    let floats = match what {
        Attached::Renderbuffer(name) => holds_numbers(stored_as(s.renderbuffers.get(&name)?.format)),
        Attached::Texture(name, ..) => holds_numbers(gl().textures.get(&name)?.format),
        Attached::Nothing => false,
    };
    surface(what).filter(|_| floats).map(|s| (s.id, s.part, s.size))
}

/// The page's format of what an attachment is.
fn kept_as(what: Attached) -> u32 {
    match what {
        Attached::Renderbuffer(name) => state().renderbuffers.get(&name).map_or(PLAIN, |r| stored_as(r.format)),
        Attached::Texture(name, ..) => gl().textures.get(&name).map_or(PLAIN, |t| t.format),
        Attached::Nothing => PLAIN,
    }
}
/// That of what is read from.
pub fn read_format() -> u32 {
    let s = state();
    let Some(f) = s.all.get(&s.read) else { return PLAIN };
    f.attached.get(f.read.wrapping_sub(0x8ce0) as usize).map_or(PLAIN, |&a| kept_as(a))
}
/// Whether a draw buffer is of whole numbers.
pub fn integer_target(n: usize) -> bool {
    let s = state();
    let Some(f) = s.all.get(&s.draw) else { return false };
    f.draw.get(n).and_then(|d| f.attached.get(d.wrapping_sub(0x8ce0) as usize)).is_some_and(|&a| integers(kept_as(a)))
}

/// Whether what is drawn to keeps colors as sRGB.
pub fn srgb() -> bool {
    let s = state();
    let Some(f) = s.all.get(&s.draw) else { return true };
    matches!(f.attached[0], Attached::Texture(name, ..) if gl().textures.get(&name).is_some_and(|t| t.srgb))
}

/// The first color that is drawn to, if a framebuffer is.
pub fn drawn() -> Option<(u32, u32)> {
    state().told.map(|words| (words[0], words[1]))
}

/// Draw to one of what `glDrawBuffers` chose alone, and what was chosen before.
pub fn only(n: usize) -> Option<[u32; COLORS]> {
    let s = state();
    let f = s.all.get_mut(&s.draw)?;
    let before = f.draw;
    f.draw = std::array::from_fn(|i| if i == 0 { before[n] } else { 0 });
    apply();
    Some(before)
}
pub fn again(before: [u32; COLORS]) {
    choose(&before);
}

// ---- Objects ----------------------------------------------------------------------------

fn fresh<T: Default>(all: &mut BTreeMap<u32, T>, count: i32, to: u32) {
    if count < 0 {
        return wrong(INVALID_VALUE);
    }
    let mut name = 1;
    for i in 0..count as u32 {
        while all.contains_key(&name) {
            name += 1;
        }
        all.insert(name, T::default());
        write(to + 4 * i, name);
    }
}
//= void glGenFramebuffers(i32, ptr)
//= void glGenFramebuffersEXT(i32, ptr) = x_glGenFramebuffers
#[no_mangle]
pub extern "C" fn x_glGenFramebuffers(count: i32, to: u32) {
    fresh(&mut state().all, count, to);
}
//= void glGenRenderbuffers(i32, ptr)
//= void glGenRenderbuffersEXT(i32, ptr) = x_glGenRenderbuffers
#[no_mangle]
pub extern "C" fn x_glGenRenderbuffers(count: i32, to: u32) {
    fresh(&mut state().renderbuffers, count, to);
}
//= i8 glIsFramebuffer(i32)
//= i8 glIsFramebufferEXT(i32) = x_glIsFramebuffer
#[no_mangle]
pub extern "C" fn x_glIsFramebuffer(name: u32) -> i8 {
    state().all.contains_key(&name) as i8
}
//= i8 glIsRenderbuffer(i32)
//= i8 glIsRenderbufferEXT(i32) = x_glIsRenderbuffer
#[no_mangle]
pub extern "C" fn x_glIsRenderbuffer(name: u32) -> i8 {
    state().renderbuffers.contains_key(&name) as i8
}
//= void glBindFramebuffer(i32, i32)
//= void glBindFramebufferEXT(i32, i32) = x_glBindFramebuffer
#[no_mangle]
pub extern "C" fn x_glBindFramebuffer(target: u32, name: u32) {
    let s = state();
    let (draw, read) = match target {
        0x8d40 => (true, true),
        0x8ca9 => (true, false),
        0x8ca8 => (false, true),
        _ => return wrong(INVALID_ENUM),
    };
    if name != 0 {
        s.all.entry(name).or_default();
    }
    if read {
        s.read = name;
    }
    if draw && s.draw != name {
        leave();
        s.draw = name;
        apply();
    }
}
//= void glBindRenderbuffer(i32, i32)
//= void glBindRenderbufferEXT(i32, i32) = x_glBindRenderbuffer
#[no_mangle]
pub extern "C" fn x_glBindRenderbuffer(target: u32, name: u32) {
    if target != 0x8d41 {
        return wrong(INVALID_ENUM);
    }
    let s = state();
    if name != 0 {
        s.renderbuffers.entry(name).or_default();
    }
    s.renderbuffer = name;
}
//= void glDeleteFramebuffers(i32, ptr)
//= void glDeleteFramebuffersEXT(i32, ptr) = x_glDeleteFramebuffers
#[no_mangle]
pub extern "C" fn x_glDeleteFramebuffers(count: i32, names: u32) {
    for i in 0..count.max(0) as u32 {
        let name: u32 = read(names + 4 * i);
        let s = state();
        if name == 0 || s.all.remove(&name).is_none() {
            continue;
        }
        if s.read == name {
            s.read = 0;
        }
        if s.draw == name {
            s.draw = 0;
            apply();
        }
    }
}
//= void glDeleteRenderbuffers(i32, ptr)
//= void glDeleteRenderbuffersEXT(i32, ptr) = x_glDeleteRenderbuffers
#[no_mangle]
pub extern "C" fn x_glDeleteRenderbuffers(count: i32, names: u32) {
    for i in 0..count.max(0) as u32 {
        let name: u32 = read(names + 4 * i);
        let s = state();
        let Some(r) = s.renderbuffers.remove(&name) else { continue };
        if r.id != 0 {
            command(op::FREE, &[r.id]);
        }
        for f in s.all.values_mut() {
            f.attached.iter_mut().filter(|a| **a == Attached::Renderbuffer(name)).for_each(|a| *a = Attached::Nothing);
        }
        if s.renderbuffer == name {
            s.renderbuffer = 0;
        }
    }
}

fn is_depth(format: u32) -> bool {
    matches!(format, 0x1901 | 0x1902 | 0x8cac | 0x8cad | 0x81a5..=0x81a7 | 0x84f9 | 0x88f0 | 0x8d46..=0x8d49)
}
//= void glRenderbufferStorage(i32, i32, i32, i32)
//= void glRenderbufferStorageEXT(i32, i32, i32, i32) = x_glRenderbufferStorage
#[no_mangle]
pub extern "C" fn x_glRenderbufferStorage(target: u32, format: u32, width: u32, height: u32) {
    let s = state();
    if let Some(r) = s.renderbuffers.get_mut(&s.renderbuffer) {
        r.samples = 0;
    }
    storage(target, format, width, height);
}
fn storage(target: u32, format: u32, width: u32, height: u32) {
    let s = state();
    if target != 0x8d41 {
        return wrong(INVALID_ENUM);
    }
    if width > LARGEST || height > LARGEST {
        return wrong(INVALID_VALUE);
    }
    let Some(r) = s.renderbuffers.get_mut(&s.renderbuffer) else { return wrong(INVALID_OPERATION) };
    if r.id == 0 {
        r.id = new_id();
    }
    (r.size, r.format) = ((width, height), format);
    if width != 0 && height != 0 {
        let (kind, usage) = if is_depth(format) {
            (75, 2)
        } else if matches!(format, 0x1907 | 0x8051 | 0x8c41) {
            (22, 1)
        } else {
            (stored_as(format), 0)
        };
        command(op::TEXTURE, &[r.id, 0, width, height, 1, 1, kind, usage | if r.samples != 0 { MANY } else { 0 }]);
    }
    apply();
}
/// Any number of samples that is asked for is four, which is what WebGPU has.
//= void glRenderbufferStorageMultisample(i32, i32, i32, i32, i32)
//= void glRenderbufferStorageMultisampleEXT(i32, i32, i32, i32, i32) = x_glRenderbufferStorageMultisample
#[no_mangle]
pub extern "C" fn x_glRenderbufferStorageMultisample(target: u32, samples: i32, format: u32, width: u32, height: u32) {
    if !(0..=4).contains(&samples) {
        return wrong(INVALID_VALUE);
    }
    // Numbers of 32 bits have no more than one.
    let samples = if samples == 0 || (!is_depth(format) && matches!(stored_as(format), 116 | 0x7001 | 0x7002)) { 0 } else { 4 };
    let s = state();
    if let Some(r) = s.renderbuffers.get_mut(&s.renderbuffer) {
        r.samples = samples;
    }
    storage(target, format, width, height);
}
//= void glGetRenderbufferParameteriv(i32, i32, ptr)
//= void glGetRenderbufferParameterivEXT(i32, i32, ptr) = x_glGetRenderbufferParameteriv
#[no_mangle]
pub extern "C" fn x_glGetRenderbufferParameteriv(target: u32, what: u32, to: u32) {
    let s = state();
    if target != 0x8d41 {
        return wrong(INVALID_ENUM);
    }
    let Some(r) = s.renderbuffers.get(&s.renderbuffer) else { return wrong(INVALID_OPERATION) };
    let depth = is_depth(r.format);
    let bits = |v: u32| if r.id != 0 { v } else { 0 };
    write(to, match what {
        0x8d42 => r.size.0,
        0x8d43 => r.size.1,
        0x8d44 => r.format,
        0x8d50..=0x8d53 => bits(match stored_as(r.format) {
            _ if depth => 0,
            RGBA16F => 16,
            RGBA32F => 32,
            _ => 8,
        }),
        0x8d54 => bits(if depth { 24 } else { 0 }),
        0x8d55 => bits(if depth { 8 } else { 0 }),
        0x8cab => r.samples,
        _ => return wrong(INVALID_ENUM),
    });
}

/// The framebuffer that is bound to a target.
fn bound_to(target: u32) -> Option<&'static mut Framebuffer> {
    let s = state();
    let name = match target {
        0x8d40 | 0x8ca9 => s.draw,
        0x8ca8 => s.read,
        _ => {
            wrong(INVALID_ENUM);
            return None;
        }
    };
    let found = s.all.get_mut(&name);
    if found.is_none() {
        wrong(INVALID_OPERATION);
    }
    found
}
fn places(attachment: u32) -> Option<&'static [usize]> {
    Some(match attachment {
        0x8ce0 => &[0],
        0x8ce1 => &[1],
        0x8ce2 => &[2],
        0x8ce3 => &[3],
        0x8ce4 => &[4],
        0x8ce5 => &[5],
        0x8ce6 => &[6],
        0x8ce7 => &[7],
        0x8d00 => &[DEPTH_AT],
        0x8d20 => &[STENCIL_AT],
        0x821a => &[DEPTH_AT, STENCIL_AT],
        _ => return None,
    })
}
fn attach(target: u32, attachment: u32, what: Attached) {
    let Some(f) = bound_to(target) else { return };
    let Some(places) = places(attachment) else { return wrong(INVALID_ENUM) };
    places.iter().for_each(|&n| f.attached[n] = what);
    apply();
}
fn texture(target: u32, attachment: u32, kind: u32, name: u32, level: u32) {
    let face = if (0x8515..=0x851a).contains(&kind) { kind - 0x8515 } else { 0 };
    let what = if name == 0 { Attached::Nothing } else { Attached::Texture(name, level, face) };
    attach(target, attachment, what);
}
//= void glFramebufferTexture3D(i32, i32, i32, i32, i32, i32)
//= void glFramebufferTexture3DEXT(i32, i32, i32, i32, i32, i32) = x_glFramebufferTexture3D
#[no_mangle]
pub extern "C" fn x_glFramebufferTexture3D(target: u32, attachment: u32, _kind: u32, name: u32, level: u32, slice: u32) {
    x_glFramebufferTextureLayer(target, attachment, name, level, slice);
}
//= void glFramebufferTexture1D(i32, i32, i32, i32, i32)
//= void glFramebufferTexture1DEXT(i32, i32, i32, i32, i32) = x_glFramebufferTexture1D
#[no_mangle]
pub extern "C" fn x_glFramebufferTexture1D(target: u32, attachment: u32, kind: u32, name: u32, level: u32) {
    x_glFramebufferTexture2D(target, attachment, kind, name, level);
}
//= void glFramebufferTexture2D(i32, i32, i32, i32, i32)
//= void glFramebufferTexture2DEXT(i32, i32, i32, i32, i32) = x_glFramebufferTexture2D
//= void glFramebufferTexture1D(i32, i32, i32, i32, i32) = x_glFramebufferTexture2D
//= void glFramebufferTexture1DEXT(i32, i32, i32, i32, i32) = x_glFramebufferTexture2D
#[no_mangle]
pub extern "C" fn x_glFramebufferTexture2D(target: u32, attachment: u32, kind: u32, name: u32, level: u32) {
    texture(target, attachment, kind, name, level);
}
//= void glFramebufferRenderbuffer(i32, i32, i32, i32)
//= void glFramebufferRenderbufferEXT(i32, i32, i32, i32) = x_glFramebufferRenderbuffer
#[no_mangle]
pub extern "C" fn x_glFramebufferRenderbuffer(target: u32, attachment: u32, kind: u32, name: u32) {
    if kind != 0x8d41 {
        return wrong(INVALID_ENUM);
    }
    attach(target, attachment, if name == 0 { Attached::Nothing } else { Attached::Renderbuffer(name) });
}
//= i32 glCheckFramebufferStatus(i32)
//= i32 glCheckFramebufferStatusEXT(i32) = x_glCheckFramebufferStatus
#[no_mangle]
pub extern "C" fn x_glCheckFramebufferStatus(target: u32) -> u32 {
    let s = state();
    let name = match target {
        0x8d40 | 0x8ca9 => s.draw,
        0x8ca8 => s.read,
        _ => {
            wrong(INVALID_ENUM);
            return 0;
        }
    };
    s.all.get(&name).map_or(COMPLETE, status)
}
//= void glGetFramebufferAttachmentParameteriv(i32, i32, i32, ptr)
//= void glGetFramebufferAttachmentParameterivEXT(i32, i32, i32, ptr) = x_glGetFramebufferAttachmentParameteriv
#[no_mangle]
pub extern "C" fn x_glGetFramebufferAttachmentParameteriv(target: u32, attachment: u32, what: u32, to: u32) {
    let Some(f) = bound_to(target) else { return };
    let Some(places) = places(attachment) else { return wrong(INVALID_ENUM) };
    let (kind, name, level, face) = match f.attached[places[0]] {
        Attached::Nothing => (0, 0, 0, 0),
        Attached::Renderbuffer(name) => (0x8d41, name, 0, 0),
        Attached::Texture(name, level, face) => (0x1702, name, level, face),
    };
    let cube = gl().textures.get(&name).is_some_and(|t| kind == 0x1702 && t.kind == 1);
    write(to, match what {
        0x8cd0 => kind,
        0x8cd1 => name,
        0x8cd2 => level,
        0x8cd3 => if cube { 0x8515 + face } else { 0 },
        0x8cd4 => 0,
        _ => return wrong(INVALID_ENUM),
    });
}

//= void glFramebufferTextureLayer(i32, i32, i32, i32, i32)
//= void glFramebufferTextureLayerEXT(i32, i32, i32, i32, i32) = x_glFramebufferTextureLayer
#[no_mangle]
pub extern "C" fn x_glFramebufferTextureLayer(target: u32, attachment: u32, name: u32, level: u32, layer: u32) {
    let what = if name == 0 { Attached::Nothing } else { Attached::Texture(name, level, layer) };
    attach(target, attachment, what);
}

/// Colors from one to the other, turned where the rectangles say so.
//= void glBlitFramebuffer(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32)
//= void glBlitFramebufferEXT(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32) = x_glBlitFramebuffer
#[no_mangle]
pub extern "C" fn x_glBlitFramebuffer(sx0: i32, sy0: i32, sx1: i32, sy1: i32, dx0: i32, dy0: i32, dx1: i32, dy1: i32, what: u32, filter: u32) {
    if what & 0x4500 == 0 {
        return;
    }
    if !complete() {
        return wrong(INVALID);
    }
    // Samples are made one on the way out of a picture, and not written from another.
    if samples() != 0 {
        return wrong(INVALID_OPERATION);
    }
    let from = reading();
    let s = state();
    let (to, to_size, turned) = match s.told {
        Some(words) => ((words[0], words[1]), gl().size, true),
        None => ((BACK, 0), gl().size, false),
    };
    // Rows as the page counts them.
    let row = |y: i32, high: u32, flipped: bool| if flipped { y } else { high as i32 - y };
    let mut source = [sx0, row(sy0, from.size.1, from.flipped), sx1, row(sy1, from.size.1, from.flipped)];
    let mut target = [dx0, row(dy0, to_size.1, turned), dx1, row(dy1, to_size.1, turned)];
    for (low, high, most) in [(0, 2, to_size.0 as i32), (1, 3, to_size.1 as i32)] {
        if target[low] > target[high] {
            target.swap(low, high);
            source.swap(low, high);
        }
        let (a, b) = (target[low], target[high]);
        if a == b {
            return;
        }
        // What is outside of the picture is left alone.
        let scale = (source[high] - source[low]) as f32 / (b - a) as f32;
        let first = source[low];
        let at = |p: i32| first + ((p - a) as f32 * scale).round() as i32;
        (target[low], target[high]) = (a.clamp(0, most), b.clamp(0, most));
        (source[low], source[high]) = (at(target[low]), at(target[high]));
        if target[low] == target[high] {
            return;
        }
    }
    if what & 0x4000 != 0 {
        let mut w = vec![from.color.0, from.color.1];
        w.extend(source.map(|v| v as u32));
        w.extend([to.0, to.1]);
        w.extend(target.map(|v| v as u32));
        w.push(if filter == 0x2601 { 2 } else { 1 });
        command(op::STRETCH, &w);
    }
    if what & 0x500 != 0 {
        // A depth texture has its depths in what stands in for it.
        let read = match s.all.get(&s.read) {
            None => Some(DEPTH),
            Some(f) => [DEPTH_AT, STENCIL_AT].into_iter().find_map(|n| match (f.attached[n], surface(f.attached[n])?) {
                (Attached::Texture(name, ..), d) => Some(s.stand_ins.get(&(name, d.part))?.0),
                (_, d) => Some(d.id),
            }),
        };
        let drawn = s.told.map_or(DEPTH, |words| words[2 * COLORS]);
        if let Some(read) = read.filter(|_| drawn != 0) {
            let mut w = vec![read, drawn];
            w.extend(source.map(|v| v as u32));
            w.extend(target.map(|v| v as u32));
            w.extend([to_size.0, to_size.1]);
            command(op::STRETCH_DEPTHS, &w);
        }
    }
}

//= void glGenerateMipmap(i32)
//= void glGenerateMipmapEXT(i32) = x_glGenerateMipmap
#[no_mangle]
pub extern "C" fn x_glGenerateMipmap(name: u32) {
    let Some((kind, _)) = target(name) else { return wrong(INVALID_ENUM) };
    let t = bound(kind);
    if t.id == 0 || t.depths {
        return wrong(INVALID_OPERATION);
    }
    t.there = !0;
    command(op::MIPMAPS, &[t.id]);
}

pub fn values(what: u32) -> Option<Vec<f64>> {
    let s = state();
    Some(vec![match what {
        // `GL_DRAW_FRAMEBUFFER_BINDING`, that of reading, and the renderbuffer.
        0x8ca6 => s.draw,
        0x8caa => s.read,
        0x8ca7 => s.renderbuffer,
        0x8cdf => COLORS as u32,
        0x84e8 => LARGEST,
        0x8d57 => 4,
        // `GL_MAX_ARRAY_TEXTURE_LAYERS`.
        0x88ff => 256,
        _ => return None,
    } as f64])
}
