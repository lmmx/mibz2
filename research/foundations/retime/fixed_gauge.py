"""Structural test of the fixed-alphabet reduction. Standard library only for the main check."""

import argparse
from collections import Counter
from random import Random

DLO, A0, A1, X, LOW, E, HIGH, H, TAG0, TAG1, B0, B1, Q0, Q1, GL, GR, Z, DHI = range(18)


def bits(x, size, base):
    return bytes(base + ((x >> k) & 1) for k in range(size))


def necklace(tour, compact=False):
    """Any Euler circuit given by its consecutive departure vertices.
    Vertices 0..n-1 occur twice. Directed edges are indexed by their time.
    """
    n = len(set(tour))
    m = len(tour)
    assert Counter(tour) == Counter({v: 2 for v in range(n)})
    alpha = [A0] * (n + 2 * m)
    first = [TAG0] * len(alpha)
    left, right = set(), set()
    word = bytearray()
    for i, u in enumerate(tour):
        v = tour[(i + 1) % m]
        a, b = n + 2 * i, n + 2 * i + 1
        first[a] += int(u in left)
        left.add(u)
        alpha[b] += int(v in right)
        right.add(v)
    k = (len(alpha) - 1).bit_length()
    tag = [bytes([a]) + bits(j, k, B0) for j, a in enumerate(first)]
    if compact:
        alphabet = (B0, B1, Q0, Q1, Z)
        k = 1
        while 5**k < len(alpha):
            k += 1
        tag = [
            bytes([a]) + bytes(alphabet[(j // (5**t)) % 5] for t in range(k))
            for j, a in enumerate(first)
        ]
    T = k + 1
    for i, u in enumerate(tour):
        a, b = n + 2 * i, n + 2 * i + 1
        for j, v in enumerate((u, a, a, b, b)):
            word += tag[v]
            word.append(alpha[v])
            if j in (1, 3):
                word.append(X)
                if v == n:
                    word.append(255)
    j = word.index(255)
    main = bytes(word[j + 1 :] + word[:j])
    assert main.startswith(tag[n]) and main[-1] == X
    which = {t: i for i, t in enumerate(tag)}
    core = {j: which[main[j - T : j]] for j, a in enumerate(main) if a in (A0, A1)}
    assert Counter(core.values()) == Counter({v: 2 for v in which.values()})

    # Every position after a complete tag and before the next completed tag,
    # including the H terminating the linear main word.
    regular = set()
    for i, j in zip(core, list(core)[1:] + [len(main) + 1]):
        for p in range(i, j):
            regular.add(main[i - T : p])
    K = (max(map(len, regular)) + 1).bit_length()
    pad = bytearray([Z] * 7)
    for p, low, high in [(x, DLO, DHI) for x in sorted(regular)] + [
        (main[:j], LOW, HIGH) for j in range(T)
    ]:
        # Rank compares past in reverse. For nested contexts place the shortest
        # stopping copy nearest the original on its side of the rank interval.
        pad += bits(2**K - 1 - len(p), K, Q0) + bytes([low]) + p + bytes([GL])
        pad += bits(len(p), K, Q0) + bytes([high]) + p + bytes([GR])

    stub = bytes([H]) + pad + bytes([E])
    whole = stub + main
    return stub, whole, {i + len(stub): v for i, v in core.items()}, T


def orders(word):
    """X rank is lexicographic order of the past, last letter first."""
    n = len(word)
    rank = list(word[-1:] + word[:-1])
    step = 1
    while step < n:
        keys = [(a, rank[i - step]) for i, a in enumerate(rank)]
        order = sorted(range(n), key=keys.__getitem__)
        value = 0
        prev = None
        for i in order:
            if keys[i] != prev:
                value += 1
                prev = keys[i]
            rank[i] = value - 1
        if value == n:
            break
        step *= 2
    assert value == n
    # Independent f by stable sorting the last column.
    y = sorted(order, key=word.__getitem__)
    assert [(i + 1) % n for i in y] == order
    return order


class Graph:
    def __init__(self, word):
        self.word = word
        order = orders(word)
        self.run, self.vertices = {}, {}
        prev, cur = None, []
        for i in order:
            if word[i] != prev:
                cur = []
                self.vertices[len(self.vertices)] = cur
                prev = word[i]
            cur.append(i)
            self.run[i] = len(self.vertices) - 1
        self.multi = {v for v, q in self.vertices.items() if len(q) > 1}
        self.lab = [word[q[0]] for q in self.vertices.values()]
        self.inc = [set() for _ in self.lab]
        self.out = [set() for _ in self.lab]
        self.mass = Counter()
        for i in range(len(word)):
            u, v = self.run[i], self.run[(i + 1) % len(word)]
            self.out[u].add(v)
            self.inc[v].add(u)
            self.mass[u, v] += 1
        self.P, self.F = {}, {}
        for v in self.multi:
            self.P[v] = self.common(v, False)
            self.F[v] = self.common(v, True)
        self.chains = []
        for v in self.multi:
            for i in self.vertices[v]:
                j = (i + 1) % len(word)
                while self.run[j] not in self.multi:
                    j = (j + 1) % len(word)
                d = (j - i) % len(word)
                self.chains.append((v, self.run[j], d, i, j))

    def common(self, v, future):
        a = {v}
        adj = self.out if future else self.inc
        for d in range(len(self.word) + 1):
            if not future:
                a = {u for t in a for u in adj[t]}
            if len({self.lab[u] for u in a}) > 1:
                return d
            if future:
                a = {u for t in a for u in adj[t]}
        raise RuntimeError("unexpected periodic graph")

    def skeleton(self, cut):
        index = {
            v: tuple(sorted(self.vertices[v]))
            for v in self.multi
            if min(self.vertices[v]) < cut
        }
        spans = {(k, self.P[v], self.F[v]) for v, k in index.items()}
        edges = [
            (index[u], index[v], d) for u, v, d, i, j in self.chains if i < j < cut
        ]
        return spans, Counter(edges)


def witness(tour, compact=False):
    s, w, names, T = necklace(tour, compact)
    g, f = Graph(s), Graph(w)
    cut = len(s)
    assert f.skeleton(cut) == g.skeleton(cut)

    def residual(gr):
        return [(u, v, d) for u, v, d, i, j in gr.chains if j < i or (i < cut <= j)]

    for gr, count in ((g, 1), (f, 2)):
        exterior = residual(gr)
        assert len(exterior) == count
        assert all(gr.F[u] + gr.P[v] < d for u, v, d in exterior)
    # Exact partition into genuine two-slot cores, isolated intermediate
    # positions and the old auxiliary runs.
    x = {}
    for v in f.multi:
        q = f.vertices[v]
        if max(q) >= cut:
            assert len(q) == 2
            k, j = q
            assert names[k] == names[j]
            x[v] = names[k]
            assert f.P[v] == T and f.F[v] == 1
    assert set(x.values()) == set(names.values()) and len(x) * 2 == len(names)
    active, extra = [], []
    for u, v, d, i, j in f.chains:
        if u in x and v in x:
            if d == T + 1:
                active.append((x[u], x[v]))
            else:
                assert d == T + 2 and u == v
                extra.append(x[u])
    n, m = len(set(tour)), len(tour)
    expected = []
    for i, u in enumerate(tour):
        a, b = n + 2 * i, n + 2 * i + 1
        expected.extend(((u, a), (a, b), (b, tour[(i + 1) % m])))
    assert sorted(expected) == sorted(active)
    assert set(extra) == set(range(n + 1, n + 2 * m))
    assert len(extra) == 2 * m - 1
    return g, f


def trials(seed, k):
    g = Random(seed)
    for j in range(k):
        n = g.randint(2, min(k + 2, 60))
        v = list(range(n)) * 2
        g.shuffle(v)
        yield v


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--cases", type=int, default=50)
    ap.add_argument("--compact", action="store_true")
    args = ap.parse_args()
    a = b = c = d = 0
    for t in trials(859, args.cases):
        q, r = witness(t, args.compact)
        a += len(q.word) + len(r.word)
        b += len(q.vertices) + len(r.vertices)
        c += len(q.multi) + len(r.multi)
        d = max(d, len(r.word))
    print(f"{args.cases} pairs, {a} letters, {b} runs, {c} repeated runs, largest {d}")
