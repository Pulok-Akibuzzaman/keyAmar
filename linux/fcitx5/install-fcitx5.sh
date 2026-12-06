#!/usr/bin/env bash
set -euo pipefail

# Builds the Rust FFI static archive + native C++ Fcitx5 addon module.
cargo build --release -p keymy-linux-fcitx5

PREFIX="${PREFIX:-/usr}"
cmake -S linux/fcitx5 -B build/fcitx5 -DCMAKE_INSTALL_PREFIX="${PREFIX}"
cmake --build build/fcitx5 -j"$(nproc)"
cmake --install build/fcitx5

echo "keyAmar Fcitx5 addon installed under ${PREFIX}"
