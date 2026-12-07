"""Summarize paired local stage rows without promoting them to adoption evidence."""
import csv
import json
import statistics
from collections import defaultdict
from pathlib import Path

root = Path(__file__).resolve().parent
result = []
for path in sorted((root / "data").glob("*.csv")):
    rows = list(csv.DictReader(path.open()))
    assert len(rows) == 80
    controls = {r["round"]: int(r["elapsed_ns"]) for r in rows if r["arm"] == "control"}
    groups = defaultdict(list)
    for row in rows:
        groups[row["arm"], row["target"], row["workers"]].append(row)
    for (arm, target, workers), group in groups.items():
        times = [int(r["elapsed_ns"]) / 1e6 for r in group]
        ratios = [int(r["elapsed_ns"]) / controls[r["round"]] for r in group]
        result.append(dict(
            file=path.name, arm=arm, target=int(target), workers=int(workers),
            blocks=int(group[0]["blocks"]), output_bytes=int(group[0]["bytes"]),
            median_ms=statistics.median(times), paired_median_ratio=statistics.median(ratios),
            paired_ratio_min=min(ratios), paired_ratio_max=max(ratios),
            faster_rounds=sum(r < 1 for r in ratios), rounds=len(group),
        ))
print(json.dumps(result, indent=2))
