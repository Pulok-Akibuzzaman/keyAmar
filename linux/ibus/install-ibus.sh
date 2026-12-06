#!/usr/bin/env bash
set -euo pipefail

# Installs the keyAmar IBus engine either system-wide (sudo) or user-local.
PREFIX="${PREFIX:-/usr}"
LIBEXEC_DIR="${PREFIX}/libexec"
COMPONENT_DIR="${PREFIX}/share/ibus/component"

cargo build --release -p keymy-linux-ibus

install -Dm755 target/release/keymy-ibus "${DESTDIR:-}${LIBEXEC_DIR}/keymy-ibus"
sed "s|/usr/libexec/keymy-ibus|${LIBEXEC_DIR}/keymy-ibus|g" \
    linux/ibus/keymy.xml > /tmp/keymy.xml.tmp
install -Dm644 /tmp/keymy.xml.tmp "${DESTDIR:-}${COMPONENT_DIR}/keymy.xml"
rm -f /tmp/keymy.xml.tmp

if command -v ibus >/dev/null 2>&1 && [ -z "${DESTDIR:-}" ]; then
    ibus write-cache || true
    ibus restart || true
fi

echo "keyAmar IBus installed to ${LIBEXEC_DIR}/keymy-ibus"
