# SlimeWar 1.4 beta (2007)

The original SlimeWar: an Ataxx game for Windows, written in C with Allegro 4
and Dev-C++ by Michael Levin in 2006–2007 as an undergraduate thesis at the
Università della Calabria.

- `SlimeWar.exe`: the game (Windows; it also runs under Wine). Settings are
  `ram.ini` (memory for the AI, in MB) and `image.ini` (the picture folder).
- `src/`: its C source (Dev-C++ project `Ataxx.dev`). The AI is `compy1.c`
  and `compy2.c`; `compy3.c` was an experiment the game never used.
- `Uni Thesis.pdf`: the thesis.
- `SlimeWar - An Ataxx Clone - Instructions.pdf`: the manual.
- `frog/`, `rules.bmp`, `rules24.bmp`: the game's pictures.

Changed from the 2007 download: the game logs and the compiler's object files
are left out, and so are pictures that were not the author's own: the
Chrono Trigger sprites the game used by default and a photo used as the
frogs' board square. `image.ini` now names `frog/` instead of the missing
`crono/`; where a picture is missing the game draws a simple stand-in (green
triangles for the board).

The 2026 version of the game, with the same AI ported to Rust as Mike 2007,
is the rest of this repository.
