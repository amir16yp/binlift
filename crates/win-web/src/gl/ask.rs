//! What a program can ask of the state.

use super::*;

fn color(c: u32) -> Vec<f64> {
    [16, 8, 0, 24].map(|shift| (c >> shift & 255) as f64 / 255.0).to_vec()
}
fn real(v: &[f32]) -> Vec<f64> {
    v.iter().map(|v| *v as f64).collect()
}
fn whole(v: &[u32]) -> Vec<f64> {
    v.iter().map(|v| *v as f64).collect()
}
fn across(m: &Matrix) -> Vec<f64> {
    (0..16).map(|i| m[i / 4 + i % 4 * 4] as f64).collect()
}

/// Whether one of the program's arrays is on.
pub fn array_on(what: u32) -> Option<bool> {
    let g = gl();
    Some(match what {
        0x8074 => g.position.on,
        0x8075 => g.normal.on,
        0x8076 => g.color.on,
        0x8457 => g.fog.on,
        0x845e => g.second.on,
        0x8077 => g.indices.on,
        0x8078 => g.uv[g.client].on,
        0x8079 => g.edge.on,
        _ => return buffers::client_on(what),
    })
}
/// Whether a name stands for parts of 1, which are asked as whole numbers in
/// the range of these.
pub fn fraction(what: u32) -> bool {
    matches!(what, 0x8005 | 0x8459 | 0xb00 | 0xb02 | 0xb04 | 0xb53 | 0xb66 | 0xb70 | 0xb73 | 0xb80 | 0xbc2 | 0xc22)
}
pub fn to_whole(v: f64, part: bool) -> i32 {
    if part {
        (v * 2147483647.0) as i32
    } else {
        v.round() as i32
    }
}

