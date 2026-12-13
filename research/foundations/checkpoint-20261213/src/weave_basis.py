"""Verify the claimed joint ranks, using labelled positions and input bit masks.
No dependence on the searcher's signed arithmetic or interlacement equation.
Use alongside weave_bzip.cpp for the independent byte/check and syntax tests.
"""

import argparse, csv
from collections import Counter, defaultdict
from weave import instances, pairs, vals
from weave_product import Basis
from weave_measure import classes


def controls(filename):
    x = defaultdict(list)
    with open(filename) as f:
        for row in f:
            k, i, raw = row.split()
            assert len(x[int(k)]) == int(i) - 1
            x[int(k)].append(int(raw[::-1], 16))
    return x


def solve(a, ms, check):
    m = a.m
    scale = [0] * m
    needed = linear = full = extra = 0
    big = 0
    for cc in a.cc:
        n = cc.bit_count()
        v = min(vals(a.b[i]) for i in pairs(cc))
        for i in pairs(cc):
            scale[i] = v
        linear += n - 1
        # In these three projections, every size-three component is a path.
        # There are just three legal masks there, 000 and the two edges.
        if n == 3:
            assert sum(a.g[i].bit_count() for i in pairs(cc)) == 4
            j = next(i for i in pairs(cc) if a.g[i].bit_count() == 2)
            assert vals(a.b[j]) == v
        needed += (n - 1) * (2 if n > 3 else 1)
        full += (n - 1) * int(v == 0)
        if n > 3:
            assert not v
            big |= cc
            extra += n - 1
    assert sum(x.bit_count() > 3 for x in a.cc) == 1
    c, k, _ = classes(a, 1)
    assert k == full
    fixed = sum(w for x, w in zip(c, a.w) if x == 0)
    affine = sum(w for x, w in zip(c, a.w) if not x & big)
    stats = dict(
        controls=m,
        one_lap_input_rank=linear,
        normalized_bound=needed,
        raw_parity=full,
        nonaffine=extra,
        cells=a.size,
        fixed=fixed,
        affine=affine,
    )
    if ms is None:
        return stats
    basis = Basis()
    moves = 0
    flags = [0] * len(a.w)
    for h in ms:
        assert 0 < h <= a.full and h.bit_count() % 2 == 0
        word, pos, _ = a.trial(h)
        for i, x in enumerate(pos):
            flags[i] |= x ^ a.pos[i]
        # Each reference predecessor enters head u or its twin at word address
        # pos[predecessor]+width[predecessor]. At u, that address minus pos[u] gives d.
        q = 0
        for i in range(m):
            x = a.head[i]
            y = a.tail[i]
            d = pos[y] - pos[x] if (h >> i) & 1 else 0
            assert d % (1 << scale[i]) == 0
            q |= ((d >> scale[i]) & 1) << i
        assert basis.insert((q << m) | h)
        moves += h.bit_count()
    assert len(basis) <= needed
    if check:
        assert len(basis) == needed, (a.k, len(basis), needed)
        assert all((not x) == (v == 0) == (not (v & 1)) for x, v in zip(c, flags))
    stats.update(witnesses=len(ms), moves=moves, missing=needed - len(basis))
    return stats


def run(args):
    data = None if not args.orders else controls(args.orders)
    tot = Counter()
    out = None
    for a in instances(args.cap, args.directory):
        if a.k < args.lo or a.k >= args.hi:
            continue
        stats = solve(a, None if data is None else data.pop(a.k, []), not args.relax)
        if args.out:
            if not out:
                out = csv.DictWriter(open(args.out, "w"), ["block", *stats])
                out.writeheader()
            out.writerow(dict(block=a.k, **stats))
        if stats.get("missing", 0):
            print("missing", a.k, stats["missing"])
        tot.update(stats)
        tot["blocks"] += 1
    if data:
        assert all(k < args.lo or k >= args.hi for k in data)
    print(args.cap, dict(tot))


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("cap")
    p.add_argument("--directory", default="results/")
    p.add_argument("--orders")
    p.add_argument("--out")
    p.add_argument("--lo", type=int, default=0)
    p.add_argument("--hi", type=int, default=431)
    p.add_argument("--relax", action="store_true")
    run(p.parse_args())
