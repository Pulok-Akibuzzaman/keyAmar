// BanglaKey Offline Service Worker
// Caches ONLY local same-origin widget assets and the WASM binary.
// Zero third-party origins, zero background sync, zero analytics.

const CACHE_NAME = "banglakey-offline-v1";
const LOCAL_ASSETS = [
  "./",
  "./index.html",
  "./banglakey-widget.js",
  "./banglakey-widget.css",
  "./pkg/banglakey_web.js",
  "./pkg/banglakey_web_bg.wasm"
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
    return; // Never proxy or touch external origins.
  }
  event.respondWith(
    caches.match(event.request).then((cached) => cached || fetch(event.request))
  );
});
