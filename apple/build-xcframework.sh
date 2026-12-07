#!/usr/bin/env bash
set -euo pipefail

# Packages crates/keymy-apple into KeyMyCore.xcframework for macOS + iOS (device + simulator).
# Requires macOS with Xcode and Rust Apple targets installed:
#   rustup target add aarch64-apple-darwin x86_64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

OUT_DIR="${1:-$ROOT_DIR/dist/apple}"
mkdir -p "$OUT_DIR" build/apple/macos-universal build/apple/ios-sim

cargo build --release -p keymy-apple --target aarch64-apple-darwin
cargo build --release -p keymy-apple --target x86_64-apple-darwin
cargo build --release -p keymy-apple --target aarch64-apple-ios
cargo build --release -p keymy-apple --target aarch64-apple-ios-sim

lipo -create \
    target/aarch64-apple-darwin/release/libkeymy_apple.a \
    target/x86_64-apple-darwin/release/libkeymy_apple.a \
    -output build/apple/macos-universal/libkeymy_apple.a

rm -rf "$OUT_DIR/KeyMyCore.xcframework"
xcodebuild -create-xcframework \
    -library build/apple/macos-universal/libkeymy_apple.a \
    -headers crates/keymy-apple/include \
    -library target/aarch64-apple-ios/release/libkeymy_apple.a \
    -headers crates/keymy-apple/include \
    -library target/aarch64-apple-ios-sim/release/libkeymy_apple.a \
    -headers crates/keymy-apple/include \
    -output "$OUT_DIR/KeyMyCore.xcframework"

echo "Built $OUT_DIR/KeyMyCore.xcframework (100% offline, zero network deps)"
