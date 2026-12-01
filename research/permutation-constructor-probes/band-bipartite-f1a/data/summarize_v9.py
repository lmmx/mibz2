"""Print the frozen v9 combined-phase (rank+wire) and full-cost comparison from retained raw repeats."""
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
        cells[label, mode, arm].append(
            (rank_plus_wire, total_c, emit_ms, total_ce, values[5], values[6])
        )
    print(name)
    print(
        "mode,arm,rank+wire_v8_ms,rank+wire_v9_ms,rw_ratio,"
        "rank_v8_ms,rank_v9_ms,wire_v8_ms,wire_v9_ms,"
        "C8_ms,C9_ms,C_ratio,C8_min,C8_max,C9_min,C9_max,no_overlap,"
        "E8_ms,E9_ms,CE8_ms,CE9_ms,CE_ratio,rule1_rw,rule2_c_ce"
    )
    for label, mode, arm in sorted(cells):
        if "HELDOUT" not in label or not arm.startswith("v9_"):
            continue
        cand = cells[label, mode, arm]
        ctrl = cells[label, mode, arm.replace("v9_", "v8_", 1)]
        assert len(cand) == len(ctrl) == 7
        c = [statistics.median(row[i] for row in ctrl) for i in range(6)]
        t = [statistics.median(row[i] for row in cand) for i in range(6)]
        c8_vals = [row[1] for row in ctrl]
        c9_vals = [row[1] for row in cand]
        no_overlap = max(c9_vals) < min(c8_vals)
        rule1 = t[0] <= 0.90 * c[0]
        rule2 = (t[1] <= 0.95 * c[1]) and (t[3] < c[3])
        print(
            f"{mode},{arm},{c[0]:.6f},{t[0]:.6f},{t[0] / c[0]:.6f},"
            f"{c[4]:.6f},{t[4]:.6f},{c[5]:.6f},{t[5]:.6f},"
            f"{c[1]:.6f},{t[1]:.6f},{t[1] / c[1]:.6f},"
            f"{min(c8_vals):.6f},{max(c8_vals):.6f},{min(c9_vals):.6f},{max(c9_vals):.6f},{no_overlap},"
            f"{c[2]:.6f},{t[2]:.6f},{c[3]:.6f},{t[3]:.6f},{t[3] / c[3]:.6f},{rule1},{rule2}"
        )
