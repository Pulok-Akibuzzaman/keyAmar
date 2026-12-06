# BanglaKey (`keyMy`) — Architecture & Complete Implementation Guide

## 1. Executive Summary

BanglaKey is an open-source, cross-platform, privacy-first Bangla (Bengali) keyboard suite built around a single shared Rust core (`banglakey-core`) targeting **Windows (TSF IME + Portable)**, **Linux (IBus + Fcitx5)**, **Android (JNI + Kotlin `InputMethodService`)**, and **Web (WebAssembly + Vanilla JS)**.

Its defining invariant is **strict offline privacy**: zero telemetry, zero analytics, zero crash reporting, zero keystroke logging, and zero runtime network connections on every platform. All phonetic rules (`layouts/avro-phonetic.json`), fixed keyboard layouts (`layouts/*.toml`), and frequency-ranked word suggestions (`dictionary/bangla_words.tsv`) are embedded locally into the compiled artifacts and audited automatically in CI via `cargo-deny`, `aapt dump permissions`, `dumpbin`, and strict browser CSP policies.

---

## 2. System Architecture Diagram

```mermaid
flowchart TB
    subgraph Privacy["Privacy Enforcement Layer (Offline-Only / cargo-deny / No INTERNET)"]
        Assets["Bundled Local Assets\nlayouts/*.json, *.toml + dictionary/bangla_words.tsv"]
        Core["banglakey-core (Rust, #![forbid(unsafe_code)])\nPhoneticEngine | LayoutEngine | SuggestionEngine | UnicodeUtils | PrivacyGuard"]
        Assets --> Core
    end

    Core --> Win["Windows IME (banglakey-windows)\nTSF ITfTextInputProcessor COM DLL + Portable USB EXE"]
    Core --> IBus["Linux IBus (banglakey-linux-ibus)\nPure-Rust D-Bus (zbus over local AF_UNIX socket)"]
    Core --> Fcitx["Linux Fcitx5 (banglakey-linux-fcitx5)\nC++ Addon Shim + Panic-Safe Rust extern C FFI"]
    Core --> Android["Android APK (banglakey-android)\ncargo-ndk JNI -> Kotlin InputMethodService (No INTERNET)"]
    Core --> Web["Web Widget (banglakey-web)\nwasm-pack -> Vanilla JS Floating Keyboard + Service Worker"]
```

---

## 3. Monorepo Workspace Breakdown

| Path | Responsibility |
| --- | --- |
| `Cargo.toml` | Cargo workspace root, shared dependency versions, size/LTO release profile |
| `deny.toml` | `cargo-deny` v2 firewall banning HTTP, TLS, DNS, and telemetry crates |
| `PRIVACY.md` | Auditable zero-data-collection guarantee and platform verification steps |
| `crates/banglakey-core` | Shared pure-Rust phonetic, fixed-layout, Unicode, emoji, suggestion, and privacy guard crate |
| `crates/banglakey-windows` | Windows TSF COM DLL (`cdylib`) + USB-portable `.exe` (`SendInput`) |
| `crates/banglakey-linux-ibus` | Pure-Rust `zbus` IBus daemon binary (`banglakey-ibus`) |
| `crates/banglakey-linux-fcitx5` | Panic-safe C FFI (`cdylib` + `staticlib`) + thin C++ `InputMethodEngineV2` shim |
| `crates/banglakey-android` | `jni` 0.22 native library (`libbanglakey_android.so`) |
| `crates/banglakey-web` | `wasm-bindgen` crate compiled via `wasm-pack` |
| `android/` | F-Droid compatible Gradle/Kotlin project without Play Services or `INTERNET` permission |
| `linux/` | IBus XML, systemd user unit, Fcitx5 CMake/conf, `.deb`/`.rpm`/AUR/Flatpak specs |
| `web/` | Standalone HTML/JS/CSS floating widget, npm metadata, and offline Service Worker |
| `installer/` | Windows NSIS & WiX installers, portable zip packager, universal Linux shell installer |
| `layouts/` | JSON Schema + Avro Phonetic JSON + Bijoy Classic, Probhat, and National TOML maps |
| `dictionary/` | Bundled offline Bangla word frequency dictionary (`word<TAB>frequency`) |

---

## 4. Platform Guides & Credits

- [Windows TSF IME & Portable Guide](WINDOWS_TSF.md)
- [Linux IBus & Fcitx5 Guide](LINUX_IBUS_FCITX5.md)
- [Android JNI & F-Droid Guide](ANDROID_JNI_FDROID.md)
- [Web WASM, Service Worker & CSP Guide](WEB_WASM_CSP.md)
- [Bangla Unicode Block (`U+0980–U+09FF`) Reference](UNICODE_BANGLA.md)
- [Credits & Acknowledgments](../CREDITS.md)
