//! The shaders of OpenGL 2.0: objects for shaders and programs, and uniforms.
//! `glsl` turns what is linked into WGSL, which is drawn with as the programs
//! of `program.rs` are.

use super::assemble::{Code, Matrix as Which, Slot};
use super::glsl::{self, Type};
use super::*;
use std::rc::Rc;

#[derive(Default)]
struct Shader {
    fragment: bool,
    source: Vec<u8>,
    compiled: bool,
    log: String,
    /// It goes when no program has it.
    deleted: bool,
}

/// What a link has made, and what was set of it since.
struct Linked {
    of: glsl::Linked,
    /// The numbers of each uniform, one after another.
    /// Of doubles, which hold every float and every whole number of 32 bits.
    values: Vec<Vec<f64>>,
    /// The stages with their samplers' units filled in.
    codes: [Option<Rc<Code>>; 2],
    captured: Option<Rc<Captured>>,
}

/// What transform feedback draws with.
pub struct Captured {
    pub registers: Vec<Register>,
    /// For floating numbers, and for whole ones.
    pub pixel: [Code; 2],
    pub separate: bool,
}
pub struct Register {
    pub code: Code,
    pub varying: usize,
    pub parts: u32,
    pub whole: u8,
}
pub fn captured() -> Option<Rc<Captured>> {
    used()?.captured.clone()
}

#[derive(Default)]
struct Program {
    attached: Vec<u32>,
    /// Places that were asked for attributes, which the next link gives.
    bound: Vec<(String, u32)>,
    /// Likewise for what fragments give.
    colors: Vec<(String, u32)>,
    /// The varyings to keep of vertices, and whether each has its own buffer.
    kept: (Vec<String>, bool),
    linked: Option<Linked>,
    status: bool,
    validated: bool,
    log: String,
    deleted: bool,
}

#[derive(Default)]
struct Objects {
    shaders: BTreeMap<u32, Shader>,
    programs: BTreeMap<u32, Program>,
    next: u32,
    used: u32,
}

fn state() -> &'static mut Objects {
    global!(OBJECTS: Objects = Objects::default())
}
pub fn reset() {
    *state() = Objects::default();
}

// ---- For drawing ----------------------------------------------------------------------------

fn used() -> Option<&'static mut Linked> {
    let s = state();
    s.programs.get_mut(&s.used)?.linked.as_mut()
}
/// Whether a program of these is in use.
pub fn on() -> bool {
    state().used != 0
}
pub fn vertex_code() -> Option<Rc<Code>> {
    used()?.codes[0].clone()
}
pub fn pixel_code() -> Option<Rc<Code>> {
    used()?.codes[1].clone()
}

/// The registers of a stage, as its uniforms and the built-in state are now.
pub fn constants(stage: usize) -> Vec<[f32; 4]> {
    let Some(l) = used() else { return Vec::new() };
    let Some(s) = &l.of.stages[stage] else { return Vec::new() };
    let mut out = vec![[0.0; 4]; s.registers as usize];
    for (leaf, values) in l.of.uniforms.iter().zip(&l.values) {
        let Some(first) = leaf.at[stage] else { continue };
        if matches!(leaf.of, Type::Sampler(..)) {
            continue;
        }
        let (columns, rows) = shape_of(&leaf.of);
        let mut inner = &leaf.of;
        if let Type::Vector(s, _) = inner {
            inner = s;
        }
        let whole = matches!(inner, Type::Int | Type::UInt);
        for (register, part) in out.iter_mut().skip(first as usize).take(columns * leaf.len.max(1) as usize).zip(values.chunks(rows)) {
            for (to, &v) in register.iter_mut().zip(part) {
                *to = if whole { f32::from_bits(v as i64 as u32) } else { v as f32 };
            }
        }
    }
    if on_capability(0xb57) {
        settle();
    }
    for wanted in l.of.state.iter().filter(|s| s.stage == stage) {
        let (columns, _) = shape_of(&wanted.of);
        for c in 0..columns {
            if let Some(register) = out.get_mut(wanted.register as usize + c) {
                *register = built_in(&wanted.name, c);
            }
        }
    }
    out
}

fn on_capability(what: u32) -> bool {
    set().on.contains(&what)
}

