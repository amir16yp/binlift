// The video display processor in a compute shader. It does what `vdp.rs` does,
// a dot at a time; see there for what it all means. The sprite flags the
// program can read are left to the processor.

// The line's registers are the chip's sixteen, then the vertical scroll.
const SCROLL = 16u;

const CRAM = 0x1000u;

fn vram(a: u32) -> u32 {
    let at = a & 0x3fffu;
    return (mem(at >> 2u) >> (8u * (at & 3u))) & 0xffu;
}

fn colour(n: u32) -> u32 {
    let c = (mem(CRAM + (n >> 2u)) >> (8u * (n & 3u))) & 0xffu;
    return ((c & 3u) * 85u << 16u) | (((c >> 2u) & 3u) * 85u << 8u) | (((c >> 4u) & 3u) * 85u);
}

// The colour number of a dot of the pattern row at `at`.
fn pattern(at: u32, x: u32) -> u32 {
    let bit = 7u - x;
    var v = 0u;
    for (var plane = 0u; plane < 4u; plane++) {
        v |= ((vram(at + plane) >> bit) & 1u) << plane;
    }
    return v;
}

// The colour of the frontmost sprite in column `x`, or 0.
fn sprite(x: i32, y: u32) -> u32 {
    let table = (reg(5u) & 0x7eu) << 7u;
    let zoom = reg(1u) & 1u;
    let tall = (reg(1u) & 2u) != 0u;
    let height = select(8u, 16u, tall) << zoom;
    var found = 0u;
    for (var n = 0u; n < 64u; n++) {
        let top = vram(table + n);
        if top == 0xd0u {
            break;
        }
        // A sprite starts on the line after its position.
        let row = (y + 256u - top - 1u) & 0xffu;
        if row >= height {
            continue;
        }
        found++;
        if found > 8u {
            break;
        }
        let entry = table + 0x80u + 2u * n;
        let left = i32(vram(entry)) - select(0, 8, (reg(0u) & 8u) != 0u);
        let dx = x - left;
        if dx < 0 || dx >= i32(8u << zoom) {
            continue;
        }
        var tile = vram(entry + 1u) | select(0u, 256u, (reg(6u) & 4u) != 0u);
        if tall {
            tile &= ~1u;
        }
        let c = pattern(tile * 32u + (row >> zoom) * 4u, u32(dx) >> zoom);
        if c != 0u {
            return 16u + c;
        }
    }
    return 0u;
}

fn pixel(x: u32, y: u32) -> u32 {
    let r0 = reg(0u);
    let backdrop = 16u + (reg(7u) & 15u);
    if (reg(1u) & 0x40u) == 0u || ((r0 & 0x20u) != 0u && x < 8u) {
        return colour(backdrop);
    }
    // The top two rows and the right eight columns can stand still.
    var across = reg(8u);
    if (r0 & 0x40u) != 0u && y < 16u {
        across = 0u;
    }
    var down = reg(SCROLL);
    if (r0 & 0x80u) != 0u && x >= 192u {
        down = 0u;
    }
    let bx = (x + 256u - across) & 0xffu;
    let by = (y + down) % 224u;
    let entry = ((reg(2u) & 0x0eu) << 10u) + (by / 8u * 32u + bx / 8u) * 2u;
    let tile = vram(entry) | (vram(entry + 1u) << 8u);
    let row = select(by % 8u, 7u - by % 8u, (tile & 0x400u) != 0u);
    let column = select(bx % 8u, 7u - bx % 8u, (tile & 0x200u) != 0u);
    let c = pattern((tile & 0x1ffu) * 32u + row * 4u, column);
    let palette = select(0u, 16u, (tile & 0x800u) != 0u);
    let in_front = (tile & 0x1000u) != 0u && c != 0u;
    let s = sprite(i32(x), y);
    if s != 0u && !in_front {
        return colour(s);
    }
    return colour(palette + c);
}
