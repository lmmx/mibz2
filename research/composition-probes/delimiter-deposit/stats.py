"""Pointwise log-t intervals for shuffled, complete stage comparisons."""

from math import exp, log, sqrt
from pathlib import Path
from statistics import mean, median, stdev
import sys


def summarize(path):
    d = {}
    for line in path.read_text().splitlines():
        i, name, *cols = line.split()
        key = (int(i), name)
        assert key not in d
        a, b, ab = map(int, cols)
        assert a > 0 and b > 0 and a + b == ab
        d[key] = [a, b, ab]
    names = tuple(sorted({a for i, a in d if i == 0}))
    n = max(k[0] for k in d)
    quantile = {24: 2.068658, 16: 2.131450}[n]
    assert len(names) == 4 and {"stock", "gap"} <= set(names)
    assert set(d) == {(i, a) for i in range(n + 1) for a in names}
    print(path, n, "measured rounds")
    for a in names:
        cols = []
        for j in range(3):
            x = [d[i, a][j] for i in range(1, n + 1)]
            cols.append(f"{median(x) * 1e-6:.3f}")
        print(f"{a:6}", *cols)
    for candidate in sorted(set(names) - {"stock", "gap"}):
        for a in ("stock", "gap"):
            fields = []
            for j in range(3):
                x = [log(d[i, candidate][j] / d[i, a][j]) for i in range(1, n + 1)]
                m = mean(x)
                t = quantile * stdev(x) / sqrt(n)
                fields.append(f"{exp(m):.4f} [{exp(m - t):.4f},{exp(m + t):.4f}]")
            print(candidate + "/", a, *fields)


if __name__ == "__main__":
    for f in map(Path, sys.argv[1:]):
        summarize(f)
