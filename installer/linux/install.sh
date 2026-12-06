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

cargo build --release -p keymy-linux-ibus

install -Dm755 target/release/keymy-ibus "${BIN_DIR}/keymy-ibus"
mkdir -p "${COMP_DIR}" "${APP_DIR}"
sed "s|/usr/libexec/keymy-ibus|${BIN_DIR}/keymy-ibus|g" \
    linux/ibus/keymy.xml > "${COMP_DIR}/keymy.xml"
install -Dm644 linux/keymy-settings.desktop "${APP_DIR}/keymy-settings.desktop"

if [ "$MODE" = "user" ]; then
    mkdir -p "${HOME}/.config/systemd/user"
    sed "s|/usr/libexec/keymy-ibus|${BIN_DIR}/keymy-ibus|g" \
        linux/ibus/keymy-ibus.service > "${HOME}/.config/systemd/user/keymy-ibus.service"
fi

echo "keyAmar installed (${MODE} mode). Restart IBus via: ibus restart"
