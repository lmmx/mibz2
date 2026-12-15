"""Paired statistics across eighteen complete independent streams."""

import csv
import sys
from statistics import median
from collections import Counter

with open(sys.argv[1]) as f:
    x = [
        {k: v if k == "mode" else int(v) for k, v in r.items()}
        for r in csv.DictReader(f, delimiter=" ")
    ]
items = range(18)
rounds = range(16)
t = {(r["id"], r["round"], r["mode"]): r for r in x}
modes = "AFRN"
assert len(x) == len(t) == 18 * 17 * 4
for id in items:
    freq = Counter()
    prev = Counter()
    for j in rounds:
        w = sorted([t[id, j, c] for c in modes], key=lambda x: x["pos"])
        freq.update([(x["pos"], x["mode"]) for x in w])
        prev.update([(x["mode"], y["mode"]) for x, y in zip(w, w[1:])])
    assert list(freq.values()) == [4] * 16
    assert list(prev.values()) == [4] * 12
print(
    "files",
    len(items),
    "trials",
    len(t),
    "input",
    267611 * len(items),
    "output",
    532480 * len(items),
)
for field in ["cpu", "wall"]:

    def times(m, group):
        return [sum(t[id, r, m][field] for id in group) / 1e6 for r in rounds]

    total = {m: times(m, items) for m in modes}
    print(field)
    for m in modes:
        print(m, round(median(total[m]), 4), "rounds", *(round(y, 4) for y in total[m]))

    def ratio(a, b):
        z = sorted(x / y for x, y in zip(a, b))
        return (
            round(median(z), 5),
            round(z[3], 5),
            round(z[12], 5),
            sum(v < 1 for v in z),
        )

    for u, v in ["AF", "AR", "AN", "FN", "RN"]:
        print(u + "/" + v, "med fourth 13th wins", *ratio(total[u], total[v]))
    for b in [6, 8, 9, 10, 11]:
        group = [i for i in items if t[i, 0, "A"]["b"] == b]
        print("b", b, "A/F", *ratio(times("A", group), times("F", group)))
