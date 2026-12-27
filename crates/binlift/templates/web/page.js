// The window of a recompiled program: shows its pictures, plays its sound,
// collects keys and gamepads, and keeps its saved data.
//
// Options go in the address, as in index.html?args=--verbose%20--mute
"use strict";

const RATE = 48000;
const QUIT = 4, PAUSED = 5;
// The order of the buttons in the runtime, and of gamepad buttons in browsers.
const PADS = ["South", "East", "West", "North", "LeftShoulder", "RightShoulder", "LeftTrigger",
  "RightTrigger", "Select", "Start", "LeftStick", "RightStick", "Up", "Down", "Left", "Right"];
const AXES = { LeftStickLeft: [0, -1], LeftStickRight: [0, 1], LeftStickUp: [1, -1], LeftStickDown: [1, 1],
  RightStickLeft: [2, -1], RightStickRight: [2, 1], RightStickUp: [3, -1], RightStickDown: [3, 1] };

const canvas = document.querySelector("canvas");
const context = canvas.getContext("2d");
const status = document.getElementById("status");
const prefix = `binlift:${document.body.dataset.name}:`;

// The name a browser gives a key that settings.json calls `name`.
function code(name) {
  if (/^[A-Z]$/.test(name)) return "Key" + name;
  if (/^[0-9]$/.test(name)) return "Digit" + name;
  if (/^(Up|Down|Left|Right)$/.test(name)) return "Arrow" + name;
  const side = /^(Left|Right)(Shift|Ctrl|Alt)$/.exec(name);
  if (side) return (side[2] === "Ctrl" ? "Control" : side[2]) + side[1];
  return name.replace(/^NumPad/, "Numpad");
}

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

function loadFiles() {
  const files = [];
  for (let i = 0; i < localStorage.length; i++) {
    const key = localStorage.key(i);
    if (key.startsWith(prefix)) {
      const data = Uint8Array.from(atob(localStorage.getItem(key)), (c) => c.charCodeAt(0));
      files.push([key.slice(prefix.length), data]);
    }
  }
  return files;
}

function storeFile(name, data) {
  let text = "";
  for (let i = 0; i < data.length; i += 0x8000) text += String.fromCharCode(...data.subarray(i, i + 0x8000));
  try {
    localStorage.setItem(prefix + name, btoa(text));
  } catch (e) {
    console.warn("cannot keep " + name, e);
  }
}

async function start() {
  if (!await isolate()) {
    status.textContent = "This page needs to be served over https or from localhost.";
    return;
  }
  const shared = new Int32Array(new SharedArrayBuffer(8 * 4));
  const keys = new Set();
  let bindings = [], sound = null, next = 0, running = true;

  const hint = "Click or press a key for sound · Escape quits";
  function wake() {
    if (!sound) {
      sound = new AudioContext({ sampleRate: RATE });
      sound.onstatechange = () => { if (running) status.textContent = sound.state === "running" ? "" : hint; };
    }
    sound.resume();
  }

  function poll() {
    const pads = [...navigator.getGamepads()].filter((p) => p && p.connected);
    const held = [0, 0, 0, 0];
    const players = bindings.reduce((n, b) => Math.max(n, b.player + 1), 1);
    for (const b of bindings) {
      let down = b.keys.some((k) => keys.has(k));
      pads.forEach((pad, n) => {
        if (n % players !== b.player) return;
        down ||= b.pad.some((name) => {
          const axis = AXES[name];
          if (axis) return (pad.axes[axis[0]] || 0) * axis[1] > 0.5;
          return pad.buttons[PADS.indexOf(name)]?.pressed;
        });
      });
      if (down) held[b.player] |= 1 << b.button;
    }
    held.forEach((bits, n) => Atomics.store(shared, n, bits));
  }

  function set(word, value) {
    Atomics.store(shared, word, value);
    Atomics.notify(shared, word);
  }

  addEventListener("keydown", (e) => {
    wake();
    if (e.code === "Escape") set(QUIT, 1);
    if (bindings.some((b) => b.keys.includes(e.code))) e.preventDefault();
    keys.add(e.code);
    poll();
  });
  addEventListener("keyup", (e) => { keys.delete(e.code); poll(); });
  addEventListener("blur", () => { keys.clear(); poll(); });
  addEventListener("pointerdown", wake);
  document.addEventListener("visibilitychange", () => set(PAUSED, document.hidden ? 1 : 0));
  (function frame() {
    poll();
    if (running) requestAnimationFrame(frame);
  })();
  set(PAUSED, document.hidden ? 1 : 0);

  const worker = new Worker("worker.js");
  worker.onmessage = ({ data: m }) => {
    if (m.type === "frame") {
      if (canvas.width !== m.width || canvas.height !== m.height) {
        canvas.width = m.width;
        canvas.height = m.height;
      }
      context.putImageData(new ImageData(new Uint8ClampedArray(m.picture), m.width, m.height), 0, 0);
    } else if (m.type === "audio") {
      if (!sound || sound.state !== "running") return;
      const samples = new Int16Array(m.samples);
      const count = samples.length / 2;
      // Drop sound rather than fall ever further behind the picture.
      if (!count || next > sound.currentTime + 0.15) return;
      const buffer = sound.createBuffer(2, count, RATE);
      for (let side = 0; side < 2; side++) {
        const to = buffer.getChannelData(side);
        for (let i = 0; i < count; i++) to[i] = samples[i * 2 + side] / 32768;
      }
      const source = sound.createBufferSource();
      source.buffer = buffer;
      source.connect(sound.destination);
      next = Math.max(next, sound.currentTime + 0.03);
      source.start(next);
      next += count / RATE;
    } else if (m.type === "open") {
      bindings = m.bindings.split("\n").filter(Boolean).map((line) => {
        const [player, button, names, pad] = line.split("\t");
        return { player: +player, button: +button, keys: names.split(",").filter(Boolean).map(code),
          pad: pad.split(",").filter(Boolean) };
      });
      status.textContent = sound?.state === "running" ? "" : hint;
    } else if (m.type === "file") {
      storeFile(m.name, m.data);
    } else if (m.type === "log") {
      console.log(m.text);
      status.textContent = m.text;
    } else if (m.type === "exit") {
      running = false;
      if (!m.code) status.textContent = "The program has ended. Reload to start again.";
    }
  };
  const args = (new URLSearchParams(location.search).get("args") || "").split(" ").filter(Boolean);
  worker.postMessage({ control: shared.buffer, args, files: loadFiles() });
}

start().catch((e) => { console.error(e); status.textContent = String(e); });
