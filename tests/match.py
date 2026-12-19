#!/usr/bin/env python3
"""
Play AI-vs-AI matches between two UAI engines (the automated version of the
2006 wonlog.txt runs). No window. Each opening is played twice with colours
swapped, so neither side gets the luckier start.

Examples (build the engines first with `make`):
  # Mike 2007 against Claude Net, 0.1 s per move
  tests/match.py --games 20

  # Mike 2007 thinking 0.1 s against Mike 2007 searching to a fixed depth 3
  tests/match.py --engine2 build/mike-engine --go2 "depth 3"

  # against another UAI Ataxx engine
  tests/match.py --engine2 /path/to/other-engine

Game end: a side has no slimes, neither side can move, the board is full,
the same position occurs a third time with the same side to move (SlimeWar's
draw rule), or --max-plies is reached (scored by slime count).
"""
import argparse
import random
import subprocess
import sys

DIRS = [(dx, dy) for dx in range(-2, 3) for dy in range(-2, 3) if (dx, dy) != (0, 0)]


class Board:
    def __init__(self, w, h):
        self.w, self.h = w, h
        self.cells = [["."] * w for _ in range(h)]
        self.cells[0][0] = self.cells[h - 1][w - 1] = "x"
        self.cells[0][w - 1] = self.cells[h - 1][0] = "o"
        self.side = "x"

    def fen(self):
        rows = []
        for row in self.cells:
            out, run = "", 0
            for c in row:
                if c == ".":
                    run += 1
                else:
                    out += (str(run) if run else "") + c
                    run = 0
            rows.append(out + (str(run) if run else ""))
        return "/".join(rows) + f" {self.side} 0 1"

    def count(self, s):
        return sum(row.count(s) for row in self.cells)

    def moves(self, s):
        out = []
        for y in range(self.h):
            for x in range(self.w):
                if self.cells[y][x] != ".":
                    continue
                clone = False
                for dx, dy in DIRS:
                    fx, fy = x + dx, y + dy
                    if 0 <= fx < self.w and 0 <= fy < self.h and self.cells[fy][fx] == s:
                        if max(abs(dx), abs(dy)) == 1:
                            clone = True
                        else:
                            out.append(self.name(fx, fy) + self.name(x, y))
                if clone:
                    out.append(self.name(x, y))
        return out

    def name(self, x, y):
        return f"{chr(97 + x)}{self.h - y}"

    def square(self, text):
        return ord(text[0]) - 97, self.h - int(text[1:])

    def play(self, move):
        s, other = self.side, "o" if self.side == "x" else "x"
        if move != "0000":
            # "c3" is a clone, "a1c3" a jump: a jump has a second letter
            i = next((k for k in range(1, len(move)) if move[k].isalpha()), None)
            if i:  # jump
                fx, fy = self.square(move[:i])
                tx, ty = self.square(move[i:])
                self.cells[fy][fx] = "."
            else:
                tx, ty = self.square(move)
            self.cells[ty][tx] = s
            for dx in (-1, 0, 1):
                for dy in (-1, 0, 1):
                    x, y = tx + dx, ty + dy
                    if 0 <= x < self.w and 0 <= y < self.h and self.cells[y][x] == other:
                        self.cells[y][x] = s
        self.side = other


class Engine:
    def __init__(self, path, options):
        self.p = subprocess.Popen([path], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  text=True, bufsize=1)
        self.name = path
        self.send("uai")
        for line in self.lines("uaiok"):
            if line.startswith("id name "):
                self.name = line[8:]
        for opt in options:
            k, v = opt.split("=", 1)
            self.send(f"setoption name {k} value {v}")
        self.send("isready")
        self.lines("readyok")

    def send(self, s):
        self.p.stdin.write(s + "\n")
        self.p.stdin.flush()

    def lines(self, until):
        out = []
        while True:
            line = self.p.stdout.readline()
            if not line:
                sys.exit(f"engine {self.name} exited")
            out.append(line.strip())
            if out[-1].startswith(until):
                return out

    def bestmove(self, fen, go):
        self.send(f"position fen {fen}")
        self.send(f"go {go}")
        return self.lines("bestmove")[-1].split()[1]

    def close(self):
        self.send("quit")
        self.p.wait()


