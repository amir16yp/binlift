// Turns the shaders of Direct3D 9, versions 1 to 3, into WGSL. Every register is
// a vector of four numbers in a variable of its own; subroutines are written out
// where they are called.
"use strict";

// Instructions that have no register to write to.
const NO_TARGET = new Set([25, 26, 27, 28, 29, 30, 38, 39, 40, 41, 42, 43, 44, 45, 65, 96, 0xfffd]);
// Those of version 1 that read the texture of the stage they are for.
const READS_TEXTURE = new Set([66, 67, 68, 69, 70, 72, 74, 76, 77, 82, 83]);
const COMPARISON = [undefined, ">", "==", ">=", "<", "!=", "<="];

const registerType = (t) => t >>> 28 & 7 | t >>> 8 & 0x18;
const registerNumber = (t) => t & 0x7ff;
const semantic = (usage, index) => `s${usage}_${index}`;

// A number as WGSL has it, which has no infinities.
function number9(word) {
  const f = asFloat(word);
  if (Number.isNaN(f)) return "0.0";
  const text = String(Math.max(-3.4e38, Math.min(3.4e38, f)));
  return /[.e]/.test(text) ? text : text + ".0";
}

// Shaders of OpenGL come as WGSL, which `gl/program.rs` writes: after this word
// whether it is for pixels, flags, what it reads of the stage before, the
// textures that it reads as [sampler, kind, how], and the text.
const GIVEN9 = 0x4c534757;
function given9(words) {
  let at = 3;
  const list = (read) => Array.from({ length: words[at++] }, () => read(words[at++]));
  const needs = list((w) => semantic(w >> 8, w & 255));
  const samples = list((w) => [w & 255, w >> 8 & 255, ["", "b", "l", "g", "u", "i"][w >> 16]]);
  const length = words[at++];
  const all = new TextDecoder().decode(new Uint8Array(words.buffer, words.byteOffset + 4 * at, length).slice());
  // What GLSL declares for the module comes before what the stage does.
  const cut = all.indexOf("//@body\n");
  const head = cut < 0 ? "" : all.slice(0, cut), text = cut < 0 ? all : all.slice(cut);
  return {
    given: true, pixel: words[1] !== 0, major: 0, needs, samples, head, colors: (words[2] >> 3) & 127, text, samplers: new Map(samples), written: new Set(), outputs: [],
    depth: (words[2] & 1) !== 0, sum: (words[2] & 2) !== 0, invariant: (words[2] & 4) !== 0,
  };
}

function parse9(words) {
  if (words[0] === GIVEN9) return given9(words);
  const s = {
    pixel: words[0] >>> 16 === 0xffff, major: words[0] >>> 8 & 255, minor: words[0] & 255,
    list: [], labels: new Map(), inputs: [], outputs: [],
    samplers: new Map(), // the kind of texture that each sampler is declared for
    floats: new Map(), integers: new Map(), booleans: new Map(), // constants given in the shader
    written: new Set(), // names of what is written
    relative: new Set(), // types of registers that are indexed
  };
  for (let i = 1; i < words.length;) {
    const token = words[i++], op = token & 0xffff;
    if (op === 0xffff) break;
    if (op === 0xfffe) {
      i += token >>> 16 & 0x7fff;
      continue;
    }
    let n = 0;
    if (s.major >= 2) n = token >>> 24 & 15;
    else if (op === 81) n = 5;
    else while (i + n < words.length && words[i + n] >>> 31) n++;
    const args = Array.from(words.subarray(i, i + n));
    i += n;
    if (op === 0) continue;
    if (op === 81) s.floats.set(registerNumber(args[0]), args.slice(1));
    else if (op === 48) s.integers.set(registerNumber(args[0]), args.slice(1).map((v) => v | 0));
    else if (op === 47) s.booleans.set(registerNumber(args[0]), args[1] !== 0);
    else if (op === 31) {
      const type = registerType(args[1]), reg = registerNumber(args[1]);
      const what = { reg, usage: args[0] & 31, index: args[0] >>> 16 & 15, mask: args[1] >>> 16 & 15 };
      if (type === 10) s.samplers.set(reg, { 3: 1, 4: 2 }[args[0] >>> 27 & 15] ?? 0);
      else if (type === 1) s.inputs.push(what);
      else if (type === 6) s.outputs.push(what);
    } else {
      const it = { op, control: token >>> 16 & 255, together: s.major < 2 && (token & 0x40000000) !== 0, from: [] };
      let k = 0;
      const take = () => {
        const t = args[k++], arg = { t };
        if (t & 0x2000) {
          arg.by = s.major >= 2 ? args[k++] : -1;
          s.relative.add(registerType(t));
        }
        return arg;
      };
      if (!NO_TARGET.has(op)) {
        it.to = take();
        const type = registerType(it.to.t);
        s.written.add(`${type}.${registerNumber(it.to.t)}`);
        if (s.pixel && s.major < 2 && READS_TEXTURE.has(op)) s.samplers.set(registerNumber(it.to.t), -1);
      }
      if (token & 0x10000000 && s.major >= 2) it.predicate = take().t;
      while (k < args.length) it.from.push(take());
      if (op === 30) s.labels.set(registerNumber(args[0]), s.list.length);
      s.list.push(it);
    }
  }
  return s;
}

