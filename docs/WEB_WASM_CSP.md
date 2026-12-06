# WebAssembly Widget, CSP & Offline Service Worker Guide

## Build with `wasm-pack`

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack
wasm-pack build crates/banglakey-web --release --target web --out-dir ../../web/pkg
```

## Optional Binary Size Optimization

```bash
wasm-opt -Oz web/pkg/banglakey_web_bg.wasm -o web/pkg/banglakey_web_bg.wasm
```

## JavaScript Integration

```html
<input type="text" data-banglakey="true" />
<script type="module">
  import { BanglaKey } from "./banglakey-widget.js";
  await BanglaKey.init("./pkg/banglakey_web.js");
  BanglaKey.attachAll("[data-banglakey='true']");
</script>
```

## Strict CSP Policy

`wasm-pack --target web` calls `fetch()` once at page load to stream `banglakey_web_bg.wasm` from the same origin:

- Use `connect-src 'self'` with external `.wasm` files so all third-party domains are blocked at the browser security layer while allowing initial same-origin WASM loading.
- If you inline WASM bytes synchronously via `initSync(Uint8Array)`, you can tighten further to `connect-src 'none'`.
- `web/sw.js` caches only `location.origin` assets for offline use.
