// The GBA's picture processor in a compute shader. It does what `ppu.rs` does,
// a dot at a time; see there for what it all means.

const WIDTH = 240;
const HEIGHT = 160;
const CLEAR = 0x8000u;
const OBJ_TILES = 0x10000u;

// Where the memories are, in words.
const VRAM = 0x100u;
const OAM = 0x6100u;

// The line's registers are the first 43 halfwords of I/O, then the internal
// reference points of BG2 and BG3.
const AFFINE = 43u;

fn io(address: u32) -> u32 {
    return reg(address >> 1u);
}

// A byte of video memory; 0 past its end.
fn vram(a: u32) -> u32 {
    if a >= 0x18000u {
        return 0u;
    }
    return (mem(VRAM + (a >> 2u)) >> (8u * (a & 3u))) & 0xffu;
}

fn vram_half(a: u32) -> u32 {
    return vram(a) | (vram(a + 1u) << 8u);
}

fn oam(a: u32) -> u32 {
    return (mem(OAM + (a >> 2u)) >> (8u * (a & 2u))) & 0xffffu;
}

// A palette entry, as a colour.
fn palette(index: u32) -> u32 {
    return (mem(index >> 1u) >> (16u * (index & 1u))) & 0x7fffu;
}

// Backgrounds cannot read tiles from sprite memory.
fn bg_byte(a: u32) -> u32 {
    if a < OBJ_TILES {
        return vram(a);
    }
    return 0u;
}

fn signed16(v: u32) -> i32 {
    return i32(v << 16u) >> 16u;
}

fn bg_mosaic(control: u32) -> vec2<u32> {
    if (control & 0x40u) == 0u {
        return vec2(1u, 1u);
    }
    let m = io(0x4cu);
    return vec2((m & 15u) + 1u, ((m >> 4u) & 15u) + 1u);
}

fn text_bg(n: u32, x: u32, y: u32) -> u32 {
    let c = io(8u + 2u * n);
    let tiles = ((c >> 2u) & 3u) * 0x4000u;
    let map = ((c >> 8u) & 31u) * 0x800u;
    let wide = (c >> 14u) & 1u;
    let tall = (c >> 15u) & 1u;
    let size = bg_mosaic(c);
    let ty = y - y % size.y + io(0x12u + 4u * n);
    let tx = x - x % size.x + io(0x10u + 4u * n);
    var block = 0u;
    if wide != 0u {
        block += (tx >> 8u) & 1u;
    }
    if tall != 0u {
        block += ((ty >> 8u) & 1u) << wide;
    }
    let entry = vram_half(map + block * 0x800u + (((ty >> 3u) & 31u) * 32u + ((tx >> 3u) & 31u)) * 2u);
    let px = select(tx & 7u, 7u - (tx & 7u), (entry & 0x400u) != 0u);
    let py = select(ty & 7u, 7u - (ty & 7u), (entry & 0x800u) != 0u);
    let tile = entry & 0x3ffu;
    var index = 0u;
    if (c & 0x80u) != 0u {
        index = bg_byte(tiles + tile * 64u + py * 8u + px);
    } else {
        let p = (bg_byte(tiles + tile * 32u + py * 4u + px / 2u) >> (4u * (px & 1u))) & 15u;
        if p != 0u {
            index = (entry >> 12u) * 16u + p;
        }
    }
    if index != 0u {
        return palette(index);
    }
    return CLEAR;
}

// Texture coordinates of column `x` for BG2 or BG3.
fn affine_at(n: u32, x: u32) -> vec2<i32> {
    let mx = bg_mosaic(io(8u + 2u * n)).x;
    let i = i32(x - x % mx);
    let pa = signed16(io(0x10u * n));
    let pc = signed16(io(0x10u * n + 4u));
    let start = vec2(bitcast<i32>(reg(AFFINE + 2u * (n - 2u))), bitcast<i32>(reg(AFFINE + 2u * (n - 2u) + 1u)));
    return (start + vec2(pa * i, pc * i)) >> vec2(8u);
}

fn affine_bg(n: u32, x: u32) -> u32 {
    let c = io(8u + 2u * n);
    let tiles = ((c >> 2u) & 3u) * 0x4000u;
    let map = ((c >> 8u) & 31u) * 0x800u;
    let size = 128 << (c >> 14u);
    var at = affine_at(n, x);
    let inside = at.x >= 0 && at.x < size && at.y >= 0 && at.y < size;
    if !inside && (c & 0x2000u) == 0u {
        return CLEAR;
    }
    at &= vec2(size - 1);
    let u = u32(at.x);
    let v = u32(at.y);
    let tile = bg_byte(map + (v >> 3u) * (u32(size) >> 3u) + (u >> 3u));
    let index = bg_byte(tiles + tile * 64u + (v & 7u) * 8u + (u & 7u));
    if index != 0u {
        return palette(index);
    }
    return CLEAR;
}

