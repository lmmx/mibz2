"""Summarise retained five-round exploratory C+E rows; standard library only."""
import collections
import csv
from pathlib import Path
import statistics

root = Path(__file__).parent / "data"
print("corpus\tblocks\trows\tarm\tmedian_C_ms\tmedian_E_ms\tmedian_total_ms\tmin_total_ms\tmax_total_ms\tpooled_busy\tmax_grammar_capacity_bytes")
for name in ("text", "runs", "pattern", "random", "records"):
    rows = list(csv.DictReader((root / f"{name}.tsv").open(), delimiter="\t"))
    assert all(row["exact"] == "true" for row in rows)
    for arm in ("1", "8", "open"):
        selected = [row for row in rows if row["arm"] == arm]
        totals = collections.defaultdict(lambda: [0, 0, 0])
        for row in selected:
            for i, field in enumerate(("construct_ns", "emit_ns", "total_ns")):
                totals[row["round"]][i] += int(row[field]) / 1e6
        assert len(totals) == 5
        columns = list(zip(*totals.values()))
        first = [row for row in selected if row["round"] == "0"]
        ticks = sum(int(row["ticks"]) for row in first)
        busy = sum(int(row["steps"]) for row in first) / (int(arm) * ticks) if ticks else 0
        fields = [name, len(first), sum(int(row["n"]) for row in first), arm]
        fields += [f"{statistics.median(c):.6f}" for c in columns]
        fields += [f"{min(columns[2]):.6f}", f"{max(columns[2]):.6f}", f"{busy:.6f}"]
        fields += [max(int(row["grammar_capacity_bytes"]) for row in first)]
        print("\t".join(map(str, fields)))
