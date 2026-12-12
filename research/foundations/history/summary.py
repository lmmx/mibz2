"""Aggregate the checked corpus tables from the four drivers."""

import csv
from pathlib import Path
import sys
from collections import defaultdict

root = Path(sys.argv[1])


def read(name):
    with (root / (name + ".csv")).open() as f:
        for r in csv.DictReader(f):
            row = {k: int(v) for k, v in r.items()}
            if row.get("n", 500001) > 500000:
                yield row


print("within 64", sum(r["jump"] for r in read("recency") if r["v"] <= 64))
for r in read("slabs"):
    if r["length"] in (1, 16, 32, 64, 256):
        print(
            r["length"],
            "moves",
            r["total"],
            "recent",
            r["recent"],
            "distinct",
            r["distinct"],
        )

counts = defaultdict(list)
for r in read("history"):
    counts[r["W"], r["level"]].append(r)

fields = "events takes offers inside fetched miss evicted joint".split()
print("W", "level", "blocks", *fields)
for key, rows in sorted(counts.items()):
    print(*key, len(rows), *(sum(r[k] for r in rows) for k in fields))

routes = list(read("crossing"))
print("blocks", len(routes))
for key in "r S fields full leaf visits packets active path roots edges".split():
    print(key, sum(r[key] for r in routes))
print("max depth", max(r["depth"] for r in routes))
