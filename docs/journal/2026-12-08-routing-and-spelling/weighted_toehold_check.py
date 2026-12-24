"""Weighted LF-adjacency toeholds for actual RLE1 output offsets.
Standard library only. Samples are extracted from the fully evaluated reference,
not a claim of cheap construction. Synthetic counts are not physical timings.
"""

from bisect import bisect_right
from itertools import product
from random import Random
import json


def cyclic_sa(t):
    n = len(t)
    order = sorted(range(n), key=t.__getitem__)
    rank = [0] * n
    for j in range(1, n):
        rank[order[j]] = rank[order[j - 1]] + (t[order[j]] != t[order[j - 1]])
    h = 1
    while h < n and rank[order[-1]] < n - 1:
        order.sort(key=lambda i: (rank[i], rank[(i + h) % n]))
        nxt = [0] * n
        for j in range(1, n):
            a, b = order[j - 1], order[j]
            nxt[b] = nxt[a] + ((rank[a], rank[(a + h) % n]) != (rank[b], rank[(b + h) % n]))
        rank = nxt
        h *= 2
    assert rank[order[-1]] == n - 1, "requires primitive rotations; sentinel suffices"
    return order


def step(s, c):
    if s is not None and s[1] == 4:
        return None, c
    return (c, s[1] + 1 if s is not None and s[0] == c else 1), 1


def scan(t):
    states = [None]
    offsets = [0]
    for c in t:
        s, w = step(states[-1], c)
        states.append(s)
        offsets.append(offsets[-1] + w)
    return states, offsets


def check(t, sentinel=True, full=True):
    t = tuple(t)
    aug = t + (-1,) if sentinel else t
    sa = cyclic_sa(aug)
    n = len(sa)
    isa = [0] * n
    for x, p in enumerate(sa):
        isa[p] = x
    L = [aug[(p - 1) % n] for p in sa]
    lf = sorted(range(n), key=lambda i: L[i])
    inv = [0] * n
    for i, x in enumerate(lf):
        inv[x] = i
    lf = inv
    assert lf == [isa[(p - 1) % n] for p in sa]
    assert n >= 2
    S, Z = scan(t)
    cut = []
    prev = {}
    weighted_cut = []
    for x in range(n - 1):
        p, q = sa[x : x + 2]
        if p == 0 or q == 0 or L[x] != L[x + 1]:
            cut.append(x)
            weighted_cut.append(x)
        else:
            if Z[p] - Z[p - 1] != Z[q] - Z[q - 1]:
                weighted_cut.append(x)
            y = lf[x]
            assert lf[x + 1] == y + 1
            assert y not in prev
            prev[y] = x
    assert len(cut) == n - 1 - len(prev)
    # Each cut is the terminal edge in LF direction, and the initial edge
    # for the forward transducer. Store paired actual states/offsets there.
    roots = sorted((sa[x], x) for x in cut)
    positions = [p for p, x in roots]
    weighted_roots = sorted((sa[x], x) for x in weighted_cut)
    wp = [p for p, x in weighted_roots]
    weight_exceptions = sum(Z[i + 1] - Z[i] != 1 for i in range(len(t)))
    assert len(weighted_cut) - len(cut) <= 2 * weight_exceptions
    visited = set()
    live_steps = 0
    immediate = 0
    synced_rows = 0
    plateau_rows = 0
    different_rows = 0
    repair_run_segments = 0
    max_steps = 0
    max_chain = 0
    extra_checks = 0
    sample_records = {}
    witness = None
    for p0, x0 in roots:
        q0 = sa[x0 + 1]
        p, q = p0, q0
        x = x0
        s, u = S[p], S[q]
        delta = Z[q] - Z[p]
        tau = 0 if s == u else None
        plateau = delta if tau == 0 else None
        immediate += tau == 0
        j = 0
        last_letter = None
        d0 = delta
        edge_values = []
        while True:
            assert x not in visited
            visited.add(x)
            assert (sa[x], sa[x + 1]) == (p0 + j, q0 + j)
            assert (s, u, delta) == (S[p], S[q], Z[q] - Z[p])
            k = bisect_right(positions, p) - 1
            assert roots[k] == (p0, x0)
            j_w = bisect_right(wp, p) - 1
            ap, ax = weighted_roots[j_w]
            aq = sa[ax + 1]
            assert q == aq + (p - ap)
            assert delta == Z[aq] - Z[ap]
            edge_values.append(delta)
            if tau is not None:
                synced_rows += 1
                assert delta == plateau
                if j > 0:
                    plateau_rows += 1
            if j > 0 and delta != d0:
                different_rows += 1
            if full:
                a, b = S[p0], S[q0]
                D = Z[q0] - Z[p0]
                for c in t[p0:p]:
                    if a == b:
                        break
                    a, l = step(a, c)
                    b, r = step(b, c)
                    D += r - l
                assert D == delta
                extra_checks += 1
            if x not in prev:
                break
            y = prev[x]
            c = L[y]
            assert t[p] == t[q] == c
            if tau is None:
                live_steps += 1
                if last_letter != c:
                    repair_run_segments += 1
                last_letter = c
            s, l = step(s, c)
            u, r = step(u, c)
            delta += r - l
            j += 1
            p += 1
            q += 1
            x = y
            if tau is None and s == u:
                tau = j
                plateau = delta
        steps = j if tau is None else tau
        max_steps = max(max_steps, steps)
        max_chain = max(max_chain, j + 1)
        sample_records[p0] = (q0, tau, plateau, j)
        if witness is None and len(set(edge_values)) > 1:
            witness = (p0, q0, tuple(t[p0 : p0 + j]), tuple(edge_values), S[p0], S[q0])
    assert len(visited) == n - 1
    R = sum(a == b for a, b in zip(t, t[1:]))
    long_runs = 0
    i = 0
    while i < len(t):
        j = i + 1
        while j < len(t) and t[j] == t[i]:
            j += 1
        long_runs += j - i >= 4
        i = j
    assert live_steps <= 3 * len(cut) + 2 * R
    assert repair_run_segments <= 3 * len(cut) + long_runs
    return dict(
        n=n,
        weighted_samples=len(weighted_cut),
        weight_exceptions=weight_exceptions,
        r=1 + sum(a != b for a, b in zip(L, L[1:])),
        samples=len(cut),
        non_sample_rows=n - 1 - len(cut),
        initially_synced=immediate,
        synced_rows=synced_rows,
        non_sample_plateau_rows=plateau_rows,
        non_sample_delta_differs_from_anchor=different_rows,
        live_steps=live_steps,
        repair_run_segments=repair_run_segments,
        adjacent_equal=R,
        long_runs=long_runs,
        max_live_steps=max_steps,
        max_chain=max_chain,
        direct_queries=extra_checks,
        witness=witness,
    )


