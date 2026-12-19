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

### Other people's Ataxx programs

UAI has no written specification; it is what the Ataxx engine community's
programs do. On 2026-12-10 all three engines here were tried with two of
them from GitHub, both by kz04px (MIT licence): the engines **Autaxx** and
**Tiktaxx** and the match runner **cuteataxx** (built from source in a scratch
folder, not kept here). Everything works both ways: the 2007 engine and
`claude-engine` play in cuteataxx, and Autaxx and Tiktaxx play in the window
with `--claude-engine PATH` (they then sit in the "Claude" entries). The
conventions found, which all three engines and the window now follow:

- x moves first and is "black": its clock is `btime`/`binc`, o's is
  `wtime`/`winc` (the engines here had it the other way round until then).
- The program running an engine sends `isready` before the first position;
  Autaxx and Tiktaxx ignore everything until then (the window did not send
  it and they froze).
- After a `position` command that fails (bad FEN, illegal move) there is no
  position and `go` answers `bestmove 0000`.

Not supported here: blocked squares (`-` in a FEN), which the other programs
allow. None of cuteataxx's opening lists use them.

Short results at 250 ms per move (cuteataxx, `ply2` openings): the 2007 AI
lost 0-20 to Autaxx; Claude Net drew 2-2 with Autaxx and won 4-0 against
Tiktaxx, using about 60% of its time. On a 5 s + 50 ms clock Autaxx beat
Claude Net 2-0. Tiktaxx often thinks longer than `movetime` allows and loses
on time in cuteataxx unless the timeout margin is large.

## Mike 2007 (mike2007/)

Michael Levin's 2007 AI (`original-2007/src/compy2.c`), rewritten in Rust
(2026-12-07) so the Android app can carry it; since 2026-12-10 it is what the
game plays on every system. Same design as the 2007 compy2 (`maiid.rs`):
alpha-beta with iterative deepening on bitboards, keeping every node's move
list and scores from one iteration to the next to order the moves
(memory-assisted internal iterative deepening) in a memory pool; one ply
above the leaves it adds the best single move's gain. It works up to 64
squares. The 2007 compy1 (plain alpha-beta for bigger boards) was dropped on
2026-12-10, so Mike 2007 plays boards of up to 64
squares; on a bigger one `mike-engine` says so and answers `bestmove 0000`,
and the window offers Atlas there instead. The old `Engine` option is
accepted and ignored.

