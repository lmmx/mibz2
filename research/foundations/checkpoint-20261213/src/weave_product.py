"""Rank comparison between raw bit selection and the resulting parity changes."""

from weave import *
from weave_gap import path


class Basis:
    def __init__(self):
        self.piv = {}

    def insert(self, h):
        while h:
            k = h.bit_length() - 1
            v = self.piv.get(k)
            if v is None:
                self.piv[k] = h
                return True
            h ^= v
        return False

    def __len__(self):
        return len(self.piv)


def joint(a, cc, v, with4=True):
    d = Basis()
    m = cc.bit_count()

    def change(r):
        return sum(1 << (a.m + i) for i in r if (a.b[r[0] + r[1] - i] >> v) & 1)

    for x in pairs(cc):
        for y in pairs(a.later[x]):
            h = (1 << x) | (1 << y)
            d.insert(h | change((x, y)))
    start = len(d)
    if with4:
        for x in pairs(cc):
            if len(d) == 2 * (m - 1):
                break
            targets = cc & ~(a.g[x] | ((2 << x) - 1))
            for y in pairs(targets):
                h = change((x, y))
                if not h:
                    continue
                if path(a.g, 1 << x, 1 << y):
                    d.insert(h)
                    if len(d) == 2 * (m - 1):
                        break
    return start, len(d)


def test(cap):
    edges = Counter()
    for a in instances(cap):
        for cc, v, t, l in a.survey():
            m = cc.bit_count()
            if m == 1:
                continue
            p, q = joint(a, cc, v)
            edges["components"] += 1
            edges["rank"] += 2 * (m - 1)
            edges["edge"] += p
            edges["P4"] += q
            if q != 2 * (m - 1):
                edges["bad"] += 1
                if edges["bad"] < 35:
                    print(a.k, m, p, q, v)
    print(cap, edges)


if __name__ == "__main__":
    test(96)
    test(0)
