// Draws Direct3D 9 with WebGPU. The commands are those of `d3d9.rs`, which leaves
// the ones for version 8 as they are: this is the renderer for both.
"use strict";

// The types of the elements of vertices: their format, what WGSL reads, the size
// and the four numbers they stand for.
const ELEMENTS = [
  ["float32", "f32", 4, (a) => `vec4f(${a}, 0.0, 0.0, 1.0)`],
  ["float32x2", "vec2f", 8, (a) => `vec4f(${a}, 0.0, 1.0)`],
  ["float32x3", "vec3f", 12, (a) => `vec4f(${a}, 1.0)`],
  ["float32x4", "vec4f", 16, (a) => a],
  ["unorm8x4", "vec4f", 4, (a) => `${a}.zyxw`],
  ["uint8x4", "vec4u", 4, (a) => `vec4f(${a})`],
  ["sint16x2", "vec2i", 4, (a) => `vec4f(vec2f(${a}), 0.0, 1.0)`],
  ["sint16x4", "vec4i", 8, (a) => `vec4f(${a})`],
  ["unorm8x4", "vec4f", 4, (a) => a],
  ["snorm16x2", "vec2f", 4, (a) => `vec4f(${a}, 0.0, 1.0)`],
  ["snorm16x4", "vec4f", 8, (a) => a],
  ["unorm16x2", "vec2f", 4, (a) => `vec4f(${a}, 0.0, 1.0)`],
  ["unorm16x4", "vec4f", 8, (a) => a],
  ["uint32", "u32", 4, (a) => `vec4f(vec3f((vec3u(${a}) >> vec3u(0u, 10u, 20u)) & vec3u(1023u)), 1.0)`],
  ["uint32", "u32", 4, (a) => `vec4f(vec3f(bitcast<vec3i>(vec3u(${a}) << vec3u(22u, 12u, 2u)) >> vec3u(22u)) / 511.0, 1.0)`],
  ["float16x2", "vec2f", 4, (a) => `vec4f(${a}, 0.0, 1.0)`],
  ["float16x4", "vec4f", 8, (a) => a],
  // Whole numbers of programs of OpenGL, as they are.
  ["uint32x4", "vec4u", 16, (a) => a],
];

// The elements that a format of vertices stands for.
function elementsOf(fvf) {
  const out = [];
  let offset = 0;
  const add = (type, usage, index = 0) => {
    out.push({ stream: 0, offset, type, usage, index });
    offset += ELEMENTS[type][2];
  };
  const position = fvf & 0x400e;
  if (position === 4) add(3, 9);
  else if (position === 0x4002) add(3, 0);
  else if (position) {
    add(2, 0);
    let weights = position > 4 ? (position - 4) / 2 : 0;
    const last = weights && fvf & 0x9000;
    if (last) weights--;
    if (weights) add(weights - 1, 1);
    if (last) add(fvf & 0x1000 ? 5 : 4, 2);
  }
  if (fvf & 0x10) add(2, 3);
  if (fvf & 0x20) add(0, 4);
  if (fvf & 0x40) add(4, 10);
  if (fvf & 0x80) add(4, 10, 1);
  for (let i = 0; i < (fvf >> 8 & 15); i++) add([1, 2, 3, 0][fvf >> 16 + 2 * i & 3], 5, i);
  return out;
}

const toHalf = (() => {
  const f = new Float32Array(1), u = new Uint32Array(f.buffer);
  return (v) => {
    f[0] = v;
    const sign = u[0] >>> 16 & 0x8000, e = (u[0] >>> 23 & 255) - 112, m = u[0] & 0x7fffff;
    if (e >= 31) return sign | 0x7c00;
    if (e <= 0) return e < -10 ? sign : sign | (m | 0x800000) + (1 << 13 - e) >> 14 - e;
    return sign | (e << 10) + (m + 0x1000 >> 13);
  };
})();
const fromHalf = (h) => {
  const e = h >> 10 & 31, m = h & 1023, s = h & 0x8000 ? -1 : 1;
  return e === 31 ? (m ? NaN : s * Infinity) : e ? s * 2 ** (e - 15) * (1 + m / 1024) : s * 2 ** -14 * m / 1024;
};

// How a format of Direct3D is kept: that of WebGPU, the bytes of a pixel of it,
// and which parts a shader has to fill in (see `texture9`).
const RAW = {
  31: ["rgb10a2unorm", 4], 35: ["rgb10a2unorm", 4], 34: ["rg16float", 4, 2], 36: ["rgba16float", 8], 60: ["rg8snorm", 2, 2],
  63: ["rgba8snorm", 4], 81: ["r16float", 2, 3], 111: ["r16float", 2, 1], 112: ["rg16float", 4, 2], 113: ["rgba16float", 8],
  114: ["r32float", 4, 1], 115: ["rg32float", 8, 2], 116: ["rgba32float", 16],
  // The page's own, of whole numbers.
  0x7001: ["rgba32uint", 16], 0x7002: ["rgba32sint", 16],
};
// Which of whole numbers a format of WebGPU is, if of any.
const integral = (gpu) => gpu?.endsWith("uint") && gpu.startsWith("rgba32") ? "uint" : gpu?.endsWith("sint") ? "sint" : null;
const OPAQUE = new Set([20, 22, 23, 24, 30, 33]);
const BC = new Map([[DXT1, "bc1-rgba-unorm"], [DXT2, "bc2-rgba-unorm"], [DXT3, "bc2-rgba-unorm"], [DXT4, "bc3-rgba-unorm"], [DXT5, "bc3-rgba-unorm"]]);

// Pixels as the program has them, in rows without gaps, to those of WebGPU.
function convert9(data, format, width, height, row) {
  const n = width * height;
  switch (format) {
    case 21: case 22: case 35: {
      const words = new Uint32Array(data.slice(0, 4 * n).buffer);
      if (format === 35) for (let i = 0; i < n; i++) words[i] = words[i] & 0xc00ffc00 | words[i] >>> 20 & 1023 | (words[i] & 1023) << 20;
      else {
        const alpha = format === 22 ? 0xff000000 : 0;
        for (let i = 0; i < n; i++) words[i] = words[i] & 0xff00ff00 | words[i] >>> 16 & 255 | (words[i] & 255) << 16 | alpha;
      }
      return new Uint8Array(words.buffer);
    }
    case 33: {
      const out = data.slice(0, 4 * n);
      for (let i = 3; i < out.length; i += 4) out[i] = 255;
      return out;
    }
    case 34: case 36: case 81: {
      const all = data.slice(0, row * height), numbers = new Uint16Array(all.buffer, 0, all.length >> 1);
      for (let i = 0; i < numbers.length; i++) numbers[i] = toHalf(numbers[i] / 65535);
      return all;
    }
  }
  return RAW[format] || format === 32 ? data : decode(data, format, width, height, row);
}

// The words of the block that all shaders share, in order.
const SHARED = [
  ["world", 16, "mat4x4f"], ["view", 16, "mat4x4f"], ["projection", 16, "mat4x4f"], ["textures", 128, "array<mat4x4f, 8>"],
  ["screen", 4], ["diffuse", 4], ["ambient", 4], ["specular", 4], ["emissive", 4], ["globalAmbient", 4], ["fogColor", 4],
  ["fog", 4], // start, end, density, whether depth is that of the view
  ["factor", 4],
  ["misc", 4], // what alpha is compared with, power, number of lights
  ["shift", 4], // half a pixel, bias of depth
  ["point", 4], ["scale", 4], // size, least, most, whether it is scaled, and by what
  ["lights", 224, "array<Light, 8>"], ["bias", 20, "array<vec4f, 5>"], ["border", 64, "array<vec4f, 16>"],
  ["planes", 24, "array<vec4f, 6>"], ["bump", 32, "array<vec4f, 8>"], ["shine", 32, "array<vec4f, 8>"], ["constant", 32, "array<vec4f, 8>"],
];
const PLACE = {};
const SHARED_SIZE = 4 * SHARED.reduce((at, [name, size]) => (PLACE[name] = at, at + size), 0);
// Constants: numbers, then integers and booleans.
const VERTEX_SIZE = 16 * (256 + 16 + 4), PIXEL_SIZE = 16 * (224 + 16 + 4);
const HEAD9 = `diagnostic(off, derivative_uniformity);
struct Light { diffuse: vec4f, specular: vec4f, ambient: vec4f, position: vec4f, direction: vec4f, attenuation: vec4f, spot: vec4f }
struct Shared { ${SHARED.map(([name, , type]) => `${name}: ${type ?? "vec4f"}`).join(", ")} }
struct VertexConstants { f: array<vec4f, 256>, i: array<vec4i, 16>, b: array<vec4u, 4> }
struct PixelConstants { f: array<vec4f, 224>, i: array<vec4i, 16>, b: array<vec4u, 4> }
@group(0) @binding(0) var<uniform> u: Shared;
@group(0) @binding(1) var<uniform> vc: VertexConstants;
@group(0) @binding(2) var<uniform> pc: PixelConstants;
${HELPERS9}`;

// The states that a pipeline is made for.
const PIPELINE_STATES = [7, 9, 14, 15, 19, 20, 22, 23, 25, 27, 28, 29, 35, 52, 53, 54, 55, 56, 58, 59, 137, 140, 141, 143, 145, 146, 147, 148, 152,
  156, 168, 171, 175, 185, 186, 187, 188, 189, 190, 191, 192, 194, 206, 207, 208, 209, 300, 301, 302, 303, 304, 305, 306, 307, 308, 309, 310, 311, 312];
// What `blw_gpu_read` is asked for the result of a query as.
const QUERY = 0xffff, SLOTS = 4096;
const DIMENSIONS = ["2d", "cube", "3d", "2d-array"];

class Nine extends Gpu {
  static async create(canvas) {
    const adapter = await navigator.gpu?.requestAdapter({ powerPreference: "high-performance" });
    if (!adapter) throw new Error("This game needs WebGPU, which this browser does not offer.");
    const requiredFeatures = ["texture-compression-bc", "float32-filterable", "float32-blendable"].filter((f) => adapter.features.has(f));
    const requiredLimits = { maxColorAttachmentBytesPerSample: adapter.limits.maxColorAttachmentBytesPerSample };
    return new Nine(canvas, await adapter.requestDevice({ requiredFeatures, requiredLimits }));
  }

