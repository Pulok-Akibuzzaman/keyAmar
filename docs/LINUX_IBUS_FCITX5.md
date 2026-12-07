# Linux IME Guide (IBus & Fcitx5)

`keyAmar` supports **Arch Linux**, **Debian / Ubuntu / Linux Mint**, **Fedora / RHEL**, **openSUSE**, **Flatpak**, and other Linux distributions (X11 and Wayland) with 100% offline execution.

## 1. Pure-Rust IBus Engine (`keymy-linux-ibus`)

IBus communicates over a private local `AF_UNIX` session D-Bus socket (`$XDG_CONFIG_HOME/ibus/bus/*` or `~/.config/ibus/bus/*`).

- `crates/keymy-linux-ibus` uses `zbus` (`default-features = false, features = ["tokio"]`) bound strictly to the local `AF_UNIX` IBus socket.
- `KeyMyFactory` exposes `org.freedesktop.IBus.Factory::CreateEngine`.
- `KeyMyIBusEngine` exposes `org.freedesktop.IBus.Engine` (`ProcessKeyEvent`, `FocusIn`, `FocusOut`, `Reset`, `CandidateClicked`, `PropertyActivate`) and emits GVariant-serialized `IBusText` and `IBusLookupTable` signals.
- Systemd sandboxing (`linux/ibus/keymy-ibus.service`) enforces `RestrictAddressFamilies=AF_UNIX`, `IPAddressDeny=any`, and `NoNewPrivileges=true` — blocking all IP networking at the kernel/cgroup level while preserving access to `ibus-daemon`'s abstract `AF_UNIX` socket.
- CLI configuration:
  - `keymy-ibus --print-config` — inspect local XDG paths and settings (`~/.config/keymy/ibus.toml`)
  - `keymy-ibus --set KEY=VALUE` — update any setting (e.g. `lookup_orientation=vertical`, `ascii_digits=true`)
  - `keymy-ibus --setup` — interactive terminal settings editor (also launched by `keyAmar Settings`)

### Install & Test IBus

```bash
bash linux/ibus/install-ibus.sh
ibus restart
ibus engine keymy-avro
```

## 2. Fcitx5 Addon (`keymy-linux-fcitx5`)

Fcitx5 plugins run **in-process** as C++ shared libraries (`fcitx::InputMethodEngineV2` + `fcitx::AddonFactory`).

- `crates/keymy-linux-fcitx5` compiles `libkeymy_fcitx5.a` exporting `extern "C"` functions wrapped in `std::panic::catch_unwind` so Rust panics never crash the `fcitx5` daemon.
- `crates/keymy-linux-fcitx5/cpp/fcitx5_shim.cpp` bridges key events, underlined client preedit, and `CommonCandidateList` selections to Rust.
- All five Bangla layouts are registered under `linux/fcitx5/inputmethod/`:
  - `avro-phonetic`, `bijoy-classic`, `unijoy`, `probhat`, `national-jatiya`

### Install & Test Fcitx5

```bash
bash linux/fcitx5/install-fcitx5.sh
fcitx5 -r -d
```

## 3. Distro Prerequisites & Packaging Matrix

### Prerequisites by Distro

- **Arch Linux / Manjaro / EndeavourOS**:
  ```bash
  sudo pacman -S --needed rust cmake gcc pkgconf ibus fcitx5
  ```
- **Debian / Ubuntu / Linux Mint / Pop!_OS**:
  ```bash
  sudo apt install -y cargo rustc cmake g++ pkg-config ibus libfcitx5core-dev libfcitx5utils-dev libfcitx5config-dev
  ```
- **Fedora / RHEL**:
  ```bash
  sudo dnf install -y cargo rust cmake gcc-c++ pkgconf-pkg-config ibus fcitx5-devel
  ```
- **openSUSE**:
  ```bash
  sudo zypper install -y cargo rust cmake gcc-c++ pkgconf-pkg-config ibus fcitx5-devel
  ```

### Packaging & Universal Installers

- **Universal installer (any Linux distro, `--user` or `--system`)**:
  ```bash
  bash installer/linux/install.sh --user --auto
  # or system-wide:
  sudo bash installer/linux/install.sh --system --all
  ```
- **Linux AppImage (portable, bundles Bengali Unicode font fallback)**:
  ```bash
  bash linux/packaging/appimage/build-appimage.sh dist/
  # Run the generated AppImage once to register IBus + Bengali Unicode font:
  chmod +x dist/keyAmar-*.AppImage
  ./dist/keyAmar-*.AppImage
  ```
- **Arch Linux AUR (`keymy-ibus` + `fcitx5-keymy` split packages)**:
  ```bash
  cd linux/packaging/aur && makepkg -si
  ```
- **Debian / Ubuntu / Linux Mint `.deb` (`keymy-ibus` + `fcitx5-keymy`)**:
  ```bash
  bash linux/packaging/deb/build-deb.sh dist/
  # or with cargo-deb for IBus only:
  cargo deb -p keymy-linux-ibus
  ```
- **Fedora / RHEL / openSUSE `.rpm` (`keymy-ibus` + `fcitx5-keymy`)**:
  ```bash
  rpmbuild -ba linux/packaging/rpm/keymy.spec
  ```
- **Flatpak**:
  ```bash
  flatpak-builder build-dir linux/packaging/flatpak/org.keymy.KeyMy.yml
  ```
