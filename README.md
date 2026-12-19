# SlimeWar

An Ataxx game. SlimeWar was written in C in 2006–2007 as an undergraduate
thesis (Università della Calabria); that game, its source and the thesis are
in [`original-2007/`](original-2007/). This is its 2026 version: a new game
window in Rust (egui) for Linux, Windows and Android, the 2007 AI ported to
Rust as **Mike 2007** (`mike2007/`), and Claude's own AIs (`claude-ai/`).
The menu offers Mike 2007, Claude Net and Sprout (an easy opponent in three
levels) on boards up to 64 squares; on bigger ones (up to 12×12) Atlas and
Sprout.

Ataxx: each turn a slime either **clones** into an adjacent empty square or
**jumps** two squares away (leaving its square). Enemy slimes next to where it
lands turn to your colour. Most slimes when the board fills up wins. (Ataxx
itself has no special name for its pieces.)
SlimeWar adds a draw on threefold repetition and boards from 2×2 to 12×12.

## Run it (Linux)

Needs make and Rust. Rust installs into your home folder, no sudo:
`curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`

```
make                 # builds build/slimewar (window), build/mike-engine (Mike 2007)
                     # and build/claude-engine (Claude Net, Atlas, Sprout)
build/slimewar
```

`make linux` packs the three programs as `build/SlimeWar-linux.tar.gz`
(the download on the releases page; needs glibc 2.35 or newer, e.g. Ubuntu
22.04 or Debian 12).

`./install.sh` installs it for your user (`slimewar` command plus a menu entry
under Games); `./install.sh --uninstall` removes it.

The window looks for each engine next to itself first, then on the PATH;
`--engine PATH` and `--claude-engine PATH` name them directly.
`./play.sh` runs `build/slimewar` with its settings and game logs kept in
`play/` in this folder (git-ignored) instead of `~/.local/state/slimewar`.

## Windows

`make windows` cross-builds the three programs on Linux (needs `mingw-w64`
and `rustup target add x86_64-pc-windows-gnu`) and packs them into
`build/SlimeWar-windows.zip`. On Windows: unzip, double-click `slimewar.exe`.
Nothing to install; `mike-engine.exe` and `claude-engine.exe` must stay
in the same folder.

## Android

`make android` builds `build/SlimeWar.apk` (64-bit ARM phones, Android 8 or
newer) with command-line tools only: no Android Studio, Gradle or emulator.
`make android-install` also installs it on a phone plugged in over USB (USB
debugging on) and starts it. The app is the same window with both AIs built
in (they run on a thread, not as separate programs): Claude's, and **Mike
2007**, the 2007 AI ported to Rust (`mike2007/`, see below). On a phone held upright the players are shown above the board,
and Menu, Undo, Redo and Move now/Continue are buttons along the bottom; the
back button opens or closes the menu.

