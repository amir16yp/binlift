// The pixels of the graphics synthesizer on the graphics card. `raster.rs` does
// the same on the processor; see there for the words of a record.

fn split(c: u32) -> vec4<i32> {
    return vec4<i32>(i32(c & 255u), i32(c >> 8u & 255u), i32(c >> 16u & 255u), i32(c >> 24u));
}

fn widen(c: u32, low: i32, high: i32) -> vec4<i32> {
    return vec4<i32>(
        i32((c & 31u) << 3u),
        i32((c >> 5u & 31u) << 3u),
        i32((c >> 10u & 31u) << 3u),
        select(low, high, (c & 0x8000u) != 0u),
    );
}

fn word(at: u32) -> f32 {
    return bitcast<f32>(prims[at]);
}

fn plane(r: u32, n: u32, dx: f32, dy: f32) -> f32 {
    let at = r + 18u + 3u * n;
    return word(at) + word(at + 1u) * dx + word(at + 2u) * dy;
}

fn channel(v: f32) -> i32 {
    return i32(clamp(floor(v + 0.5), 0.0, 255.0));
}

fn pick(which: u32, source: i32, under: i32) -> i32 {
    switch which {
        case 0u: { return source; }
        case 1u: { return under; }
        default: { return 0; }
    }
}

// The product of two signed words, as its high and low words.
fn product(a: i32, b: i32) -> vec2<u32> {
    let x = u32(abs(a));
    let y = u32(abs(b));
    let low = (x & 0xffffu) * (y & 0xffffu);
    let middle = (x >> 16u) * (y & 0xffffu);
    let other = (x & 0xffffu) * (y >> 16u);
    let carry = (low >> 16u) + (middle & 0xffffu) + (other & 0xffffu);
    var high = (x >> 16u) * (y >> 16u) + (middle >> 16u) + (other >> 16u) + (carry >> 16u);
    var bottom = (carry << 16u) | (low & 0xffffu);
    if (a < 0) != (b < 0) {
        high = ~high + u32(bottom == 0u);
        bottom = ~bottom + 1u;
    }
    return vec2<u32>(high, bottom);
}

// Whether the triangle covers the pixel. A pixel on an edge belongs to the
// triangle below or to its right.
fn inside(r: u32, x: i32, y: i32) -> bool {
    for (var n = 0u; n < 3u; n++) {
        let a = r + 42u + 2u * ((n + 1u) % 3u);
        let b = r + 42u + 2u * ((n + 2u) % 3u);
        let ax = i32(prims[a]);
        let ay = i32(prims[a + 1u]);
        let dx = i32(prims[b]) - ax;
        let dy = i32(prims[b + 1u]) - ay;
        let p = product(dx, y * 16 - ay);
        let q = product(dy, x * 16 - ax);
        if all(p == q) {
            if !(dy < 0 || (dy == 0 && dx > 0)) {
                return false;
            }
        } else if i32(p.x) < i32(q.x) || (p.x == q.x && p.y < q.y) {
            return false;
        }
    }
    return true;
}

// Whether the line passes through the pixel.
fn on_line(r: u32, x: i32, y: i32) -> bool {
    let a = vec2<i32>(i32(prims[r + 42u]), i32(prims[r + 43u]));
    let b = vec2<i32>(i32(prims[r + 44u]), i32(prims[r + 45u]));
    var start = a;
    var end = b;
    var at = vec2<i32>(x, y);
    if abs(b.y - a.y) > abs(b.x - a.x) {
        start = a.yx;
        end = b.yx;
        at = at.yx;
    }
    let length = end.x - start.x;
    let gone = clamp(at.x * 16 - start.x, min(length, 0), max(length, 0));
    if at.x < (min(start.x, end.x) >> 4u) || at.x > (max(start.x, end.x) >> 4u) {
        return false;
    }
    var across = start.y;
    if length != 0 {
        across += (end.y - start.y) * gone / length;
    }
    return at.y == (across >> 4u);
}