fn bitmap_bg(mode: u32, x: u32) -> u32 {
    let page = select(0u, 0xa000u, (io(0u) & 0x10u) != 0u);
    let w = select(WIDTH, 160, mode == 5u);
    let h = select(HEIGHT, 128, mode == 5u);
    let at = affine_at(2u, x);
    if at.x < 0 || at.x >= w || at.y < 0 || at.y >= h {
        return CLEAR;
    }
    let n = u32(at.y * w + at.x);
    if mode == 3u {
        return vram_half(n * 2u) & 0x7fffu;
    }
    if mode == 5u {
        return vram_half(page + n * 2u) & 0x7fffu;
    }
    let index = vram(page + n);
    if index != 0u {
        return palette(index);
    }
    return CLEAR;
}

struct Obj {
    color: u32,
    priority: u32,
    blend: bool,
    // Whether a window sprite covers the dot.
    window: bool,
}

fn sprites(mode: u32, x: i32, y: i32) -> Obj {
    var sizes = array<vec2<i32>, 12>(
        vec2(8, 8), vec2(16, 16), vec2(32, 32), vec2(64, 64),
        vec2(16, 8), vec2(32, 8), vec2(32, 16), vec2(64, 32),
        vec2(8, 16), vec2(8, 32), vec2(16, 32), vec2(32, 64),
    );
    var out = Obj(CLEAR, 4u, false, false);
    let linear = (io(0u) & 0x40u) != 0u;
    let mosaic = io(0x4cu);
    let all_mx = i32((mosaic >> 8u) & 15u) + 1;
    let all_my = i32((mosaic >> 12u) & 15u) + 1;
    for (var n = 0u; n < 128u; n++) {
        let a0 = oam(8u * n);
        let a1 = oam(8u * n + 2u);
        let affine = (a0 & 0x100u) != 0u;
        let double = (a0 & 0x200u) != 0u;
        // Without scaling, the double-size bit hides the sprite.
        if (!affine && double) || (a0 >> 14u) == 3u || ((a0 >> 10u) & 3u) == 3u {
            continue;
        }
        let size = sizes[(a0 >> 14u) * 4u + (a1 >> 14u)];
        let w = size.x;
        let h = size.y;
        var bounds = size;
        if affine && double {
            bounds = size * 2;
        }
        var row = (y - i32(a0 & 0xffu)) & 0xff;
        if row >= bounds.y {
            continue;
        }
        let left = i32(a1 << 23u) >> 23u;
        var col = x - left;
        if col < 0 || col >= bounds.x {
            continue;
        }
        let a2 = oam(8u * n + 4u);
        var mx = 1;
        var my = 1;
        if (a0 & 0x1000u) != 0u {
            mx = all_mx;
            my = all_my;
        }
        row = max(row - y % my, 0);
        col = max(col - x % mx, 0);
        var tx = col;
        var ty = row;
        if affine {
            let group = (a1 >> 9u) & 31u;
            let dx = col - bounds.x / 2;
            let dy = row - bounds.y / 2;
            tx = ((signed16(oam(32u * group + 6u)) * dx + signed16(oam(32u * group + 14u)) * dy) >> 8u) + w / 2;
            ty = ((signed16(oam(32u * group + 22u)) * dx + signed16(oam(32u * group + 30u)) * dy) >> 8u) + h / 2;
            if tx < 0 || tx >= w || ty < 0 || ty >= h {
                continue;
            }
        } else {
            if (a1 & 0x1000u) != 0u {
                tx = w - 1 - tx;
            }
            if (a1 & 0x2000u) != 0u {
                ty = h - 1 - ty;
            }
        }
        let u = u32(tx);
        let v = u32(ty);
        // Tile numbers always count 32-byte units.
        let wide_color = (a0 & 0x2000u) != 0u;
        let units = 1u + u32(wide_color);
        var stride = 32u;
        if linear {
            stride = u32(w) / 8u * units;
        }
        let tile = ((a2 & 0x3ffu) + v / 8u * stride + u / 8u * units) & 0x3ffu;
        if mode >= 3u && tile < 512u {
            continue;
        }
        let base = OBJ_TILES + tile * 32u;
        var index = 0u;
        if wide_color {
            index = vram(base + v % 8u * 8u + u % 8u);
        } else {
            let p = (vram(base + v % 8u * 4u + u % 8u / 2u) >> (4u * (u & 1u))) & 15u;
            if p != 0u {
                index = (a2 >> 12u) * 16u + p;
            }
        }
        if index == 0u {
            continue;
        }
        if ((a0 >> 10u) & 3u) == 2u {
            out.window = true;
            continue;
        }
        let priority = (a2 >> 10u) & 3u;
        // Earlier sprites win ties.
        if priority < out.priority {
            out.color = palette(256u + index);
            out.priority = priority;
            out.blend = ((a0 >> 10u) & 3u) == 1u;
        }
    }
    return out;
}