  // What version 9 needs besides the rest, when a program first uses it.
  prepare() {
    if (this.nine) return;
    this.nine = true;
    const { device } = this;
    this.stages = Array.from({ length: 20 }, () => new Map());
    this.bound = new Array(20).fill(0);
    this.using = [0, 0, 0, 0]; // format, declaration and shaders
    this.targets = [];
    this.queries = new Map();
    this.query = null;
    this.counting = false;
    this.slots = [];
    this.scissor = [0, 0, 1, 1];
    this.planes = new Float32Array(24);
    this.buffers = new Map();
    this.declarations = new Map();
    this.modules = new Map();
    this.groups = new Map();
    this.layouts = new Map();
    this.spare = new Map();
    this.retired = [];
    this.doomed = [];
    this.serial = 1; // of the commands that are being collected
    this.made = 0;
    this.vertexConstants = new ArrayBuffer(VERTEX_SIZE);
    this.pixelConstants = new ArrayBuffer(PIXEL_SIZE);
    // Each ring is filled here and goes to the page's graphics at once.
    const ring = (size, usage) => ({
      buffer: device.createBuffer({ size, usage: usage | GPUBufferUsage.COPY_DST }), bytes: new Uint8Array(size), at: 0, size,
    });
    this.blocks = ring(8 << 20, GPUBufferUsage.UNIFORM);
    this.stream = ring(16 << 20, GPUBufferUsage.VERTEX | GPUBufferUsage.INDEX);
    const visibility = GPUShaderStage.VERTEX | GPUShaderStage.FRAGMENT;
    this.sharedLayout = device.createBindGroupLayout({ entries: [0, 1, 2].map((binding) => ({ binding, visibility, buffer: { hasDynamicOffset: true } })) });
    this.sharedGroup = device.createBindGroup({
      layout: this.sharedLayout,
      entries: [SHARED_SIZE, VERTEX_SIZE, PIXEL_SIZE].map((size, binding) => ({ binding, resource: { buffer: this.blocks.buffer, size } })),
    });
    // What is read where no texture is bound: black.
    this.nothing = DIMENSIONS.map((dimension, kind) => {
      const layers = kind === 1 ? 6 : 1;
      const texture = device.createTexture({ size: [1, 1, layers], dimension: kind === 2 ? "3d" : "2d", format: "rgba8unorm", usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST });
      device.queue.writeTexture({ texture }, new Uint8Array(4 * layers).map((_, i) => i % 4 === 3 ? 255 : 0), { bytesPerRow: 4, rowsPerImage: 1 }, [1, 1, layers]);
      return { id: -1 - kind, kind, view: texture.createView({ dimension }), fix: 0, filterable: true };
    });
    this.changed();
  }

  // A part of the active query in the open pass: what passes is counted there.
  countStart() {
    if (!this.query || !this.pass || this.counting || this.slots.length === SLOTS) return;
    this.pass.beginOcclusionQuery(this.slots.length);
    this.slots.push(this.query);
    this.counting = true;
  }

  countStop() {
    if (this.counting) this.pass.endOcclusionQuery();
    this.counting = false;
  }

  end() {
    if (this.nine) this.countStop();
    super.end();
  }

  // Have the counts of the passes that are about to go.
  resolve() {
    const n = this.slots.length;
    if (!n) return () => {};
    const usage = GPUBufferUsage;
    const resolved = this.device.createBuffer({ size: 8 * n, usage: usage.QUERY_RESOLVE | usage.COPY_SRC });
    const read = this.device.createBuffer({ size: 8 * n, usage: usage.COPY_DST | usage.MAP_READ });
    this.encoder.resolveQuerySet(this.querySet, 0, n, resolved, 0);
    this.encoder.copyBufferToBuffer(resolved, 0, read, 0, 8 * n);
    const slots = this.slots.splice(0);
    return () => {
      const done = read.mapAsync(GPUMapMode.READ).then(() => {
        new BigUint64Array(read.getMappedRange()).forEach((count, i) => slots[i].total += count);
        read.destroy(), resolved.destroy();
      });
      for (const query of new Set(slots)) query.waiting.push(done);
    };
  }

  // The result of a query into the program's memory, when it is there.
  async count(id, to, memory) {
    const query = this.queries.get(id);
    await Promise.all(query?.waiting.splice(0) ?? []);
    const total = query?.total ?? 0n;
    new DataView(memory.buffer).setUint32(to, Number(total < 0xffffffffn ? total : 0xffffffffn), true);
  }

