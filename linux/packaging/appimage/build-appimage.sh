#!/usr/bin/env bash
set -euo pipefail

# Builds a portable, offline-only Linux AppImage (or stages AppDir if appimagetool is absent).
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
cd "$ROOT_DIR"

VERSION="${VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)}"
ARCH="${APPIMAGE_ARCH:-$(uname -m)}"
OUT_DIR="${1:-$ROOT_DIR/dist}"
APPDIR="${2:-$ROOT_DIR/build/appimage/keyAmar.AppDir}"

mkdir -p "$OUT_DIR"
rm -rf "$APPDIR"
mkdir -p \
    "$APPDIR/usr/bin" \
    "$APPDIR/usr/share/ibus/component" \
    "$APPDIR/usr/lib/systemd/user" \
    "$APPDIR/usr/share/applications" \
    "$APPDIR/usr/share/icons/hicolor/256x256/apps" \
    "$APPDIR/usr/share/icons/hicolor/64x64/apps" \
    "$APPDIR/usr/share/fonts/truetype/noto" \
    "$APPDIR/usr/share/doc/keymy"

cargo build --release -p keymy-linux-ibus

install -Dm755 linux/packaging/appimage/AppRun "$APPDIR/AppRun"
install -Dm755 target/release/keymy-ibus "$APPDIR/usr/bin/keymy-ibus"
install -Dm644 linux/ibus/keymy.xml "$APPDIR/usr/share/ibus/component/keymy.xml"
install -Dm644 linux/ibus/keymy-ibus.service "$APPDIR/usr/lib/systemd/user/keymy-ibus.service"
install -Dm644 linux/keymy-settings.desktop "$APPDIR/usr/share/applications/keymy-settings.desktop"
install -Dm644 linux/keymy-island.desktop "$APPDIR/usr/share/applications/keymy-island.desktop"
install -Dm644 linux/keymy-settings.desktop "$APPDIR/keymy-settings.desktop"
install -Dm644 assets/keyamar-icon.png "$APPDIR/usr/share/icons/hicolor/256x256/apps/keymy.png"
install -Dm644 assets/keyamar-icon-64.png "$APPDIR/usr/share/icons/hicolor/64x64/apps/keymy.png"
install -Dm644 assets/keyamar-icon.png "$APPDIR/keymy.png"
ln -sf keymy.png "$APPDIR/.DirIcon"
install -Dm644 PRIVACY.md "$APPDIR/usr/share/doc/keymy/PRIVACY.md"
install -Dm644 LICENSE-MIT "$APPDIR/usr/share/doc/keymy/LICENSE-MIT"
install -Dm644 LICENSE-APACHE "$APPDIR/usr/share/doc/keymy/LICENSE-APACHE"

# Bundle an open-source Bengali Unicode font (OFL) if present on the build host so
# minimal Linux distros never render boxes ([][]) instead of Bangla Unicode glyphs.
FONT_SRC=""
for candidate in \
    /usr/share/fonts/truetype/noto/NotoSansBengali-Regular.ttf \
    /usr/share/fonts/noto/NotoSansBengali-Regular.ttf \
    /usr/share/fonts/google-noto/NotoSansBengali-Regular.ttf \
    /usr/share/fonts/truetype/lohit-bengali/Lohit-Bengali.ttf \
    /usr/share/fonts/lohit-bengali/Lohit-Bengali.ttf; do
    if [ -f "$candidate" ]; then
        FONT_SRC="$candidate"
        break
    fi
done
if [ -z "$FONT_SRC" ] && command -v fc-match >/dev/null 2>&1; then
    matched="$(fc-match -f '%{file}' ':lang=bn' 2>/dev/null || true)"
    if [ -n "$matched" ] && [ -f "$matched" ]; then
        FONT_SRC="$matched"
    fi
fi
if [ -n "$FONT_SRC" ]; then
    install -Dm644 "$FONT_SRC" "$APPDIR/usr/share/fonts/truetype/noto/NotoSansBengali-Regular.ttf"
    echo "Bundled Bengali Unicode font: $FONT_SRC"
else
    echo "Note: No local Bengali TTF font found to bundle; AppImage will rely on host fonts."
fi

APPIMAGETOOL_BIN="${APPIMAGETOOL:-$(command -v appimagetool || true)}"
if [ -n "$APPIMAGETOOL_BIN" ]; then
    OUT_FILE="$OUT_DIR/keyAmar-${VERSION}-${ARCH}.AppImage"
    ARCH="$ARCH" APPIMAGE_EXTRACT_AND_RUN=1 "$APPIMAGETOOL_BIN" "$APPDIR" "$OUT_FILE"
    chmod +x "$OUT_FILE"
    echo "AppImage created: $OUT_FILE"
else
    echo "AppDir staged at: $APPDIR"
    echo "Install 'appimagetool' and re-run to pack $OUT_DIR/keyAmar-${VERSION}-${ARCH}.AppImage"
fi
