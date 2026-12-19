#!/bin/sh
# Run the game window on a private virtual display (Xvfb :99) for testing,
# never on the real desktop. Settings and logs go to a temporary folder.
#   tests/xvfb-gui.sh [slimewar options]     then, e.g.:
#   DISPLAY=:99 xdotool mousemove 229 464 click 1
#   DISPLAY=:99 import -window root -crop 900x680+0+0 shot.png
# Keys need the window focused first: DISPLAY=:99 xdotool search --name SlimeWar windowfocus
# Needs: sudo apt install xvfb xdotool imagemagick
ROOT=$(cd "$(dirname "$0")/.." && pwd)
TMP=${SLIMEWAR_TEST_DIR:-${TMPDIR:-/tmp}/slimewar-xvfb}
mkdir -p "$TMP"
if ! xdpyinfo -display :99 >/dev/null 2>&1; then
    Xvfb :99 -screen 0 1280x1024x24 -nolisten tcp >"$TMP/xvfb.log" 2>&1 &
    sleep 1
fi
unset WAYLAND_DISPLAY
export DISPLAY=:99 XDG_STATE_HOME="$TMP/state" XDG_DATA_HOME="$TMP/data" XDG_CONFIG_HOME="$TMP/config"
exec "$ROOT/build/slimewar" "$@"
