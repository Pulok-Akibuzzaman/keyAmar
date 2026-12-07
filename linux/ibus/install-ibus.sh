#!/usr/bin/env bash
set -euo pipefail

# Installs the keyAmar IBus engine cleanly across Linux distributions.
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

PREFIX="${PREFIX:-/usr}"
LIBEXEC_DIR="${LIBEXEC_DIR:-${PREFIX}/libexec}"
BIN_DIR="${BIN_DIR:-${PREFIX}/bin}"
COMPONENT_DIR="${PREFIX}/share/ibus/component"
APP_DIR="${PREFIX}/share/applications"
ICON_DIR="${PREFIX}/share/icons/hicolor"
UNIT_DIR="${PREFIX}/lib/systemd/user"

cargo build --release -p keymy-linux-ibus

install -Dm755 target/release/keymy-ibus "${DESTDIR:-}${LIBEXEC_DIR}/keymy-ibus"
install -dm755 "${DESTDIR:-}${BIN_DIR}"
ln -sf "${LIBEXEC_DIR}/keymy-ibus" "${DESTDIR:-}${BIN_DIR}/keymy-ibus"

tmp_xml="$(mktemp)"
tmp_svc="$(mktemp)"
trap 'rm -f "$tmp_xml" "$tmp_svc"' EXIT

sed "s|/usr/libexec/keymy-ibus|${LIBEXEC_DIR}/keymy-ibus|g" \
    linux/ibus/keymy.xml > "$tmp_xml"
install -Dm644 "$tmp_xml" "${DESTDIR:-}${COMPONENT_DIR}/keymy.xml"

sed "s|/usr/libexec/keymy-ibus|${LIBEXEC_DIR}/keymy-ibus|g" \
    linux/ibus/keymy-ibus.service > "$tmp_svc"
install -Dm644 "$tmp_svc" "${DESTDIR:-}${UNIT_DIR}/keymy-ibus.service"

install -Dm644 linux/keymy-settings.desktop "${DESTDIR:-}${APP_DIR}/keymy-settings.desktop"
install -Dm644 assets/keyamar-icon.png "${DESTDIR:-}${ICON_DIR}/256x256/apps/keymy.png"
install -Dm644 assets/keyamar-icon-64.png "${DESTDIR:-}${ICON_DIR}/64x64/apps/keymy.png"

if command -v ibus >/dev/null 2>&1 && [ -z "${DESTDIR:-}" ]; then
    ibus write-cache >/dev/null 2>&1 || true
    ibus restart >/dev/null 2>&1 || true
fi

echo "keyAmar IBus installed to ${DESTDIR:-}${LIBEXEC_DIR}/keymy-ibus"
