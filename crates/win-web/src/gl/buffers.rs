//! Buffers for vertices and indices, by the names of ARB and of ATI, memory for
//! arrays and fences of NVIDIA's. All of it is the program's own memory, as
//! arrays are read when they are drawn.

use super::*;

#[derive(Default)]
struct Buffer {
    at: u32,
    size: u32,
    usage: u32,
    /// How it is mapped, or 0.
    mapped: u32,
    /// How it was last.
    access: u32,
    /// Whether it was ever bound, before which it is only a name.
    made: bool,
}

/// What `glPushClientAttrib` keeps of these.
#[derive(Clone, Copy, Default)]
pub struct Client {
    arrays: [Array; 16],
    /// For arrays, for indices, and for pixels that are read and that come.
    bound: [u32; 4],
    /// The indices of `glElementPointerATI`.
    elements: Array,
}

#[derive(Default)]
struct Buffers {
    all: BTreeMap<u32, Buffer>,
    client: Client,
    /// Whether the range for arrays is on, without flushes, its length and place.
    range: (bool, bool, u32, u32),
    /// Vertex array objects by name, and the one that is bound. What is bound is
    /// kept where arrays are, and that of 0 while another is.
    objects: BTreeMap<u32, Option<Box<Vertices>>>,
    object: u32,
    /// Fences, with their condition once they are set.
    fences: BTreeMap<u32, Option<u32>>,
}

/// What a vertex array object keeps.
#[derive(Clone, Copy, Default)]
struct Vertices {
    arrays: [Array; 16],
    elements: u32,
    fixed: [Array; 6],
    uv: [Array; UNITS],
}
impl Vertices {
    /// Change places with what is used now.
    fn swap(&mut self, client: &mut Client) {
        let g = gl();
        std::mem::swap(&mut self.arrays, &mut client.arrays);
        std::mem::swap(&mut self.elements, &mut client.bound[1]);
        let fixed = [&mut g.position, &mut g.normal, &mut g.color, &mut g.second, &mut g.fog, &mut g.edge];
        self.fixed.iter_mut().zip(fixed).for_each(|(a, b)| std::mem::swap(a, b));
        std::mem::swap(&mut self.uv, &mut g.uv);
    }
}

/// Those of ATI have names of their own.
const OBJECT: u32 = 0x8000_0000;
const ARRAYS: u32 = 0x8892;
const ELEMENTS: u32 = 0x8893;

fn state() -> &'static mut Buffers {
    global!(BUFFERS: Buffers = Buffers::default())
}
pub fn reset() {
    let old = std::mem::take(state());
    old.all.values().filter(|b| b.at != 0).for_each(|b| free(b.at));
}
pub fn kept() -> Client {
    state().client
}
pub fn restore(client: Client) {
    state().client = client;
}
/// The arrays of a program's attributes, by their numbers.
pub fn arrays() -> &'static mut [Array; 16] {
    &mut state().client.arrays
}

/// The buffer that arrays are put into now.
pub fn bound() -> u32 {
    state().client.bound[0]
}
pub fn size(name: u32) -> u32 {
    state().all.get(&name).map_or(0, |b| b.size)
}
/// Where a place in a buffer is, or one that is in none.
pub fn place(buffer: u32, at: u32) -> u32 {
    match buffer {
        0 => at,
        name => state().all.get(&name).map_or(0, |b| b.at).wrapping_add(at),
    }
}
/// Where pixels come from, and where those that are read go to: with a buffer
/// bound for them, pointers are places in it.
pub fn unpacked(at: u32) -> u32 {
    place(state().client.bound[3], at)
}
pub fn packed(at: u32) -> u32 {
    place(state().client.bound[2], at)
}
/// Where the indices of a draw are.
pub fn elements_at(at: u32) -> u32 {
    place(state().client.bound[1], at)
}

