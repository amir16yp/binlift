//! Display lists: the calls that a program had put into them, to be made again.

use super::*;
use std::rc::Rc;

/// What a list has of the program's memory when it is made is its own.
#[derive(Default)]
struct List {
    calls: Vec<Box<dyn Fn()>>,
    memory: Vec<u32>,
}
impl Drop for List {
    fn drop(&mut self) {
        self.memory.iter().for_each(|p| free(*p));
    }
}

#[derive(Default)]
struct Lists {
    all: BTreeMap<u32, Rc<List>>,
    /// The one that is being made, with its name, and whether its calls are
    /// also made at once.
    building: Option<(u32, bool, List)>,
    /// The name of the one that is being made, also while its calls are made.
    name: u32,
    mode: u32,
    depth: u32,
}

fn lists() -> &'static mut Lists {
    global!(LISTS: Lists = Lists::default())
}
pub fn reset() {
    *lists() = Lists::default();
}
pub fn building() -> bool {
    lists().building.is_some()
}
/// The list that is being made, and how.
pub fn current() -> (u32, u32) {
    (lists().name, lists().mode)
}

/// Put a call into the list that is being made, if one is: then the caller is
/// done, as the call is also made here if the program wants that.
pub fn later(call: impl Fn() + 'static) -> bool {
    let Some((name, now, mut list)) = lists().building.take() else { return false };
    if now {
        call();
    }
    list.calls.push(Box::new(call));
    lists().building = Some((name, now, list));
    true
}

/// Make a call, or put it into the list.
pub fn record(call: impl Fn() + Clone + 'static) {
    if !later(call.clone()) {
        call();
    }
}

/// For a list that is being made, a copy of what a call reads.
pub fn keep(at: u32, length: u32) -> u32 {
    match &mut lists().building {
        Some((_, _, list)) if at != 0 && length != 0 => {
            let copy = alloc(length);
            // What is asked for may be more than there is before the end.
            let there = length.min(GUEST_END.saturating_sub(at));
            bytes(copy, there).copy_from_slice(bytes(at, there));
            list.memory.push(copy);
            copy
        }
        _ => at,
    }
}

/// Arrays are read when the list is made: each vertex becomes the calls for it.
pub fn element(i: u32) {
    let g = gl();
    program::list_element(i);
    let v = program::fixed(|| fetch(i, 1)[0]);
    let index = there(&g.indices);
    if index.on {
        forms::x_glIndexf(numbers(&index, i, false)[0]);
    }
    for (unit, _) in g.uv.iter().enumerate().filter(|(_, a)| a.on) {
        let uv = v.uv[unit];
        later(move || gl().now.uv[unit] = uv);
    }
    if g.normal.on {
        x_glNormal3f(v.normal[0], v.normal[1], v.normal[2]);
    }
    if g.color.on {
        let color = v.color;
        later(move || gl().now.color = color);
    }
    if g.second.on {
        let second = v.second;
        later(move || gl().now.second = second);
    }
    if g.fog.on {
        let fog = v.fog;
        later(move || gl().now.fog = fog);
    }
    if g.edge.on {
        forms::x_glEdgeFlag(v.edge as u8);
    }
    if program::positions().on {
        let [x, y, z] = v.position.map(|p| if v.w == 0.0 { p } else { p * v.w });
        x_glVertex4f(x, y, z, v.w);
    }
}
pub fn elements(mode: u32, order: &[u32]) {
    x_glBegin(mode);
    order.iter().for_each(|i| element(*i));
    x_glEnd();
}

//= void glNewList(i32, i32)
#[no_mangle]
pub extern "C" fn x_glNewList(name: u32, mode: u32) {
    let l = lists();
    if name == 0 {
        return wrong(INVALID_VALUE);
    }
    if !matches!(mode, 0x1300 | 0x1301) {
        return wrong(INVALID_ENUM);
    }
    if l.building.is_some() {
        return wrong(INVALID_OPERATION);
    }
    (l.name, l.mode) = (name, mode);
    l.building = Some((name, mode == 0x1301, List::default()));
}
//= void glEndList()
#[no_mangle]
pub extern "C" fn x_glEndList() {
    let l = lists();
    let Some((name, _, list)) = l.building.take() else { return wrong(INVALID_OPERATION) };
    (l.name, l.mode) = (0, 0);
    l.all.insert(name, Rc::new(list));
}

fn play(name: u32) {
    let l = lists();
    // A list may call others, but not for ever.
    if l.depth >= 64 {
        return;
    }
    let Some(list) = l.all.get(&name).cloned() else { return };
    l.depth += 1;
    list.calls.iter().for_each(|call| call());
    lists().depth -= 1;
}
//= void glCallList(i32)
#[no_mangle]
pub extern "C" fn x_glCallList(name: u32) {
    if later(move || x_glCallList(name)) {
        return;
    }
    play(name);
}
//= void glCallLists(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glCallLists(count: u32, kind: u32, at: u32) {
    if !(0x1400..=0x1409).contains(&kind) {
        return wrong(INVALID_ENUM);
    }
    let byte = |i: u32| read::<u8>(at + i) as u32;
    let names: Vec<u32> = (0..count)
        .map(|i| match kind {
            0x1400 => read::<i8>(at + i) as u32,
            0x1401 => byte(i),
            0x1402 => read::<i16>(at + 2 * i) as u32,
            0x1403 => read::<u16>(at + 2 * i) as u32,
            0x1406 => read::<f32>(at + 4 * i) as i32 as u32,
            // Two, three or four bytes, the highest first.
            0x1407 => byte(2 * i) << 8 | byte(2 * i + 1),
            0x1408 => byte(3 * i) << 16 | byte(3 * i + 1) << 8 | byte(3 * i + 2),
            0x1409 => byte(4 * i) << 24 | byte(4 * i + 1) << 16 | byte(4 * i + 2) << 8 | byte(4 * i + 3),
            _ => read(at + 4 * i),
        })
        .collect();
    let call = move || names.iter().for_each(|n| play(set().list_base.wrapping_add(*n)));
    if lists().building.is_some() {
        later(call);
    } else {
        call();
    }
}
//= void glListBase(i32)
#[no_mangle]
pub extern "C" fn x_glListBase(base: u32) {
    if later(move || x_glListBase(base)) {
        return;
    }
    set().list_base = base;
}
//= i32 glGenLists(i32)
#[no_mangle]
pub extern "C" fn x_glGenLists(count: i32) -> i32 {
    if count < 0 {
        wrong(INVALID_VALUE);
    }
    if count <= 0 {
        return 0;
    }
    let all = &mut lists().all;
    let count = count as u32;
    // The first gap that is wide enough.
    let mut first = 1;
    for name in all.keys() {
        if name - first >= count {
            break;
        }
        first = name + 1;
    }
    all.extend((first..first + count).map(|n| (n, Rc::default())));
    first as i32
}
//= void glDeleteLists(i32, i32)
#[no_mangle]
pub extern "C" fn x_glDeleteLists(first: u32, count: i32) {
    if count < 0 {
        return wrong(INVALID_VALUE);
    }
    let end = first.saturating_add(count as u32);
    lists().all.retain(|n, _| !(first..end).contains(n));
}
//= i8 glIsList(i32)
#[no_mangle]
pub extern "C" fn x_glIsList(name: u32) -> i8 {
    lists().all.contains_key(&name) as i8
}
