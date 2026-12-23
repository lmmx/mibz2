#!/usr/bin/env python3
"""sequence_run.py ROOT OUT ROUNDS : the sequence study, one process at a time, order rotated."""

import json
import subprocess
import sys
from pathlib import Path

root, out, rounds = Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3])
mixed = sorted((root / "seq").glob("*.bz2"))
size = lambda p: int(p.stem.split("-")[1])  # noqa: E731
orders = {
    "mixed": mixed,
    "largest first": sorted(mixed, key=size, reverse=True),
    "smallest first": sorted(mixed, key=size),
}
arms = ["fresh", "into", "roomy"]
with out.open("a") as f:
    for r in range(rounds):
        for b in ("default", "jcc32"):
            for name, files in orders.items():
                for a in arms[r % 3 :] + arms[: r % 3]:
                    exe = root / b / "release/examples/sequence_probe"
                    p = subprocess.run(
                        [exe, a, "4", *files], capture_output=True, text=True, check=True
                    )
                    row = {"round": r, "build": b, "order": name, **json.loads(p.stdout)}
                    f.write(json.dumps(row) + "\n")
                    f.flush()
