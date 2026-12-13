"""Exact linear and shift-only statistics from tested saturation of component ranks."""

from weave import Graph, instances, pairs
from weave_gap import grow
from itertools import product
import csv, random, statistics
from collections import Counter, defaultdict


def classes(a, k):
    # k=0 means unrestricted integer, other denominators are 2**k.
    mask = a.full
    c = []
    rank = bits = 0
    for cc, v, t, l in a.survey():
        if k and k <= v or cc.bit_count() == 1:
            mask ^= cc
            continue
        rank += cc.bit_count() - 1
        bits += (cc.bit_count() - 1) * max(0, k - v)
        root = next(pairs(l[0]))
        b = a.b[root]
        if k and k == v + 1:
            c.append((1 << root, 0, 0, sum(l)))
            continue
        div = (1 << k) - 1 if k else -1
        plus = minus = 0
        for i in pairs(cc):
            if (a.b[i] & div) == 0:
                continue
            if ((a.b[i] - b) & div) == 0:
                plus |= 1 << i
            elif ((a.b[i] + b) & div) == 0:
                minus |= 1 << i
            else:
                break
        else:
            c.append((1 << root, plus, minus, plus | minus))

    def normal(z):
        z &= mask
        for root, on, off, change in c:
            if z & root and z & on == on and z & off == 0:
                z ^= change
        return z

    return [normal(z) for z in a.C], rank, bits


def endcheck(n=3000):
    r = random.Random(742138)
    ncase = hits = full = trials = 0
    failed = []
    for q in range(n):
        m = r.randrange(1, 10)
        t = list(range(1, 2 * m + 1))
        r.shuffle(t)
        a = Graph(q, [r.randrange(1, 10) for i in range(1 + 2 * m)], [0] + t)
        transitions = []
        for mask in range(1 << m):
            y = a.trial(mask)
            trials += 1
            if y is None:
                continue
            full += 1
            a.check(mask, *y)
            transitions.append([x - p for x, p in zip(y[1], a.pos)])
        ok = all(not grow(a, t, l)[1] for cc, v, t, l in a.survey())
        hits += int(ok)
        for k in [0, 1, 2, 3, 6, 12]:
            c, _, _ = classes(a, k)
            div = (1 << k) - 1 if k else -1
            reality = [tuple(p & div for p in field) for field in zip(*transitions)]
            if not k or ok:
                assert len(set(c)) == len(set(reality)) == len(set(zip(c, reality)))
                ncase += 1
            elif len(set(c)) > len(set(reality)):
                failed.append((q, k, m))
    print(
        "random cases",
        n,
        "all trials",
        trials,
        "one-lap",
        full,
        "passed sufficient test",
        hits,
        "exact classification checks",
        ncase,
        "misses just using full bound without certificate",
        len(failed),
    )


def write(cap, root="results/"):
    w = csv.writer(open(f"{root}weave_path{cap}.csv", "w"))
    w.writerow(["block", "i", "s", "t", "j"])
    mech = csv.writer(open(f"{root}weave_address{cap}.csv", "w"))
    fields = [
        "all",
        "fixed_pieces",
        "fixed_bytes",
        "bases",
        "rank",
        "bits",
        "cells",
        "largest",
        "max_terms",
    ]
    mech.writerow(["block", "k"] + fields)
    d = defaultdict(Counter)
    freq = Counter()
    for a in instances(cap, root):
        for cc, v, t, l in a.survey():
            _, pcs, wit = grow(a, t, l)
            assert not pcs
            for z in wit:
                w.writerow([a.k, *z])
            freq[("valuation", v)] += cc.bit_count() - 1
        for k in [0, 1, 2, 3, 4, 5, 6, 12]:
            c, rank, bits = classes(a, k)
            mass = Counter()
            for i, key in enumerate(c):
                mass[key] += a.w[i]
            r = dict(
                zip(
                    fields,
                    [
                        len(a.w),
                        c.count(0),
                        mass[0],
                        len(mass) - 1,
                        rank,
                        bits,
                        a.size,
                        max(mass.values()),
                        max(z.bit_count() for z in c),
                    ],
                )
            )
            mech.writerow([a.k, k, *r.values()])
            d[k].update(r)
    print(cap, sorted((v, q) for (_, v), q in freq.items() if q))
    print("k", *fields)
    for k, q in d.items():
        print(k, *q.values())


if __name__ == "__main__":
    endcheck()
    write(96)
    write(0)
