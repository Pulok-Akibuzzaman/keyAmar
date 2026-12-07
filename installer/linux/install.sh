#!/usr/bin/env bash
set -euo pipefail

# Universal offline installer for keyAmar across Arch, Debian/Ubuntu/Mint,
# Fedora/RHEL, openSUSE, Void, Alpine, and other Linux distributions.

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

MODE="user"
TARGET="auto"
ACTION="install"

usage() {
    cat <<'EOF'
Usage: install.sh [OPTIONS] [user|system]

Options:
  --user          Install to ~/.local (default; no root required)
  --system        Install system-wide to /usr/local (or PREFIX if set)
  --ibus          Install only the IBus engine
  --fcitx5        Install only the Fcitx5 addon
  --all           Install both IBus and Fcitx5
  --auto          Auto-detect installed IME frameworks (default)
  --uninstall     Remove installed keyAmar files for the selected mode
  -h, --help      Show this help message
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        user|system) MODE="$1" ;;
        --user) MODE="user" ;;
        --system) MODE="system" ;;
        --ibus) TARGET="ibus" ;;
        --fcitx5) TARGET="fcitx5" ;;
        --all) TARGET="all" ;;
        --auto) TARGET="auto" ;;
        --uninstall) ACTION="uninstall" ;;
        -h|--help) usage; exit 0 ;;
        *) echo "Unknown option: $1" >&2; usage; exit 1 ;;
    esac
    shift
done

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

if [ "$ACTION" = "uninstall" ]; then
    rm -f "${BIN_DIR}/keymy-ibus" \
          "${LIBEXEC_DIR}/keymy-ibus" \
          "${COMP_DIR}/keymy.xml" \
          "${APP_DIR}/keymy-settings.desktop" \
          "${UNIT_DIR}/keymy-ibus.service" \
          "${ICON_DIR}/256x256/apps/keymy.png" \
          "${ICON_DIR}/64x64/apps/keymy.png"
    echo "Removed keyAmar IBus files (${MODE} mode)."
    exit 0
fi

print_distro_hints() {
    echo ""
    echo "Install missing Linux dependencies for your distro:"
    echo "  Arch / Manjaro / EndeavourOS:"
    echo "    sudo pacman -S --needed rust cmake gcc pkgconf ibus fcitx5"
    echo "  Debian / Ubuntu / Linux Mint / Pop!_OS:"
    echo "    sudo apt install -y cargo rustc cmake g++ pkg-config ibus libfcitx5core-dev libfcitx5utils-dev libfcitx5config-dev"
    echo "  Fedora / RHEL:"
    echo "    sudo dnf install -y cargo rust cmake gcc-c++ pkgconf-pkg-config ibus fcitx5-devel"
    echo "  openSUSE:"
    echo "    sudo zypper install -y cargo rust cmake gcc-c++ pkg-config ibus fcitx5-devel"
    echo "  Alpine:"
    echo "    sudo apk add cargo rust cmake g++ pkgconf ibus fcitx5-dev"
}

if ! command -v cargo >/dev/null 2>&1; then
    echo "Error: 'cargo' (Rust toolchain) not found." >&2
    print_distro_hints >&2
    exit 1
fi

INSTALL_IBUS=0
INSTALL_FCITX5=0
case "$TARGET" in
    ibus) INSTALL_IBUS=1 ;;
    fcitx5) INSTALL_FCITX5=1 ;;
    all) INSTALL_IBUS=1; INSTALL_FCITX5=1 ;;
    auto)
        if command -v ibus >/dev/null 2>&1 || command -v ibus-daemon >/dev/null 2>&1; then
            INSTALL_IBUS=1
        fi
        if command -v fcitx5 >/dev/null 2>&1; then
            INSTALL_FCITX5=1
        fi
        if [ "$INSTALL_IBUS" -eq 0 ] && [ "$INSTALL_FCITX5" -eq 0 ]; then
            INSTALL_IBUS=1
        fi
        ;;
esac

