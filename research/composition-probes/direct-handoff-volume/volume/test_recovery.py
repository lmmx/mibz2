#!/usr/bin/env python3
"""Check reconstruction from a legal set of paid endpoint pairs, without the original matching."""

from collections import Counter
import random

from recover_chain import assignment
from test_locality import random_case
from together import Cover


def active(q, x):
    """Read rewarded pairs by following each predecessor all the way to an entry."""
    pairs = Counter()
    for t in q.terms:
        j = t.end
        while j in q.allowed:
            j = q.root[x[j]]
            if j == t.start:
                pairs[j, t.end] = 1
                break
    return pairs


def main():
    """Preserve the chosen pairs across exact small cases and abstain for empty sets."""
    r = random.Random(31357)
    counts = Counter()
    for _ in range(500):
        d = r.randrange(2, 6)
        n = r.randrange(3, 12)
        jobs = random_case(r, n, d, r.randrange(2, 7))
        c = Cover(jobs, d, [r.randrange(1, 500) for _ in jobs])
        for q in c.pieces(c.rewards("any")[2]):
            x = {v: c.original[v] for v in q.allowed}
            received = active(q, x)
            if not received:
                assert assignment(q, q.allowed, received) is None
                counts["empty"] += 1
                continue
            assert q.revenue(x) == sum(t.value * received[t.start, t.end] for t in q.terms)
            for allow in (
                q.allowed,
                {
                    v: tuple(a for a in vs if a == x[v] or r.randrange(3))
                    for v, vs in q.allowed.items()
                },
            ):
                y = assignment(q, allow, received)
                assert y is not None and all(y[v] in us for v, us in allow.items())
                assert active(q, y) >= received
                assert q.revenue(y) >= q.revenue(x)
                counts["proofs"] += 1
                counts["obligations"] += len(received)
    print("verified", *counts.items())


if __name__ == "__main__":
    assert __debug__
    main()
