"""Strict CRC lower bound, six fixed groups. Python 3, no dependencies."""
import sys
from collections import defaultdict
from itertools import combinations
from math import comb
from random import Random


def word_update(r, a):
    v = r ^ (a << 24)
    for _ in range(8):
        v = ((v << 1) & 0xffffffff) ^ (0x04c11db7 if v >> 31 else 0)
    return v


table = [word_update(0, i) for i in range(256)]


def crc(data):
    r = 0xffffffff
    for x in data:
        r = ((r << 8) & 0xffffffff) ^ table[(r >> 24) ^ x]
    return r ^ 0xffffffff


def inverse(last):
    return [j for j, x in enumerate(last) if x == 0] + [j for j, x in enumerate(last) if x == 1]


def one(p):
    j = p[0]
    k = 1
    while j:
        j = p[j]
        k += 1
    return k == len(p)


def dense(column, m):
    p = inverse(column)
    assert one(p)
    z = 7*m
    g = [0]*z
    image = []
    for i in range(z):
        h, j = 0, p[i]
        while j >= z:
            h += 1
            j = p[j]
        image.append(j)
        g[j] = h
    sort = sorted(g)
    assert sort == [a for a, w in enumerate((0, m, m, 2*m, m, m, m)) for _ in range(w)]
    flags = bytes(x > y for x, y in zip(g, sort))
    return image, flags


def make(m, p, j):
    z = 7*m
    d, e = list(range(m)), list(range(m, 2*m))
    a = [x+2*m for x in p[:m]]
    b = [x+2*m for x in p[m:]]
    late = list(range(4*m, 5*m))
    edges = [
        a, d[:j]+b[:m-j], list(range(5*m, 7*m)), d[j:]+b[m-j:],
        e[:j]+late[:m-j], e[j:]+late[m-j:]
    ]
    live = list(range(z))
    column = bytearray([1])*z
    for targets in edges:
        assert targets == sorted(targets)
        drop = set(targets)
        column.extend(x not in drop for x in live)
        live = [x for x in live if x not in drop]
    assert not live and len(column) == 31*m
    test = bytearray([1])*(2*m)+bytearray(2*m)+bytearray([1])*m+bytearray(2*m)
    for x in b[m-j:]:
        test[x] = 1
    return bytes(column), [x for group in edges for x in group], test


class Test:
    def __init__(self, m):
        self.m = m
        self.suffix = {}
        self.count = self.cases = self.distinctions = 0
        self.classes = defaultdict(dict)

    def run(self, last, choices):
        m = self.m
        p = inverse(last)
        assert one(p)
        signature = []
        first = None
        for j in choices:
            col, edges, test = make(m, p, j)
            image, flags = dense(col, m)
            assert image == edges and sum(flags) == 3*m+j and flags == test
            assert self.suffix.setdefault(j, col[14*m:]) == col[14*m:]
            if not first:
                first = col[:14*m]
            assert col[:14*m] == first
            for i, x in enumerate(p):
                v = image[2*m+i]
                while not 2*m <= v < 4*m:
                    v = image[v]
                assert v == x+2*m
            signature.append(crc(flags))
            self.cases += 1
        self.count += 1
        occupancy = bytes(last[i]+last[i+1] for i in range(0, 2*m, 2))
        group = self.classes[occupancy]
        if len(signature) == m+1:
            assert tuple(signature) not in group
            for old, ob in group.items():
                t = max(i for i in range(m) if p[m+i] != ob[i])
                assert abs(p[m+t]-ob[t]) == 1 and signature[m-t] != old[m-t]
                self.distinctions += 1
            group[tuple(signature)] = p[m:]

    def report(self):
        print('m',self.m,'n',31*self.m,'BWTs',self.count,'worlds',self.cases,
              'classes',len(self.classes),'max',max(map(len,self.classes.values())) or "partial",
              'adjacent checks',self.distinctions)


def exact_count(m):
    # Balanced words split by repetition count.
    return (comb(2*m, m)-sum(2*k*exact_count(k) for k in range(1,m) if m%k==0))//(2*m)


def small(top):
    for m in range(1, top+1):
        test = Test(m)
        for positions in combinations(range(2*m), m):
            word = bytearray(2*m)
            for i in positions:
                word[i] = 1
            if one(inverse(word)):
                test.run(word, range(m+1))
        assert test.count == exact_count(m)
        test.report()


def big_inputs():
    # Construct two balanced BWTs of aperiodic necklaces by sorting
    # cyclic rotations via doubling, at a legal block length.
    rng = Random(219311)
    m = 29032
    n = 2*m
    for _ in range(2):
        s = [0]*m+[1]*m
        rng.shuffle(s)
        rank = list(s)
        width = 1
        while width < n:
            pairs = [(rank[i], rank[(i+width)%n]) for i in range(n)]
            order = sorted(range(n), key=pairs.__getitem__)
            r = 0
            rank[order[0]] = 0
            for t in range(1, n):
                r += pairs[order[t-1]] != pairs[order[t]]
                rank[order[t]] = r
            if r == n-1:
                break
            width *= 2
        assert r == n-1
        yield m, bytes(s[i-1] for i in order), [0,1,m//2,m-1,m]


def big():
    test = None
    for m, data, selectors in big_inputs():
        if test is None:
            test = Test(m)
        test.run(data, selectors)
    test.report()


if __name__ == '__main__':
    assert crc(b'123456789') == 0xfc891918
    small(int(sys.argv[1]) if len(sys.argv)>1 else 9)
    big()
