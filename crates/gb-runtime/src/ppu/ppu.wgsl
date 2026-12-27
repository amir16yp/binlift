// The picture processor in a compute shader. It does what `ppu.rs` does, a dot
// at a time; see there for what it all means.

// The line's registers, in the order `hardware.rs` records them.
const LCDC = 0u;
const SCY = 1u;
const SCX = 2u;
const BGP = 3u;
const OBP = 4u;
const WX = 6u;
const WINDOW = 7u;
const WINDOW_LINE = 8u;
const COLOUR = 9u;
const BY_POSITION = 10u;

// Where sprites and colour palettes are in the memory, after video memory.
const OAM = 0x1000u;
const PALETTES = 0x1028u;

fn vram(a: u32) -> u32 {
    return (mem(a >> 2u) >> (8u * (a & 3u))) & 0xffu;
}

fn oam(a: u32) -> u32 {
    return (mem(OAM + (a >> 2u)) >> (8u * (a & 3u))) & 0xffu;
}

fn tile_pixel(bank: u32, at: u32, x: u32) -> u32 {
    let lo = vram(bank * 0x2000u + at);
    let hi = vram(bank * 0x2000u + at + 1u);
    return ((lo >> (7u - x)) & 1u) | (((hi >> (7u - x)) & 1u) << 1u);
}

fn grey(n: u32) -> u32 {
    var shades = array<u32, 4>(0xffffffu, 0xaaaaaau, 0x555555u, 0u);
    return shades[n];
}

// A colour of a colour palette.
fn rgb(sprites: u32, palette: u32, n: u32) -> u32 {
    let at = sprites * 64u + palette * 8u + n * 2u;
    let c = (mem(PALETTES + (at >> 2u)) >> (8u * (at & 2u))) & 0xffffu;
    var v = vec3(c & 31u, (c >> 5u) & 31u, (c >> 10u) & 31u);
    v = (v << vec3(3u)) | (v >> vec3(2u));
    return (v.x << 16u) | (v.y << 8u) | v.z;
}

// Colour number and attributes of the background at a place in a map.
fn map_pixel(map: u32, x: u32, y: u32) -> vec2<u32> {
    let entry = map + y / 8u * 32u + x / 8u;
    let tile = vram(entry);
    var attributes = 0u;
    if reg(COLOUR) != 0u {
        attributes = vram(0x2000u + entry);
    }
    // Tiles count from the start of memory, or signed around the middle.
    var data = tile * 16u;
    if (reg(LCDC) & 0x10u) == 0u {
        data = u32(0x1000 + (i32(tile << 24u) >> 24u) * 16);
    }
    let row = select(y % 8u, 7u - y % 8u, (attributes & 0x40u) != 0u);
    let column = select(x % 8u, 7u - x % 8u, (attributes & 0x20u) != 0u);
    return vec2(tile_pixel((attributes >> 3u) & 1u, data + row * 2u, column), attributes);
}

struct Sprite {
    pixel: u32,
    attributes: u32,
}

// The frontmost sprite with a dot in column `x`. The first ten that cover the
// line count, in memory order.
fn sprite(x: i32, y: u32) -> Sprite {
    let tall = (reg(LCDC) & 4u) != 0u;
    let height = select(8u, 16u, tall);
    let by_position = reg(BY_POSITION) != 0u;
    var out = Sprite(0u, 0u);
    var best = 256u;
    var found = 0u;
    for (var n = 0u; n < 40u && found < 10u; n++) {
        let top = oam(n * 4u);
        let above = y + 16u;
        if above < top || above >= top + height {
            continue;
        }
        found++;
        let left = oam(n * 4u + 1u);
        let column = x - (i32(left) - 8);
        if column < 0 || column >= 8 {
            continue;
        }
        var tile = oam(n * 4u + 2u);
        let attributes = oam(n * 4u + 3u);
        var row = above - top;
        if (attributes & 0x40u) != 0u {
            row = height - 1u - row;
        }
        if tall {
            tile &= 0xfeu;
        }
        var bank = 0u;
        if reg(COLOUR) != 0u {
            bank = (attributes >> 3u) & 1u;
        }
        let flipped = select(column, 7 - column, (attributes & 0x20u) != 0u);
        let pixel = tile_pixel(bank, tile * 16u + row * 2u, u32(flipped));
        if pixel == 0u || (out.pixel != 0u && !(by_position && left < best)) {
            continue;
        }
        out = Sprite(pixel, attributes);
        best = left;
    }
    return out;
}

fn pixel(x: u32, y: u32) -> u32 {
    let lcdc = reg(LCDC);
    let colour = reg(COLOUR) != 0u;
    // Turning off the background of the original leaves it white.
    let background = colour || (lcdc & 1u) != 0u;
    var under = vec2(0u, 0u);
    if background {
        if reg(WINDOW) != 0u && x + 7u >= reg(WX) {
            let map = select(0x1800u, 0x1c00u, (lcdc & 0x40u) != 0u);
            under = map_pixel(map, x + 7u - reg(WX), reg(WINDOW_LINE));
        } else {
            let map = select(0x1800u, 0x1c00u, (lcdc & 0x08u) != 0u);
            under = map_pixel(map, (x + reg(SCX)) & 255u, (y + reg(SCY)) & 255u);
        }
    }
    var out = grey(0u);
    if colour {
        out = rgb(0u, under.y & 7u, under.x);
    } else if background {
        out = grey((reg(BGP) >> (under.x * 2u)) & 3u);
    }

    if (lcdc & 2u) == 0u {
        return out;
    }
    let s = sprite(i32(x), y);
    if s.pixel == 0u {
        return out;
    }
    let behind = ((s.attributes & 0x80u) != 0u || (under.y & 0x80u) != 0u) && under.x != 0u;
    // There, the colour console can put all sprites on top.
    if behind && (!colour || (lcdc & 1u) != 0u) {
        return out;
    }
    if colour {
        return rgb(1u, s.attributes & 7u, s.pixel);
    }
    return grey((reg(OBP + ((s.attributes >> 4u) & 1u)) >> (s.pixel * 2u)) & 3u);
}