def suffix_relative(t, sentinel=True, direct=True):
    """Five entering-case suffix summaries: independent of head-run phases."""
    t = tuple(t)
    aug = t + (-1,) if sentinel else t
    n = len(aug)
    sa = cyclic_sa(aug)
    isa = [0] * n
    for i, p in enumerate(sa):
        isa[p] = i
    L = [aug[(p - 1) % n] for p in sa]
    F = [aug[p] for p in sa]
    lf = [isa[(p - 1) % n] for p in sa]

    def reps(c):
        return (None, (c, 1), (c, 2), (c, 3), ((c + 1) % 256, 4))

    def run(s, w):
        z = 0
        for c in w:
            s, k = step(s, c)
            z += k
        return s, z

    def act(a, b):
        return ((1, 2, 3, 4, 0) if a == b else (0, 0, 0, 4, 0)), (1, 1, 1, 1, a)

    P = [None] * len(t)
    P[-1] = tuple(run(s, t[-1:]) for s in reps(t[-1]))
    for i in range(len(t) - 2, -1, -1):
        f, w = act(t[i], t[i + 1])
        P[i] = tuple((P[i + 1][j][0], P[i + 1][j][1] + z) for j, z in zip(f, w))
    if direct:
        for i in range(len(t)):
            assert P[i] == tuple(run(s, t[i:]) for s in reps(t[i]))
    # Adjacent valid nonempty suffix pairs; sentinel row is excluded.
    edges = {x for x in range(n - 1) if sa[x] < len(t) and sa[x + 1] < len(t)}
    nexts = {}
    incoming = set()
    dif = {}
    for x in edges:
        p, q = sa[x : x + 2]
        dif[x] = tuple(b[1] - a[1] for a, b in zip(P[p], P[q]))
        if p == 0 or q == 0 or L[x] != L[x + 1] or F[x] != F[x + 1]:
            continue
        y = lf[x]
        assert y in edges and lf[x + 1] == y + 1
        assert y not in incoming
        incoming.add(y)
        nexts[x] = y
        f, _ = act(L[x], F[x])
        assert dif[y] == tuple(dif[x][j] for j in f) if y in dif else True
    roots = edges - incoming
    covered = set()
    max_variants = 0
    rank_one = 0
    steps = 0
    for root in roots:
        x = root
        delta = dif[x]
        selector = tuple(range(5))
        variants = set()
        while True:
            assert x not in covered
            covered.add(x)
            variants.add(delta)
            assert delta == dif[x]
            rank_one += len(set(selector)) == 1
            if x not in nexts:
                break
            f, _ = act(L[x], F[x])
            delta = tuple(delta[j] for j in f)
            selector = tuple(selector[j] for j in f)
            x = nexts[x]
            steps += 1
        assert len(variants) <= 16
        max_variants = max(max_variants, len(variants))
    assert covered == edges
    return len(edges), len(roots), steps, rank_one, max_variants


