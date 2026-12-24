"""Exact batched expansion of deferred interval families. Counts, not timings.
Standalone; includes reference induction definitions from interval_family_induction_check.py.
"""

from collections import Counter
from itertools import product
from random import Random
from bisect import bisect_right
import json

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


def tape(ar, layer):
    """Each leaf is (root row start, width, original-column start).
    For any given root row, its leaf events occur in forward word order.
    """
    events = []
    stats = Counter()

    def visit(node, j, w, r):
        stats["batch_calls"] += 1
        stats["scalar_equivalent_calls"] += w
        t, a = ar.nodes[node]
        if t == "empty":
            return
        if t == "input":
            events.append((r, w, a[1] + j))
            return
        if t == "slice":
            visit(a[0], j + a[1], w, r)
            return
        if t == "cat":
            visit(a[0], j, w, r)
            visit(a[1], j, w, r)
            return
        if t == "lookup":
            lay = a[0]
            x = a[1] + j
            end = x + w
            k = bisect_right(lay.starts, x) - 1
            while x < end:
                start, width, sub = lay.records[k]
                assert start <= x < start + width
                take = min(end - x, start + width - x)
                visit(sub, x - start, take, r)
                r += take
                x += take
                k += 1
            return
        raise AssertionError(t)

    for r, w, node in layer.records:
        visit(node, 0, w, r)
    stats["leaf_rectangles"] = len(events)
    stats["leaf_bytes"] = sum(w for r, w, x in events)
    stats["singleton_rectangles"] = sum(w == 1 for r, w, x in events)
    stats["wide_leaf_bytes"] = sum(w for r, w, x in events if w >= 8)
    return events, stats


def emit(L, m, events, order):
    # lengths by range-add; no word expansions, no per-byte length updates
    d = [0] * (m + 1)
    for r, w, x in events:
        d[r] += 1
        d[r + w] -= 1
    lens = []
    n = 0
    for v in d[:-1]:
        n += v
        lens.append(n)
    # output offsets in the requested word order
    pos = [0] * m
    total = 0
    for r in order:
        pos[r] = total
        total += lens[r]
    out = [None] * total
    start = pos[:]
    scatters = 0
    for r, w, x in events:
        for i in range(w):
            p = pos[r + i]
            assert out[p] is None
            out[p] = L[x + i]
            pos[r + i] += 1
        scatters += w
    assert all(v is not None for v in out)
    assert all(pos[i] == start[i] + lens[i] for i in order)
    return tuple(out), lens, scatters


def one(L, sections, rng):
    p = std(L)
    vals = [(x,) for x in L]
    q = p
    lay = None
    lo = 0
    ar = Arena()
    result = []
    for level, (a, b) in enumerate(sections):
        q, lay, _, _ = induce_lazy(q, lay, a, b, ar, raw=L if level == 0 else None)
        lo += a
        qd, vd = induce_direct(p, vals, lo, lo + len(q))
        assert q == qd
        ev, s = tape(ar, lay)
        order = list(range(len(q)))
        rng.shuffle(order)
        out, lens, _ = emit(L, len(q), ev, order)
        assert lens == list(map(len, vd))
        assert out == tuple(c for j in order for c in vd[j])
        # A genuine LF excursion cycle: emit in reverse LF encounter order.
        cycle = [0]
        v = q[0]
        while v != 0:
            cycle.append(v)
            v = q[v]
        assert len(set(cycle)) == len(cycle)
        # For the complete root order above, verifies words in arbitrary order, hence any cycle.
        s["arena_nodes"] = len(ar.nodes)
        s["roots"] = len(q)
        s["bands"] = 1 + sum(q[i] != q[i - 1] + 1 for i in range(1, len(q)))
        result.append(s)
    return result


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
    rng = Random(20261208)
    nchecks = 0
    cases = 0
    stats = Counter()
    for alphabet, top in [(2, 6), (3, 4)]:
        for n in range(1, top + 1):
            for L in product(range(alphabet), repeat=n):
                for l in range(n):
                    for h in range(l + 1, n + 1):
                        m = h - l
                        secs = [(l, h)]
                        if m > 1:
                            secs.append((0, max(1, m // 2)))
                        for s in one(L, secs, rng):
                            stats.update(s)
                            nchecks += 1
                        cases += 1
    for _ in range(500):
        n = rng.randint(2, 100)
        L = tuple(rng.randrange(5) for _ in range(n))
        m = n
        secs = []
        for _ in range(3):
            if m <= 1:
                break
            a = rng.randrange(m)
            b = rng.randint(a + 1, m)
            secs.append((a, b))
            m = b - a
        for s in one(L, secs, rng):
            stats.update(s)
            nchecks += 1
        cases += 1
    print("small and random:", cases, "inputs;", nchecks, "level comparisons; zero mismatches")
    print(dict(stats))
    # One illustrative synthetic text, not a corpus forecast.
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
    lo = sum(c < '"' for c in L)
    hi = sum(c < "2" for c in L)
    m = hi - lo
    qhi = sum(c == '"' for c in L)
    sec = [(lo, hi), (0, qhi)]
    print("synthetic length", len(L), "sections", sec)
    for k, s in enumerate(one(L, sec, rng), 1):
        print("level", k, dict(s))
    print("direct to final section", dict(one(L, [(lo, lo + qhi)], rng)[0]))


if __name__ == "__main__":
    main()
