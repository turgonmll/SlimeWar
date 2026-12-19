#!/usr/bin/env bash
# Build SlimeWar and install it for the current user (no sudo needed).
#   ./install.sh               install into ~/.local (adds a menu entry under Games)
#   ./install.sh --uninstall   remove it again (your logs in ~/.local/state/slimewar stay)
# Needs: make and Rust (see README.md).
set -euo pipefail
PREFIX="${PREFIX:-$HOME/.local}"
cd "$(dirname "$0")"

if [ "${1:-}" = "--uninstall" ]; then
    rm -f "$PREFIX/bin/slimewar" "$PREFIX/bin/mike-engine" "$PREFIX/bin/slimewar-engine" "$PREFIX/bin/claude-engine" \
          "$PREFIX/share/applications/slimewar.desktop" \
          "$PREFIX/share/icons/hicolor/128x128/apps/slimewar.png"
    rm -rf "$PREFIX/share/slimewar"   # sprites, from installs before 2026-12
    echo "SlimeWar removed from $PREFIX"
    exit 0
fi

make
install -Dm755 build/slimewar "$PREFIX/bin/slimewar"
install -Dm755 build/mike-engine "$PREFIX/bin/mike-engine"
rm -f "$PREFIX/bin/slimewar-engine"   # the 2007 C engine, installed before 2026-12-10
install -Dm755 build/claude-engine "$PREFIX/bin/claude-engine"
install -Dm644 assets/icon.png "$PREFIX/share/icons/hicolor/128x128/apps/slimewar.png"
rm -rf "$PREFIX/share/slimewar"   # the sprites are now inside the program
mkdir -p "$PREFIX/share/applications"
cat > "$PREFIX/share/applications/slimewar.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=SlimeWar
Comment=Ataxx game (2007 university project)
Exec=$PREFIX/bin/slimewar
Icon=slimewar
StartupWMClass=slimewar
Categories=Game;BoardGame;
Terminal=false
DESKTOP
echo "Installed: run 'slimewar' or find SlimeWar under Games in the menu."
