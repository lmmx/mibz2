"""Repeated paired VM diagnostics, with rows keyed by randomized round."""
import csv
from statistics import median
import sys

d = {}
with open(sys.argv[1]) as f:
    for r in csv.DictReader(f, delimiter="\t"):
        cell = (r['workers'], r['inplace'], int(r['kind']))
        rows = d.setdefault(cell, {})
        assert int(r['round']) not in rows
        rows[int(r['round'])] = float(r['ms'])
assert all(set(rows)==set(range(1,8)) for rows in d.values())
print("workers finish kind median minimum maximum vs_return vs_bytes")
for (w, x, k), rows in sorted(d.items()):
    a = list(rows.values())
    ratios = [median(v/d[w,x,j][i] for i,v in rows.items()) for j in (1,0)]
    print(w,x,k,*[f"{v:.3f}" for v in [median(a),min(a),max(a),*ratios]])
