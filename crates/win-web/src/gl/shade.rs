//! ATI's fragment shaders: one or two passes that each read textures or
//! coordinates into six registers and then work on these.

use super::assemble::Code;
use super::program::Pixels;
use super::*;
use std::fmt::Write;
use std::rc::Rc;

pub const SHADER: u32 = 0x8920;
const REGISTERS: u32 = 6;
const CONSTANTS: u32 = 8;

/// A register or constant, which part of it is read, and how it is changed.
type Argument = [u32; 3];

#[derive(Clone)]
enum Step {
    /// Into a register from coordinates or another, by a swizzle, and whether a
    /// texture is read there.
    Read { to: u32, from: u32, swizzle: u32, sampled: bool },
    /// For the colors or for alpha: the operation, where to, which parts and how
    /// the result is changed.
    Work { alpha: bool, op: u32, to: u32, mask: u32, change: u32, from: Vec<Argument> },
}

#[derive(Default)]
struct Shader {
    steps: Vec<Step>,
    /// Constants that are its own.
    constants: BTreeMap<u32, [f32; 4]>,
    /// The textures that it was last used with, and what was made for them.
    made: Option<([Option<usize>; UNITS], Rc<Code>, u32)>,
}

#[derive(Default)]
struct Shaders {
    all: BTreeMap<u32, Shader>,
    bound: u32,
    /// The one that is being made.
    building: Option<Shader>,
    constants: [[f32; 4]; CONSTANTS as usize],
}

fn state() -> &'static mut Shaders {
    global!(SHADERS: Shaders = Shaders::default())
}
pub fn reset() {
    *state() = Shaders::default();
}

//= i32 glGenFragmentShadersATI(i32)
#[no_mangle]
pub extern "C" fn x_glGenFragmentShadersATI(count: u32) -> i32 {
    let s = state();
    if count == 0 {
        wrong(INVALID_VALUE);
        return 0;
    }
    if s.building.is_some() {
        wrong(INVALID_OPERATION);
        return 0;
    }
    let mut first = 1;
    for name in s.all.keys().filter(|n| **n != 0) {
        if name - first >= count {
            break;
        }
        first = name + 1;
    }
    (first..first + count).for_each(|n| {
        s.all.insert(n, Shader::default());
    });
    first as i32
}
//= void glBindFragmentShaderATI(i32)
#[no_mangle]
pub extern "C" fn x_glBindFragmentShaderATI(name: u32) {
    if later(move || x_glBindFragmentShaderATI(name)) {
        return;
    }
    let s = state();
    if s.building.is_some() {
        return wrong(INVALID_OPERATION);
    }
    s.bound = name;
    s.all.entry(name).or_default();
}
//= void glDeleteFragmentShaderATI(i32)
#[no_mangle]
pub extern "C" fn x_glDeleteFragmentShaderATI(name: u32) {
    let s = state();
    if s.building.is_some() {
        return wrong(INVALID_OPERATION);
    }
    if name != 0 {
        s.all.remove(&name);
        if s.bound == name {
            s.bound = 0;
        }
    }
}
//= void glBeginFragmentShaderATI()
#[no_mangle]
pub extern "C" fn x_glBeginFragmentShaderATI() {
    let s = state();
    if s.building.is_some() {
        return wrong(INVALID_OPERATION);
    }
    s.building = Some(Shader::default());
}
//= void glEndFragmentShaderATI()
#[no_mangle]
pub extern "C" fn x_glEndFragmentShaderATI() {
    let s = state();
    let Some(shader) = s.building.take() else { return wrong(INVALID_OPERATION) };
    s.all.insert(s.bound, shader);
}

/// Add a step to the shader that is being made.
fn step(step: Step) {
    match &mut state().building {
        Some(s) => s.steps.push(step),
        None => wrong(INVALID_OPERATION),
    }
}
fn read_into(to: u32, from: u32, swizzle: u32, sampled: bool) {
    let to = to.wrapping_sub(0x8921);
    let coordinates = (from.wrapping_sub(0x84c0) as usize) < UNITS;
    let register = from.wrapping_sub(0x8921) < REGISTERS;
    if to >= REGISTERS || !(coordinates || register) || !(0x8976..=0x8979).contains(&swizzle) {
        return wrong(INVALID_ENUM);
    }
    // Registers have three parts for this, and only a second pass has them.
    let worked = state().building.as_ref().is_some_and(|s| s.steps.iter().any(|s| matches!(s, Step::Work { .. })));
    if register && (!worked || matches!(swizzle, 0x8977 | 0x8979)) {
        return wrong(INVALID_OPERATION);
    }
    step(Step::Read { to, from, swizzle, sampled });
}
//= void glPassTexCoordATI(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glPassTexCoordATI(to: u32, from: u32, swizzle: u32) {
    read_into(to, from, swizzle, false);
}
//= void glSampleMapATI(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glSampleMapATI(to: u32, from: u32, swizzle: u32) {
    read_into(to, from, swizzle, true);
}

