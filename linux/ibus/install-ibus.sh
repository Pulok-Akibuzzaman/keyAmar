#!/usr/bin/env bash
set -euo pipefail

# Installs the BanglaKey IBus engine either system-wide (sudo) or user-local.
PREFIX="${PREFIX:-/usr}"
LIBEXEC_DIR="${PREFIX}/libexec"
COMPONENT_DIR="${PREFIX}/share/ibus/component"

cargo build --release -p banglakey-linux-ibus

install -Dm755 target/release/banglakey-ibus "${DESTDIR:-}${LIBEXEC_DIR}/banglakey-ibus"
sed "s|/usr/libexec/banglakey-ibus|${LIBEXEC_DIR}/banglakey-ibus|g" \
    linux/ibus/banglakey.xml > /tmp/banglakey.xml.tmp
install -Dm644 /tmp/banglakey.xml.tmp "${DESTDIR:-}${COMPONENT_DIR}/banglakey.xml"
rm -f /tmp/banglakey.xml.tmp

if command -v ibus >/dev/null 2>&1 && [ -z "${DESTDIR:-}" ]; then
    ibus write-cache || true
    ibus restart || true
fi

echo "BanglaKey IBus installed to ${LIBEXEC_DIR}/banglakey-ibus"
