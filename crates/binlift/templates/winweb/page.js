// The window of a recompiled Windows program: gives it its files, runs its
// threads in workers, draws what they send, plays their sound and passes on
// keys and the mouse.
"use strict";

// The words of the shared control memory; see worker.js.
const CHANGED = 2, DONE = 3, EVENT_HEAD = 5, TAIL = 6, READ = 7, RING = 16, EVENTS = 1024;
// The memory: the program's 512 MB, then the runtime's.
const PAGES = 9216, MOST = 16384;

const canvas = document.querySelector("canvas");
const status = document.getElementById("status");
const play = document.getElementById("play");
const prefix = `binlift:${document.body.dataset.name}:`;

async function isolate() {
  if (crossOriginIsolated) return true;
  if (!navigator.serviceWorker) return false;
  await navigator.serviceWorker.register("sw.js");
  await navigator.serviceWorker.ready;
  // Once only: the headers apply to pages loaded from now on.
  if (!sessionStorage.getItem(prefix + "isolated")) {
    sessionStorage.setItem(prefix + "isolated", "1");
    location.reload();
    return new Promise(() => {});
  }
  return false;
}

// The bundled files, in memory that the workers share, under the names the
// program knows them by; and over them what it saved before. The large ones,
// which have a length in the list, are fetched by the workers in pieces.
async function loadFiles() {
  const list = await (await fetch("files.json")).json();
  const files = new Map();
  let done = 0;
  await Promise.all(list.map(async ([name, path, length]) => {
    const url = "files/" + path.split("/").map(encodeURIComponent).join("/");
    if (length !== undefined) {
      files.set(name, { url: new URL(url, location.href).href, length });
      status.textContent = `Loading ${++done} of ${list.length}`;
      return;
    }
    const response = await fetch(url);
    if (!response.ok) throw new Error(`cannot fetch ${path}`);
    const data = new Uint8Array(await response.arrayBuffer());
    const shared = new Uint8Array(new SharedArrayBuffer(data.length));
    shared.set(data);
    files.set(name, shared);
    status.textContent = `Loading ${++done} of ${list.length}`;
  }));
  for (let i = 0; i < localStorage.length; i++) {
    const key = localStorage.key(i);
    if (key.startsWith(prefix)) {
      files.set(key.slice(prefix.length), Uint8Array.from(atob(localStorage.getItem(key)), (c) => c.charCodeAt(0)));
    }
  }
  return files;
}

function storeFile(name, data) {
  if (!data) return localStorage.removeItem(prefix + name);
  let text = "";
  for (let i = 0; i < data.length; i += 0x8000) text += String.fromCharCode(...data.subarray(i, i + 0x8000));
  try {
    localStorage.setItem(prefix + name, btoa(text));
  } catch (e) {
    console.warn("cannot keep " + name, e);
  }
}

// game.wasm.gz, unpacked here unless the server had the browser do it.
async function program() {
  const response = await fetch("game.wasm.gz");
  if (!response.ok) throw new Error("game.wasm.gz: " + response.status);
  const bytes = new Uint8Array(await response.arrayBuffer());
  if (bytes[0] !== 0x1f || bytes[1] !== 0x8b) return bytes;
  return new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip"))).arrayBuffer();
}