const HELPERS9 = `
fn rcp(x: f32) -> f32 { return select(1.0 / x, 3.4e38, x == 0.0); }
fn rsq(x: f32) -> f32 { return select(inverseSqrt(abs(x)), 3.4e38, x == 0.0); }
fn lg(x: f32) -> f32 { return select(log2(abs(x)), -3.4e38, x == 0.0); }
fn power(x: f32, y: f32) -> f32 { return select(select(exp2(y * lg(x)), 0.0, x == 0.0), 1.0, y == 0.0); }
fn shine(s: vec4f) -> vec4f {
  return vec4f(1.0, max(s.x, 0.0), select(0.0, power(max(s.y, 0.0), clamp(s.w, -127.9961, 127.9961)), s.x > 0.0), 1.0);
}
fn lit(s: vec4f) -> vec4f {
  let d = max(s.x, 0.0);
  return vec4f(1.0, d, select(0.0, pow(max(s.y, 0.0), clamp(s.w, -127.9961, 127.9961)), s.x > 0.0 && s.y > 0.0), 1.0);
}
`;

// Writes one shader. `slot` tells of a sampler what is bound to it: the kind of
// texture and what else has to be done in the shader; `helpers` collects the
// functions that it needs, by name.
class Writer9 {
  constructor(shader, slot, helpers) {
    this.s = shader;
    this.slot = slot;
    this.helpers = helpers;
    this.loops = [];
    this.nesting = 0;
    this.rows = [];
    this.constants = shader.pixel ? "pc" : "vc";
    this.lines = [];
  }

  // The main part, without the declarations of registers.
  body() {
    const labels = [...this.s.labels.values()];
    this.run(0, labels.length ? Math.min(...labels) : this.s.list.length);
    return this.lines.join("\n");
  }

  run(from, to) {
    const { list } = this.s;
    for (let i = from; i < to; i++) {
      const it = list[i], next = list[i + 1];
      // A pair of version 1 reads its registers before either writes.
      if (next?.together && i + 1 < to && it.to && next.to) {
        const one = this.value(it), two = this.value(next);
        this.lines.push(`{ let one = ${one}; let two = ${two};`);
        this.write(it, "one");
        this.write(next, "two");
        this.lines.push("}");
        i++;
      } else this.instruction(it);
    }
  }

  // ---- Registers ------------------------------------------------------------

  index({ t, by }) {
    const n = registerNumber(t);
    if (by === undefined) return `${n}`;
    if (by === -1) return `${n} + a0.x`;
    return `${n} + ${registerType(by) === 15 ? this.loops[this.loops.length - 1] ?? "0" : `a0.${"xyzw"[by >>> 16 & 3]}`}`;
  }

  literal(words) {
    return `vec4f(${words.map(number9).join(", ")})`;
  }

  float(arg) {
    const n = registerNumber(arg.t), { pixel, major, floats } = this.s;
    if (arg.by === undefined) {
      const value = floats.has(n) ? this.literal(floats.get(n)) : `${this.constants}.f[${n}]`;
      return pixel && major < 2 ? `clamp(${value}, vec4f(-1.0), vec4f(1.0))` : value;
    }
    // Constants given in the shader are found by an index as well.
    const name = `${this.constants}At`, most = pixel ? 224 : 256;
    const given = [...floats].map(([i, v]) => `case ${i}: { return ${this.literal(v)}; }`).join(" ");
    this.helpers.set(name, `fn ${name}(i: i32) -> vec4f {
      if (i < 0 || i >= ${most}) { return vec4f(0.0); }
      switch (i) { ${given} default: { return ${this.constants}.f[i]; } } }`);
    return `${name}(${this.index(arg)})`;
  }

