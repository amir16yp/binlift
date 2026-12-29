//! NVIDIA's register combiners: up to eight steps that each multiply, add and
//! choose between registers, and a last one that makes the pixel.

use super::assemble::Code;
use super::program::Pixels;
use super::*;
use std::fmt::Write;
use std::rc::Rc;

pub const COMBINERS: u32 = 0x8522;
const PER_STAGE: u32 = 0x8535;
const STAGES: usize = 8;
const RGB: u32 = 0x1907;
const ALPHA: u32 = 0x1906;
const BLUE: u32 = 0x1905;
const DISCARD: u32 = 0x8530;

/// A register, how its numbers are changed, and which parts are read.
type Input = (u32, u32, u32);

/// The outputs of one half of a step.
#[derive(Clone, Copy, PartialEq)]
struct Output {
    /// Where the two products and their sum go.
    to: [u32; 3],
    scale: u32,
    bias: u32,
    dots: [bool; 2],
    choose: bool,
}

#[derive(Clone, PartialEq)]
struct Combiners {
    /// Of the colors and of alpha.
    inputs: [[[Input; 4]; 2]; STAGES],
    outputs: [[Output; 2]; STAGES],
    last: [Input; 7],
    count: usize,
    clamp: bool,
    /// For all steps, then for each.
    constants: [[[f32; 4]; 2]; 1 + STAGES],
}

/// The code of the last draw, with what it was made for.
type Made = (Combiners, [Option<usize>; UNITS], [bool; 2], u32, Rc<Code>, u32);

struct State {
    now: Combiners,
    made: Option<Made>,
}

fn start() -> Combiners {
    let half = |part: u32| [(0x852c, 0x8536, part), (0, 0x8537, part), (0, 0x8536, part), (0, 0x8536, part)];
    let output = Output { to: [DISCARD, DISCARD, 0x852e], scale: 0, bias: 0, dots: [false; 2], choose: false };
    let last = [(0xb60, ALPHA), (0x8532, RGB), (0xb60, RGB), (0, RGB), (0, RGB), (0, RGB), (0x852e, ALPHA)];
    Combiners {
        inputs: [[half(RGB), half(ALPHA)]; STAGES],
        outputs: [[output; 2]; STAGES],
        last: last.map(|(from, part)| (from, 0x8536, part)),
        count: 1,
        clamp: true,
        constants: [[[0.0; 4]; 2]; 1 + STAGES],
    }
}
fn state() -> &'static mut State {
    global!(COMBINED: State = State { now: start(), made: None })
}
pub fn reset() {
    *state() = State { now: start(), made: None };
}
pub fn values(what: u32) -> Option<Vec<f64>> {
    let c = &state().now;
    Some(match what {
        0x852a | 0x852b => c.constants[0][(what - 0x852a) as usize].map(f64::from).to_vec(),
        0x854d => vec![STAGES as f64],
        0x854e => vec![c.count as f64],
        0x854f => vec![c.clamp as u8 as f64],
        _ => return None,
    })
}

// ---- Setting them ----------------------------------------------------------------------

fn parameter(what: u32, v: [f32; 4]) {
    lists::record(move || {
        let c = &mut state().now;
        match what {
            0x852a | 0x852b => c.constants[0][(what - 0x852a) as usize] = v.map(|v| v.clamp(0.0, 1.0)),
            0x854e if (1.0..=STAGES as f32).contains(&v[0]) => c.count = v[0] as usize,
            0x854e => wrong(INVALID_VALUE),
            0x854f => c.clamp = v[0] != 0.0,
            _ => wrong(INVALID_ENUM),
        }
    });
}
//= void glCombinerParameterfNV(i32, float)
#[no_mangle]
pub extern "C" fn x_glCombinerParameterfNV(what: u32, v: f32) {
    parameter(what, [v; 4]);
}
//= void glCombinerParameteriNV(i32, i32)
#[no_mangle]
pub extern "C" fn x_glCombinerParameteriNV(what: u32, v: i32) {
    parameter(what, [v as f32; 4]);
}
fn is_color(what: u32) -> bool {
    matches!(what, 0x852a | 0x852b)
}
//= void glCombinerParameterfvNV(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glCombinerParameterfvNV(what: u32, at: u32) {
    parameter(what, if is_color(what) { floats(at) } else { [read(at); 4] });
}
//= void glCombinerParameterivNV(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glCombinerParameterivNV(what: u32, at: u32) {
    parameter(what, if is_color(what) { forms::parts::<i32, 4>(at) } else { [read::<i32>(at) as f32; 4] });
}

