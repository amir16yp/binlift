// The picture chips in a compute shader. It does what `ppu.rs` does, a dot at a
// time; see there for what it all means.

// Registers, in the order `hardware.rs` records them.
const INIDISP = 0u;
const OBSEL = 1u;
const BGMODE = 2u;
const MOSAIC = 3u;
const BG_MAP = 4u;
const BG_TILES = 8u;
const HOFS = 10u;
const VOFS = 14u;
const M7SEL = 18u;
const M7 = 19u;
const M7X = 23u;
const M7Y = 24u;
const M7HOFS = 25u;
const M7VOFS = 26u;
const WINDOW_SELECT = 27u;
const WINDOW = 30u;
const WINDOW_LOGIC = 34u;
const MAIN_LAYERS = 35u;
const SUB_LAYERS = 36u;
const MAIN_WINDOWS = 37u;
const SUB_WINDOWS = 38u;
const CGWSEL = 39u;
const CGADSUB = 40u;
const FIXED = 41u;
const SETINI = 42u;

// Where colours and sprites are in the memory; video memory comes first.
const CGRAM = 0x4000u;
const OAM = 0x4080u;

const OBJ = 4u;
const COLOUR = 5u;
const BACKDROP = 5u;

struct Dot {
    colour: u32,
    z: u32,
    layer: u32,
    math: bool,
}

const CLEAR = Dot(0u, 0u, 0u, false);

fn vram(a: u32) -> u32 {
    let at = a & 0x7fffu;
    return (mem(at >> 1u) >> (16u * (at & 1u))) & 0xffffu;
}

fn cgram(n: u32) -> u32 {
    return (mem(CGRAM + (n >> 1u)) >> (16u * (n & 1u))) & 0xffffu;
}

fn oam(a: u32) -> u32 {
    return (mem(OAM + (a >> 2u)) >> (8u * (a & 3u))) & 0xffu;
}

fn map_entry(bg: u32, x: u32, y: u32, wide: bool, tall: bool) -> u32 {
    let sc = reg(BG_MAP + bg);
    let tx = x >> (3u + u32(wide));
    let ty = y >> (3u + u32(tall));
    var a = ((sc & 0xfcu) << 8u) + (ty & 31u) * 32u + (tx & 31u);
    if (sc & 1u) != 0u && (tx & 32u) != 0u {
        a += 0x400u;
    }
    if (sc & 2u) != 0u && (ty & 32u) != 0u {
        a += select(0x400u, 0x800u, (sc & 1u) != 0u);
    }
    return vram(a);
}

fn tile_dot(at: u32, x: u32, y: u32, bpp: u32) -> u32 {
    var c = 0u;
    for (var plane = 0u; plane < bpp / 2u; plane++) {
        let w = vram(at + plane * 8u + y);
        let bit = 7u - x;
        c |= (((w >> bit) & 1u) | (((w >> (bit + 8u)) & 1u) * 2u)) << (2u * plane);
    }
    return c;
}

fn direct_colour(c: u32, palette: u32) -> u32 {
    let r = ((c & 7u) << 2u) | ((palette & 1u) << 1u);
    let g = (((c >> 3u) & 7u) << 2u) | (palette & 2u);
    let b = ((c >> 6u) << 3u) | (palette & 4u);
    return r | (g << 5u) | (b << 10u);
}

fn mosaic_size(bg: u32) -> u32 {
    return select(1u, (reg(MOSAIC) >> 4u) + 1u, ((reg(MOSAIC) >> bg) & 1u) != 0u);
}