  integer(arg) {
    const n = registerNumber(arg.t), given = this.s.integers.get(n);
    return given ? `vec4i(${given.join(", ")})` : `${this.constants}.i[${n}]`;
  }

  // What a branch depends on: a constant or the predicate.
  condition({ t }) {
    const n = registerNumber(t);
    let value;
    if (registerType(t) === 19) value = `p0.${"xyzw"[t >>> 16 & 3]}`;
    else value = this.s.booleans.has(n) ? `${this.s.booleans.get(n)}` : `(${this.constants}.b[${n >> 2}][${n & 3}] != 0u)`;
    return (t >>> 24 & 15) === 13 ? `!${value}` : value;
  }

  register(arg) {
    const n = registerNumber(arg.t), { pixel } = this.s;
    switch (registerType(arg.t)) {
      case 0: return `r${n}`;
      case 1: return arg.by === undefined ? `v${n}` : `vs_in[clamp(${this.index(arg)}, 0, 15)]`;
      case 2: return this.float(arg);
      case 3: return pixel ? `t${n}` : "vec4f(a0)";
      case 7: return `vec4f(${this.integer(arg)})`;
      case 17: return n ? "vFace" : "vPos";
      default: throw new Error(`a register of type ${registerType(arg.t)} is read`);
    }
  }

  source(arg, step = 0) {
    const { t } = arg;
    let value = this.register(step ? { ...arg, t: t + step } : arg);
    const modifier = t >>> 24 & 15;
    if (modifier === 9) value = `(${value} / ${value}.z)`;
    if (modifier === 10) value = `(${value} / ${value}.w)`;
    const swizzle = [0, 1, 2, 3].map((i) => "xyzw"[t >>> 16 + 2 * i & 3]).join("");
    if (swizzle !== "xyzw") value += `.${swizzle}`;
    switch (modifier) {
      case 1: return `(-${value})`;
      case 2: return `(${value} - 0.5)`;
      case 3: return `(0.5 - ${value})`;
      case 4: return `(${value} * 2.0 - 1.0)`;
      case 5: return `(1.0 - ${value} * 2.0)`;
      case 6: return `(1.0 - ${value})`;
      case 7: return `(${value} * 2.0)`;
      case 8: return `(${value} * -2.0)`;
      case 11: return `abs(${value})`;
      case 12: return `(-abs(${value}))`;
      default: return value;
    }
  }

  target(arg) {
    const n = registerNumber(arg.t), { pixel, major } = this.s;
    switch (registerType(arg.t)) {
      case 0: return `r${n}`;
      case 3: return pixel ? `t${n}` : "a0";
      case 4: return ["oPos", "oFog", "oPts"][n];
      case 5: return `oD${n}`;
      case 6: return major < 3 ? `oT${n}` : arg.by === undefined ? `o[${n}]` : `o[clamp(${this.index(arg)}, 0, 11)]`;
      case 8: return `oC${n}`;
      case 9: return "oDepth";
      case 19: return "p0";
      default: throw new Error(`a register of type ${registerType(arg.t)} is written`);
    }
  }

  write(it, value) {
    const { t } = it.to, name = this.target(it.to);
    const shift = (t >>> 24 & 15) << 28 >> 28;
    if (shift) value = `(${value}) * ${number9((floats[0] = 2 ** shift, integers[0]))}`;
    if (t >>> 20 & 1) value = `saturate(${value})`;
    if (name === "a0") value = `vec4i(${it.op === 46 ? "round" : "floor"}(${value}))`;
    const mask = [0, 1, 2, 3].filter((k) => t >>> 16 + k & 1);
    if (it.predicate === undefined && mask.length === 4) {
      this.lines.push(`${name} = ${value};`);
      return;
    }
    this.lines.push(`{ let value = ${value};`);
    for (const k of mask) {
      const c = "xyzw"[k];
      if (it.predicate === undefined) this.lines.push(`${name}.${c} = value.${c};`);
      else {
        const p = `p0.${"xyzw"[it.predicate >>> 16 + 2 * k & 3]}`;
        this.lines.push(`if (${(it.predicate >>> 24 & 15) === 13 ? `!${p}` : p}) { ${name}.${c} = value.${c}; }`);
      }
    }
    this.lines.push("}");
  }