// How much of a pixel next to the triangle it reaches into.
fn reach(r: u32, x: i32, y: i32) -> i32 {
    var covered = 128;
    for (var n = 0u; n < 3u; n++) {
        let a = r + 42u + 2u * ((n + 1u) % 3u);
        let b = r + 42u + 2u * ((n + 2u) % 3u);
        let ax = i32(prims[a]);
        let ay = i32(prims[a + 1u]);
        let dx = i32(prims[b]) - ax;
        let dy = i32(prims[b + 1u]) - ay;
        let p = product(dx, y * 16 - ay);
        let q = product(dy, x * 16 - ax);
        // The difference of the two, which matters only when it is small.
        let outside = i32(p.x) < i32(q.x) || (p.x == q.x && p.y < q.y);
        let longer = max(abs(dx), abs(dy));
        if outside && longer != 0 {
            let low = p.y - q.y;
            let high = p.x - q.x - u32(p.y < q.y);
            var e = -16 * longer;
            if high == 0xffffffffu && i32(low) < 0 {
                e = max(e, i32(low));
            }
            covered = min(covered, (2048 * longer + 128 * e) / (16 * longer));
        }
    }
    return covered;
}

// How much of the pixel the line covers.
fn line_coverage(r: u32, x: i32, y: i32) -> i32 {
    let a = vec2<i32>(i32(prims[r + 42u]), i32(prims[r + 43u]));
    let b = vec2<i32>(i32(prims[r + 44u]), i32(prims[r + 45u]));
    var start = a;
    var end = b;
    var at = vec2<i32>(x, y);
    if abs(b.y - a.y) > abs(b.x - a.x) {
        start = a.yx;
        end = b.yx;
        at = at.yx;
    }
    let length = end.x - start.x;
    if at.x < (min(start.x, end.x) >> 4u) || at.x > (max(start.x, end.x) >> 4u) {
        return 0;
    }
    let gone = clamp(at.x * 16 - start.x, min(length, 0), max(length, 0));
    var position = start.y;
    if length != 0 {
        position += (end.y - start.y) * gone / length;
    }
    let side = at.y - (position >> 4u);
    if side == 0 {
        return 128 - 8 * (position & 15);
    }
    if side == 1 {
        return 8 * (position & 15);
    }
    return 0;
}

// A texel, from the memory that the texture is in.
fn texel(r: u32, level: u32, u: i32, v: i32) -> vec4<i32> {
    var base = prims[r + 12u];
    var width = prims[r + 49u];
    if level != 0u {
        base = prims[r + 56u + 2u * level];
        width = prims[r + 57u + 2u * level];
    }
    let n = u32(v) * width + u32(u);
    let format = prims[r + 48u];
    let low = i32(prims[r + 52u] & 255u);
    let high = i32(prims[r + 52u] >> 8u & 255u);
    let expand = (prims[r + 52u] >> 16u & 1u) != 0u;
    var index: u32;
    switch format {
        case 0x00u, 0x30u: { return split(data[base + n]); }
        case 0x01u, 0x31u: {
            let rgb = split(data[base + n]).rgb;
            return vec4<i32>(rgb, select(low, 0, expand && all(rgb == vec3<i32>(0))));
        }
        case 0x02u, 0x0au, 0x32u, 0x3au: {
            let c = data[base + n / 2u] >> (16u * (n & 1u)) & 0xffffu;
            return widen(c, select(low, 0, expand && c == 0u), high);
        }
        case 0x13u: { index = data[base + n / 4u] >> (8u * (n & 3u)) & 255u; }
        case 0x14u: { index = data[base + n / 8u] >> (4u * (n & 7u)) & 15u; }
        case 0x1bu: { index = data[base + n] >> 24u; }
        case 0x24u: { index = data[base + n] >> 24u & 15u; }
        case 0x2cu: { index = data[base + n] >> 28u; }
        default: { return vec4<i32>(255, 0, 255, 128); }
    }
    let layout_ = prims[r + 51u];
    let start = layout_ >> 5u & 31u;
    var at: vec2<u32>;
    if (layout_ & 16u) != 0u {
        at = vec2<u32>(index + 16u * start, 0u);
    } else if format == 0x14u || format == 0x24u || format == 0x2cu {
        at = vec2<u32>(index % 8u + 8u * (start % 2u), index / 8u + 2u * (start / 2u));
    } else {
        let i = (index & ~0x18u) | (index & 8u) << 1u | (index & 16u) >> 1u;
        at = vec2<u32>(i % 16u, i / 16u);
    }
    let entry = (at.y * 64u + at.x) % 4096u;
    let table = prims[r + 50u];
    if (layout_ & 15u) == 2u || (layout_ & 15u) == 10u {
        return widen(data[table + entry / 2u % 2048u] >> (16u * (entry & 1u)) & 0xffffu, low, high);
    }
    return split(data[table + entry % 2048u]);
}

