// The screen, sound, keys, mouse, touch, gamepads and storage of a browser.
import { run } from "./web.js";

const canvas = document.getElementById("screen");
const status = document.getElementById("status");
const context = canvas.getContext("2d");
const image = context.createImageData(128, 128);

// Keys, by where they are, and the button of each.
const KEYS = {
  ArrowLeft: 0, ArrowRight: 1, ArrowUp: 2, ArrowDown: 3, KeyZ: 4, KeyC: 4, KeyN: 4, KeyX: 5, KeyV: 5, KeyM: 5,
  KeyS: 8, KeyF: 9, KeyE: 10, KeyD: 11, Tab: 12, KeyQ: 13, KeyP: 16, Enter: 16, Escape: 16,
};
const down = new Set();
const tapped = new Set();
const typed = [];
const mouse = { x: 0, y: 0, buttons: 0, wheel: 0 };

let audio, playing = 0;
const wake = () => {
  audio ??= new AudioContext();
  audio.resume();
};

// USB scan codes, which stat(28) asks by, for the keys a page can name.
const SCAN = { Space: 44, Enter: 40, Escape: 41, Backspace: 42, Tab: 43, ArrowRight: 79, ArrowLeft: 80,
  ArrowDown: 81, ArrowUp: 82, ControlLeft: 224, ShiftLeft: 225, AltLeft: 226, ControlRight: 228, ShiftRight: 229 };
for (let i = 0; i < 26; i++) SCAN["Key" + String.fromCharCode(65 + i)] = 4 + i;
for (let i = 1; i <= 10; i++) SCAN["Digit" + (i % 10)] = 29 + i;
const raw = new Set();
let pasted = "", file = new Uint8Array(0), fileAt = 0;
addEventListener("paste", (e) => (pasted = e.clipboardData.getData("text")));
addEventListener("dragover", (e) => e.preventDefault());
addEventListener("drop", async (e) => {
  e.preventDefault();
  const dropped = e.dataTransfer.files[0];
  if (dropped) [file, fileAt] = [new Uint8Array(await dropped.arrayBuffer()), 0];
});

addEventListener("keydown", (e) => {
  wake();
  if (e.code in SCAN) raw.add(SCAN[e.code]);
  if (e.code === "Space") e.preventDefault();
  if (e.code in KEYS) {
    down.add(e.code);
    tapped.add(e.code);
    e.preventDefault();
  }
  if (e.key.length === 1 && e.key.charCodeAt(0) < 128) typed.push(e.key.charCodeAt(0));
  if (e.key === "Backspace") typed.push(8);
  if (e.key === "Enter") typed.push(13);
});
addEventListener("keyup", (e) => {
  down.delete(e.code);
  raw.delete(SCAN[e.code]);
});
addEventListener("blur", () => {
  down.clear();
  raw.clear();
});
const point = (e) => {
  const r = canvas.getBoundingClientRect();
  mouse.x = Math.floor(((e.clientX - r.left) * 128) / r.width);
  mouse.y = Math.floor(((e.clientY - r.top) * 128) / r.height);
  mouse.buttons = e.buttons & 7;
};
for (const type of ["pointermove", "pointerdown", "pointerup"]) {
  canvas.addEventListener(type, (e) => {
    wake();
    point(e);
  });
}
canvas.addEventListener("contextmenu", (e) => e.preventDefault());
canvas.addEventListener("wheel", (e) => {
  mouse.wheel -= Math.sign(e.deltaY);
  e.preventDefault();
}, { passive: false });
// Buttons drawn on the page, for touch screens.
for (const button of document.querySelectorAll("[data-key]")) {
  const code = button.dataset.key;
  button.addEventListener("pointerdown", (e) => {
    wake();
    down.add(code);
    tapped.add(code);
    e.preventDefault();
  });
  for (const type of ["pointerup", "pointercancel", "pointerleave"]) {
    button.addEventListener(type, () => down.delete(code));
  }
}

function gamepad(pad) {
  const b = (i) => (pad.buttons[i]?.pressed ? 1 : 0);
  return (b(14) || pad.axes[0] < -0.5) | (b(15) || pad.axes[0] > 0.5) << 1 | (b(12) || pad.axes[1] < -0.5) << 2 |
    (b(13) || pad.axes[1] > 0.5) << 3 | (b(0) || b(3)) << 4 | (b(1) || b(2)) << 5 | b(9) << 16;
}

let due = 0;
const host = {
  wait(fps) {
    const now = performance.now();
    due += 1000 / fps;
    if (due < now - 100) due = now;
    return new Promise((done) => setTimeout(done, Math.max(0, due - now)));
  },
  present(pixels) {
    for (let i = 0; i < pixels.length; i++) {
      const c = pixels[i];
      image.data.set([c >> 16 & 255, c >> 8 & 255, c & 255, 255], i * 4);
    }
    context.putImageData(image, 0, 0);
  },
  audio(samples) {
    if (!audio || audio.state !== "running") return;
    const buffer = audio.createBuffer(1, samples.length, 22050);
    const into = buffer.getChannelData(0);
    for (let i = 0; i < samples.length; i++) into[i] = samples[i] / 32768;
    const source = audio.createBufferSource();
    source.buffer = buffer;
    source.connect(audio.destination);
    playing = Math.max(playing, audio.currentTime + 0.03);
    if (playing - audio.currentTime < 0.2) {
      source.start(playing);
      playing += buffer.duration;
    }
  },
  input(type) {
    while (typed.length) type(typed.shift());
    let held = 0;
    // A key that went down and up between two frames still counts.
    for (const code of [...down, ...tapped]) held |= 1 << KEYS[code];
    tapped.clear();
    const pads = [...(navigator.getGamepads?.() ?? [])].filter(Boolean);
    if (pads[0]) held |= gamepad(pads[0]);
    if (pads[1]) {
      const second = gamepad(pads[1]);
      held |= (second & 0x3f) << 8 | (second & 0x10000);
    }
    const wheel = mouse.wheel;
    mouse.wheel = 0;
    return { held, x: mouse.x, y: mouse.y, buttons: mouse.buttons, wheel, keys: [...raw] };
  },
  read(name) {
    const saved = localStorage.getItem("p8:" + location.pathname + name);
    return saved && Uint8Array.from(atob(saved), (c) => c.charCodeAt(0));
  },
  write(name, data) {
    localStorage.setItem("p8:" + location.pathname + name, btoa(String.fromCharCode(...data)));
  },
  print: (line) => console.log(line),
  clipboard: () => pasted,
  copy: (s) => navigator.clipboard?.writeText(s).catch(() => {}),
  dropped: () => fileAt < file.length,
  take(size) {
    const part = file.subarray(fileAt, fileAt + size);
    fileAt += part.length;
    return part;
  },
};

async function main() {
  if (typeof WebAssembly.Suspending !== "function") {
    status.textContent = "This browser cannot run the program: it lacks WebAssembly suspension (JSPI).";
    return;
  }
  const module = await WebAssembly.compile(await (await fetch("cart.wasm")).arrayBuffer());
  await run(module, host);
  status.textContent = "The cart has ended.";
}
main().catch((e) => {
  status.textContent = e.message;
  console.error(e);
});
