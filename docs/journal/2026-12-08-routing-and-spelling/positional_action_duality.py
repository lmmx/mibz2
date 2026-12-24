"""Projective row interfaces and weighted LF sampling.
Standard library; finite semantic checks, not construction or timing evidence.
"""

from itertools import product, permutations
from random import Random
from bisect import bisect_right


def step(s, a):
    if s is not None and s[1] == 4:
        return None, a
    return (a, s[1] + 1 if s is not None and s[0] == a else 1), 1


def run(s, w):
    z = 0
    for a in w:
        s, e = step(s, a)
        z += e
    return s, z


def states(A):
    return [None] + [(a, k) for a in A for k in range(1, 5)]


def exc(h, s):
    b, r = h
    case = 0 if s is None else (4 if s[1] == 4 else (s[1] if s[0] == b else 0))
    return case == (4 - r) % 5


def projective_rows(A):
    heads = list(product(A, range(5)))
    edges = []
    for c in A:
        v = [None] + [(c, k) for k in range(1, 5)]
        edges.extend(zip(v, v[1:] + v[:1]))
    classes = {}
    supports = {}
    signatures = []
    for i, (s, t) in enumerate(edges):
        row = tuple(int(exc(h, t)) - int(exc(h, s)) for h in heads)
        k = next(z for z in row if z)
        # C2: nonzero entries +/-1, projective normalization by first.
        norm = tuple(k * z for z in row)
        support = tuple(bool(z) for z in row)
        classes.setdefault(norm, []).append(i)
        supports.setdefault(support, []).append(i)
        signatures.append(norm)
    expected = {frozenset([5 * i + j]) for i in range(len(A)) for j in range(4)}
    expected.add(frozenset(5 * i + 4 for i in range(len(A))))
    assert {frozenset(v) for v in classes.values()} == expected
    assert {frozenset(v) for v in supports.values()} == expected
    return len(classes)


def weight_minimize(A):
    S = states(A)
    col = {s: 0 for s in S}
    counts = []
    trans = {s: tuple(step(s, a) for a in A) for s in S}
    while True:
        ids = {}
        nxt = {}
        for s in S:
            sig = tuple((e, col[t]) for t, e in trans[s])
            nxt[s] = ids.setdefault(sig, len(ids))
        counts.append(len(ids))
        if nxt == col:
            break
        col = nxt
    classes = {}
    for s, c in col.items():
        classes.setdefault(c, set()).add(s)
    expected = {frozenset([s]) for s in S if s is None or s[1] != 4}
    expected.add(frozenset((a, 4) for a in A))
    assert {frozenset(v) for v in classes.values()} == expected
    assert len(classes) == 3 * len(A) + 2
    # Immediate profile has just two values: pending vs other.
    assert len({tuple(e for t, e in trans[s]) for s in S}) == 2
    return counts


def rees_rows():
    rng = Random(20261208)
    group = tuple(permutations(range(3)))
    checks = 0

    def mul(a, b):
        return tuple(a[x] for x in b)

    def inv(a):
        return tuple(a.index(i) for i in range(3))

    def norm(v):
        z = next((x for x in v if x is not None), None)
        return (
            (None, None)
            if z is None
            else (tuple(None if x is None else mul(inv(z), x) for x in v), z)
        )

    for _ in range(200):
        m, n = rng.randrange(1, 6), rng.randrange(1, 6)
        while True:
            rows = [tuple(rng.choice(group + (None, None)) for j in range(n)) for i in range(m)]
            if all(any(x is not None for x in r) for r in rows) and all(
                any(r[j] is not None for r in rows) for j in range(n)
            ):
                break
        rows = [norm(r)[0] for r in rows]
        for lam, j, g, mu in product(range(m), range(n), group, range(m)):
            v = rows[lam][j]
            transformed = tuple(
                None if v is None or a is None else mul(mul(v, g), a) for a in rows[mu]
            )
            expected = (None, None) if v is None else (rows[mu], mul(v, g))
            assert norm(transformed) == expected
            checks += 1
    return checks


def index(t, transition, initial):
    """Linear prefix offsets on a primitive text (unique final sentinel)."""
    n = len(t)
    sa = sorted(range(n), key=lambda i: t[i:] + t[:i])
    isa = {p: x for x, p in enumerate(sa)}
    L = [t[(p - 1) % n] for p in sa]
    lf = [isa[(p - 1) % n] for p in sa]
    S = [initial]
    Z = [0]
    weights = []
    for c in t:
        s, w = transition(S[-1], c)
        S.append(s)
        Z.append(Z[-1] + w)
        weights.append(w)
    W = [None if p == 0 else weights[p - 1] for p in sa]
    B_L = {i for i in range(n - 1) if L[i] != L[i + 1]}
    B_W = {i for i in range(n - 1) if W[i] != W[i + 1]}
    B_P = {i for i in range(n - 1) if lf[i + 1] != lf[i] + 1 or sa[i] == 0 or sa[i + 1] == 0}
    # Both models: ordinary L runs, and maximal translation bands.
    results = []
    for cuts in (B_L | B_W, B_P | B_W):
        nexts = {}
        for i in range(n - 1):
            if i in cuts:
                continue
            assert lf[i + 1] == lf[i] + 1 and sa[i] > 0 and sa[i + 1] > 0
            nexts[i] = lf[i]
            p, q = sa[i : i + 2]
            assert Z[q] - Z[p] == Z[q - 1] - Z[p - 1]
        incoming = set(nexts.values())
        assert len(incoming) == len(nexts)
        anchors = sorted((sa[i], i) for i in cuts)
        pos = [p for p, i in anchors]
        seen = set()
        for i in range(n - 1):
            p, q = sa[i : i + 2]
            j = bisect_right(pos, p) - 1
            assert j >= 0
            ap, ai = anchors[j]
            aq = sa[ai + 1]
            assert q - p == aq - ap and Z[q] - Z[p] == Z[aq] - Z[ap]
            if i in incoming:
                continue
            x = i
            while True:
                assert x not in seen
                seen.add(x)
                if x not in nexts:
                    break
                x = nexts[x]
        assert len(seen) == n - 1
        assert len(cuts) == n - 1 - len(nexts)
        results.append(len(cuts))
    return len(B_L) + 1, len(B_W) + 1, results, len(B_L & B_W)