pub fn client(what: u32, on: bool) {
    let s = state();
    match what {
        0x8768 => s.client.elements.on = on,
        0x851d => s.range.0 = on,
        0x8533 => s.range.1 = on,
        _ => wrong(INVALID_ENUM),
    }
}
pub fn client_on(what: u32) -> Option<bool> {
    let s = state();
    match what {
        0x8768 => Some(s.client.elements.on),
        0x851d => Some(s.range.0),
        0x8533 => Some(s.range.1),
        _ => None,
    }
}
pub fn pointer(what: u32) -> Option<u32> {
    match what {
        0x8521 => Some(state().range.3),
        0x876a => Some(state().client.elements.at),
        _ => None,
    }
}
/// The name that a program knows a buffer by, if it is one of ARB's.
fn known(buffer: u32) -> u32 {
    if buffer & OBJECT != 0 { 0 } else { buffer }
}
pub fn values(what: u32) -> Option<Vec<f64>> {
    let (s, g) = (state(), gl());
    let name = match what {
        // `GL_VERTEX_ARRAY_BINDING`.
        0x85b5 => s.object,
        0x8894 => s.client.bound[0],
        0x8895 => s.client.bound[1],
        0x88ed => s.client.bound[2],
        0x88ef => s.client.bound[3],
        0x8896 => g.position.buffer,
        0x8897 => g.normal.buffer,
        0x8898 => g.color.buffer,
        0x889c => g.second.buffer,
        0x889d => g.fog.buffer,
        0x8899 => g.indices.buffer,
        0x889a => g.uv[g.client].buffer,
        0x889b => g.edge.buffer,
        0x851d | 0x8533 => client_on(what)? as u32,
        0x851e => s.range.2,
        0x851f => (s.range.0 && s.range.2 != 0) as u32,
        0x8520 => 1_048_575,
        0x8768 => s.client.elements.on as u32,
        0x8769 => s.client.elements.kind,
        _ => return None,
    };
    Some(vec![known(name) as f64])
}

/// The buffer that is bound to a target, or none with the error noted.
fn target(target: u32) -> Option<&'static mut Buffer> {
    let s = state();
    let name = match target {
        ARRAYS => s.client.bound[0],
        ELEMENTS => s.client.bound[1],
        0x88eb => s.client.bound[2],
        0x88ec => s.client.bound[3],
        0x8c8e => *feedback::plain(),
        _ => {
            wrong(INVALID_ENUM);
            return None;
        }
    };
    if name == 0 {
        wrong(INVALID_OPERATION);
    }
    s.all.get_mut(&name).filter(|_| name != 0)
}
fn fill(b: &mut Buffer, size: u32, from: u32, usage: u32) {
    if b.at != 0 {
        free(b.at);
    }
    *b = Buffer { at: alloc(size), size, usage, mapped: 0, access: 0x88ba, made: true };
    if from != 0 {
        bytes(b.at, size).copy_from_slice(bytes(from, size));
    }
}
/// Names that nothing has yet.
fn names(count: i32, to: u32, mut take: impl FnMut(u32) -> bool) {
    if count < 0 {
        return wrong(INVALID_VALUE);
    }
    let mut name = 1;
    for i in 0..count as u32 {
        while !take(name) {
            name += 1;
        }
        write(to + 4 * i, name);
    }
}

