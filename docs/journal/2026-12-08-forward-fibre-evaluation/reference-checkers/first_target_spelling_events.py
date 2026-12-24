"""Reference: first-target wavefront -> origin-ordered depth events -> dictionary.
No timing claims. Standalone Python 3 reference.
"""

from itertools import product
from random import Random
from collections import Counter
import json


def lf(L):
    p = [0] * len(L)
    for i, j in enumerate(sorted(range(len(L)), key=L.__getitem__)):
        p[j] = i
    return p


def acquire(L, l, h):
    P = lf(L)
    n = len(L)
    ends = [0] * n
    a = 0
    while a < n:
        b = a + 1
        while b < n and L[b] == L[a]:
            b += 1
        ends[a:b] = [b] * (b - a)
        a = b
    # initial targets per letter, not consecutive original base rows
    initial = {}
    for i in range(l, h):
        c = L[i]
        y = P[i]
        if c not in initial:
            initial[c] = [y, y + 1]
        else:
            assert initial[c][1] == y
            initial[c][1] += 1
    events = []
    exits = []
    floor = []

    def cut(x, w, o, d, dst):
        while w:
            t = min(w, l - x if x < l else h - x if x < h else w)
            assert t > 0
            if l <= x < h:
                exits.append((o, t, x, d))
            else:
                dst.append((x, t, o))
            x += t
            o += t
            w -= t

    for c, (a, b) in sorted(initial.items()):
        events.append((a, 1, c))
        cut(a, b - a, a, 1, floor)
    d = 1
    sub = 0
    rows = 0
    while floor:
        d += 1
        buckets = {}
        for x, w, o in floor:
            rows += w
            while w:
                t = min(w, ends[x] - x)
                c = L[x]
                events.append((o, d, c))
                sub += 1
                cut(P[x], t, o, d, buckets.setdefault(c, []))
                x += t
                o += t
                w -= t
        floor = [p for c in sorted(buckets) for p in buckets[c]]
        assert all(x + w <= y for (x, w, _), (y, _, _) in zip(floor, floor[1:]))
    return P, events, exits, sub, rows


def spell(events, exits):
    # Python's sort is stable. Acquisition is chronological, so equal origins
    # already have ascending depth. No tree links or per-word successor walk.
    e = sorted(events, key=lambda x: x[0])
    g = sorted(exits)
    j = 0
    path = []
    out = []
    for o, w, x, h in g:
        while j < len(e) and e[j][0] <= o:
            _, d, c = e[j]
            j += 1
            if d > len(path):
                assert d == len(path) + 1
                path.append(c)
            else:
                path[d - 1] = c
        assert len(path) >= h
        out.append((o, w, x, tuple(reversed(path[:h]))))
    assert j == len(e)
    return out


def check(L, l, h):
    P, e, g, s, r = acquire(L, l, h)
    out = spell(e, g)
    ref = {}
    got = {}
    for b in range(l, h):
        x = b
        word = []
        while True:
            word.append(L[x])
            x = P[x]
            if l <= x < h:
                break
        ref[P[b]] = (x, tuple(reversed(word)))
    for o, w, x, word in out:
        for i in range(w):
            assert o + i not in got
            got[o + i] = (x + i, word)
    assert got == ref
    return Counter(
        events=len(e),
        groups=len(g),
        spelling_bytes=sum(z[3] for z in g),
        exterior_rows=r,
        subpieces=s,
        max_depth=max(z[3] for z in g),
    )


def cyclic_bwt(t):
    n = len(t)
    p = sorted(range(n), key=lambda i: t[i])
    r = [0] * n
    for j in range(1, n):
        r[p[j]] = r[p[j - 1]] + (t[p[j]] != t[p[j - 1]])
    k = 1
    while k < n and r[p[-1]] != n - 1:
        p.sort(key=lambda i: (r[i], r[(i + k) % n]))
        s = [0] * n
        for j in range(1, n):
            a, b = p[j - 1], p[j]
            s[b] = s[a] + ((r[a], r[(a + k) % n]) != (r[b], r[(b + k) % n]))
        r = s
        k *= 2
    return tuple(t[(i - 1) % n] for i in p)


def main():
    cases = 0
    for k, top in [(2, 9), (3, 6)]:
        for n in range(1, top + 1):
            for L in product(range(k), repeat=n):
                for l in range(n):
                    for h in range(l + 1, n + 1):
                        check(L, l, h)
                        cases += 1
    rng = Random(20261208)
    for _ in range(2000):
        n = rng.randint(2, 300)
        L = tuple(rng.randrange(rng.randint(2, 10)) for _ in range(n))
        l = rng.randrange(n)
        h = rng.randint(l + 1, n)
        check(L, l, h)
    print("exhaustive cases", cases, "random cases", 2000, "mismatches 0")
    rng = Random(42)
    t = json.dumps(
        [
            {
                "id": "Q" + str(i),
                "claim": "Q"
                + str(i % 13)
                + "$"
                + "".join(rng.choice("0123456789abcdef") for _ in range(32)),
                "type": "statement",
            }
            for i in range(350)
        ],
        separators=(",", ":"),
    )
    L = cyclic_bwt(t)
    l = sum(c < '"' for c in L)
    h = sum(c < "2" for c in L)
    print("synthetic n", len(L), "base", h - l, dict(check(L, l, h)))


if __name__ == "__main__":
    main()
