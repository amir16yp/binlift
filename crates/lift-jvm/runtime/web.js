// The browser: WebGPU draws, a 2D canvas makes the pictures of text, and the
// events of the page go to the program.
const canvas = document.querySelector("canvas");
const log = document.querySelector("pre");
const status = (s) => { log.textContent += s + "\n"; };

let memory, wasm, device, context, pipeline, multisample, vertexBuffer, sizeBuffer;
let width = 300, height = 200, opened = false;
/* By number, which images and text share. */
const textures = new Map(), texts = new Map();
let nextTexture = 1;
const scale = window.devicePixelRatio || 1;
const measure = document.createElement("canvas").getContext("2d");

const utf16 = (at, n) => {
  const units = new Uint16Array(memory.buffer, at, n);
  let s = "";
  for (let i = 0; i < n; i += 4096) s += String.fromCharCode(...units.subarray(i, i + 4096));
  return s;
};
const fontOf = (size, style) => `${style & 2 ? "italic " : ""}${style & 1 ? "bold " : ""}${size}px ` +
  (style & 4 ? "Menlo, monospace" : style & 8 ? "'Times New Roman', serif" : "Helvetica, Arial, sans-serif");
const textWidth = (s, size, style) => {
  measure.font = fontOf(size, style);
  return Math.ceil(measure.measureText(s).width);
};

function bind(texture) {
  return device.createBindGroup({
    layout: pipeline.getBindGroupLayout(0),
    entries: [
      { binding: 0, resource: { buffer: sizeBuffer } },
      { binding: 1, resource: texture.createView() },
      { binding: 2, resource: device.createSampler({ magFilter: "linear", minFilter: "linear" }) },
      { binding: 3, resource: device.createSampler({ magFilter: "nearest", minFilter: "nearest" }) },
    ],
  });
}
const newTexture = (w, h, format = "rgba8unorm") => device.createTexture({
  size: [w, h], format,
  usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST | GPUTextureUsage.RENDER_ATTACHMENT,
});