/// One register of the built-in state, by its name in GLSL.
fn built_in(name: &str, column: usize) -> [f32; 4] {
    let s = set();
    let (name, member) = name.split_once('.').unwrap_or((name, ""));
    let (name, n) = match name.split_once('[') {
        Some((name, n)) => (name, n.trim_end_matches(']').parse().unwrap_or(0usize)),
        None => (name, 0),
    };
    let one = |v: f32| [v, 0.0, 0.0, 0.0];
    let of = |slot: Slot| program::constant(&slot, false, None);
    let member_of = |all: &[&str]| all.iter().position(|m| *m == member).unwrap_or(0);
    if let Some(rest) = name.strip_prefix("gl_").and_then(|n| n.split_once("Matrix")) {
        let which = match rest.0 {
            "ModelView" => Which::Model,
            "Projection" => Which::Projection,
            "ModelViewProjection" => Which::Both,
            "Texture" => Which::Texture(n.min(UNITS - 1)),
            // `gl_NormalMatrix`: the model's, inverted and turned.
            _ => return of(Slot::Row(Which::Model, true, false, column)),
        };
        let (inverted, turned) = (rest.1.starts_with("Inverse"), rest.1.ends_with("Transpose"));
        // A column is a row of the matrix turned.
        return of(Slot::Row(which, inverted, !turned, column));
    }
    match name {
        "gl_NormalScale" => one(1.0),
        "gl_ClipPlane" => s.planes[n.min(5)],
        "gl_TextureEnvColor" => of(Slot::Combined(n.min(UNITS - 1))),
        "gl_LightSource" => {
            let n = n.min(LIGHTS - 1);
            let l = &s.lights[n];
            match member {
                "ambient" => l.ambient,
                "diffuse" => l.diffuse,
                "specular" => l.specular,
                "position" => l.position,
                "halfVector" => of(Slot::Light(n, 6)),
                "spotDirection" => [l.aim[0], l.aim[1], l.aim[2], 0.0],
                "spotExponent" => one(l.exponent),
                "spotCutoff" => one(l.cutoff),
                "spotCosCutoff" => one(l.cutoff.to_radians().cos()),
                _ => one(l.fade[member_of(&["constantAttenuation", "linearAttenuation", "quadraticAttenuation"])]),
            }
        }
        "gl_FrontMaterial" | "gl_BackMaterial" => {
            let side = (name == "gl_BackMaterial") as usize;
            match member {
                "diffuse" => of(Slot::Material(side, 0)),
                "ambient" => of(Slot::Material(side, 1)),
                "specular" => of(Slot::Material(side, 2)),
                "emission" => of(Slot::Material(side, 3)),
                _ => of(Slot::Material(side, 4)),
            }
        }
        "gl_LightModel" => of(Slot::Ambient),
        "gl_FrontLightModelProduct" => of(Slot::Scene(0)),
        "gl_BackLightModelProduct" => of(Slot::Scene(1)),
        "gl_FrontLightProduct" | "gl_BackLightProduct" => {
            let side = (name == "gl_BackLightProduct") as usize;
            of(Slot::Product(n.min(LIGHTS - 1), side, member_of(&["ambient", "diffuse", "specular"])))
        }
        "gl_Fog" => match member {
            "color" => of(Slot::FogColor),
            _ => one(of(Slot::Fog)[member_of(&["density", "start", "end", "scale"])]),
        },
        "gl_Point" => one(match member {
            "size" => s.point,
            "sizeMin" => s.point_range.0,
            "sizeMax" => s.point_range.1,
            "fadeThresholdSize" => s.point_fade,
            "distanceConstantAttenuation" => s.attenuation[0],
            "distanceLinearAttenuation" => s.attenuation[1],
            _ => s.attenuation[2],
        }),
        "gl_DepthRange" => one(of(Slot::Range)[member_of(&["near", "far", "diff"])]),
        _ => [0.0; 4],
    }
}

/// The columns and rows of a number, vector or matrix.
fn shape_of(of: &Type) -> (usize, usize) {
    match of {
        Type::Vector(_, n) => (1, *n as usize),
        Type::Matrix(c, r) => (*c as usize, *r as usize),
        _ => (1, 1),
    }
}

fn captures(of: &glsl::Linked, units: &[u32], separate: bool) -> Captured {
    let registers = of.captures.iter().map(|(s, varying, parts, whole)| {
        let (text, samples) = glsl::bind(s, units);
        let code = Code { text, attributes: s.attributes.clone(), whole: s.whole, samples: sampled(&samples), ..Default::default() };
        Register { code, varying: *varying, parts: *parts, whole: *whole }
    });
    Captured { registers: registers.collect(), pixel: [kept_by("in.s12_9", 12), kept_by("bitcast<vec4f>(in.s16_9)", 16)], separate }
}

/// The stage for pixels that keeps one register of a vertex.
fn kept_by(value: &str, usage: u32) -> Code {
    let text = format!("//@body\nvar oC0 = {value};\nvar oC1 = vec4f(0.0);\nvar oC2 = vec4f(0.0);\nvar oC3 = vec4f(0.0);\nvar oC4 = vec4f(0.0);\nvar oC5 = vec4f(0.0);\nvar oC6 = vec4f(0.0);\nvar oC7 = vec4f(0.0);\nvar oDepth = vec4f(0.0);\n");
    Code { text, needs: vec![(usage, 9)], ..Default::default() }
}

/// The unit of each sampler of a stage.
fn units(l: &Linked, stage: usize) -> Vec<u32> {
    let mut units = vec![0u32; l.of.stages[stage].as_ref().map_or(0, |s| s.samplers.len())];
    for (leaf, values) in l.of.uniforms.iter().zip(&l.values) {
        if let (Type::Sampler(..), Some(first)) = (&leaf.of, leaf.at[stage]) {
            units.iter_mut().skip(first as usize).zip(values).for_each(|(u, v)| *u = (*v as u32).min(UNITS as u32 - 1));
        }
    }
    units
}
/// What is read, as `Code` has it.
fn sampled(samples: &[(u32, u32, &str)]) -> Vec<(usize, usize, u8)> {
    let how = |how: &str| ["", "b", "l", "g", "u", "i"].iter().position(|h| *h == how).unwrap_or(0) as u8;
    samples.iter().map(|&(unit, kind, h)| (unit as usize, kind as usize, how(h))).collect()
}

