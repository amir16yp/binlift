// Shared memory, which the input and the frame pacing need, is only given to
// pages served with these two headers. This adds them, so that any static web
// server will do.
self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));
self.addEventListener("fetch", (e) => {
  if (e.request.cache === "only-if-cached" && e.request.mode !== "same-origin") return;
  // Ask the server each time, so that a new build is not mixed with an old one.
  e.respondWith(fetch(e.request, { cache: "no-cache" }).then((r) => {
    if (r.status === 0) return r;
    const headers = new Headers(r.headers);
    headers.set("Cross-Origin-Opener-Policy", "same-origin");
    headers.set("Cross-Origin-Embedder-Policy", "require-corp");
    return new Response(r.body, { status: r.status, statusText: r.statusText, headers });
  }));
});