// The dot of a tiled background in column `n`.
fn background(bg: u32, line: u32, bpp: u32, z: vec2<u32>, n: u32) -> Dot {
    let mode = reg(BGMODE) & 7u;
    let hires = u32(mode == 5u || mode == 6u);
    let big = ((reg(BGMODE) >> (4u + bg)) & 1u) != 0u;
    let tiles = ((reg(BG_TILES + bg / 2u) >> (4u * (bg & 1u))) & 15u) * 0x1000u;
    let size = mosaic_size(bg);
    let n_used = n - n % (size << hires);
    let screen = n_used >> hires;
    var hofs = reg(HOFS + bg) & 0x3ffu;
    var vofs = reg(VOFS + bg) & 0x3ffu;
    // Some modes take new scroll positions for each column of tiles.
    let column = screen + (hofs & 7u);
    if (mode == 2u || mode == 4u || mode == 6u) && bg < 2u && column >= 8u {
        let x = (column & ~7u) - 8u + (reg(HOFS + 2u) & ~7u);
        let both = (reg(BGMODE) & 0x40u) != 0u;
        let first = map_entry(2u, x, reg(VOFS + 2u), both, both);
        var h = first;
        var v = 0u;
        if mode != 4u {
            v = map_entry(2u, x, reg(VOFS + 2u) + 8u, both, both);
        } else if (first & 0x8000u) != 0u {
            h = 0u;
            v = first;
        }
        let valid = 0x2000u << bg;
        if (h & valid) != 0u {
            hofs = (h & 0x3f8u) | (hofs & 7u);
        }
        if (v & valid) != 0u {
            vofs = v & 0x3ffu;
        }
    }
    let x = n_used + (hofs << hires);
    let y = line - (line - 1u) % size + vofs;
    let entry = map_entry(bg, x >> hires, y, big, big);
    let width = select(8u, 16u, big || hires != 0u);
    let height = select(8u, 16u, big);
    var tx = x % width;
    var ty = y % height;
    if (entry & 0x4000u) != 0u {
        tx = width - 1u - tx;
    }
    if (entry & 0x8000u) != 0u {
        ty = height - 1u - ty;
    }
    let tile = ((entry & 0x3ffu) + tx / 8u + ty / 8u * 16u) & 0x3ffu;
    let c = tile_dot(tiles + tile * 4u * bpp, tx % 8u, ty % 8u, bpp);
    if c == 0u {
        return CLEAR;
    }
    let palette = (entry >> 10u) & 7u;
    var colour: u32;
    if bpp == 8u {
        if (reg(CGWSEL) & 1u) != 0u {
            colour = direct_colour(c, palette);
        } else {
            colour = cgram(c);
        }
    } else {
        let base = select(0u, bg * 32u, mode == 0u);
        colour = cgram((base + palette * (1u << bpp) + c) & 255u);
    }
    return Dot(colour, z[(entry >> 13u) & 1u], bg, true);
}

fn signed16(v: u32) -> i32 {
    return i32(v << 16u) >> 16u;
}

fn signed13(v: u32) -> i32 {
    return i32(v << 19u) >> 19u;
}

fn clip(v: i32) -> i32 {
    if (v & 0x2000) != 0 {
        return v | ~1023;
    }
    return v & 1023;
}

// The dot of the rotated background of mode 7 in column `n`.
fn mode7(bg: u32, line: u32, z: vec2<u32>, n: u32) -> Dot {
    let extended = bg == 1u;
    let a = signed16(reg(M7));
    let b = signed16(reg(M7 + 1u));
    let c = signed16(reg(M7 + 2u));
    let d = signed16(reg(M7 + 3u));
    let cx = signed13(reg(M7X));
    let cy = signed13(reg(M7Y));
    let h = clip(signed13(reg(M7HOFS)) - cx);
    let v = clip(signed13(reg(M7VOFS)) - cy);
    let size = mosaic_size(bg);
    let sel = reg(M7SEL);
    var y = i32(line - (line - 1u) % size);
    if (sel & 2u) != 0u {
        y = 255 - y;
    }
    let x0 = ((a * h) & ~63) + ((b * v) & ~63) + ((b * y) & ~63) + (cx << 8u);
    let y0 = ((c * h) & ~63) + ((d * v) & ~63) + ((d * y) & ~63) + (cy << 8u);
    var x = i32(n - n % size);
    if (sel & 1u) != 0u {
        x = 255 - x;
    }
    var px = (x0 + a * x) >> 8u;
    var py = (y0 + c * x) >> 8u;
    var first_tile = false;
    if ((px | py) & ~1023) != 0 {
        if (sel >> 6u) == 2u {
            return CLEAR;
        }
        first_tile = (sel >> 6u) == 3u;
        px &= 1023;
        py &= 1023;
    }
    var tile = 0u;
    if !first_tile {
        tile = vram((u32(py) / 8u * 128u + u32(px) / 8u) & 0x3fffu) & 0xffu;
    }
    var colour = vram(tile * 64u + u32(py & 7) * 8u + u32(px & 7)) >> 8u;
    var high = 0u;
    if extended {
        high = colour >> 7u;
        colour &= 0x7fu;
    }
    if colour == 0u {
        return CLEAR;
    }
    var value: u32;
    if (reg(CGWSEL) & 1u) != 0u && !extended {
        value = direct_colour(colour, 0u);
    } else {
        value = cgram(colour);
    }
    return Dot(value, z[high], bg, true);
}