def pair_cycle():
    q = 0
    for b, d in product(range(256), repeat=2):
        if b == d:
            continue
        v = (d,) * 3 + (b,) * 4 + (d,)
        a, wa = run((d, 1), v)
        c, wc = run(None, v)
        assert (a, c) == ((d, 1), None)
        assert (wa, wc) == (7 + b, 7 + d)
        q += 1
    return q


def actual_rle_drift(k):
    # Unique consecutive separators e,f make the two common suffixes adjacent
    # at EVERY step inside the repeated context, not just at its start.
    b, d, e, f = 2, 3, 4, 5
    v = (d,) * 3 + (b,) * 4 + (d,)
    block = v * k
    t = (d,) + block + (e,) + (b,) * 4 + (d,) + block + (f,)
    p = 1
    q = p + len(block) + 6
    assert t[p : p + len(block)] == t[q : q + len(block)] == block
    sa = sorted(range(len(t)), key=lambda i: t[i:] + t[:i])
    isa = {p: i for i, p in enumerate(sa)}
    L = [t[(x - 1) % len(t)] for x in sa]
    S = [None]
    Z = [0]
    for a in t:
        s, w = step(S[-1], a)
        S.append(s)
        Z.append(Z[-1] + w)
    assert S[-1] is None or S[-1][1] != 4
    assert (S[p], S[q]) == ((d, 1), None)
    base = Z[q] - Z[p]
    for j in range(len(block) + 1):
        assert isa[q + j] == isa[p + j] + 1
        if j % 8 == 0:
            assert (S[p + j], S[q + j]) == ((d, 1), None)
            assert Z[q + j] - Z[p + j] == base + j // 8 * (d - b)
    return len(t), 1 + sum(x != y for x, y in zip(L, L[1:])), len(block) + 1, k + 1


def main():
    for q in (2, 3, 4, 8, 256):
        A = tuple(range(q))
        print(
            "alphabet",
            q,
            "projective rows",
            projective_rows(A),
            "weight interface refinement",
            weight_minimize(A),
        )
    print("nonabelian inner right-translation checks", rees_rows())

    # A group with one projective row, but linearly many scalar samples.
    # sentinel = -1, state toggles on a=0, weight 1+s on that letter.
    def group(s, a):
        return (1 - s, 1 + s) if a == 0 else (s, 1)

    def adjusted(s, a):
        t, w = group(s, a)
        return t, 2 * w + t - s

    for m in (8, 16, 32, 64, 128, 256, 512):
        t = (0,) * m + (-1,)
        r, rw, samples, overlap = index(t, group, 0)
        r2, rw2, samples2, _ = index(t, adjusted, 0)
        assert (r, samples[0], samples2[0]) == (2, m, 1)
        print(
            "C2 unary",
            m,
            "BWT runs",
            r,
            "raw samples",
            samples[0],
            "gauge-corrected samples",
            samples2[0],
        )
    rng = Random(20261208)
    cases = queries = 0
    for _ in range(2000):
        k = rng.randint(2, 6)
        s = rng.randint(1, 6)
        n = rng.randint(1, 90)
        T = {
            (i, a): (rng.randrange(s), rng.randrange(-3, 8)) for i in range(s) for a in range(-1, k)
        }
        w = tuple(rng.randrange(k) for _ in range(n)) + (-1,)
        r, rw, samples, overlap = index(w, lambda i, a: T[i, a], 0)
        assert samples[0] == r + rw - 2 - overlap
        cases += 1
        queries += 2 * n
    print("random weighted texts", cases, "direct neighboring queries (two partitions)", queries)
    print("RLE1 nonzero relative cycle checks", pair_cycle())
    for k in (1, 2, 4, 8, 16, 32, 64, 128):
        print("RLE1 genuine LF drift chain", k, actual_rle_drift(k))
    # Actual state-only prefix maps in the minimum ideal can have unequal positional weights.
    a, b = 2, 3
    u = (a, b, a, a, a, a)
    v = (a, b, a, b, a, b)
    U = {run(s, u)[0] for s in states((a, b))}
    V = {run(s, v)[0] for s in states((a, b))}
    assert U == {(a, 4)} and V == {(b, 1)}
    assert step(next(iter(U)), b)[1] == b and step(next(iter(V)), b)[1] == 1
    print("minimal-ideal output witness", u, v, U, V)


if __name__ == "__main__":
    main()
