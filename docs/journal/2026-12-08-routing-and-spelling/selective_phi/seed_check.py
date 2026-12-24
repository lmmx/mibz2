#!/usr/bin/env python3
"""Exhaustive verifier for sparse_ports and seed_plan. No corpus files."""

from collections import Counter
from itertools import product
from random import Random
import json
from at1 import oracle_setup, bwt, families, closed
from selective_phi import runs
from regroup import paths as regroup
from seed_plan import contract, rank, charts, plan, emit


def mask(rows):
    return {p: p + d for l, r, d in rows for p in range(l, r)}


def oracle(text, sa, L, extent):
    # Independent row-neighbour search and donor readiness oracle.
    n = len(text)
    isa = [None] * n
    for y, p in enumerate(sa):
        isa[p] = y
    first, second = {}, {}
    p = 0
    while p < n:
        best = 0
        for z in (isa[p] - 1, isa[p] + 1):
            if 0 <= z < n and sa[z] < p:
                j = sa[z]
                length = 0
                cap = n - p if extent is None else min(n - p, extent[max(isa[p], z)])
                while length < cap and text[p + length] == text[j + length]:
                    length += 1
                if length > best:
                    best, src = length, j
        if best < L:
            p += 1
        else:
            for i in range(best):
                first[p + i] = src + i
            p += best
    gaps = set(range(n)) - first.keys()
    required = set(first.values()) & gaps
    for x in gaps - required:
        for z in (isa[x] - 1, isa[x] + 1):
            if 0 <= z < n and sa[z] in first and text[x] == text[sa[z]]:
                second[x] = sa[z]
                break
    return first, second, gaps - second.keys()


def reference(col, rho, base):
    sa, owner, cert = base
    f = sorted(col)
    n = len(col)
    sa = [(sa[x] - sa[rho]) % n for x in range(n)]
    text, extent = [None] * n, {}
    for x, p in enumerate(sa):
        text[p] = f[x]
        h, j = owner[x]
        c, e, _ = cert[h]
        extent[x] = c - 1 - j + int(e > 0 and f[e] == f[e - 1])
    return text, extent, sa


def test(col, rhos, levels, totals):
    base = oracle_setup(col)
    if base is None:
        return
    rec = runs(col)
    _, _, dyn = regroup(rec, 0)
    full = closed(rec)
    totals["columns"] += 1
    for rho in rhos:
        totals["anchored"] += 1
        w, paths, cert, owner, end = contract(rec, rho)
        assert cert == base[2]
        assert set(owner) == {(h - 1) % len(col) for h in cert} | {rho}
        assert all(base[1][x] == a for x, a in owner.items())
        assert all(
            w.count[i] == dyn[j]
            for i, j in [("A", "actions"), ("split", "splits"), ("merge", "merges")]
        )
        assert all(w.count[k] == full[k] for k in ("K", "M"))
        text, extent, sa = reference(col, rho, base)
        q, n = rank(cert, owner, rho)
        assert all(sa[h] == p for h, p in q.items())
        for exact in [False, True]:
            sides = charts(cert, owner, q, n, end, exact, Counter())
            for L in levels:
                waves = plan(sides, n, L)
                job, stats = emit(w, paths, cert, end, q, n, waves)
                assert job == text, (col, rho, L, waves)
                actual = (
                    mask(waves[0]),
                    mask(waves[1]),
                    {p for l, r in waves[2] for p in range(l, r)},
                )
                assert actual == oracle(text, sa, L, None if exact else extent), (
                    col,
                    rho,
                    L,
                    exact,
                )
                totals["plans"] += 1
                totals["second_wave"] += int(bool(waves[1]))
                totals["selective_internal"] += int(stats["needed_internal"] < w.count["internal"])
                totals["zero_internal"] += int(stats["needed_internal"] == 0 < w.count["internal"])


def main():
    result = {}
    for sigma, limit in ((2, 14), (3, 9)):
        tally = Counter()
        for n in range(1, limit + 1):
            for col in product(range(sigma), repeat=n):
                test(col, range(n), [1, 2, 4, 16], tally)
        result[str(sigma)] = tally
    rng = Random(431)
    tally = Counter()
    for _ in range(300):
        n = rng.randrange(16, 200)
        sigma = rng.choice([2, 2, 3, 8])
        word = [rng.randrange(sigma) for _ in range(n)]
        if all(word != word[j:] + word[:j] for j in range(1, n)):
            col, rho = bwt(word)
            test(col, [rho, rng.randrange(n)], [1, 3, 8, 16], tally)
    result["random"] = tally
    tally = Counter()
    for name, col, rho in families():
        test(col, [rho], [2, 16], tally)
    result["families"] = tally
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
