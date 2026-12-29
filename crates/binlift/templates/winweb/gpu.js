// Draws Direct3D 8 with WebGPU. The commands are those of `d3d8.rs`: state is
// kept here, and each draw picks a pipeline and a shader made for that state.
"use strict";

const UNIFORMS = 3072; // bytes of one draw's block, see `SHADER_HEAD`
const COMPARE = [undefined, "never", "less", "equal", "less-equal", "greater", "not-equal", "greater-equal", "always"];
const BLEND = [undefined, "zero", "one", "src", "one-minus-src", "src-alpha", "one-minus-src-alpha", "dst-alpha",
  "one-minus-dst-alpha", "dst", "one-minus-dst", "src-alpha-saturated"];
const OPERATION = [undefined, "add", "subtract", "reverse-subtract", "min", "max"];
const STENCIL = [undefined, "keep", "zero", "replace", "increment-clamp", "decrement-clamp", "invert", "increment-wrap", "decrement-wrap"];
const ADDRESS = [undefined, "repeat", "mirror-repeat", "clamp-to-edge", "clamp-to-edge", "mirror-repeat"];
const DXT1 = 0x31545844, DXT2 = 0x32545844, DXT3 = 0x33545844, DXT4 = 0x34545844, DXT5 = 0x35545844;

const floats = new Float32Array(1), integers = new Uint32Array(floats.buffer);
const asFloat = (word) => (integers[0] = word, floats[0]);
const color = (c) => [(c >>> 16 & 255) / 255, (c >>> 8 & 255) / 255, (c & 255) / 255, (c >>> 24) / 255];
const identity = () => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];

// Pixels of a format, one row after another, to red, green, blue and alpha.
function decode(data, format, width, height, pitch) {
  const out = new Uint8Array(width * height * 4);
  if (format >= DXT1) return blocks(data, format, width, height, pitch, out);
  const view = new DataView(data.buffer, data.byteOffset, data.byteLength);
  for (let y = 0; y < height; y++) {
    for (let x = 0, o = y * width * 4; x < width; x++, o += 4) {
      let r = 0, g = 0, b = 0, a = 255;
      const row = y * pitch;
      if (format === 21 || format === 22) {
        const p = row + 4 * x;
        b = data[p], g = data[p + 1], r = data[p + 2];
        if (format === 21) a = data[p + 3];
      } else if (format === 20) {
        const p = row + 3 * x;
        b = data[p], g = data[p + 1], r = data[p + 2];
      } else if (format === 23) {
        const p = view.getUint16(row + 2 * x, true);
        r = (p >> 11) * 255 / 31, g = (p >> 5 & 63) * 255 / 63, b = (p & 31) * 255 / 31;
      } else if (format === 24 || format === 25) {
        const p = view.getUint16(row + 2 * x, true);
        r = (p >> 10 & 31) * 255 / 31, g = (p >> 5 & 31) * 255 / 31, b = (p & 31) * 255 / 31;
        if (format === 25) a = p & 0x8000 ? 255 : 0;
      } else if (format === 26 || format === 30) {
        const p = view.getUint16(row + 2 * x, true);
        r = (p >> 8 & 15) * 17, g = (p >> 4 & 15) * 17, b = (p & 15) * 17;
        if (format === 26) a = (p >> 12) * 17;
      } else if (format === 28) {
        a = data[row + x];
      } else if (format === 50) {
        r = g = b = data[row + x];
      } else if (format === 51) {
        r = g = b = data[row + 2 * x], a = data[row + 2 * x + 1];
      }
      out[o] = r, out[o + 1] = g, out[o + 2] = b, out[o + 3] = a;
    }
  }
  return out;
}

function blocks(data, format, width, height, pitch, out) {
  const size = format === DXT1 ? 8 : 16;
  for (let by = 0; by < Math.ceil(height / 4); by++) {
    for (let bx = 0; bx < Math.ceil(width / 4); bx++) {
      let p = by * pitch + bx * size;
      const alpha = new Array(16).fill(255);
      if (format === DXT2 || format === DXT3) {
        for (let i = 0; i < 16; i++) alpha[i] = (data[p + (i >> 1)] >> 4 * (i & 1) & 15) * 17;
        p += 8;
      } else if (format === DXT4 || format === DXT5) {
        const a = data[p], b = data[p + 1];
        const table = [a, b];
        for (let i = 1; i < (a > b ? 7 : 5); i++) {
          table.push(a > b ? ((7 - i) * a + i * b) / 7 : ((5 - i) * a + i * b) / 5);
        }
        if (a <= b) table.push(0, 255);
        let bits = 0n;
        for (let i = 7; i >= 2; i--) bits = bits << 8n | BigInt(data[p + i]);
        for (let i = 0; i < 16; i++) alpha[i] = table[Number(bits >> BigInt(3 * i) & 7n)];
        p += 8;
      }
      const c0 = data[p] | data[p + 1] << 8, c1 = data[p + 2] | data[p + 3] << 8;
      const rgb = (c) => [(c >> 11) * 255 / 31, (c >> 5 & 63) * 255 / 63, (c & 31) * 255 / 31];
      const a = rgb(c0), b = rgb(c1);
      const through = format === DXT1 && c0 <= c1;
      const table = [a, b,
        a.map((v, i) => through ? (v + b[i]) / 2 : (2 * v + b[i]) / 3),
        through ? [0, 0, 0] : a.map((v, i) => (v + 2 * b[i]) / 3)];
      for (let i = 0; i < 16; i++) {
        const x = bx * 4 + (i & 3), y = by * 4 + (i >> 2);
        if (x >= width || y >= height) continue;
        const which = data[p + 4 + (i >> 2)] >> 2 * (i & 3) & 3;
        out.set([...table[which], through && which === 3 ? 0 : alpha[i]], (y * width + x) * 4);
      }
    }
  }
  return out;
}

