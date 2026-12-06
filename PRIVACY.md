# BanglaKey (`keyMy`) Privacy Policy & Audit Commitment

**Effective Date:** 2026-12-06  
**Applies To:** All BanglaKey components — `banglakey-core`, Windows IME (`banglakey-windows`), Linux IBus (`banglakey-linux-ibus`), Linux Fcitx5 (`banglakey-linux-fcitx5`), Android APK (`banglakey-android`), and Web/WASM Widget (`banglakey-web`).

---

## 1. Zero Data Collection Guarantee

BanglaKey is engineered from the ground up as a **100% offline, zero-telemetry input method**.

1. **No keystroke logging or transmission:** Keystrokes you type are processed strictly in volatile memory (RAM) on your own device to compute Bangla characters and word suggestions. Keystrokes are never written to remote servers and never logged to disk for analytics.
2. **No user identifiers:** BanglaKey never generates, reads, or transmits device IDs, advertising IDs, MAC addresses, IP addresses, or user accounts.
3. **No analytics, telemetry, or crash reporting:** BanglaKey contains zero analytics SDKs, zero crash reporters (no Firebase, no Crashlytics, no Sentry, no Windows Error Reporting uploaders), and zero usage statistics counters.
4. **No runtime network activity:**
   - **Core Engine (`banglakey-core`):** Contains compile-time `PrivacyGuard` checks and zero networking code.
   - **Windows IME:** Makes zero WinHTTP/WinINet/WinSock calls, performs zero auto-update checks, and registers zero telemetry keys.
   - **Linux IBus & Fcitx5:** Communicates exclusively over local IPC (session D-Bus / Unix socket for IBus; in-process C ABI for Fcitx5). Makes zero internet socket connections.
   - **Android APK:** Does **NOT** declare `android.permission.INTERNET` or `android.permission.ACCESS_NETWORK_STATE` in `AndroidManifest.xml`. Every CI build runs `aapt dump permissions` to verify these permissions remain absent.
   - **Web/WASM Widget:** Executes 100% client-side inside WebAssembly. After initial page load, it performs zero `fetch()`, `XMLHttpRequest`, `WebSocket`, `EventSource`, or `navigator.sendBeacon()` calls.
5. **Offline bundled assets:** All layouts (`layouts/`) and dictionary word lists (`dictionary/`) are embedded locally inside the binaries/packages.
6. **Local-only clipboard history:** On platforms that offer an optional clipboard history panel (e.g., Android), clipboard items remain strictly in local device memory/private storage and are never transmitted or synced anywhere.

---

## 2. Independent Verification & Reproducibility

Anyone can independently audit this privacy guarantee:

1. **Dependency Firewall (`deny.toml`):**
   ```bash
   cargo deny check bans
   ```
   Verifies that HTTP clients (`reqwest`, `hyper`, `ureq`, `curl`), TLS stacks (`rustls`, `openssl`), DNS resolvers, and telemetry crates (`sentry`, `opentelemetry`) do not exist anywhere in the workspace dependency graph.
2. **Core Static Audit:**
   ```bash
   cargo tree -p banglakey-core
   grep -rn "std::net" crates/
   ```
3. **Android Permission Audit:**
   ```bash
   aapt dump permissions android/app/build/outputs/apk/release/app-release.apk
   # Confirm android.permission.INTERNET is NOT listed.
   ```
4. **Web CSP Enforcement:**
   Inspect `web/index.html` for `connect-src 'self'` (blocking all external domains while loading the same-origin `.wasm` file once, or `connect-src 'none'` when passing inlined bytes to `initSync()`), and verify in browser DevTools Network tab that zero requests occur while typing.
5. **Linux / Windows Binary Audit:**
   - Linux: run `strace -e trace=network` or `lsof -i` against `banglakey-ibus` — only local `AF_UNIX` sockets are used.
   - Windows: inspect DLL imports via `dumpbin /IMPORTS banglakey_windows.dll` — `ws2_32.dll`, `winhttp.dll`, and `wininet.dll` are absent.

---

## 3. Contact & Security Disclosures

If you discover any dependency, build script, or code path that compromises this offline-only guarantee, please open an issue immediately in this repository (`https://github.com/Pulok-Akibuzzaman/keyMy/issues`).
