// The video display processor in a compute shader. It does what `vdp.rs` does,
// a dot at a time; see there for what it all means. The sprite flags the
// program can read are left to the processor.

// The line's registers are those of the chip, then whether the picture shows.
const SHOWN = 24u;

// Where colours and vertical scroll are in the memory; video memory comes first.
const CRAM = 0x4000u;
const VSRAM = 0x4020u;

struct Dot {
    // Palette and colour; colour 0 is transparent.
    color: u32,
    high: bool,
}

const CLEAR = Dot(0u, false);

fn vram(a: u32) -> u32 {
    let at = a & 0xffffu;
    return (mem(at >> 2u) >> (8u * (at & 3u))) & 0xffu;
}

fn word(at: u32) -> u32 {
    return (vram(at) << 8u) | vram(at + 1u);
}

fn cram(n: u32) -> u32 {
    return (mem(CRAM + (n >> 1u)) >> (16u * (n & 1u))) & 0xffffu;
}

fn vsram(n: u32) -> u32 {
    return (mem(VSRAM + (n >> 1u)) >> (16u * (n & 1u))) & 0xffffu;
}

fn opaque(d: Dot) -> bool {
    return (d.color & 15u) != 0u;
}

fn tile_dot(tile: u32, x: u32, y: u32) -> u32 {
    let byte = vram(tile * 32u + y * 4u + x / 2u);
    return select(byte & 15u, byte >> 4u, (x & 1u) == 0u);
}

fn cell(entry: u32, x: u32, y: u32) -> Dot {
    let u = select(x, 7u - x, (entry & 0x0800u) != 0u);
    let v = select(y, 7u - y, (entry & 0x1000u) != 0u);
    let color = tile_dot(entry & 0x7ffu, u, v);
    return Dot(color | (((entry >> 13u) & 3u) << 4u), (entry & 0x8000u) != 0u);
}

fn plane_size(bits: u32) -> u32 {
    switch bits & 3u {
        case 1u: { return 64u; }
        case 3u: { return 128u; }
        default: { return 32u; }
    }
}

// The dot of plane A (`which` 0) or B (1).
fn plane(which: u32, x: u32, line: u32) -> Dot {
    var base = (reg(2u) & 0x38u) << 10u;
    if which != 0u {
        base = (reg(4u) & 7u) << 13u;
    }
    let across = plane_size(reg(16u));
    let down = plane_size(reg(16u) >> 4u);
    let table = (reg(13u) & 0x3fu) << 10u;
    var entry = 0u;
    switch reg(11u) & 3u {
        case 1u: { entry = line & 7u; }
        case 2u: { entry = line & ~7u; }
        case 3u: { entry = line; }
        default: {}
    }
    let scroll = word(table + entry * 4u + which * 2u) & 0x3ffu;
    var vscroll = vsram(which);
    if (reg(11u) & 4u) != 0u {
        vscroll = vsram(min(x / 16u * 2u + which, 39u));
    }
    let px = (x + across * 32u - scroll) % (across * 8u);
    let py = (line + vscroll) % (down * 8u);
    let at = base + ((py / 8u) * across + px / 8u) * 2u;
    return cell(word(at), px % 8u, py % 8u);
}

// Whether the column shows the window instead of plane A.
fn in_window(x: u32, line: u32, width: u32) -> bool {
    let h = reg(17u);
    let v = reg(18u);
    let row = (v & 0x1fu) * 8u;
    let below = (v & 0x80u) != 0u;
    if (below && line >= row) || (!below && line < row) {
        return true;
    }
    let column = min((h & 0x1fu) * 16u, width);
    if (h & 0x80u) != 0u {
        return x >= column;
    }
    return x < column;
}

