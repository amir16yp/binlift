// The work on one pixel of the Nintendo 64's graphics processor, as in
// `rdp.rs`. A pixel of `color` is what the frame buffer holds, of whichever
// size; one of `depth` is a stored depth.

const ZERO = vec4<i32>(0);
const ONE = vec4<i32>(256);

// Words of the state.
const OTHER_HIGH = 0u;
const OTHER_LOW = 1u;
const COMBINE_HIGH = 2u;
const COMBINE_LOW = 3u;
const FILL = 4u;
const FOG = 5u;
const BLEND = 6u;
const PRIMITIVE = 7u;
const ENVIRONMENT = 8u;
const PRIMITIVE_LOD = 9u;
const PRIMITIVE_DEPTH = 10u;
const SIZE = 11u;
const TMEM = 12u;
const ADDRESS = 13u;
const TILES = 14u;

// Where the state of the current primitive is.
var<private> state: u32;

fn word(n: u32) -> u32 {
    return data[state + n];
}

fn rgba(v: u32) -> vec4<i32> {
    return vec4<i32>(i32(v >> 24u), i32((v >> 16u) & 255u), i32((v >> 8u) & 255u), i32(v & 255u));
}

fn tmem(at: u32) -> u32 {
    return (data[word(TMEM) + at / 4u] >> (24u - 8u * (at % 4u))) & 255u;
}

