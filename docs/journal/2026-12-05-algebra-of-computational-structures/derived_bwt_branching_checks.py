import itertools, random
from collections import defaultdict


def cyc(s, i, k):
    return tuple(s[(i + j) % len(s)] for j in range(k))


def occ(s, w):
    return [i for i in range(len(s)) if cyc(s, i, len(w)) == tuple(w)]


def rank(s):
    return sorted(range(len(s)), key=lambda i: cyc(s, i, len(s)))


def primitive(s):
    return all(len(s) % p or tuple(s) != tuple(s[:p]) * (len(s) // p) for p in range(1, len(s)))


def derive(T, w):
    n = len(T)
    o = occ(T, w)
    words = [cyc(T, p, (o[(i + 1) % len(o)] - p) % n or n) for i, p in enumerate(o)]
    eta = sorted(set(words), key=lambda r: r + tuple(w))
    sym = {r: i for i, r in enumerate(eta)}
    return [sym[r] for r in words], eta, o


def std(s):
    return sorted(range(len(s)), key=lambda i: (s[i], i))


def bwt(D):
    sa = rank(D)
    L = [D[(p - 1) % len(D)] for p in sa]
    return L, sa


def prefix_interval(L, v, lo, hi):
    C = {a: sum(b < a for b in L) for a in set(L)}
    for a in reversed(v):
        lo, hi = C[a] + L[:lo].count(a), C[a] + L[:hi].count(a)
    return lo, hi


def locate(D, eta, w, x):
    w, x = tuple(w), tuple(x)
    m = len(w)
    starts = [i for i in range(len(x) - m + 1) if x[i : i + m] == w]
    v = [eta.index(x[a:b]) for a, b in zip(starts, starts[1:])]
    y = x[starts[-1] :]
    J = [i for i, r in enumerate(eta) if (r + w)[: len(y)] == y]
    assert J and J == list(range(J[0], J[-1] + 1)), (x, eta, J)
    L, sa = bwt(D)
    F = sorted(D)
    lo = F.index(J[0])
    hi = len(F) - F[::-1].index(J[-1])
    lo, hi = prefix_interval(L, v, lo, hi)
    return sa[lo:hi], v, J, y


def siblings(T, w):
    D, eta, o = derive(T, w)
    k = len(D)
    sa = rank(D)
    rr = {p: i for i, p in enumerate(sa)}
    # next byte at offset len(w) is readable from each complete return word
    c = [(r + tuple(w))[len(w)] for r in eta]
    last = {}
    first = {}
    slices = {}
    for p, a in enumerate(D):
        color = c[a]
        if color in last:
            s = last[color]
            slices[rr[p]] = (rr[s], s, p - s)
        else:
            first[color] = p
        last[color] = p
    for color, p in first.items():
        s = last[color]
        slices[rr[p]] = (rr[s], s, (p - s) % k or k)
    assert len(slices) == k
    for color in first:
        x = tuple(w) + (color,)
        child = occ(T, x)
        cd, ce, co = derive(T, x)
        assert set(child) == set(co)
        childrows = sorted([rr[p] for p, a in enumerate(D) if c[a] == color])
        assert childrows == list(range(childrows[0], childrows[-1] + 1))
        l, cs = bwt(cd)
        cr = {p: i for i, p in enumerate(cs)}
        for j, p in enumerate(cs):
            orig = co[p]
            par = rr[o.index(orig)]
            dest, s, length = slices[par]
            wout = tuple(b for a in cyc(D, s, length) for b in eta[a])
            q = cs[cr[(p - 1) % len(cd)]]
            assert o[sa[dest]] == co[q] and wout == ce[l[j]] and par - childrows[0] == j
    return len(first)


def checks(T, allctx=True, rng=None):
    n = len(T)
    xs = (
        {cyc(T, i, m) for i in range(n) for m in range(1, n + 1)}
        if allctx
        else {cyc(T, rng.randrange(n), rng.randint(1, min(n, 15))) for _ in range(10)}
    )
    pairs = 0
    sib = 0
    multi = 0
    vnon = 0
    for x in xs:
        for m in range(1, len(x)) if allctx else {rng.randrange(1, len(x))} if len(x) > 1 else ():
            w = x[:m]
            D, eta, o = derive(T, w)
            got, v, J, y = locate(D, eta, w, x)
            expected = [p for p in rank(D) if o[p] in set(occ(T, x))]
            assert got == expected, (T, w, x, got, expected)
            pairs += 1
            multi += len(J) > 1
            vnon += bool(v)
    ws = {x for x in xs if len(x) <= 3} if allctx else {x[: min(len(x), 3)] for x in xs}
    for w in ws:
        sib += siblings(T, w)
    return pairs, sib, multi, vnon


if __name__ == "__main__":
    tot = [0] * 4
    words = 0
    for n in range(1, 8):
        for T in itertools.product(range(2), repeat=n):
            if not primitive(T):
                continue
            words += 1
            tot = [a + b for a, b in zip(tot, checks(T))]
    print("exhaustive", words, tot)
    rng = random.Random(20261206)
    tot = [0] * 4
    words = 0
    for _ in range(300):
        n = rng.randrange(10, 70)
        T = tuple(rng.randrange(3) for _ in range(n))
        if not primitive(T):
            continue
        words += 1
        tot = [a + b for a, b in zip(tot, checks(T, False, rng))]
    print("sample", words, tot)
    T = tuple("bbbabbaaabaaabbbbbbbbaabaaaab")
    w = tuple("aa")
    x = tuple("aab")
    D, eta, o = derive(T, w)
    got, v, J, y = locate(D, eta, w, x)
    print("example", ["".join(r) for r in eta], D, bwt(D), v, J, got)


def cyclic_lcp(D, sa):
    k = len(D)
    rank_ = [0] * k
    for i, p in enumerate(sa):
        rank_[p] = i
    lcp = [0] * k
    h = 0
    comparisons = 0
    for p in range(k):
        i = rank_[p]
        if i == 0:
            h = 0
            continue
        q = sa[i - 1]
        while h < k:
            comparisons += 1
            if D[(p + h) % k] != D[(q + h) % k]:
                break
            h += 1
        lcp[i] = h
        h = max(0, h - 1)
    return lcp, comparisons


def all_children(L, eta, w):
    # Reconstruct the one parent orbit from its BWT using counting/scatter FL.
    k = len(L)
    counts = [0] * len(eta)
    for a in L:
        counts[a] += 1
    C = []
    F = []
    for a, c in enumerate(counts):
        C.append(len(F))
        F.extend([a] * c)
    cursor = C.copy()
    FL = [None] * k
    for i, a in enumerate(L):
        FL[cursor[a]] = i
        cursor[a] += 1
    sa = [None] * k
    D = []
    order = []
    i = 0
    for p in range(k):
        assert sa[i] is None
        sa[i] = p
        D.append(F[i])
        order.append(i)
        i = FL[i]
    assert i == 0
    colors = [(r + tuple(w))[len(w)] for r in eta]
    color = [colors[a] for a in F]
    nxt = [None] * k
    leng = [None] * k
    first = {}
    last = {}
    for p, i in enumerate(order):
        c = color[i]
        if c in last:
            old, t = last[c]
            nxt[old] = i
            leng[old] = p - t
        else:
            first[c] = (i, p)
        last[c] = (i, p)
    for c, (i, p) in first.items():
        old, t = last[c]
        nxt[old] = i
        leng[old] = (p - t) % k or k
    lcp, comp = cyclic_lcp(D, sa)
    # independent LCP oracle
    for i in range(1, k):
        a, b = cyc(D, sa[i - 1], k), cyc(D, sa[i], k)
        assert lcp[i] == next((j for j in range(k) if a[j] != b[j]), k)
    res = {}
    start = 0
    while start < k:
        c = color[start]
        end = start + 1
        while end < k and color[end] == c:
            end += 1
        out = [None] * (end - start)
        dict_ = []
        for i in range(start, end):
            if i == start or leng[i] != leng[i - 1] or lcp[i] < leng[i]:
                dict_.append((sa[i], leng[i]))
            out[nxt[i] - start] = len(dict_) - 1
        res[c] = (out, dict_)
        start = end
    return res, comp, D


def verify_all(T, w):
    D, eta, o = derive(T, w)
    res, c, D = all_children(bwt(D)[0], eta, w)
    for a, (out, dct) in res.items():
        cd, ce, co = derive(T, tuple(w) + (a,))
        expected, _ = bwt(cd)
        expanded = [tuple(b for j in cyc(D, s, l) for b in eta[j]) for s, l in dct]
        assert out == expected and expanded == ce, (T, w, a, out, expected, expanded, ce)
    return len(res), len(D), c


if __name__ == "__main__":
    tot = [0] * 3
    parents = 0
    for n in range(1, 9):
        for T in itertools.product(range(2), repeat=n):
            if not primitive(T):
                continue
            for w in {cyc(T, i, m) for i in range(n) for m in range(1, min(n, 3) + 1)}:
                parents += 1
                tot = [a + b for a, b in zip(tot, verify_all(T, w))]
    print("all children exhaustive", parents, tot)
    rng = random.Random(20261206)
    parents = 0
    tot = [0] * 3
    for _ in range(500):
        T = tuple(rng.randrange(4) for _ in range(rng.randrange(20, 120)))
        if not primitive(T):
            continue
        for w in {cyc(T, rng.randrange(len(T)), rng.randrange(1, 5)) for _ in range(10)}:
            parents += 1
            tot = [a + b for a, b in zip(tot, verify_all(T, w))]
    print("all children sample", parents, tot)