// Where each part of a vertex is, from a format of vertices.
function fromFormat(fvf) {
  const layout = {};
  let offset = 0;
  const add = (name, format, size) => {
    layout[name] = { offset, format };
    offset += size;
  };
  const position = fvf & 0xe;
  if (position === 4) add("position", "float32x4", 16), layout.transformed = true;
  else {
    add("position", "float32x3", 12);
    if (position > 4) offset += 4 * ((position - 4) / 2);
  }
  if (fvf & 0x10) add("normal", "float32x3", 12);
  if (fvf & 0x20) offset += 4;
  if (fvf & 0x40) add("diffuse", "unorm8x4", 4);
  if (fvf & 0x80) add("specular", "unorm8x4", 4);
  for (let i = 0; i < (fvf >> 8 & 15); i++) {
    const n = [2, 3, 4, 1][fvf >> 16 + 2 * i & 3];
    add("uv" + i, n === 1 ? "float32" : "float32x" + n, 4 * n);
  }
  return layout;
}

// The same from the declaration of a shader of version 8: registers by number.
function fromDeclaration(tokens) {
  const layout = { registers: {} };
  const names = ["position", null, null, "normal", null, "diffuse", "specular", "uv0", "uv1", "uv2", "uv3"];
  const types = [["float32", 4], ["float32x2", 8], ["float32x3", 12], ["float32x4", 16], ["unorm8x4", 4], ["uint8x4", 4], ["sint16x2", 4], ["sint16x4", 8]];
  let offset = 0, stream = 0;
  for (const t of tokens) {
    const kind = t >>> 29;
    if (kind === 1) stream = t & 15, offset = 0;
    else if (kind === 2 && t & 0x10000000) offset += 4 * (t >> 16 & 15);
    else if (kind === 2) {
      const register = t & 31, [format, size] = types[t >> 16 & 7];
      if (stream === 0) {
        layout.registers[register] = { offset, format };
        if (names[register]) layout[names[register]] = { offset, format };
      }
      offset += size;
    }
  }
  return layout;
}

// A vertex shader of version 1.1 as WGSL: registers are vectors.
function translate(code, registers) {
  const counts = { 1: 2, 2: 3, 3: 3, 4: 4, 5: 3, 6: 2, 7: 2, 8: 3, 9: 3, 10: 3, 11: 3, 12: 3, 13: 3, 14: 2, 15: 2, 16: 2, 17: 3, 18: 4, 19: 2, 20: 3, 21: 3, 22: 3, 23: 3, 24: 3, 78: 2, 79: 2 };
  const source = (t) => {
    const n = t & 0x7ff, type = t >>> 28 & 7;
    let name = type === 0 ? `r${n}` : type === 1 ? `v${n}` : type === 3 ? "a0" : `u.constants[${t & 0x2000 ? `${n} + i32(a0.x)` : n}]`;
    const swizzle = [0, 1, 2, 3].map((i) => "xyzw"[t >> 16 + 2 * i & 3]).join("");
    name += `.${swizzle}`;
    return (t >>> 24 & 15) === 1 ? `(-${name})` : name;
  };
  const target = (t) => {
    const n = t & 0x7ff, type = t >>> 28 & 7;
    return type === 0 ? `r${n}` : type === 3 ? "a0" : type === 4 ? ["oPos", "oFog", "oPts"][n] : type === 5 ? `oD${n}` : `oT${n}`;
  };
  const lines = [];
  for (let i = 1; i < code.length;) {
    const token = code[i++], op = token & 0xffff;
    if (op === 0xfffe) {
      i += token >>> 16 & 0x7fff;
      continue;
    }
    if (op === 0) continue;
    if (op === 81) {
      lines.push(`// constant given in the shader`);
      i += 5;
      continue;
    }
    const n = counts[op];
    if (!n) throw new Error(`vertex shader instruction ${op} is not translated`);
    const to = code[i], [a, b, c] = code.slice(i + 1, i + n).map(source);
    const s = code.slice(i + 1, i + n);
    i += n;
    const scalar = (x) => `${x}.x`;
    const matrix = (rows, width) => {
      const base = s[1] & 0x7ff;
      return "vec4f(" + [0, 1, 2, 3].map((r) => r < rows ? (width === 4 ? `dot(${a}, u.constants[${base + r}])` : `dot((${a}).xyz, u.constants[${base + r}].xyz)`) : "0.0").join(", ") + ")";
    };
    const value = {
      1: () => a, 2: () => `${a} + ${b}`, 3: () => `${a} - ${b}`, 4: () => `${a} * ${b} + ${c}`, 5: () => `${a} * ${b}`,
      6: () => `vec4f(1.0 / ${scalar(a)})`, 7: () => `vec4f(inverseSqrt(abs(${scalar(a)})))`,
      8: () => `vec4f(dot((${a}).xyz, (${b}).xyz))`, 9: () => `vec4f(dot(${a}, ${b}))`,
      10: () => `min(${a}, ${b})`, 11: () => `max(${a}, ${b})`,
      12: () => `select(vec4f(0.0), vec4f(1.0), ${a} < ${b})`, 13: () => `select(vec4f(0.0), vec4f(1.0), ${a} >= ${b})`,
      14: () => `vec4f(exp2(${scalar(a)}))`, 15: () => `vec4f(log2(abs(${scalar(a)})))`, 78: () => `vec4f(exp2(${scalar(a)}))`, 79: () => `vec4f(log2(abs(${scalar(a)})))`,
      16: () => `lit(${a})`, 17: () => `vec4f(1.0, ${a}.y * ${b}.y, ${a}.z, ${b}.w)`,
      18: () => `mix(${c}, ${b}, ${a})`, 19: () => `fract(${a})`,
      20: () => matrix(4, 4), 21: () => matrix(3, 4), 22: () => matrix(4, 3), 23: () => matrix(3, 3), 24: () => matrix(2, 3),
    }[op]();
    const mask = [0, 1, 2, 3].filter((k) => to >> 16 + k & 1);
    const name = target(to);
    if (name === "a0") lines.push(`a0 = floor(${value});`);
    else {
      lines.push(`{ let value = ${value};`);
      for (const k of mask) lines.push(`${name}.${"xyzw"[k]} = value.${"xyzw"[k]};`);
      lines.push("}");
    }
  }
  return lines.join("\n");
}

// The uniform block of a draw, as floats.
const AT = { world: 0, view: 16, projection: 32, textures: 48, screen: 112, diffuse: 116, ambient: 120, specular: 124, emissive: 128,
  global: 132, fogColor: 136, fog: 140, factor: 144, misc: 148, lights: 152, constants: 376 };