// Window bounds hold the start in the high byte and the end, exclusive, in the
// low byte. A start past the end wraps around.
fn in_range(v: u32, bounds: u32) -> bool {
    let low = bounds >> 8u;
    let high = bounds & 0xffu;
    if low <= high {
        return v >= low && v < high;
    }
    return v >= low || v < high;
}

fn mix_colors(a: u32, ea: u32, b: u32, eb: u32) -> u32 {
    var out = 0u;
    for (var s = 0u; s < 15u; s += 5u) {
        let v = (((a >> s) & 31u) * min(ea, 16u) + ((b >> s) & 31u) * min(eb, 16u)) >> 4u;
        out |= min(v, 31u) << s;
    }
    return out;
}

fn rgb(c: u32) -> u32 {
    let v = vec3(c & 31u, (c >> 5u) & 31u, (c >> 10u) & 31u) * 255u / 31u;
    return (v.x << 16u) | (v.y << 8u) | v.z;
}

fn layer_color(mode: u32, n: u32, x: u32, y: u32) -> u32 {
    if mode == 0u || (mode == 1u && n < 2u) {
        return text_bg(n, x, y);
    }
    if (mode == 1u && n == 2u) || (mode == 2u && n >= 2u) {
        return affine_bg(n, x);
    }
    if mode >= 3u && mode <= 5u && n == 2u {
        return bitmap_bg(mode, x);
    }
    return CLEAR;
}

fn compose(x: u32, y: u32) -> u32 {
    let control = io(0u);
    let mode = control & 7u;
    var obj = Obj(CLEAR, 4u, false, false);
    if (control & 0x1000u) != 0u {
        obj = sprites(mode, i32(x), i32(y));
    }

    // Which layers (bits 0-4) and effects (bit 5) show here.
    var enabled = 0x3fu;
    if (control >> 13u) != 0u {
        let inside = io(0x48u);
        let outside = io(0x4au);
        let first = (control & 0x2000u) != 0u && in_range(y, io(0x44u)) && in_range(x, io(0x40u));
        let second = (control & 0x4000u) != 0u && in_range(y, io(0x46u)) && in_range(x, io(0x42u));
        if first {
            enabled = inside;
        } else if second {
            enabled = inside >> 8u;
        } else if (control & 0x8000u) != 0u && obj.window {
            enabled = outside >> 8u;
        } else {
            enabled = outside;
        }
    }

    // The two topmost opaque dots.
    var top_layer = vec2(5u, 5u);
    var top_color = vec2(palette(0u), palette(0u));
    var found = 0u;
    var obj_left = obj.color != CLEAR && (enabled & 0x10u) != 0u;
    for (var priority = 0u; priority < 4u && found < 2u; priority++) {
        if obj_left && obj.priority <= priority {
            top_layer[found] = 4u;
            top_color[found] = obj.color;
            found++;
            obj_left = false;
        }
        for (var n = 0u; n < 4u && found < 2u; n++) {
            let shown = ((control >> (8u + n)) & 1u) != 0u && ((enabled >> n) & 1u) != 0u;
            if !shown || (io(8u + 2u * n) & 3u) != priority {
                continue;
            }
            let color = layer_color(mode, n, x, y);
            if color != CLEAR {
                top_layer[found] = n;
                top_color[found] = color;
                found++;
            }
        }
    }
    if obj_left && found < 2u {
        top_layer[found] = 4u;
        top_color[found] = obj.color;
        found++;
    }

    let first = top_layer.x;
    let a = top_color.x;
    let b = top_color.y;
    let blend = io(0x50u);
    let alpha = io(0x52u);
    let fade = io(0x54u) & 31u;
    let can_mix = found > 0u && ((blend >> (8u + top_layer.y)) & 1u) != 0u;
    var effect = 0u;
    if first == 4u && obj.blend && can_mix {
        effect = 1u;
    } else if (enabled & 0x20u) != 0u && ((blend >> first) & 1u) != 0u {
        effect = (blend >> 6u) & 3u;
    }
    if effect == 1u && can_mix {
        return mix_colors(a, alpha & 31u, b, (alpha >> 8u) & 31u);
    }
    if effect == 2u {
        return mix_colors(a, 16u - min(fade, 16u), 0x7fffu, fade);
    }
    if effect == 3u {
        return mix_colors(a, 16u - min(fade, 16u), 0u, 0u);
    }
    return a;
}

fn pixel(x: u32, y: u32) -> u32 {
    // Forced blank shows white.
    if (io(0u) & 0x80u) != 0u {
        return rgb(0x7fffu);
    }
    return rgb(compose(x, y));
}
