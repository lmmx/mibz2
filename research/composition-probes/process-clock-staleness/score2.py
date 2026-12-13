"""Frozen rescue rule in PLAN.md: process minus summed thread clocks, arms A and B."""

import csv
from statistics import median
import sys
from pathlib import Path

d = Path(sys.argv[1])
hz = int((d / "hz.txt").read_text().split("=")[1])
tick = 1e3 / hz
rows = list(csv.DictReader((d / "stale.csv").open()))
res = {
    a: [(int(r["process"]) - int(r["thread_sum"])) / 1e6 for r in rows if r["arm"] == a]
    for a in "AB"
}
assert all(len(v) == 48 for v in res.values()), "incomplete"
a, b = res["A"], res["B"]
one = all(-0.5 <= x <= 3 * tick + 0.5 for x in a) and median(a) > 0.5
two = all(abs(x) <= 0.5 for x in b)
print(f"HZ={hz} tick_ms={tick:g}")
for k, v in res.items():
    s = sorted(v)
    print(f"{k} residual_ms min={s[0]:.3f} median={median(s):.3f} max={s[-1]:.3f} mean={sum(s)/len(s):.3f}")
print(f"criteria 1={one} 2={two}")
print("SUPPORTED" if one and two else "NOT SUPPORTED")