const SHADER_HEAD = `
struct Light { diffuse: vec4f, specular: vec4f, ambient: vec4f, position: vec4f, direction: vec4f, attenuation: vec4f, spot: vec4f }
struct Uniforms {
  world: mat4x4f, view: mat4x4f, projection: mat4x4f, textures: array<mat4x4f, 4>,
  screen: vec4f, diffuse: vec4f, ambient: vec4f, specular: vec4f, emissive: vec4f,
  globalAmbient: vec4f, fogColor: vec4f, fog: vec4f, factor: vec4f, misc: vec4f,
  lights: array<Light, 8>, constants: array<vec4f, 96>,
}
@group(0) @binding(0) var<uniform> u: Uniforms;
`;

class Gpu {
  static async create(canvas) {
    const adapter = await navigator.gpu?.requestAdapter({ powerPreference: "high-performance" });
    if (!adapter) throw new Error("This game needs WebGPU, which this browser does not offer.");
    const device = await adapter.requestDevice();
    return new Gpu(canvas, device);
  }

  constructor(canvas, device) {
    this.canvas = canvas;
    this.device = device;
    this.context = canvas.getContext("webgpu");
    this.format = navigator.gpu.getPreferredCanvasFormat();
    this.context.configure({ device, format: this.format });
    device.addEventListener("uncapturederror", (e) => console.error(e.error.message));
    this.textures = new Map(); // what can be drawn or sampled, by id
    this.shaders = new Map(); // vertex shaders by handle
    this.pipelines = new Map();
    this.samplers = new Map();
    this.states = new Map([[7, 1], [14, 1], [23, 4], [22, 3], [19, 2], [20, 1], [137, 1], [141, 1], [145, 1], [146, 2], [147, 0], [148, 0],
      [25, 8], [171, 1], [168, 15], [53, 1], [54, 1], [55, 1], [56, 8], [58, 0xffffffff], [59, 0xffffffff], [60, 0xffffffff]]);
    this.stages = Array.from({ length: 8 }, (_, i) => new Map([[1, i ? 1 : 4], [2, 2], [3, 1], [4, i ? 1 : 2], [5, 2], [6, 1], [11, i],
      [13, 1], [14, 1], [16, 1], [17, 1], [18, 0]]));
    this.transforms = new Map();
    this.lights = new Map();
    this.enabled = new Set();
    this.material = new Float32Array(17).fill(0);
    this.material.set([1, 1, 1, 1]);
    this.constants = new Float32Array(96 * 4);
    this.bound = new Array(8).fill(0);
    this.shader = 0;
    this.viewport = [0, 0, 1, 1, 0, 1];
    this.target = [1, 0];
    this.encoder = null;
    this.pass = null;
    this.frames = 0;
    this.draws = 0;
    const buffer = (size, usage) => ({ buffer: device.createBuffer({ size, usage: usage | GPUBufferUsage.COPY_DST }), at: 0, size });
    this.uniforms = buffer(8 << 20, GPUBufferUsage.UNIFORM);
    this.vertices = buffer(32 << 20, GPUBufferUsage.VERTEX);
    this.indices = buffer(8 << 20, GPUBufferUsage.INDEX);
    this.white = device.createTexture({ size: [1, 1], format: "rgba8unorm", usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST });
    device.queue.writeTexture({ texture: this.white }, new Uint8Array([255, 255, 255, 255]), {}, [1, 1]);
    this.whiteView = this.white.createView();
    const vs = `@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
      let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u)); return vec4f(p * 2.0 - 1.0, 0.0, 1.0); }`;
    const blit = device.createShaderModule({ code: `${vs}
      @group(0) @binding(0) var t: texture_2d<f32>;
      @fragment fn fs(@builtin(position) p: vec4f) -> @location(0) vec4f { return vec4f(textureLoad(t, vec2u(p.xy), 0).rgb, 1.0); }` });
    this.blit = device.createRenderPipeline({ layout: "auto", vertex: { module: blit }, fragment: { module: blit, targets: [{ format: this.format }] } });
  }

  // ---- Commands -------------------------------------------------------------

  run(words) {
    for (let i = 0; i < words.length;) {
      const op = words[i], n = words[i + 1];
      const w = words.subarray(i + 2, i + 2 + n);
      i += 2 + n;
      try {
        this.command(op, w);
      } catch (e) {
        console.error(`command ${op}: ${e.message}`);
      }
    }
  }

