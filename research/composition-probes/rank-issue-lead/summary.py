"""Check III's control by block before exposing a cross-power total."""

import csv
from pathlib import Path
from statistics import median
import sys


def rows(path):
    with Path(path).open() as f:
        return [
            {k: (float(v) if k in {"exact", "orderbits", "cover", "simple"} else int(v))
             for k, v in row.items()}
            for row in csv.DictReader(f, delimiter="\t")
        ]


ref = [r for r in rows(sys.argv[1]) if r["mode"] == 0 and r["startup"] == 2]
trial = rows(sys.argv[2])
assert len(ref) == 431 and len(trial) == 1293
assert [(r["block"], r["k"]) for r in trial] == [(i, k) for i in range(431) for k in (1, 2, 4)]
for r, q in zip(trial[::3], ref, strict=True):
    for v, w in zip(("block", "visits", "lines", "lead", "depth", "labels", "groups", "pending"),
                    ("i", "m", "f", "need", "depth", "lines", "groups", "peak"), strict=True):
        assert r[v] == q[w], (r, q, v, w)
    assert abs(r["orderbits"] - q["exact"]) < 1e-7
    assert r["eager"] == r["lazy"] and r["ahead"] == 0
    assert r["left"] == r["broken"] == r["swap"] == r["moved"] == 0
for block in (trial[i:i+3] for i in range(0, len(trial), 3)):
    for j in ("visits", "bytes", "lines", "hidden", "spill", "parts"):
        assert len({r[j] for r in block}) == 1
for k in (1, 2, 4):
    data = [r for r in trial if r["k"] == k]
    big = [r for r in data if r["visits"] >= 100000]
    assert len(big) == 233
    assert sum(r["bytes"] for r in data) == 209700196
    assert sum(r["visits"] for r in data) == 71778529
    assert sum(r["lines"] for r in data) * 64 == 429924928
    print("k", k)
    for key in ("hidden spill broken moved parts left branches trials swap ticks finish depth labels "
                "groups orderbits lead lazy eager ahead").split():
        total = sum(r[key] for r in data)
        print(key, round(total, 3), "max", max(r[key] for r in data))
    print("stuck, higher, exchange", *(sum(r[j]>0 for r in data) for j in ["left", "trials", "swap"]))
    for j in ("lead lazy eager ahead first512 min512 at atlazy last pending").split():
        values = sorted(r[j] for r in big)
        print(j, "large min p50 p95 max", values[0], median(values), values[221], values[-1])
    print("eager > lazy, lead > 2", sum(r["eager"] > r["lazy"] for r in data),
          sum(r["lead"] > 2 for r in data))
    for name in ("lazy", "eager"):
        extra = [r[name]-b[name] for r, b in zip(data, trial[::3], strict=True)]
        print(name, "extra vs k1", sum(extra), median(extra), max(extra), "exceed 8", sum(t>8 for t in extra))
    for j in ("lead", "lazy", "eager"):
        print("first max", j, max(data, key=lambda b: b[j])["block"])
    print("pending", max(r["pending"] for r in data))