fn wrap(v: i32, size: i32, mode: u32, region: u32, level: u32) -> i32 {
    let low = i32(region & 0xffffu);
    let high = i32(region >> 16u);
    switch mode {
        case 0u: { return v & (size - 1); }
        case 1u: { return clamp(v, 0, size - 1); }
        case 2u: { return min(max(v, low >> level), high >> level); }
        default: { return (v & (low >> level)) | (high >> level); }
    }
}

// A level of a texture at a point given in sixteenths of its texels.
fn sample(r: u32, level: u32, at: vec2<i32>, linear_: bool) -> vec4<i32> {
    let w = max((1 << (prims[r + 13u] & 15u)) >> level, 1);
    let h = max((1 << (prims[r + 13u] >> 4u)) >> level, 1);
    let modes = prims[r + 14u];
    var p = at;
    if linear_ {
        p -= vec2<i32>(8);
    }
    let base = p >> vec2<u32>(4u);
    let u0 = wrap(base.x, w, modes & 3u, prims[r + 70u], level);
    let v0 = wrap(base.y, h, modes >> 2u & 3u, prims[r + 71u], level);
    let a = texel(r, level, u0, v0);
    if !linear_ {
        return a;
    }
    let u1 = wrap(base.x + 1, w, modes & 3u, prims[r + 70u], level);
    let v1 = wrap(base.y + 1, h, modes >> 2u & 3u, prims[r + 71u], level);
    let b = texel(r, level, u1, v0);
    let c = texel(r, level, u0, v1);
    let d = texel(r, level, u1, v1);
    let f = p & vec2<i32>(15);
    return ((a * (16 - f.x) + b * f.x) * (16 - f.y) + (c * (16 - f.x) + d * f.x) * f.y) >> vec4<u32>(8u);
}

// The coordinates of a pixel in sixteenths of the texels of a level.
fn coordinates(r: u32, level: u32, dx: f32, dy: f32, q: f32) -> vec2<i32> {
    if (prims[r] & 4u) != 0u {
        let u = i32(floor(plane(r, 4u, dx, dy) + 0.01));
        let v = i32(floor(plane(r, 5u, dx, dy) + 0.01));
        return vec2<i32>(u >> level, v >> level);
    }
    let w = f32(max((1 << (prims[r + 13u] & 15u)) >> level, 1)) * 16.0;
    let h = f32(max((1 << (prims[r + 13u] >> 4u)) >> level, 1)) * 16.0;
    return vec2<i32>(i32(floor(plane(r, 4u, dx, dy) / q * w)), i32(floor(plane(r, 5u, dx, dy) / q * h)));
}

