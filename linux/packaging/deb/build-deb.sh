#!/usr/bin/env bash
set -euo pipefail

# Builds Debian/Ubuntu/Mint .deb packages for keymy-ibus and (when Fcitx5 dev
# headers are present) fcitx5-keymy using dpkg-deb without requiring cargo-deb.

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
cd "$ROOT_DIR"

VERSION="${VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)}"
ARCH="${DEB_ARCH:-$(dpkg --print-architecture)}"
OUT_DIR="${1:-$ROOT_DIR/dist}"
mkdir -p "$OUT_DIR"

echo "Building keyAmar .deb packages (version=$VERSION, arch=$ARCH)..."

cargo build --release -p keymy-linux-ibus

IBUS_STAGE="$(mktemp -d)"
trap 'rm -rf "$IBUS_STAGE"' EXIT

install -Dm755 target/release/keymy-ibus "$IBUS_STAGE/usr/libexec/keymy-ibus"
install -dm755 "$IBUS_STAGE/usr/bin"
ln -s ../libexec/keymy-ibus "$IBUS_STAGE/usr/bin/keymy-ibus"
install -Dm644 linux/ibus/keymy.xml "$IBUS_STAGE/usr/share/ibus/component/keymy.xml"
install -Dm644 linux/ibus/keymy-ibus.service "$IBUS_STAGE/usr/lib/systemd/user/keymy-ibus.service"
install -Dm644 linux/keymy-settings.desktop "$IBUS_STAGE/usr/share/applications/keymy-settings.desktop"
install -Dm644 assets/keyamar-icon.png "$IBUS_STAGE/usr/share/icons/hicolor/256x256/apps/keymy.png"
install -Dm644 assets/keyamar-icon-64.png "$IBUS_STAGE/usr/share/icons/hicolor/64x64/apps/keymy.png"
install -Dm644 PRIVACY.md "$IBUS_STAGE/usr/share/doc/keymy-ibus/PRIVACY.md"
install -Dm644 LICENSE-MIT "$IBUS_STAGE/usr/share/doc/keymy-ibus/LICENSE-MIT"
install -Dm644 LICENSE-APACHE "$IBUS_STAGE/usr/share/doc/keymy-ibus/LICENSE-APACHE"

mkdir -p "$IBUS_STAGE/DEBIAN"
cat > "$IBUS_STAGE/DEBIAN/control" <<EOF
Package: keymy-ibus
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Maintainer: Pulok Akibuzzaman <2023-3-60-051@std.ewubd.edu>
Depends: libc6, ibus
Recommends: fonts-beng | fonts-lohit-beng | fonts-noto-core
Homepage: https://github.com/Pulok-Akibuzzaman/keyAmar
Description: 100% offline, privacy-first Bangla keyboard for Linux IBus
 keyAmar provides Avro Phonetic, Bijoy Classic, Unijoy, Probhat, and National
 (Jatiya) Bangla input methods powered by Rust with zero network access or telemetry.
EOF

cat > "$IBUS_STAGE/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = "configure" ] && command -v ibus >/dev/null 2>&1; then
    ibus write-cache >/dev/null 2>&1 || true
fi
exit 0
EOF
chmod 755 "$IBUS_STAGE/DEBIAN/postinst"

dpkg-deb --build --root-owner-group "$IBUS_STAGE" "$OUT_DIR/keymy-ibus_${VERSION}_${ARCH}.deb"

# Build fcitx5-keymy .deb if cmake and Fcitx5Core dev files are available.
if command -v cmake >/dev/null 2>&1 && (pkg-config --exists Fcitx5Core 2>/dev/null || [ -d /usr/include/Fcitx5 ]); then
    cargo build --release -p keymy-linux-fcitx5 -p keymy-linux-island
    cmake -S linux/fcitx5 -B build/fcitx5-deb -DCMAKE_INSTALL_PREFIX=/usr
    cmake --build build/fcitx5-deb -j"$(nproc)"

    FCITX_STAGE="$(mktemp -d)"
    DESTDIR="$FCITX_STAGE" cmake --install build/fcitx5-deb
    install -Dm755 target/release/keymy-island "$FCITX_STAGE/usr/bin/keymy-island"
    install -Dm644 linux/keymy-island.desktop "$FCITX_STAGE/usr/share/applications/keymy-island.desktop"
    install -Dm644 assets/keyamar-icon.png "$FCITX_STAGE/usr/share/icons/hicolor/256x256/apps/keymy.png"
    install -Dm644 assets/keyamar-icon-64.png "$FCITX_STAGE/usr/share/icons/hicolor/64x64/apps/keymy.png"
    install -Dm644 PRIVACY.md "$FCITX_STAGE/usr/share/doc/fcitx5-keymy/PRIVACY.md"
    install -Dm644 LICENSE-MIT "$FCITX_STAGE/usr/share/doc/fcitx5-keymy/LICENSE-MIT"
    install -Dm644 LICENSE-APACHE "$FCITX_STAGE/usr/share/doc/fcitx5-keymy/LICENSE-APACHE"

    mkdir -p "$FCITX_STAGE/DEBIAN"
    cat > "$FCITX_STAGE/DEBIAN/control" <<EOF
Package: fcitx5-keymy
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Maintainer: Pulok Akibuzzaman <2023-3-60-051@std.ewubd.edu>
Depends: libc6, libstdc++6, fcitx5
Recommends: fonts-beng | fonts-lohit-beng | fonts-noto-core
Homepage: https://github.com/Pulok-Akibuzzaman/keyAmar
Description: 100% offline, privacy-first Bangla keyboard addon for Fcitx5
 Native Fcitx5 addon for keyAmar providing Avro Phonetic, Bijoy Classic, Unijoy,
 Probhat, and National (Jatiya) Bangla input methods with zero network access.
EOF

    dpkg-deb --build --root-owner-group "$FCITX_STAGE" "$OUT_DIR/fcitx5-keymy_${VERSION}_${ARCH}.deb"
    rm -rf "$FCITX_STAGE"
else
    echo "Skipping fcitx5-keymy .deb (install cmake, g++, and libfcitx5core-dev to build it)."
fi

echo "Debian packages written to $OUT_DIR"