/// Fill in the units that the samplers have now.
fn build(l: &mut Linked) {
    for stage in 0..2 {
        let Some(s) = &l.of.stages[stage] else { continue };
        let (text, samples) = glsl::bind(s, &units(l, stage));
        let mut attributes = s.attributes.clone();
        if stage == 0 && attributes.is_empty() {
            // A vertex is something.
            attributes.push(0);
        }
        l.codes[stage] = Some(Rc::new(Code {
            text,
            attributes,
            needs: s.needs.clone(),
            samples: sampled(&samples),
            depth: s.depth,
            colors: if stage == 1 { 127 } else { 0 },
            ..Default::default()
        }));
    }
}

// ---- Shaders and programs -------------------------------------------------------------------

fn fresh() -> u32 {
    let s = state();
    s.next += 1;
    s.next
}
fn shader(name: u32) -> Option<&'static mut Shader> {
    let s = state();
    if let Some(found) = s.shaders.get_mut(&name) {
        return Some(found);
    }
    wrong(if s.programs.contains_key(&name) { INVALID_OPERATION } else { INVALID_VALUE });
    None
}
fn program_of(name: u32) -> Option<&'static mut Program> {
    let s = state();
    if let Some(found) = s.programs.get_mut(&name) {
        return Some(found);
    }
    wrong(if s.shaders.contains_key(&name) { INVALID_OPERATION } else { INVALID_VALUE });
    None
}
/// Remove what was deleted and is not held any more.
fn sweep() {
    let s = state();
    let used = s.used;
    s.programs.retain(|name, p| !p.deleted || *name == used);
    let Objects { shaders, programs, .. } = s;
    shaders.retain(|name, sh| !sh.deleted || programs.values().any(|p| p.attached.contains(name)));
}

//= i32 glCreateShader(i32)
//= i32 glCreateShaderObjectARB(i32) = x_glCreateShader
#[no_mangle]
pub extern "C" fn x_glCreateShader(kind: u32) -> u32 {
    let fragment = match kind {
        0x8b31 => false,
        0x8b30 => true,
        _ => {
            wrong(INVALID_ENUM);
            return 0;
        }
    };
    let name = fresh();
    state().shaders.insert(name, Shader { fragment, ..Default::default() });
    name
}
//= i32 glCreateProgram()
//= i32 glCreateProgramObjectARB() = x_glCreateProgram
#[no_mangle]
pub extern "C" fn x_glCreateProgram() -> u32 {
    let name = fresh();
    state().programs.insert(name, Program::default());
    name
}
//= void glDeleteShader(i32)
#[no_mangle]
pub extern "C" fn x_glDeleteShader(name: u32) {
    if name == 0 {
        return;
    }
    if let Some(s) = shader(name) {
        s.deleted = true;
        sweep();
    }
}
//= void glDeleteProgram(i32)
#[no_mangle]
pub extern "C" fn x_glDeleteProgram(name: u32) {
    if name == 0 {
        return;
    }
    if let Some(p) = program_of(name) {
        p.deleted = true;
        sweep();
    }
}
//= void glDeleteObjectARB(i32)
#[no_mangle]
pub extern "C" fn x_glDeleteObjectARB(name: u32) {
    if state().shaders.contains_key(&name) {
        x_glDeleteShader(name);
    } else {
        x_glDeleteProgram(name);
    }
}
//= i8 glIsShader(i32)
#[no_mangle]
pub extern "C" fn x_glIsShader(name: u32) -> i8 {
    state().shaders.contains_key(&name) as i8
}
//= i8 glIsProgram(i32)
#[no_mangle]
pub extern "C" fn x_glIsProgram(name: u32) -> i8 {
    state().programs.contains_key(&name) as i8
}
//= void glShaderSource(i32, i32, ptr, ptr)
//= void glShaderSourceARB(i32, i32, ptr, ptr) = x_glShaderSource
#[no_mangle]
pub extern "C" fn x_glShaderSource(name: u32, count: i32, strings: u32, lengths: u32) {
    let Some(s) = shader(name) else { return };
    if count < 0 {
        return wrong(INVALID_VALUE);
    }
    s.source.clear();
    for i in 0..count as u32 {
        let at: u32 = read(strings + 4 * i);
        // A length of less than nothing is up to the zero.
        match if lengths == 0 { -1 } else { read::<i32>(lengths + 4 * i) } {
            n if n < 0 => s.source.extend_from_slice(cstr(at)),
            n => s.source.extend_from_slice(bytes(at, n as u32)),
        }
    }
}
//= void glCompileShader(i32)
//= void glCompileShaderARB(i32) = x_glCompileShader
#[no_mangle]
pub extern "C" fn x_glCompileShader(name: u32) {
    let Some(s) = shader(name) else { return };
    let made = glsl::check(&String::from_utf8_lossy(&s.source), s.fragment);
    s.compiled = made.is_ok();
    s.log = made.err().map(|e| format!("ERROR: {e}\n")).unwrap_or_default();
    if !s.compiled {
        host::log(&format!("binlift: a shader of OpenGL's is wrong: {}", s.log.trim_end()));
    }
}
//= void glAttachShader(i32, i32)
//= void glAttachObjectARB(i32, i32) = x_glAttachShader
#[no_mangle]
pub extern "C" fn x_glAttachShader(program: u32, which: u32) {
    let (Some(p), Some(_)) = (program_of(program), shader(which)) else { return };
    if p.attached.contains(&which) {
        return wrong(INVALID_OPERATION);
    }
    p.attached.push(which);
}
//= void glDetachShader(i32, i32)
//= void glDetachObjectARB(i32, i32) = x_glDetachShader
#[no_mangle]
pub extern "C" fn x_glDetachShader(program: u32, which: u32) {
    let Some(p) = program_of(program) else { return };
    match p.attached.iter().position(|s| *s == which) {
        Some(at) => {
            p.attached.remove(at);
            sweep();
        }
        None => wrong(INVALID_OPERATION),
    }
}
//= void glBindAttribLocation(i32, i32, ptr)
//= void glBindAttribLocationARB(i32, i32, ptr) = x_glBindAttribLocation
#[no_mangle]
pub extern "C" fn x_glBindAttribLocation(program: u32, at: u32, name: u32) {
    let Some(p) = program_of(program) else { return };
    if at >= 16 {
        return wrong(INVALID_VALUE);
    }
    let name = String::from_utf8_lossy(cstr(name)).into_owned();
    if name.starts_with("gl_") {
        return wrong(INVALID_OPERATION);
    }
    p.bound.retain(|b| b.0 != name);
    p.bound.push((name, at));
}

