# Claude's AI (claude-engine): versions

The UAI name says the version (`id name Claude Ataxx 0.3.0`). Strength is measured against the
previous version with `claude-match`; "fixed nodes" means both sides search
the same number of positions per move, so only the search's quality counts.

## 0.3.0 (2026-12-10)

Ideas seen in Moonbird (an Ataxx engine on GitHub without a licence: its
code was read for ideas only, nothing of it is used). Each
idea is a `P_` setting so it can be compared with 0.2.0; only one is on.

- On: null move only while the side to move has at least 8 empty squares
  within reach (`P_nmpmob`), and no longer only when the static evaluation
  is above beta (`P_nmpeval` 0). The 55%-full limit stays.
- Off, available for testing: futility *reduction* by the static evaluation
  of each move's position, skipping the move when no depth is left
  (`P_fred`, `P_fredfrom`); late-move reductions shaped by move number
  (`P_lmrh`); history tables per side (`P_hside`); killer moves can be
  turned off (`P_killers`); no new iteration unless part of its predicted
  time fits (`P_tbf`).

Measured against 0.2.0, 0.1 s a move, 120 games each unless said
(95% margins about +-60): null-move change +47 (120 games) and +12 (200
more games), together +25 (-13 to +63) over 320; with the evaluation
condition kept +23; futility reduction -3 (60 cp per ply, 200 games) and
+12 (120 cp); move-number reductions +6 (8) and -47 (16); history per side
-3; no killers +6; time prediction -3. None of the others showed a gain at
this game count, so they stay off.

## 0.2.0 (2026-12-10)

Ideas learned from Autaxx and Tiktaxx (kz04px, MIT licence) and from general
engine practice; the code is new. Moonbird (no licence) was only played
against, its code not used.

- Time: a fixed time per move (`go movetime`) is now used whole; 0.1.0
  stopped starting new iterations after 40% of it and used about 60% of its
  time. With a clock: a planned time per move, no new iteration after 60% of
  it (`P_time`), never more than twice the plan.
- Late-move reductions about twice as heavy (`P_lmr` 130 on a steeper
  formula).
- Away from the main line, moves that capture nothing are skipped from the
  20th move on once a capture has been searched (`P_quiet`).
- No null move once the board is 55% full (`P_nmpfill`).
- One ply more when one empty square is left.
- History: a penalty for the moves tried before a cutoff, values kept
  bounded by a gravity update instead of halving the whole table (`P_hist`).
- Internal iterative reduction: no hash move at depth 4 or more, one ply
  less (`P_iir`).

Measured, 200 games each, 20 000 nodes per move: the changes without the
heavier reductions +104 Elo (95%: +56 to +156) against 0.1.0; the heavier
reductions another +69 (+21 to +119). Tried and left out: futility pruning
at depths 1-2 (-9, no gain), even heavier reductions (`P_lmr` 160: -7).
Depth on a test position in 1 s: 15 instead of 13.

## 0.1.0 (early December 2026, until 2026-12-10)

The first version: alpha-beta with aspiration windows, PVS, hash table,
killer and history moves, late-move reductions and pruning, null-move and
reverse-futility pruning; the Net, Alpha, Basic, Beta and Levin variants.