//= void glBindBuffer|glBindBufferARB(i32, i32) = x_glBindBuffer
#[no_mangle]
pub extern "C" fn x_glBindBuffer(target: u32, name: u32) {
    let s = state();
    let which = match target {
        ARRAYS => 0,
        ELEMENTS => 1,
        0x88eb => 2,
        0x88ec => 3,
        0x8c8e => 4,
        _ => return wrong(INVALID_ENUM),
    };
    let name = known(name);
    match s.client.bound.get_mut(which) {
        Some(bound) => *bound = name,
        None => *feedback::plain() = name,
    }
    if name != 0 {
        let b = s.all.entry(name).or_default();
        if !b.made {
            (b.made, b.usage, b.access) = (true, 0x88e4, 0x88ba);
        }
    }
}
//= void glDeleteBuffers|glDeleteBuffersARB(i32, ptr) = x_glDeleteBuffers
#[no_mangle]
pub extern "C" fn x_glDeleteBuffers(count: i32, names: u32) {
    if count < 0 {
        return wrong(INVALID_VALUE);
    }
    for i in 0..count as u32 {
        remove(known(read(names + 4 * i)));
    }
}
fn remove(name: u32) -> bool {
    let (s, g) = (state(), gl());
    let Some(b) = s.all.remove(&name) else { return false };
    if b.at != 0 {
        free(b.at);
    }
    s.client.bound.iter_mut().filter(|b| **b == name).for_each(|b| *b = 0);
    let own = [&mut g.position, &mut g.normal, &mut g.color, &mut g.second, &mut g.fog, &mut g.edge, &mut g.indices, &mut s.client.elements];
    let all = own.into_iter().chain(&mut g.uv).chain(&mut s.client.arrays);
    // They stay on, as programs that point them elsewhere count on.
    all.filter(|a| a.buffer == name).for_each(|a| a.buffer = 0);
    true
}
//= void glGenBuffers|glGenBuffersARB(i32, ptr) = x_glGenBuffers
#[no_mangle]
pub extern "C" fn x_glGenBuffers(count: i32, to: u32) {
    let all = &mut state().all;
    names(count, to, |n| {
        let new = !all.contains_key(&n);
        all.entry(n).or_default();
        new
    });
}
//= i8 glIsBuffer|glIsBufferARB(i32) = x_glIsBuffer
#[no_mangle]
pub extern "C" fn x_glIsBuffer(name: u32) -> i8 {
    state().all.get(&known(name)).is_some_and(|b| b.made) as i8
}
//= void glBufferData|glBufferDataARB(i32, i32, ptr, i32) = x_glBufferData
#[no_mangle]
pub extern "C" fn x_glBufferData(which: u32, size: i32, from: u32, usage: u32) {
    if !matches!(usage, 0x88e0..=0x88e2 | 0x88e4..=0x88e6 | 0x88e8..=0x88ea) {
        return wrong(INVALID_ENUM);
    }
    if size < 0 {
        return wrong(INVALID_VALUE);
    }
    if let Some(b) = target(which) {
        fill(b, size as u32, from, usage);
    }
}
/// The bytes of a part of a buffer that is not mapped.
fn part_of(which: u32, at: i32, size: i32) -> Option<&'static mut [u8]> {
    let b = target(which)?;
    if at < 0 || size < 0 || at as u32 as u64 + size as u64 > b.size as u64 {
        wrong(INVALID_VALUE);
    } else if b.mapped != 0 {
        wrong(INVALID_OPERATION);
    } else {
        return Some(bytes(b.at + at as u32, size as u32));
    }
    None
}
//= void glBufferSubData|glBufferSubDataARB(i32, i32, i32, ptr) = x_glBufferSubData
#[no_mangle]
pub extern "C" fn x_glBufferSubData(which: u32, at: i32, size: i32, from: u32) {
    if let Some(part) = part_of(which, at, size) {
        part.copy_from_slice(bytes(from, size as u32));
    }
}
//= void glGetBufferSubData|glGetBufferSubDataARB(i32, i32, i32, ptr) = x_glGetBufferSubData
#[no_mangle]
pub extern "C" fn x_glGetBufferSubData(which: u32, at: i32, size: i32, to: u32) {
    if let Some(part) = part_of(which, at, size) {
        bytes(to, size as u32).copy_from_slice(part);
    }
}
//= i32 glMapBuffer|glMapBufferARB(i32, i32) = x_glMapBuffer
#[no_mangle]
pub extern "C" fn x_glMapBuffer(which: u32, access: u32) -> i32 {
    if !(0x88b8..=0x88ba).contains(&access) {
        wrong(INVALID_ENUM);
        return 0;
    }
    let Some(b) = target(which) else { return 0 };
    if b.mapped != 0 {
        wrong(INVALID_OPERATION);
        return 0;
    }
    if b.at == 0 {
        // One without contents has no place.
        wrong(0x505);
        return 0;
    }
    (b.mapped, b.access) = (access, access);
    b.at as i32
}
//= i8 glUnmapBuffer|glUnmapBufferARB(i32) = x_glUnmapBuffer
#[no_mangle]
pub extern "C" fn x_glUnmapBuffer(which: u32) -> i8 {
    let Some(b) = target(which) else { return 0 };
    if b.mapped == 0 {
        wrong(INVALID_OPERATION);
        return 0;
    }
    b.mapped = 0;
    1
}
//= void glGetBufferParameteriv|glGetBufferParameterivARB(i32, i32, ptr) = x_glGetBufferParameteriv
#[no_mangle]
pub extern "C" fn x_glGetBufferParameteriv(which: u32, what: u32, to: u32) {
    let Some(b) = target(which) else { return };
    let v = match what {
        0x8764 => b.size,
        0x8765 => b.usage,
        0x88bb => b.access,
        0x88bc => (b.mapped != 0) as u32,
        _ => return wrong(INVALID_ENUM),
    };
    write(to, v);
}
//= void glGetBufferPointerv|glGetBufferPointervARB(i32, i32, ptr) = x_glGetBufferPointerv
#[no_mangle]
pub extern "C" fn x_glGetBufferPointerv(which: u32, what: u32, to: u32) {
    if what != 0x88bd {
        return wrong(INVALID_ENUM);
    }
    if let Some(b) = target(which) {
        write(to, if b.mapped != 0 { b.at } else { 0 });
    }
}

