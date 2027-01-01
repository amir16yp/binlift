//! GLSL 1.10 and 1.20 to WGSL: each stage as `shader9.js` takes the programs of
//! OpenGL, with what is declared for the module first, then `//@body`, then what
//! the entry function does. Nothing here knows of OpenGL's state.

mod emit;
mod lex;
mod parse;

pub use parse::Type;
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::fmt::Write;

/// The built-in state, which a shader names as uniforms.
const PRELUDE: &str = "
struct gl_LightSourceParameters { vec4 ambient; vec4 diffuse; vec4 specular; vec4 position; vec4 halfVector; vec3 spotDirection;
    float spotExponent; float spotCutoff; float spotCosCutoff; float constantAttenuation; float linearAttenuation; float quadraticAttenuation; };
struct gl_MaterialParameters { vec4 emission; vec4 ambient; vec4 diffuse; vec4 specular; float shininess; };
struct gl_LightModelParameters { vec4 ambient; };
struct gl_LightModelProducts { vec4 sceneColor; };
struct gl_LightProducts { vec4 ambient; vec4 diffuse; vec4 specular; };
struct gl_FogParameters { vec4 color; float density; float start; float end; float scale; };
struct gl_PointParameters { float size; float sizeMin; float sizeMax; float fadeThresholdSize;
    float distanceConstantAttenuation; float distanceLinearAttenuation; float distanceQuadraticAttenuation; };
struct gl_DepthRangeParameters { float near; float far; float diff; };
uniform mat4 gl_ModelViewMatrix, gl_ProjectionMatrix, gl_ModelViewProjectionMatrix, gl_TextureMatrix[8];
uniform mat4 gl_ModelViewMatrixInverse, gl_ProjectionMatrixInverse, gl_ModelViewProjectionMatrixInverse, gl_TextureMatrixInverse[8];
uniform mat4 gl_ModelViewMatrixTranspose, gl_ProjectionMatrixTranspose, gl_ModelViewProjectionMatrixTranspose, gl_TextureMatrixTranspose[8];
uniform mat4 gl_ModelViewMatrixInverseTranspose, gl_ProjectionMatrixInverseTranspose, gl_ModelViewProjectionMatrixInverseTranspose,
    gl_TextureMatrixInverseTranspose[8];
uniform mat3 gl_NormalMatrix;
uniform float gl_NormalScale;
uniform vec4 gl_ClipPlane[6], gl_TextureEnvColor[4];
uniform gl_LightSourceParameters gl_LightSource[8];
uniform gl_MaterialParameters gl_FrontMaterial, gl_BackMaterial;
uniform gl_LightModelParameters gl_LightModel;
uniform gl_LightModelProducts gl_FrontLightModelProduct, gl_BackLightModelProduct;
uniform gl_LightProducts gl_FrontLightProduct[8], gl_BackLightProduct[8];
uniform gl_FogParameters gl_Fog;
uniform gl_PointParameters gl_Point;
uniform gl_DepthRangeParameters gl_DepthRange;
";

/// A uniform that a program can set.
#[derive(Clone, Debug)]
pub struct Leaf {
    pub name: String,
    /// A number, vector, matrix or sampler.
    pub of: Type,
    /// How long it is if it is an array, and 0 if not.
    pub len: u32,
    /// The first register in the stage for vertices and for fragments, or the
    /// first sampler of each.
    pub at: [Option<u32>; 2],
}

/// A part of the built-in state and where a stage has it.
#[derive(Clone, Debug)]
pub struct State {
    pub name: String,
    pub of: Type,
    pub stage: usize,
    pub register: u32,
}

