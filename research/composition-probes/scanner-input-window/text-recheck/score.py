#!/usr/bin/env python3
"""The frozen rule of bench-scanner-input-window-text-i9 (README.md):
`python3 score.py batch-0000.json .. batch-0007.json`, the files the cooperative runner archives.

The one re-run PERFORMANCE-POLICY section 2 allows a flagged primary loss: text at two threads,
window over copied, ROUNDS paired rounds. Its cell replaces the first run's; the first run's other
Wikidata and text cells (first-run.json) stay as measured, and bench/primary_tradeoff.py judges
them together.

INVALID: a missing, repeated, failed or unregistered run, or hashes that disagree.
UNRESOLVED: the interval's half-width is over MAX_HALF, so the run cannot tell a loss inside the
envelope from one outside it. CLEARED: no primary loss, or one the envelope delegates. STANDS:
the owner's decision. The share of late decodes is printed and decides nothing."""

import json
import math
import statistics
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[3] / "bench"))
import primary_tradeoff  # noqa: E402

ROUNDS = 640
ARMS = ("window", "copied")
Z95 = 1.964  # Student t, 639 degrees of freedom
MAX_HALF = 0.015
LATE = 1.12


def read(paths):
    """{arm: {round: sample}} over the archived batches."""
    runs = {arm: {} for arm in ARMS}
    for path in paths:
        for r in json.loads(Path(path).read_text())["samples"]:
            arm, rnd = r["arm"].split("@", 1)[0], r["round"]
            where = f"{arm} round {rnd}"
            if r.get("err") or r.get("termination") != "success":
                sys.exit(f"INVALID: {where}: {r.get('err') or r.get('termination')}")
            if arm not in ARMS or Path(r["file"]).stem != "text" or r["threads"] != 2:
                sys.exit(f"INVALID: {where}: not registered")
            if type(rnd) is not int or not 0 <= rnd < ROUNDS:
                sys.exit(f"INVALID: {where}: not a registered round")
            if rnd in runs[arm]:
                sys.exit(f"INVALID: {where}: repeated")
            wall = r.get("wall")
            if not r.get("hash") or type(wall) not in (int, float) or not 0 < wall < math.inf:
                sys.exit(f"INVALID: {where}: wall or hash")
            runs[arm][rnd] = r
    return runs


def main(paths):
    runs = read(paths)
    a, b = (runs[arm] for arm in ARMS)
    if any(set(runs[arm]) != set(range(ROUNDS)) for arm in ARMS):
        sys.exit(f"INVALID: {len(a)} and {len(b)} runs, not {ROUNDS} pairs")
    if len({r["hash"] for arm in ARMS for r in runs[arm].values()}) != 1:
        sys.exit("INVALID: hashes disagree")
    logs = [math.log(a[r]["wall"] / b[r]["wall"]) for r in range(ROUNDS)]
    mean = statistics.fmean(logs)
    half = Z95 * statistics.stdev(logs) / math.sqrt(ROUNDS)
    lo, point, hi = (math.exp(mean + k * half) for k in (-1, 0, 1))
    print(f"text at 2 threads: window / copied {point:.4f} [{lo:.4f}, {hi:.4f}]")
    mid = statistics.median(r["wall"] for r in b.values())
    for arm in ARMS:
        walls = [r["wall"] for r in runs[arm].values()]
        late = sum(w > LATE * mid for w in walls)
        print(f"{arm}: median {statistics.median(walls) * 1e3:.2f} ms, late {late} of {ROUNDS}")
    if half > MAX_HALF:
        print(f"UNRESOLVED: half-width {half:.4f}")
        return
    cells = []
    for c in json.loads((HERE / "first-run.json").read_text()):
        if (c["file"], c["threads"]) != ("text", 2):
            corpus = "text" if c["file"] == "text" else "wikidata"
            cells.append({**c, "corpus": corpus})
    cells.append({"corpus": "text", "threads": 2, "point": point, "lo": lo, "hi": hi})
    status, lines = primary_tradeoff.assess(cells)
    for line in lines:
        print(line)
    print("STANDS" if status == "owner" else "CLEARED")


if __name__ == "__main__":
    main(sys.argv[1:])