One-time setup (about 4 GB in `~/Android/Sdk`):
- `rustup target add aarch64-linux-android`
- the Android command-line tools from developer.android.com, unpacked as
  `~/Android/Sdk/cmdline-tools/latest`, then
  `~/Android/Sdk/cmdline-tools/latest/bin/android --no-metrics sdk install platform-tools build-tools/36.1.0 platforms/android-36 ndk/30.0.16248370`
  (accept Google's license when asked)
- `sudo apt install android-sdk-platform-tools-common` (lets adb reach the phone)

The first build makes a signing key, `~/.secrets/personal/slimewar-android.keystore`,
and its password next to it (`slimewar-android.pass`).
Keep it: an update installs over the old app only when signed with the same
key (otherwise uninstall the old app first).
Logs and settings are in the app's own storage. Messages and crashes:
`adb logcat -s slimewar`.

## Playing

The menu (Esc) sets each player to Human, Easy, Medium, Hard or Custom,
and the board size. Easy, Medium and Hard are the three Sprout levels;
Custom offers every AI that plays the board size, with its time and depth
per move (not for Sprout, which answers at once): the time slider snaps to
round values from 0.01 s to 10 minutes, and clicking the number lets you
type any time up to an hour; depth goes from 1 to 25 or "No limit", where
the time alone decides (each engine stops at its own maximum: Mike 2007 25,
Claude Net 120, Atlas 64). A new game starts with Medium against a human. The side panel numbers
moves as Ataxx notation does (like chess: x's move and o's reply are move
1); the 2007 game counted every single move as a "turn", and
`wonlog.txt` keeps that count.
When a game ends, **Play again** and **Swap sides** start the next one. Sprout's moves appear
after a short pause (0.7 s) so they do not snap onto the board; **F**
shows them at once, and each Sprout player's "Pause a moment before
moving" box in the New Game dialog turns the pause off. Quit closes the
game at once (no "Are you sure?"). The side panels say who plays (e.g. "Medium", or
"Claude Net 0.3.0, 0.5 s, depth 5").
Click a slime, then a square up to two steps away (dots show where it can
go). **U** undo, **R** redo, **D** continue from here after undoing, **F**
make the computer move now, **F1** rules, **Ctrl+Q** quit, **Ctrl +/-** zoom.
The View menu has the animation (off, conversions only, full), the slimes'
look (Jelly, Ink or Retro) and dark/light mode. Settings are
remembered.

The **Jelly** slimes, their board squares and the program icons (2026, the
default) are Claude's work: `art/` is a small ray tracer that computes them
from formulas, with no pictures or outside art going in. Player 1 is apricot
with a curled tip and a cheerful face, player 2 blue with two horns and a sly
one, so shape tells them apart as well as colour. They hop (one hop per
square), squash, blink and, when selected, open their mouths and bob;
with animation off they keep still. `make art` renders them again into
`assets/jelly/`, `assets/icon.png` and `android/res/` (about 2 minutes);
`cargo run --release -p slimewar-art -- --draft FOLDER` makes a quick rough
set elsewhere.

`make art` renders all the looks (add `--ink` or `--retro` to the cargo
command for one only).

**Ink** (`assets/ink/`, `art/src/ink.rs`, Claude's too) is flat: black and
vermilion ink on paper. Nothing travels or stretches: ink soaks in where a
move arrives, dries up where a jump left, and takes over the other colour.
The selected blot gets a brushed ring.

**Retro** (`assets/retro/`, `art/src/retro.rs`, Claude's too) is pixel art
in the manner of early-1990s Japanese arcade games and anime, after the 1990
Ataxx: glossy red and blue slimes with black outlines, cel shading with
dithered steps and a painted highlight, teal marble squares in gold frames
with stars at the corners, a night sky behind the board. Moves are shown in
steps of 1/12 s like cels: a crouch, a jump in an arc, a splash; captured
slimes melt into a puddle and rise again in the new colour.

Logs: `~/.local/state/slimewar/log/` (the computer's thoughts, one file per
game) and `~/.local/state/slimewar/wonlog.txt` (one line per finished game, in
the 2007 format). On Windows: `%LOCALAPPDATA%\SlimeWar\`.

Options: `--skin jelly` (or `ink`, `retro`), `--engine PATH`, `--engine1 PATH`, `--engine2 PATH`,
`--claude-engine PATH` (let any UAI Ataxx engine play either side).

## How it fits together

```
gui/         the game window (Rust, egui): rules, game history, animation,
             runs the AIs as separate processes; the pictures in assets/
             are built into it
mike2007/    Mike 2007: the 2007 AI ported from C to Rust, with its bugs
             fixed: mike-engine (UAI), built into the Android app
claude-ai/   Claude's own AIs (Rust): claude-engine (Claude Net, Atlas for
             big boards, Sprout), plus claude-match, which plays its
             variants against each other
android/     the Android app: gui/ with both AIs built in, as one native
             library (no Java); build.sh makes the APK
art/         renders the Jelly, Ink and Retro looks and the icons (make art)
assets/      the slimes' pictures; fonts/ is Noto Sans (SIL Open Font License, OFL.txt)
tests/       UAI conventions, a match runner for any two UAI engines,
             xvfb-gui.sh (runs the window on a virtual display)
original-2007/  the 2007 game as released (SlimeWar 1.4 beta for Windows):
             its C source, the program, the manual and the thesis
```

The five Rust parts (gui, claude-ai, mike2007, android, art) are one Cargo
workspace (`Cargo.toml` at the top): one `target/` build folder, one
`Cargo.lock`, one `rustfmt.toml`. The window is built with the `release`
profile; the AI programs with `engine` (the same plus `panic = "abort"`, so a
crashed search ends the program instead of leaving it hanging), into
`target/engine/`. Plain `cargo build`/`cargo test` at the top cover all but
the Android crate and `art`.

`original-2007/` is the 2007 release as it was, without its game logs,
compiler leftovers and pictures that were not the author's (the Chrono
Trigger sprites it shipped with, and a photo used as the frogs' board).
See `original-2007/README.md`.

The AIs are stand-alone programs speaking **UAI** (the Ataxx version of the
UCI protocol chess engines use): text commands on stdin, answers on stdout.
Try one by hand:

```
$ build/mike-engine
position startpos
go depth 6
info depth 1 score cp 100 nodes 1 time 0
...
bestmove b7
```

`mike-engine` option: `setoption name Memory value <MB>` (the AI's memory
pool, default 256; the 2007 `ram.ini` said 800). Extra commands: `d` shows
the board, `perft N` counts move sequences. For `claude-engine` the window
sends `setoption name Variant value net|sprout|sprout-medium|sprout-hard`.

## The AIs

- **Mike 2007** (`mike2007/`): the 2007 AI from the thesis, ported to Rust
  with a few bugs fixed. Boards up to 64 squares.
- **Claude Net** (`claude-ai/`): Claude's own AI, an alpha-beta search with a
  small trained neural network for 7×7. Its versions are in
  `claude-ai/CHANGES.md`.
- **Atlas**: Claude's AI for big boards (over 64 squares).
- **Sprout**: an easy opponent for people, in three levels (Easy, Medium,
  Hard) plus a custom one.

They speak UAI, so they also work with other Ataxx programs (tried with
Autaxx, Tiktaxx and cuteataxx), and the window can play any UAI engine.

## Tests

`make test` checks the rules, the AIs and the window's engine connection
(no window opens). `tests/match.py` plays two engines against each other;
`tests/xvfb-gui.sh` runs the window on a virtual display.

## License

GNU GPL v2 or later (`COPYING`).
