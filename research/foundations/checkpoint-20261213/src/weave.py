"""Independent labelled address obligations for a family of disjoint switches."""

import csv
from itertools import accumulate
from collections import Counter
from pathlib import Path


def nums(s):
    return list(map(int, s.split(",")))


def pairs(bits):
    while bits:
        b = bits & -bits
        yield b.bit_length() - 1
        bits -= b


def vals(z):
    return (z & -z).bit_length() - 1 if z else 99


def book(path):
    return {int(d["block"]): d for d in csv.DictReader(open(path), delimiter="\t")}


def instances(cap=96, root="results/"):
    for k, d in book(Path(root) / f"weave{cap}.tsv").items():
        yield Graph(k, nums(d["widths"]), nums(d["order"]), d["control"])


def components(g, s):
    while s:
        t = s & -s
        u = 0
        while t:
            u |= t
            s ^= t
            h = 0
            for i in pairs(t):
                h |= g[i]
            t = h & s
        yield u


class Graph:
    def __init__(self, k, width, order, control=None):
        self.k, self.w, self.order = k, width, order
        m = self.m = len(order) // 2
        self.full = (1 << m) - 1
        assert (
            len(width) == len(order) == 1 + 2 * m
            and order[0] == 0
            and sorted(order) == list(range(2 * m + 1))
        )
        if control is not None:
            self.control = sum(int(x) << i for i, x in enumerate(control))
        self.pos = [0] * (2 * m + 1)
        self.head = [0] * m
        self.tail = [0] * m
        self.go = [None] * (2 * m + 1)
        self.C = [0] * (2 * m + 1)
        u = 0
        p = 0
        later = [0] * m
        g = [0] * m
        for j, x in enumerate(order):
            self.pos[x] = p
            p += width[x]
            self.go[order[j - 1]] = x
            if not x:
                continue
            i = (x - 1) // 2
            if u >> i & 1:
                self.tail[i] = x
                g[i] = self.C[self.head[i]] ^ u
                later[i] = g[i] & u
            else:
                self.head[i] = x
            u ^= 1 << i
            self.C[x] = u
        assert u == 0
        self.size = p
        self.b = [self.pos[t] - self.pos[h] for h, t in zip(self.head, self.tail)]
        self.g, self.later = g, later
        self.cc = list(components(g, self.full))

    def trial(self, S):
        x = 0
        r = []
        p = 0
        v = [0] * len(self.w)
        while True:
            r.append(x)
            v[x] = p
            p += self.w[x]
            x = self.go[x]
            if not x:
                break
            if S >> ((x - 1) // 2) & 1:
                x = x + 1 if x & 1 else x - 1
        if len(r) != len(self.w):
            return None
        d = [0] * self.m
        for i in pairs(S):
            d[i] = v[self.tail[i]] - v[self.head[i]]
        return r, v, d

    def check(self, S, r, v, d):
        p = 0
        for x in self.order:
            if x:
                i = (x - 1) // 2
                p += d[i] if self.tail[i] == x else -d[i]
            assert v[x] == self.pos[x] + p
        for i in pairs(S):
            assert self.b[i] == sum(d[j] for j in pairs(self.later[i])) - sum(
                d[j] for j in pairs(self.later[i] ^ self.g[i])
            )
        return True

    def before(self):
        s = []
        for x in self.go:
            if x and self.control >> ((x - 1) // 2) & 1:
                x = x + 1 if x & 1 else x - 1
            s.append(x)
        return s

    def survey(self):
        gap = []
        for cc in self.cc:
            v = min(vals(self.b[i]) for i in pairs(cc))
            o = sum(1 << i for i in pairs(cc) if vals(self.b[i]) == v)
            h = o
            for i in pairs(o):
                h |= self.g[i]
            t = cc ^ h
            l = list(components(self.g, o))
            gap.append((cc, v, t, l))
        return gap


def survey(cap):
    c = Counter()
    d = Counter()
    few = []
    for a in instances(cap):
        sizes = Counter()
        for cc, v, t, l in a.survey():
            m = cc.bit_count()
            sizes[m] += 1
            c["cc"] += 1
            c["isolate"] += m == 1
            c["dims"] += m - 1
            c["nontrivial_evens"] += int(m > 1 and v > 0)
            gap = t.bit_count() + len(l) - 1
            c["gap"] += gap
            c["missing"] += t.bit_count()
            if gap:
                d[(min(m, 20), min(5, t.bit_count()), min(5, len(l)))] += 1
                few.append((a.k, m, t.bit_count(), len(l), gap))
        c["n"] += a.m
        c["pieces"] += len(a.order)
        c["max"] += max(sizes)
        c["edges"] += sum(x.bit_count() for x in a.later)
    print(cap, c)
    print(d)
    print("gaps", len(few), sorted(few, key=lambda r: -r[-1])[:10])


def check96():
    a = book("../scratch/pivot.tsv")
    g = book("../scratch/circuits.tsv")
    for h in instances():
        k = h.k
        j = a[k]
        assert h.before() == nums(g[k]["successors"])
        assert len(h.w) == 193 and h.size == int(j["bytes"])
        T = sum(1 << i for i in nums(j["selections"]))
        r, v, d = h.trial(T)
        h.check(T, r, v, d)
        for mask, tag in ((-1, "moved"), (7, "misaligned")):
            assert sum(w for w, p, q in zip(h.w, h.pos, v) if (p - q) & mask) == int(
                j[tag]
            )
    print("all 233 graphs, widths, shifted bytes, misaligned bytes")


if __name__ == "__main__":
    check96()
    survey(96)
    survey(0)