  command(op, w) {
    switch (op) {
      case 1: // the device's size
        this.canvas.width = w[0], this.canvas.height = w[1];
        break;
      case 2: // a texture
        this.texture(w[0], w[1], w[2], w[3], w[4], w[5] !== 0);
        break;
      case 3: { // its data
        const t = this.textures.get(w[0]);
        if (!t) break;
        const level = w[1], width = Math.max(1, t.width >> level), height = Math.max(1, t.height >> level);
        const data = new Uint8Array(w.buffer, w.byteOffset + 12, (w.length - 3) * 4);
        // What has been drawn with the old contents goes first.
        this.submit();
        this.device.queue.writeTexture({ texture: t.texture, mipLevel: level }, decode(data, t.format, width, height, w[2]),
          { bytesPerRow: width * 4 }, [width, height]);
        break;
      }
      case 4: // a surface drawn to
        if (w[3]) this.textures.set(w[0], { depth: true, width: w[1], height: w[2] });
        else this.texture(w[0], w[1], w[2], 1, 21, true);
        break;
      case 5:
        this.end();
        this.target = [w[0], w[1]];
        break;
      case 6:
        this.clear(w[0], w[1], asFloat(w[2]), w[3]);
        break;
      case 7:
        this.states.set(w[0], w[1]);
        break;
      case 8:
        this.stages[w[0] & 7].set(w[1], w[2]);
        break;
      case 9:
        this.transforms.set(w[0], Array.from(w.subarray(1, 17), asFloat));
        break;
      case 10:
        this.viewport = [w[0], w[1], w[2], w[3], asFloat(w[4]), asFloat(w[5])];
        break;
      case 11:
        this.material.set(Array.from(w, asFloat));
        break;
      case 12:
        this.lights.set(w[0], { type: w[1], values: Array.from(w.subarray(2, 27), asFloat) });
        break;
      case 13:
        w[1] ? this.enabled.add(w[0]) : this.enabled.delete(w[0]);
        break;
      case 14:
        this.bound[w[0] & 7] = w[1];
        break;
      case 15:
        this.draw(w);
        break;
      case 16:
        this.shader = w[0];
        break;
      case 17: {
        const tokens = Array.from(w.subarray(2, 2 + w[1])), code = Array.from(w.subarray(2 + w[1]));
        const layout = fromDeclaration(tokens);
        // Constants that the declaration gives.
        for (let i = 0; i < tokens.length; i++) {
          if (tokens[i] >>> 29 === 4) {
            const count = tokens[i] >> 25 & 15, first = tokens[i] & 127;
            this.constants.set(tokens.slice(i + 1, i + 1 + 4 * count).map(asFloat), 4 * first);
            i += 4 * count;
          }
        }
        this.shaders.set(w[0], { layout, body: code.length ? translate(code, layout.registers) : null });
        break;
      }
      case 18:
        this.constants.set(Array.from(w.subarray(1), asFloat), 4 * w[0]);
        break;
      case 19:
        break;
      case 20: {
        const from = this.textures.get(w[0] & 0xffffff), to = this.textures.get(w[1] & 0xffffff);
        if (!from?.texture || !to?.texture) break;
        this.end();
        this.begin();
        this.encoder.copyTextureToTexture({ texture: from.texture, mipLevel: w[0] >>> 24, origin: [w[2], w[3]] },
          { texture: to.texture, mipLevel: w[1] >>> 24, origin: [w[4], w[5]] }, [w[6], w[7]]);
        break;
      }
    }
  }

  texture(id, width, height, levels, format, drawn) {
    const old = this.textures.get(id);
    if (old?.texture && old.width === width && old.height === height && id === 1) return;
    const texture = this.device.createTexture({
      size: [width, height], mipLevelCount: levels, format: "rgba8unorm",
      usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST | GPUTextureUsage.COPY_SRC | (drawn ? GPUTextureUsage.RENDER_ATTACHMENT : 0),
    });
    this.textures.set(id, { texture, view: texture.createView(), width, height, format });
  }

  // ---- Passes ---------------------------------------------------------------

  begin() {
    if (!this.encoder) this.encoder = this.device.createCommandEncoder();
  }

  end() {
    this.pass?.end();
    this.pass = null;
  }

  submit() {
    this.end();
    if (!this.encoder) return;
    this.device.queue.submit([this.encoder.finish()]);
    this.encoder = null;
    this.uniforms.at = this.vertices.at = this.indices.at = 0;
  }

  // The color target and a depth buffer of its size.
  attachments() {
    const color = this.textures.get(this.target[0] & 0xffffff);
    if (!color?.texture) return null;
    const level = this.target[0] >>> 24;
    const width = Math.max(1, color.width >> level), height = Math.max(1, color.height >> level);
    let depth = null;
    const asked = this.textures.get(this.target[1]);
    if (asked?.depth) {
      asked.sizes ??= new Map();
      const key = `${width}x${height}`;
      if (!asked.sizes.has(key)) {
        asked.sizes.set(key, this.device.createTexture({ size: [width, height], format: "depth24plus-stencil8", usage: GPUTextureUsage.RENDER_ATTACHMENT }).createView());
      }
      depth = asked.sizes.get(key);
    }
    const view = color.drawing?.[level] ?? (color.drawing ??= [])[level] ?? (color.drawing[level] = color.texture.createView({ baseMipLevel: level, mipLevelCount: 1 }));
    return { view, depth, width, height };
  }

  open(clear) {
    const a = this.attachments();
    if (!a) return false;
    this.begin();
    const load = (value) => value === undefined ? { loadOp: "load", storeOp: "store" } : { loadOp: "clear", storeOp: "store", clearValue: value };
    const descriptor = { colorAttachments: [{ view: a.view, ...load(clear?.color) }] };
    if (a.depth) {
      descriptor.depthStencilAttachment = {
        view: a.depth,
        depthLoadOp: clear?.depth === undefined ? "load" : "clear", depthClearValue: clear?.depth ?? 1, depthStoreOp: "store",
        stencilLoadOp: clear?.stencil === undefined ? "load" : "clear", stencilClearValue: clear?.stencil ?? 0, stencilStoreOp: "store",
      };
    }
    this.pass = this.encoder.beginRenderPass(descriptor);
    this.size = [a.width, a.height];
    this.hasDepth = !!a.depth;
    return true;
  }

  clear(flags, value, depth, stencil) {
    this.end();
    const [r, g, b, a] = color(value);
    const clear = {};
    if (flags & 1) clear.color = { r, g, b, a };
    if (flags & 2) clear.depth = depth;
    if (flags & 4) clear.stencil = stencil;
    this.open(clear);
  }

  present() {
    this.end();
    this.begin();
    const back = this.textures.get(1);
    if (back) {
      const pass = this.encoder.beginRenderPass({ colorAttachments: [{ view: this.context.getCurrentTexture().createView(), loadOp: "clear", storeOp: "store" }] });
      pass.setPipeline(this.blit);
      pass.setBindGroup(0, this.device.createBindGroup({ layout: this.blit.getBindGroupLayout(0), entries: [{ binding: 0, resource: back.view }] }));
      pass.draw(3);
      pass.end();
    }
    this.submit();
    this.frames++;
  }