  // ---- Textures ---------------------------------------------------------------

  // Read the texture of a sampler. `how` is empty, or b, l or g for a bias, a
  // level or gradients, which are in `more`.
  sample(n, at, how = "", more = []) {
    const { pixel, major, samplers } = this.s;
    const which = pixel ? n : n + 16, slot = this.slot(which);
    if (!pixel && how !== "l") throw new Error("a vertex shader reads a texture without a level");
    const kind = pixel && major < 2 ? slot.kind : samplers.get(n) ?? 0;
    return `${texture9(which, kind, slot, how, this.helpers)}(${[at, ...more].join(", ")})`;
  }

  // The instructions on textures of version 1, of the stage `n`.
  texture1(it) {
    const { minor } = this.s, n = registerNumber(it.to.t), at = `u${n}`;
    const from = (i = 0) => this.source(it.from[i]);
    const projected = (c) => this.slot(n).projected ? `(${c} / ${c}.w)` : c;
    const row = () => `dot(${at}.xyz, ${from()}.xyz)`;
    const rows = () => [...this.rows.splice(0), row()];
    const bent = () => `vec4f(${projected(at)}.xy + vec2f(dot(u.bump[${n}].xz, ${from()}.xy), dot(u.bump[${n}].yw, ${from()}.xy)), 0.0, 1.0)`;
    switch (it.op) {
      case 64: return minor >= 4 ? from() : `vec4f(saturate(${at}.xyz), 1.0)`;
      case 66: return this.sample(n, minor >= 4 ? from() : projected(at));
      case 67: return this.sample(n, bent());
      case 68: return `(${this.sample(n, bent())} * vec4f(vec3f(saturate(${from()}.z * u.shine[${n}].x + u.shine[${n}].y)), 1.0))`;
      case 69: return this.sample(n, `${from()}.wxxx`);
      case 70: return this.sample(n, `${from()}.yzzz`);
      case 82: return this.sample(n, from());
      case 71: case 73:
        // A row of a matrix, for one that follows.
        this.lines.push(`let row${n} = ${row()};`);
        this.rows.push(`row${n}`);
        return null;
      case 72: return this.sample(n, `vec4f(${rows().join(", ")}, 0.0, 1.0)`);
      case 74: return this.sample(n, `vec4f(${rows().join(", ")}, 1.0)`);
      case 76: case 77: {
        const eye = it.op === 76 ? `${from(1)}.xyz` : `vec3f(u${n - 2}.w, u${n - 1}.w, u${n}.w)`;
        this.helpers.set("mirrored", `fn mirrored(n: vec3f, e: vec3f) -> vec4f { return vec4f(2.0 * dot(n, e) / dot(n, n) * n - e, 1.0); }`);
        return this.sample(n, `mirrored(vec3f(${rows().join(", ")}), ${eye})`);
      }
      case 83: return this.sample(n, `vec4f(${row()}, 0.0, 0.0, 1.0)`);
      case 85: return `vec4f(${row()})`;
      case 86: return `vec4f(${rows().join(", ")}, 1.0)`;
      case 84: {
        const [z, w] = rows();
        this.lines.push(`oDepth = vec4f(select(${z} / ${w}, 1.0, ${w} == 0.0));`);
        return null;
      }
      case 87:
        this.lines.push(`oDepth = vec4f(min(r5.x / min(r5.y, 1.0), 1.0));`);
        return null;
      case 89: return `vec4f(${from()}.xy + vec2f(dot(u.bump[${n}].xz, ${from(1)}.xy), dot(u.bump[${n}].yw, ${from(1)}.xy)), 0.0, 0.0)`;
    }
  }

  // ---- Instructions -------------------------------------------------------------

