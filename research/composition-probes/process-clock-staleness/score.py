"""Apply the frozen PLAN.md rule to stale.csv and the recorded HZ."""

import csv
from statistics import median
import sys
from pathlib import Path

d = Path(sys.argv[1])
hz = int((d / "hz.txt").read_text().split("=")[1])
tick = 1e3 / hz
rows = list(csv.DictReader((d / "stale.csv").open()))
ex = {a: [int(r["excess"]) / 1e6 for r in rows if r["arm"] == a] for a in "ABC"}
assert all(len(v) == 48 for v in ex.values()), "incomplete"
hi = 3 * tick + 0.5
a, b, c = ex["A"], ex["B"], ex["C"]
one = all(-0.5 <= x <= hi for x in a) and median(a) > 0.5
two = all(abs(x) <= 0.5 for x in b)
three = (
    all(abs(x) <= hi for x in c)
    and median(abs(x) for x in c) > 0.5
    and sum(x > 0 for x in c) >= 5
    and sum(x < 0 for x in c) >= 5
)
print(f"HZ={hz} tick_ms={tick:g} bound_ms={hi:g}")
for k, v in ex.items():
    s = sorted(v)
    print(f"{k} excess_ms min={s[0]:.3f} median={median(s):.3f} max={s[-1]:.3f} "
          f"median_abs={median(abs(x) for x in s):.3f} pos={sum(x > 0 for x in s)} neg={sum(x < 0 for x in s)}")
ratio = [int(r["thread_sum"]) / int(r["thread_spans"]) for r in rows if r["arm"] != "C"]
print(f"A,B thread_sum/thread_spans min={min(ratio):.4f} max={max(ratio):.4f}")
print(f"criteria 1={one} 2={two} 3={three}")
print("SUPPORTED" if one and two and three else "NOT SUPPORTED")