if [ "$INSTALL_IBUS" -eq 1 ]; then
    echo "Building keymy-linux-ibus..."
    cargo build --release -p keymy-linux-ibus

    install -Dm755 target/release/keymy-ibus "${LIBEXEC_DIR}/keymy-ibus"
    mkdir -p "${BIN_DIR}" "${COMP_DIR}" "${APP_DIR}" "${UNIT_DIR}"
    ln -sf "${LIBEXEC_DIR}/keymy-ibus" "${BIN_DIR}/keymy-ibus"

    sed "s|/usr/libexec/keymy-ibus|${LIBEXEC_DIR}/keymy-ibus|g" \
        linux/ibus/keymy.xml > "${COMP_DIR}/keymy.xml"
    chmod 644 "${COMP_DIR}/keymy.xml"

    sed "s|/usr/libexec/keymy-ibus|${LIBEXEC_DIR}/keymy-ibus|g" \
        linux/ibus/keymy-ibus.service > "${UNIT_DIR}/keymy-ibus.service"
    chmod 644 "${UNIT_DIR}/keymy-ibus.service"

    sed "s|^Exec=keymy-ibus --setup|Exec=${BIN_DIR}/keymy-ibus --setup|" \
        linux/keymy-settings.desktop > "${APP_DIR}/keymy-settings.desktop"
    chmod 644 "${APP_DIR}/keymy-settings.desktop"

    install -Dm644 assets/keyamar-icon.png "${ICON_DIR}/256x256/apps/keymy.png"
    install -Dm644 assets/keyamar-icon-64.png "${ICON_DIR}/64x64/apps/keymy.png"

    if command -v ibus >/dev/null 2>&1; then
        ibus write-cache >/dev/null 2>&1 || true
    fi
    if command -v systemctl >/dev/null 2>&1 && [ "$MODE" = "user" ]; then
        systemctl --user daemon-reload >/dev/null 2>&1 || true
    fi
    echo "Installed keyAmar IBus (${MODE} mode) -> ${LIBEXEC_DIR}/keymy-ibus"
fi

if [ "$INSTALL_FCITX5" -eq 1 ]; then
    if ! command -v cmake >/dev/null 2>&1 || ! command -v g++ >/dev/null 2>&1; then
        echo "Warning: skipping Fcitx5 build because 'cmake' or 'g++' is missing." >&2
        print_distro_hints >&2
    elif [ "$MODE" = "user" ]; then
        echo "Note: Fcitx5 loads C++ addon .so modules from system library paths; installing Fcitx5 under PREFIX=${PREFIX}."
        echo "      For user-local builds, export FCITX_ADDON_DIRS=\"${PREFIX}/lib/fcitx5\" or run with --system."
        PREFIX="${PREFIX}" bash linux/fcitx5/install-fcitx5.sh || true
    else
        PREFIX="${PREFIX}" bash linux/fcitx5/install-fcitx5.sh
    fi
fi

if command -v fc-list >/dev/null 2>&1; then
    if [ -z "$(fc-list :lang=bn 2>/dev/null || true)" ]; then
        echo ""
        echo "Warning: No Bengali Unicode font detected on this system; Bangla text may show as boxes ([][])."
        echo "Install a Bengali Unicode font for your distro:"
        echo "  Arch / Manjaro:         sudo pacman -S noto-fonts"
        echo "  Debian / Ubuntu / Mint: sudo apt install fonts-beng"
        echo "  Fedora / RHEL:          sudo dnf install google-noto-sans-bengali-fonts"
        echo "  openSUSE:               sudo zypper install noto-sans-bengali-fonts"
    fi
fi

echo ""
echo "Done! Next steps:"
if [ "$INSTALL_IBUS" -eq 1 ]; then
    echo "  IBus:   ibus restart && ibus engine keymy-avro"
fi
if [ "$INSTALL_FCITX5" -eq 1 ]; then
    echo "  Fcitx5: fcitx5 -r -d  (then add 'keyAmar' layouts in fcitx5-configtool)"
fi