struct Tile {
    format: u32,
    size: u32,
    line: u32,
    address: u32,
    palette: u32,
    s: u32,
    t: u32,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

fn tile_of(n: u32) -> Tile {
    let at = TILES + 11u * n;
    return Tile(
        word(at), word(at + 1u), word(at + 2u), word(at + 3u), word(at + 4u), word(at + 5u), word(at + 6u),
        i32(word(at + 7u)), i32(word(at + 8u)), i32(word(at + 9u)), i32(word(at + 10u)),
    );
}

// A coordinate in the tile, with its 5 bits of fraction.
fn apply(bits: u32, value: i32, low: i32, high: i32) -> i32 {
    let shift = bits & 15u;
    var v: i32;
    if shift <= 10u {
        v = value >> shift;
    } else {
        v = value << (16u - shift);
    }
    v -= low << 3u;
    if (bits & 0x200u) != 0u || ((bits >> 4u) & 15u) == 0u {
        return clamp(v, 0, max(high - low, 0) << 3u);
    }
    return v;
}

// A whole texel number, repeated or mirrored.
fn repeated(bits: u32, value: i32) -> u32 {
    var n = value;
    let mask = min((bits >> 4u) & 15u, 10u);
    if mask != 0u {
        if (bits & 0x100u) != 0u && ((n >> mask) & 1) != 0 {
            n = ~n;
        }
        n &= (1 << mask) - 1;
    }
    return u32(n);
}

fn five_bits(v: u32) -> vec4<i32> {
    let parts = vec3<i32>(i32((v >> 11u) & 31u), i32((v >> 6u) & 31u), i32((v >> 1u) & 31u));
    return vec4<i32>((parts << vec3<u32>(3u)) | (parts >> vec3<u32>(2u)), i32(v & 1u) * 255);
}

fn intensity(i: u32, a: u32) -> vec4<i32> {
    return vec4<i32>(i32(i), i32(i), i32(i), i32(a));
}

fn looked_up(index: u32) -> vec4<i32> {
    let e = 0x800u + index * 8u;
    let v = (tmem(e) << 8u) | tmem(e + 1u);
    if ((word(OTHER_HIGH) >> 14u) & 1u) != 0u {
        return intensity(v >> 8u, v & 255u);
    }
    return five_bits(v);
}

fn texel(t: Tile, across: i32, down: i32) -> vec4<i32> {
    let s = repeated(t.s, across);
    let u = repeated(t.t, down);
    var swap = 0u;
    if (u & 1u) != 0u {
        swap = 4u;
    }
    let line = (t.address + t.line * u) * 8u;
    let palette = ((word(OTHER_HIGH) >> 15u) & 1u) != 0u;
    switch t.size {
        case 0u: {
            let b = tmem(((line + s / 2u) ^ swap) & 0xfffu);
            var v = b & 15u;
            if (s & 1u) == 0u {
                v = b >> 4u;
            }
            if palette {
                return looked_up(t.palette * 16u + v);
            }
            if t.format == 3u {
                let i = v >> 1u;
                return intensity((i << 5u) | (i << 2u) | (i >> 1u), (v & 1u) * 255u);
            }
            return intensity(v * 17u, v * 17u);
        }
        case 1u: {
            let v = tmem(((line + s) ^ swap) & 0xfffu);
            if palette {
                return looked_up(v);
            }
            if t.format == 3u {
                return intensity((v >> 4u) * 17u, (v & 15u) * 17u);
            }
            return intensity(v, v);
        }
        case 2u: {
            let v = (tmem(((line + s * 2u) ^ swap) & 0xfffu) << 8u) | tmem(((line + s * 2u + 1u) ^ swap) & 0xfffu);
            if t.format == 3u {
                return intensity(v >> 8u, v & 255u);
            }
            return five_bits(v);
        }
        default: {
            let first = ((line + s * 2u) ^ swap) & 0x7ffu;
            return vec4<i32>(i32(tmem(first)), i32(tmem(first + 1u)), i32(tmem(first + 0x800u)), i32(tmem(first + 0x801u)));
        }
    }
}

fn sample_tile(n: u32, st: vec2<i32>) -> vec4<i32> {
    let t = tile_of(n);
    let s = apply(t.s, st.x, t.left, t.right);
    let v = apply(t.t, st.y, t.top, t.bottom);
    let across = s >> 5u;
    let down = v >> 5u;
    if ((word(OTHER_HIGH) >> 13u) & 1u) == 0u {
        return texel(t, across, down);
    }
    var fs = s & 31;
    var ft = v & 31;
    var b = texel(t, across + 1, down);
    var c = texel(t, across, down + 1);
    var corner: vec4<i32>;
    if fs + ft < 32 {
        corner = texel(t, across, down);
    } else {
        corner = texel(t, across + 1, down + 1);
        fs = 32 - fs;
        ft = 32 - ft;
        let other = b;
        b = c;
        c = other;
    }
    return clamp(corner + (((b - corner) * fs + (c - corner) * ft + 16) >> vec4<u32>(5u)), ZERO, vec4<i32>(255));
}

fn common_input(n: u32, combined: vec4<i32>, t0: vec4<i32>, t1: vec4<i32>, shaded: vec4<i32>) -> vec4<i32> {
    switch n {
        case 0u: { return combined; }
        case 1u: { return t0; }
        case 2u: { return t1; }
        case 3u: { return rgba(word(PRIMITIVE)); }
        case 4u: { return shaded; }
        case 5u: { return rgba(word(ENVIRONMENT)); }
        default: { return ZERO; }
    }
}

fn combine(cycle: u32, combined: vec4<i32>, t0: vec4<i32>, t1: vec4<i32>, shaded: vec4<i32>) -> vec4<i32> {
    let a = word(COMBINE_HIGH);
    let b = word(COMBINE_LOW);
    var ra = (a >> 5u) & 15u;
    var rb = (b >> 24u) & 15u;
    var rc = a & 31u;
    var rd = (b >> 6u) & 7u;
    var aa = (b >> 21u) & 7u;
    var ab = (b >> 3u) & 7u;
    var ac = (b >> 18u) & 7u;
    var ad = b & 7u;
    if cycle == 0u {
        ra = (a >> 20u) & 15u;
        rb = (b >> 28u) & 15u;
        rc = (a >> 15u) & 31u;
        rd = (b >> 15u) & 7u;
        aa = (a >> 12u) & 7u;
        ab = (b >> 12u) & 7u;
        ac = (a >> 9u) & 7u;
        ad = (b >> 9u) & 7u;
    }
    var pa = common_input(ra, combined, t0, t1, shaded);
    if ra == 6u {
        pa = ONE;
    }
    let pb = common_input(rb, combined, t0, t1, shaded);
    var pc = ZERO;
    let lod = i32(word(PRIMITIVE_LOD));
    switch rc {
        case 0u, 1u, 2u, 3u, 4u, 5u: { pc = common_input(rc, combined, t0, t1, shaded); }
        case 7u: { pc = vec4<i32>(combined.a); }
        case 8u: { pc = vec4<i32>(t0.a); }
        case 9u: { pc = vec4<i32>(t1.a); }
        case 10u: { pc = vec4<i32>(rgba(word(PRIMITIVE)).a); }
        case 11u: { pc = vec4<i32>(shaded.a); }
        case 12u: { pc = vec4<i32>(rgba(word(ENVIRONMENT)).a); }
        case 14u: { pc = vec4<i32>(lod); }
        default: {}
    }
    var pd = common_input(rd, combined, t0, t1, shaded);
    if rd == 6u {
        pd = ONE;
    }
    var alphas = vec3<i32>(0);
    let which = vec3<u32>(aa, ab, ad);
    for (var i = 0u; i < 3u; i++) {
        alphas[i] = common_input(which[i], combined, t0, t1, shaded).a;
        if which[i] == 6u {
            alphas[i] = 256;
        }
    }
    var factor = 0;
    if ac >= 1u && ac <= 5u {
        factor = common_input(ac, combined, t0, t1, shaded).a;
    } else if ac == 6u {
        factor = lod;
    }
    var out = (((pa - pb) * pc + 128) >> vec4<u32>(8u)) + pd;
    out.a = (((alphas.x - alphas.y) * factor + 128) >> 8u) + alphas.z;
    return clamp(out, ZERO, vec4<i32>(255));
}

fn blend_colour(n: u32, pixel: vec4<i32>, memory: vec4<i32>) -> vec4<i32> {
    switch n {
        case 0u: { return pixel; }
        case 1u: { return memory; }
        case 2u: { return rgba(word(BLEND)); }
        default: { return rgba(word(FOG)); }
    }
}

// One stage of the blender: `(p * a + m * b) / (a + b)`.
fn blend(stage: u32, pixel: vec4<i32>, alpha: i32, shade_alpha: i32, memory: vec4<i32>) -> vec4<i32> {
    let low = word(OTHER_LOW);
    let p = blend_colour((low >> (30u - 2u * stage)) & 3u, pixel, memory);
    let m = blend_colour((low >> (22u - 2u * stage)) & 3u, pixel, memory);
    var a = 0;
    switch (low >> (26u - 2u * stage)) & 3u {
        case 0u: { a = alpha; }
        case 1u: { a = rgba(word(FOG)).a; }
        case 2u: { a = shade_alpha; }
        default: {}
    }
    var b = 0;
    switch (low >> (18u - 2u * stage)) & 3u {
        case 0u: { b = 255 - a; }
        case 1u: { b = memory.a; }
        case 2u: { b = 255; }
        default: {}
    }
    let sum = max(a + b, 1);
    var v = clamp((p * a + m * b + sum / 2) / sum, ZERO, vec4<i32>(255));
    v.a = alpha;
    return v;
}

fn read_memory() -> vec4<i32> {
    switch word(SIZE) {
        case 2u: { return five_bits(color); }
        case 3u: { return rgba(color); }
        default: { return intensity(color, 255u); }
    }
}

fn write_memory(c: vec4<i32>) {
    let v = vec4<u32>(c) & vec4<u32>(255u);
    switch word(SIZE) {
        case 2u: { color = ((v.r >> 3u) << 11u) | ((v.g >> 3u) << 6u) | ((v.b >> 3u) << 1u) | 1u; }
        case 3u: { color = (v.r << 24u) | (v.g << 16u) | (v.b << 8u) | 0xe0u; }
        default: { color = v.r; }
    }
}

fn fill_pixel(x: i32, y: i32) {
    let at = u32(y) * globals.width + u32(x);
    let fill = word(FILL);
    switch word(SIZE) {
        case 2u: {
            let odd = ((word(ADDRESS) >> 1u) + at) & 1u;
            color = (fill >> (16u - 16u * odd)) & 0xffffu;
        }
        case 3u: { color = fill; }
        default: {
            let n = (word(ADDRESS) + at) & 3u;
            color = (fill >> (24u - 8u * n)) & 255u;
        }
    }
}

fn unpack_depth(v: u32) -> u32 {
    var shifts = array<u32, 8>(6u, 5u, 4u, 3u, 2u, 1u, 0u, 0u);
    var bases = array<u32, 8>(0u, 0x20000u, 0x30000u, 0x38000u, 0x3c000u, 0x3e000u, 0x3f000u, 0x3f800u);
    let e = v >> 13u;
    return bases[e] + (((v >> 2u) & 0x7ffu) << shifts[e]);
}

fn pack_depth(z: u32) -> u32 {
    var shifts = array<u32, 8>(6u, 5u, 4u, 3u, 2u, 1u, 0u, 0u);
    let e = min(countLeadingZeros(~(z << 14u)), 7u);
    return (e << 13u) | (((z >> shifts[e]) & 0x7ffu) << 2u);
}

struct Source {
    shaded: vec4<i32>,
    textured: bool,
    st: vec2<i32>,
    z: u32,
}

// Everything that happens to a pixel in the modes of one and two cycles.
fn draw(p: Source, slope: u32) {
    let high = word(OTHER_HIGH);
    let low = word(OTHER_LOW);
    var z = p.z;
    if ((low >> 2u) & 1u) != 0u {
        z = word(PRIMITIVE_DEPTH);
    }
    if ((low >> 4u) & 1u) != 0u {
        let stored = unpack_depth(depth);
        var passes = z < stored;
        if ((low >> 10u) & 3u) == 3u {
            passes = max(z, stored) - min(z, stored) <= slope + 16u;
        }
        if !passes {
            return;
        }
    }
    let two = ((high >> 20u) & 3u) == 1u;
    var t0 = ZERO;
    var t1 = ZERO;
    if p.textured {
        t0 = sample_tile(0u, p.st);
        if two {
            t1 = sample_tile(1u, p.st);
        }
    }
    var out: vec4<i32>;
    if two {
        let first = combine(0u, ZERO, t0, t1, p.shaded);
        out = combine(1u, first, t1, t0, p.shaded);
    } else {
        out = combine(1u, ZERO, t0, t1, p.shaded);
    }
    var alpha = out.a;
    if (low & 1u) != 0u && alpha < max(rgba(word(BLEND)).a, 1) {
        return;
    }
    if ((low >> 12u) & 1u) != 0u {
        if alpha < 128 {
            return;
        }
        alpha = 255;
    }
    var memory = ZERO;
    if ((low >> 6u) & 1u) != 0u {
        memory = read_memory();
    }
    var result = out;
    var stage = 0u;
    if two {
        result = blend(0u, result, alpha, p.shaded.a, memory);
        stage = 1u;
    }
    if ((low >> 14u) & 1u) != 0u {
        result = blend(stage, result, alpha, p.shaded.a, memory);
    } else {
        switch (low >> (30u - 2u * stage)) & 3u {
            case 1u: { result = memory; }
            case 2u: { result = rgba(word(BLEND)); }
            case 3u: { result = rgba(word(FOG)); }
            default: {}
        }
    }
    write_memory(result);
    if ((low >> 5u) & 1u) != 0u {
        depth = pack_depth(z);
    }
}

// Bits 16 to 47 of the product of two signed numbers.
fn product(a: i32, b: i32) -> i32 {
    let x = bitcast<u32>(a);
    let y = bitcast<u32>(b);
    let ll = (x & 0xffffu) * (y & 0xffffu);
    let lh = (x & 0xffffu) * (y >> 16u);
    let hl = (x >> 16u) * (y & 0xffffu);
    let middle = (ll >> 16u) + (lh & 0xffffu) + (hl & 0xffffu);
    let lower = (ll & 0xffffu) | (middle << 16u);
    var upper = (x >> 16u) * (y >> 16u) + (lh >> 16u) + (hl >> 16u) + (middle >> 16u);
    if a < 0 {
        upper -= y;
    }
    if b < 0 {
        upper -= x;
    }
    return bitcast<i32>((lower >> 16u) | (upper << 16u));
}

// A gradient at `at`, so many lines down and so far right of the major edge.
fn gradient(at: u32, lines: i32, across: i32) -> i32 {
    return bitcast<i32>(data[at]) + bitcast<i32>(data[at + 2u]) * lines + product(bitcast<i32>(data[at + 1u]), across);
}

// `value * 32768 / by`, towards zero and no further than 16 bits reach.
fn divided(value: i32, by: i32) -> i32 {
    let w = u32(max(by, 1));
    let v = bitcast<u32>(value);
    var magnitude = v;
    if value < 0 {
        magnitude = 0u - v;
    }
    var q = 32768u;
    if magnitude / w == 0u {
        var r = magnitude;
        q = 0u;
        for (var i = 0u; i < 15u; i++) {
            r <<= 1u;
            q <<= 1u;
            if r >= w {
                r -= w;
                q |= 1u;
            }
        }
    }
    if value < 0 {
        return -i32(q);
    }
    return min(i32(q), 32767);
}

// The pixel that an edge is left of on a line, rounded up, and the lower half of
// its position in 16.16. The edge starts at `start` and moves `step` in a line,
// for `quarters` of a line.
fn along(start: i32, step: i32, quarters: i32) -> vec2<i32> {
    // The product in 64 bits, from that of `product` and the bits below it.
    let low = bitcast<u32>(step) * bitcast<u32>(quarters);
    let middle = bitcast<u32>(product(step, quarters));
    var high = middle >> 16u;
    if (step < 0) != (quarters < 0) && step != 0 && quarters != 0 {
        high |= 0xffff0000u;
    }
    // Quarter it, add the start, and round up to a whole pixel.
    var sum_low = (low >> 2u) | (high << 30u);
    var sum_high = bitcast<u32>(bitcast<i32>(high) >> 2u);
    var add = bitcast<u32>(start);
    sum_low += add;
    sum_high += u32(sum_low < add) + bitcast<u32>(start >> 31u);
    let position = sum_low;
    sum_low += 0xffffu;
    sum_high += u32(sum_low < 0xffffu);
    return vec2<i32>(bitcast<i32>((sum_low >> 16u) | (sum_high << 16u)), bitcast<i32>(position));
}

fn triangle(record: u32, x: i32, y: i32) {
    let flags = prims[record + 6u];
    let top = bitcast<i32>(prims[record + 7u]);
    let middle = bitcast<i32>(prims[record + 9u]);
    let low = bitcast<i32>(prims[record + 11u]);
    // The span of this line.
    let sampled = min(max(y * 4, top), low - 1);
    let start = (top >> 2u) << 2u;
    let major = along(bitcast<i32>(prims[record + 14u]), bitcast<i32>(prims[record + 15u]), sampled - start);
    var minor: vec2<i32>;
    if sampled < middle {
        minor = along(bitcast<i32>(prims[record + 16u]), bitcast<i32>(prims[record + 17u]), sampled - start);
    } else {
        minor = along(bitcast<i32>(prims[record + 12u]), bitcast<i32>(prims[record + 13u]), sampled - middle);
    }
    var first = minor.x;
    var past = major.x;
    if prims[record + 18u] != 0u {
        first = major.x;
        past = minor.x;
    }
    if x < max(first, bitcast<i32>(prims[record + 19u])) || x >= min(past, bitcast<i32>(prims[record + 20u])) {
        return;
    }
    if ((word(OTHER_HIGH) >> 20u) & 3u) == 3u {
        fill_pixel(x, y);
        return;
    }
    let across = bitcast<i32>((u32(x) << 16u) - bitcast<u32>(major.y));
    // Counted from the line the triangle starts in.
    let lines = y - (top >> 2u);
    let at = prims[record + 8u];
    var source = Source(ZERO, false, vec2<i32>(0), 0u);
    if (flags & 1u) != 0u {
        for (var i = 0u; i < 4u; i++) {
            source.shaded[i] = clamp(gradient(at + 3u * i, lines, across) >> 16u, 0, 255);
        }
    }
    if (flags & 2u) != 0u {
        let s = gradient(at + 12u, lines, across);
        let t = gradient(at + 15u, lines, across);
        let w = gradient(at + 18u, lines, across);
        source.textured = true;
        if ((word(OTHER_HIGH) >> 19u) & 1u) != 0u {
            source.st = vec2<i32>(divided(s, w), divided(t, w));
        } else {
            source.st = vec2<i32>(s >> 16u, t >> 16u);
        }
    }
    source.z = u32(clamp(gradient(at + 21u, lines, across) >> 13u, 0, 0x3ffff));
    draw(source, prims[record + 10u]);
}

fn shade(record: u32, x: i32, y: i32) {
    if x < i32(prims[record + 2u]) || x >= i32(prims[record + 3u]) || y < i32(prims[record + 4u]) || y >= i32(prims[record + 5u]) {
        return;
    }
    state = prims[record + 1u];
    let kind = prims[record];
    if kind == 0u {
        triangle(record, x, y);
        return;
    }
    if ((word(OTHER_HIGH) >> 20u) & 3u) == 3u && kind == 1u {
        fill_pixel(x, y);
        return;
    }
    var source = Source(ZERO, false, vec2<i32>(0), 0u);
    if kind == 1u {
        draw(source, 0u);
        return;
    }
    // Where the rectangle starts, its coordinates there and their steps.
    var across = x - bitcast<i32>(prims[record + 6u]);
    var down = y - bitcast<i32>(prims[record + 7u]);
    if prims[record + 12u] != 0u {
        let other = across;
        across = down;
        down = other;
    }
    let s = bitcast<i32>(prims[record + 8u]) + ((bitcast<i32>(prims[record + 10u]) * across) >> 5u);
    let t = bitcast<i32>(prims[record + 9u]) + ((bitcast<i32>(prims[record + 11u]) * down) >> 5u);
    if kind == 3u {
        let tile = tile_of(0u);
        let u = apply(tile.s, s, tile.left, tile.right);
        let v = apply(tile.t, t, tile.top, tile.bottom);
        let c = texel(tile, u >> 5u, v >> 5u);
        if (word(OTHER_LOW) & 1u) == 0u || c.a != 0 {
            write_memory(c);
        }
        return;
    }
    source.textured = true;
    source.st = vec2<i32>(s, t);
    draw(source, 0u);
}