// The frontmost sprite in column `column`. Only the first 32 of a line count.
fn sprite(row: u32, z: vec4<u32>, column: i32) -> Dot {
    var sizes = array<vec4<i32>, 8>(
        vec4(8, 8, 16, 16), vec4(8, 8, 32, 32), vec4(8, 8, 64, 64), vec4(16, 16, 32, 32),
        vec4(16, 16, 64, 64), vec4(32, 32, 64, 64), vec4(16, 32, 32, 64), vec4(16, 32, 32, 32),
    );
    let obsel = reg(OBSEL);
    let base = (obsel & 7u) << 13u;
    let second = base + ((((obsel >> 3u) & 3u) + 1u) << 12u);
    let both = sizes[obsel >> 5u];
    var found = 0u;
    for (var n = 0u; n < 128u && found < 32u; n++) {
        let high = oam(0x200u + n / 4u) >> (2u * (n % 4u));
        var size = both.xy;
        if (high & 2u) != 0u {
            size = both.zw;
        }
        let width = size.x;
        let height = size.y;
        let x = i32(oam(4u * n)) - i32((high & 1u) << 8u);
        var y = i32((row - oam(4u * n + 1u)) & 255u);
        if !(y < height && (x + width > 0 || x == -256) && x < 256) {
            continue;
        }
        found += 1u;
        let dx = column - x;
        if dx < 0 || dx >= width {
            continue;
        }
        let tile = oam(4u * n + 2u);
        let attr = oam(4u * n + 3u);
        if (attr & 0x80u) != 0u {
            // Tall sprites are flipped as two squares.
            if height <= width {
                y = height - 1 - y;
            } else if y < width {
                y = width - 1 - y;
            } else {
                y = width + (width - 1) - (y - width);
            }
        }
        let table = select(base, second, (attr & 1u) != 0u);
        let palette = (attr >> 1u) & 7u;
        let tx = u32(select(dx, width - 1 - dx, (attr & 0x40u) != 0u));
        let cell = (tile + tx / 8u) & 15u;
        let line = ((tile >> 4u) + u32(y) / 8u) & 15u;
        let c = tile_dot(table + (line * 16u + cell) * 16u, tx % 8u, u32(y) % 8u, 4u);
        if c != 0u {
            return Dot(cgram(128u + palette * 16u + c), z[(attr >> 4u) & 3u], OBJ, palette >= 4u);
        }
    }
    return CLEAR;
}

// Whether a layer is inside its windows in column `x`.
fn window(layer: u32, x: u32) -> bool {
    let chosen = reg(WINDOW_SELECT + layer / 2u) >> (4u * (layer & 1u));
    let logic = (reg(WINDOW_LOGIC) >> (2u * layer)) & 3u;
    let a = (x >= reg(WINDOW) && x <= reg(WINDOW + 1u)) != ((chosen & 1u) != 0u);
    let b = (x >= reg(WINDOW + 2u) && x <= reg(WINDOW + 3u)) != ((chosen & 4u) != 0u);
    let first = (chosen & 2u) != 0u;
    let second = (chosen & 8u) != 0u;
    if first && second {
        switch logic {
            case 0u: { return a || b; }
            case 1u: { return a && b; }
            case 2u: { return a != b; }
            default: { return a == b; }
        }
    }
    return (first && a) || (second && b);
}

// What shows in a column of the main or sub screen.
fn front(enabled: u32, windows: u32, line: u32, column: u32, x: u32) -> Dot {
    let mode = reg(BGMODE) & 7u;
    let hires = mode == 5u || mode == 6u;
    // Depths of sprites by priority, and of each background's two.
    var sprite_z = vec4(2u, 4u, 6u, 7u);
    var bg_z = array<vec2<u32>, 4>(vec2(3u, 3u), vec2(1u, 5u), vec2(0u, 0u), vec2(0u, 0u));
    // Bits per dot of each background.
    var depths = vec4(8u, 0u, 0u, 0u);
    switch mode {
        case 0u: {
            sprite_z = vec4(3u, 6u, 9u, 12u);
            bg_z = array<vec2<u32>, 4>(vec2(8u, 11u), vec2(7u, 10u), vec2(2u, 5u), vec2(1u, 4u));
            depths = vec4(2u, 2u, 2u, 2u);
        }
        case 1u: {
            sprite_z = vec4(4u, 6u, 9u, 12u);
            let third = select(5u, 13u, (reg(BGMODE) & 8u) != 0u);
            bg_z = array<vec2<u32>, 4>(vec2(8u, 11u), vec2(7u, 10u), vec2(3u, third), vec2(0u, 0u));
            depths = vec4(4u, 4u, 2u, 0u);
        }
        case 2u, 3u, 4u, 5u: {
            sprite_z = vec4(2u, 4u, 6u, 8u);
            bg_z = array<vec2<u32>, 4>(vec2(3u, 7u), vec2(1u, 5u), vec2(0u, 0u), vec2(0u, 0u));
            if mode == 2u {
                depths = vec4(4u, 4u, 0u, 0u);
            } else if mode == 3u {
                depths = vec4(8u, 4u, 0u, 0u);
            } else if mode == 4u {
                depths = vec4(8u, 2u, 0u, 0u);
            } else {
                depths = vec4(4u, 2u, 0u, 0u);
            }
        }
        case 6u: {
            sprite_z = vec4(1u, 3u, 4u, 6u);
            bg_z = array<vec2<u32>, 4>(vec2(2u, 5u), vec2(0u, 0u), vec2(0u, 0u), vec2(0u, 0u));
            depths = vec4(4u, 0u, 0u, 0u);
        }
        default: {
            if (reg(SETINI) & 0x40u) != 0u {
                depths = vec4(8u, 8u, 0u, 0u);
            }
        }
    }

    var best = Dot(0u, 0u, BACKDROP, true);
    for (var n = 0u; n < 5u; n++) {
        if ((enabled >> n) & 1u) == 0u || (((windows >> n) & 1u) != 0u && window(n, x)) {
            continue;
        }
        var dot = CLEAR;
        if n == OBJ {
            dot = sprite(line - 1u, sprite_z, i32(select(column, column / 2u, hires)));
        } else if depths[n] != 0u {
            if mode == 7u {
                dot = mode7(n, line, bg_z[n], column);
            } else {
                dot = background(n, line, depths[n], bg_z[n], column);
            }
        }
        if dot.z > best.z {
            best = dot;
        }
    }
    return best;
}