pub fn values(what: u32) -> Option<Vec<f64>> {
    if let Some(v) = choose::values(what).or_else(|| raster::values(what)) {
        return Some(v);
    }
    let g = gl();
    let s = &g.settings;
    let array = |a: &Array| [a.size, a.kind, a.stride];
    Some(match what {
        0x80c8 => whole(&[s.blend.1]),
        0x80c9 => whole(&[s.blend.0]),
        0x80ca => whole(&[s.blend_alpha.1]),
        0x80cb => whole(&[s.blend_alpha.0]),
        0x8005 => real(&s.blend_color),
        0x8009 => whole(&[s.equation.0]),
        0x883d => whole(&[s.equation.1]),
        0x8459 => color(g.now.second),
        0x845a => whole(&[g.second.size]),
        0x845b => whole(&[g.second.kind]),
        0x845c => whole(&[g.second.stride]),
        0x845e => whole(&[g.second.on as u32]),
        0x8458 | 0x8457 => vec![x_glIsEnabled(what) as f64],
        0x8450 => whole(&[s.fog_source]),
        0x8453 => real(&[g.now.fog]),
        0x8454 => whole(&[g.fog.kind]),
        0x8455 => whole(&[g.fog.stride]),
        0x8126 => real(&[s.point_range.0]),
        0x8127 => real(&[s.point_range.1]),
        0x8128 => real(&[s.point_fade]),
        0x8129 => real(&s.attenuation),
        0x84fd => vec![15.0],
        0xb01 => real(&[g.index]),
        0xb02 => real(&g.now.normal),
        0xb03 => real(&g.now.uv[s.unit]),
        0xb12 | 0xb22 | 0x846d | 0x846e => vec![1.0, 64.0],
        0xb13 | 0xb23 => vec![1.0],
        0xb21 => real(&[s.line.0]),
        0xb25 => whole(&[s.line.2 as u32]),
        0xb26 => whole(&[s.line.1]),
        0xb30 => whole(&[lists::current().1]),
        0xb31 => vec![64.0],
        0xb32 => whole(&[s.list_base]),
        0xb33 => whole(&[lists::current().0]),
        0xb43 => whole(&[g.now.edge as u32]),
        0xb10 | 0xb20 | 0xb24 | 0xb41 | 0xb42 | 0xbd0 | 0xbf1 | 0xbf2 | 0xc60..=0xc63 | 0xd80 | 0xd90..=0xd98 | 0xdb0..=0xdb8
        | 0xde0 | 0x2a01 | 0x2a02 | 0x3000..=0x3005 | 0x4000..=0x4007 | 0x8037 | 0x803a | 0x806f | 0x8074..=0x8079 | 0x809d
        | 0x809e | 0x809f | 0x80a0 | 0x8513 => vec![x_glIsEnabled(what) as f64],
        0xb51 => whole(&[s.model.0 as u32]),
        0xb52 => whole(&[s.model.1 as u32]),
        0x81f8 => whole(&[if s.model.2 { 0x81fa } else { 0x81f9 }]),
        0xb53 => color(s.ambient),
        0xb55 => whole(&[s.tracks.0]),
        0xb56 => whole(&[s.tracks.1]),
        0xb61 => vec![s.fog_index as f64],
        0xb62 => real(&[s.fog.1]),
        0xb63 => real(&[s.fog.2]),
        0xb64 => real(&[s.fog.3]),
        0xb65 => whole(&[s.fog.0]),
        0xb66 => color(s.fog.4),
        0x855a => whole(&[s.fog_by]),
        0xb80 => real(&s.accumulated),
        0xb91 => whole(&[s.clear.2]),
        0xb92 => whole(&[s.stencil[0]]),
        0xb93 => vec![s.stencil[2] as i32 as f64],
        0xb94..=0xb96 => whole(&[s.stencil[(4 + what - 0xb94) as usize]]),
        0xb97 => whole(&[s.stencil[1]]),
        0x8800 => whole(&[s.stencil_back[0]]),
        0x8801..=0x8803 => whole(&[s.stencil_back[(4 + what - 0x8801) as usize]]),
        0x8ca3 => whole(&[s.stencil_back[1]]),
        0x8ca4 => vec![s.stencil_back[2] as i32 as f64],
        0x8ca5 => vec![s.stencil_back[3] as i32 as f64],
        0xb98 => vec![s.stencil[3] as i32 as f64],
        0xba3 => vec![g.stacks[0].len() as f64],
        0xba4 => vec![g.stacks[1].len() as f64],
        0xba5 => vec![g.stacks[2 + s.unit].len() as f64],
        0xbb0 => vec![g.saved.len() as f64],
        0xbb1 => vec![forms::depth() as f64],
        0xbf0 => whole(&[s.logic]),
        0xc00 | 0xc30 | 0xc33 | 0xd51 => vec![0.0],
        0xc01 => whole(&[s.buffers.0]),
        0xc02 => whole(&[s.buffers.1]),
        0xc20 => real(&[s.clear_index]),
        0xc21 => vec![s.index_mask as i32 as f64],
        0xc31 | 0xc32 => vec![1.0],
        0xc50..=0xc54 => whole(&[s.hints[(what - 0xc50) as usize]]),
        0x8192 => whole(&[s.hints[5]]),
        0x84ef => whole(&[s.hints[6]]),
        0xcb0..=0xcb9 => vec![pixels::map_size((what - 0xcb0) as usize) as f64],
        0xcf0..=0xcf5 | 0x806d | 0x806e => vec![g.unpack.get(what) as f64],
        0xd00..=0xd05 | 0x806b | 0x806c => vec![g.pack.get(what) as f64],
        0xd10..=0xd1f => s.transfer.get(what),
        0xd30 => vec![30.0],
        0xd34 => vec![65536.0],
        0xd35 | 0xd3b => vec![16.0],
        0xd37 => vec![128.0],
        0xd50 => vec![4.0],
        0xd55 => vec![8.0],
        0xd58..=0xd5b => vec![16.0],
        0xdd0 => vec![s.grid.one.1 as f64, s.grid.one.2 as f64],
        0xdd1 => vec![s.grid.one.0 as f64],
        0xdd2 => s.grid.two.iter().flat_map(|g| [g.1 as f64, g.2 as f64]).collect(),
        0xdd3 => s.grid.two.iter().map(|g| g.0 as f64).collect(),
        0x2a00 => real(&[s.offset.1]),
        0x8038 => real(&[s.offset.0]),
        0x8068 => whole(&[s.units[s.unit].bound[0]]),
        0x806a => whole(&[s.units[s.unit].bound[3]]),
        0x8073 => vec![DEEPEST as f64],
        0x807a..=0x807c => whole(&[array(&g.position)[(what - 0x807a) as usize]]),
        0x807e..=0x807f => whole(&[array(&g.normal)[(what - 0x807d) as usize]]),
        0x8081..=0x8083 => whole(&[array(&g.color)[(what - 0x8081) as usize]]),
        0x8085..=0x8086 => whole(&[array(&g.indices)[(what - 0x8084) as usize]]),
        0x8088..=0x808a => whole(&[array(&g.uv[g.client])[(what - 0x8088) as usize]]),
        0x808c => whole(&[g.edge.stride]),
        0x80aa => real(&[s.coverage.0]),
        0x80ab => whole(&[s.coverage.1 as u32]),
        0x84e3 => across(top(0x1700)),
        0x84e4 => across(top(0x1701)),
        0x84e5 => across(top(0x1702)),
        _ => return None,
    })
}