fn link(p: &Program) -> Result<Linked, String> {
    let mut sources: [Option<String>; 2] = [None, None];
    for name in &p.attached {
        let s = state().shaders.get(name).ok_or("a shader is gone")?;
        if !s.compiled {
            return Err("a shader is not compiled".into());
        }
        let all = sources[s.fragment as usize].get_or_insert_with(String::new);
        all.push_str(&String::from_utf8_lossy(&s.source));
        all.push('\n');
    }
    if sources.iter().all(Option::is_none) {
        return Err("no shader is attached".into());
    }
    let of = glsl::link(sources[0].as_deref(), sources[1].as_deref(), &p.bound, &p.colors, &p.kept.0)?;
    let values = of.uniforms.iter().map(|u| {
        let (c, r) = shape_of(&u.of);
        vec![0.0; c * r * u.len.max(1) as usize]
    });
    let mut linked = Linked { values: values.collect(), of, codes: [None, None], captured: None };
    build(&mut linked);
    if !linked.of.captures.is_empty() {
        linked.captured = Some(Rc::new(captures(&linked.of, &units(&linked, 0), p.kept.1)));
    }
    Ok(linked)
}

//= void glLinkProgram(i32)
//= void glLinkProgramARB(i32) = x_glLinkProgram
#[no_mangle]
pub extern "C" fn x_glLinkProgram(name: u32) {
    let Some(p) = program_of(name) else { return };
    match link(p) {
        Ok(linked) => (p.linked, p.status, p.log) = (Some(linked), true, String::new()),
        Err(e) => {
            // One that is in use stays as it was linked before.
            p.status = false;
            p.log = format!("ERROR: {e}\n");
            if state().used != name {
                p.linked = None;
            }
            host::log(&format!("binlift: a program of GLSL does not link: {e}"));
        }
    }
}
//= void glUseProgram(i32)
//= void glUseProgramObjectARB(i32) = x_glUseProgram
#[no_mangle]
pub extern "C" fn x_glUseProgram(name: u32) {
    if later(move || x_glUseProgram(name)) {
        return;
    }
    if name != 0 {
        let Some(p) = program_of(name) else { return };
        if !p.status {
            return wrong(INVALID_OPERATION);
        }
    }
    state().used = name;
    sweep();
}
//= void glValidateProgram(i32)
//= void glValidateProgramARB(i32) = x_glValidateProgram
#[no_mangle]
pub extern "C" fn x_glValidateProgram(name: u32) {
    if let Some(p) = program_of(name) {
        p.validated = p.status;
    }
}
//= i32 glGetHandleARB(i32)
#[no_mangle]
pub extern "C" fn x_glGetHandleARB(what: u32) -> u32 {
    if what != 0x8b40 {
        wrong(INVALID_ENUM);
        return 0;
    }
    state().used
}

// ---- What is asked --------------------------------------------------------------------------

/// A name as GL says it, with the brackets of an array.
fn full(leaf: &glsl::Leaf) -> String {
    if leaf.len == 0 { leaf.name.clone() } else { format!("{}[0]", leaf.name) }
}
fn type_name(of: &Type) -> u32 {
    let base = |t: &Type| match t {
        Type::Int => 1,
        Type::Bool => 2,
        Type::UInt => 3,
        _ => 0,
    };
    match of {
        Type::Float => 0x1406,
        Type::Int => 0x1404,
        Type::UInt => 0x1405,
        Type::Bool => 0x8b56,
        Type::Vector(s, n) => [0x8b50, 0x8b53, 0x8b57, 0x8dc6][base(s)] + n - 2,
        Type::Matrix(c, r) if c == r => 0x8b5a + c - 2,
        Type::Matrix(c, r) => 0x8b65 + (c - 2) * 2 + (r - 2) - (r > c) as u32,
        Type::Sampler(kind, false) => match (*kind & 7, *kind >> 3) {
            (k, 0) => [0x8b5d, 0x8b5e, 0x8b60, 0x8b5f, 0x8dc1, 0x8dc0][k as usize],
            (k, class) => [0x8dc9, 0x8dca, 0x8dcc, 0x8dcb, 0x8dcf, 0x8dce][k as usize] + if class == 2 { 8 } else { 0 },
        },
        Type::Sampler(4, true) => 0x8dc4,
        Type::Sampler(kind, true) => 0x8b61 + kind,
        _ => 0,
    }
}