/// The step and half of two names.
fn place(stage: u32, half: u32) -> Option<(usize, usize)> {
    let stage = stage.wrapping_sub(0x8550) as usize;
    match half {
        RGB if stage < STAGES => Some((stage, 0)),
        ALPHA if stage < STAGES => Some((stage, 1)),
        _ => {
            wrong(INVALID_ENUM);
            None
        }
    }
}
/// Whether a register can be read, by the last step or one before.
fn readable(register: u32, last: bool) -> bool {
    match register {
        0 | 0xb60 | 0x852a..=0x852f => true,
        0x84c0..=0x84c7 => ((register - 0x84c0) as usize) < UNITS,
        0x8531 | 0x8532 => last,
        _ => false,
    }
}
//= void glCombinerInputNV(i32, i32, i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glCombinerInputNV(stage: u32, half: u32, variable: u32, from: u32, mapping: u32, part: u32) {
    if later(move || x_glCombinerInputNV(stage, half, variable, from, mapping, part)) {
        return;
    }
    let Some((stage, half)) = place(stage, half) else { return };
    let n = variable.wrapping_sub(0x8523) as usize;
    if n >= 4 || !readable(from, false) || !(0x8536..=0x853d).contains(&mapping) || !matches!(part, RGB | ALPHA | BLUE) {
        return wrong(INVALID_ENUM);
    }
    // Colors have no blue of their own, alpha no colors, and only the last step
    // has the amount of fog.
    if part == [BLUE, RGB][half] || (from == 0xb60 && part == ALPHA) {
        return wrong(INVALID_OPERATION);
    }
    state().now.inputs[stage][half][n] = (from, mapping, part);
}
//= void glCombinerOutputNV(i32, i32, i32, i32, i32, i32, i32, i8, i8, i8)
#[no_mangle]
pub extern "C" fn x_glCombinerOutputNV(
    stage: u32,
    half: u32,
    one: u32,
    two: u32,
    sum: u32,
    scale: u32,
    bias: u32,
    dot_one: u8,
    dot_two: u8,
    choose: u8,
) {
    if later(move || x_glCombinerOutputNV(stage, half, one, two, sum, scale, bias, dot_one, dot_two, choose)) {
        return;
    }
    let Some((stage, half)) = place(stage, half) else { return };
    let to = [one, two, sum];
    let writable = |r: u32| r == DISCARD || (r != 0 && !matches!(r, 0xb60 | 0x852a | 0x852b) && readable(r, false));
    if !to.iter().all(|r| writable(*r)) || !matches!(scale, 0 | 0x853e..=0x8540) || !matches!(bias, 0 | 0x8541) {
        return wrong(INVALID_ENUM);
    }
    let dots = [dot_one != 0, dot_two != 0];
    let twice = (0..3).any(|i| to[i] != DISCARD && to[..i].contains(&to[i]));
    let moved = bias != 0 && matches!(scale, 0x853f | 0x8540);
    if twice || moved || (half == 1 && (dots[0] || dots[1])) {
        return wrong(INVALID_OPERATION);
    }
    state().now.outputs[stage][half] = Output { to, scale, bias, dots, choose: choose != 0 };
}
//= void glFinalCombinerInputNV(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_glFinalCombinerInputNV(variable: u32, from: u32, mapping: u32, part: u32) {
    if later(move || x_glFinalCombinerInputNV(variable, from, mapping, part)) {
        return;
    }
    let n = variable.wrapping_sub(0x8523) as usize;
    if n >= 7 || !readable(from, true) || !matches!(mapping, 0x8536 | 0x8537) || !matches!(part, RGB | ALPHA | BLUE) {
        return wrong(INVALID_ENUM);
    }
    // The two that are made here are for the first four, and have no alpha.
    let made = matches!(from, 0x8531 | 0x8532);
    if (made && (n > 3 || part != RGB)) || (from == 0x8532 && n == 0) || part == if n == 6 { RGB } else { BLUE } {
        return wrong(INVALID_OPERATION);
    }
    state().now.last[n] = (from, mapping, part);
}
//= void glCombinerStageParameterfvNV(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glCombinerStageParameterfvNV(stage: u32, what: u32, at: u32) {
    let v: [f32; 4] = floats(at);
    lists::record(move || match (place(stage, RGB), what) {
        (Some((n, _)), 0x852a | 0x852b) => state().now.constants[1 + n][(what - 0x852a) as usize] = v.map(|v| v.clamp(0.0, 1.0)),
        (Some(_), _) => wrong(INVALID_ENUM),
        _ => {}
    });
}

// ---- Asking for them ------------------------------------------------------------------------