async function start() {
  if (!await isolate()) throw new Error("This page needs to be served over https or from localhost.");
  const gpu = await Nine.create(canvas);
  const [module, files, left] = await Promise.all([program().then((b) => WebAssembly.compile(b)), loadFiles(),
    fetch("left.json").then((r) => r.json())]);
  status.textContent = "";
  play.hidden = false;
  await new Promise((go) => play.onclick = go);
  play.hidden = true;

  // Sound may start now that there was a click.
  const sound = new AudioContext();
  await sound.audioWorklet.addModule("audio.js");
  // All of it passes these, a side each, for the mixer's volume.
  const sides = [sound.createGain(), sound.createGain()];
  const split = sound.createChannelSplitter(2), merge = sound.createChannelMerger(2);
  sides.forEach((gain, i) => { split.connect(gain, i); gain.connect(merge, 0, i); });
  merge.connect(sound.destination);
  const memory = new WebAssembly.Memory({ initial: PAGES, maximum: MOST, shared: true });
  const control = new Int32Array(new SharedArrayBuffer(4 * (RING + 4 * EVENTS)));
  const began = Date.now();
  const workers = [];
  let ended = false;

  function run(thread) {
    const worker = new Worker("worker.js");
    workers.push(worker);
    worker.onerror = (e) => { console.error(e.message); status.textContent = e.message; };
    worker.onmessage = ({ data: m }) => {
      if (m.type === "gpu") {
        gpu.run(new Uint32Array(m.words));
      } else if (m.type === "read") {
        gpu.read(m, memory).catch((e) => console.error(e)).then(() => {
          Atomics.add(control, READ, 1);
          Atomics.notify(control, READ);
        });
      } else if (m.type === "decode") {
        decode(m).catch((e) => console.error(e)).then(() => {
          Atomics.add(control, READ, 1);
          Atomics.notify(control, READ);
        });
      } else if (m.type === "present") {
        gpu.present();
        // Let the program go on once this picture is on the screen.
        let told = false;
        const shown = () => {
          if (told) return;
          told = true;
          Atomics.add(control, DONE, 1);
          Atomics.notify(control, DONE);
        };
        requestAnimationFrame(shown);
        setTimeout(shown, 100);
      } else if (m.type === "spawn") {
        run(m.thread);
      } else if (m.type === "audio") {
        const node = new AudioWorkletNode(sound, "voices", { numberOfInputs: 0, outputChannelCount: [2] });
        node.port.postMessage({ memory: memory.buffer, at: m.at, count: m.count });
        node.connect(split);
        window.binlift.mixer = node;
        // How many of the voices have a sound buffer.
        window.binlift.voices = () => {
          const v = new Uint32Array(memory.buffer, m.at, m.count * 11);
          return Array.from({ length: m.count }, (_, i) => v[i * 11 + 1]).filter(Boolean).length;
        };
      } else if (m.type === "volume") {
        sides[0].gain.value = m.left;
        sides[1].gain.value = m.right;
      } else if (m.type === "gamma") {
        gamma(m.ramp);
      } else if (m.type === "cursor") {
        canvas.style.cursor = m.shown ? "" : "none";
      } else if (m.type === "dialog") {
        dialog(m.spec);
      } else if (m.type === "mouse") {
        hold(m.held);
      } else if (m.type === "file") {
        storeFile(m.name, m.data);
      } else if (m.type === "log") {
        console.log(m.text);
      } else if (m.type === "alert") {
        status.textContent = m.text;
      } else if (m.type === "exit" && !ended) {
        ended = true;
        for (const w of workers) w.terminate();
        if (!m.code) status.textContent = "The program has ended. Reload to start again.";
      }
    };
    worker.postMessage({ module, memory, control: control.buffer, files, left, began, thread });
  }
  // A picture file in the program's memory, as pixels of blue, green, red and
  // alpha.
  async function decode({ data, length, to, width, height }) {
    const file = new Blob([new Uint8Array(memory.buffer, data, length).slice()]);
    const picture = await createImageBitmap(file, { premultiplyAlpha: "none", colorSpaceConversion: "none" });
    const context = new OffscreenCanvas(width, height).getContext("2d");
    context.drawImage(picture, 0, 0);
    const pixels = context.getImageData(0, 0, width, height).data;
    const out = new Uint8Array(memory.buffer, to, width * height * 4);
    for (let i = 0; i < out.length; i += 4) {
      out[i] = pixels[i + 2];
      out[i + 1] = pixels[i + 1];
      out[i + 2] = pixels[i];
      out[i + 3] = pixels[i + 3];
    }
  }
  run(null);

  // Events: four words each, in a ring that the program reads.
  // A dialog of the program, over the picture. What is clicked in it goes to the
  // program, which says what it is like after.
  let box = null;
  function dialog(spec) {
    box?.remove();
    box = null;
    if (!spec) return;
    // Pixels of a dialog unit, as Windows has them with its usual font.
    const across = 1.75, down = 1.875;
    const element = (tag, style, words) => {
      const made = document.createElement(tag);
      made.style.cssText = style;
      if (words !== undefined) made.textContent = words;
      return made;
    };
    const click = (id) => () => send(10, id);
    box = element("div", "position:fixed;inset:0;display:flex;align-items:center;justify-content:center;background:#0006;z-index:1");
    const width = spec.width * across, height = spec.height * down;
    const scale = Math.min(1.25, (innerWidth - 16) / width, (innerHeight - 48) / height);
    const frame = element("div", `background:#f0f0f0;color:#111;border-radius:8px;box-shadow:0 8px 32px #0009;overflow:hidden;zoom:${scale};font:12px "Segoe UI",system-ui,sans-serif`);
    const bar = element("div", "display:flex;justify-content:space-between;padding:6px 10px;background:#fff", spec.title);
    const close = element("button", "border:0;background:none;cursor:pointer", "\u2715");
    close.onclick = click(2);
    bar.append(close);
    const body = element("div", `position:relative;width:${width}px;height:${height}px`);
    let first = null;
    for (const c of spec.controls) {
      // `&` marks the letter of a key, and `&&` is one.
      const words = c.text.replace(/&(.)/g, "$1");
      const place = `position:absolute;left:${c.x * across}px;top:${c.y * down}px;width:${c.w * across}px;height:${c.h * down}px;box-sizing:border-box;white-space:pre-line;overflow:hidden;margin:0;`;
      let made;
      if (c.kind === "button" || c.kind === "default") {
        // What has more lines has its name on the first.
        const [name, ...rest] = words.split("\n");
        made = element("button", place + "cursor:pointer;font:inherit;line-height:1.2", name);
        if (rest.length) made.append(element("small", "display:block;color:#555", rest.join("\n")));
        made.onclick = click(c.id);
        if (c.kind === "default") first = made;
      } else if (c.kind === "check" || c.kind === "radio") {
        made = element("label", place + "display:flex;gap:4px;align-items:center;cursor:pointer");
        const mark = element("input", "margin:0;flex:none");
        mark.type = c.kind === "check" ? "checkbox" : "radio";
        mark.checked = c.checked;
        mark.disabled = !c.enabled;
        mark.onclick = click(c.id);
        made.append(mark, element("span", "line-height:1.2", words));
      } else if (c.kind === "group") {
        made = element("fieldset", place + "border:1px solid #ccc;pointer-events:none;padding:0 4px");
        made.append(element("legend", "", words));
      } else if (c.kind === "progress") {
        made = element("progress", place);
      } else {
        made = element("div", place + "line-height:1.2", words);
      }
      made.disabled = !c.enabled;
      body.append(made);
    }
    frame.append(bar, body);
    box.append(frame);
    box.onkeydown = (e) => {
      if (e.key === "Escape") send(10, 2);
      e.stopPropagation();
    };
    box.onkeyup = (e) => e.stopPropagation();
    document.body.append(box);
    (first || body.querySelector("button"))?.focus();
  }
  function send(type, a = 0, b = 0, c = 0) {
    const head = Atomics.load(control, EVENT_HEAD);
    if (head - Atomics.load(control, TAIL) >= EVENTS) return;
    control.set([type, a, b, c], RING + 4 * (head % EVENTS));
    Atomics.store(control, EVENT_HEAD, head + 1);
    Atomics.add(control, CHANGED, 1);
    Atomics.notify(control, CHANGED);
  }
  // The screen's gamma ramp, as a filter over the picture.
  let filter = null;
  function gamma(ramp) {
    // The straight ramp changes nothing, and costs nothing without the filter.
    if (ramp.every((v, i) => Math.abs(v - (i % 256) * 257) < 257)) {
      canvas.style.filter = "";
      return;
    }
    const NS = "http://www.w3.org/2000/svg";
    if (!filter) {
      const svg = document.createElementNS(NS, "svg");
      svg.setAttribute("width", "0");
      svg.setAttribute("height", "0");
      svg.style.position = "absolute";
      filter = svg.appendChild(document.createElementNS(NS, "filter"));
      filter.id = "gamma";
      filter.setAttribute("color-interpolation-filters", "sRGB");
      const each = filter.appendChild(document.createElementNS(NS, "feComponentTransfer"));
      for (const c of ["R", "G", "B"]) each.appendChild(document.createElementNS(NS, "feFunc" + c)).setAttribute("type", "table");
      document.body.appendChild(svg);
    }
    [...filter.firstChild.children].forEach((part, c) => part.setAttribute("tableValues",
      Array.from(ramp.subarray(256 * c, 256 * c + 256), (v) => (v / 65535).toFixed(4)).join(" ")));
    canvas.style.filter = "url(#gamma)";
  }
  // The first gamepad, as buttons and two sticks, when it changes.
  let seen = "0,0,0";
  setInterval(() => {
    const pad = [...(navigator.getGamepads?.() || [])].find((p) => p && p.connected);
    let buttons = 0, sticks = [0, 0];
    if (pad) {
      pad.buttons.slice(0, 16).forEach((b, i) => { if (b.pressed) buttons |= 1 << i; });
      buttons = (buttons | 1 << 31) >>> 0;
      const axis = (i) => Math.round(((pad.axes[i] || 0) + 1) * 32767.5);
      sticks = [0, 2].map((i) => (axis(i) | axis(i + 1) << 16) >>> 0);
    }
    const now = `${buttons},${sticks}`;
    if (now === seen) return;
    seen = now;
    send(9, buttons | 0, sticks[0] | 0, sticks[1] | 0);
  }, 16);
  // The scan codes that keyboards send, with 256 for those of the second set.
  const SCANS = {
    Escape: 1, Minus: 12, Equal: 13, Backspace: 14, Tab: 15, BracketLeft: 26, BracketRight: 27, Enter: 28, ControlLeft: 29,
    Semicolon: 39, Quote: 40, Backquote: 41, ShiftLeft: 42, Backslash: 43, Comma: 51, Period: 52, Slash: 53, ShiftRight: 54,
    NumpadMultiply: 55, AltLeft: 56, Space: 57, CapsLock: 58, NumLock: 325, ScrollLock: 70, Pause: 69, F11: 87, F12: 88,
    Numpad7: 71, Numpad8: 72, Numpad9: 73, NumpadSubtract: 74, Numpad4: 75, Numpad5: 76, Numpad6: 77, NumpadAdd: 78,
    Numpad1: 79, Numpad2: 80, Numpad3: 81, Numpad0: 82, NumpadDecimal: 83, IntlBackslash: 86,
    NumpadEnter: 284, ControlRight: 285, NumpadDivide: 309, PrintScreen: 311, AltRight: 312, Home: 327, ArrowUp: 328,
    PageUp: 329, ArrowLeft: 331, ArrowRight: 333, End: 335, ArrowDown: 336, PageDown: 337, Insert: 338, Delete: 339,
    MetaLeft: 347, MetaRight: 348, ContextMenu: 349,
  };
  "1234567890".split("").forEach((c, i) => SCANS["Digit" + c] = 2 + i);
  ["QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM"].forEach((row, r) => row.split("").forEach((c, i) => SCANS["Key" + c] = [16, 30, 44][r] + i));
  for (let i = 1; i <= 10; i++) SCANS["F" + i] = 58 + i;
  const CHARS = { Enter: 13, Backspace: 8, Escape: 27, Tab: 9 };
  const key = (down) => (e) => {
    const character = e.key.length === 1 ? e.key.charCodeAt(0) : CHARS[e.key] || 0;
    send(down ? 1 : 2, e.keyCode, character < 256 ? character : 0, SCANS[e.code] || 0);
    e.preventDefault();
  };
  addEventListener("keydown", key(true));
  addEventListener("keyup", key(false));
  // Where on the program's screen, which keeps its shape inside the canvas.
  function at(e) {
    // While the page holds the mouse, it is where its movements took it.
    if (document.pointerLockElement === canvas) return [-1, -1];
    const box = canvas.getBoundingClientRect();
    const scale = Math.min(box.width / canvas.width, box.height / canvas.height);
    const clamp = (v, most) => Math.max(0, Math.min(most - 1, Math.round(v)));
    return [clamp((e.clientX - box.left - (box.width - canvas.width * scale) / 2) / scale, canvas.width),
      clamp((e.clientY - box.top - (box.height - canvas.height * scale) / 2) / scale, canvas.height)];
  }
  const buttons = (e) => (e.buttons & 1) | (e.buttons & 2) | (e.buttons & 4) << 2;
  let wanted = false;
  function hold(held) {
    wanted = held;
    if (!held && document.pointerLockElement === canvas) document.exitPointerLock();
  }
  document.addEventListener("pointerlockchange", () => {
    // The browser keeps the Escape that lets go of the mouse to itself.
    if (document.pointerLockElement || !wanted || !document.hasFocus()) return;
    send(1, 27, 27, 1);
    setTimeout(() => send(2, 27, 27, 1), 80);
  });
  // The program looks at the buttons once a picture, so a tap is held for long
  // enough to be seen.
  const pressed = [];
  const press = (e) => {
    pressed[e.button] = performance.now();
    send(4, ...at(e), e.button);
  };
  const release = (e) => {
    const where = at(e), button = e.button;
    setTimeout(() => send(5, ...where, button), Math.max(0, pressed[button] + 80 - performance.now()));
  };
  canvas.addEventListener("pointermove", (e) => {
    if (document.pointerLockElement === canvas) send(8, e.movementX, e.movementY, buttons(e));
    else send(3, ...at(e), buttons(e));
    // Only the first button that goes down and the last that comes up have
    // events of their own: those between are said with a movement.
    if (e.button >= 0) (e.buttons & [1, 4, 2, 8, 16][e.button] ? press : release)(e);
  });
  canvas.addEventListener("pointerdown", (e) => {
    sound.resume();
    if (wanted && e.pointerType === "mouse" && document.pointerLockElement !== canvas) {
      // It fails when asked for right after it was let go of; the next click will do.
      Promise.resolve(canvas.requestPointerLock()).catch(() => {});
    }
    if (document.pointerLockElement !== canvas) canvas.setPointerCapture(e.pointerId);
    press(e);
  });
  canvas.addEventListener("pointerup", release);
  canvas.addEventListener("wheel", (e) => { send(6, (e.deltaY < 0 ? 120 : -120) & 0xffff, ...at(e)); e.preventDefault(); }, { passive: false });
  canvas.addEventListener("contextmenu", (e) => e.preventDefault());
  addEventListener("blur", () => send(7, 0));
  addEventListener("focus", () => send(7, 1));
  // For looking at what happens.
  window.binlift = { gpu, send, sound };
}

start().catch((e) => { console.error(e); status.textContent = String(e.message || e); });
