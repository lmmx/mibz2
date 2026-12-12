"""Crossed intervention in one process. Rows compared within round."""

import csv
import sys
from statistics import median
from collections import Counter, defaultdict

with open(sys.argv[1]) as f:
    data = list(csv.DictReader(f))
d = defaultdict(dict)
pair = Counter()
for r in data:
    z = {k: int(v) for k, v in r.items() if k != "mode"}
    t = z["round"]
    name = r["mode"] + str(z["ring"] >> 20)
    assert name not in d[t] and z["order"] == len(d[t])
    if d[t]:
        pair[next(reversed(d[t])), name] += 1
    d[t][name] = z
assert len(d) == 12 and len(pair) == 12 and set(pair.values()) == {3}
for n in d[0]:
    v = [a[n] for a in d.values()]
    assert len({(r["calls"], r["bytes"], r["fold"]) for r in v}) == 1
    print(
        n,
        "wall range",
        *(round(f(a["wall_ns"] for a in v) / 1e6, 3) for f in (min, median, max)),
        "offset, vacant, window, layout",
        *(
            round(median(a[x] for a in v) / 1e6, 3)
            for x in ("offset_wait_ns", "ring_wait_ns", "window_wait_ns", "layout_ns")
        ),
    )
for price in (("wall_ns",), ("ring_wait_ns", "offset_wait_ns")):

    def diff(i, n):
        a = d[i]
        return sum(a["0" + n][x] - a["P" + n][x] for x in price) / 1e6

    x = [diff(i, "1") for i in d]
    y = [diff(i, "8") for i in d]
    delta = [b - a for a, b in zip(x, y)]
    print(price, "0-P (1MiB, 8MiB), change, ms")
    for i, v in enumerate(zip(x, y, delta)):
        print(i, *(round(t, 3) for t in v))
    print(
        "medians",
        *(round(median(v), 3) for v in (x, y, delta)),
        "positive",
        sum(t > 0 for t in delta),
        "test",
        median(x) < median(y) / 2,
    )