// The texture at a pixel: choose the level of detail and the filter.
fn filtered(r: u32, dx: f32, dy: f32) -> vec4<i32> {
    var q = 1.0;
    if (prims[r] & 4u) == 0u {
        q = plane(r, 6u, dx, dy);
        if q == 0.0 {
            q = 1.0;
        }
    }
    let lod = prims[r + 57u];
    let k = i32(lod << 20u) >> 20u;
    let log_ = i32((bitcast<u32>(q) & 0x7fffffffu) >> 19u) - (127 << 4u);
    var detail = k;
    if (lod >> 21u & 1u) == 0u {
        detail = (-log_ << (lod >> 12u & 3u)) + k;
    }
    let max_ = lod >> 14u & 7u;
    let mode = lod >> 18u & 7u;
    var level = 0u;
    var other = 0u;
    var linear_ = (lod >> 17u & 1u) != 0u;
    var blend = 0;
    if detail > 0 {
        linear_ = mode == 1u || mode == 4u || mode == 5u;
        if mode == 2u || mode == 4u {
            level = min(u32((detail + 8) >> 4u), max_);
        } else if mode == 3u || mode == 5u {
            level = min(u32(detail >> 4u), max_);
            other = min(level + 1u, max_);
            blend = detail & 15;
        }
    }
    let a = sample(r, level, coordinates(r, level, dx, dy, q), linear_);
    if blend == 0 {
        return a;
    }
    let b = sample(r, other, coordinates(r, other, dx, dy, q), linear_);
    return (a * (16 - blend) + b * blend) >> vec4<u32>(4u);
}

