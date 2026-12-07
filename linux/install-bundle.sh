#!/usr/bin/env bash
set -euo pipefail

# Installs prebuilt keyAmar Linux binaries from a release tarball without needing Rust or CMake.
BUNDLE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MODE="${1:-user}"

case "$MODE" in
    user|--user) MODE="user" ;;
    system|--system) MODE="system" ;;
    -h|--help)
        echo "Usage: ./install.sh [user|system]"
        echo "  user    Install IBus engine to ~/.local (default; no root needed)"
        echo "  system  Install IBus + Fcitx5 addon system-wide under /usr/local (requires sudo)"
        exit 0
        ;;
    *)
        echo "Unknown mode: $MODE (expected 'user' or 'system')" >&2
        exit 1
        ;;
esac

if [ "$MODE" = "system" ]; then
    PREFIX="${PREFIX:-/usr/local}"
    BIN_DIR="${PREFIX}/bin"
    LIBEXEC_DIR="${PREFIX}/libexec"
    COMP_DIR="${PREFIX}/share/ibus/component"
    APP_DIR="${PREFIX}/share/applications"
    ICON_DIR="${PREFIX}/share/icons/hicolor"
    UNIT_DIR="${PREFIX}/lib/systemd/user"
else
    PREFIX="${PREFIX:-${HOME}/.local}"
    BIN_DIR="${PREFIX}/bin"
    LIBEXEC_DIR="${PREFIX}/libexec"
    COMP_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}/ibus/component"
    APP_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}/applications"
    ICON_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}/icons/hicolor"
    UNIT_DIR="${XDG_CONFIG_HOME:-${HOME}/.config}/systemd/user"
fi

if [ -f "${BUNDLE_DIR}/bin/keymy-ibus" ]; then
    install -Dm755 "${BUNDLE_DIR}/bin/keymy-ibus" "${LIBEXEC_DIR}/keymy-ibus"
    mkdir -p "${BIN_DIR}" "${COMP_DIR}" "${APP_DIR}" "${UNIT_DIR}"
    ln -sf "${LIBEXEC_DIR}/keymy-ibus" "${BIN_DIR}/keymy-ibus"

    sed "s|/usr/libexec/keymy-ibus|${LIBEXEC_DIR}/keymy-ibus|g" \
        "${BUNDLE_DIR}/ibus/keymy.xml" > "${COMP_DIR}/keymy.xml"
    chmod 644 "${COMP_DIR}/keymy.xml"

    sed "s|/usr/libexec/keymy-ibus|${LIBEXEC_DIR}/keymy-ibus|g" \
        "${BUNDLE_DIR}/ibus/keymy-ibus.service" > "${UNIT_DIR}/keymy-ibus.service"
    chmod 644 "${UNIT_DIR}/keymy-ibus.service"

    sed "s|^Exec=keymy-ibus --setup|Exec=${BIN_DIR}/keymy-ibus --setup|" \
        "${BUNDLE_DIR}/keymy-settings.desktop" > "${APP_DIR}/keymy-settings.desktop"
    chmod 644 "${APP_DIR}/keymy-settings.desktop"

    if [ -f "${BUNDLE_DIR}/bin/keymy-island" ]; then
        install -Dm755 "${BUNDLE_DIR}/bin/keymy-island" "${BIN_DIR}/keymy-island"
    fi
    if [ -f "${BUNDLE_DIR}/keymy-island.desktop" ]; then
        sed "s|^Exec=keymy-island|Exec=${BIN_DIR}/keymy-island|" \
            "${BUNDLE_DIR}/keymy-island.desktop" > "${APP_DIR}/keymy-island.desktop"
        chmod 644 "${APP_DIR}/keymy-island.desktop"
    fi

    if [ -f "${BUNDLE_DIR}/icons/keyamar-icon.png" ]; then
        install -Dm644 "${BUNDLE_DIR}/icons/keyamar-icon.png" "${ICON_DIR}/256x256/apps/keymy.png"
    fi
    if [ -f "${BUNDLE_DIR}/icons/keyamar-icon-64.png" ]; then
        install -Dm644 "${BUNDLE_DIR}/icons/keyamar-icon-64.png" "${ICON_DIR}/64x64/apps/keymy.png"
    fi

    if command -v ibus >/dev/null 2>&1; then
        ibus write-cache >/dev/null 2>&1 || true
    fi
    echo "Installed keyAmar IBus (${MODE} mode) to ${LIBEXEC_DIR}/keymy-ibus"
fi

if [ "$MODE" = "system" ] && [ -f "${BUNDLE_DIR}/fcitx5/keymy.so" ] && command -v fcitx5 >/dev/null 2>&1; then
    FCITX_LIBDIR="/usr/lib/fcitx5"
    if [ -d /usr/lib/x86_64-linux-gnu/fcitx5 ]; then
        FCITX_LIBDIR="/usr/lib/x86_64-linux-gnu/fcitx5"
    elif [ -d /usr/lib/aarch64-linux-gnu/fcitx5 ]; then
        FCITX_LIBDIR="/usr/lib/aarch64-linux-gnu/fcitx5"
    elif [ -d /usr/lib64/fcitx5 ]; then
        FCITX_LIBDIR="/usr/lib64/fcitx5"
    fi
    install -Dm755 "${BUNDLE_DIR}/fcitx5/keymy.so" "${FCITX_LIBDIR}/keymy.so"
    install -Dm644 "${BUNDLE_DIR}/fcitx5/addon/keymy.conf" "/usr/share/fcitx5/addon/keymy.conf"
    for f in "${BUNDLE_DIR}/fcitx5/inputmethod/"*.conf; do
        install -Dm644 "$f" "/usr/share/fcitx5/inputmethod/$(basename "$f")"
    done
    echo "Installed keyAmar Fcitx5 addon to ${FCITX_LIBDIR}/keymy.so"
fi
