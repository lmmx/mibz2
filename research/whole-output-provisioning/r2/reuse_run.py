#!/usr/bin/env python3
"""reuse_run.py ROOT OUT ROUNDS [START] : the reuse factorial, rotated, one process at a time."""

import json
import subprocess
import sys
from pathlib import Path

ARMS = ["0", "P", "B", "S", "W", "BS", "BW", "SW", "BSW"]
root, out, rounds = Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3])
start = int(sys.argv[4]) if len(sys.argv) > 4 else 0
c = root / "corpora"
sets = {
    "wikidata-x4": [c / "wikidata-x4.bz2"],
    "distinct-1200": [c / "wikidata-distinct-1200.bz2"],
    "small-64": sorted((root / "small").glob("*.bz2")),
}
jobs = [(b, s, a) for s in sets for b in ("default", "jcc32") for a in ARMS]
with out.open("a") as f:
    for r in range(start, start + rounds):
        k = r * 7 % len(jobs)
        order = jobs[k:] + jobs[:k]
        for b, s, a in order if r % 2 == 0 else order[::-1]:
            exe = root / b / "release/examples/reuse_probe"
            p = subprocess.run(
                [exe, a, "4", "3", *sets[s]], capture_output=True, text=True, check=True
            )
            f.write(
                json.dumps({"round": r, "build": b, "corpus": s, **json.loads(p.stdout)}) + "\n"
            )
            f.flush()
