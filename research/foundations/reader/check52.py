"""Inspect block 52 at identity resolution with 21 assembled words per reading."""

from loop_words import allcovers
from reader_words import labels, constraint, ways, dp, read
import sys
import numpy as np


def check(w, alt):
    p = len(w)
    n = sum(w)
    order = (list(range(p)), alt)
    parts = list(ways(constraint(*(labels(w, r) for r in order))))
    steps = dp(parts)
    assert min(a + b for a, b in steps[-1]) == 42
    endpoints = []
    word = []
    off = np.cumsum([0] + w)
    start = np.arange(n, dtype=np.int32)
    for r in order:
        cells = np.concatenate([start[off[i] : off[i + 1]] for i in r])
        u = start[(start % 8 != 7) & (start < n // 8 * 8)]
        endpoints.append((cells[u], cells[u + 1]))
        word.append(u // 8)
    tested = []
    shortest = n
    for c in allcovers(parts, steps, 21, 21):
        assert len(c) == 42
        s = np.full(n, -1, dtype=np.int32)
        for j, ((a, b), t) in enumerate(zip(endpoints, word)):
            keep = np.ones(n // 8, dtype=bool)
            keep[[v for x, v in c if x == j]] = False
            loc = keep[t]
            x = a[loc]
            y = b[loc]
            assert ((s[x] < 0) | (s[x] == y)).all()
            s[x] = y
        # Under each cover find a cycle of compulsory successors. Pointer
        # doubling with an absorbing end detects whether any survives n steps.
        v = np.r_[s, -1].astype(np.int32)
        for _ in range(int(n).bit_length()):
            v = v[v]
        i = int(v.max())
        assert i >= 0
        h = 1
        z = s[i]
        while z != i:
            assert 0 <= z and h < n
            h += 1
            z = s[z]
        tested.append(h)
        shortest = min(shortest, h)
    print(
        "block 52, covers",
        len(tested),
        "every one cyclic, least length witnessed",
        shortest,
    )
    assert len(tested) == 24


if __name__ == "__main__":
    for i, w, a, r in read(sys.argv[1]):
        if i == "52":
            check(w, a)
            break
    else:
        raise ValueError("missing block")