fn shader_value(s: &Shader, what: u32) -> Option<i32> {
    Some(match what {
        0x8b4f => if s.fragment { 0x8b30 } else { 0x8b31 },
        0x8b4e => 0x8b48,
        0x8b80 => s.deleted as i32,
        0x8b81 => s.compiled as i32,
        0x8b84 => if s.log.is_empty() { 0 } else { s.log.len() as i32 + 1 },
        0x8b88 => if s.source.is_empty() { 0 } else { s.source.len() as i32 + 1 },
        _ => return None,
    })
}
fn program_value(p: &Program, what: u32) -> Option<i32> {
    let uniforms = p.linked.as_ref().map(|l| &l.of.uniforms[..]).unwrap_or_default();
    let attributes = p.linked.as_ref().map(|l| &l.of.attributes[..]).unwrap_or_default();
    Some(match what {
        0x8b4e => 0x8b40,
        0x8b80 => p.deleted as i32,
        0x8b82 => p.status as i32,
        0x8b83 => p.validated as i32,
        0x8b84 => if p.log.is_empty() { 0 } else { p.log.len() as i32 + 1 },
        0x8b85 => p.attached.len() as i32,
        0x8b86 => uniforms.len() as i32,
        0x8b87 => uniforms.iter().map(|u| full(u).len() as i32 + 1).max().unwrap_or(0),
        0x8b89 => attributes.len() as i32,
        0x8b8a => attributes.iter().map(|a| a.0.len() as i32 + 1).max().unwrap_or(0),
        _ => return None,
    })
}
/// What a shader or a program has of a name, as the extension asks of both.
fn object_value(name: u32, what: u32) -> Option<i32> {
    let s = state();
    let found = match (s.shaders.get(&name), s.programs.get(&name)) {
        (Some(sh), _) => shader_value(sh, what),
        (_, Some(p)) => program_value(p, what),
        _ => {
            wrong(INVALID_VALUE);
            return None;
        }
    };
    if found.is_none() {
        wrong(INVALID_ENUM);
    }
    found
}
//= void glGetShaderiv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetShaderiv(name: u32, what: u32, to: u32) {
    let Some(s) = shader(name) else { return };
    match shader_value(s, what) {
        Some(v) => write(to, v),
        None => wrong(INVALID_ENUM),
    }
}
//= void glGetProgramiv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetProgramiv(name: u32, what: u32, to: u32) {
    let Some(p) = program_of(name) else { return };
    match program_value(p, what) {
        Some(v) => write(to, v),
        None => wrong(INVALID_ENUM),
    }
}
//= void glGetObjectParameterivARB(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetObjectParameterivARB(name: u32, what: u32, to: u32) {
    if let Some(v) = object_value(name, what) {
        write(to, v);
    }
}
//= void glGetObjectParameterfvARB(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetObjectParameterfvARB(name: u32, what: u32, to: u32) {
    if let Some(v) = object_value(name, what) {
        write(to, v as f32);
    }
}

/// Text into a buffer of `capacity`, with how much of it there is.
fn give(text: &[u8], capacity: i32, length: u32, to: u32) {
    if capacity < 0 {
        return wrong(INVALID_VALUE);
    }
    put_str(to, capacity as u32, text);
    if length != 0 {
        write(length, text.len().min((capacity as usize).saturating_sub(1)) as i32);
    }
}
//= void glGetShaderInfoLog(i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_glGetShaderInfoLog(name: u32, capacity: i32, length: u32, to: u32) {
    if let Some(s) = shader(name) {
        give(s.log.as_bytes(), capacity, length, to);
    }
}
//= void glGetProgramInfoLog(i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_glGetProgramInfoLog(name: u32, capacity: i32, length: u32, to: u32) {
    if let Some(p) = program_of(name) {
        give(p.log.as_bytes(), capacity, length, to);
    }
}
//= void glGetInfoLogARB(i32, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_glGetInfoLogARB(name: u32, capacity: i32, length: u32, to: u32) {
    if state().shaders.contains_key(&name) {
        x_glGetShaderInfoLog(name, capacity, length, to);
    } else {
        x_glGetProgramInfoLog(name, capacity, length, to);
    }
}
//= void glGetShaderSource(i32, i32, ptr, ptr)
//= void glGetShaderSourceARB(i32, i32, ptr, ptr) = x_glGetShaderSource
#[no_mangle]
pub extern "C" fn x_glGetShaderSource(name: u32, capacity: i32, length: u32, to: u32) {
    if let Some(s) = shader(name) {
        give(&s.source, capacity, length, to);
    }
}
//= void glGetAttachedShaders(i32, i32, ptr, ptr)
//= void glGetAttachedObjectsARB(i32, i32, ptr, ptr) = x_glGetAttachedShaders
#[no_mangle]
pub extern "C" fn x_glGetAttachedShaders(name: u32, most: i32, count: u32, to: u32) {
    let Some(p) = program_of(name) else { return };
    let n = p.attached.len().min(most.max(0) as usize);
    p.attached.iter().take(n).enumerate().for_each(|(i, s)| write(to + 4 * i as u32, *s));
    if count != 0 {
        write(count, n as i32);
    }
}

