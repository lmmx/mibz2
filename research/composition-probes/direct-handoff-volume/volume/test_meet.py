#!/usr/bin/env python3
"""Independently enumerate all allowed paths on the small orders, in both growth directions."""

from collections import Counter
import random

from find_chain import solve
from find_meet import proposal
from meet import Interior
from test_locality import random_case
from test_together import Cover, trial


def compare(q, allow, pivot):
    """Check the complete path set, predecessor links and rewards against a forward walk."""
    g = Interior(q, allow)
    seen = {}
    children = {}
    entry = set()
    for v, us in allow.items():
        for u in us:
            a = q.root[u]
            children.setdefault(a, []).append((u, v))
            if a not in allow:
                entry.add(a)

    def walk(seq, pred):
        chosen = set(seq)
        w = sum(t.value for t in q.terms if t.start in chosen and t.end in chosen)
        assert seq not in seen
        seen[seq] = (w, pred)
        for u, v in children.get(seq[-1], []):
            walk((*seq, v), pred | {(u, v)})

    for a in entry:
        walk((a,), set())
    n = len(seen)

    def grow(state, seq, profit, pred):
        for v, t, e in g.extend(state, pivot):
            edges = pred if e is None else pred | {e}
            if t is None:
                assert seen.pop(tuple(sorted(seq))) == (profit, edges)
            else:
                gain = sum(w for bit, w in g.gain[v] if state[2] & bit)
                grow(t, (*seq, v), profit + gain, edges)

    for s in g.entries():
        grow(s, (s[0],), 0, set())
    assert not seen
    return n


def main():
    """Compare with all labelings on small asymmetric orders and verify pair fees."""
    r = random.Random(20261226)
    price = random.Random(1712)
    count = Counter()
    for _ in range(175):
        d = r.randrange(2, 5)
        n = r.randrange(3, 7)
        win = r.randrange(1, 5)
        jobs = random_case(r, n, d, win)
        mass = [r.randrange(1, 100) for _ in jobs]
        size, best = trial(jobs, d, win, mass)
        c = Cover(jobs, d, mass)
        count["assignments"] += size
        results = []
        for q in c.pieces(c.rewards("any")[2]):
            restricted = {
                v: tuple(u for u in p if price.randrange(3)) or (p[0],)
                for v, p in q.allowed.items()
            }
            pivot = price.choice(list(q.allowed))
            for allow in (q.allowed, restricted):
                for k in (0, pivot, max(allow) + 1):
                    count["paths"] += compare(q, allow, k)
                    count["graphs"] += 1
            results.append(solve(q, c.original, proposal(q, c.original, pivot)))
        assert c.check("any", results, win)[0] == best[0]
        count["optima"] += 1
    print("verified", *count.items())


if __name__ == "__main__":
    assert __debug__
    main()
