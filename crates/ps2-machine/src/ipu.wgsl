// Macroblocks to colours, sixteen beside each other. `ipu.rs` does the same on
// the processor. A record holds the two alpha thresholds, the number of
// macroblocks, and whether the data is their coefficients, still to be
// transformed, or bytes of Y, Cb and Cr.

fn value(at: u32) -> i32 {
    return i32(data[at / 4u] >> (8u * (at % 4u)) & 255u);
}

// A value of one of the six blocks of a macroblock: the inverse cosine
// transform of its coefficients, which follow 64 terms and a word of flags.
fn transformed(n: u32, block: u32, x: u32, y: u32) -> i32 {
    let at = 64u + n * 385u + 1u + block * 64u;
    var sum = 0.0;
    for (var v = 0u; v < 8u; v++) {
        var row = 0.0;
        for (var u = 0u; u < 8u; u++) {
            row += bitcast<f32>(data[x * 8u + u]) * f32(i32(data[at + v * 8u + u]));
        }
        sum += bitcast<f32>(data[y * 8u + v]) * row;
    }
    return clamp(i32(floor(sum + 0.5)), 0, 255);
}

fn shade(r: u32, x: i32, y: i32) {
    let n = u32(y / 16 * 16 + x / 16);
    if n >= prims[r + 2u] {
        return;
    }
    let px = u32(x % 16);
    let py = u32(y % 16);
    var values: vec3<i32>;
    if prims[r + 3u] != 0u {
        // Blocks of fields hold every other line.
        var block = py / 8u * 2u + px / 8u;
        var line = py % 8u;
        if (data[64u + n * 385u] & 1u) != 0u {
            block = py % 2u * 2u + px / 8u;
            line = py / 2u;
        }
        values = vec3<i32>(
            transformed(n, block, px % 8u, line),
            transformed(n, 4u, px / 2u, py / 2u),
            transformed(n, 5u, px / 2u, py / 2u),
        );
    } else {
        let start = n * 384u;
        let chroma = py / 2u * 8u + px / 2u;
        values = vec3<i32>(value(start + py * 16u + px), value(start + 256u + chroma), value(start + 320u + chroma));
    }
    let luma = 149 * max(values.x - 16, 0) >> 6u;
    let cb = values.y - 128;
    let cr = values.z - 128;
    let parts = vec3<i32>(204 * cr >> 6u, (-104 * cr >> 6u) + (-50 * cb >> 6u), 258 * cb >> 6u);
    let c = vec3<u32>(clamp((vec3<i32>(luma) + parts + vec3<i32>(1)) >> vec3<u32>(1u), vec3<i32>(0), vec3<i32>(255)));
    if all(c < vec3<u32>(prims[r])) {
        color = 0u;
        return;
    }
    var alpha = 128u;
    if all(c < vec3<u32>(prims[r + 1u])) {
        alpha = 64u;
    }
    color = c.r | c.g << 8u | c.b << 16u | alpha << 24u;
}