def play_game(board, players, gos, max_plies):
    """players/gos are indexed by side: 0 = x, 1 = o. Returns (result, plies, x, o)."""
    seen = {}
    for ply in range(max_plies):
        x, o = board.count("x"), board.count("o")
        mine = board.moves(board.side)
        theirs = board.moves("o" if board.side == "x" else "x")
        if x == 0 or o == 0 or (not mine and not theirs):
            break
        key = board.fen()
        seen[key] = seen.get(key, 0) + 1
        if seen[key] >= 3:
            return "repetition", ply, x, o
        if not mine:
            board.play("0000")
            continue
        i = 0 if board.side == "x" else 1
        move = players[i].bestmove(board.fen(), gos[i])
        if move not in mine:
            sys.exit(f"{players[i].name} played illegal move {move} in {board.fen()}")
        board.play(move)
    x, o = board.count("x"), board.count("o")
    return ("x" if x > o else "o" if o > x else "draw"), ply, x, o


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--engine1", default="build/mike-engine")
    ap.add_argument("--engine2", default="build/claude-engine")
    ap.add_argument("--opt1", action="append", default=[], help="engine option, e.g. Memory=64")
    ap.add_argument("--opt2", action="append", default=[])
    ap.add_argument("--go1", default="movetime 100", help='search limit, e.g. "depth 4"')
    ap.add_argument("--go2", default="movetime 100")
    ap.add_argument("--games", type=int, default=10, help="number of games (rounded up to even)")
    ap.add_argument("--size", default="7x7", help="board WIDTHxHEIGHT, 2..12")
    ap.add_argument("--opening-plies", type=int, default=4, help="random moves before the engines take over")
    ap.add_argument("--max-plies", type=int, default=400)
    ap.add_argument("--seed", type=int, default=1)
    a = ap.parse_args()

    w, h = map(int, a.size.lower().split("x"))
    rng = random.Random(a.seed)
    e1, e2 = Engine(a.engine1, a.opt1), Engine(a.engine2, a.opt2)
    label1 = f"A ({' '.join(a.opt1) or 'default'}, {a.go1})"
    label2 = f"B ({' '.join(a.opt2) or 'default'}, {a.go2})"
    score = {"A": 0.0, "B": 0.0}
    wins = {"A": 0, "B": 0, "draw": 0}
    pairs = (a.games + 1) // 2

    for pair in range(pairs):
        opening = Board(w, h)
        for _ in range(a.opening_plies):
            m = opening.moves(opening.side)
            opening.play(rng.choice(m) if m else "0000")
        for swap in (False, True):
            board = Board(w, h)
            board.cells = [row[:] for row in opening.cells]
            board.side = opening.side
            # x is player 1 (Crono). A plays x in the first game of a pair.
            players = (e2, e1) if swap else (e1, e2)
            gos = (a.go2, a.go1) if swap else (a.go1, a.go2)
            names = ("B", "A") if swap else ("A", "B")
            result, plies, x, o = play_game(board, players, gos, a.max_plies)
            if result in ("x", "o"):
                winner = names[0] if result == "x" else names[1]
                score[winner] += 1
                wins[winner] += 1
            else:
                score["A"] += 0.5
                score["B"] += 0.5
                wins["draw"] += 1
                winner = result
            print(f"game {2 * pair + swap + 1}: x={names[0]} o={names[1]}  {winner:10} "
                  f"slimes {x}-{o}, {plies} plies")
    games = 2 * pairs
    print(f"\n{label1}\n  vs\n{label2}")
    print(f"A {score['A']:.1f} - B {score['B']:.1f}  (A wins {wins['A']}, B wins {wins['B']}, "
          f"draws {wins['draw']}, {games} games)")
    e1.close()
    e2.close()


if __name__ == "__main__":
    main()
