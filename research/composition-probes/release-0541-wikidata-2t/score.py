#!/usr/bin/env python3
"""The frozen rule of bench-release-0541-wikidata-2t-i9 (README.md):
`python3 score.py batch-0000.json .. batch-0007.json`, the files the cooperative runner archives.

The one re-run PERFORMANCE-POLICY section 2 allows a flagged primary loss: Wikidata at two threads,
0.5.41's candidate over v0.5.40, ROUNDS paired rounds. Its cell replaces the release preflight's;
that run's other Wikidata and text cells (preflight.json) stay as measured, and
bench/primary_tradeoff.py judges them together.

INVALID: a missing, repeated, failed or unregistered run, or hashes that disagree.
UNRESOLVED: the interval's half-width is over MAX_HALF. CLEARED: no Wikidata loss beyond noise.
STANDS: any such loss, however small; the release stays held. The clock modes are not split out.
The split by run order is printed for information and decides nothing."""

import json
import math
import statistics
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "bench"))
import primary_tradeoff  # noqa: E402

ROUNDS = 640
ARMS = ("candidate", "base")
Z95 = 1.964  # Student t, 639 degrees of freedom
MAX_HALF = 0.01


def read(paths):
    """{arm: {round: sample}} over the archived batches."""
    runs = {arm: {} for arm in ARMS}
    for path in paths:
        for r in json.loads(Path(path).read_text())["samples"]:
            arm, rnd = r["arm"].split("@", 1)[0], r["round"]
            where = f"{arm} round {rnd}"
            if r.get("err") or r.get("termination") != "success":
                sys.exit(f"INVALID: {where}: {r.get('err') or r.get('termination')}")
            if arm not in ARMS or Path(r["file"]).stem != "wikidata" or r["threads"] != 2:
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
    print(f"Wikidata at 2 threads: candidate / base {point:.4f} [{lo:.4f}, {hi:.4f}]")
    for arm in ARMS:
        print(f"{arm}: median {statistics.median(r['wall'] for r in runs[arm].values()) * 1e3:.2f} ms")
    # (examples/ab.rs `arm_order` over two arms: candidate first in rounds 0 and 3 of every four)
    for name, turns in (("first", (0, 3)), ("second", (1, 2))):
        part = [v for r, v in enumerate(logs) if r % 4 in turns]
        print(f"candidate run {name}: {math.exp(statistics.fmean(part)):.4f}")
    if half > MAX_HALF:
        print(f"UNRESOLVED: half-width {half:.4f}")
        return
    cells = []
    for c in json.loads((HERE / "preflight.json").read_text()):
        if (c["file"], c["threads"]) != ("wikidata", 2):
            cells.append({**c, "corpus": c["file"]})
    cells.append({"corpus": "wikidata", "threads": 2, "point": point, "lo": lo, "hi": hi})
    status, lines = primary_tradeoff.assess(cells)
    for line in lines:
        print(line)
    print("STANDS" if status == "owner" else "CLEARED")


if __name__ == "__main__":
    main(sys.argv[1:])
