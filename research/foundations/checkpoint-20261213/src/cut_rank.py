"""Exact communication ranks for two colours of privately paired transitions."""

from itertools import product, permutations, combinations
from collections import Counter
from weave import pairs
from weave_product import Basis


def diagrams(n):
    a = [None] * (2 * n)

    def visit(i, j):
        if j == n:
            yield tuple(a)
            return
        while a[i] is not None:
            i += 1
        a[i] = j
        for k in range(i + 1, len(a)):
            if a[k] is None:
                a[k] = j
                yield from visit(i + 1, j + 1)
                a[k] = None
        a[i] = None

    yield from visit(0, 0)


def cross(a, m):
    first = [None] * m
    g = [0] * m
    f = g.copy()
    live = 0
    for i in a:
        if live >> i & 1:
            g[i] = first[i] ^ live
            f[i] = g[i] & live
        else:
            first[i] = live | (1 << i)
        live ^= 1 << i
    return g, f


def sub(x):
    t = 0
    while True:
        yield t
        if t == x:
            break
        t = (t - x) & x


def null(g, s):
    e = Basis()
    for i in pairs(s):
        e.insert(g[i] & s)
    return s.bit_count() - len(e)


def rank2(rows):
    e = Basis()
    for y in rows:
        e.insert(y)
    return len(e)


def rankp(mat, p):
    # Small matrices, exact modular arithmetic.
    pivot = {}
    for z in mat:
        h = {}
        for i, x in z.items():
            if x % p:
                h[i] = x % p
        while h:
            k = min(h)
            if k not in pivot:
                y = pow(h[k], -1, p)
                pivot[k] = {i: v * y % p for i, v in h.items()}
                break
            x = h[k]
            for i, b in pivot[k].items():
                v = (h.get(i, 0) - x * b) % p
                if v:
                    h[i] = v
                else:
                    h.pop(i, None)
    return len(pivot)


def cycles(a, s):
    m = len(a) // 2
    mate = [0] * len(a)
    at = [None] * m
    for j, i in enumerate(a):
        if at[i] is None:
            at[i] = j
        else:
            mate[j] = at[i]
            mate[at[i]] = j
    seen = [False] * len(a)
    num = 0
    for j in range(len(a)):
        if seen[j]:
            continue
        num += 1
        while not seen[j]:
            seen[j] = True
            j = (j + 1) % len(a)
            if s >> a[j] & 1:
                j = mate[j]
    return num


class Components:
    def __init__(self, a, red):
        colors = [int(i in red) for i in a]
        f = {i: i for i in a}

        def find(i):
            while f[i] != i:
                i = f[i]
            return i

        for j in range(len(a)):
            if colors[j - 1] == colors[j]:
                f[find(a[j])] = find(a[j - 1])
        labels = [find(i) for i in a]
        self.islands = t = [x for j, x in enumerate(labels) if labels[j - 1] != x]
        self.d = Counter(t)
        self.r = [x for x in self.d if x in red]
        self.b = [x for x in self.d if x not in red]
        self.k = {x: Counter() for x in self.r}
        self.edge = []
        for j, x in enumerate(t):
            y = t[j - 1]
            if y in red:
                self.k[y][x] += 1
            else:
                self.k[x][y] -= 1
            self.edge.append((y, x))
        self.base = len(t) // 2 + 1 - len(self.d)

    def rank(self, p):
        if not self.d:
            return 0
        return self.base + rankp(self.k.values(), p)


def audit(n=5):
    d = q = u = v = 0
    for m in range(1, n + 1):
        full = (1 << m) - 1
        for a in diagrams(m):
            d += 1
            g, f = cross(a, m)
            answers = [cycles(a, s) - 1 for s in sub(full)]
            assert answers == [null(g, s) for s in sub(full)]
            u += len(answers)
            for red in sub(full ^ (1 << (m - 1))):
                q += 1
                blue = full ^ red
                t = Components(a, set(pairs(red)))
                rank = rank2(g[i] & blue for i in pairs(red))
                assert t.rank(2) == rank
                mat = [
                    {j: 1 if f[i] >> j & 1 else -1 for j in pairs(g[i] & blue)}
                    for i in pairs(red)
                ]
                for p in (3, 5):
                    assert t.rank(p) == rankp(mat, p)
                nblue = list(sub(blue))
                rows = []
                # Greedily select independent columns, then test sufficiency for ALL rows.
                base = Basis()
                pick = 0
                for j in pairs(blue):
                    if base.insert(g[j] & red):
                        pick |= 1 << j
                short = list(sub(pick))
                signature = {}
                for s in sub(red):
                    body = sum((not answers[s | b]) << j for j, b in enumerate(nblue))
                    rows.append(body)
                    v += len(nblue)
                    head = sum((not answers[s | b]) << j for j, b in enumerate(short))
                    assert signature.setdefault(head, body) == body
                assert rank2(rows) == rank2(signature) == (1 << rank)
    print(
        "labelled-by-first-entry diagrams",
        d,
        "assignments",
        u,
        "colourings up to complement",
        q,
        "entries",
        v,
    )


def local(a):
    # Transition system with arbitrary degrees and a fixed reference lap.
    q = {i: [] for i in a}
    for k, j in enumerate(a):
        q[j].append(k)
    return q


def restrictions(a, q, color):
    dom = [q[x] for x in color]
    for vals in product(*(permutations(h) for h in dom)):
        p = list(range(len(a)))
        for u, v in zip(dom, vals):
            for i, j in zip(u, v):
                p[i] = j
        yield p


def one(p, q):
    j = -1
    for k in range(len(p)):
        j = p[q[j + 1]]
        if j == len(p) - 1:
            return k == len(p) - 1


def arbitrary():
    seed = 44129
    import random, math

    r = random.Random(seed)
    cases = entries = 0
    for _ in range(500):
        n = r.randint(2, 6)
        a = [i for i in range(n) for j in range(r.randint(1, 4))]
        r.shuffle(a)
        q = local(a)
        if math.prod(math.factorial(len(h)) for h in q.values()) > 120000:
            continue
        red = {i for i in q if r.getrandbits(1)}
        d = Components(a, red)
        x = list(restrictions(a, q, red))
        y = list(restrictions(a, q, set(q) - red))
        h = rank2(sum(bool(one(p, t)) << i for i, t in enumerate(y)) for p in x)
        assert h == 2 ** d.rank(2)
        cases += 1
        entries += len(x) * len(y)
    print("arbitrary local permutations", cases, "entries", entries)


def stable():
    # Every stable binary shuffle. Which labels are longer is independent on both sides.
    for n in range(1, 11):
        a = range(n)
        y = [
            tuple(i for i in a if k >> i & 1) + tuple(i for i in a if not k >> i & 1)
            for k in range(1 << n)
        ]

        def cost(u, v):
            return rank2(sum(bool(one2(p, t)) << i for i, t in enumerate(v)) for p in u)

        def one2(p, q):
            x = 0
            for k in a:
                x = p[q[x]]
                if not x:
                    return k == n - 1

        fixed = [p for k, p in enumerate(y) if k.bit_count() == n // 2]
        print(
            "stable",
            n,
            len(set(y)),
            cost(y, y),
            cost(y, [tuple(t.index(i) for i in a) for t in y]),
            len(fixed),
            cost(fixed, fixed),
        )


if __name__ == "__main__":
    audit()
    arbitrary()
    stable()