// ---- OpenGL 3.0 -----------------------------------------------------------------------------

//= void glGenVertexArrays(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGenVertexArrays(count: i32, to: u32) {
    let all = &mut state().objects;
    names(count, to, |n| {
        let new = !all.contains_key(&n);
        all.entry(n).or_default();
        new
    });
}
//= void glBindVertexArray(i32)
#[no_mangle]
pub extern "C" fn x_glBindVertexArray(name: u32) {
    let s = state();
    if name == s.object {
        return;
    }
    if name != 0 && !s.objects.contains_key(&name) {
        return wrong(INVALID_OPERATION);
    }
    // What is used goes back to the one that was bound, and the new one comes.
    let mut now = Vertices::default();
    now.swap(&mut s.client);
    let next = s.objects.get_mut(&name).and_then(|o| o.take()).map(|object| *object);
    let old = s.object;
    s.objects.insert(old, Some(Box::new(now)));
    if let Some(mut next) = next.or_else(|| (name == 0).then(Vertices::default)) {
        next.swap(&mut s.client);
    }
    s.object = name;
}
//= void glDeleteVertexArrays(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glDeleteVertexArrays(count: i32, names: u32) {
    for i in 0..count.max(0) as u32 {
        let name: u32 = read(names + 4 * i);
        if name == 0 {
            continue;
        }
        if state().object == name {
            x_glBindVertexArray(0);
        }
        state().objects.remove(&name);
    }
}
//= i8 glIsVertexArray(i32)
#[no_mangle]
pub extern "C" fn x_glIsVertexArray(name: u32) -> i8 {
    (name != 0 && state().objects.contains_key(&name)) as i8
}
/// A buffer is the program's own memory, so a part of it is a place in it and
/// there is nothing to flush.
//= i32 glMapBufferRange(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glMapBufferRange(which: u32, at: i32, size: i32, access: u32) -> i32 {
    let Some(b) = target(which) else { return 0 };
    if at < 0 || size <= 0 || at as u64 + size as u64 > b.size as u64 {
        wrong(INVALID_VALUE);
        return 0;
    }
    if b.mapped != 0 || access & 3 == 0 {
        wrong(INVALID_OPERATION);
        return 0;
    }
    b.mapped = [0x88b8, 0x88b9, 0x88ba][(access & 3) as usize - 1];
    b.access = b.mapped;
    (b.at + at as u32) as i32
}
//= void glFlushMappedBufferRange(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glFlushMappedBufferRange(which: u32, _at: i32, _size: i32) {
    if target(which).is_some_and(|b| b.mapped == 0) {
        wrong(INVALID_OPERATION);
    }
}

// ---- ATI's objects ---------------------------------------------------------------------

