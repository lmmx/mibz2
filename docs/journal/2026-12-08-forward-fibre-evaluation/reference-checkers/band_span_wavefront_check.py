"""Reference check: reorder spans of source translation bands, not payload pieces.
No timing claims. Explicit row map used only to build bands and for oracle checking.
"""

from bisect import bisect_right
from itertools import permutations, product
from random import Random
from collections import Counter


def bands(p):
    starts = [0] + [i for i in range(1, len(p)) if p[i] != p[i - 1] + 1] + [len(p)]
    return [(a, b, p[a]) for a, b in zip(starts, starts[1:])]


def std(L):
    p = [0] * len(L)
    for j, i in enumerate(sorted(range(len(L)), key=L.__getitem__)):
        p[i] = j
    return p


def direct(p, lo, hi):
    result = {}
    for b in range(lo, hi):
        x = b
        steps = 0
        while True:
            x = p[x]
            steps += 1
            if lo <= x < hi:
                break
        result[b] = (x, steps)
    return result


def wave(p, lo, hi):
    bs = bands(p)
    starts = [a for a, b, y in bs]
    order = sorted(range(len(bs)), key=lambda j: bs[j][2])
    floor = [(lo, hi - lo, lo)]
    exits = {}
    steps = 0
    totals = Counter()
    while floor:
        steps += 1
        data = []
        spans = {}
        # one output stream in source order; only span metadata indexed by band
        for x, w, o in floor:
            j = bisect_right(starts, x) - 1
            while w:
                a, b, y = bs[j]
                k = min(w, b - x)
                dest = y + x - a
                if j not in spans:
                    spans[j] = [len(data), 0]
                assert spans[j][0] + spans[j][1] == len(data)
                # remove exits without changing order of surviving pieces
                t = dest
                while t < dest + k:
                    e = min(dest + k, lo if t < lo else hi if t < hi else dest + k)
                    if lo <= t < hi:
                        for u in range(e - t):
                            assert o + t - dest + u not in exits
                            exits[o + t - dest + u] = (t + u, steps)
                    else:
                        data.append((t, e - t, o + t - dest))
                        spans[j][1] += 1
                    t = e
                totals["subpieces"] += 1
                x += k
                w -= k
                o += k
                j += 1
        totals["next_records"] += len(data)
        totals["nonempty_spans"] += sum(n > 0 for _, n in spans.values())
        totals["dense_band_slots"] += len(bs)
        nxt = []
        for j in order:
            if j in spans:
                s, n = spans[j]
                nxt.extend(data[s : s + n])
        assert len(nxt) == len(data)
        assert all(a + w <= b for (a, w, _), (b, _, _) in zip(nxt, nxt[1:]))
        floor = nxt
    return exits, totals


def main():
    cases = Counter()
    stats = Counter()

    def check(p, l, h, kind):
        ans, c = wave(p, l, h)
        assert ans == direct(p, l, h), (p, l, h, ans, direct(p, l, h))
        cases[kind] += 1
        stats.update(c)

    for n in range(1, 8):
        for p in permutations(range(n)):
            for l in range(n):
                for h in range(l + 1, n + 1):
                    check(p, l, h, "arbitrary_permutation_intervals")
    rng = Random(20261208)
    for _ in range(2000):
        n = rng.randint(2, 300)
        L = [rng.randrange(rng.choice([2, 3, 8, 16])) for i in range(n)]
        p = std(L)
        l = rng.randrange(n)
        h = rng.randint(l + 1, n)
        check(p, l, h, "random_column_intervals")
        q, _ = wave(p, l, h)
        q = [q[i][0] - l for i in range(l, h)]
        if len(q) > 1:
            a = rng.randrange(len(q))
            b = rng.randint(a + 1, len(q))
            check(q, a, b, "random_nested_intervals")
            sub, _ = wave(q, a, b)
            d = direct(p, l + a, l + b)
            # verify weighted heights through nesting, separately from immediate step count
            first = direct(p, l, h)
            for v in range(a, b):
                x = v
                t = 0
                while True:
                    t += first[l + x][1]
                    x = q[x]
                    if a <= x < b:
                        break
                assert (l + x, t) == d[l + v]
    print("cases", dict(cases), "total", sum(cases.values()), "mismatches 0")
    print("diagnostic counts (all cases, not corpus or timing):", dict(stats))


if __name__ == "__main__":
    main()
