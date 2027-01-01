// Runs a cart built for the browser, with a page that only counts.
import fs from "node:fs";

const dir = process.argv[2];
const source = encodeURIComponent(fs.readFileSync(dir + "/web.js", "utf8"));
const { run } = await import("data:text/javascript," + source);
const files = new Map();
const typed = [..."ok"];
let frames = 0;
await run(await WebAssembly.compile(fs.readFileSync(dir + "/cart.wasm")), {
  wait: async () => {
    if (++frames >= 100) process.exit(0);
  },
  present() {},
  audio() {},
  input(type) {
    while (typed.length) type(typed.shift().charCodeAt(0));
    return { held: 0, x: 20, y: 30, buttons: 1, wheel: 0 };
  },
  read: (name) => files.get(name),
  write: (name, data) => files.set(name, data),
  print: (line) => console.log(line),
});
