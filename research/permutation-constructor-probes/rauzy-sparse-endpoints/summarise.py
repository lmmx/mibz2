"""Report the frozen block-median C+E and allocated endpoint comparison."""
import csv
import json
import sys
from pathlib import Path
from statistics import median

ROOT = Path(sys.argv[1]) if len(sys.argv)>1 else Path(__file__).resolve().parent / "data"
ARM = sys.argv[2] if len(sys.argv)>2 else "sparse"
pooled = [0, 0, 0, 0]
print(f"corpus,blocks,dense_ms,{ARM}_ms,time_ratio,endpoint_ratio,dense_rss_kib,{ARM}_rss_kib")
for file in sorted(ROOT.glob("*-bench.csv")):
    groups = {}
    for arm, block, repeat, n, r, ns, endpoint, terminal in csv.reader(file.open()):
        groups.setdefault((arm, block), []).append((int(ns), int(endpoint)))
    blocks = {block for arm, block in groups}
    check_path = file.with_name(file.name.replace("-bench.csv", "-check.csv"))
    checked_blocks = {row[1] for row in csv.reader(check_path.open())}
    assert blocks == checked_blocks, (file, "incomplete block grid")
    assert all(len(groups[arm, block]) == 5 for arm in ["dense", ARM] for block in blocks)
    totals = [sum(median(x[0] for x in groups[arm, block]) for block in blocks) for arm in ["dense", ARM]]
    endpoints = [sum(groups[arm, block][0][1] for block in blocks) for arm in ["dense", ARM]]
    name = file.name.removesuffix("-bench.csv")
    rss = [json.loads((ROOT / f"{name}-{arm}-rss.json").read_text())["maxrss_kib"] for arm in ["dense", ARM]]
    pooled = [a+b for a, b in zip(pooled, totals+endpoints)]
    print(f"{name},{len(blocks)},{totals[0]/1e6:.3f},{totals[1]/1e6:.3f},{totals[1]/totals[0]:.6f},{endpoints[1]/endpoints[0]:.6f},{rss[0]},{rss[1]}")
print(f"pooled,,,,{pooled[1]/pooled[0]:.6f},{pooled[3]/pooled[2]:.6f},,")
print("rule:", "PASS" if pooled[1]/pooled[0] <= 1.10 and pooled[3]/pooled[2] <= 0.75 else "NO GAIN")