//= i32 glNewObjectBufferATI(i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_glNewObjectBufferATI(size: i32, from: u32, usage: u32) -> i32 {
    if size < 0 {
        wrong(INVALID_VALUE);
        return 0;
    }
    if !matches!(usage, 0x8760 | 0x8761) {
        wrong(INVALID_ENUM);
        return 0;
    }
    let all = &mut state().all;
    let name = (1..OBJECT).find(|n| !all.contains_key(&(n | OBJECT))).unwrap_or(0);
    fill(all.entry(name | OBJECT).or_default(), size as u32, from, usage);
    name as i32
}
fn object(name: u32) -> Option<&'static mut Buffer> {
    let found = state().all.get_mut(&(name | OBJECT));
    if found.is_none() {
        wrong(INVALID_VALUE);
    }
    found
}
//= i8 glIsObjectBufferATI(i32)
#[no_mangle]
pub extern "C" fn x_glIsObjectBufferATI(name: u32) -> i8 {
    state().all.contains_key(&(name | OBJECT)) as i8
}
//= void glUpdateObjectBufferATI(i32, i32, i32, ptr, i32)
#[no_mangle]
pub extern "C" fn x_glUpdateObjectBufferATI(name: u32, at: u32, size: i32, from: u32, keep: u32) {
    if !matches!(keep, 0x8762 | 0x8763) {
        return wrong(INVALID_ENUM);
    }
    let Some(b) = object(name) else { return };
    if size < 0 || at as u64 + size as u64 > b.size as u64 {
        return wrong(INVALID_VALUE);
    }
    bytes(b.at + at, size as u32).copy_from_slice(bytes(from, size as u32));
}
//= void glGetObjectBufferivATI(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetObjectBufferivATI(name: u32, what: u32, to: u32) {
    let Some(b) = object(name) else { return };
    match what {
        0x8764 => write(to, b.size),
        0x8765 => write(to, b.usage),
        _ => wrong(INVALID_ENUM),
    }
}
//= void glGetObjectBufferfvATI(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetObjectBufferfvATI(name: u32, what: u32, to: u32) {
    if object(name).is_some() && matches!(what, 0x8764 | 0x8765) {
        x_glGetObjectBufferivATI(name, what, to);
        write(to, read::<u32>(to) as f32);
    }
}
//= void glFreeObjectBufferATI|glDeleteObjectBufferATI(i32) = x_glFreeObjectBufferATI
#[no_mangle]
pub extern "C" fn x_glFreeObjectBufferATI(name: u32) {
    if !remove(name | OBJECT) {
        wrong(INVALID_VALUE);
    }
}
/// The array of a name that `glEnableClientState` has.
fn array_of(name: u32) -> Option<&'static mut Array> {
    let g = gl();
    Some(match name {
        0x8074 => &mut g.position,
        0x8075 => &mut g.normal,
        0x8076 => &mut g.color,
        0x8077 => &mut g.indices,
        0x8078 => &mut g.uv[g.client],
        0x8079 => &mut g.edge,
        0x8768 => &mut state().client.elements,
        _ => {
            wrong(INVALID_ENUM);
            return None;
        }
    })
}
//= void glArrayObjectATI(i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glArrayObjectATI(name: u32, size: u32, kind: u32, stride: u32, buffer: u32, at: u32) {
    let Some(a) = array_of(name) else { return };
    if object(buffer).is_some() {
        array(a, size, kind, stride, at);
        a.buffer = buffer | OBJECT;
    }
}
//= void glGetArrayObjectivATI(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetArrayObjectivATI(name: u32, what: u32, to: u32) {
    let Some(a) = array_of(name) else { return };
    let inside = a.buffer & OBJECT != 0;
    match what {
        0x8766 => write(to, if inside { a.buffer & !OBJECT } else { 0 }),
        0x8767 => write(to, if inside { a.at } else { 0 }),
        _ => wrong(INVALID_ENUM),
    }
}
//= void glGetArrayObjectfvATI(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetArrayObjectfvATI(name: u32, what: u32, to: u32) {
    if matches!(what, 0x8766 | 0x8767) {
        x_glGetArrayObjectivATI(name, what, to);
        write(to, read::<u32>(to) as f32);
    } else {
        wrong(INVALID_ENUM);
    }
}
// Variants are of EXT_vertex_shader, without which none has a name.
//= void glVariantArrayObjectATI(i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glVariantArrayObjectATI(_name: u32, _kind: u32, _stride: u32, _buffer: u32, _at: u32) {
    wrong(INVALID_VALUE);
}
//= void glGetVariantArrayObjectivATI|glGetVariantArrayObjectfvATI(i32, i32, ptr) = x_glGetVariantArrayObjectivATI
#[no_mangle]
pub extern "C" fn x_glGetVariantArrayObjectivATI(_name: u32, _what: u32, _to: u32) {
    wrong(INVALID_VALUE);
}

