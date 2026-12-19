#!/bin/sh
# Play SlimeWar from this folder (build it first with `make`), with settings
# and game logs kept in play/ here instead of ~/.local/state/slimewar.
#   ./play.sh [slimewar options]
set -e
ROOT=$(cd "$(dirname "$0")" && pwd)
export XDG_STATE_HOME="$ROOT/play/state" XDG_DATA_HOME="$ROOT/play/data"
mkdir -p "$XDG_STATE_HOME" "$XDG_DATA_HOME"
exec "$ROOT/build/slimewar" "$@"
