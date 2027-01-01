// The page's side of a lifted cart; host_web.c is the other half. The program's
// own loop runs as it is: WebAssembly's suspension (JSPI) puts it aside until
// the next frame, and holds each coroutine on a stack of its own.

// Run `module` until it quits. `host` gives the screen, sound, input and files.
export async function run(module, host) {
  let boot = null;
  for (;;) {
    try {
      await start(module, host, boot);
      return;
    } catch (e) {
      // Another cart, or this one again, is a new instance.
      if (e && e.restart) boot = e.restart;
      else if (e && e.quit) return;
      else throw e;
    }
  }
}

async function start(module, host, boot) {
  let wasm;
  const coroutines = new Map();
  const bytes = (at, n) => new Uint8Array(wasm.memory.buffer, at, n);
  const text = (at, n) => new TextDecoder("latin1").decode(bytes(at, n));
  // The C stack pointer is one global for all, so each suspension keeps it.
  const keeping = async (promise) => {
    const stack = wasm.__stack_pointer.value;
    try {
      return await promise;
    } finally {
      wasm.__stack_pointer.value = stack;
    }
  };
  // Wait until a coroutine yields or ends.
  const turn = (co, go) => keeping(new Promise((done, failed) => {
    co.done = done;
    co.failed = failed;
    go();
  }));
  const env = {
    co_resume: new WebAssembly.Suspending((id, top) => {
      let co = coroutines.get(id);
      if (co && co.wake) return turn(co, co.wake);
      co = {};
      coroutines.set(id, co);
      return turn(co, () => {
        wasm.__stack_pointer.value = top;
        entry(id).then(() => {
          coroutines.delete(id);
          co.done();
        }, (e) => co.failed(e));
      });
    }),
    co_yield: new WebAssembly.Suspending((id) => {
      const co = coroutines.get(id);
      const woken = keeping(new Promise((wake) => (co.wake = wake)));
      co.done();
      return woken;
    }),
    wait: new WebAssembly.Suspending((fps) => keeping(host.wait(fps))),
    present: (at) => host.present(new Uint32Array(wasm.memory.buffer, at, 128 * 128)),
    audio: (at, n) => host.audio(new Int16Array(wasm.memory.buffer, at, n)),
    input: (at) => {
      const i = host.input((c) => wasm.p8_type_key(c));
      const into = new Int32Array(wasm.memory.buffer, at, 13);
      into.fill(0);
      into.set([i.held, i.x, i.y, i.buttons, i.wheel]);
      for (const k of i.keys ?? []) into[5 + (k >> 5)] |= 1 << (k & 31);
    },
    read: (name, length, into, size) => {
      const data = host.read(text(name, length));
      if (!data) return 0;
      bytes(into, size).set(data.subarray(0, size));
      return Math.min(size, data.length);
    },
    write: (name, length, from, size) => host.write(text(name, length), bytes(from, size).slice()),
    boot: (into, size) => {
      if (!boot) return 0;
      bytes(into, size).set(boot);
      return 1;
    },
    restart: (from, size) => {
      throw { restart: bytes(from, size).slice() };
    },
    quit: () => {
      throw { quit: true };
    },
    fail: (at, n) => {
      throw new Error("runtime error: " + text(at, n));
    },
    print: (at, n) => host.print(text(at, n)),
    clipboard: (into, size) => {
      const s = host.clipboard?.() ?? "";
      const n = Math.min(s.length, size);
      for (let i = 0; i < n; i++) bytes(into, n)[i] = s.charCodeAt(i) & 255;
      return n;
    },
    copy: (at, n) => host.copy?.(text(at, n)),
    dropped: () => (host.dropped?.() ? 1 : 0),
    take: (into, size) => {
      const data = host.take?.(size) ?? new Uint8Array(0);
      bytes(into, data.length).set(data);
      return data.length;
    },
  };
  const math = { sin: Math.sin, cos: Math.cos, pow: Math.pow, atan2: Math.atan2 };
  wasm = (await WebAssembly.instantiate(module, { env, math })).exports;
  const entry = WebAssembly.promising(wasm.p8_co_entry);
  await WebAssembly.promising(wasm.p8_start)();
}