  // What an instruction gives to its register, or null if it did it itself.
  value(it) {
    const { s } = this, { op, from } = it;
    if (s.pixel && s.major < 2 && (op >= 64 && op <= 77 || op >= 82 && op <= 87 || op === 89)) return this.texture1(it);
    const a = from[0] && op !== 94 ? this.source(from[0]) : "", sampler = () => registerNumber(from[1].t);
    const b = from[1] && registerType(from[1].t) !== 10 ? this.source(from[1]) : "";
    const c = from[2] ? () => this.source(from[2]) : null;
    const matrix = (rows, wide) => `vec4f(${[0, 1, 2, 3].map((r) => r >= rows ? "0.0"
      : wide === 4 ? `dot(${a}, ${this.source(from[1], r)})` : `dot(${a}.xyz, ${this.source(from[1], r)}.xyz)`).join(", ")})`;
    switch (op) {
      case 1: case 46: return a;
      case 2: return `${a} + ${b}`;
      case 3: return `${a} - ${b}`;
      case 4: return `${a} * ${b} + ${c()}`;
      case 5: return `${a} * ${b}`;
      case 6: return `vec4f(rcp(${a}.x))`;
      case 7: return `vec4f(rsq(${a}.x))`;
      case 8: return `vec4f(dot(${a}.xyz, ${b}.xyz))`;
      case 9: return `vec4f(dot(${a}, ${b}))`;
      case 10: return `min(${a}, ${b})`;
      case 11: return `max(${a}, ${b})`;
      case 12: return `select(vec4f(0.0), vec4f(1.0), ${a} < ${b})`;
      case 13: return `select(vec4f(0.0), vec4f(1.0), ${a} >= ${b})`;
      case 14: return `vec4f(exp2(${a}.x))`;
      case 15: return `vec4f(lg(${a}.x))`;
      case 16: return `lit(${a})`;
      case 17: return `vec4f(1.0, ${a}.y * ${b}.y, ${a}.z, ${b}.w)`;
      case 18: return `mix(${c()}, ${b}, ${a})`;
      case 19: return `fract(${a})`;
      case 20: return matrix(4, 4);
      case 21: return matrix(3, 4);
      case 22: return matrix(4, 3);
      case 23: return matrix(3, 3);
      case 24: return matrix(2, 3);
      case 32: return `vec4f(pow(abs(${a}.x), ${b}.x))`;
      case 33: return `vec4f(cross(${a}.xyz, ${b}.xyz), 0.0)`;
      case 34: return `sign(${a})`;
      case 35: return `abs(${a})`;
      case 36: return `${a} * rsq(dot(${a}.xyz, ${a}.xyz))`;
      case 37: return `vec4f(cos(${a}.x), sin(${a}.x), 0.0, 0.0)`;
      case 66: {
        // The flags ask for a division by w, or a bias in it.
        if (it.control & 1) return this.sample(sampler(), `(${a} / ${a}.w)`);
        return it.control & 2 ? this.sample(sampler(), a, "b", [`${a}.w`]) : this.sample(sampler(), a);
      }
      case 78: return s.major < 2 ? `vec4f(exp2(floor(${a}.x)), fract(${a}.x), exp2(${a}.x), 1.0)` : `vec4f(exp2(${a}.x))`;
      case 79: return s.major < 2 ? `vec4f(floor(lg(${a}.x)), abs(${a}.x) / exp2(floor(lg(${a}.x))), lg(${a}.x), 1.0)` : `vec4f(lg(${a}.x))`;
      case 80: return it.together && s.minor < 4 ? b : `select(${c()}, ${b}, ${a} > vec4f(0.5))`;
      case 88: return `select(${c()}, ${b}, ${a} >= vec4f(0.0))`;
      case 90: return `vec4f(dot(${a}.xy, ${b}.xy) + ${c()}.x)`;
      case 91: return `dpdx(${a})`;
      case 92: return `dpdy(${a})`;
      case 93: return this.sample(sampler(), a, "g", [c(), this.source(from[3])]);
      case 94: return `(${this.source(from[0])} ${COMPARISON[it.control & 7]} ${b})`;
      case 95: return this.sample(sampler(), a, "l", [`${a}.w`]);
      default: throw new Error(`the shader instruction ${op} is not translated`);
    }
  }