  // The picture as it was last drawn, for tests.
  async snapshot() {
    this.submit();
    const back = this.textures.get(1);
    const pitch = Math.ceil(back.width * 4 / 256) * 256;
    const buffer = this.device.createBuffer({ size: pitch * back.height, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
    const encoder = this.device.createCommandEncoder();
    encoder.copyTextureToBuffer({ texture: back.texture }, { buffer, bytesPerRow: pitch }, [back.width, back.height]);
    this.device.queue.submit([encoder.finish()]);
    await buffer.mapAsync(GPUMapMode.READ);
    const image = new ImageData(back.width, back.height);
    const bytes = new Uint8Array(buffer.getMappedRange());
    for (let y = 0; y < back.height; y++) image.data.set(bytes.subarray(y * pitch, y * pitch + back.width * 4), y * back.width * 4);
    for (let i = 3; i < image.data.length; i += 4) image.data[i] = 255;
    const canvas = new OffscreenCanvas(back.width, back.height);
    canvas.getContext("2d").putImageData(image, 0, 0);
    return canvas;
  }

  // ---- Drawing --------------------------------------------------------------

  room(ring, size, align) {
    const at = Math.ceil(ring.at / align) * align;
    if (at + size > ring.size) {
      this.submit();
      return this.room(ring, size, align);
    }
    ring.at = at + size;
    return at;
  }

  draw(w) {
    const [primitive, count, stride, indexed] = w;
    const words = count * stride + 3 >> 2;
    if (!count || !stride) return;
    const source = indexed ? w.subarray(4 + words, 4 + words + indexed) : null;
    const total = indexed || count;
    const at = (i) => source ? source[i] : i;
    let list, topology = "triangle-list";
    if (primitive >= 5) {
      list = new Uint32Array(Math.max(0, total - 2) * 3);
      for (let i = 0; i + 2 < total; i++) {
        const t = primitive === 6 ? [0, i + 1, i + 2] : i & 1 ? [i + 1, i, i + 2] : [i, i + 1, i + 2];
        list.set(t.map(at), 3 * i);
      }
    } else if (primitive === 3) {
      topology = "line-list";
      list = new Uint32Array(Math.max(0, total - 1) * 2);
      for (let i = 0; i + 1 < total; i++) list.set([at(i), at(i + 1)], 2 * i);
    } else {
      topology = [undefined, "point-list", "line-list", undefined, "triangle-list"][primitive];
      list = source ? source.slice() : Uint32Array.from({ length: count }, (_, i) => i);
    }
    if (!list.length) return;

    const programmable = this.shader & 1 && this.shader >>> 31 ? this.shaders.get(this.shader) : null;
    const layout = programmable ? programmable.layout : fromFormat(this.shader);
    // Room first: making it may send off what there is, and close the pass.
    const vertexBytes = count * stride + 3 & ~3;
    const uniformAt = this.room(this.uniforms, UNIFORMS, 256);
    const vertexAt = this.room(this.vertices, vertexBytes, 4);
    const indexAt = this.room(this.indices, list.byteLength, 4);
    this.uniforms.at = uniformAt + UNIFORMS, this.vertices.at = vertexAt + vertexBytes, this.indices.at = indexAt + list.byteLength;
    if (!this.pass && !this.open()) return;

    const stages = this.activeStages();
    const pipeline = this.pipeline(layout, stride, topology, stages, programmable);
    if (!pipeline) return;
    const queue = this.device.queue;
    queue.writeBuffer(this.vertices.buffer, vertexAt, w.buffer, w.byteOffset + 16, vertexBytes);
    queue.writeBuffer(this.indices.buffer, indexAt, list);
    queue.writeBuffer(this.uniforms.buffer, uniformAt, this.block(layout));

    const entries = [{ binding: 0, resource: { buffer: this.uniforms.buffer, size: UNIFORMS } }];
    for (const s of stages) {
      if (!s.texture) continue;
      const bound = this.textures.get(this.bound[s.index]);
      // What is being drawn to cannot be sampled at once.
      const usable = bound?.view && this.bound[s.index] !== (this.target[0] & 0xffffff);
      entries.push({ binding: 1 + 2 * s.index, resource: this.sampler(s.index) }, { binding: 2 + 2 * s.index, resource: usable ? bound.view : this.whiteView });
    }
    const pass = this.pass;
    pass.setPipeline(pipeline.pipeline);
    pass.setBindGroup(0, this.device.createBindGroup({ layout: pipeline.group, entries }), [uniformAt]);
    pass.setVertexBuffer(0, this.vertices.buffer, vertexAt, vertexBytes);
    pass.setIndexBuffer(this.indices.buffer, "uint32", indexAt, list.byteLength);
    const [x, y, width, height, near, far] = this.viewport;
    const [most, tall] = this.size;
    pass.setViewport(Math.min(x, most), Math.min(y, tall), Math.max(0, Math.min(width, most - x)), Math.max(0, Math.min(height, tall - y)), near, Math.max(near, far));
    pass.setStencilReference(this.states.get(57) ?? 0);
    pass.drawIndexed(list.length);
    this.draws++;
  }

  activeStages() {
    const out = [];
    for (let i = 0; i < (this.nine ? 8 : 4); i++) {
      const s = this.stages[i];
      if (s.get(1) === 1) break;
      const args = [s.get(2), s.get(3), s.get(5), s.get(6), s.get(26), s.get(27)];
      const blends = s.get(1) === 13 || s.get(1) === 15 || s.get(4) === 13;
      const samples = blends || args.some((a) => a !== undefined && (a & 15) === 2);
      out.push({
        index: i, color: [s.get(1), s.get(2), s.get(3), s.get(26) ?? 1], alpha: [s.get(4), s.get(5), s.get(6), s.get(27) ?? 1],
        coordinates: s.get(11) ?? i, transform: s.get(24) ?? 0, result: s.get(28) ?? 1,
        texture: samples && this.bound[i] !== 0, wants: samples,
      });
    }
    return out;
  }

  sampler(stage) {
    const s = this.stages[stage];
    const key = [13, 14, 16, 17, 18].map((k) => s.get(k)).join();
    if (!this.samplers.has(key)) {
      const filter = (v) => v >= 2 ? "linear" : "nearest";
      this.samplers.set(key, this.device.createSampler({
        addressModeU: ADDRESS[s.get(13)] ?? "repeat", addressModeV: ADDRESS[s.get(14)] ?? "repeat",
        magFilter: filter(s.get(16)), minFilter: filter(s.get(17)), mipmapFilter: filter(s.get(18)),
        lodMaxClamp: s.get(18) ? 32 : 0,
      }));
    }
    return this.samplers.get(key);
  }

  // The numbers that a draw's shaders read.
  block(layout) {
    const u = new Float32Array(UNIFORMS / 4);
    const state = (n) => this.states.get(n) ?? 0;
    u.set(this.transforms.get(256) ?? identity(), AT.world);
    u.set(this.transforms.get(2) ?? identity(), AT.view);
    u.set(this.transforms.get(3) ?? identity(), AT.projection);
    for (let i = 0; i < 4; i++) u.set(this.transforms.get(16 + i) ?? identity(), AT.textures + 16 * i);
    u.set(this.viewport.slice(0, 4), AT.screen);
    u.set(this.material.subarray(0, 4), AT.diffuse);
    u.set(this.material.subarray(4, 8), AT.ambient);
    u.set(this.material.subarray(8, 12), AT.specular);
    u.set(this.material.subarray(12, 16), AT.emissive);
    u.set(color(state(139)), AT.global);
    u.set(color(state(34)), AT.fogColor);
    u.set([asFloat(state(36)), asFloat(state(37)), asFloat(state(38)), 0], AT.fog);
    u.set(color(state(60)), AT.factor);
    u[AT.misc] = (state(24) & 255) / 255;
    u[AT.misc + 1] = this.material[16];
    let n = 0;
    for (const index of this.enabled) {
      const light = this.lights.get(index);
      if (!light || n === 8) continue;
      // D3DLIGHT8: three colours, a position, a direction, range, falloff,
      // three attenuations and two angles.
      const v = light.values, o = AT.lights + 28 * n++;
      u.set(v.slice(0, 12), o);
      u.set([v[12], v[13], v[14], v[18]], o + 12);
      u.set([v[15], v[16], v[17], v[19]], o + 16);
      u.set([v[20], v[21], v[22], light.type], o + 20);
      u.set([Math.cos(v[23] / 2), Math.cos(v[24] / 2), 0, 0], o + 24);
    }
    u[AT.misc + 2] = n;
    u.set(this.constants, AT.constants);
    return u;
  }

  pipeline(layout, stride, topology, stages, programmable) {
    const state = (n) => this.states.get(n) ?? 0;
    const picks = [7, 14, 23, 22, 27, 19, 20, 171, 168, 52, 53, 54, 55, 56, 58, 59, 47, 15, 25, 137, 29, 141, 145, 146, 147, 148, 28, 35, 140, 143]
      .map(state);
    const key = JSON.stringify([programmable ? this.shader : this.shader >>> 0, stride, topology, this.hasDepth, picks,
      stages.map((s) => [s.color, s.alpha, s.coordinates, s.transform, s.result, s.texture])]);
    if (this.pipelines.has(key)) return this.pipelines.get(key);

    const attributes = [], inputs = [];
    const add = (location, name, part) => {
      if (!part || part.offset + 4 > stride) return false;
      attributes.push({ shaderLocation: location, offset: part.offset, format: part.format });
      const type = part.format === "float32" ? "f32" : part.format.startsWith("uint") ? "vec4u" : part.format.startsWith("sint") ? "vec" + part.format.slice(-1) + "i"
        : part.format === "unorm8x4" ? "vec4f" : "vec" + part.format.slice(-1) + "f";
      inputs.push(`@location(${location}) ${name}: ${type}`);
      return type;
    };
    // Any part as four numbers, the missing ones 0, 0, 0 and 1.
    const widen = (name, type, part) => {
      if (part.format === "unorm8x4") return `in.${name}.zyxw`;
      if (type === "f32") return `vec4f(in.${name}, 0.0, 0.0, 1.0)`;
      if (type === "vec2f") return `vec4f(in.${name}, 0.0, 1.0)`;
      if (type === "vec3f") return `vec4f(in.${name}, 1.0)`;
      if (type === "vec2i") return `vec4f(vec2f(in.${name}), 0.0, 1.0)`;
      return type === "vec4f" ? `in.${name}` : `vec4f(in.${name})`;
    };
    const have = {};
    let body;
    if (programmable?.body) {
      const declared = [];
      for (const [register, part] of Object.entries(layout.registers)) {
        const type = add(+register, "a" + register, part);
        if (type) declared.push(`let v${register} = ${widen("a" + register, type, part)};`);
      }
      const used = new Set(programmable.body.match(/\bv\d+\b/g) ?? []);
      for (const name of used) if (!declared.some((d) => d.startsWith(`let ${name} `))) declared.push(`let ${name} = vec4f(0.0, 0.0, 0.0, 1.0);`);
      const temporaries = Array.from({ length: 12 }, (_, i) => `var r${i} = vec4f(0.0);`).join("");
      body = `${declared.join("\n")}
        ${temporaries} var a0 = vec4f(0.0);
        var oPos = vec4f(0.0); var oFog = vec4f(1.0); var oPts = vec4f(1.0);
        var oD0 = vec4f(1.0); var oD1 = vec4f(0.0);
        var oT0 = vec4f(0.0); var oT1 = vec4f(0.0); var oT2 = vec4f(0.0); var oT3 = vec4f(0.0);
        ${programmable.body}
        out.position = oPos; out.diffuse = saturate(oD0); out.specular = saturate(oD1); out.fog = saturate(oFog.x);
        out.uv0 = oT0; out.uv1 = oT1; out.uv2 = oT2; out.uv3 = oT3;`;
    } else {
      const names = ["position", "normal", "diffuse", "specular", "uv0", "uv1", "uv2", "uv3"];
      names.forEach((name, location) => {
        const type = add(location, name, layout[name]);
        if (type) have[name] = widen(name, type, layout[name]);
      });
      if (!have.position) return null;
      body = this.fixed(layout, have, stages, state);
    }

    const code = `${SHADER_HEAD}
      fn lit(s: vec4f) -> vec4f {
        let d = max(s.x, 0.0);
        return vec4f(1.0, d, select(0.0, pow(max(s.y, 0.0), clamp(s.w, -128.0, 128.0)), s.x > 0.0), 1.0);
      }
      struct Out {
        @builtin(position) position: vec4f, @location(0) diffuse: vec4f, @location(1) specular: vec4f,
        @location(2) uv0: vec4f, @location(3) uv1: vec4f, @location(4) uv2: vec4f, @location(5) uv3: vec4f, @location(6) fog: f32,
      }
      ${inputs.length ? `struct In { ${inputs.join(", ")} }` : ""}
      @vertex fn vs(${inputs.length ? "in: In" : ""}) -> Out {
        var out: Out;
        ${body}
        return out;
      }
      ${this.pixels(stages, state)}`;

    const module = this.device.createShaderModule({ code });
    module.getCompilationInfo().then((info) => {
      for (const m of info.messages) if (m.type === "error") console.error(`${m.message} (line ${m.lineNum})\n${code}`);
    });
    const bindings = [{ binding: 0, visibility: GPUShaderStage.VERTEX | GPUShaderStage.FRAGMENT, buffer: { hasDynamicOffset: true } }];
    for (const s of stages) {
      if (!s.texture) continue;
      bindings.push({ binding: 1 + 2 * s.index, visibility: GPUShaderStage.FRAGMENT, sampler: {} },
        { binding: 2 + 2 * s.index, visibility: GPUShaderStage.FRAGMENT, texture: {} });
    }
    const group = this.device.createBindGroupLayout({ entries: bindings });
    const factor = (v, fallback) => BLEND[v] ?? fallback;
    const blend = state(27) ? {
      color: { operation: OPERATION[state(171)] ?? "add", srcFactor: factor(state(19), "one"), dstFactor: factor(state(20), "zero") },
      alpha: { operation: OPERATION[state(171)] ?? "add", srcFactor: factor(state(19), "one"), dstFactor: factor(state(20), "zero") },
    } : undefined;
    const face = state(52)
      ? { compare: COMPARE[state(56)] ?? "always", failOp: STENCIL[state(53)] ?? "keep", depthFailOp: STENCIL[state(54)] ?? "keep", passOp: STENCIL[state(55)] ?? "keep" }
      : {};
    const depthOn = state(7) !== 0;
    const pipeline = this.device.createRenderPipeline({
      layout: this.device.createPipelineLayout({ bindGroupLayouts: [group] }),
      vertex: { module, buffers: [{ arrayStride: stride, attributes }] },
      fragment: { module, targets: [{ format: "rgba8unorm", blend, writeMask: state(168) & 15 }] },
      primitive: { topology, frontFace: "cw", cullMode: state(22) === 3 ? "back" : state(22) === 2 ? "front" : "none" },
      depthStencil: this.hasDepth ? {
        format: "depth24plus-stencil8",
        depthCompare: depthOn ? COMPARE[state(23)] ?? "less-equal" : "always",
        depthWriteEnabled: depthOn && state(14) !== 0,
        stencilFront: face, stencilBack: face,
        stencilReadMask: state(58) & 255, stencilWriteMask: state(59) & 255,
        depthBias: topology.startsWith("triangle") ? -state(47) : 0,
      } : undefined,
    });
    const made = { pipeline, group };
    this.pipelines.set(key, made);
    return made;
  }

  // The vertex stage that is not programmed.
  fixed(layout, have, stages, state) {
    const lines = [];
    const lighting = state(137) && !layout.transformed;
    if (layout.transformed) {
      // Already on the screen: pixels, whose centres are at whole numbers.
      lines.push(`let p = in.position; let w = 1.0 / select(p.w, 1.0, p.w == 0.0);
        let x = (p.x + 0.5 - u.screen.x) / u.screen.z * 2.0 - 1.0; let y = 1.0 - (p.y + 0.5 - u.screen.y) / u.screen.w * 2.0;
        out.position = vec4f(x * w, y * w, p.z * w, w);
        let eye = vec3f(0.0);`);
    } else {
      // A position with four parts, as OpenGL has them, is taken as it is.
      const at = layout.position?.format === "float32x4" ? have.position : `vec4f(${have.position}.xyz, 1.0)`;
      lines.push(`let world = u.world * ${at};
        let eye = (u.view * world).xyz;
        out.position = u.projection * (u.view * world);`);
    }
    const colorVertex = state(141) !== 0;
    const vertex = (n) => n === 2 ? have.specular : have.diffuse;
    const from = (n, material) => {
      const source = state(n);
      return colorVertex && source && vertex(source) ? vertex(source) : material;
    };
    if (lighting) {
      lines.push(`var normal = vec3f(0.0);`);
      if (have.normal) {
        lines.push(`let n = (u.view * (u.world * vec4f(${have.normal}.xyz, 0.0))).xyz; ${state(300) && !state(143) ? "normal = n;" : "if (dot(n, n) > 0.0) { normal = normalize(n); }"}`);
      }
      lines.push(`let md = ${from(145, "u.diffuse")}; let ms = ${from(146, "u.specular")};
        let ma = ${from(147, "u.ambient")}; let me = ${from(148, "u.emissive")};
        var ambient = u.globalAmbient.rgb; var diffuse = vec3f(0.0); var shine = vec3f(0.0);
        for (var i = 0; i < i32(u.misc.z); i++) {
          let light = u.lights[i];
          var to = vec3f(0.0); var fade = 1.0;
          if (light.attenuation.w == 3.0) {
            to = -normalize((u.view * vec4f(light.direction.xyz, 0.0)).xyz);
          } else {
            let d = (u.view * vec4f(light.position.xyz, 1.0)).xyz - eye;
            let far = length(d);
            if (far > light.position.w) { continue; }
            to = d / max(far, 1e-6);
            let a = light.attenuation;
            fade = 1.0 / max(a.x + a.y * far + a.z * far * far, 1e-6);
            if (light.attenuation.w == 2.0) {
              let aim = normalize((u.view * vec4f(light.direction.xyz, 0.0)).xyz);
              let rho = dot(-to, aim);
              let cone = clamp((rho - light.spot.y) / max(light.spot.x - light.spot.y, 1e-6), 0.0, 1.0);
              ${state(300) ? "if (rho < light.spot.y) { fade = 0.0; } else { fade *= pow(max(rho, 1e-6), light.direction.w); }" : "fade *= pow(cone, max(light.direction.w, 1e-6));"}
            }
          }
          ambient += light.ambient.rgb * fade;
          let facing = dot(normal, to);
          if (facing > 0.0) {
            diffuse += light.diffuse.rgb * facing * fade;
            let half = normalize(to - ${state(300) ? "vec3f(0.0, 0.0, -1.0)" : "normalize(eye + vec3f(0.0, 0.0, 1e-6))"});
            shine += light.specular.rgb * pow(max(dot(normal, half), 0.0), max(u.misc.y, 1e-6)) * fade;
          }
        }
        out.diffuse = saturate(vec4f(me.rgb + ma.rgb * ambient + md.rgb * diffuse, md.a));
        out.specular = saturate(vec4f(${state(29) ? "ms.rgb * shine" : "vec3f(0.0)"}, 0.0));`);
    } else {
      lines.push(`out.diffuse = ${have.diffuse ?? "vec4f(1.0)"}; out.specular = ${have.specular ?? "vec4f(0.0)"};`);
    }
    // Texture coordinates of each stage.
    for (let i = 0; i < 8; i++) {
      const s = stages.find((x) => x.index === i);
      if (!s) continue;
      const generated = s.coordinates >>> 16;
      let value = have["uv" + (s.coordinates & 7)] ?? "vec4f(0.0, 0.0, 0.0, 1.0)";
      const normal = have.normal ? `(u.view * (u.world * vec4f(${have.normal}.xyz, 0.0))).xyz` : "vec3f(0.0)";
      if (generated === 1) value = `vec4f(${normal}, 1.0)`;
      else if (generated === 2) value = `vec4f(eye, 1.0)`;
      else if (generated === 3) value = `vec4f(reflect(normalize(eye), ${normal}), 1.0)`;
      if (s.transform & 7) {
        const part = layout["uv" + (s.coordinates & 7)];
        // A pair is turned as (u, v, 1, 0).
        const pair = !generated && part?.format === "float32x2";
        value = `u.textures[${i}] * ${pair ? `vec4f((${value}).xy, 1.0, 0.0)` : value}`;
        if (s.transform & 256) value = `(${value}) / (${value})[${(s.transform & 7) - 1}]`;
      }
      lines.push(`out.uv${i} = ${value};`);
    }
    const mode = state(140);
    if (state(28) && mode && !layout.transformed) {
      const f = mode === 3 ? "(u.fog.y - eye.z) / max(u.fog.y - u.fog.x, 1e-6)" : mode === 1 ? "exp(-eye.z * u.fog.z)" : "exp(-pow(eye.z * u.fog.z, 2.0))";
      lines.push(`out.fog = saturate(${f});`);
    } else {
      lines.push(`out.fog = ${layout.transformed && state(28) && have.specular ? `${have.specular}.a` : "1.0"};`);
    }
    return lines.join("\n");
  }

  // The stages of textures.
  pixels(stages, state) {
    let globals = "";
    const lines = [`var current = in.diffuse; var temp = vec4f(0.0);`];
    for (const s of stages) {
      const i = s.index;
      if (s.texture) {
        globals += `@group(0) @binding(${1 + 2 * i}) var s${i}: sampler; @group(0) @binding(${2 + 2 * i}) var t${i}: texture_2d<f32>;\n`;
        const projected = s.transform & 256;
        lines.push(`let texel${i} = textureSample(t${i}, s${i}, in.uv${i}.xy${projected ? ` / in.uv${i}[${Math.max(0, (s.transform & 7) - 1)}]` : ""});`);
      }
      const arg = (a) => {
        let v = ["in.diffuse", "current", s.texture ? `texel${i}` : "vec4f(1.0)", "u.factor", "in.specular", "temp"][a & 15] ?? "current";
        if (a & 16) v = `(vec4f(1.0) - ${v})`;
        if (a & 32) v = `${v}.aaaa`;
        return v;
      };
      const combine = ([op, one, two, zero]) => {
        const a = arg(one ?? 2), b = arg(two ?? 1), c = arg(zero);
        const mixed = (by) => `mix(${b}, ${a}, vec4f(${by}))`;
        return {
          2: a, 3: b, 4: `${a} * ${b}`, 5: `${a} * ${b} * 2.0`, 6: `${a} * ${b} * 4.0`, 7: `${a} + ${b}`, 8: `${a} + ${b} - 0.5`,
          9: `(${a} + ${b} - 0.5) * 2.0`, 10: `${a} - ${b}`, 11: `${a} + ${b} - ${a} * ${b}`,
          12: mixed("in.diffuse.a"), 13: mixed(s.texture ? `texel${i}.a` : "1.0"), 14: mixed("u.factor.a"),
          15: `${a} + ${b} * (1.0 - ${s.texture ? `texel${i}.a` : "1.0"})`, 16: mixed("current.a"),
          18: `${a} + ${a}.a * ${b}`, 19: `${a} * ${b} + ${a}.a`, 20: `(1.0 - ${a}.a) * ${b} + ${a}`, 21: `(vec4f(1.0) - ${a}) * ${b} + ${a}.a`,
          24: `vec4f(saturate(4.0 * dot(${a}.rgb - 0.5, ${b}.rgb - 0.5)))`, 25: `${c} + ${a} * ${b}`, 26: `mix(${b}, ${a}, ${c})`,
        }[op] ?? "current";
      };
      const target = s.result === 5 ? "temp" : "current";
      lines.push(`{ let c = saturate(${combine(s.color)}); let a = saturate(${s.alpha[0] === 1 || s.alpha[0] === undefined ? "current" : combine(s.alpha)});
        ${target} = vec4f(c.rgb, ${s.color[0] === 24 ? "c.a" : "a.a"}); }`);
    }
    if (state(29)) lines.push(`current = vec4f(saturate(current.rgb + in.specular.rgb), current.a);`);
    if (state(15)) {
      const compare = { 1: "false", 2: "<", 3: "==", 4: "<=", 5: ">", 6: "!=", 7: ">=" }[state(25)];
      if (compare === "false") lines.push("discard;");
      else if (compare) lines.push(`if (!(floor(current.a * 255.0 + 0.5) ${compare} floor(u.misc.x * 255.0 + 0.5))) { discard; }`);
    }
    if (state(28)) lines.push(`current = vec4f(mix(u.fogColor.rgb, current.rgb, in.fog), current.a);`);
    return `${globals}@fragment fn fs(in: Out) -> @location(0) vec4f { ${lines.join("\n")}\n return current; }`;
  }
}
