// keyAmar Offline Service Worker
// Caches ONLY local same-origin widget assets and the WASM binary.
// Zero third-party origins, zero background sync, zero analytics.

const CACHE_NAME = "keymy-offline-v11";
const LOCAL_ASSETS = [
  "./",
  "./icon.png",
  "./favicon.ico",
  "./app.js",
  "./keymy-widget.js",
  "./keymy-widget.css",
  "./fonts/NotoSansBengali-Regular.ttf",
  "./fonts/NotoSansBengali-Bold.ttf",
  "./fonts/NotoSerifBengali-Regular.ttf",
  "./pkg/keymy_web.js",
  "./pkg/keymy_web_bg.wasm"
];

self.addEventListener("install", (event) => {
  event.waitUntil(
    caches.open(CACHE_NAME).then((cache) => cache.addAll(LOCAL_ASSETS))
  );
  self.skipWaiting();
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(keys.filter((k) => k !== CACHE_NAME).map((k) => caches.delete(k)))
    )
  );
  self.clients.claim();
});

self.addEventListener("fetch", (event) => {
  const url = new URL(event.request.url);
  if (url.origin !== self.location.origin) {
    return;
  }
  if (event.request.mode === "navigate" || url.pathname.endsWith(".js") || url.pathname.endsWith(".css")) {
    event.respondWith(
      fetch(event.request)
        .then((res) => {
          if (res.ok && event.request.method === "GET") {
            const copy = res.clone();
            caches.open(CACHE_NAME).then((cache) => cache.put(event.request, copy));
          }
          return res;
        })
        .catch(() => caches.match(event.request))
    );
    return;
  }
  event.respondWith(
    caches.match(event.request).then((cached) => cached || fetch(event.request))
  );
});
