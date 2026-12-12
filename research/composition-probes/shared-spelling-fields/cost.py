"""Paired results for the single writer, plus spelling counts with arbitrary reuse."""

import itertools
from pathlib import Path
from statistics import median
import sys
from report import lines


def prices(p):
    data = lines(p)
    expected = list(itertools.product(range(431), range(6), range(2)))
    totals = {}
    for row, (b, pair, pos) in zip(data, expected, strict=True):
        mode = (b+pair+pos) % 2
        assert row[:4] == [b, pair, pos, mode]
        a, l = row[4:]
        assert min(a, l) >= 0
        v = totals.setdefault((pair, mode), [0]*3)
        for i, t in enumerate([a, l, a+l]):
            v[i] += t
    for i, name in enumerate(["assign", "link", "program"]):
        pairs = [(totals[k, 0][i], totals[k, 1][i]) for k in range(6)]
        print(p.name, name, "ms Stride Group",
              *(round(median(v)/1e6, 4) for v in zip(*pairs)))
        ratios = [y / x for x, y in pairs]
        print("Group/Stride", round(median(ratios), 4), "all", *(round(x, 4) for x in ratios))
    return median(ratios)


def run(root):
    medians = [prices(root / f"cursor-{i}") for i in (1, 3)]
    if min(medians) >= 1.10:
        print("address difference persists")
    elif all(0.95 <= m <= 1.05 for m in medians):
        print("previous penalty does not survive the common writer")
    else:
        print("intermediate or reversed")
    rows = lines(root / "distinct.txt")
    assert [r[:2] for r in rows] == [list(t) for t in itertools.product(range(431), range(13, 20))]
    for r, earlier in zip(rows, lines(root / "shape.txt"), strict=True):
        assert r[2] <= earlier[4] and r[3] <= earlier[5] and r[4] <= earlier[6]
    print("s bad blocks bad banks worst-bank distinct total descriptors")
    for s in range(13, 20):
        v = [r for r in rows if r[1] == s]
        print(s, sum(r[4] > 0 for r in v), sum(r[4] for r in v), max(r[3] for r in v),
              sum(r[2] for r in v))


if __name__ == "__main__":
    run(Path(sys.argv[1]))
