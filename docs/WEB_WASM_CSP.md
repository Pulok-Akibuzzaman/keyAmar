# WebAssembly Widget, CSP & Offline Service Worker Guide

## Build with `wasm-pack`

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack
wasm-pack build crates/keymy-web --release --target web --out-dir ../../web/pkg
```

## Optional Binary Size Optimization

```bash
wasm-opt -Oz web/pkg/keymy_web_bg.wasm -o web/pkg/keymy_web_bg.wasm
```

## JavaScript Integration

```html
<input type="text" data-keymy="true" />
<script type="module">
  import { KeyMy } from "./keymy-widget.js";
  await KeyMy.init("./pkg/keymy_web.js");
  KeyMy.attachAll("[data-keymy='true']");
</script>
```

## Strict CSP Policy

`wasm-pack --target web` calls `fetch()` once at page load to stream `keymy_web_bg.wasm` from the same origin:

- Use `connect-src 'self'` with external `.wasm` files so all third-party domains are blocked at the browser security layer while allowing initial same-origin WASM loading.
- If you inline WASM bytes synchronously via `initSync(Uint8Array)`, you can tighten further to `connect-src 'none'`.
- `web/sw.js` caches only `location.origin` assets for offline use.
