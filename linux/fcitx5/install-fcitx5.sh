#!/usr/bin/env bash
set -euo pipefail

# Builds the Rust FFI static archive + native C++ Fcitx5 addon module.
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

if ! command -v cargo >/dev/null 2>&1 || ! command -v cmake >/dev/null 2>&1 || ! command -v g++ >/dev/null 2>&1; then
    echo "Error: cargo, cmake, and g++ are required to build the Fcitx5 addon." >&2
    echo "  Arch:          sudo pacman -S --needed rust cmake gcc fcitx5" >&2
    echo "  Debian/Ubuntu: sudo apt install -y cargo cmake g++ libfcitx5core-dev libfcitx5utils-dev libfcitx5config-dev pkg-config" >&2
    echo "  Fedora:        sudo dnf install -y cargo cmake gcc-c++ fcitx5-devel" >&2
    echo "  openSUSE:      sudo zypper install -y cargo cmake gcc-c++ fcitx5-devel" >&2
    exit 1
fi

cargo build --release -p keymy-linux-fcitx5 -p keymy-linux-island

PREFIX="${PREFIX:-/usr}"
ICON_DIR="${PREFIX}/share/icons/hicolor"
cmake -S linux/fcitx5 -B build/fcitx5 -DCMAKE_INSTALL_PREFIX="${PREFIX}"
cmake --build build/fcitx5 -j"$(nproc)"
DESTDIR="${DESTDIR:-}" cmake --install build/fcitx5

install -Dm755 target/release/keymy-island "${DESTDIR:-}${PREFIX}/bin/keymy-island"
install -Dm644 linux/keymy-island.desktop "${DESTDIR:-}${PREFIX}/share/applications/keymy-island.desktop"
install -Dm644 assets/keyamar-icon.png "${DESTDIR:-}${ICON_DIR}/256x256/apps/keymy.png"
install -Dm644 assets/keyamar-icon-64.png "${DESTDIR:-}${ICON_DIR}/64x64/apps/keymy.png"

echo "keyAmar Fcitx5 addon installed under ${DESTDIR:-}${PREFIX}"
