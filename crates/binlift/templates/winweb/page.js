// The window of a recompiled Windows program: gives it its files, runs its
// threads in workers, draws what they send, plays their sound and passes on
// keys and the mouse.
"use strict";

// The words of the shared control memory; see worker.js.
const CHANGED = 2, DONE = 3, EVENT_HEAD = 5, TAIL = 6, RING = 16, EVENTS = 1024;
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
// program knows them by; and over them what it saved before.
async function loadFiles() {
  const list = await (await fetch("files.json")).json();
  const files = new Map();
  let done = 0;
  await Promise.all(list.map(async ([name, path]) => {
    const response = await fetch("files/" + path.split("/").map(encodeURIComponent).join("/"));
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

async function start() {
  if (!await isolate()) throw new Error("This page needs to be served over https or from localhost.");
  const gpu = await Gpu.create(canvas);
  const [module, files, left] = await Promise.all([WebAssembly.compileStreaming(fetch("game.wasm")), loadFiles(),
    fetch("left.json").then((r) => r.json())]);
  status.textContent = "";
  play.hidden = false;
  await new Promise((go) => play.onclick = go);
  play.hidden = true;

  // Sound may start now that there was a click.
  const sound = new AudioContext();
  await sound.audioWorklet.addModule("audio.js");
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
        node.connect(sound.destination);
        window.binlift.mixer = node;
        // How many of the voices have a sound buffer.
        window.binlift.voices = () => {
          const v = new Uint32Array(memory.buffer, m.at, m.count * 11);
          return Array.from({ length: m.count }, (_, i) => v[i * 11 + 1]).filter(Boolean).length;
        };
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
  run(null);

  // Events: four words each, in a ring that the program reads.
  function send(type, a = 0, b = 0, c = 0) {
    const head = Atomics.load(control, EVENT_HEAD);
    if (head - Atomics.load(control, TAIL) >= EVENTS) return;
    control.set([type, a, b, c], RING + 4 * (head % EVENTS));
    Atomics.store(control, EVENT_HEAD, head + 1);
    Atomics.add(control, CHANGED, 1);
    Atomics.notify(control, CHANGED);
  }
  const CHARS = { Enter: 13, Backspace: 8, Escape: 27, Tab: 9 };
  const key = (down) => (e) => {
    const character = e.key.length === 1 ? e.key.charCodeAt(0) : CHARS[e.key] || 0;
    send(down ? 1 : 2, e.keyCode, character < 256 ? character : 0);
    e.preventDefault();
  };
  addEventListener("keydown", key(true));
  addEventListener("keyup", key(false));
  // Where on the program's screen, which keeps its shape inside the canvas.
  function at(e) {
    const box = canvas.getBoundingClientRect();
    const scale = Math.min(box.width / canvas.width, box.height / canvas.height);
    const clamp = (v, most) => Math.max(0, Math.min(most - 1, Math.round(v)));
    return [clamp((e.clientX - box.left - (box.width - canvas.width * scale) / 2) / scale, canvas.width),
      clamp((e.clientY - box.top - (box.height - canvas.height * scale) / 2) / scale, canvas.height)];
  }
  const buttons = (e) => (e.buttons & 1) | (e.buttons & 2) | (e.buttons & 4) << 2;
  canvas.addEventListener("pointermove", (e) => send(3, ...at(e), buttons(e)));
  // The program looks at the buttons once a picture, so a tap is held for long
  // enough to be seen.
  const pressed = [];
  canvas.addEventListener("pointerdown", (e) => {
    sound.resume();
    canvas.setPointerCapture(e.pointerId);
    pressed[e.button] = performance.now();
    send(4, ...at(e), e.button);
  });
  canvas.addEventListener("pointerup", (e) => {
    const where = at(e), button = e.button;
    setTimeout(() => send(5, ...where, button), Math.max(0, pressed[button] + 80 - performance.now()));
  });
  canvas.addEventListener("wheel", (e) => { send(6, (e.deltaY < 0 ? 120 : -120) & 0xffff, ...at(e)); e.preventDefault(); }, { passive: false });
  canvas.addEventListener("contextmenu", (e) => e.preventDefault());
  addEventListener("blur", () => send(7, 0));
  addEventListener("focus", () => send(7, 1));
  // For looking at what happens.
  window.binlift = { gpu, send, sound };
}

start().catch((e) => { console.error(e); status.textContent = String(e.message || e); });