fn mix_colours(a: u32, b: u32, subtract: bool, half: bool) -> u32 {
    var out = 0u;
    for (var shift = 0u; shift < 15u; shift += 5u) {
        let x = i32((a >> shift) & 31u);
        let y = i32((b >> shift) & 31u);
        var v = x + y;
        if subtract {
            v = max(x - y, 0);
        }
        if half {
            v /= 2;
        }
        out |= u32(min(v, 31)) << shift;
    }
    return out;
}

fn expand(colour: u32, brightness: u32) -> u32 {
    var v = vec3(colour & 31u, (colour >> 5u) & 31u, (colour >> 10u) & 31u) * brightness / 15u;
    v = (v << vec3(3u)) | (v >> vec3(2u));
    return (v.x << 16u) | (v.y << 8u) | v.z;
}

fn region(how: u32, inside: bool) -> bool {
    switch how {
        case 0u: { return false; }
        case 1u: { return !inside; }
        case 2u: { return inside; }
        default: { return true; }
    }
}

fn pixel(x: u32, y: u32) -> u32 {
    if (reg(INIDISP) & 0x80u) != 0u {
        return 0u;
    }
    let line = y + 1u;
    let mode = reg(BGMODE) & 7u;
    let hires = mode == 5u || mode == 6u;
    let shows_both = hires || (reg(SETINI) & 8u) != 0u;
    let main_column = select(x, 2u * x + 1u, hires);
    let sub_column = select(x, 2u * x, hires);

    var main = front(reg(MAIN_LAYERS), reg(MAIN_WINDOWS), line, main_column, x);
    if main.layer == BACKDROP {
        main.colour = cgram(0u);
    }
    let cgwsel = reg(CGWSEL);
    let cgadsub = reg(CGADSUB);
    let inside = window(COLOUR, x);
    let clipped = region(cgwsel >> 6u, inside);
    if clipped {
        main.colour = 0u;
    }
    var colour = main.colour;
    let applies = main.math && ((cgadsub >> main.layer) & 1u) != 0u && !region((cgwsel >> 4u) & 3u, inside);
    var sub = Dot(0u, 0u, BACKDROP, true);
    if shows_both || (applies && (cgwsel & 2u) != 0u) {
        sub = front(reg(SUB_LAYERS), reg(SUB_WINDOWS), line, sub_column, x);
    }
    let empty = sub.layer == BACKDROP;
    if empty {
        sub.colour = reg(FIXED);
    }
    if applies {
        let from_sub = (cgwsel & 2u) != 0u;
        let other = select(reg(FIXED), sub.colour, from_sub);
        let half = (cgadsub & 0x40u) != 0u && !clipped && !(from_sub && empty);
        colour = mix_colours(colour, other, (cgadsub & 0x80u) != 0u, half);
    }
    let brightness = reg(INIDISP) & 15u;
    var rgb = expand(colour, brightness);
    if shows_both {
        rgb = (rgb & 0xfefefeu) / 2u + (expand(sub.colour, brightness) & 0xfefefeu) / 2u;
    }
    return rgb;
}
