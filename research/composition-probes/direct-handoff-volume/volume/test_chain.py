#!/usr/bin/env python3
"""Compare the path bound and its witnesses with explicit paths and schedules."""

from collections import Counter
from copy import deepcopy
from dataclasses import replace
import random

import chain
import meet
from find_chain import solve
from test_joint_prices import rejected
from test_locality import random_case
from test_together import Cover, trial


def brute(piece, allow, prices, required=()):
    """Enumerate all possible continuations without forgetting any previous node."""
    g = chain.Graph(piece, allow)
    price = dict(zip(allow, prices, strict=True))

    def walk(a, visited):
        mx = 0
        for v in g.child[a]:
            if any((a in visited) != paid for a, b, paid in required if v == b):
                continue
            earned = sum(t.value for t in piece.terms if t.start in visited and t.end == v)
            mx = max(mx, earned - price[v] + walk(v, visited | {v}))
        return mx

    return sum(prices) + sum(walk(a, {a}) for a in g.start)


def main():
    """Verify exact optimality, refusal to accept missing prices, and branch restrictions."""
    r = random.Random(20261226)
    price = random.Random(26122026)
    total = Counter()
    for _ in range(175):
        d = r.randrange(2, 5)
        n = r.randrange(3, 7)
        win = r.randrange(1, 5)
        jobs = random_case(r, n, d, win)
        mass = [r.randrange(1, 100) for _ in jobs]
        size, best = trial(jobs, d, win, mass)
        c = Cover(jobs, d, mass)
        total["assignments"] += size
        rec = []
        for q in c.pieces(c.rewards("any")[2]):
            rec.append(solve(q, c.original))
            for i in range(6):
                allow = {}
                for v, p in q.allowed.items():
                    allow[v] = tuple(u for u in p if price.randrange(3) or i == 0) or (p[0],)
                p = [price.randrange(-20, 101) for _ in allow]
                assert brute(q, allow, p) == chain.upper(q, allow, p, 1)
                total["bounds"] += 1
                for pivot in (0, tuple(allow)[len(allow) // 2], max(allow) + 1):
                    assert brute(q, allow, p) == meet.upper(q, allow, p, 1, pivot)
                    total["orientations"] += 1
                req = tuple(
                    (t.start, t.end, bool(j % 2)) for j, t in enumerate(q.terms) if j % 3 == i % 3
                )
                assert brute(q, allow, p, req) == chain.upper(q, allow, p, 1, req)
                total["filtered"] += 1
                fees = [(-1) ** j * (91 + j) for j in range(len(req))]
                changes = {(a, b): v for (a, b, _), v in zip(req, fees, strict=True)}
                shift = sum(v for (_, _, paid), v in zip(req, fees, strict=True) if paid)
                special = replace(
                    q,
                    terms=[
                        replace(t, value=t.value - changes.get((t.start, t.end), 0))
                        for t in q.terms
                    ],
                )
                pivot = tuple(allow)[i % len(allow)]
                assert brute(special, allow, p) + shift == meet.upper(
                    q, allow, p, 1, pivot, req, fees
                )
                total["fees"] += 1
                if q.terms and not i:
                    price_record = {"chain": p}
                    a, b = q.terms[0].start, q.terms[0].end
                    test = {"pair": [a, b, price_record, price_record]}
                    assert q.bound(test, Counter()) >= q.revenue(
                        {v: c.original[v] for v in q.allowed}
                    )
                    total["branches"] += 1
        res = c.check("any", rec, win)
        assert res[0] == best[0]
        total["optima"] += 1
        for i, (_, proof) in enumerate(rec):
            if proof is None:
                continue
            for bad in (None, {"chain": []}, {"chain": ["x"]}, {"chain": [0], "x": 1}):
                wrong = deepcopy(rec)
                wrong[i][1] = bad
                rejected(c, "any", wrong, win)
                total["invalid"] += 1
    print("verified", *total.items())


if __name__ == "__main__":
    assert __debug__
    main()