/// Give values in one of three types.
fn give(to: u32, values: Option<Vec<f64>>, kind: u32, part: bool) {
    let Some(values) = values else { return wrong(INVALID_ENUM) };
    for (i, v) in values.into_iter().enumerate() {
        let i = i as u32;
        match kind {
            0x1404 => write(to + 4 * i, to_whole(v, part)),
            0x1406 => write(to + 4 * i, v as f32),
            _ => write(to + 8 * i, v),
        }
    }
}

fn light(n: u32, what: u32) -> Option<Vec<f64>> {
    let l = set().lights.get(n.wrapping_sub(0x4000) as usize)?;
    Some(match what {
        0x1200 => real(&l.ambient),
        0x1201 => real(&l.diffuse),
        0x1202 => real(&l.specular),
        0x1203 => real(&l.position),
        0x1204 => real(&l.aim),
        0x1205 => real(&[l.exponent]),
        0x1206 => real(&[l.cutoff]),
        0x1207..=0x1209 => real(&[l.fade[(what - 0x1207) as usize]]),
        _ => return None,
    })
}
//= void glGetLightfv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetLightfv(n: u32, what: u32, to: u32) {
    give(to, light(n, what), 0x1406, false);
}
//= void glGetLightiv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetLightiv(n: u32, what: u32, to: u32) {
    give(to, light(n, what), 0x1404, what < 0x1203);
}

fn material(face: u32, what: u32) -> Option<Vec<f64>> {
    let s = set();
    let back = match face {
        0x404 => 0,
        0x405 => 1,
        _ => return None,
    };
    if s.on.contains(&0xb57) {
        settle();
    }
    let m = &set().materials[back];
    Some(match what {
        0x1201 => real(&m[..4]),
        0x1200 => real(&m[4..8]),
        0x1202 => real(&m[8..12]),
        0x1600 => real(&m[12..16]),
        0x1601 => real(&m[16..17]),
        0x1603 => real(&m[17..20]),
        _ => return None,
    })
}
//= void glGetMaterialfv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetMaterialfv(face: u32, what: u32, to: u32) {
    give(to, material(face, what), 0x1406, false);
}
//= void glGetMaterialiv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetMaterialiv(face: u32, what: u32, to: u32) {
    give(to, material(face, what), 0x1404, !matches!(what, 0x1601 | 0x1603));
}

fn combined(target: u32, what: u32) -> Option<Vec<f64>> {
    let e = &unit().environment;
    Some(match (target, what) {
        (0x8500, 0x8501) => real(&[e.bias]),
        (0x2300, 0x2200) => whole(&[e.mode]),
        (0x2300, 0x2201) => color(e.color),
        (0x2300, 0x8571 | 0x8572) => whole(&[e.combine[(what - 0x8571) as usize].0]),
        (0x2300, 0x8580..=0x8582) => whole(&[e.combine[0].1[(what - 0x8580) as usize]]),
        (0x2300, 0x8588..=0x858a) => whole(&[e.combine[1].1[(what - 0x8588) as usize]]),
        (0x2300, 0x8590..=0x8592) => whole(&[e.combine[0].2[(what - 0x8590) as usize]]),
        (0x2300, 0x8598..=0x859a) => whole(&[e.combine[1].2[(what - 0x8598) as usize]]),
        (0x2300, 0x8573) => real(&[e.combine[0].3]),
        (0x2300, 0xd1c) => real(&[e.combine[1].3]),
        _ => return None,
    })
}
//= void glGetTexEnvfv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetTexEnvfv(target: u32, what: u32, to: u32) {
    give(to, combined(target, what), 0x1406, false);
}
//= void glGetTexEnviv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetTexEnviv(target: u32, what: u32, to: u32) {
    give(to, combined(target, what), 0x1404, what == 0x2201);
}

