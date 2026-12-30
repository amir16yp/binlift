// Runs the recompiled program. It never returns from its main loop, so this
// worker hears nothing after it has started: input, pausing and quitting come
// through shared memory, and everything else is posted to the page.
"use strict";

// The words of the shared memory, after the buttons of the four players.
const QUIT = 4, PAUSED = 5, SLEEP = 6;
// The mouse, for programs that have one. page.js says what is in them.
const POINTER_X = 8, POINTER_Y = 9, POINTER_BUTTONS = 10, POINTER_CLICKED = 11;

// game.wasm.gz, unpacked here unless the server had the browser do it.
async function program() {
  const response = await fetch("game.wasm.gz");
  if (!response.ok) throw new Error("game.wasm.gz: " + response.status);
  const bytes = new Uint8Array(await response.arrayBuffer());
  if (bytes[0] !== 0x1f || bytes[1] !== 0x8b) return bytes;
  return new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip"))).arrayBuffer();
}

onmessage = async ({ data: { control, args, files } }) => {
  const shared = new Int32Array(control);
  const stored = new Map(files);
  const utf8 = new TextDecoder();
  let memory, period = 1000 / 60, due = performance.now();

  const bytes = (at, len) => new Uint8Array(memory.buffer, at >>> 0, len >>> 0);
  const text = (at, len) => utf8.decode(bytes(at, len).slice());
  const options = new TextEncoder().encode(args.map((a) => a + "\0").join(""));
  // Copies if it fits, and returns the size either way.
  const give = (source, to, capacity) => {
    if (source.length <= capacity >>> 0) bytes(to, source.length).set(source);
    return source.length;
  };

  const env = {
    blweb_log: (at, len) => postMessage({ type: "log", text: text(at, len) }),
    blweb_arguments: (to, capacity) => give(options, to, capacity),
    blweb_open: (fps, at, len) => {
      period = 1000 / fps;
      due = performance.now();
      postMessage({ type: "open", bindings: text(at, len) });
    },
    blweb_present: (pixels, width, height, held) => {
      const source = new Uint32Array(memory.buffer, pixels >>> 0, width * height);
      const picture = new Uint32Array(width * height);
      // 0x00RRGGBB to the bytes R, G, B, A.
      for (let i = 0; i < picture.length; i++) {
        const p = source[i];
        picture[i] = 0xff000000 | (p & 0xff) << 16 | p & 0xff00 | p >>> 16 & 0xff;
      }
      postMessage({ type: "frame", width, height, picture: picture.buffer }, [picture.buffer]);

      due += period;
      const wait = due - performance.now();
      if (wait > 0) Atomics.wait(shared, SLEEP, 0, wait);
      // Do not hurry to catch up after a long stall.
      else if (wait < -100) due = performance.now();
      while (Atomics.load(shared, PAUSED) && !Atomics.load(shared, QUIT)) {
        Atomics.wait(shared, PAUSED, 1, 100);
        due = performance.now();
      }

      const players = new Uint32Array(memory.buffer, held >>> 0, 4);
      for (let n = 0; n < 4; n++) players[n] = Atomics.load(shared, n);
      return Atomics.load(shared, QUIT) ? 0 : 1;
    },
    blweb_use_pointer: () => postMessage({ type: "pointer" }),
    blweb_pointer: (to) => {
      const at = new Float32Array(memory.buffer, to >>> 0, 2);
      at[0] = Atomics.load(shared, POINTER_X) / 65536;
      at[1] = Atomics.load(shared, POINTER_Y) / 65536;
      return Atomics.load(shared, POINTER_BUTTONS) | Atomics.exchange(shared, POINTER_CLICKED, 0);
    },
    blweb_audio: (at, count) => {
      const samples = new Int16Array(memory.buffer, at >>> 0, count * 2).slice();
      postMessage({ type: "audio", samples: samples.buffer }, [samples.buffer]);
    },
    blweb_time: () => Date.now() / 1000,
    blweb_read: (at, len, to, capacity) => {
      const file = stored.get(text(at, len));
      return file ? give(file, to, capacity) : -1;
    },
    blweb_write: (at, len, data, size) => {
      const name = text(at, len);
      const now = bytes(data, size).slice();
      const before = stored.get(name);
      if (before && before.length === now.length && before.every((b, i) => b === now[i])) return;
      stored.set(name, now);
      postMessage({ type: "file", name, data: now });
    },
  };

  try {
    const { instance } = await WebAssembly.instantiate(await program(), { env });
    memory = instance.exports.memory;
    const main = instance.exports.__main_argc_argv || instance.exports.main;
    postMessage({ type: "exit", code: main(0, 0) });
  } catch (e) {
    postMessage({ type: "log", text: String(e && e.stack || e) });
    postMessage({ type: "exit", code: 1 });
  }
};