#[derive(Default, Debug)]
pub struct Stage {
    pub text: String,
    /// The attributes that it reads, by slot.
    pub attributes: Vec<usize>,
    /// What a stage for fragments reads of the one before, as usage and number.
    pub needs: Vec<(u32, u32)>,
    pub registers: u32,
    /// The kind of each sampler, and those that are read and how.
    pub samplers: Vec<(u32, bool)>,
    pub sampled: Vec<(u32, &'static str)>,
    pub depth: bool,
    /// The slots of attributes of whole numbers, a bit each.
    pub whole: u32,
    /// Whether it is for vertices, whose samplers are after those of fragments.
    pub vertex: bool,
}

#[derive(Default, Debug)]
pub struct Linked {
    pub stages: [Option<Stage>; 2],
    pub uniforms: Vec<Leaf>,
    pub state: Vec<State>,
    /// The program's own attributes, with their slots.
    pub attributes: Vec<(String, Type, u32)>,
    /// For each register that is kept of vertices: the stage that gives it,
    /// which of the varyings asked for it is of, its numbers, and 1 or 2 for
    /// whole ones with or without a sign.
    pub captures: Vec<(Stage, usize, u32, u8)>,
}

/// How many registers a value takes.
pub fn registers(of: &Type) -> u32 {
    match of {
        Type::Matrix(c, _) => *c,
        Type::Array(e, n) => n * registers(e),
        _ => 1,
    }
}

/// The planes of `glClipPlane` cut by `gl_ClipVertex`: a shader that writes it
/// says the distances to them at its end, as one of 1.30 would.
fn clipping(source: &str) -> Cow<'_, str> {
    if !source.contains("gl_ClipVertex") || source.contains("gl_ClipDistance") || source.matches("void main").count() != 1 {
        return source.into();
    }
    let mut all = source.replace("void main", "void binlift_main");
    all += "\nvoid main() { binlift_main(); \
        for (int i = 0; i < 8; i++) gl_ClipDistance[i] = i < 6 ? dot(gl_ClipPlane[i < 6 ? i : 0], gl_ClipVertex) : 1.0; }\n";
    all.into()
}

fn parsed(source: &str) -> Result<parse::Shader, String> {
    let (mut all, _) = lex::tokens(PRELUDE)?;
    let (own, version) = lex::tokens(&clipping(source))?;
    if version > 130 {
        return Err(format!("0:1: version {version} is not supported"));
    }
    all.extend(own);
    parse::parse(&all)
}

/// Say whether a shader's text can be compiled, without the other stage.
pub fn check(source: &str, fragment: bool) -> Result<(), String> {
    let shader = parsed(source)?;
    // One without `main`, or that only names a function, needs another.
    let has = |name: &str| shader.functions.iter().any(|f| f.name == name);
    if !has("main") || shader.named.iter().any(|n| !has(n)) {
        return Ok(());
    }
    emit::stage(&shader, fragment).map(|_| ())
}

/// Lay out the leaves of a uniform of one stage.
fn leaves(
    shader: &parse::Shader,
    name: String,
    of: &Type,
    at: &mut u32,
    stage: usize,
    out: &mut Linked,
) {
    match of {
        Type::Struct(i) => {
            for (member, of) in &shader.structures[*i].members {
                leaves(shader, format!("{name}.{member}"), of, at, stage, out);
            }
        }
        Type::Array(e, n) if matches!(**e, Type::Struct(_) | Type::Array(..)) || name.starts_with("gl_") => {
            for i in 0..*n {
                leaves(shader, format!("{name}[{i}]"), e, at, stage, out);
            }
        }
        _ => {
            let (of, len) = match of {
                Type::Array(e, n) => ((**e).clone(), *n),
                other => (other.clone(), 0),
            };
            let first = *at;
            *at += if matches!(of, Type::Sampler(..)) { len.max(1) } else { registers(&of) * len.max(1) };
            if name.starts_with("gl_") {
                out.state.push(State { name, of, stage, register: first });
                return;
            }
            let found = out.uniforms.iter().position(|u| u.name == name);
            let n = found.unwrap_or_else(|| {
                out.uniforms.push(Leaf { name, of, len, at: [None; 2] });
                out.uniforms.len() - 1
            });
            out.uniforms[n].at[stage] = Some(first);
        }
    }
}

