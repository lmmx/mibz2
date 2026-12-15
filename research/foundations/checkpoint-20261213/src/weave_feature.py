"""Exact quotient on the finite witnesses by all functions of short bit intervals."""

import csv, sys, argparse
from collections import Counter
from weave import book, pairs
from weave_basis import controls
from weave_spacing import entries, select

WINDOWS = (1, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192)


def extend(d, z):
    while z:
        j = z.bit_length() - 1
        if j not in d:
            d[j] = z
            return
        z ^= d[j]


def windows(p, q, w):
    prev = -1
    for i, u in enumerate(q):
        j = max(prev, i)
        while j + 1 < len(q) and p[j + 1] - u < w:
            j += 1
        if j > prev:
            yield i, j
            prev = j


def features(xs, p, q, out=None):
    d = {}
    n = len(xs)
    done = set()
    stats = []
    for w in WINDOWS:
        for i, j in windows(p, q, w):
            if len(d) == n:
                break
            if (i, j) in done:
                continue
            done.add((i, j))
            # Nonzero patterns suffice as differences from actual body.
            grab = (1 << (j + 1)) - (1 << i)
            occ = {}
            for k, h in enumerate(xs):
                z = h & grab
                if z:
                    occ[z] = occ.get(z, 0) | (1 << k)
            for y in occ.values():
                extend(d, y)
        stats.append(n - len(d))
    if out is None:
        return stats
    for i in range(n):
        if i not in d:
            d[i] = 1 << i
    row = [1 << i for i in range(n)]
    for j in reversed(range(n)):
        for i in pairs(d[j] ^ (1 << j)):
            row[i] ^= row[j]
    # One row per relation. For each W its suffix annihilates
    # all features at that W. List in reverse to give a prefix.
    keys = list(d)
    R = [row[k] for k in reversed(keys[-stats[0] :])]
    assert len(R) == stats[0]
    if n <= 256:
        for j, v in enumerate(R):
            for k, y in enumerate(d.values()):
                assert ((v & y).bit_count() & 1) == (k + j == n - 1)
    print(n, len(R), *stats, file=out)
    for v in R:
        print(format(v, "x"), file=out)
    return stats


def run(args):
    data = controls(args.orders)
    sh = book(args.directory + f"weave{args.cap}.tsv")
    totals = Counter()
    tails = Counter()
    hi = Counter()
    wr = open(args.emit, "w") if args.emit else None
    tab = csv.writer(open(args.csv, "w")) if args.csv else None
    if tab:
        tab.writerow(["block", "choices", "rows", *WINDOWS])
    for k, p, q in entries(args.directory + "weave_span.tsv"):
        if k < args.lo or k >= args.hi:
            continue
        count = len(sh[k]["control"])
        if args.cap == "wide":
            gap, slots = select(p, q, count)
            p = [p[i] for i in slots]
            q = [q[i] for i in slots]
        elif int(args.cap):
            assert int(args.cap) == count
            p = p[-count:]
            q = q[-count:]
        assert count == len(p)
        xs = data.pop(k)
        if wr:
            print(k, file=wr)
        s = features(xs, p, q, wr)
        if tab:
            tab.writerow([k, count, len(xs), *s])
        for w, y in zip(WINDOWS, s):
            totals[w] += y
            tails[w] += y > 0
            hi[w] += y >= 64
    print("window", "sum residual", "blocks", "at least 64")
    for w in WINDOWS:
        print(w, totals[w], tails[w], hi[w])


if __name__ == "__main__":
    a = argparse.ArgumentParser()
    a.add_argument("cap")
    a.add_argument("orders")
    a.add_argument("--directory", default="results/")
    a.add_argument("--lo", type=int, default=0)
    a.add_argument("--hi", type=int, default=431)
    a.add_argument("--emit")
    a.add_argument("--csv")
    run(a.parse_args())
