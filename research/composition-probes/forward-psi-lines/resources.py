"""Descriptive process memory and fault ratios. The streaming decision is in stream.py."""

import csv
from pathlib import Path
import sys

from stream import ARMS, PANEL, PLACEMENTS, ratio

folder = Path(sys.argv[1])
for name, (n, labels, t) in PANEL.items():
    path = folder / (name + ".tsv")
    if not path.exists():
        assert name == "held"
        continue
    with path.open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    print(name, "paired process ratios in each cell, peak RSS and minor faults")
    for request in PLACEMENTS:
        for label in labels:
            group = [r for r in rows if r["input"] == label and r["request"] == request]
            assert len(group) == 3 * n
            for arm in ARMS[1:]:
                fields = []
                for k in ("rss_kib", "faults"):
                    pair = []
                    for a in (arm, "base"):
                        values = [r for r in group if r["arm"] == a]
                        assert [int(r["round"]) for r in values] == list(range(n))
                        pair.append([int(r[k]) for r in values])
                    m, lo, hi = ratio(*pair, t)
                    fields.append(f"{m:.4f} [{lo:.4f},{hi:.4f}]")
                print(label, request, arm, *fields)