fn part_of(input: Input, what: u32) -> Option<u32> {
    match what {
        0x8542 => Some(input.0),
        0x8543 => Some(input.1),
        0x8544 => Some(input.2),
        _ => {
            wrong(INVALID_ENUM);
            None
        }
    }
}
fn input(stage: u32, half: u32, variable: u32, what: u32) -> Option<u32> {
    let (stage, half) = place(stage, half)?;
    let n = variable.wrapping_sub(0x8523) as usize;
    let Some(found) = state().now.inputs[stage][half].get(n) else {
        wrong(INVALID_ENUM);
        return None;
    };
    part_of(*found, what)
}
fn output(stage: u32, half: u32, what: u32) -> Option<u32> {
    let (stage, half) = place(stage, half)?;
    let o = &state().now.outputs[stage][half];
    Some(match what {
        0x8545 => o.dots[0] as u32,
        0x8546 => o.dots[1] as u32,
        0x8547 => o.choose as u32,
        0x8548 => o.scale,
        0x8549 => o.bias,
        0x854a..=0x854c => o.to[(what - 0x854a) as usize],
        _ => {
            wrong(INVALID_ENUM);
            return None;
        }
    })
}
fn last(variable: u32, what: u32) -> Option<u32> {
    let Some(found) = state().now.last.get(variable.wrapping_sub(0x8523) as usize) else {
        wrong(INVALID_ENUM);
        return None;
    };
    part_of(*found, what)
}
fn give(v: Option<u32>, to: u32, real: bool) {
    match v {
        Some(v) if real => write(to, v as f32),
        Some(v) => write(to, v),
        None => {}
    }
}
//= void glGetCombinerInputParameterfvNV(i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetCombinerInputParameterfvNV(stage: u32, half: u32, variable: u32, what: u32, to: u32) {
    give(input(stage, half, variable, what), to, true);
}
//= void glGetCombinerInputParameterivNV(i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetCombinerInputParameterivNV(stage: u32, half: u32, variable: u32, what: u32, to: u32) {
    give(input(stage, half, variable, what), to, false);
}
//= void glGetCombinerOutputParameterfvNV(i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetCombinerOutputParameterfvNV(stage: u32, half: u32, what: u32, to: u32) {
    give(output(stage, half, what), to, true);
}
//= void glGetCombinerOutputParameterivNV(i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetCombinerOutputParameterivNV(stage: u32, half: u32, what: u32, to: u32) {
    give(output(stage, half, what), to, false);
}
//= void glGetFinalCombinerInputParameterfvNV(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetFinalCombinerInputParameterfvNV(variable: u32, what: u32, to: u32) {
    give(last(variable, what), to, true);
}
//= void glGetFinalCombinerInputParameterivNV(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetFinalCombinerInputParameterivNV(variable: u32, what: u32, to: u32) {
    give(last(variable, what), to, false);
}
//= void glGetCombinerStageParameterfvNV(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetCombinerStageParameterfvNV(stage: u32, what: u32, to: u32) {
    match (place(stage, RGB), what) {
        (Some((n, _)), 0x852a | 0x852b) => write(to, state().now.constants[1 + n][(what - 0x852a) as usize]),
        (Some(_), _) => wrong(INVALID_ENUM),
        _ => {}
    }
}

// ---- As a shader ----------------------------------------------------------------------------------

fn register(name: u32) -> String {
    match name {
        0x852a => "k0".into(),
        0x852b => "k1".into(),
        0xb60 => "mist".into(),
        0x852c => "first".into(),
        0x852d => "second".into(),
        0x852e => "spare0".into(),
        0x852f => "spare1".into(),
        0x84c0..=0x84c7 => format!("texel{}", name - 0x84c0),
        _ => "vec4f(0.0)".into(),
    }
}
fn mapped((from, mapping, part): Input) -> String {
    let v = match (from, part) {
        (0x8531, _) => "product".to_string(),
        (0x8532, _) => "total".into(),
        (_, RGB) => format!("{}.rgb", register(from)),
        (_, ALPHA) => format!("vec3f({}.a)", register(from)),
        _ => format!("vec3f({}.b)", register(from)),
    };
    let least = format!("max({v}, vec3f(0.0))");
    match mapping {
        0x8537 => format!("(1.0 - saturate({v}))"),
        0x8538 => format!("(2.0 * {least} - 1.0)"),
        0x8539 => format!("(1.0 - 2.0 * {least})"),
        0x853a => format!("({least} - 0.5)"),
        0x853b => format!("(0.5 - {least})"),
        0x853c => v,
        0x853d => format!("(-{v})"),
        _ => least,
    }
}