Checked against the 2007 golden results: with 256 MB, compy2 made the same
move with the same score and the same number of positions searched in 260 of
267 searches; the other 7 differ only because of the fixes below (with the
no-move fix undone, all but one match, and that one overflowed the 2007 pool).
Fixed: compy1's `alpha = val` outside its `if` (missing braces); compy2's
jumps wrapping around row ends on boards narrower than 5 columns; 224 wasted
move slots per node and a pool that stayed "full" until the next move; a
no-move position scored -110 when an iteration came back to it; compy1 not
stopping when its time ran out in the middle of an iteration. Still as in
2007: a side without moves is scored as if the game ended, and the search
does not know about the repetition draw. (The compy1 fixes above are in the
port's history; compy1 itself is gone.)

## Claude's AI (claude-ai/)

In December 2026 the author asked Claude to write its own Ataxx AI, as strong as
it can make it, for the standard 7×7 board. It was started
without any knowledge of how the 2007 AI works. It shares only the UAI
protocol with the 2007 engine; its rules were checked against published
Ataxx perft numbers.

In the window's New Game screen each computer player picks an AI. Up to 64
squares: Mike 2007 (`mike-engine`), Claude Net (shown with its version,
e.g. "Claude Net 0.3.0") and the three Sprout levels; above 64 squares:
Atlas and Sprout. Only AIs that play the chosen size are listed, and a player
set to Mike 2007 or Claude Net gets Atlas when the board grows past 64
squares (and Claude Net when it shrinks again). Claude Net, Atlas and Sprout
are all `claude-engine`. Variants (UAI option `Variant`; the window offers
net, atlas and sprout):

- **Claude Net** (the default): the Alpha search with a trained evaluation
  network (`claude-ai/src/nnue.rs`, built in from `claude-ai/nets/default.nn`)
  on 7×7; Alpha's evaluation on other boards.
- **alpha**: alpha-beta search (iterative deepening, PVS, hash table,
  killer and history move order, late-move reductions); evaluation = piece
  count plus who can gain most on the next move.
- **basic**: the same search, piece count only.
- Alpha and Basic were in the window until 2026-12-10, when they were
  dropped from it because Net beats both; they stay in the engine as
  yardsticks for `claude-match`. Also not in the window: **beta** (Alpha
  plus a penalty for pieces the opponent can reach) and **levin** (Net plus
  search ideas from the 2007 AI and its thesis, see `claude-ai/src/search.rs`).

**Atlas** (`Variant` value `atlas`, `claude-ai/src/atlas.rs`) is Claude's AI
for big boards, where the bitboard searches (Claude Net, Mike 2007) cannot
go: a small alpha-beta search on an array board (iterative deepening, moves
ordered by what they win at once, late moves that capture nothing skipped,
Claude Alpha's evaluation). It reaches about depth 3 in half a second on a
crowded 12×12 board. It plays any size; above 64 squares it takes the
place of Mike 2007 and Claude Net, and under Custom it can also be chosen on
small boards (for testing). It replaced a one-move greedy player and the
2007 compy1 on 2026-12-10. Claude Net given a big board says so and lets Atlas play.

**Sprout** is a separate opponent for people in three levels, also inside
`claude-engine` (`Variant` values `sprout`, `sprout-medium`, `sprout-hard`;
`claude-ai/src/sprout.rs`) but not part of Claude Net or its versions. It
plays on every board size (on Atlas's array board). It
plays like a beginner rather than a weakened engine: it notices captures and
moves near the opponent's last move but only some of the others, judges
moves a little randomly, and never misses a move that wins at once. Easy
looks at its own move and only sometimes at the opponent's answer (so it
leaves holes after jumps now and then). Medium and Hard read 3 and 4 moves
ahead but, past the first move, follow only the moves that win about as
many pieces as the best one there, so they miss quiet moves, sacrifices and
slow threats. It answers at once; the window's Time and Depth settings do
not apply to it. **Sprout custom** (under Custom; `Variant` value `sprout-custom` with the
options `SproutNotice`, `SproutReply`, `SproutDepth`, `SproutLines`,
`SproutNoise`) lets you set the habits yourself: how often it notices an
ordinary move (0–100%), how many moves it reads ahead (1–5), how many
replies it follows each time (1–6), how often it checks your reply when it
reads only 1 move ahead, and how far off its judgement can be (0–5
slimes). It starts with Medium's values. At the strongest settings a move
takes up to about 1.6 s on a crowded 12×12 board. Sprout shares only the
board code with Atlas (moves on any size), not Atlas's search.
Measured on 7×7 (2026-12-10, 40 games each, wins; "greedy"
= Basic at depth 1, which takes the most pieces each move):

| Sprout | Result |
|---|---|
| Easy | 4 of 40 against greedy |
| Medium | 36 of 40 against Easy |
| Hard | 32 of 40 against Medium, 33 of 40 (2 draws) against Basic at depth 2; earlier version: 10 of 40 against Net at depth 3 |

`target/engine/claude-match alpha basic 200 100000 2` (built by `make`) plays 200
games (fixed nodes per move, 2 threads) and prints the score. First result
(2026-12-04, 100 games, 50 000 nodes per move): Alpha +78 =5 -17 against Basic;
beta against Alpha: +52 =2 -46, too few games to tell.

Versions: the UAI name carries the version (`Claude Ataxx 0.3.0`); what
changed in each and how much it gained is in `claude-ai/CHANGES.md`.

The network is trained from self-play: `claude-datagen` plays games and
writes the positions, `claude-train` fits the network to them (usage at the
top of `claude-ai/src/bin/datagen.rs` and `train.rs`). Long runs: 2 cores,
under 2 GB of RAM.

## Tests

`make test` (no window):

- **UAI conventions** (`tests/uai_conventions.py`, `mike-engine` and
  `claude-engine`): each side reads its own clock (x = `btime`), and a failed
  `position` gives `bestmove 0000`.
- **Mike 2007** (`cargo test` in `mike2007/`): perft with both move
  generators, legal moves, keeping to the time on 7×7 and 12×12.
- **window** (`cargo test` in `gui/`): the window's own rules give the same
  move counts as `mike-engine` on every test position (2×2 to 12×12,
  passes, finished games) and as `claude-engine` on those up to 64 squares;
  undo/redo, passes and the repetition draw; and its connection to an engine
  (answer, stop, missing engine, clean exit), using `claude-engine`.
- **Claude's AI** (`cargo test` in `claude-ai/`): perft against the published
  Ataxx move counts, move notation, captures, Sprout (whole games on 7×7
  and 10×10) and Atlas.

`tests/xvfb-gui.sh` runs the window on a virtual display (Xvfb) for testing
without touching the desktop.

Matches between any two UAI engines (by default Mike 2007 against Claude
Net): `tests/match.py --help`, for example

```
tests/match.py --games 20
tests/match.py --engine2 build/mike-engine --go2 "depth 3" --size 6x6
```

## Bugs found in the 2007 AI

Found while porting it (file names in `original-2007/src/`). Mike 2007
fixes 2, 3 and 4; 1, 6 and 7 are in compy1, which it does not include; 5 is
kept, so it plays as in 2007.

1. **compy1** (`startalpha`, `compy1.c`): `alpha = val;` is
   outside the `if` because of missing braces, so it runs for every move.
   compy1 is what plays on boards over 64 squares, which is probably why the
   manual says the computer is "far weaker" there.
2. **compy2's move generator** is wrong on boards narrower than 5 columns:
   the jump loop wraps around row ends, giving duplicate and wrong moves
   (shown by the perft test as a "known issue").
3. **compy2** reserves 1024 move slots per position but gives back
   `800 - num`, so 224 slots are wasted at every node and the memory pool
   runs out sooner than it should.
4. **memory pool**: `reducemem()` checks `extrapt + MEMBUF < memptr`, which
   is never true, so once the pool runs low it stays "full" until the next move.
5. **compy2** scores a position where the side to move has no move as final
   (its own comment says so), and the search knows nothing about the
   repetition draw, so it can repeat moves into a draw while winning.
6. **compy1** cannot be stopped in the middle of an iteration, so on big
   boards it can overrun its time limit.
7. The shared rules code (`getallmoves`, used by compy1) never generates a
   jump into a square that a clone could also reach. compy2 does.


## The 2026 game window (gui/) compared with 2007

Same game, same AI, same settings, same log formats. Differences:

- Menus, a side panel and dialogs instead of the full-screen menu; the
  window can be any size (the 2007 "Screen Size" switch is gone) and the
  squares stay square. The rules screen is text (F1) instead of a picture.
- The computer thinks in its own process, so the window never freezes.
  Esc stops its search; after the menu it starts again with its full time.
- Undo after a pass gives the move back to the right side (2007 assumed the
  sides always alternate). Clicking a move while reviewing undone moves
  plays on from there (2007 needed D first).
- The repetition draw compares positions with the same side to move,
  starting position included (2007 compared move numbers of the same
  parity, which is the same thing unless someone passed).
- A human's time counts from when their turn starts, after the animation.
- Settings are saved between runs; the sprites are inside the program.

## License

GNU GPL v2 or later (`COPYING`).