//= void glGetActiveUniform(i32, i32, i32, ptr, ptr, ptr, ptr)
//= void glGetActiveUniformARB(i32, i32, i32, ptr, ptr, ptr, ptr) = x_glGetActiveUniform
#[no_mangle]
pub extern "C" fn x_glGetActiveUniform(name: u32, index: u32, capacity: i32, length: u32, size: u32, kind: u32, to: u32) {
    let Some(p) = program_of(name) else { return };
    let Some(u) = p.linked.as_ref().and_then(|l| l.of.uniforms.get(index as usize)) else { return wrong(INVALID_VALUE) };
    write(size, u.len.max(1) as i32);
    write(kind, type_name(&u.of));
    give(full(u).as_bytes(), capacity, length, to);
}
//= void glGetActiveAttrib(i32, i32, i32, ptr, ptr, ptr, ptr)
//= void glGetActiveAttribARB(i32, i32, i32, ptr, ptr, ptr, ptr) = x_glGetActiveAttrib
#[no_mangle]
pub extern "C" fn x_glGetActiveAttrib(name: u32, index: u32, capacity: i32, length: u32, size: u32, kind: u32, to: u32) {
    let Some(p) = program_of(name) else { return };
    let Some((attribute, of, _)) = p.linked.as_ref().and_then(|l| l.of.attributes.get(index as usize)) else {
        return wrong(INVALID_VALUE);
    };
    write(size, 1);
    write(kind, type_name(of));
    give(attribute.as_bytes(), capacity, length, to);
}
//= i32 glGetAttribLocation(i32, ptr)
//= i32 glGetAttribLocationARB(i32, ptr) = x_glGetAttribLocation
#[no_mangle]
pub extern "C" fn x_glGetAttribLocation(program: u32, name: u32) -> i32 {
    let Some(p) = program_of(program) else { return -1 };
    let Some(l) = p.linked.as_ref().filter(|_| p.status) else {
        wrong(INVALID_OPERATION);
        return -1;
    };
    let name = String::from_utf8_lossy(cstr(name));
    l.of.attributes.iter().find(|a| a.0 == name).map_or(-1, |a| a.2 as i32)
}
/// A location is the number of a uniform and that of an element of it.
//= i32 glGetUniformLocation(i32, ptr)
//= i32 glGetUniformLocationARB(i32, ptr) = x_glGetUniformLocation
#[no_mangle]
pub extern "C" fn x_glGetUniformLocation(program: u32, name: u32) -> i32 {
    let Some(p) = program_of(program) else { return -1 };
    let Some(l) = p.linked.as_ref().filter(|_| p.status) else {
        wrong(INVALID_OPERATION);
        return -1;
    };
    let name = String::from_utf8_lossy(cstr(name));
    let all = &l.of.uniforms;
    let found = all.iter().position(|u| u.name == name).map(|n| (n, 0)).or_else(|| {
        let (base, element) = name.strip_suffix(']')?.rsplit_once('[')?;
        let element: u32 = element.parse().ok()?;
        let n = all.iter().position(|u| u.name == base && element < u.len)?;
        Some((n, element))
    });
    found.map_or(-1, |(n, element)| (n << 16) as i32 + element as i32)
}

// ---- Uniforms -------------------------------------------------------------------------------

