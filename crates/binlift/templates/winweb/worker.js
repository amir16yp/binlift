// Runs one thread of the recompiled program, on memory that all of them share.
// It does not return to the event loop while it does, so it only ever posts.
"use strict";

// The words of the shared control memory.
const NEXT = 0, SERVING = 1, CHANGED = 2, DONE = 3, SENT = 4, HEAD = 5, TAIL = 6, READ = 7, RING = 16, EVENTS = 1024;

onmessage = ({ data: { module, memory, control, files, left, began, thread } }) => {
  // Files of the program's folder that the build did not take.
  const behind = new Set(left);
  const words = new Int32Array(control);
  const utf8 = new TextDecoder(), encoder = new TextEncoder();
  const bytes = (at, length) => new Uint8Array(memory.buffer, at >>> 0, length >>> 0);
  const text = (at, length) => utf8.decode(bytes(at, length).slice());
  // The first thread of the program is number 4.
  const id = thread ? thread.id : 4;

  // One thread at a time runs, in the order in which they asked.
  function lock() {
    const ticket = Atomics.add(words, NEXT, 1);
    for (let serving; (serving = Atomics.load(words, SERVING)) !== ticket;) Atomics.wait(words, SERVING, serving, 50);
    return id;
  }
  function unlock() {
    Atomics.add(words, SERVING, 1);
    Atomics.notify(words, SERVING);
  }
  function signal() {
    Atomics.add(words, CHANGED, 1);
    Atomics.notify(words, CHANGED);
  }
  // Of a large file only pieces are fetched, the newest of which are kept.
  const PIECE = 1 << 20, KEPT = 64, pieces = new Map();
  function piece(file, n) {
    const url = file.url + "/" + String(n).padStart(5, "0");
    let data = pieces.get(url);
    if (data) {
      pieces.delete(url);
    } else {
      const request = new XMLHttpRequest();
      request.open("GET", url, false);
      request.responseType = "arraybuffer";
      request.send();
      if (request.status !== 200) throw new Error(`cannot fetch ${url}`);
      data = new Uint8Array(request.response);
      if (pieces.size >= KEPT) pieces.delete(pieces.keys().next().value);
    }
    pieces.set(url, data);
    return data;
  }
  const list = () => encoder.encode([...files.keys()].join("\n"));

  // GDI's text is drawn by the page's fonts, on a canvas of this worker.
  let pad;
  function drawing(css) {
    if (!pad) pad = new OffscreenCanvas(256, 256).getContext("2d", { willReadFrequently: true });
    pad.font = css;
    pad.textBaseline = "alphabetic";
    pad.fillStyle = "#fff";
    return pad;
  }
  // The size a CSS font asks for, for where there is no canvas.
  const sizeOf = (css) => +(/([0-9.]+)px/.exec(css) || [0, 14])[1];

  const env = {
    memory,
    blw_font: (at, length, to) => {
      const css = text(at, length), size = sizeOf(css);
      let m = [Math.round(size * 0.9), Math.round(size * 0.25), Math.round(size * 0.5), size];
      if (typeof OffscreenCanvas !== "undefined") {
        const c = drawing(css), x = c.measureText("x");
        m = [x.fontBoundingBoxAscent ?? size * 0.9, x.fontBoundingBoxDescent ?? size * 0.25, x.width, c.measureText("W").width].map(Math.round);
      }
      new Int32Array(memory.buffer, to >>> 0, 4).set(m);
    },
    blw_glyph: (at, length, code, head, to, capacity) => {
      const css = text(at, length), size = sizeOf(css), c_ = String.fromCodePoint(code);
      const out = new Int32Array(memory.buffer, head >>> 0, 5);
      if (typeof OffscreenCanvas === "undefined") {
        // A box for each character but the space.
        const advance = Math.round(size * 0.5), width = code === 32 ? 0 : advance - 2, height = code === 32 ? 0 : Math.round(size * 0.7);
        out.set([advance, 1, height, width, height]);
        new Uint8Array(memory.buffer, to >>> 0, width * height).fill(255);
        return;
      }
      let c = drawing(css);
      const m = c.measureText(c_);
      const left = Math.floor(-m.actualBoundingBoxLeft), top = Math.ceil(m.actualBoundingBoxAscent);
      let width = Math.min(256, Math.max(0, Math.ceil(m.actualBoundingBoxRight) - left));
      let height = Math.min(256, Math.max(0, top + Math.ceil(m.actualBoundingBoxDescent)));
      if (width * height === 0 || width * height > capacity) width = height = 0;
      out.set([Math.round(m.width), left, top, width, height]);
      if (!width) return;
      c.clearRect(0, 0, 256, 256);
      c.fillText(c_, -left, top);
      const pixels = c.getImageData(0, 0, width, height).data;
      const coverage = new Uint8Array(memory.buffer, to >>> 0, width * height);
      for (let i = 0; i < coverage.length; i++) coverage[i] = pixels[4 * i + 3];
    },
    blw_lock: lock,
    blw_unlock: unlock,
    blw_wait: (milliseconds) => {
      const seen = Atomics.load(words, CHANGED);
      unlock();
      Atomics.wait(words, CHANGED, seen, milliseconds < 0 ? 100 : Math.min(milliseconds, 100));
      return lock();
    },
    blw_signal: signal,
    blw_now: () => Date.now() - began,
    blw_time: () => Date.now() / 1000,
    blw_zone: () => -new Date().getTimezoneOffset(),
    blw_log: (at, length) => postMessage({ type: "log", text: text(at, length) }),
    blw_alert: (at, length) => postMessage({ type: "alert", text: text(at, length) }),
    blw_exit: (code) => {
      postMessage({ type: "exit", code });
      throw "exit";
    },
    // The same, but only for this thread.
    blw_halt: () => {
      throw "exit";
    },
    blw_spawn: (thread, top) => postMessage({ type: "spawn", thread: { id: thread, top } }),
    blw_event: (to) => {
      const tail = Atomics.load(words, TAIL);
      if (tail === Atomics.load(words, HEAD)) return 0;
      const from = RING + 4 * (tail % EVENTS);
      new Int32Array(memory.buffer, to >>> 0, 4).set(words.subarray(from, from + 4));
      Atomics.store(words, TAIL, tail + 1);
      return 1;
    },
    blw_file_size: (at, length) => {
      const name = text(at, length);
      const file = files.get(name);
      if (file) return file.length;
      if (behind.delete(name)) console.warn(`binlift: the program wants ${name}, which is in its folder but was not bundled: build again with --include ${name}`);
      return -1;
    },
    blw_file_read: (at, length, from, to, count) => {
      const file = files.get(text(at, length)), out = bytes(to, count);
      if (!file.url) return out.set(file.subarray(from, from + out.length));
      for (let done = 0; done < out.length;) {
        const where = from + done, within = where % PIECE;
        const part = piece(file, Math.floor(where / PIECE)).subarray(within, within + out.length - done);
        if (!part.length) throw new Error(`${file.url} is shorter than it should be`);
        out.set(part, done);
        done += part.length;
      }
    },
    blw_mouse: (held) => postMessage({ type: "mouse", held: !!held }),
    blw_cursor: (shown) => postMessage({ type: "cursor", shown: !!shown }),
    blw_dialog: (at, length) => postMessage({ type: "dialog", spec: length ? JSON.parse(text(at, length)) : null }),
    blw_file_save: (at, length, data, size) => {
      const name = text(at, length);
      const now = size < 0 ? null : bytes(data, size).slice();
      if (now) files.set(name, now);
      else files.delete(name);
      postMessage({ type: "file", name, data: now });
    },
    blw_file_list: (to, capacity) => {
      const all = list();
      if (all.length <= capacity >>> 0) bytes(to, all.length).set(all);
      return all.length;
    },
    blw_gpu: (at, count) => {
      const copy = new Uint32Array(memory.buffer, at >>> 0, count >>> 0).slice();
      postMessage({ type: "gpu", words: copy.buffer }, [copy.buffer]);
    },
    // Only the thread that has the lock reads, so the answer is its own.
    blw_gpu_read: (id, part, x, y, width, height, format, to, pitch) => {
      const before = Atomics.load(words, READ);
      postMessage({ type: "read", id: id >>> 0, part, x, y, width, height, format, to: to >>> 0, pitch });
      while (Atomics.load(words, READ) === before) Atomics.wait(words, READ, before, 100);
    },
    // As the reading of the graphics card: the page does it, and says when.
    blw_decode: (data, length, to, width, height) => {
      const before = Atomics.load(words, READ);
      postMessage({ type: "decode", data: data >>> 0, length, to: to >>> 0, width, height });
      while (Atomics.load(words, READ) === before) Atomics.wait(words, READ, before, 100);
    },
    blw_present: () => {
      postMessage({ type: "present" });
      const sent = Atomics.add(words, SENT, 1) + 1;
      // No more than two pictures ahead of the screen.
      for (let done; (done = Atomics.load(words, DONE)) < sent - 1;) Atomics.wait(words, DONE, done, 100);
    },
    blw_audio: (at, count) => postMessage({ type: "audio", at: at >>> 0, count: count >>> 0 }),
    blw_volume: (left, right) => postMessage({ type: "volume", left, right }),
    blw_gamma: (at) => postMessage({ type: "gamma", ramp: new Uint16Array(memory.buffer, at >>> 0, 768).slice() }),
  };

  try {
    const instance = new WebAssembly.Instance(module, { env });
    if (thread) {
      instance.exports.__stack_pointer.value = thread.top;
      instance.exports.bl_thread_main(thread.id);
    } else {
      instance.exports.main(0, 0);
    }
  } catch (e) {
    if (e !== "exit") {
      const message = `${e.message || e}`;
      console.error(e.stack || message);
      postMessage({ type: "alert", text: message });
      postMessage({ type: "exit", code: 70 });
    }
  }
};