/// Whether a type is of whole numbers, which pass between parts as their bits.
fn whole(of: &Type) -> bool {
    match of {
        Type::Int | Type::UInt => true,
        Type::Vector(base, _) => whole(base),
        Type::Array(e, _) => whole(e),
        _ => false,
    }
}

/// The parts of a value of a type, each in registers of its own: `exact` keeps
/// whole numbers in registers of their own type.
fn columns(of: &Type, code: &str, exact: bool, out: &mut Vec<String>) {
    match of {
        Type::Matrix(c, r) => {
            let rows = &"xyzw"[..*r as usize];
            let rest = ["vec4f(0.0f)", "0.0f, 0.0f", "0.0f"];
            for i in 0..*c {
                out.push(match r {
                    4 => format!("{code}[{i}].{rows}"),
                    _ => format!("vec4f({code}[{i}], {})", rest[*r as usize - 1]),
                });
            }
        }
        Type::Array(e, n) => (0..*n).for_each(|i| columns(e, &format!("{code}[{i}]"), exact, out)),
        Type::Int | Type::UInt if exact => out.push(format!("vec4u(bitcast<u32>({code}), 0u, 0u, 0u)")),
        Type::Vector(base, n) if exact && whole(base) => {
            out.push(format!("vec4u(bitcast<vec{n}u>({code}){})", ", 0u".repeat(4 - *n as usize)));
        }
        Type::Vector(base, 4) if **base == Type::Float => out.push(code.into()),
        Type::Vector(_, 4) => out.push(format!("vec4f({code})")),
        Type::Vector(_, n) => out.push(format!("vec4f(vec{n}f({code}){})", ", 0.0f".repeat(4 - *n as usize))),
        _ => out.push(format!("vec4f(f32({code}), 0.0f, 0.0f, 0.0f)")),
    }
}
/// A value of a type from the registers that `from` names, in order.
fn gathered(of: &Type, from: &mut impl Iterator<Item = String>) -> String {
    let next = |from: &mut dyn Iterator<Item = String>| from.next().unwrap_or_else(|| "vec4f()".into());
    match of {
        Type::Matrix(c, r) => {
            let rows = &"xyzw"[..*r as usize];
            let all: Vec<String> = (0..*c).map(|_| format!("{}.{rows}", next(from))).collect();
            format!("mat{c}x{r}f({})", all.join(", "))
        }
        Type::Array(e, n) => {
            let all: Vec<String> = (0..*n).map(|_| gathered(e, from)).collect();
            format!("array({})", all.join(", "))
        }
        Type::Float => format!("{}.x", next(from)),
        Type::Int => format!("bitcast<i32>({}.x)", next(from)),
        Type::UInt => format!("bitcast<u32>({}.x)", next(from)),
        Type::Bool => format!("({}.x != 0.0f)", next(from)),
        Type::Vector(s, n) => {
            let r = format!("{}.{}", next(from), &"xyzw"[..*n as usize]);
            match **s {
                Type::Float => r,
                Type::Int => format!("bitcast<vec{n}i>({r})"),
                Type::UInt => format!("bitcast<vec{n}u>({r})"),
                _ => format!("({r} != vec{n}f())"),
            }
        }
        _ => "0.0f".into(),
    }
}