fn shade(r: u32, x: i32, y: i32) {
    let flags = prims[r];
    if x < i32(prims[r + 1u]) || x >= i32(prims[r + 2u]) || y < i32(prims[r + 3u]) || y >= i32(prims[r + 4u]) {
        return;
    }
    let kind = prims[r + 5u];
    let smooth_ = (flags & 4096u) != 0u;
    var coverage = 128;
    if kind == 1u && !inside(r, x, y) {
        coverage = 0;
        if smooth_ {
            coverage = reach(r, x, y);
        }
    } else if kind == 2u {
        if smooth_ {
            coverage = line_coverage(r, x, y);
        } else if !on_line(r, x, y) {
            coverage = 0;
        }
    }
    if coverage <= 0 {
        return;
    }
    let dx = f32(x) - word(r + 16u);
    let dy = f32(y) - word(r + 17u);
    var rgba = vec4<i32>(
        channel(plane(r, 0u, dx, dy)),
        channel(plane(r, 1u, dx, dy)),
        channel(plane(r, 2u, dx, dy)),
        channel(plane(r, 3u, dx, dy)),
    );

    if (flags & 1u) != 0u {
        let t = filtered(r, dx, dy);
        let function = prims[r + 15u];
        let alpha = (function & 1u) != 0u;
        let mode = function >> 1u & 3u;
        let lit = min(t * rgba >> vec4<u32>(7u), vec4<i32>(255));
        if mode == 0u {
            rgba = vec4<i32>(lit.rgb, select(rgba.a, lit.a, alpha));
        } else if mode == 1u {
            rgba = vec4<i32>(t.rgb, select(rgba.a, t.a, alpha));
        } else {
            var a = rgba.a;
            if alpha {
                a = t.a;
                if mode == 2u {
                    a = min(t.a + rgba.a, 255);
                }
            }
            rgba = vec4<i32>(min(lit.rgb + vec3<i32>(rgba.a), vec3<i32>(255)), a);
        }
    }

    if (flags & 128u) != 0u {
        let f = channel(word(r + 53u) + word(r + 54u) * dx + word(r + 55u) * dy);
        let fog = split(prims[r + 56u]);
        rgba = vec4<i32>((rgba.rgb * f + fog.rgb * (255 - f)) >> vec3<u32>(8u), rgba.a);
    }

    let test = prims[r + 7u];
    var write_colour = true;
    var write_depth = true;
    var keep_alpha = false;
    if (test & 1u) != 0u {
        let reference = i32(test >> 4u & 255u);
        let a = rgba.a;
        var passes: bool;
        switch test >> 1u & 7u {
            case 0u: { passes = false; }
            case 1u: { passes = true; }
            case 2u: { passes = a < reference; }
            case 3u: { passes = a <= reference; }
            case 4u: { passes = a == reference; }
            case 5u: { passes = a >= reference; }
            case 6u: { passes = a > reference; }
            default: { passes = a != reference; }
        }
        if !passes {
            switch test >> 12u & 3u {
                case 0u: { return; }
                case 1u: { write_depth = false; }
                case 2u: { write_colour = false; }
                default: {
                    write_depth = false;
                    keep_alpha = true;
                }
            }
        }
    }
    // What is covered in part leaves the depth as it is.
    write_depth = write_depth && coverage == 128;
    let short = (flags & 8u) != 0u;
    if (test >> 14u & 1u) != 0u && (flags & 16u) == 0u {
        var bit = color >> 31u;
        if short {
            bit = color >> 15u & 1u;
        }
        if bit != (test >> 15u & 1u) {
            return;
        }
    }

    if (flags & 32u) != 0u {
        let base = prims[r + 39u];
        let step = word(r + 40u) * dx + word(r + 41u) * dy;
        let away = u32(abs(step) + 0.5);
        var z: u32;
        if step < 0.0 {
            z = base - min(base, away);
        } else {
            z = base + min(away, 0xffffffffu - base);
        }
        let z_max = prims[r + 11u];
        z = min(z, z_max);
        let old = depth & z_max;
        var passes: bool;
        switch test >> 17u & 3u {
            case 0u: { passes = false; }
            case 1u: { passes = true; }
            case 2u: { passes = z >= old; }
            default: { passes = z > old; }
        }
        if !passes {
            return;
        }
        if write_depth && (flags & 64u) != 0u {
            depth = (depth & ~z_max) | z;
        }
    }
    if !write_colour {
        return;
    }

    let old = color;
    var under = split(old);
    if short {
        under = widen(old, 0, 128);
    }
    if (flags & 2u) != 0u && ((flags & 256u) == 0u || (rgba.a & 128) != 0) {
        let a = prims[r + 8u];
        var factor: i32;
        switch a >> 4u & 3u {
            case 0u: { factor = rgba.a; }
            case 1u: { factor = under.a; }
            default: { factor = i32(prims[r + 9u]); }
        }
        var out = rgba;
        for (var n = 0; n < 3; n++) {
            let difference = pick(a & 3u, rgba[n], under[n]) - pick(a >> 2u & 3u, rgba[n], under[n]);
            let v = (difference * factor >> 7u) + pick(a >> 6u & 3u, rgba[n], under[n]);
            if (flags & 1024u) != 0u {
                out[n] = v & 255;
            } else {
                out[n] = clamp(v, 0, 255);
            }
        }
        rgba = out;
    }
    if coverage < 128 {
        rgba = vec4<i32>(under.rgb + ((rgba.rgb - under.rgb) * coverage >> vec3<u32>(7u)), rgba.a);
    }
    if (flags & 2048u) != 0u {
        let n = u32((y & 3) * 4 + (x & 3));
        let entry = prims[r + 72u + n / 8u] >> (4u * (n & 7u)) & 7u;
        let add = i32(entry << 29u) >> 29u;
        rgba = vec4<i32>(clamp(rgba.rgb + vec3<i32>(add), vec3<i32>(0), vec3<i32>(255)), rgba.a);
    }
    if keep_alpha || (flags & 16u) != 0u {
        rgba.a = under.a;
    } else if (flags & 512u) != 0u {
        rgba.a = rgba.a | 128;
    }
    let c = vec4<u32>(rgba);
    let mask = prims[r + 10u];
    if short {
        let v = c.r >> 3u | (c.g >> 3u) << 5u | (c.b >> 3u) << 10u | (c.a >> 7u) << 15u;
        let m = (mask >> 3u & 0x1fu) | (mask >> 6u & 0x3e0u) | (mask >> 9u & 0x7c00u) | (mask >> 16u & 0x8000u);
        color = (v & ~m) | (old & m);
    } else {
        let v = c.r | c.g << 8u | c.b << 16u | c.a << 24u;
        color = (v & ~mask) | (old & mask);
    }
}
