# Credits & Acknowledgments

**keyAmar** (*"Bangla Vasha"*, workspace crates `keymy-*`) stands on the shoulders of pioneers in open-source Bangla (Bengali) computing, keyboard layout standardization, and the Rust/Linux/Windows/Android/Web open-source ecosystems. We gratefully acknowledge every project, author, AI tool, and specification whose ideas, formats, and open-source tools made **keyAmar** possible.

> **Clean-Room & License Respect:** keyAmar's Rust code in `crates/` was written from scratch under the dual `MIT OR Apache-2.0` license. No GPL/MPL source code was copied verbatim; instead, we gratefully drew architectural inspiration, grammar design ideas, and layout conventions from the projects credited below.

---

## 1. Open-Source Bangla Keyboard Projects & Pioneers

| Project | Authors / Maintainers | License | How It Inspired keyAmar |
| --- | --- | --- | --- |
| [**Avro Keyboard**](https://github.com/mugli/Avro-Keyboard) | **Mehdi Hasan Khan (`mugli`)** & **OmicronLab** | MPL-2.0 | Pioneered Unicode-compliant Bangla typing on Windows, the Avro Phonetic transliteration paradigm, and open layout philosophy. |
| [**jsAvroPhonetic**](https://github.com/torifat/jsAvroPhonetic) | **Rifat Nabi (`torifat`)** | MPL-1.1 | Designed the JSON grammar pattern/rule model (`vowel`, `consonant`, `punctuation`, `exact`, `prefix`/`suffix`) that inspired `keymy-core::phonetic` and `layouts/avro-phonetic.json`. |
| [**ibus-avro**](https://github.com/sarim/ibus-avro) | **Sarim Khan (`sarim`)** | MPL-2.0 | Pioneered bringing Avro Phonetic to GNU/Linux desktops via the IBus framework. |
| [**OpenBangla Keyboard**](https://github.com/OpenBangla/OpenBangla-Keyboard) & [**rupantor-rs**](https://github.com/OpenBangla/rupantor-rs) | **Muhammad Mominul Huque (`mominul`)** & **OpenBangla Contributors** | GPL-3.0 / MPL-2.0 | Demonstrated clean Rust-based Avro Phonetic grammar parsing (`rupantor-rs`) and modern Linux IBus/Fcitx5 Bangla input architecture. |
| [**Avro Keyboard Layouts**](https://github.com/BrownVinci/Avro-Keyboard-Layout) | **BrownVinci** & contributors | Open Community | Reference collection of community Bangla keyboard layouts used to cross-check fixed-layout key mappings. |
| [**Bijoy Linux (`bijoyLinux`)**](https://github.com/nazdridoy/bijoyLinux) | **Nazmul Hossain (`nazdridoy`)** | Open Source | Inspired our Linux IBus/Fcitx5 Bijoy support and Unicode keymap considerations on Ubuntu/Debian/Arch. |
| [**Ridmik Keyboard macOS**](https://github.com/sha256/Ridmik-Keyboard-macOS) | **Shamim Hasnath (`sha256`)** | GPL-3.0 | Inspired unified multi-layout switching (Avro Phonetic, National/Jatiya, Probhat) and clean native input ergonomics. |

---

## 2. Keyboard Layout Standards & Unicode Specifications

- **Probhat (প্রভাত) Layout:** Originally created by **Taneem Ahmed** and popularized through the **Ekushey Project** (founded by **Robin Upton**) and the **Ankur Bangla** community.
- **National (Jatiya / জাতীয়) Layout:** Standardized by the **Bangladesh Computer Council (BCC)** and adopted under **BDS 1738** by the **Bangladesh Standards and Testing Institution (BSTI)**.
- **Bijoy Classic Keymap Tradition:** Key placement conventions widely used in Bengali publishing, implemented in Unicode Bangla (`U+0980–U+09FF`) with automatic visual pre-base kar reordering (`ি`, `ে`, `ৈ`).
- **The Unicode Standard — Bengali Block (`U+0980–U+09FF`):** Maintained by the **Unicode Consortium** (`unicode.org`), governing canonical NFC normalization, Hasanta (`U+09CD`), Nukta (`U+09BC`), Khanda Ta (`U+09CE`), and conjunct ligatures.

---

## 3. Platform Frameworks, Rust Crates & Tooling

### Rust Ecosystem Crates (`Cargo.toml`)
- **Core Engine:** `unicode-normalization`, `serde`, `serde_json`, `toml`, `hashbrown`
- **Windows IME:** `windows` & `windows-core` (Microsoft `windows-rs` contributors)
- **Linux IBus:** `zbus` & `tokio` maintainers (local Unix-socket D-Bus IPC)
- **Android JNI:** `jni`, `android_logger`, `ndk`, `log` maintainers
- **WebAssembly:** `wasm-bindgen`, `js-sys`, `web-sys`, `serde-wasm-bindgen` (`rustwasm` contributors)

### Input Frameworks & Build/Audit Tools
- **Microsoft Text Services Framework (TSF)** (`ITfTextInputProcessor`, `ITfKeyEventSink`, `ITfEditSession`)
- **IBus** (Intelligent Input Bus) & **Fcitx5** (`fcitx/fcitx5`)
- **Android `InputMethodService`** & **AndroidX** (`core-ktx`, `appcompat`)
- **Security, Packaging & CI:** **Embark Studios (`cargo-deny`)**, **`cargo-ndk`**, **`cargo-deb`**, **`wasm-pack`**, **NSIS**, **WiX Toolset**, **Flatpak**, and **`taiki-e/install-action`**.

---

## 4. AI-Assisted Development Attribution

- **Google Antigravity & Gemini (Google DeepMind):** AI engineering assistant used for designing and implementing the shared Rust core (`keymy-core`), Windows TSF & portable UI, Linux IBus/Fcitx5 engines, WebAssembly playground, GitHub Actions CI/CD diagnostics, and initial software/website icon artwork.
