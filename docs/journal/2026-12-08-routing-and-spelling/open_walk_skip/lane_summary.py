#!/usr/bin/env python3
"""Validate and aggregate the six lane_reuse arms in manifest order."""

import csv
import sys
from collections import Counter, defaultdict
from pathlib import Path

if not __debug__:
    raise SystemExit("Assertions must be enabled")

path = Path(__file__).resolve().parents[4] / "research/explorations"
reference = path / "knuth-dictionary-canonicity/data/wikidata-dict-census.tsv"
ref = [
    list(map(int, r.split())) for r in reference.read_text().splitlines() if r and r[0].isdigit()
]
assert len(ref) == 233
arms = ("local", "shared", "aged", "both", "both_aged", "spread")
totals = defaultdict(Counter)
with open(sys.argv[1], newline="") as inp:
    rows = csv.DictReader(inp)
    for i, row in enumerate(rows):
        arm = row.pop("arm")
        x = {k: int(v) for k, v in row.items()}
        b = i // len(arms)
        assert arm == arms[i % len(arms)] and b + 1 == x.pop("block")
        crc = x.pop("crc")
        if arm == "local":
            block_crc = crc
        assert crc == block_crc
        fields = ("n", "codes", "longs", "long_bytes", "spelling", "bands")
        assert [x[k] for k in fields] == [ref[b][j] for j in (1, 3, 7, 8, 10, 11)], b
        for key in ("live", "interior", "baseline", "paired"):
            count = sum(x[key + "_" + k] for k in ("near", "mid", "far", "cold"))
            assert count == x["gross"] - (key in ("interior", "baseline")) * x["jumps"]
        assert x["base_miss"] - x["miss"] == x["removed_miss"] + x["gains"] - x["losses"]
        x["base_all"] = x["base_mixed"] + x["base_dict"]
        x["all"] = x["mixed"] + x["dict"]
        x["blocks_lower"] = int(x["all"] < x["base_all"])
        x["blocks_equal"] = int(x["all"] == x["base_all"])
        totals[arm].update(x)
    assert i + 1 == len(arms) * len(ref)
out = csv.writer(sys.stdout, lineterminator="\n")
out.writerow(["arm", *totals["local"]])
for arm in arms:
    x = totals[arm]
    assert x["m"] == 26567581 and x["n"] == 209697662 and x["rules"] == 1647746
    out.writerow([arm, *x.values()])