/// Link the stages, of which a program may have one. `bound` are the slots that
/// were asked for attributes.
pub fn link(vertex: Option<&str>, fragment: Option<&str>, bound: &[(String, u32)], colors: &[(String, u32)], kept: &[String]) -> Result<Linked, String> {
    let mut out = Linked::default();
    let shaders = [vertex.map(parsed).transpose()?, fragment.map(parsed).transpose()?];
    let mut stages = [None, None];
    for (n, shader) in shaders.iter().enumerate() {
        let Some(shader) = shader else { continue };
        let stage = emit::stage(shader, n == 1)?;
        let (mut at, mut sampler) = (0, 0);
        for u in &stage.uniforms {
            let mut inner = &u.of;
            while let Type::Array(e, _) = inner {
                inner = e;
            }
            let at = if matches!(inner, Type::Sampler(..)) { &mut sampler } else { &mut at };
            *at = u.at;
            leaves(shader, u.name.clone(), &u.of, at, n, &mut out);
        }
        stages[n] = Some(stage);
    }

    // The varyings of the program's own go by the names, in registers.
    let mut varyings: Vec<(String, Type, u32)> = Vec::new();
    let mut next = 0;
    if let Some(f) = &stages[1] {
        // One that is declared and never named needs nothing.
        let named = |name: &str| {
            let w = &f.globals[name];
            let text = [&f.head, &f.init];
            let more = |t: &str, at: usize| t.as_bytes().get(at + w.len()).is_some_and(u8::is_ascii_digit);
            text.iter().map(|t| t.match_indices(w.as_str()).filter(|m| !more(t, m.0)).count()).sum::<usize>() > 1
        };
        for (name, of) in f.varyings.iter().filter(|v| named(&v.0)) {
            if matches!(of, Type::Struct(_)) {
                return Err(format!("the varying {name} is a structure"));
            }
            if let Some(v) = &stages[0] {
                if !v.varyings.iter().any(|(n, t)| n == name && t == of) {
                    return Err(format!("the varying {name} is not written for vertices"));
                }
            } else {
                return Err(format!("the varying {name} needs a vertex shader"));
            }
            varyings.push((name.clone(), of.clone(), next));
            next += registers(of);
        }
    }
    if next > 8 {
        return Err("more than 8 vectors of varyings".into());
    }

    if let Some(s) = &stages[0] {
        let mut vertex = vertex_body(s, &varyings, bound, &mut out.attributes)?;
        if !kept.is_empty() {
            // An attribute of its own says where each goes.
            vertex.attributes.push(17);
            for (n, name) in kept.iter().enumerate() {
                let (of, code) = if name == "gl_Position" {
                    (Type::Vector(Box::new(Type::Float), 4), "v_gl_Position".to_string())
                } else {
                    let found = s.varyings.iter().find(|v| &v.0 == name);
                    let of = found.ok_or_else(|| format!("{name} is not written for vertices"))?.1.clone();
                    (of, s.globals[name].clone())
                };
                let (mut all, mut element) = (Vec::new(), &of);
                columns(&of, &code, false, &mut all);
                while let Type::Array(e, _) = element {
                    element = e;
                }
                let (parts, base) = match element {
                    Type::Vector(base, n) => (*n, &**base),
                    Type::Matrix(_, r) => (*r, &Type::Float),
                    other => (1, other),
                };
                let whole = match base {
                    Type::Int => 1,
                    Type::UInt => 2,
                    _ => 0,
                };
                if whole > 0 {
                    // As their bits, in the slot of whole numbers.
                    all.clear();
                    columns(&of, &code, true, &mut all);
                }
                for value in all {
                    let mut stage = Stage { text: vertex.text.clone(), attributes: vertex.attributes.clone(), needs: Vec::new(), ..Default::default() };
                    stage.registers = vertex.registers;
                    stage.whole = vertex.whole;
                    stage.samplers = vertex.samplers.clone();
                    stage.sampled = vertex.sampled.clone();
                    stage.vertex = true;
                    let _ = writeln!(stage.text, "var oV9 = {value};\nlet spot = u32(in.a13_17.x);\n\
                        oPos = vec4f((f32(spot % 1024u) + 0.5) / 512.0 - 1.0, 1.0 - (f32(spot / 1024u) + 0.5) / 512.0, 0.5, 1.0);");
                    out.captures.push((stage, n, parts, whole));
                }
            }
        }
        out.stages[0] = Some(vertex);
    }
    if let Some(s) = &stages[1] {
        let clipped = stages[0].as_ref().is_some_and(|v| v.builtins.contains("gl_ClipDistance"));
        out.stages[1] = Some(fragment_body(s, &varyings, colors, clipped));
    }
    Ok(out)
}

