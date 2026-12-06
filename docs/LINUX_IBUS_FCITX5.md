# Linux IME Guide (IBus & Fcitx5)

## 1. Pure-Rust IBus Engine (`keymy-linux-ibus`)

IBus communicates over a private session D-Bus socket (`~/.config/ibus/bus/*`).

- `crates/keymy-linux-ibus` uses `zbus` (`default-features = false, features = ["tokio"]`) bound strictly to the local `AF_UNIX` IBus address.
- `KeyMyFactory` exposes `org.freedesktop.IBus.Factory::CreateEngine`.
- `KeyMyIBusEngine` exposes `org.freedesktop.IBus.Engine` (`ProcessKeyEvent`, `FocusIn`, `FocusOut`, `Reset`, `CandidateClicked`, `PropertyActivate`) and emits GVariant-serialized `IBusText` and `IBusLookupTable` signals.
- Systemd sandboxing (`linux/ibus/keymy-ibus.service`) enforces `PrivateNetwork=true` and `RestrictAddressFamilies=AF_UNIX`.

### Install & Test IBus

```bash
bash linux/ibus/install-ibus.sh
ibus restart
ibus engine keymy-avro
```

## 2. Fcitx5 Addon (`keymy-linux-fcitx5`)

Fcitx5 plugins run **in-process** as C++ shared libraries (`fcitx::InputMethodEngineV2` + `fcitx::AddonFactory`).

- `crates/keymy-linux-fcitx5` compiles `libkeymy_fcitx5.a` exporting `extern "C"` functions wrapped in `std::panic::catch_unwind` so Rust panics never crash the Fcitx5 daemon.
- `crates/keymy-linux-fcitx5/cpp/fcitx5_shim.cpp` bridges key events, underlined client preedit, and `CommonCandidateList` selections to Rust.

### Install & Test Fcitx5

```bash
bash linux/fcitx5/install-fcitx5.sh
fcitx5 -r -d
```

## 3. Packaging Matrix

- **Debian/Ubuntu `.deb`**: `cargo deb -p keymy-linux-ibus`
- **Fedora/RHEL `.rpm`**: `rpmbuild -ba linux/packaging/rpm/keymy.spec`
- **Arch Linux AUR**: `cd linux/packaging/aur && makepkg -si`
- **Flatpak**: `flatpak-builder build-dir linux/packaging/flatpak/org.keymy.KeyMy.yml` (note: zero `--share=network` finish-arg!)
