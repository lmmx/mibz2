"""Translated triple, palette and short-radius summaries on the fixed grant."""

import csv
from statistics import median
import sys
from math import comb


def read(path):
    with open(path) as f:
        return [
            {k: v if k == "family" else int(v) for k, v in r.items()}
            for r in csv.DictReader(f, delimiter=" ")
        ]


t, p, c = map(read, sys.argv[1:])
print("overlap cases", sum(16 * comb(m, 2) for m in range(6, 16)))
for x in t:
    if x["m"] >= 6:
        assert x["m"] + 3 * x["fails"] == x["initial"] + x["steps"]
        assert x["both_fail"] <= x["fails"] and x["both_fail"] <= x["both_neighbours"]
    if x["family"] == "art" and x["m"] == 310689:
        print(x)
pin = [x for x in t if x["family"] == "pin"]
assert [x["block"] for x in pin] == list(range(431))
assert len(p) == 431 and sum(x["m"] for x in pin) == 71778529
assert all(y["m"] == x["m"] for x, y in zip(p, pin))
a = [x for x in pin if x["m"] >= 6]
print("non-tiny", len(a))
for k in a[0]:
    if k in ("family", "block"):
        continue
    print(k, sum(x[k] for x in a), max(x[k] for x in a))
v = [x["distinct"] for x in p if x["m"] >= 100000]
assert len(v) == 233
print("palette", min(v), median(v), max(v))
for p0 in [19, 20]:
    for h in [6, 7]:
        a = [x for x in c if x["p"] == p0 and x["h"] == h]
        assert len(a) == 431 and sum(x["m"] for x in a) == 71778529
        print(
            "p h",
            p0,
            h,
            "radius",
            a[0]["radius"],
            "unresolved",
            sum(x["left"] > 0 for x in a),
            *(
                f"{k}={sum(x[k] for x in a)}"
                for k in ["excess", "tries", "repairs", "left"]
            ),
        )
