<p align="center">
  <img src="assets/keyamar-icon.png" alt="keyAmar Icon" width="112" />
</p>

# keyAmar — *Bangla Vasha*

[![Privacy: Zero Data Collection](https://img.shields.io/badge/Privacy-Zero%20Data%20Collection-2ea44f?style=for-the-badge)](PRIVACY.md)
[![Offline: 100% Local](https://img.shields.io/badge/Network-100%25%20Offline-0969da?style=for-the-badge)](PRIVACY.md)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-orange?style=for-the-badge)](LICENSE)

> **keyAmar** (*"Bangla Vasha"* — বাংলা ভাষা) is a free, open-source, privacy-first Bangla (Bengali) input method suite powered by a single shared **Rust** core (`keymy-core`).

---

## Project Goal

Our goal with **keyAmar** is to provide one fast, reliable, cross-platform Bangla typing experience that **belongs strictly to the user** — with zero cloud dependency, zero telemetry, and zero keystroke logging. Whether you are typing on a desktop, a USB portable drive, a mobile phone, or directly in a browser, **keyAmar** delivers Avro-style phonetic transliteration, classic fixed layouts, offline dictionary suggestions, morphological suffix inflection, and Unicode ↔ Bijoy conversion from one unified Rust engine:

- **Windows IME** (`keymy-windows`) — Text Services Framework (TSF) COM DLL + NSIS/WiX installer + USB-ready portable mode with native Avro floating bar
- **Linux IBus** (`keymy-linux-ibus`) — Pure-Rust D-Bus engine via `zbus` over local Unix socket
- **Linux Fcitx5** (`keymy-linux-fcitx5`) — Panic-safe C ABI / C++ Fcitx5 addon shim
- **Android APK** (`keymy-android` + `android/`) — `cargo-ndk` JNI + Kotlin `InputMethodService` (F-Droid compatible, **zero `INTERNET` permission**)
- **Web / Browser Widget** (`keymy-web` + `web/`) — WebAssembly (`wasm-pack`) + self-hostable floating virtual keyboard + offline Service Worker + strict `connect-src 'self'` / `'none'` CSP

---

## Privacy Guarantee (Non-Negotiable)

> **Zero data collection. Zero telemetry. Zero analytics. Zero runtime network calls.**

- Every keystroke, suggestion lookup, conjunct formation, and local clipboard entry stays strictly on your device.
- `deny.toml` bans HTTP clients (`reqwest`, `hyper`, `ureq`, `curl`), TLS crates (`rustls`, `openssl`), DNS resolvers, and crash/telemetry SDKs (`sentry`, `opentelemetry`) in CI.
- Android's `AndroidManifest.xml` explicitly omits `android.permission.INTERNET`, verified on every build with `aapt dump permissions`.
- See [PRIVACY.md](PRIVACY.md) for the full auditable declaration and verification commands.

---

## Supported Layouts & Core Features

- **Avro Phonetic**: Grammar-driven longest-match Roman -> Bangla transliteration (`ami` -> `আমি`, `bangla` -> `বাংলা`, `kkho` / `kSh` -> `ক্ষ`)
- **Bijoy Classic**: Fixed keymap with smart pre/post-base kar & conjunct handling
- **Probhat** & **National (Jatiya)** layouts
- **Extensible JSON / TOML Layouts**: Drop in custom layout definitions validated against [`layouts/schema.json`](layouts/schema.json)
- **Unicode-Compliant Bangla (`U+0980–U+09FF`)**: NFC normalization, hasanta (`্`), reph (`র্`), kar reordering, and multi-codepoint conjuncts (`ক্ষ`, `জ্ঞ`, `ঞ্জ`, `ঙ্ক`, `ক্ক`)
- **Offline Word Suggestions**: Frequency-ranked prefix lookup from bundled [`dictionary/bangla_words.tsv`](dictionary/bangla_words.tsv)
- **Built-in Emoji & Symbol Panel** + **Local-Only Clipboard History** + **Light/Dark Theme**

---

## Architecture Overview

```mermaid
flowchart TB
    subgraph Privacy["Privacy Enforcement Layer (Offline-Only / cargo-deny / No INTERNET)"]
        Core["keymy-core (Rust, #![deny(unsafe_code)])\nPhoneticEngine | LayoutEngine | SuggestionEngine | UnicodeUtils | PrivacyGuard"]
        Assets["Bundled Offline Assets\nlayouts/*.json,*.toml + dictionary/bangla_words.tsv"]
        Assets --> Core
    end

    Core --> Win["keymy-windows\nTSF ITfTextInputProcessor + Candidate UI"]
    Core --> IBus["keymy-linux-ibus\nPure-Rust D-Bus (zbus local socket)"]
    Core --> Fcitx["keymy-linux-fcitx5\nC++ Addon Shim + Rust FFI"]
    Core --> Android["keymy-android\ncargo-ndk JNI -> Kotlin InputMethodService"]
    Core --> Web["keymy-web\nwasm-pack -> JS/CSS Floating Keyboard"]
```

---

## Quick Start

```bash
# Test the shared Rust core & verify zero-network policy
cargo test -p keymy-core
cargo deny check

# Build WebAssembly widget (zero external runtime dependencies)
wasm-pack build crates/keymy-web --target web --out-dir ../../web/pkg

# Build Linux IBus engine
cargo build --release -p keymy-linux-ibus

# Build Windows TSF IME (on Windows)
cargo build --release -p keymy-windows

# Build Android native .so libraries
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -t x86 -o android/app/src/main/jniLibs build --release -p keymy-android
```

---

## Documentation & Credits

- [Complete Architecture & Implementation Plan (Sections 1–14)](docs/ARCHITECTURE.md)
- [Windows TSF IME Guide](docs/WINDOWS_TSF.md)
- [Linux IBus & Fcitx5 Guide](docs/LINUX_IBUS_FCITX5.md)
- [Android JNI & F-Droid Guide](docs/ANDROID_JNI_FDROID.md)
- [Web WASM, Service Worker & CSP Guide](docs/WEB_WASM_CSP.md)
- [Bangla Unicode Reference (`U+0980–U+09FF`)](docs/UNICODE_BANGLA.md)
- [Privacy Policy & Audit Guide](PRIVACY.md)
- [Credits & Acknowledgments](CREDITS.md) — full attribution to Avro Keyboard, jsAvroPhonetic, ibus-avro, OpenBangla, bijoyLinux, Ridmik, Ekushey/Probhat, BCC, open-source crates, and the AI tools used to build **keyAmar**

### AI Development Credits

**keyAmar** (*Bangla Vasha*) was designed and built with AI-assisted software engineering using **Google Antigravity** powered by **Gemini** (Google DeepMind) — including multi-platform Rust architecture, Windows TSF & portable IME implementation, Linux IBus/Fcitx5 bindings, WebAssembly playground packaging, CI/CD debugging, and initial placeholder icon generation.
