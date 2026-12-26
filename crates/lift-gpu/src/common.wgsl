// The part of every rasterizer that does not depend on the console: each
// invocation owns one pixel and runs through the primitives of its tile in
// order, so that blending and depth tests see what came before. The console's
// shader, placed after this, defines `shade`.

struct Globals {
    width: u32,
    height: u32,
    // The first tile of the dispatch, and how many are in a row.
    tile_x: u32,
    tile_y: u32,
    tiles_x: u32,
    // Words of one primitive.
    stride: u32,
    has_depth: u32,
    unused: u32,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var<storage, read_write> colors: array<u32>;
@group(0) @binding(2) var<storage, read_write> depths: array<u32>;
@group(0) @binding(3) var<storage, read> prims: array<u32>;
@group(0) @binding(4) var<storage, read> data: array<u32>;
// For each tile where its list starts and how long it is, then the lists.
@group(0) @binding(5) var<storage, read> bins: array<u32>;

// The pixel being made.
var<private> color: u32;
var<private> depth: u32;

@compute @workgroup_size(8, 8)
fn main(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_id) local: vec3<u32>) {
    let x = (globals.tile_x + group.x) * 8u + local.x;
    let y = (globals.tile_y + group.y) * 8u + local.y;
    if x >= globals.width || y >= globals.height {
        return;
    }
    let tile = group.y * globals.tiles_x + group.x;
    let start = bins[2u * tile];
    let count = bins[2u * tile + 1u];
    if count == 0u {
        return;
    }
    let at = y * globals.width + x;
    let color_was = colors[at];
    color = color_was;
    var depth_was = 0u;
    if globals.has_depth != 0u {
        depth_was = depths[at];
    }
    depth = depth_was;
    _ = arrayLength(&data);
    for (var i = 0u; i < count; i++) {
        shade(bins[start + i] * globals.stride, i32(x), i32(y));
    }
    if color != color_was {
        colors[at] = color;
    }
    if globals.has_depth != 0u && depth != depth_was {
        depths[at] = depth;
    }
}