/// `noise`: numbers at the corners of a grid of four dimensions, mixed
/// smoothly between.
const NOISE: &str = "fn binlift_noise(p: vec4f) -> f32 {
    let i = floor(p); var f = p - i; f = f * f * (3.0 - 2.0 * f); var sum = 0.0;
    for (var k = 0u; k < 16u; k++) {
        let c = vec4f(f32(k & 1u), f32((k >> 1u) & 1u), f32((k >> 2u) & 1u), f32(k >> 3u));
        let w = mix(1.0 - f, f, c);
        var h = fract((i + c) * vec4f(0.1031, 0.1030, 0.0973, 0.1099)); h += dot(h, h.wzxy + 33.33);
        sum += w.x * w.y * w.z * w.w * fract((h.x + h.y) * (h.z + h.w));
    }
    return sum * 2.0 - 1.0;
}
";

fn finished(s: &emit::Stage, body: String) -> Stage {
    let noise = if body.contains("binlift_noise(") || s.head.contains("binlift_noise(") { NOISE } else { "" };
    Stage {
        text: format!("{noise}{}//@body\n{body}", s.head),
        registers: s.registers,
        samplers: s.samplers.clone(),
        sampled: s.sampled.iter().copied().collect(),
        ..Default::default()
    }
}

const FIXED: [(&str, usize, &str); 5] =
    [("gl_Vertex", 0, ""), ("gl_Normal", 2, ".xyz"), ("gl_Color", 3, ""), ("gl_SecondaryColor", 4, ""), ("gl_FogCoord", 5, ".x")];

