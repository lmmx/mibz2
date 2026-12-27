#!/usr/bin/env python3
"""bench-stream-shared-i9, the cells `bench/release_preflight.py` does not have:
`i9.py run OUT INPUTS BIN_default BIN_jcc32`, `i9.py score OUT`. The decodes, counts and tables are
`placement/i9.py`'s; README.md beside this file holds the cells, the rule and the predictions, frozen
before any data."""
import importlib.util, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("placement_i9", HERE.parent / "placement/i9.py")
placement = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(placement)

PRIMARY = placement.PRIMARY
TEXT = ["text-x1", "text-x8"]
COUNTS = [8, 10, 12, 16, 20]
ROUNDS = {"text-x1": 48, "text-x8": 24}
placement.first.T975[23] = 2.069  # (the t for 24 pairs)
# (build, placement, threads, inputs); every cell leaves the scheduler all CPUs
placement.CELLS = [
    ("default", "all", t, PRIMARY + TEXT + ["mixed"] + ["pattern", "random"] * (t in (8, 10, 20)) + ["zeros"] * (t == 10))
    for t in COUNTS
] + [("jcc32", "all", 10, PRIMARY + TEXT + ["pattern", "mixed"])]
placement.rounds = lambda place, n: ROUNDS.get(n, 12)


def admits(primary, guards):
    """Why a count fails, or "": intervals [ratio, low, high] of the new reader's wall over today's"""
    if max(v[2] for v in primary) > 0.95:
        return "a primary's gain is under 5%"
    gain = 1 - min(v[2] for v in primary)
    for n, v in guards:
        if v[0] > 1.05 or (n in TEXT and v[1] > 1 and gain < 3 * (v[0] - 1)):
            return f"{n} {v[0]:.3f}"
    return ""


def verdict(c):
    """`c[(build, "all", threads, input)]` = the new reader over today's, wall [ratio, low, high]"""
    why = {}
    for t in COUNTS:
        mine = [(k[3], v) for k, v in c.items() if k[2] == t]
        why[t] = admits([v for n, v in mine if n in PRIMARY], [(n, v) for n, v in mine if n not in PRIMARY])
    return [f"{t}: {w or 'passes'}" for t, w in why.items()], "REJECT" if any(why.values()) else "ACCEPT"


placement.verdict = verdict
grid, rounds, score, first = placement.grid, placement.rounds, placement.score, placement.first

if __name__ == "__main__":
    if sys.argv[1] == "run":
        placement.run(Path(sys.argv[2]), Path(sys.argv[3]), {"default": sys.argv[4], "jcc32": sys.argv[5]})
    else:
        score(Path(sys.argv[2]))