fn sprite(x: i32, line: u32, width: u32) -> Dot {
    let h40 = (reg(12u) & 1u) != 0u;
    let table = (reg(5u) & select(0x7fu, 0x7eu, h40)) << 9u;
    let total = select(64u, 80u, h40);
    let per_line = select(16u, 20u, h40);
    var index = 0u;
    var found = 0u;
    var dots = 0u;
    var seen = false;
    for (var n = 0u; n < total; n++) {
        let at = table + index * 8u;
        let y = i32(word(at) & 0x3ffu) - 128;
        let shape = vram(at + 2u);
        let link = vram(at + 3u) & 0x7fu;
        let cells_x = ((shape >> 2u) & 3u) + 1u;
        let cells_y = (shape & 3u) + 1u;
        let row = i32(line) - y;
        if row >= 0 && row < i32(cells_y * 8u) {
            found++;
            if found > per_line {
                break;
            }
            let attr = word(at + 4u);
            let raw_x = word(at + 6u) & 0x1ffu;
            // A sprite at the left edge of the plane hides those after it.
            if raw_x == 0u && seen {
                break;
            }
            seen = seen || raw_x != 0u;
            let dx = x - (i32(raw_x) - 128);
            // Only so many dots of sprites are fetched for a line.
            if dx >= 0 && dx < i32(cells_x * 8u) && dots + u32(dx) < width {
                var r = u32(row);
                if (attr & 0x1000u) != 0u {
                    r = cells_y * 8u - 1u - r;
                }
                var column = u32(dx);
                if (attr & 0x0800u) != 0u {
                    column = cells_x * 8u - 1u - column;
                }
                // Tiles run down the columns.
                let tile = (attr & 0x7ffu) + column / 8u * cells_y + r / 8u;
                let color = tile_dot(tile, column % 8u, r % 8u);
                if color != 0u {
                    return Dot(color | (((attr >> 13u) & 3u) << 4u), (attr & 0x8000u) != 0u);
                }
            }
            dots += cells_x * 8u;
        }
        index = link;
        if index == 0u || index >= total {
            break;
        }
    }
    return CLEAR;
}

fn level(n: u32) -> u32 {
    var levels = array<u32, 8>(0u, 52u, 87u, 116u, 144u, 172u, 206u, 255u);
    return levels[n];
}

// A colour at normal (1), half (0) or raised (2) brightness.
fn rgb(color: u32, light: u32) -> u32 {
    let c = cram(color & 63u);
    var v = vec3(level((c >> 1u) & 7u), level((c >> 5u) & 7u), level((c >> 9u) & 7u));
    if light == 0u {
        v /= 2u;
    } else if light == 2u {
        v = v / 2u + vec3(128u);
    }
    return (v.x << 16u) | (v.y << 8u) | v.z;
}

fn pixel(column: u32, line: u32) -> u32 {
    let width = select(256u, 320u, (reg(12u) & 1u) != 0u);
    let background = reg(7u) & 63u;
    if reg(SHOWN) == 0u {
        return rgb(background, 1u);
    }
    // The narrow mode fills the same width of a television.
    let x = column * width / 320u;
    var a: Dot;
    if in_window(x, line, width) {
        let base = (reg(3u) & select(0x3eu, 0x3cu, width == 320u)) << 10u;
        let across = select(32u, 64u, width == 320u);
        a = cell(word(base + (line / 8u * across + x / 8u) * 2u), x % 8u, line % 8u);
    } else {
        a = plane(0u, x, line);
    }
    let b = plane(1u, x, line);
    var s = sprite(i32(x), line, width);
    let effects = (reg(12u) & 8u) != 0u;
    var light = 1u;
    if effects && !(a.high || b.high) {
        light = 0u;
    }
    // Colours 62 and 63 of sprites change what is below instead.
    if effects && (s.color == 0x3eu || s.color == 0x3fu) {
        light = select(0u, light + 1u, s.color == 0x3eu);
        s = CLEAR;
    } else if effects && ((s.high && opaque(s)) || (s.color & 15u) == 14u) {
        light = 1u;
    }
    var order = array<Dot, 3>(s, a, b);
    for (var pass_ = 0u; pass_ < 2u; pass_++) {
        for (var n = 0u; n < 3u; n++) {
            let d = order[n];
            if opaque(d) && d.high == (pass_ == 0u) {
                return rgb(d.color, light);
            }
        }
    }
    return rgb(background, light);
}
