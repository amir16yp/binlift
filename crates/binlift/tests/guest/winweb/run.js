// Runs a program that was built for the browser without one: its threads on
// Node's workers with the page's own worker.js, but nothing is drawn or heard.
// Usage: node run.js <build> <where to put the files it writes>
"use strict";
const fs = require("fs"), path = require("path"), vm = require("vm");
const { Worker, isMainThread, parentPort, workerData } = require("worker_threads");
const [, , build, out] = process.argv;
// The words of the control memory; see worker.js.
const DONE = 3, HEAD = 5, READ = 7, RING = 16, EVENTS = 1024;

if (!isMainThread) {
  // What a worker has in a browser.
  globalThis.onmessage = null;
  globalThis.postMessage = (message, transfer) => parentPort.postMessage(message, transfer);
  globalThis.XMLHttpRequest = class {
    open(_, url) { this.url = url; }
    send() {
      this.status = 200;
      this.response = new Uint8Array(fs.readFileSync(this.url)).buffer;
    }
  };
  vm.runInThisContext(fs.readFileSync(path.join(workerData.build, "worker.js"), "utf8"));
  globalThis.onmessage({ data: workerData.data });
} else {
  const read = (name) => fs.readFileSync(path.join(build, name));
  const files = new Map(JSON.parse(read("files.json")).map(([name, file, length]) => {
    const at = path.join(build, "files", file);
    return [name, length === undefined ? new Uint8Array(fs.readFileSync(at)) : { url: at, length }];
  }));
  const left = JSON.parse(read("left.json"));
  const module = new WebAssembly.Module(require("zlib").gunzipSync(read("game.wasm.gz")));
  const memory = new WebAssembly.Memory({ initial: 9216, maximum: 16384, shared: true });
  const control = new Int32Array(new SharedArrayBuffer(4 * (RING + 4 * EVENTS)));
  const began = Date.now();

  // The shaders of version 9 are translated, to see that all can be.
  const { parse9, vertex9, pixel9 } = vm.runInThisContext(read("gpu.js").toString() + read("shader9.js") + "\n;({ parse9, vertex9, pixel9 });");
  let shaders = 0;
  function commands(words) {
    for (let i = 0; i < words.length; i += 2 + words[i + 1]) {
      if (words[i] !== 42) continue;
      const shader = parse9(words.slice(i + 3, i + 2 + words[i + 1]));
      if (shader.pixel) pixel9(shader, () => ({}), new Map());
      else vertex9(shader, () => undefined, () => ({}), new Map());
      shaders++;
    }
  }
  function count(word) {
    Atomics.add(control, word, 1);
    Atomics.notify(control, word);
  }
  function send(...events) {
    for (const event of events) {
      const head = Atomics.load(control, HEAD);
      control.set(event, RING + 4 * head);
      Atomics.store(control, HEAD, head + 1);
    }
  }
  function run(thread) {
    const data = { module, memory, control: control.buffer, files, left, began, thread };
    const worker = new Worker(__filename, { workerData: { build, data } });
    worker.on("error", (e) => { console.error(e); process.exit(1); });
    worker.on("message", (m) => {
      if (m.type === "log" || m.type === "alert") console.log(m.text);
      else if (m.type === "spawn") run(m.thread);
      else if (m.type === "gpu") commands(new Uint32Array(m.words));
      else if (m.type === "read" || m.type === "decode") count(READ);
      else if (m.type === "present") count(DONE);
      else if (m.type === "file" && m.data) fs.writeFileSync(path.join(out, m.name), m.data);
      else if (m.type === "exit") {
        console.log(`shaders: ${shaders}`);
        process.exit(m.code);
      } else if (m.type === "mouse" && m.held) {
        // Two places, a movement, the wheel, A, the right alt, and the button
        // that the program waits for.
        send([3, 10, 10, 0], [3, 15, 12, 0], [8, -3, 4, 0], [6, 120, -1, -1], [1, 65, 97, 30], [1, 18, 0, 312], [4, -1, -1, 0]);
      }
    });
  }
  run(null);
}
