import csv
from pathlib import Path
from statistics import median
import sys

with Path(sys.argv[1]).open() as f:
    rows = [{k: int(v) for k, v in r.items()} for r in csv.DictReader(f)]
assert [r["block"] for r in rows] == list(range(431))


def total(key):
    return sum(r[key] for r in rows)


m, n = total("nonseed"), total("letters")
assert m == 35995092-431
assert all(r["nonseed"] >= r["v1"] and r["letters"] >= r["b1"] for r in rows)
print("excluding seed", m, "visits", n, "raw bytes")
print("lead, visits, fraction, raw bytes, fraction")
for z in (1,2,4,8,16,64):
    a,b = total(f"v{z}"), total(f"b{z}")
    print(z, a, f"{a/m:.6f}", b, f"{b/n:.6f}")
print("due only", m-total("v1"), n-total("b1"))
print("peak unmatched halves, all blocks median/max",
      median(r["peak"] for r in rows), max(r["peak"] for r in rows))
print("decision", "price joins" if 10*total("v1") >= 9*m else "set aside")