fn work(alpha: bool, op: u32, to: u32, mask: u32, change: u32, from: &[Argument]) {
    let to = to.wrapping_sub(0x8921);
    let known = |a: &Argument| matches!(a[0], 0 | 1 | 0x8921..=0x8926 | 0x8941..=0x8948 | 0x8577 | 0x896d) && matches!(a[1], 0 | 0x1903..=0x1906);
    let count = match op {
        0x8961 => 1,
        0x8963..=0x8967 => 2,
        0x8968..=0x896c => 3,
        _ => 0,
    };
    if to >= REGISTERS || !from.iter().all(known) || count == 0 {
        return wrong(INVALID_ENUM);
    }
    if count != from.len() {
        return wrong(INVALID_OPERATION);
    }
    let mask = if mask == 0 { 7 } else { mask };
    step(Step::Work { alpha, op, to, mask, change, from: from.to_vec() });
}
//= void glColorFragmentOp1ATI(i32, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glColorFragmentOp1ATI(op: u32, to: u32, mask: u32, change: u32, a: u32, a1: u32, a2: u32) {
    work(false, op, to, mask, change, &[[a, a1, a2]]);
}
//= void glColorFragmentOp2ATI(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glColorFragmentOp2ATI(
    op: u32,
    to: u32,
    mask: u32,
    change: u32,
    a: u32,
    a1: u32,
    a2: u32,
    b: u32,
    b1: u32,
    b2: u32,
) {
    work(false, op, to, mask, change, &[[a, a1, a2], [b, b1, b2]]);
}
//= void glColorFragmentOp3ATI(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glColorFragmentOp3ATI(
    op: u32,
    to: u32,
    mask: u32,
    change: u32,
    a: u32,
    a1: u32,
    a2: u32,
    b: u32,
    b1: u32,
    b2: u32,
    c: u32,
    c1: u32,
    c2: u32,
) {
    work(false, op, to, mask, change, &[[a, a1, a2], [b, b1, b2], [c, c1, c2]]);
}
//= void glAlphaFragmentOp1ATI(i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glAlphaFragmentOp1ATI(op: u32, to: u32, change: u32, a: u32, a1: u32, a2: u32) {
    work(true, op, to, 8, change, &[[a, a1, a2]]);
}
//= void glAlphaFragmentOp2ATI(i32, i32, i32, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glAlphaFragmentOp2ATI(op: u32, to: u32, change: u32, a: u32, a1: u32, a2: u32, b: u32, b1: u32, b2: u32) {
    work(true, op, to, 8, change, &[[a, a1, a2], [b, b1, b2]]);
}
//= void glAlphaFragmentOp3ATI(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glAlphaFragmentOp3ATI(
    op: u32,
    to: u32,
    change: u32,
    a: u32,
    a1: u32,
    a2: u32,
    b: u32,
    b1: u32,
    b2: u32,
    c: u32,
    c1: u32,
    c2: u32,
) {
    work(true, op, to, 8, change, &[[a, a1, a2], [b, b1, b2], [c, c1, c2]]);
}
//= void glSetFragmentShaderConstantATI(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glSetFragmentShaderConstantATI(to: u32, at: u32) {
    let (n, v) = (to.wrapping_sub(0x8941), floats::<4>(at));
    if n >= CONSTANTS {
        return wrong(INVALID_ENUM);
    }
    if let Some(s) = &mut state().building {
        // One that is set inside of a shader is always its.
        s.constants.insert(n, v);
        return;
    }
    lists::record(move || state().constants[n as usize] = v);
}

// ---- As WGSL ---------------------------------------------------------------------------------

/// An argument as four numbers, of which operations on alpha use the last.
fn argument([from, part, change]: Argument, alpha: bool) -> String {
    let v = match from {
        0 => "vec4f(0.0)".into(),
        1 => "vec4f(1.0)".into(),
        0x8921..=0x8926 => format!("r{}", from - 0x8921),
        0x8941..=0x8948 => format!("pc.f[{}]", from - 0x8941),
        0x8577 => "first".into(),
        _ => "second".to_string(),
    };
    let mut v = match part {
        0x1903..=0x1906 => format!("{v}.{}", ["xxxx", "yyyy", "zzzz", "wwww"][part as usize - 0x1903]),
        _ if alpha => format!("{v}.wwww"),
        _ => v,
    };
    if change & 2 != 0 {
        v = format!("(1.0 - {v})");
    }
    if change & 8 != 0 {
        v = format!("({v} - 0.5)");
    }
    if change & 1 != 0 {
        v = format!("({v} * 2.0)");
    }
    if change & 4 != 0 {
        v = format!("(-{v})");
    }
    v
}

