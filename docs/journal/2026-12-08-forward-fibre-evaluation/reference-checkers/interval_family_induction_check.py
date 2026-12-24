# Interval-family lazy payload experiment.
from itertools import product
from random import Random
from collections import Counter


def std(L):
    p = [0] * len(L)
    for j, i in enumerate(sorted(range(len(L)), key=lambda i: L[i])):
        p[i] = j
    return p


def induce_direct(p, vals, l, h):
    Q = []
    V = []
    for b in range(l, h):
        x = b
        v = ()
        while True:
            v = vals[x] + v
            x = p[x]
            if l <= x < h:
                break
        Q.append(x - l)
        V.append(v)
    return Q, V


# DAG node: empty, slice of previous level, concatenation, slice of earlier family.
# Each node represents a vector of words; coordinate-wise concatenation.
class Arena:
    def __init__(self):
        self.nodes = []
        self.count = Counter()

    def add(self, t, *args):
        self.nodes.append((t, args))
        self.count[t] += 1
        return len(self.nodes) - 1

    def sl(self, node, k):
        return node if k == 0 else self.add("slice", node, k)

    def val(self, node, j):
        t, a = self.nodes[node]
        if t == "empty":
            return ()
        if t == "input":
            return (a[0][j + a[1]],)
        if t == "lookup":
            return self.val(a[0].locate(a[1] + j)[0], a[0].locate(a[1] + j)[1])
        if t == "slice":
            return self.val(a[0], j + a[1])
        if t == "cat":
            return self.val(a[0], j) + self.val(a[1], j)
        raise ValueError(t)


from bisect import bisect_right


class Layer:
    def __init__(self, records):
        self.records = sorted(records)
        self.starts = [x[0] for x in self.records]

    def locate(self, j):
        s, w, node = self.records[bisect_right(self.starts, j) - 1]
        assert s <= j < s + w
        return node, j - s


def induce_lazy(p, prev, l, h, arena, raw=None):
    n = len(p)
    # translation pieces of P
    ends = [0] * n
    i = 0
    while i < n:
        j = i + 1
        while j < n and p[j] == p[j - 1] + 1:
            j += 1
        for k in range(i, j):
            ends[k] = j
        i = j
    floor = [(l, h - l, l, arena.add("empty"))]
    exits = []
    visits = 0
    row_visits = 0
    while floor:
        nxt = []
        for x, w, b, node in floor:
            k = 0
            while k < w:
                z = x + k
                t = min(w - k, ends[z] - z)
                y = p[z]
                prefix = arena.sl(node, k)
                source = (
                    arena.add("input", raw, z) if prev is None else arena.add("lookup", prev, z)
                )
                cat = arena.add("cat", source, prefix)
                visits += 1
                row_visits += t
                a = y
                while a < y + t:
                    e = min(y + t, l if a < l else h if a < h else y + t)
                    sub = arena.sl(cat, a - y)
                    base = b + k + a - y
                    if l <= a < h:
                        exits.append((base - l, e - a, a - l, sub))
                    else:
                        nxt.append((a, e - a, base, sub))
                    a = e
                k += t
        floor = sorted(nxt)
    q = [None] * (h - l)
    records = []
    for b, w, e, node in exits:
        q[b : b + w] = range(e, e + w)
        records.append((b, w, node))
    assert None not in q
    return q, Layer(records), visits, row_visits


# Test all arbitrary binary and ternary columns, nested deterministic sections + random.
cases = 0
checks = 0
stats = Counter()
for alph, top in [(2, 7), (3, 5)]:
    for n in range(1, top + 1):
        for L in product(range(alph), repeat=n):
            p = std(L)
            vals = [(x,) for x in L]
            for l in range(n):
                for h in range(l + 1, n + 1):
                    ar = Arena()
                    q, lay, v, r = induce_lazy(p, None, l, h, ar, raw=L)
                    qd, vd = induce_direct(p, vals, l, h)
                    assert q == qd and [ar.val(*lay.locate(j)) for j in range(h - l)] == vd
                    cases += 1
                    stats["pieces1"] += v
                    stats["rows1"] += r
                    m = h - l
                    # a deterministic proper subinterval if possible
                    if m > 1:
                        a = m // 3
                        b = m - max(1, m // 3) if m > 2 else 1
                        if b <= a:
                            b = a + 1
                        q2, lay2, v2, r2 = induce_lazy(q, lay, a, b, ar)
                        q2d, v2d = induce_direct(p, vals, l + a, l + b)
                        assert q2 == q2d and [ar.val(*lay2.locate(j)) for j in range(b - a)] == v2d
                        checks += 1
                        stats["pieces2"] += v2
                        stats["rows2"] += r2
cases, checks, stats
rng = Random(20261208)
randcases = 0
maxdepth = 0
for _ in range(1000):
    n = rng.randint(2, 100)
    A = rng.randint(2, 8)
    L = tuple(rng.randrange(A) for i in range(n))
    p = std(L)
    vals = [(x,) for x in L]
    q = p
    lay = None
    lo = 0
    hi = n
    ar = Arena()
    for k in range(3):
        m = len(q)
        if m <= 1:
            break
        a = rng.randrange(m)
        b = rng.randint(a + 1, m)
        q, lay, v, r = induce_lazy(q, lay, a, b, ar, raw=L if k == 0 else None)
        lo += a
        hi = lo + b - a
        qd, vd = induce_direct(p, vals, lo, hi)
        assert q == qd and [ar.val(*lay.locate(j)) for j in range(len(q))] == vd
        randcases += 1
        maxdepth = max(maxdepth, k + 1)
randcases, maxdepth