let pending = "";
let clip = null;
const host = {
  write(fd, at, n) {
    pending += utf16(at, n);
    const lines = pending.split("\n");
    pending = lines.pop();
    for (const line of lines) { (fd === 2 ? console.error : console.log)(line); status(line); }
  },
  millis: () => Date.now(),
  exit(code) { dead = true; if (code) status(`exited with ${code}`); throw new Error("exit"); },
  threadStart(id, stack) {
    if (!suspends) { status("This browser cannot run a program's threads (no WebAssembly suspension)."); return; }
    setTimeout(() => run("jrt_thread_main", stack, id).catch(ended));
  },
  fail(at, n) {
    const why = new TextDecoder().decode(new Uint8Array(memory.buffer, at, n));
    status(why);
    throw new Error(why);
  },
  exponential(v, single, out) {
    let s = v.toExponential();
    if (single) for (let p = 0; p < 9; p++) { s = v.toExponential(p); if (Math.fround(+s) === v) break; }
    new Uint8Array(memory.buffer, out, s.length + 1).set([...s, "\0"].map((c) => c.charCodeAt(0)));
  },
  parse(at, n, out) {
    const s = utf16(at, n).trim(), v = Number(s);
    if (s === "" || (Number.isNaN(v) && s !== "NaN")) return 0;
    new DataView(memory.buffer).setFloat64(out, v, true);
    return 1;
  },
  sin: Math.sin, cos: Math.cos, tan: Math.tan, atan: Math.atan, exp: Math.exp, log: Math.log,
  atan2: Math.atan2, pow: Math.pow,
  open(at, n, w, h) {
    width = w; height = h; opened = true;
    document.title = utf16(at, n) || document.title;
    canvas.width = w * scale; canvas.height = h * scale;
    canvas.style.width = w + "px"; canvas.style.height = h + "px";
    device.queue.writeBuffer(sizeBuffer, 0, new Float32Array([w, h, 0, 0]));
    multisample = device.createTexture({
      size: [canvas.width, canvas.height], sampleCount: 4, format: navigator.gpu.getPreferredCanvasFormat(),
      usage: GPUTextureUsage.RENDER_ATTACHMENT,
    });
    canvas.focus();
  },
  textWidth: (at, n, size, style) => textWidth(utf16(at, n), size, style),
  textImage(at, n, size, style, wp, hp, bp) {
    const s = utf16(at, n), key = `${size} ${style} ${s}`;
    let known = texts.get(key);
    if (!known) {
      if (texts.size > 2000) {
        for (const [id] of texts.values()) { textures.get(id)?.texture.destroy(); textures.delete(id); }
        texts.clear();
      }
      const w = textWidth(s, size, style) + 3, h = Math.floor(size * 3 / 2) + 2, base = size + 1;
      const c = new OffscreenCanvas(Math.max(1, Math.floor(w * scale)), Math.max(1, Math.floor(h * scale)));
      const g = c.getContext("2d");
      g.scale(scale, scale);
      g.font = fontOf(size, style);
      g.fillStyle = "white";
      g.fillText(s, 1, base);
      const texture = newTexture(c.width, c.height);
      device.queue.copyExternalImageToTexture({ source: c }, { texture, premultipliedAlpha: true }, [c.width, c.height]);
      textures.set(nextTexture, { texture, group: bind(texture) });
      texts.set(key, (known = [nextTexture++, w, h, base]));
    }
    const out = new DataView(memory.buffer);
    [wp, hp, bp].forEach((p, i) => out.setInt32(p, known[i + 1], true));
    return known[0];
  },
  present(at, count, batches, n) {
    const bytes = count * 20;
    if (!vertexBuffer || vertexBuffer.size < bytes) {
      vertexBuffer?.destroy();
      vertexBuffer = device.createBuffer({ size: Math.max(65536, bytes * 2), usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST });
    }
    if (bytes) device.queue.writeBuffer(vertexBuffer, 0, memory.buffer, at, bytes);
    const encoder = device.createCommandEncoder();
    const pass = encoder.beginRenderPass({
      colorAttachments: [{
        view: multisample.createView(), resolveTarget: context.getCurrentTexture().createView(),
        loadOp: "clear", storeOp: "discard", clearValue: [0.93, 0.93, 0.93, 1],
      }],
    });
    pass.setPipeline(pipeline);
    if (bytes) pass.setVertexBuffer(0, vertexBuffer);
    for (const b of new Int32Array(memory.buffer, batches, n * 7).reduce(
      (all, v, i) => (i % 7 ? all[all.length - 1].push(v) : all.push([v]), all), [])) {
      const [texture, l, t, r, bottom, first, size] = b;
      const x = Math.max(0, Math.floor(l * scale)), y = Math.max(0, Math.floor(t * scale));
      const w = Math.min(canvas.width, Math.floor(r * scale)) - x, h = Math.min(canvas.height, Math.floor(bottom * scale)) - y;
      if (w <= 0 || h <= 0) continue;
      pass.setScissorRect(x, y, w, h);
      pass.setBindGroup(0, (textures.get(texture) ?? textures.get(0)).group);
      pass.draw(size, 1, first);
    }
    pass.end();
    device.queue.submit([encoder.finish()]);
  },
};

const suspends = typeof WebAssembly.Suspending === "function";
let dead = false;
/* A turn of the page's loop, without the delay that a timer adds. */
const channel = new MessageChannel(), waiting = [];
channel.port1.onmessage = () => waiting.shift()();
const turn = (millis) => new Promise((resume) => {
  if (dead) return;
  if (millis > 0) setTimeout(resume, millis);
  else { waiting.push(resume); channel.port2.postMessage(0); }
});
host.yield = suspends ? new WebAssembly.Suspending(turn) : () => {};
host.fetch = suspends ? new WebAssembly.Suspending(get) : () => -1;
host.soundDecode = suspends ? new WebAssembly.Suspending(decodeSound) : () => 0;
host.imageDecode = suspends ? new WebAssembly.Suspending(decode) : () => -1;

/* Each thread is entered on its own stack, as one that can be put aside. */
const entries = {};
async function run(name, stack, ...args) {
  if (dead) return;
  entries[name] ??= suspends ? WebAssembly.promising(wasm[name]) : wasm[name];
  wasm.__stack_pointer.value = stack;
  return entries[name](...args);
}
function ended(e) {
  if (e.message !== "exit") { status(String(e)); console.error(e); }
  document.body.dataset.state = "ended";
}

