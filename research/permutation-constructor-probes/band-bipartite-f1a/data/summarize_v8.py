"""Print the frozen v8 combined-phase (rank+wire) and full-cost comparison from retained raw repeats."""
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
        # fields: a6a, a6b, bsort, cens+cut, dict, rank, wire, emit, qdec
        # qdec is a subphase of census_cut and is not added a second time.
        rank_plus_wire = values[5] + values[6]
        total_c = sum(values[:7])
        emit_ms = values[7]
        total_ce = sum(values[:8])
        cells[label, mode, arm].append((rank_plus_wire, total_c, emit_ms, total_ce, values[5], values[6]))
    print(name)
    print(
        "mode,arm,rank+wire_v6_ms,rank+wire_v8_ms,rw_ratio,"
        "C6_ms,C8_ms,C_ratio,C6_min,C6_max,C8_min,C8_max,no_overlap,"
        "E6_ms,E8_ms,CE6_ms,CE8_ms,CE_ratio,rule1_rw,rule2_c_ce"
    )
    for label, mode, arm in sorted(cells):
        if "HELDOUT" not in label or not arm.startswith("v8_"):
            continue
        cand = cells[label, mode, arm]
        ctrl = cells[label, mode, arm.replace("v8_", "v6_", 1)]
        assert len(cand) == len(ctrl) == 7
        c = [statistics.median(row[i] for row in ctrl) for i in range(4)]
        t = [statistics.median(row[i] for row in cand) for i in range(4)]
        c6_vals = [row[1] for row in ctrl]
        c8_vals = [row[1] for row in cand]
        no_overlap = max(c8_vals) < min(c6_vals)
        rule1 = t[0] <= 0.90 * c[0]
        rule2 = (t[1] <= 0.95 * c[1]) and (t[3] < c[3])
        print(
            f"{mode},{arm},{c[0]:.6f},{t[0]:.6f},{t[0] / c[0]:.6f},"
            f"{c[1]:.6f},{t[1]:.6f},{t[1] / c[1]:.6f},"
            f"{min(c6_vals):.6f},{max(c6_vals):.6f},{min(c8_vals):.6f},{max(c8_vals):.6f},{no_overlap},"
            f"{c[2]:.6f},{t[2]:.6f},{c[3]:.6f},{t[3]:.6f},{t[3] / c[3]:.6f},{rule1},{rule2}"
        )