def selector_checks():
    # Relative vectors under arbitrary shared weighted T2 actions.
    rng = Random(17)
    checks = 0
    for _ in range(5000):
        X = tuple(rng.randrange(-100, 100) for _ in range(2))
        Y = tuple(rng.randrange(-100, 100) for _ in range(2))
        d = tuple(y - x for x, y in zip(X, Y))
        orig = d
        collapsed = False
        for _ in range(12):
            f = tuple(rng.randrange(2) for _ in range(2))
            t = tuple(rng.randrange(-100, 100) for _ in range(2))
            X = tuple(X[i] + a for i, a in zip(f, t))
            Y = tuple(Y[i] + a for i, a in zip(f, t))
            d = tuple(d[i] for i in f)
            assert d == tuple(y - x for x, y in zip(X, Y))
            assert d in (orig, orig[::-1], (orig[0],) * 2, (orig[1],) * 2)
            collapsed |= f[0] == f[1]
            if collapsed:
                assert d[0] == d[1]
            checks += 1
    return checks


def main():
    cases = queries = 0
    example = None
    for q, maxn in ((2, 10), (3, 7)):
        for n in range(1, maxn + 1):
            for t in product(range(q), repeat=n):
                a = check(t)
                cases += 1
                queries += a["direct_queries"]
                if example is None and a["witness"]:
                    example = (t, a["witness"])
    rng = Random(20261208)
    for _ in range(2000):
        n = rng.randint(1, 180)
        t = []
        while len(t) < n:
            t.extend([rng.randrange(8)] * rng.randint(1, 12))
        a = check(t[:n])
        queries += a["direct_queries"]
    print("exhaustive texts", cases, "random texts", 2000, "direct row-pair queries", queries)
    print("selector updates", selector_checks())
    ncheck = 0
    nedges = 0
    for q, top in ((2, 8), (3, 5)):
        for d in range(1, top + 1):
            for w in product(range(q), repeat=d):
                a = suffix_relative(w)
                ncheck += 1
                nedges += a[0]
    print("five-track exhaustive words", ncheck, "adjacent suffix pairs", nedges)
    print("first varying-chain witness", example)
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
    print("synthetic cyclic", check(tuple(map(ord, t)), False, False))
    print("synthetic sentinel", check(tuple(map(ord, t)), True, False))
    print(
        "synthetic five-track suffix edges, roots, arcs, rank-one, max distinct relative vectors per chain",
        suffix_relative(tuple(map(ord, t)), False, False),
    )
    print(
        "periodic long-run counterfamily: n, r, action bands, ordinary samples, weighted samples, exceptional count bytes"
    )
    for k in (1, 2, 4, 8, 16, 32, 64, 128):
        t = (2,) * 4 + (3,) * 4 + (4,) * 4
        t = t * (2 * k) + (5,)
        stats = check(t, False, False)
        sa = cyclic_sa(t)
        n = len(t)

        def head(p):
            m = 1
            while m < n and t[(p + m) % n] == t[p]:
                m += 1
            return t[(p - 1) % n], t[p], m % 5

        labels = list(map(head, sa))
        bands = 1 + sum(a != b for a, b in zip(labels, labels[1:]))
        print(
            n,
            stats["r"],
            bands,
            stats["samples"],
            stats["weighted_samples"],
            stats["weight_exceptions"],
        )


if __name__ == "__main__":
    main()