fn code(c: &Combiners, kinds: &[Option<usize>; UNITS], [own, foggy]: [bool; 2], mode: u32) -> Code {
    let mut code = Code::default();
    let mut t = String::new();
    let (first, second) = (code.need(10, 0), code.need(10, 1));
    let _ = writeln!(t, "var first = {first}; var second = vec4f({second}.rgb, 0.0); var oC0 = vec4f(0.0);");
    for (unit, kind) in kinds.iter().enumerate() {
        let value = match *kind {
            None => "vec4f(0.0)".into(),
            Some(kind) => {
                let at = code.need(5, unit as u32);
                // Coordinates are divided by the last, but for cubes.
                code.texel(unit, kind, &if kind == 2 { at } else { format!("({at} / {at}.w)") }, None)
            }
        };
        let _ = writeln!(t, "var texel{unit} = {value};");
    }
    let left = if foggy {
        let far = code.need(11, 0);
        match mode {
            0x2601 => format!("saturate((u.fog.y - {far}.x) / (u.fog.y - u.fog.x))"),
            0x801 => format!("saturate(exp(-pow({far}.x * u.fog.z, 2.0)))"),
            _ => format!("saturate(exp(-{far}.x * u.fog.z))"),
        }
    } else {
        "1.0".into()
    };
    t += "var spare0 = vec4f(0.0, 0.0, 0.0, texel0.a); var spare1 = vec4f(0.0);\n";
    let _ = writeln!(t, "let mist = vec4f(pc.f[{}].rgb, {left});", 2 + 2 * STAGES);
    for n in 0..c.count {
        let from = if own { 2 + 2 * n } else { 0 };
        let _ = writeln!(t, "{{ let k0 = pc.f[{from}]; let k1 = pc.f[{}]; let other = spare0.a >= 0.5;", from + 1);
        // Both halves read before either writes.
        let mut writes = String::new();
        for (half, name) in [(0, "c"), (1, "a")] {
            let o = &c.outputs[n][half];
            for (v, i) in ["a", "b", "c", "d"].into_iter().zip(c.inputs[n][half]) {
                let _ = writeln!(t, "let {name}{v} = {};", mapped(i));
            }
            let times = |x: &str, y: &str, dot: bool| {
                if dot { format!("vec3f(dot({name}{x}, {name}{y}))") } else { format!("{name}{x} * {name}{y}") }
            };
            let _ = writeln!(t, "let {name}0 = {}; let {name}1 = {};", times("a", "b", o.dots[0]), times("c", "d", o.dots[1]));
            let sum = if o.choose { format!("select({name}0, {name}1, other)") } else { format!("{name}0 + {name}1") };
            let _ = writeln!(t, "let {name}2 = {sum};");
            let bias = if o.bias != 0 { " - 0.5" } else { "" };
            let scale = ["1.0", "2.0", "4.0", "0.5"][if o.scale == 0 { 0 } else { o.scale as usize - 0x853d }];
            for (i, to) in o.to.iter().enumerate().filter(|(_, to)| **to != DISCARD) {
                let value = format!("clamp(({name}{i}{bias}) * {scale}, vec3f(-1.0), vec3f(1.0))");
                let _ = if half == 0 {
                    writeln!(writes, "{0} = vec4f({value}, {0}.a);", register(*to))
                } else {
                    writeln!(writes, "{}.a = {value}.x;", register(*to))
                };
            }
        }
        t += &writes;
        t += "}\n";
    }
    let [a, b, cc, d, e, f, g] = c.last.map(mapped);
    let total = "max(spare0.rgb, vec3f(0.0)) + max(second.rgb, vec3f(0.0))";
    let total = if c.clamp { format!("min({total}, vec3f(1.0))") } else { total.into() };
    let _ = writeln!(t, "{{ let k0 = pc.f[0]; let k1 = pc.f[1]; let product = {e} * {f}; let total = {total}; let by = {a};");
    let _ = writeln!(t, "oC0 = vec4f(saturate(by * {b} + (1.0 - by) * {cc} + {d}), {g}.x); }}");
    code.text = t;
    code
}

/// The combiners as a stage for the textures that are on.
pub fn pixels() -> Pixels {
    let s = set();
    let mut kinds = [None; UNITS];
    units().into_iter().for_each(|(unit, kind)| kinds[unit] = Some(kind));
    let flags = [s.on.contains(&PER_STAGE), s.on.contains(&0xb60)];
    let c = state();
    // The numbers of constants do not change the shader.
    let mut plan = c.now.clone();
    plan.constants = [[[0.0; 4]; 2]; 1 + STAGES];
    let mode = if flags[1] { s.fog.0 } else { 0 };
    if !c.made.as_ref().is_some_and(|m| m.0 == plan && m.1 == kinds && m.2 == flags && m.3 == mode) {
        let code = Rc::new(code(&plan, &kinds, flags, mode));
        let shader = program::shader(&code, true);
        c.made = Some((plan, kinds, flags, mode, code, shader));
    }
    let (code, shader) = c.made.as_ref().map(|m| (m.4.clone(), m.5)).unwrap_or_default();
    let mut constants: Vec<[f32; 4]> = c.now.constants.iter().flatten().copied().collect();
    constants.push([16, 8, 0, 24].map(|shift| (s.fog.4 >> shift & 255) as f32 / 255.0));
    Pixels { code, constants, shader }
}