/// Set uniforms from a location: `values` holds vectors or matrices of a size.
fn uniform(location: i32, columns: usize, rows: usize, whole: bool, values: Vec<f64>) {
    lists::record(move || {
        if location == -1 {
            return;
        }
        let Some(l) = used() else { return wrong(INVALID_OPERATION) };
        let (n, element) = ((location >> 16) as usize, (location & 0xffff) as usize);
        let Some(leaf) = l.of.uniforms.get(n) else { return wrong(INVALID_OPERATION) };
        let sampler = matches!(leaf.of, Type::Sampler(..));
        let (c, r) = shape_of(&leaf.of);
        // Booleans take numbers of either kind, and samplers one integer.
        let mut inner = &leaf.of;
        if let Type::Vector(s, _) = inner {
            inner = s;
        }
        let fits = (c, r) == (columns, rows) && (*inner == Type::Bool || whole == (matches!(inner, Type::Int | Type::UInt) || sampler));
        if !fits || (leaf.len == 0 && values.len() > c * r) {
            return wrong(INVALID_OPERATION);
        }
        let at = element * c * r;
        let mut changed = false;
        for (to, from) in l.values[n].iter_mut().skip(at).zip(&values) {
            changed |= *to != *from;
            *to = *from;
        }
        // The units are written into the text of the shaders.
        if sampler && changed {
            build(l);
        }
    });
}
fn vectors(location: i32, rows: usize, count: i32, at: u32, whole: bool) {
    if count < 0 {
        return wrong(INVALID_VALUE);
    }
    let values = (0..count as u32 * rows as u32).map(|i| {
        let from = at + 4 * i;
        if whole { read::<i32>(from) as f64 } else { read::<f32>(from) as f64 }
    });
    uniform(location, 1, rows, whole, values.collect());
}
macro_rules! uniforms {
    ($($rows:literal $whole:literal: $one:ident $many:ident ($($v:ident)*: $t:ty);)*) => {$(
        #[no_mangle]
        pub extern "C" fn $one(location: i32, $($v: $t),*) {
            uniform(location, 1, $rows, $whole, vec![$($v as f64),*]);
        }
        #[no_mangle]
        pub extern "C" fn $many(location: i32, count: i32, at: u32) {
            vectors(location, $rows, count, at, $whole);
        }
    )*};
}
//= void glUniform1f(i32, float)
//= void glUniform2f(i32, float, float)
//= void glUniform3f(i32, float, float, float)
//= void glUniform4f(i32, float, float, float, float)
//= void glUniform1i(i32, i32)
//= void glUniform2i(i32, i32, i32)
//= void glUniform3i(i32, i32, i32, i32)
//= void glUniform4i(i32, i32, i32, i32, i32)
//= void glUniform1fv(i32, i32, ptr)
//= void glUniform2fv(i32, i32, ptr)
//= void glUniform3fv(i32, i32, ptr)
//= void glUniform4fv(i32, i32, ptr)
//= void glUniform1iv(i32, i32, ptr)
//= void glUniform2iv(i32, i32, ptr)
//= void glUniform3iv(i32, i32, ptr)
//= void glUniform4iv(i32, i32, ptr)
//= void glUniform1fARB(i32, float) = x_glUniform1f
//= void glUniform2fARB(i32, float, float) = x_glUniform2f
//= void glUniform3fARB(i32, float, float, float) = x_glUniform3f
//= void glUniform4fARB(i32, float, float, float, float) = x_glUniform4f
//= void glUniform1iARB(i32, i32) = x_glUniform1i
//= void glUniform2iARB(i32, i32, i32) = x_glUniform2i
//= void glUniform3iARB(i32, i32, i32, i32) = x_glUniform3i
//= void glUniform4iARB(i32, i32, i32, i32, i32) = x_glUniform4i
//= void glUniform1fvARB(i32, i32, ptr) = x_glUniform1fv
//= void glUniform2fvARB(i32, i32, ptr) = x_glUniform2fv
//= void glUniform3fvARB(i32, i32, ptr) = x_glUniform3fv
//= void glUniform4fvARB(i32, i32, ptr) = x_glUniform4fv
//= void glUniform1ivARB(i32, i32, ptr) = x_glUniform1iv
//= void glUniform2ivARB(i32, i32, ptr) = x_glUniform2iv
//= void glUniform3ivARB(i32, i32, ptr) = x_glUniform3iv
//= void glUniform4ivARB(i32, i32, ptr) = x_glUniform4iv
uniforms! {
    1 false: x_glUniform1f x_glUniform1fv (x: f32);
    2 false: x_glUniform2f x_glUniform2fv (x y: f32);
    3 false: x_glUniform3f x_glUniform3fv (x y z: f32);
    4 false: x_glUniform4f x_glUniform4fv (x y z w: f32);
    1 true: x_glUniform1i x_glUniform1iv (x: i32);
    2 true: x_glUniform2i x_glUniform2iv (x y: i32);
    3 true: x_glUniform3i x_glUniform3iv (x y z: i32);
    4 true: x_glUniform4i x_glUniform4iv (x y z w: i32);
}
/// Matrices, by columns here; those that come by rows are turned.
fn matrices(location: i32, columns: usize, rows: usize, count: i32, turned: u8, at: u32) {
    if count < 0 {
        return wrong(INVALID_VALUE);
    }
    let size = columns * rows;
    let values = (0..count as usize * size).map(|i| {
        let (matrix, k) = (i / size, i % size);
        let k = if turned != 0 { k / rows + (k % rows) * columns } else { k };
        read::<f32>(at + 4 * (matrix * size + k) as u32) as f64
    });
    uniform(location, columns, rows, false, values.collect());
}
macro_rules! matrices {
    ($($name:ident $c:literal $r:literal;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $name(location: i32, count: i32, turned: u8, at: u32) {
            matrices(location, $c, $r, count, turned, at);
        }
    )*};
}
//= void glUniformMatrix2fv(i32, i32, i8, ptr)
//= void glUniformMatrix3fv(i32, i32, i8, ptr)
//= void glUniformMatrix4fv(i32, i32, i8, ptr)
//= void glUniformMatrix2x3fv(i32, i32, i8, ptr)
//= void glUniformMatrix3x2fv(i32, i32, i8, ptr)
//= void glUniformMatrix2x4fv(i32, i32, i8, ptr)
//= void glUniformMatrix4x2fv(i32, i32, i8, ptr)
//= void glUniformMatrix3x4fv(i32, i32, i8, ptr)
//= void glUniformMatrix4x3fv(i32, i32, i8, ptr)
//= void glUniformMatrix2fvARB(i32, i32, i8, ptr) = x_glUniformMatrix2fv
//= void glUniformMatrix3fvARB(i32, i32, i8, ptr) = x_glUniformMatrix3fv
//= void glUniformMatrix4fvARB(i32, i32, i8, ptr) = x_glUniformMatrix4fv
matrices! {
    x_glUniformMatrix2fv 2 2; x_glUniformMatrix3fv 3 3; x_glUniformMatrix4fv 4 4;
    x_glUniformMatrix2x3fv 2 3; x_glUniformMatrix3x2fv 3 2; x_glUniformMatrix2x4fv 2 4;
    x_glUniformMatrix4x2fv 4 2; x_glUniformMatrix3x4fv 3 4; x_glUniformMatrix4x3fv 4 3;
}