fn worked(op: u32, alpha: bool, change: u32, from: &[Argument]) -> String {
    // Dots are of colors for both.
    let dots = matches!(op, 0x8966 | 0x8967 | 0x896c);
    let a: Vec<String> = from.iter().map(|a| argument(*a, alpha && !dots)).collect();
    let v = match (op, &a[..]) {
        (0x8963, [a, b]) => format!("{a} + {b}"),
        (0x8964, [a, b]) => format!("{a} * {b}"),
        (0x8965, [a, b]) => format!("{a} - {b}"),
        (0x8966, [a, b]) => format!("vec4f(dot({a}.xyz, {b}.xyz))"),
        (0x8967, [a, b]) => format!("vec4f(dot({a}, {b}))"),
        (0x8968, [a, b, c]) => format!("{a} * {b} + {c}"),
        (0x8969, [a, b, c]) => format!("mix({c}, {b}, {a})"),
        (0x896a, [a, b, c]) => format!("select({b}, {a}, {c} > vec4f(0.5))"),
        (0x896b, [a, b, c]) => format!("select({b}, {a}, {c} >= vec4f(0.0))"),
        (0x896c, [a, b, c]) => format!("vec4f(dot({a}.xy, {b}.xy) + {c}.z)"),
        _ => a[0].clone(),
    };
    let scale = [(1, "2.0"), (2, "4.0"), (4, "8.0"), (8, "0.5"), (16, "0.25"), (32, "0.125")].iter().find(|s| change & s.0 != 0);
    let v = scale.map_or(v.clone(), |s| format!("({v}) * {}", s.1));
    // The hardware has numbers up to 8.
    if change & 64 != 0 { format!("saturate({v})") } else { format!("clamp({v}, vec4f(-8.0), vec4f(8.0))") }
}

fn code(steps: &[Step], kinds: &[Option<usize>; UNITS]) -> Code {
    let mut code = Code { sum: true, ..Code::default() };
    let (first, second) = (code.need(10, 0), code.need(10, 1));
    let mut t = format!("let first = {first}; let second = vec4f({second}.rgb, 0.0); var oC0 = vec4f(0.0);\n");
    (0..REGISTERS).for_each(|n| t += &format!("var r{n} = vec4f(0.0); "));
    let mut i = 0;
    while i < steps.len() {
        // What comes together reads its registers before any writes.
        let last = match &steps[i] {
            Step::Read { .. } => steps[i..].iter().position(|s| !matches!(s, Step::Read { .. })).map_or(steps.len(), |n| i + n),
            Step::Work { alpha: false, .. } if matches!(steps.get(i + 1), Some(Step::Work { alpha: true, .. })) => i + 2,
            Step::Work { .. } => i + 1,
        };
        t += "\n{";
        let mut writes = String::new();
        for (k, step) in steps[i..last].iter().enumerate() {
            match step {
                Step::Read { to, from, swizzle, sampled } => {
                    let at = match from {
                        0x84c0..=0x84c7 => code.need(5, from - 0x84c0),
                        _ => format!("r{}", from - 0x8921),
                    };
                    let at = match swizzle {
                        0x8976 => format!("vec4f({at}.xyz, 1.0)"),
                        0x8977 => format!("vec4f({at}.xyw, 1.0)"),
                        0x8978 => format!("vec4f({at}.xy / {at}.z, 1.0 / {at}.z, 1.0)"),
                        _ => format!("vec4f({at}.xy / {at}.w, 1.0 / {at}.w, 1.0)"),
                    };
                    let value = match (sampled, kinds[*to as usize]) {
                        (false, _) => at,
                        (true, Some(kind)) => code.texel(*to as usize, kind, &at, None),
                        (true, None) => "vec4f(0.0, 0.0, 0.0, 1.0)".into(),
                    };
                    let _ = write!(t, " let n{k} = {value};");
                    let _ = write!(writes, " r{to} = n{k};");
                }
                Step::Work { alpha, op, to, mask, change, from } => {
                    let _ = write!(t, " let n{k} = {};", worked(*op, *alpha, *change, from));
                    for (_, part) in ["x", "y", "z", "w"].iter().enumerate().filter(|(bit, _)| mask >> bit & 1 != 0) {
                        let _ = write!(writes, " r{to}.{part} = n{k}.{part};");
                    }
                }
            }
        }
        t += &writes;
        t += " }";
        i = last;
    }
    code.text = t + "\noC0 = saturate(r0);\n";
    code
}

/// The shader that is bound, for the textures that are on.
pub fn pixels() -> Option<Pixels> {
    let s = state();
    let shader = s.all.get_mut(&s.bound)?;
    let mut kinds = [None; UNITS];
    for (unit, kind) in kinds.iter_mut().enumerate() {
        // One that is bound counts though its unit is off.
        *kind = [2, 3, 1, 0].into_iter().find(|&k| texture_of(unit, k).is_some());
    }
    units().into_iter().for_each(|(unit, kind)| kinds[unit] = Some(kind));
    if shader.made.as_ref().is_none_or(|m| m.0 != kinds) {
        let code = Rc::new(code(&shader.steps, &kinds));
        let id = program::shader(&code, true);
        shader.made = Some((kinds, code, id));
    }
    let (_, code, id) = shader.made.as_ref()?;
    let constants = (0..CONSTANTS).map(|n| shader.constants.get(&n).copied().unwrap_or(s.constants[n as usize])).collect();
    Some(Pixels { code: code.clone(), constants, shader: *id })
}
