"""Report the frozen block-median C+E and allocated endpoint comparison."""
import csv
import json
from pathlib import Path
from statistics import median

ROOT = Path(__file__).resolve().parent / "data"
pooled = [0, 0, 0, 0]
print("corpus,blocks,dense_ms,sparse_ms,time_ratio,endpoint_ratio,dense_rss_kib,sparse_rss_kib")
for file in sorted(ROOT.glob("*-bench.csv")):
    groups = {}
    for arm, block, repeat, n, r, ns, endpoint, terminal in csv.reader(file.open()):
        groups.setdefault((arm, block), []).append((int(ns), int(endpoint)))
    blocks = {block for arm, block in groups}
    assert all(len(groups[arm, block]) == 5 for arm in ["dense", "sparse"] for block in blocks)
    totals = [sum(median(x[0] for x in groups[arm, block]) for block in blocks) for arm in ["dense", "sparse"]]
    endpoints = [sum(groups[arm, block][0][1] for block in blocks) for arm in ["dense", "sparse"]]
    name = file.name.removesuffix("-bench.csv")
    rss = [json.loads((ROOT / f"{name}-{arm}-rss.json").read_text())["maxrss_kib"] for arm in ["dense", "sparse"]]
    pooled = [a+b for a, b in zip(pooled, totals+endpoints)]
    print(f"{name},{len(blocks)},{totals[0]/1e6:.3f},{totals[1]/1e6:.3f},{totals[1]/totals[0]:.6f},{endpoints[1]/endpoints[0]:.6f},{rss[0]},{rss[1]}")
print(f"pooled,,,,{pooled[1]/pooled[0]:.6f},{pooled[3]/pooled[2]:.6f},,")
print("rule:", "PASS" if pooled[1]/pooled[0] <= 1.10 and pooled[3]/pooled[2] <= 0.75 else "NO GAIN")
