"""Only score a complete matched experiment. All durations in raw files are ns."""
import csv
from fractions import Fraction
import json
from pathlib import Path
from statistics import median
import sys

ARMS = ["parent", "A", "Q", "M", "W", "front_parent", "D"]
EXACT = "exact blocks=233 rows=209697662 records=16320934 max_records=185251"
LAW = {
    "A": "runs.affineLF",
    "Q": "runs.affinePsi",
    "M": "runs.affinePsi.move",
    "W": "runs.weightedMatrix",
    "D": "symbols.column.densePsi",
}


def read(root, build):
    if (root / f"{build}.check").read_text().strip() != EXACT:
        raise ValueError(f"{build} exactness")
    with (root / f"{build}.tsv").open() as f:
        rows = list(csv.reader(f, delimiter="\t"))
    if len(rows) != 99 or rows.pop(0) != ["round", "slot", "arm", "ns"]:
        raise ValueError(f"{build} incomplete")
    times = {a: [] for a in ARMS}
    for i, (r, s, a, ns) in enumerate(rows):
        t, slot = divmod(i, 7)
        expected = ARMS[(t // 2 + (slot if t % 2 == 0 else 6 - slot)) % 7]
        if (int(r), int(s), a) != (t, slot, expected) or int(ns) <= 0:
            raise ValueError(f"{build} invalid row {i}")
        times[a].append(int(ns))
    return times


def score(root):
    grid = {b: read(root, b) for b in ["default", "jcc32"]}
    laws = {}
    for arm, term in LAW.items():
        base = "front_parent" if arm == "D" else "parent"
        row = {"arm": arm, "control": base, "gate": "PASS"}
        for build, times in grid.items():
            ratios = [Fraction(x, y) for x, y in zip(times[arm], times[base])]
            mid = median(ratios)
            if mid >= 1:
                row["gate"] = "STOP"
            row[build] = {
                "median_ms_233": median(times[arm]) / 1e6,
                "control_ms_233": median(times[base]) / 1e6,
                "paired_ratio": [float(fn(ratios)) for fn in (min, median, max)],
                "paired_median_exact": str(mid),
            }
        laws[term] = row
    return laws


if __name__ == "__main__":
    print(json.dumps(score(Path(sys.argv[1])), indent=2))
