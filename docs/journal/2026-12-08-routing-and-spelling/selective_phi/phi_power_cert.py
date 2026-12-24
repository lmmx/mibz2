#!/usr/bin/env python3
"""Finite checks for open-path winner phases and Fibonacci powers.

Keep beside phi_paths.py and selective_phi.py. Run with assertions enabled.
No large corpus or external package is needed.
"""

from bisect import bisect_right
from itertools import product
from math import prod

from phi_paths import paths
from selective_phi import oracle, runs


def potential(records):
    stats = paths(records, 0)[2]
    initial = prod(w - 1 for _, w in records if w > 1)
    assert 2 ** stats["phases"] <= initial
    return stats


def exhaustive(alphabet, limit):
    count = 0
    for n in range(2, limit + 1):
        for L in product(range(alphabet), repeat=n):
            if oracle(L, 0) is not None:
                potential(runs(L))
                count += 1
    print("phase-potential columns", alphabet, limit, count)


def powers(F, m):
    """Check all possible periods by integer spacing on the rotation circle."""
    n, a = F[m], F[m - 1]
    points = [0]
    for d in range(1, n):
        i = bisect_right(F, d) - 1
        t = d * a % n
        assert min(t, n - t) >= F[m - i]
        points.insert(bisect_right(points, t), t)
        if d == F[i] or d + 1 == F[i + 1]:
            high = max(k - j for j, k in zip(points, points[1:] + [n]))
            assert high <= F[m - i + 2] <= 3 * F[m - i]
    # Directly test fourth powers at every rotation starting point.
    word = "".join(str(int((i * a % n) >= n - a)) for i in range(n)) * 2
    for d in range(1, n // 4 + 1):
        assert all(word[i : i + 3 * d] != word[i + d : i + 4 * d] for i in range(n))


def slabs(F, m, g):
    q, a, b = F[m], F[m - 1], F[m - 2]
    records = [
        pair
        for i in range(g)
        for pair in ((3 * i + 2, a), (3 * ((i - 1) % g), 1), (3 * i + 1, b - 1))
    ]
    L = [c for c, w in records for _ in range(w)]
    assert runs(L) == records
    psi = sorted(range(len(L)), key=L.__getitem__)
    for x, nxt in enumerate(psi):
        i, j = divmod(x, q)
        assert nxt == (((i + 1) % g) * q + a if j == 0 else i * q + ((j + a) % q))
    truth = oracle(L, 0)
    assert truth is not None
    answers, _, stats = paths(records, 0)
    assert all(answers[h] == rec[2:5] for h, rec in truth.items())
    one = potential(records[:3]) if g == 1 else potential([(2, a), (0, 1), (1, b - 1)])
    assert stats["s"] == stats["b"] == 2 * g
    assert stats["ties"] == 4 * g
    assert stats["phases"] == g * one["phases"]
    for i in range(g):
        lengths = [answers[q * i + j][0] for j in (a, a + 1)]
        assert sum(lengths) == q - 1 and max(lengths) * 2 >= q - 1
        assert max(lengths) <= 2 ** one["ties"] * 4 ** one["phases"]
    return stats


if __name__ == "__main__":
    exhaustive(2, 14)
    exhaustive(3, 9)
    F = [0, 1]
    for _ in range(16):
        F.append(F[-1] + F[-2])
    for m in range(6, 18):
        powers(F, m)
        for g in (1, 2, 4, 8):
            stats = slabs(F, m, g)
        print(
            "periods checked through",
            F[m] - 1,
            "slabs",
            g,
            "ties",
            stats["ties"],
            "strict",
            stats["strict"],
            "phases",
            stats["phases"],
        )