/* A page has no disk: files are kept in memory, and across visits in the
 * page's storage. */
const files = new Map(), folders = new Set(["", "."]);
const store = "binlift:" + location.pathname + ":";
try {
  for (let i = 0; i < localStorage.length; i++) {
    const key = localStorage.key(i);
    if (key.startsWith(store + "f:")) files.set(key.slice(store.length + 2), Uint8Array.from(atob(localStorage.getItem(key)), (c) => c.charCodeAt(0)));
    if (key.startsWith(store + "d:")) folders.add(key.slice(store.length + 2));
  }
} catch {}
const cstring = (at) => {
  const all = new Uint8Array(memory.buffer);
  let end = at;
  while (all[end]) end++;
  return new TextDecoder().decode(all.slice(at, end));
};
const normal = (at) => {
  const out = [];
  for (const part of cstring(at).split("/")) if (part === "..") out.pop(); else if (part && part !== ".") out.push(part);
  return out.join("/");
};
const keep = (key, value) => {
  try { if (value === null) localStorage.removeItem(store + key); else localStorage.setItem(store + key, value); } catch {}
};
const parent = (p) => p.slice(0, Math.max(p.lastIndexOf("/"), 0));
const kindOf = (p) => (files.has(p) ? 1 : folders.has(p) ? 2 : 0);
const children = (p) => [...files.keys(), ...folders].filter((k) => k !== p && k !== "" && k !== "." && parent(k) === p)
  .map((k) => k.slice(p ? p.length + 1 : 0));