  instruction(it) {
    const { lines } = this;
    const compared = () => `${this.source(it.from[0])}.x ${COMPARISON[it.control & 7]} ${this.source(it.from[1])}.x`;
    switch (it.op) {
      case 25: return this.call(it.from[0]);
      case 26:
        lines.push(`if (${this.condition(it.from[1])}) {`);
        this.call(it.from[0]);
        return void lines.push("}");
      case 27: case 38: {
        const n = this.nesting++, count = this.integer(it.from[it.op === 27 ? 1 : 0]);
        lines.push(`{ let count${n} = ${count}; var left${n} = count${n}.x; var aL${n} = count${n}.y;
          loop { if (left${n} <= 0) { break; } left${n}--;`);
        // Only loops count with aL.
        this.loops.push(it.op === 27 ? `aL${n}` : this.loops[this.loops.length - 1]);
        (this.open ??= []).push(n);
        return;
      }
      case 29: case 39: {
        const n = this.open.pop();
        this.loops.pop();
        return void lines.push(`continuing { aL${n} += count${n}.z; } } }`);
      }
      case 28: case 30: case 0xfffd: return;
      case 40: return void lines.push(`if (${this.condition(it.from[0])}) {`);
      case 41: return void lines.push(`if (${compared()}) {`);
      case 42: return void lines.push("} else {");
      case 43: return void lines.push("}");
      case 44: return void lines.push("if (true) { break; }");
      case 45: return void lines.push(`if (${compared()}) { break; }`);
      case 96: return void lines.push(`if (${this.condition(it.from[0])}) { break; }`);
      case 65: {
        const { t } = it.from[0], name = this.register(it.from[0]);
        const mask = this.s.major < 2 ? "xyz" : [..."xyzw"].filter((_, k) => t >>> 16 + k & 1).join("") || "xyzw";
        // In version 1 this is on the coordinates.
        const value = this.s.major < 2 && registerType(t) === 3 ? `u${registerNumber(t)}` : name;
        return void lines.push(`if (${[...mask].map((c) => `${value}.${c} < 0.0`).join(" || ")}) { discard; }`);
      }
    }
    const value = this.value(it);
    if (value !== null) this.write(it, value);
  }

  call(arg) {
    const { list, labels } = this.s;
    const from = labels.get(registerNumber(arg.t));
    if (from === undefined) throw new Error("a shader calls what it does not have");
    let to = from + 1;
    while (to < list.length && list[to].op !== 28 && list[to].op !== 30) to++;
    this.lines.push("{");
    this.run(from + 1, to);
    this.lines.push("}");
  }

  // Variables for the registers that are written, or read without being so.
  temporaries() {
    const text = this.lines.join("\n");
    return [...new Set(text.match(/\br\d+\b/g) ?? [])].map((r) => `var ${r} = vec4f(0.0);`).join(" ");
  }
}

