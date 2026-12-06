#!/usr/bin/env bash
set -euo pipefail

# Universal offline installer for Linux distributions without .deb/.rpm/AUR packaging.
MODE="${1:-user}"

if [ "$MODE" = "system" ]; then
    BIN_DIR="/usr/local/libexec"
    COMP_DIR="/usr/share/ibus/component"
    APP_DIR="/usr/share/applications"
else
    BIN_DIR="${HOME}/.local/libexec"
    COMP_DIR="${HOME}/.local/share/ibus/component"
    APP_DIR="${HOME}/.local/share/applications"
fi

cargo build --release -p banglakey-linux-ibus

install -Dm755 target/release/banglakey-ibus "${BIN_DIR}/banglakey-ibus"
mkdir -p "${COMP_DIR}" "${APP_DIR}"
sed "s|/usr/libexec/banglakey-ibus|${BIN_DIR}/banglakey-ibus|g" \
    linux/ibus/banglakey.xml > "${COMP_DIR}/banglakey.xml"
install -Dm644 linux/banglakey-settings.desktop "${APP_DIR}/banglakey-settings.desktop"

if [ "$MODE" = "user" ]; then
    mkdir -p "${HOME}/.config/systemd/user"
    sed "s|/usr/libexec/banglakey-ibus|${BIN_DIR}/banglakey-ibus|g" \
        linux/ibus/banglakey-ibus.service > "${HOME}/.config/systemd/user/banglakey-ibus.service"
fi

echo "BanglaKey installed (${MODE} mode). Restart IBus via: ibus restart"