fn vertex_body(
    s: &emit::Stage,
    varyings: &[(String, Type, u32)],
    bound: &[(String, u32)],
    own: &mut Vec<(String, Type, u32)>,
) -> Result<Stage, String> {
    let has = |name: &str| s.builtins.contains(name);
    let mut body = String::new();
    let mut slots = BTreeSet::new();
    for (name, slot, part) in FIXED {
        if has(name) {
            let _ = writeln!(body, "v_{name} = in.a13_{slot}{part};");
            slots.insert(slot);
        }
    }
    for n in 0..8 {
        if has(&format!("gl_MultiTexCoord{n}")) {
            let _ = writeln!(body, "v_gl_MultiTexCoord{n} = in.a13_{};", 8 + n);
            slots.insert(8 + n);
        }
    }
    // Those with a place that was asked for first, then the rest.
    let asked = |name: &str| bound.iter().find(|b| b.0 == name).map(|b| b.1);
    let mut taken: BTreeSet<u32> = slots.iter().map(|&s| s as u32).collect();
    let mut places = Vec::new();
    for (name, of) in &s.attributes {
        if let Some(at) = asked(name) {
            if at + registers(of) > 16 {
                return Err(format!("the attribute {name} has no place"));
            }
            taken.extend(at..at + registers(of));
        }
    }
    // Places that are no other attribute's of OpenGL come first, and the first
    // of all is that of the place of a vertex.
    let placed = has("gl_Vertex") || has("gl_ModelViewProjectionMatrix") || bound.iter().any(|b| b.1 == 0);
    let order = [0, 1, 6, 7, 15, 14, 13, 12, 11, 10, 9, 8, 5, 4, 3, 2];
    for (name, of) in &s.attributes {
        let wide = registers(of);
        let at = match asked(name) {
            Some(at) => at,
            None => {
                let free = |&at: &u32| at + wide <= 16 && (at..at + wide).all(|k| !taken.contains(&k));
                let at = order[placed as usize..].iter().copied().find(free);
                let at = at.ok_or("too many attributes")?;
                taken.extend(at..at + wide);
                at
            }
        };
        places.push((name.clone(), of.clone(), at));
        slots.extend((at..at + wide).map(|k| k as usize));
    }
    for (name, of, at) in &places {
        let mut from = (*at..*at + registers(of)).map(|k| format!("in.a13_{k}"));
        let _ = writeln!(body, "{} = {};", s.globals[name], gathered(of, &mut from));
    }
    *own = places;
    body += &s.init;
    if has("gl_VertexID") {
        body += "v_gl_VertexID = i32(in.a13_16.x);\n";
        slots.insert(16);
    }
    if has("gl_Position") {
        // Where nothing is written.
        body += "v_gl_Position = vec4f(0.0, 0.0, 0.0, 1.0);\n";
    }
    body += "v_main();\n";
    let or = |name: &str, otherwise: &str| if has(name) { format!("v_{name}") } else { otherwise.to_string() };
    let _ = writeln!(body, "let clip = {};", or("gl_Position", "vec4f(0.0, 0.0, 0.0, 1.0)"));
    // Depth goes from 0 to 1 there, and lines are moved a little.
    body += "let nudge = bitcast<vec4f>(vc.i[0]);\n\
        var oPos = vec4f(clip.xy - nudge.xy * clip.w, (clip.z + clip.w) * 0.5, clip.w);\n";
    let _ = writeln!(body, "var oSize = vec4f({});", or("gl_PointSize", "1.0"));
    let none = "vec4f(0.0, 0.0, 0.0, 1.0)";
    for (n, name) in ["gl_FrontColor", "gl_FrontSecondaryColor", "gl_BackColor", "gl_BackSecondaryColor"].into_iter().enumerate() {
        let _ = writeln!(body, "var oD{n} = {};", or(name, none));
    }
    for n in 0..8 {
        let value = if s.coordinates >> n & 1 != 0 { format!("v_gl_TexCoord[{n}]") } else { none.into() };
        let _ = writeln!(body, "var oT{n} = {value};");
    }
    let fog = if has("gl_FogFragCoord") { "v_gl_FogFragCoord" } else { "0.0" };
    let _ = writeln!(body, "var oFog = vec4f({fog}, 0.0, 0.0, 1.0);");
    for (name, of, at) in varyings {
        let mut all = Vec::new();
        columns(of, &s.globals[name], true, &mut all);
        for (i, value) in all.into_iter().enumerate() {
            let _ = writeln!(body, "var oV{} = {value};", at + i as u32);
        }
    }
    for k in 0..2 {
        let value = if has("gl_ClipDistance") {
            let all: Vec<String> = (0..4).map(|i| format!("v_gl_ClipDistance[{}]", 4 * k + i)).collect();
            format!("vec4f({})", all.join(", "))
        } else {
            "vec4f(0.0)".into()
        };
        let _ = writeln!(body, "var oClip{k} = {value};");
    }
    let mut out = finished(s, body);
    out.vertex = true;
    out.attributes = slots.into_iter().collect();
    out.whole = own.iter().filter(|p| whole(&p.1)).flat_map(|(_, of, at)| *at..*at + registers(of)).map(|k| 1 << k).sum();
    Ok(out)
}