// The function that reads the texture of a slot, which is made if needed.
function texture9(n, kind, slot, how, helpers) {
  const name = `tex${n}${how}`;
  if (helpers.has(name)) return name;
  // Layers of pictures of two dimensions: the third coordinate says which.
  const layered = kind === 3;
  const size = kind && !layered ? 3 : 2, at = layered ? "at.xy, i32(floor(at.z + 0.5))" : kind ? "at.xyz" : "at.xy";
  // Whole numbers are read as they are, the one that is nearest, and come out
  // as their bits in the places of floating numbers.
  if (how === "u" || how === "i") {
    const parts = size === 3 ? "xyz" : "xy";
    const along = (k) => {
      const of = `at.${parts[k]}`, wrap = k === 2 ? slot.wrap?.[1] : slot.wrap?.[k];
      const place = wrap === 3 || wrap === 4 ? `clamp(${of}, 0.0, 1.0)` : wrap === 2 ? `abs(${of} - 2.0 * floor(${of} * 0.5 + 0.5))` : `fract(${of})`;
      return `min(i32((${place}) * f32(s.${parts[k]})), i32(s.${parts[k]}) - 1)`;
    };
    const place = Array.from({ length: size }, (_, k) => along(k)).join(", ");
    const read = kind === 1 ? "vec4u(0u)" : `textureLoad(tx${n}, vec${size}i(${place}), ${layered ? "i32(floor(at.z + 0.5)), " : ""}0)`;
    helpers.set(name, `fn ${name}(at: vec4f) -> vec4f { let s = textureDimensions(tx${n}); return bitcast<vec4f>(${read}); }`);
    return name;
  }
  const more = { "": "", b: ", bias: f32", l: ", level: f32", g: ", dx: vec4f, dy: vec4f" }[how];
  const bias = `u.bias[${n >> 2}][${n & 3}]`;
  let read;
  if (how === "l") read = `textureSampleLevel(tx${n}, sm${n}, ${at}, level)`;
  else if (how === "g") read = `textureSampleGrad(tx${n}, sm${n}, ${at}, dx.${size === 3 ? "xyz" : "xy"}, dy.${size === 3 ? "xyz" : "xy"})`;
  else if (how === "b" || slot.bias) read = `textureSampleBias(tx${n}, sm${n}, ${at}, clamp(${[how && "bias", slot.bias && bias].filter(Boolean).join(" + ")}, -15.99, 15.99))`;
  else read = `textureSample(tx${n}, sm${n}, ${at})`;
  // What the format does not have is 1.
  let whole = ["c", "vec4f(c.r, 1.0, 1.0, 1.0)", "vec4f(c.rg, 1.0, 1.0)", "vec4f(c.rrr, 1.0)"][slot.fix ?? 0];
  // A texture of depths of OpenGL: state 41 has how it is compared with the
  // third coordinate, what becomes of the one number, and that it is one.
  if (slot.shadow) {
    const how = slot.shadow & 15, reference = layered ? "clamp(at.w, 0.0, 1.0)" : "clamp(at.z, 0.0, 1.0)";
    const operator = [null, null, "<", "==", "<=", ">", "!=", ">="][how];
    const v = how === 0 ? "c.r" : how === 1 ? "0.0" : how === 8 ? "1.0" : `select(0.0, 1.0, ${reference} ${operator} c.r)`;
    whole = [`vec4f(vec3f(${v}), 1.0)`, `vec4f(${v})`, `vec4f(0.0, 0.0, 0.0, ${v})`][slot.shadow >> 4 & 3];
  }
  const outside = slot.border && n < 16 && kind === 0
    ? `if (${[0, 1].filter((i) => slot.border >> i & 1).map((i) => `at.${"xy"[i]} < 0.0 || at.${"xy"[i]} > 1.0`).join(" || ")}) { return u.border[${n}]; }` : "";
  // Four depths around the place are compared, and what comes of them is mixed
  // by how near each is, as cards do.
  if (slot.shadow & 128 && size === 2) {
    const how = slot.shadow & 15, operator = [null, null, "<", "==", "<=", ">", "!=", ">="][how];
    if (operator) {
      const reference = layered ? "clamp(at.w, 0.0, 1.0)" : "clamp(at.z, 0.0, 1.0)";
      read = `vec4f(0.0); let r = textureGather(0, tx${n}, sm${n}, ${at});
        let f = fract(at.xy * vec2f(textureDimensions(tx${n})) - 0.5);
        let p = select(vec4f(0.0), vec4f(1.0), vec4f(${reference}) ${operator} r);
        let v = mix(mix(p.w, p.z, f.x), mix(p.x, p.y, f.x), f.y)`;
      whole = [`vec4f(vec3f(v), 1.0)`, `vec4f(v)`, `vec4f(0.0, 0.0, 0.0, v)`][slot.shadow >> 4 & 3];
    }
  }
  helpers.set(name, `fn ${name}(at: vec4f${more}) -> vec4f { let c = ${read}; ${outside} return ${whole}; }`);
  return name;
}

