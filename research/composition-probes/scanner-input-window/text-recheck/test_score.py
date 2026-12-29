#!/usr/bin/env python3
"""score.py on made-up runs: every reading, and every way a run is INVALID."""

import copy
import json
import math
import random
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import score  # noqa: E402


def grid(ratio, noise=0.05):
    rng = random.Random(7)
    logs = [rng.gauss(0, noise) for _ in range(score.ROUNDS)]
    shift = sum(logs) / len(logs)
    out = []
    for r, v in enumerate(logs):
        for arm, wall in (("window", 0.017 * ratio * math.exp(v - shift)), ("copied", 0.017)):
            out.append(
                {
                    "arm": f"{arm}@x/child.sh",
                    "file": "a/text.bz2",
                    "threads": 2,
                    "round": r,
                    "wall": wall,
                    "hash": "h",
                    "err": "",
                    "termination": "success",
                }
            )
    return out


def verdict(samples):
    with tempfile.TemporaryDirectory() as d:
        paths = []
        for i in range(2):
            p = Path(d, f"batch-{i:04}.json")
            p.write_text(json.dumps({"samples": samples[i::2]}))
            paths.append(str(p))
        got = subprocess.run(
            [sys.executable, "-B", str(HERE / "score.py"), *paths], capture_output=True, text=True
        )
    return (got.stdout + got.stderr).strip().splitlines()[-1].split(":")[0]


def broken(**change):
    rows = grid(1.0)
    rows[5].update(change)
    return rows


CASES = {
    "level": (grid(1.0), "CLEARED"),
    "faster": (grid(0.97), "CLEARED"),
    "a loss inside the small envelope": (grid(1.012), "CLEARED"),
    "a loss Wikidata's gain covers three times": (grid(1.0175), "CLEARED"),
    "a loss it does not cover": (grid(1.02), "STANDS"),
    "the first run's loss": (grid(1.0964), "STANDS"),
    "too noisy to say": (grid(1.0, noise=0.3), "UNRESOLVED"),
    "noisy and slow": (grid(1.1, noise=0.3), "UNRESOLVED"),
}
BROKEN = {
    "missing": grid(1.0)[1:],
    "repeated": grid(1.0) + copy.deepcopy(grid(1.0)[:1]),
    "failed": broken(termination="signal"),
    "another file": broken(file="a/random.bz2"),
    "another count": broken(threads=4),
    "a round too many": broken(round=score.ROUNDS),
    "no wall": broken(wall=0),
    "not finite": broken(wall=math.nan),
    "hashes": broken(hash="other"),
}
for name, (runs, want) in CASES.items():
    got = verdict(runs)
    assert got == want, f"{name}: {got}, not {want}"
for name, runs in BROKEN.items():
    got = verdict(runs)
    assert got == "INVALID", f"{name}: {got}, not INVALID"
print(f"text-recheck/score.py: {len(CASES) + len(BROKEN)} cases")
