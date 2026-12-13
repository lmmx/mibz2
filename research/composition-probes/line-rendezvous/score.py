#!/usr/bin/env python3
import csv
import sys
from pathlib import Path
from statistics import median

data = Path(sys.argv[1])
with (data/"cost.csv").open() as f:
    rows = list(csv.DictReader(f))
orders = ["SQF","FQS","QFS","SFQ","FSQ","QSF"]
seq = orders[:1] + orders + orders[::-1]
assert [(int(r["round"]), int(r["slot"]), r["arm"]) for r in rows] == [
    (t,i,a) for t,s in enumerate(seq) for i,a in enumerate(s,1)]
for row in rows:
    assert 0 < int(row["first_ns"]) <= int(row["mid_ns"]) <= int(row["wall_ns"])
    assert 0 < int(row["ordered_ns"]) <= int(row["wall_ns"])
    assert int(row["process_ns"]) > 0
for field in ("wall_ns","process_ns","ordered_ns","first_ns","mid_ns"):
    r = {a:[int(p[field])/1e6 for p in rows[3:] if p["arm"]==a] for a in "SQF"}
    print(field, "median min max (ms)")
    for a,v in r.items():
        print(f"{a} {median(v):.5f} {min(v):.5f} {max(v):.5f}")
    for a,b in ("FQ","QF","FS","QS"):
        q = [x/y for x,y in zip(r[a],r[b])]
        d = [x-y for x,y in zip(r[a],r[b])]
        n = sum(x<1 for x in q)
        print(f"{a}/{b} median {median(q):.5f} shorter {n}/12 paired delta {median(d):.5f} ms",end="")
        if field=="wall_ns" and b in "QF":
            print(f" material {median(q)<.9 and n>=10}",end="")
        print()

with (data/"clocks.csv").open() as f:
    controls=list(csv.DictReader(f))
assert len(controls)==48
for name,ratios in [
    ("copies, process/wall", [int(r["process_ns"])/int(r["wall_ns"]) for r in rows[3:]]),
    ("control, process/wall", [int(r["process"])/int(r["wall"]) for r in controls]),
    ("control, 4 * thread CPU sum/span sum", [4*int(r["thread_sum"])/int(r["thread_spans"]) for r in controls]),
]:
    print(name, f"range {min(ratios):.5f} to {max(ratios):.5f}, above four {sum(r>4 for r in ratios)}/{len(ratios)}")