/// The numbers of the uniform at a location.
fn held(program: u32, location: i32) -> Option<&'static [f64]> {
    let p = program_of(program)?;
    let found = p.linked.as_ref().and_then(|l| {
        let (n, element) = ((location >> 16) as usize, (location & 0xffff) as usize);
        let (c, r) = shape_of(&l.of.uniforms.get(n)?.of);
        l.values[n].get(element * c * r..(element + 1) * c * r)
    });
    if found.is_none() {
        wrong(INVALID_OPERATION);
    }
    found
}
//= void glGetUniformfv(i32, i32, ptr)
//= void glGetUniformfvARB(i32, i32, ptr) = x_glGetUniformfv
#[no_mangle]
pub extern "C" fn x_glGetUniformfv(program: u32, location: i32, to: u32) {
    held(program, location).into_iter().flatten().enumerate().for_each(|(i, v)| write(to + 4 * i as u32, *v as f32));
}
//= void glGetUniformiv(i32, i32, ptr)
//= void glGetUniformivARB(i32, i32, ptr) = x_glGetUniformiv
#[no_mangle]
pub extern "C" fn x_glGetUniformiv(program: u32, location: i32, to: u32) {
    held(program, location).into_iter().flatten().enumerate().for_each(|(i, v)| write(to + 4 * i as u32, *v as i64 as i32));
}

// ---- OpenGL 3.0 -----------------------------------------------------------------------------

//= void glUniform1ui(i32, i32)
//= void glUniform2ui(i32, i32, i32)
//= void glUniform3ui(i32, i32, i32, i32)
//= void glUniform4ui(i32, i32, i32, i32, i32)
//= void glUniform1uiv(i32, i32, ptr)
//= void glUniform2uiv(i32, i32, ptr)
//= void glUniform3uiv(i32, i32, ptr)
//= void glUniform4uiv(i32, i32, ptr)
uniforms! {
    1 true: x_glUniform1ui x_glUniform1uiv (x: u32);
    2 true: x_glUniform2ui x_glUniform2uiv (x y: u32);
    3 true: x_glUniform3ui x_glUniform3uiv (x y z: u32);
    4 true: x_glUniform4ui x_glUniform4uiv (x y z w: u32);
}
//= void glBindFragDataLocation(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glBindFragDataLocation(program: u32, at: u32, name: u32) {
    let Some(p) = program_of(program) else { return };
    if at >= 8 {
        return wrong(INVALID_VALUE);
    }
    let name = String::from_utf8_lossy(cstr(name)).into_owned();
    p.colors.retain(|c| c.0 != name);
    p.colors.push((name, at));
}
//= i32 glGetFragDataLocation(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetFragDataLocation(program: u32, name: u32) -> i32 {
    let Some(p) = program_of(program) else { return -1 };
    let name = String::from_utf8_lossy(cstr(name));
    p.colors.iter().find(|c| c.0 == name).map_or(0, |c| c.1 as i32)
}

//= void glTransformFeedbackVaryings(i32, i32, ptr, i32)
//= void glTransformFeedbackVaryingsEXT(i32, i32, ptr, i32) = x_glTransformFeedbackVaryings
#[no_mangle]
pub extern "C" fn x_glTransformFeedbackVaryings(program: u32, count: i32, names: u32, mode: u32) {
    let Some(p) = program_of(program) else { return };
    if !matches!(mode, 0x8c8c | 0x8c8d) {
        return wrong(INVALID_ENUM);
    }
    if count < 0 || (mode == 0x8c8d && count > 4) {
        return wrong(INVALID_VALUE);
    }
    let names = (0..count as u32).map(|i| String::from_utf8_lossy(cstr(read(names + 4 * i))).into_owned());
    p.kept = (names.collect(), mode == 0x8c8d);
}

//= void glGetUniformuiv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetUniformuiv(program: u32, location: i32, to: u32) {
    held(program, location).into_iter().flatten().enumerate().for_each(|(i, v)| write(to + 4 * i as u32, *v as i64 as u32));
}
//= void glGetTransformFeedbackVarying(i32, i32, i32, ptr, ptr, ptr, ptr)
//= void glGetTransformFeedbackVaryingEXT(i32, i32, i32, ptr, ptr, ptr, ptr) = x_glGetTransformFeedbackVarying
#[no_mangle]
pub extern "C" fn x_glGetTransformFeedbackVarying(program: u32, index: u32, capacity: i32, length: u32, size: u32, kind: u32, to: u32) {
    let Some(p) = program_of(program) else { return };
    let (Some(name), Some(linked)) = (p.kept.0.get(index as usize), &p.linked) else { return wrong(INVALID_VALUE) };
    let registers: Vec<_> = linked.of.captures.iter().filter(|c| c.1 == index as usize).collect();
    let Some(&&(_, _, parts, whole)) = registers.first() else { return wrong(INVALID_OPERATION) };
    let shapes = match whole {
        1 => [0x1404, 0x8b53, 0x8b54, 0x8b55],
        2 => [0x1405, 0x8dc6, 0x8dc7, 0x8dc8],
        _ => [0x1406, 0x8b50, 0x8b51, 0x8b52],
    };
    let bytes_of = name.as_bytes();
    let fit = bytes_of.len().min(capacity.max(1) as usize - 1);
    if capacity > 0 {
        put_str(to, capacity as u32, &bytes_of[..fit]);
    }
    if length != 0 {
        write(length, fit as u32);
    }
    // Arrays and matrices are told as that many of their registers.
    write(size, registers.len() as u32);
    write(kind, shapes[parts.clamp(1, 4) as usize - 1]);
}

/// What `glGet` says of what shaders can have.
pub fn values(what: u32) -> Option<Vec<f64>> {
    Some(vec![match what {
        0x8b8d => state().used as f64,
        0x8b4a => 1024.0,
        0x8b49 => 896.0,
        0x8b4b => 32.0,
        // Vertices read no textures here.
        0x8b4c => UNITS as f64,
        0x8b4d => UNITS as f64,
        0x8824 => 8.0,
        _ => return None,
    }])
}
