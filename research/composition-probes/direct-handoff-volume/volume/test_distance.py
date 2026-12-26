#!/usr/bin/env python3
"""Compute the least intervening footprint by explicit assignment of all workers."""

from collections import Counter
from itertools import product
import random

import distance as d
from test_gates import schedules
from test_locality import random_case


def verify(jobs, width, weights, counts):
    """Enumerate all legal colorings. Store an independent minimum for each pair."""
    f = d.Flow(jobs, width, False)
    starts = [(k, i, e) for e, (k, i, w) in enumerate(f.events) if k in (0, 2)]
    released = [len(f.events)] * width
    for e, (_, _, w) in enumerate(f.events):
        released[w] = min(released[w], e)
    lines = [[] for _ in range(width)]
    ends = [-1] * width
    record = [None] * len(jobs)
    low = [None] * len(jobs)
    current = [None] * len(jobs)

    def visit(ix, seen):
        if ix == len(starts):
            counts["assignments"] += 1
            for k, v in enumerate(record):
                if v is None:
                    continue
                if low[k] is None:
                    low[k] = v
                else:
                    low[k] = tuple(map(min, low[k], v))
            if seen:
                counts["original"] += 1
                current[:] = record
            return
        kind, i, e = starts[ix]
        j = jobs[i]
        for w in range(width):
            if ends[w] >= e or released[w] > e:
                continue
            old = ends[w]
            ends[w] = j.published if kind == 0 else j.returned
            if kind == 2:
                if (0, i) in lines[w]:
                    at = lines[w].index((0, i))
                    section = [weights[k // 2][q] for k, q in lines[w][at + 1 :]]
                    y = sum(x[0] for x in section)
                    b = max((x[1] for x in section), default=0)
                    t = max((x[2] for x in section), default=0)
                    record[i] = (y + b, y + t, y)
                else:
                    record[i] = None
            lines[w].append((kind, i))
            visit(ix + 1, seen and f.events[e][2] == w)
            lines[w].pop()
            ends[w] = old

    visit(0, True)
    for i, ans in enumerate(low):
        assert d.recorded(f, i, weights) == current[i]
        got, peak = d.cheapest(f, i, weights)
        assert ans == got
        counts["pairs"] += 1
        counts["tradeoffs"] += int(peak > 1)
        if ans is not None and current[i] is not None:
            assert all(x <= y for x, y in zip(ans, current[i], strict=True))
    counts["orders"] += 1


def prices(n, r):
    """Nonuniform footprint, with zero and asymmetric charges."""
    tape = [r.randrange(15) for _ in range(n)]
    a = [(0, t * r.choice((1, 3)), t) for t in tape]
    b = [(r.randrange(30), t, t) for t in tape]
    return a, b


def main():
    """Test tiny orders exhaustively, then asymmetric orders with up to six blocks."""
    r = random.Random(1556)
    counts = Counter()
    for n, w in product(range(1, 4), repeat=2):
        for win in sorted({1, 2, w * 4}):
            for jobs in schedules(n, w, win):
                verify(jobs, w, prices(n, r), counts)
    assert counts["orders"] == 20001
    print("small", *counts.items())
    counts.clear()
    gen = random.Random(20261226)
    for _ in range(175):
        w = gen.randrange(2, 5)
        n = gen.randrange(3, 7)
        win = gen.randrange(1, 5)
        jobs = random_case(gen, n, w, win)
        for _ in jobs:
            gen.randrange(1, 100)
        verify(jobs, w, prices(n, r), counts)
    assert counts["orders"] == counts["original"] == 175
    assert counts["assignments"] == 497571
    print("random", *counts.items())


if __name__ == "__main__":
    assert __debug__
    main()
