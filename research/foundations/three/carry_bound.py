"""Exact rational union bound for recovering a 25-bit word by scaled addition."""

from math import factorial, comb
from fractions import Fraction as Q
import itertools as it


def one(s, k, r, n=320000):
    t = 15
    R = 8
    mu = Q(n * s, 4 * (1 << t))
    alpha = sum(Q(1, 1 << min(t, 2 * d)) for d in range(1, R + 1))
    num = (1 << t) * mu**r / factorial(r)
    num += sum(
        comb(r - 1, j - 1) * mu**j / factorial(j) * R * alpha ** (r - j - 1)
        for j in range(1, r)
    )
    return num / comb(k + 1, r)


def check():
    intervals = []
    for u in range(4):
        ok = [
            k
            for k in range(32)
            if all(0 <= 32 * u + a + 4 * k - 64 < 128 for a in range(32))
        ]
        assert ok == list(range([16, 8, 0, 0][u], [32, 32, 25, 17][u]))
        intervals.append(set(ok))
    groups = [
        ([0], 16, 11),
        ([0, 1], 24, 15),
        ([3], 17, 12),
        ([2, 3], 25, 15),
        ([0, 1, 2, 3], 32, 19),
    ]
    for sub in range(1, 16):
        subset = {k for k in range(4) if sub >> k & 1}
        union = set.union(*(intervals[k] for k in subset))
        assert any(subset <= set(g) and limit <= len(union) for g, limit, r in groups)
    total = 0
    for g, k, r in groups:
        z = one(len(g), k, r)
        total += z
        print(g, k, r, float(z))
    print("total", float(total), total)
    assert total < Q(12, 1000)
    # Enumerate pairs of displacements and ordinals explicitly.
    count = 0
    for c, d in it.product(range(4), repeat=2):
        for x in intervals[c]:
            for y in intervals[d]:
                for a in range(32):
                    assert (
                        0 <= a + 4 * x + 32 * c - 64 < 128
                        and 0 <= x + 4 * y + 32 * d - 64 < 128
                    )
                    count += 1
    print("checked pairs", count)


check()
