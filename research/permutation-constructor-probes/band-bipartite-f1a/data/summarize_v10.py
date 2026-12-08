"""Replay v10's paid census and full-cost comparison; no phase-median addition."""

import csv
import statistics
import sys
from collections import defaultdict
from pathlib import Path

writer = csv.writer(sys.stdout)
writer.writerow(
    [
        "file",
        "label",
        "mode",
        "arm",
        "repeats",
        "census9_ms",
        "census10_ms",
        "census_ratio",
        "C9_ms",
        "C10_ms",
        "C_ratio",
        "CE9_ms",
        "CE10_ms",
        "CE_ratio",
        "CE9_min",
        "CE9_max",
        "CE10_min",
        "CE10_max",
        "phase_pass",
        "paid_pass",
    ]
)
for name in sys.argv[1:]:
    cells = defaultdict(list)
    for row in csv.reader(Path(name).read_text().splitlines()):
        if not row or row[0] != "RAW":
            continue
        _, label, mode, arm, repeat, *fields = row
        ns = [int(value) / 1e6 for value in fields]
        cells[label, mode, arm].append((ns[3], sum(ns[:7]), sum(ns[:8])))
    for label, mode, arm in sorted(cells):
        if not arm.startswith("v10_"):
            continue
        candidate = cells[label, mode, arm]
        control = cells[label, mode, arm.replace("v10_", "v9_", 1)]
        assert len(candidate) == len(control)
        a = [statistics.median(row[i] for row in control) for i in range(3)]
        b = [statistics.median(row[i] for row in candidate) for i in range(3)]
        ac = [row[2] for row in control]
        bc = [row[2] for row in candidate]
        writer.writerow(
            [
                Path(name).name,
                label,
                mode,
                arm,
                len(candidate),
                a[0],
                b[0],
                b[0] / a[0],
                a[1],
                b[1],
                b[1] / a[1],
                a[2],
                b[2],
                b[2] / a[2],
                min(ac),
                max(ac),
                min(bc),
                max(bc),
                b[0] <= 0.90 * a[0],
                b[2] < a[2],
            ]
        )
