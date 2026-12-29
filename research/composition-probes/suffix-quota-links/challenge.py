"""Untimed non-Open and internal edit witnesses through real program capture."""

import bz2
from collections import Counter
import hashlib
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "cost-map"))
from census_corpora import CORPORA


def challenge(directory):
    """Insert known descending continuations after isolated quartets."""
    with bz2.open(CORPORA[0][1]) as inp:
        data = bytearray(inp.read(845000))
    for j, a in enumerate(b"$CLNRpnbwFTc"):
        for k, tail in enumerate([b"1540", b"154", b"54", b"4"]):
            start = 1111 + (4 * j + k) * 14903
            inserted = b"!/" + bytes([a]) * (tail[0] + 4) + tail[1:] + b"~;"
            data[start : start + len(inserted)] = inserted
    p = directory / "edits.bz2"
    p.write_bytes(bz2.compress(data))
    return p


def run(directory):
    """Verify both exact exports and require a count inside a compound."""
    edited = challenge(directory)
    for name, path in [*CORPORA[1:], ("edits", edited)]:
        stream = path.read_bytes()
        length = len(bz2.decompress(stream))
        rows = []
        locations = []
        for build in ["default", "jcc32"]:
            r = subprocess.run(
                ["taskset", "-c", "2", directory / build, path],
                check=True,
                env={
                    **os.environ,
                    "QUOTA_CHECK": "1",
                    "QUOTA_POSITIONS": "1",
                    "QUOTA_BYTES": str(length),
                },
                capture_output=True,
                text=True,
            )
            rows.append(r.stdout.strip())
            locations.append(
                Counter(
                    tuple(map(int, row.split()[1:]))
                    for row in r.stderr.splitlines()
                    if row.startswith("at ")
                )
            )
        assert rows[0] == rows[1]
        print(
            name, len(stream), length, hashlib.sha256(stream).hexdigest(), len(rows[0].splitlines())
        )
        if name == "edits":
            row = list(map(int, rows[0].split()))
            assert locations[0] == locations[1]
            print("(offset, length) counts", sorted(locations[0].items()))
            assert sum(n for (j, z), n in locations[0].items() if 0 < j < z) > 0
            print("changed", row[-2], "merged", row[-1], *row)
            assert len(row) == 12 and row[-1] > 0
        else:
            assert not rows[0]


if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve())