fn fragment_body(s: &emit::Stage, varyings: &[(String, Type, u32)], colors: &[(String, u32)], clipped: bool) -> Stage {
    let has = |name: &str| s.builtins.contains(name);
    let mut body = String::new();
    let mut needs = Vec::new();
    let mut need = |usage: u32, n: u32| {
        needs.push((usage, n));
        format!("in.s{usage}_{n}")
    };
    if has("gl_FragCoord") {
        // Rows are counted from the bottom.
        body += "f_gl_FragCoord = vec4f(in.position.x, bitcast<f32>(pc.i[0].x) - in.position.y, in.position.zw);\n";
    }
    if has("gl_PointCoord") {
        let _ = writeln!(body, "f_gl_PointCoord = {}.xy;", need(13, 0));
    }
    if has("gl_FrontFacing") {
        body += "f_gl_FrontFacing = front != (bitcast<f32>(pc.i[0].y) != 0.0);\n";
    }
    if has("gl_Color") {
        let _ = writeln!(body, "f_gl_Color = {};", need(10, 0));
    }
    if has("gl_SecondaryColor") {
        let _ = writeln!(body, "f_gl_SecondaryColor = {};", need(10, 1));
    }
    for n in 0..8 {
        if s.coordinates >> n & 1 != 0 {
            let _ = writeln!(body, "f_gl_TexCoord[{n}] = {};", need(5, n));
        }
    }
    if has("gl_FogFragCoord") {
        let _ = writeln!(body, "f_gl_FogFragCoord = {}.x;", need(11, 0));
    }
    for (name, of, at) in varyings {
        let usage = if whole(of) { 16 } else if s.flat.contains(name) { 15 } else { 12 };
        let mut from: Vec<String> = (0..registers(of)).map(|i| need(usage, at + i)).collect();
        let _ = writeln!(body, "{} = {};", s.globals[name], gathered(of, &mut from.drain(..)));
    }
    if clipped {
        // The planes that are on, which `gl_ClipDistance` says the sides of.
        let (first, second) = (need(14, 0), need(14, 1));
        for k in 0..8 {
            let from = if k < 4 { &first } else { &second };
            let part = &"xyzw"[k % 4..=k % 4];
            let _ = writeln!(body, "if (u32(bitcast<f32>(pc.i[0].w)) & {}u) != 0u && {from}.{part} < 0.0 {{ discard; }}", 1 << k);
        }
    }
    body += &s.init;
    if has("gl_FragDepth") {
        body += "f_gl_FragDepth = in.position.z;\n";
    }
    body += "f_main();\n";
    // `gl_FragColor` goes to every picture that is drawn to.
    for n in 0..8 {
        let color = if has("gl_FragData") {
            format!("f_gl_FragData[{n}]")
        } else if has("gl_FragColor") {
            "f_gl_FragColor".into()
        } else {
            // The program's own, at the place that was asked for or in order.
            let mut next = 0;
            let found = s.outputs.iter().find_map(|(name, of)| {
                let at = colors.iter().find(|c| &c.0 == name).map_or(next, |c| c.1);
                let long = registers(of);
                next = at + long;
                (at..at + long).contains(&n).then(|| {
                    let mut all = Vec::new();
                    columns(of, &s.globals[name], true, &mut all);
                    let one = all.swap_remove((n - at) as usize);
                    // The page takes the bits of whole numbers back out.
                    if whole(of) { format!("bitcast<vec4f>({one})") } else { one }
                })
            });
            found.unwrap_or_else(|| "vec4f(0.0)".into())
        };
        let _ = writeln!(body, "var oC{n} = {color};");
    }
    let depth = if has("gl_FragDepth") { "f_gl_FragDepth" } else { "0.0" };
    let _ = writeln!(body, "var oDepth = vec4f({depth});");
    let mut out = finished(s, body);
    out.needs = needs;
    out.depth = has("gl_FragDepth");
    out
}

/// Fill in the units of the samplers of a stage's text, which gives what is
/// read: the unit, the kind and how.
pub fn bind(stage: &Stage, units: &[u32]) -> (String, Vec<(u32, u32, &'static str)>) {
    let mut text = stage.text.clone();
    let mut samples = Vec::new();
    for (k, (kind, _)) in stage.samplers.iter().enumerate() {
        let unit = units.get(k).copied().unwrap_or(0).min(7);
        let slot = unit + if stage.vertex { 16 } else { 0 };
        text = text.replace(&format!("\u{a7}{k}\u{a7}"), &slot.to_string());
        // Textures of alpha only are white where they are kept.
        let colored = format!("vec4f(vec3f(bitcast<f32>(pc.i[{}].{})), 1.0)", 1 + unit / 4, &"xyzw"[(unit % 4) as usize..=(unit % 4) as usize]);
        let colored = if stage.vertex { "vec4f(1.0)".into() } else { colored };
        text = text.replace(&format!("\u{a7}c{k}\u{a7}"), &colored);
        for &(_, how) in stage.sampled.iter().filter(|s| s.0 == k as u32) {
            if !samples.contains(&(unit, *kind, how)) {
                samples.push((unit, *kind, how));
            }
        }
    }
    (text, samples)
}
