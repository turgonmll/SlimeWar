#!/usr/bin/env python3
"""UAI conventions shared with the other Ataxx programs (libataxx, Autaxx,
Tiktaxx, cuteataxx), checked on each engine given on the command line:

  - x moves first and is "black": its clock is btime/binc, o's wtime/winc.
  - after a position command that fails (bad FEN, illegal move) there is no
    position, and go answers "bestmove 0000" instead of a move for an older
    position.

  python3 -I tests/uai_conventions.py build/mike-engine build/claude-engine ...
"""
import os
import subprocess
import sys
import time


class Engine:
    def __init__(self, path):
        self.p = subprocess.Popen([path], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  text=True, bufsize=1)

    def send(self, line):
        self.p.stdin.write(line + "\n")
        self.p.stdin.flush()

    def read_until(self, prefix, timeout=60):
        """Return all lines up to and including the first one starting with prefix."""
        lines, end = [], time.monotonic() + timeout
        while time.monotonic() < end:
            line = self.p.stdout.readline()
            if not line:
                raise RuntimeError("engine exited")
            line = line.rstrip("\n")
            lines.append(line)
            if line.startswith(prefix):
                return lines
        raise RuntimeError(f"timeout waiting for {prefix!r}")

    def ready(self):
        self.send("isready")
        self.read_until("readyok")

    def close(self):
        try:
            self.send("quit")
            self.p.wait(timeout=5)
        except Exception:
            self.p.kill()


failures = []


def check(engine, name, ok, detail=""):
    if not ok:
        failures.append(f"{engine}: {name}: {detail}")


def bestmove(e, go, timeout=30):
    t = time.monotonic()
    e.send(go)
    line = e.read_until("bestmove", timeout=timeout)[-1]
    return line.split()[1], time.monotonic() - t


def test(path):
    name = os.path.basename(path)
    e = Engine(path)
    e.send("uai")
    e.read_until("uaiok")
    e.ready()

    # Each side gets 0.3 s on its own clock and 10 minutes on the other's.
    # Reading the wrong clock means thinking for many seconds.
    for position, side, go in (("startpos", "x", "go btime 300 wtime 600000"),
                               ("startpos moves g2", "o", "go btime 600000 wtime 300")):
        e.send(f"position {position}")
        mv, took = bestmove(e, go)
        check(name, f"{side} uses its own clock", took < 3 and mv != "0000",
              f"'{go}' with {side} to move took {took:.1f}s, answered {mv}")

    for bad in ("fen this is not a fen", "startpos moves a7a4"):
        e.send(f"position {bad}")
        mv, _ = bestmove(e, "go movetime 100")
        check(name, "no move after a failed position", mv == "0000",
              f"'position {bad}' then go answered {mv}")

    # a good position afterwards works again
    e.send("position startpos")
    mv, _ = bestmove(e, "go movetime 100")
    check(name, "position works after a failed one", mv != "0000", f"answered {mv}")
    e.close()


def main():
    t = time.monotonic()
    for path in sys.argv[1:]:
        test(path)
    for f in failures:
        print(f"FAIL {f}")
    print(f"uai conventions: {len(sys.argv) - 1} engines, {len(failures)} failure(s), "
          f"{time.monotonic() - t:.1f}s")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