fn generated(coordinate: u32, what: u32) -> Option<Vec<f64>> {
    let g = unit().generators.get(coordinate.wrapping_sub(0x2000) as usize)?;
    Some(match what {
        0x2500 => whole(&[g.mode]),
        0x2501 => real(&g.object),
        0x2502 => real(&g.eye),
        _ => return None,
    })
}
//= void glGetTexGenfv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetTexGenfv(coordinate: u32, what: u32, to: u32) {
    give(to, generated(coordinate, what), 0x1406, false);
}
//= void glGetTexGendv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetTexGendv(coordinate: u32, what: u32, to: u32) {
    give(to, generated(coordinate, what), 0x140a, false);
}
//= void glGetTexGeniv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetTexGeniv(coordinate: u32, what: u32, to: u32) {
    give(to, generated(coordinate, what), 0x1404, false);
}

fn texture(name: u32, what: u32) -> Option<Vec<f64>> {
    let (kind, _) = target(name)?;
    let t = bound(kind);
    Some(match what {
        0x2800 => whole(&[t.filter.1]),
        0x2801 => whole(&[t.filter.0]),
        0x2802 => whole(&[t.wrap.0]),
        0x2803 => whole(&[t.wrap.1]),
        0x8072 => whole(&[t.deep]),
        0x1004 => color(t.border),
        0x8066 => real(&[t.priority]),
        0x8067 => vec![1.0],
        0x813a..=0x813d => real(&[t.levels_used[(what - 0x813a) as usize]]),
        0x84fe => whole(&[t.anisotropy]),
        0x8191 => whole(&[t.automatic as u32]),
        0x884b => whole(&[if t.depth_mode == 0 { 0x1909 } else { t.depth_mode }]),
        0x884c => whole(&[t.compare.0]),
        0x884d => whole(&[if t.compare.1 == 0 { 0x203 } else { t.compare.1 }]),
        0x8501 => real(&[t.bias]),
        _ => return None,
    })
}
//= void glGetTexParameterfv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetTexParameterfv(target: u32, what: u32, to: u32) {
    give(to, texture(target, what), 0x1406, false);
}
//= void glGetTexParameteriv(i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetTexParameteriv(target: u32, what: u32, to: u32) {
    give(to, texture(target, what), 0x1404, matches!(what, 0x1004 | 0x8066));
}
//= void glGetTexLevelParameterfv(i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetTexLevelParameterfv(name: u32, level: u32, what: u32, to: u32) {
    x_glGetTexLevelParameteriv(name, level, what, to);
    write(to, read::<i32>(to) as f32);
}
//= i8 glAreTexturesResident(i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_glAreTexturesResident(count: i32, names: u32, _to: u32) -> i8 {
    if count < 0 {
        wrong(INVALID_VALUE);
        return 0;
    }
    // All are where they are drawn from, and then nothing is written.
    let there = (0..count as u32).all(|i| gl().textures.contains_key(&read(names + 4 * i)));
    if !there {
        wrong(INVALID_VALUE);
    }
    there as i8
}

//= void glGetClipPlane(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetClipPlane(n: u32, to: u32) {
    give(to, set().planes.get(n.wrapping_sub(0x3000) as usize).map(|p| real(p)), 0x140a, false);
}
//= void glGetPointerv(i32, ptr)
#[no_mangle]
pub extern "C" fn x_glGetPointerv(what: u32, to: u32) {
    let g = gl();
    let (feedback, select) = choose::buffers();
    let at = match what {
        0x808e => g.position.at,
        0x808f => g.normal.at,
        0x8090 => g.color.at,
        0x8091 => g.indices.at,
        0x8092 => g.uv[g.client].at,
        0x845d => g.second.at,
        0x8456 => g.fog.at,
        0x8093 => g.edge.at,
        0xdf0 => feedback,
        0xdf3 => select,
        _ => match buffers::pointer(what) {
            Some(at) => at,
            None => return wrong(INVALID_ENUM),
        },
    };
    write(to, at);
}
//= void glGetPolygonStipple(ptr)
#[no_mangle]
pub extern "C" fn x_glGetPolygonStipple(to: u32) {
    let all: Vec<f64> = set().stipple.iter().flat_map(|row| (0..32).map(move |x| (row >> (31 - x) & 1) as f64)).collect();
    pixels::give_plain(&all, [32, 32, 1], 0x1900, pixels::BITMAP, to, false);
}
