"""Print the frozen v7 phase and full-cost comparison from retained raw repeats."""
import csv
import statistics
import sys
from collections import defaultdict
from pathlib import Path

for name in sys.argv[1:]:
    cells = defaultdict(list)
    for row in csv.reader(Path(name).read_text().splitlines()):
        if not row or row[0] != "RAW":
            continue
        _, label, mode, arm, repeat, *fields = row
        values = [int(value) / 1e6 for value in fields]
        # qdec is a subphase of census_cut, so it is not added a second time.
        cells[label, mode, arm].append(
            (values[2] + values[3], sum(values[:7]), values[7], sum(values[:8]))
        )
    print(name)
    print("mode,arm,sort+census_v6_ms,sort+census_v7_ms,ratio,C6_ms,C7_ms,E6_ms,E7_ms,CE_ratio,phase_gate,full_cost_gate")
    for label, mode, arm in sorted(cells):
        if "HELDOUT" not in label or not arm.startswith("v7_"):
            continue
        candidate = cells[label, mode, arm]
        control = cells[label, mode, arm.replace("v7_", "v6_", 1)]
        assert len(candidate) == len(control) == 7
        c = [statistics.median(row[i] for row in control) for i in range(4)]
        t = [statistics.median(row[i] for row in candidate) for i in range(4)]
        print(
            f"{mode},{arm},{c[0]:.6f},{t[0]:.6f},{t[0] / c[0]:.6f},"
            f"{c[1]:.6f},{t[1]:.6f},{c[2]:.6f},{t[2]:.6f},"
            f"{t[3] / c[3]:.6f},{t[0] <= .95 * c[0]},{t[3] <= 1.02 * c[3]}"
        )