Object.assign(host, {
  fileKind: (p) => kindOf(normal(p)),
  fileSize: (p) => files.get(normal(p))?.length ?? -1,
  fileRead(p, into, n) {
    const data = files.get(normal(p));
    if (!data) return 0;
    new Uint8Array(memory.buffer, into, n).set(data.subarray(0, n));
    return 1;
  },
  fileWrite(p, from, n, append) {
    const path = normal(p);
    if (folders.has(path) || !folders.has(parent(path))) return 0;
    const old = append ? files.get(path) ?? new Uint8Array() : new Uint8Array();
    const data = new Uint8Array(old.length + n);
    data.set(old);
    data.set(new Uint8Array(memory.buffer, from, n), old.length);
    files.set(path, data);
    let text = "";
    for (let i = 0; i < data.length; i += 4096) text += String.fromCharCode(...data.subarray(i, i + 4096));
    keep("f:" + path, btoa(text));
    return 1;
  },
  fileDelete(p) {
    const path = normal(p);
    if (files.delete(path)) { keep("f:" + path, null); return 1; }
    if (folders.has(path) && children(path).length === 0) { folders.delete(path); keep("d:" + path, null); return 1; }
    return 0;
  },
  fileMkdir(p) {
    const path = normal(p);
    if (kindOf(path) || !folders.has(parent(path))) return 0;
    folders.add(path);
    keep("d:" + path, "");
    return 1;
  },
  fileList(p, into, room) {
    const path = normal(p);
    if (!folders.has(path)) return -1;
    const text = new TextEncoder().encode(children(path).map((c) => c + "\n").join(""));
    if (text.length <= room) new Uint8Array(memory.buffer, into, text.length).set(text);
    return text.length;
  },
  stdin: () => -1,
  clipboardPut: (text, n) => {
    clip = new TextDecoder("utf-16le").decode(new Uint8Array(memory.buffer, text, n * 2).slice());
    navigator.clipboard?.writeText(clip).catch(() => {});
  },
  clipboardGet: (into, room) => {
    if (clip === null) return -1;
    if (!into) return clip.length;
    const to = new Uint16Array(memory.buffer, into, Math.min(room, clip.length));
    for (let i = 0; i < to.length; i++) to[i] = clip.charCodeAt(i);
    return to.length;
  },
  zoneOffset: (zone, n, seconds) => {
    try {
      const name = new TextDecoder().decode(new Uint8Array(memory.buffer, zone, n).slice());
      const at = new Date(Math.floor(seconds) * 1000);
      const parts = new Intl.DateTimeFormat("en-US", { timeZone: name, hourCycle: "h23", year: "numeric", month: "numeric",
        day: "numeric", hour: "numeric", minute: "numeric", second: "numeric" }).formatToParts(at);
      const p = {};
      for (const { type, value } of parts) p[type] = Number(value);
      const local = new Date(0);
      local.setUTCFullYear(p.year, p.month - 1, p.day);
      local.setUTCHours(p.hour, p.minute, p.second);
      return Math.round((local - at) / 1000);
    } catch {
      return -0x80000000;
    }
  },
  zoneName: (into, room) => {
    const name = new TextEncoder().encode(Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC").subarray(0, room);
    new Uint8Array(memory.buffer, into, name.length).set(name);
    return name.length;
  },
  netConnect: () => -1,
  netListen: () => -1,
  netAccept: () => -1,
  netReceive: () => -3,
  netSend: () => -3,
  netClose() {},
});
const fetches = new Map();
let fetchCount = 0;
host.fetched = (request, into) => {
  const body = fetches.get(request);
  if (into) { new Uint8Array(memory.buffer, into, body.length).set(body); fetches.delete(request); }
  return body.length;
};
async function get(url) {
  try {
    const response = await fetch(cstring(url));
    if (!response.ok) return -1;
    fetches.set(++fetchCount, new Uint8Array(await response.arrayBuffer()));
    return fetchCount;
  } catch { return -1; }
}

/* Pictures. */
host.imageTexture = (id, at, w, h) => {
  if (!id) id = nextTexture++;
  const texture = newTexture(Math.max(w, 1), Math.max(h, 1), "bgra8unorm");
  if (w > 0 && h > 0) device.queue.writeTexture({ texture }, memory.buffer, { offset: at, bytesPerRow: w * 4 }, [w, h]);
  textures.get(id)?.texture.destroy();
  textures.set(id, { texture, group: bind(texture) });
  return id;
};
host.imageFree = (id) => { textures.get(id)?.texture.destroy(); textures.delete(id); };
const decoded = new Map();
let decodedCount = 0;
async function decode(at, n, wp, hp) {
  try {
    const bitmap = await createImageBitmap(new Blob([new Uint8Array(memory.buffer, at, n).slice()]), { premultiplyAlpha: "none" });
    const g = new OffscreenCanvas(bitmap.width, bitmap.height).getContext("2d");
    g.drawImage(bitmap, 0, 0);
    const out = new DataView(memory.buffer);
    out.setInt32(wp, bitmap.width, true);
    out.setInt32(hp, bitmap.height, true);
    decoded.set(++decodedCount, g.getImageData(0, 0, bitmap.width, bitmap.height).data);
    return decodedCount;
  } catch { return -1; }
}
host.imagePixels = (request, into) => {
  const rgba = decoded.get(request), out = new Uint8Array(memory.buffer, into, rgba.length);
  for (let i = 0; i < rgba.length; i += 4) { out[i] = rgba[i + 2]; out[i + 1] = rgba[i + 1]; out[i + 2] = rgba[i]; out[i + 3] = rgba[i + 3]; }
  decoded.delete(request);
};
host.textPixels = (at, n, size, style, into, wp, hp, bp) => {
  const s = utf16(at, n), w = textWidth(s, size, style) + 3, h = Math.floor(size * 3 / 2) + 2, base = size + 1;
  const out = new DataView(memory.buffer);
  out.setInt32(wp, w, true); out.setInt32(hp, h, true); out.setInt32(bp, base, true);
  if (!into) return;
  const g = new OffscreenCanvas(w, h).getContext("2d");
  g.font = fontOf(size, style);
  g.fillStyle = "white";
  g.fillText(s, 1, base);
  const alpha = g.getImageData(0, 0, w, h).data;
  for (let i = 0; i < w * h; i++) out.setUint32(into + i * 4, (alpha[i * 4 + 3] << 24 | 0xffffff) >>> 0, true);
};
/* The page's own dialogs, which hold it until answered. Two buttons are a
 * confirm; of three, the second is asked for after. */
host.dialog = (title, tn, message, mn, buttons, bn, input, room) => {
  const text = utf16(message, mn), names = utf16(buttons, bn).split("\n");
  if (input) {
    const units = new Uint16Array(memory.buffer, input, room + 1);
    let end = 0;
    while (units[end]) end++;
    const answer = window.prompt(text, utf16(input, end));
    if (answer === null) return 1;
    const n = Math.min(answer.length, room);
    for (let i = 0; i < n; i++) units[i] = answer.charCodeAt(i);
    units[n] = 0;
    return 0;
  }
  if (names.length === 1) { window.alert(text); return 0; }
  for (let i = 0; i < names.length - 1; i++)
    if (window.confirm(`${text}\n\nOK: ${names[i]}   Cancel: ${names.slice(i + 1).join(" or ")}`)) return i;
  return names.length - 1;
};
/* Compressed sound is decoded by the browser, which gives it at 44.1 kHz. */
const sounds = new Map();
let soundCount = 0;
async function decodeSound(at, n, ratep, channelsp, framesp) {
  try {
    const bytes = new Uint8Array(memory.buffer, at, n).slice();
    const context = new OfflineAudioContext(2, 1, 44100);
    const sound = await context.decodeAudioData(bytes.buffer);
    const channels = Math.min(sound.numberOfChannels, 2), pcm = new Int16Array(sound.length * channels);
    for (let c = 0; c < channels; c++) {
      const from = sound.getChannelData(c);
      for (let i = 0; i < sound.length; i++) pcm[i * channels + c] = Math.max(-32768, Math.min(32767, Math.round(from[i] * 32768)));
    }
    const out = new DataView(memory.buffer);
    out.setInt32(ratep, sound.sampleRate, true);
    out.setInt32(channelsp, channels, true);
    out.setInt32(framesp, sound.length, true);
    sounds.set(++soundCount, pcm);
    return soundCount;
  } catch { return 0; }
}
host.soundSamples = (request, into) => {
  const pcm = sounds.get(request);
  new Int16Array(memory.buffer, into, pcm.length).set(pcm);
  sounds.delete(request);
};

/* MIDI: a small synthesizer of oscillators, one timbre for each family of instruments. */
const midi = Array.from({ length: 16 }, () => ({ program: 0, volume: 100, expression: 127, bend: 0, notes: new Map() }));
const WAVES = ["triangle", "sine", "square", "sawtooth", "sawtooth", "sawtooth", "sawtooth", "square", "square", "sine", "square", "triangle", "sawtooth", "triangle", "sine", "square"];
let noise;
const level = (c) => 0.16 * (midi[c].volume / 127) * (midi[c].expression / 127);
function release(note, after = 0.15) {
  note.gain.gain.cancelScheduledValues(audio.currentTime);
  note.gain.gain.setTargetAtTime(0, audio.currentTime, after / 4);
  note.source.stop(audio.currentTime + after);
}
host.midi = (status, first, second) => {
  if (typeof AudioContext === "undefined") return;
  begin();
  const kind = status & 0xf0, n = status & 15, c = midi[n];
  if (kind === 0x90 && second > 0) {
    if (c.notes.has(first)) release(c.notes.get(first), 0.02);
    const gain = audio.createGain(), now = audio.currentTime, peak = level(n) * second / 127;
    let source;
    if (n === 9) {
      if (!noise) {
        noise = audio.createBuffer(1, audio.sampleRate / 2, audio.sampleRate);
        const data = noise.getChannelData(0);
        for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
      }
      source = audio.createBufferSource();
      source.buffer = noise;
      // Low drums are duller than cymbals.
      const filter = audio.createBiquadFilter();
      filter.type = first < 40 ? "lowpass" : first < 46 ? "bandpass" : "highpass";
      filter.frequency.value = first < 40 ? 180 : first < 46 ? 1800 : 6000;
      source.connect(filter);
      filter.connect(gain);
      gain.gain.setValueAtTime(peak * 2, now);
      gain.gain.exponentialRampToValueAtTime(0.001, now + (first < 46 ? 0.18 : 0.08));
    } else {
      source = audio.createOscillator();
      source.type = WAVES[c.program >> 3];
      source.frequency.value = 440 * Math.pow(2, (first - 69) / 12);
      source.detune.value = c.bend;
      source.connect(gain);
      gain.gain.setValueAtTime(0, now);
      gain.gain.linearRampToValueAtTime(peak, now + 0.01);
      // Struck and plucked instruments die away; blown and bowed ones are held.
      if (c.program < 16 || (c.program >= 24 && c.program < 40)) gain.gain.setTargetAtTime(0, now + 0.02, 0.6);
    }
    gain.connect(audio.destination);
    source.start(now);
    c.notes.set(first, { source, gain });
  } else if (kind === 0x80 || kind === 0x90) {
    const note = c.notes.get(first);
    if (note) { release(note); c.notes.delete(first); }
  } else if (kind === 0xc0) c.program = first;
  else if (kind === 0xe0) {
    c.bend = ((second << 7 | first) - 8192) / 8192 * 200;
    for (const note of c.notes.values()) if (note.source.detune) note.source.detune.value = c.bend;
  } else if (kind === 0xb0) {
    if (first === 7) c.volume = second;
    else if (first === 11) c.expression = second;
    else if (first === 120 || first === 123) {
      for (const note of c.notes.values()) release(note, first === 120 ? 0.02 : 0.15);
      c.notes.clear();
    }
  }
};

/* Sound: a voice's buffers are played one after another. */
let audio;
const voices = [];
function begin() {
  if (audio) return;
  audio = new AudioContext();
  // A page may not make sound before it has been used.
  for (const e of ["mousedown", "keydown"]) window.addEventListener(e, () => audio.resume());
}
host.audioOpen = (rate, channels) => {
  begin();
  const gain = audio.createGain();
  gain.connect(audio.destination);
  voices.push({ rate: rate || 44100, channels, gain, until: 0, playing: new Set() });
  return voices.length - 1;
};
host.audioChannels = (voice) => voices[voice]?.channels ?? 1;
host.audioQueue = (voice, at, frames, loops, volume) => {
  const v = voices[voice];
  if (!v) return;
  const pcm = new Int16Array(memory.buffer, at, frames * v.channels), out = Math.min(v.channels, 2);
  const buffer = audio.createBuffer(out, frames, v.rate);
  for (let c = 0; c < out; c++) {
    const data = buffer.getChannelData(c);
    for (let i = 0; i < frames; i++) data[i] = pcm[i * v.channels + c] / 32768;
  }
  const source = audio.createBufferSource();
  source.buffer = buffer;
  v.gain.gain.value = Math.min(volume, 1);
  source.connect(v.gain);
  const start = Math.max(audio.currentTime, v.until);
  if (loops < 0) source.loop = true;
  source.start(start);
  if (loops > 0) { source.loop = true; source.stop(start + buffer.duration * (loops + 1)); }
  v.until = loops < 0 ? Infinity : start + buffer.duration * (loops + 1);
  v.playing.add(source);
  source.onended = () => v.playing.delete(source);
};
host.audioStop = (voice) => {
  const v = voices[voice];
  if (!v) return;
  for (const source of v.playing) source.stop();
  v.playing.clear();
  v.until = 0;
};
host.audioPending = (voice) => {
  const v = voices[voice];
  // Nothing is heard until the page has been used, and no one waits for it.
  if (!v || audio.state !== "running" || v.until === Infinity) return 0;
  return Math.max(0, Math.floor((v.until - audio.currentTime) * v.rate));
};

const SHADER = `
@group(0) @binding(0) var<uniform> size: vec4f;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var s: sampler;
@group(0) @binding(3) var sharp: sampler;
struct O { @builtin(position) p: vec4f, @location(0) t: vec2f, @location(1) c: vec4f };
@vertex fn vs(@location(0) p: vec2f, @location(1) t: vec2f, @location(2) c: vec4f) -> O {
  let q = p / size.xy * 2.0 - 1.0;
  // The colour's bytes arrive as blue, green, red, alpha.
  return O(vec4f(q.x, -q.y, 0.0, 1.0), t, c.bgra);
}
@fragment fn fs(i: O) -> @location(0) vec4f {
  // Both are sampled always, as WGSL requires of a branch on a varying.
  let a = textureSample(picture, s, i.t).a;
  let own = textureSample(picture, sharp, i.t - vec2f(2.0, 0.0));
  if (i.t.x >= 1.5) { return own * i.c; }
  return vec4f(i.c.rgb, i.c.a * select(a, 1.0, i.t.x < 0.0));
}`;

async function graphics() {
  const adapter = await navigator.gpu?.requestAdapter();
  if (!adapter) throw new Error("This program draws with WebGPU, which this browser does not offer.");
  device = await adapter.requestDevice();
  context = canvas.getContext("webgpu");
  const format = navigator.gpu.getPreferredCanvasFormat();
  context.configure({ device, format, alphaMode: "opaque" });
  const module = device.createShaderModule({ code: SHADER });
  pipeline = device.createRenderPipeline({
    layout: "auto",
    vertex: {
      module, entryPoint: "vs",
      buffers: [{ arrayStride: 20, attributes: [
        { shaderLocation: 0, offset: 0, format: "float32x2" },
        { shaderLocation: 1, offset: 8, format: "float32x2" },
        { shaderLocation: 2, offset: 16, format: "unorm8x4" },
      ] }],
    },
    fragment: {
      module, entryPoint: "fs",
      targets: [{ format, blend: {
        color: { srcFactor: "src-alpha", dstFactor: "one-minus-src-alpha" },
        alpha: { srcFactor: "one", dstFactor: "one-minus-src-alpha" },
      } }],
    },
    multisample: { count: 4 },
  });
  sizeBuffer = device.createBuffer({ size: 16, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
  const white = newTexture(1, 1);
  textures.set(0, { texture: white, group: bind(white) });
}

const KEYS = { ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40, Enter: 10, Backspace: 8, Escape: 27, Tab: 9,
  Shift: 16, Control: 17, Alt: 18, PageUp: 33, PageDown: 34, End: 35, Home: 36, Delete: 127 };

const events = [];

const held = (e) => (e.shiftKey ? 1 << 8 : 0) | (e.ctrlKey ? 2 << 8 : 0) | (e.altKey ? 4 << 8 : 0) | (e.metaKey ? 8 << 8 : 0);

function listen() {
  canvas.tabIndex = 0;
  const mouse = (type) => (e) => { events.push([type | held(e), Math.floor(e.offsetX), Math.floor(e.offsetY)]); };
  // The clipboard of the system can be read only when the user pastes.
  window.addEventListener("paste", (e) => {
    clip = e.clipboardData.getData("text");
    events.push([4 | 8 << 8, 86, 118], [5 | 8 << 8, 86, 118]);
    e.preventDefault();
  });
  canvas.addEventListener("mousedown", (e) => { canvas.focus(); mouse(1)(e); e.preventDefault(); });
  canvas.addEventListener("mouseup", mouse(2));
  canvas.addEventListener("mousemove", mouse(3));
  canvas.addEventListener("wheel", (e) => { if (e.deltaY) mouse(e.deltaY < 0 ? 7 : 8)(e); e.preventDefault(); }, { passive: false });
  for (const [name, type] of [["keydown", 4], ["keyup", 5]]) {
    window.addEventListener(name, (e) => {
      const code = KEYS[e.key] ?? e.key.toUpperCase().charCodeAt(0);
      const ch = e.key.length === 1 ? e.key.charCodeAt(0) : e.key === "Enter" ? 10 : e.key === "Backspace" ? 8 : 0xffff;
      if ((e.ctrlKey || e.metaKey) && code === 86) return; // the paste event follows
      events.push([type | held(e), code, ch]);
      e.preventDefault();
    });
  }
}

try {
  const bytes = await (await fetch("program.wasm")).arrayBuffer();
  const { instance } = await WebAssembly.instantiate(bytes, { host });
  wasm = instance.exports;
  memory = wasm.memory;
  const mainStack = wasm.__stack_pointer.value;
  const graphical = !!document.body.dataset.graphical;
  const uiStack = wasm.jrt_ui_stack();
  if (graphical) await graphics();
  run("jrt_start", mainStack).catch(ended);
  if (graphical) {
    listen();
    // The window's thread: its events, then its picture.
    const frame = async () => {
      try {
        while (events.length) await run("jrt_event", uiStack, ...events.shift());
        await run("jrt_frame", uiStack);
        if (await run("jrt_alive", uiStack)) requestAnimationFrame(frame);
      } catch (e) { ended(e); }
    };
    requestAnimationFrame(frame);
  }
  document.body.dataset.state = "running";
} catch (e) {
  ended(e);
}
