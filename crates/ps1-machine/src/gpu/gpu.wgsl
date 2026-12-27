// The work on one pixel of the PlayStation's graphics processor, as in
// `gpu.rs`. `color` is video memory, a halfword of it in each word.

// The record of the current primitive.
var<private> primitive: u32;

fn word(n: u32) -> u32 {
    return prims[primitive + n];
}

fn signed(n: u32) -> i32 {
    return bitcast<i32>(prims[primitive + n]);
}

fn flag(n: u32) -> bool {
    return ((word(1u) >> n) & 1u) != 0u;
}

fn video(x: u32, y: u32) -> u32 {
    return colors[(y % 512u) * 1024u + x % 1024u];
}

fn texel(u_in: i32, v_in: i32) -> u32 {
    let window = word(3u);
    let mx = window & 31u;
    let my = (window >> 5u) & 31u;
    let ox = (window >> 10u) & 31u;
    let oy = (window >> 15u) & 31u;
    let u = (u32(u_in) & 0xffu & ~(mx * 8u)) | ((ox & mx) * 8u);
    let v = (u32(v_in) & 0xffu & ~(my * 8u)) | ((oy & my) * 8u);
    let mode = word(2u);
    let bx = (mode & 15u) * 64u;
    let by = ((mode >> 4u) & 1u) * 256u;
    let clut = word(4u);
    let cx = (clut & 0x3fu) * 16u;
    let cy = (clut >> 6u) & 0x1ffu;
    switch (mode >> 7u) & 3u {
        case 0u: { return video(cx + ((video(bx + u / 4u, by + v) >> (4u * (u & 3u))) & 15u), cy); }
        case 1u: { return video(cx + ((video(bx + u / 2u, by + v) >> (8u * (u & 1u))) & 255u), cy); }
        default: { return video(bx + u, by + v); }
    }
}

fn pixel(x: i32, y: i32, rgb: vec3<i32>, uv: vec2<i32>) {
    let old = color;
    if flag(5u) && (old & 0x8000u) != 0u {
        return;
    }
    var c = rgb;
    var sampled = 0x8000u;
    if flag(0u) {
        sampled = texel(uv.x, uv.y);
        if sampled == 0u {
            return;
        }
        let t = vec3<i32>(i32(sampled & 31u), i32((sampled >> 5u) & 31u), i32((sampled >> 10u) & 31u));
        if flag(1u) {
            c = t << vec3<u32>(3u);
        } else {
            c = (t * c) >> vec3<u32>(4u);
        }
    }
    if flag(3u) {
        var dither = array<i32, 16>(-4, 0, -3, 1, 2, -2, 3, -1, -3, 1, -4, 0, 3, -1, 2, -2);
        c += vec3<i32>(dither[(y & 3) * 4 + (x & 3)]);
    }
    let narrow = vec3<u32>(clamp(c, vec3<i32>(0), vec3<i32>(255))) >> vec3<u32>(3u);
    var new_value = narrow.x | (narrow.y << 5u) | (narrow.z << 10u);
    if flag(2u) && (sampled & 0x8000u) != 0u {
        let mode = (word(2u) >> 5u) & 3u;
        var out = 0u;
        for (var s = 0u; s < 15u; s += 5u) {
            let b = i32((old >> s) & 31u);
            let f = i32((new_value >> s) & 31u);
            var v = b + f / 4;
            if mode == 0u {
                v = (b + f) / 2;
            } else if mode == 1u {
                v = b + f;
            } else if mode == 2u {
                v = b - f;
            }
            out |= u32(clamp(v, 0, 31)) << s;
        }
        new_value = out;
    }
    if flag(0u) {
        new_value |= sampled & 0x8000u;
    }
    if flag(4u) {
        new_value |= 0x8000u;
    }
    color = new_value;
}

// Twice the area between the edge from `a` to `b` and a point.
fn edge(a: vec2<i32>, b: vec2<i32>, p: vec2<i32>) -> i32 {
    return (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
}

fn triangle(x: i32, y: i32) {
    let a = vec2<i32>(signed(9u), signed(10u));
    let b = vec2<i32>(signed(16u), signed(17u));
    let c = vec2<i32>(signed(23u), signed(24u));
    let p = vec2<i32>(x, y);
    var starts = array<vec2<i32>, 3>(b, c, a);
    var ends = array<vec2<i32>, 3>(c, a, b);
    var w: vec3<i32>;
    for (var i = 0u; i < 3u; i++) {
        let s = starts[i];
        let e = ends[i];
        w[i] = edge(s, e, p);
        // Pixels on the top and left edges belong to the triangle.
        var bias = 1;
        if e.y < s.y || (e.y == s.y && e.x > s.x) {
            bias = 0;
        }
        if w[i] < bias {
            return;
        }
    }
    let area = edge(a, b, c);
    var mixed: array<i32, 5>;
    for (var k = 0u; k < 5u; k++) {
        let sum = w.x * signed(11u + k) + w.y * signed(18u + k) + w.z * signed(25u + k);
        mixed[k] = (sum + area / 2) / area;
    }
    pixel(x, y, vec3<i32>(mixed[0], mixed[1], mixed[2]), vec2<i32>(mixed[3], mixed[4]));
}

// Division by a positive number, rounding down.
fn floored(value: i32, by: i32) -> i32 {
    var q = value / by;
    if value % by < 0 {
        q -= 1;
    }
    return q;
}

// A line has one pixel for each step along the longer of its directions.
fn line(x: i32, y: i32) {
    let a = vec2<i32>(signed(9u), signed(10u));
    let delta = vec2<i32>(signed(16u), signed(17u)) - a;
    let steps = max(abs(delta.x), abs(delta.y));
    var n = (y - a.y) * sign(delta.y);
    if abs(delta.x) >= abs(delta.y) {
        n = (x - a.x) * sign(delta.x);
    }
    if n < 0 || n > steps {
        return;
    }
    let by = max(steps, 1);
    if a.x + floored(delta.x * n + steps / 2, by) != x || a.y + floored(delta.y * n + steps / 2, by) != y {
        return;
    }
    var colour: vec3<i32>;
    for (var k = 0u; k < 3u; k++) {
        colour[k] = signed(11u + k) + floored((signed(18u + k) - signed(11u + k)) * n + steps / 2, by);
    }
    pixel(x, y, colour, vec2<i32>(0));
}

fn shade(record: u32, x: i32, y: i32) {
    primitive = record;
    if x < signed(5u) || x >= signed(6u) || y < signed(7u) || y >= signed(8u) {
        return;
    }
    if word(0u) == 0u {
        triangle(x, y);
        return;
    }
    if word(0u) == 2u {
        line(x, y);
        return;
    }
    if word(0u) == 3u {
        if !(flag(5u) && (color & 0x8000u) != 0u) {
            var value = video(u32(x - signed(9u)), u32(y - signed(10u)));
            if flag(4u) {
                value |= 0x8000u;
            }
            color = value;
        }
        return;
    }
    var across = x - signed(9u);
    var down = y - signed(10u);
    if word(16u) != 0u {
        across = -across;
    }
    if word(17u) != 0u {
        down = -down;
    }
    pixel(x, y, vec3<i32>(signed(11u), signed(12u), signed(13u)), vec2<i32>(signed(14u) + across, signed(15u) + down));
}