  // The depth buffer into a texture of floats. As for colors, `source` is upside
  // down: its second y is the row above the first of the target's.
  copyDepth(from, source, to, part, target) {
    const kept = from.depths.values().next().value;
    if (!kept || kept.texture.sampleCount > 1) return;
    this.end();
    this.begin();
    to.used = this.serial;
    const pipeline = this.cover("copy depth", () => {
      const module = this.device.createShaderModule({ code: `struct N { at: vec4f } @group(0) @binding(0) var<uniform> n: N; @group(0) @binding(1) var t: texture_depth_2d;
        @vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0, 0.0, 1.0); }
        @fragment fn fs(@builtin(position) p: vec4f) -> @location(0) vec4f { return vec4f(textureLoad(t, vec2u(vec2f(p.x + n.at.x, n.at.y + n.at.z * p.y)), 0), 0.0, 0.0, 1.0); }` });
      return this.device.createRenderPipeline({ layout: "auto", vertex: { module }, fragment: { module, targets: [{ format: "r32float" }] } });
    });
    const pass = this.encoder.beginRenderPass({ colorAttachments: [{ view: this.face(to, part), loadOp: "load", storeOp: "store" }] });
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, this.device.createBindGroup({ layout: pipeline.getBindGroupLayout(0), entries: [
      { binding: 0, resource: { buffer: this.numbers(source[1] > source[3]
        ? [source[0] - target[0], source[1] + target[1], -1, 0] : [source[0] - target[0], source[1] - target[1], 1, 0]) } },
      { binding: 1, resource: kept.texture.createView({ aspect: "depth-only" }) }] }));
    pass.setViewport(target[0], target[1], target[2] - target[0], target[3] - target[1], 0, 1);
    pass.draw(3);
    pass.end();
  }

  // Nothing of the last draw can be used again.
  changed() {
    this.sharedAt = this.vertexAt = this.pixelAt = this.last = null;
  }

  // ---- Commands -------------------------------------------------------------

  command(op, w) {
    if (op === 32) this.prepare();
    if (!this.nine) return super.command(op, w);
    switch (op) {
      case 7: case 8: case 9: case 10: case 11: case 12: case 13:
        this.sharedAt = null;
        if (op === 7 || op === 8) this.last = null;
        if (op === 8) this.stages[w[0]].set(w[1], w[2]);
        else super.command(op, w);
        break;
      case 14:
        this.bound[w[0]] = w[1];
        this.last = null;
        break;
      case 32:
        this.canvas.width = w[0], this.canvas.height = w[1];
        break;
      case 33:
        this.create9(w);
        break;
      case 34:
        this.upload(w);
        break;
      case 35: {
        const it = this.textures.get(w[0]) ?? this.buffers.get(w[0]);
        this.textures.delete(w[0]), this.buffers.delete(w[0]);
        this.declarations.delete(w[0]), this.shaders.delete(w[0]);
        if (it) this.retire(it), this.groups.clear();
        break;
      }
      case 36: {
        // Colors, and last of all the depths.
        const targets = Array.from({ length: w.length >> 1 }, (_, i) => ({ id: w[2 * i], part: w[2 * i + 1] }));
        if (JSON.stringify(targets) === JSON.stringify(this.targets)) break;
        this.end();
        this.targets = targets;
        this.last = null;
        break;
      }
      case 37:
        this.clear9(w[0], w[1], asFloat(w[2]), w[3], w.subarray(4));
        break;
      case 38:
        this.scissor = Array.from(w, (v) => v | 0);
        break;
      case 39:
        this.planes.set(Array.from(w.subarray(1), asFloat), 4 * w[0]);
        this.sharedAt = null;
        break;
      case 40:
        this.using[w[0]] = w[1];
        this.last = null;
        break;
      case 41: {
        const list = [];
        for (let i = 1; i + 1 < w.length; i += 2) {
          list.push({ stream: w[i] & 0xffff, offset: w[i] >>> 16, type: w[i + 1] & 255, usage: w[i + 1] >>> 16 & 255, index: w[i + 1] >>> 24 });
        }
        this.declarations.set(w[0], list);
        break;
      }
      case 42:
        this.shaders.set(w[0], parse9(w.slice(1)));
        break;
      case 43: {
        // Numbers, integers or booleans, of vertices or of pixels.
        const pixel = w[0] & 1, kind = w[0] >> 1, floats = pixel ? 224 : 256;
        new Uint32Array(pixel ? this.pixelConstants : this.vertexConstants)
          .set(w.subarray(2), [4 * w[1], 4 * (floats + w[1]), 4 * (floats + 16) + w[1]][kind]);
        if (pixel) this.pixelAt = null;
        else this.vertexAt = null;
        break;
      }
      case 44:
        this.fill(w);
        break;
      case 45:
        this.draw9(w);
        break;
      case 46:
        this.stretch({ id: w[0], part: w[1] }, w.subarray(2, 6), { id: w[6], part: w[7] }, w.subarray(8, 12), w[12]);
        break;
      case 47: {
        const to = this.textures.get(w[0]);
        const [r, g, b, a] = color(w[6]);
        if (to?.renderable) this.paint(this.face(to, w[1]), to, [r, g, b, a], w.subarray(2, 6), w[1] >>> 8);
        break;
      }
      case 51: {
        const to = this.textures.get(w[0]);
        const bits = Uint32Array.from(w.subarray(6, 10)), kind = integral(to?.gpu);
        const value = kind === "uint" ? bits : new (kind ? Int32Array : Float32Array)(bits.buffer);
        if (to?.renderable) this.paint(this.face(to, w[1]), to, [...value], w.subarray(2, 6), w[1] >>> 8);
        break;
      }
      case 52:
        this.stretchDepths(w[0], w[1], Array.from(w.subarray(2, 6), (v) => v | 0), Array.from(w.subarray(6, 10), (v) => v | 0), w[10], w[11]);
        break;
      case 53:
        this.opaque(w[0]);
        break;
      case 49:
        this.countStop();
        this.queries.set(w[0], this.query = { total: 0n, waiting: [] });
        this.countStart();
        break;
      case 50:
        this.countStop();
        this.query = null;
        break;
      case 48:
        this.mipmaps(this.textures.get(w[0]));
        break;
      default:
        super.command(op, w);
    }
  }

  submit() {
    if (!this.nine) return super.submit();
    let counted = () => {};
    if (this.encoder) {
      this.end();
      counted = this.resolve();
      for (const ring of [this.blocks, this.stream]) {
        if (ring.at) this.device.queue.writeBuffer(ring.buffer, 0, ring.bytes, 0, Math.ceil(ring.at / 4) * 4);
        ring.at = 0;
      }
    }
    super.submit();
    counted();
    this.serial++;
    this.sharedAt = this.vertexAt = this.pixelAt = null;
    // The commands that used these are on their way.
    for (const buffer of this.retired.splice(0)) {
      if (!this.spare.has(buffer.size)) this.spare.set(buffer.size, []);
      const list = this.spare.get(buffer.size);
      list.length < 8 ? list.push(buffer) : buffer.destroy();
    }
    for (const it of this.doomed.splice(0)) it.destroy();
  }

  retire(it) {
    if (it.buffer) this.retired.push(it.buffer);
    if (it.texture) this.doomed.push(it.texture);
    for (const d of it.depths?.values() ?? []) this.doomed.push(d.texture);
    if (it.many) this.doomed.push(it.many);
  }

  // ---- Buffers and textures ---------------------------------------------------

  fill(w) {
    const [id, size, at, how] = w, data = w.subarray(4);
    let b = this.buffers.get(id);
    const make = () => this.spare.get(size)?.pop() ?? this.device.createBuffer({ size, usage: GPUBufferUsage.VERTEX | GPUBufferUsage.INDEX | GPUBufferUsage.COPY_DST });
    if (!b) this.buffers.set(id, b = { buffer: make(), size, used: 0 });
    if (!data.length) return;
    if (b.used === this.serial && !(how & 0x1000)) {
      // Draws that wait still read the old contents.
      if (how & 0x2000) {
        this.retired.push(b.buffer);
        b.buffer = make();
        b.used = 0;
      } else this.submit();
    }
    this.device.queue.writeBuffer(b.buffer, at, data);
  }

  create9([id, kind, width, height, depth, levels, format, usage]) {
    const old = this.textures.get(id);
    if (old) this.retire(old), this.groups.clear();
    if (usage & 2) {
      this.textures.set(id, { depth: true, width, height, depths: new Map(), samples: usage & 4 ? 4 : 1 });
      return;
    }
    const bc = BC.get(format), native = bc && kind < 2 && width % 4 === 0 && height % 4 === 0 && this.device.features.has("texture-compression-bc");
    const [gpu, unit, fix] = native ? [bc, 0, 0] : RAW[format] ?? ["rgba8unorm", 4, 0];
    const renderable = !native && !gpu.endsWith("snorm");
    const srgb = gpu.startsWith("rgba8unorm") || native ? `${gpu}-srgb` : null;
    const texture = this.device.createTexture({
      size: [width, height, kind === 1 ? 6 : depth], mipLevelCount: levels, format: gpu, dimension: kind === 2 ? "3d" : "2d",
      viewFormats: srgb ? [srgb] : [],
      usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST | GPUTextureUsage.COPY_SRC | (renderable ? GPUTextureUsage.RENDER_ATTACHMENT : 0),
    });
    const dimension = DIMENSIONS[kind];
    const t = {
      id, kind, width, height, levels, format, gpu, unit, native, renderable, texture, srgb, fix: fix ?? 0, made: ++this.made, used: 0, faces: new Map(),
      view: texture.createView({ dimension }), srgbView: srgb && texture.createView({ dimension, format: srgb }),
      filterable: !integral(gpu) && (!gpu.includes("32float") || this.device.features.has("float32-filterable")),
      blendable: !integral(gpu) && (!gpu.includes("32float") || this.device.features.has("float32-blendable")),
      opaque: OPAQUE.has(format), automatic: (usage & 0x400) !== 0,
    };
    this.textures.set(id, t);
    // What is drawn with four samples is kept beside, and resolved into it.
    if (usage & 4) {
      t.many = this.device.createTexture({ size: [width, height], format: gpu, viewFormats: srgb ? [srgb] : [], sampleCount: 4, usage: GPUTextureUsage.RENDER_ATTACHMENT });
      t.manyViews = [t.many.createView(), srgb && t.many.createView({ format: srgb })];
    }
    // Alpha that the format does not have reads as 1.
    if (t.opaque && usage & 1) {
      for (let level = 0; level < levels; level++) {
        const parts = kind === 1 ? 6 : kind === 2 ? Math.max(1, depth >> level) : 1;
        for (let part = 0; part < parts; part++) this.paint(this.face(t, level | part << 8), t, [0, 0, 0, 1], null, part);
      }
    }
  }

  // One level of one face, to draw to or read from.
  face(t, part, srgb = false) {
    // A block is one view for all of its slices: the pass says which.
    const block = t.kind === 2, key = (block ? part & 255 : part) << 1 | srgb;
    if (!t.faces.has(key)) {
      t.faces.set(key, t.texture.createView({
        dimension: block ? "3d" : "2d", baseMipLevel: part & 255, mipLevelCount: 1, baseArrayLayer: block ? 0 : part >>> 8, arrayLayerCount: 1, format: srgb ? t.srgb : t.gpu,
      }));
    }
    return t.faces.get(key);
  }

  size9(t, part) {
    return [Math.max(1, t.width >> (part & 255)), Math.max(1, t.height >> (part & 255))];
  }

  upload(w) {
    const [id, level, x, y, z, width, height, depth, row] = w;
    const t = this.textures.get(id);
    if (!t?.texture) return;
    // What has been drawn with the old contents goes first.
    if (t.used === this.serial) this.submit();
    const packed = BC.has(t.format), rows = packed ? Math.ceil(height / 4) : height;
    const all = new Uint8Array(w.buffer, w.byteOffset + 36, row * rows * depth);
    for (let i = 0; i < depth; i++) {
      const data = all.subarray(i * row * rows, (i + 1) * row * rows);
      const pixels = t.native ? data : convert9(data, t.format, width, height, row);
      // The last blocks of small levels are written whole.
      const extent = t.native ? [Math.ceil(width / 4) * 4, Math.ceil(height / 4) * 4] : [width, height];
      this.device.queue.writeTexture({ texture: t.texture, mipLevel: level, origin: [x, y, z + i] }, pixels,
        { bytesPerRow: t.native ? row : t.unit * width, rowsPerImage: rows }, extent);
    }
  }

  // ---- Passes over whole pictures ------------------------------------------------

  // A pipeline that covers the target, by what it writes.
  cover(key, make) {
    if (!this.modules.has(key)) this.modules.set(key, make());
    return this.modules.get(key);
  }

  // Numbers for one of these passes.
  numbers(values) {
    const buffer = this.device.createBuffer({ size: 48, usage: GPUBufferUsage.UNIFORM, mappedAtCreation: true });
    new Float32Array(buffer.getMappedRange()).set(values);
    buffer.unmap();
    this.doomed.push(buffer);
    return buffer;
  }

  // A texture of colors alone that is drawn to: its alpha is 1 and stays so.
  opaque(id) {
    const t = this.textures.get(id);
    if (!t?.renderable || t.opaque) return;
    t.opaque = true;
    for (let level = 0; level < t.levels; level++) {
      const parts = t.kind === 1 ? 6 : t.kind === 2 || t.kind === 3 ? Math.max(1, t.texture.depthOrArrayLayers >> (t.kind === 2 ? level : 0)) : 1;
      for (let part = 0; part < parts; part++) {
        const at = level | part << 8, view = this.face(t, at);
        this.end();
        this.begin();
        const pass = this.encoder.beginRenderPass({ colorAttachments: [{ view, loadOp: "load", storeOp: "store", ...t.kind === 2 ? { depthSlice: part } : {} }] });
        this.flat(pass, [t.gpu], null, 1, [0, 0, 0, 1], 0, 0, [0, 0, ...this.size9(t, at)], 1, 8);
        pass.end();
      }
    }
  }

  // Fill a part of a view, or all of it.
  paint(view, t, [r, g, b, a], rect, slice = 0) {
    this.end();
    this.begin();
    t.used = this.serial;
    const whole = !rect || (rect[0] === 0 && rect[1] === 0 && rect[2] >= t.width && rect[3] >= t.height);
    if (t.opaque) a = 1;
    const into = t.many ? { view: t.manyViews[0], resolveTarget: view } : t.kind === 2 ? { view, depthSlice: slice } : { view };
    const pass = this.encoder.beginRenderPass({ colorAttachments: [{ ...into, loadOp: whole ? "clear" : "load", storeOp: "store", clearValue: { r, g, b, a } }] });
    if (!whole) this.flat(pass, [t.gpu], null, 1, [r, g, b, a], 0, 0, rect, t.many ? 4 : 1);
    pass.end();
  }

  // Fill a rectangle in a pass that is open, as `Clear` does.
  flat(pass, formats, depth, flags, value, z, stencil, [x0, y0, x1, y1], samples = 1, mask = 15) {
    if (x1 <= x0 || y1 <= y0) return;
    const pipeline = this.cover(`flat ${formats} ${depth} ${flags} ${samples} ${mask}`, () => {
      const outputs = formats.map((f, i) => f ? `@location(${i}) c${i}: ${{ uint: "vec4u", sint: "vec4i" }[integral(f)] ?? "vec4f"}` : "").filter(Boolean);
      const colors = formats.filter(Boolean).map((f) => integral(f) === "uint" ? "bitcast<vec4u>(n.color)" : integral(f) ? "bitcast<vec4i>(n.color)" : "n.color");
      const module = this.device.createShaderModule({ code: `struct N { color: vec4f, z: vec4f } @group(0) @binding(0) var<uniform> n: N;
        @vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
          return vec4f(vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0, n.z.x, 1.0); }
        ${outputs.length ? `struct Out { ${outputs.join(", ")} }
        @fragment fn fs() -> Out { return Out(${colors.join(", ")}); }` : "@fragment fn fs() { _ = n.color; }"}` });
      const replace = { compare: "always", failOp: "keep", depthFailOp: "keep", passOp: flags & 4 ? "replace" : "keep" };
      return this.device.createRenderPipeline({
        layout: "auto", vertex: { module }, multisample: { count: samples },
        fragment: { module, targets: formats.map((format) => format ? { format, writeMask: flags & 1 ? mask : 0 } : null) },
        depthStencil: depth ? { format: depth, depthCompare: "always", depthWriteEnabled: (flags & 2) !== 0, stencilFront: replace, stencilBack: replace } : undefined,
      });
    });
    pass.setPipeline(pipeline);
    // Whole numbers go to the shader as their bits.
    const given = formats.some(integral) ? new Float32Array(new (value.constructor === Array ? Uint32Array : value.constructor)(value).buffer) : value;
    pass.setBindGroup(0, this.device.createBindGroup({ layout: pipeline.getBindGroupLayout(0), entries: [{ binding: 0, resource: { buffer: this.numbers([...given, z]) } }] }));
    pass.setScissorRect(x0, y0, x1 - x0, y1 - y0);
    if (depth) pass.setStencilReference(stencil & 255);
    pass.draw(3);
  }

  // Draw a part of one view into a part of another, both as [x0, y0, x1, y1].
  copy(from, source, extent, to, target, format, linear, opaque) {
    this.end();
    this.begin();
    const pipeline = this.cover(`copy ${format} ${opaque}`, () => {
      const module = this.device.createShaderModule({ code: `struct N { area: vec4f, extent: vec4f }
        @group(0) @binding(0) var<uniform> n: N; @group(0) @binding(1) var t: texture_2d<f32>; @group(0) @binding(2) var s: sampler;
        struct Out { @builtin(position) position: vec4f, @location(0) at: vec2f }
        @vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
          let p = vec2f(f32(i & 1u), f32(i >> 1u));
          return Out(vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0), mix(n.area.xy, n.area.zw, p)); }
        @fragment fn fs(in: Out) -> @location(0) vec4f {
          if (n.extent.z > 0.0) { return textureSampleLevel(t, s, in.at / n.extent.xy, 0.0); }
          return textureLoad(t, vec2u(clamp(in.at, vec2f(0.0), n.extent.xy - 1.0)), 0); }` });
      return this.device.createRenderPipeline({
        layout: "auto", vertex: { module }, primitive: { topology: "triangle-strip" },
        fragment: { module, targets: [{ format, writeMask: opaque ? 7 : 15 }] },
      });
    });
    this.smooth ??= this.device.createSampler({ magFilter: "linear", minFilter: "linear" });
    const pass = this.encoder.beginRenderPass({ colorAttachments: [{ view: to, loadOp: "load", storeOp: "store" }] });
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, this.device.createBindGroup({ layout: pipeline.getBindGroupLayout(0), entries: [
      { binding: 0, resource: { buffer: this.numbers([...source, ...extent, linear ? 1 : 0]) } }, { binding: 1, resource: from }, { binding: 2, resource: this.smooth }] }));
    pass.setViewport(target[0], target[1], target[2] - target[0], target[3] - target[1], 0, 1);
    pass.draw(4);
    pass.end();
  }

  stretch(from, source, to, target, filter) {
    const a = this.textures.get(from.id), b = this.textures.get(to.id);
    if (a?.depth && b?.texture) return this.copyDepth(a, source, b, to.part, target);
    if (!a?.texture || !b?.texture) return;
    const width = source[2] - source[0], height = source[3] - source[1];
    this.end();
    this.begin();
    a.used = b.used = this.serial;
    const same = width === target[2] - target[0] && height === target[3] - target[1] && a.gpu === b.gpu;
    if (same && a !== b && (!b.opaque || a.opaque)) {
      this.encoder.copyTextureToTexture({ texture: a.texture, mipLevel: from.part & 255, origin: [source[0], source[1], from.part >>> 8] },
        { texture: b.texture, mipLevel: to.part & 255, origin: [target[0], target[1], to.part >>> 8] }, [width, height]);
    } else if (b.renderable && !integral(a.gpu) && !integral(b.gpu) && a.kind !== 2 && b.kind !== 2 && (a !== b || from.part !== to.part)) {
      this.copy(this.face(a, from.part), source, this.size9(a, from.part), this.face(b, to.part), target, b.gpu, filter >= 2 && a.filterable, b.opaque);
    } else console.warn("binlift: a surface was not copied, as its format cannot be drawn to");
    if (b.many) this.refill(b);
    if (b.automatic) this.mipmaps(b);
  }

  // What was copied into a picture with samples goes into all of them, or the
  // next that is drawn would undo it.
  refill(t) {
    this.end();
    this.begin();
    const pipeline = this.cover(`refill ${t.gpu}`, () => {
      const module = this.device.createShaderModule({ code: `@group(0) @binding(0) var t: texture_2d<f32>;
        @vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0, 0.0, 1.0); }
        @fragment fn fs(@builtin(position) p: vec4f) -> @location(0) vec4f { return textureLoad(t, vec2u(p.xy), 0); }` });
      return this.device.createRenderPipeline({ layout: "auto", vertex: { module }, multisample: { count: 4 }, fragment: { module, targets: [{ format: t.gpu }] } });
    });
    // A picture is not read and resolved into at once.
    const view = this.face(t, 0), size = [t.width, t.height];
    const read = this.device.createTexture({ size, format: t.gpu, usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST });
    this.doomed.push(read);
    this.encoder.copyTextureToTexture({ texture: t.texture }, { texture: read }, size);
    const pass = this.encoder.beginRenderPass({ colorAttachments: [{ view: t.manyViews[0], resolveTarget: view, loadOp: "load", storeOp: "store" }] });
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, this.device.createBindGroup({ layout: pipeline.getBindGroupLayout(0), entries: [{ binding: 0, resource: read.createView() }] }));
    pass.draw(3);
    pass.end();
  }

  mipmaps(t) {
    if (!t?.renderable || t.kind === 2 || integral(t.gpu)) return;
    t.stale = false;
    t.used = this.serial;
    for (let face = 0; face < (t.kind === 1 ? 6 : t.kind === 3 ? t.texture.depthOrArrayLayers : 1); face++) {
      for (let level = 1; level < t.levels; level++) {
        const from = level - 1 | face << 8, to = level | face << 8, [w, h] = this.size9(t, from), [x, y] = this.size9(t, to);
        this.copy(this.face(t, from), [0, 0, w, h], [w, h], this.face(t, to), [0, 0, x, y], t.gpu, t.filterable, false);
      }
    }
  }

  // Put what was drawn into the program's memory, as pixels of its format.
  async read({ id, part, x: left = 0, y: top = 0, width, height, format, to, pitch }, memory) {
    this.submit();
    if (format === QUERY) return this.count(id, to, memory);
    const t = this.textures.get(id);
    if (t?.depth) return this.readDepth(t, part, left, top, width, height, to, pitch, memory);
    if (t?.native) return this.readBlocks(t, part, width, height, format, to, pitch, memory);
    // Whole numbers go back as they are.
    if (t?.texture && integral(t.gpu)) {
      const row = Math.ceil(width * 16 / 256) * 256;
      const all = await this.fetch(row * height, (encoder, buffer) => encoder.copyTextureToBuffer(
        { texture: t.texture, mipLevel: part & 255, origin: [left, top, part >>> 8] }, { buffer, bytesPerRow: row }, [width, height]));
      const out = new Uint8Array(memory.buffer);
      for (let y = 0; y < height; y++) out.set(all.subarray(y * row, y * row + 16 * width), to + y * pitch);
      return;
    }
    if (!t?.texture) return;
    const row = Math.ceil(width * t.unit / 256) * 256;
    const buffer = this.device.createBuffer({ size: row * height, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
    const encoder = this.device.createCommandEncoder();
    encoder.copyTextureToBuffer({ texture: t.texture, mipLevel: part & 255, origin: [left, top, part >>> 8] }, { buffer, bytesPerRow: row }, [width, height]);
    this.device.queue.submit([encoder.finish()]);
    await buffer.mapAsync(GPUMapMode.READ);
    const from = new DataView(buffer.getMappedRange()), out = new DataView(memory.buffer);
    const channels = t.gpu.startsWith("rgba") ? 4 : t.gpu.startsWith("rg") ? 2 : 1;
    const get = t.gpu.includes("32float") ? (at, i) => from.getFloat32(at + 4 * i, true)
      : t.gpu.includes("16float") ? (at, i) => fromHalf(from.getUint16(at + 2 * i, true))
        : t.gpu === "rgb10a2unorm" ? (at, i) => (from.getUint32(at, true) >>> 10 * i & (i === 3 ? 3 : 1023)) / (i === 3 ? 3 : 1023)
          : (at, i) => from.getUint8(at + i) / 255;
    const parts = t.gpu === "rgb10a2unorm" ? 4 : channels;
    const bits = (v, most) => Math.round(Math.max(0, Math.min(1, v || 0)) * most);
    const put = {
      21: (at, [r, g, b, a]) => out.setUint32(at, (bits(a, 255) << 24 | bits(r, 255) << 16 | bits(g, 255) << 8 | bits(b, 255)) >>> 0, true),
      23: (at, [r, g, b]) => out.setUint16(at, bits(r, 31) << 11 | bits(g, 63) << 5 | bits(b, 31), true),
      25: (at, [r, g, b, a]) => out.setUint16(at, bits(a, 1) << 15 | bits(r, 31) << 10 | bits(g, 31) << 5 | bits(b, 31), true),
      32: (at, [r, g, b, a]) => out.setUint32(at, (bits(a, 255) << 24 | bits(b, 255) << 16 | bits(g, 255) << 8 | bits(r, 255)) >>> 0, true),
      34: (at, [r, g]) => out.setUint32(at, (bits(g, 65535) << 16 | bits(r, 65535)) >>> 0, true),
      35: (at, [r, g, b, a]) => out.setUint32(at, (bits(a, 3) << 30 | bits(r, 1023) << 20 | bits(g, 1023) << 10 | bits(b, 1023)) >>> 0, true),
      36: (at, c) => c.forEach((v, i) => out.setUint16(at + 2 * i, bits(v, 65535), true)),
      111: (at, [r]) => out.setUint16(at, toHalf(r), true),
      112: (at, c) => [0, 1].forEach((i) => out.setUint16(at + 2 * i, toHalf(c[i]), true)),
      113: (at, c) => c.forEach((v, i) => out.setUint16(at + 2 * i, toHalf(v), true)),
      114: (at, [r]) => out.setFloat32(at, r, true),
      115: (at, c) => [0, 1].forEach((i) => out.setFloat32(at + 4 * i, c[i], true)),
      116: (at, c) => c.forEach((v, i) => out.setFloat32(at + 4 * i, v, true)),
    };
    const write = put[{ 22: 21, 24: 25, 33: 32 }[format] ?? format];
    const unit = { 23: 2, 24: 2, 25: 2, 36: 8, 111: 2, 113: 8, 115: 8, 116: 16 }[format] ?? 4;
    if (!write) console.warn(`binlift: pixels of format ${format} cannot be read back`);
    else {
      const c = [0, 0, 0, 1];
      for (let y = 0; y < height; y++) {
        for (let x = 0; x < width; x++) {
          for (let i = 0; i < parts; i++) c[i] = get(y * row + x * t.unit, i);
          write(to + y * pitch + x * unit, c);
        }
      }
    }
    buffer.destroy();
  }

  // What an encoder puts into a buffer.
  async fetch(size, fill) {
    const buffer = this.device.createBuffer({ size, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
    const encoder = this.device.createCommandEncoder();
    fill(encoder, buffer);
    this.device.queue.submit([encoder.finish()]);
    await buffer.mapAsync(GPUMapMode.READ);
    const out = new Uint8Array(buffer.getMappedRange()).slice();
    buffer.destroy();
    return out;
  }

  // Blocks as they are, or as pixels.
  async readBlocks(t, part, width, height, format, to, pitch, memory) {
    const across = Math.ceil(width / 4), down = Math.ceil(height / 4), line = across * (t.format === DXT1 ? 8 : 16), row = Math.ceil(line / 256) * 256;
    const all = await this.fetch(row * down, (encoder, buffer) => encoder.copyTextureToBuffer(
      { texture: t.texture, mipLevel: part & 255, origin: [0, 0, part >>> 8] }, { buffer, bytesPerRow: row }, [4 * across, 4 * down]));
    const out = new Uint8Array(memory.buffer);
    if (format === t.format) {
      for (let y = 0; y < down; y++) out.set(all.subarray(y * row, y * row + line), to + y * pitch);
    } else if (format === 32) {
      const pixels = decode(all, t.format, width, height, row);
      for (let y = 0; y < height; y++) out.set(pixels.subarray(4 * width * y, 4 * width * (y + 1)), to + y * pitch);
    }
  }

  // Depth as floats, or stencil as bytes, of the buffer that is drawn with.
  async readDepth(t, stencil, left, top, width, height, to, pitch, memory) {
    const a = this.attachments9(), key = a && `${a.width}x${a.height}`, kept = t.depths.get(key) ?? [...t.depths.values()][0];
    if (!kept) return;
    // Samples are not read back.
    if (kept.texture.sampleCount > 1) return;
    const { texture } = kept, out = new Uint8Array(memory.buffer);
    if (stencil) {
      const row = Math.ceil(texture.width / 256) * 256;
      const all = await this.fetch(row * texture.height, (encoder, buffer) => encoder.copyTextureToBuffer(
        { texture, aspect: "stencil-only" }, { buffer, bytesPerRow: row }, [texture.width, texture.height]));
      for (let y = 0; y < height; y++) out.set(all.subarray((top + y) * row + left, (top + y) * row + left + width), to + y * pitch);
      return;
    }
    // Depth has to be drawn as a color first.
    const pipeline = this.cover("depth", () => {
      const module = this.device.createShaderModule({ code: `struct N { at: vec4f } @group(0) @binding(0) var<uniform> n: N; @group(0) @binding(1) var t: texture_depth_2d;
        @vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0, 0.0, 1.0); }
        @fragment fn fs(@builtin(position) p: vec4f) -> @location(0) vec4f { return vec4f(textureLoad(t, vec2u(p.xy + n.at.xy), 0), 0.0, 0.0, 1.0); }` });
      return this.device.createRenderPipeline({ layout: "auto", vertex: { module }, fragment: { module, targets: [{ format: "r32float" }] } });
    });
    const color = this.device.createTexture({ size: [width, height], format: "r32float", usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_SRC });
    const row = Math.ceil(4 * width / 256) * 256;
    const all = await this.fetch(row * height, (encoder, buffer) => {
      const pass = encoder.beginRenderPass({ colorAttachments: [{ view: color.createView(), loadOp: "clear", storeOp: "store" }] });
      pass.setPipeline(pipeline);
      pass.setBindGroup(0, this.device.createBindGroup({ layout: pipeline.getBindGroupLayout(0), entries: [
        { binding: 0, resource: { buffer: this.numbers([left, top]) } }, { binding: 1, resource: texture.createView({ aspect: "depth-only" }) }] }));
      pass.draw(3);
      pass.end();
      encoder.copyTextureToBuffer({ texture: color }, { buffer, bytesPerRow: row }, [width, height]);
    });
    color.destroy();
    for (let y = 0; y < height; y++) out.set(all.subarray(y * row, y * row + 4 * width), to + y * pitch);
  }

  // ---- The targets ----------------------------------------------------------------

  // The depths of a surface for targets of a size.
  depth9(asked, width, height) {
    const key = `${width}x${height}`;
    if (!asked.depths.has(key)) {
      const texture = this.device.createTexture({ size: [width, height], format: "depth24plus-stencil8", sampleCount: asked.samples,
        usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_SRC | GPUTextureUsage.COPY_DST });
      asked.depths.set(key, { texture, view: texture.createView() });
    }
    return asked.depths.get(key);
  }

  // `glBlitFramebuffer` of depths. The whole of a buffer into one that is like
  // it keeps stencils; a part, or another size, is drawn, which keeps depths only.
  stretchDepths(from, to, source, target, width, height) {
    const a = this.textures.get(from), b = this.textures.get(to);
    const kept = a?.depth && a.depths.values().next().value;
    if (!kept || !b?.depth) return;
    const into = this.depth9(b, width, height);
    if (into === kept) return;
    this.end();
    this.begin();
    const whole = (r, t) => r[0] === 0 && Math.min(r[1], r[3]) === 0 && r[2] === t.width && Math.max(r[1], r[3]) === t.height;
    if (whole(source, kept.texture) && whole(target, into.texture) && source[1] < source[3] === target[1] < target[3]
      && source[1] < source[3] && kept.texture.sampleCount === into.texture.sampleCount) {
      this.encoder.copyTextureToTexture({ texture: kept.texture }, { texture: into.texture }, [width, height]);
      return;
    }
    if (into.texture.sampleCount > 1) return;
    const many = kept.texture.sampleCount > 1;
    const pipeline = this.cover(`blit depth ${many}`, () => {
      const module = this.device.createShaderModule({ code: `struct N { from: vec4f, to: vec4f }
        @group(0) @binding(0) var<uniform> n: N; @group(0) @binding(1) var t: texture_depth_${many ? "multisampled_" : ""}2d;
        @vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0, 0.0, 1.0); }
        @fragment fn fs(@builtin(position) p: vec4f) -> @builtin(frag_depth) f32 {
          let at = mix(n.from.xy, n.from.zw, (p.xy - n.to.xy) / (n.to.zw - n.to.xy));
          return textureLoad(t, vec2u(clamp(at, vec2f(0.0), vec2f(textureDimensions(t)) - 1.0)), 0); }` });
      return this.device.createRenderPipeline({ layout: "auto", vertex: { module }, fragment: { module, targets: [] },
        depthStencil: { format: "depth24plus-stencil8", depthCompare: "always", depthWriteEnabled: true } });
    });
    const pass = this.encoder.beginRenderPass({ colorAttachments: [],
      depthStencilAttachment: { view: into.view, depthLoadOp: "load", depthStoreOp: "store", stencilLoadOp: "load", stencilStoreOp: "store" } });
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, this.device.createBindGroup({ layout: pipeline.getBindGroupLayout(0), entries: [
      { binding: 0, resource: { buffer: this.numbers([...source, ...target]) } },
      { binding: 1, resource: kept.texture.createView({ aspect: "depth-only" }) }] }));
    const [x0, x1] = [target[0], target[2]].sort((p, q) => p - q), [y0, y1] = [target[1], target[3]].sort((p, q) => p - q);
    pass.setScissorRect(x0, y0, x1 - x0, y1 - y0);
    pass.draw(3);
    pass.end();
  }

  // What is drawn to: the pictures, their size and a depth buffer of that size.
  attachments9() {
    const first = this.textures.get(this.targets[0]?.id);
    if (!first?.renderable) return null;
    const [width, height] = this.size9(first, this.targets[0].part);
    const colors = this.targets.slice(0, -1).map(({ id, part }) => {
      const t = this.textures.get(id);
      return t?.renderable && this.size9(t, part).join() === `${width},${height}` ? { t, part } : null;
    });
    while (colors.length && !colors[colors.length - 1]) colors.pop();
    const asked = this.textures.get(this.targets.at(-1)?.id);
    let depth = null;
    const samples = colors[0]?.t.many ? 4 : 1;
    if (asked?.depth && asked.width >= width && asked.height >= height && asked.samples === samples) {
      depth = this.depth9(asked, width, height).view;
    }
    return { colors, depth, width, height, samples };
  }

  open9(clear) {
    const a = this.attachments9();
    if (!a) return false;
    this.begin();
    const srgb = (this.states.get(194) ?? 0) !== 0;
    this.formats = a.colors.map((c) => c && (srgb && c.t.srgb || c.t.gpu));
    const colorAttachments = a.colors.map((c, i) => {
      if (!c) return null;
      c.t.used = this.serial;
      c.t.stale = c.t.automatic;
      const [r, g, b, alpha] = clear?.color ?? [];
      const encoded = this.formats[i] !== c.t.gpu, view = this.face(c.t, c.part, encoded);
      const into = a.samples > 1 ? { view: c.t.manyViews[encoded ? 1 : 0], resolveTarget: view } : c.t.kind === 2 ? { view, depthSlice: c.part >>> 8 } : { view };
      return { ...into, storeOp: "store", loadOp: clear?.color ? "clear" : "load",
        clearValue: clear?.color ? { r, g, b, a: c.t.opaque ? 1 : alpha } : undefined };
    });
    const load = (value, name) => ({ [`${name}LoadOp`]: value === undefined ? "load" : "clear", [`${name}StoreOp`]: "store", [`${name}ClearValue`]: value ?? 0 });
    this.querySet ??= this.device.createQuerySet({ type: "occlusion", count: SLOTS });
    this.pass = this.encoder.beginRenderPass({
      occlusionQuerySet: this.querySet,
      colorAttachments,
      depthStencilAttachment: a.depth ? { view: a.depth, ...load(clear?.depth, "depth"), ...load(clear?.stencil, "stencil") } : undefined,
    });
    this.size = [a.width, a.height];
    this.hasDepth = !!a.depth;
    this.samples = a.samples;
    this.srgbWrite = srgb;
    this.countStart();
    return true;
  }

  clear9(flags, value, depth, stencil, rects) {
    const a = this.attachments9();
    if (!a) return;
    // Only inside the viewport and the scissor.
    const clip = ([x0, y0, x1, y1], [a0, b0, a1, b1]) => [Math.max(x0, a0), Math.max(y0, b0), Math.min(x1, a1), Math.min(y1, b1)];
    const [x, y, w, h] = this.viewport;
    let area = clip([0, 0, a.width, a.height], [x, y, x + w, y + h]);
    if (this.states.get(174)) area = clip(area, this.scissor);
    if (!a.depth) flags &= 1;
    if (!rects.length && area.join() === [0, 0, a.width, a.height].join()) {
      this.end();
      const clear = {};
      if (flags & 1) clear.color = color(value);
      if (flags & 2) clear.depth = Math.max(0, Math.min(1, depth));
      if (flags & 4) clear.stencil = stencil & 255;
      this.open9(clear);
      return;
    }
    if (!this.ready9()) return;
    this.countStop();
    this.pass.setViewport(0, 0, a.width, a.height, 0, 1);
    for (let i = 0; i < Math.max(4, rects.length); i += 4) {
      const part = rects.length ? clip(area, Array.from(rects.subarray(i, i + 4), (v) => v | 0)) : area;
      this.flat(this.pass, this.formats, this.hasDepth ? "depth24plus-stencil8" : null, flags, color(value), depth, stencil, part, this.samples);
    }
  }

  // A pass for the state as it is.
  ready9() {
    if (this.pass && this.srgbWrite !== ((this.states.get(194) ?? 0) !== 0)) this.end();
    return this.pass ? true : this.open9();
  }

  // ---- Drawing ------------------------------------------------------------------------

  // Room in a ring, which `draw9` has made sure of.
  put(ring, data, align) {
    const at = Math.ceil(ring.at / align) * align;
    ring.bytes.set(data, at);
    ring.at = at + data.length;
    return at;
  }

  // What a sampler reads, and what the shader has to do for it.
  slot(n) {
    const t = this.textures.get(this.bound[n]), s = this.stages[n];
    const border = (s.get(13) === 4 ? 1 : 0) | (s.get(14) === 4 ? 2 : 0);
    return {
      kind: t?.kind ?? 0, fix: t?.fix ?? 0, bias: (s.get(19) ?? 0) !== 0, border, filterable: t?.filterable ?? true,
      projected: n < 8 && ((s.get(24) ?? 0) & 256) !== 0, shadow: s.get(41) ?? 0,
    };
  }

  draw9(w) {
    const [primitive, count, start, first, instances, indexBuffer, wide, listLength, inlineLength, streamCount] = w;
    const streams = [];
    let at = 10;
    for (let i = 0; i < streamCount; i++, at += 5) streams[w[at]] = { id: w[at + 1], offset: w[at + 2], stride: w[at + 3], step: w[at + 4] };
    const inline = new Uint8Array(w.buffer, w.byteOffset + 4 * at, inlineLength);
    const list = w.subarray(at + inlineLength / 4, at + inlineLength / 4 + listLength);

    const need = Math.ceil((SHARED_SIZE + VERTEX_SIZE + PIXEL_SIZE) / 256 + 3) * 256;
    const room = inlineLength + 4 * listLength + 8;
    if (this.blocks.at + need > this.blocks.size || this.stream.at + room > this.stream.size) this.submit();
    if (room > this.stream.size) throw new Error("a draw is too large");
    // The smaller levels follow what was drawn to the first.
    for (const id of this.bound) {
      const t = id && this.textures.get(id);
      if (t?.stale && !this.targets.some((x) => x.id === id)) this.mipmaps(t);
    }
    if (!this.ready9()) return;

    const indexed = indexBuffer || listLength;
    const key = `${primitive} ${indexed ? wide : 0} ${streams.map((s) => s && `${s.stride}/${s.step}/${s.offset % 4}`)} ${this.hasDepth} ${this.formats} ${this.samples}`;
    if (this.last?.key !== key) this.last = { key, made: this.pipeline9(primitive, indexed ? wide : 0, streams) };
    const { made } = this.last;
    if (!made) return;

    if (this.sharedAt === null) this.sharedAt = this.put(this.blocks, new Uint8Array(this.shared().buffer), 256);
    if (this.vertexAt === null) this.vertexAt = this.put(this.blocks, new Uint8Array(this.vertexConstants), 256);
    if (this.pixelAt === null) this.pixelAt = this.put(this.blocks, new Uint8Array(this.pixelConstants), 256);
    const { pass } = this;
    pass.setPipeline(made.pipeline);
    pass.setBindGroup(0, this.sharedGroup, [this.sharedAt, this.vertexAt, this.pixelAt]);
    pass.setBindGroup(1, this.group9(made));

    // Vertices beyond the end of a buffer would lose all that is drawn with it.
    let most = Infinity, copies = instances;
    for (const [i, { stream, last }] of made.streams.entries()) {
      const s = streams[stream];
      let buffer = this.stream.buffer, offset = 0, size = inlineLength;
      if (s.id) {
        const b = this.buffers.get(s.id);
        if (!b) return;
        b.used = this.serial;
        buffer = b.buffer, offset = s.offset, size = b.size - offset;
      } else offset = this.put(this.stream, inline, 4);
      if (size < last) return;
      const there = s.stride ? Math.floor((size - last) / s.stride) + 1 : Infinity;
      if (s.step) copies = Math.min(copies, there * s.step);
      else most = Math.min(most, there);
      pass.setVertexBuffer(i, buffer, offset, size);
    }
    const [x, y, width, height, near, far] = this.viewport, [wideTarget, tall] = this.size;
    pass.setViewport(Math.min(x, wideTarget), Math.min(y, tall), Math.max(0, Math.min(width, wideTarget - x)), Math.max(0, Math.min(height, tall - y)),
      Math.max(0, Math.min(1, near)), Math.max(0, near, Math.min(1, far)));
    const clamp = (v, end) => Math.max(0, Math.min(end, v));
    const [x0, y0, x1, y1] = this.states.get(174) ? this.scissor : [0, 0, wideTarget, tall];
    const left = clamp(x0, wideTarget), top = clamp(y0, tall);
    pass.setScissorRect(left, top, Math.max(0, clamp(x1, wideTarget) - left), Math.max(0, clamp(y1, tall) - top));
    if (this.hasDepth) pass.setStencilReference((this.states.get(57) ?? 0) & 255);
    const [r, g, b, a] = color(this.states.get(193) ?? 0xffffffff);
    pass.setBlendConstant({ r, g, b, a });

    const base = first | 0;
    if (made.points) pass.draw(4, Math.min(count, most - base), 0, base);
    else if (listLength) {
      const place = this.put(this.stream, new Uint8Array(list.buffer, list.byteOffset, list.byteLength), 4);
      pass.setIndexBuffer(this.stream.buffer, "uint32", place, list.byteLength);
      pass.drawIndexed(count, copies, 0, base);
    } else if (indexBuffer) {
      const b = this.buffers.get(indexBuffer);
      if (!b) return;
      b.used = this.serial;
      pass.setIndexBuffer(b.buffer, wide === 2 ? "uint16" : "uint32");
      pass.drawIndexed(count, copies, start, base);
    } else if (most > base) pass.draw(Math.min(count, most - base), copies, base);
    this.draws++;
  }

  // What a sampler of whole numbers reads where there is no texture of them.
  none(kind, integer) {
    const key = `${kind} ${integer}`;
    this.nones ??= new Map();
    if (!this.nones.has(key)) {
      const texture = this.device.createTexture({ size: [1, 1, kind === 1 ? 6 : 1], dimension: kind === 2 ? "3d" : "2d", format: `rgba32${integer}`, usage: GPUTextureUsage.TEXTURE_BINDING });
      this.nones.set(key, { id: key, kind, view: texture.createView({ dimension: DIMENSIONS[kind] }) });
    }
    return this.nones.get(key);
  }

  // The textures and samplers of a pipeline.
  group9(made) {
    const entries = [];
    let key = `${made.group.label}`;
    for (const { n, kind, filterable, integer } of made.slots) {
      const id = this.bound[n];
      let t = this.textures.get(id);
      // What is being drawn to cannot be read at once.
      if (!t?.texture || t.kind !== kind || integral(t.gpu) !== (integer ?? null) || this.targets.some((x) => x.id === id)) t = integer ? this.none(kind, integer) : this.nothing[kind];
      t.used = this.serial;
      const srgb = (this.stages[n].get(40) ?? 0) !== 0 && t.srgbView;
      const sampler = this.sampler9(n, filterable);
      key += ` ${t.made ?? t.id}${srgb ? "s" : ""},${sampler.label}`;
      entries.push({ binding: 2 * n, resource: sampler }, { binding: 2 * n + 1, resource: srgb ? t.srgbView : t.view });
    }
    if (!this.groups.has(key)) {
      if (this.groups.size > 4096) this.groups.clear();
      this.groups.set(key, this.device.createBindGroup({ layout: made.group, entries }));
    }
    return this.groups.get(key);
  }

  sampler9(n, filterable) {
    const s = this.stages[n], get = (k) => s.get(k) ?? 0;
    const key = `nine ${[13, 14, 25, 16, 17, 18, 20, 21].map(get)} ${filterable}`;
    if (!this.samplers.has(key)) {
      const filter = (v) => filterable && v >= 2 ? "linear" : "nearest";
      const [magFilter, minFilter, mipmapFilter] = [16, 17, 18].map((k) => filter(get(k)));
      const smooth = magFilter === "linear" && minFilter === "linear" && mipmapFilter === "linear";
      const lodMinClamp = Math.min(31, get(20));
      this.samplers.set(key, this.device.createSampler({
        label: `${this.samplers.size}`, magFilter, minFilter, mipmapFilter, lodMinClamp, lodMaxClamp: get(18) ? 32 : lodMinClamp,
        addressModeU: ADDRESS[get(13)] ?? "repeat", addressModeV: ADDRESS[get(14)] ?? "repeat", addressModeW: ADDRESS[get(25)] ?? "repeat",
        maxAnisotropy: smooth && (get(17) === 3 || get(16) === 3) ? Math.max(1, Math.min(16, get(21))) : 1,
      }));
    }
    return this.samplers.get(key);
  }

  // The numbers that all shaders share.
  shared() {
    const out = new Float32Array(SHARED_SIZE / 4), state = (n) => this.states.get(n) ?? 0, number = (n) => asFloat(state(n));
    const set = (name, values, at = 0) => out.set(values, PLACE[name] + at);
    const matrix = (n) => this.transforms.get(n) ?? identity();
    set("world", matrix(256)), set("view", matrix(2)), set("projection", matrix(3));
    for (let i = 0; i < 8; i++) set("textures", matrix(16 + i), 16 * i);
    set("screen", this.viewport.slice(0, 4));
    ["diffuse", "ambient", "specular", "emissive"].forEach((name, i) => set(name, this.material.subarray(4 * i, 4 * i + 4)));
    set("globalAmbient", color(state(139))), set("fogColor", color(state(34))), set("factor", color(state(60)));
    // Depth for fog is that of the view if the projection has one.
    const p = matrix(3);
    set("fog", [number(36), number(37), number(38), p[3] || p[7] || p[11] || p[15] !== 1 ? 1 : 0]);
    const [, , width, height, near, far] = this.viewport;
    // State 300 is that of OpenGL, whose pixels are not half a pixel off, and
    // whose normals are as long as they are.
    const half = state(300) ? 0 : 1;
    set("shift", [half / Math.max(1, width), -half / Math.max(1, height), number(195) / Math.max(1e-6, far - near), 0]);
    set("point", [number(154), number(155), number(166), state(157)]);
    set("scale", [number(158), number(159), number(160), 0]);
    let n = 0;
    for (const index of this.enabled) {
      const light = this.lights.get(index);
      if (!light || n === 8) continue;
      const v = light.values;
      set("lights", [...v.slice(0, 12), v[12], v[13], v[14], v[18], v[15], v[16], v[17], v[19], v[20], v[21], v[22], light.type,
        Math.cos(v[23] / 2), Math.cos(v[24] / 2), 0, 0], 28 * n++);
    }
    set("misc", [(state(24) & 255) / 255, this.material[16], n, 0]);
    set("planes", this.planes);
    this.stages.forEach((s, i) => {
      const value = (k) => asFloat(s.get(k) ?? 0);
      set("bias", [value(19)], i);
      if (i < 16) set("border", color(s.get(15) ?? 0), 4 * i);
      if (i >= 8) return;
      set("bump", [7, 8, 9, 10].map(value), 4 * i);
      set("shine", [value(22), value(23), 0, 0], 4 * i);
      set("constant", color(s.get(32) ?? 0), 4 * i);
    });
    return out;
  }

  // ---- Pipelines -------------------------------------------------------------------------

  pipeline9(primitive, wide, streams) {
    const state = (n) => this.states.get(n) ?? 0;
    const [fvf, declaration, vertexId, pixelId] = this.using;
    const elements = this.declarations.get(declaration) ?? elementsOf(fvf);
    // Vertices that are on the screen already pass by the shader.
    const transformed = elements.some((e) => e.usage === 9);
    const vertex = transformed ? null : this.shaders.get(vertexId), pixel = this.shaders.get(pixelId);
    if (!vertex && !elements.some((e) => e.usage === 0 || e.usage === 9)) return null;
    const stages = pixel ? [] : this.activeStages();
    const slots = new Map();
    const use = (n, kind) => {
      const s = this.slot(n);
      // Something else than the shader is for reads as nothing.
      slots.set(n, kind >= 0 && s.kind !== kind ? { ...s, kind, fix: 0, filterable: true } : s);
    };
    for (const s of stages) if (s.texture) use(s.index, -1);
    // OpenGL's: the pattern of polygons, and what was there before.
    if (state(302)) use(14, 0);
    if (state(301)) use(15, 0);
    for (const [n, kind] of pixel?.samplers ?? []) use(n, kind);
    for (const [n, kind] of vertex?.samplers ?? []) use(16 + n, kind);
    const coordinates = this.stages.slice(0, 8).map((s) => [s.get(11) ?? 0, s.get(24) ?? 0]);
    const points = primitive === 1 && (state(156) !== 0 || state(157) !== 0 || asFloat(state(154)) > 1
      || elements.some((e) => e.usage === 4) || (vertex?.given && state(305)) || (vertex && (vertex.written.has("4.2") || vertex.outputs.some((o) => o.usage === 4))));
    // Samplers of whole numbers of programs of OpenGL.
    for (const [shader, from] of [[pixel, 0], [vertex, 16]]) {
      if (!shader?.given) continue;
      for (const [n, kind, how] of shader.samples) {
        if (how !== "u" && how !== "i") continue;
        const wrap = [13, 14].map((k) => this.stages[n + from].get(k) ?? 1);
        slots.set(n + from, { ...this.slot(n + from), kind, fix: 0, shadow: 0, border: 0, filterable: false, integer: how === "u" ? "uint" : "sint", wrap });
      }
    }
    const key = JSON.stringify([vertex ? vertexId : 0, pixel ? pixelId : 0, declaration || `f${fvf}`, primitive, primitive === 5 || primitive === 3 ? wide : 0, points,
      streams.map((s) => s && [s.stride, s.step]), this.formats, this.samples, this.targets.map((x) => this.textures.get(x.id)?.opaque ? 1 : 0), this.hasDepth, PIPELINE_STATES.map(state), vertex ? 0 : coordinates,
      stages.map((s) => [s.color, s.alpha, s.result, s.texture, s.transform]), [...slots]]);
    if (this.pipelines.has(key)) return this.pipelines.get(key);
    this.pipelines.set(key, null);

    // The buffers, with the elements that there are.
    const used = [], inputs = [], fields = new Map(), layout = { transformed };
    const NAMES = { "0_0": "position", "9_0": "position", "3_0": "normal", "10_0": "diffuse", "10_1": "specular", "4_0": "size" };
    for (const e of elements) {
      const s = streams[e.stream], type = ELEMENTS[e.type];
      if (!s || !type || inputs.length === 16 || (s.stride && e.offset + type[2] > s.stride)) continue;
      const semantics = `${e.usage}_${e.index}`;
      const name = NAMES[semantics] ?? (e.usage === 5 ? `uv${e.index}` : `a${semantics}`);
      if (fields.has(semantics)) continue;
      let buffer = used.find((b) => b.stream === e.stream);
      if (!buffer) used.push(buffer = { stream: e.stream, last: 0, layout: { arrayStride: s.stride, stepMode: s.step || points ? "instance" : "vertex", attributes: [] } });
      buffer.last = Math.max(buffer.last, e.offset + type[2]);
      buffer.layout.attributes.push({ shaderLocation: inputs.length, offset: e.offset, format: type[0] });
      inputs.push(`@location(${inputs.length}) ${name}: ${type[1]}`);
      fields.set(semantics, type[3](`in.${name}`));
      layout[name] = { format: type[0] };
    }
    const have = (usage, index) => fields.get(`${usage}_${index}`);
    if (!vertex && !(have(0, 0) ?? have(9, 0))) return null;

    // The stage of pixels, and what it needs of the other.
    const helpers = new Map(), slot = (n) => slots.get(n);
    const end = pixel ? pixel9(pixel, slot, helpers) : this.pixels9(stages, state, slot, helpers);
    const { needs } = end;
    const fogged = state(28) && !(pixel?.major >= 3), table = fogged && state(35);
    // OpenGL's fog may go by something else than depth, which is there then.
    if (fogged && (!table || state(303))) needs.add(semantic(11, 0));
    // The other side of its polygons may have colors of its own.
    if (state(304)) for (const n of [0, 1, 2, 3]) needs.add(semantic(10, n));
    if (pixel?.sum && state(29)) needs.add(semantic(10, 1));
    const names = [...needs];

    const planes = [0, 1, 2, 3, 4, 5].filter((i) => state(152) >> i & 1);
    let before, find, clipped;
    if (vertex) {
      const stage = vertex9(vertex, have, slot, helpers);
      before = `${stage.text}\nvar place = ${stage.find(0, 0) ?? "vec4f(0.0)"}; let size = ${(vertex.given && !state(305) ? null : stage.find(4, 0)) ?? "u.point"}.x;`;
      find = stage.find, clipped = vertex.invariant ? "oEye" : "place";
    } else {
      const given = {};
      for (const [name, usage, index] of [["position", 0, 0], ["normal", 3, 0], ["diffuse", 10, 0], ["specular", 10, 1],
        ...Array.from({ length: 8 }, (_, i) => [`uv${i}`, 5, i])]) {
        const value = have(usage, index);
        if (value) given[name] = value;
      }
      // A pixel shader gets the coordinates of every stage. Those that are
      // divided are so for each pixel.
      const wanted = coordinates.map(([coordinates, transform], index) => ({ index, coordinates, transform: transform & 255 }))
        .filter(({ index }) => needs.has(semantic(5, index)));
      before = `var out: Fixed; ${this.fixed(layout, given, wanted, state)}
        var place = out.position; var size = ${have(4, 0) ?? "u.point"}.x;
        ${transformed ? "" : `if (u.point.w != 0.0) { let far = length(eye); size *= u.screen.w / sqrt(max(u.scale.x + u.scale.y * far + u.scale.z * far * far, 1e-6)); }`}`;
      find = (usage, index) => usage === 10 && index < 2 ? ["out.diffuse", "out.specular"][index] : usage === 5 && index < 8 ? `out.uv${index}`
        : usage === 11 ? state(303) >= 16 ? `vec4f(${have(5, state(303) - 16) ?? "vec4f(0.0)"}.x, 0.0, 0.0, 1.0)` : state(300) ? `vec4f(${state(303) === 1 ? "length(eye)" : "abs(eye.z)"}, 0.0, 0.0, 1.0)` : "vec4f(out.fog)" : undefined;
      clipped = transformed ? null : "world";
    }
    const lines = names.map((name) => {
      const [usage, index] = name.slice(1).split("_").map(Number);
      if (usage === 13) return `vary.${name} = vec4f(tip, 0.0, 1.0);`;
      if (points && state(156) && usage === 5) return `vary.${name} = vec4f(tip, 0.0, 1.0);`;
      return `vary.${name} = ${find(usage, index) ?? (usage === 16 ? "vec4u(0u)" : "vec4f(0.0, 0.0, 0.0, 1.0)")};`;
    });
    const cuts = clipped ? planes : [];
    cuts.forEach((plane, i) => lines.push(`vary.cut${i >> 2}[${i & 3}] = dot(${clipped}, u.planes[${plane}]);`));
    // Pixels are named by their centres here, by their corners there.
    lines.push(`vary.position = place + vec4f(${transformed ? "0.0, 0.0" : "u.shift.xy"}, u.shift.z, 0.0) * place.w;`);
    if (points) {
      lines.push(`let across = clamp(size, u.point.y, max(u.point.y, u.point.z));
        vary.position += vec4f((tip * 2.0 - 1.0) * vec2f(across, -across) / u.screen.zw * place.w, 0.0, 0.0);`);
    }

    // OpenGL's framebuffers have their lowest row first, as textures do.
    if (state(306)) lines.push("vary.position.y = -vary.position.y;");

    const flat = state(9) === 1 ? "@interpolate(flat) " : "";
    const varying = names.map((name, i) => `@location(${i}) ${name.startsWith("s15_") || name.startsWith("s16_") ? "@interpolate(flat) " : name.startsWith("s10_") ? flat : ""}${name}: ${name.startsWith("s16_") ? "vec4u" : "vec4f"}`);
    for (let i = 0; i < cuts.length; i += 4) varying.push(`@location(${names.length + i / 4}) cut${i / 4}: vec4f`);

    const finish = [];
    if (pixel?.sum && state(29)) finish.push(`oC0 = vec4f(saturate(oC0.rgb + in.${semantic(10, 1)}.rgb), oC0.a);`);
    if (state(302)) finish.push("if (textureLoad(tx14, vec2u(in.position.xy) % vec2u(32u), 0).r < 0.5) { discard; }");
    if (state(15)) {
      const compare = { 1: "false", 2: "<", 3: "==", 4: "<=", 5: ">", 6: "!=", 7: ">=" }[state(25)];
      if (compare === "false") finish.push("if (true) { discard; }");
      else if (compare) finish.push(`if (!(floor(saturate(oC0.a) * 255.0 + 0.5) ${compare} floor(u.misc.x * 255.0 + 0.5))) { discard; }`);
    }
    if (table) {
      const far = "far", mode = state(35), given = state(303) ? `in.${semantic(11, 0)}.x` : null;
      const amount = mode === 3 ? `(u.fog.y - ${far}) / max(u.fog.y - u.fog.x, 1e-6)` : mode === 1 ? `exp(-${far} * u.fog.z)` : `exp(-pow(${far} * u.fog.z, 2.0))`;
      finish.push(`let far = ${given ?? "select(in.position.z, 1.0 / in.position.w, u.fog.w > 0.0)"}; let fog = saturate(${amount});`);
    } else if (fogged) finish.push(`let fog = in.${semantic(11, 0)}.x;`);
    if (fogged) finish.push("oC0 = vec4f(mix(u.fogColor.rgb, saturate(oC0.rgb), fog), oC0.a);");

    if (state(301)) {
      const operation = ["vec4u(0u)", "s & d", "s & ~d", "s", "~s & d", "d", "s ^ d", "s | d", "~(s | d)", "~(s ^ d)", "~d", "s | ~d", "~s", "~s | d", "~(s & d)", "vec4u(255u)"][state(301) - 1];
      finish.push(`let s = vec4u(round(saturate(oC0) * 255.0)); let d = vec4u(round(textureLoad(tx15, vec2u(in.position.xy), 0) * 255.0));
        oC0 = vec4f((${operation}) & vec4u(255u)) / 255.0;`);
    }

    const written = this.formats.map((format, i) => format && end.colors.has(i));
    const typed = (format) => ({ uint: "vec4u", sint: "vec4i" }[integral(format)] ?? "vec4f");
    const results = this.formats.map((format, i) => format && (written[i] || i === 0) ? `@location(${i}) c${i}: ${typed(format)}` : "").filter(Boolean);
    if (end.depth) results.push("@builtin(frag_depth) depth: f32");
    const code = `${HEAD9}
      ${[...slots].map(([n, { kind, integer }]) => `@group(1) @binding(${2 * n}) var sm${n}: sampler; @group(1) @binding(${2 * n + 1}) var tx${n}: texture_${DIMENSIONS[kind].replace("-", "_")}<${{ uint: "u32", sint: "i32" }[integer] ?? "f32"}>;`).join("\n")}
      ${[...helpers.values()].join("\n")}
      ${vertex?.head ?? ""}
      ${pixel?.head ?? ""}
      struct Fixed { position: vec4f, diffuse: vec4f, specular: vec4f, ${Array.from({ length: 8 }, (_, i) => `uv${i}: vec4f`).join(", ")}, fog: f32 }
      struct Vary { @builtin(position) ${state(300) ? "@invariant " : ""}position: vec4f, ${varying.join(", ")} }
      ${inputs.length ? `struct In { ${inputs.join(", ")} }` : ""}
      struct Result { ${results.join(", ")} }
      @vertex fn vs(${inputs.length ? "in: In, " : ""}@builtin(vertex_index) corner: u32) -> Vary {
        var vary: Vary; let tip = vec2f(f32(corner & 1u), f32((corner >> 1u) & 1u));
        ${before}
        ${lines.join("\n")}
        return vary;
      }
      @fragment fn fs(${state(304) ? "seen" : "in"}: Vary, @builtin(front_facing) front: bool) -> Result {
        ${state(304) ? `var in = seen; if (${state(304) === 1 ? "front" : "!front"}) { in.s10_0 = in.s10_2; in.s10_1 = in.s10_3; }` : ""}
        ${cuts.map((_, i) => `if (in.cut${i >> 2}[${i & 3}] < 0.0) { discard; }`).join(" ")}
        ${state(306) && pixel?.given ? "let at = in.position; var turned = in; turned.position.y = bitcast<f32>(pc.i[0].x) - at.y;" : ""}
        ${state(306) && pixel?.given ? end.text.replaceAll("in.", "turned.") : end.text}
        ${finish.join("\n")}
        var result: Result;
        ${this.formats.map((format, i) => format && (written[i] || i === 0) ? integral(format) ? `result.c${i} = bitcast<${typed(format)}>(oC${i});` : `result.c${i} = oC${i};` : "").join(" ")}
        ${end.depth ? "result.depth = saturate(oDepth.x);" : ""}
        return result;
      }`;
    const module = this.device.createShaderModule({ code });
    module.getCompilationInfo().then((info) => {
      const errors = info.messages.filter((m) => m.type === "error");
      if (!errors.length) return;
      // Without it the rest of the picture can still be drawn.
      this.pipelines.set(key, null);
      this.last = null;
      for (const m of errors) console.error(`${m.message} (line ${m.lineNum})\n${code}`);
    });

    const group = this.layout9([...slots]);
    const face = (at) => ({ failOp: STENCIL[state(at)] ?? "keep", depthFailOp: STENCIL[state(at + 1)] ?? "keep", passOp: STENCIL[state(at + 2)] ?? "keep", compare: COMPARE[state(at + 3)] ?? "always" });
    const front = state(52) ? face(53) : {}, depthOn = state(7) !== 0;
    const topology = points ? "triangle-strip" : [undefined, "point-list", "line-list", "line-strip", "triangle-list", "triangle-strip"][primitive];
    const slope = asFloat(state(175));
    const pipeline = this.device.createRenderPipeline({
      layout: this.device.createPipelineLayout({ bindGroupLayouts: [this.sharedLayout, group] }),
      vertex: { module, buffers: used.map((b) => b.layout) },
      // The alpha of a pixel as how many of its samples it covers.
      multisample: { count: this.samples, alphaToCoverageEnabled: this.samples > 1 && state(312) !== 0 && !!this.formats[0] && !this.formats[0].startsWith("r32") },
      fragment: { module, targets: this.formats.map((format, i) => format ? { format, blend: this.blend9(state, i), writeMask: written[i] || i === 0 ? this.mask9(state, i) : 0 } : null) },
      primitive: {
        topology, stripIndexFormat: topology.endsWith("strip") && wide ? (wide === 2 ? "uint16" : "uint32") : undefined,
        frontFace: state(306) ? "ccw" : "cw", cullMode: points || !topology.startsWith("triangle") ? "none" : state(22) === 3 ? "back" : state(22) === 2 ? "front" : "none",
      },
      depthStencil: this.hasDepth ? {
        format: "depth24plus-stencil8", depthCompare: depthOn ? COMPARE[state(23)] ?? "less-equal" : "always", depthWriteEnabled: depthOn && state(14) !== 0,
        // The other side has operations of its own if both are asked for.
        stencilFront: front, stencilBack: state(52) && state(185) ? face(186) : front,
        stencilReadMask: state(58) & 255, stencilWriteMask: state(59) & 255,
        depthBiasSlopeScale: topology.startsWith("triangle") && Number.isFinite(slope) ? slope : 0,
      } : undefined,
    });
    const made = { pipeline, group, streams: used, points, slots: [...slots].map(([n, { kind, filterable, integer }]) => ({ n, kind, filterable, integer })) };
    this.pipelines.set(key, made);
    return made;
  }

  layout9(slots) {
    const key = JSON.stringify(slots.map(([n, s]) => [n, s.kind, s.filterable, s.integer]));
    if (!this.layouts.has(key)) {
      this.layouts.set(key, this.device.createBindGroupLayout({
        label: `${this.layouts.size}`,
        entries: slots.flatMap(([n, { kind, filterable, integer }]) => {
          const visibility = n < 16 ? GPUShaderStage.FRAGMENT : GPUShaderStage.VERTEX;
          return [{ binding: 2 * n, visibility, sampler: { type: filterable ? "filtering" : "non-filtering" } },
            { binding: 2 * n + 1, visibility, texture: { viewDimension: DIMENSIONS[kind], sampleType: integer ?? (filterable ? "float" : "unfilterable-float") } }];
        }),
      }));
    }
    return this.layouts.get(key);
  }

  mask9(state, i) {
    const t = this.textures.get(this.targets[i].id);
    return state(i > 3 ? 304 + i : i ? 189 + i : 168) & (t?.opaque ? 7 : 15);
  }

  blend9(state, i) {
    const on = (state(27) ? 1 : 0) ^ (state(307) >> i & 1);
    if (!on || state(301) || !this.textures.get(this.targets[i].id)?.blendable) return undefined;
    const part = (source, target, operation) => {
      const name = OPERATION[operation] ?? "add";
      if (name === "min" || name === "max") return { operation: name, srcFactor: "one", dstFactor: "one" };
      const factor = (v, other) => ({ 14: "constant", 15: "one-minus-constant" }[v] ?? BLEND[v] ?? other);
      // Two of the old ones stand for a pair.
      if (source === 12) return { operation: name, srcFactor: "src-alpha", dstFactor: "one-minus-src-alpha" };
      if (source === 13) return { operation: name, srcFactor: "one-minus-src-alpha", dstFactor: "src-alpha" };
      return { operation: name, srcFactor: factor(source, "one"), dstFactor: factor(target, "zero") };
    };
    const whole = part(state(19), state(20), state(171));
    return { color: whole, alpha: state(206) ? part(state(207), state(208), state(209)) : whole };
  }

  // The stages of textures, for a program without a pixel shader.
  pixels9(stages, state, slot, helpers) {
    const needs = new Set([semantic(10, 0), semantic(10, 1)]);
    const lines = [`let diffuse = in.${semantic(10, 0)}; let specular = in.${semantic(10, 1)}; var current = diffuse; var temp = vec4f(0.0);`];
    for (const s of stages) {
      const i = s.index;
      if (s.texture) {
        needs.add(semantic(5, i));
        const at = `in.${semantic(5, i)}`;
        const by = s.transform & 256 ? "xyzw"[(s.transform & 7 || 4) - 1] : null;
        // Before every stage, as one may read another's.
        lines.splice(1, 0, `let texel${i} = ${texture9(i, slot(i).kind, slot(i), "", helpers)}(${by ? `${at} / ${at}.${by}` : at});`);
      }
      const texel = s.texture ? `texel${i}` : "vec4f(1.0)";
      const arg = (a) => {
        let v = ["diffuse", "current", texel, "u.factor", "specular", "temp", `u.constant[${i}]`,
          // From 7: the texture of another stage of OpenGL's.
          ...Array.from({ length: 8 }, (_, n) => stages.some((o) => o.index === n && o.texture) ? `texel${n}` : "current")][a & 15] ?? "current";
        if (a & 16) v = `(vec4f(1.0) - ${v})`;
        return a & 32 ? `${v}.aaaa` : v;
      };
      // OpenGL's operations are moved by a scale, and its dot product may leave
      // alpha as it is; `gl.rs` puts both above the operation.
      const combine = ([code, one, two, zero]) => {
        const op = code & 255, scale = 1 << (code >> 8 & 3);
        const a = arg(one ?? 2), b = arg(two ?? 1), c = arg(zero ?? 1), mixed = (by) => `mix(${b}, ${a}, ${by})`;
        const result = {
          2: a, 3: b, 4: `${a} * ${b}`, 5: `${a} * ${b} * 2.0`, 6: `${a} * ${b} * 4.0`, 7: `${a} + ${b}`, 8: `${a} + ${b} - 0.5`,
          9: `(${a} + ${b} - 0.5) * 2.0`, 10: `${a} - ${b}`, 11: `${a} + ${b} - ${a} * ${b}`,
          12: mixed("diffuse.a"), 13: mixed(`${texel}.a`), 14: mixed("u.factor.a"), 15: `${a} + ${b} * (1.0 - ${texel}.a)`, 16: mixed("current.a"),
          18: `${a} + ${a}.a * ${b}`, 19: `${a} * ${b} + ${a}.a`, 20: `(1.0 - ${a}.a) * ${b} + ${a}`, 21: `(vec4f(1.0) - ${a}) * ${b} + ${a}.a`,
          24: `vec4f(4.0 * dot(${a}.rgb - 0.5, ${b}.rgb - 0.5))`, 25: `${c} + ${a} * ${b}`, 26: `mix(${b}, ${a}, ${c})`,
        }[op] ?? "current";
        return scale > 1 ? `(${result}) * ${scale}.0` : result;
      };
      const alpha = s.alpha[0] === 1 || s.alpha[0] === undefined ? "current" : combine(s.alpha);
      lines.push(`{ let c = saturate(${combine(s.color)}); let a = saturate(${alpha});
        ${s.result === 5 ? "temp" : "current"} = vec4f(c.rgb, ${(s.color[0] & 0x4ff) === 24 ? "c.a" : "a.a"}); }`);
    }
    lines.push(`var oC0 = current;`);
    if (state(29)) lines.push(`oC0 = vec4f(saturate(oC0.rgb + specular.rgb), oC0.a);`);
    return { text: lines.join("\n"), needs, colors: new Set([0]), depth: false };
  }
}
