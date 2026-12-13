"""Keep build, verify, writing and reader clocks separate. Score every retained pair."""

from collections import defaultdict
import csv
import gzip
from pathlib import Path
from statistics import median
import sys


def score(path):
    opener = gzip.open if path.suffix == ".gz" else open
    with opener(path, "rt") as f:
        rows = [{k: int(v) for k, v in r.items()} for r in csv.DictReader(f, delimiter="\t")]
    assert len(rows) == 431 * (8 + 1 + 1) * 2
    columns = ("prep", "build", "bind", "write", "read", "total")
    seen = {}
    sums = defaultdict(int)
    peak = defaultdict(int)
    for r in rows:
        m, i, j, a = (r[x] for x in ("mode", "block", "round", "arm"))
        assert 0 <= i < 431 and m in range(3) and j in range(1, 2 if m else 9) and a in (0, 1)
        assert r["place"] == (a ^ ((i + j) & 1))
        assert r["levels"] <= 11
        assert r["total"] == sum(r[c] for c in columns[:-1])
        assert min(r[c] for c in columns) >= 0
        key = (m, j, i, a)
        assert key not in seen
        seen[key] = r
        for c in (*columns, "n", "requests", "zero"):
            sums[m, j, a, c] += r[c]
        for c in ("loan", "scratch", "levels"):
            peak[m, a, c] = max(peak[m, a, c], r[c])
    for (m, j, i, a), r in seen.items():
        other = seen[m, j, i, 1 - a]
        for c in ("n", "parts", "short", "extra", "requests", "loan", "capacity", "zero", "scratch"):
            assert r[c] == other[c]
        assert sums[m, j, a, "n"] == 209700196
        if m == 0:
            assert sums[m, j, a, "requests"] == 1962331
    print("Verified", len(rows), "rows including both provisional controls")
    for m in range(3):
        for a in (0, 1):
            print("mode", m, "DR"[a], "peak loan, scratch, levels",
                  *(peak[m, a, k] for k in ("loan", "scratch", "levels")))
    for c in columns:
        both = [[sums[0, j, a, c] for j in range(1, 9)] for a in range(2)]
        ratios = [y / x for x, y in zip(*both)]
        print(c, "median ms R minus D", f"{median((y-x)/1e6 for x,y in zip(*both)):+.5f}",
              "R faster", sum(y < x for x, y in zip(*both)))
        print(c, "median ms D R", *(f"{median(t) / 1e6:.4f}" for t in both),
              f"median R/D {median(ratios):.6f}")
        if c == "total":
            hits = sum(t <= 1.05 for t in ratios)
            print("total R/D", *(f"{t:.6f}" for t in ratios))
            print("within 5%", hits, "/ 8", "pass", hits >= 6 and median(ratios) <= 1.05)


if __name__ == "__main__":
    assert __debug__
    score(Path(sys.argv[1]))