//= void glElementPointerATI(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glElementPointerATI(kind: u32, at: u32) {
    if !matches!(kind, 0x1401 | 0x1403 | 0x1405) {
        return wrong(INVALID_ENUM);
    }
    let bound = state().client.bound[1];
    let a = &mut state().client.elements;
    *a = Array { kind, at, buffer: bound, size: 1, ..*a };
}
//= void glDrawElementArrayATI(i32, i32)
#[no_mangle]
pub extern "C" fn x_glDrawElementArrayATI(mode: u32, count: i32) {
    let a = state().client.elements;
    if count < 0 {
        return wrong(INVALID_VALUE);
    }
    if !a.on {
        return wrong(INVALID_OPERATION);
    }
    elements(mode, count as u32, a.kind, place(a.buffer, a.at));
}
//= void glDrawRangeElementArrayATI(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glDrawRangeElementArrayATI(mode: u32, low: u32, high: u32, count: i32) {
    if high < low {
        return wrong(INVALID_VALUE);
    }
    x_glDrawElementArrayATI(mode, count);
}

// ---- NVIDIA's memory and fences ------------------------------------------------------------

//= void glVertexArrayRangeNV(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glVertexArrayRangeNV(length: i32, at: u32) {
    if length < 0 {
        return wrong(INVALID_VALUE);
    }
    (state().range.2, state().range.3) = (length as u32, at);
}
// Arrays are read when they are drawn, so that nothing has to be flushed.
//= void glFlushVertexArrayRangeNV() => 0
//= i32 wglAllocateMemoryNV(i32, float, float, float)
#[no_mangle]
pub extern "C" fn x_wglAllocateMemoryNV(size: i32, _read: f32, _write: f32, _priority: f32) -> i32 {
    // Failing is how a program learns that there is no such memory.
    if size <= 0 { 0 } else { memory().malloc(size as u32) as i32 }
}
//= void wglFreeMemoryNV(ptr)
#[no_mangle]
pub extern "C" fn x_wglFreeMemoryNV(at: u32) {
    if at != 0 {
        free(at);
    }
}

//= void glGenFencesNV(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGenFencesNV(count: i32, to: u32) {
    let all = &mut state().fences;
    names(count, to, |n| {
        let new = !all.contains_key(&n);
        all.entry(n).or_default();
        new
    });
}
//= void glDeleteFencesNV(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glDeleteFencesNV(count: i32, names: u32) {
    if count < 0 {
        return wrong(INVALID_VALUE);
    }
    (0..count as u32).for_each(|i| {
        state().fences.remove(&read(names + 4 * i));
    });
}
//= void glSetFenceNV(i32, i32)
#[no_mangle]
pub extern "C" fn x_glSetFenceNV(name: u32, condition: u32) {
    if condition != 0x84f2 {
        return wrong(INVALID_ENUM);
    }
    state().fences.insert(name, Some(condition));
}
/// The condition of a fence that is set.
fn fence(name: u32) -> Option<u32> {
    let found = state().fences.get(&name).copied().flatten();
    if found.is_none() {
        wrong(INVALID_OPERATION);
    }
    found
}
// What came before a fence no longer needs the program's memory at once.
//= i8 glTestFenceNV(i32)
#[no_mangle]
pub extern "C" fn x_glTestFenceNV(name: u32) -> i8 {
    fence(name);
    1
}
//= void glFinishFenceNV(i32)
#[no_mangle]
pub extern "C" fn x_glFinishFenceNV(name: u32) {
    fence(name);
}
//= i8 glIsFenceNV(i32)
#[no_mangle]
pub extern "C" fn x_glIsFenceNV(name: u32) -> i8 {
    state().fences.get(&name).is_some_and(|f| f.is_some()) as i8
}
//= void glGetFenceivNV(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetFenceivNV(name: u32, what: u32, to: u32) {
    let Some(condition) = fence(name) else { return };
    match what {
        0x84f3 => write(to, 1u32),
        0x84f4 => write(to, condition),
        _ => wrong(INVALID_ENUM),
    }
}