// The vertex shader: what to do before the end, where the position and the size
// of a point are then, and an expression for what the next stage reads.
function vertex9(shader, have, slot, helpers) {
  if (shader.given) {
    for (const [n, kind, how] of shader.samples) texture9(n + 16, kind, slot(n + 16), how, helpers);
    const find = (usage, index) => ({ 0: "oPos", 4: "oSize", 5: `oT${index}`, 10: `saturate(oD${index})`, 11: "oFog", 12: `oV${index}`, 14: `oClip${index}`, 15: `oV${index}`, 16: `oV${index}` }[usage]);
    return { text: shader.text, find };
  }
  const writer = new Writer9(shader, slot, helpers), body = writer.body();
  const { major, inputs, outputs, relative } = shader;
  const start = [];
  for (let n = 0; n < 16; n++) {
    const it = inputs.find((i) => i.reg === n);
    start.push(`let v${n} = ${(it && have(it.usage, it.index)) ?? "vec4f(0.0, 0.0, 0.0, 1.0)"};`);
  }
  if (relative.has(1)) start.push(`var vs_in = array<vec4f, 16>(${Array.from({ length: 16 }, (_, n) => `v${n}`).join(", ")});`);
  start.push(writer.temporaries(), "var a0 = vec4i(0); var p0 = vec4<bool>(false);");
  if (major >= 3) start.push("var o: array<vec4f, 12>;");
  else {
    start.push("var oPos = vec4f(0.0); var oFog = vec4f(1.0); var oPts = vec4f(1.0); var oD0 = vec4f(1.0); var oD1 = vec4f(0.0);",
      Array.from({ length: 8 }, (_, n) => `var oT${n} = vec4f(0.0, 0.0, 0.0, 1.0);`).join(" "));
  }
  const find = (usage, index) => {
    if (major < 3) {
      if (usage === 0) return "oPos";
      if (usage === 4) return shader.written.has("4.2") ? "oPts" : undefined;
      return usage === 11 ? "saturate(oFog)" : usage === 10 && index < 2 ? `saturate(oD${index})` : usage === 5 && index < 8 ? `oT${index}` : undefined;
    }
    const parts = outputs.filter((o) => o.usage === usage && o.index === index);
    if (!parts.length) return undefined;
    return `vec4f(${[0, 1, 2, 3].map((k) => {
      const part = parts.find((p) => p.mask >> k & 1);
      return part ? `o[${part.reg}].${"xyzw"[k]}` : k === 3 ? "1.0" : "0.0";
    }).join(", ")})`;
  };
  return { text: `${start.join("\n")}\n${body}`, find };
}

// The pixel shader up to where its results are in oC0 and so on, with what it
// reads of the vertex stage.
function pixel9(shader, slot, helpers) {
  if (shader.given) {
    for (const [n, kind, how] of shader.samples) texture9(n, kind, slot(n), how, helpers);
    return { text: shader.text, needs: new Set(shader.needs), colors: new Set([0, 1, 2, 3, 4, 5, 6, 7].filter((n) => n === 0 || shader.colors >> (n - 1) & 1)), depth: shader.depth };
  }
  const writer = new Writer9(shader, slot, helpers), body = writer.body();
  const { major, inputs, relative } = shader;
  const needs = new Set(), start = [];
  const need = (usage, index) => (needs.add(semantic(usage, index)), `in.${semantic(usage, index)}`);
  if (major >= 3) {
    const registers = Array.from({ length: 16 }, () => ["0.0", "0.0", "0.0", "0.0"]);
    for (const i of inputs) {
      const from = need(i.usage, i.index);
      for (let k = 0; k < 4; k++) if (i.mask >> k & 1) registers[i.reg][k] = `${from}.${"xyzw"[k]}`;
    }
    registers.forEach((r, n) => start.push(`let v${n} = vec4f(${r.join(", ")});`));
    if (relative.has(1)) start.push(`var vs_in = array<vec4f, 16>(${registers.map((_, n) => `v${n}`).join(", ")});`);
    start.push("let vPos = vec4f(floor(in.position.xy), 0.0, 0.0); let vFace = vec4f(select(-1.0, 1.0, front));");
  } else {
    const reads = new Set(body.match(/\b[vtu]\d+\b/g) ?? []);
    for (let n = 0; n < 2; n++) if (reads.has(`v${n}`)) start.push(`let v${n} = saturate(${need(10, n)});`);
    for (let n = 0; n < 8; n++) {
      // Version 1 writes over its coordinates.
      if (reads.has(`t${n}`) || reads.has(`u${n}`)) start.push(`let u${n} = ${need(5, n)}; var t${n} = u${n};`);
    }
  }
  start.push(writer.temporaries(), "var p0 = vec4<bool>(false); var oDepth = vec4f(0.0);");
  start.push([0, 1, 2, 3].map((n) => `var oC${n} = vec4f(0.0);`).join(" "));
  const colors = major < 2 ? new Set([0]) : new Set([0, 1, 2, 3].filter((n) => shader.written.has(`8.${n}`)));
  // Version 1 gives its color in r0.
  const end = major < 2 && /\br0\b/.test(body) ? "\noC0 = r0;" : "";
  const depth = shader.written.has("9.0") || shader.list.some((i) => i.op === 84 || i.op === 87);
  return { text: `${start.join("\n")}\n${body}${end}`, needs, colors, depth };
}
