// Runs one thread of the recompiled program, on memory that all of them share.
// It does not return to the event loop while it does, so it only ever posts.
"use strict";

// The words of the shared control memory.
const NEXT = 0, SERVING = 1, CHANGED = 2, DONE = 3, SENT = 4, HEAD = 5, TAIL = 6, RING = 16, EVENTS = 1024;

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
  const list = () => encoder.encode([...files.keys()].join("\n"));

  const env = {
    memory,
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
    blw_file_read: (at, length, to) => {
      const file = files.get(text(at, length));
      bytes(to, file.length).set(file);
    },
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
    blw_present: () => {
      postMessage({ type: "present" });
      const sent = Atomics.add(words, SENT, 1) + 1;
      // No more than two pictures ahead of the screen.
      for (let done; (done = Atomics.load(words, DONE)) < sent - 1;) Atomics.wait(words, DONE, done, 100);
    },
    blw_audio: (at, count) => postMessage({ type: "audio", at: at >>> 0, count: count >>> 0 }),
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
