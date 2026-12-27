// The part of every line compositor that does not depend on the console: each
// invocation makes one pixel of one recorded line. The console's shader, placed
// after this, defines `pixel`, and reads the line's registers with `reg` and
// the video memory as it was at that line with `mem`.

struct Globals {
    width: u32,
    // Words of one line's record: its row, registers, and table of pages.
    stride: u32,
    registers: u32,
    unused: u32,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var<storage, read> records: array<u32>;
@group(0) @binding(2) var<storage, read> pages: array<u32>;
@group(0) @binding(3) var<storage, read_write> output: array<u32>;

// Where the line's record starts.
var<private> record: u32;

fn reg(n: u32) -> u32 {
    return records[record + 1u + n];
}

fn mem(at: u32) -> u32 {
    return pages[records[record + 1u + globals.registers + (at >> 8u)] + (at & 255u)];
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= globals.width {
        return;
    }
    record = id.y * globals.stride;
    output[id.y * globals.width + id.x] = pixel(id.x, records[record]);
}
